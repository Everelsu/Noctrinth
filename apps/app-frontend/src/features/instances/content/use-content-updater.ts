import type { Labrinth } from '@modrinth/api-client'
import {
	type ContentItem,
	contentVersionQueryOptions,
	injectModrinthClient,
	injectNotificationManager,
} from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import type { Ref } from 'vue'

import { get_project_versions, get_version } from '@/helpers/cache.js'
import {
	curseforgeForInstallFlow,
	curseforgeGetFiles,
	curseforgeIdOf,
	type CurseforgeProject,
	curseforgeVersionQueryOptions,
	isCurseforgeContent,
	isCurseforgeId,
} from '@/helpers/curseforge'
import {
	switch_project_version_with_dependencies,
	update_managed_modrinth_version,
} from '@/helpers/instance'
import type { CacheBehaviour, GameInstance } from '@/helpers/types'
import { injectContentInstall } from '@/providers/content-install'

import type { ContentOperation, ContentOperations } from './use-content-operations'

export interface ContentUpdaterOptions {
	instance: Ref<GameInstance>
	installedItems: Readonly<Ref<ContentItem[]>>
	canUpdateProject: (item: ContentItem) => boolean
	canChangeContentVersion: (item: ContentItem) => boolean
	operations: ContentOperations
	refetchContent: (cacheBehaviour?: CacheBehaviour) => Promise<void>
	refreshContentState: (cacheBehaviour?: CacheBehaviour) => Promise<void>
	refetchCurseforgePending?: () => Promise<void>
}

interface InstallVersionVariables {
	item: ContentItem
	filePath: string
	versionId: string
	operation: ContentOperation
}

export function useContentUpdater({
	instance,
	installedItems,
	canUpdateProject,
	canChangeContentVersion,
	operations,
	refetchContent,
	refreshContentState,
	refetchCurseforgePending,
}: ContentUpdaterOptions) {
	const { handleError } = injectNotificationManager()
	const { installCurseforgeFile } = injectContentInstall()
	const queryClient = useQueryClient()
	const client = injectModrinthClient()

	const curseforgeVersionMap = new Map<
		string,
		{ projectId: string; version: Labrinth.Versions.v2.Version }
	>()

	async function curseforgeUpdaterVersions(item: ContentItem) {
		const id = curseforgeIdOf(item.project!.id)
		const isMod = item.project_type === 'mod'
		const files = await curseforgeGetFiles(
			id,
			null,
			isMod && instance.value.loader !== 'vanilla' ? instance.value.loader : null,
		).catch((err) => {
			handleError(err)
			return []
		})
		const project = { id, project_type: isMod ? 'mod' : item.project_type } as CurseforgeProject
		const versions = curseforgeForInstallFlow(project, files).versions.map((version) => ({
			...version,
			changelog: null as unknown as string,
		}))
		for (const version of versions) {
			curseforgeVersionMap.set(version.id, { projectId: id, version })
		}
		return versions
	}

	async function curseforgeModpackVersions(projectId: string) {
		const files = await curseforgeGetFiles(projectId).catch((err) => {
			handleError(err)
			return []
		})
		const versions = curseforgeForInstallFlow(
			{ id: projectId, project_type: 'modpack' } as CurseforgeProject,
			files,
		).versions.map((version) => ({
			...version,
			changelog: null as unknown as string,
		}))
		for (const version of versions) {
			curseforgeVersionMap.set(version.id, { projectId, version })
		}
		return versions
	}

	async function curseforgeChangelog(projectId: string, fileId: string) {
		const file = await queryClient.fetchQuery(
			curseforgeVersionQueryOptions(curseforgeIdOf(projectId), fileId),
		)
		return file.changelog
	}

	function switchContentVersion(item: ContentItem, versionId: string) {
		return isCurseforgeContent(item) && item.project?.id
			? installCurseforgeFile(instance.value.id, curseforgeIdOf(item.project.id), versionId)
			: switch_project_version_with_dependencies(instance.value.id, item.file_path, versionId)
	}

	async function fetchProjectVersions(projectId: string) {
		if (isCurseforgeId(projectId)) {
			const normalizedId = curseforgeIdOf(projectId)
			const item = installedItems.value.find(
				(candidate) =>
					candidate.project?.id &&
					isCurseforgeContent(candidate) &&
					curseforgeIdOf(candidate.project.id) === normalizedId,
			)
			if (item) return curseforgeUpdaterVersions(item)
			return curseforgeModpackVersions(projectId)
		}
		try {
			return await queryClient.fetchQuery(
				contentVersionQueryOptions.projectVersions(projectId, client),
			)
		} catch (error) {
			const cached = (await get_project_versions(projectId).catch(() => null)) as
				| Labrinth.Versions.v2.Version[]
				| null
			if (!cached) throw error
			return cached
		}
	}

	async function fetchVersion(versionId: string) {
		const curseforgeEntry = curseforgeVersionMap.get(versionId)
		if (curseforgeEntry) {
			const changelog = await curseforgeChangelog(curseforgeEntry.projectId, versionId)
			return { ...curseforgeEntry.version, changelog }
		}
		return queryClient
			.fetchQuery(contentVersionQueryOptions.version(versionId, client))
			.catch(() => get_version(versionId) as Promise<Labrinth.Versions.v2.Version>)
	}

	const installVersionMutation = useMutation({
		networkMode: 'always',
		mutationFn: ({ item, filePath, versionId }: InstallVersionVariables) =>
			switchContentVersion({ ...item, file_path: filePath }, versionId),
		onError: (error) => handleError(error),
		onSettled: async (_result, _error, { operation }) => {
			await refreshContentState('must_revalidate').catch(handleError)
			operations.finish(operation)
		},
	})

	const modpackVersionMutation = useMutation({
		networkMode: 'always',
		mutationFn: ({ instanceId, versionId }: { instanceId: string; versionId: string }) =>
			update_managed_modrinth_version(instanceId, versionId),
		onSuccess: async () => {
			await refetchContent()
			await refetchCurseforgePending?.()
		},
		onError: (error) => handleError(error),
	})

	async function installVersion(item: ContentItem, version: Labrinth.Versions.v2.Version) {
		const isUpdate = item.has_update && item.update_version_id === version.id
		if (isUpdate ? !canUpdateProject(item) || item.locked : !canChangeContentVersion(item)) return
		if (!item.file_path) return
		const operation = operations.begin(item)
		if (!operation) return

		await installVersionMutation
			.mutateAsync({ item, filePath: item.file_path, versionId: version.id, operation })
			.catch(() => undefined)
	}

	async function installModpackVersion(version: Labrinth.Versions.v2.Version) {
		if (!instance.value?.id) return
		await modpackVersionMutation
			.mutateAsync({ instanceId: instance.value.id, versionId: version.id })
			.catch(() => undefined)
	}

	return {
		isModpackUpdating: modpackVersionMutation.isPending,
		curseforgeUpdaterVersions,
		curseforgeModpackVersions,
		curseforgeChangelog,
		switchContentVersion,
		fetchProjectVersions,
		fetchVersion,
		installVersion,
		installModpackVersion,
	}
}
