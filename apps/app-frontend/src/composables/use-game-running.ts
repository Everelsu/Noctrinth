/**
 * Reactive flag indicating whether at least one Minecraft process is running.
 *
 * Used by background visual effects (video backdrop, snowfall) to pause CPU/GPU
 * work automatically while the user is in-game without polling.
 */
import { type Ref, ref, watch } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'
import { get_all as getRunningProcesses } from '@/helpers/process'

const running = ref(false)
let initialized = false
let refreshing = false
let refreshQueued = false

async function syncRunningState(): Promise<void> {
	if (refreshing) {
		refreshQueued = true
		return
	}
	refreshing = true
	try {
		const processes = await getRunningProcesses()
		running.value = Array.isArray(processes) && processes.length > 0
	} catch {
		running.value = false
	} finally {
		refreshing = false
		if (refreshQueued) {
			refreshQueued = false
			void syncRunningState()
		}
	}
}

watch(
	running,
	(isRunning) => {
		if (typeof document !== 'undefined') {
			document.documentElement.classList.toggle('noctrinth-game-running', isRunning)
		}
	},
	{ immediate: true },
)

export function useGameRunning(): Ref<boolean> {
	if (!initialized) {
		initialized = true
		void syncRunningState()
	}

	useAppEvent('process', () => {
		void syncRunningState()
	})

	return running
}
