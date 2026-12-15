import { injectModrinthClient } from '@modrinth/ui'

/**
 * Copies text to the clipboard with a `document.execCommand('copy')` fallback
 * for Linux WebKitGTK, where `navigator.clipboard.writeText` rejects after an
 * async `await` once the original user gesture expires.
 */
export async function writeTextToClipboard(text: string): Promise<boolean> {
	try {
		await navigator.clipboard.writeText(text)
		return true
	} catch {
		try {
			const el = document.createElement('textarea')
			el.value = text
			el.setAttribute('readonly', '')
			el.style.position = 'fixed'
			el.style.opacity = '0'
			el.style.pointerEvents = 'none'
			document.body.appendChild(el)
			el.select()
			const ok = document.execCommand('copy')
			document.body.removeChild(el)
			return ok
		} catch {
			return false
		}
	}
}

export function useCopyAsPaste() {
	const client = injectModrinthClient()

	return async function copyAsPaste(content: string): Promise<string | null> {
		let url: string | null = null
		try {
			const { key } = await client.paste.pastes_v0.create(content, 'log')
			url = client.paste.pastes_v0.getUrl(key)
		} catch (error) {
			console.error('Failed to upload to paste.modrinth.com, copying raw text instead', error)
		}
		await writeTextToClipboard(url ?? content)
		return url
	}
}
