import { getVersion } from '@tauri-apps/api/app'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { type } from '@tauri-apps/plugin-os'

import { isDev } from '@/helpers/utils.js'

export async function initializeStartupWindow(nativeDecorations: boolean) {
	const osType = type()
	const window = getCurrentWindow()
	const [maximized, fullscreen, dev, version] = await Promise.all([
		window.isMaximized(),
		window.isFullscreen(),
		isDev(),
		getVersion(),
	])
	if (osType !== 'macos') await window.setDecorations(nativeDecorations)
	return { maximized, fullscreen, dev, version, osType }
}
