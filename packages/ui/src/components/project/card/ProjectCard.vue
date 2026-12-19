<template>
	<SmartClickable class="w-full project-card-container" :aria-hidden="placeholder || undefined">
		<template v-if="link && !placeholder" #clickable>
			<AutoLink
				:to="link"
				class="rounded-xl no-outline no-click-animation custom-focus-indicator"
				@mouseenter="$emit('mouseenter')"
				@mouseleave="$emit('mouseleave')"
			></AutoLink>
		</template>
		<template v-if="placeholder">
			<div v-if="layout === 'grid'" :class="[baseCardStyle, 'flex flex-col']">
				<div class="aspect-[2/1] border-0 border-b border-surface-4 bg-surface-2" />
				<div class="flex grow flex-col gap-3 p-4">
					<div class="flex gap-3">
						<div
							class="project-card__icon project-card__icon-placeholder shrink-0 rounded-2xl bg-surface-5 [--_size:96px]"
						/>
						<div class="flex min-w-0 flex-1 flex-col gap-2">
							<div class="h-5 w-44 max-w-[85%] rounded-md bg-surface-5" />
							<div class="h-4 w-24 max-w-[70%] rounded bg-surface-5/80" />
							<div class="h-3 w-full rounded bg-surface-5/75" />
							<div class="h-3 w-4/5 rounded bg-surface-5/75" />
						</div>
					</div>
					<slot name="actions" />
					<div class="mt-auto flex flex-wrap items-center justify-between gap-3">
						<div class="flex gap-2">
							<div class="h-5 w-16 rounded-full bg-surface-5/80" />
							<div class="h-5 w-12 rounded-full bg-surface-5/80" />
						</div>
						<div class="h-4 w-24 rounded bg-surface-5/80" />
					</div>
				</div>
			</div>
			<div v-else :class="listCardStyle()">
				<div
					class="project-card__icon project-card__icon-placeholder grid-project-card-list__icon rounded-2xl bg-surface-5 [--_size:100px]"
				/>
				<div class="grid-project-card-list__info flex min-w-0 flex-col gap-2">
					<div class="flex items-center gap-2">
						<div class="h-5 w-44 max-w-[65%] rounded-md bg-surface-5" />
						<div class="h-4 w-20 max-w-[25%] rounded bg-surface-5/80" />
					</div>
					<div class="h-4 w-96 max-w-full rounded bg-surface-5/75" />
					<div class="h-4 w-64 max-w-[85%] rounded bg-surface-5/75" />
				</div>
				<div v-if="$slots.actions" class="grid-project-card-list__actions ml-auto">
					<slot name="actions" />
				</div>
				<div
					class="grid-project-card-list__stats ml-auto flex flex-col items-end gap-3"
					:class="{ 'mt-3': !!$slots.actions }"
				>
					<div class="h-4 w-20 rounded bg-surface-5/80" />
					<div class="h-4 w-24 rounded bg-surface-5/75" />
				</div>
				<div class="grid-project-card-list__tags mt-auto flex items-center gap-2">
					<div class="h-5 w-16 rounded-full bg-surface-5/80" />
					<div class="h-5 w-12 rounded-full bg-surface-5/80" />
					<div class="h-5 w-14 rounded-full bg-surface-5/80" />
				</div>
			</div>
		</template>
		<div v-else-if="layout === 'grid'" :class="[baseCardStyle, 'flex flex-col']">
			<div
				:style="{ '--_project-color': cssColor }"
				class="relative bg-project-gradient overflow-clip aspect-[2/1] w-full border-0 border-b border-surface-4"
			>
				<img
					v-if="banner"
					:src="banner"
					alt=""
					loading="lazy"
					decoding="async"
					class="absolute w-full h-full inset-0 object-cover object-center"
				/>
				<img
					v-else
					src="https://cdn.modrinth.com/landing-new/landing.webp"
					alt=""
					loading="lazy"
					decoding="async"
					class="absolute object-cover object-center placeholder-banner"
				/>
			</div>
			<div class="p-4 flex flex-col gap-3 grow">
				<div class="flex gap-3">
					<Avatar :src="iconUrl" size="96px" loading="lazy" class="project-card__icon" no-shadow />
					<div class="flex flex-col gap-2 w-full">
						<div class="grid grid-cols-[1fr_auto] gap-4">
							<div class="flex flex-col gap-1">
								<div class="flex gap-2 items-center">
									<ProjectCardTitle :title="title" compact />
									<ProjectCardAuthor v-if="author" :author="author" />
									<ProjectStatusBadge v-if="status" :status="status" class="text-sm" />
								</div>
								<div class="m-0 font-normal line-clamp-2">
									{{ summary }}
								</div>
							</div>
						</div>
					</div>
				</div>
				<div class="flex gap-2 shrink-0 empty:hidden smart-clickable:allow-pointer-events">
					<slot name="actions" />
				</div>
				<div class="mt-auto flex flex-col gap-3 flex-wrap overflow-hidden justify-between grow">
					<div class="flex items-center gap-1 flex-wrap overflow-hidden">
						<template v-if="isServerProject">
							<ServerOnlinePlayers
								v-if="serverOnlinePlayers !== undefined"
								:online="serverOnlinePlayers"
								:status-online="serverStatusOnline"
								:hide-label="true"
							/>
							<ServerRecentPlays
								v-if="serverRecentPlays !== undefined"
								:recent-plays="serverRecentPlays"
								:hide-label="true"
							/>
							<ServerPing v-if="serverPing && serverStatusOnline" :ping="serverPing" />
							<ServerRegion
								v-if="serverRegion"
								:region="serverRegion"
								class="smart-clickable:allow-pointer-events"
							/>
						</template>
						<ProjectCardEnvironment v-if="environment" :environment="environment" />
						<ProjectCardTags
							v-if="tags"
							:tags="tags"
							:exclude-loaders="excludeLoaders"
							:deprioritized-tags="deprioritizedTags"
							:max-tags="(maxTags || 6) + (!!environment ? 0 : 1)"
						/>
						<ServerModpackContent
							v-if="serverModpackContent"
							:name="serverModpackContent.name"
							:icon="serverModpackContent.icon"
							:onclick="serverModpackContent.onclick"
							:show-custom-modpack-tooltip="serverModpackContent.showCustomModpackTooltip"
							class="text-primary"
						/>
					</div>
					<div
						v-if="downloads !== undefined || followers !== undefined"
						class="flex items-center gap-3 justify-between flex-wrap"
					>
						<div class="flex flex-wrap items-center gap-3 whitespace-nowrap">
							<ProjectCardStats :downloads="downloads" :followers="followers" />
						</div>
						<ProjectCardDate v-if="date && autoDisplayDate" :type="autoDisplayDate" :date="date" />
					</div>
				</div>
			</div>
		</div>
		<div v-else :class="listCardStyle()">
			<Avatar
				:src="iconUrl"
				size="100px"
				loading="lazy"
				class="project-card__icon grid-project-card-list__icon"
				no-shadow
			/>
			<div class="flex flex-col gap-2 grid-project-card-list__info">
				<div class="flex gap-2 items-center">
					<ProjectCardTitle :title="title" />
					<ProjectCardAuthor v-if="author" :author="author" />
					<ProjectStatusBadge v-if="status" :status="status" />
				</div>
				<div class="project-card-summary m-0 font-normal line-clamp-2">
					{{ summary }}
				</div>
			</div>

			<div
				v-if="!!$slots.actions"
				class="flex gap-1 shrink-0 ml-auto empty:hidden smart-clickable:allow-pointer-events grid-project-card-list__actions"
			>
				<slot name="actions" />
			</div>
			<div
				class="flex flex-col gap-3 items-end shrink-0 ml-auto empty:hidden grid-project-card-list__stats"
				:class="{ 'mt-3': !!$slots.actions }"
			>
				<div
					v-if="downloads !== undefined || followers !== undefined"
					class="flex items-center gap-3"
				>
					<ProjectCardStats :downloads="downloads" :followers="followers" />
				</div>
				<ProjectCardDate v-if="date && autoDisplayDate" :type="autoDisplayDate" :date="date" />
			</div>
			<div class="mt-auto flex items-center gap-3 grid-project-card-list__tags">
				<div class="flex items-center gap-2 w-full">
					<template v-if="isServerProject">
						<ServerOnlinePlayers
							v-if="serverOnlinePlayers !== undefined"
							:online="serverOnlinePlayers"
							:status-online="serverStatusOnline"
							:hide-label="true"
						/>
						<ServerRecentPlays
							v-if="serverRecentPlays !== undefined"
							:recent-plays="serverRecentPlays"
							:hide-label="true"
						/>
					</template>
					<div class="flex items-center gap-1">
						<template v-if="isServerProject">
							<ServerPing v-if="serverPing && serverStatusOnline" :ping="serverPing" />
							<ServerRegion
								v-if="serverRegion"
								:region="serverRegion"
								class="smart-clickable:allow-pointer-events"
							/>
						</template>
						<ProjectCardEnvironment v-if="environment" :environment="environment" />
						<ProjectCardTags
							v-if="tags"
							:tags="tags"
							:extra-tags="extraTags"
							:exclude-loaders="excludeLoaders"
							:deprioritized-tags="deprioritizedTags"
							:max-tags="(maxTags || (!!$slots.actions ? 4 : 5)) + (!!environment ? 0 : 1)"
						/>
					</div>
					<ServerModpackContent
						v-if="serverModpackContent"
						:name="serverModpackContent.name"
						:icon="serverModpackContent.icon"
						:onclick="serverModpackContent.onclick"
						:show-custom-modpack-tooltip="serverModpackContent.showCustomModpackTooltip"
						class="text-primary"
					/>
				</div>
			</div>
		</div>
	</SmartClickable>
