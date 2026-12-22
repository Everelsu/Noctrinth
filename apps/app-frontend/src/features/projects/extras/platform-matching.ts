import { proxiedFetch } from '@/helpers/proxy-fetch'

export type ExternalPlatform = 'modrinth' | 'curseforge' | 'hangar' | 'spigot' | 'smithed'

export interface PlatformMatch {
	platform: ExternalPlatform
	name: string
	url: string
	downloads?: number
	curseforgeId?: number
	modrinthId?: string
}

export interface MatchableProject {
	name: string
	slug: string
	projectType: string
	authors: string[]
	currentPlatform?: 'modrinth' | 'curseforge'
}

interface MatchCandidate<T> {
	item: T
	name: string
	slug?: string
	authors: string[]
}

function normalizeName(name: string): string {
	return name.toLowerCase().replace(/[^a-z0-9]/g, '')
}

function nameMatch(
	project: MatchableProject,
	candidate: { name: string; slug?: string },
): 'exact' | 'prefix' | null {
	const name = normalizeName(project.name)
	if (!name) return null

	const candidateName = normalizeName(candidate.name)
	const sameSlug = !!candidate.slug && normalizeName(candidate.slug) === normalizeName(project.slug)
	if (candidateName === name || sameSlug) return 'exact'
	return candidateName.startsWith(name) ? 'prefix' : null
}

function normalizePerson(name: string): string {
	return name
		.toLowerCase()
		.replace(/l/g, 'i')
		.replace(/[^a-z]/g, '')
}

function samePerson(a: string, b: string): boolean {
	const x = normalizePerson(a)
	const y = normalizePerson(b)
	if (x.length < 3 || y.length < 3) return false
	if (x === y) return true

	const [shorter, longer] = x.length < y.length ? [x, y] : [y, x]
	return shorter.length >= 4 && longer.includes(shorter)
}

function matchProject<T>(project: MatchableProject, candidates: MatchCandidate<T>[]): T | null {
	const matches = candidates.flatMap((candidate) => {
		const match = nameMatch(project, candidate)
		const sameAuthor = candidate.authors.some((author) =>
			project.authors.some((projectAuthor) => samePerson(author, projectAuthor)),
		)
		return match && sameAuthor ? [{ item: candidate.item, exact: match === 'exact' }] : []
	})

	return (matches.find((match) => match.exact) ?? matches[0])?.item ?? null
}

interface CurseToolsMod {
	id: number
	name: string
	slug: string
	downloadCount?: number
	authors?: { name: string }[]
	links?: { websiteUrl?: string }
}

async function findCurseForgeProject(project: MatchableProject): Promise<PlatformMatch | null> {
	const slugUrl = `https://api.curse.tools/v1/cf/mods/search?gameId=432&slug=${encodeURIComponent(project.slug)}`
	const nameUrl = `https://api.curse.tools/v1/cf/mods/search?gameId=432&searchFilter=${encodeURIComponent(project.name)}&pageSize=25&sortField=2&sortOrder=desc`

	const [bySlug, byName] = await Promise.allSettled([
		proxiedFetch(slugUrl).then(async (r) =>
			r.ok ? (((await r.json()) as { data?: CurseToolsMod[] }).data ?? []) : [],
		),
		proxiedFetch(nameUrl).then(async (r) =>
			r.ok ? (((await r.json()) as { data?: CurseToolsMod[] }).data ?? []) : [],
		),
	])

	const mods = [bySlug, byName].flatMap((r) => (r.status === 'fulfilled' ? r.value : []))
	const match = matchProject(
		project,
		mods.map((mod) => ({
			item: mod,
			name: mod.name,
			slug: mod.slug,
			authors: (mod.authors ?? []).map((a) => a.name),
		})),
	)
	if (!match) return null

	return {
		platform: 'curseforge',
		name: match.name,
		url: match.links?.websiteUrl ?? `https://www.curseforge.com/minecraft/mc-mods/${match.slug}`,
		downloads: match.downloadCount,
		curseforgeId: match.id,
	}
}

interface HangarProject {
	name: string
	namespace: { owner: string; slug: string }
	memberNames?: string[]
	stats?: { downloads?: number }
}

async function findHangarProject(project: MatchableProject): Promise<PlatformMatch | null> {
	const res = await proxiedFetch(
		`https://hangar.papermc.io/api/v1/projects?q=${encodeURIComponent(project.name)}&limit=25`,
	)
	if (!res.ok) return null
	const data = (await res.json()) as { result?: HangarProject[] }
	const match = matchProject(
		project,
		(data.result ?? []).map((candidate) => ({
			item: candidate,
			name: candidate.name,
			slug: candidate.namespace.slug,
			authors: [candidate.namespace.owner, ...(candidate.memberNames ?? [])],
		})),
	)
	if (!match) return null
	const { owner, slug } = match.namespace
	return {
		platform: 'hangar',
		name: match.name,
		url: `https://hangar.papermc.io/${owner}/${slug}`,
		downloads: match.stats?.downloads,
	}
}

interface SpigetResource {
	id: number
	name: string
	downloads?: number
	contributors?: string
	author?: { id: number }
}

