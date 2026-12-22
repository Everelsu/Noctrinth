import { injectAuth, injectNotificationManager } from '@modrinth/ui'
import { computed, ref, shallowRef, watch } from 'vue'

import { getUserNotifications } from '@/helpers/modrinth-api'
import {
	acceptTeamInvite,
	declineTeamInvite,
	enrichNotifications,
	getGroupedNotificationIds,
	groupNotifications,
	markIdsAsRead,
	needsEnrichment,
	type NotificationExtraData,
	type PlatformNotification,
	type RawNotification,
	readNotificationsCache,
	writeNotificationsCache,
} from '@/helpers/platform-notifications'

interface StoredNotifications {
	userId: string
	notifications: PlatformNotification[]
	dismissed: Map<string, number>
}

// Long enough for an in-flight read request to finish so an older fetch cannot resurrect it
const DISMISS_GRACE_MS = 30_000

const stored = shallowRef<StoredNotifications | null>(null)
const loaded = ref(false)
const refreshing = ref(false)
const failed = ref(false)
const lastUpdatedAt = ref(0)

let inFlightRefresh: Promise<boolean> | null = null
let activeUserId: string | null = null
let consecutiveFailures = 0
let nextRetryAllowedAt = 0

function sortNewestFirst(list: RawNotification[]): RawNotification[] {
	if (list.length <= 1) return list
	const keyed = list.map((item) => ({ item, ts: Date.parse(item.created) || 0 }))
	keyed.sort((a, b) => b.ts - a.ts)
	return keyed.map((entry) => entry.item)
}

function hasSameSnapshot(prev: PlatformNotification[], next: PlatformNotification[]): boolean {
	if (prev.length !== next.length) return false
	for (let i = 0; i < prev.length; i++) {
		if (prev[i].id !== next[i].id || prev[i].read !== next[i].read) return false
	}
	return true
}

function withRead(
	state: StoredNotifications,
	ids: string[],
	read: boolean,
	now = Date.now(),
): StoredNotifications {
	const idSet = new Set(ids)
	const dismissed = new Map(state.dismissed)
	for (const id of ids) {
		if (read) dismissed.set(id, now)
		else dismissed.delete(id)
	}
	return {
		...state,
		dismissed,
		notifications: state.notifications.map((n) => (idSet.has(n.id) ? { ...n, read } : n)),
	}
}

function applyExtraData(
	list: PlatformNotification[],
	enrichedById: Map<string, NotificationExtraData>,
): PlatformNotification[] {
	if (enrichedById.size === 0) return list
	return list.map((n) => {
		const extra = enrichedById.get(n.id)
		return extra !== undefined ? { ...n, extra_data: extra } : n
	})
}

function hydrateFromCache(userId: string | null) {
	if (userId === activeUserId && stored.value?.userId === userId) return
	activeUserId = userId
	lastUpdatedAt.value = 0
	failed.value = false

	if (!userId) {
		stored.value = null
		loaded.value = true
		return
	}

	const cached = readNotificationsCache(userId)
	if (cached) {
		stored.value = {
			userId,
			notifications: cached,
			dismissed: new Map(),
		}
		loaded.value = true
	} else {
		stored.value = null
		loaded.value = false
	}
}

async function refreshForUser(userId: string | null, maxAgeMs = 0): Promise<boolean> {
	if (!userId) {
		hydrateFromCache(null)
		return true
	}

	if (activeUserId !== userId) {
		hydrateFromCache(userId)
	}

	if (maxAgeMs > 0 && lastUpdatedAt.value > 0 && Date.now() - lastUpdatedAt.value < maxAgeMs) {
		return true
	}

	if (maxAgeMs > 0 && Date.now() < nextRetryAllowedAt) {
		return false
	}

	if (inFlightRefresh) return inFlightRefresh

	const fetchStartedAt = Date.now()
	refreshing.value = true
	failed.value = false

	inFlightRefresh = (async () => {
		try {
			const raw = sortNewestFirst((await getUserNotifications(userId)) as RawNotification[])
			if (activeUserId !== userId) return true

			const prevState = stored.value?.userId === userId ? stored.value : null
			const previousDismissed = prevState?.dismissed ?? new Map<string, number>()
			const dismissed = new Map<string, number>()
			for (const [id, at] of previousDismissed) {
				if (at > fetchStartedAt - DISMISS_GRACE_MS) dismissed.set(id, at)
			}

			// Preserve already-enriched slim extra_data from previous snapshot
			const prevExtraById = new Map<string, NotificationExtraData>()
			if (prevState) {
				for (const n of prevState.notifications) {
					if (n.extra_data !== undefined) prevExtraById.set(n.id, n.extra_data)
				}
			}

			const merged: PlatformNotification[] = raw.map((n) => {
				const read = !n.read && dismissed.has(n.id) ? true : n.read
				const extra = prevExtraById.get(n.id)
				return extra !== undefined ? { ...n, read, extra_data: extra } : { ...n, read }
			})

			// Only enrich unread items eagerly; read history is enriched lazily on demand
			const unreadNeedingEnrichment = merged.filter((n) => !n.read && needsEnrichment(n))

			// Fast-path: identical snapshot and nothing new to enrich -> zero reactive/storage churn
			if (
				prevState &&
				unreadNeedingEnrichment.length === 0 &&
				hasSameSnapshot(prevState.notifications, merged)
			) {
				loaded.value = true
				lastUpdatedAt.value = Date.now()
				return true
			}

			const enrichedMap =
				unreadNeedingEnrichment.length > 0
					? await enrichNotifications(unreadNeedingEnrichment)
					: new Map<string, NotificationExtraData>()

			if (activeUserId !== userId) return true

			const finalNotifications = applyExtraData(merged, enrichedMap)
			stored.value = {
				userId,
				dismissed,
				notifications: finalNotifications,
			}
			loaded.value = true
			lastUpdatedAt.value = Date.now()
			consecutiveFailures = 0
			nextRetryAllowedAt = 0
			writeNotificationsCache(userId, finalNotifications)
			return true
		} catch (err) {
			failed.value = true
			consecutiveFailures++
			const backoffMs = Math.min(5 * 60_000, 30_000 * 2 ** Math.min(consecutiveFailures - 1, 4))
			nextRetryAllowedAt = Date.now() + backoffMs
			if (maxAgeMs === 0) {
				console.warn('[Noctrinth] Failed to refresh notifications:', err)
			}
			return false
		} finally {
			refreshing.value = false
			inFlightRefresh = null
		}
	})()

	return inFlightRefresh
}

