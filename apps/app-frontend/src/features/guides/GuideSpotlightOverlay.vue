<script setup lang="ts">
import { CheckIcon, ChevronLeftIcon, ChevronRightIcon, XIcon } from '@modrinth/assets'
import { Button, IconButton, injectPopupNotificationManager, useVIntl } from '@modrinth/ui'
import { computed, markRaw, nextTick, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { list as listInstances } from '@/helpers/instance'
import { injectOnboardingChecklist } from '@/providers/onboarding-checklist'

import { guideMessages } from './guide-messages'
import GuideWelcomeToast from './GuideWelcomeToast.vue'
import { useDiscordInviteToast } from './use-discord-invite-toast'
import { useInteractiveGuide } from './use-interactive-guide'

interface SpotlightRect {
	x: number
	y: number
	width: number
	height: number
}

interface Point {
	x: number
	y: number
}

interface ClickRipple {
	id: number
	x: number
	y: number
}

const SPOTLIGHT_PADDING = 6
const DOCK_CARD_WIDTH = 360
const DOCK_CARD_ESTIMATED_HEIGHT = 200
const DOCK_MARGIN = 24
const DOCK_LEFT_OFFSET = 84

const { formatMessage } = useVIntl()
const router = useRouter()
const route = useRoute()
const onboarding = injectOnboardingChecklist()
const popupNotifications = injectPopupNotificationManager()
useDiscordInviteToast()
const {
	activeGuide,
	activeStep,
	currentStepIndex,
	totalSteps,
	isFirstStep,
	isLastStep,
	openedModalByGuide,
	startGuide,
	nextStep,
	prevStep,
	closeGuide,
	openHub,
	syncGuideModal,
	hasSeenFirstLaunchGuide,
	markFirstLaunchGuideSeen,
} = useInteractiveGuide()

const spotlightRect = ref<SpotlightRect | null>(null)
const viewportSize = ref({ width: window.innerWidth, height: window.innerHeight })
const cardRef = ref<HTMLElement | null>(null)
let firstLaunchPopupId: number | null = null

const cursorPos = ref<Point | null>(null)
const cursorVisible = ref(false)
const cursorMode = ref<'arrow' | 'hand'>('arrow')
const cursorPressing = ref(false)
const cursorTrail = ref<Array<Point & { opacity: number }>>([])
const clickRipples = ref<ClickRipple[]>([])

let rippleSeq = 0
let transitionToken = 0
let rafMeasureId: number | null = null
let cursorAnimRafId: number | null = null
let retryTimers: ReturnType<typeof setTimeout>[] = []
let rippleTimers: ReturnType<typeof setTimeout>[] = []
let reminderInterval: ReturnType<typeof setInterval> | null = null
let firstLaunchTimer: ReturnType<typeof setTimeout> | null = null
let mutationObserver: MutationObserver | null = null
let overrideSpotlightSelector: { primary: string; fallback?: string } | null = null

const prefersReducedMotion = () =>
	typeof window !== 'undefined' &&
	window.matchMedia?.('(prefers-reduced-motion: reduce)').matches

watch(
	() => [
		onboarding.isReady.value,
		onboarding.hasCreatedInstance.value,
		onboarding.hasLoggedIntoMinecraft.value,
	],
	([isReady, hasCreatedInstance, hasLoggedIntoMinecraft]) => {
		if (!isReady || hasCreatedInstance || hasLoggedIntoMinecraft) return
		if (hasSeenFirstLaunchGuide() || activeGuide.value || firstLaunchPopupId !== null) return
		if (firstLaunchTimer) clearTimeout(firstLaunchTimer)
		firstLaunchTimer = setTimeout(() => {
			firstLaunchTimer = null
			if (hasSeenFirstLaunchGuide() || activeGuide.value || firstLaunchPopupId !== null) return
			markFirstLaunchGuideSeen()
			const notification = popupNotifications.addPopupNotification({
				contentType: 'custom',
				component: markRaw(GuideWelcomeToast),
				componentProps: {
					onAccept: () => {
						if (firstLaunchPopupId !== null) {
							popupNotifications.removeNotification(firstLaunchPopupId)
							firstLaunchPopupId = null
						}
						startGuide('first-screen')
					},
					onDismiss: () => {
						if (firstLaunchPopupId !== null) {
							popupNotifications.removeNotification(firstLaunchPopupId)
							firstLaunchPopupId = null
						}
					},
				},
				autoCloseMs: null,
			})
			firstLaunchPopupId = notification.id
		}, 1400)
	},
	{ immediate: true },
)

function findVisibleElement(selector?: string): HTMLElement | null {
	if (!selector) return null
	const candidates = document.querySelectorAll<HTMLElement>(selector)
	for (const el of candidates) {
		const rect = el.getBoundingClientRect()
		const style = window.getComputedStyle(el)
		if (
			rect.width > 0 &&
			rect.height > 0 &&
			style.visibility !== 'hidden' &&
			style.display !== 'none' &&
			Number.parseFloat(style.opacity) > 0.05
		) {
			return el
		}
	}
	return null
}

function rectFromElement(el: HTMLElement): SpotlightRect {
	const rect = el.getBoundingClientRect()
	const x = Math.max(4, rect.left - SPOTLIGHT_PADDING)
	const y = Math.max(4, rect.top - SPOTLIGHT_PADDING)
	const right = Math.min(window.innerWidth - 4, rect.right + SPOTLIGHT_PADDING)
	const bottom = Math.min(window.innerHeight - 4, rect.bottom + SPOTLIGHT_PADDING)

	return {
		x,
		y,
		width: Math.max(16, right - x),
		height: Math.max(16, bottom - y),
	}
}

function clickPointForRect(rect: SpotlightRect): Point {
	const offsetX = Math.min(Math.max(rect.width * 0.62, 20), Math.max(20, rect.width - 24))
	const offsetY = Math.min(Math.max(rect.height * 0.52, 14), Math.max(14, rect.height - 14))
	return {
		x: Math.round(rect.x + offsetX),
		y: Math.round(rect.y + offsetY),
	}
}

function measureTarget(updateCursorImmediately = false): SpotlightRect | null {
	viewportSize.value = { width: window.innerWidth, height: window.innerHeight }
	const step = activeStep.value
	if (!step) {
		spotlightRect.value = null
		return null
	}

	const primary = overrideSpotlightSelector?.primary ?? step.targetSelector
	const fallback = overrideSpotlightSelector?.fallback ?? step.fallbackSelector

	const el = findVisibleElement(primary) ?? findVisibleElement(fallback)
	if (!el) {
		spotlightRect.value = null
		return null
	}

	const nextRect = rectFromElement(el)
	spotlightRect.value = nextRect
	if (updateCursorImmediately && cursorAnimRafId === null) {
		cursorPos.value = clickPointForRect(nextRect)
		cursorVisible.value = true
	}
	return nextRect
}

function scheduleMeasure() {
	if (rafMeasureId !== null) return
	rafMeasureId = window.requestAnimationFrame(() => {
		rafMeasureId = null
		measureTarget(true)
	})
}

function clearRetryTimers() {
	for (const timer of retryTimers) {
		clearTimeout(timer)
	}
	retryTimers = []
}

function stopReminderLoop() {
	if (reminderInterval !== null) {
		clearInterval(reminderInterval)
		reminderInterval = null
	}
}

function stopCursorAnimation() {
	if (cursorAnimRafId !== null) {
		window.cancelAnimationFrame(cursorAnimRafId)
		cursorAnimRafId = null
	}
	cursorTrail.value = []
}

function triggerClickWave(point?: Point) {
	const target = point ?? cursorPos.value
	if (!target) return

	cursorMode.value = 'hand'
	cursorPressing.value = true
	const releaseTimer = setTimeout(() => {
		cursorPressing.value = false
	}, 190)
	rippleTimers.push(releaseTimer)

	const id = ++rippleSeq
	clickRipples.value = [...clickRipples.value, { id, x: target.x, y: target.y }]
	const cleanupTimer = setTimeout(() => {
		clickRipples.value = clickRipples.value.filter((r) => r.id !== id)
	}, 920)
	rippleTimers.push(cleanupTimer)
}

function easeInOutCubic(t: number): number {
	return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2
}

function animateCursorTo(target: Point, token: number): Promise<void> {
	stopCursorAnimation()
	cursorVisible.value = true

	if (prefersReducedMotion()) {
		cursorPos.value = target
		cursorMode.value = 'hand'
		return Promise.resolve()
	}

	const start: Point = cursorPos.value ?? {
		x: Math.round(window.innerWidth * 0.5),
		y: Math.round(window.innerHeight * 0.52),
	}

	const dx = target.x - start.x
	const dy = target.y - start.y
	const distance = Math.hypot(dx, dy)

	if (distance < 6) {
		cursorPos.value = target
		cursorMode.value = 'hand'
		return Promise.resolve()
	}

	cursorMode.value = 'arrow'
	const duration = Math.min(860, Math.max(420, Math.round(380 + distance * 0.52)))

	const midX = (start.x + target.x) / 2
	const midY = (start.y + target.y) / 2
	const nx = -dy / distance
	const ny = dx / distance
	const arcMagnitude = Math.min(110, Math.max(28, distance * 0.18))
	const arcDirection = dx >= 0 ? -1 : 1
	const controlX = midX + nx * arcMagnitude * arcDirection
	const controlY = midY + ny * arcMagnitude * arcDirection

	const startTime = performance.now()
	const trailHistory: Point[] = []

	return new Promise((resolve) => {
		const frame = (now: number) => {
			if (token !== transitionToken) {
				stopCursorAnimation()
				resolve()
				return
			}

			const rawT = Math.min(1, (now - startTime) / duration)
			const t = easeInOutCubic(rawT)
			const inv = 1 - t
			const x = inv * inv * start.x + 2 * inv * t * controlX + t * t * target.x
			const y = inv * inv * start.y + 2 * inv * t * controlY + t * t * target.y

			cursorPos.value = { x, y }

			if (rawT > 0.82) {
				cursorMode.value = 'hand'
			}

			trailHistory.push({ x, y })
			if (trailHistory.length > 10) trailHistory.shift()
			cursorTrail.value = trailHistory
				.filter((_, idx) => idx % 2 === 0)
				.map((pt, idx, arr) => ({
					x: pt.x,
					y: pt.y,
					opacity: ((idx + 1) / (arr.length + 1)) * 0.42 * (1 - rawT * 0.7),
				}))

			if (rawT < 1) {
				cursorAnimRafId = window.requestAnimationFrame(frame)
			} else {
				cursorAnimRafId = null
				cursorPos.value = target
				cursorMode.value = 'hand'
				cursorTrail.value = []
				resolve()
			}
		}

		cursorAnimRafId = window.requestAnimationFrame(frame)
	})
}

function wait(ms: number): Promise<void> {
	return new Promise((resolve) => {
		const t = setTimeout(resolve, ms)
		retryTimers.push(t)
	})
}

async function syncStepTarget() {
	const token = ++transitionToken
	clearRetryTimers()
	stopReminderLoop()
	stopCursorAnimation()
	overrideSpotlightSelector = null

	const step = activeStep.value
	if (!step) {
		spotlightRect.value = null
		cursorVisible.value = false
		return
	}

	let resolvedRoute = step.route
	if (step.instanceRoute !== undefined) {
		try {
			const instances = await listInstances()
			if (token !== transitionToken) return
			if (instances.length > 0) {
				const encodedId = encodeURIComponent(instances[0].id)
				resolvedRoute = step.instanceRoute
					? `/instance/${encodedId}/${step.instanceRoute}`
					: `/instance/${encodedId}`
			} else {
				resolvedRoute = step.instanceRoute
					? `/guide-demo/${step.instanceRoute}`
					: '/guide-demo'
			}
		} catch {
			resolvedRoute = step.instanceRoute ? `/guide-demo/${step.instanceRoute}` : '/guide-demo'
		}
	}

	if (resolvedRoute && route.path !== resolvedRoute) {
		try {
			await router.push(resolvedRoute)
		} catch {
			// Ignore redundant navigation errors.
		}
		if (token !== transitionToken) return
	}

	const desiredModal = step.modal ?? null
	const needsToOpenModal = desiredModal !== null && openedModalByGuide.value !== desiredModal

	if (needsToOpenModal && step.openTriggerSelector) {
		await syncGuideModal(null)
		if (token !== transitionToken) return
		await nextTick()
		await wait(80)
		if (token !== transitionToken) return

		overrideSpotlightSelector = {
			primary: step.openTriggerSelector,
			fallback: step.openTriggerFallbackSelector,
		}
		const triggerRect = measureTarget(false)
		if (triggerRect) {
			const triggerPoint = clickPointForRect(triggerRect)
			await animateCursorTo(triggerPoint, token)
			if (token !== transitionToken) return
			triggerClickWave(triggerPoint)
			await wait(340)
			if (token !== transitionToken) return
		}
		overrideSpotlightSelector = null
	}

	await syncGuideModal(desiredModal)
	if (token !== transitionToken) return
	await nextTick()

	let rect = measureTarget(false)
	if (!rect) {
		await wait(160)
		if (token !== transitionToken) return
		rect = measureTarget(false)
	}
	if (!rect) {
		await wait(240)
		if (token !== transitionToken) return
		rect = measureTarget(false)
	}

	if (rect) {
		const point = clickPointForRect(rect)
		await animateCursorTo(point, token)
		if (token !== transitionToken) return
		triggerClickWave(point)

		for (const delay of [260, 520]) {
			retryTimers.push(
				setTimeout(() => {
					if (token !== transitionToken) return
					measureTarget(true)
				}, delay),
			)
		}

		if (!prefersReducedMotion()) {
			reminderInterval = setInterval(() => {
				if (token !== transitionToken || !cursorVisible.value) return
				triggerClickWave()
			}, 3400)
		}
	} else {
		cursorVisible.value = false
	}
}

/**
 * Keeps the guide card anchored in a stable bottom-right dock so it never jumps
 * around or covers centered modals. Only slides to bottom-left if the
 * spotlighted element itself sits inside the bottom-right corner.
 */
const dockSide = computed<'right' | 'left'>(() => {
	const rect = spotlightRect.value
	if (!rect) return 'right'

	const vw = viewportSize.value.width
	const vh = viewportSize.value.height
	const cardHeight = cardRef.value?.offsetHeight ?? DOCK_CARD_ESTIMATED_HEIGHT
	const dockLeft = vw - DOCK_CARD_WIDTH - DOCK_MARGIN
	const dockTop = vh - cardHeight - DOCK_MARGIN

	const overlapsRightDock =
		rect.x + rect.width > dockLeft - 12 &&
		rect.y + rect.height > dockTop - 12

	return overlapsRightDock ? 'left' : 'right'
})

const cardStyle = computed(() => {
	const vw = viewportSize.value.width
	const width = Math.min(DOCK_CARD_WIDTH, vw - DOCK_MARGIN * 2)
	const left =
		dockSide.value === 'right'
			? Math.max(DOCK_MARGIN, vw - width - DOCK_MARGIN)
			: Math.min(DOCK_LEFT_OFFSET, vw - width - DOCK_MARGIN)

	return {
		width: `${width}px`,
		left: `${Math.round(left)}px`,
		bottom: `${DOCK_MARGIN}px`,
	}
})

function handleKeydown(event: KeyboardEvent) {
	if (!activeStep.value) return
	if (event.key === 'Escape') {
		event.preventDefault()
		event.stopPropagation()
		closeGuide()
	} else if (event.key === 'ArrowRight' || event.key === 'Enter') {
		const target = event.target as HTMLElement | null
		if (target && ['BUTTON', 'A', 'INPUT', 'TEXTAREA'].includes(target.tagName)) return
		event.preventDefault()
		nextStep()
	} else if (event.key === 'ArrowLeft') {
		event.preventDefault()
		prevStep()
	}
}

function attachListeners() {
	window.addEventListener('resize', scheduleMeasure, { passive: true })
	window.addEventListener('scroll', scheduleMeasure, { capture: true, passive: true })
	window.addEventListener('keydown', handleKeydown, true)
	if (!mutationObserver) {
		mutationObserver = new MutationObserver(scheduleMeasure)
		mutationObserver.observe(document.body, {
			childList: true,
			subtree: true,
			attributes: true,
			attributeFilter: ['class', 'style'],
		})
	}
}

function detachListeners() {
	transitionToken++
	window.removeEventListener('resize', scheduleMeasure)
	window.removeEventListener('scroll', scheduleMeasure, true)
	window.removeEventListener('keydown', handleKeydown, true)
	if (mutationObserver) {
		mutationObserver.disconnect()
		mutationObserver = null
	}
	if (rafMeasureId !== null) {
		window.cancelAnimationFrame(rafMeasureId)
		rafMeasureId = null
	}
	stopCursorAnimation()
	stopReminderLoop()
	clearRetryTimers()
	for (const timer of rippleTimers) {
		clearTimeout(timer)
	}
	rippleTimers = []
	clickRipples.value = []
	cursorVisible.value = false
	cursorPos.value = null
	cursorMode.value = 'arrow'
	overrideSpotlightSelector = null
}

watch(
	() => [activeGuide.value?.id, currentStepIndex.value],
	([guideId]) => {
		if (guideId) {
			if (firstLaunchPopupId !== null) {
				popupNotifications.removeNotification(firstLaunchPopupId)
				firstLaunchPopupId = null
			}
			attachListeners()
			void syncStepTarget()
		} else {
			detachListeners()
			spotlightRect.value = null
			if (route.path.startsWith('/guide-demo')) {
				void router.push('/')
			}
		}
	},
	{ immediate: true },
)

onUnmounted(() => {
	detachListeners()
	if (firstLaunchTimer) {
		clearTimeout(firstLaunchTimer)
		firstLaunchTimer = null
	}
})
</script>

<template>
	<Teleport to="body">
		<Transition name="guide-fade">
			<div
				v-if="activeGuide && activeStep"
				class="fixed inset-0 z-[10000] pointer-events-none select-none"
				role="dialog"
				aria-modal="true"
				:aria-label="formatMessage(activeStep.title)"
			>
				<svg
					class="fixed inset-0 w-full h-full pointer-events-auto"
					:viewBox="`0 0 ${viewportSize.width} ${viewportSize.height}`"
					preserveAspectRatio="none"
				>
					<defs>
						<mask id="noctrinth-guide-spotlight-mask">
							<rect x="0" y="0" width="100%" height="100%" fill="white" />
							<rect
								v-if="spotlightRect"
								:x="spotlightRect.x"
								:y="spotlightRect.y"
								:width="spotlightRect.width"
								:height="spotlightRect.height"
								rx="12"
								ry="12"
								fill="black"
								class="guide-cutout-rect"
							/>
						</mask>
					</defs>
					<rect
						x="0"
						y="0"
						width="100%"
						height="100%"
						fill="rgba(0, 0, 0, 0.54)"
						mask="url(#noctrinth-guide-spotlight-mask)"
					/>
				</svg>

				<div
					v-if="spotlightRect"
					class="guide-spotlight-ring fixed pointer-events-none rounded-[12px]"
					:style="{
						left: `${spotlightRect.x}px`,
						top: `${spotlightRect.y}px`,
						width: `${spotlightRect.width}px`,
						height: `${spotlightRect.height}px`,
					}"
				/>

				<div
					v-for="(dot, idx) in cursorTrail"
					:key="`trail-${idx}`"
					class="guide-cursor-trail fixed pointer-events-none rounded-full"
					aria-hidden="true"
					:style="{
						left: `${dot.x}px`,
						top: `${dot.y}px`,
						opacity: dot.opacity,
					}"
				/>

				<div
					v-for="ripple in clickRipples"
					:key="ripple.id"
					class="guide-ripple-anchor fixed pointer-events-none"
					aria-hidden="true"
					:style="{
						left: `${ripple.x}px`,
						top: `${ripple.y}px`,
					}"
				>
					<span class="guide-ripple-wave guide-ripple-wave-primary" />
					<span class="guide-ripple-wave guide-ripple-wave-secondary" />
				</div>

				<div
					v-if="cursorVisible && cursorPos"
					class="guide-cursor fixed pointer-events-none"
					:class="{ 'is-pressing': cursorPressing }"
					aria-hidden="true"
					:style="{
						transform: `translate3d(${cursorPos.x}px, ${cursorPos.y}px, 0)`,
					}"
				>
					<svg
						v-if="cursorMode === 'arrow'"
						class="guide-cursor-svg guide-cursor-arrow"
						width="32"
						height="32"
						viewBox="0 0 32 32"
						fill="none"
						xmlns="http://www.w3.org/2000/svg"
					>
						<path
							d="M6.5 4.2L24.5 18.4L16.3 19.6L19.4 26.8C19.8 27.7 19.4 28.8 18.4 29.2C17.5 29.6 16.4 29.2 16 28.2L12.9 21.1L7.3 26.4L6.5 4.2Z"
							fill="#0f1116"
							stroke="#ffffff"
							stroke-width="2.4"
							stroke-linejoin="round"
						/>
					</svg>
					<svg
						v-else
						class="guide-cursor-svg guide-cursor-hand"
						width="34"
						height="34"
						viewBox="0 0 34 34"
						fill="none"
						xmlns="http://www.w3.org/2000/svg"
					>
						<path
							d="M12.5 4.5C12.5 3.1 13.6 2 15 2C16.4 2 17.5 3.1 17.5 4.5V13.2C18 12.6 18.8 12.2 19.7 12.2C21.1 12.2 22.2 13.2 22.4 14.5C22.9 14 23.6 13.7 24.4 13.7C25.8 13.7 26.9 14.8 27 16.2C27.5 15.8 28.1 15.6 28.7 15.6C30.1 15.6 31.2 16.7 31.2 18.1V22.4C31.2 27.6 27 31.5 21.7 31.5H18.4C14.7 31.5 11.7 29.8 9.4 26.8L5.2 21.3C4.3 20.1 4.5 18.4 5.7 17.5C6.8 16.7 8.4 16.9 9.3 18L12.5 21.6V4.5Z"
							fill="#ffffff"
							stroke="#111318"
							stroke-width="2.2"
							stroke-linecap="round"
							stroke-linejoin="round"
						/>
						<path
							d="M16.5 21V26.2M20.5 20.5V26.2M24.5 21V26.2"
							stroke="#cfd4dc"
							stroke-width="1.8"
							stroke-linecap="round"
						/>
					</svg>
				</div>

				<div
					ref="cardRef"
					class="guide-callout-card fixed pointer-events-auto rounded-2xl border border-solid border-surface-5 bg-bg-raised shadow-2xl p-4 flex flex-col gap-3 select-text"
					:style="cardStyle"
				>
					<div class="flex items-center justify-between gap-2">
						<span class="text-xs font-medium text-secondary truncate">
							{{
								formatMessage(guideMessages.overlayStepCounter, {
									current: currentStepIndex + 1,
									total: totalSteps,
								})
							}}
							· {{ formatMessage(activeGuide.title) }}
						</span>
						<IconButton
							type="quiet"
							size="sm"
							:label="formatMessage(guideMessages.overlayClose)"
							@click="closeGuide"
						>
							<XIcon />
						</IconButton>
					</div>

					<div class="flex flex-col gap-1.5">
						<h3 class="m-0 text-base font-semibold leading-snug text-contrast">
							{{ formatMessage(activeStep.title) }}
						</h3>
						<p class="m-0 text-sm leading-6 text-primary">
							{{ formatMessage(activeStep.body) }}
						</p>
					</div>

					<div
						class="flex items-center justify-between gap-2 pt-2 border-0 border-t border-solid border-surface-5"
					>
						<Button type="quiet" size="sm" @click="openHub">
							{{ formatMessage(guideMessages.overlayAllGuides) }}
						</Button>
						<div class="flex items-center gap-1.5">
							<Button v-if="!isFirstStep" size="sm" @click="prevStep">
								<ChevronLeftIcon />
								{{ formatMessage(guideMessages.overlayBack) }}
							</Button>
							<Button size="sm" type="colored" color="brand" @click="nextStep">
								<CheckIcon v-if="isLastStep" />
								{{
									formatMessage(
										isLastStep ? guideMessages.overlayFinish : guideMessages.overlayNext,
									)
								}}
								<ChevronRightIcon v-if="!isLastStep" />
							</Button>
						</div>
					</div>
				</div>
			</div>
		</Transition>
	</Teleport>
