import { type AbstractModrinthClient, type Labrinth, ModrinthApiError } from '@modrinth/api-client'
import { versionMatchesCompatibilityTarget } from '@modrinth/ui'

import type { InstanceLoader } from '@/helpers/types'

export type CollectionContentKind = 'mod' | 'resourcepack' | 'shader' | 'datapack'

export type CollectionProjectInput = Pick<
	Labrinth.Projects.v3.Project,
	'id' | 'name' | 'project_types' | 'games' | 'icon_url' | 'loaders' | 'game_versions'
>

type Version = Labrinth.Versions.v3.Version
type Plan = Labrinth.Content.v3.ResolveContentPlan
type ResolvedContent = Labrinth.Content.v3.ResolvedContent
export type SkipReason = 'unsupported' | 'unavailable' | 'incompatible' | 'dependency' | 'conflict'

const CLIENT_CONTENT: readonly CollectionContentKind[] = [
	'mod',
	'datapack',
	'resourcepack',
	'shader',
]
const UNIVERSAL_LOADERS = ['minecraft', 'datapack', 'iris', 'optifine', 'canvas', 'vanilla']
export const MOD_LOADERS: readonly InstanceLoader[] = ['fabric', 'neoforge', 'forge', 'quilt']

export interface CollectionPackTarget {
	gameVersion: string
	loader: InstanceLoader
}

export interface CollectionPackEntry {
	id: string
	name: string
	version: string
	kind: CollectionContentKind
	iconUrl?: string | null
	dependency: boolean
	content: ResolvedContent
}

export interface CollectionPackSkipped {
	id: string
	name: string
	reason: SkipReason
	iconUrl?: string | null
}

export interface CollectionPackPlan {
	included: CollectionPackEntry[]
	skipped: CollectionPackSkipped[]
}

export function getProjectContentKind(
	project: Partial<CollectionProjectInput>,
): CollectionContentKind | null {
	const types = Array.isArray(project.project_types) ? project.project_types : []
	if (types.includes('mod')) return 'mod'
	if (types.includes('resourcepack')) return 'resourcepack'
	if (types.includes('shader')) return 'shader'
	if (types.includes('datapack')) return 'datapack'
	return null
}

export function isProjectInstallable(project: Partial<CollectionProjectInput>): boolean {
	const kind = getProjectContentKind(project)
	if (!kind) return false
	const games = Array.isArray(project.games) ? project.games : []
	if (games.length > 0 && !games.includes('minecraft-java')) return false
	return true
}

export function mightSupportTarget(
	project: Partial<CollectionProjectInput>,
	target: CollectionPackTarget,
): boolean {
	if (!isProjectInstallable(project)) return false
	const kind = getProjectContentKind(project)
	if (kind === 'mod' && target.loader === 'vanilla') return false

	const gameVersions = Array.isArray(project.game_versions) ? project.game_versions : []
	if (gameVersions.length > 0 && !gameVersions.includes(target.gameVersion)) return false

	if (kind === 'mod') {
		const loaders = Array.isArray(project.loaders) ? project.loaders : []
		if (loaders.length > 0 && !loaders.includes(target.loader)) return false
	}

	return true
}

/**
 * Picks the (loader, gameVersion) pair supported by the most projects in the collection,
 * preferring newer release versions on ties (ported from modrinth-extras).
 */
export function bestCollectionTarget(
	projects: readonly CollectionProjectInput[],
	releases: readonly string[],
): CollectionPackTarget | null {
	if (projects.length === 0 || releases.length === 0) return null

	const installable = projects.filter(isProjectInstallable)
	if (installable.length === 0) return null

	const hasMods = installable.some((p) => getProjectContentKind(p) === 'mod')
	const candidateLoaders: readonly InstanceLoader[] = hasMods
		? MOD_LOADERS
		: ['vanilla', ...MOD_LOADERS]

	let best: { target: CollectionPackTarget; count: number } | null = null
	for (const gameVersion of releases) {
		for (const loader of candidateLoaders) {
			const target = { gameVersion, loader }
			let count = 0
			for (const project of installable) {
				if (mightSupportTarget(project, target)) count++
			}
			if (count > (best?.count ?? 0)) {
				best = { target, count }
			}
		}
	}

	return best?.target ?? null
}

function isUnavailable(error: unknown) {
	return (
		error instanceof ModrinthApiError &&
		(error.statusCode === 404 ||
			(error.statusCode === 400 && /no compatible version|was not found/i.test(error.message)))
	)
}

function hasConflict(versions: Version[]) {
	const byProject = new Map(versions.map((version) => [version.project_id, version.id]))
	const byVersion = new Set(byProject.values())
	return versions.some((version) =>
		version.dependencies.some(
			(dependency) =>
				dependency.dependency_type === 'incompatible' &&
				(dependency.version_id
					? byVersion.has(dependency.version_id)
					: !!dependency.project_id && byProject.has(dependency.project_id)),
		),
	)
}

