<script setup lang="ts">
import { CheckIcon, ChevronLeftIcon, ChevronRightIcon, XIcon } from '@modrinth/assets'
import { Button, IconButton, useVIntl } from '@modrinth/ui'
import { computed, nextTick, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { list as listInstances } from '@/helpers/instance'

import type { GuideModalId } from './guide-definitions'
import { guideMessages } from './guide-messages'
import { useInteractiveGuide } from './use-interactive-guide'

interface SpotlightRect {
	x: number
	y: number
	width: number
	height: number
}

const SPOTLIGHT_PADDING = 6
const DOCK_CARD_WIDTH = 380
const DOCK_MARGIN = 24
const SPOTLIGHT_TRAVEL_MS = 360
const modalTriggers: Record<GuideModalId, readonly string[]> = {
	'account-provider': [
		'[data-guide="onboarding-login-minecraft"]',
		'[data-guide="minecraft-account"]',
	],
	'create-custom': ['[data-guide="welcome-create-instance"]', '[data-guide="nav-create"]'],
	'settings-memory': ['[data-guide="nav-settings"]'],
}

const { formatMessage } = useVIntl()
const router = useRouter()
const route = useRoute()
const {
	activeGuide,
	hubOpen,
	activeStep,
	currentStepIndex,
	isFirstStep,
	isLastStep,
	nextStep,
	prevStep,
	closeGuide,
	openHub,
	openedModalByGuide,
	syncGuideModal,
} = useInteractiveGuide()

const dialogRef = ref<HTMLDialogElement | null>(null)
const cardRef = ref<HTMLElement | null>(null)
const titleRef = ref<HTMLElement | null>(null)
const spotlightRect = ref<SpotlightRect | null>(null)
const spotlightStyle = computed(() => {
	const rect = spotlightRect.value
	if (!rect) return
	return {
		x: `${rect.x}px`,
		y: `${rect.y}px`,
		width: `${rect.width}px`,
		height: `${rect.height}px`,
	}
})
const viewport = ref({ width: window.innerWidth, height: window.innerHeight })
const cardHeight = ref(0)
const stepReady = ref(false)
const skippedSteps = ref(new Set<number>())
const displayedStep = computed(
	() =>
		currentStepIndex.value +
		1 -
		[...skippedSteps.value].filter((index) => index < currentStepIndex.value).length,
)
const displayedTotal = computed(
	() => (activeGuide.value?.steps.length ?? 0) - skippedSteps.value.size,
)
const isDemo = computed(() => route.name === 'GuideDemoInstance')
const stepBody = computed(() => {
	const step = activeStep.value
	return isDemo.value ? (step?.demoBody ?? step?.body) : step?.body
})

let origin: string | null = null
let previousFocus: HTMLElement | null = null
let frame: number | null = null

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

function findStepTarget() {
	const step = activeStep.value
	return findVisibleElement(step?.targetSelector) ?? findVisibleElement(step?.fallbackSelector)
}

function measureSpotlight(target: HTMLElement | null) {
	viewport.value = { width: window.innerWidth, height: window.innerHeight }
	if (!target) {
		spotlightRect.value = null
		return
	}

	const rect = target.getBoundingClientRect()
	let clipLeft = 4
	let clipTop = 4
	let clipRight = window.innerWidth - 4
	let clipBottom = window.innerHeight - 4
	for (let parent = target.parentElement; parent; parent = parent.parentElement) {
		const { overflowX, overflowY } = window.getComputedStyle(parent)
		if (overflowX === 'visible' && overflowY === 'visible') continue
		const bounds = parent.getBoundingClientRect()
		if (overflowX !== 'visible') {
			clipLeft = Math.max(clipLeft, bounds.left + parent.clientLeft)
			clipRight = Math.min(clipRight, bounds.left + parent.clientLeft + parent.clientWidth)
		}
		if (overflowY !== 'visible') {
			clipTop = Math.max(clipTop, bounds.top + parent.clientTop)
			clipBottom = Math.min(clipBottom, bounds.top + parent.clientTop + parent.clientHeight)
		}
	}
	if (
		rect.right <= clipLeft ||
		rect.left >= clipRight ||
		rect.bottom <= clipTop ||
		rect.top >= clipBottom
	) {
		spotlightRect.value = null
		return
	}
	const x = Math.max(clipLeft, rect.left - SPOTLIGHT_PADDING)
	const y = Math.max(clipTop, rect.top - SPOTLIGHT_PADDING)
	const right = Math.min(clipRight, rect.right + SPOTLIGHT_PADDING)
	const bottom = Math.min(clipBottom, rect.bottom + SPOTLIGHT_PADDING)
	spotlightRect.value =
		right > x && bottom > y ? { x, y, width: right - x, height: bottom - y } : null
}

function scheduleMeasure() {
	if (frame !== null || !stepReady.value) return
	frame = window.requestAnimationFrame(() => {
		frame = null
		if (stepReady.value) measureSpotlight(findStepTarget())
	})
}

const cardStyle = computed(() => {
	const { width: vw, height: vh } = viewport.value
	const width = Math.min(DOCK_CARD_WIDTH, vw - DOCK_MARGIN * 2)
	const right = vw - width - DOCK_MARGIN
	const bottom = vh - cardHeight.value - DOCK_MARGIN
	const rect = spotlightRect.value
	const intersects = (x: number, y: number) =>
		rect &&
		x < rect.x + rect.width &&
		x + width > rect.x &&
		y < rect.y + rect.height &&
		y + cardHeight.value > rect.y
	const positions = [
		[right, bottom],
		[DOCK_MARGIN, bottom],
		[right, DOCK_MARGIN],
		[DOCK_MARGIN, DOCK_MARGIN],
	]
	const [left, top] = positions.find(([x, y]) => !intersects(x, y)) ?? positions[0]
	return { width: `${width}px`, left: `${left}px`, top: `${Math.max(DOCK_MARGIN, top)}px` }
})

watch(
	dialogRef,
	(dialog, _, onCleanup) => {
		if (!dialog) return
		const card = cardRef.value
		const resizeObserver = new ResizeObserver(() => {
			cardHeight.value = card?.offsetHeight ?? 0
			scheduleMeasure()
		})
		if (card) resizeObserver.observe(card)
		const observer = new MutationObserver((records) => {
			if (records.some(({ target }) => !dialog.contains(target))) scheduleMeasure()
		})
		observer.observe(document.body, { childList: true, subtree: true, attributes: true })
		const onModalTransition = (event: TransitionEvent) => {
			if (event.target instanceof Element && event.target.closest('[data-modal-root]')) {
				scheduleMeasure()
			}
		}
		window.addEventListener('transitionend', onModalTransition)
		window.addEventListener('resize', scheduleMeasure)
		window.addEventListener('scroll', scheduleMeasure, true)
		onCleanup(() => {
			dialog.close()
			observer.disconnect()
			resizeObserver.disconnect()
			window.removeEventListener('transitionend', onModalTransition)
			window.removeEventListener('resize', scheduleMeasure)
			window.removeEventListener('scroll', scheduleMeasure, true)
			if (frame !== null) window.cancelAnimationFrame(frame)
			frame = null
		})
	},
	{ flush: 'post' },
)

watch(
	activeStep,
	async (step, previousStep, onCleanup) => {
		let cancelled = false
		onCleanup(() => {
			cancelled = true
		})
		stepReady.value = false
		if (!step) {
			spotlightRect.value = null
			const returnTo = origin
			const focus = previousFocus
			origin = null
			previousFocus = null
			skippedSteps.value = new Set()
			if (returnTo) await router.replace(returnTo).catch(() => undefined)
			await nextTick()
			if (!cancelled && !hubOpen.value) {
				const fallback = document.querySelector<HTMLElement>('[data-guide="nav-settings"]')
				const returnFocus = focus?.isConnected && focus !== document.body ? focus : fallback
				returnFocus?.focus({ preventScroll: true })
			}
			return
		}

		if (origin === null) {
			origin = route.fullPath
			previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
		}
		const dialog = dialogRef.value
		if (dialog && !dialog.open) dialog.showModal()

		let destination = step.route
		if (step.instanceRoute !== undefined) {
			const instances = await listInstances().catch(() => [])
			if (cancelled) return
			const instance = instances.find((item) => route.params.id === item.id) ?? instances[0]
			const base = instance ? `/instance/${encodeURIComponent(instance.id)}` : '/guide-demo'
			destination = step.instanceRoute ? `${base}/${step.instanceRoute}` : base
		}
		try {
			if (destination && route.path !== destination) await router.replace(destination)
			if (cancelled) return
			if (
				step.modal &&
				step.modal !== openedModalByGuide.value &&
				!window.matchMedia('(prefers-reduced-motion: reduce)').matches
			) {
				await syncGuideModal(null)
				await nextTick()
				if (cancelled) return
				for (const selector of modalTriggers[step.modal]) {
					const trigger = findVisibleElement(selector)
					if (!trigger) continue
					measureSpotlight(trigger)
					if (spotlightRect.value) {
						await new Promise((resolve) => setTimeout(resolve, SPOTLIGHT_TRAVEL_MS))
						break
					}
				}
				if (cancelled) return
			}
			await syncGuideModal(step.modal ?? null)
		} catch {
			if (!cancelled) closeGuide()
			return
		}
		await nextTick()
		if (cancelled) return

		let target = findStepTarget()
		if (!target) {
			await new Promise((resolve) => setTimeout(resolve, 400))
			if (cancelled) return
			target = findStepTarget()
		}
		if (!target && step.skipIfMissing) {
			skippedSteps.value.add(currentStepIndex.value)
			if (
				previousStep &&
				activeGuide.value?.steps.indexOf(previousStep) === currentStepIndex.value + 1
			)
				prevStep()
			else nextStep()
			return
		}
		skippedSteps.value.delete(currentStepIndex.value)
		target?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
		measureSpotlight(target)
		stepReady.value = true
		await nextTick()
		if (!cancelled) titleRef.value?.focus({ preventScroll: true })
	},
	{ flush: 'post' },
)
</script>

<template>
	<Teleport to="body">
		<dialog
			v-if="activeGuide && activeStep && stepBody"
			ref="dialogRef"
			class="fixed inset-0 m-0 h-full max-h-none w-full max-w-none overflow-hidden border-0 bg-transparent p-0 backdrop:bg-transparent"
			:style="{ '--spotlight-travel': `${SPOTLIGHT_TRAVEL_MS}ms` }"
			aria-labelledby="guide-step-title"
			aria-describedby="guide-step-body"
			@cancel.prevent="closeGuide"
			@keydown.stop
			@keydown.left.prevent="stepReady && prevStep()"
			@keydown.right.prevent="stepReady && !isLastStep && nextStep()"
		>
			<svg
				class="pointer-events-none fixed inset-0 h-full w-full"
				aria-hidden="true"
				:viewBox="`0 0 ${viewport.width} ${viewport.height}`"
				preserveAspectRatio="none"
			>
				<defs>
					<mask id="noctrinth-guide-spotlight-mask">
						<rect x="0" y="0" width="100%" height="100%" fill="white" />
						<rect
							v-if="spotlightRect"
							class="spotlight-shape"
							:style="spotlightStyle"
							rx="12"
							ry="12"
							fill="black"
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
				<rect
					v-if="spotlightRect"
					class="spotlight-shape"
					:style="spotlightStyle"
					rx="12"
					ry="12"
					fill="none"
					stroke="var(--color-brand)"
					stroke-width="2"
				/>
			</svg>

			<div
				ref="cardRef"
				class="guide-card fixed box-border flex max-h-[calc(100dvh_-_48px)] flex-col gap-3 overflow-y-auto rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-primary shadow-xl"
				:style="cardStyle"
			>
				<div class="flex items-center justify-between gap-2">
					<span class="min-w-0 break-words text-xs font-medium text-secondary">
						{{
							formatMessage(guideMessages.overlayStepCounter, {
								current: displayedStep,
								total: displayedTotal,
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
					<h3
						id="guide-step-title"
						ref="titleRef"
						tabindex="-1"
						class="m-0 break-words text-base font-semibold leading-snug text-contrast focus:outline-none"
					>
						{{ formatMessage(activeStep.title) }}
					</h3>
					<p id="guide-step-body" class="m-0 break-words text-sm leading-6 text-primary">
						{{ formatMessage(stepBody) }}
					</p>
				</div>

				<div
					class="flex flex-wrap items-center justify-between gap-2 pt-2 border-0 border-t border-solid border-surface-5"
				>
					<Button type="quiet" size="sm" @click="openHub">
						{{ formatMessage(guideMessages.overlayAllGuides) }}
					</Button>
					<div class="ml-auto flex flex-wrap items-center justify-end gap-1.5">
						<Button v-if="!isFirstStep" size="sm" :disabled="!stepReady" @click="prevStep">
							<ChevronLeftIcon />
							{{ formatMessage(guideMessages.overlayBack) }}
						</Button>
						<Button size="sm" type="colored" color="brand" :disabled="!stepReady" @click="nextStep">
							<CheckIcon v-if="isLastStep" />
							{{
								formatMessage(isLastStep ? guideMessages.overlayFinish : guideMessages.overlayNext)
							}}
							<ChevronRightIcon v-if="!isLastStep" />
						</Button>
					</div>
				</div>
			</div>
		</dialog>
	</Teleport>
</template>

<style scoped>
@media (prefers-reduced-motion: no-preference) {
	.spotlight-shape,
	.guide-card {
		transition-duration: var(--spotlight-travel);
		transition-timing-function: cubic-bezier(0.22, 0.72, 0.28, 1);
	}

	.spotlight-shape {
		transition-property: x, y, width, height;
	}

	.guide-card {
		transition-property: left, top;
	}
}
</style>
