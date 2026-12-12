<template>
	<div
		ref="accordion"
		class="accordion-content"
		:class="[
			baseClass ?? '',
			{
				open: isOpen,
				'no-transition': !shouldAnimate,
				'overflow-visible': overflowVisible && isFullyOpen,
			},
		]"
		:style="isHidden ? { display: 'none' } : {}"
		@transitionend="onTransitionEnd"
	>
		<div v-bind="$attrs" :inert="collapsed">
			<slot />
		</div>
	</div>
</template>

<script setup lang="ts">
import { nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'

const props = defineProps<{
	baseClass?: string
	collapsed: boolean
	overflowVisible?: boolean
}>()

defineOptions({
	inheritAttrs: false,
})

const shouldAnimate = ref(false)
const accordion = useTemplateRef<HTMLElement>('accordion')
const isHidden = ref(props.collapsed)
const isOpen = ref(!props.collapsed)
const isFullyOpen = ref(!props.collapsed)

onMounted(() => {
	requestAnimationFrame(() => {
		shouldAnimate.value = true
	})
})

watch(
	() => props.collapsed,
	async (collapsed, _, onCleanup) => {
		const open = !collapsed
		const element = accordion.value
		const view = element?.ownerDocument.defaultView
		if (!shouldAnimate.value || view?.matchMedia('(prefers-reduced-motion: reduce)').matches) {
			isOpen.value = isFullyOpen.value = open
			isHidden.value = collapsed
			return
		}

		let cancelled = false
		onCleanup(() => {
			cancelled = true
		})
		isHidden.value = false
		isFullyOpen.value = false

		await nextTick()
		if (cancelled) return
		// Commit the visible 0fr row before starting its transition to 1fr.
		void element?.offsetHeight
		isOpen.value = open
	},
)

function onTransitionEnd(e: TransitionEvent) {
	if (e.target !== e.currentTarget || e.propertyName !== 'grid-template-rows') return
	if (props.collapsed) {
		isHidden.value = true
	} else {
		isFullyOpen.value = true
	}
}
</script>

<style scoped>
.accordion-content {
	display: grid;
	grid-template-rows: 0fr;
	transition: grid-template-rows 0.3s ease-in-out;
}

.accordion-content.no-transition {
	transition: none !important;
}

@media (prefers-reduced-motion) {
	.accordion-content {
		transition: none !important;
	}
}

.accordion-content.open {
	grid-template-rows: 1fr;
}

.accordion-content > div {
	overflow: hidden;
}

.accordion-content.overflow-visible > div {
	overflow: visible;
}
</style>
