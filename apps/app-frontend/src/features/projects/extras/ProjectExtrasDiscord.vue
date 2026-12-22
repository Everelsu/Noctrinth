<template>
	<div v-if="inviteCode" class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<div class="flex items-center justify-between gap-2">
			<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">Discord</h3>
			<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">Discord</h2>
			<Avatar
				v-if="invite?.iconUrl"
				:src="invite.iconUrl"
				alt=""
				size="28px"
				no-shadow
				class="shrink-0"
			/>
		</div>
		<div class="flex min-w-0 max-w-full flex-col gap-3" :class="browse ? 'text-sm' : ''">
			<div v-if="loading" class="flex items-center gap-2 text-secondary">
				<LoaderCircleIcon class="size-4 shrink-0 animate-spin" />
				<span>{{ formatMessage(messages.loading) }}</span>
			</div>
			<div v-else-if="error" class="flex items-center gap-2 text-secondary">
				<TriangleAlertIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.loadError) }}</span>
			</div>
			<template v-else-if="invite">
				<a
					v-if="discordUrl"
					:href="discordUrl"
					target="_blank"
					rel="noopener nofollow ugc"
					class="flex w-fit max-w-full items-center gap-2 font-semibold leading-[1.2] text-primary no-underline hover:underline"
				>
					<ServerIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="truncate">{{ invite.name }}</span>
					<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
				</a>
				<div v-if="invite.description" class="flex items-start gap-2 text-secondary">
					<InfoIcon aria-hidden="true" class="mt-0.5 size-4 shrink-0" />
					<span class="min-w-0 flex-1 break-words leading-tight">{{ invite.description }}</span>
				</div>
				<div class="flex items-center gap-2 leading-[1.2] text-primary">
					<UsersIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="min-w-0 flex-1 truncate">
						{{ formatMessage(messages.members, { count: invite.approximate_member_count }) }}
					</span>
				</div>
				<div class="flex items-center gap-2 leading-[1.2] text-primary">
					<OnlineIndicatorIcon
						aria-hidden="true"
						class="size-4 shrink-0"
						style="--_color-inner: var(--color-green); --_color-outer: var(--color-green-highlight)"
					/>
					<span class="min-w-0 flex-1 truncate">
						{{
							formatMessage(messages.online, {
								count: formatCompact(invite.approximate_presence_count),
							})
						}}
					</span>
				</div>
				<div
					v-if="invite.partnered"
					class="flex items-center gap-2 font-semibold leading-[1.2] text-blue"
				>
					<AffiliateIcon aria-hidden="true" class="size-4 shrink-0" />
					<span>{{ formatMessage(messages.partnered) }}</span>
				</div>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	AffiliateIcon,
	ExternalIcon,
	InfoIcon,
	LoaderCircleIcon,
	OnlineIndicatorIcon,
	ServerIcon,
	TriangleAlertIcon,
	UsersIcon,
} from '@modrinth/assets'
import { Avatar, defineMessages, type ProjectSidebarVariant, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

import { extractDiscordInviteCode, fetchDiscordInvite } from './external-apis'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const props = defineProps<{
	discordUrl?: string | null
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const browse = computed(() => props.variant === 'browse')

const messages = defineMessages({
	loading: { id: 'app.project.extras.loading', defaultMessage: 'Loading' },
	loadError: {
		id: 'app.project.extras.discord.load-error',
		defaultMessage: 'Failed to load Discord data',
	},
	members: {
		id: 'app.project.extras.discord.members',
		defaultMessage: '{count, plural, one {# member} other {# members}}',
	},
	online: { id: 'app.project.extras.discord.online', defaultMessage: '{count} online' },
	partnered: { id: 'app.project.extras.discord.partnered', defaultMessage: 'Partnered' },
})

const inviteCode = computed(() => extractDiscordInviteCode(props.discordUrl))

const inviteQuery = useQuery(
	computed(() => ({
		queryKey: ['project', 'extras', 'discord-invite', inviteCode.value],
		queryFn: () => fetchDiscordInvite(inviteCode.value as string),
		enabled: inviteCode.value !== null,
		staleTime: 10 * 60_000,
		retry: false,
	})),
)

const invite = computed(() => inviteQuery.data.value ?? null)
const loading = computed(() => inviteQuery.isPending.value)
const error = computed(() => inviteQuery.isError.value)

function formatCompact(n: number): string {
	if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`
	if (n >= 1_000) return `${(n / 1_000).toFixed(1).replace(/\.0$/, '')}k`
	return String(n)
}
</script>
