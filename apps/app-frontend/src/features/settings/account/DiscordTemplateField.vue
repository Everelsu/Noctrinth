<script setup lang="ts">
import { Input } from '@modrinth/ui'
import { nextTick, useId, useTemplateRef } from 'vue'

withDefaults(
	defineProps<{
		label: string
		placeholder?: string
		clearLabel: string
		describedBy?: string
	}>(),
	{ placeholder: '', describedBy: '' },
)
const text = defineModel<string>({ required: true })
const emit = defineEmits<{ activate: [] }>()
const id = useId()
const field = useTemplateRef('field')
const limit = 128
let hasFocusHistory = false

function activate() {
	hasFocusHistory = true
	emit('activate')
}

async function insert(token: string) {
	const input = field.value?.querySelector('input')
	if (!input) return
	const start = hasFocusHistory ? (input.selectionStart ?? text.value.length) : text.value.length
	const end = hasFocusHistory ? (input.selectionEnd ?? start) : start
	const before = text.value.slice(0, start)
	const after = text.value.slice(end)
	const left = before && !/\s$/.test(before) ? ' ' : ''
	const right = after && !/^\s/.test(after) ? ' ' : ''
	const addition = left + token + right
	const value = before + addition + after
	if (value.length > limit) return
	text.value = value
	await nextTick()
	input.focus()
	input.setSelectionRange(start + addition.length, start + addition.length)
}

defineExpose({ insert })
</script>

<template>
	<div ref="field" class="min-w-0">
		<div class="mb-2 flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
			<label :for="id" class="text-base font-medium text-contrast">{{ label }}</label>
			<span :id="`${id}-count`" class="text-sm tabular-nums text-secondary">
				{{ text.length }}/{{ limit }}
			</span>
		</div>
		<Input
			:id="id"
			v-model="text"
			:maxlength="limit"
			:placeholder="placeholder"
			:aria-describedby="[describedBy, `${id}-count`].filter(Boolean).join(' ')"
			:clear-label="clearLabel"
			wrapper-class="w-full"
			clearable
			@focus="activate"
		/>
	</div>
</template>
