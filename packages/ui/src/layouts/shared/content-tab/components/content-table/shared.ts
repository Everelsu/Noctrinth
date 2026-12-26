import { PointerActivationConstraints } from '@dnd-kit/dom'
import { KeyboardSensor, PointerSensor } from '@dnd-kit/vue'
import { onScopeDispose, ref } from 'vue'

export const DRAG_ROW_SENSORS = [
	PointerSensor.configure({
		activationConstraints: [new PointerActivationConstraints.Distance({ value: 5 })],
	}),
	KeyboardSensor,
]

const sharedShiftHeld = ref(false)
let shiftListenerCount = 0

function onShiftKeyDown(event: KeyboardEvent) {
	if (event.key === 'Shift') sharedShiftHeld.value = true
}

function onShiftKeyUp(event: KeyboardEvent) {
	if (event.key === 'Shift') sharedShiftHeld.value = false
}

function onShiftBlur() {
	sharedShiftHeld.value = false
}

export function useSharedShiftHeld() {
	if (typeof window !== 'undefined') {
		if (shiftListenerCount === 0) {
			window.addEventListener('keydown', onShiftKeyDown, { passive: true })
			window.addEventListener('keyup', onShiftKeyUp, { passive: true })
			window.addEventListener('blur', onShiftBlur)
		}
		shiftListenerCount++
		onScopeDispose(() => {
			shiftListenerCount = Math.max(0, shiftListenerCount - 1)
			if (shiftListenerCount === 0) {
				window.removeEventListener('keydown', onShiftKeyDown)
				window.removeEventListener('keyup', onShiftKeyUp)
				window.removeEventListener('blur', onShiftBlur)
				sharedShiftHeld.value = false
			}
		})
	}
	return sharedShiftHeld
}
