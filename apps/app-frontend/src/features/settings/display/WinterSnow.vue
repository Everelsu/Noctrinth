<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { useGameRunning } from '@/composables/use-game-running'

defineProps<{ sidebarVisible: boolean }>()

interface Particle {
	x: number
	y: number
	vx: number
	vy: number
	velocity: number
	alpha: number
	lifeTime: number
	currentTime: number
	scale: number
	rotation: number
	rotationSpeed: number
	swayPhase: number
	swaySpeed: number
	swayAmp: number
	type: 0 | 1
}

const FADE_IN_MS = 450
const FADE_OUT_MS = 1600
const MAX_DT_MS = 50
const SPRITE_SIZE = 32

const containerRef = ref<HTMLDivElement | null>(null)
const canvasRef = ref<HTMLCanvasElement | null>(null)
const gameRunning = useGameRunning()

let rafId: number | null = null
let resizeObserver: ResizeObserver | null = null
let reducedMotionQuery: MediaQueryList | null = null
let lastFrameTime = 0
let width = 0
let height = 0
let dpr = 1
let maxParticles = 48

const particles: Particle[] = []
const freeParticles: Particle[] = []

let dotSprite: HTMLCanvasElement | null = null
let crystalSprite: HTMLCanvasElement | null = null

function createDotSprite(): HTMLCanvasElement {
	const canvas = document.createElement('canvas')
	canvas.width = SPRITE_SIZE
	canvas.height = SPRITE_SIZE
	const ctx = canvas.getContext('2d')
	if (!ctx) return canvas

	const center = SPRITE_SIZE / 2
	const gradient = ctx.createRadialGradient(center, center, 0, center, center, center * 0.85)
	gradient.addColorStop(0, 'rgba(235, 248, 255, 1)')
	gradient.addColorStop(0.45, 'rgba(220, 242, 255, 0.85)')
	gradient.addColorStop(1, 'rgba(220, 242, 255, 0)')
	ctx.fillStyle = gradient
	ctx.beginPath()
	ctx.arc(center, center, center * 0.85, 0, Math.PI * 2)
	ctx.fill()
	return canvas
}

function createCrystalSprite(): HTMLCanvasElement {
	const canvas = document.createElement('canvas')
	canvas.width = SPRITE_SIZE
	canvas.height = SPRITE_SIZE
	const ctx = canvas.getContext('2d')
	if (!ctx) return canvas

	const center = SPRITE_SIZE / 2
	const radius = SPRITE_SIZE * 0.42
	const branchOffset = radius * 0.52
	const branchLen = radius * 0.34
	const branchAngle = Math.PI / 5

	ctx.translate(center, center)
	ctx.strokeStyle = 'rgba(236, 248, 255, 0.95)'
	ctx.lineCap = 'round'
	ctx.lineWidth = 1.6

	for (let i = 0; i < 6; i++) {
		const angle = (i * Math.PI) / 3
		const cos = Math.cos(angle)
		const sin = Math.sin(angle)

		ctx.beginPath()
		ctx.moveTo(0, 0)
		ctx.lineTo(cos * radius, sin * radius)
		ctx.stroke()

		const bx = cos * branchOffset
		const by = sin * branchOffset
		for (const dir of [-1, 1]) {
			const a = angle + dir * branchAngle
			ctx.beginPath()
			ctx.moveTo(bx, by)
			ctx.lineTo(bx + Math.cos(a) * branchLen, by + Math.sin(a) * branchLen)
			ctx.stroke()
		}
	}

	return canvas
}

