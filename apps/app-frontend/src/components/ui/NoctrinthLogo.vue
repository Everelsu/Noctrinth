<script setup lang="ts">
/**
 * The wordmark in the title bar, which says when the app is busy.
 *
 * Two different things are worth saying, so the mark says them differently.
 *
 * The knot turns whenever the launcher is doing something: a download or an
 * install — a mod arriving, a pack unpacking, Minecraft itself coming down —
 * which runs for as long as that work does, and a page load, which the launcher
 * has always counted and never shown. The only thing reading that count was a
 * progress bar the app keeps switched off, so a page that took a moment looked
 * like a click that had not registered. Page loads finish in tens of
 * milliseconds, so those are held for one full turn once they start.
 *
 * A light sweeps across the lettering at the same time, so the whole mark says
 * it rather than only the symbol.
 *
 * The sweep is a gradient masked by the wordmark itself, so it lights the
 * glyphs rather than the box around them, and needs no second copy of the
 * artwork to stay in step. The knot is the same SVG's own paths — every one of
 * them but the lettering — turned about the middle of the symbol.
 */
import { injectLoadingState } from '@modrinth/ui'
import { computed, onBeforeUnmount, ref, watch } from 'vue'

import NoctrinchTextLogo from '@/assets/noctrinch-text.svg?component'
import NoctrinthTextLogo from '@/assets/noctrinth-text.svg?component'
import SnowrinthTextLogo from '@/assets/snowrinth-text.svg?component'
import { useAppBusy } from '@/composables/use-app-busy'
import { useTheme } from '@/composables/use-theme'

/**
 * How long the sweep stays up once it has started.
 *
 * Page loads here finish in tens of milliseconds — fast enough that a sweep
 * tied straight to the token would flicker, or never be seen at all, which is
 * what "is it even doing anything?" looks like from the outside. One full pass
 * is the smallest amount that reads as movement.
 */
const MINIMUM_VISIBLE_MS = 1200

const loading = injectLoadingState()
const working = useAppBusy()
const active = ref(false)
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

let startedAt = 0
let stopTimer: number | undefined

function clearStopTimer(): void {
	if (stopTimer !== undefined) {
		window.clearTimeout(stopTimer)
		stopTimer = undefined
	}
}

watch(
	() => loading.pending.value,
	(pending) => {
		clearStopTimer()

		if (pending) {
			if (!active.value) {
				startedAt = performance.now()
				active.value = true
			}
			return
		}

		const remaining = MINIMUM_VISIBLE_MS - (performance.now() - startedAt)
		if (remaining <= 0) {
			active.value = false
			return
		}

		stopTimer = window.setTimeout(() => {
			active.value = false
			stopTimer = undefined
		}, remaining)
	},
	{ immediate: true },
)

onBeforeUnmount(clearStopTimer)
</script>

<template>
	<span
		class="noctrinth-logo"
		:class="{ 'is-loading': active, 'is-working': working }"
		:data-theme="theme.active"
		role="img"
		:aria-label="logo.name"
	>
		<component :is="logo.component" class="noctrinth-logo__mark" aria-hidden="true" />
		<span class="noctrinth-logo__sweep" aria-hidden="true" />
	</span>
</template>

<style scoped lang="scss">
.noctrinth-logo {
	--logo-mask: url('@/assets/noctrinth-text.svg');
	position: relative;
	display: inline-flex;
	align-items: center;
}

.noctrinth-logo[data-theme='holiday'] {
	--logo-mask: url('@/assets/noctrinch-text.svg');
}

.noctrinth-logo[data-theme='winter'] {
	--logo-mask: url('@/assets/snowrinth-text.svg');
}

.noctrinth-logo__mark {
	height: 100%;
	width: auto;
}

/*
 * Everything but the first path is the knot; the first one is the lettering,
 * which keeps still while the symbol turns. The origin is the middle of the
 * symbol in the file's own coordinates, so the ribbons turn together as one
 * shape instead of each spinning about itself.
 */
.noctrinth-logo__mark :deep(path:not(:first-child)) {
	transform-box: view-box;
	transform-origin: 273px 273px;
}

/*
 * The knot turns for both: a download runs it for as long as the download
 * takes, a page load for the one turn it is held for. One duration, so the two
 * are the same movement rather than two speeds of it.
 */
.noctrinth-logo.is-loading .noctrinth-logo__mark :deep(path:not(:first-child)),
.noctrinth-logo.is-working .noctrinth-logo__mark :deep(path:not(:first-child)) {
	animation: noctrinth-logo-turn 1.2s cubic-bezier(0.65, 0.05, 0.36, 1) infinite;
}

.noctrinth-logo__sweep {
	position: absolute;
	inset: 0;
	opacity: 0;
	transition: opacity 200ms ease;

	background-image: linear-gradient(
		100deg,
		transparent 36%,
		var(--color-brand) 50%,
		transparent 64%
	);
	background-size: 300% 100%;
	background-repeat: no-repeat;
	background-position: 150% 0;

	// Masked by the wordmark, so the light lands on the letters themselves.
	mask-image: var(--logo-mask);
	mask-size: contain;
	mask-repeat: no-repeat;
	mask-position: left center;
	-webkit-mask-image: var(--logo-mask);
	-webkit-mask-size: contain;
	-webkit-mask-repeat: no-repeat;
	-webkit-mask-position: left center;
}

.noctrinth-logo.is-loading .noctrinth-logo__sweep,
.noctrinth-logo.is-working .noctrinth-logo__sweep {
	opacity: 1;
	animation: noctrinth-logo-sweep 1.2s ease-in-out infinite;
}

@keyframes noctrinth-logo-turn {
	from {
		transform: rotate(0deg);
	}
	to {
		transform: rotate(360deg);
	}
}

@keyframes noctrinth-logo-sweep {
	from {
		background-position: 150% 0;
	}
	to {
		background-position: -50% 0;
	}
}

/*
 * A turn that repeats for as long as a load takes is exactly the kind of motion
 * worth stopping for anyone who has asked for less of it. The mark still says
 * something is happening, once, without moving.
 */
@media (prefers-reduced-motion: reduce) {
	.noctrinth-logo.is-loading .noctrinth-logo__mark :deep(path:not(:first-child)),
	.noctrinth-logo.is-working .noctrinth-logo__mark :deep(path:not(:first-child)) {
		animation: none;
	}

	.noctrinth-logo.is-loading .noctrinth-logo__sweep,
	.noctrinth-logo.is-working .noctrinth-logo__sweep {
		animation: none;
		background-position: 50% 0;
		opacity: 0.6;
	}
}
</style>
