import type { Labrinth } from '@modrinth/api-client'
import type { BrowseHit, FilterValue } from '@modrinth/ui'
import { getLatestMatchingInstallVersion, getSelectedInstallPreferences } from '@modrinth/ui'
import { Channel } from '@tauri-apps/api/core'

import { trackExternalFileDownload } from '@/components/ui/download-manager/external-file-downloads'
import { get_project, get_version_many } from '@/helpers/cache.js'
import { curseforgeGetFiles, curseforgeNumericId, isCurseforgeId } from '@/helpers/curseforge'
import {
	type ExternalFileError,
	type ExternalFileFilter,
	type ExternalFileProgress,
	releaseExternal,
	saveExternal,
	selectExternal,
} from '@/platform/app-lib/files/commands'

function fileFilterFor(filename: string): ExternalFileFilter | null {
	const ext = filename.split('.').pop()?.toLowerCase()
	if (ext === 'jar') return { name: 'Java Archive', extensions: ['jar'] }
	if (ext === 'mrpack') return { name: 'Modrinth Modpack', extensions: ['mrpack'] }
	if (ext === 'zip') return { name: 'ZIP Archive', extensions: ['zip'] }
	return null
}

async function resolveDownloadTarget(
	hit: BrowseHit,
	projectType: string,
	selectedFilters: FilterValue[],
	providedFilters: FilterValue[],
	overriddenProvidedFilterTypes: string[],
): Promise<{ url: string; filename: string } | null> {
	const prefs = getSelectedInstallPreferences(
		selectedFilters,
		providedFilters,
		overriddenProvidedFilterTypes,
	)

	if (isCurseforgeId(hit.project_id)) {
		const numericId = curseforgeNumericId(hit.project_id)
		const gameVersion = prefs.gameVersions[0] ?? null
		const loader = prefs.loaders[0] ?? null
		let files = await curseforgeGetFiles(numericId, gameVersion, loader)
		if (!files.length && (gameVersion || loader)) {
			files = await curseforgeGetFiles(numericId, null, null)
		}
		const chosen = files.find((f) => f.launcher_download && !!f.file_name)
		if (!chosen) return null
		const fileId = String(chosen.id)
		const part1 = fileId.slice(0, 4)
		const part2 = String(Number(fileId.slice(4)))
		return {
			url: `https://edge.forgecdn.net/files/${part1}/${part2}/${encodeURIComponent(chosen.file_name)}`,
			filename: chosen.file_name,
		}
	}

	const project = await get_project(hit.project_id, 'must_revalidate')
	const versions = (await get_version_many(
		project.versions,
		'must_revalidate',
	)) as Labrinth.Versions.v2.Version[]

	if (!versions.length) return null

	const matched =
		getLatestMatchingInstallVersion(versions, {
			gameVersion: prefs.gameVersions[0],
			loader: projectType === 'mod' || projectType === 'plugin' ? prefs.loaders[0] : undefined,
		}) ??
		[...versions]
			.sort((a, b) => Date.parse(b.date_published) - Date.parse(a.date_published))
			.find((v) => v.version_type === 'release') ??
		[...versions].sort((a, b) => Date.parse(b.date_published) - Date.parse(a.date_published))[0]

	const primary = matched?.files?.find((f) => f.primary) ?? matched?.files?.[0]
	if (!primary?.url) return null
	return { url: primary.url, filename: primary.filename }
}

export async function downloadProjectFileToDisk(params: {
	hit: BrowseHit
	projectType: string
	selectedFilters: FilterValue[]
	providedFilters: FilterValue[]
	overriddenProvidedFilterTypes: string[]
}): Promise<'saved' | 'canceled' | 'unavailable'> {
	const target = await resolveDownloadTarget(
		params.hit,
		params.projectType,
		params.selectedFilters,
		params.providedFilters,
		params.overriddenProvidedFilterTypes,
	)
	if (!target) return 'unavailable'

	const saveId = await selectExternal(target.filename, fileFilterFor(target.filename)).catch(
		(error: ExternalFileError) => {
			throw new Error(error.message ?? String(error))
		},
	)
	if (!saveId) return 'canceled'

	let cancelled = false
	let finished = false
	const task = trackExternalFileDownload(saveId, target.filename, async () => {
		cancelled = true
		await releaseExternal(saveId)
	})
	const onProgress = new Channel<ExternalFileProgress>((progress) => {
		if (cancelled || finished) return
		task.update(progress)
	})

	try {
		const savedFilename = await saveExternal(saveId, { url: target.url, headers: {} }, onProgress)
		task.succeed(savedFilename)
		return 'saved'
	} catch (error) {
		if (cancelled) {
			task.canceled()
			return 'canceled'
		}
		const message =
			error instanceof Error
				? error.message
				: ((error as ExternalFileError)?.message ?? String(error))
		task.fail(message)
		throw new Error(message)
	} finally {
		finished = true
		await releaseExternal(saveId).catch(() => undefined)
	}
}
