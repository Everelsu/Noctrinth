import type { TauriModrinthClient } from '@modrinth/api-client'

type Version = {
	id: string
	project_id: string
	version_number: string
	name: string
	version_type?: 'release' | 'beta' | 'alpha'
}

type Metadata = {
	project_id: string
	version_id: string
	version_number: string
	name: string
	icon_url: string | null
}

const MAX_ENTRIES = 4096
const FRESH_MS = 30 * 60_000
const UPDATE_FRESH_MS = 5 * 60_000

function channelAllowed(
	versionType: string | undefined,
	channel: 'release' | 'beta' | 'alpha',
): boolean {
	if (channel === 'alpha') return true
	if (channel === 'beta') return versionType !== 'alpha'
	return !versionType || versionType === 'release'
}

export function createAddonMetadataCache(client: TauriModrinthClient) {
	const entries = new Map<string, { value?: Metadata; expires: number }>()
	const pending = new Map<string, Promise<void>>()
	const updateCache = new Map<string, { map: Map<string, string>; expires: number }>()

	async function load(hashes: string[]) {
		const versions = await client.request<Record<string, Version>>('/version_files', {
			api: 'labrinth',
			version: 2,
			method: 'POST',
			body: { hashes, algorithm: 'sha512' },
		})
		const ids = [...new Set(Object.values(versions).map((v) => v.project_id))]
		const projects = ids.length ? await client.labrinth.projects_v2.getMultiple(ids) : []
		const byId = new Map(projects.map((p) => [p.id, p]))
		for (const hash of hashes) {
			const version = versions[hash]
			const project = version && byId.get(version.project_id)
			const value = version && {
				project_id: version.project_id,
				version_id: version.id,
				version_number: version.version_number,
				name: project?.title ?? version.name,
				icon_url: project?.icon_url ?? null,
			}
			entries.delete(hash)
			entries.set(hash, { value, expires: Date.now() + (value ? FRESH_MS : 60_000) })
		}
	}

	async function getMetadata(hashes: string[]) {
		const result = new Map<string, Metadata>()
		const missing: string[] = []
		const waitFor = new Set<Promise<void>>()
		const unique = new Set(hashes)
		for (const hash of unique) {
			const cached = entries.get(hash)
			if (cached?.value) result.set(hash, cached.value)
			if (cached && cached.expires > Date.now()) continue
			const task = pending.get(hash)
			if (!task) missing.push(hash)
			else if (!cached) waitFor.add(task)
		}
		if (missing.length && globalThis.navigator?.onLine !== false) {
			const task = load(missing)
				.catch(() => {})
				.finally(() => {
					for (const hash of missing) pending.delete(hash)
				})
			for (const hash of missing) pending.set(hash, task)
			if (missing.some((hash) => !entries.has(hash))) waitFor.add(task)
		}
		await Promise.all(waitFor)
		for (const hash of unique) {
			const value = entries.get(hash)?.value
			if (value) result.set(hash, value)
		}
		while (entries.size > MAX_ENTRIES) entries.delete(entries.keys().next().value!)
		return result
	}

	async function checkUpdates(
		hashes: string[],
		loader: string,
		gameVersion: string,
		channel: 'release' | 'beta' | 'alpha' = 'release',
		metaByHash?: Map<string, Metadata>,
	): Promise<Map<string, string>> {
		if (!hashes.length || !gameVersion || globalThis.navigator?.onLine === false) {
			return new Map()
		}
		const sorted = [...new Set(hashes)].sort()
		const cacheKey = `${loader}|${gameVersion}|${channel}|${sorted.join(',')}`
		const cached = updateCache.get(cacheKey)
		if (cached && cached.expires > Date.now()) {
			return cached.map
		}
		try {
			const loaders = loader === 'vanilla' ? ['datapack'] : [loader, 'datapack']
			const response = await client.request<Record<string, Version>>('/version_files/update', {
				api: 'labrinth',
				version: 2,
				method: 'POST',
				body: {
					hashes: sorted,
					algorithm: 'sha512',
					loaders,
					game_versions: [gameVersion],
				},
			})
			const map = new Map<string, string>()
			for (const [hash, latest] of Object.entries(response)) {
				const currentVersionId = metaByHash?.get(hash)?.version_id
				if (
					latest?.id &&
					latest.id !== currentVersionId &&
					channelAllowed(latest.version_type, channel)
				) {
					map.set(hash, latest.id)
				}
			}
			updateCache.set(cacheKey, { map, expires: Date.now() + UPDATE_FRESH_MS })
			return map
		} catch {
			return cached?.map ?? new Map()
		}
	}

	return {
		getMetadata,
		checkUpdates,
	}
}
