<script lang="ts">
import { PointerActivationConstraints } from '@dnd-kit/dom'
import { KeyboardSensor, PointerSensor } from '@dnd-kit/vue'

const DRAG_ROW_SENSORS = [
	PointerSensor.configure({
		activationConstraints: [new PointerActivationConstraints.Distance({ value: 5 })],
	}),
	KeyboardSensor,
]
</script>

<script setup lang="ts">
import { useDraggable, useDroppable } from '@dnd-kit/vue'
import { ref } from 'vue'

const props = defineProps<{
	rowId: string
	sectionId: string
	disabled: boolean
}>()

const element = ref<HTMLElement | null>(null)

useDraggable({
	id: () => `content-row:${props.rowId}`,
	element,
	disabled: () => props.disabled,
	sensors: DRAG_ROW_SENSORS,
	data: () => ({ rowId: props.rowId }),
})

useDroppable({
	id: () => `content-row-drop:${props.rowId}`,
	element,
	disabled: () => props.disabled,
	data: () => ({ sectionId: props.sectionId }),
})
</script>

<template>
	<div
		ref="element"
		class="custom-focus-indicator outline-none focus-visible:outline focus-visible:outline-4 focus-visible:-outline-offset-4 focus-visible:outline-[--color-focus-ring]"
	>
		<slot />
	</div>
</template>
