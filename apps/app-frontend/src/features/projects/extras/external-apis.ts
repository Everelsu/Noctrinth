import { proxiedFetch } from '@/helpers/proxy-fetch'

export type RepositoryPlatform = 'github' | 'gitlab' | 'codeberg' | 'bitbucket'

export interface RepositoryInfo {
	platform: RepositoryPlatform
	repo: string
	repoUrl: string
}

export interface RepositoryLinks {
	stars?: string
	issues?: string
	prs?: string
	forks?: string
}

export interface RepositoryStats {
	stars?: number
	issues?: number
	prs?: number
	forks?: number
}

export interface DiscordInviteData {
	name: string
	description: string | null
	iconUrl: string | null
	approximate_member_count: number
	approximate_presence_count: number
	partnered: boolean
}

export type ModgradeSecurity = 'passed' | 'partly_checked' | 'warning' | 'malware' | 'not_checked'

export interface ModgradeProject {
	url: string
	security: ModgradeSecurity
	malware_platforms: string[] | null
	malware_confirmed: boolean | null
	malware_scope: 'some_files' | 'project' | null
	coverage: {
		latest_files: number
		checked: number
		code_read: number
		read_in_part: number
		cannot_check: number
	} | null
	reasons: string[] | null
	checked_at: string | null
}

export interface ModgradeResult {
	project: ModgradeProject
	malwareOnModrinth: boolean
}

const REPO_HOSTS: Record<RepositoryPlatform, string> = {
	github: 'github.com',
	gitlab: 'gitlab.com',
	codeberg: 'codeberg.org',
	bitbucket: 'bitbucket.org',
}

const SEGMENT = /^[A-Za-z0-9_.-]+$/

function parseUrl(raw: string): URL | null {
	try {
		return new URL(raw)
	} catch {
		return null
	}
}

export function detectRepository(sourceUrl?: string | null): RepositoryInfo | null {
	if (!sourceUrl) return null
	const url = parseUrl(sourceUrl)
	if (!url) return null

	const host = url.hostname.replace(/^www\./, '')
	const platform = (Object.keys(REPO_HOSTS) as RepositoryPlatform[]).find(
		(p) => REPO_HOSTS[p] === host,
	)
	if (!platform) return null

	const segments = url.pathname.split('/').filter(Boolean)
	let pathSegments = segments
	if (platform === 'gitlab') {
		const dashIndex = segments.indexOf('-')
		if (dashIndex !== -1) pathSegments = segments.slice(0, dashIndex)
	} else {
		pathSegments = segments.slice(0, 2)
	}

	if (pathSegments.length < 2 || !pathSegments.every((s) => SEGMENT.test(s))) return null
	const repo = pathSegments.join('/').replace(/\.git$/, '')

	return { platform, repo, repoUrl: `https://${host}/${repo}` }
}

export function getRepositoryLinks(platform: RepositoryPlatform, repoUrl: string): RepositoryLinks {
	switch (platform) {
		case 'github':
			return {
				stars: `${repoUrl}/stargazers`,
				issues: `${repoUrl}/issues`,
				prs: `${repoUrl}/pulls`,
				forks: `${repoUrl}/network/members`,
			}
		case 'gitlab':
			return {
				stars: `${repoUrl}/-/starrers`,
				issues: `${repoUrl}/-/issues`,
				prs: `${repoUrl}/-/merge_requests`,
				forks: `${repoUrl}/-/forks`,
			}
		case 'codeberg':
			return {
				stars: `${repoUrl}/stars`,
				issues: `${repoUrl}/issues`,
				prs: `${repoUrl}/pulls`,
				forks: `${repoUrl}/forks`,
			}
		case 'bitbucket':
			return {
				issues: `${repoUrl}/issues`,
				prs: `${repoUrl}/pull-requests/`,
			}
	}
}

async function fetchGitHubStats(repo: string): Promise<RepositoryStats> {
	const [repoRes, prRes] = await Promise.all([
		proxiedFetch(`https://api.github.com/repos/${repo}`),
		proxiedFetch(`https://api.github.com/repos/${repo}/pulls?state=open&per_page=1`),
	])

	if (!repoRes.ok) {
		const body = (await repoRes.json().catch(() => null)) as { message?: string } | null
		throw new Error(body?.message ?? repoRes.statusText)
	}
	const repoData = (await repoRes.json()) as {
		stargazers_count: number
		forks_count: number
		open_issues_count: number
	}

	let prCount = 0
	if (prRes.ok) {
		const prData = (await prRes.json()) as unknown[]
		const link = prRes.headers.get('link')
		const lastPage = link?.match(/[?&]page=(\d+)>; rel="last"/)
		prCount = lastPage?.[1] ? parseInt(lastPage[1], 10) : prData.length
	}

	return {
		stars: repoData.stargazers_count,
		forks: repoData.forks_count,
		prs: prCount,
		issues: Math.max(0, repoData.open_issues_count - prCount),
	}
}