export async function planCollectionPack(
	client: AbstractModrinthClient,
	projects: readonly CollectionProjectInput[],
	missingIds: readonly string[],
	target: CollectionPackTarget,
	withDependencies: boolean,
	signal: AbortSignal,
	onProgress?: (done: number, total: number) => void,
): Promise<CollectionPackPlan> {
	const results: {
		project: CollectionProjectInput
		kind?: CollectionContentKind
		plan?: Plan
		reason?: SkipReason
	}[] = []
	const candidates = projects.filter((p) => mightSupportTarget(p, target))
	const total = candidates.length
	let done = 0
	onProgress?.(0, total)

	for (const project of projects) {
		const kind = getProjectContentKind(project)
		if (!kind || !isProjectInstallable(project)) {
			results.push({ project, reason: 'unsupported' })
		} else if (!mightSupportTarget(project, target)) {
			results.push({ project, kind, reason: 'incompatible' })
		}
	}

	// Bound simultaneous requests for large collections while keeping collection order.
	for (let offset = 0; offset < candidates.length; offset += 6) {
		signal.throwIfAborted()
		const batch = await Promise.all(
			candidates.slice(offset, offset + 6).map(async (project) => {
				const kind = getProjectContentKind(project)!
				try {
					const contentType = CLIENT_CONTENT.find((t) => t === kind) ?? 'mod'
					const plan = await client.labrinth.content_v3.resolve({
						project_id: project.id,
						content_type: contentType,
						target: {
							game_versions: [target.gameVersion],
							loaders:
								contentType === 'datapack'
									? ['datapack']
									: contentType === 'mod'
										? [target.loader]
										: [],
						},
						update_channel: 'release',
					})
					return { project, kind, plan }
				} catch (error) {
					if (isUnavailable(error)) return { project, kind, reason: 'incompatible' as const }
					throw error
				} finally {
					onProgress?.(++done, total)
				}
			}),
		)
		results.push(...batch)
	}

	const versionIds = [
		...new Set(
			results.flatMap(({ plan }) =>
				plan
					? [plan.primary, ...(withDependencies ? plan.dependencies : [])].map(
							(item) => item.version_id,
						)
					: [],
			),
		),
	]
	const versions = new Map<string, Version>()
	for (let offset = 0; offset < versionIds.length; offset += 100) {
		signal.throwIfAborted()
		const batch = await client.labrinth.versions_v3.getVersions(
			versionIds.slice(offset, offset + 100),
		)
		for (const version of batch) versions.set(version.id, version)
	}
	signal.throwIfAborted()

	const selected = new Map<string, ResolvedContent>()
	const directIds = new Set<string>()
	const skipped: CollectionPackSkipped[] = missingIds.map((id) => ({
		id,
		name: id,
		reason: 'unavailable',
	}))

	for (const { project, plan, reason } of results) {
		if (selected.has(project.id)) {
			directIds.add(project.id)
			continue
		}
		if (!plan) {
			skipped.push({
				id: project.id,
				name: project.name,
				reason: reason ?? 'unavailable',
				iconUrl: project.icon_url,
			})
			continue
		}

		const items = withDependencies ? [plan.primary, ...plan.dependencies] : [plan.primary]
		const metadata = items.map((item) => versions.get(item.version_id))
		const unresolved =
			withDependencies &&
			plan.skipped.some(
				({ reason: skipReason }) =>
					skipReason === 'no_compatible_version' ||
					skipReason === 'missing_version' ||
					skipReason === 'conflicting_dependency',
			)
		const invalidVersion = metadata.some(
			(version, index) =>
				!version?.files.length ||
				version.project_id !== items[index]?.project_id ||
				!version.game_versions.includes(target.gameVersion) ||
				version.environment === 'server_only' ||
				version.environment === 'dedicated_server_only' ||
				(index > 0 &&
					!versionMatchesCompatibilityTarget(version, target) &&
					!version.loaders.some((l) => UNIVERSAL_LOADERS.includes(l))),
		)
		if (unresolved || invalidVersion) {
			skipped.push({
				id: project.id,
				name: project.name,
				reason: withDependencies ? 'dependency' : 'incompatible',
				iconUrl: project.icon_url,
			})
			continue
		}

		const candidate = new Map(selected)
		const versionConflict = items.some(
			(item) =>
				candidate.has(item.project_id) &&
				candidate.get(item.project_id)?.version_id !== item.version_id,
		)
		for (const item of items) candidate.set(item.project_id, item)
		if (
			versionConflict ||
			hasConflict([...candidate.values()].map((item) => versions.get(item.version_id)!))
		) {
			skipped.push({
				id: project.id,
				name: project.name,
				reason: 'conflict',
				iconUrl: project.icon_url,
			})
			continue
		}
		for (const item of items) {
			if (!selected.has(item.project_id)) selected.set(item.project_id, item)
		}
		directIds.add(project.id)
	}

	const projectsById = new Map<string, CollectionProjectInput>(
		projects.map((project) => [project.id, project]),
	)

	// Fetch metadata (icons + titles) for resolved dependencies not already in the collection
	const missingDepProjectIds = [...selected.keys()].filter((id) => !projectsById.has(id))
	if (missingDepProjectIds.length > 0) {
		try {
			const depProjects = await client.labrinth.projects_v3.getMultiple(missingDepProjectIds)
			for (const dep of depProjects) projectsById.set(dep.id, dep)
		} catch {
			// Fall back to version name if bulk project metadata fails
		}
	}

	const included: CollectionPackEntry[] = []
	for (const [projectId, content] of selected) {
		const version = versions.get(content.version_id)!
		const project = projectsById.get(projectId)
		const isDirect = directIds.has(projectId)
		const kind = (project && getProjectContentKind(project)) || 'mod'
		included.push({
			id: projectId,
			name: project?.name ?? version.name,
			version: version.version_number,
			kind,
			iconUrl: project?.icon_url ?? null,
			dependency: !isDirect,
			content: isDirect ? { ...content, dependent_on_version_id: null } : content,
		})
	}

	// Keep collection projects first, followed by auto-added dependencies
	included.sort((a, b) => Number(a.dependency) - Number(b.dependency))

	return {
		included,
		skipped: skipped.filter(({ id }) => !selected.has(id)),
	}
}
