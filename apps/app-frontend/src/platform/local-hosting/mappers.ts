import type { Archon, Kyros } from '@modrinth/api-client'

import type {
	LocalServerBackupMeta,
	LocalServerFile,
	LocalServerLoader,
	LocalServerScannedAddon,
	LocalServerSummary,
} from '@/platform/app-lib/local-server/commands'

export const LOCAL_OWNER_ID = 'local-owner'
export const LOCAL_WORLD_ID = 'local-world'
export const LOCAL_TOKEN_PREFIX = 'local-token:'

export function makeLocalFsToken(serverId: string): string {
	return `${LOCAL_TOKEN_PREFIX}${serverId}`
}

export function parseLocalServerIdFromToken(token: string | null | undefined): string | null {
	if (!token || !token.startsWith(LOCAL_TOKEN_PREFIX)) return null
	return token.slice(LOCAL_TOKEN_PREFIX.length) || null
}

const KNOWN_PROPERTIES_MC_TO_ARCHON: Record<string, string> = {
	'allow-cheats': 'allow_cheats',
	'allow-flight': 'allow_flight',
	difficulty: 'difficulty',
	'enable-command-block': 'enable_command_block',
	'enforce-whitelist': 'enforce_whitelist',
	'force-gamemode': 'force_gamemode',
	gamemode: 'gamemode',
	'generate-structures': 'generate_structures',
	'generator-settings': 'generator_settings',
	hardcore: 'hardcore',
	'level-name': 'level_name',
	'level-seed': 'level_seed',
	'level-type': 'level_type',
	'max-players': 'max_players',
	'max-tick-time': 'max_tick_time',
	motd: 'motd',
	'online-mode': 'online_mode',
	'pause-when-empty-seconds': 'pause_when_empty_seconds',
	'player-idle-timeout': 'player_idle_timeout',
	pvp: 'pvp',
	'require-resource-pack': 'require_resource_pack',
	'resource-pack': 'resource_pack',
	'resource-pack-id': 'resource_pack_id',
	'resource-pack-sha1': 'resource_pack_sha1',
	'simulation-distance': 'simulation_distance',
	'spawn-protection': 'spawn_protection',
	'sync-chunk-writes': 'sync_chunk_writes',
	'view-distance': 'view_distance',
	'white-list': 'white_list',
}

const KNOWN_PROPERTIES_ARCHON_TO_MC: Record<string, string> = Object.fromEntries(
	Object.entries(KNOWN_PROPERTIES_MC_TO_ARCHON).map(([mc, archon]) => [archon, mc]),
)

export function mapRawPropertiesToArchon(
	raw: Record<string, string>,
): Archon.Content.v1.PropertiesFields {
	const known: Record<string, string> = {}
	const custom: Record<string, string> = {}
	for (const [key, value] of Object.entries(raw)) {
		const archonKey = KNOWN_PROPERTIES_MC_TO_ARCHON[key]
		if (archonKey) {
			known[archonKey] = value
		} else {
			custom[key] = value
		}
	}
	return {
		known: known as unknown as Archon.Content.v1.PropertiesFields['known'],
		custom,
	}
}

export function mapArchonPropertiesPatchToMinecraft(
	body: Archon.Content.v1.PatchPropertiesFields,
): Record<string, string> {
	const merged: Record<string, string> = {}
	if (body.known) {
		for (const [key, value] of Object.entries(body.known)) {
			if (value === undefined || value === null) continue
			const mcKey = KNOWN_PROPERTIES_ARCHON_TO_MC[key] ?? key.replace(/_/g, '-')
			merged[mcKey] = String(value)
		}
	}
	if (body.custom) {
		for (const [key, value] of Object.entries(body.custom)) {
			if (value === undefined || value === null) continue
			const mcKey = KNOWN_PROPERTIES_ARCHON_TO_MC[key] ?? key
			merged[mcKey] = String(value)
		}
	}
	return merged
}

export function mapLoaderToArchonV0(loader: LocalServerLoader): Archon.Servers.v0.Loader {
	switch (loader) {
		case 'fabric':
			return 'Fabric'
		case 'forge':
			return 'Forge'
		case 'neoforge':
			return 'NeoForge'
		case 'quilt':
			return 'Quilt'
		case 'paper':
			return 'Paper'
		case 'purpur':
			return 'Purpur'
		default:
			return 'Vanilla'
	}
}

