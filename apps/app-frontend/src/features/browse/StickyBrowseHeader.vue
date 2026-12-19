<template>
	<div
		ref="root"
		class="sticky-browse-header sticky top-0 z-20 -mx-6 -mt-6 rounded-tl-[--radius-xl] bg-surface-1 px-6 pt-6"
		:class="{ 'is-stuck': isStuck }"
	>
		<div
			v-if="isStuck"
			aria-hidden="true"
			class="pointer-events-none absolute inset-x-0 top-0 h-px bg-surface-5"
		/>
		<slot />
		<div aria-hidden="true" class="mt-4 h-px bg-surface-4" :class="{ '-mx-6': isStuck }" />
	</div>
</template>

<script setup lang="ts">
import { useStickyObserver } from '@modrinth/ui'
import { ref } from 'vue'

const root = ref<HTMLElement | null>(null)
const { isStuck } = useStickyObserver(root, 'StickyBrowseHeader')
</script>
