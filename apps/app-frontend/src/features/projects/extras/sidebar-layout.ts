import { computed, ref } from 'vue'

export const SIDEBAR_HEADING_CLASS =
	'm-0 flex h-6 items-center text-base font-semibold text-contrast'

export type SidebarCardId =
	| 'compatibility'
	| 'links'
	| 'tags'
	| 'creators'
	| 'details'
	| 'tools'
	| 'dependencies'
	| 'modpacks'
	| 'platforms'
	| 'repository'
	| 'discord'
	| 'modgrade'

export const DEFAULT_SIDEBAR_ORDER: SidebarCardId[] = [
	'compatibility',
	'links',
	'tags',
	'creators',
	'details',
	'tools',
	'dependencies',
	'modpacks',
	'platforms',
	'repository',
	'discord',
	'modgrade',
]

const STORAGE_KEY = 'noctrinth-project-sidebar-layout-v2'

interface StoredLayout {
	order: SidebarCardId[]
	hidden: SidebarCardId[]
}

function normalizeOrder(raw: unknown): SidebarCardId[] {
	const valid = new Set<string>(DEFAULT_SIDEBAR_ORDER)
	const seen = new Set<SidebarCardId>()
	const out: SidebarCardId[] = []
	if (Array.isArray(raw)) {
		for (const id of raw) {
			if (typeof id === 'string' && valid.has(id) && !seen.has(id as SidebarCardId)) {
				seen.add(id as SidebarCardId)
				out.push(id as SidebarCardId)
			}
		}
	}
	for (const id of DEFAULT_SIDEBAR_ORDER) {
		if (!seen.has(id)) out.push(id)
	}
	return out
}

function normalizeHidden(raw: unknown): SidebarCardId[] {
	const valid = new Set<string>(DEFAULT_SIDEBAR_ORDER)
	if (!Array.isArray(raw)) return []
	return [
		...new Set(raw.filter((id): id is SidebarCardId => typeof id === 'string' && valid.has(id))),
	]
}

function loadLayout(): StoredLayout {
	try {
		const raw = localStorage.getItem(STORAGE_KEY)
		if (!raw) return { order: [...DEFAULT_SIDEBAR_ORDER], hidden: [] }
		const parsed = JSON.parse(raw) as Partial<StoredLayout>
		return {
			order: normalizeOrder(parsed.order),
			hidden: normalizeHidden(parsed.hidden),
		}
	} catch {
		return { order: [...DEFAULT_SIDEBAR_ORDER], hidden: [] }
	}
}

function saveLayout(layout: StoredLayout) {
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(layout))
	} catch {
		// Ignore storage quota or privacy mode errors.
	}
}

const initial = loadLayout()
const order = ref<SidebarCardId[]>(initial.order)
const hidden = ref<Set<SidebarCardId>>(new Set(initial.hidden))

export function useProjectSidebarLayout() {
	const isEditing = ref(false)
	let snapshot: StoredLayout | null = null

	function persist() {
		saveLayout({ order: [...order.value], hidden: [...hidden.value] })
	}

	function enterEditMode() {
		snapshot = { order: [...order.value], hidden: [...hidden.value] }
		isEditing.value = true
	}

	function finishEditMode() {
		snapshot = null
		isEditing.value = false
		persist()
	}

	function revertEditMode() {
		if (snapshot) {
			order.value = [...snapshot.order]
			hidden.value = new Set(snapshot.hidden)
		}
		snapshot = null
		isEditing.value = false
		persist()
	}

	function resetToDefaults() {
		order.value = [...DEFAULT_SIDEBAR_ORDER]
		hidden.value = new Set()
		persist()
	}

	function isHidden(id: SidebarCardId): boolean {
		return hidden.value.has(id)
	}

	function toggleHidden(id: SidebarCardId) {
		const next = new Set(hidden.value)
		if (next.has(id)) next.delete(id)
		else next.add(id)
		hidden.value = next
		persist()
	}

	function applySubsetOrder(subset: SidebarCardId[]) {
		const subsetSet = new Set(subset)
		let cursor = 0
		const next = order.value.map((id) => (subsetSet.has(id) ? subset[cursor++]! : id))
		order.value = normalizeOrder(next)
		persist()
	}

	const orderedCards = computed(() => order.value)

	return {
		isEditing,
		orderedCards,
		isHidden,
		enterEditMode,
		finishEditMode,
		revertEditMode,
		resetToDefaults,
		toggleHidden,
		applySubsetOrder,
	}
}
