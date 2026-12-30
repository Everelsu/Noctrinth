import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { openPath, revealItemInDir } from '@tauri-apps/plugin-opener'

export type LocalServerLoader =
	| 'vanilla'
	| 'fabric'
	| 'quilt'
	| 'paper'
	| 'purpur'
	| 'forge'
	| 'neoforge'

export type LocalServerUpdateChannel = 'release' | 'beta' | 'alpha'

export const LOCAL_SERVER_WS_EVENT = 'noctrinth:local-server-ws'

export interface LocalServerBackupOptions {
	splitAutomatic: number
	splitManual: number
	intervalHours: number
	lastAutoBackupAt: number | null
}

export interface LocalServerBackupOptionsPatch {
	splitAutomatic?: number
	splitManual?: number
	intervalHours?: number
}

export interface LocalServerSetup {
	version: string
	loader: LocalServerLoader
	port: number
	memoryMib: number
	allowNetwork: boolean
	acceptedEula: boolean
	name?: string
}

export interface LocalServerConfig {
	id: string
	name: string
	version: string
	javaMajor: number
	javaPath?: string | null
	memoryMib: number
	port: number
	allowNetwork: boolean
	loader: LocalServerLoader
	loaderVersion: string | null
	startupArgs: string[]
	createdAt: number
	introCompleted: boolean
	autoRestartOnCrash: boolean
	updateChannel?: LocalServerUpdateChannel
	modpackProjectId?: string | null
	modpackVersionId?: string | null
	modpackName?: string | null
	modpackSource?: 'modrinth' | 'local_file' | 'curseforge' | null
	modpackFilename?: string | null
	modpackCfSlug?: string | null
	modpackCfProjectId?: number | null
	modpackCfFileId?: number | null
	upnpEnabled?: boolean
	backupOptions?: LocalServerBackupOptions
}

export interface LocalServerOnlinePlayer {
	name: string
	uuid: string | null
}

export interface LocalServerSummary {
	id: string
	config: LocalServerConfig
	directory: string
	running: boolean
	starting: boolean
	stopping: boolean
	exitCode: number | null
	uptimeSecs: number
	storageBytes: number
	totalDiskBytes: number
	maxMemoryMib: number
	lanIp: string | null
	iconHash: string | null
	iconConfig: Record<string, unknown> | null
	playersOnline: number | null
	playersMax: number | null
	onlinePlayers: LocalServerOnlinePlayer[]
}

export interface LocalServerStatus extends LocalServerSummary {
	console: string
}

export interface LocalServerMetaPatch {
	name?: string
	introCompleted?: boolean
	startupArgs?: string[]
	memoryMib?: number
	port?: number
	allowNetwork?: boolean
	javaMajor?: number
	javaPath?: string
	autoRestartOnCrash?: boolean
	updateChannel?: LocalServerUpdateChannel
	clearModpack?: boolean
	upnpEnabled?: boolean
	backupOptions?: LocalServerBackupOptionsPatch
}

export interface LocalServerNetworkCheck {
	lanIp: string | null
	externalIp: string | null
	publicIp: string | null
	cgnatSuspected: boolean
	upnpAvailable: boolean
	upnpMapped: boolean
	portAvailable: boolean
	message: string | null
}

export interface LocalServerWsEnvelope {
	serverId: string
	payload: Record<string, unknown>
}

export interface LocalServerFile {
	name: string
	path: string
	type: 'file' | 'directory'
	modified: number
	created: number
	size?: number
	readOnly?: boolean
}

export interface LocalServerScannedAddon {
	name: string
	path: string
	kind: 'mod' | 'plugin' | 'datapack'
	size: number
	sha1: string
	sha512: string
	disabled: boolean
	fromModpack: boolean
	modified: number
}

export interface LocalServerBackupMeta {
	id: string
	name: string
	createdAt: number
	sizeBytes: number
	automated?: boolean
	isZip?: boolean
}

export interface LocalServerBackupOptionsResult {
	applied: boolean
	backup_ids: string[]
}

export type LocalServerAccessGroup = 'operators' | 'whitelist' | 'banned'
export type LocalServerAccess = Record<
	LocalServerAccessGroup,
	{ uuid: string; name: string; level?: number; reason?: string; created?: string }[]
>

export type LocalServerPlayerAction =
	| 'op'
	| 'deop'
	| 'whitelist_add'
	| 'whitelist_remove'
	| 'ban'
	| 'pardon'
	| 'kick'