export function mapArchonLoaderToLocal(loader: string): LocalServerLoader {
	switch (loader.toLowerCase()) {
		case 'fabric':
			return 'fabric'
		case 'forge':
			return 'forge'
		case 'neoforge':
		case 'neo_forge':
			return 'neoforge'
		case 'quilt':
			return 'quilt'
		case 'paper':
			return 'paper'
		case 'purpur':
			return 'purpur'
		default:
			return 'vanilla'
	}
}

export function formatLocalAddress(summary: LocalServerSummary): string {
	const host = summary.config.allowNetwork && summary.lanIp ? summary.lanIp : 'localhost'
	return summary.config.port === 25565 ? host : `${host}:${summary.config.port}`
}

function buildServerIcon(summary: LocalServerSummary): Archon.Icons.v1.ServerIcon | null {
	if (!summary.iconHash) return null
	return {
		hash: summary.iconHash,
		config: (summary.iconConfig ?? null) as Archon.Icons.v1.ServerIcon['config'],
	}
}

export function toArchonServerV0(summary: LocalServerSummary): Archon.Servers.v0.Server & {
	online?: boolean
	playerCount?: { current?: number; max?: number }
} {
	const domain = formatLocalAddress(summary)
	const backupLimit = summary.config.backupOptions?.splitManual ?? 15
	const upstream: Archon.Servers.v0.Upstream | null = summary.config.modpackProjectId
		? ({
				kind: 'modrinth',
				project_id: summary.config.modpackProjectId,
				version_id: summary.config.modpackVersionId ?? '',
			} as unknown as Archon.Servers.v0.Upstream)
		: null

	return {
		server_id: summary.id,
		name: summary.config.name,
		owner_id: LOCAL_OWNER_ID,
		net: {
			ip: summary.config.allowNetwork && summary.lanIp ? summary.lanIp : '127.0.0.1',
			port: summary.config.port,
			domain,
		},
		game: 'Minecraft',
		backup_quota: backupLimit,
		used_backup_quota: 0,
		status: 'available',
		suspension_reason: null,
		loader: summary.config.version ? mapLoaderToArchonV0(summary.config.loader) : null,
		loader_version: summary.config.loaderVersion ?? (summary.config.version || null),
		mc_version: summary.config.version || null,
		upstream,
		sftp_username: 'local',
		sftp_password: '',
		sftp_host: '127.0.0.1',
		datacenter: 'local',
		notices: [],
		node: {
			token: makeLocalFsToken(summary.id),
			instance: 'localhost',
		},
		flows: {
			intro: !summary.config.introCompleted,
		},
		is_medal: false,
		current_user_permissions: 'SERVER_ADMIN' as unknown as Archon.Servers.v0.UserScope,
		locked_since: null,
		icon: buildServerIcon(summary),
		online: summary.running,
		playerCount:
			summary.running && summary.playersOnline != null
				? { current: summary.playersOnline, max: summary.playersMax ?? 20 }
				: undefined,
	}
}

export function toArchonServerV1(
	summary: LocalServerSummary,
	backups: LocalServerBackupMeta[] = [],
): Archon.Servers.v1.ServerFull {
	const createdAt = summary.config.createdAt
		? new Date(summary.config.createdAt * 1000).toISOString()
		: new Date().toISOString()
	const storageMb = Math.max(
		1024,
		Math.round((summary.totalDiskBytes || 10 * 1024 * 1024 * 1024) / (1024 * 1024)),
	)

	return {
		id: summary.id,
		name: summary.config.name,
		subdomain: formatLocalAddress(summary),
		specs: {
			cpu: 4,
			memory_mb: summary.config.memoryMib,
			storage_mb: storageMb,
			swap_mb: 0,
		},
		sftp_username: 'local',
		sftp_password: '',
		tags: ['local'],
		drop_client_mods: false,
		auto_restart_on_crash: Boolean(summary.config.autoRestartOnCrash),
		location: {
			status: 'assigned',
			location_metadata: {
				region: 'local',
				region_should_be_user_displayed: true,
				hostname: 'localhost',
				url_host: 'localhost',
				is_decommissioned_node: false,
			},
		},
		icon: buildServerIcon(summary),
		worlds: [
			{
				id: LOCAL_WORLD_ID,
				name: summary.config.name,
				update_channel: (summary.config.updateChannel ??
					'release') as Archon.Servers.v1.ReleaseChannel,
				created_at: createdAt,
				is_active: true,
				download_method: { method_type: 'unavailable' },
				backups: backups.map(toArchonBackupV1),
				content: {
					shared_instance_id: null,
					shared_instance_needs_update: false,
					requires_restart: false,
					modloader:
						summary.config.loader === 'neoforge'
							? ('neo_forge' as Archon.Content.v1.Modloader)
							: summary.config.loader,
					modloader_version: summary.config.loaderVersion ?? '',
					game_version: summary.config.version,
					java_version: summary.config.javaMajor,
					invocation: summary.config.startupArgs.join(' ') || null,
					original_invocation: null,
				},
				readiness: {
					data_synchronized_fetched: true,
				},
			},
		],
	}
}

