<template>
	<div class="flex flex-col gap-3">
		<h2 class="text-lg font-semibold m-0">{{ heading ?? formatMessage(messages.title) }}</h2>
		<div class="flex flex-col gap-3 font-semibold">
			<template v-if="loading">
				<div v-for="i in 2" :key="`creator-skeleton-${i}`" class="flex gap-2 items-center">
					<div class="size-[32px] rounded-full bg-surface-4 animate-pulse"></div>
					<div class="flex flex-col gap-1.5">
						<div class="w-24 h-4 rounded-full bg-surface-4 animate-pulse"></div>
						<div class="w-16 h-3 rounded-full bg-surface-4 animate-pulse"></div>
					</div>
				</div>
			</template>
			<template v-else-if="isEmpty">
				<span class="text-red"> Error: Project has no members. This shouldn't happen. </span>
			</template>
			<template v-else>
				<template v-if="organization">
					<AutoLink
						:class="creatorLinkClass"
						:to="orgLink(organization.slug)"
						:target="linkTarget ?? null"
					>
						<Avatar
							:src="organization.icon_url"
							:alt="organization.name"
							size="32px"
							class="shrink-0"
						/>
						<div class="flex min-w-0 flex-col justify-center">
							<span class="truncate font-semibold">
								{{ organization.name }}
							</span>
							<span class="text-sm font-normal text-secondary flex items-center gap-1"
								><OrganizationIcon /> {{ formatMessage(messages.organization) }}</span
							>
							<slot name="organization-details" :organization="organization" />
						</div>
					</AutoLink>
					<hr v-if="sortedMembers.length > 0" class="w-full border-button-border my-0.5" />
				</template>
				<AutoLink
					v-for="member in sortedMembers"
					:key="member.user.id"
					:class="creatorLinkClass"
					:to="userLink(member.user.username)"
					:target="resolveLinkTarget(userLinkTarget)"
				>
					<Avatar
						:src="member.user.avatar_url"
						:alt="member.user.username"
						size="32px"
						class="shrink-0"
						circle
					/>
					<div class="flex min-w-0 flex-col">
						<span class="flex w-full flex-nowrap items-center gap-1">
							<span class="min-w-0 overflow-hidden truncate">{{ member.user.username }}</span>
							<CrownIcon
								v-if="member.is_owner"
								v-tooltip="heading ? member.role : formatMessage(messages.owner)"
								class="shrink-0 text-brand-orange"
							/>
							<ExternalIcon v-if="resolveLinkTarget(userLinkTarget) === '_blank'" />
						</span>
						<span class="truncate text-sm font-normal text-secondary">{{ member.role }}</span>
						<slot name="member-details" :member="member" />
					</div>
				</AutoLink>
			</template>
		</div>
	</div>
</template>
<script setup lang="ts">
import { CrownIcon, ExternalIcon, OrganizationIcon } from '@modrinth/assets'
import { computed } from 'vue'

import { defineMessages, useVIntl } from '../../composables/i18n'
import AutoLink from '../base/AutoLink.vue'
import Avatar from '../base/Avatar.vue'

const creatorLinkClass =
	'-mx-2 -my-1 flex min-w-0 items-center gap-2 rounded-xl px-2 py-1 leading-[1.2] text-primary no-underline transition-colors hover:bg-surface-3 hover:text-contrast focus-visible:bg-surface-3'

const { formatMessage } = useVIntl()

type TeamMember = {
	id?: string
	role: string
	is_owner: boolean
	accepted: boolean
	user: {
		id: string
		username: string
		avatar_url: string | null
	}
}

const props = defineProps<{
	heading?: string
	preserveOrder?: boolean
	organization?: {
		id: string
		slug: string
		name: string
		icon_url: string
		avatar_url: string
		members: TeamMember[]
	} | null
	members: TeamMember[]
	orgLink: (slug: string) => string
	userLink: (username: string) => string
	linkTarget?: string
	userLinkTarget?: string | null
	loading?: boolean
}>()

function resolveLinkTarget(target: string | null | undefined): string | null {
	return target === undefined ? (props.linkTarget ?? null) : target
}

// Members should be an array of all members, without the accepted ones, and with the user with the Owner role at the start
// The rest of the members should be sorted by role, then by name
const sortedMembers = computed(() => {
	const acceptedMembers = (props.members ?? []).filter(
		(x) => x.accepted === undefined || x.accepted,
	)
	if (props.preserveOrder) return acceptedMembers
	const owner = acceptedMembers.find((x) =>
		props.organization
			? props.organization.members?.some(
					(orgMember) => orgMember.user.id === x.user.id && orgMember.is_owner,
				)
			: x.is_owner,
	)

	const rest = acceptedMembers.filter((x) => !owner || x.user.id !== owner.user.id) || []

	rest.sort((a, b) => {
		if (a.role === b.role) {
			return a.user.username.localeCompare(b.user.username)
		} else {
			return a.role.localeCompare(b.role)
		}
	})

	return owner ? [owner, ...rest] : rest
})

const isEmpty = computed(() => !props.organization && sortedMembers.value.length === 0)

const messages = defineMessages({
	title: {
		id: 'project.about.creators.title',
		defaultMessage: 'Creators',
	},
	owner: {
		id: 'project.about.creators.owner',
		defaultMessage: 'Project owner',
	},
	organization: {
		id: 'project.about.creators.organization',
		defaultMessage: 'Organization',
	},
})
</script>
