<script setup lang="ts">
import { useDocumentVisibility, useEventListener } from '@vueuse/core'
import { computed, onBeforeUnmount, ref, watch, watchEffect } from 'vue'

import { useGameRunning } from '@/composables/use-game-running'
import {
	backgroundBlur,
	backgroundDim,
	backgroundIsVideo,
	backgroundUrl,
} from '@/helpers/noctrinth-background'

const BLUR_MAX_DIM = 640
const SHARP_MAX_DIM = 1920
const SOFT_BITMAP_MAX_DIM = 64
const VIDEO_BLUR_FRAME_MS = 1000 / 24

const imageCanvas = ref<HTMLCanvasElement | null>(null)
const sharpImageHost = ref<HTMLElement | null>(null)
const imageCanvasReady = ref(false)

function sizeCanvas(canvas: HTMLCanvasElement, width: number, height: number, maxDim: number) {
	const scale = Math.min(1, maxDim / Math.max(width, height))
	const scaledWidth = Math.max(1, Math.round(width * scale))
	const scaledHeight = Math.max(1, Math.round(height * scale))
	if (canvas.width !== scaledWidth) canvas.width = scaledWidth
	if (canvas.height !== scaledHeight) canvas.height = scaledHeight
}

watch(
	[backgroundUrl, backgroundBlur, backgroundIsVideo, imageCanvas, sharpImageHost],
	async ([url, blur, isVideo, canvas, imageHost], _, onCleanup) => {
		if (!url || isVideo) {
			if (imageHost) imageHost.textContent = ''
			imageCanvasReady.value = false
			if (canvas) sizeCanvas(canvas, 1, 1, 1)
			return
		}
		if (!canvas || !imageHost) return

		let stale = false
		onCleanup(() => {
			stale = true
		})

		const image = new Image()
		image.src = url
		try {
			await image.decode()
		} catch {
			if (!stale) {
				imageHost.textContent = ''
				imageCanvasReady.value = false
			}
			return
		}
		if (stale) return

		const { naturalWidth, naturalHeight } = image
		const useCanvas = blur || Math.max(naturalWidth, naturalHeight) > SHARP_MAX_DIM
		const context = useCanvas ? canvas.getContext('2d') : null
		if (!context) {
			image.className = 'noctrinth-backdrop__media'
			image.alt = ''
			imageHost.textContent = ''
			imageHost.appendChild(image)
			imageCanvasReady.value = false
			return
		}

		// Downsample further on WebViews without Canvas 2D filters. The browser
		// smooths the pixels when scaling this small bitmap to fill the window.
		const supportsFilter = typeof context.filter === 'string'
		const maxDim = blur ? (supportsFilter ? BLUR_MAX_DIM : SOFT_BITMAP_MAX_DIM) : SHARP_MAX_DIM
		sizeCanvas(canvas, naturalWidth, naturalHeight, maxDim)
		const { width, height } = canvas
		context.clearRect(0, 0, width, height)
		context.imageSmoothingQuality = 'high'
		if (supportsFilter) context.filter = blur ? 'blur(8px)' : 'none'
		const padX = blur && supportsFilter ? Math.round(width * 0.08) : 0
		const padY = blur && supportsFilter ? Math.round(height * 0.08) : 0
		context.drawImage(image, -padX, -padY, width + padX * 2, height + padY * 2)
		imageHost.textContent = ''
		imageCanvasReady.value = true
	},
	{ flush: 'post', immediate: true },
)

const video = ref<HTMLVideoElement | null>(null)
const videoCanvas = ref<HTMLCanvasElement | null>(null)
const videoCanvasReady = ref(false)
const visibility = useDocumentVisibility()
const gameRunning = useGameRunning()
const root = document.documentElement
const scrolling = ref(false)
const canPlay = computed(
	() => visibility.value === 'visible' && !scrolling.value && !gameRunning.value,
)
let scrollIdleTimer: ReturnType<typeof setTimeout> | undefined

