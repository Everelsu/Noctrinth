export type NoctrinthPluginType = 'theme' | 'content-source' | 'extension'
export type NoctrinthPluginExecutionMode = 'webview' | 'worker'

export type NoctrinthPluginEvent =
	| 'instance:launch'
	| 'instance:exit'
	| 'instance:crash'
	| 'download:complete'
	| 'settings:change'

export type NoctrinthPluginHookName =
	| 'beforeInstanceLaunch'
	| 'afterInstanceExit'
	| 'beforeContentInstall'
	| 'transformDescription'
	| 'onNavigate'

export type NoctrinthPluginHookResult<T = Record<string, unknown>> =
	| { action: 'continue' }
	| { action: 'modify'; payload: Partial<T> }
	| { action: 'cancel'; reason?: string }

export type NoctrinthPluginHookHandler<T = Record<string, unknown>> = (
	payload: T,
) => NoctrinthPluginHookResult<T> | void | Promise<NoctrinthPluginHookResult<T> | void>

export type NoctrinthInstancePermission = 'read' | 'write' | 'launch'
export type NoctrinthFilePermission = 'read' | 'write'
export type NoctrinthUiPermission =
	| 'notifications'
	| 'actions'
	| 'settings'
	| 'modal'
	| 'panel'
	| 'page'
	| 'clipboard'
export type NoctrinthActionSlot =
	| 'instance-header'
	| 'sidebar'
	| 'mod-menu'
	| 'create-instance'
	| 'provider'

export interface NoctrinthPluginLibraryInstance {
	id: string
	name: string
	engine: string
	version?: string
	openAction: string
}

export interface NoctrinthPluginSettingCondition {
	key: string
	equals: string | boolean | number
}

export interface NoctrinthPluginSettingField {
	key: string
	type:
		| 'string'
		| 'textarea'
		| 'boolean'
		| 'number'
		| 'slider'
		| 'select'
		| 'color'
		| 'header'
		| 'divider'
		| 'text'
		| 'button'
	label: string
	description?: string
	placeholder?: string
	default?: string | boolean | number
	min?: number
	max?: number
	step?: number
	unit?: string
	cssVar?: string
	dataAttr?: string
	group?: string
	buttonLabel?: string
	actionId?: string
	onClick?: () => void | Promise<void>
	when?: NoctrinthPluginSettingCondition
	options?: Array<{ value: string; label: string }>
}

export interface NoctrinthPluginThemePatch {
	id?: string
	file?: string
	css?: string
	route?: string
	when?: NoctrinthPluginSettingCondition
}

export interface NoctrinthPluginPreset {
	id: string
	name: string
	description?: string
	values: Record<string, string | boolean | number>
}

export interface NoctrinthPluginPageDeclaration {
	id: string
	title: string
	entry?: string
	html?: string
	tooltip?: string
}

export type NoctrinthPluginModalBlock =
	| { type: 'text'; text: string }
	| { type: 'code'; text: string }
	| { type: 'progress'; value: number; max?: number; label?: string }
	| { type: 'list'; items: Array<{ title: string; subtitle?: string }> }
	| {
			type: 'input'
			id: string
			label?: string
			placeholder?: string
			value?: string
			multiline?: boolean
			secret?: boolean
	  }
	| { type: 'divider' }

export interface NoctrinthPluginModalAction {
	id: string
	label: string
	color?: 'brand' | 'red' | 'standard'
}

export interface NoctrinthPluginModalRequest {
	title: string
	description?: string
	blocks?: NoctrinthPluginModalBlock[]
	actions?: NoctrinthPluginModalAction[]
}

export interface NoctrinthPluginFormResult {
	action: string | null
	values: Record<string, string>
}

export interface NoctrinthPluginPanelRequest {
	id?: string
	title: string
	entry?: string
	html?: string
	width?: number
}

export interface NoctrinthPluginInstanceFileEntry {
	name: string
	path: string
	is_dir: boolean
	size: number
}

export interface NoctrinthPluginGrantedFolder {
	id: string
	name: string
	path: string
	readOnly: boolean
	grantedAt: number
}