export function toArchonBackupV1(backup: LocalServerBackupMeta): Archon.Backups.v1.Backup {
	return {
		id: backup.id,
		physical_id: backup.id,
		name: backup.name,
		created_at: new Date(backup.createdAt * 1000).toISOString(),
		automated: Boolean(backup.automated),
		status: 'done',
		interrupted: false,
		ongoing: false,
		locked: false,
	}
}

export function toArchonBackupQueueItem(
	backup: LocalServerBackupMeta,
): Archon.BackupsQueue.v1.BackupQueueBackup {
	const createdAt = new Date(backup.createdAt * 1000).toISOString()
	return {
		id: backup.id,
		name: backup.name,
		created_at: createdAt,
		status: 'done',
		locked: false,
		automated: Boolean(backup.automated),
		history: [
			{
				operation_type: 'create',
				operation_id: null,
				state: 'completed',
				scheduled_for: createdAt,
				started_at: createdAt,
				completed_at: createdAt,
				has_parent: false,
				error: null,
				should_prompt: false,
				synthetic_legacy: false,
				user_info: {
					id: LOCAL_OWNER_ID,
					username: 'This PC',
					avatar_url: null,
				},
			},
		],
	}
}

export function toKyrosDirectoryResponse(
	items: LocalServerFile[],
	page = 1,
	pageSize = 2000,
): Kyros.Files.v0.DirectoryResponse {
	const start = Math.max(0, (page - 1) * pageSize)
	const slice = items.slice(start, start + pageSize)
	return {
		items: slice.map((item) => ({
			name: item.name,
			type: item.type,
			path: item.path,
			modified: item.modified,
			created: item.created,
			size: item.size,
		})),
		total: items.length,
		current: page,
	}
}

export function toArchonAddon(
	addon: LocalServerScannedAddon,
	modrinthMeta?: {
		project_id?: string
		version_id?: string
		version_number?: string
		name?: string
		icon_url?: string | null
	},
	hasUpdate?: string | null,
): Archon.Content.v1.Addon {
	const cleanFilename = addon.name.endsWith('.disabled')
		? addon.name.slice(0, -'.disabled'.length)
		: addon.name
	const displayName = modrinthMeta?.name ?? cleanFilename.replace(/\.(jar|zip)$/i, '')

	return {
		id: addon.sha1,
		filename: addon.name,
		filesize: addon.size,
		btime: new Date(addon.modified * 1000).toISOString(),
		disabled: addon.disabled,
		disabled_server: addon.disabled,
		disabled_player: false,
		side_toggle_unlocked: true,
		manifest: null,
		kind: addon.kind,
		from_modpack: Boolean(addon.fromModpack),
		status: 'installed',
		pack_client_retained: false,
		pack_client_depends: false,
		needs_side_type_review: false,
		has_update: hasUpdate ?? null,
		name: displayName,
		project_id: modrinthMeta?.project_id ?? null,
		version: modrinthMeta?.version_id
			? {
					id: modrinthMeta.version_id,
					version_number: modrinthMeta.version_number ?? '',
					name: displayName,
				}
			: null,
		owner: null,
		icon_url: modrinthMeta?.icon_url ?? null,
	}
}
