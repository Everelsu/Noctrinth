import type { QueryClient } from '@tanstack/vue-query'
import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'
import type { Router } from 'vue-router'

import {
	get as getInstance,
	get_content_items,
	list as listInstances,
	remove_project,
	run as runInstance,
	toggle_disable_project,
} from '@/helpers/instance'
import { get_logs } from '@/helpers/logs.js'

import { registerPluginHook, unregisterPluginHooks } from './hooks'
import type {
	InstalledPlugin,
	NoctrinthActionSlot,
	NoctrinthContentSourceSearchResult,
	NoctrinthPluginEvent,
	NoctrinthPluginFsTarget,
	NoctrinthPluginModalRequest,
	NoctrinthPluginPageDeclaration,
	NoctrinthPluginPanelRequest,
	NoctrinthPluginSettingField,
	NoctrinthWebviewPluginContext,
	NoctrinthWebviewPluginModule,
} from './types'

export interface WebviewLoaderHostDeps {
	getInstalledPlugins: () => InstalledPlugin[]
	getPluginSettings: (plugin: InstalledPlugin) => Record<string, unknown>
	appendLog: (pluginId: string, level: 'info' | 'warn' | 'error', message: string) => void
	notify: (opts: {
		title: string
		text?: string
		type?: 'info' | 'success' | 'warning' | 'error'
	}) => void
	isSafeMode: () => boolean
	getLaunchAccountProvider: () => string | undefined
	registerAction: (
		plugin: InstalledPlugin,
		action: { id: string; slot: NoctrinthActionSlot; label: string; tooltip?: string },
	) => void
	setLibraryInstances: (
		plugin: InstalledPlugin,
		instances: Array<{
			id: string
			name: string
			engine: string
			version?: string
			openAction: string
		}>,
	) => void
	showModal: (
		plugin: InstalledPlugin,
		mode: 'modal' | 'form',
		request: NoctrinthPluginModalRequest,
	) => Promise<unknown>
	updateModal: (pluginId: string, patch: Partial<NoctrinthPluginModalRequest>) => void
	openPanel: (plugin: InstalledPlugin, request: NoctrinthPluginPanelRequest) => Promise<void>
	closePanel: (pluginId: string) => void
	postPanelMessage: (pluginId: string, data: unknown, targetId?: string) => void
	registerPage: (plugin: InstalledPlugin, page: NoctrinthPluginPageDeclaration) => Promise<void>
	registerContentSource: (
		plugin: InstalledPlugin,
		def: { label: string; projectTypes?: string[]; installAction?: string },
	) => void
}

interface ActiveStreamEntry {
	onChunk: (chunk: string) => void | Promise<void>
	resolve: (head: { status: number; ok: boolean; headers: Record<string, string> }) => void
	reject: (err: Error) => void
	head: { status: number; ok: boolean; headers: Record<string, string> } | null
	headReady: boolean
	done: boolean
	error: string | null
}

interface WebviewPluginEntry {
	plugin: InstalledPlugin
	module: NoctrinthWebviewPluginModule
	ctx: NoctrinthWebviewPluginContext
	cleanups: Array<() => void>
	actions: Map<string, (context: Record<string, unknown>) => void | Promise<void>>
	eventListeners: Map<string, Array<(payload: Record<string, unknown>) => void | Promise<void>>>
	panelListeners: Array<(data: unknown, panelId: string) => void | Promise<void>>
	hostEventListeners: Array<(event: string, data: unknown) => void | Promise<void>>
	hostExitListeners: Array<(info: { code: number | null }) => void | Promise<void>>
	streams: Map<string, ActiveStreamEntry>
	contentSourceSearch:
		| ((params: {
				query: string
				projectType: string
				offset: number
				limit: number
				sort?: string
		  }) => Promise<NoctrinthContentSourceSearchResult>)
		| null
}

