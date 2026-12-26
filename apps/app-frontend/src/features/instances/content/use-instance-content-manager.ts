import type { Labrinth } from '@modrinth/api-client'
import { ClipboardCopyIcon, FolderOpenIcon, LockIcon, LockOpenIcon } from '@modrinth/assets'
import {
	type ButtonMenuOption,
	commonMessages,
	type ContentConfirmResult,
	type ContentItem,
	type ContentManagerContext,
	type ContentOwner,
	type ContentType,
	defineMessages,
	injectNotificationManager,
	type ManagedContentModal,
	type UpdateAllSelection,
	useDebugLogger,
	useVIntl,
} from '@modrinth/ui'
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import type CurseforgePendingFilesModal from '@/components/ui/curseforge/CurseforgePendingFilesModal.vue'
import type SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import { useManagedContentPolicy } from '@/composables/instances/use-managed-content-policy'
import { useSyncedPackActions } from '@/composables/instances/use-synced-pack-actions'
import { useAppEvent } from '@/composables/use-app-event'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { injectInstancePage } from '@/features/instances/instance-context'
import { instanceContentQueryOptions, instanceKeys } from '@/features/instances/queries'
import { injectSharedInstance } from '@/features/instances/shared-instance-context'
import { get_project_many, get_version_many } from '@/helpers/cache.js'
import {
	curseforgeGetRequiredFileDependencies,
	curseforgeIdOf,
	curseforgePendingFiles,
	isCurseforgeContent,
} from '@/helpers/curseforge'
import { install_bulk_update_content } from '@/helpers/install'
import { get_shared_instance_publish_preview } from '@/helpers/instance'
import { loadInstanceContentData } from '@/helpers/instance-content'
import { invokePluginAction, pluginActions } from '@/helpers/noctrinth-plugins'
import type { CacheBehaviour } from '@/helpers/types'
import { highlightModInInstance } from '@/helpers/utils.js'
import { openExternalUrl } from '@/platform/external-links'
import { injectContentInstall } from '@/providers/content-install'

import { findDependentItems, normalizeContentItem } from './content-items'
import { useInstanceContentGroups } from './groups/use-instance-content-groups'
import { contentMutationKey, useContentMutations } from './use-content-mutations'
import { useContentOperations } from './use-content-operations'
import { useContentUpdater } from './use-content-updater'
import { useContentUpload } from './use-content-upload'
import { useManagedContent } from './use-managed-content'

const messages = defineMessages({
	lockedContent: {
		id: 'app.instance.mods.locked-content',
		defaultMessage: 'Content in locked instances cannot be changed.',
	},
	freezeContent: {
		id: 'app.instance.mods.freeze-content',
		defaultMessage: 'Freeze version',
	},
	unfreezeContent: {
		id: 'app.instance.mods.unfreeze-content',
		defaultMessage: 'Unfreeze version',
	},
})

function contentOwnerLink(owner: ContentOwner): NonNullable<ContentOwner['link']> {
	if (owner.external_url) {
		const url = owner.external_url
		return () => {
			void openExternalUrl(url)
		}
	}
	if (owner.type === 'user') return `/user/${encodeURIComponent(owner.id)}`
	return () => {
		void openExternalUrl(`https://modrinth.com/organization/${owner.id}`)
	}
}

