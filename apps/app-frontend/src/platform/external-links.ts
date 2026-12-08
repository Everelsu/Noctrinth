import { openUrl } from '@tauri-apps/plugin-opener'

export const NOCTRINTH_DISCORD_URL = 'https://discord.gg/jfsRQ2Qu9G'

export function openExternalUrl(url: string): Promise<void> {
	return openUrl(url)
}