</template>

<style scoped>
.guide-cutout-rect {
	transition:
		x 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		y 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		width 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		height 0.24s cubic-bezier(0.22, 1, 0.36, 1);
}

.guide-spotlight-ring {
	border: 2px solid var(--color-brand);
	box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-brand) 22%, transparent);
	transition:
		left 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		top 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		width 0.24s cubic-bezier(0.22, 1, 0.36, 1),
		height 0.24s cubic-bezier(0.22, 1, 0.36, 1);
}

.guide-callout-card {
	z-index: 10003;
	transition: left 0.26s cubic-bezier(0.22, 1, 0.36, 1);
}

.guide-cursor {
	left: 0;
	top: 0;
	will-change: transform;
	z-index: 10002;
}

.guide-cursor-svg {
	display: block;
	filter: drop-shadow(0 4px 10px rgba(0, 0, 0, 0.58));
	transition: transform 0.14s cubic-bezier(0.22, 1, 0.36, 1);
}

.guide-cursor-arrow {
	transform: translate(-6px, -4px);
	transform-origin: 6px 4px;
}

.guide-cursor-hand {
	transform: translate(-14px, -3px);
	transform-origin: 14px 3px;
}

.guide-cursor.is-pressing .guide-cursor-hand {
	transform: translate(-14px, -1px) scale(0.84) rotate(-5deg);
}

