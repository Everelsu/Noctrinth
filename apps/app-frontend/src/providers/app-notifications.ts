import {
	AbstractWebNotificationManager,
	type NotificationPanelLocation,
	type WebNotification,
} from '@modrinth/ui'
import { isCancelledError } from '@tanstack/vue-query'
import { type Ref, ref } from 'vue'

import i18n from '@/i18n.config'

export class AppNotificationManager extends AbstractWebNotificationManager {
	private readonly state: Ref<WebNotification[]>
	private readonly locationState: Ref<NotificationPanelLocation>

	public constructor() {
		super()
		this.state = ref<WebNotification[]>([])
		this.locationState = ref<NotificationPanelLocation>('right')
	}

	public override handleError = (error: unknown): void => {
		if (isCancelledError(error)) return

		console.error(error)
		const translated = i18n.global.t('app.error.generic-title')
		const message =
			error instanceof Error
				? error.message
				: typeof error === 'object' &&
					  error !== null &&
					  'message' in error &&
					  typeof (error as { message?: unknown }).message === 'string'
					? (error as { message: string }).message
					: String(error)
		this.addNotification({
			title:
				typeof translated === 'string' && translated !== 'app.error.generic-title'
					? translated
					: 'An error occurred',
			text: message,
			type: 'error',
		})
	}

	public getNotificationLocation(): NotificationPanelLocation {
		return this.locationState.value
	}

	public setNotificationLocation(location: NotificationPanelLocation): void {
		this.locationState.value = location
	}

	public getNotifications(): WebNotification[] {
		return this.state.value
	}

	protected addNotificationToStorage(notification: WebNotification): void {
		this.state.value.push(notification)
	}

	protected removeNotificationFromStorage(id: string | number): void {
		const index = this.state.value.findIndex((n) => n.id === id)
		if (index > -1) {
			this.state.value.splice(index, 1)
		}
	}

	protected removeNotificationFromStorageByIndex(index: number): void {
		this.state.value.splice(index, 1)
	}

	protected clearAllNotificationsFromStorage(): void {
		this.state.value.splice(0)
	}
}