function spawnParticle(initialScatter: boolean): Particle {
	const particle: Particle = freeParticles.pop() ?? {
		x: 0,
		y: 0,
		vx: 0,
		vy: 0,
		velocity: 0,
		alpha: 0,
		lifeTime: 0,
		currentTime: 0,
		scale: 1,
		rotation: 0,
		rotationSpeed: 0,
		swayPhase: 0,
		swaySpeed: 0,
		swayAmp: 0,
		type: 0,
	}

	const isCrystal: 0 | 1 = Math.random() < 0.32 ? 1 : 0
	const angleDeg = 72 + Math.random() * 36
	const angleRad = (angleDeg * Math.PI) / 180

	particle.type = isCrystal
	particle.x = Math.random() * width
	particle.y = initialScatter ? Math.random() * height : -12 - Math.random() * 28
	particle.vx = Math.cos(angleRad)
	particle.vy = Math.sin(angleRad)
	particle.scale = isCrystal ? 0.32 + Math.random() * 0.3 : 0.14 + Math.random() * 0.2
	particle.velocity = (isCrystal ? 22 : 16) + Math.random() * (isCrystal ? 28 : 22)
	particle.alpha = isCrystal ? 0.35 + Math.random() * 0.45 : 0.3 + Math.random() * 0.5
	particle.lifeTime = 5500 + Math.random() * 6500
	particle.currentTime = initialScatter ? Math.random() * (particle.lifeTime * 0.7) : 0
	particle.rotation = Math.random() * Math.PI * 2
	particle.rotationSpeed = isCrystal ? (Math.random() - 0.5) * 0.9 : 0
	particle.swayPhase = Math.random() * Math.PI * 2
	particle.swaySpeed = 0.7 + Math.random() * 1.1
	particle.swayAmp = 8 + Math.random() * 16

	return particle
}

function particleAlpha(p: Particle): number {
	if (p.currentTime < FADE_IN_MS) {
		return p.alpha * (p.currentTime / FADE_IN_MS)
	}
	const remaining = p.lifeTime - p.currentTime
	if (remaining < FADE_OUT_MS) {
		const t = Math.max(0, remaining / FADE_OUT_MS)
		return p.alpha * t * t
	}
	return p.alpha
}

function updateParticles(dtMs: number) {
	const dtSec = dtMs / 1000
	for (let i = particles.length - 1; i >= 0; i--) {
		const p = particles[i]
		p.currentTime += dtMs
		if (p.currentTime >= p.lifeTime || p.y > height + 24 || p.x < -32 || p.x > width + 32) {
			particles.splice(i, 1)
			freeParticles.push(p)
			continue
		}
		p.swayPhase += p.swaySpeed * dtSec
		p.x += (p.vx * p.velocity + Math.sin(p.swayPhase) * p.swayAmp) * dtSec
		p.y += p.vy * p.velocity * dtSec
		if (p.type === 1) {
			p.rotation += p.rotationSpeed * dtSec
		}
	}

	const spawnBudget = Math.min(2, maxParticles - particles.length)
	for (let i = 0; i < spawnBudget; i++) {
		if (Math.random() < 0.35) {
			particles.push(spawnParticle(false))
		}
	}
}

function drawFrame(ctx: CanvasRenderingContext2D) {
	ctx.clearRect(0, 0, width, height)
	for (let i = 0; i < particles.length; i++) {
		const p = particles[i]
		const alpha = particleAlpha(p)
		if (alpha <= 0.01) continue

		const sprite = p.type === 1 ? crystalSprite : dotSprite
		if (!sprite) continue

		const drawSize = SPRITE_SIZE * p.scale
		const half = drawSize * 0.5
		ctx.globalAlpha = alpha
		if (p.type === 1) {
			ctx.save()
			ctx.translate(p.x, p.y)
			ctx.rotate(p.rotation)
			ctx.drawImage(sprite, -half, -half, drawSize, drawSize)
			ctx.restore()
		} else {
			ctx.drawImage(sprite, p.x - half, p.y - half, drawSize, drawSize)
		}
	}
	ctx.globalAlpha = 1
}

function tick(now: number) {
	const canvas = canvasRef.value
	const ctx = canvas?.getContext('2d')
	if (!canvas || !ctx || document.hidden || gameRunning.value) {
		rafId = null
		return
	}

	const dt = lastFrameTime ? Math.min(now - lastFrameTime, MAX_DT_MS) : 16
	lastFrameTime = now

	updateParticles(dt)
	drawFrame(ctx)
	rafId = window.requestAnimationFrame(tick)
}