const activeWebviewPlugins = new Map<string, WebviewPluginEntry>()
export const pluginDynamicSettings = ref<Record<string, NoctrinthPluginSettingField[]>>({})

let appRouter: Router | null = null
let appQueryClient: QueryClient | null = null
let nextStreamId = 1

export function setPluginAppContext(ctx: { router?: Router; queryClient?: QueryClient }): void {
	if (ctx.router) appRouter = ctx.router
	if (ctx.queryClient) appQueryClient = ctx.queryClient
	syncGlobalNoctrinthObject()
}

export function getPluginAppRouter(): Router | null {
	return appRouter
}

function syncGlobalNoctrinthObject(): void {
	if (typeof window === 'undefined') return
	const globalObj = window as unknown as Record<string, unknown>
	globalObj.Noctrinth = Object.freeze({
		apiVersion: 2,
		router: appRouter,
		queryClient: appQueryClient,
		getPluginContext: (pluginId: string) => activeWebviewPlugins.get(pluginId)?.ctx ?? null,
	})
}

function bytesToBase64(bytes: Uint8Array, maxBytes: number, label: string): string {
	if (!(bytes instanceof Uint8Array)) {
		throw new TypeError(`Expected a Uint8Array for ${label}`)
	}
	if (bytes.byteLength > maxBytes) {
		throw new RangeError(`${label} exceeds ${Math.floor(maxBytes / (1024 * 1024))} MiB limit`)
	}
	const chunks: string[] = []
	for (let offset = 0; offset < bytes.length; offset += 0x4000) {
		chunks.push(String.fromCharCode(...bytes.subarray(offset, offset + 0x4000)))
	}
	return btoa(chunks.join(''))
}

function base64ToBytes(data: string): Uint8Array {
	if (!data) return new Uint8Array(0)
	return Uint8Array.from(atob(data), (byte) => byte.charCodeAt(0))
}

function toRustFsScope(target: NoctrinthPluginFsTarget) {
	if (target.type === 'instance') {
		return { type: 'instance', instanceId: target.instanceId }
	}
	if (target.type === 'folder') {
		return { type: 'folder', folderId: target.folderId }
	}
	if (target.type === 'path') {
		return { type: 'path', path: target.basePath }
	}
	throw new Error('Invalid file scope')
}

function formatLogArgs(args: unknown[]): string {
	return args
		.map((a) => {
			if (typeof a === 'string') return a
			try {
				return JSON.stringify(a)
			} catch {
				return String(a)
			}
		})
		.join(' ')
}