useEventListener(
	() => (video.value ? document : undefined),
	'scroll',
	(event) => {
		if (
			!root.classList.contains('os-linux') ||
			!(event.target instanceof Element) ||
			!event.target.closest('.app-viewport')
		)
			return
		scrolling.value = true
		clearTimeout(scrollIdleTimer)
		scrollIdleTimer = setTimeout(() => (scrolling.value = false), 150)
	},
	{ capture: true, passive: true },
)
onBeforeUnmount(() => clearTimeout(scrollIdleTimer))

watch(
	[canPlay, video],
	([allowed, element], _, onCleanup) => {
		if (!element || !allowed) return
		onCleanup(() => element.pause())
		void element.play().catch(() => {})
	},
	{ flush: 'post' },
)

watch(
	[canPlay, video, videoCanvas],
	([allowed, element, canvas], previous, onCleanup) => {
		if (element !== previous?.[1] || !canvas) videoCanvasReady.value = false
		if (!allowed || !element || !canvas) return

		const context = canvas.getContext('2d', { alpha: false })
		if (!context) return

		let lastTime = -1
		const drawFrame = () => {
			if (
				element.readyState < HTMLMediaElement.HAVE_CURRENT_DATA ||
				element.currentTime === lastTime
			)
				return

			sizeCanvas(canvas, element.videoWidth, element.videoHeight, SOFT_BITMAP_MAX_DIM)
			context.drawImage(element, 0, 0, canvas.width, canvas.height)
			lastTime = element.currentTime
			videoCanvasReady.value = true
		}

		// Bound the cost of the blur independently of the source frame rate
		// and window size. The native video is used directly with blur off.
		drawFrame()
		const timer = setInterval(drawFrame, VIDEO_BLUR_FRAME_MS)
		onCleanup(() => clearInterval(timer))
	},
	{ flush: 'post' },
)

const veilOpacity = computed(() => Math.min(100, Math.max(0, backgroundDim.value)) / 100)
watchEffect(() => {
	const active = !!backgroundUrl.value
	root.classList.toggle('noctrinth-backdrop-active', active)
	root.classList.toggle('noctrinth-backdrop-video', active && backgroundIsVideo.value)
})
onBeforeUnmount(() =>
	root.classList.remove('noctrinth-backdrop-active', 'noctrinth-backdrop-video'),
)
</script>

<template>
	<div v-show="backgroundUrl" class="noctrinth-backdrop" aria-hidden="true">
		<template v-if="backgroundUrl && backgroundIsVideo">
			<video
				:key="backgroundUrl"
				ref="video"
				class="noctrinth-backdrop__media"
				:class="{ 'noctrinth-backdrop__video--covered': backgroundBlur && videoCanvasReady }"
				:src="backgroundUrl"
				preload="metadata"
				muted
				loop
				playsinline
				disablepictureinpicture
			/>
			<canvas
				v-if="backgroundBlur"
				v-show="videoCanvasReady"
				ref="videoCanvas"
				class="noctrinth-backdrop__media"
			/>
		</template>
		<template v-else>
			<canvas v-show="imageCanvasReady" ref="imageCanvas" class="noctrinth-backdrop__media" />
			<div ref="sharpImageHost" />
		</template>
		<div
			v-if="veilOpacity > 0"
			class="noctrinth-backdrop__veil"
			:style="{ opacity: veilOpacity }"
		/>
	</div>
</template>

<style>
.noctrinth-backdrop {
	position: fixed;
	inset: 0;
	z-index: 0;
	pointer-events: none;
	overflow: hidden;
}

.noctrinth-backdrop__media {
	position: absolute;
	inset: 0;
	width: 100%;
	height: 100%;
	object-fit: cover;
}

.noctrinth-backdrop__video--covered {
	opacity: 0;
}

.noctrinth-backdrop__veil {
	position: absolute;
	inset: 0;
	background-color: #000;
}

.noctrinth-backdrop::after {
	/* A subtle glow of the accent from the corners so the picture sits in the
	   same colour family as the chrome over it. */
	content: '';
	position: absolute;
	inset: 0;
	pointer-events: none;
	background:
		radial-gradient(
			ellipse at 15% 0%,
			color-mix(in srgb, var(--color-brand) 22%, transparent),
			transparent 60%
		),
		radial-gradient(
			ellipse at 100% 100%,
			color-mix(in srgb, var(--color-brand) 12%, transparent),
			transparent 55%
		);
}

