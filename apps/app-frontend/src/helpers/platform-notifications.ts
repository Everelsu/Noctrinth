/**
 * Optimized Modrinth notification fetcher, grouper, and slim entity cache
 * modeled after modrinth-extras for the Noctrinth launcher.
 */
import {
	get_organization_many,
	get_project_many,
	get_user_many,
	get_version_many,
} from '@/helpers/cache.js'
import { get as getCreds } from '@/helpers/mr_auth.ts'
import { proxiedFetch as tauriFetch } from '@/helpers/proxy-fetch'

const API_BASE = 'https://api.modrinth.com'
const BATCH_SIZE = 50
const CACHE_PREFIX = 'noctrinth:notifications:'
const CACHE_VERSION = 2
const CACHE_TTL_MS = 60 * 60 * 1000

export interface RawNotification {
	id: string
	user_id: string
	read: boolean
	created: string
	link?: string
	title?: string
	text?: string
	type?: string | null
	body?: {
		type?: string
		project_id?: string
		version_id?: string
		report_id?: string
		thread_id?: string
		invited_by?: string
		organization_id?: string
		team_id?: string
		message_id?: string
		new_status?: string
		old_status?: string
	}
}

export interface NotificationProjectData {
	id: string
	slug?: string
	title?: string
	icon_url?: string | null
}

export interface NotificationVersionData {
	id: string
	project_id?: string
	name?: string
}

export interface NotificationUserData {
	id: string
	username: string
	avatar_url?: string | null
}

export interface NotificationOrganizationData {
	id: string
	slug?: string
	name?: string
	icon_url?: string | null
}

export interface NotificationExtraData {
	project?: NotificationProjectData
	version?: NotificationVersionData
	user?: NotificationUserData
	organization?: NotificationOrganizationData
	invited_by?: NotificationUserData
}

export interface PlatformNotification extends RawNotification {
	extra_data?: NotificationExtraData
	grouped_notifs?: PlatformNotification[]
}

interface RawCacheEntity {
	id?: string
	slug?: string
	title?: string
	name?: string
	version_number?: string
	icon_url?: string | null
	username?: string
	avatar_url?: string | null
	project_id?: string
}

const projectCache = new Map<string, NotificationProjectData>()
const versionCache = new Map<string, NotificationVersionData>()
const userCache = new Map<string, NotificationUserData>()
const orgCache = new Map<string, NotificationOrganizationData>()

function pickProject(p: RawCacheEntity): NotificationProjectData | null {
	if (!p?.id) return null
	return {
		id: p.id,
		slug: p.slug,
		title: p.title || p.name,
		icon_url: p.icon_url ?? null,
	}
}

function pickVersion(v: RawCacheEntity): NotificationVersionData | null {
	if (!v?.id) return null
	return {
		id: v.id,
		project_id: v.project_id,
		name: v.name || v.version_number,
	}
}

function pickUser(u: RawCacheEntity): NotificationUserData | null {
	if (!u?.id || !u.username) return null
	return {
		id: u.id,
		username: u.username,
		avatar_url: u.avatar_url ?? null,
	}
}

function pickOrganization(o: RawCacheEntity): NotificationOrganizationData | null {
	if (!o?.id) return null
	return {
		id: o.id,
		slug: o.slug,
		name: o.name,
		icon_url: o.icon_url ?? null,
	}
}

export function seedEntityCachesFromNotifications(notifications: PlatformNotification[]): void {
	for (const n of notifications) {
		const extra = n.extra_data
		if (!extra) continue
		if (extra.project?.id) projectCache.set(extra.project.id, extra.project)
		if (extra.version?.id) versionCache.set(extra.version.id, extra.version)
		if (extra.user?.id) userCache.set(extra.user.id, extra.user)
		if (extra.invited_by?.id) userCache.set(extra.invited_by.id, extra.invited_by)
		if (extra.organization?.id) orgCache.set(extra.organization.id, extra.organization)
	}
}

export function stripNotificationForStorage(n: PlatformNotification): PlatformNotification {
	const slim: PlatformNotification = {
		id: n.id,
		user_id: n.user_id,
		read: n.read,
		created: n.created,
	}
	if (n.link) slim.link = n.link
	if (n.title) slim.title = n.title
	if (n.text) slim.text = n.text
	if (n.type) slim.type = n.type
	if (n.body) slim.body = n.body
	if (n.extra_data) slim.extra_data = n.extra_data
	return slim
}

async function safe<T>(fn: () => Promise<T[] | null | undefined>): Promise<T[]> {
	try {
		const res = await fn()
		return Array.isArray(res) ? res : []
	} catch {
		return []
	}
}

function chunkArray<T>(items: T[], size: number): T[][] {
	const result: T[][] = []
	for (let i = 0; i < items.length; i += size) {
		result.push(items.slice(i, i + size))
	}
	return result
}

export function getNotificationType(notification: PlatformNotification): string | null {
	const bodyType = notification.body?.type
	if (bodyType && bodyType !== 'legacy_markdown') return bodyType
	if (notification.type && notification.type !== 'legacy_markdown') return notification.type
	return null
}

