import { type Ref, ref, watch } from 'vue'

const observers = new WeakMap<
	Document,
	{ observer: IntersectionObserver; callbacks: Map<Element, () => void> }
>()

export function useVisibleOnce(target: Readonly<Ref<Element | null>>) {
	const visible = ref(false)

	watch(
		target,
		(element, _, onCleanup) => {
			if (!element || visible.value) return
			const document = element.ownerDocument
			const Observer = document.defaultView?.IntersectionObserver
			if (!Observer) {
				visible.value = true
				return
			}

			let pool = observers.get(document)
			if (!pool) {
				const callbacks = new Map<Element, () => void>()
				const observer = new Observer((entries) => {
					for (const entry of entries) {
						if (entry.isIntersecting) callbacks.get(entry.target)?.()
					}
				})
				pool = { observer, callbacks }
				observers.set(document, pool)
			}

			const { observer, callbacks } = pool
			const unobserve = () => {
				callbacks.delete(element)
				observer.unobserve(element)
			}
			callbacks.set(element, () => {
				unobserve()
				visible.value = true
			})
			observer.observe(element)
			onCleanup(unobserve)
		},
		{ flush: 'post', immediate: true },
	)

	return visible
}
