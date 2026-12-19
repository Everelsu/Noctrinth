import { useDebugLogger } from '@modrinth/ui'

export function setupScrollDiagnostics() {
	const debug = useDebugLogger('ScrollFrames')
	let frame = 0
	let lastInteraction = 0
	let interaction: 'scroll' | 'card-hover' = 'scroll'
	let previousFrame = 0
	let samples = 0
	let slowFrames = 0
	let longestFrame = 0

	const measure = (now: number) => {
		if (previousFrame) {
			const duration = now - previousFrame
			longestFrame = Math.max(longestFrame, duration)
			samples++
			if (duration >= 25) slowFrames++
		}
		previousFrame = now
		if (now - lastInteraction < 150 && samples < 120) {
			frame = requestAnimationFrame(measure)
			return
		}

		if (slowFrames) {
			debug({
				interaction,
				samples,
				slowFrames,
				longestFrameMs: Math.round(longestFrame),
				withBackdrop: document.documentElement.classList.contains('noctrinth-backdrop-active'),
				rows: document.querySelectorAll('[data-content-card-item], [data-library-instance-card]')
					.length,
			})
		}
		frame = previousFrame = samples = slowFrames = longestFrame = 0
	}

	function recordInteraction(kind: typeof interaction) {
		interaction = kind
		lastInteraction = performance.now()
		if (!frame) frame = requestAnimationFrame(measure)
	}

	document.addEventListener(
		'scroll',
		(event) => {
			if (!(event.target instanceof Element) || !event.target.closest('.app-viewport')) return
			recordInteraction('scroll')
		},
		{ capture: true, passive: true },
	)

	document.addEventListener(
		'pointerover',
		(event) => {
			const card = (event.target as Element | null)?.closest?.('.smart-clickable')
			const previous = (event.relatedTarget as Element | null)?.closest?.('.smart-clickable')
			if (card === previous) return
			if (card?.closest('[data-browse-results]') || previous?.closest('[data-browse-results]')) {
				recordInteraction('card-hover')
			}
		},
		{ passive: true },
	)
}