export function getGroupedNotificationIds(notification: PlatformNotification): string[] {
	return [notification.id, ...(notification.grouped_notifs?.map((n) => n.id) ?? [])]
}

export function needsEnrichment(notification: PlatformNotification): boolean {
	if (notification.extra_data !== undefined) return false
	const b = notification.body
	return !!(b && (b.project_id || b.version_id || b.invited_by || b.organization_id))
}

export function resolveInternalNotificationRoute(link?: string | null): string | null {
	if (!link) return null
	let pathname = link
	if (/^https?:\/\//i.test(link)) {
		try {
			const url = new URL(link)
			if (url.hostname !== 'modrinth.com' && url.hostname !== 'www.modrinth.com') return null
			pathname = `${url.pathname}${url.search}${url.hash}`
		} catch {
			return null
		}
	}
	if (!pathname.startsWith('/')) return null

	const [rawPath, ...rest] = pathname.split(/(?=[?#])/)
	const suffix = rest.join('')

	const projectMatch = rawPath.match(
		/^\/(?:project|mod|plugin|datapack|resourcepack|shader|modpack)\/([^/]+)(\/.*)?$/,
	)
	if (projectMatch) {
		const id = projectMatch[1]
		const sub = projectMatch[2] ?? ''
		if (sub === '' || sub === '/versions' || sub === '/gallery' || /^\/version\/[^/]+$/.test(sub)) {
			return `/project/${id}${sub}${suffix}`
		}
		return null
	}

	if (/^\/user\/[^/]+(\/[^/]+)?$/.test(rawPath)) return `${rawPath}${suffix}`
	if (/^\/organization\/[^/]+(\/[^/]+)?$/.test(rawPath)) return `${rawPath}${suffix}`
	if (/^\/collection\/[^/]+(\/[^/]+)?$/.test(rawPath)) return `${rawPath}${suffix}`

	return null
}

export function resolveExternalNotificationUrl(link?: string | null): string | null {
	if (!link) return null
	if (/^https?:\/\//i.test(link)) return link
	if (link.startsWith('/')) return `https://modrinth.com${link}`
	return null
}

/**
 * Incrementally enriches only the provided notifications that lack `extra_data`,
 * skipping any entity IDs already present in the in-memory slim caches.
 */
export async function enrichNotifications(
	targets: PlatformNotification[],
): Promise<Map<string, NotificationExtraData>> {
	const toEnrich = targets.filter(needsEnrichment)
	const enrichedById = new Map<string, NotificationExtraData>()
	if (toEnrich.length === 0) return enrichedById

	const missingProjects = new Set<string>()
	const missingVersions = new Set<string>()
	const missingUsers = new Set<string>()
	const missingOrgs = new Set<string>()

	for (const n of toEnrich) {
		const b = n.body
		if (!b) continue
		if (b.project_id && !projectCache.has(b.project_id)) missingProjects.add(b.project_id)
		if (b.version_id && !versionCache.has(b.version_id)) missingVersions.add(b.version_id)
		if (b.invited_by && !userCache.has(b.invited_by)) missingUsers.add(b.invited_by)
		if (b.organization_id && !orgCache.has(b.organization_id)) missingOrgs.add(b.organization_id)
	}

	const [versions, projects, users, organizations] = await Promise.all([
		missingVersions.size > 0
			? safe<RawCacheEntity>(() => get_version_many([...missingVersions]))
			: Promise.resolve([]),
		missingProjects.size > 0
			? safe<RawCacheEntity>(() => get_project_many([...missingProjects]))
			: Promise.resolve([]),
		missingUsers.size > 0
			? safe<RawCacheEntity>(() => get_user_many([...missingUsers]))
			: Promise.resolve([]),
		missingOrgs.size > 0
			? safe<RawCacheEntity>(() => get_organization_many([...missingOrgs]))
			: Promise.resolve([]),
	])

	for (const p of projects) {
		const slim = pickProject(p)
		if (slim) projectCache.set(slim.id, slim)
	}
	for (const v of versions) {
		const slim = pickVersion(v)
		if (slim) versionCache.set(slim.id, slim)
	}
	for (const u of users) {
		const slim = pickUser(u)
		if (slim) userCache.set(slim.id, slim)
	}
	for (const o of organizations) {
		const slim = pickOrganization(o)
		if (slim) orgCache.set(slim.id, slim)
	}

	const versionProjectIds = new Set<string>()
	for (const n of toEnrich) {
		const vid = n.body?.version_id
		if (!vid) continue
		const v = versionCache.get(vid)
		if (v?.project_id && !projectCache.has(v.project_id)) {
			versionProjectIds.add(v.project_id)
		}
	}
	if (versionProjectIds.size > 0) {
		const extraProjects = await safe<RawCacheEntity>(() => get_project_many([...versionProjectIds]))
		for (const p of extraProjects) {
			const slim = pickProject(p)
			if (slim) projectCache.set(slim.id, slim)
		}
	}

	for (const n of toEnrich) {
		const extra: NotificationExtraData = {}
		const b = n.body
		if (b) {
			if (b.project_id) {
				const p = projectCache.get(b.project_id)
				if (p) extra.project = p
			}
			if (b.organization_id) {
				const o = orgCache.get(b.organization_id)
				if (o) extra.organization = o
			}
			if (b.invited_by) {
				const u = userCache.get(b.invited_by)
				if (u) extra.invited_by = u
			}
			if (b.version_id) {
				const v = versionCache.get(b.version_id)
				if (v) {
					extra.version = v
					if (!extra.project && v.project_id) {
						const p = projectCache.get(v.project_id)
						if (p) extra.project = p
					}
				}
			}
		}
		enrichedById.set(n.id, extra)
	}

	return enrichedById
}

/**
 * Group all notifications referencing the same project_id into a single card,
 * matching modrinth-extras behavior (even when non-adjacent in chronological order).
 */
export function groupNotifications(notifications: PlatformNotification[]): PlatformNotification[] {
	const byProject = new Map<string, PlatformNotification>()
	const result: PlatformNotification[] = []

	for (const notif of notifications) {
		const key = notif.body?.project_id
		if (key) {
			const leader = byProject.get(key)
			if (leader) {
				;(leader.grouped_notifs ??= []).push(notif)
			} else {
				const copy: PlatformNotification = { ...notif, grouped_notifs: undefined }
				byProject.set(key, copy)
				result.push(copy)
			}
		} else {
			result.push(notif)
		}
	}

	return result
}

async function authHeader(): Promise<string> {
	const creds = await getCreds()
	if (!creds) throw new Error('Please sign in to Modrinth first.')
	return creds.session
}

export async function markIdsAsRead(ids: string[]): Promise<void> {
	const uniqueIds = [...new Set(ids)]
	if (uniqueIds.length === 0) return
	const auth = await authHeader()
	for (const batch of chunkArray(uniqueIds, BATCH_SIZE)) {
		const params = new URLSearchParams()
		params.set('ids', JSON.stringify(batch))
		const res = await tauriFetch(`${API_BASE}/v3/notifications?${params.toString()}`, {
			method: 'PATCH',
			headers: { Authorization: auth },
		})
		if (!res.ok && res.status !== 204) {
			throw new Error(`Failed to mark notifications as read (HTTP ${res.status})`)
		}
	}
}

export async function acceptTeamInvite(teamId: string): Promise<void> {
	const auth = await authHeader()
	const res = await tauriFetch(`${API_BASE}/v3/team/${teamId}/join`, {
		method: 'POST',
		headers: { Authorization: auth },
	})
	if (!res.ok && res.status !== 204) {
		throw new Error(`Failed to accept invite (HTTP ${res.status})`)
	}
}

export async function declineTeamInvite(teamId: string, userId: string): Promise<void> {
	const auth = await authHeader()
	const res = await tauriFetch(`${API_BASE}/v3/team/${teamId}/members/${userId}`, {
		method: 'DELETE',
		headers: { Authorization: auth },
	})
	if (!res.ok && res.status !== 204) {
		throw new Error(`Failed to decline invite (HTTP ${res.status})`)
	}
}

interface CachedNotifications {
	v: number
	at: number
	data: PlatformNotification[]
}

function cacheKey(userId: string): string {
	return CACHE_PREFIX + userId
}

export function readNotificationsCache(userId: string): PlatformNotification[] | null {
	try {
		const raw = localStorage.getItem(cacheKey(userId))
		if (!raw) return null
		const parsed = JSON.parse(raw) as CachedNotifications
		if (!parsed || parsed.v !== CACHE_VERSION || typeof parsed.at !== 'number') return null
		if (Date.now() - parsed.at > CACHE_TTL_MS) return null
		if (!Array.isArray(parsed.data)) return null
		seedEntityCachesFromNotifications(parsed.data)
		return parsed.data
	} catch {
		return null
	}
}

let pendingCacheWrite: { userId: string; data: PlatformNotification[] } | null = null
let cacheWriteTimer: ReturnType<typeof setTimeout> | null = null

export function flushNotificationsCache(): void {
	if (cacheWriteTimer) {
		clearTimeout(cacheWriteTimer)
		cacheWriteTimer = null
	}
	if (!pendingCacheWrite) return
	const { userId, data } = pendingCacheWrite
	pendingCacheWrite = null
	try {
		const payload: CachedNotifications = {
			v: CACHE_VERSION,
			at: Date.now(),
			data: data.map(stripNotificationForStorage),
		}
		localStorage.setItem(cacheKey(userId), JSON.stringify(payload))
	} catch {
		// Quota exceeded or localStorage unavailable
	}
}

export function writeNotificationsCache(userId: string, data: PlatformNotification[]): void {
	pendingCacheWrite = { userId, data }
	if (cacheWriteTimer) return
	cacheWriteTimer = setTimeout(flushNotificationsCache, 250)
}

if (typeof window !== 'undefined') {
	window.addEventListener('pagehide', flushNotificationsCache)
}
