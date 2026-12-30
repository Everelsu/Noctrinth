<script setup lang="ts">
import {
	CheckCircleIcon,
	DownloadIcon,
	FolderOpenIcon,
	GlobeIcon,
	PlayIcon,
	PlusIcon,
	ServerIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import {
	Button,
	Combobox,
	CopyCode,
	defineMessages,
	injectModrinthServerContext,
	injectNotificationManager,
	TagItem,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { save } from '@tauri-apps/plugin-dialog'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { handleSevereError } from '@/composables/use-error.js'
import { ensureManagedServerWorldExists } from '@/features/worlds/managed-server'
import {
	install_create_instance,
	installJobInstanceId,
	wait_for_install_job,
} from '@/helpers/install'
import { list as listInstances } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import {
	exportLocalServerClientMrpack,
	getLocalServer,
	openLocalServerFolder,
	powerLocalServer,
} from '@/platform/app-lib/local-server/commands'
import { startJoinServer } from '@/platform/app-lib/worlds/commands'
import { injectAppEvents } from '@/providers/app-events'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const { serverId, server, powerState } = injectModrinthServerContext()
const router = useRouter()
const queryClient = useQueryClient()
const appEvents = injectAppEvents()

const messages = defineMessages({
	connectTitle: {
		id: 'servers.local.play.connect.title',
		defaultMessage: 'Join your local server',
	},
	connectDescription: {
		id: 'servers.local.play.connect.description',
		defaultMessage:
			'Launch Minecraft directly into this server or copy an address to share with friends.',
	},
	thisPcAddress: {
		id: 'servers.local.play.address.this-pc',
		defaultMessage: 'This PC',
	},
	lanAddress: {
		id: 'servers.local.play.address.lan',
		defaultMessage: 'Local network (LAN)',
	},
	statusRunning: {
		id: 'servers.local.play.status.running',
		defaultMessage: 'Running',
	},
	statusStarting: {
		id: 'servers.local.play.status.starting',
		defaultMessage: 'Starting',
	},
	statusStopped: {
		id: 'servers.local.play.status.stopped',
		defaultMessage: 'Stopped',
	},
	instanceLabel: {
		id: 'servers.local.play.instance.label',
		defaultMessage: 'Client instance',
	},
	instancePlaceholder: {
		id: 'servers.local.play.instance.placeholder',
		defaultMessage: 'Select an instance from your library',
	},
	noMatchingInstance: {
		id: 'servers.local.play.instance.empty',
		defaultMessage: 'No installed instances found. Create a matching client instance below.',
	},
	playNow: {
		id: 'servers.local.play.button.play',
		defaultMessage: 'Play on server',
	},
	startAndPlay: {
		id: 'servers.local.play.button.start-and-play',
		defaultMessage: 'Start server & play',
	},
	shareTitle: {
		id: 'servers.local.play.share.title',
		defaultMessage: 'Client pack & friends',
	},
	shareDescription: {
		id: 'servers.local.play.share.description',
		defaultMessage:
			'Create a matching client instance for yourself or export a .mrpack file to send to friends.',
	},
	createInstanceButton: {
		id: 'servers.local.play.button.create-instance',
		defaultMessage: 'Create client instance',
	},
	exportMrpackButton: {
		id: 'servers.local.play.button.export-mrpack',
		defaultMessage: 'Export .mrpack for friends',
	},
	openFolderButton: {
		id: 'servers.local.play.button.open-folder',
		defaultMessage: 'Open server folder',
	},
	exportSuccessTitle: {
		id: 'servers.local.play.export.success-title',
		defaultMessage: 'Client modpack exported',
	},
	exportSuccessText: {
		id: 'servers.local.play.export.success-text',
		defaultMessage: 'Saved to {path}',
	},
	createdInstanceTitle: {
		id: 'servers.local.play.create-instance.success-title',
		defaultMessage: 'Client instance created',
	},
	compatibleBadge: {
		id: 'servers.local.play.compatible',
		defaultMessage: 'Compatible',
	},
})

const { data: localStatus } = useQuery({
	queryKey: computed(() => ['servers', 'local-status', serverId]),
	queryFn: () => getLocalServer(serverId),
	refetchInterval: 5000,
	networkMode: 'always',
})

const { data: instances = [], refetch: refetchInstances } = useQuery({
	queryKey: ['instances', 'list', 'local-play'],
	queryFn: () => listInstances(),
	networkMode: 'always',
})

const isRunning = computed(() => powerState.value === 'running')
const isStarting = computed(() => powerState.value === 'starting')

const thisPcAddress = computed(() => {
	const port = localStatus.value?.config.port ?? server.value?.net?.port ?? 25565
	return port === 25565 ? 'localhost' : `localhost:${port}`
})

const lanAddress = computed(() => {
	const ip = localStatus.value?.lanIp
	if (!ip || !localStatus.value?.config.allowNetwork) return null
	const port = localStatus.value.config.port
	return port === 25565 ? ip : `${ip}:${port}`
})

const serverGameVersion = computed(
	() => localStatus.value?.config.version || server.value?.mc_version || '',
)
const serverLoader = computed(() => localStatus.value?.config.loader ?? 'vanilla')
const clientLoaderForServer = computed(() => {
	const loader = serverLoader.value
	if (loader === 'paper' || loader === 'purpur') return 'vanilla'
	return loader
})

function scoreInstance(inst: GameInstance): number {
	let score = 0
	const modpackPid = localStatus.value?.config.modpackProjectId
	if (modpackPid && inst.link?.project_id === modpackPid) score += 100
	if (serverGameVersion.value && inst.game_version === serverGameVersion.value) score += 20
	if (inst.loader === clientLoaderForServer.value) score += 10
	if (inst.install_stage === 'installed') score += 5
	return score
}

const sortedInstances = computed(() =>
	[...instances.value]
		.filter((inst) => inst.install_stage === 'installed')
		.sort((a, b) => scoreInstance(b) - scoreInstance(a)),
)

const instanceOptions = computed(() =>
	sortedInstances.value.map((inst) => {
		const isExact =
			serverGameVersion.value &&
			inst.game_version === serverGameVersion.value &&
			(clientLoaderForServer.value === 'vanilla' || inst.loader === clientLoaderForServer.value)
		const suffix = `${inst.game_version} · ${inst.loader}${isExact ? ` (${formatMessage(messages.compatibleBadge)})` : ''}`
		return {
			value: inst.id,
			label: `${inst.name} — ${suffix}`,
		}
	}),
)

const selectedInstanceId = ref<string | undefined>(undefined)

watch(
	sortedInstances,
	(list) => {
		if (!selectedInstanceId.value && list.length > 0) {
			selectedInstanceId.value = list[0].id
		}
	},
	{ immediate: true },
)

const selectedInstanceLabel = computed(
	() => instanceOptions.value.find((o) => o.value === selectedInstanceId.value)?.label,
)

const joining = ref(false)
const exporting = ref(false)
const creatingInstance = ref(false)

async function joinLocalServer() {
	if (joining.value || !selectedInstanceId.value) return
	joining.value = true
	try {
		if (!isRunning.value && !isStarting.value) {
			await powerLocalServer(serverId, 'Start')
		}
		const name = localStatus.value?.config.name ?? server.value?.name ?? 'Local Server'
		await ensureManagedServerWorldExists(selectedInstanceId.value, name, thisPcAddress.value)
		await startJoinServer(selectedInstanceId.value, thisPcAddress.value)
	} catch (error) {
		handleSevereError(error, { instanceId: selectedInstanceId.value })
	} finally {
		joining.value = false
	}
}

async function createMatchingInstance() {
	if (creatingInstance.value || !serverGameVersion.value) return
	creatingInstance.value = true
	try {
		const name = localStatus.value?.config.name ?? server.value?.name ?? 'Local Server'
		const loader = clientLoaderForServer.value
		const loaderVersion =
			loader === 'vanilla' ? null : (localStatus.value?.config.loaderVersion ?? null)
		const job = await install_create_instance({
			name: `${name} (Client)`,
			gameVersion: serverGameVersion.value,
			loader,
			loaderVersion,
			iconPath: null,
		})
		const instanceId = installJobInstanceId(job)
		if (instanceId) {
			await wait_for_install_job(appEvents, job.job_id)
			await ensureManagedServerWorldExists(instanceId, name, thisPcAddress.value)
			await refetchInstances()
			selectedInstanceId.value = instanceId
			void queryClient.invalidateQueries({ queryKey: ['instances'] })
			addNotification({
				type: 'success',
				title: formatMessage(messages.createdInstanceTitle),
				text: `${name} (Client)`,
			})
			await router.push(`/instance/${encodeURIComponent(instanceId)}`)
		}
	} catch (error) {
		handleError(error)
	} finally {
		creatingInstance.value = false
	}
}

async function exportMrpack() {
	if (exporting.value) return
	const safeName = (localStatus.value?.config.name ?? 'local-server')
		.replace(/[^a-zA-Z0-9._ -]/g, '')
		.trim()
	const outputPath = await save({
		defaultPath: `${safeName || 'local-server'}.mrpack`,
		filters: [{ name: 'Modrinth Modpack', extensions: ['mrpack'] }],
	})
	if (!outputPath) return
	exporting.value = true
	try {
		await exportLocalServerClientMrpack(serverId, outputPath)
		addNotification({
			type: 'success',
			title: formatMessage(messages.exportSuccessTitle),
			text: formatMessage(messages.exportSuccessText, { path: outputPath }),
		})
	} catch (error) {
		handleError(error)
	} finally {
		exporting.value = false
	}
}

function openFolder() {
	if (localStatus.value?.directory) {
		void openLocalServerFolder(localStatus.value.directory)
	}
}
</script>

<template>
	<div class="flex flex-col gap-6">
		<section class="card-surface flex flex-col gap-5 rounded-2xl border-surface-5 bg-bg-raised p-6">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="flex flex-col gap-1">
					<h2 class="m-0 text-xl font-semibold text-contrast">
						{{ formatMessage(messages.connectTitle) }}
					</h2>
					<p class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.connectDescription) }}
					</p>
				</div>
				<TagItem
					:class="
						isRunning
							? 'border !border-solid border-green bg-highlight-green !font-medium'
							: isStarting
								? 'border !border-solid border-orange bg-highlight-orange !font-medium'
								: 'border !border-solid border-surface-5 bg-surface-3 !font-medium'
					"
					:style="
						isRunning
							? '--_color: var(--color-green)'
							: isStarting
								? '--_color: var(--color-orange)'
								: ''
					"
				>
					<CheckCircleIcon v-if="isRunning" class="size-4" aria-hidden="true" />
					<SpinnerIcon v-else-if="isStarting" class="size-4 animate-spin" aria-hidden="true" />
					<ServerIcon v-else class="size-4" aria-hidden="true" />
					{{
						isRunning
							? formatMessage(messages.statusRunning)
							: isStarting
								? formatMessage(messages.statusStarting)
								: formatMessage(messages.statusStopped)
					}}
				</TagItem>
			</div>

			<div class="flex flex-col gap-3 rounded-xl bg-surface-2 p-4">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<span class="text-sm font-medium text-secondary">
						{{ formatMessage(messages.thisPcAddress) }}
					</span>
					<CopyCode :text="thisPcAddress" />
				</div>
				<div v-if="lanAddress" class="flex flex-wrap items-center justify-between gap-2">
					<span class="flex items-center gap-1.5 text-sm font-medium text-secondary">
						<GlobeIcon class="size-4" aria-hidden="true" />
						{{ formatMessage(messages.lanAddress) }}
					</span>
					<CopyCode :text="lanAddress" />
				</div>
			</div>

			<div class="flex flex-col gap-3">
				<label for="local-play-instance" class="text-sm font-semibold text-contrast">
					{{ formatMessage(messages.instanceLabel) }}
				</label>
				<div v-if="instanceOptions.length > 0" class="flex flex-col gap-3 sm:flex-row">
					<Combobox
						id="local-play-instance"
						v-model="selectedInstanceId"
						name="local-play-instance"
						:options="instanceOptions"
						:display-value="selectedInstanceLabel ?? formatMessage(messages.instancePlaceholder)"
						trigger-type="base"
						class="min-w-0 flex-1"
					/>
					<Button
						type="colored"
						color="brand"
						size="lg"
						class="shrink-0"
						:loading="joining"
						:disabled="!selectedInstanceId"
						@click="joinLocalServer"
					>
						<PlayIcon aria-hidden="true" />
						{{ isRunning ? formatMessage(messages.playNow) : formatMessage(messages.startAndPlay) }}
					</Button>
				</div>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.noMatchingInstance) }}
				</p>
			</div>
		</section>

		<section class="card-surface flex flex-col gap-4 rounded-2xl border-surface-5 bg-bg-raised p-6">
			<div class="flex flex-col gap-1">
				<h2 class="m-0 text-xl font-semibold text-contrast">
					{{ formatMessage(messages.shareTitle) }}
				</h2>
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.shareDescription) }}
				</p>
			</div>

			<div class="flex flex-wrap gap-2.5">
				<Button
					type="outlined"
					:loading="creatingInstance"
					:disabled="!serverGameVersion"
					@click="createMatchingInstance"
				>
					<PlusIcon aria-hidden="true" />
					{{ formatMessage(messages.createInstanceButton) }}
				</Button>
				<Button
					type="outlined"
					:loading="exporting"
					:disabled="!serverGameVersion"
					@click="exportMrpack"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(messages.exportMrpackButton) }}
				</Button>
				<Button type="outlined" @click="openFolder">
					<FolderOpenIcon aria-hidden="true" />
					{{ formatMessage(messages.openFolderButton) }}
				</Button>
			</div>
		</section>
	</div>
</template>
