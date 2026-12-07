import { injectNotificationManager, injectPopupNotificationManager } from '@modrinth/ui'
import { openUrl } from '@tauri-apps/plugin-opener'
import { markRaw, onMounted, onUnmounted } from 'vue'

import DiscordInviteToast from './DiscordInviteToast.vue'

const DISCORD_INVITE_URL = 'https://discord.gg/jfsRQ2Qu9G'
const STORAGE_KEY = 'noctrinth.discord-invite.v1'
const MAX_SHOWS = 2
const SECOND_SHOW_MIN_LAUNCHES = 5
const SECOND_SHOW_COOLDOWN_MS = 7 * 24 * 60 * 60 * 1000

interface DiscordInviteState {
	launches: number
	shownCount: number
	lastShownAt: number | null
	dismissed: boolean
}

function readState(): DiscordInviteState {
	try {
		const raw = window.localStorage.getItem(STORAGE_KEY)
		if (!raw) return { launches: 0, shownCount: 0, lastShownAt: null, dismissed: false }
		const parsed = JSON.parse(raw)
		return {
			launches: typeof parsed.launches === 'number' ? parsed.launches : 0,
			shownCount: typeof parsed.shownCount === 'number' ? parsed.shownCount : 0,
			lastShownAt: typeof parsed.lastShownAt === 'number' ? parsed.lastShownAt : null,
			dismissed: Boolean(parsed.dismissed),
		}
	} catch {
		return { launches: 0, shownCount: 0, lastShownAt: null, dismissed: false }
	}
}

function writeState(state: DiscordInviteState) {
	try {
		window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
	} catch {
		// Ignore storage quota or private mode errors.
	}
}

function shouldShowNow(state: DiscordInviteState): boolean {
	if (state.dismissed || state.shownCount >= MAX_SHOWS) return false
	if (state.shownCount === 0) {
		return state.launches >= 2
	}
	if (state.shownCount === 1) {
		const elapsed = state.lastShownAt ? Date.now() - state.lastShownAt : SECOND_SHOW_COOLDOWN_MS
		return state.launches >= SECOND_SHOW_MIN_LAUNCHES && elapsed >= SECOND_SHOW_COOLDOWN_MS
	}
	return false
}

export function useDiscordInviteToast() {
	const popupNotifications = injectPopupNotificationManager()
	const { handleError } = injectNotificationManager()

	let timer: ReturnType<typeof setTimeout> | null = null
	let activeId: number | null = null

	onMounted(() => {
		const state = readState()
		state.launches += 1
		writeState(state)

		if (!shouldShowNow(state)) return

		timer = setTimeout(() => {
			timer = null
			const latest = readState()
			if (!shouldShowNow(latest)) return

			latest.shownCount += 1
			latest.lastShownAt = Date.now()
			writeState(latest)

			const closeToast = (permanently: boolean) => {
				if (permanently) {
					const current = readState()
					current.dismissed = true
					writeState(current)
				}
				if (activeId !== null) {
					popupNotifications.removeNotification(activeId)
					activeId = null
				}
			}

			const notification = popupNotifications.addPopupNotification({
				contentType: 'custom',
				component: markRaw(DiscordInviteToast),
				componentProps: {
					onJoin: () => {
						closeToast(true)
						openUrl(DISCORD_INVITE_URL).catch(handleError)
					},
					onDecline: () => {
						closeToast(true)
					},
					onDismiss: () => {
						closeToast(false)
					},
				},
				autoCloseMs: null,
			})
			activeId = notification.id
		}, 2400)
	})

	onUnmounted(() => {
		if (timer) {
			clearTimeout(timer)
			timer = null
		}
	})
}