export async function startWebviewPlugin(
	plugin: InstalledPlugin,
	deps: WebviewLoaderHostDeps,
): Promise<void> {
	const id = plugin.manifest.id
	await stopWebviewPlugin(id)
	const entryPath = plugin.manifest.entry
	if (!entryPath) return

	const userCode = await invoke<string>('plugin:noctrinth-plugins|plugins_read_asset', {
		id,
		relPath: entryPath,
	})

	const storagePrefix = `noctrinth:plugin-storage:${id}:`
	const cleanups: Array<() => void> = []
	const actions = new Map<string, (context: Record<string, unknown>) => void | Promise<void>>()
	const eventListeners = new Map<
		string,
		Array<(payload: Record<string, unknown>) => void | Promise<void>>
	>()
	const panelListeners: Array<(data: unknown, panelId: string) => void | Promise<void>> = []
	const hostEventListeners: Array<(event: string, data: unknown) => void | Promise<void>> = []
	const hostExitListeners: Array<(info: { code: number | null }) => void | Promise<void>> = []
	const streams = new Map<string, ActiveStreamEntry>()

	let contentSourceSearch: WebviewPluginEntry['contentSourceSearch'] = null

	const ctx: NoctrinthWebviewPluginContext = Object.freeze({
		id,
		version: plugin.manifest.version,
		router: appRouter,
		queryClient: appQueryClient,
		injectCss(css: string, styleId?: string) {
			if (typeof document === 'undefined') return () => {}
			const el = document.createElement('style')
			el.setAttribute('data-noctrinth-plugin-injected', id)
			if (styleId) el.setAttribute('data-noctrinth-plugin-style-id', styleId)
			el.textContent = css
			document.head.appendChild(el)
			const dispose = () => el.remove()
			cleanups.push(dispose)
			return dispose
		},
		onCleanup(fn: () => void) {
			if (typeof fn === 'function') cleanups.push(fn)
		},
		hooks: Object.freeze({
			register<T = Record<string, unknown>>(
				name: Parameters<NoctrinthWebviewPluginContext['hooks']['register']>[0],
				handler: Parameters<NoctrinthWebviewPluginContext['hooks']['register']>[1],
			) {
				const unregister = registerPluginHook<T>(id, name, handler as never)
				cleanups.push(unregister)
				return unregister
			},
		}),
		fetch(url, init) {
			return invoke('plugin:noctrinth-plugins|plugins_http_fetch', {
				id,
				url,
				method: init?.method ?? null,
				headers: init?.headers ?? null,
				body: init?.body ?? null,
			})
		},
		fetchStream(url, init, onChunk) {
			const streamId = `wv_stream_${nextStreamId++}`
			return new Promise((resolve, reject) => {
				const entry: ActiveStreamEntry = {
					onChunk,
					resolve,
					reject,
					head: null,
					headReady: false,
					done: false,
					error: null,
				}
				streams.set(streamId, entry)
				invoke<{ status: number; ok: boolean; headers: Record<string, string> }>(
					'plugin:noctrinth-plugins|plugins_http_fetch_stream',
					{
						id,
						streamId,
						url,
						method: init?.method ?? null,
						headers: init?.headers ?? null,
						body: init?.body ?? null,
					},
				)
					.then((head) => {
						entry.head = head
						entry.headReady = true
						if (entry.done) {
							streams.delete(streamId)
							if (entry.error) reject(new Error(entry.error))
							else resolve(head)
						}
					})
					.catch((err) => {
						streams.delete(streamId)
						reject(err instanceof Error ? err : new Error(String(err)))
					})
			})
		},
		storage: Object.freeze({
			async get(key: string) {
				return localStorage.getItem(storagePrefix + key)
			},
			async set(key: string, value: string) {
				localStorage.setItem(storagePrefix + key, String(value))
			},
			async remove(key: string) {
				localStorage.removeItem(storagePrefix + key)
			},
		}),
		settings: Object.freeze({
			async get<T = string | boolean | number | null>(key: string) {
				const latest = deps.getInstalledPlugins().find((p) => p.manifest.id === id) ?? plugin
				const all = deps.getPluginSettings(latest)
				return (all[key] ?? null) as T
			},
			async getAll() {
				const latest = deps.getInstalledPlugins().find((p) => p.manifest.id === id) ?? plugin
				return deps.getPluginSettings(latest)
			},
		}),
		async notify(opts) {
			deps.notify({
				title: String(opts.title ?? plugin.manifest.name),
				text: opts.text ? String(opts.text) : undefined,
				type: opts.type ?? 'info',
			})
		},
		clipboard: Object.freeze({
			async writeText(text: string) {
				if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
					await navigator.clipboard.writeText(String(text))
				}
			},
		}),
		app: Object.freeze({
			async getInfo() {
				const docEl = typeof document !== 'undefined' ? document.documentElement : null
				const themeClass =
					docEl?.className.split(/\s+/).find((c) => c.endsWith('-mode')) ?? 'dark-mode'
				return {
					locale: docEl?.lang || (typeof navigator !== 'undefined' ? navigator.language : 'en'),
					theme: themeClass,
					safeMode: deps.isSafeMode(),
				}
			},
		}),
		ui: Object.freeze({
			async setLibraryInstances(instances) {
				deps.setLibraryInstances(plugin, instances)
			},
			async registerAction(action, handler) {
				actions.set(action.id, handler)
				deps.registerAction(plugin, action)
			},
			async showModal(opts) {
				return (await deps.showModal(plugin, 'modal', opts)) as string | null
			},
			async showForm(opts) {
				return (await deps.showModal(plugin, 'form', opts)) as {
					action: string | null
					values: Record<string, string>
				}
			},
			async updateModal(opts) {
				deps.updateModal(id, opts)
			},
			async openPanel(opts) {
				await deps.openPanel(plugin, opts)
			},
			async closePanel() {
				deps.closePanel(id)
			},
			async postPanelMessage(data, targetId) {
				deps.postPanelMessage(id, data, targetId)
			},
			onPanelMessage(handler) {
				if (typeof handler === 'function') panelListeners.push(handler)
			},
			async registerPage(page) {
				await deps.registerPage(plugin, page)
			},
		}),
		instances: Object.freeze({
			list: () => listInstances() as unknown as Promise<Array<Record<string, unknown>>>,
			get: (instanceId: string) =>
				getInstance(instanceId) as unknown as Promise<Record<string, unknown> | null>,
			getContent: (instanceId: string) =>
				get_content_items(instanceId) as unknown as Promise<Array<Record<string, unknown>>>,
			launch: (instanceId: string) => runInstance(instanceId),
			removeContent: (instanceId: string, filePath: string) => remove_project(instanceId, filePath),
			toggleContent: async (instanceId: string, filePath: string, enabled?: boolean) => {
				await toggle_disable_project(instanceId, filePath, enabled)
			},
			getLogs: (instanceId: string) =>
				get_logs(instanceId, false) as unknown as Promise<Array<Record<string, unknown>>>,
			listFiles: (instanceId: string, relDir?: string) =>
				invoke('plugin:noctrinth-plugins|plugins_instance_list_files', {
					id,
					instanceId,
					relDir: relDir ?? null,
				}),
			readFile: (instanceId: string, relPath: string) =>
				invoke<string>('plugin:noctrinth-plugins|plugins_instance_read_file', {
					id,
					instanceId,
					relPath,
					binary: false,
				}),
			writeFile: (instanceId: string, relPath: string, content: string) =>
				invoke('plugin:noctrinth-plugins|plugins_instance_write_file', {
					id,
					instanceId,
					relPath,
					content,
					binary: false,
				}),
			async readFileBytes(instanceId: string, relPath: string) {
				const data = await invoke<string>('plugin:noctrinth-plugins|plugins_instance_read_file', {
					id,
					instanceId,
					relPath,
					binary: true,
				})
				return base64ToBytes(data)
			},
			async writeFileBytes(instanceId: string, relPath: string, bytes: Uint8Array) {
				const content = bytesToBase64(bytes, 16 * 1024 * 1024, 'Instance file')
				await invoke('plugin:noctrinth-plugins|plugins_instance_write_file', {
					id,
					instanceId,
					relPath,
					content,
					binary: true,
				})
			},
			copyFile: (instanceId, fromRelPath, toRelPath, opts) =>
				invoke<number>('plugin:noctrinth-plugins|plugins_fs_copy', {
					id,
					fromScope: { type: 'instance', instanceId },
					fromRelPath,
					toScope: { type: 'instance', instanceId },
					toRelPath,
					overwrite: Boolean(opts?.overwrite),
				}),
			renameFile: (instanceId, fromRelPath, toRelPath, opts) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_rename', {
					id,
					scope: { type: 'instance', instanceId },
					fromRelPath,
					toRelPath,
					overwrite: Boolean(opts?.overwrite),
				}),
			async readFileStream(instanceId, relPath, onChunk, opts) {
				let offset = 0
				const length = opts?.chunkSize ?? 524288
				let totalSize = 0
				while (true) {
					const chunk = await invoke<{
						data: string
						offset: number
						totalSize: number
						eof: boolean
					}>('plugin:noctrinth-plugins|plugins_fs_read_chunk', {
						id,
						scope: { type: 'instance', instanceId },
						relPath,
						offset,
						length,
					})
					totalSize = chunk.totalSize
					const bytes = base64ToBytes(chunk.data)
					if (bytes.length > 0 && onChunk) {
						await onChunk(bytes, {
							offset: chunk.offset,
							totalSize: chunk.totalSize,
							eof: chunk.eof,
						})
					}
					offset = chunk.offset
					if (chunk.eof) break
				}
				return { totalSize }
			},
			async openWriteStream(instanceId, relPath) {
				const handleId = await invoke<string>(
					'plugin:noctrinth-plugins|plugins_fs_write_stream_open',
					{
						id,
						scope: { type: 'instance', instanceId },
						relPath,
					},
				)
				return Object.freeze({
					write: (bytes: Uint8Array) =>
						invoke<number>('plugin:noctrinth-plugins|plugins_fs_write_stream_chunk', {
							id,
							handleId,
							data: bytesToBase64(bytes, 2 * 1024 * 1024, 'Stream chunk'),
						}),
					close: () =>
						invoke<void>('plugin:noctrinth-plugins|plugins_fs_write_stream_close', {
							id,
							handleId,
							abort: false,
						}),
					abort: () =>
						invoke<void>('plugin:noctrinth-plugins|plugins_fs_write_stream_close', {
							id,
							handleId,
							abort: true,
						}),
				})
			},
		}),
		files: Object.freeze({
			async listFolders() {
				const latest = deps.getInstalledPlugins().find((p) => p.manifest.id === id) ?? plugin
				return (latest.granted_folders ?? []).map((f) => ({ ...f }))
			},
			listFiles: (folderId, relDir) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_list', {
					id,
					scope: { type: 'folder', folderId },
					relDir: relDir ?? null,
				}),
			readFile: (folderId, relPath) =>
				invoke<string>('plugin:noctrinth-plugins|plugins_fs_read', {
					id,
					scope: { type: 'folder', folderId },
					relPath,
					binary: false,
				}),
			writeFile: (folderId, relPath, content) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_write', {
					id,
					scope: { type: 'folder', folderId },
					relPath,
					content,
					binary: false,
				}),
			async readFileBytes(folderId, relPath) {
				const data = await invoke<string>('plugin:noctrinth-plugins|plugins_fs_read', {
					id,
					scope: { type: 'folder', folderId },
					relPath,
					binary: true,
				})
				return base64ToBytes(data)
			},
			async writeFileBytes(folderId, relPath, bytes) {
				const content = bytesToBase64(bytes, 16 * 1024 * 1024, 'File')
				await invoke('plugin:noctrinth-plugins|plugins_fs_write', {
					id,
					scope: { type: 'folder', folderId },
					relPath,
					content,
					binary: true,
				})
			},
			copy: (from, to, opts) =>
				invoke<number>('plugin:noctrinth-plugins|plugins_fs_copy', {
					id,
					fromScope: toRustFsScope(from),
					fromRelPath: from.path,
					toScope: toRustFsScope(to),
					toRelPath: to.path,
					overwrite: Boolean(opts?.overwrite),
				}),
			rename: (folderId, fromRelPath, toRelPath, opts) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_rename', {
					id,
					scope: { type: 'folder', folderId },
					fromRelPath,
					toRelPath,
					overwrite: Boolean(opts?.overwrite),
				}),
			remove: (folderId, relPath, opts) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_delete', {
					id,
					scope: { type: 'folder', folderId },
					relPath,
					recursive: Boolean(opts?.recursive),
				}),
			async readFileStream(folderId, relPath, onChunk, opts) {
				let offset = 0
				const length = opts?.chunkSize ?? 524288
				let totalSize = 0
				while (true) {
					const chunk = await invoke<{
						data: string
						offset: number
						totalSize: number
						eof: boolean
					}>('plugin:noctrinth-plugins|plugins_fs_read_chunk', {
						id,
						scope: { type: 'folder', folderId },
						relPath,
						offset,
						length,
					})
					totalSize = chunk.totalSize
					const bytes = base64ToBytes(chunk.data)
					if (bytes.length > 0 && onChunk) {
						await onChunk(bytes, {
							offset: chunk.offset,
							totalSize: chunk.totalSize,
							eof: chunk.eof,
						})
					}
					offset = chunk.offset
					if (chunk.eof) break
				}
				return { totalSize }
			},
			async openWriteStream(folderId, relPath) {
				const handleId = await invoke<string>(
					'plugin:noctrinth-plugins|plugins_fs_write_stream_open',
					{
						id,
						scope: { type: 'folder', folderId },
						relPath,
					},
				)
				return Object.freeze({
					write: (bytes: Uint8Array) =>
						invoke<number>('plugin:noctrinth-plugins|plugins_fs_write_stream_chunk', {
							id,
							handleId,
							data: bytesToBase64(bytes, 2 * 1024 * 1024, 'Stream chunk'),
						}),
					close: () =>
						invoke<void>('plugin:noctrinth-plugins|plugins_fs_write_stream_close', {
							id,
							handleId,
							abort: false,
						}),
					abort: () =>
						invoke<void>('plugin:noctrinth-plugins|plugins_fs_write_stream_close', {
							id,
							handleId,
							abort: true,
						}),
				})
			},
		}),
		fs: Object.freeze({
			list: (basePath, relDir) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_list', {
					id,
					scope: { type: 'path', path: basePath },
					relDir: relDir ?? null,
				}),
			read: (basePath, relPath) =>
				invoke<string>('plugin:noctrinth-plugins|plugins_fs_read', {
					id,
					scope: { type: 'path', path: basePath },
					relPath,
					binary: false,
				}),
			async readBytes(basePath, relPath) {
				const data = await invoke<string>('plugin:noctrinth-plugins|plugins_fs_read', {
					id,
					scope: { type: 'path', path: basePath },
					relPath,
					binary: true,
				})
				return base64ToBytes(data)
			},
			write: (basePath, relPath, content) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_write', {
					id,
					scope: { type: 'path', path: basePath },
					relPath,
					content,
					binary: false,
				}),
			async writeBytes(basePath, relPath, bytes) {
				const content = bytesToBase64(bytes, 16 * 1024 * 1024, 'File')
				await invoke('plugin:noctrinth-plugins|plugins_fs_write', {
					id,
					scope: { type: 'path', path: basePath },
					relPath,
					content,
					binary: true,
				})
			},
			remove: (basePath, relPath, opts) =>
				invoke('plugin:noctrinth-plugins|plugins_fs_delete', {
					id,
					scope: { type: 'path', path: basePath },
					relPath,
					recursive: Boolean(opts?.recursive),
				}),
		}),
		host: Object.freeze({
			async isGranted() {
				return true
			},
			status: () => invoke('plugin:noctrinth-plugins|plugins_host_status', { id }),
			start: () => invoke('plugin:noctrinth-plugins|plugins_host_start', { id }),
			stop: () => invoke('plugin:noctrinth-plugins|plugins_host_stop', { id }),
			call: <T = unknown>(method: string, params?: unknown, opts?: { timeoutMs?: number }) =>
				invoke<T>('plugin:noctrinth-plugins|plugins_host_call', {
					id,
					method,
					params:
						method === 'launch-with-account'
							? {
									instance: (params as Record<string, unknown> | undefined)?.instance,
									provider: deps.getLaunchAccountProvider(),
								}
							: (params ?? null),
					timeoutMs: opts?.timeoutMs ?? null,
				}),
			onEvent(handler) {
				if (typeof handler === 'function') hostEventListeners.push(handler)
			},
			onExit(handler) {
				if (typeof handler === 'function') hostExitListeners.push(handler)
			},
		}),
		contentSource: Object.freeze({
			async register(def) {
				contentSourceSearch = def.search
				deps.registerContentSource(plugin, def)
			},
		}),
		on(event: NoctrinthPluginEvent, handler) {
			const list = eventListeners.get(event) ?? []
			list.push(handler)
			eventListeners.set(event, list)
		},
		log(...args: unknown[]) {
			deps.appendLog(id, 'info', formatLogArgs(args))
		},
	})

	// Cache-bust each hot-reload import via a unique comment + Blob URL.
	const blobSource = `/* noctrinth-plugin:${id}:${Date.now()} */\n${userCode}`
	const blob = new Blob([blobSource], { type: 'text/javascript' })
	const blobUrl = URL.createObjectURL(blob)

	let imported: Record<string, unknown>
	try {
		imported = (await import(/* @vite-ignore */ blobUrl)) as Record<string, unknown>
	} finally {
		URL.revokeObjectURL(blobUrl)
	}

	const defaultExport =
		imported.default && typeof imported.default === 'object'
			? (imported.default as NoctrinthWebviewPluginModule)
			: null

	const pluginModule: NoctrinthWebviewPluginModule = {
		onLoad:
			defaultExport?.onLoad ??
			(typeof imported.onLoad === 'function'
				? (imported.onLoad as NoctrinthWebviewPluginModule['onLoad'])
				: undefined) ??
			(typeof imported.default === 'function'
				? (imported.default as NoctrinthWebviewPluginModule['onLoad'])
				: undefined),
		onUnload:
			defaultExport?.onUnload ??
			(typeof imported.onUnload === 'function'
				? (imported.onUnload as NoctrinthWebviewPluginModule['onUnload'])
				: undefined),
		createSettings:
			defaultExport?.createSettings ??
			(typeof imported.createSettings === 'function'
				? (imported.createSettings as NoctrinthWebviewPluginModule['createSettings'])
				: undefined),
	}

	const entry: WebviewPluginEntry = {
		plugin,
		module: pluginModule,
		ctx,
		cleanups,
		actions,
		eventListeners,
		panelListeners,
		hostEventListeners,
		hostExitListeners,
		streams,
		get contentSourceSearch() {
			return contentSourceSearch
		},
		set contentSourceSearch(v) {
			contentSourceSearch = v
		},
	}

	activeWebviewPlugins.set(id, entry)
	syncGlobalNoctrinthObject()

	try {
		if (pluginModule.createSettings) {
			const dynamicFields = pluginModule.createSettings(ctx)
			if (Array.isArray(dynamicFields) && dynamicFields.length > 0) {
				pluginDynamicSettings.value = {
					...pluginDynamicSettings.value,
					[id]: dynamicFields,
				}
			}
		}
		if (pluginModule.onLoad) {
			await pluginModule.onLoad(ctx)
		}
	} catch (err) {
		await stopWebviewPlugin(id)
		throw err
	}
}

