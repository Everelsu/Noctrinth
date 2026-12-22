import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'

export interface RawDep {
	project_id: string
	version_id?: string
	dependency_type: 'required' | 'optional' | 'incompatible' | 'embedded'
}

export interface EnrichedDep extends RawDep {
	project: Labrinth.Projects.v3.Project | null
}

export interface DependencyTree {
	roots: EnrichedDep[]
	childrenByProjectId: Map<string, EnrichedDep[]>
}

const MAX_BATCH_IDS = 100
const MAX_TREE_DEPTH = 4

function chunkIds(ids: string[]): string[][] {
	const batches: string[][] = []
	for (let i = 0; i < ids.length; i += MAX_BATCH_IDS) {
		batches.push(ids.slice(i, i + MAX_BATCH_IDS))
	}
	return batches
}

export function isGraphDependency(dependency: RawDep): boolean {
	return (
		dependency.dependency_type === 'required' ||
		dependency.dependency_type === 'optional' ||
		dependency.dependency_type === 'embedded'
	)
}

export function normalizeDeps(dependencies: Labrinth.Versions.v3.Dependency[]): RawDep[] {
	return dependencies.flatMap((dependency) =>
		'project_id' in dependency && dependency.project_id
			? [
					{
						project_id: dependency.project_id,
						version_id: 'version_id' in dependency ? dependency.version_id : undefined,
						dependency_type: dependency.dependency_type,
					},
				]
			: [],
	)
}

export function indexProjectsById(
	projects: Labrinth.Projects.v3.Project[],
): Map<string, Labrinth.Projects.v3.Project> {
	return new Map(projects.map((project) => [project.id, project]))
}

export function buildEnrichedDeps(
	rawDeps: RawDep[],
	projectsById: ReadonlyMap<string, Labrinth.Projects.v3.Project>,
): EnrichedDep[] {
	return rawDeps.filter(isGraphDependency).map((d) => ({
		...d,
		project: projectsById.get(d.project_id) ?? null,
	}))
}

async function fetchProjects(
	client: AbstractModrinthClient,
	ids: string[],
): Promise<Labrinth.Projects.v3.Project[]> {
	const uniqueIds = [...new Set(ids)]
	const projects: Labrinth.Projects.v3.Project[] = []
	for (const batch of chunkIds(uniqueIds)) {
		projects.push(...(await client.labrinth.projects_v3.getMultiple(batch)))
	}

	const found = new Set(projects.map((project) => project.id))
	const fallbacks = await Promise.allSettled(
		uniqueIds.filter((id) => !found.has(id)).map((id) => client.labrinth.projects_v3.get(id)),
	)
	for (const result of fallbacks) {
		if (result.status === 'fulfilled') projects.push(result.value)
	}
	return projects
}

async function fetchVersions(
	client: AbstractModrinthClient,
	ids: string[],
): Promise<Labrinth.Versions.v3.Version[]> {
	const versions: Labrinth.Versions.v3.Version[] = []
	for (const batch of chunkIds([...new Set(ids)])) {
		versions.push(...(await client.labrinth.versions_v3.getVersions(batch)))
	}
	return versions
}

export async function fetchDependencyGraphRoot(
	client: AbstractModrinthClient,
	projectIdOrSlug: string,
	versionId?: string,
): Promise<{ project: Labrinth.Projects.v3.Project; dependencies: RawDep[] }> {
	const [project, version] = await Promise.all([
		client.labrinth.projects_v3.get(projectIdOrSlug),
		versionId
			? client.labrinth.versions_v3.getVersion(versionId)
			: client.labrinth.versions_v3
					.getProjectVersions(projectIdOrSlug, {
						limit: 1,
						include_changelog: false,
						apiVersion: 3,
					})
					.then((versions) => versions[0]),
	])

	return { project, dependencies: normalizeDeps(version?.dependencies ?? []) }
}

export async function fetchDependencyGraphLayer(
	client: AbstractModrinthClient,
	dependencies: RawDep[],
): Promise<{
	projects: Labrinth.Projects.v3.Project[]
	dependenciesByProjectId: Map<string, RawDep[]>
}> {
	if (dependencies.length === 0) return { projects: [], dependenciesByProjectId: new Map() }

	const projects = await fetchProjects(client, [
		...new Set(dependencies.map((dependency) => dependency.project_id)),
	])
	const versionIdsByProjectId = new Map<string, string>()
	for (const dependency of dependencies) {
		if (dependency.version_id && !versionIdsByProjectId.has(dependency.project_id)) {
			versionIdsByProjectId.set(dependency.project_id, dependency.version_id)
		}
	}

	const versions = await fetchVersions(
		client,
		projects.flatMap((project) => {
			const versionId = versionIdsByProjectId.get(project.id) ?? project.versions.at(-1)
			return versionId ? [versionId] : []
		}),
	)
	const versionsByProjectId = new Map(versions.map((version) => [version.project_id, version]))

	return {
		projects,
		dependenciesByProjectId: new Map(
			projects.map((project) => [
				project.id,
				normalizeDeps(versionsByProjectId.get(project.id)?.dependencies ?? []),
			]),
		),
	}
}

export async function fetchDependencyTree(
	client: AbstractModrinthClient,
	projectIdOrSlug: string,
	versionId?: string,
): Promise<DependencyTree> {
	const { dependencies } = await fetchDependencyGraphRoot(client, projectIdOrSlug, versionId)
	const rootDeps = dependencies.filter(isGraphDependency)

	const projectsById = new Map<string, Labrinth.Projects.v3.Project>()
	const rawChildrenByProjectId = new Map<string, RawDep[]>()
	let frontier = rootDeps

	for (let depth = 0; depth < MAX_TREE_DEPTH && frontier.length > 0; depth++) {
		const toExpand = frontier.filter((dep) => !rawChildrenByProjectId.has(dep.project_id))
		const { projects, dependenciesByProjectId } = await fetchDependencyGraphLayer(client, toExpand)

		frontier = []
		for (const project of projects) {
			projectsById.set(project.id, project)
			const children = (dependenciesByProjectId.get(project.id) ?? []).filter(isGraphDependency)
			rawChildrenByProjectId.set(project.id, children)
			frontier.push(...children)
		}
	}

	const unknownIds = frontier.map((dep) => dep.project_id).filter((id) => !projectsById.has(id))
	if (unknownIds.length > 0) {
		for (const project of await fetchProjects(client, unknownIds)) {
			projectsById.set(project.id, project)
		}
	}

	return {
		roots: buildEnrichedDeps(rootDeps, projectsById),
		childrenByProjectId: new Map(
			[...rawChildrenByProjectId].map(([id, children]) => [
				id,
				buildEnrichedDeps(children, projectsById),
			]),
		),
	}
}
