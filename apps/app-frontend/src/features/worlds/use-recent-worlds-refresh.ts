import { useQueryClient } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, onScopeDispose, toValue } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'

import { worldKeys } from './queries'

const REFRESH_DEBOUNCE_MS = 500

export function useRecentWorldsRefresh(enabled: MaybeRefOrGetter<boolean>) {
	const queryClient = useQueryClient()
	let refreshTimer: ReturnType<typeof setTimeout> | undefined
	let refreshRequested = false
	let refreshing = false
	let disposed = false

	const schedule = () => {
		if (disposed || !toValue(enabled)) return
		refreshRequested = true
		if (typeof document !== 'undefined' && document.hidden) return
		if (refreshing) return
		clearTimeout(refreshTimer)
		refreshTimer = setTimeout(() => {
			refreshTimer = undefined
			void refresh()
		}, REFRESH_DEBOUNCE_MS)
	}

	const onVisibilityChange = () => {
		if (!document.hidden && refreshRequested) {
			schedule()
		}
	}

	if (typeof document !== 'undefined') {
		document.addEventListener('visibilitychange', onVisibilityChange)
	}

	const refresh = async () => {
		refreshRequested = false
		refreshing = true
		try {
			await queryClient.invalidateQueries(
				{ queryKey: worldKeys.recent() },
				{ cancelRefetch: false },
			)
		} finally {
			refreshing = false
			if (refreshRequested) schedule()
		}
	}

	useAppEvent('process', schedule)
	useAppEvent('instance', (event) => {
		if (event.event !== 'screenshots_updated' && event.event !== 'synced') schedule()
	})

	onScopeDispose(() => {
		disposed = true
		clearTimeout(refreshTimer)
		if (typeof document !== 'undefined') {
			document.removeEventListener('visibilitychange', onVisibilityChange)
		}
	})
}