async function fetchGitLabStats(repo: string): Promise<RepositoryStats> {
	const id = encodeURIComponent(repo)
	const [projectRes, mrRes, issueRes] = await Promise.all([
		proxiedFetch(`https://gitlab.com/api/v4/projects/${id}`),
		proxiedFetch(`https://gitlab.com/api/v4/projects/${id}/merge_requests?state=opened&per_page=1`),
		proxiedFetch(`https://gitlab.com/api/v4/projects/${id}/issues?state=opened&per_page=1`),
	])

	if (!projectRes.ok) {
		const body = (await projectRes.json().catch(() => null)) as { message?: string } | null
		throw new Error(body?.message ?? projectRes.statusText)
	}
	const project = (await projectRes.json()) as { star_count: number; forks_count: number }

	const mrTotal = mrRes.headers.get('x-total')
	const issueTotal = issueRes.headers.get('x-total')

	return {
		stars: project.star_count,
		forks: project.forks_count,
		prs: mrTotal ? parseInt(mrTotal, 10) : undefined,
		issues: issueTotal ? parseInt(issueTotal, 10) : undefined,
	}
}

async function fetchCodebergStats(repo: string): Promise<RepositoryStats> {
	const res = await proxiedFetch(`https://codeberg.org/api/v1/repos/${repo}`)
	if (!res.ok) {
		const body = (await res.json().catch(() => null)) as { message?: string } | null
		throw new Error(body?.message ?? res.statusText)
	}
	const data = (await res.json()) as {
		stars_count: number
		forks_count: number
		open_issues_count: number
		open_pr_counter: number
	}

	return {
		stars: data.stars_count,
		forks: data.forks_count,
		issues: data.open_issues_count,
		prs: data.open_pr_counter,
	}
}

async function fetchBitbucketStats(repo: string): Promise<RepositoryStats> {
	const [prRes, issueRes] = await Promise.all([
		proxiedFetch(
			`https://api.bitbucket.org/2.0/repositories/${repo}/pullrequests?state=OPEN&pagelen=1`,
		),
		proxiedFetch(
			`https://api.bitbucket.org/2.0/repositories/${repo}/issues?q=state%3D%22new%22+OR+state%3D%22open%22&pagelen=1`,
		),
	])

	const prs = prRes.ok ? ((await prRes.json()) as { size?: number }).size : undefined
	const issues = issueRes.ok ? ((await issueRes.json()) as { size?: number }).size : undefined
	if (prs === undefined && issues === undefined) {
		throw new Error('Failed to fetch Bitbucket stats')
	}
	return { prs, issues }
}

export function fetchRepositoryStats(info: RepositoryInfo): Promise<RepositoryStats> {
	switch (info.platform) {
		case 'github':
			return fetchGitHubStats(info.repo)
		case 'gitlab':
			return fetchGitLabStats(info.repo)
		case 'codeberg':
			return fetchCodebergStats(info.repo)
		case 'bitbucket':
			return fetchBitbucketStats(info.repo)
	}
}

export function extractDiscordInviteCode(discordUrl?: string | null): string | null {
	if (!discordUrl) return null
	return discordUrl.match(/discord\.(?:gg|com\/invite)\/([A-Za-z0-9-]+)/)?.[1] ?? null
}

export async function fetchDiscordInvite(code: string): Promise<DiscordInviteData> {
	const res = await proxiedFetch(`https://discord.com/api/v9/invites/${code}?with_counts=true`)
	if (!res.ok) {
		const body = (await res.json().catch(() => null)) as { message?: string } | null
		throw new Error(body?.message ?? res.statusText)
	}

	const data = (await res.json()) as {
		approximate_member_count: number
		approximate_presence_count: number
		guild: {
			id: string
			name: string
			description: string | null
			icon: string | null
			features: string[]
		}
	}
	const { guild } = data
	const features = guild?.features ?? []

	return {
		name: guild.name,
		description: guild.description ?? null,
		iconUrl: guild.icon
			? `https://cdn.discordapp.com/icons/${guild.id}/${guild.icon}.webp?size=64`
			: null,
		approximate_member_count: data.approximate_member_count ?? 0,
		approximate_presence_count: data.approximate_presence_count ?? 0,
		partnered: features.includes('PARTNERED'),
	}
}

export async function fetchModgradeProject(slug: string): Promise<ModgradeResult | null> {
	const res = await proxiedFetch(
		`https://modgrade.com/api/v1/projects?modrinth_slug=${encodeURIComponent(slug)}`,
	)
	if (!res.ok) {
		const body = (await res.json().catch(() => null)) as { error?: string } | null
		throw new Error(body?.error ?? res.statusText)
	}
	const { results } = (await res.json()) as {
		results: {
			found: boolean
			project: ModgradeProject | null
			malware_on_this_platform: boolean | null
		}[]
	}
	const result = results[0]
	if (!result?.found || !result.project) return null
	return { project: result.project, malwareOnModrinth: result.malware_on_this_platform === true }
}

export function buildSlicerUrl(jarUrl?: string | null): string | null {
	if (!jarUrl || !jarUrl.toLowerCase().endsWith('.jar')) return null
	return `https://slicer.run/#url=${encodeURIComponent(jarUrl)}`
}