function startLoop() {
	if (rafId !== null || document.hidden || reducedMotionQuery?.matches || gameRunning.value) return
	lastFrameTime = 0
	rafId = window.requestAnimationFrame(tick)
}

function stopLoop() {
	if (rafId !== null) {
		window.cancelAnimationFrame(rafId)
		rafId = null
	}
}

function syncCanvasSize() {
	const container = containerRef.value
	const canvas = canvasRef.value
	if (!container || !canvas) return

	const rect = container.getBoundingClientRect()
	const nextWidth = Math.max(1, Math.floor(rect.width))
	const nextHeight = Math.max(1, Math.floor(rect.height))
	const nextDpr = Math.min(window.devicePixelRatio || 1, 2)

	if (nextWidth === width && nextHeight === height && nextDpr === dpr) return

	width = nextWidth
	height = nextHeight
	dpr = nextDpr
	maxParticles = Math.max(28, Math.min(72, Math.floor((width * height) / 22000)))

	canvas.width = Math.floor(width * dpr)
	canvas.height = Math.floor(height * dpr)

	const ctx = canvas.getContext('2d')
	if (ctx) {
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
	}

	if (particles.length === 0) {
		for (let i = 0; i < maxParticles; i++) {
			particles.push(spawnParticle(true))
		}
	} else if (particles.length > maxParticles) {
		while (particles.length > maxParticles) {
			const removed = particles.pop()
			if (removed) freeParticles.push(removed)
		}
	}

	if (reducedMotionQuery?.matches && ctx) {
		drawFrame(ctx)
	}
}

function onVisibilityChange() {
	if (document.hidden) {
		stopLoop()
	} else {
		startLoop()
	}
}

function onReducedMotionChange() {
	if (reducedMotionQuery?.matches) {
		stopLoop()
		const ctx = canvasRef.value?.getContext('2d')
		if (ctx) drawFrame(ctx)
	} else {
		startLoop()
	}
}

watch(gameRunning, (running) => {
	if (running) {
		stopLoop()
	} else {
		startLoop()
	}
})

onMounted(() => {
	dotSprite = createDotSprite()
	crystalSprite = createCrystalSprite()
	reducedMotionQuery = window.matchMedia('(prefers-reduced-motion: reduce)')
	reducedMotionQuery.addEventListener('change', onReducedMotionChange)
	document.addEventListener('visibilitychange', onVisibilityChange)

	syncCanvasSize()

	if (containerRef.value && typeof ResizeObserver !== 'undefined') {
		resizeObserver = new ResizeObserver(() => syncCanvasSize())
		resizeObserver.observe(containerRef.value)
	}

	startLoop()
})

onBeforeUnmount(() => {
	stopLoop()
	resizeObserver?.disconnect()
	resizeObserver = null
	document.removeEventListener('visibilitychange', onVisibilityChange)
	reducedMotionQuery?.removeEventListener('change', onReducedMotionChange)
	reducedMotionQuery = null
	particles.length = 0
	freeParticles.length = 0
	dotSprite = null
	crystalSprite = null
})
</script>

<template>
	<div
		ref="containerRef"
		class="winter-snow"
		:class="{ 'winter-snow--sidebar': sidebarVisible }"
		aria-hidden="true"
	>
		<canvas ref="canvasRef" class="winter-snow__canvas" />
	</div>
</template>

<style scoped>
.winter-snow {
	position: fixed;
	inset: var(--top-bar-height) 0 0 var(--left-bar-width);
	z-index: 20;
	overflow: hidden;
	border-top-left-radius: var(--radius-xl);
	pointer-events: none;
}

.winter-snow--sidebar {
	right: var(--right-bar-width);
}

.winter-snow__canvas {
	display: block;
	width: 100%;
	height: 100%;
}
</style>