export interface LocalServerDownload {
	name: string
	url: string
	sha1: string
}

export function isLocalServerId(serverId: string | null | undefined): serverId is string {
	return typeof serverId === 'string' && serverId.startsWith('local-')
}

export const listLocalServerVersions = () =>
	invoke<string[]>('plugin:noctrinth-local-server|versions')

const readLocalServers = () =>
	invoke<LocalServerSummary[]>('plugin:noctrinth-local-server|list_servers')

let pendingList: ReturnType<typeof readLocalServers> | undefined

export function listLocalServers() {
	return (pendingList ??= readLocalServers().finally(() => {
		pendingList = undefined
	}))
}

export const getLocalServer = (serverId: string) =>
	invoke<LocalServerStatus>('plugin:noctrinth-local-server|get_server', { serverId })

export const createLocalServerShell = (name?: string) =>
	invoke<LocalServerStatus>('plugin:noctrinth-local-server|create_server_shell', {
		name: name ?? null,
	})

export const createLocalServerV2 = (settings: LocalServerSetup) =>
	invoke<LocalServerStatus>('plugin:noctrinth-local-server|create_server_v2', { settings })

export const deleteLocalServer = (serverId: string) =>
	invoke<void>('plugin:noctrinth-local-server|delete_server', { serverId })

export const updateLocalServerMeta = (serverId: string, patch: LocalServerMetaPatch) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|update_server_meta', {
		serverId,
		patch,
	})

export const powerLocalServer = (serverId: string, action: 'Start' | 'Stop' | 'Restart' | 'Kill') =>
	invoke<void>('plugin:noctrinth-local-server|power', { serverId, action })

export const sendLocalServerCommandV2 = (serverId: string, text: string) =>
	invoke<void>('plugin:noctrinth-local-server|send_command_v2', { serverId, text })

export const clearLocalServerConsole = (serverId: string) =>
	invoke<void>('plugin:noctrinth-local-server|clear_console', { serverId })

export const changeLocalServerLoaderV2 = (
	serverId: string,
	loader: LocalServerLoader,
	gameVersion?: string | null,
	loaderVersion?: string | null,
	softOverride = true,
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|change_loader_v2', {
		serverId,
		loader,
		gameVersion: gameVersion ?? null,
		loaderVersion: loaderVersion ?? null,
		softOverride,
	})

export const installLocalServerModpackV2 = (
	serverId: string,
	mrpackUrl: string,
	projectId?: string | null,
	versionId?: string | null,
	softOverride = true,
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|install_modpack_v2', {
		serverId,
		mrpackUrl,
		projectId: projectId ?? null,
		versionId: versionId ?? null,
		softOverride,
	})

export const installLocalServerModpackFileV2 = (
	serverId: string,
	relativePath: string,
	filename?: string | null,
	softOverride = true,
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|install_modpack_file_v2', {
		serverId,
		relativePath,
		filename: filename ?? null,
		softOverride,
	})

export const installLocalServerModpackHostFileV2 = (
	serverId: string,
	hostPath: string,
	softOverride = true,
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|install_modpack_host_file_v2', {
		serverId,
		hostPath,
		softOverride,
	})

export const installLocalServerCurseForgeModpackV2 = (
	serverId: string,
	options: {
		playerPackPath?: string | null
		serverPackPath?: string | null
		cfProjectId?: number | null
		cfFileId?: number | null
		cfSlug?: string | null
		filename?: string | null
		softOverride?: boolean
	},
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|install_curseforge_modpack_v2', {
		serverId,
		playerPackPath: options.playerPackPath ?? null,
		serverPackPath: options.serverPackPath ?? null,
		cfProjectId: options.cfProjectId ?? null,
		cfFileId: options.cfFileId ?? null,
		cfSlug: options.cfSlug ?? null,
		filename: options.filename ?? null,
		softOverride: options.softOverride ?? true,
	})

export const checkLocalServerNetworkV2 = (serverId: string, tryMap = false) =>
	invoke<LocalServerNetworkCheck>('plugin:noctrinth-local-server|check_network_v2', {
		serverId,
		tryMap,
	})

export function listenLocalServerWs(
	handler: (envelope: LocalServerWsEnvelope) => void,
): Promise<UnlistenFn> {
	return listen<LocalServerWsEnvelope>(LOCAL_SERVER_WS_EVENT, (event) => {
		handler(event.payload)
	})
}

