<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.title)"
		:closable="true"
		:no-padding="true"
		max-width="min(96vw, 1400px)"
		width="min(92vw, 1300px)"
		:on-hide="close"
	>
		<div
			class="relative overflow-hidden"
			style="height: 640px"
			@mousemove="onMouseMove"
			@mouseup="onMouseUp"
			@mouseleave="onCanvasMouseLeave"
		>
			<svg
				ref="svgRef"
				class="block h-full w-full"
				:class="panning ? 'cursor-grabbing' : 'cursor-grab'"
			>
				<defs>
					<pattern
						id="noctrinth-explorer-grid"
						x="0"
						y="0"
						width="28"
						height="28"
						patternUnits="userSpaceOnUse"
					>
						<circle cx="14" cy="14" r="0.7" class="fill-surface-5" />
					</pattern>
					<marker
						id="noctrinth-arrow-required"
						markerWidth="8"
						markerHeight="7"
						refX="7"
						refY="3.5"
						orient="auto"
						markerUnits="userSpaceOnUse"
					>
						<path d="M 0 0 L 8 3.5 L 0 7 Z" class="fill-brand" />
					</marker>
					<marker
						id="noctrinth-arrow-optional"
						markerWidth="8"
						markerHeight="7"
						refX="7"
						refY="3.5"
						orient="auto"
						markerUnits="userSpaceOnUse"
					>
						<path d="M 0 0 L 8 3.5 L 0 7 Z" class="fill-secondary" />
					</marker>
					<marker
						id="noctrinth-arrow-embedded"
						markerWidth="8"
						markerHeight="7"
						refX="7"
						refY="3.5"
						orient="auto"
						markerUnits="userSpaceOnUse"
					>
						<path d="M 0 0 L 8 3.5 L 0 7 Z" class="fill-blue" />
					</marker>
					<clipPath id="noctrinth-clip-root">
						<circle :r="ROOT_NODE_RADIUS" />
					</clipPath>
					<clipPath id="noctrinth-clip-node">
						<circle :r="NODE_RADIUS" />
					</clipPath>
				</defs>

				<rect width="100%" height="100%" fill="url(#noctrinth-explorer-grid)" />

				<g v-if="!initialLoading" :ref="setViewportEl">
					<g class="pointer-events-none">
						<path
							v-for="edge in visibleEdges"
							:key="edgeKey(edge)"
							:ref="(el) => setEdgeEl(edgeKey(edge), el as Element | null)"
							:d="computeEdgePath(edge, edgeOffsets.get(edgeKey(edge)) ?? 0)"
							class="fill-none transition-opacity duration-150 ease-in-out"
							:class="{
								'stroke-brand': edge.type === 'required',
								'stroke-secondary': edge.type === 'optional',
								'stroke-blue': edge.type === 'embedded',
							}"
							stroke-width="1"
							:stroke-dasharray="edge.type === 'optional' ? '4 3' : undefined"
							stroke-linecap="round"
							:marker-end="`url(#noctrinth-arrow-${edge.type})`"
						/>
					</g>

					<g
						v-for="node in visibleNodes"
						:key="node.id"
						:ref="(el) => setNodeEl(node.id, el as Element | null)"
						:style="{ transform: `translate(${node.x}px, ${node.y}px)` }"
						:class="[draggingNodeId === node.id ? 'cursor-grabbing' : 'cursor-pointer', 'group']"
						@mousedown.stop="onNodeDragStart($event, node)"
						@mouseenter="onNodeMouseEnter(node)"
						@mouseleave="onNodeMouseLeave(node)"
					>
						<a
							:ref="(el) => setDimEl(node.id, el as Element | null)"
							href="#"
							@click="onNodeLinkClick($event, node)"
						>
							<circle
								:r="getNodeRadius(node) + 5"
								class="dep-hover-ring fill-none stroke-primary [stroke-width:1.5] opacity-0 group-hover:opacity-100 transition-opacity duration-150 ease-in-out pointer-events-none"
							/>

							<circle
								:r="getNodeRadius(node)"
								class="fill-surface-4 stroke-surface-5 [stroke-width:1.5]"
							/>

							<text
								text-anchor="middle"
								dominant-baseline="central"
								:font-size="node.isRoot ? '17' : '13'"
								font-weight="bold"
								class="fill-secondary pointer-events-none select-none"
							>
								{{ (node.project?.name ?? node.id).charAt(0).toUpperCase() }}
							</text>

							<image
								v-if="node.project?.icon_url"
								:href="node.project.icon_url"
								:x="-getNodeRadius(node)"
								:y="-getNodeRadius(node)"
								:width="getNodeRadius(node) * 2"
								:height="getNodeRadius(node) * 2"
								:clip-path="node.isRoot ? 'url(#noctrinth-clip-root)' : 'url(#noctrinth-clip-node)'"
								class="pointer-events-none"
							/>

							<circle
								:r="getNodeRadius(node)"
								class="dep-dim-overlay fill-surface-1 pointer-events-none opacity-0 transition-opacity duration-150 ease-in-out"
							/>

							<text
								:y="getNodeRadius(node) + 14"
								text-anchor="middle"
								:font-size="node.isRoot ? '12' : '10'"
								:font-weight="node.isRoot ? '600' : '400'"
								class="dep-dim-target fill-primary pointer-events-none select-none transition-opacity duration-150 ease-in-out"
							>
								{{ clamp(node.project?.name ?? node.id, 22) }}
							</text>
						</a>
					</g>
				</g>

				<text
					v-if="!initialLoading && !loadFailed && nodes.length <= 1"
					x="50%"
					y="50%"
					text-anchor="middle"
					dominant-baseline="central"
					class="fill-secondary"
					font-size="14"
				>
					{{ formatMessage(messages.noDependencies) }}
				</text>
			</svg>

			<div
				v-if="initialLoading"
				class="absolute inset-0 flex items-center justify-center pointer-events-none"
			>
				<div class="flex w-64 max-w-[70%] flex-col gap-2">
					<div class="flex items-center justify-between text-sm text-secondary">
						<span>{{ formatMessage(messages.loading) }}</span>
						<span>{{ Math.round(loadingProgress) }}%</span>
					</div>
					<div class="h-1.5 w-full overflow-hidden rounded-full bg-surface-5">
						<div
							class="h-full rounded-full bg-brand transition-[width] duration-300 ease-out"
							:style="{ width: `${loadingProgress}%` }"
						/>
					</div>
				</div>
			</div>

			<div
				v-if="!initialLoading && loadFailed"
				class="absolute inset-0 flex flex-col items-center justify-center gap-3"
				role="alert"
			>
				<span class="text-secondary">{{ formatMessage(messages.loadError) }}</span>
				<Button size="sm" @click="initGraph()">{{
					formatMessage(commonMessages.retryButton)
				}}</Button>
			</div>

			<div v-if="!initialLoading && nodes.length > 1" class="absolute right-3 top-3 w-64">
				<Input
					v-model="searchQuery"
					type="text"
					:icon="SearchIcon"
					:placeholder="formatMessage(messages.search)"
					clearable
				/>
			</div>

			<div
				v-if="!initialLoading && maxDepth > 0"
				class="absolute left-3 top-3 flex w-72 flex-col gap-2 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-3 text-sm shadow-xl"
			>
				<span class="text-secondary">
					{{ formatMessage(messages.depth) }}
				</span>
				<Slider
					:model-value="depthLimit"
					:min="0"
					:max="maxDepth"
					:step="1"
					@update:model-value="setDepthLimit"
				/>
			</div>

			<div
				v-if="!initialLoading && nodes.length > 1"
				class="absolute bottom-3 left-3 flex flex-col gap-2 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-3 text-sm shadow-xl"
			>
				<div
					v-for="item in LEGEND"
					:key="item.type"
					class="flex items-center justify-between gap-5"
				>
					<span class="flex items-center gap-2">
						<span class="size-2.5 shrink-0 rounded-full" :style="{ backgroundColor: item.color }" />
						<span class="text-secondary">{{ item.label }}</span>
					</span>
					<Toggle
						:model-value="!hiddenTypes.has(item.type)"
						small
						@update:model-value="toggleType(item.type)"
					/>
				</div>
			</div>

			<div class="absolute bottom-3 right-3 flex items-center gap-1.5">
				<IconButton
					v-tooltip="formatMessage(messages.centerView)"
					:label="formatMessage(messages.centerView)"
					@click="zoomToFit()"
				>
					<ExpandIcon aria-hidden="true" />
				</IconButton>
				<IconButton
					v-tooltip="formatMessage(messages.reset)"
					:label="formatMessage(messages.reset)"
					@click="initGraph()"
				>
					<UpdatedIcon aria-hidden="true" />
				</IconButton>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import { ExpandIcon, SearchIcon, UpdatedIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	IconButton,
	injectModrinthClient,
	Input,
	NewModal,
	Slider,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import {
	buildEnrichedDeps,
	type EnrichedDep,
	fetchCurseforgeDependencyGraphLayer,
	fetchCurseforgeDependencyGraphRoot,
	fetchDependencyGraphLayer,
	fetchDependencyGraphRoot,
	indexProjectsById,
	isGraphDependency,
} from './extras/dependency-tree'
import {
	type GraphEdge,
	type GraphNode,
	NODE_RADIUS,
	ROOT_NODE_RADIUS,
	useForceGraph,
} from './extras/use-force-graph'

const props = defineProps<{
	projectId: string
	projectName: string
	projectIcon?: string | null
	platform?: 'modrinth' | 'curseforge'
}>()

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const route = useRoute()
const router = useRouter()

const messages = defineMessages({
	title: { id: 'app.dependency-graph.title', defaultMessage: 'Dependency graph' },
	noDependencies: {
		id: 'app.dependency-graph.no-dependencies',
		defaultMessage: 'This version lists no dependencies.',
	},
	centerView: { id: 'app.dependency-graph.center-view', defaultMessage: 'Center view' },
	reset: { id: 'app.dependency-graph.reset', defaultMessage: 'Reset' },
	depth: { id: 'app.dependency-graph.depth', defaultMessage: 'Depth' },
	required: { id: 'app.dependency-graph.required', defaultMessage: 'Required' },
	optional: { id: 'app.dependency-graph.optional', defaultMessage: 'Optional' },
	embedded: { id: 'app.dependency-graph.embedded', defaultMessage: 'Embedded' },
	loading: { id: 'app.dependency-graph.loading', defaultMessage: 'Loading' },
	loadError: { id: 'app.dependency-graph.load-error', defaultMessage: 'Could not load versions.' },
	search: { id: 'app.dependency-graph.search', defaultMessage: 'Search dependencies' },
})

type DepType = GraphEdge['type']

const LEGEND = computed<{ type: DepType; color: string; label: string }[]>(() => [
	{
		type: 'required',
		color: 'var(--color-brand)',
		label: formatMessage(messages.required),
	},
	{
		type: 'optional',
		color: 'var(--color-secondary)',
		label: formatMessage(messages.optional),
	},
	{
		type: 'embedded',
		color: 'var(--color-blue)',
		label: formatMessage(messages.embedded),
	},
])

const modal = ref<InstanceType<typeof NewModal>>()
const svgRef = ref<SVGSVGElement | null>(null)
const initialLoading = ref(false)
const loadFailed = ref(false)
const loadingProgress = ref(0)
const hiddenTypes = ref(new Set<DepType>())
const activeVersionId = ref<string | undefined>(undefined)
let initRunId = 0

const {
	nodes,
	edges,
	panning,
	draggingNodeId,
	nodeById,
	edgeElements,
	edgeOffsets,
	getNodeRadius,
	edgeKey,
	computeEdgePath,
	setNodeEl,
	setEdgeEl,
	setViewportEl,
	recomputeEdgeOffsets,
	startSimulation,
	setActiveAccessors,
	zoomToFit,
	setViewport,
	setAutoFit,
	reset,
	addNode,
	addEdge,
	onNodeMouseDown,
	onMouseMove,
	onMouseUp,
	getDragMoved,
} = useForceGraph(() => svgRef.value)

const maxDepth = computed(() => nodes.value.reduce((max, node) => Math.max(max, node.depth), 0))
const depthLimit = ref(0)

function refreshSimulation(fit: boolean) {
	if (fit) setAutoFit(true)
	startSimulation(0.4)
}

function toggleType(type: DepType) {
	const next = new Set(hiddenTypes.value)
	if (next.has(type)) next.delete(type)
	else next.add(type)
	hiddenTypes.value = next
	refreshSimulation(false)
}

function setDepthLimit(value: number) {
	depthLimit.value = value
	refreshSimulation(true)
}

const typeVisibleEdges = computed(() =>
	edges.value.filter((edge) => !hiddenTypes.value.has(edge.type)),
)

const visibleNodeIds = computed(() => {
	const reachable = new Set<string>()
	const root = nodes.value.find((node) => node.isRoot)
	if (!root) return reachable

	const adjacency = new Map<string, string[]>()
	const addNeighbour = (from: string, to: string) => {
		const list = adjacency.get(from)
		if (list) list.push(to)
		else adjacency.set(from, [to])
	}
	for (const edge of typeVisibleEdges.value) {
		addNeighbour(edge.source, edge.target)
		addNeighbour(edge.target, edge.source)
	}

	const queue = [root.id]
	reachable.add(root.id)
	for (let i = 0; i < queue.length; i++) {
		for (const neighbour of adjacency.get(queue[i]!) ?? []) {
			if (reachable.has(neighbour)) continue
			if ((nodeById.get(neighbour)?.depth ?? 0) > depthLimit.value) continue
			reachable.add(neighbour)
			queue.push(neighbour)
		}
	}
	return reachable
})

const visibleNodes = computed(() => nodes.value.filter((node) => visibleNodeIds.value.has(node.id)))

const visibleEdges = computed(() =>
	typeVisibleEdges.value.filter(
		(edge) => visibleNodeIds.value.has(edge.source) && visibleNodeIds.value.has(edge.target),
	),
)

setActiveAccessors(
	() => visibleNodes.value,
	() => visibleEdges.value,
)

const hoveredNodeId = ref<string | null>(null)
const searchQuery = ref('')

const searchMatches = computed(() => {
	const query = searchQuery.value.trim().toLowerCase()
	if (!query) return []
	return visibleNodes.value.filter((node) =>
		(node.project?.name ?? node.id).toLowerCase().includes(query),
	)
})

const dimElements = new Map<string, Element>()
function setDimEl(id: string, el: Element | null) {
	if (el) dimElements.set(id, el)
	else dimElements.delete(id)
}

let appliedDimmedNodeIds = new Set<string>()
let appliedDimmedEdgeKeys = new Set<string>()
let hoverFrame: number | null = null

function diffClass<E extends Element>(
	prev: Set<string>,
	next: Set<string>,
	elements: Map<string, E>,
	className: string,
) {
	for (const key of prev) if (!next.has(key)) elements.get(key)?.classList.remove(className)
	for (const key of next) if (!prev.has(key)) elements.get(key)?.classList.add(className)
}

function applyHoverState() {
	const searching = searchQuery.value.trim().length > 0
	const nodeId = hoveredNodeId.value
	const searchMatchIds = searching ? new Set(searchMatches.value.map((node) => node.id)) : null

	let highlighted: Set<string> | null = searchMatchIds ? new Set(searchMatchIds) : null
	if (nodeId) {
		highlighted ??= new Set()
		highlighted.add(nodeId)
		for (const edge of visibleEdges.value) {
			if (edge.source === nodeId) highlighted.add(edge.target)
		}
	}

	const nextDimmedNodes = new Set<string>()
	if (highlighted) {
		for (const node of visibleNodes.value) {
			if (!highlighted.has(node.id)) nextDimmedNodes.add(node.id)
		}
	}
	diffClass(appliedDimmedNodeIds, nextDimmedNodes, dimElements, 'dep-dimmed')
	appliedDimmedNodeIds = nextDimmedNodes

	const nextDimmedEdges = new Set<string>()
	if (highlighted) {
		for (const edge of visibleEdges.value) {
			const bySearch =
				!!searchMatchIds && (searchMatchIds.has(edge.source) || searchMatchIds.has(edge.target))
			const byHover = edge.source === nodeId
			if (!bySearch && !byHover) nextDimmedEdges.add(edgeKey(edge))
		}
	}
	diffClass(appliedDimmedEdgeKeys, nextDimmedEdges, edgeElements, 'dep-dimmed')
	appliedDimmedEdgeKeys = nextDimmedEdges
}

function scheduleHoverUpdate() {
	if (hoverFrame !== null) return
	hoverFrame = window.requestAnimationFrame(() => {
		hoverFrame = null
		applyHoverState()
	})
}

let searchZoomTimer: ReturnType<typeof setTimeout> | null = null
watch(searchQuery, () => {
	scheduleHoverUpdate()
	if (searchZoomTimer !== null) clearTimeout(searchZoomTimer)
	searchZoomTimer = setTimeout(() => {
		searchZoomTimer = null
		const matches = searchMatches.value
		if (matches.length > 0) zoomToFit(true, 100, matches)
	}, 400)
})

function onNodeDragStart(event: MouseEvent, node: GraphNode) {
	onNodeMouseDown(event, node)
	hoveredNodeId.value = node.id
}

function onNodeMouseEnter(node: GraphNode) {
	if (draggingNodeId.value && draggingNodeId.value !== node.id) return
	hoveredNodeId.value = node.id
}

function onNodeMouseLeave(node: GraphNode) {
	if (draggingNodeId.value === node.id) return
	if (hoveredNodeId.value === node.id) hoveredNodeId.value = null
}

function onCanvasMouseLeave() {
	onMouseUp()
	hoveredNodeId.value = null
}

watch(hoveredNodeId, scheduleHoverUpdate)

watch([visibleNodeIds, visibleEdges], () => {
	if (hoveredNodeId.value && !visibleNodeIds.value.has(hoveredNodeId.value)) {
		hoveredNodeId.value = null
	}
	scheduleHoverUpdate()
})

watch(
	() => props.projectId,
	() => {
		modal.value?.hide()
	},
)

onUnmounted(() => {
	if (hoverFrame !== null) window.cancelAnimationFrame(hoverFrame)
	if (searchZoomTimer !== null) clearTimeout(searchZoomTimer)
})

function clamp(s: string, max: number): string {
	return s.length > max ? `${s.slice(0, max - 1)}…` : s
}

function addDepsToGraph(sourceId: string, deps: EnrichedDep[], depth: number) {
	const source = nodeById.get(sourceId)
	const sx = source?.x ?? 0
	const sy = source?.y ?? 0

	const seen = new Set<string>()
	const toCreate = deps.filter((dep) => {
		if (dep.project_id === sourceId || nodeById.has(dep.project_id) || seen.has(dep.project_id)) {
			return false
		}
		seen.add(dep.project_id)
		return true
	})

	toCreate.forEach((dep, i) => {
		const angle = (i / Math.max(toCreate.length, 1)) * 2 * Math.PI
		const r = 80 + 30 * Math.floor(i / 8)
		addNode({
			id: dep.project_id,
			x: sx + r * Math.cos(angle),
			y: sy + r * Math.sin(angle),
			vx: 0,
			vy: 0,
			fx: null,
			fy: null,
			project: dep.project,
			isRoot: false,
			depth,
		})
	})

	for (const dep of deps) {
		if (dep.project_id === sourceId) continue
		addEdge({
			source: sourceId,
			target: dep.project_id,
			type: dep.dependency_type as GraphEdge['type'],
		})
	}
}

async function initGraph() {
	const runId = ++initRunId
	reset()
	hoveredNodeId.value = null
	searchQuery.value = ''
	appliedDimmedNodeIds = new Set()
	appliedDimmedEdgeKeys = new Set()
	hiddenTypes.value = new Set()
	initialLoading.value = true
	loadFailed.value = false
	loadingProgress.value = 0

	try {
		const isCurseforge = props.platform === 'curseforge'
		const knownCurseforgeProjects = new Map<
			string,
			import('@modrinth/api-client').Labrinth.Projects.v3.Project
		>()

		let rootProject: import('@modrinth/api-client').Labrinth.Projects.v3.Project
		let rootDependencies: import('./extras/dependency-tree').RawDep[]

		if (isCurseforge) {
			const root = await fetchCurseforgeDependencyGraphRoot(
				props.projectId,
				props.projectName,
				props.projectIcon,
				activeVersionId.value,
			)
			rootProject = root.project
			rootDependencies = root.dependencies
			for (const [id, project] of root.knownProjectsById) {
				knownCurseforgeProjects.set(id, project)
			}
		} else {
			const root = await fetchDependencyGraphRoot(client, props.projectId, activeVersionId.value)
			rootProject = root.project
			rootDependencies = root.dependencies
		}
		if (runId !== initRunId) return

		const rootId = rootProject.id
		addNode({
			id: rootId,
			x: 0,
			y: 0,
			vx: 0,
			vy: 0,
			fx: null,
			fy: null,
			project: rootProject,
			isRoot: true,
			depth: 0,
		})

		const expandedProjectIds = new Set([rootId])
		let frontier = [{ sourceId: rootId, dependencies: rootDependencies }]

		while (frontier.length > 0) {
			const dependencyTargets = frontier.flatMap(({ dependencies }) =>
				dependencies.filter(isGraphDependency),
			)
			const unexpandedDependencies = dependencyTargets.filter(
				(dependency) => !expandedProjectIds.has(dependency.project_id),
			)

			const discovered = expandedProjectIds.size + unexpandedDependencies.length
			loadingProgress.value = Math.max(
				loadingProgress.value,
				discovered > 0 ? (expandedProjectIds.size / discovered) * 100 : 100,
			)

			let projects: import('@modrinth/api-client').Labrinth.Projects.v3.Project[]
			let dependenciesByProjectId: Map<string, import('./extras/dependency-tree').RawDep[]>

			if (isCurseforge) {
				const layer = await fetchCurseforgeDependencyGraphLayer(
					unexpandedDependencies,
					knownCurseforgeProjects,
				)
				projects = layer.projects
				dependenciesByProjectId = layer.dependenciesByProjectId
				for (const [id, project] of layer.discoveredProjectsById) {
					if (!knownCurseforgeProjects.has(id)) {
						knownCurseforgeProjects.set(id, project)
					}
				}
			} else {
				const layer = await fetchDependencyGraphLayer(client, unexpandedDependencies)
				projects = layer.projects
				dependenciesByProjectId = layer.dependenciesByProjectId
			}
			if (runId !== initRunId) return

			const projectsById = indexProjectsById(projects)
			projectsById.set(rootId, rootProject)
			for (const [id, project] of knownCurseforgeProjects) {
				if (!projectsById.has(id)) {
					projectsById.set(id, project)
				}
			}

			for (const { sourceId, dependencies } of frontier) {
				const source = nodeById.get(sourceId)
				addDepsToGraph(
					sourceId,
					buildEnrichedDeps(dependencies, projectsById),
					(source?.depth ?? 0) + 1,
				)
			}

			for (const dependency of unexpandedDependencies) {
				expandedProjectIds.add(dependency.project_id)
			}
			frontier = projects.map((project) => ({
				sourceId: project.id,
				dependencies: dependenciesByProjectId.get(project.id) ?? [],
			}))
		}

		depthLimit.value = maxDepth.value
		recomputeEdgeOffsets()
		setAutoFit(true)
		startSimulation()
	} catch (err) {
		if (runId !== initRunId) return
		console.error('[Noctrinth] Failed to load dependency graph:', err)
		loadFailed.value = true
	} finally {
		if (runId === initRunId) {
			initialLoading.value = false
		}
	}
}

function onNodeLinkClick(event: MouseEvent, node: GraphNode) {
	event.preventDefault()
	if (getDragMoved() || node.isRoot) return
	modal.value?.hide()
	if (props.platform === 'curseforge') {
		void router.push({
			path: `/curseforge/${encodeURIComponent(node.id)}`,
			query: route.query,
		})
		return
	}
	const targetId = node.project?.slug || node.id
	void router.push({
		path: `/project/${encodeURIComponent(targetId)}`,
		query: route.query,
	})
}

async function show(event?: MouseEvent, versionId?: string) {
	activeVersionId.value = versionId
	modal.value?.show(event)
	await nextTick()
	const w = svgRef.value?.clientWidth ?? 960
	const h = svgRef.value?.clientHeight ?? 580
	setViewport(w / 2, h / 2, 1)
	void initGraph()
}

function close() {
	initRunId++
	reset()
}

defineExpose({ show })
</script>

<style scoped>
.dep-dimmed .dep-dim-target,
path.dep-dimmed {
	opacity: 0.2;
}

.dep-dimmed .dep-dim-overlay {
	opacity: 0.6;
}

.dep-dimmed .dep-hover-ring {
	opacity: 0 !important;
}
</style>
