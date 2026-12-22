import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import { ModrinthApiError } from '@modrinth/api-client'
import { versionMatchesCompatibilityTarget } from '@modrinth/ui'

export type Dependency = Labrinth.Versions.v3.Dependency
export type GraphVersion = Labrinth.Versions.v3.Version & {
	project_types?: Labrinth.Projects.v3.ProjectType[]
}

export function dependencyVersionOptions(client: AbstractModrinthClient, id: string) {
	return {
		queryKey: ['projects', 'version', 'v3', id] as const,
		queryFn: async (): Promise<GraphVersion | null> => {
			try {
				return await client.labrinth.versions_v3.getVersion(id)
			} catch (error) {
				if (error instanceof ModrinthApiError && [403, 404].includes(error.statusCode ?? 0)) {
					return null
				}
				throw error
			}
		},
		staleTime: 60_000,
		retry: false,
	}
}

export function dependencyProjectVersionsOptions(
	client: AbstractModrinthClient,
	projectId: string,
	gameVersions: readonly string[],
) {
	return {
		queryKey: ['projects', 'version-list', 'v3', projectId, gameVersions] as const,
		queryFn: async (): Promise<GraphVersion[]> => {
			try {
				return await client.labrinth.versions_v3.getProjectVersions(projectId, {
					apiVersion: 3,
					game_versions: [...gameVersions],
					include_changelog: false,
				})
			} catch (error) {
				if (error instanceof ModrinthApiError && [403, 404].includes(error.statusCode ?? 0)) {
					return []
				}
				throw error
			}
		},
		staleTime: 60_000,
		retry: false,
	}
}

export function dependencyMetadataOptions(
	client: AbstractModrinthClient,
	dependencies: readonly Dependency[],
) {
	const ids = [
		...new Set(dependencies.flatMap(({ project_id }) => (project_id ? [project_id] : []))),
	].sort()
	const versionIds = [
		...new Set(dependencies.flatMap(({ version_id }) => (version_id ? [version_id] : []))),
	].sort()
	return {
		queryKey: ['projects', 'dependency-labels', ids, versionIds] as const,
		queryFn: async ({ signal }: { signal: AbortSignal }) => {
			const versions = versionIds.length
				? await client.labrinth.versions_v3.getVersions(versionIds)
				: []
			signal.throwIfAborted()
			const projectIds = [...new Set([...ids, ...versions.map(({ project_id }) => project_id)])]
			const projects = projectIds.length
				? await client.labrinth.projects_v3.getMultiple(projectIds)
				: []
			return {
				versions: new Map(versions.map((version) => [version.id, version])),
				projects: new Map(projects.map((project) => [project.id, project])),
			}
		},
		staleTime: 60_000,
		retry: false,
	}
}

export function dependencyGameVersions(
	root: GraphVersion | undefined,
	parent: GraphVersion | undefined,
) {
	const rootGames = root?.game_versions ?? []
	const parentGames = parent?.game_versions ?? []
	if (!rootGames.length) return [...new Set(parentGames)].sort()
	if (!parentGames.length) return [...new Set(rootGames)].sort()
	return [...new Set(parentGames.filter((version) => rootGames.includes(version)))].sort()
}

const modLoaders = new Set(['fabric', 'forge', 'neoforge', 'neo', 'quilt', 'liteloader', 'rift'])

export function compatibleDependencyVersions(
	versions: readonly GraphVersion[],
	gameVersions: readonly string[],
	parent: GraphVersion | undefined,
	root: GraphVersion | undefined,
) {
	const loadersFor = (version: GraphVersion | undefined) =>
		(version?.mrpack_loaders?.length ? version.mrpack_loaders : (version?.loaders ?? [])).filter(
			(loader) => modLoaders.has(loader.toLowerCase()),
		)
	const parentLoaders = loadersFor(parent)
	const loaders = parentLoaders.length ? parentLoaders : loadersFor(root)
	return versions.filter((version) => {
		const games = version.game_versions ?? []
		if (gameVersions.length && !games.some((game) => gameVersions.includes(game))) return false
		const projectType = version.project_types?.find(
			(type) => type === 'datapack' || type === 'resourcepack' || type === 'shader',
		)
		if (projectType || !loaders.length) return true
		return games.some(
			(gameVersion) =>
				(!gameVersions.length || gameVersions.includes(gameVersion)) &&
				loaders.some((loader) =>
					versionMatchesCompatibilityTarget(version, { loader, gameVersion }),
				),
		)
	})
}

export function mostRelevantDependencyVersion(versions: readonly GraphVersion[]) {
	const byDate = [...versions].sort(
		(a, b) => Date.parse(b.date_published) - Date.parse(a.date_published),
	)
	return byDate.find(({ version_type }) => version_type === 'release') ?? byDate[0]
}
