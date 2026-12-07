import { computed, ref } from 'vue'

import {
	getGuideById,
	GUIDE_DEFINITIONS,
	type GuideActionId,
	type GuideDefinition,
	type GuideId,
	type GuideModalId,
	type GuideStep,
} from './guide-definitions'

const COMPLETED_STORAGE_KEY = 'noctrinth.guides.completed.v1'
const FIRST_LAUNCH_SEEN_KEY = 'noctrinth.guides.first-launch-seen.v1'

type GuideActionHandlerMap = Partial<Record<GuideActionId, () => void | Promise<void>>>

function loadCompletedGuides(): GuideId[] {
	try {
		const raw = window.localStorage.getItem(COMPLETED_STORAGE_KEY)
		if (!raw) return []
		const parsed = JSON.parse(raw)
		if (!Array.isArray(parsed)) return []
		const validIds = new Set<string>(GUIDE_DEFINITIONS.map((g) => g.id))
		return parsed.filter((id): id is GuideId => typeof id === 'string' && validIds.has(id))
	} catch {
		return []
	}
}

function saveCompletedGuides(ids: GuideId[]) {
	try {
		window.localStorage.setItem(COMPLETED_STORAGE_KEY, JSON.stringify(ids))
	} catch {
		// Ignore storage quota or private mode errors.
	}
}

function hasSeenFirstLaunchGuide(): boolean {
	try {
		return window.localStorage.getItem(FIRST_LAUNCH_SEEN_KEY) === '1'
	} catch {
		return false
	}
}

function markFirstLaunchGuideSeen() {
	try {
		window.localStorage.setItem(FIRST_LAUNCH_SEEN_KEY, '1')
	} catch {
		// Ignore storage quota or private mode errors.
	}
}

const hubOpen = ref(false)
const activeGuideId = ref<GuideId | null>(null)
const currentStepIndex = ref(0)
const completedGuideIds = ref<GuideId[]>(loadCompletedGuides())
const openedModalByGuide = ref<GuideModalId | null>(null)
const actionHandlers: GuideActionHandlerMap = {}

export function useInteractiveGuide() {
	const activeGuide = computed<GuideDefinition | null>(() =>
		activeGuideId.value ? (getGuideById(activeGuideId.value) ?? null) : null,
	)

	const activeStep = computed<GuideStep | null>(() => {
		const guide = activeGuide.value
		if (!guide) return null
		return guide.steps[currentStepIndex.value] ?? null
	})

	const totalSteps = computed(() => activeGuide.value?.steps.length ?? 0)
	const isFirstStep = computed(() => currentStepIndex.value <= 0)
	const isLastStep = computed(
		() => totalSteps.value > 0 && currentStepIndex.value >= totalSteps.value - 1,
	)

	function isCompleted(id: GuideId): boolean {
		return completedGuideIds.value.includes(id)
	}

	function markCompleted(id: GuideId) {
		if (!completedGuideIds.value.includes(id)) {
			completedGuideIds.value = [...completedGuideIds.value, id]
			saveCompletedGuides(completedGuideIds.value)
		}
	}

	async function syncGuideModal(targetModal: GuideModalId | null) {
		if (openedModalByGuide.value === targetModal) return

		if (openedModalByGuide.value === 'account-provider') {
			await actionHandlers['close-account-modal']?.()
		} else if (openedModalByGuide.value === 'create-custom') {
			await actionHandlers['close-create-modal']?.()
		} else if (openedModalByGuide.value === 'settings-memory') {
			await actionHandlers['close-settings']?.()
		}

		openedModalByGuide.value = targetModal

		if (targetModal === 'account-provider') {
			await actionHandlers['open-account-modal']?.()
		} else if (targetModal === 'create-custom') {
			await actionHandlers['open-create-custom']?.()
		} else if (targetModal === 'settings-memory') {
			await actionHandlers['open-settings-memory']?.()
		}
	}

	function closeOpenedGuideModal() {
		void syncGuideModal(null)
	}

	function openHub() {
		closeOpenedGuideModal()
		activeGuideId.value = null
		hubOpen.value = true
	}

	function closeHub() {
		hubOpen.value = false
	}

	function startGuide(id: GuideId) {
		if (!getGuideById(id)) return
		hubOpen.value = false
		activeGuideId.value = id
		currentStepIndex.value = 0
	}

	function closeGuide() {
		closeOpenedGuideModal()
		activeGuideId.value = null
		currentStepIndex.value = 0
	}

	function nextStep() {
		const guide = activeGuide.value
		if (!guide) return
		if (currentStepIndex.value < guide.steps.length - 1) {
			currentStepIndex.value += 1
		} else {
			markCompleted(guide.id)
			closeGuide()
		}
	}

	function prevStep() {
		if (currentStepIndex.value > 0) {
			currentStepIndex.value -= 1
		}
	}

	function registerGuideActions(handlers: GuideActionHandlerMap) {
		Object.assign(actionHandlers, handlers)
	}

	function runGuideAction(actionId: GuideActionId) {
		const handler = actionHandlers[actionId]
		if (!handler) return
		closeGuide()
		void handler()
	}

	return {
		hubOpen,
		activeGuideId,
		activeGuide,
		activeStep,
		currentStepIndex,
		totalSteps,
		isFirstStep,
		isLastStep,
		openedModalByGuide,
		isCompleted,
		openHub,
		closeHub,
		startGuide,
		closeGuide,
		nextStep,
		prevStep,
		syncGuideModal,
		registerGuideActions,
		runGuideAction,
		hasSeenFirstLaunchGuide,
		markFirstLaunchGuideSeen,
	}
}
