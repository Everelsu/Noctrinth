import {
	type Archon,
	type Kyros,
	ModrinthApiError,
	nodeAuthState,
	type TauriModrinthClient,
	type UploadHandle,
} from '@modrinth/api-client'

import { curseforgeGetFiles, curseforgeGetProject, curseforgeSearch } from '@/helpers/curseforge'
import {
	changeLocalServerLoaderV2,
	checkLocalServerNetworkV2,
	clearLocalServerConsole,
	copyLocalServerFileFromHost,
	deleteLocalServer,
	deleteLocalServerIcon,
	exportLocalServerClientMrpack,
	extractLocalServerDryRun,
	getLocalServer,
	getLocalServerAccessV2,
	getLocalServerEmbeddedIcon,
	importLocalServerWorld,
	installLocalServerCurseForgeModpackV2,
	installLocalServerModpackFileV2,
	installLocalServerModpackHostFileV2,
	installLocalServerModpackV2,
	isLocalServerId,
	listLocalServers,
	type LocalServerAccess,
	type LocalServerBackupMeta,
	type LocalServerBackupOptions,
	type LocalServerDownload,
	type LocalServerFile,
	type LocalServerMetaPatch,
	type LocalServerNetworkCheck,
	type LocalServerPlayerAction,
	type LocalServerScannedAddon,
	type LocalServerUpdateChannel,
	openLocalServerFolder,
	openLocalServerPath,
	patchLocalServerBackupOptions,
	powerLocalServer,
	readLocalServerFileV2,
	runLocalServerPlayerAction,
	setLocalServerIcon,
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
	mapArchonPropertiesPatchToMinecraft,
	mapRawPropertiesToArchon,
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
	const handle = {
		promise,
		onProgress: () => handle,
		cancel: () => undefined,
	}
	return handle as unknown as UploadHandle<T>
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

function parseShellArgs(input: string): string[] {
	const args: string[] = []
	let current = ''
	let quote: '"' | "'" | null = null
	let escape = false
	for (const ch of input) {
		if (escape) {
			current += ch
			escape = false
			continue
		}
		if (ch === '\\' && quote !== "'") {
			escape = true
			continue
		}
		if (quote) {
			if (ch === quote) quote = null
			else current += ch
			continue
		}
		if (ch === '"' || ch === "'") {
			quote = ch
			continue
		}
		if (/\s/.test(ch)) {
			if (current.length > 0) {
				args.push(current)
				current = ''
			}
			continue
		}
		current += ch
	}
	if (current.length > 0) args.push(current)
	return args
}

function formatShellArgs(args: string[]): string {
	return args
		.map((arg) => (/[\s"'\\]/.test(arg) ? `"${arg.replace(/(["\\])/g, '\\$1')}"` : arg))
		.join(' ')
}

function parseCurseForgeLinkSlug(link: string): { slug: string; fileId: number | null } | null {
	try {
		const url = new URL(/^https?:\/\//i.test(link) ? link : `https://${link}`)
		const parts = url.pathname.split('/').filter(Boolean)
		if (parts[0] === 'minecraft') parts.shift()
		if (parts[0] !== 'modpacks' || !parts[1]) return null
		const slug = parts[1]
		const fileId =
			(parts[2] === 'files' || parts[2] === 'download') && parts[3] && /^\d+$/.test(parts[3])
				? Number(parts[3])
				: null
		return { slug, fileId }
	} catch {
		return null
	}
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
			javaPath: string | null
			updateChannel: LocalServerUpdateChannel
			backupOptions: LocalServerBackupOptions
			lanIp: string | null
			running: boolean
			playersOnline: number | null
			playersMax: number | null
			onlinePlayers: { name: string; uuid: string | null }[]
		}>
		updateLocalConfig?: (serverId: string, patch: LocalServerMetaPatch) => Promise<void>
		checkLocalNetwork?: (serverId: string, tryMap?: boolean) => Promise<LocalServerNetworkCheck>
		getLocalAccess?: (serverId: string) => Promise<LocalServerAccess>
		runLocalPlayerAction?: (
			serverId: string,
			action: LocalServerPlayerAction,
			playerName: string,
			reason?: string | null,
		) => Promise<void>
		copyLocalFileFromHost?: (
			serverId: string,
			hostPath: string,
			destination: string,
		) => Promise<void>
		importLocalWorld?: (serverId: string, sourceDir: string) => Promise<void>
		exportLocalClientMrpack?: (serverId: string, outputPath: string) => Promise<void>
		installLocalModpackHostFile?: (
			serverId: string,
			hostPath: string,
			softOverride?: boolean,
		) => Promise<void>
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
			javaPath: status.config.javaPath ?? null,
			updateChannel: status.config.updateChannel ?? 'release',
			backupOptions: status.config.backupOptions ?? {
				splitAutomatic: 0,
				splitManual: 15,
				intervalHours: 24,
				lastAutoBackupAt: null,
			},
			lanIp: status.lanIp,
			running: status.running,
			playersOnline: status.playersOnline,
			playersMax: status.playersMax,
			onlinePlayers: status.onlinePlayers ?? [],
		}
	}

	localHelper.updateLocalConfig = async (serverId: string, patch: LocalServerMetaPatch) => {
		if (!isLocalServerId(serverId)) return
		await updateLocalServerMeta(serverId, patch)
	}

	localHelper.checkLocalNetwork = async (serverId: string, tryMap = false) => {
		return checkLocalServerNetworkV2(serverId, tryMap)
	}

	localHelper.getLocalAccess = async (serverId: string) => getLocalServerAccessV2(serverId)

	localHelper.runLocalPlayerAction = async (serverId, action, playerName, reason) => {
		await runLocalServerPlayerAction(serverId, action, playerName, reason)
	}

	localHelper.copyLocalFileFromHost = async (serverId, hostPath, destination) => {
		await copyLocalServerFileFromHost(serverId, hostPath, destination)
	}

	localHelper.importLocalWorld = async (serverId, sourceDir) => {
		await importLocalServerWorld(serverId, sourceDir)
	}

	localHelper.exportLocalClientMrpack = async (serverId, outputPath) => {
		await exportLocalServerClientMrpack(serverId, outputPath)
	}

	localHelper.installLocalModpackHostFile = async (serverId, hostPath, softOverride = true) => {
		await installLocalServerModpackHostFileV2(serverId, hostPath, softOverride)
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
		const patch: LocalServerMetaPatch = {}
		if (body.name) patch.name = body.name
		if (body.update_channel) {
			patch.updateChannel = body.update_channel as LocalServerUpdateChannel
		}
		if (Object.keys(patch).length > 0) {
			await updateLocalServerMeta(serverId, patch)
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
		return await readLocalServerFileV2(serverId, '/server-icon.png')
	}

	iconsV1.getMetadata = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origIconGetMeta(serverId)
		const status = await getLocalServer(serverId)
		if (!status.iconHash) {
			throw new ModrinthApiError('Local server has no custom icon', { statusCode: 404 })
		}
		return {
			hash: status.iconHash,
			config: (status.iconConfig ?? null) as Archon.Icons.v1.ServerIcon['config'],
		}
	}

	iconsV1.set = async (serverId: string, image: Blob) => {
		if (!isLocalServerId(serverId)) return origIconSet(serverId, image)
		const res = await setLocalServerIcon(serverId, image, null)
		return { hash: res.hash, config: null }
	}

	iconsV1.setGenerated = async (serverId: string, image: Blob, config) => {
		if (!isLocalServerId(serverId)) return origIconSetGenerated(serverId, image, config)
		const res = await setLocalServerIcon(serverId, image, config)
		return {
			hash: res.hash,
			config: (res.config ?? config) as Archon.Icons.v1.ServerIcon['config'],
		}
	}

	iconsV1.delete = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origIconDelete(serverId)
		await deleteLocalServerIcon(serverId)
	}

	const propsV1 = client.archon.properties_v1
	const origGetProps = bindMethod(propsV1, 'getProperties')
	const origPatchProps = bindMethod(propsV1, 'patchProperties')

	propsV1.getProperties = async (serverId: string, worldId: string) => {
		if (!isLocalServerId(serverId)) return origGetProps(serverId, worldId)
		const raw = await workspaceV2<Record<string, string>>(serverId, { type: 'read_properties' })
		return mapRawPropertiesToArchon(raw)
	}

	propsV1.patchProperties = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origPatchProps(serverId, worldId, body)
		const updates = mapArchonPropertiesPatchToMinecraft(body)
		if (Object.keys(updates).length > 0) {
			await workspaceV2<void>(serverId, { type: 'write_properties', properties: updates })
		}
		const raw = await workspaceV2<Record<string, string>>(serverId, { type: 'read_properties' })
		return mapRawPropertiesToArchon(raw)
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
			startup_command: formatShellArgs(status.config.startupArgs) || null,
		}
	}

	optionsV1.patchStartup = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origPatchStartup(serverId, worldId, body)
		const patch: LocalServerMetaPatch = {}
		if (body.startup_command !== undefined) {
			patch.startupArgs =
				typeof body.startup_command === 'string' && body.startup_command.trim()
					? parseShellArgs(body.startup_command)
					: []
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
		const [status, list] = await Promise.all([
			getLocalServer(serverId),
			workspaceV2<LocalServerBackupMeta[]>(serverId, { type: 'backups' }),
		])
		const opts = status.config.backupOptions ?? {
			splitAutomatic: 0,
			splitManual: 15,
			intervalHours: 24,
			lastAutoBackupAt: null,
		}
		const limit = Math.max(15, opts.splitAutomatic + opts.splitManual)
		const autoCount = list.filter((b) => Boolean(b.automated)).length
		const manualCount = list.length - autoCount
		let nextAutoBackupAt: string | null = null
		if (opts.splitAutomatic > 0 && opts.intervalHours > 0) {
			const baseSec =
				opts.lastAutoBackupAt ?? status.config.createdAt ?? Math.floor(Date.now() / 1000)
			nextAutoBackupAt = new Date((baseSec + opts.intervalHours * 3600) * 1000).toISOString()
		}
		return {
			active_operations: [],
			backups: list.map(toArchonBackupQueueItem),
			options: {
				split_automatic: opts.splitAutomatic,
				split_manual: opts.splitManual,
				limit,
				interval: opts.intervalHours,
			},
			next_auto_backup_at: nextAutoBackupAt,
			auto_count: autoCount,
			manual_count: manualCount,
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

	bq.patchOptions = async (serverId: string, worldId: string, options, acknowledgeRotation) => {
		if (!isLocalServerId(serverId))
			return origBqPatchOptions(serverId, worldId, options, acknowledgeRotation)
		return await patchLocalServerBackupOptions(serverId, {
			splitAutomatic: options.split_automatic ?? 0,
			splitManual: options.split_manual ?? 15,
			intervalHours: options.interval ?? null,
			acknowledgeRotation: Boolean(acknowledgeRotation),
		})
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
	const origApplyGameVersionUpdate = bindMethod(contentV1, 'applyGameVersionUpdate')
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

	async function collectModrinthDownloadsWithDeps(
		serverId: string,
		initialVersion: {
			id: string
			project_id: string
			files: { primary?: boolean; filename: string; url: string; hashes: { sha1?: string } }[]
			dependencies?: {
				version_id?: string | null
				project_id?: string | null
				dependency_type: string
			}[]
		},
		loader: string,
		gameVersion: string,
		isDatapack: boolean,
	): Promise<LocalServerDownload[]> {
		const scanned = await workspaceV2<LocalServerScannedAddon[]>(serverId, {
			type: 'scan_addons',
		}).catch(() => [])
		const existingMeta = await addonMetadata.getMetadata(scanned.map((s) => s.sha512))
		const installedProjectIds = new Set<string>()
		for (const meta of existingMeta.values()) {
			if (meta.project_id) installedProjectIds.add(meta.project_id)
		}

		const visited = new Set<string>([initialVersion.project_id])
		const downloads: LocalServerDownload[] = []
		const queue = [initialVersion]
		const loaders = isDatapack ? ['datapack'] : [loader]

		while (queue.length > 0 && downloads.length < 40) {
			const ver = queue.shift()!
			const primary = ver.files.find((f) => f.primary) ?? ver.files[0]
			if (primary) {
				downloads.push({
					name: primary.filename,
					url: primary.url,
					sha1: primary.hashes.sha1 ?? '',
				})
			}

			for (const dep of ver.dependencies ?? []) {
				if (dep.dependency_type !== 'required') continue
				const depProjectId = dep.project_id ?? null
				if (depProjectId && (visited.has(depProjectId) || installedProjectIds.has(depProjectId))) {
					continue
				}
				try {
					const depVersion = dep.version_id
						? await client.labrinth.versions_v2.getVersion(dep.version_id)
						: depProjectId
							? (
									await client.labrinth.versions_v2.getProjectVersions(depProjectId, {
										loaders,
										game_versions: [gameVersion],
									})
								)[0]
							: undefined
					if (!depVersion) continue
					if (
						visited.has(depVersion.project_id) ||
						installedProjectIds.has(depVersion.project_id)
					) {
						continue
					}
					visited.add(depVersion.project_id)
					queue.push(depVersion)
				} catch {
					// Skip unresolvable optional/transient dependency lookups.
				}
			}
		}

		return downloads
	}

	contentV1.getAddons = async (serverId: string, worldId: string, options) => {
		if (!isLocalServerId(serverId)) return origGetAddons(serverId, worldId, options)
		const [status, scanned] = await Promise.all([
			getLocalServer(serverId),
			workspaceV2<LocalServerScannedAddon[]>(serverId, { type: 'scan_addons' }).catch(() => []),
		])

		const metaByHash = await addonMetadata.getMetadata(scanned.map((item) => item.sha512))
		const updateChannel = (status.config.updateChannel ?? 'release') as LocalServerUpdateChannel
		const updatesByHash = await addonMetadata.checkUpdates(
			scanned.map((item) => item.sha512),
			status.config.loader,
			status.config.version,
			updateChannel,
			metaByHash,
		)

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
				title: proj?.title ?? status.config.modpackName ?? status.config.name,
				icon_url: proj?.icon_url ?? null,
				version_number: ver?.version_number ?? null,
				date_published: ver?.date_published ?? null,
			} as unknown as Archon.Content.v1.ModpackFields
		} else if (status.config.modpackSource === 'local_file') {
			modpack = {
				spec: {
					platform: 'local_file',
					name: status.config.modpackName ?? status.config.name,
					filename: status.config.modpackFilename ?? 'modpack.mrpack',
				},
				title: status.config.modpackName ?? status.config.name,
				icon_url: null,
				version_number: null,
				date_published: null,
			} as unknown as Archon.Content.v1.ModpackFields
		} else if (status.config.modpackSource === 'curseforge') {
			modpack = {
				spec: {
					platform: 'curseforge',
					filename: status.config.modpackFilename ?? 'curseforge-modpack.zip',
					link:
						status.config.modpackCfSlug &&
						status.config.modpackCfProjectId &&
						status.config.modpackCfFileId
							? {
									slug: status.config.modpackCfSlug,
									project_id: status.config.modpackCfProjectId,
									file_id: status.config.modpackCfFileId,
								}
							: null,
				},
				title: status.config.modpackName ?? status.config.name,
				icon_url: null,
				version_number: null,
				date_published: null,
			} as unknown as Archon.Content.v1.ModpackFields
		}

		const wantFromModpack = Boolean(options?.from_modpack)
		const hasLinkedModpack = modpack !== null
		const filtered = scanned.filter((item) => {
			if (wantFromModpack) return Boolean(item.fromModpack)
			return hasLinkedModpack ? !item.fromModpack : true
		})

		return {
			modloader:
				status.config.loader === 'neoforge'
					? ('neo_forge' as Archon.Content.v1.Modloader)
					: status.config.loader,
			modloader_version: status.config.loaderVersion,
			game_version: status.config.version,
			update_channel: updateChannel,
			modpack,
			files_need_side_type_review: 0,
			addons: filtered.map((item) =>
				toArchonAddon(item, metaByHash.get(item.sha512), updatesByHash.get(item.sha512)),
			),
		}
	}

	contentV1.addAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origAddAddon(serverId, worldId, request)
		const status = await getLocalServer(serverId)
		const isDatapack = request.kind === 'datapack'
		const loaders = isDatapack ? ['datapack'] : [status.config.loader]
		const version = request.version_id
			? await client.labrinth.versions_v2.getVersion(request.version_id)
			: (
					await client.labrinth.versions_v2.getProjectVersions(request.project_id, {
						loaders,
						game_versions: [status.config.version],
					})
				)[0]
		if (!version) throw new Error('No compatible version found for this local server')
		const files = await collectModrinthDownloadsWithDeps(
			serverId,
			version,
			status.config.loader,
			status.config.version,
			isDatapack,
		)
		if (files.length === 0) throw new Error('Selected Modrinth version has no downloadable files')
		await workspaceV2<void>(serverId, {
			type: 'install',
			datapacks: isDatapack,
			files,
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
					true,
				)
				return
			}
		}
		await changeLocalServerLoaderV2(
			serverId,
			status.config.loader,
			status.config.version,
			status.config.loaderVersion,
			true,
		)
	}

	contentV1.applyGameVersionUpdate = async (
		serverId: string,
		worldId: string,
		gameVersion: string,
	) => {
		if (!isLocalServerId(serverId))
			return origApplyGameVersionUpdate(serverId, worldId, gameVersion)
		const status = await getLocalServer(serverId)
		localAwareSockets.emitLocal(serverId, {
			event: 'install-progress',
			items: [
				{
					world_id: worldId,
					id: 'local-platform-install',
					key: {
						type: 'platform',
						platform: status.config.loader as Extract<
							Archon.Websocket.v0.InstallProgressKey,
							{ type: 'platform' }
						>['platform'],
						platform_version: '',
						game_version: gameVersion,
					},
					progress: 5,
					error: null,
				},
			],
		})
		void (async () => {
			try {
				await changeLocalServerLoaderV2(serverId, status.config.loader, gameVersion, null, true)
				localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
				localAwareSockets.emitLocal(serverId, { event: 'installation-result', result: 'ok' })
			} catch (error) {
				console.error('[Noctrinth Local Server] Game version update failed:', error)
				localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
				localAwareSockets.emitLocal(serverId, {
					event: 'installation-result',
					result: 'err',
					reason: error instanceof Error ? error.message : String(error),
				})
			}
		})()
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
		const wasDisabled = Boolean(req.filename?.endsWith('.disabled'))
		const isDatapack =
			req.kind === 'datapack' || Boolean(req.filename?.replace(/\.disabled$/, '').endsWith('.zip'))
		if (req.filename) {
			const oldPath = await resolveLocalAddonPath(serverId, {
				filename: req.filename,
				kind: isDatapack ? 'datapack' : req.kind,
			})
			await workspaceV2<void>(serverId, {
				type: 'remove',
				path: oldPath,
				recursive: false,
			}).catch(() => undefined)
		}
		const targetFilename = wasDisabled ? `${primary.filename}.disabled` : primary.filename
		await workspaceV2<void>(serverId, {
			type: 'install',
			datapacks: isDatapack,
			files: [{ name: targetFilename, url: primary.url, sha1: primary.hashes.sha1 ?? '' }],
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
			soft_override?: boolean
			properties?: Archon.Content.v1.PatchPropertiesFields
		}
		const softOverride = req.soft_override ?? true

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
						progress: 5,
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
					await installLocalServerModpackV2(
						serverId,
						primary.url,
						projectId,
						versionId,
						softOverride,
					)
					if (req.properties) {
						await propsV1.patchProperties(serverId, worldId, req.properties)
					}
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
								progress: 100,
								error: null,
							},
						],
					})
					localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
					localAwareSockets.emitLocal(serverId, { event: 'installation-result', result: 'ok' })
				} catch (error) {
					console.error('[Noctrinth Local Server] Modpack install failed:', error)
					localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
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
					progress: 5,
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
						softOverride,
					)
				}
				if (req.properties) {
					await propsV1.patchProperties(serverId, worldId, req.properties)
				}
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
							progress: 100,
							error: null,
						},
					],
				})
				localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
				localAwareSockets.emitLocal(serverId, { event: 'installation-result', result: 'ok' })
			} catch (error) {
				console.error('[Noctrinth Local Server] Loader install failed:', error)
				localAwareSockets.emitLocal(serverId, { event: 'install-progress', items: [] })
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
		if (dry) {
			const res = await extractLocalServerDryRun(localId, path, target ?? null)
			return { modpack_name: null, conflicting_files: res.conflictingFiles ?? [] }
		}
		await workspaceV2<void>(localId, {
			type: 'extract',
			path,
			target: target ?? null,
			override,
		})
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
		onProgress?.({ progress: 100, done: true })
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
			const path = await resolveLocalAddonPath(localId, { filename, kind })
			const blob = await getLocalServerEmbeddedIcon(localId, path).catch(() => null)
			return blob as unknown as Awaited<ReturnType<typeof origGetEmbeddedIcon>>
		}

		kyrosContent.uploadModpackFile = (worldId, file, properties, options) => {
			const localId =
				(options?.auth ? parseLocalServerIdFromToken(options.auth.token) : null) ??
				activeLocalServerIdFromNodeAuth()
			if (!localId) return origUploadModpackFile(worldId, file, properties, options)

			const stagingPath = '/.noctrinth-upload.mrpack'
			const softOverride = Boolean(options?.softOverride)
			const fileName = file && 'name' in file ? (file as File).name : 'modpack.mrpack'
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
								type: 'local_modpack',
								filename: fileName,
							},
							progress: 5,
							error: null,
						},
					],
				})
				void (async () => {
					try {
						await installLocalServerModpackFileV2(localId, stagingPath, fileName, softOverride)
						if (properties) {
							await propsV1.patchProperties(localId, worldId, properties)
						}
						localAwareSockets.emitLocal(localId, { event: 'install-progress', items: [] })
						localAwareSockets.emitLocal(localId, { event: 'installation-result', result: 'ok' })
					} catch (error) {
						console.error('[Noctrinth Local Server] Local modpack upload failed:', error)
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

	const flameanvil = client.kyros.flameanvil_v1
	if (flameanvil) {
		const origDetect = bindMethod(flameanvil, 'detect')
		const origQueryLink = bindMethod(flameanvil, 'queryLink')
		const origListProjectFiles = bindMethod(flameanvil, 'listProjectFiles')
		const origGetSession = bindMethod(flameanvil, 'getSession')
		const origCreateSession = bindMethod(flameanvil, 'createSession')
		const origCancelSession = bindMethod(flameanvil, 'cancelSession')
		const origUploadPlayer = bindMethod(flameanvil, 'uploadPlayerPack')
		const origUploadServer = bindMethod(flameanvil, 'uploadServerPack')
		const origExecuteSession = bindMethod(flameanvil, 'executeSession')

		type LocalFlameSession = {
			serverId: string
			playerPackPath?: string
			playerFilename?: string
			serverPackPath?: string
			serverFilename?: string
		}
		const flameSessions = new Map<string, LocalFlameSession>()

		function resolveFlameLocalId(auth?: Archon.Servers.v0.JWTAuth): string | null {
			return (
				(auth ? parseLocalServerIdFromToken(auth.token) : null) ?? activeLocalServerIdFromNodeAuth()
			)
		}

		flameanvil.detect = async (worldId, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origDetect(worldId, options)
			return {
				likely_curseforge: false,
				non_modrinth_mods: 0,
				server_pack_creator_variables: false,
				has_manually_uploaded_mrpack: false,
			}
		}

		flameanvil.queryLink = async (worldId, data, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origQueryLink(worldId, data, options)
			const parsed = parseCurseForgeLinkSlug(data.link)
			if (!parsed)
				throw new ModrinthApiError('Invalid CurseForge modpack link', { statusCode: 400 })
			const results = await curseforgeSearch({
				query: parsed.slug.replace(/-/g, ' '),
				project_type: 'modpack',
				limit: 20,
				offset: 0,
			})
			const hit =
				results.hits.find((h) => h.slug.toLowerCase() === parsed.slug.toLowerCase()) ??
				results.hits[0]
			if (!hit) throw new ModrinthApiError('CurseForge modpack not found', { statusCode: 404 })
			const [project, files] = await Promise.all([
				curseforgeGetProject(hit.id),
				curseforgeGetFiles(hit.id),
			])
			const targetFileId = data.file_id ?? parsed.fileId
			const chosen =
				(targetFileId ? files.find((f) => Number(f.id) === targetFileId) : undefined) ?? files[0]
			if (!chosen)
				throw new ModrinthApiError('CurseForge modpack has no files', { statusCode: 404 })
			const numericProjectId = Number(project.id.replace(/^cf-/, ''))
			const mappedFile: Kyros.FlameAnvil.v1.ProjectFile = {
				id: Number(chosen.id),
				display_name: chosen.name,
				file_name: chosen.file_name,
				file_date: chosen.date_published ?? new Date().toISOString(),
				file_length: chosen.size ?? 0,
				game_versions: [...chosen.game_versions, ...chosen.loaders],
				minecraft_versions: chosen.game_versions,
				loaders: chosen.loaders
					.map((l) => l.toLowerCase())
					.filter((l): l is Kyros.FlameAnvil.v1.Loader =>
						['forge', 'neoforge', 'fabric', 'quilt'].includes(l),
					),
				release_channel: chosen.version_type,
				available: chosen.launcher_download,
				has_server_pack: false,
				ftb_installer_hint: false,
			}
			return {
				project_id: numericProjectId,
				slug: project.slug,
				name: project.name,
				summary: project.summary ?? null,
				icon_url: project.icon_url ?? null,
				file: mappedFile,
				server_pack: null,
				ftb_installer_hint: false,
				closest_server_pack_file: null,
			}
		}

		flameanvil.listProjectFiles = async (worldId, projectId, params, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origListProjectFiles(worldId, projectId, params, options)
			const files = await curseforgeGetFiles(`cf-${projectId}`, params?.game_version)
			const index = params?.index ?? 0
			const pageSize = params?.page_size ?? 50
			const slice = files.slice(index, index + pageSize)
			return {
				files: slice.map((f) => ({
					id: Number(f.id),
					display_name: f.name,
					file_name: f.file_name,
					file_date: f.date_published ?? new Date().toISOString(),
					file_length: f.size ?? 0,
					game_versions: [...f.game_versions, ...f.loaders],
					minecraft_versions: f.game_versions,
					loaders: f.loaders
						.map((l) => l.toLowerCase())
						.filter((l): l is Kyros.FlameAnvil.v1.Loader =>
							['forge', 'neoforge', 'fabric', 'quilt'].includes(l),
						),
					release_channel: f.version_type,
					available: f.launcher_download,
					has_server_pack: false,
					ftb_installer_hint: false,
				})),
				index,
				page_size: pageSize,
				total_count: files.length,
			}
		}

		flameanvil.getSession = async (worldId, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origGetSession(worldId, options)
			return { session: null }
		}

		flameanvil.createSession = async (worldId, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origCreateSession(worldId, options)
			const uploadId = `local-cf-${Date.now()}`
			flameSessions.set(uploadId, { serverId: localId })
			const now = Math.floor(Date.now() / 1000)
			return {
				upload_id: uploadId,
				status: 'open' as Kyros.FlameAnvil.v1.SessionStatus,
				created_at: now,
				updated_at: now,
				expires_at: now + 3600,
			}
		}

		flameanvil.cancelSession = async (worldId, uploadId, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origCancelSession(worldId, uploadId, options)
			flameSessions.delete(uploadId)
			const now = Math.floor(Date.now() / 1000)
			return {
				upload_id: uploadId,
				status: 'cancelled' as Kyros.FlameAnvil.v1.SessionStatus,
				created_at: now,
				updated_at: now,
				expires_at: now,
			}
		}

		flameanvil.uploadPlayerPack = (worldId, uploadId, file, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origUploadPlayer(worldId, uploadId, file, options)
			const path = '/.noctrinth-cf-player.zip'
			const filename = 'name' in file ? (file as File).name : 'modpack.zip'
			const promise = (async (): Promise<Kyros.FlameAnvil.v1.SessionResponse> => {
				await writeLocalServerFileV2(localId, path, file as Blob)
				options?.onProgress?.({ loaded: file.size, total: file.size, progress: 1 })
				const session = flameSessions.get(uploadId) ?? { serverId: localId }
				session.playerPackPath = path
				session.playerFilename = filename
				flameSessions.set(uploadId, session)
				const now = Math.floor(Date.now() / 1000)
				return {
					upload_id: uploadId,
					status: 'open' as Kyros.FlameAnvil.v1.SessionStatus,
					created_at: now,
					updated_at: now,
					expires_at: now + 3600,
					client_pack: { filename, size: file.size },
				}
			})()
			return makeResolvedUploadHandle(promise)
		}

		flameanvil.uploadServerPack = (worldId, uploadId, file, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origUploadServer(worldId, uploadId, file, options)
			const path = '/.noctrinth-cf-server.zip'
			const filename = 'name' in file ? (file as File).name : 'server-pack.zip'
			const promise = (async (): Promise<Kyros.FlameAnvil.v1.SessionResponse> => {
				await writeLocalServerFileV2(localId, path, file as Blob)
				options?.onProgress?.({ loaded: file.size, total: file.size, progress: 1 })
				const session = flameSessions.get(uploadId) ?? { serverId: localId }
				session.serverPackPath = path
				session.serverFilename = filename
				flameSessions.set(uploadId, session)
				const now = Math.floor(Date.now() / 1000)
				return {
					upload_id: uploadId,
					status: 'open' as Kyros.FlameAnvil.v1.SessionStatus,
					created_at: now,
					updated_at: now,
					expires_at: now + 3600,
					server_pack: { filename, size: file.size },
				}
			})()
			return makeResolvedUploadHandle(promise)
		}

		flameanvil.executeSession = async (worldId, uploadId, data, options) => {
			const localId = resolveFlameLocalId(options?.auth)
			if (!localId) return origExecuteSession(worldId, uploadId, data, options)
			const session = flameSessions.get(uploadId)
			flameSessions.delete(uploadId)
			let cfProjectId: number | null = null
			let cfFileId: number | null = data.file_id ?? null
			let cfSlug: string | null = null
			let filename = session?.playerFilename ?? session?.serverFilename ?? 'curseforge-modpack.zip'

			if (data.link && !session?.playerPackPath) {
				const queried = await flameanvil.queryLink(
					worldId,
					{ link: data.link, file_id: data.file_id },
					options,
				)
				cfProjectId = queried.project_id
				cfFileId = queried.file.id
				cfSlug = queried.slug
				filename = queried.file.file_name
			}

			localAwareSockets.emitLocal(localId, {
				event: 'install-progress',
				items: [
					{
						world_id: worldId,
						id: 'local-cf-modpack-install',
						key: {
							type: 'curse_forge_modpack',
							filename,
						},
						progress: 5,
						error: null,
					},
				],
			})

			void (async () => {
				try {
					await installLocalServerCurseForgeModpackV2(localId, {
						playerPackPath: session?.playerPackPath ?? null,
						serverPackPath: session?.serverPackPath ?? null,
						cfProjectId,
						cfFileId,
						cfSlug,
						filename,
						softOverride: data.soft_override ?? true,
					})
					if (data.properties) {
						await propsV1.patchProperties(localId, worldId, data.properties)
					}
					localAwareSockets.emitLocal(localId, { event: 'install-progress', items: [] })
					localAwareSockets.emitLocal(localId, { event: 'installation-result', result: 'ok' })
				} catch (error) {
					console.error('[Noctrinth Local Server] CurseForge modpack install failed:', error)
					localAwareSockets.emitLocal(localId, { event: 'install-progress', items: [] })
					localAwareSockets.emitLocal(localId, {
						event: 'installation-result',
						result: 'err',
						reason: error instanceof Error ? error.message : String(error),
					})
				}
			})()

			return { backup_id: null }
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
				const isContentScope = scope === 'addons' || scope === 'content'
				let modsFolder = ''
				let datapacksFolder = ''
				if (isContentScope) {
					;[modsFolder, datapacksFolder] = await Promise.all([
						workspaceV2<string>(localId, { type: 'content_path', datapacks: false }),
						workspaceV2<string>(localId, { type: 'content_path', datapacks: true }),
					])
				}
				let completed = 0
				for (const item of files) {
					let targetPath: string
					if (isContentScope) {
						const isZip = item.filename
							.toLowerCase()
							.replace(/\.disabled$/, '')
							.endsWith('.zip')
						const folder = isZip ? datapacksFolder : modsFolder
						targetPath = `${folder}/${item.filename}`
					} else {
						targetPath = item.filename.startsWith('/') ? item.filename : `/${item.filename}`
					}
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
