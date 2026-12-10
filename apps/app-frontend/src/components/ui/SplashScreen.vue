<template>
	<div
		v-if="!doneLoading"
		ref="splash"
		class="splash-screen"
		:class="{
			'is-inverted': inverted,
			'is-ready': themeReady,
			'is-visible': windowRevealedAt !== null,
			'is-leaving': isLeaving,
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
const emit = defineEmits(['leaving', 'dismissed'])
/** Black on white or white on black: chosen in the flags tab, or now and then by chance. */
const inverted = rollSplashCubeInverted()
const doneLoading = ref(false)
const isLeaving = ref(false)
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

const MIN_DISPLAY_MS = 600
const QUIET_MS = 120
const BAR_FINISH_MS = 220
const FADE_DELAY_MS = 260
const CONTENT_FADE_MS = 300
const FADE_MS = 460
const EASE_OUT_EXPO = 'cubic-bezier(0.22, 1, 0.36, 1)'
const EASE_FADE = 'cubic-bezier(0.4, 0, 0.2, 1)'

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

let fadeDelayTimer = 0

function startFadeOut(root, reducedMotion) {
	emit('leaving')
	if (!reducedMotion) {
		const content = root.querySelector('.splash-content')
		content?.animate(
			[
				{ opacity: 1, transform: 'translateY(0) scale(1)' },
				{ opacity: 0, transform: 'translateY(-16px) scale(0.95)' },
			],
			{
				duration: CONTENT_FADE_MS,
				easing: EASE_FADE,
				fill: 'forwards',
			},
		)
		const cube = root.querySelector('.splash-cube')
		cube?.animate([{ transform: getComputedStyle(cube).transform }, { transform: 'scale(1.08)' }], {
			duration: FADE_MS,
			easing: EASE_FADE,
			fill: 'forwards',
		})
	}
	root
		.animate([{ opacity: 1 }, { opacity: 0 }], {
			duration: reducedMotion ? 100 : FADE_MS,
			easing: reducedMotion ? 'ease-out' : EASE_FADE,
			fill: 'forwards',
		})
		.finished.then(onAfterLeave, onAfterLeave)
	debugStartup('Splash fade started', {
		displayedMs: Math.round(performance.now() - windowRevealedAt.value),
	})
}

function dismiss() {
	const root = splash.value
	isLeaving.value = true
	if (!root?.animate) {
		emit('leaving')
		onAfterLeave()
		return
	}

	const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches
	if (reducedMotion) {
		startFadeOut(root, true)
		return
	}

	const fill = root.querySelector('.splash-bar__fill')
	fill?.animate([{ transform: getComputedStyle(fill).transform }, { transform: 'scaleX(1)' }], {
		duration: BAR_FINISH_MS,
		easing: EASE_OUT_EXPO,
		fill: 'forwards',
	})
	fadeDelayTimer = window.setTimeout(() => {
		if (!splash.value) return
		startFadeOut(root, false)
	}, FADE_DELAY_MS)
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
	clearTimeout(fadeDelayTimer)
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

.splash-screen.is-leaving {
	pointer-events: none;
}

.splash-screen.is-visible .splash-cube,
.splash-screen.is-visible .splash-glow,
.splash-screen.is-visible .splash-bar__fill,
.splash-screen.is-visible .splash-bar__fill::after {
	animation-play-state: running;
}

.splash-cube {
	position: absolute;
	inset: -40vh -40vw;
	background: var(--splash-cube-image) center / contain no-repeat;
	opacity: var(--splash-cube-strength);
	will-change: transform, opacity;
	animation: splash-cube-in 0.42s cubic-bezier(0.22, 1, 0.36, 1) both paused;
}

/* The accent, behind the mark: the one colour on the splash, so it matches. */
.splash-glow {
	position: absolute;
	inset: 0;
	will-change: opacity;
	animation: splash-glow-breathe 3.6s ease-in-out infinite paused;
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
	will-change: transform, opacity;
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
	position: relative;
	width: 100%;
	height: 100%;
	overflow: hidden;
	border-radius: inherit;
	background: var(--color-brand);
	transform-origin: left center;
	transform: scaleX(0.04);
	will-change: transform;
	animation: splash-crawl 20s cubic-bezier(0.05, 0.75, 0.15, 1) forwards paused;

	&::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(
			90deg,
			transparent 0%,
			rgb(255 255 255 / 0.38) 50%,
			transparent 100%
		);
		transform: translateX(-100%);
		will-change: transform;
		animation: splash-bar-sheen 1.5s ease-in-out infinite paused;
	}

	&.is-real {
		animation: none;
		transition: transform 0.3s ease-out;
	}
}

.splash-screen.is-leaving .splash-bar__fill::after {
	opacity: 0;
	animation: none;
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

@keyframes splash-bar-sheen {
	from {
		transform: translateX(-100%);
	}
	to {
		transform: translateX(100%);
	}
}

@keyframes splash-cube-in {
	from {
		opacity: calc(var(--splash-cube-strength) * 0.45);
		transform: scale(1.03);
	}
	to {
		opacity: var(--splash-cube-strength);
		transform: scale(1);
	}
}

@keyframes splash-glow-breathe {
	0%,
	100% {
		opacity: 0.85;
	}
	50% {
		opacity: 1;
	}
}

@media (prefers-reduced-motion: reduce) {
	.splash-cube,
	.splash-glow,
	.splash-bar__fill,
	.splash-bar__fill::after {
		animation: none;
		transition: none;
	}

	.splash-bar__fill::after {
		display: none;
	}
}
</style>