export function workspaceV2<T>(
	serverId: string,
	operation: { type: string } & Record<string, unknown>,
) {
	return invoke<T>('plugin:noctrinth-local-server|workspace_v2', { serverId, operation })
}

function blobToBase64(blob: Blob): Promise<string> {
	return new Promise<string>((resolve, reject) => {
		const reader = new FileReader()
		reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '')
		reader.onerror = () => reject(reader.error)
		reader.readAsDataURL(blob)
	})
}

export async function readLocalServerFileV2(serverId: string, path: string): Promise<Blob> {
	const data = await workspaceV2<string>(serverId, { type: 'read', path })
	return new Blob([Uint8Array.from(atob(data), (character) => character.charCodeAt(0))])
}

export async function writeLocalServerFileV2(
	serverId: string,
	path: string,
	blob: Blob | string,
): Promise<void> {
	const fileBlob = typeof blob === 'string' ? new Blob([blob], { type: 'text/plain' }) : blob
	if (fileBlob.size > 64 * 1024 * 1024) throw new Error('Server file exceeds the upload limit')
	const data = await blobToBase64(fileBlob)
	await workspaceV2<void>(serverId, { type: 'upload', path, data })
}

export async function setLocalServerIcon(
	serverId: string,
	image: Blob,
	config?: unknown,
): Promise<{ hash: string; config: unknown }> {
	const data = await blobToBase64(image)
	return workspaceV2<{ hash: string; config: unknown }>(serverId, {
		type: 'set_icon',
		data,
		config: config ?? null,
	})
}

export const deleteLocalServerIcon = (serverId: string) =>
	workspaceV2<void>(serverId, { type: 'delete_icon' })

export async function getLocalServerEmbeddedIcon(
	serverId: string,
	path: string,
): Promise<Blob | null> {
	const base64 = await workspaceV2<string | null>(serverId, { type: 'get_embedded_icon', path })
	if (!base64) return null
	return new Blob([Uint8Array.from(atob(base64), (character) => character.charCodeAt(0))], {
		type: 'image/png',
	})
}

export const extractLocalServerDryRun = (serverId: string, path: string, target?: string | null) =>
	workspaceV2<{ conflictingFiles: string[] }>(serverId, {
		type: 'extract_dry_run',
		path,
		target: target ?? null,
	})

export const patchLocalServerBackupOptions = (
	serverId: string,
	options: {
		splitAutomatic: number
		splitManual: number
		intervalHours?: number | null
		acknowledgeRotation: boolean
	},
) =>
	workspaceV2<LocalServerBackupOptionsResult>(serverId, {
		type: 'patch_backup_options',
		splitAutomatic: options.splitAutomatic,
		splitManual: options.splitManual,
		intervalHours: options.intervalHours ?? null,
		acknowledgeRotation: options.acknowledgeRotation,
	})

export const getLocalServerAccessV2 = (serverId: string) =>
	workspaceV2<LocalServerAccess>(serverId, { type: 'access' })

export const runLocalServerPlayerAction = (
	serverId: string,
	action: LocalServerPlayerAction,
	playerName: string,
	reason?: string | null,
) =>
	workspaceV2<void>(serverId, {
		type: 'player_action',
		action,
		playerName,
		reason: reason ?? null,
	})

export const copyLocalServerFileFromHost = (
	serverId: string,
	hostPath: string,
	destination: string,
) =>
	workspaceV2<void>(serverId, {
		type: 'copy_from_host',
		hostPath,
		destination,
	})

export const importLocalServerWorld = (serverId: string, sourceDir: string) =>
	workspaceV2<void>(serverId, {
		type: 'import_world',
		sourceDir,
	})

export const exportLocalServerClientMrpack = (serverId: string, outputPath: string) =>
	workspaceV2<void>(serverId, {
		type: 'export_client_mrpack',
		outputPath,
	})

export const openLocalServerDirectory = (directory: string) =>
	revealItemInDir(`${directory}/server.jar`)
export const openLocalServerFolder = (directory: string) => openPath(directory)
export const openLocalServerPath = (directory: string, relativePath?: string, reveal = false) => {
	const cleaned = (relativePath ?? '').replace(/^\/+/, '')
	if (!cleaned) return openPath(directory)
	const sep = directory.includes('\\') ? '\\' : '/'
	const full = `${directory.replace(/[\\/]+$/, '')}${sep}${cleaned.replace(/\//g, sep)}`
	return reveal ? revealItemInDir(full) : openPath(full)
}
