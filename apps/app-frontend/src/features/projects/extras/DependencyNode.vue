<template>
	<li class="list-none">
		<div
			class="flex items-center gap-2"
			:style="depth > 0 ? { paddingLeft: `${depth * 18}px` } : {}"
		>
			<button
				v-if="children.length > 0"
				type="button"
				class="flex size-4 shrink-0 cursor-pointer items-center justify-center border-0 bg-transparent p-0 text-secondary hover:text-primary"
				:aria-expanded="expanded"
				:aria-label="expanded ? formatMessage(messages.collapse) : formatMessage(messages.expand)"
				@click="expanded = !expanded"
			>
				<ChevronRightIcon
					class="size-3.5 transition-transform duration-150 ease-out"
					:class="{ 'rotate-90': expanded }"
				/>
			</button>
			<div v-else-if="depth > 0 || siblingsHaveChildren" class="size-4 shrink-0" />

			<Avatar
				:src="dep.project?.icon_url"
				:alt="dep.project?.name ?? ''"
				size="1.375rem"
				no-shadow
				class="shrink-0"
			/>

			<RouterLink
				v-if="projectRoute"
				:to="projectRoute"
				class="min-w-0 flex-1 truncate font-medium text-primary no-underline hover:underline"
			>
				{{ dep.project?.name ?? dep.project_id }}
			</RouterLink>
			<span v-else class="min-w-0 flex-1 truncate text-secondary">
				{{ dep.project?.name ?? dep.project_id }}
			</span>

			<span
				class="shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold leading-tight"
				:class="badgeClass"
			>
				{{ typeLabel }}
			</span>
		</div>

		<ul v-if="expanded" class="m-0 mt-2.5 flex list-none flex-col gap-2.5 p-0">
			<DependencyNode
				v-for="child in children"
				:key="child.project_id ?? child.version_id"
				:dep="child"
				:depth="depth + 1"
				:children-by-project-id="childrenByProjectId"
				:siblings-have-children="childrenHaveGrandchildren"
				:platform="platform"
			/>
		</ul>
	</li>
</template>

<script setup lang="ts">
import { ChevronRightIcon } from '@modrinth/assets'
import { Avatar, defineMessages, useVIntl } from '@modrinth/ui'
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'

import type { EnrichedDep } from './dependency-tree'

defineOptions({ name: 'DependencyNode' })

const { formatMessage } = useVIntl()
const route = useRoute()

const messages = defineMessages({
	collapse: {
		id: 'app.project.extras.dependencies.collapse',
		defaultMessage: 'Collapse dependencies',
	},
	expand: { id: 'app.project.extras.dependencies.expand', defaultMessage: 'Expand dependencies' },
	required: { id: 'app.dependency-graph.required', defaultMessage: 'Required' },
	optional: { id: 'app.dependency-graph.optional', defaultMessage: 'Optional' },
	incompatible: { id: 'app.dependency-graph.incompatible', defaultMessage: 'Incompatible' },
	embedded: { id: 'app.dependency-graph.embedded', defaultMessage: 'Embedded' },
})

const props = defineProps<{
	dep: EnrichedDep
	depth: number
	childrenByProjectId: Map<string, EnrichedDep[]>
	siblingsHaveChildren?: boolean
	platform?: 'modrinth' | 'curseforge'
}>()

const expanded = ref(false)

const children = computed(() => props.childrenByProjectId.get(props.dep.project_id) ?? [])

const childrenHaveGrandchildren = computed(() =>
	children.value.some(
		(child) => (props.childrenByProjectId.get(child.project_id) ?? []).length > 0,
	),
)

const projectRoute = computed(() => {
	if (props.platform === 'curseforge') {
		if (!props.dep.project_id) return null
		return { path: `/curseforge/${encodeURIComponent(props.dep.project_id)}`, query: route.query }
	}
	const id = props.dep.project?.slug || props.dep.project_id
	if (!id) return null
	return { path: `/project/${encodeURIComponent(id)}`, query: route.query }
})

const typeLabel = computed(
	() =>
		({
			required: formatMessage(messages.required),
			optional: formatMessage(messages.optional),
			incompatible: formatMessage(messages.incompatible),
			embedded: formatMessage(messages.embedded),
		})[props.dep.dependency_type] ?? props.dep.dependency_type,
)

const badgeClass = computed(
	() =>
		({
			required: 'bg-brand-highlight text-brand',
			optional: 'bg-surface-4 text-secondary',
			embedded: 'bg-highlight-blue text-blue',
			incompatible: 'bg-highlight-red text-red',
		})[props.dep.dependency_type] ?? 'bg-surface-4 text-secondary',
)
</script>