export type NoctrinthPluginFsTarget =
	| { type: 'instance'; instanceId: string; path: string }
	| { type: 'folder'; folderId: string; path: string }
	| { type: 'path'; basePath: string; path: string }

export interface NoctrinthPluginFileChunkInfo {
	offset: number
	totalSize: number
	eof: boolean
}

export interface NoctrinthPluginWriteStream {
	write(bytes: Uint8Array): Promise<number>
	close(): Promise<void>
	abort(): Promise<void>
}

export type NoctrinthPluginHostRuntime = 'python' | 'python3' | 'node'

export interface NoctrinthPluginHostTarget {
	command: string
	runtime?: NoctrinthPluginHostRuntime
	args?: string[]
}

export interface NoctrinthPluginHostConfig {
	windows?: NoctrinthPluginHostTarget
	macos?: NoctrinthPluginHostTarget
	linux?: NoctrinthPluginHostTarget
	default?: NoctrinthPluginHostTarget
	reason?: string
}

export interface NoctrinthPluginFullAccessGrant {
	version: string
	sha256: string
	grantedAt: number
}

export interface NoctrinthPluginHostStatus {
	running: boolean
	pid: number | null
	startedAt: number | null
	granted: boolean
}

export interface NoctrinthPluginPermissions {
	domains?: string[]
	events?: Exclude<NoctrinthPluginEvent, 'settings:change'>[]
	instances?: NoctrinthInstancePermission[]
	files?: NoctrinthFilePermission[]
	ui?: NoctrinthUiPermission[]
	fullAccess?: boolean
}

export interface NoctrinthPluginManifest {
	$schema?: string
	id: string
	name: string
	version: string
	apiVersion: 1 | 2
	execution?: NoctrinthPluginExecutionMode
	type: NoctrinthPluginType
	author?: string
	description?: string
	homepage?: string
	icon?: string
	banner?: string
	screenshots?: string[]
	tags?: string[]
	styles?: string[]
	patches?: NoctrinthPluginThemePatch[]
	entry?: string
	permissions?: NoctrinthPluginPermissions
	settings?: NoctrinthPluginSettingField[]
	presets?: NoctrinthPluginPreset[]
	pages?: NoctrinthPluginPageDeclaration[]
	host?: NoctrinthPluginHostConfig
}

export interface NoctrinthPluginFetchResponse {
	status: number
	ok: boolean
	headers: Record<string, string>
	body: string
}

export interface NoctrinthPluginStreamHead {
	status: number
	ok: boolean
	headers: Record<string, string>
}

export interface NoctrinthContentSourceHit {
	id: string
	slug?: string
	title: string
	description?: string
	icon_url?: string
	author?: string
	downloads?: number
	follows?: number
	categories?: string[]
	loaders?: string[]
	project_type?: string
	date_created?: string
	date_modified?: string
	external_url?: string
	installable?: boolean
}

export interface NoctrinthContentSourceSearchResult {
	hits: NoctrinthContentSourceHit[]
	total_hits: number
	offset: number
	limit: number
}

export interface NoctrinthPluginAppInfo {
	locale: string
	theme: string
	safeMode: boolean
}