</template>

<script setup lang="ts">
import type { ProjectStatus } from '@modrinth/utils'
import dayjs from 'dayjs'
import { computed, useSlots } from 'vue'
import type { RouteLocationRaw } from 'vue-router'

import { AutoLink, Avatar } from '../../base'
import { SmartClickable } from '../../base/index.ts'
import ProjectStatusBadge from '../ProjectStatusBadge.vue'
import ServerModpackContent from '../server/ServerModpackContent.vue'
import ServerOnlinePlayers from '../server/ServerOnlinePlayers.vue'
import ServerPing from '../server/ServerPing.vue'
import ServerRecentPlays from '../server/ServerRecentPlays.vue'
import ServerRegion from '../server/ServerRegion.vue'
import ProjectCardAuthor from './ProjectCardAuthor.vue'
import ProjectCardDate from './ProjectCardDate.vue'
import ProjectCardEnvironment, {
	type ProjectCardEnvironmentValue,
} from './ProjectCardEnvironment.vue'
import ProjectCardStats from './ProjectCardStats.vue'
import ProjectCardTags from './ProjectCardTags.vue'
import ProjectCardTitle from './ProjectCardTitle.vue'

defineEmits<{
	mouseenter: []
	mouseleave: []
}>()

const slots = useSlots()
const props = defineProps<{
	layout: 'list' | 'grid'
	placeholder?: boolean
	link?: string | RouteLocationRaw | (() => void)
	iconUrl?: string
	title: string
	author?: {
		name: string
		link?: string
	}
	summary?: string
	tags?: string[]
	allTags?: string[]
	deprioritizedTags?: string[]
	excludeLoaders?: boolean
	downloads?: number
	followers?: number
	dateUpdated?: string
	datePublished?: string
	displayedDate?: 'updated' | 'published'
	serverRegion?: string
	serverOnlinePlayers?: number
	serverStatusOnline?: boolean
	serverRecentPlays?: number
	serverPing?: number
	serverModpackContent?: {
		name: string
		icon?: string
		onclick?: () => void
		showCustomModpackTooltip?: boolean
	}
	isServerProject?: boolean
	banner?: string
	color?: string | number
	environment?: ProjectCardEnvironmentValue
	status?: ProjectStatus
	maxTags?: number
	noShadow?: boolean
}>()