/* Capture the theme's (and accent preset's) solid surface tokens on :root so
   `body` can derive translucent tokens from them without circularity and
   without interfering with `use-accent.ts` reading solid tokens off `html`. */
:root.noctrinth-backdrop-active {
	--noctrinth-solid-surface-1: var(--surface-1);
	--noctrinth-solid-surface-1-5: var(--surface-1-5);
	--noctrinth-solid-surface-2: var(--surface-2);
	--noctrinth-solid-surface-2-5: var(--surface-2-5);
	--noctrinth-solid-surface-3: var(--surface-3);
	--noctrinth-solid-surface-4: var(--surface-4);
	--noctrinth-solid-surface-5: var(--surface-5);
}

/* Full-app surface translucency: every panel, sidebar, card, toolbar, header,
   and control inherits consistent translucent tokens across the entire UI. */
:root.noctrinth-backdrop-active body {
	background-color: transparent;

	--surface-1: color-mix(in srgb, var(--noctrinth-solid-surface-1) 52%, transparent);
	--surface-1-5: color-mix(in srgb, var(--noctrinth-solid-surface-1-5) 58%, transparent);
	--surface-2: color-mix(in srgb, var(--noctrinth-solid-surface-2) 66%, transparent);
	--surface-2-5: color-mix(in srgb, var(--noctrinth-solid-surface-2-5) 70%, transparent);
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 74%, transparent);
	--surface-4: color-mix(in srgb, var(--noctrinth-solid-surface-4) 72%, transparent);
	--surface-5: color-mix(in srgb, var(--noctrinth-solid-surface-5) 65%, transparent);

	/* Redeclare semantic aliases on body so they re-evaluate against the
	   translucent `--surface-*` values instead of inheriting solid `:root` values. */
	--color-bg: var(--surface-1);
	--color-raised-bg: var(--surface-3);
	--color-super-raised-bg: var(--surface-4);
	--color-button-bg: var(--surface-4);
	--color-checkbox-bg: var(--surface-2);
	--color-divider: var(--surface-5);
	--color-divider-dark: var(--surface-5);
}

/* Light themes need slightly higher surface opacity to keep dark text crisp
   over arbitrary user backdrops. */
:root.light-mode.noctrinth-backdrop-active body {
	--surface-1: color-mix(in srgb, var(--noctrinth-solid-surface-1) 64%, transparent);
	--surface-1-5: color-mix(in srgb, var(--noctrinth-solid-surface-1-5) 68%, transparent);
	--surface-2: color-mix(in srgb, var(--noctrinth-solid-surface-2) 74%, transparent);
	--surface-2-5: color-mix(in srgb, var(--noctrinth-solid-surface-2-5) 76%, transparent);
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 80%, transparent);
	--surface-4: color-mix(in srgb, var(--noctrinth-solid-surface-4) 78%, transparent);
	--surface-5: color-mix(in srgb, var(--noctrinth-solid-surface-5) 72%, transparent);
}

/* Outer window frame: translucent wash; child chrome bars stay transparent so
   they never double-compound alpha over `.app-grid-layout`. */
:root.noctrinth-backdrop-active .app-grid-layout {
	background-color: color-mix(in srgb, var(--noctrinth-solid-surface-3) 42%, transparent);
}

:root.noctrinth-backdrop-active .app-grid-navbar,
:root.noctrinth-backdrop-active .app-title-bar,
:root.noctrinth-backdrop-active .app-window-controls {
	background-color: transparent;
}

/* Frame buttons lit on hover with a softer translucent surface. */
:root.noctrinth-backdrop-active .app-grid-layout,
:root.noctrinth-backdrop-active .app-window-controls {
	--color-button-bg: color-mix(in srgb, var(--noctrinth-solid-surface-4) 55%, transparent);
}

