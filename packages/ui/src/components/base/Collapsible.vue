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
				fade,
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
import { usePreferredReducedMotion } from '@vueuse/core'
import { computed, nextTick, onMounted, ref, useTemplateRef, watch } from 'vue'

const props = withDefaults(
	defineProps<{
		baseClass?: string
		collapsed: boolean
		overflowVisible?: boolean
		fade?: boolean
		durationMs?: number
	}>(),
	{ baseClass: undefined, durationMs: 300 },
)

const transitionDuration = computed(() => `${props.durationMs}ms`)

defineOptions({
	inheritAttrs: false,
})

const accordion = useTemplateRef<HTMLElement>('accordion')
const reducedMotion = usePreferredReducedMotion()
const mounted = ref(false)
const shouldAnimate = computed(() => mounted.value && reducedMotion.value !== 'reduce')
const isHidden = ref(props.collapsed)
const isOpen = ref(!props.collapsed)
const isFullyOpen = ref(!props.collapsed)

onMounted(() => {
	requestAnimationFrame(() => {
		mounted.value = true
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
	transition: grid-template-rows v-bind(transitionDuration) ease-in-out;
}

.accordion-content.fade > div {
	transition: opacity v-bind(transitionDuration) ease-in-out;
}

.accordion-content.fade:not(.open) > div {
	opacity: 0;
}

.accordion-content.no-transition,
.accordion-content.no-transition.fade > div {
	transition: none !important;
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
