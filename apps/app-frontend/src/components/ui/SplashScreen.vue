<template>
	<div
		v-if="!doneLoading"
		ref="splash"
		class="splash-screen"
		:class="{
			'is-inverted': inverted,
			'is-ready': themeReady,
			'is-visible': windowRevealedAt !== null,
		}"
		data-tauri-drag-region
	>
		<div class="splash-cube" aria-hidden="true"></div>
		<div class="splash-glow" aria-hidden="true"></div>
		<div class="splash-content" data-tauri-drag-region>
			<NoctrinthAppLogo class="splash-logo" />
			<div
				class="splash-bar"
				role="progressbar"
				:aria-valuenow="realProgress ?? undefined"
				aria-valuemin="0"
				aria-valuemax="100"
			>
				<div
					class="splash-bar__fill"
					:class="{ 'is-real': realProgress !== null }"
					:style="
						realProgress !== null ? { transform: `scaleX(${realProgress / 100})` } : undefined
					"
				></div>
			</div>
			<span v-if="message" class="splash-message">{{ message }}</span>
		</div>
	</div>
</template>

<script setup>
import { defineMessages, injectLoadingState, useVIntl } from '@modrinth/ui'
import { onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import { useRouter } from 'vue-router'

import NoctrinthAppLogo from '@/assets/modrinth_app.svg?component'
import { useAppEvent } from '@/composables/use-app-event'
import { rollSplashCubeInverted } from '@/helpers/noctrinth-splash-cube'
import { themeReady, windowRevealedAt } from '@/helpers/noctrinth-window-reveal'
import { debugStartup } from '@/helpers/startup-debug'

const splash = useTemplateRef('splash')
const emit = defineEmits(['dismissed'])
/** Black on white or white on black: chosen in the flags tab, or now and then by chance. */
const inverted = rollSplashCubeInverted()
const doneLoading = ref(false)
/** Set only when there is a real fraction to show; the crawl stands in otherwise. */
const realProgress = ref(null)
const message = ref()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	movingAppDirectory: {
		id: 'app.splash.moving-app-directory',
		defaultMessage: 'Moving your app directory...',
	},
})

const MIN_DISPLAY_MS = 240
const QUIET_MS = 120
const FADE_MS = 260

const loading = injectLoadingState()
const router = useRouter()
onMounted(() => debugStartup('Splash mounted'))

function onAfterLeave() {
	if (!splash.value) return
	doneLoading.value = true
	debugStartup('Splash fade completed', {
		displayedMs: Math.round(performance.now() - windowRevealedAt.value),
	})
	loading.setEnabled(true)
	emit('dismissed')
}

function dismiss() {
	const root = splash.value
	if (!root?.animate) {
		onAfterLeave()
		return
	}

	const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches
	if (!reducedMotion) {
		const fill = root.querySelector('.splash-bar__fill')
		fill?.animate([{ transform: getComputedStyle(fill).transform }, { transform: 'scaleX(1)' }], {
			duration: 160,
			easing: 'ease-out',
			fill: 'forwards',
		})
	}
	root
		.animate([{ opacity: 1 }, { opacity: 0 }], {
			duration: reducedMotion ? 100 : FADE_MS,
			easing: 'ease-in-out',
			fill: 'forwards',
		})
		.finished.then(onAfterLeave, onAfterLeave)
	debugStartup('Splash fade started', {
		displayedMs: Math.round(performance.now() - windowRevealedAt.value),
	})
}

let dismissing = false
let routerReady = false
let quietTimer = 0
let dismissFrame = 0

function scheduleDismissal() {
	clearTimeout(quietTimer)
	cancelAnimationFrame(dismissFrame)
	if (dismissing || !routerReady || loading.barEnabled.value || loading.pending.value) return
	if (windowRevealedAt.value === null || !splash.value) return

	const elapsed = performance.now() - windowRevealedAt.value
	const delay = Math.max(QUIET_MS, MIN_DISPLAY_MS - elapsed)
	debugStartup('Splash dismissal scheduled', {
		delayMs: Math.round(delay),
		displayedMs: Math.round(elapsed),
	})
	quietTimer = window.setTimeout(() => {
		dismissFrame = requestAnimationFrame(() => {
			if (loading.pending.value || !splash.value) return
			dismissing = true
			dismiss()
		})
	}, delay)
}

watch([loading.barEnabled, loading.pending, windowRevealedAt], ([barEnabled, pending]) => {
	debugStartup('Splash loading state changed', { barEnabled, pending })
	scheduleDismissal()
})
onUnmounted(() => {
	clearTimeout(quietTimer)
	cancelAnimationFrame(dismissFrame)
})