export interface NoctrinthPluginSdk {
	readonly id: string
	readonly version: string
	fetch(
		url: string,
		init?: { method?: string; headers?: Record<string, string>; body?: string },
	): Promise<NoctrinthPluginFetchResponse>
	fetchStream(
		url: string,
		init: { method?: string; headers?: Record<string, string>; body?: string } | undefined,
		onChunk: (chunk: string) => void | Promise<void>,
	): Promise<NoctrinthPluginStreamHead>
	storage: {
		get(key: string): Promise<string | null>
		set(key: string, value: string): Promise<void>
		remove(key: string): Promise<void>
	}
	settings: {
		get<T = string | boolean | number | null>(key: string): Promise<T>
		getAll(): Promise<Record<string, unknown>>
	}
	notify(opts: {
		title: string
		text?: string
		type?: 'info' | 'success' | 'warning' | 'error'
	}): Promise<void>
	clipboard: {
		writeText(text: string): Promise<void>
	}
	app: {
		getInfo(): Promise<NoctrinthPluginAppInfo>
	}
	ui: {
		setLibraryInstances(instances: NoctrinthPluginLibraryInstance[]): Promise<void>
		registerAction(
			action: { id: string; slot: NoctrinthActionSlot; label: string; tooltip?: string },
			handler: (context: Record<string, unknown>) => void | Promise<void>,
		): Promise<void>
		showModal(opts: NoctrinthPluginModalRequest): Promise<string | null>
		showForm(opts: NoctrinthPluginModalRequest): Promise<NoctrinthPluginFormResult>
		updateModal(opts: Partial<NoctrinthPluginModalRequest>): Promise<void>
		openPanel(opts: NoctrinthPluginPanelRequest): Promise<void>
		closePanel(): Promise<void>
		postPanelMessage(data: unknown, targetId?: string): Promise<void>
		onPanelMessage(handler: (data: unknown, panelId: string) => void | Promise<void>): void
		registerPage(page: NoctrinthPluginPageDeclaration): Promise<void>
	}
	instances: {
		list(): Promise<Array<Record<string, unknown>>>
		get(instanceId: string): Promise<Record<string, unknown> | null>
		getContent(instanceId: string): Promise<Array<Record<string, unknown>>>
		launch(instanceId: string): Promise<void>
		removeContent(instanceId: string, filePath: string): Promise<void>
		toggleContent(instanceId: string, filePath: string, enabled?: boolean): Promise<void>
		getLogs(instanceId: string): Promise<Array<Record<string, unknown>>>
		listFiles(instanceId: string, relDir?: string): Promise<NoctrinthPluginInstanceFileEntry[]>
		readFile(instanceId: string, relPath: string): Promise<string>
		writeFile(instanceId: string, relPath: string, content: string): Promise<void>
		/** Reads up to 8 MiB from a file inside an instance. Requires instances.read. */
		readFileBytes(instanceId: string, relPath: string): Promise<Uint8Array>
		/** Writes up to 8 MiB inside an instance. Requires instances.write. */
		writeFileBytes(instanceId: string, relPath: string, bytes: Uint8Array): Promise<void>
		/** Copies a file or directory inside an instance. Requires instances.read and instances.write. */
		copyFile(
			instanceId: string,
			fromRelPath: string,
			toRelPath: string,
			opts?: { overwrite?: boolean },
		): Promise<number>
		/** Renames or moves a file or directory inside an instance. Requires instances.write. */
		renameFile(
			instanceId: string,
			fromRelPath: string,
			toRelPath: string,
			opts?: { overwrite?: boolean },
		): Promise<void>
		/** Streams a large file inside an instance in chunks (up to 4 GiB). Requires instances.read. */
		readFileStream(
			instanceId: string,
			relPath: string,
			onChunk: (chunk: Uint8Array, info: NoctrinthPluginFileChunkInfo) => void | Promise<void>,
			opts?: { chunkSize?: number },
		): Promise<{ totalSize: number }>
		/** Opens a streaming writer for large files inside an instance (up to 4 GiB). Requires instances.write. */
		openWriteStream(instanceId: string, relPath: string): Promise<NoctrinthPluginWriteStream>
	}
	files: {
		/** Lists user-granted folders available to this plugin. Requires permissions.files.read. */
		listFolders(): Promise<NoctrinthPluginGrantedFolder[]>
		/** Lists entries inside a user-granted folder. Requires permissions.files.read. */
		listFiles(folderId: string, relDir?: string): Promise<NoctrinthPluginInstanceFileEntry[]>
		/** Reads up to 1 MiB UTF-8 text from a user-granted folder. Requires permissions.files.read. */
		readFile(folderId: string, relPath: string): Promise<string>
		/** Writes up to 1 MiB UTF-8 text inside a writable user-granted folder. Requires permissions.files.write. */
		writeFile(folderId: string, relPath: string, content: string): Promise<void>
		/** Reads up to 8 MiB binary bytes from a user-granted folder. Requires permissions.files.read. */
		readFileBytes(folderId: string, relPath: string): Promise<Uint8Array>
		/** Writes up to 8 MiB binary bytes inside a writable user-granted folder. Requires permissions.files.write. */
		writeFileBytes(folderId: string, relPath: string, bytes: Uint8Array): Promise<void>
		/** Copies a file or directory between instances and/or user-granted folders (up to 4 GiB). */
		copy(
			from: NoctrinthPluginFsTarget,
			to: NoctrinthPluginFsTarget,
			opts?: { overwrite?: boolean },
		): Promise<number>
		/** Renames or moves a file or directory inside a writable user-granted folder. */
		rename(
			folderId: string,
			fromRelPath: string,
			toRelPath: string,
			opts?: { overwrite?: boolean },
		): Promise<void>
		/** Deletes a file or directory inside a writable user-granted folder. */
		remove(folderId: string, relPath: string, opts?: { recursive?: boolean }): Promise<void>
		/** Streams a large file from a user-granted folder in chunks (up to 4 GiB). */
		readFileStream(
			folderId: string,
			relPath: string,
			onChunk: (chunk: Uint8Array, info: NoctrinthPluginFileChunkInfo) => void | Promise<void>,
			opts?: { chunkSize?: number },
		): Promise<{ totalSize: number }>
		/** Opens a streaming writer inside a writable user-granted folder (up to 4 GiB). */
		openWriteStream(folderId: string, relPath: string): Promise<NoctrinthPluginWriteStream>
	}
	host: {
		/** Returns whether full-access host execution is currently approved for this release. */
		isGranted(): Promise<boolean>
		/** Returns running status, PID, and grant state of this plugin's host process. */
		status(): Promise<NoctrinthPluginHostStatus>
		/** Explicitly starts the plugin's external host process. Requires fullAccess approval. */
		start(): Promise<NoctrinthPluginHostStatus>
		/** Stops the plugin's external host process if running. */
		stop(): Promise<void>
		/** Sends a JSON-RPC request over stdin/stdout to the host process (auto-starting if needed). */
		call<T = unknown>(method: string, params?: unknown, opts?: { timeoutMs?: number }): Promise<T>
		/** Subscribes to unsolicited JSON push events emitted by the host process. */
		onEvent(handler: (event: string, data: unknown) => void | Promise<void>): void
		/** Subscribes to host process exit notifications. */
		onExit(handler: (info: { code: number | null }) => void | Promise<void>): void
	}
	contentSource: {
		register(def: {
			label: string
			projectTypes?: string[]
			installAction?: string
			search: (params: {
				query: string
				projectType: string
				offset: number
				limit: number
				sort?: string
			}) => Promise<NoctrinthContentSourceSearchResult>
		}): Promise<void>
	}
	on(event: NoctrinthPluginEvent, handler: (payload: Record<string, unknown>) => void): void
	log(...args: unknown[]): void
}

