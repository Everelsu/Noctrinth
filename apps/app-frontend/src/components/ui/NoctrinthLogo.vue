<script setup lang="ts">
import { injectLoadingState } from '@modrinth/ui'
import { useMediaQuery } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

import NoctrinchTextLogo from '@/assets/noctrinch-text.svg?component'
import NoctrinthTextLogo from '@/assets/noctrinth-text.svg?component'
import SnowrinthTextLogo from '@/assets/snowrinth-text.svg?component'
import { useAppBusy } from '@/composables/use-app-busy'
import { useTheme } from '@/composables/use-theme'

const ROUTE_SPIN_DELAY_MS = 140

const loading = injectLoadingState()
const working = useAppBusy()
const busy = computed(() => loading.pending.value || working.value)
const reducedMotion = useMediaQuery('(prefers-reduced-motion: reduce)')
const turning = ref(false)
const theme = useTheme()
const logo = computed(() => {
	switch (theme.active) {
		case 'holiday':
			return { name: 'Noctrinch', component: NoctrinchTextLogo }
		case 'winter':
			return { name: 'Snowrinth', component: SnowrinthTextLogo }
		default:
			return { name: 'Noctrinth', component: NoctrinthTextLogo }
	}
})

watch(
	[busy, working, reducedMotion],
	([isBusy, isWorking, reduce], _, onCleanup) => {
		if (reduce) {
			turning.value = false
			return
		}
		if (!isBusy || turning.value) return
		if (isWorking) {
			turning.value = true
			return
		}

		const timer = window.setTimeout(() => {
			turning.value = true
		}, ROUTE_SPIN_DELAY_MS)
		onCleanup(() => window.clearTimeout(timer))
	},
	{ immediate: true },
)

function finishTurn() {
	if (!busy.value) turning.value = false
}
</script>

<template>
	<span
		class="noctrinth-logo"
		:class="{ 'is-turning': turning, 'is-busy': busy }"
		role="img"
		:aria-label="logo.name"
		:aria-busy="busy"
		@animationiteration="finishTurn"
	>
		<component :is="logo.component" class="noctrinth-logo__mark" aria-hidden="true" />
	</span>
</template>

<style scoped>
.noctrinth-logo {
	display: inline-flex;
	align-items: center;
}

.noctrinth-logo__mark {
	height: 100%;
	width: auto;
	overflow: visible;
}

.noctrinth-logo__mark :deep(.wordmark-symbol) {
	transform-box: view-box;
	transform-origin: 273px 273px;
}

@media (prefers-reduced-motion: no-preference) {
	.noctrinth-logo.is-turning .noctrinth-logo__mark :deep(.wordmark-symbol) {
		animation: noctrinth-logo-turn 1.55s cubic-bezier(0.42, 0.08, 0.38, 0.96) infinite;
	}
}

@keyframes noctrinth-logo-turn {
	from {
		transform: rotate(0turn);
	}
	to {
		transform: rotate(1turn);
	}
}

@media (prefers-reduced-motion: reduce) {
	.noctrinth-logo.is-busy .noctrinth-logo__mark {
		color: color-mix(in srgb, currentColor 84%, var(--color-brand));
	}
}
</style>
