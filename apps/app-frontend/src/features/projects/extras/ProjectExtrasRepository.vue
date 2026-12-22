<template>
	<div v-if="repoInfo" class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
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
			<template v-else>
				<template v-for="row in statRows" :key="row.key">
					<a
						v-if="row.href"
						:href="row.href"
						target="_blank"
						rel="noopener nofollow ugc"
						class="flex w-fit max-w-full items-center gap-2 font-normal leading-[1.2] text-primary no-underline hover:underline"
					>
						<component :is="row.icon" aria-hidden="true" class="size-4 shrink-0" />
						<span class="truncate">{{ row.text }}</span>
						<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
					</a>
					<div v-else class="flex items-center gap-2 leading-[1.2] text-primary">
						<component :is="row.icon" aria-hidden="true" class="size-4 shrink-0" />
						<span class="truncate">{{ row.text }}</span>
					</div>
				</template>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	ExternalIcon,
	GitForkIcon,
	IssuesIcon,
	LoaderCircleIcon,
	StarIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import { defineMessages, type ProjectSidebarVariant, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { type Component, computed, defineComponent, h } from 'vue'

import {
	detectRepository,
	fetchRepositoryStats,
	getRepositoryLinks,
	type RepositoryInfo,
} from './external-apis'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const GitPullRequestIcon = defineComponent({
	name: 'GitPullRequestIcon',
	render() {
		return h(
			'svg',
			{
				viewBox: '0 0 24 24',
				fill: 'none',
				stroke: 'currentColor',
				'stroke-width': '2',
				'stroke-linecap': 'round',
				'stroke-linejoin': 'round',
			},
			[
				h('circle', { cx: '18', cy: '18', r: '3' }),
				h('circle', { cx: '6', cy: '6', r: '3' }),
				h('path', { d: 'M13 6h3a2 2 0 0 1 2 2v7' }),
				h('line', { x1: '6', y1: '9', x2: '6', y2: '21' }),
			],
		)
	},
})

const props = defineProps<{
	sourceUrl?: string | null
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const browse = computed(() => props.variant === 'browse')

const messages = defineMessages({
	title: { id: 'app.project.extras.repository.title', defaultMessage: 'Repository' },
	loading: { id: 'app.project.extras.loading', defaultMessage: 'Loading' },
	loadError: {
		id: 'app.project.extras.repository.load-error',
		defaultMessage: 'Failed to load repository data',
	},
	stars: {
		id: 'app.project.extras.repository.stars',
		defaultMessage: '{count, plural, one {# star} other {# stars}}',
	},
	openIssues: {
		id: 'app.project.extras.repository.open-issues',
		defaultMessage: '{count, plural, one {# open issue} other {# open issues}}',
	},
	openPRs: {
		id: 'app.project.extras.repository.open-prs',
		defaultMessage: '{count, plural, one {# open pull request} other {# open pull requests}}',
	},
	forks: {
		id: 'app.project.extras.repository.forks',
		defaultMessage: '{count, plural, one {# fork} other {# forks}}',
	},
})

const repoInfo = computed(() => detectRepository(props.sourceUrl))

const statsQuery = useQuery(
	computed(() => ({
		queryKey: [
			'project',
			'extras',
			'repository-stats',
			repoInfo.value?.platform,
			repoInfo.value?.repo,
		],
		queryFn: () => fetchRepositoryStats(repoInfo.value as RepositoryInfo),
		enabled: repoInfo.value !== null,
		staleTime: 15 * 60_000,
		retry: false,
	})),
)

const stats = computed(() => statsQuery.data.value ?? null)
const loading = computed(() => statsQuery.isPending.value)
const error = computed(() => statsQuery.isError.value)

const statRows = computed(() => {
	if (!stats.value || !repoInfo.value) return []
	const links = getRepositoryLinks(repoInfo.value.platform, repoInfo.value.repoUrl)
	const rows: { key: string; icon: Component; text: string; href?: string }[] = []

	if (stats.value.stars !== undefined) {
		rows.push({
			key: 'stars',
			icon: StarIcon,
			text: formatMessage(messages.stars, { count: stats.value.stars }),
			href: links.stars,
		})
	}
	if (stats.value.issues !== undefined) {
		rows.push({
			key: 'issues',
			icon: IssuesIcon,
			text: formatMessage(messages.openIssues, { count: stats.value.issues }),
			href: links.issues,
		})
	}
	if (stats.value.prs !== undefined) {
		rows.push({
			key: 'prs',
			icon: GitPullRequestIcon,
			text: formatMessage(messages.openPRs, { count: stats.value.prs }),
			href: links.prs,
		})
	}
	if (stats.value.forks !== undefined) {
		rows.push({
			key: 'forks',
			icon: GitForkIcon,
			text: formatMessage(messages.forks, { count: stats.value.forks }),
			href: links.forks,
		})
	}

	return rows
})
</script>
