<template>
	<div
		v-if="userId"
		class="flex shrink-0 items-center justify-center transition-[width,margin,opacity] duration-200 ease-out"
		:class="
			isOpen || unreadCount > 0
				? 'ml-0 w-9 overflow-visible opacity-100'
				: '-ml-2 w-0 overflow-hidden opacity-0 pointer-events-none group-hover/titlebar:ml-0 group-hover/titlebar:w-9 group-hover/titlebar:overflow-visible group-hover/titlebar:opacity-100 group-hover/titlebar:pointer-events-auto focus-within:ml-0 focus-within:w-9 focus-within:overflow-visible focus-within:opacity-100 focus-within:pointer-events-auto'
		"
	>
		<TeleportPopoutMenu
			ref="notificationsPopout"
			type="quiet"
			icon-only
			placement="bottom-end"
			:label="formatMessage(messages.label)"
			:tooltip="formatMessage(messages.label)"
			@open="handlePopoutOpen"
			@close="handlePopoutClose"
		>
			<template #trigger>
				<div class="relative flex items-center justify-center">
					<BellIcon aria-hidden="true" class="size-[18px]" />
					<span
						v-if="unreadCount > 0"
						class="absolute -top-1.5 -right-2 flex h-4 min-w-4 items-center justify-center rounded-full bg-brand px-1 text-[10px] font-bold leading-none text-brand-inverted"
					>
						{{ unreadBadgeText }}
					</span>
				</div>
			</template>

			<template #panel>
				<div class="flex w-[420px] max-w-[calc(100vw-2rem)] flex-col gap-3">
					<div class="flex items-center justify-between gap-2">
						<div class="flex min-w-0 items-center gap-2">
							<Button v-if="showHistory" size="sm" @click="setHistory(false)">
								<ArrowLeftIcon aria-hidden="true" />
								{{ formatMessage(messages.back) }}
							</Button>
							<Button v-else-if="hasRead" size="sm" @click="setHistory(true)">
								<HistoryIcon aria-hidden="true" />
								{{ formatMessage(messages.viewHistory) }}
							</Button>
							<span v-else class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.label) }}
							</span>
							<span v-if="showHistory" class="truncate text-sm font-semibold text-contrast">
								{{ formatMessage(messages.headingHistory) }}
							</span>
						</div>

						<div class="flex shrink-0 items-center gap-1.5">
							<Button
								v-if="!showHistory && unreadCount > 0"
								size="sm"
								type="colored"
								color="red"
								@click="handleMarkAllAsRead"
							>
								<CheckCheckIcon aria-hidden="true" />
								{{ formatMessage(messages.markAllAsRead) }}
							</Button>
							<IconButton
								v-tooltip="formatMessage(messages.refresh)"
								type="quiet"
								size="sm"
								:disabled="refreshing"
								:label="formatMessage(messages.refresh)"
								@click="handleManualRefresh"
							>
								<RefreshCwIcon :class="{ 'animate-spin': refreshing }" />
							</IconButton>
						</div>
					</div>

					<div
						v-if="!loaded && refreshing"
						class="flex items-center justify-center gap-2 py-8 text-sm text-secondary"
					>
						<SpinnerIcon class="size-4 animate-spin" aria-hidden="true" />
						<span>{{ formatMessage(messages.loading) }}</span>
					</div>

					<div
						v-else-if="activeNotifications.length === 0"
						class="flex flex-col items-center justify-center gap-1 py-8 text-center text-sm text-secondary"
					>
						<span>
							{{ formatMessage(showHistory ? messages.historyEmpty : messages.noUnread) }}
						</span>
					</div>

					<div v-else class="flex max-h-[460px] flex-col gap-2 overflow-y-auto pr-0.5">
						<NotificationCard
							v-for="notif in paginatedNotifications"
							:key="notif.id"
							:notification="notif"
							@open="handleNotificationClick(notif)"
							@navigate="handleNavigate"
							@accept="acceptInvite(notif)"
							@decline="declineInvite(notif)"
							@mark-read="markAsRead([notif])"
						/>
					</div>

					<div v-if="totalPages > 1" class="flex justify-end pt-1">
						<Pagination :page="currentPage" :count="totalPages" @switch-page="goToPage" />
					</div>
				</div>
			</template>
		</TeleportPopoutMenu>
	</div>
</template>

<script setup lang="ts">
import {
	ArrowLeftIcon,
	BellIcon,
	CheckCheckIcon,
	HistoryIcon,
	RefreshCwIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	IconButton,
	Pagination,
	TeleportPopoutMenu,
	useVIntl,
} from '@modrinth/ui'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { useAppEvent } from '@/composables/use-app-event'
import {
	getNotificationType,
	type PlatformNotification,
	resolveExternalNotificationUrl,
	resolveInternalNotificationRoute,
} from '@/helpers/platform-notifications'
import { openExternalUrl } from '@/platform/external-links'

import NotificationCard from './NotificationCard.vue'
import { useModrinthNotifications } from './use-modrinth-notifications'

