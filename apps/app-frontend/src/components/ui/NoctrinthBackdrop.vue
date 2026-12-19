<script setup lang="ts">
/**
 * The background picture, behind the whole window. While there is one, the
 * window's frame and surfaces let it through via translucent surface tokens.
 *
 * Static images are pre-blurred (and downscaled if oversized) once into an
 * offscreen canvas so scrolling and overlays never pay a live full-window
 * CSS Gaussian blur cost on the GPU or CPU.
 *
 * A video is played under the same veil, muted and looping, and paused while
 * the window cannot be seen so it costs nothing in the tray.
 */
import { useDocumentVisibility } from '@vueuse/core'
import { computed, onBeforeUnmount, ref, watch, watchEffect } from 'vue'

import {
	backgroundBlur,
	backgroundDim,
	backgroundIsVideo,
	backgroundUrl,
} from '@/helpers/noctrinth-background'

const BLUR_MAX_DIM = 640
const SHARP_MAX_DIM = 1920

const bakedUrl = ref<string | null>(null)
const bakedIsBlurred = ref(false)
let activeBlobUrl: string | null = null
let bakeGeneration = 0

function revokeActiveBlob() {
	if (activeBlobUrl) {
		URL.revokeObjectURL(activeBlobUrl)
		activeBlobUrl = null
	}
}

async function bakeStaticBackdrop(sourceUrl: string, blur: boolean, generation: number) {
	const img = new Image()
	img.crossOrigin = 'anonymous'
	const loaded = await new Promise<boolean>((resolve) => {
		img.onload = () => resolve(true)
		img.onerror = () => resolve(false)
		img.src = sourceUrl
	})
	if (!loaded || generation !== bakeGeneration) return

	const nw = img.naturalWidth
	const nh = img.naturalHeight
	if (!nw || !nh) return

	const maxDim = blur ? BLUR_MAX_DIM : SHARP_MAX_DIM
	if (!blur && Math.max(nw, nh) <= maxDim) {
		revokeActiveBlob()
		bakedUrl.value = null
		bakedIsBlurred.value = false
		return
	}

	const scale = Math.min(1, maxDim / Math.max(nw, nh))
	const w = Math.max(1, Math.round(nw * scale))
	const h = Math.max(1, Math.round(nh * scale))

	const canvas = document.createElement('canvas')
	canvas.width = w
	canvas.height = h
	const ctx = canvas.getContext('2d')
	if (!ctx) return

	if (blur) {
		const padX = Math.round(w * 0.08)
		const padY = Math.round(h * 0.08)
		ctx.filter = 'blur(8px)'
		ctx.drawImage(img, -padX, -padY, w + padX * 2, h + padY * 2)
	} else {
		ctx.drawImage(img, 0, 0, w, h)
	}

	const blob = await new Promise<Blob | null>((resolve) =>
		canvas.toBlob(resolve, 'image/jpeg', blur ? 0.85 : 0.9),
	)
	if (!blob || generation !== bakeGeneration) return

	const nextUrl = URL.createObjectURL(blob)
	revokeActiveBlob()
	activeBlobUrl = nextUrl
	bakedUrl.value = nextUrl
	bakedIsBlurred.value = blur
}

watch(
	[backgroundUrl, backgroundBlur, backgroundIsVideo],
	([url, blur, isVideo]) => {
		bakeGeneration += 1
		const gen = bakeGeneration
		if (!url || isVideo) {
			revokeActiveBlob()
			bakedUrl.value = null
			bakedIsBlurred.value = false
			return
		}
		void bakeStaticBackdrop(url, blur, gen)
	},
	{ immediate: true },
)

onBeforeUnmount(() => {
	bakeGeneration += 1
	revokeActiveBlob()
})

/** Dimming is a separate compositor-only opacity layer so sliding dim never repaints the image. */
const veilOpacity = computed(() => Math.min(100, Math.max(0, backgroundDim.value)) / 100)
const effectiveImageUrl = computed(() => bakedUrl.value ?? backgroundUrl.value)
const needsLiveBlur = computed(
	() => backgroundBlur.value && (backgroundIsVideo.value || !bakedIsBlurred.value),
)

const video = ref<HTMLVideoElement | null>(null)
const visibility = useDocumentVisibility()
watch([visibility, video], ([state, element]) => {
	if (!element) return
	if (state === 'visible') void element.play().catch(() => {})
	else element.pause()
})

watchEffect(() => {
	const active = !!backgroundUrl.value
	document.documentElement.classList.toggle('noctrinth-backdrop-active', active)
	document.documentElement.classList.toggle(
		'noctrinth-backdrop-video',
		active && backgroundIsVideo.value,
	)
})
</script>

<template>
	<Transition name="noctrinth-backdrop">
		<div v-if="backgroundUrl" class="noctrinth-backdrop" aria-hidden="true">
			<Transition name="noctrinth-backdrop">
				<video
					v-if="backgroundIsVideo"
					:key="`video:${backgroundUrl}`"
					ref="video"
					class="noctrinth-backdrop__media"
					:class="{ 'noctrinth-backdrop__media--blur': needsLiveBlur }"
					:src="backgroundUrl"
					autoplay
					muted
					loop
					playsinline
					disablepictureinpicture
				/>
				<img
					v-else
					:key="`image:${backgroundUrl}`"
					class="noctrinth-backdrop__media"
					:class="{ 'noctrinth-backdrop__media--blur': needsLiveBlur }"
					:src="effectiveImageUrl ?? undefined"
					alt=""
					decoding="async"
				/>
			</Transition>
			<div class="noctrinth-backdrop__veil" :style="{ opacity: veilOpacity }" />
		</div>
	</Transition>
</template>

<style>
.noctrinth-backdrop {
	position: fixed;
	inset: 0;
	z-index: 0;
	pointer-events: none;
	overflow: hidden;
	contain: strict;
	transform: translate3d(0, 0, 0);
	backface-visibility: hidden;
}

.noctrinth-backdrop__media {
	position: absolute;
	inset: 0;
	width: 100%;
	height: 100%;
	object-fit: cover;
	transform: translate3d(0, 0, 0);
}

.noctrinth-backdrop__media--blur {
	filter: blur(14px);
	/* The blur pulls the edges in; scaled up so they stay off-screen. */
	transform: translate3d(0, 0, 0) scale(1.08);
}

.noctrinth-backdrop__veil {
	position: absolute;
	inset: 0;
	background-color: #000;
	pointer-events: none;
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

.noctrinth-backdrop-enter-active,
.noctrinth-backdrop-leave-active {
	transition: opacity 0.4s ease;
}

.noctrinth-backdrop-enter-from,
.noctrinth-backdrop-leave-to {
	opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
	.noctrinth-backdrop-enter-active,
	.noctrinth-backdrop-leave-active {
		transition: none;
	}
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
	isolation: isolate;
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
:root.noctrinth-backdrop-active :has(> .combobox-options-scrollbar),
:root.noctrinth-backdrop-active .v-popper--theme-dropdown .v-popper__inner,
:root.noctrinth-backdrop-active .v-popper__inner.v-popper--theme-tooltip,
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

/* Avoid live backdrop-filter compositing on modal overlays over video backdrops
   or on Linux/WebKitGTK where backdrop-filter falls back to CPU compositing. */
:root.os-linux.noctrinth-backdrop-active .modal-overlay.shown,
:root.noctrinth-backdrop-video .modal-overlay.shown {
	backdrop-filter: none;
	-webkit-backdrop-filter: none;
}
</style>
