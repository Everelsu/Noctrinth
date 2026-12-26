import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'

import {
	curseforgeGetFiles,
	curseforgeGetVersion,
	type CurseforgeVersion,
} from '@/helpers/curseforge'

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

const MAX_CF_TREE_DEPTH = 3
const MAX_CF_CONCURRENCY = 6

function curseforgeDepToProject(
	dep: CurseforgeVersion['dependencies'][number],
): Labrinth.Projects.v3.Project {
	return {
		id: dep.project_id,
		slug: dep.slug ?? dep.project_id,
		name: dep.name ?? dep.project_id,
		icon_url: dep.icon_url ?? undefined,
		project_type: dep.project_type,
		versions: [],
	} as unknown as Labrinth.Projects.v3.Project
}

async function fetchCurseforgeVersionDeps(
	projectId: string,
	versionId?: string,
): Promise<{ dependencies: RawDep[]; projectsById: Map<string, Labrinth.Projects.v3.Project> }> {
	let targetFileId = versionId
	if (!targetFileId) {
		const files = await curseforgeGetFiles(projectId)
		targetFileId = files[0]?.id
	}
	if (!targetFileId) {
		return { dependencies: [], projectsById: new Map() }
	}

	const version = await curseforgeGetVersion(projectId, targetFileId)
	const projectsById = new Map<string, Labrinth.Projects.v3.Project>()
	const dependencies: RawDep[] = []

	for (const dep of version.dependencies ?? []) {
		if (!dep.project_id) continue
		dependencies.push({
			project_id: dep.project_id,
			dependency_type: dep.dependency_type,
		})
		if (!projectsById.has(dep.project_id)) {
			projectsById.set(dep.project_id, curseforgeDepToProject(dep))
		}
	}

	return { dependencies, projectsById }
}

async function mapWithConcurrency<T, R>(
	items: T[],
	limit: number,
	worker: (item: T) => Promise<R>,
): Promise<PromiseSettledResult<R>[]> {
	const results: PromiseSettledResult<R>[] = new Array(items.length)
	let cursor = 0
	const runners = Array.from({ length: Math.min(limit, items.length) }, async () => {
		while (cursor < items.length) {
			const index = cursor++
			try {
				results[index] = { status: 'fulfilled', value: await worker(items[index]!) }
			} catch (reason) {
				results[index] = { status: 'rejected', reason }
			}
		}
	})
	await Promise.all(runners)
	return results
}

export async function fetchCurseforgeDependencyGraphRoot(
	projectId: string,
	projectName: string,
	projectIcon: string | null | undefined,
	versionId?: string,
): Promise<{
	project: Labrinth.Projects.v3.Project
	dependencies: RawDep[]
	knownProjectsById: Map<string, Labrinth.Projects.v3.Project>
}> {
	const { dependencies, projectsById } = await fetchCurseforgeVersionDeps(projectId, versionId)
	const rootProject = {
		id: projectId,
		slug: projectId,
		name: projectName || projectId,
		icon_url: projectIcon ?? undefined,
		versions: [],
	} as unknown as Labrinth.Projects.v3.Project

	return { project: rootProject, dependencies, knownProjectsById: projectsById }
}

export async function fetchCurseforgeDependencyGraphLayer(
	dependencies: RawDep[],
	knownProjectsById: ReadonlyMap<string, Labrinth.Projects.v3.Project>,
): Promise<{
	projects: Labrinth.Projects.v3.Project[]
	dependenciesByProjectId: Map<string, RawDep[]>
	discoveredProjectsById: Map<string, Labrinth.Projects.v3.Project>
}> {
	const uniqueIds = [...new Set(dependencies.map((dep) => dep.project_id))]
	if (uniqueIds.length === 0) {
		return {
			projects: [],
			dependenciesByProjectId: new Map(),
			discoveredProjectsById: new Map(),
		}
	}

	const settled = await mapWithConcurrency(uniqueIds, MAX_CF_CONCURRENCY, async (id) => ({
		id,
		result: await fetchCurseforgeVersionDeps(id),
	}))

	const projects: Labrinth.Projects.v3.Project[] = []
	const dependenciesByProjectId = new Map<string, RawDep[]>()
	const discoveredProjectsById = new Map<string, Labrinth.Projects.v3.Project>()

	for (let i = 0; i < uniqueIds.length; i++) {
		const id = uniqueIds[i]!
		const known = knownProjectsById.get(id)
		const project =
			known ??
			({
				id,
				slug: id,
				name: id,
				versions: [],
			} as unknown as Labrinth.Projects.v3.Project)
		projects.push(project)

		const outcome = settled[i]
		if (outcome?.status === 'fulfilled') {
			dependenciesByProjectId.set(id, outcome.value.result.dependencies)
			for (const [depId, depProject] of outcome.value.result.projectsById) {
				if (!discoveredProjectsById.has(depId)) {
					discoveredProjectsById.set(depId, depProject)
				}
			}
		} else {
			dependenciesByProjectId.set(id, [])
		}
	}

	return { projects, dependenciesByProjectId, discoveredProjectsById }
}

export async function fetchCurseforgeDependencyTree(
	projectId: string,
	versionId?: string,
): Promise<DependencyTree> {
	const { dependencies, projectsById } = await fetchCurseforgeVersionDeps(projectId, versionId)
	const rootDeps = dependencies.filter(isGraphDependency)

	const rawChildrenByProjectId = new Map<string, RawDep[]>()
	let frontier = rootDeps

	for (let depth = 0; depth < MAX_CF_TREE_DEPTH && frontier.length > 0; depth++) {
		const toExpand = frontier.filter((dep) => !rawChildrenByProjectId.has(dep.project_id))
		if (toExpand.length === 0) break

		const { projects, dependenciesByProjectId, discoveredProjectsById } =
			await fetchCurseforgeDependencyGraphLayer(toExpand, projectsById)

		for (const [id, project] of discoveredProjectsById) {
			if (!projectsById.has(id)) {
				projectsById.set(id, project)
			}
		}

		frontier = []
		for (const project of projects) {
			if (!projectsById.has(project.id)) {
				projectsById.set(project.id, project)
			}
			const children = (dependenciesByProjectId.get(project.id) ?? []).filter(isGraphDependency)
			rawChildrenByProjectId.set(project.id, children)
			frontier.push(...children)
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