const baseCardStyle = computed(() => [
	'w-full h-full card-surface overflow-hidden smart-clickable:outline-on-focus smart-clickable:highlight-on-hover',
	{ 'shadow-none': props.noShadow },
])

const listCardStyle = () => [
	baseCardStyle.value,
	'p-4 grid grid-project-card-list gap-x-3 gap-y-2',
	{ 'has-actions': !!slots.actions },
]

const updatedDate = computed(() =>
	props.dateUpdated ? dayjs(props.dateUpdated).toDate() : undefined,
)
const publishedDate = computed(() =>
	props.datePublished ? dayjs(props.datePublished).toDate() : undefined,
)

const autoDisplayDate = computed(() => {
	if (props.displayedDate) {
		return props.displayedDate
	} else if (props.dateUpdated) {
		return 'updated'
	} else if (props.datePublished) {
		return 'published'
	} else {
		return undefined
	}
})

const date = computed(() => {
	if (autoDisplayDate.value === 'updated') {
		return updatedDate.value
	} else if (autoDisplayDate.value === 'published') {
		return publishedDate.value
	}
	return undefined
})

const extraTags = computed(() => props.allTags?.filter((tag) => !props.tags?.includes(tag)))

const cssColor = computed(() => {
	if (props.color === undefined || typeof props.color === 'string') {
		return props.color
	}

	const color = props.color >>> 0
	const b = color & 0xff
	const g = (color & 0xff00) >>> 8
	const r = (color & 0xff0000) >>> 16
	return 'rgba(' + [r, g, b, 1].join(',') + ')'
})
</script>
<style scoped>
.no-outline {
	outline: none;
}

