<template>
	<div class="[&>.smart-clickable]:grid-cols-[minmax(0,1fr)]">
		<SmartClickable class="w-full">
			<template #clickable>
				<button
					type="button"
					class="no-outline no-click-animation cursor-pointer rounded-2xl border-0 bg-transparent"
					:aria-label="title"
					@click="emit('open')"
				/>
			</template>
			<div
				class="smart-clickable:outline-on-focus smart-clickable:highlight-on-hover group flex items-center gap-3 rounded-2xl border border-solid border-surface-4 p-3 transition-all"
				:class="[raised ? 'bg-surface-3' : 'bg-surface-2', notification.read ? 'opacity-85' : '']"
			>
				<DoubleIcon class="shrink-0">
					<template #primary>
						<button
							v-if="avatar"
							type="button"
							tabindex="-1"
							class="smart-clickable:allow-pointer-events cursor-pointer border-0 bg-transparent p-0 leading-none"
							@click.stop.prevent="emit('navigate', avatar.path)"
						>
							<Avatar size="xs" :src="avatar.src ?? undefined" no-shadow aria-hidden="true" />
						</button>
						<Avatar v-else size="xs" no-shadow aria-hidden="true" />
					</template>
					<template #secondary>
						<ScaleIcon
							v-if="notifType === 'moderator_message' || notifType === 'status_change'"
							class="text-orange"
						/>
						<UserPlusIcon
							v-else-if="
								(notifType === 'team_invite' && extra?.project) ||
								(notifType === 'organization_invite' && extra?.organization)
							"
							class="text-blue"
						/>
						<VersionIcon
							v-else-if="notifType === 'project_update' && extra?.project && extra?.version"
							class="text-contrast"
						/>
						<BellIcon v-else class="text-contrast" />
					</template>
				</DoubleIcon>

				<div class="w-0 min-w-0 flex-1">
					<div class="break-words text-sm font-semibold leading-snug text-contrast">
						{{ title }}
					</div>
					<div v-if="versionSummary" class="mt-0.5 truncate text-xs text-secondary">
						{{ versionSummary }}
					</div>
					<div
						v-tooltip="formatDateTime(notification.created)"
						class="mt-1 flex items-center gap-1 text-xs text-secondary"
					>
						<CalendarIcon aria-hidden="true" class="size-3.5 shrink-0" />
						<span>{{ formatRelativeTime(notification.created) }}</span>
					</div>
				</div>

				<div
					v-if="!notification.read"
					class="smart-clickable:allow-pointer-events flex shrink-0 items-center gap-1.5"
				>
					<template v-if="isInvite">
						<IconButton
							v-tooltip="formatMessage(messages.acceptInvite)"
							type="colored"
							color="brand"
							size="sm"
							:label="formatMessage(messages.acceptInvite)"
							@click.stop.prevent="emit('accept')"
						>
							<CheckIcon />
						</IconButton>
						<IconButton
							v-tooltip="formatMessage(messages.declineInvite)"
							type="colored"
							color="red"
							size="sm"
							:label="formatMessage(messages.declineInvite)"
							@click.stop.prevent="emit('decline')"
						>
							<XIcon />
						</IconButton>
					</template>
					<IconButton
						v-else
						v-tooltip="formatMessage(messages.markAsRead)"
						size="sm"
						:label="formatMessage(messages.markAsRead)"
						@click.stop.prevent="emit('markRead')"
					>
						<CheckIcon />
					</IconButton>
				</div>
			</div>
		</SmartClickable>
	</div>
</template>

<script setup lang="ts">
import {
	BellIcon,
	CalendarIcon,
	CheckIcon,
	ScaleIcon,
	UserPlusIcon,
	VersionIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	defineMessages,
	DoubleIcon,
	IconButton,
	SmartClickable,
	useFormatDateTime,
	useRelativeTime,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import { getNotificationType, type PlatformNotification } from '@/helpers/platform-notifications'

const props = defineProps<{
	notification: PlatformNotification
	raised?: boolean
}>()

const emit = defineEmits<{
	open: []
	navigate: [path: string]
	accept: []
	decline: []
	markRead: []
}>()

const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()
const formatDateTime = useFormatDateTime()

const messages = defineMessages({
	projectUpdated: {
		id: 'app.notifications.indicator.project-updated',
		defaultMessage: '{title} has been updated',
	},
	moreVersions: {
		id: 'app.notifications.indicator.more-versions',
		defaultMessage: '{version} (+{count} more)',
	},
	acceptInvite: {
		id: 'app.notifications.indicator.accept-invite',
		defaultMessage: 'Accept invite',
	},
	declineInvite: {
		id: 'app.notifications.indicator.decline-invite',
		defaultMessage: 'Decline invite',
	},
	markAsRead: {
		id: 'app.notifications.mark-as-read',
		defaultMessage: 'Mark as read',
	},
})

const notifType = computed(() => getNotificationType(props.notification))
const extra = computed(() => props.notification.extra_data)

const isInvite = computed(
	() => notifType.value === 'team_invite' || notifType.value === 'organization_invite',
)

const avatar = computed(() => {
	const { project, organization, user, invited_by } = extra.value ?? {}
	if (project) {
		return {
			path: `/project/${encodeURIComponent(project.slug || project.id)}`,
			src: project.icon_url,
		}
	}
	if (organization) {
		return {
			path: `/organization/${encodeURIComponent(organization.slug || organization.id)}`,
			src: organization.icon_url,
		}
	}
	const person = user ?? invited_by
	if (person) {
		return {
			path: `/user/${encodeURIComponent(person.username)}`,
			src: person.avatar_url,
		}
	}
	return null
})

const title = computed(() => {
	const projectTitle = extra.value?.project?.title
	if (notifType.value === 'project_update' && projectTitle) {
		return formatMessage(messages.projectUpdated, { title: projectTitle })
	}
	return props.notification.title || props.notification.text || ''
})

const versionSummary = computed(() => {
	if (notifType.value !== 'project_update') return null
	const latestName = extra.value?.version?.name
	if (!latestName) return null
	const extraCount = props.notification.grouped_notifs?.length ?? 0
	if (extraCount > 0) {
		return formatMessage(messages.moreVersions, { version: latestName, count: extraCount })
	}
	return latestName
})
</script>