.guide-cursor.is-pressing .guide-cursor-arrow {
	transform: translate(-6px, -2px) scale(0.84);
}

.guide-cursor-trail {
	width: 7px;
	height: 7px;
	margin-left: -3.5px;
	margin-top: -3.5px;
	background: var(--color-brand);
	filter: blur(1px);
	z-index: 10001;
}

.guide-ripple-anchor {
	z-index: 10001;
}

.guide-ripple-wave {
	position: absolute;
	left: 0;
	top: 0;
	width: 60px;
	height: 60px;
	margin-left: -30px;
	margin-top: -30px;
	border-radius: 9999px;
	border: 2.5px solid var(--color-brand);
	background: color-mix(in srgb, var(--color-brand) 22%, transparent);
	pointer-events: none;
	animation: guide-wave-expand 0.72s cubic-bezier(0.16, 1, 0.3, 1) forwards;
}

.guide-ripple-wave-secondary {
	border-width: 1.5px;
	background: transparent;
	animation-delay: 0.13s;
	animation-duration: 0.82s;
	opacity: 0;
}

@keyframes guide-wave-expand {
	0% {
		transform: scale(0.12);
		opacity: 0.95;
	}
	65% {
		opacity: 0.45;
	}
	100% {
		transform: scale(1.18);
		opacity: 0;
	}
}

.guide-fade-enter-active,
.guide-fade-leave-active {
	transition: opacity 0.18s ease;
}

.guide-fade-enter-from,
.guide-fade-leave-to {
	opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
	.guide-cutout-rect,
	.guide-spotlight-ring,
	.guide-callout-card,
	.guide-cursor-svg,
	.guide-ripple-wave {
		transition: none;
		animation: none;
	}
}
</style>