router.isReady().then(
	() => {
		routerReady = true
		scheduleDismissal()
	},
	() => {
		routerReady = true
		scheduleDismissal()
	},
)

useAppEvent('loading', (e) => {
	if (e.event.type === 'directory_move') {
		realProgress.value = 100 * (e.fraction ?? 1)
		message.value = formatMessage(messages.movingAppDirectory)
	}
})
</script>

<style scoped lang="scss">
.splash-screen {
	position: fixed;
	inset: 0;
	z-index: 10002;
	overflow: hidden;
	background: var(--color-bg);
	contain: strict;
	will-change: opacity;

	--splash-cube-image: url('@/assets/loading/noctrinth-cube-dark.webp');
	--splash-cube-strength: 0.5;
	--splash-glow-strength: 16%;
}

:global(html.light-mode .splash-screen) {
	--splash-cube-image: url('@/assets/loading/noctrinth-cube-light.webp');
	--splash-cube-strength: 0.7;
	--splash-glow-strength: 12%;
}

/* White on black, and below black on white. */
.splash-screen.is-inverted {
	--splash-cube-image: url('@/assets/loading/noctrinth-cube-light.webp');
	--splash-cube-strength: 0.2;
}

:global(html.light-mode .splash-screen.is-inverted) {
	--splash-cube-image: url('@/assets/loading/noctrinth-cube-dark.webp');
	--splash-cube-strength: 0.95;
}

/*
 * Nothing is drawn until the settings' theme is known: the window is hidden
 * until then anyway, and what was drawn in the cached theme only came back as
 * a stale frame, a cube that vanished and a bar that started over. Once it is
 * ready, everything starts once, in the right colours.
 */
.splash-screen:not(.is-ready) > * {
	visibility: hidden;
}

.splash-screen.is-visible .splash-cube,
.splash-screen.is-visible .splash-bar__fill {
	animation-play-state: running;
}

.splash-cube {
	position: absolute;
	inset: -40vh -40vw;
	background: var(--splash-cube-image) center / contain no-repeat;
	opacity: var(--splash-cube-strength);
	animation: splash-cube-in 0.65s ease-out both paused;
}

/* The accent, behind the mark: the one colour on the splash, so it matches. */
.splash-glow {
	position: absolute;
	inset: 0;
	background:
		radial-gradient(
			ellipse 55% 45% at 50% 50%,
			color-mix(in srgb, var(--color-brand) var(--splash-glow-strength), transparent),
			transparent 70%
		),
		linear-gradient(
			180deg,
			color-mix(in srgb, var(--color-bg) 10%, transparent) 0%,
			var(--color-bg) 100%
		);
}

.splash-content {
	position: absolute;
	inset: 0;
	display: flex;
	flex-direction: column;
	align-items: center;
	justify-content: center;
	gap: 1.25rem;
	color: var(--color-contrast);
}

.splash-logo {
	height: 2.25rem;
	width: fit-content;
}

.splash-bar {
	width: 18rem;
	height: 0.375rem;
	overflow: hidden;
	border-radius: 999px;
	background: color-mix(in srgb, var(--color-brand) 16%, transparent);
}

/*
 * Scaled rather than resized, so it is the compositor that moves it. Until
 * there is a real fraction it crawls on its own: quickly at first, then ever
 * more slowly towards the end it never reaches, the way a start that takes as
 * long as it takes should look.
 */
.splash-bar__fill {
	width: 100%;
	height: 100%;
	border-radius: inherit;
	background: var(--color-brand);
	transform-origin: left center;
	transform: scaleX(0.04);
	will-change: transform;
	animation: splash-crawl 20s cubic-bezier(0.05, 0.75, 0.15, 1) forwards paused;

	&.is-real {
		animation: none;
		transition: transform 0.3s ease-out;
	}
}

.splash-message {
	font-size: 0.875rem;
	color: var(--color-secondary);
}

@keyframes splash-crawl {
	from {
		transform: scaleX(0.04);
	}
	to {
		transform: scaleX(0.92);
	}
}

@keyframes splash-cube-in {
	from {
		opacity: calc(var(--splash-cube-strength) * 0.45);
	}
}

@media (prefers-reduced-motion: reduce) {
	.splash-cube {
		animation: none;
	}

	.splash-bar__fill {
		animation: none;
		transition: none;
	}
}
</style>