export async function stopWebviewPlugin(id: string): Promise<void> {
	const entry = activeWebviewPlugins.get(id)
	activeWebviewPlugins.delete(id)
	unregisterPluginHooks(id)

	if (typeof document !== 'undefined') {
		document
			.querySelectorAll(`style[data-noctrinth-plugin-injected="${CSS.escape(id)}"]`)
			.forEach((el) => el.remove())
	}

	if (pluginDynamicSettings.value[id]) {
		const { [id]: _removed, ...rest } = pluginDynamicSettings.value
		pluginDynamicSettings.value = rest
	}

	if (!entry) return

	try {
		await entry.module.onUnload?.()
	} catch (err) {
		console.warn(`[Noctrinth Plugin] Error during onUnload of "${id}":`, err)
	}

	for (const cleanup of entry.cleanups) {
		try {
			cleanup()
		} catch {
			// Best-effort cleanup
		}
	}
	for (const stream of entry.streams.values()) {
		stream.reject(new Error(`Plugin "${id}" stopped`))
	}
	entry.streams.clear()
}

export function isWebviewPluginActive(id: string): boolean {
	return activeWebviewPlugins.has(id)
}

export function getActiveWebviewPluginIds(): string[] {
	return [...activeWebviewPlugins.keys()]
}

export function invokeWebviewAction(
	pluginId: string,
	actionId: string,
	context: Record<string, unknown>,
	onError?: (pluginId: string, message: string) => void,
): boolean {
	const entry = activeWebviewPlugins.get(pluginId)
	if (!entry) return false
	const handler = entry.actions.get(actionId)
	if (!handler) return false
	void Promise.resolve(handler(context)).catch((err) => {
		onError?.(pluginId, err instanceof Error ? err.message : String(err))
	})
	return true
}

