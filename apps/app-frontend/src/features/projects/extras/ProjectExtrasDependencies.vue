<template>
	<div class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<div class="flex items-center justify-between gap-2">
			<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">
				{{ formatMessage(messages.title) }}
			</h3>
			<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
				{{ formatMessage(messages.title) }}
			</h2>
			<IconButton
				v-if="!loading && !error && roots.length > 0"
				v-tooltip="formatMessage(messages.openExplorer)"
				type="quiet"
				size="sm"
				:label="formatMessage(messages.openExplorer)"
				@click="emit('open-graph', $event)"
			>
				<ListTreeIcon aria-hidden="true" />
			</IconButton>
		</div>
		<div class="flex min-w-0 max-w-full flex-col gap-2.5" :class="browse ? 'text-sm' : ''">
			<div v-if="loading" class="flex items-center gap-2 text-secondary">
				<LoaderCircleIcon class="size-4 shrink-0 animate-spin" />
				<span>{{ formatMessage(messages.loading) }}</span>
			</div>
			<div v-else-if="error" class="flex items-center gap-2 text-secondary">
				<TriangleAlertIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.loadError) }}</span>
			</div>
			<div v-else-if="roots.length === 0" class="flex items-center gap-2 text-secondary">
				<XIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.none) }}</span>
			</div>
			<template v-else>
				<ul class="m-0 flex list-none flex-col gap-2.5 p-0">
					<DependencyNode
						v-for="dep in visibleRoots"
						:key="dep.project_id ?? dep.version_id"
						:dep="dep"
						:depth="0"
						:children-by-project-id="childrenByProjectId"
						:siblings-have-children="rootsHaveChildren"
						:platform="platform"
					/>
				</ul>
				<button
					v-if="hasMoreRoots"
					type="button"
					class="flex w-fit cursor-pointer items-center gap-1 border-none bg-transparent p-0 text-sm font-semibold text-secondary transition-transform active:scale-95 hover:text-primary"
					@click="showAll = !showAll"
				>
					<DropdownIcon
						aria-hidden="true"
						class="size-4 transition-transform"
						:class="{ 'rotate-180': showAll }"
					/>
					{{
						showAll
							? formatMessage(commonMessages.showLessButton)
							: formatMessage(commonMessages.showMoreCountButton, {
									count: roots.length - PREVIEW_LIMIT,
								})
					}}
				</button>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	DropdownIcon,
	ListTreeIcon,
	LoaderCircleIcon,
	TriangleAlertIcon,
	XIcon,
} from '@modrinth/assets'
import {
	commonMessages,
	defineMessages,
	IconButton,
	injectModrinthClient,
	type ProjectSidebarVariant,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'

import { fetchCurseforgeDependencyTree, fetchDependencyTree } from './dependency-tree'
import DependencyNode from './DependencyNode.vue'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const PREVIEW_LIMIT = 6

const props = defineProps<{
	projectId: string
	versionId?: string
	platform?: 'modrinth' | 'curseforge'
	variant?: ProjectSidebarVariant
}>()

const emit = defineEmits<{
	'open-graph': [event: MouseEvent]
}>()

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const browse = computed(() => props.variant === 'browse')
const showAll = ref(false)

watch(
	() => [props.projectId, props.versionId],
	() => {
		showAll.value = false
	},
)

const messages = defineMessages({
	title: { id: 'app.project.extras.dependencies.title', defaultMessage: 'Dependencies' },
	openExplorer: {
		id: 'app.project.extras.dependencies.open-explorer',
		defaultMessage: 'Open dependency graph',
	},
	loading: { id: 'app.project.extras.loading', defaultMessage: 'Loading' },
	loadError: {
		id: 'app.project.extras.dependencies.load-error',
		defaultMessage: 'Failed to load dependencies',
	},
	none: { id: 'app.project.extras.dependencies.none', defaultMessage: 'No dependencies' },
})

const treeQuery = useQuery(
	computed(() => ({
		queryKey: [
			'project',
			'extras',
			'dependency-tree',
			props.platform ?? 'modrinth',
			props.projectId,
			props.versionId ?? 'latest',
		],
		queryFn: () =>
			props.platform === 'curseforge'
				? fetchCurseforgeDependencyTree(props.projectId, props.versionId)
				: fetchDependencyTree(client, props.projectId, props.versionId),
		enabled: !!props.projectId,
		staleTime: 5 * 60_000,
		retry: false,
	})),
)

const roots = computed(() => treeQuery.data.value?.roots ?? [])
const hasMoreRoots = computed(() => roots.value.length > PREVIEW_LIMIT)
const visibleRoots = computed(() =>
	showAll.value ? roots.value : roots.value.slice(0, PREVIEW_LIMIT),
)
const childrenByProjectId = computed(() => treeQuery.data.value?.childrenByProjectId ?? new Map())
const loading = computed(() => treeQuery.isPending.value)
const error = computed(() => treeQuery.isError.value)
const rootsHaveChildren = computed(() =>
	visibleRoots.value.some(
		(dep) => (childrenByProjectId.value.get(dep.project_id) ?? []).length > 0,
	),
)
</script>
