import type {
	NoctrinthPluginHookHandler,
	NoctrinthPluginHookName,
	NoctrinthPluginHookResult,
} from './types'

interface HookEntry {
	pluginId: string
	handler: NoctrinthPluginHookHandler<Record<string, unknown>>
}

const hooksByName = new Map<NoctrinthPluginHookName, HookEntry[]>()

export function registerPluginHook<T = Record<string, unknown>>(
	pluginId: string,
	name: NoctrinthPluginHookName,
	handler: NoctrinthPluginHookHandler<T>,
): () => void {
	const list = hooksByName.get(name) ?? []
	const entry: HookEntry = {
		pluginId,
		handler: handler as NoctrinthPluginHookHandler<Record<string, unknown>>,
	}
	list.push(entry)
	hooksByName.set(name, list)

	return () => {
		const current = hooksByName.get(name)
		if (!current) return
		const idx = current.indexOf(entry)
		if (idx !== -1) current.splice(idx, 1)
	}
}

export function unregisterPluginHooks(pluginId: string): void {
	for (const [name, list] of hooksByName.entries()) {
		const filtered = list.filter((entry) => entry.pluginId !== pluginId)
		if (filtered.length === 0) hooksByName.delete(name)
		else hooksByName.set(name, filtered)
	}
}

export function hasPluginHooks(name: NoctrinthPluginHookName): boolean {
	return (hooksByName.get(name)?.length ?? 0) > 0
}

export interface RunPluginHooksOutcome<T> {
	cancelled: boolean
	reason?: string
	payload: T
}

export async function runPluginHooks<T extends Record<string, unknown>>(
	name: NoctrinthPluginHookName,
	initialPayload: T,
	onError?: (pluginId: string, error: unknown) => void,
): Promise<RunPluginHooksOutcome<T>> {
	const list = hooksByName.get(name)
	if (!list || list.length === 0) {
		return { cancelled: false, payload: initialPayload }
	}

	let current: T = { ...initialPayload }
	for (const entry of [...list]) {
		try {
			const res = (await entry.handler(current)) as NoctrinthPluginHookResult<T> | void
			if (!res || res.action === 'continue') continue
			if (res.action === 'cancel') {
				return {
					cancelled: true,
					reason: res.reason,
					payload: current,
				}
			}
			if (res.action === 'modify' && res.payload && typeof res.payload === 'object') {
				current = { ...current, ...res.payload }
			}
		} catch (error) {
			onError?.(entry.pluginId, error)
		}
	}

	return { cancelled: false, payload: current }
}