export function searchWebviewContentSource(
	pluginId: string,
	params: { query: string; projectType: string; offset: number; limit: number; sort?: string },
): Promise<NoctrinthContentSourceSearchResult> | null {
	const entry = activeWebviewPlugins.get(pluginId)
	if (!entry?.contentSourceSearch) return null
	return entry.contentSourceSearch(params)
}

export function emitWebviewEvent(
	event: NoctrinthPluginEvent,
	payload: Record<string, unknown>,
	targetPluginId?: string,
): void {
	const entries = targetPluginId
		? ([activeWebviewPlugins.get(targetPluginId)].filter(Boolean) as WebviewPluginEntry[])
		: [...activeWebviewPlugins.values()]
	for (const entry of entries) {
		const handlers = entry.eventListeners.get(event)
		if (!handlers) continue
		for (const fn of handlers) {
			void Promise.resolve(fn(payload)).catch((err) => {
				console.error(
					`[Noctrinth Plugin] Error in ${event} handler of "${entry.plugin.manifest.id}":`,
					err,
				)
			})
		}
	}
}

export function dispatchWebviewPanelMessage(
	pluginId: string,
	panelId: string,
	data: unknown,
): boolean {
	const entry = activeWebviewPlugins.get(pluginId)
	if (!entry) return false
	for (const fn of entry.panelListeners) {
		void Promise.resolve(fn(data, panelId)).catch((err) => {
			console.error(`[Noctrinth Plugin] Error in panel message handler:`, err)
		})
	}
	return true
}