export function useInstanceContentManager() {
	const { formatMessage } = useVIntl()
	const { handleError } = injectNotificationManager()
	const { installingItems, installRevisionByInstance, installFailureRevisionByInstance } =
		injectContentInstall()
	const route = useRoute()
	const queryClient = useQueryClient()
	const debug = useDebugLogger('Mods:ContentUpdate')
	const appSettings = useAppSettings()
	const skipNonEssentialWarnings = computed(() => appSettings.skipNonEssentialWarnings)

	const instancePage = injectInstancePage()
	const sharedInstanceState = injectSharedInstance()
	const instance = instancePage.instance
	const policy = useManagedContentPolicy(computed(() => instance.value))
	const {
		isManagedModpack: isSharedMember,
		isContentLocked,
		canMutateContent,
		canUpdateContent: canUpdateProject,
	} = policy

	const isInstanceBusy = computed(() => instance.value?.install_stage !== 'installed')
	const showSharedContentFilter = computed(() => instance.value.shared_instance?.role === 'member')

	const syncedContentModal = ref<InstanceType<typeof SyncedContentModal>>()
	const managedContentModal = ref<InstanceType<typeof ManagedContentModal> | null>()
	const curseforgePendingModal = ref<InstanceType<typeof CurseforgePendingFilesModal> | null>(null)

	const curseforgePendingQuery = useQuery(
		computed(() => ({
			queryKey: ['curseforge', 'pending', instancePage.instanceId.value],
			queryFn: () => curseforgePendingFiles(instancePage.instanceId.value),
			enabled: !!instancePage.instanceId.value,
			staleTime: 30_000,
		})),
	)
	const curseforgePending = computed(() => curseforgePendingQuery.data.value ?? [])

	async function refetchCurseforgePending() {
		await curseforgePendingQuery.refetch()
	}

	async function onCurseforgeFilesInstalled() {
		await refetchContent('must_revalidate')
		await refetchCurseforgePending()
	}

	const contentQuery = useQuery(
		computed(() => ({
			...instanceContentQueryOptions(instancePage.instanceId.value),
			enabled: !!instancePage.instanceId.value,
		})),
	)
	watch(contentQuery.error, (error) => {
		if (error) handleError(error)
	})

	const contentData = computed(() =>
		contentQuery.data.value?.path === instance.value.id ? contentQuery.data.value : undefined,
	)
	const loading = computed(() => contentData.value === undefined && !contentQuery.error.value)

	async function refetchContent(cacheBehaviour?: CacheBehaviour, staleTime = 0) {
		if (!instance.value) return
		await queryClient.fetchQuery({
			...instanceContentQueryOptions(instance.value.id),
			queryFn: () => loadInstanceContentData(instance.value.id, cacheBehaviour, handleError),
			staleTime,
		})
	}

	async function refreshContentState(cacheBehaviour?: CacheBehaviour) {
		await refetchContent(cacheBehaviour)
		await managedState.refreshManagedContentItems(cacheBehaviour)
	}

	async function reconcileSharedInstancePublishState() {
		if (instance.value.shared_instance?.role !== 'owner') return
		await get_shared_instance_publish_preview(instance.value.id).catch((error) => {
			debug('Failed to reconcile shared instance publish state', { error })
		})
	}

	const operations = useContentOperations((fileName, state) =>
		managedContentModal.value?.updateItem(fileName, state),
	)

	const packActions = useSyncedPackActions(instance, syncedContentModal, canMutateContent, () =>
		refreshContentState('must_revalidate'),
	)

	const mutations = useContentMutations({
		instance,
		operations,
		canMutateContent,
		managedContentModal,
		deleteSyncedItem: packActions.deleteSyncedItem,
		refreshContentState,
		reconcileSharedInstancePublishState,
	})

	function canChangeContentVersion(item: ContentItem) {
		return (
			canMutateContent(item) &&
			!item.locked &&
			!(item.project?.external_url && !isCurseforgeContent(item))
		)
	}

	const installedItems = computed<ContentItem[]>(() =>
		(contentData.value?.contentItems ?? []).map((item) => ({
			...normalizeContentItem(item),
			has_update: canUpdateProject(item),
		})),
	)

	const updater = useContentUpdater({
		instance,
		installedItems,
		canUpdateProject,
		canChangeContentVersion,
		operations,
		refetchContent,
		refreshContentState,
		refetchCurseforgePending,
	})

	const managedState = useManagedContent({
		instance,
		instancePage,
		sharedInstanceState,
		policy,
		contentData,
		installedItems,
		isInstanceBusy,
		isModpackUpdating: updater.isModpackUpdating,
		setEnabled: mutations.setEnabled,
		reconcileSharedInstancePublishState,
		refetchContent,
		fetchProjectVersions: updater.fetchProjectVersions,
		fetchCurseforgeModpackVersions: updater.curseforgeModpackVersions,
		installModpackVersion: updater.installModpackVersion,
		managedContentModal,
	})

	const installingBuffer = ref<ContentItem[]>([])
	watch(
		() => installingItems.value.get(instance.value.id),
		(items) => {
			if (items && items.length > 0) installingBuffer.value = [...items]
		},
		{ immediate: true, deep: true },
	)
	watch(installedItems, (items) => {
		if (installingBuffer.value.length === 0) return
		const projectIds = new Set(items.map((item) => item.project?.id).filter(Boolean))
		if (installingBuffer.value.every((item) => projectIds.has(item.project?.id))) {
			installingBuffer.value = []
		}
	})
	watch(
		() => installFailureRevisionByInstance.value.get(instance.value.id) ?? 0,
		(revision, previousRevision) => {
			if (revision !== previousRevision) installingBuffer.value = []
		},
	)

	const items = computed<ContentItem[]>(() => {
		const managedFiles = new Set(
			managedState.managedContentItems.value.map((item) => item.file_name),
		)
		const additional = installedItems.value
			.filter((item) => !managedFiles.has(item.file_name))
			.map((item) => (operations.isInstalling(item) ? { ...item, installing: true } : item))
		const pending = (installingItems.value.get(instance.value.id) ?? installingBuffer.value)
			.filter((item) => !managedFiles.has(item.file_name))
			.map(normalizeContentItem)
		if (pending.length === 0) return additional

		const pendingProjectIds = new Set(pending.map((item) => item.project?.id).filter(Boolean))
		const displayed = additional.map((item) =>
			item.project?.id && pendingProjectIds.has(item.project.id)
				? { ...item, installing: true }
				: item,
		)
		const listedProjectIds = new Set(displayed.map((item) => item.project?.id).filter(Boolean))
		const placeholders = pending.filter((item) => !listedProjectIds.has(item.project?.id))
		return placeholders.length > 0 ? [...displayed, ...placeholders] : displayed
	})

	const highlightedItemId = computed(() => {
		const path = route.query.highlight
		if (typeof path !== 'string') return undefined
		return items.value.find(managedState.matchesHighlightedFile)?.id ?? path
	})
	managedState.watchHighlightedManagedItem(items)

	const upload = useContentUpload({ instance, items, isInstanceBusy, refetchContent })

	function normalizeContentKey(value: string | null | undefined): string | null {
		if (!value) return null
		const normalized = value.toLowerCase().replace(/[^a-z0-9]/g, '')
		return normalized.length >= 3 ? normalized : null
	}

	function targetMatchKeys(item: ContentItem): { slugs: Set<string>; keys: Set<string> } {
		const slugs = new Set<string>()
		const keys = new Set<string>()
		const slug = item.project?.slug?.toLowerCase()
		if (slug) {
			slugs.add(slug)
			const key = normalizeContentKey(slug)
			if (key) keys.add(key)
		}
		const titleKey = normalizeContentKey(item.project?.title)
		if (titleKey) keys.add(titleKey)
		const embeddedKey = normalizeContentKey(item.embedded_metadata?.name)
		if (embeddedKey) keys.add(embeddedKey)
		return { slugs, keys }
	}

	function matchesBySlugOrName(
		matchers: { slugs: Set<string>; keys: Set<string> },
		slug: string | null | undefined,
		name: string | null | undefined,
	): boolean {
		const normalizedSlug = slug?.toLowerCase()
		if (normalizedSlug && matchers.slugs.has(normalizedSlug)) return true
		const slugKey = normalizeContentKey(slug)
		if (slugKey && matchers.keys.has(slugKey)) return true
		const nameKey = normalizeContentKey(name)
		if (nameKey && matchers.keys.has(nameKey)) return true
		return false
	}

	async function findDependents(targets: ContentItem[]) {
		if (instancePage.isServerInstance.value || targets.length === 0) return null
		const deletingIds = new Set(targets.map((item) => item.id))
		const remainingItems = installedItems.value.filter((item) => !deletingIds.has(item.id))
		const versionIds = [
			...new Set(
				remainingItems.flatMap((item) =>
					!isCurseforgeContent(item) && item.version?.id ? [item.version.id] : [],
				),
			),
		]
		const curseforgeFiles: [string, string][] = remainingItems.flatMap((item) =>
			isCurseforgeContent(item) && item.project?.id && item.version?.id
				? [[curseforgeIdOf(item.project.id), item.version.id] as [string, string]]
				: [],
		)
		if (versionIds.length === 0 && curseforgeFiles.length === 0) return null

		const [versions, curseforgeFilesWithDependencies] = await Promise.all([
			versionIds.length > 0
				? (get_version_many(versionIds).catch((error) => {
						handleError(error as Error)
						return []
					}) as Promise<Labrinth.Versions.v2.Version[]>)
				: Promise.resolve([] as Labrinth.Versions.v2.Version[]),
			curseforgeFiles.length > 0
				? curseforgeGetRequiredFileDependencies(curseforgeFiles).catch((error) => {
						handleError(error)
						return []
					})
				: Promise.resolve([]),
		])

		const targetMatchers = new Map(targets.map((item) => [item.id, targetMatchKeys(item)]))
		const modrinthTargets = targets.filter((item) => !isCurseforgeContent(item))
		const nonModrinthTargets = targets.filter(
			(item) => isCurseforgeContent(item) || !item.project?.id,
		)
		const modrinthRemaining = remainingItems.filter((item) => !isCurseforgeContent(item))
		const modrinthDependents =
			modrinthTargets.length > 0 && versions.length > 0
				? findDependentItems(modrinthTargets, modrinthRemaining, versions)
				: []

		const dependentsByItemId = new Map<
			string,
			{ item: ContentItem; dependencies: Map<string, ContentItem> }
		>()
		const recordDependent = (candidate: ContentItem, matchedTargets: ContentItem[]) => {
			if (matchedTargets.length === 0) return
			let entry = dependentsByItemId.get(candidate.id)
			if (!entry) {
				entry = { item: candidate, dependencies: new Map() }
				dependentsByItemId.set(candidate.id, entry)
			}
			for (const dep of matchedTargets) {
				entry.dependencies.set(dep.id, dep)
			}
		}

		for (const dependent of modrinthDependents) {
			recordDependent(dependent.item, dependent.dependencies)
		}

		// Cross-source match: Modrinth mods depending on a target installed from CurseForge or locally.
		if (nonModrinthTargets.length > 0 && versions.length > 0) {
			const requiredModrinthProjectIds = [
				...new Set(
					versions.flatMap((version) =>
						(version.dependencies ?? [])
							.filter((dep) => dep.dependency_type === 'required' && dep.project_id)
							.map((dep) => dep.project_id!),
					),
				),
			]
			if (requiredModrinthProjectIds.length > 0) {
				const requiredProjects = (await get_project_many(requiredModrinthProjectIds).catch(
					() => [],
				)) as Labrinth.Projects.v2.Project[]
				const projectById = new Map(requiredProjects.map((project) => [project.id, project]))
				const versionById = new Map(versions.map((version) => [version.id, version]))

				for (const candidate of modrinthRemaining) {
					if (!candidate.version?.id) continue
					const version = versionById.get(candidate.version.id)
					if (!version) continue
					const matched: ContentItem[] = []
					for (const dep of version.dependencies ?? []) {
						if (dep.dependency_type !== 'required' || !dep.project_id) continue
						const depProject = projectById.get(dep.project_id)
						if (!depProject) continue
						for (const target of nonModrinthTargets) {
							const matcher = targetMatchers.get(target.id)
							if (matcher && matchesBySlugOrName(matcher, depProject.slug, depProject.title)) {
								matched.push(target)
							}
						}
					}
					recordDependent(candidate, matched)
				}
			}
		}

		const curseforgeDependencies = new Map(
			curseforgeFilesWithDependencies.map((file) => [`${file.project_id}:${file.file_id}`, file]),
		)
		for (const candidate of remainingItems) {
			if (!isCurseforgeContent(candidate) || !candidate.project?.id || !candidate.version?.id)
				continue
			const fileDeps = curseforgeDependencies.get(
				`${curseforgeIdOf(candidate.project.id)}:${candidate.version.id}`,
			)
			if (!fileDeps) continue
			const refIds = new Set(fileDeps.required_project_ids)
			const depMetas = fileDeps.required_dependencies ?? []
			const matched = targets.filter((target) => {
				if (isCurseforgeContent(target) && target.project?.id) {
					if (refIds.has(curseforgeIdOf(target.project.id))) return true
				}
				const matcher = targetMatchers.get(target.id)
				if (!matcher) return false
				return depMetas.some((dep) => matchesBySlugOrName(matcher, dep.slug, dep.name))
			})
			recordDependent(candidate, matched)
		}

		const dependents = [...dependentsByItemId.values()].map(({ item, dependencies }) => ({
			item,
			dependencies: [...dependencies.values()],
		}))
		return dependents.length > 0 ? { items: targets, dependents } : null
	}

	const bulkUpdateMutation = useMutation({
		mutationFn: ({
			instanceId,
			updates,
		}: {
			instanceId: string
			updates: Parameters<typeof install_bulk_update_content>[1]
		}) => install_bulk_update_content(instanceId, updates),
		onError: (error) => handleError(error),
	})

	async function applyUpdates(selections: UpdateAllSelection[]) {
		if (isInstanceBusy.value || bulkUpdateMutation.isPending.value) return
		const curseforgeUpdates: { item: ContentItem; versionId: string }[] = []
		const updates = selections.flatMap((selection) => {
			const item =
				installedItems.value.find((candidate) => candidate.id === selection.id) ??
				installedItems.value.find((candidate) => candidate.project?.id === selection.projectId)
			if (
				!item ||
				!canChangeContentVersion(item) ||
				!item.file_path ||
				item.version?.id === selection.version.id
			)
				return []
			if (isCurseforgeContent(item)) {
				curseforgeUpdates.push({ item, versionId: selection.version.id })
				return []
			}
			return [{ project_path: item.file_path, version_id: selection.version.id }]
		})
		for (const { item, versionId } of curseforgeUpdates) {
			await updater.switchContentVersion(item, versionId).catch(handleError)
		}
		if (curseforgeUpdates.length > 0) await refreshContentState('must_revalidate')
		if (updates.length === 0) return
		await bulkUpdateMutation.mutateAsync({ instanceId: instance.value.id, updates })
	}

	async function confirm(
		action: 'enable' | 'disable' | 'remove',
		targets: ContentItem[],
	): Promise<ContentConfirmResult> {
		if (action === 'remove') {
			const confirmed = await packActions.confirmDeleteItems(targets)
			if (confirmed === undefined) return 'unhandled'
			return confirmed ? 'confirmed' : 'cancelled'
		}
		if (!targets.some((item) => item.synced_pack)) return 'unhandled'
		return (await packActions.confirmAction(action, targets)) ? 'confirmed' : 'cancelled'
	}

	function menu(item: ContentItem): ButtonMenuOption[] {
		const options: ButtonMenuOption[] = packActions.overflowOptions(item)
		options.push({
			id: 'show-file',
			label: formatMessage(commonMessages.showFileButton),
			icon: FolderOpenIcon,
			action: () => highlightModInInstance(instance.value.id, item.file_path),
		})
		if (item.project?.slug) {
			options.push({
				id: 'copy-link',
				label: formatMessage(commonMessages.copyLinkButton),
				icon: ClipboardCopyIcon,
				action: async () => {
					await navigator.clipboard.writeText(
						`https://modrinth.com/${item.project_type}/${item.project?.slug}`,
					)
				},
			})
		}
		if (canMutateContent(item)) {
			options.push(
				{ type: 'divider' },
				{
					id: item.locked ? 'unfreeze-content' : 'freeze-content',
					label: formatMessage(item.locked ? messages.unfreezeContent : messages.freezeContent),
					icon: item.locked ? LockOpenIcon : LockIcon,
					action: () => mutations.setFrozen(item, !item.locked),
				},
			)
		}
		const modMenuPluginActions = pluginActions.value.filter((a) => a.slot === 'mod-menu')
		if (modMenuPluginActions.length > 0) {
			options.push({ type: 'divider' })
			for (const action of modMenuPluginActions) {
				options.push({
					id: `plugin:${action.pluginId}:${action.actionId}`,
					label: action.label,
					action: () =>
						invokePluginAction(action.pluginId, action.actionId, {
							instanceId: instance.value.id,
							filePath: item.file_path,
							fileName: item.file_name,
							projectId: item.project?.id ?? null,
							projectTitle: item.project?.title ?? null,
						}),
				})
			}
		}
		return options
	}

	const contentTypes = computed<ContentType[]>(() =>
		instance.value.loader === 'vanilla'
			? ['resourcepack', 'datapack']
			: ['mod', 'resourcepack', 'datapack', 'shader'],
	)

	const context: ContentManagerContext = {
		items,
		loading,
		error: ref(null),
		refresh: () => refetchContent('must_revalidate'),
		types: contentTypes,
		target: computed(() => ({
			kind: 'instance' as const,
			gameVersion: instance.value.game_version,
			loader: instance.value.loader,
		})),
		busy: computed(() => (isInstanceBusy.value || packActions.isPending.value ? {} : null)),
		permissions: (item) => ({
			toggle: canMutateContent(item),
			remove: canMutateContent(item),
			changeVersion: canChangeContentVersion(item),
		}),
		canAdd: computed(() => !isContentLocked.value),
		addDeniedReason: formatMessage(messages.lockedContent),
		warn: (action, targets) =>
			action === 'remove' ? policy.deleteWarning(targets) : policy.disableWarning(targets),
		confirm,
		skipOptionalConfirms: skipNonEssentialWarnings,
		setEnabled: (targets, enabled) => mutations.setEnabled(targets, enabled),
		remove: mutations.remove,
		findDependents,
		installVersion: updater.installVersion,
		fetchProjectVersions: updater.fetchProjectVersions,
		fetchVersion: updater.fetchVersion,
		applyUpdates,
		getItemVersions: (item) =>
			isCurseforgeContent(item) && item.project?.id
				? updater.curseforgeUpdaterVersions(item)
				: null,
		getItemChangelog: (itemId, versionId) => {
			const item = installedItems.value.find((candidate) => candidate.id === itemId)
			return item && isCurseforgeContent(item) && item.project?.id
				? updater.curseforgeChangelog(item.project.id, versionId)
				: null
		},
		updatesRunInBackground: true,
		browse: (type) => {
			if (!instance.value || instance.value.content_locked) return
			void instancePage.browseContent(type ?? contentTypes.value[0])
		},
		upload: () => void upload.upload(),
		managed: managedState.managed,
		links: {
			project: (item) =>
				isCurseforgeContent(item) && item.project?.id
					? {
							path: `/curseforge/${curseforgeIdOf(item.project.id)}`,
							query: { i: instancePage.instanceId.value },
						}
					: item.project?.external_url
						? item.project.external_url
						: item.project?.id
							? { path: `/project/${item.project.id}`, query: { i: instancePage.instanceId.value } }
							: undefined,
			version: (item) =>
				isCurseforgeContent(item) && item.project?.id
					? {
							path: `/curseforge/${curseforgeIdOf(item.project.id)}/versions`,
							query: { i: instancePage.instanceId.value },
						}
					: item.project?.id && item.version?.id
						? {
								path: `/project/${item.project.id}/version/${item.version.id}`,
								query: { i: instancePage.instanceId.value },
							}
						: undefined,
			owner: contentOwnerLink,
		},
		menu,
		groups: useInstanceContentGroups(() => instance.value.id),
		persistKey: instance.value.id,
		searchQueryParam: 'q',
		showSharedContentFilter,
	}

	const handledInstallRevision = ref(0)

	function loadInitialContent() {
		const installRevision = installRevisionByInstance.value.get(instance.value.id) ?? 0
		if (installRevision > handledInstallRevision.value) {
			handledInstallRevision.value = installRevision
			return refetchContent('must_revalidate')
		}
		return refetchContent(undefined, 30_000)
	}

	void loadInitialContent().then(managedState.restoreModalState).catch(handleError)

	watch(
		() => installRevisionByInstance.value.get(instance.value.id) ?? 0,
		async (revision) => {
			if (revision <= handledInstallRevision.value) return
			handledInstallRevision.value = revision
			await refreshContentState('must_revalidate')
		},
	)

	const pendingContentMutations = useIsMutating({ mutationKey: contentMutationKey })

	useAppEvent('instance', async (event) => {
		if (
			instance.value &&
			event.instance_id === instance.value.id &&
			event.event === 'synced' &&
			instance.value.install_stage === 'installed' &&
			pendingContentMutations.value === 0 &&
			!operations.hasActive.value
		) {
			await queryClient.invalidateQueries({ queryKey: instanceKeys.content(instance.value.id) })
			await refetchCurseforgePending()
		}
	})

	watch(
		() => instance.value?.install_stage,
		async (newStage, oldStage) => {
			if (oldStage !== 'installed' && newStage === 'installed') {
				await refreshContentState('must_revalidate')
			} else if (oldStage === 'not_installed' && newStage === 'pack_installing') {
				await refetchContent()
			}
		},
	)

	watch(
		() => instance.value?.link,
		async (newLink, oldLink) => {
			if (oldLink && !newLink) await refetchContent('must_revalidate')
		},
	)

	watch(
		() => instance.value?.update_channel,
		async (newValue, oldValue) => {
			if (newValue !== oldValue) await refetchContent('must_revalidate')
		},
	)

	return {
		context,
		contentQuery,
		instance,
		installedItems,
		loading,
		highlightedItemId,
		isInstanceBusy,
		isContentLocked,
		isSharedMember,
		isServerInstance: instancePage.isServerInstance,
		isBlocking: operations.isBlocking,
		policy,
		syncedContentModal,
		managedContentModal,
		curseforgePendingModal,
		curseforgePending,
		refetchCurseforgePending,
		onCurseforgeFilesInstalled,
		canChangeContentVersion,
		managedState,
		upload,
		menu,
	}
}
