import {
	type Archon,
	type Kyros,
	nodeAuthState,
	type TauriModrinthClient,
	type UploadHandle,
} from '@modrinth/api-client'

import {
	changeLocalServerLoaderV2,
	checkLocalServerNetworkV2,
	clearLocalServerConsole,
	deleteLocalServer,
	getLocalServer,
	installLocalServerModpackFileV2,
	installLocalServerModpackV2,
	isLocalServerId,
	listLocalServers,
	type LocalServerBackupMeta,
	type LocalServerFile,
	type LocalServerMetaPatch,
	type LocalServerNetworkCheck,
	type LocalServerScannedAddon,
	openLocalServerFolder,
	openLocalServerPath,
	powerLocalServer,
	readLocalServerFileV2,
	updateLocalServerMeta,
	workspaceV2,
	writeLocalServerFileV2,
} from '@/platform/app-lib/local-server/commands'

import { createAddonMetadataCache } from './addon-metadata'
import { LocalAwareWebSocketClient, type WebSocketClientLike } from './local-ws-client'
import {
	LOCAL_OWNER_ID,
	makeLocalFsToken,
	mapArchonLoaderToLocal,
	parseLocalServerIdFromToken,
	toArchonAddon,
	toArchonBackupQueueItem,
	toArchonBackupV1,
	toArchonServerV0,
	toArchonServerV1,
	toKyrosDirectoryResponse,
} from './mappers'

function activeLocalServerIdFromNodeAuth(): string | null {
	const auth = nodeAuthState.getAuth?.()
	return parseLocalServerIdFromToken(auth?.token)
}

function makeResolvedUploadHandle<T>(promise: Promise<T>): UploadHandle<T> {
	return {
		promise,
		onProgress: () => undefined,
		cancel: () => undefined,
	} as unknown as UploadHandle<T>
}

function bindMethod<T extends object, K extends keyof T>(
	target: T | undefined | null,
	key: K,
): T[K] {
	const fn = target?.[key]
	if (typeof fn === 'function') {
		return fn.bind(target) as T[K]
	}
	return (async () => {
		throw new Error(`[local-hosting] Missing cloud method: ${String(key)}`)
	}) as unknown as T[K]
}

