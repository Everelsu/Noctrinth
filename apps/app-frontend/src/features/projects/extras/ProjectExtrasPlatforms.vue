<template>
	<div
		v-if="loading || error || matches.length > 0"
		class="flex flex-col"
		:class="browse ? 'gap-2' : 'gap-3'"
	>
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">
			{{ formatMessage(messages.title) }}
		</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
			{{ formatMessage(messages.title) }}
		</h2>
		<div class="flex min-w-0 max-w-full flex-col gap-3" :class="browse ? 'text-sm' : ''">
			<div v-if="loading" class="flex items-center gap-2 text-secondary">
				<LoaderCircleIcon class="size-4 shrink-0 animate-spin" />
				<span>{{ formatMessage(messages.loading) }}</span>
			</div>
			<div v-else-if="error" class="flex items-center gap-2 text-secondary">
				<TriangleAlertIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.loadError) }}</span>
			</div>
			<div
				v-for="match in matches"
				v-else
				:key="match.platform"
				class="flex w-full min-w-0 items-center justify-between gap-2"
			>
				<RouterLink
					v-if="match.platform === 'curseforge' && match.curseforgeId"
					:to="{ path: `/curseforge/${match.curseforgeId}`, query: route.query }"
					:title="match.name"
					class="flex min-w-0 items-center gap-2 font-semibold leading-[1.2] text-primary no-underline hover:underline"
				>
					<CurseForgeIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="truncate">{{ PLATFORM_LABELS[match.platform] }}</span>
				</RouterLink>
				<RouterLink
					v-else-if="match.platform === 'modrinth' && match.modrinthId"
					:to="{ path: `/project/${encodeURIComponent(match.modrinthId)}`, query: route.query }"
					:title="match.name"
					class="flex min-w-0 items-center gap-2 font-semibold leading-[1.2] text-primary no-underline hover:underline"
				>
					<ModrinthPlatformIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="truncate">{{ PLATFORM_LABELS[match.platform] }}</span>
				</RouterLink>
				<a
					v-else
					:href="match.url"
					:title="match.name"
					target="_blank"
					rel="noopener nofollow ugc"
					class="flex min-w-0 items-center gap-2 font-semibold leading-[1.2] text-primary no-underline hover:underline"
				>
					<GlobeIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="truncate">{{ PLATFORM_LABELS[match.platform] }}</span>
					<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
				</a>

				<span
					v-if="match.downloads !== undefined"
					class="flex shrink-0 items-center gap-1 text-xs font-medium text-secondary"
				>
					<DownloadIcon aria-hidden="true" class="size-3.5 shrink-0" />
					{{ formatCompact(match.downloads) }}
				</span>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	CurseForgeIcon,
	DownloadIcon,
	ExternalIcon,
	GlobeIcon,
	LoaderCircleIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import { defineMessages, type ProjectSidebarVariant, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

import ModrinthPlatformIcon from '@/assets/icons/modrinth-platform.svg'

import { type ExternalPlatform, findOtherPlatforms } from './platform-matching'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const props = defineProps<{
	projectTitle: string
	projectSlug: string
	projectType: string
	authors: string[]
	currentPlatform?: 'modrinth' | 'curseforge'
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const route = useRoute()
const browse = computed(() => props.variant === 'browse')

const messages = defineMessages({
	title: { id: 'app.project.extras.platforms.title', defaultMessage: 'Other platforms' },
	loading: { id: 'app.project.extras.loading', defaultMessage: 'Loading' },
	loadError: {
		id: 'app.project.extras.platforms.load-error',
		defaultMessage: 'Failed to load other platforms',
	},
})

const PLATFORM_LABELS: Record<ExternalPlatform, string> = {
	modrinth: 'Modrinth',
	curseforge: 'CurseForge',
	hangar: 'Hangar',
	spigot: 'SpigotMC',
	smithed: 'Smithed',
}

const authorsKey = computed(() => [...props.authors].sort().join('|'))
const platformKey = computed(() => props.currentPlatform ?? 'modrinth')

const platformsQuery = useQuery(
	computed(() => ({
		queryKey: [
			'project',
			'extras',
			'platforms',
			platformKey.value,
			props.projectSlug || props.projectTitle,
			authorsKey.value,
		],
		queryFn: () =>
			findOtherPlatforms({
				name: props.projectTitle,
				slug: props.projectSlug,
				projectType: props.projectType,
				authors: props.authors,
				currentPlatform: props.currentPlatform,
			}),
		enabled: !!(props.projectSlug || props.projectTitle) && props.authors.length > 0,
		staleTime: 15 * 60_000,
		retry: false,
	})),
)

const matches = computed(() => platformsQuery.data.value ?? [])
const loading = computed(() => platformsQuery.isPending.value && props.authors.length > 0)
const error = computed(() => platformsQuery.isError.value)

const compactFormatter = new Intl.NumberFormat(undefined, {
	notation: 'compact',
	maximumFractionDigits: 1,
})

function formatCompact(value: number): string {
	return compactFormatter.format(value)
}
</script>