export interface NoctrinthWebviewPluginContext extends NoctrinthPluginSdk {
	readonly router: unknown
	readonly queryClient: unknown
	injectCss(css: string, id?: string): () => void
	onCleanup(fn: () => void): void
	hooks: {
		register<T = Record<string, unknown>>(
			name: NoctrinthPluginHookName,
			handler: NoctrinthPluginHookHandler<T>,
		): () => void
	}
	fs: {
		list(basePath: string, relDir?: string): Promise<NoctrinthPluginInstanceFileEntry[]>
		read(basePath: string, relPath: string): Promise<string>
		readBytes(basePath: string, relPath: string): Promise<Uint8Array>
		write(basePath: string, relPath: string, content: string): Promise<void>
		writeBytes(basePath: string, relPath: string, bytes: Uint8Array): Promise<void>
		remove(basePath: string, relPath: string, opts?: { recursive?: boolean }): Promise<void>
	}
}

export interface NoctrinthWebviewPluginModule {
	manifest?: Partial<NoctrinthPluginManifest>
	onLoad?(ctx: NoctrinthWebviewPluginContext): void | Promise<void>
	onUnload?(): void | Promise<void>
	createSettings?(ctx: NoctrinthWebviewPluginContext): NoctrinthPluginSettingField[]
}

declare global {
	const noctrinth: NoctrinthPluginSdk
}
