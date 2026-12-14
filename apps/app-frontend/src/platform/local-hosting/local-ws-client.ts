import type { Archon } from '@modrinth/api-client'
import type { UnlistenFn } from '@tauri-apps/api/event'
import mitt from 'mitt'

import {
	getLocalServer,
	isLocalServerId,
	listenLocalServerWs,
	sendLocalServerCommandV2,
} from '@/platform/app-lib/local-server/commands'

type WSEvent = Archon.Websocket.v0.WSEvent
type WSEventMap = {
	[K in WSEvent as `${string}:${K['event']}`]: K
}

export interface WebSocketClientLike {
	connect(serverId: string, auth: Archon.Websocket.v0.WSAuth): Promise<void>
	disconnect(serverId: string): void
	disconnectAll(): void
	send(serverId: string, message: Archon.Websocket.v0.WSOutgoingMessage): void
	on<K extends WSEvent['event']>(
		serverId: string,
		event: K,
		handler: (data: Extract<WSEvent, { event: K }>) => void,
	): () => void
	isConnected?(serverId: string): boolean
	getConnection?(serverId: string): unknown
}

export class LocalAwareWebSocketClient implements WebSocketClientLike {
	private readonly cloud: WebSocketClientLike
	private readonly emitter = mitt<WSEventMap>()
	private readonly connectedLocal = new Set<string>()
	private unlistenPromise: Promise<UnlistenFn> | null = null

	constructor(cloud: WebSocketClientLike) {
		this.cloud = cloud
	}

	private ensureListening() {
		if (!this.unlistenPromise) {
			this.unlistenPromise = listenLocalServerWs(({ serverId, payload }) => {
				if (!this.connectedLocal.has(serverId)) return
				const event = payload as unknown as WSEvent
				if (!event?.event) return
				const key = `${serverId}:${event.event}` as keyof WSEventMap
				this.emitter.emit(key, event as never)
			})
		}
	}

	public emitLocal<K extends WSEvent['event']>(
		serverId: string,
		event: Extract<WSEvent, { event: K }>,
	) {
		const key = `${serverId}:${event.event}` as keyof WSEventMap
		this.emitter.emit(key, event as never)
	}

	public async connect(serverId: string, auth: Archon.Websocket.v0.WSAuth): Promise<void> {
		if (!isLocalServerId(serverId)) {
			return this.cloud.connect(serverId, auth)
		}

		this.ensureListening()
		this.connectedLocal.add(serverId)

		this.emitLocal(serverId, { event: 'auth-ok' })
		this.emitLocal(serverId, { event: 'install-progress', items: [] })
		this.emitLocal(serverId, { event: 'filesystem-ops', all: [] })

		try {
			const status = await getLocalServer(serverId)
			if (!this.connectedLocal.has(serverId)) return
			const state: Archon.Websocket.v0.PowerState = status.stopping
				? 'stopping'
				: status.starting
					? 'starting'
					: status.running
						? 'running'
						: 'stopped'
			const powerVariant: Archon.Websocket.v0.FlattenedPowerState = status.stopping
				? 'stopping'
				: status.starting
					? 'starting'
					: status.running
						? 'running'
						: 'idle'

			this.emitLocal(serverId, {
				event: 'power-state',
				state,
				exit_code: status.exitCode ?? undefined,
			})
			this.emitLocal(serverId, {
				event: 'state',
				debug: state,
				power_variant: powerVariant,
				exit_code: status.exitCode,
				was_oom: false,
				target: null,
				uptime: status.uptimeSecs,
				progress: null,
				content_error: null,
			})
			this.emitLocal(serverId, {
				event: 'stats',
				cpu_percent: 0,
				ram_usage_bytes: 0,
				ram_total_bytes: status.config.memoryMib * 1024 * 1024,
				storage_usage_bytes: status.storageBytes,
				storage_total_bytes: status.totalDiskBytes,
				net_tx_bytes: 0,
				net_rx_bytes: 0,
			})
			this.emitLocal(serverId, {
				event: 'uptime',
				uptime: status.uptimeSecs,
			})

			if (status.console) {
				for (const line of status.console.split(/\r?\n/)) {
					if (line.length > 0) {
						this.emitLocal(serverId, {
							event: 'log',
							stream: 'stdout',
							message: line,
						})
					}
				}
			}
		} catch (error) {
			console.warn('[local-hosting] Failed to hydrate local server WS state', error)
		}
	}

	private clearServerHandlers(serverId: string): void {
		const prefix = `${serverId}:`
		for (const key of this.emitter.all.keys()) {
			if (typeof key === 'string' && key.startsWith(prefix)) {
				this.emitter.all.delete(key)
			}
		}
	}

	public disconnect(serverId: string): void {
		if (!isLocalServerId(serverId)) {
			this.cloud.disconnect(serverId)
			return
		}
		this.connectedLocal.delete(serverId)
		this.clearServerHandlers(serverId)
	}

	public disconnectAll(): void {
		this.connectedLocal.clear()
		this.emitter.all.clear()
		const pending = this.unlistenPromise
		this.unlistenPromise = null
		if (pending) {
			void pending.then((unlisten) => unlisten()).catch(() => {})
		}
		this.cloud.disconnectAll()
	}

	public send(serverId: string, message: Archon.Websocket.v0.WSOutgoingMessage): void {
		if (!isLocalServerId(serverId)) {
			this.cloud.send(serverId, message)
			return
		}
		if (message.event === 'command') {
			void sendLocalServerCommandV2(serverId, message.cmd)
		}
	}

	public on<K extends WSEvent['event']>(
		serverId: string,
		event: K,
		handler: (data: Extract<WSEvent, { event: K }>) => void,
	): () => void {
		if (!isLocalServerId(serverId)) {
			return this.cloud.on(serverId, event, handler)
		}
		const key = `${serverId}:${event}` as keyof WSEventMap
		const listener = handler as (data: WSEventMap[typeof key]) => void
		this.emitter.on(key, listener)
		return () => {
			this.emitter.off(key, listener)
		}
	}

	public isConnected(serverId: string): boolean {
		if (isLocalServerId(serverId)) {
			return this.connectedLocal.has(serverId)
		}
		return this.cloud.isConnected?.(serverId) ?? false
	}

	public getStatus(serverId: string): {
		connected: boolean
		reconnecting: boolean
		reconnectAttempts: number
	} | null {
		if (isLocalServerId(serverId)) {
			if (!this.connectedLocal.has(serverId)) return null
			return { connected: true, reconnecting: false, reconnectAttempts: 0 }
		}
		return (
			(
				this.cloud as unknown as {
					getStatus?: (
						id: string,
					) => { connected: boolean; reconnecting: boolean; reconnectAttempts: number } | null
				}
			).getStatus?.(serverId) ?? null
		)
	}

	public closeSocket(serverId: string): void {
		if (isLocalServerId(serverId)) {
			this.connectedLocal.delete(serverId)
			return
		}
		;(this.cloud as unknown as { closeSocket?: (id: string) => void }).closeSocket?.(serverId)
	}

	public getConnection(serverId: string): unknown {
		if (isLocalServerId(serverId)) {
			return this.connectedLocal.has(serverId)
				? { serverId, authenticated: true, isReconnecting: false }
				: undefined
		}
		return this.cloud.getConnection?.(serverId)
	}
}
