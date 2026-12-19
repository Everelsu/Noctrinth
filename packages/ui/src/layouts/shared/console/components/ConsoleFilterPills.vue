<template>
	<div class="flex flex-wrap items-center gap-2">
		<DropdownFilterBar
			v-model="selectedFilters"
			:categories="[]"
			:quick-filters="quickFilters"
			:show-label="false"
			:show-add-button="false"
			:show-clear-button="false"
			compact
			apply-immediately
		/>
	</div>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import DropdownFilterBar, {
	type DropdownFilterBarQuickFilter,
} from '#ui/components/base/DropdownFilterBar.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

import type { ConditionalLevel } from '../composables/console-filtering'
import type { LogLevel } from '../types'

type FilterValue = LogLevel | 'all'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	error: { id: 'console.filter.error', defaultMessage: 'Error' },
	warn: { id: 'console.filter.warn', defaultMessage: 'Warn' },
	info: { id: 'console.filter.info', defaultMessage: 'Info' },
	debug: { id: 'console.filter.debug', defaultMessage: 'Debug' },
	trace: { id: 'console.filter.trace', defaultMessage: 'Trace' },
})

const LEVEL_KEY = 'level'

const ALWAYS_VISIBLE: Array<{ id: LogLevel; label: string }> = [
	{ id: 'error', label: formatMessage(messages.error) },
	{ id: 'warn', label: formatMessage(messages.warn) },
	{ id: 'info', label: formatMessage(messages.info) },
]

const CONDITIONAL_OPTIONS: Array<{ id: ConditionalLevel; label: string }> = [
	{ id: 'debug', label: formatMessage(messages.debug) },
	{ id: 'trace', label: formatMessage(messages.trace) },
]

const props = defineProps<{
	presentLevels: Set<ConditionalLevel>
	levelCounts?: Partial<Record<LogLevel, number>>
}>()

const modelValue = defineModel<Set<FilterValue>>({ required: true })

const emit = defineEmits<{
	toggle: [value: FilterValue]
}>()

function formatOptionLabel(id: LogLevel, label: string): string {
	if (id !== 'error' && id !== 'warn') return label
	const count = props.levelCounts?.[id] ?? 0
	return count > 0 ? `${label} (${count})` : label
}

const quickFilters = computed<DropdownFilterBarQuickFilter[]>(() =>
	[...ALWAYS_VISIBLE, ...CONDITIONAL_OPTIONS.filter((opt) => props.presentLevels.has(opt.id))].map(
		(opt) => ({ key: LEVEL_KEY, value: opt.id, label: formatOptionLabel(opt.id, opt.label) }),
	),
)

const selectedFilters = computed<Record<string, string[]>>({
	get() {
		if (modelValue.value.has('all')) return {}
		return { [LEVEL_KEY]: [...modelValue.value] as string[] }
	},
	set(value) {
		const ids = value[LEVEL_KEY] ?? []
		if (ids.length === 0) {
			emit('toggle', 'all')
			return
		}
		const current = selectedFilters.value[LEVEL_KEY] ?? []
		const added = ids.find((id) => !current.includes(id))
		const removed = current.find((id) => !ids.includes(id))
		if (added) emit('toggle', added as FilterValue)
		if (removed) emit('toggle', removed as FilterValue)
	},
})
</script>