:root.noctrinth-backdrop-active .modal-overlay.standard {
	--cutout-radius: 1rem;
	--cutout-height: 3rem;
	--cutout-width: max(var(--cutout-radius), var(--window-controls-width, 0px));
	--overlay-overflow: 0px;
	mask:
		linear-gradient(#000 0 0),
		linear-gradient(#000 0 0) right var(--overlay-overflow) top var(--overlay-overflow) /
			calc(var(--cutout-width) - var(--cutout-radius)) var(--cutout-height) no-repeat,
		linear-gradient(#000 0 0) right
			calc(var(--overlay-overflow) + var(--cutout-width) - var(--cutout-radius)) top
			var(--overlay-overflow) / var(--cutout-radius)
			calc(var(--cutout-height) - var(--cutout-radius)) no-repeat,
		radial-gradient(
				circle at top right,
				#000 calc(var(--cutout-radius) - 0.5px),
				transparent var(--cutout-radius)
			)
			right calc(var(--overlay-overflow) + var(--cutout-width) - var(--cutout-radius)) top
			calc(var(--overlay-overflow) + var(--cutout-height) - var(--cutout-radius)) /
			var(--cutout-radius) var(--cutout-radius) no-repeat;
	mask-composite: subtract, add, add;
}

/* Right sidebar sits inside `.app-contents`: let the subtle brand wash layer
   cleanly over `.app-contents` without an extra opaque fill. */
:root.noctrinth-backdrop-active .app-sidebar {
	background: var(--brand-gradient-bg);
}

/* Winter and holiday themes define opaque hex `--brand-gradient-bg` values;
   replace them with a translucent brand wash when a custom backdrop is active. */
:root.noctrinth-backdrop-active.winter-mode .app-sidebar,
:root.noctrinth-backdrop-active.holiday-mode .app-sidebar {
	background: linear-gradient(
		0deg,
		color-mix(in srgb, var(--color-brand) 16%, transparent) 0%,
		color-mix(in srgb, var(--color-brand) 8%, transparent) 100%
	);
}

:root.noctrinth-backdrop-active .app-sidebar .sidebar-scroll-fade {
	background: linear-gradient(
		to bottom,
		transparent 0%,
		color-mix(in srgb, var(--noctrinth-solid-surface-1) 65%, transparent) 85%
	);
}

/* Sticky browse/install header: transparent at rest to avoid double-compounding
   over `.app-contents`, and higher-alpha when stuck so scrolling cards stay
   legible underneath without any expensive live `backdrop-filter`. */
:root.noctrinth-backdrop-active .sticky-browse-header {
	background-color: transparent;
}

:root.noctrinth-backdrop-active .sticky-browse-header.is-stuck {
	background-color: color-mix(in srgb, var(--noctrinth-solid-surface-1) 88%, transparent);
}

/* Floating overlays, modals, menus, tooltips, and open combobox dropdowns:
   crisp high-alpha surfaces with zero `backdrop-filter` cost (especially
   important on Linux/WebKitGTK where backdrop blurs composite on CPU). */
:root.noctrinth-backdrop-active .modal-body,
:root.noctrinth-backdrop-active .download-manager-panel,
:root.noctrinth-backdrop-active [role='menu'],
:root.noctrinth-backdrop-active [role='listbox'],
:root.noctrinth-backdrop-active .v-popper__inner {
	--surface-1: color-mix(in srgb, var(--noctrinth-solid-surface-1) 92%, transparent);
	--surface-1-5: color-mix(in srgb, var(--noctrinth-solid-surface-1-5) 92%, transparent);
	--surface-2: color-mix(in srgb, var(--noctrinth-solid-surface-2) 92%, transparent);
	--surface-2-5: color-mix(in srgb, var(--noctrinth-solid-surface-2-5) 92%, transparent);
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 94%, transparent);
	--surface-4: color-mix(in srgb, var(--noctrinth-solid-surface-4) 94%, transparent);
	--surface-5: color-mix(in srgb, var(--noctrinth-solid-surface-5) 90%, transparent);
	--color-bg: var(--surface-1);
	--color-raised-bg: var(--surface-3);
	--color-super-raised-bg: var(--surface-4);
	--color-button-bg: var(--surface-4);
	--color-divider: var(--surface-5);
	--color-divider-dark: var(--surface-5);
	--_popper-arrow-bg: var(--surface-3);
	backdrop-filter: none;
}
</style>