const router = useRouter()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	label: {
		id: 'app.notifications.indicator.label',
		defaultMessage: 'Notifications',
	},
	headingHistory: {
		id: 'notifications.heading-history',
		defaultMessage: 'Notification history',
	},
	viewHistory: {
		id: 'notifications.view-history',
		defaultMessage: 'View history',
	},
	back: {
		id: 'notifications.back',
		defaultMessage: 'Back',
	},
	markAllAsRead: {
		id: 'notifications.mark-all-read',
		defaultMessage: 'Mark all as read',
	},
	refresh: {
		id: 'app.notifications.indicator.refresh',
		defaultMessage: 'Refresh notifications',
	},
	noUnread: {
		id: 'app.notifications.indicator.no-unread',
		defaultMessage: 'No unread notifications',
	},
	historyEmpty: {
		id: 'notifications.history-empty',
		defaultMessage: 'No notifications in history.',
	},
	loading: {
		id: 'notifications.loading',
		defaultMessage: 'Loading notifications...',
	},
})

const {
	userId,
	unread,
	readHistory,
	unreadCount,
	hasRead,
	loaded,
	refreshing,
	refresh,
	ensureEnriched,
	markAsRead,
	markAllAsRead,
	acceptInvite,
	declineInvite,
} = useModrinthNotifications()

const notificationsPopout = ref<InstanceType<typeof TeleportPopoutMenu> | null>(null)
const isOpen = ref(false)
const showHistory = ref(false)

const NOTIFICATIONS_PER_PAGE = 20
const REFRESH_MAX_AGE = 30_000
const POLL_INTERVAL_MS = 60_000

const currentPage = ref(1)
const unreadBadgeText = computed(() => (unreadCount.value > 99 ? '99+' : String(unreadCount.value)))

const activeNotifications = computed(() => (showHistory.value ? readHistory.value : unread.value))

const totalPages = computed(() =>
	Math.ceil(activeNotifications.value.length / NOTIFICATIONS_PER_PAGE),
)

const paginatedNotifications = computed(() => {
	const start = (currentPage.value - 1) * NOTIFICATIONS_PER_PAGE
	return activeNotifications.value.slice(start, start + NOTIFICATIONS_PER_PAGE)
})

watch(userId, (id) => {
	showHistory.value = false
	currentPage.value = 1
	if (id && navigator.onLine) void refresh(REFRESH_MAX_AGE)
})

watch(totalPages, (newTotal) => {
	if (newTotal > 0 && currentPage.value > newTotal) {
		currentPage.value = newTotal
	} else if (newTotal === 0) {
		currentPage.value = 1
	}
})

// Lazily enrich only the currently visible page when the popout is open
watch(
	() => (isOpen.value ? paginatedNotifications.value : null),
	(visible) => {
		if (visible && visible.length > 0) {
			void ensureEnriched(visible)
		}
	},
)

let refreshInterval: ReturnType<typeof setInterval> | null = null

function refreshIfActive() {
	if (userId.value && !document.hidden && navigator.onLine) {
		void refresh(REFRESH_MAX_AGE)
	}
}

onMounted(() => {
	refreshIfActive()
	refreshInterval = setInterval(refreshIfActive, POLL_INTERVAL_MS)
	document.addEventListener('visibilitychange', refreshIfActive)
	window.addEventListener('online', refreshIfActive)
})

onBeforeUnmount(() => {
	if (refreshInterval) clearInterval(refreshInterval)
	document.removeEventListener('visibilitychange', refreshIfActive)
	window.removeEventListener('online', refreshIfActive)
})

useAppEvent('notification', () => {
	if (userId.value) void refresh(0)
})

function handlePopoutOpen() {
	isOpen.value = true
	void refresh(REFRESH_MAX_AGE)
}

function handlePopoutClose() {
	isOpen.value = false
	showHistory.value = false
	currentPage.value = 1
}

function setHistory(value: boolean) {
	showHistory.value = value
	currentPage.value = 1
}

function handleManualRefresh() {
	void refresh(0)
}

function goToPage(page: number) {
	if (page >= 1 && page <= totalPages.value) {
		currentPage.value = page
	}
}

function handleMarkAllAsRead() {
	void markAllAsRead()
}

function handleNavigate(path: string) {
	notificationsPopout.value?.close()
	void router.push(path)
}

function handleNotificationClick(notif: PlatformNotification) {
	notificationsPopout.value?.close()
	if (!notif.read) void markAsRead([notif])

	const project = notif.extra_data?.project
	const version = notif.extra_data?.version
	if (getNotificationType(notif) === 'project_update' && project) {
		const slugOrId = encodeURIComponent(project.slug || project.id)
		if (notif.grouped_notifs?.length) {
			void router.push(`/project/${slugOrId}/versions`)
		} else if (version) {
			void router.push(`/project/${slugOrId}/version/${encodeURIComponent(version.id)}`)
		} else {
			void router.push(`/project/${slugOrId}`)
		}
		return
	}

	const internalRoute = resolveInternalNotificationRoute(notif.link)
	if (internalRoute) {
		void router.push(internalRoute)
		return
	}

	if (project) {
		void router.push(`/project/${encodeURIComponent(project.slug || project.id)}`)
		return
	}

	const org = notif.extra_data?.organization
	if (org) {
		void router.push(`/organization/${encodeURIComponent(org.slug || org.id)}`)
		return
	}

	const externalUrl = resolveExternalNotificationUrl(notif.link)
	if (externalUrl) void openExternalUrl(externalUrl)
}
</script>
