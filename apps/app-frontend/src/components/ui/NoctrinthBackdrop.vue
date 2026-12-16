<script setup lang="ts">
/**
 * The background picture, behind the whole window. While there is one, the
 * window's frame lets it through, and the cards on a page a little of it.
 *
 * Static images are pre-blurred (and downscaled if oversized) once into an
 * offscreen canvas so scrolling and overlays never pay a live full-window
 * CSS Gaussian blur cost on the GPU.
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

/** The darkening is a veil over the picture: in the same layer, or over the video. */
const veil = computed(
	() => `rgba(0, 0, 0, ${Math.min(100, Math.max(0, backgroundDim.value)) / 100})`,
)
const effectiveImageUrl = computed(() => bakedUrl.value ?? backgroundUrl.value)
const backgroundImage = computed(
	() => `linear-gradient(${veil.value}, ${veil.value}), url(${effectiveImageUrl.value})`,
)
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
		<div
			v-if="backgroundUrl"
			:key="backgroundUrl"
			class="noctrinth-backdrop"
			:class="{ 'noctrinth-backdrop--blur': needsLiveBlur }"
			:style="backgroundIsVideo ? undefined : { backgroundImage }"
		>
			<template v-if="backgroundIsVideo">
				<video
					ref="video"
					class="noctrinth-backdrop__video"
					:src="backgroundUrl"
					autoplay
					muted
					loop
					playsinline
					disablepictureinpicture
				/>
				<span class="noctrinth-backdrop__video" :style="{ background: veil }" />
			</template>
		</div>
	</Transition>
</template>

<style>
.noctrinth-backdrop {
	position: fixed;
	inset: 0;
	z-index: 0;
	pointer-events: none;
	background-position: center;
	background-size: cover;
	background-repeat: no-repeat;
	contain: strict;
	will-change: transform;
}

.noctrinth-backdrop__video {
	position: absolute;
	inset: 0;
	width: 100%;
	height: 100%;
	object-fit: cover;
}

.noctrinth-backdrop::after {
	/* A glow of the accent from the top corner, so the picture sits in the
	   same colour as everything over it. */
	content: '';
	position: absolute;
	inset: 0;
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

.noctrinth-backdrop--blur {
	filter: blur(14px);
	/* The blur pulls the edges in; scaled up so they stay off-screen. */
	transform: scale(1.08);
}

.noctrinth-backdrop-enter-active,
.noctrinth-backdrop-leave-active {
	transition: opacity 0.4s ease;
}

.noctrinth-backdrop-enter-from,
.noctrinth-backdrop-leave-to {
	opacity: 0;
}

:root.noctrinth-backdrop-active .app-grid-layout {
	background-color: color-mix(in srgb, var(--color-raised-bg) 45%, transparent);
}

:root.noctrinth-backdrop-active .app-grid-navbar,
:root.noctrinth-backdrop-active .app-title-bar,
:root.noctrinth-backdrop-active .app-window-controls {
	background-color: transparent;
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

:root.noctrinth-backdrop-active body {
	/* The theme's solid surfaces, kept here so the page can mix from them. */
	--noctrinth-solid-surface-2: var(--surface-2);
	--noctrinth-solid-surface-3: var(--surface-3);
	--noctrinth-solid-surface-4: var(--surface-4);
}

:root.noctrinth-backdrop-active .app-contents {
	background-color: color-mix(in srgb, var(--color-bg) 50%, transparent);

	/* The cards on a page let the picture through too, a little. */
	--surface-2: color-mix(in srgb, var(--noctrinth-solid-surface-2) 72%, transparent);
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 72%, transparent);
	--surface-4: color-mix(in srgb, var(--noctrinth-solid-surface-4) 72%, transparent);
	--color-raised-bg: var(--surface-3);
	--color-button-bg: var(--surface-4);
}

/* The frame's buttons — the sidebar's, the title bar's, the window's own — lit
   on hover with a veil rather than a solid grey disc. */
:root.noctrinth-backdrop-active .app-grid-layout,
:root.noctrinth-backdrop-active .app-window-controls {
	--color-button-bg: color-mix(in srgb, var(--noctrinth-solid-surface-4) 55%, transparent);
}

/* What opens over everything is frosted glass: mostly solid, so it reads as
   easily as before, with a lighter blur radius that stays smooth while gaming. */
:root.noctrinth-backdrop-active .modal-body,
:root.noctrinth-backdrop-active .download-manager-panel {
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 82%, transparent);
	--color-raised-bg: var(--surface-3);
	backdrop-filter: blur(12px);
}

/* The header pinned over the browse results while adding to an instance. */
:root.noctrinth-backdrop-active .browse-install-header {
	background-color: color-mix(in srgb, var(--color-bg) 62%, transparent);
	backdrop-filter: blur(12px);
}

/* Menus and tooltips stay crisp without spinning up a GPU blur pass on every hover. */
:root.noctrinth-backdrop-active [role='menu'],
:root.noctrinth-backdrop-active .v-popper--theme-dropdown .v-popper__inner,
:root.noctrinth-backdrop-active .v-popper__inner.v-popper--theme-tooltip {
	--surface-3: color-mix(in srgb, var(--noctrinth-solid-surface-3) 92%, transparent);
	--_popper-arrow-bg: var(--surface-3);
	backdrop-filter: none;
}

/* An open dropdown list is drawn inside the page; it stays solid to be read. */
:root.noctrinth-backdrop-active .app-contents :has(> .combobox-options-scrollbar) {
	--surface-4: var(--noctrinth-solid-surface-4);
}

:root.noctrinth-backdrop-active .app-sidebar {
	/* The accent's own wash, which is see-through already, over a light veil. */
	background:
		var(--brand-gradient-bg),
		linear-gradient(
			color-mix(in srgb, var(--noctrinth-solid-surface-3) 45%, transparent),
			color-mix(in srgb, var(--noctrinth-solid-surface-3) 45%, transparent)
		);
}

/* Lighter compositing over live video so menus and modals stay smooth on integrated GPUs. */
:root.noctrinth-backdrop-video .modal-body,
:root.noctrinth-backdrop-video .download-manager-panel,
:root.noctrinth-backdrop-video .browse-install-header {
	backdrop-filter: blur(8px);
}

/* WebKitGTK on Linux composites large high-radius backdrop blurs on the CPU. */
:root.os-linux.noctrinth-backdrop-active .modal-body,
:root.os-linux.noctrinth-backdrop-active .download-manager-panel,
:root.os-linux.noctrinth-backdrop-active .browse-install-header {
	backdrop-filter: blur(8px);
}
</style>
