import type { TauriModrinthClient } from '@modrinth/api-client'

type Version = { id: string; project_id: string; version_number: string; name: string }
type Metadata = {
	project_id: string
	version_id: string
	version_number: string
	name: string
	icon_url: string | null
}

const MAX_ENTRIES = 4096
const FRESH_MS = 30 * 60_000

export function createAddonMetadataCache(client: TauriModrinthClient) {
	const entries = new Map<string, { value?: Metadata; expires: number }>()
	const pending = new Map<string, Promise<void>>()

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

	return async (hashes: string[]) => {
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
				.catch(() => {
					// Keep stale metadata offline and retry uncached files on the next scan.
				})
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
}
