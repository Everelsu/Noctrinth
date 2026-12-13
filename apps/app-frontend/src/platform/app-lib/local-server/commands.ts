import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { openPath, revealItemInDir } from '@tauri-apps/plugin-opener'

export type LocalServerLoader = 'vanilla' | 'fabric' | 'quilt' | 'paper' | 'purpur'

export const LOCAL_SERVER_WS_EVENT = 'noctrinth:local-server-ws'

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
	memoryMib: number
	port: number
	allowNetwork: boolean
	loader: LocalServerLoader
	loaderVersion: string | null
	startupArgs: string[]
	createdAt: number
	introCompleted: boolean
	autoRestartOnCrash: boolean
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
	autoRestartOnCrash?: boolean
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
	modified: number
}

export interface LocalServerBackupMeta {
	id: string
	name: string
	createdAt: number
	sizeBytes: number
}

export type LocalServerAccessGroup = 'operators' | 'whitelist' | 'banned'
export type LocalServerAccess = Record<LocalServerAccessGroup, { uuid: string; name: string }[]>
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
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|change_loader_v2', {
		serverId,
		loader,
		gameVersion: gameVersion ?? null,
		loaderVersion: loaderVersion ?? null,
	})

export const installLocalServerModpackV2 = (
	serverId: string,
	mrpackUrl: string,
	projectId?: string | null,
	versionId?: string | null,
) =>
	invoke<LocalServerConfig>('plugin:noctrinth-local-server|install_modpack_v2', {
		serverId,
		mrpackUrl,
		projectId: projectId ?? null,
		versionId: versionId ?? null,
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
	const data = await new Promise<string>((resolve, reject) => {
		const reader = new FileReader()
		reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '')
		reader.onerror = () => reject(reader.error)
		reader.readAsDataURL(fileBlob)
	})
	await workspaceV2<void>(serverId, { type: 'upload', path, data })
}

export const getLocalServerStatus = () =>
	invoke<LocalServerStatus | null>('plugin:noctrinth-local-server|status')
export const createLocalServer = (settings: LocalServerSetup) =>
	invoke<void>('plugin:noctrinth-local-server|create', { settings })
export const startLocalServer = () => invoke<void>('plugin:noctrinth-local-server|start')
export const stopLocalServer = () => invoke<void>('plugin:noctrinth-local-server|stop')
export const sendLocalServerCommand = (text: string) =>
	invoke<void>('plugin:noctrinth-local-server|send_command', { text })
export const setLocalServerLoader = (loader: LocalServerLoader) =>
	invoke<void>('plugin:noctrinth-local-server|set_loader', { loader })
export const openLocalServerDirectory = (directory: string) =>
	revealItemInDir(`${directory}/server.jar`)
export const openLocalServerFolder = (directory: string) => openPath(directory)

function workspace<T>(operation: { type: string } & Record<string, unknown>) {
	return invoke<T>('plugin:noctrinth-local-server|workspace', { operation })
}

export const listLocalServerFiles = (path: string) =>
	workspace<LocalServerFile[]>({ type: 'list', path })
export const localServerContentPath = (datapacks: boolean) =>
	workspace<string>({ type: 'content_path', datapacks })
export const createLocalServerItem = (path: string, type: 'file' | 'directory') =>
	workspace<void>({ type: type === 'file' ? 'make_file' : 'make_directory', path })
export const moveLocalServerItem = (path: string, destination: string) =>
	workspace<void>({ type: 'rename', path, destination })
export const removeLocalServerItem = (path: string, recursive: boolean) =>
	workspace<void>({ type: 'remove', path, recursive })
export const installLocalServerContent = (files: LocalServerDownload[], datapacks: boolean) =>
	workspace<void>({ type: 'install', files, datapacks })
export const listLocalServerBackups = () => workspace<LocalServerFile[]>({ type: 'backups' })
export const createLocalServerBackup = () => workspace<void>({ type: 'backup' })
export const restoreLocalServerBackup = (id: string) => workspace<void>({ type: 'restore', id })
export const getLocalServerAccess = () => workspace<LocalServerAccess>({ type: 'access' })
export const configureLocalServer = (
	settings: Pick<LocalServerSetup, 'memoryMib' | 'port' | 'allowNetwork'>,
) => workspace<void>({ type: 'configure', ...settings })

export async function readLocalServerFile(path: string): Promise<Blob> {
	const data = await workspace<string>({ type: 'read', path })
	return new Blob([Uint8Array.from(atob(data), (character) => character.charCodeAt(0))])
}

export async function writeLocalServerFile(path: string, blob: Blob): Promise<void> {
	if (blob.size > 64 * 1024 * 1024) throw new Error('Server file exceeds the upload limit')
	const data = await new Promise<string>((resolve, reject) => {
		const reader = new FileReader()
		reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '')
		reader.onerror = () => reject(reader.error)
		reader.readAsDataURL(blob)
	})
	await workspace<void>({ type: 'upload', path, data })
}