export function attachLocalHostingSupport(client: TauriModrinthClient): TauriModrinthClient {
	const rawSockets = client.archon.sockets as unknown as WebSocketClientLike & {
		getStatus?: (
			id: string,
		) => { connected: boolean; reconnecting: boolean; reconnectAttempts: number } | null
		closeSocket?: (id: string) => void
	}
	const cloudSockets = {
		connect: bindMethod(rawSockets, 'connect'),
		disconnect: bindMethod(rawSockets, 'disconnect'),
		disconnectAll: bindMethod(rawSockets, 'disconnectAll'),
		send: bindMethod(rawSockets, 'send'),
		on: bindMethod(rawSockets, 'on'),
		isConnected: rawSockets.isConnected?.bind(rawSockets),
		getConnection: rawSockets.getConnection?.bind(rawSockets),
		getStatus: rawSockets.getStatus?.bind(rawSockets),
		closeSocket: rawSockets.closeSocket?.bind(rawSockets),
	}
	const localAwareSockets = new LocalAwareWebSocketClient(cloudSockets)
	rawSockets.connect = localAwareSockets.connect.bind(localAwareSockets)
	rawSockets.disconnect = localAwareSockets.disconnect.bind(localAwareSockets)
	rawSockets.disconnectAll = localAwareSockets.disconnectAll.bind(localAwareSockets)
	rawSockets.send = localAwareSockets.send.bind(localAwareSockets)
	rawSockets.on = localAwareSockets.on.bind(localAwareSockets)
	rawSockets.isConnected = localAwareSockets.isConnected.bind(localAwareSockets)
	rawSockets.getConnection = localAwareSockets.getConnection.bind(localAwareSockets)
	rawSockets.getStatus = localAwareSockets.getStatus.bind(localAwareSockets)
	rawSockets.closeSocket = localAwareSockets.closeSocket.bind(localAwareSockets)

	const rawSync = client.archon.sync as unknown as {
		safeConnectServer?: (serverId: string, options?: unknown) => Promise<void>
		disconnect?: (serverId: string) => void
		getStatus?: (serverId: string) => unknown
	}
	if (rawSync) {
		const origSafeConnectServer = bindMethod(rawSync, 'safeConnectServer')
		const origSyncDisconnect = bindMethod(rawSync, 'disconnect')
		const origSyncGetStatus = bindMethod(rawSync, 'getStatus')
		rawSync.safeConnectServer = async (serverId: string, options?: unknown) => {
			if (isLocalServerId(serverId)) return
			return origSafeConnectServer?.(serverId, options)
		}
		rawSync.disconnect = (serverId: string) => {
			if (isLocalServerId(serverId)) return
			origSyncDisconnect?.(serverId)
		}
		rawSync.getStatus = (serverId: string) => {
			if (isLocalServerId(serverId)) {
				return {
					connected: localAwareSockets.isConnected(serverId),
					reconnecting: false,
					reconnectAttempts: 0,
				}
			}
			return origSyncGetStatus?.(serverId)
		}
	}

	const s0 = client.archon.servers_v0
	const origS0Get = bindMethod(s0, 'get')
	const origS0List = bindMethod(s0, 'list')
	const origS0FsAuth = bindMethod(s0, 'getFilesystemAuth')
	const origS0WsAuth = bindMethod(s0, 'getWebSocketAuth')
	const origS0Power = bindMethod(s0, 'power')
	const origS0UpdateName = bindMethod(s0, 'updateName')
	const origS0GetAllocations = bindMethod(s0, 'getAllocations')
	const origS0DismissNotice = bindMethod(s0, 'dismissNotice')
	const origS0ChangeSubdomain = bindMethod(s0, 'changeSubdomain')
	const origS0CheckSubdomain = bindMethod(s0, 'checkSubdomainAvailability')
	const origS0ReserveAllocation = bindMethod(s0, 'reserveAllocation')
	const origS0UpdateAllocation = bindMethod(s0, 'updateAllocation')
	const origS0DeleteAllocation = bindMethod(s0, 'deleteAllocation')

	s0.get = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS0Get(serverId)
		const status = await getLocalServer(serverId)
		return toArchonServerV0(status)
	}

	s0.list = async (options) => {
		const [cloudResult, localList] = await Promise.all([
			origS0List(options).catch(() => ({
				servers: [],
				pagination: { current_page: 1, page_size: 20, total_pages: 1, total_items: 0 },
				users: {},
			})),
			listLocalServers().catch(() => []),
		])
		const localServers = localList.map(toArchonServerV0)
		return {
			servers: [...localServers, ...cloudResult.servers],
			pagination: {
				...cloudResult.pagination,
				total_items: cloudResult.pagination.total_items + localServers.length,
			},
			users: {
				...cloudResult.users,
				[LOCAL_OWNER_ID]: { id: LOCAL_OWNER_ID, username: 'This PC', avatar_url: null },
			},
		}
	}

	s0.getFilesystemAuth = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS0FsAuth(serverId)
		return { url: 'localhost/local', token: makeLocalFsToken(serverId) }
	}

	s0.getWebSocketAuth = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS0WsAuth(serverId)
		return { url: 'ws://localhost/local', token: makeLocalFsToken(serverId) }
	}

	s0.power = async (serverId: string, action) => {
		if (!isLocalServerId(serverId)) return origS0Power(serverId, action)
		await powerLocalServer(serverId, action)
	}

	s0.updateName = async (serverId: string, name: string) => {
		if (!isLocalServerId(serverId)) return origS0UpdateName(serverId, name)
		await updateLocalServerMeta(serverId, { name })
	}

	s0.getAllocations = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS0GetAllocations(serverId)
		const status = await getLocalServer(serverId)
		return [{ port: status.config.port, name: 'Primary' }]
	}

	s0.dismissNotice = async (serverId: string, noticeId: number) => {
		if (!isLocalServerId(serverId)) return origS0DismissNotice(serverId, noticeId)
	}

	s0.changeSubdomain = async (serverId: string, subdomain: string) => {
		if (!isLocalServerId(serverId)) return origS0ChangeSubdomain(serverId, subdomain)
	}

	s0.checkSubdomainAvailability = async (subdomain: string) => {
		if (subdomain.includes('.') || subdomain === 'localhost') {
			return { available: true }
		}
		return origS0CheckSubdomain(subdomain)
	}

	s0.reserveAllocation = async (serverId: string, name?: string) => {
		if (!isLocalServerId(serverId)) return origS0ReserveAllocation(serverId, name)
		const status = await getLocalServer(serverId)
		return { port: status.config.port, name: name ?? 'Primary' }
	}

	s0.updateAllocation = async (serverId: string, port: number, name: string) => {
		if (!isLocalServerId(serverId)) return origS0UpdateAllocation(serverId, port, name)
	}

	s0.deleteAllocation = async (serverId: string, port: number) => {
		if (!isLocalServerId(serverId)) return origS0DeleteAllocation(serverId, port)
	}

	const localHelper = s0 as unknown as {
		deleteLocal?: (serverId: string) => Promise<void>
		openLocalFolder?: (serverId: string) => Promise<void>
		openLocalPath?: (serverId: string, relativePath?: string, reveal?: boolean) => Promise<void>
		getLocalConfig?: (serverId: string) => Promise<{
			directory: string
			memoryMib: number
			maxMemoryMib: number
			port: number
			allowNetwork: boolean
			upnpEnabled: boolean
			javaMajor: number
			lanIp: string | null
			running: boolean
		}>
		updateLocalConfig?: (serverId: string, patch: LocalServerMetaPatch) => Promise<void>
		checkLocalNetwork?: (serverId: string, tryMap?: boolean) => Promise<LocalServerNetworkCheck>
	}

	localHelper.deleteLocal = async (serverId: string) => {
		if (!isLocalServerId(serverId)) {
			throw new Error('Only local servers can be deleted from the desktop app')
		}
		localAwareSockets.disconnect(serverId)
		await deleteLocalServer(serverId)
	}

	localHelper.openLocalFolder = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return
		const status = await getLocalServer(serverId)
		await openLocalServerFolder(status.directory)
	}

	localHelper.openLocalPath = async (serverId: string, relativePath?: string, reveal = false) => {
		if (!isLocalServerId(serverId)) return
		const status = await getLocalServer(serverId)
		await openLocalServerPath(status.directory, relativePath, reveal)
	}

	localHelper.getLocalConfig = async (serverId: string) => {
		const status = await getLocalServer(serverId)
		return {
			directory: status.directory,
			memoryMib: status.config.memoryMib,
			maxMemoryMib: status.maxMemoryMib,
			port: status.config.port,
			allowNetwork: status.config.allowNetwork,
			upnpEnabled: Boolean(status.config.upnpEnabled),
			javaMajor: status.config.javaMajor,
			lanIp: status.lanIp,
			running: status.running,
		}
	}

	localHelper.updateLocalConfig = async (serverId: string, patch: LocalServerMetaPatch) => {
		if (!isLocalServerId(serverId)) return
		await updateLocalServerMeta(serverId, patch)
	}

	localHelper.checkLocalNetwork = async (serverId: string, tryMap = false) => {
		return checkLocalServerNetworkV2(serverId, tryMap)
	}

	const s1 = client.archon.servers_v1
	const origS1List = bindMethod(s1, 'list')
	const origS1Get = bindMethod(s1, 'get')
	const origS1EndIntro = bindMethod(s1, 'endIntro')
	const origS1PatchServer = bindMethod(s1, 'patchServer')
	const origS1PatchWorld = bindMethod(s1, 'patchWorld')
	const origS1ResetToOnboarding = bindMethod(s1, 'resetToOnboarding')
	const origS1RollSftp = bindMethod(s1, 'rollSftp')
	const origS1SelectWorldDownload = bindMethod(s1, 'selectWorldDownload')

	s1.list = async () => {
		const [cloudServers, localSummaries] = await Promise.all([
			origS1List().catch(() => [] as Archon.Servers.v1.ServerFull[]),
			listLocalServers().catch(() => []),
		])
		return [...localSummaries.map((item) => toArchonServerV1(item)), ...cloudServers]
	}

	s1.get = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS1Get(serverId)
		const [status, backups] = await Promise.all([
			getLocalServer(serverId),
			workspaceV2<LocalServerBackupMeta[]>(serverId, { type: 'backups' }).catch(() => []),
		])
		return toArchonServerV1(status, backups)
	}

	s1.endIntro = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS1EndIntro(serverId)
		await updateLocalServerMeta(serverId, { introCompleted: true })
	}

	s1.patchServer = async (serverId: string, body) => {
		if (!isLocalServerId(serverId)) return origS1PatchServer(serverId, body)
		if (body.auto_restart_on_crash !== undefined) {
			await updateLocalServerMeta(serverId, { autoRestartOnCrash: body.auto_restart_on_crash })
		}
	}

	s1.patchWorld = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origS1PatchWorld(serverId, worldId, body)
		if (body.name) {
			await updateLocalServerMeta(serverId, { name: body.name })
		}
	}

	s1.resetToOnboarding = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS1ResetToOnboarding(serverId)
		await updateLocalServerMeta(serverId, { introCompleted: false, clearModpack: true })
	}

	s1.rollSftp = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origS1RollSftp(serverId)
		return { password: '' }
	}

	s1.selectWorldDownload = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origS1SelectWorldDownload(serverId, worldId, body)
	}

	const actionsV1 = client.archon.actions_v1
	const origActionsList = bindMethod(actionsV1, 'list')
	const origActionsClear = bindMethod(actionsV1, 'clear')

	actionsV1.list = async (serverId: string, options) => {
		if (!isLocalServerId(serverId)) return origActionsList(serverId, options)
		return { actions: [], users: {} }
	}

	actionsV1.clear = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origActionsClear(serverId)
	}

	const iconsV1 = client.archon.icons_v1
	const origIconGet = bindMethod(iconsV1, 'get')
	const origIconGetMeta = bindMethod(iconsV1, 'getMetadata')
	const origIconSet = bindMethod(iconsV1, 'set')
	const origIconSetGenerated = bindMethod(iconsV1, 'setGenerated')
	const origIconDelete = bindMethod(iconsV1, 'delete')

	iconsV1.get = async (serverId: string, original) => {
		if (!isLocalServerId(serverId)) return origIconGet(serverId, original)
		return await readLocalServerFileV2(serverId, 'server-icon.png')
	}

	iconsV1.getMetadata = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origIconGetMeta(serverId)
		const entry = await workspaceV2<LocalServerFile | null>(serverId, {
			type: 'stat',
			path: 'server-icon.png',
		}).catch(() => null)
		if (!entry) {
			const error = new Error('Local server has no custom icon') as Error & { statusCode?: number }
			error.statusCode = 404
			throw error
		}
		return { hash: String(entry.modified), config: null }
	}

	iconsV1.set = async (serverId: string, image: Blob) => {
		if (!isLocalServerId(serverId)) return origIconSet(serverId, image)
		await writeLocalServerFileV2(serverId, 'server-icon.png', image)
		return { hash: String(Date.now()), config: null }
	}

	iconsV1.setGenerated = async (serverId: string, image: Blob, config) => {
		if (!isLocalServerId(serverId)) return origIconSetGenerated(serverId, image, config)
		await writeLocalServerFileV2(serverId, 'server-icon.png', image)
		return { hash: String(Date.now()), config }
	}

	iconsV1.delete = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origIconDelete(serverId)
		await workspaceV2<void>(serverId, {
			type: 'remove',
			path: 'server-icon.png',
			recursive: false,
		}).catch(() => undefined)
	}

	const propsV1 = client.archon.properties_v1
	const origGetProps = bindMethod(propsV1, 'getProperties')
	const origPatchProps = bindMethod(propsV1, 'patchProperties')

	propsV1.getProperties = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origGetProps(serverId, worldId)
		const raw = await workspaceV2<Record<string, string>>(serverId, { type: 'read_properties' })
		return { known: raw as unknown as Archon.Content.v1.PropertiesFields['known'], custom: {} }
	}

	propsV1.patchProperties = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origPatchProps(serverId, worldId, body)
		const merged: Record<string, string> = {}
		if (body.known) {
			for (const [k, v] of Object.entries(body.known)) {
				if (v !== undefined && v !== null) merged[k] = String(v)
			}
		}
		if (body.custom) {
			for (const [k, v] of Object.entries(body.custom)) {
				if (v !== undefined && v !== null) merged[k] = String(v)
			}
		}
		await workspaceV2<void>(serverId, { type: 'write_properties', properties: merged })
		const raw = await workspaceV2<Record<string, string>>(serverId, { type: 'read_properties' })
		return { known: raw as unknown as Archon.Content.v1.PropertiesFields['known'], custom: {} }
	}

	const optionsV1 = client.archon.options_v1
	const origGetStartup = bindMethod(optionsV1, 'getStartup')
	const origPatchStartup = bindMethod(optionsV1, 'patchStartup')

	optionsV1.getStartup = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origGetStartup(serverId, worldId)
		const status = await getLocalServer(serverId)
		return {
			java_version: status.config.javaMajor,
			jre_vendor: null,
			original_invocation: null,
			startup_command: status.config.startupArgs.join(' ') || null,
		}
	}

	optionsV1.patchStartup = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origPatchStartup(serverId, worldId, body)
		const patch: LocalServerMetaPatch = {}
		if (typeof body.startup_command === 'string') {
			patch.startupArgs = body.startup_command
				.split(/\s+/)
				.map((s) => s.trim())
				.filter(Boolean)
		}
		if (typeof body.java_version === 'number') {
			patch.javaMajor = body.java_version
		}
		await updateLocalServerMeta(serverId, patch)
	}

	const backupsV1 = client.archon.backups_v1
	const origBackupsList = bindMethod(backupsV1, 'list')
	const origBackupsCreate = bindMethod(backupsV1, 'create')
	const origBackupsRestore = bindMethod(backupsV1, 'restore')
	const origBackupsDelete = bindMethod(backupsV1, 'delete')
	const origBackupsRename = bindMethod(backupsV1, 'rename')

	backupsV1.list = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origBackupsList(serverId, worldId)
		const list = await workspaceV2<LocalServerBackupMeta[]>(serverId, { type: 'backups' })
		return list.map(toArchonBackupV1)
	}

	backupsV1.create = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origBackupsCreate(serverId, worldId, request)
		const created = await workspaceV2<LocalServerBackupMeta>(serverId, {
			type: 'backup',
			name: request?.name ?? null,
		})
		return { id: created.id }
	}

	backupsV1.restore = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBackupsRestore(serverId, worldId, backupId)
		await workspaceV2<void>(serverId, { type: 'restore', id: backupId })
	}

	backupsV1.delete = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBackupsDelete(serverId, worldId, backupId)
		await workspaceV2<void>(serverId, { type: 'delete_backup', id: backupId })
	}

	backupsV1.rename = async (serverId: string, worldId: string, backupId: string, body) => {
		if (!isLocalServerId(serverId)) return origBackupsRename(serverId, worldId, backupId, body)
		await workspaceV2<LocalServerBackupMeta>(serverId, {
			type: 'rename_backup',
			id: backupId,
			name: body.name,
		})
	}

	const bq = client.archon.backups_queue_v1
	const origBqList = bindMethod(bq, 'list')
	const origBqListWithOptions = bindMethod(bq, 'listWithOptions')
	const origBqCreate = bindMethod(bq, 'create')
	const origBqDelete = bindMethod(bq, 'delete')
	const origBqDeleteMany = bindMethod(bq, 'deleteMany')
	const origBqRestore = bindMethod(bq, 'restore')
	const origBqAckCreate = bindMethod(bq, 'ackCreate')
	const origBqAckRestore = bindMethod(bq, 'ackRestore')
	const origBqCancelCreate = bindMethod(bq, 'cancelCreate')
	const origBqCancelRestore = bindMethod(bq, 'cancelRestore')
	const origBqPatchOptions = bindMethod(bq, 'patchOptions')
	const origBqRetry = bindMethod(bq, 'retry')
	const origBqUndelete = bindMethod(bq, 'undelete')

	bq.list = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origBqList(serverId, worldId)
		const list = await workspaceV2<LocalServerBackupMeta[]>(serverId, { type: 'backups' })
		return {
			active_operations: [],
			backups: list.map(toArchonBackupQueueItem),
		}
	}

	bq.listWithOptions = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origBqListWithOptions(serverId, worldId)
		const list = await workspaceV2<LocalServerBackupMeta[]>(serverId, { type: 'backups' })
		return {
			active_operations: [],
			backups: list.map(toArchonBackupQueueItem),
			options: { split_automatic: 0, split_manual: 25, limit: 25, interval: 0 },
			next_auto_backup_at: null,
			manual_count: list.length,
		}
	}

	bq.create = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origBqCreate(serverId, worldId, request)
		const created = await workspaceV2<LocalServerBackupMeta>(serverId, {
			type: 'backup',
			name: request?.name ?? null,
		})
		return { id: created.id }
	}

	bq.delete = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqDelete(serverId, worldId, backupId)
		await workspaceV2<void>(serverId, { type: 'delete_backup', id: backupId })
	}

	bq.deleteMany = async (serverId: string, worldId: string, backupIds: string[]) => {
		if (!isLocalServerId(serverId)) return origBqDeleteMany(serverId, worldId, backupIds)
		for (const id of backupIds) {
			await workspaceV2<void>(serverId, { type: 'delete_backup', id })
		}
	}

	bq.restore = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqRestore(serverId, worldId, backupId)
		await workspaceV2<void>(serverId, { type: 'restore', id: backupId })
	}

	bq.ackCreate = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqAckCreate(serverId, worldId, backupId)
	}

	bq.ackRestore = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqAckRestore(serverId, worldId, backupId)
	}

	bq.cancelCreate = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqCancelCreate(serverId, worldId, backupId)
	}

	bq.cancelRestore = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqCancelRestore(serverId, worldId, backupId)
	}

	bq.patchOptions = async (serverId: string, worldId: string, options) => {
		if (!isLocalServerId(serverId)) return origBqPatchOptions(serverId, worldId, options)
	}

	bq.retry = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqRetry(serverId, worldId, backupId)
	}

	bq.undelete = async (serverId: string, worldId: string, backupId: string) => {
		if (!isLocalServerId(serverId)) return origBqUndelete(serverId, worldId, backupId)
	}

	const contentV1 = client.archon.content_v1
	const addonMetadata = createAddonMetadataCache(client)
	const origGetAddons = bindMethod(contentV1, 'getAddons')
	const origAddAddon = bindMethod(contentV1, 'addAddon')
	const origAddAddons = bindMethod(contentV1, 'addAddons')
	const origDeleteAddon = bindMethod(contentV1, 'deleteAddon')
	const origDeleteAddons = bindMethod(contentV1, 'deleteAddons')
	const origDisableAddon = bindMethod(contentV1, 'disableAddon')
	const origDisableAddons = bindMethod(contentV1, 'disableAddons')
	const origEnableAddon = bindMethod(contentV1, 'enableAddon')
	const origEnableAddons = bindMethod(contentV1, 'enableAddons')
	const origSetEnabledServer = bindMethod(contentV1, 'setAddonEnabledServer')
	const origSetEnabledPlayer = bindMethod(contentV1, 'setAddonEnabledPlayer')
	const origSetSideToggleLocked = bindMethod(contentV1, 'setAddonSideToggleLocked')
	const origCompleteSideReview = bindMethod(contentV1, 'completeSideTypeReview')
	const origInstallContent = bindMethod(contentV1, 'installContent')
	const origRepair = bindMethod(contentV1, 'repair')
	const origUnlinkModpack = bindMethod(contentV1, 'unlinkModpack')
	const origUpdateAddon = bindMethod(contentV1, 'updateAddon')
	const origUpdateAddons = bindMethod(contentV1, 'updateAddons')
	const origGetShareableFiles = bindMethod(contentV1, 'getShareableFiles')
	const origGetShareDiff = bindMethod(contentV1, 'getShareDiff')
	const origShare = bindMethod(contentV1, 'share')
	const origUnshare = bindMethod(contentV1, 'unshare')
	const origRestoreClientFiles = bindMethod(contentV1, 'restoreClientFiles')

	async function resolveLocalAddonPath(
		serverId: string,
		request: { filename?: string; kind?: string },
	): Promise<string> {
		const filename = request.filename ?? ''
		const folder = await workspaceV2<string>(serverId, {
			type: 'content_path',
			datapacks: request.kind === 'datapack',
		})
		return `${folder}/${filename}`
	}

	contentV1.getAddons = async (serverId: string, worldId: string, options) => {
		if (!isLocalServerId(serverId)) return origGetAddons(serverId, worldId, options)
		const [status, scanned] = await Promise.all([
			getLocalServer(serverId),
			workspaceV2<LocalServerScannedAddon[]>(serverId, { type: 'scan_addons' }).catch(() => []),
		])

		const metaByHash = await addonMetadata(scanned.map((item) => item.sha512))

		let modpack: Archon.Content.v1.ModpackFields | null = null
		if (status.config.modpackProjectId && status.config.modpackVersionId) {
			const [proj, ver] = await Promise.all([
				client.labrinth.projects_v2.get(status.config.modpackProjectId).catch(() => null),
				client.labrinth.versions_v2.getVersion(status.config.modpackVersionId).catch(() => null),
			])
			modpack = {
				spec: {
					platform: 'modrinth',
					project_id: status.config.modpackProjectId,
					version_id: status.config.modpackVersionId,
				},
				title: proj?.title ?? status.config.name,
				icon_url: proj?.icon_url ?? null,
				version_number: ver?.version_number ?? null,
				date_published: ver?.date_published ?? null,
			} as unknown as Archon.Content.v1.ModpackFields
		}

		return {
			modloader: status.config.loader,
			modloader_version: status.config.loaderVersion,
			game_version: status.config.version,
			update_channel: 'release',
			modpack,
			files_need_side_type_review: 0,
			addons: scanned.map((item) => toArchonAddon(item, metaByHash.get(item.sha512))),
		}
	}

	contentV1.addAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origAddAddon(serverId, worldId, request)
		const status = await getLocalServer(serverId)
		const version = request.version_id
			? await client.labrinth.versions_v2.getVersion(request.version_id)
			: (
					await client.labrinth.versions_v2.getProjectVersions(request.project_id, {
						loaders: [status.config.loader],
						game_versions: [status.config.version],
					})
				)[0]
		if (!version) throw new Error('No compatible version found for this local server')
		const primary = version.files.find((f) => f.primary) ?? version.files[0]
		if (!primary) throw new Error('Selected Modrinth version has no downloadable files')
		await workspaceV2<void>(serverId, {
			type: 'install',
			datapacks: request.kind === 'datapack',
			files: [{ name: primary.filename, url: primary.url, sha1: primary.hashes.sha1 ?? '' }],
		})
	}

	contentV1.addAddons = async (serverId: string, worldId: string, addons) => {
		if (!isLocalServerId(serverId)) return origAddAddons(serverId, worldId, addons)
		for (const addon of addons) {
			await contentV1.addAddon(serverId, worldId, addon)
		}
	}

	contentV1.deleteAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origDeleteAddon(serverId, worldId, request)
		const path = await resolveLocalAddonPath(serverId, request)
		await workspaceV2<void>(serverId, { type: 'remove', path, recursive: false })
	}

	contentV1.deleteAddons = async (serverId: string, worldId: string, items) => {
		if (!isLocalServerId(serverId)) return origDeleteAddons(serverId, worldId, items)
		for (const item of items) {
			await contentV1.deleteAddon(serverId, worldId, item)
		}
	}

	contentV1.disableAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origDisableAddon(serverId, worldId, request)
		const path = await resolveLocalAddonPath(serverId, request)
		await workspaceV2<string>(serverId, { type: 'toggle_addon', path, enabled: false })
	}

	contentV1.disableAddons = async (serverId: string, worldId: string, items) => {
		if (!isLocalServerId(serverId)) return origDisableAddons(serverId, worldId, items)
		for (const item of items) {
			await contentV1.disableAddon(serverId, worldId, item)
		}
	}

	contentV1.enableAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origEnableAddon(serverId, worldId, request)
		const path = await resolveLocalAddonPath(serverId, request)
		await workspaceV2<string>(serverId, { type: 'toggle_addon', path, enabled: true })
	}

	contentV1.enableAddons = async (serverId: string, worldId: string, items) => {
		if (!isLocalServerId(serverId)) return origEnableAddons(serverId, worldId, items)
		for (const item of items) {
			await contentV1.enableAddon(serverId, worldId, item)
		}
	}

	contentV1.setAddonEnabledServer = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origSetEnabledServer(serverId, worldId, request)
		const path = await resolveLocalAddonPath(serverId, request)
		await workspaceV2<string>(serverId, {
			type: 'toggle_addon',
			path,
			enabled: request.enabled,
		})
	}

	contentV1.setAddonEnabledPlayer = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origSetEnabledPlayer(serverId, worldId, request)
	}

	contentV1.setAddonSideToggleLocked = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origSetSideToggleLocked(serverId, worldId, request)
	}

	contentV1.completeSideTypeReview = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origCompleteSideReview(serverId, worldId, request)
	}

	contentV1.unlinkModpack = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origUnlinkModpack(serverId, worldId)
		await updateLocalServerMeta(serverId, { clearModpack: true })
	}

	contentV1.repair = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origRepair(serverId, worldId)
		const status = await getLocalServer(serverId)
		if (status.config.modpackVersionId) {
			const ver = await client.labrinth.versions_v2.getVersion(status.config.modpackVersionId)
			const primary =
				ver.files.find((f) => f.filename.endsWith('.mrpack') && f.primary) ??
				ver.files.find((f) => f.filename.endsWith('.mrpack')) ??
				ver.files[0]
			if (primary?.url) {
				await installLocalServerModpackV2(
					serverId,
					primary.url,
					status.config.modpackProjectId ?? '',
					status.config.modpackVersionId,
				)
				return
			}
		}
		await changeLocalServerLoaderV2(
			serverId,
			status.config.loader,
			status.config.version,
			status.config.loaderVersion,
		)
	}

	contentV1.updateAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origUpdateAddon(serverId, worldId, request)
		const req = request as unknown as {
			filename?: string
			kind?: string
			version_id?: string
			project_id?: string
		}
		if (!req.version_id) return
		const version = await client.labrinth.versions_v2.getVersion(req.version_id)
		const primary = version.files.find((f) => f.primary) ?? version.files[0]
		if (!primary) throw new Error('Selected Modrinth version has no downloadable files')
		if (req.filename) {
			const oldPath = await resolveLocalAddonPath(serverId, req)
			await workspaceV2<void>(serverId, {
				type: 'remove',
				path: oldPath,
				recursive: false,
			}).catch(() => undefined)
		}
		await workspaceV2<void>(serverId, {
			type: 'install',
			datapacks: req.kind === 'datapack',
			files: [{ name: primary.filename, url: primary.url, sha1: primary.hashes.sha1 ?? '' }],
		})
	}

	contentV1.updateAddons = async (serverId: string, worldId: string, addons) => {
		if (!isLocalServerId(serverId)) return origUpdateAddons(serverId, worldId, addons)
		for (const addon of addons) {
			await contentV1.updateAddon(serverId, worldId, addon)
		}
	}

	contentV1.getShareableFiles = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origGetShareableFiles(serverId, worldId)
		return { files: [] } as unknown as Archon.Content.v1.ShareableFilesResponse
	}

	contentV1.getShareDiff = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origGetShareDiff(serverId, worldId)
		return {
			added: [],
			removed: [],
			updated: [],
			config_files: [],
		} as unknown as Archon.Content.v1.SharedInstancePublishDiff
	}

	contentV1.share = async (serverId: string, worldId: string, configPaths, options) => {
		if (!isLocalServerId(serverId)) return origShare(serverId, worldId, configPaths, options)
		throw new Error('Publishing shared instances is only available on Modrinth Hosting servers')
	}

	contentV1.unshare = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origUnshare(serverId, worldId)
	}

	contentV1.restoreClientFiles = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origRestoreClientFiles(serverId, worldId)
		return { restored: [] } as unknown as Archon.Content.v1.RestoreClientFilesResponse
	}

	contentV1.installContent = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origInstallContent(serverId, worldId, request)
		const req = request as unknown as {
			content_variant?: string
			spec?: {
				platform?: string
				project_id?: string
				version_id?: string
			}
			loader?: string
			version?: string
			loader_version?: string
			game_version?: string
			properties?: Archon.Content.v1.PatchPropertiesFields
		}

		await updateLocalServerMeta(serverId, { introCompleted: true })

		if (req.content_variant === 'modpack' && req.spec?.version_id) {
			const projectId = req.spec.project_id ?? ''
			const versionId = req.spec.version_id
			localAwareSockets.emitLocal(serverId, {
				event: 'install-progress',
				items: [
					{
						world_id: worldId,
						id: 'local-modpack-install',
						key: {
							type: 'modrinth_modpack',
							project_id: projectId,
							version_id: versionId,
						},
						progress: 0.05,
						error: null,
					},
				],
			})

			void (async () => {
				try {
					const ver = await client.labrinth.versions_v2.getVersion(versionId)
					const primary =
						ver.files.find((f) => f.filename.endsWith('.mrpack') && f.primary) ??
						ver.files.find((f) => f.filename.endsWith('.mrpack')) ??
						ver.files[0]
					if (!primary?.url) {
						throw new Error('Selected modpack version has no downloadable .mrpack file')
					}
					await installLocalServerModpackV2(serverId, primary.url, projectId, versionId)
					if (req.properties) {
						await propsV1.patchProperties(serverId, worldId, req.properties)
					}
					localAwareSockets.emitLocal(serverId, {
						event: 'install-progress',
						items: [],
					})
					localAwareSockets.emitLocal(serverId, {
						event: 'installation-result',
						result: 'ok',
					})
				} catch (error) {
					localAwareSockets.emitLocal(serverId, {
						event: 'install-progress',
						items: [],
					})
					localAwareSockets.emitLocal(serverId, {
						event: 'installation-result',
						result: 'err',
						reason: error instanceof Error ? error.message : String(error),
					})
				}
			})()
			return
		}

		const platform = (req.loader ? mapArchonLoaderToLocal(req.loader) : 'vanilla') as Extract<
			Archon.Websocket.v0.InstallProgressKey,
			{ type: 'platform' }
		>['platform']

		localAwareSockets.emitLocal(serverId, {
			event: 'install-progress',
			items: [
				{
					world_id: worldId,
					id: 'local-platform-install',
					key: {
						type: 'platform',
						platform,
						platform_version: req.version || req.loader_version || '',
						game_version: req.game_version ?? '',
					},
					progress: 0.05,
					error: null,
				},
			],
		})

		void (async () => {
			try {
				if (req.loader) {
					await changeLocalServerLoaderV2(
						serverId,
						mapArchonLoaderToLocal(req.loader),
						req.game_version ?? null,
						req.version || req.loader_version || null,
					)
				}
				if (req.properties) {
					await propsV1.patchProperties(serverId, worldId, req.properties)
				}
				localAwareSockets.emitLocal(serverId, {
					event: 'install-progress',
					items: [],
				})
				localAwareSockets.emitLocal(serverId, {
					event: 'installation-result',
					result: 'ok',
				})
			} catch (error) {
				localAwareSockets.emitLocal(serverId, {
					event: 'install-progress',
					items: [],
				})
				localAwareSockets.emitLocal(serverId, {
					event: 'installation-result',
					result: 'err',
					reason: error instanceof Error ? error.message : String(error),
				})
			}
		})()
	}

	const serverUsers = client.archon.server_users_v1
	const origListUsers = bindMethod(serverUsers, 'list')
	const origAddUser = bindMethod(serverUsers, 'add')
	const origDeleteUser = bindMethod(serverUsers, 'delete')
	const origReinviteUser = bindMethod(serverUsers, 'reinvite')
	const origUpdateUser = bindMethod(serverUsers, 'update')
	serverUsers.list = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origListUsers(serverId)
		return []
	}
	serverUsers.add = async (serverId: string, body) => {
		if (!isLocalServerId(serverId)) return origAddUser(serverId, body)
		throw new Error('Server user invites are only available on Modrinth Hosting servers')
	}
	serverUsers.delete = async (serverId: string, userId: string) => {
		if (!isLocalServerId(serverId)) return origDeleteUser(serverId, userId)
	}
	serverUsers.reinvite = async (serverId: string, userId: string) => {
		if (!isLocalServerId(serverId)) return origReinviteUser(serverId, userId)
	}
	serverUsers.update = async (serverId: string, userId: string, body) => {
		if (!isLocalServerId(serverId)) return origUpdateUser(serverId, userId, body)
	}

	const f0 = client.kyros.files_v0
	const origListDir = bindMethod(f0, 'listDirectory')
	const origCreateFile = bindMethod(f0, 'createFileOrFolder')
	const origDownloadFile = bindMethod(f0, 'downloadFile')
	const origUploadFile = bindMethod(f0, 'uploadFile')
	const origUpdateFile = bindMethod(f0, 'updateFile')
	const origRenameFile = bindMethod(f0, 'renameFileOrFolder')
	const origMoveFile = bindMethod(f0, 'moveFileOrFolder')
	const origDeleteFile = bindMethod(f0, 'deleteFileOrFolder')
	const origExtractFile = bindMethod(f0, 'extractFile')
	const origModifyOperation = bindMethod(f0, 'modifyOperation')

	f0.listDirectory = async (path: string, page = 1, pageSize = 100) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origListDir(path, page, pageSize)
		const items = await workspaceV2<LocalServerFile[]>(localId, { type: 'list', path })
		return toKyrosDirectoryResponse(items, page, pageSize)
	}

	f0.createFileOrFolder = async (path: string, type: 'file' | 'directory') => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origCreateFile(path, type)
		await workspaceV2<void>(localId, {
			type: type === 'file' ? 'make_file' : 'make_directory',
			path,
		})
	}

	f0.downloadFile = async (path: string) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origDownloadFile(path)
		return readLocalServerFileV2(localId, path)
	}

	f0.uploadFile = (path: string, file: File | Blob, options) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origUploadFile(path, file, options)
		return makeResolvedUploadHandle(writeLocalServerFileV2(localId, path, file))
	}

	f0.updateFile = async (path: string, content: string | Blob) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origUpdateFile(path, content)
		await writeLocalServerFileV2(localId, path, content)
	}

	f0.renameFileOrFolder = async (path: string, newName: string) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origRenameFile(path, newName)
		const parent = path.slice(0, path.lastIndexOf('/'))
		const destination = `${parent}/${newName}`.replace(/\/+/g, '/')
		await workspaceV2<void>(localId, { type: 'rename', path, destination })
	}

	f0.moveFileOrFolder = async (source: string, destination: string) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origMoveFile(source, destination)
		await workspaceV2<void>(localId, { type: 'rename', path: source, destination })
	}

	f0.deleteFileOrFolder = async (path: string, recursive: boolean) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origDeleteFile(path, recursive)
		await workspaceV2<void>(localId, { type: 'remove', path, recursive })
	}

	f0.extractFile = async (path: string, override = false, dry = false, target?: string) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origExtractFile(path, override, dry, target)
		if (!dry) {
			await workspaceV2<void>(localId, {
				type: 'extract',
				path,
				target: target ?? null,
				override,
			})
		}
		return { modpack_name: null, conflicting_files: [] }
	}

	f0.modifyOperation = async (opId: string, action) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origModifyOperation(opId, action)
	}

	const f1 = client.kyros.files_v1
	const origStat = bindMethod(f1, 'stat')
	const origCreateZip = bindMethod(f1, 'createZip')

	f1.stat = async (worldId: string, data: Kyros.Files.v1.FileStatRequest) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origStat(worldId, data)
		const entry = await workspaceV2<LocalServerFile | null>(localId, {
			type: 'stat',
			path: data.path,
		})
		if (!entry) throw new Error(`Path not found: ${data.path}`)
		return {
			name: entry.name,
			full_path: entry.path,
			size_bytes: entry.size ?? 0,
			type: entry.type === 'directory' ? 'directory' : 'regular',
			mtime: new Date(entry.modified * 1000).toISOString(),
			ctime: new Date(entry.created * 1000).toISOString(),
		}
	}

	f1.createZip = async (worldId: string, data, onProgress) => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origCreateZip(worldId, data, onProgress)
		const paths =
			data.target_type === 'Directory'
				? [data.path]
				: data.include.map((name) => `${data.parent.replace(/\/$/, '')}/${name}`)
		const target =
			data.target_type === 'Directory' ? `${data.path.replace(/\/$/, '')}.zip` : data.target
		await workspaceV2<void>(localId, { type: 'create_zip', paths, target })
		onProgress?.({ progress: 1, done: true })
	}

	const logsV1 = client.kyros.logs_v1
	const origClearLogs = bindMethod(logsV1, 'clear')
	logsV1.clear = async () => {
		const localId = activeLocalServerIdFromNodeAuth()
		if (!localId) return origClearLogs()
		await clearLocalServerConsole(localId)
	}

	const kyrosContent = client.kyros.content_v1
	if (kyrosContent) {
		const origGetEmbeddedIcon = bindMethod(kyrosContent, 'getEmbeddedAddonIcon')
		const origUploadModpackFile = bindMethod(kyrosContent, 'uploadModpackFile')

		kyrosContent.getEmbeddedAddonIcon = async (worldId: string, kind, filename) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origGetEmbeddedIcon(worldId, kind, filename)
			return null as unknown as Awaited<ReturnType<typeof origGetEmbeddedIcon>>
		}

		kyrosContent.uploadModpackFile = (worldId, file, properties, options) => {
			const localId =
				(options?.auth ? parseLocalServerIdFromToken(options.auth.token) : null) ??
				activeLocalServerIdFromNodeAuth()
			if (!localId) return origUploadModpackFile(worldId, file, properties, options)

			const stagingPath = '/.noctrinth-upload.mrpack'
			const promise = (async (): Promise<Kyros.Content.v1.UploadModpackFileResponse> => {
				if (file) {
					await writeLocalServerFileV2(localId, stagingPath, file)
					options?.onProgress?.({ loaded: file.size, total: file.size, progress: 1 })
				}
				localAwareSockets.emitLocal(localId, {
					event: 'install-progress',
					items: [
						{
							world_id: worldId,
							id: 'local-modpack-install',
							key: {
								type: 'modrinth_modpack',
								project_id: '',
								version_id: '',
							},
							progress: 0.05,
							error: null,
						},
					],
				})
				void (async () => {
					try {
						await installLocalServerModpackFileV2(localId, stagingPath)
						if (properties) {
							await propsV1.patchProperties(localId, worldId, properties)
						}
						localAwareSockets.emitLocal(localId, { event: 'install-progress', items: [] })
						localAwareSockets.emitLocal(localId, { event: 'installation-result', result: 'ok' })
					} catch (error) {
						localAwareSockets.emitLocal(localId, { event: 'install-progress', items: [] })
						localAwareSockets.emitLocal(localId, {
							event: 'installation-result',
							result: 'err',
							reason: error instanceof Error ? error.message : String(error),
						})
					}
				})()
				return { backup_id: null }
			})()

			return makeResolvedUploadHandle(promise)
		}
	}

	const uploadSessions = client.kyros.upload_sessions_v1
	if (uploadSessions) {
		const origCreateSession = bindMethod(uploadSessions, 'create')
		const origGetSession = bindMethod(uploadSessions, 'get')
		const origUploadSessionFiles = bindMethod(uploadSessions, 'uploadFiles')
		const origFinalizeSession = bindMethod(uploadSessions, 'finalize')
		const origCancelSession = bindMethod(uploadSessions, 'cancel')

		uploadSessions.create = async (scope, worldId) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origCreateSession(scope, worldId)
			return {
				upload_id: `local-upload-${Date.now()}`,
				status: 'open',
				files: [],
			} as unknown as Kyros.UploadSessions.v1.UploadSessionResponse
		}

		uploadSessions.get = async (scope, worldId) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origGetSession(scope, worldId)
			return { session: null } as unknown as Kyros.UploadSessions.v1.GetUploadSessionResponse
		}

		uploadSessions.uploadFiles = (scope, worldId, uploadId, files, options) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origUploadSessionFiles(scope, worldId, uploadId, files, options)
			const promise = (async () => {
				const folder =
					scope === 'addons'
						? await workspaceV2<string>(localId, { type: 'content_path', datapacks: false })
						: ''
				let completed = 0
				for (const item of files) {
					const targetPath = folder ? `${folder}/${item.filename}` : item.filename
					await writeLocalServerFileV2(localId, targetPath, item.file)
					completed += 1
					options?.onProgress?.({
						loaded: completed,
						total: files.length,
						progress: files.length > 0 ? completed / files.length : 1,
					})
				}
				return {
					upload_id: uploadId,
					status: 'open',
					files: files.map((f) => ({ filename: f.filename })),
				} as unknown as Kyros.UploadSessions.v1.UploadSessionResponse
			})()
			return makeResolvedUploadHandle(promise)
		}

		uploadSessions.finalize = async (scope, worldId, uploadId) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origFinalizeSession(scope, worldId, uploadId)
			return {
				upload_id: uploadId,
				status: 'completed',
				files: [],
			} as unknown as Kyros.UploadSessions.v1.UploadSessionResponse
		}

		uploadSessions.cancel = async (scope, worldId, uploadId) => {
			const localId = activeLocalServerIdFromNodeAuth()
			if (!localId) return origCancelSession(scope, worldId, uploadId)
			return {
				upload_id: uploadId,
				status: 'cancelled',
				files: [],
			} as unknown as Kyros.UploadSessions.v1.UploadSessionResponse
		}
	}

	return client
}