async function ensureEnrichedForUser(
	userId: string | null,
	items: PlatformNotification[],
): Promise<void> {
	if (!userId || !stored.value || stored.value.userId !== userId) return
	const targets: PlatformNotification[] = []
	for (const item of items) {
		if (needsEnrichment(item)) targets.push(item)
		if (item.grouped_notifs) {
			for (const g of item.grouped_notifs) {
				if (needsEnrichment(g)) targets.push(g)
			}
		}
	}
	if (targets.length === 0) return

	const enrichedMap = await enrichNotifications(targets)
	if (enrichedMap.size === 0 || activeUserId !== userId || stored.value?.userId !== userId) return

	const nextNotifications = applyExtraData(stored.value.notifications, enrichedMap)
	stored.value = {
		...stored.value,
		notifications: nextNotifications,
	}
	writeNotificationsCache(userId, nextNotifications)
}

export function useModrinthNotifications() {
	const auth = injectAuth()
	const { handleError } = injectNotificationManager()

	const userId = computed(() => (auth.session_token.value ? (auth.user.value?.id ?? null) : null))

	watch(
		userId,
		(id) => {
			hydrateFromCache(id)
		},
		{ immediate: true },
	)

	const allNotifications = computed<PlatformNotification[]>(() =>
		userId.value && stored.value?.userId === userId.value ? stored.value.notifications : [],
	)

	const unread = computed<PlatformNotification[]>(() =>
		groupNotifications(allNotifications.value.filter((n) => !n.read)),
	)

	const readHistory = computed<PlatformNotification[]>(() =>
		groupNotifications(allNotifications.value.filter((n) => n.read)),
	)

	const unreadCount = computed(() => unread.value.length)
	const hasRead = computed(() => allNotifications.value.some((n) => n.read))

	function setRead(ids: string[], read: boolean) {
		const id = userId.value
		if (!id || stored.value?.userId !== id) return
		const next = withRead(stored.value, ids, read)
		stored.value = next
		writeNotificationsCache(id, next.notifications)
	}

	async function dismissWhile(ids: string[], action: () => Promise<void>) {
		if (ids.length === 0) return
		setRead(ids, true)
		try {
			await action()
		} catch (err) {
			setRead(ids, false)
			handleError(err)
		}
	}

	async function refresh(maxAgeMs = 0): Promise<boolean> {
		return refreshForUser(userId.value, maxAgeMs)
	}

	async function ensureEnriched(items: PlatformNotification[]): Promise<void> {
		return ensureEnrichedForUser(userId.value, items)
	}

	async function markAsRead(notifications: PlatformNotification[]) {
		const ids = notifications.flatMap(getGroupedNotificationIds)
		await dismissWhile(ids, () => markIdsAsRead(ids))
	}

	async function markAllAsRead() {
		const ids = allNotifications.value.filter((n) => !n.read).map((n) => n.id)
		await dismissWhile(ids, () => markIdsAsRead(ids))
	}

	async function acceptInvite(notification: PlatformNotification) {
		const teamId = notification.body?.team_id
		if (!teamId) return
		await dismissWhile([notification.id], async () => {
			await acceptTeamInvite(teamId)
			await markIdsAsRead([notification.id])
		})
	}

	async function declineInvite(notification: PlatformNotification) {
		const teamId = notification.body?.team_id
		const id = userId.value
		if (!teamId || !id) return
		await dismissWhile([notification.id], async () => {
			await declineTeamInvite(teamId, id)
			await markIdsAsRead([notification.id])
		})
	}

	return {
		userId,
		allNotifications,
		unread,
		readHistory,
		unreadCount,
		hasRead,
		loaded,
		refreshing,
		failed,
		refresh,
		ensureEnriched,
		markAsRead,
		markAllAsRead,
		acceptInvite,
		declineInvite,
	}
}