export function dispatchWebviewStreamEvent(payload: {
	pluginId: string
	streamId: string
	chunk?: string | null
	done: boolean
	error?: string | null
}): boolean {
	const entry = activeWebviewPlugins.get(payload.pluginId)
	if (!entry) return false
	const s = entry.streams.get(payload.streamId)
	if (!s) return true
	if (typeof payload.chunk === 'string' && payload.chunk.length > 0 && s.onChunk) {
		void Promise.resolve(s.onChunk(payload.chunk)).catch((err) => {
			console.error(`[Noctrinth Plugin] Stream chunk error:`, err)
		})
	}
	if (payload.done) {
		s.done = true
		s.error = payload.error ?? null
		if (s.headReady) {
			entry.streams.delete(payload.streamId)
			if (s.error) s.reject(new Error(s.error))
			else if (s.head) s.resolve(s.head)
		}
	}
	return true
}

export function dispatchWebviewHostEvent(pluginId: string, event: string, data: unknown): boolean {
	const entry = activeWebviewPlugins.get(pluginId)
	if (!entry) return false
	for (const fn of entry.hostEventListeners) {
		void Promise.resolve(fn(event, data)).catch((err) => {
			console.error(`[Noctrinth Plugin] Host event error:`, err)
		})
	}
	return true
}

export function dispatchWebviewHostExit(pluginId: string, code: number | null): boolean {
	const entry = activeWebviewPlugins.get(pluginId)
	if (!entry) return false
	for (const fn of entry.hostExitListeners) {
		void Promise.resolve(fn({ code })).catch((err) => {
			console.error(`[Noctrinth Plugin] Host exit error:`, err)
		})
	}
	return true
}
