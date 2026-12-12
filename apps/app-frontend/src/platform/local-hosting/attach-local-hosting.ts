import {
	type Archon,
	type Kyros,
	nodeAuthState,
	type TauriModrinthClient,
	type UploadHandle,
} from '@modrinth/api-client'

import {
	changeLocalServerLoaderV2,
	clearLocalServerConsole,
	deleteLocalServer,
	getLocalServer,
	isLocalServerId,
	listLocalServers,
	type LocalServerBackupMeta,
	type LocalServerFile,
	type LocalServerScannedAddon,
	powerLocalServer,
	readLocalServerFileV2,
	updateLocalServerMeta,
	workspaceV2,
	writeLocalServerFileV2,
} from '@/platform/app-lib/local-server/commands'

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
	}
	if (rawSync) {
		const origSafeConnectServer = bindMethod(rawSync, 'safeConnectServer')
		const origSyncDisconnect = bindMethod(rawSync, 'disconnect')
		rawSync.safeConnectServer = async (serverId: string, options?: unknown) => {
			if (isLocalServerId(serverId)) return
			return origSafeConnectServer?.(serverId, options)
		}
		rawSync.disconnect = (serverId: string) => {
			if (isLocalServerId(serverId)) return
			origSyncDisconnect?.(serverId)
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

	;(s0 as unknown as { deleteLocal?: (serverId: string) => Promise<void> }).deleteLocal = async (
		serverId: string,
	) => {
		if (!isLocalServerId(serverId)) {
			throw new Error('Only local servers can be deleted from the desktop app')
		}
		await deleteLocalServer(serverId)
	}

	const s1 = client.archon.servers_v1
	const origS1List = bindMethod(s1, 'list')
	const origS1Get = bindMethod(s1, 'get')
	const origS1EndIntro = bindMethod(s1, 'endIntro')
	const origS1PatchServer = bindMethod(s1, 'patchServer')
	const origS1PatchWorld = bindMethod(s1, 'patchWorld')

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
	}

	s1.patchWorld = async (serverId: string, worldId: string, body) => {
		if (!isLocalServerId(serverId)) return origS1PatchWorld(serverId, worldId, body)
		if (body.name) {
			await updateLocalServerMeta(serverId, { name: body.name })
		}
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
		const args =
			typeof body.startup_command === 'string'
				? body.startup_command
						.split(/\s+/)
						.map((s) => s.trim())
						.filter(Boolean)
				: []
		await updateLocalServerMeta(serverId, { startupArgs: args })
	}

	const backupsV1 = client.archon.backups_v1
	const origBackupsList = bindMethod(backupsV1, 'list')
	const origBackupsCreate = bindMethod(backupsV1, 'create')
	const origBackupsRestore = bindMethod(backupsV1, 'restore')
	const origBackupsDelete = bindMethod(backupsV1, 'delete')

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

	const bq = client.archon.backups_queue_v1
	const origBqList = bindMethod(bq, 'list')
	const origBqListWithOptions = bindMethod(bq, 'listWithOptions')
	const origBqCreate = bindMethod(bq, 'create')
	const origBqDelete = bindMethod(bq, 'delete')
	const origBqDeleteMany = bindMethod(bq, 'deleteMany')
	const origBqRestore = bindMethod(bq, 'restore')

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

	const contentV1 = client.archon.content_v1
	const origGetAddons = bindMethod(contentV1, 'getAddons')
	const origAddAddon = bindMethod(contentV1, 'addAddon')
	const origAddAddons = bindMethod(contentV1, 'addAddons')
	const origRemoveAddon = bindMethod(contentV1, 'removeAddon')
	const origSetEnabledServer = bindMethod(contentV1, 'setAddonEnabledServer')
	const origSetEnabledPlayer = bindMethod(contentV1, 'setAddonEnabledPlayer')
	const origInstallContent = bindMethod(contentV1, 'installContent')

	contentV1.getAddons = async (serverId: string, worldId: string, options) => {
		if (!isLocalServerId(serverId)) return origGetAddons(serverId, worldId, options)
		const [status, scanned] = await Promise.all([
			getLocalServer(serverId),
			workspaceV2<LocalServerScannedAddon[]>(serverId, { type: 'scan_addons' }).catch(() => []),
		])

		const metaByHash = new Map<
			string,
			{
				project_id?: string
				version_id?: string
				version_number?: string
				name?: string
				icon_url?: string | null
			}
		>()

		if (scanned.length > 0) {
			try {
				const hashes = scanned.map((s) => s.sha512)
				const versionsByHash = await client.request<
					Record<string, { id: string; project_id: string; version_number: string; name: string }>
				>('/version_files', {
					api: 'labrinth',
					version: 2,
					method: 'POST',
					body: { hashes, algorithm: 'sha512' },
				})
				const projectIds = [
					...new Set(
						Object.values(versionsByHash)
							.map((v) => v.project_id)
							.filter(Boolean),
					),
				]
				const projects =
					projectIds.length > 0
						? await client.labrinth.projects_v2.getMultiple(projectIds).catch(() => [])
						: []
				const projectMap = new Map(projects.map((p) => [p.id, p]))
				for (const [hash, ver] of Object.entries(versionsByHash)) {
					const proj = projectMap.get(ver.project_id)
					metaByHash.set(hash, {
						project_id: ver.project_id,
						version_id: ver.id,
						version_number: ver.version_number,
						name: proj?.title ?? ver.name,
						icon_url: proj?.icon_url ?? null,
					})
				}
			} catch {
				// Offline or rate-limited: fall back to filenames cleanly
			}
		}

		return {
			modloader: status.config.loader,
			modloader_version: status.config.loaderVersion,
			game_version: status.config.version,
			update_channel: 'release',
			modpack: null,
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

	contentV1.removeAddon = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origRemoveAddon(serverId, worldId, request)
		const folder = await workspaceV2<string>(serverId, {
			type: 'content_path',
			datapacks: request.kind === 'datapack',
		})
		await workspaceV2<void>(serverId, {
			type: 'remove',
			path: `${folder}/${request.filename}`,
			recursive: false,
		})
	}

	contentV1.setAddonEnabledServer = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origSetEnabledServer(serverId, worldId, request)
		const folder = await workspaceV2<string>(serverId, {
			type: 'content_path',
			datapacks: request.kind === 'datapack',
		})
		await workspaceV2<string>(serverId, {
			type: 'toggle_addon',
			path: `${folder}/${request.filename}`,
			enabled: request.enabled,
		})
	}

	contentV1.setAddonEnabledPlayer = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origSetEnabledPlayer(serverId, worldId, request)
	}

	contentV1.installContent = async (serverId: string, worldId: string, request) => {
		if (!isLocalServerId(serverId)) return origInstallContent(serverId, worldId, request)
		const req = request as unknown as {
			content_variant?: string
			loader?: string
			version?: string
			loader_version?: string
			game_version?: string
			properties?: Archon.Content.v1.PatchPropertiesFields
		}
		const platform = (req.loader ? mapArchonLoaderToLocal(req.loader) : 'vanilla') as Extract<
			Archon.Websocket.v0.InstallProgressKey,
			{ type: 'platform' }
		>['platform']
		const installItemId = `local-install-${Date.now()}`

		localAwareSockets.emitLocal(serverId, {
			event: 'install-progress',
			items: [
				{
					world_id: worldId,
					id: installItemId,
					key: {
						type: 'platform',
						platform,
						platform_version: req.version || req.loader_version || '',
						game_version: req.game_version ?? '',
					},
					progress: 0.15,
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
				await updateLocalServerMeta(serverId, { introCompleted: true })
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
	serverUsers.list = async (serverId: string) => {
		if (!isLocalServerId(serverId)) return origListUsers(serverId)
		return []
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

	return client
}
