<template>
	<div class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">
			{{ formatMessage(messages.title) }}
		</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
			{{ formatMessage(messages.title) }}
		</h2>
		<div class="flex min-w-0 max-w-full flex-col gap-2.5" :class="browse ? 'text-sm' : ''">
			<div v-if="loading" class="flex items-center gap-2 text-secondary">
				<LoaderCircleIcon class="size-4 shrink-0 animate-spin" />
				<span>{{ formatMessage(messages.loading) }}</span>
			</div>
			<div v-else-if="error" class="flex items-center gap-2 text-secondary">
				<TriangleAlertIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.loadError) }}</span>
			</div>
			<div v-else-if="modpacks.length === 0" class="flex items-center gap-2 text-secondary">
				<XIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.none) }}</span>
			</div>
			<template v-else>
				<ul class="m-0 flex list-none flex-col gap-2.5 p-0">
					<li v-for="modpack in visibleModpacks" :key="modpack.project_id">
						<RouterLink
							:to="{
								path: `/project/${encodeURIComponent(modpack.slug || modpack.project_id)}`,
								query: route.query,
							}"
							class="flex w-full min-w-0 items-center gap-2.5 text-primary no-underline hover:underline"
						>
							<Avatar :src="modpack.icon_url" alt="" size="1.5rem" no-shadow class="shrink-0" />
							<span class="min-w-0 flex-1 truncate font-medium">
								{{ modpack.title }}
							</span>
						</RouterLink>
					</li>
				</ul>
				<button
					v-if="hasMore"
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
									count: modpacks.length - PREVIEW_LIMIT,
								})
					}}
				</button>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import { DropdownIcon, LoaderCircleIcon, TriangleAlertIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	commonMessages,
	defineMessages,
	injectModrinthClient,
	type ProjectSidebarVariant,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const PREVIEW_LIMIT = 6

const props = defineProps<{
	projectId: string
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const route = useRoute()
const browse = computed(() => props.variant === 'browse')
const showAll = ref(false)

watch(
	() => props.projectId,
	() => {
		showAll.value = false
	},
)

const messages = defineMessages({
	title: { id: 'app.project.extras.modpacks.title', defaultMessage: 'Modpacks' },
	loading: { id: 'app.project.extras.loading', defaultMessage: 'Loading' },
	loadError: {
		id: 'app.project.extras.modpacks.load-error',
		defaultMessage: 'Failed to load modpacks',
	},
	none: { id: 'app.project.extras.modpacks.none', defaultMessage: 'No modpacks found' },
})

const modpacksQuery = useQuery(
	computed(() => ({
		queryKey: ['project', 'extras', 'modpacks', props.projectId],
		queryFn: async () => {
			const result = await client.labrinth.projects_v2.search({
				new_filters: `compatible_dependency_project_ids = \`${props.projectId}\` AND project_types = \`modpack\``,
				limit: 30,
				index: 'downloads',
			})
			return result.hits
		},
		enabled: !!props.projectId,
		staleTime: 10 * 60_000,
		retry: false,
	})),
)

const modpacks = computed(() => modpacksQuery.data.value ?? [])
const hasMore = computed(() => modpacks.value.length > PREVIEW_LIMIT)
const visibleModpacks = computed(() =>
	showAll.value ? modpacks.value : modpacks.value.slice(0, PREVIEW_LIMIT),
)
const loading = computed(() => modpacksQuery.isPending.value)
const error = computed(() => modpacksQuery.isError.value)
</script>