function spigotContributors(resource: SpigetResource): string[] {
	return (resource.contributors ?? '')
		.split(',')
		.filter((entry) => !entry.includes('://'))
		.flatMap((entry) => entry.split(/[/&]/))
		.map((token) => token.trim())
		.filter((token) => /^\w+$/.test(token))
}

async function findSpigotProject(project: MatchableProject): Promise<PlatformMatch | null> {
	const res = await proxiedFetch(
		`https://api.spiget.org/v2/search/resources/${encodeURIComponent(project.name)}?field=name&size=25&sort=-downloads`,
	)
	if (!res.ok) return null
	const resources = (await res.json()) as SpigetResource[]
	const nameMatched = resources.filter((resource) => nameMatch(project, resource))
	const candidates = await Promise.all(
		nameMatched.slice(0, 6).map(async (resource) => {
			let authorName = ''
			if (resource.author?.id) {
				const authorRes = await proxiedFetch(
					`https://api.spiget.org/v2/authors/${resource.author.id}`,
				).catch(() => null)
				if (authorRes?.ok) {
					authorName = ((await authorRes.json()) as { name?: string }).name ?? ''
				}
			}
			return {
				item: resource,
				name: resource.name,
				authors: [authorName, ...spigotContributors(resource)],
			}
		}),
	)
	const match = matchProject(project, candidates)
	if (!match) return null
	return {
		platform: 'spigot',
		name: match.name,
		url: `https://www.spigotmc.org/resources/${match.id}/`,
		downloads: match.downloads,
	}
}

interface SmithedPack {
	id: string
	data: { id: string; display: { name: string; hidden?: boolean } }
	meta: { owner: string; contributors?: string[]; stats?: { downloads?: { total?: number } } }
}

async function findSmithedProject(project: MatchableProject): Promise<PlatformMatch | null> {
	const params = new URLSearchParams({
		search: project.name,
		limit: '25',
		sort: 'downloads',
	})
	for (const scope of [
		'data.id',
		'data.display.name',
		'data.display.hidden',
		'meta.owner',
		'meta.contributors',
		'meta.stats.downloads.total',
	]) {
		params.append('scope', scope)
	}
	const res = await proxiedFetch(`https://api.smithed.dev/v2/packs?${params}`)
	if (!res.ok) return null
	const packs = (await res.json()) as SmithedPack[]
	const filtered = packs
		.filter((pack) => !pack.data?.display?.hidden)
		.map((pack) => ({ pack, name: pack.data.display.name, slug: pack.data.id.trim() }))
		.filter((candidate) => nameMatch(project, candidate))

	const candidates = await Promise.all(
		filtered.slice(0, 6).map(async ({ pack, name, slug }) => {
			const ids = [...new Set([pack.meta.owner, ...(pack.meta.contributors ?? [])])]
			const authors = (
				await Promise.all(
					ids.map(async (id) => {
						const userRes = await proxiedFetch(
							`https://api.smithed.dev/v2/users/${encodeURIComponent(id)}`,
						).catch(() => null)
						if (!userRes?.ok) return []
						const u = (await userRes.json()) as { displayName?: string; cleanName?: string }
						return [u.displayName ?? '', u.cleanName ?? ''].filter(Boolean)
					}),
				)
			).flat()
			return { item: pack, name, slug, authors }
		}),
	)

	const match = matchProject(project, candidates)
	if (!match) return null
	return {
		platform: 'smithed',
		name: match.data.display.name,
		url: `https://smithed.net/packs/${encodeURIComponent(match.data.id)}`,
		downloads: match.meta.stats?.downloads?.total,
	}
}

interface ModrinthSearchHit {
	project_id: string
	slug: string
	title: string
	author: string
	downloads: number
	project_type: string
}

async function findModrinthProject(project: MatchableProject): Promise<PlatformMatch | null> {
	const res = await proxiedFetch(
		`https://api.modrinth.com/v2/search?query=${encodeURIComponent(project.name)}&limit=25&index=downloads`,
	)
	if (!res.ok) return null
	const data = (await res.json()) as { hits?: ModrinthSearchHit[] }
	const match = matchProject(
		project,
		(data.hits ?? []).map((hit) => ({
			item: hit,
			name: hit.title,
			slug: hit.slug,
			authors: hit.author ? [hit.author] : [],
		})),
	)
	if (!match) return null
	return {
		platform: 'modrinth',
		name: match.title,
		url: `https://modrinth.com/${match.project_type}/${match.slug}`,
		downloads: match.downloads,
		modrinthId: match.slug || match.project_id,
	}
}

export async function findOtherPlatforms(project: MatchableProject): Promise<PlatformMatch[]> {
	if (!project.authors.length) return []

	const lookups: Promise<PlatformMatch | null>[] = []
	if (project.currentPlatform === 'curseforge') {
		lookups.push(findModrinthProject(project))
	} else {
		lookups.push(findCurseForgeProject(project))
	}
	if (project.projectType === 'plugin' || project.projectType === 'mod') {
		lookups.push(findHangarProject(project), findSpigotProject(project))
	}
	if (project.projectType === 'datapack' || project.projectType === 'mod') {
		lookups.push(findSmithedProject(project))
	}

	const results = await Promise.allSettled(lookups)
	return results.flatMap((r) => (r.status === 'fulfilled' && r.value ? [r.value] : []))
}