:deep(.project-card-container) {
	container-type: inline-size;
}

.grid-project-card-list {
	grid-template:
		'icon info stats stats'
		'icon info stats stats'
		'icon tags tags tags';
	grid-template-columns: auto 1fr auto auto;
}

.grid-project-card-list.has-actions {
	grid-template:
		'icon info actions actions'
		'icon info dummy stats'
		'icon tags tags stats';
	grid-template-columns: auto 1fr auto auto;
}

.grid-project-card-list__icon {
	grid-area: icon;
}

.project-card__icon-placeholder {
	width: var(--_override-size, var(--_size));
	height: var(--_override-size, var(--_size));
}

.grid-project-card-list__info {
	grid-area: info;
}

.grid-project-card-list__actions {
	grid-area: actions;
}

.grid-project-card-list__stats {
	grid-area: stats;
}

.grid-project-card-list__tags {
	grid-area: tags;
}

@container (width < 850px) {
	.project-card__icon {
		--_override-size: 64px;
	}

	.grid-project-card-list {
		grid-template:
			'icon info stats'
			'icon info stats'
			'tags tags tags';
		grid-template-columns: auto 1fr auto;
	}

	.grid-project-card-list.has-actions {
		grid-template:
			'icon info actions'
			'icon info stats'
			'tags tags stats';
		grid-template-columns: auto 1fr auto;
	}
}

@container (width < 550px) {
	.project-card__icon {
		--_override-size: 64px;
	}

	.grid-project-card-list {
		grid-template:
			'icon info'
			'icon info'
			'tags tags'
			'stats stats';
		grid-template-columns: auto 1fr;
	}

	.grid-project-card-list.has-actions {
		grid-template:
			'icon info'
			'icon info'
			'tags tags'
			'stats stats'
			'actions actions';
		grid-template-columns: auto 1fr;
	}

	.grid-project-card-list__stats,
	.grid-project-card-list__actions {
		@apply items-start w-full;
	}

	.grid-project-card-list__info {
		@apply gap-0.5;
	}

	.project-card-summary {
		@apply text-sm;
	}
}

/*noinspection CssUnresolvedCustomProperty*/
.bg-project-gradient {
	--_gradient-start: var(--_project-color, #000);
	--_gradient-end: var(--_project-color, #000);
	@supports (background-color: oklch(from var(--_project-color, #000) l c h)) {
		--_gradient-start: oklch(
			from var(--_project-color, #000) calc(l * 0.8) calc(c * 0.8) calc(h + 15)
		);
		--_gradient-end: oklch(from var(--_project-color, #000) calc(l * 0.5) calc(c * 0.9) h);
	}
	background-color: var(--_gradient-start);
	background-image: linear-gradient(to bottom right, var(--_gradient-start), var(--_gradient-end));
}

.placeholder-banner {
	inset: -50%;
	width: 200%;
	max-width: none;
	height: 200%;
	opacity: 0.7;
}
</style>
