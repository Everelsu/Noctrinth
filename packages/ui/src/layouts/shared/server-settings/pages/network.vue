<template>
	<div>
		<Teleport to="body">
			<div class="relative z-[100]">
				<NewModal ref="editAllocationModal" header="Edit allocation" width="550px">
					<form class="flex w-full flex-col gap-2" @submit.prevent="editAllocation">
						<label for="edit-allocation-name" class="font-semibold text-contrast">
							{{ formatMessage(hostingMessages.name) }}
						</label>
						<Input
							id="edit-allocation-name"
							ref="editAllocationInput"
							v-model="editAllocationName"
							v-tooltip="advancedActionTooltip"
							wrapper-class="w-full"
							:maxlength="32"
							:disabled="!canUseAdvancedSettings"
							:placeholder="formatMessage(hostingMessages.allocationExample)"
						/>
						<div class="mb-1 mt-4 flex justify-end gap-2.5">
							<Button @click="editAllocationModal?.hide()">{{
								formatMessage(hostingMessages.cancel)
							}}</Button>
							<Button
								v-tooltip="advancedActionTooltip"
								type="colored"
								color="brand"
								:disabled="!editAllocationName || creatingAllocation || !canUseAdvancedSettings"
								native-type="submit"
							>
								<SaveIcon /> {{ formatMessage(hostingMessages.updatePort) }}
							</Button>
						</div>
					</form>
				</NewModal>

				<ConfirmModal
					ref="confirmDeleteModal"
					:title="formatMessage(hostingMessages.deletePort)"
					:description="`You are deleting the allocation ${allocationToDelete}. This cannot be reserved again. Are you sure you want to proceed?`"
					proceed-label="Delete"
					@proceed="confirmDeleteAllocation"
				/>
			</div>
		</Teleport>

		<div class="relative w-full">
			<div v-if="isLocalServer" class="flex flex-col gap-6">
				<div class="flex flex-col gap-2.5">
					<label for="local-network-port" class="text-lg font-semibold text-contrast">
						{{ formatMessage(localNetworkMessages.portTitle) }}
					</label>
					<div class="flex flex-wrap items-center gap-2.5">
						<Input
							id="local-network-port"
							v-model="localPort"
							type="number"
							:min="1"
							:max="65535"
							:step="1"
							wrapper-class="w-40"
						/>
						<Button
							type="colored"
							color="brand"
							:loading="savingLocalNetwork"
							:disabled="!localNetworkChanged || localPortInvalid"
							@click="saveLocalNetwork"
						>
							<SaveIcon aria-hidden="true" />
							{{ formatMessage(localNetworkMessages.saveButton) }}
						</Button>
					</div>
					<span class="text-sm text-secondary">
						{{ formatMessage(localNetworkMessages.portDescription) }}
					</span>
				</div>

				<div class="flex items-center justify-between gap-4">
					<label for="local-allow-network" class="flex flex-col gap-1">
						<span class="text-lg font-semibold text-contrast">
							{{ formatMessage(localNetworkMessages.lanTitle) }}
						</span>
						<span class="text-sm text-secondary">
							{{ formatMessage(localNetworkMessages.lanDescription) }}
						</span>
					</label>
					<Toggle id="local-allow-network" v-model="localAllowNetwork" class="flex-none" />
				</div>

				<div class="flex items-center justify-between gap-4">
					<label for="local-upnp-enabled" class="flex flex-col gap-1">
						<span class="text-lg font-semibold text-contrast">
							{{ formatMessage(localNetworkMessages.upnpTitle) }}
						</span>
						<span class="text-sm text-secondary">
							{{ formatMessage(localNetworkMessages.upnpDescription) }}
						</span>
					</label>
					<Toggle
						id="local-upnp-enabled"
						v-model="localUpnpEnabled"
						class="flex-none"
						:disabled="!localAllowNetwork"
					/>
				</div>

				<div class="flex flex-col gap-2.5">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<span class="text-lg font-semibold text-contrast">
							{{ formatMessage(localNetworkMessages.addressesTitle) }}
						</span>
						<Button size="sm" :loading="checkingLocalNetwork" @click="runLocalNetworkCheck">
							<RefreshCwIcon class="size-4" aria-hidden="true" />
							{{ formatMessage(localNetworkMessages.checkNetworkButton) }}
						</Button>
					</div>

					<div
						class="card-surface flex flex-col gap-3 border-surface-5 p-4"
						:class="cardSurfaceClass"
					>
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-sm font-medium text-secondary">
								{{ formatMessage(localNetworkMessages.thisPcLabel) }}
							</span>
							<CopyCode :text="thisPcAddress" />
						</div>
						<div
							v-if="localNetworkConfig?.lanIp"
							class="flex flex-wrap items-center justify-between gap-2"
						>
							<span class="text-sm font-medium text-secondary">
								{{ formatMessage(localNetworkMessages.lanLabel) }}
							</span>
							<CopyCode :text="lanAddress" />
						</div>
						<div v-if="externalAddress" class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-sm font-medium text-secondary">
								{{ formatMessage(localNetworkMessages.externalLabel) }}
							</span>
							<CopyCode :text="externalAddress" />
						</div>
						<div
							v-if="localNetworkCheck?.cgnatSuspected"
							class="rounded-xl border border-solid border-orange bg-highlight-orange p-3 text-sm text-primary"
						>
							{{ formatMessage(localNetworkMessages.cgnatWarning) }}
						</div>

						<div
							v-if="localNetworkCheck"
							class="mt-1 flex flex-col gap-2 border-0 border-t border-solid border-surface-5 pt-3"
						>
							<div class="flex flex-wrap items-center gap-2">
								<TagItem
									:class="
										localNetworkCheck.portAvailable
											? 'border !border-solid border-green bg-highlight-green !font-medium'
											: 'border !border-solid border-red bg-highlight-red !font-medium'
									"
									:style="
										localNetworkCheck.portAvailable
											? '--_color: var(--color-green)'
											: '--_color: var(--color-red)'
									"
								>
									<CheckCircleIcon
										v-if="localNetworkCheck.portAvailable"
										class="size-4"
										aria-hidden="true"
									/>
									<XCircleIcon v-else class="size-4" aria-hidden="true" />
									{{
										localNetworkCheck.portAvailable
											? formatMessage(localNetworkMessages.portAvailableStatus)
											: formatMessage(localNetworkMessages.portBusyStatus)
									}}
								</TagItem>
								<TagItem
									:class="
										localNetworkCheck.upnpAvailable
											? 'border !border-solid border-green bg-highlight-green !font-medium'
											: 'border !border-solid border-surface-5 bg-surface-3 !font-medium'
									"
									:style="localNetworkCheck.upnpAvailable ? '--_color: var(--color-green)' : ''"
								>
									<CheckCircleIcon
										v-if="localNetworkCheck.upnpAvailable"
										class="size-4"
										aria-hidden="true"
									/>
									<InfoIcon v-else class="size-4" aria-hidden="true" />
									{{
										localNetworkCheck.upnpMapped
											? formatMessage(localNetworkMessages.upnpMappedStatus)
											: localNetworkCheck.upnpAvailable
												? formatMessage(localNetworkMessages.upnpAvailableStatus)
												: formatMessage(localNetworkMessages.upnpUnavailableStatus)
									}}
								</TagItem>
							</div>
							<span v-if="localNetworkCheck.message" class="text-xs text-secondary">
								{{ localNetworkCheck.message }}
							</span>
						</div>
					</div>
				</div>
			</div>

			<div
				v-else-if="allocationsError"
				class="flex w-full flex-col items-center justify-center gap-4 p-4"
			>
				<div
					class="flex max-w-lg flex-col items-center rounded-3xl bg-bg-raised p-6"
					:class="isApp ? 'shadow-none' : 'shadow-xl'"
				>
					<div class="flex flex-col items-center text-center">
						<div class="flex flex-col items-center gap-4">
							<div class="grid place-content-center rounded-full bg-bg-orange p-4">
								<IssuesIcon class="size-12 text-orange" />
							</div>
							<h1 class="m-0 mb-2 w-fit text-4xl font-semibold">
								{{ formatMessage(hostingMessages.networkError) }}
							</h1>
						</div>
						<p class="text-md text-secondary">
							{{ formatMessage(hostingMessages.networkDetails) }}
							<span class="break-all font-mono">{{
								allocationsError?.message ?? 'Unknown error'
							}}</span>
						</p>
						<Button
							type="colored"
							color="brand"
							size="xl"
							class="mt-6 !w-full"
							@click="() => refetchAllocations()"
							>{{ formatMessage(hostingMessages.retry) }}</Button
						>
					</div>
				</div>
			</div>
			<div v-else-if="data" class="flex h-full w-full flex-col justify-between gap-4">
				<div class="flex h-full flex-col gap-6">
					<!-- Allocations section -->
					<div class="flex flex-col gap-2.5">
						<span class="text-lg font-semibold text-contrast">{{
							formatMessage(hostingMessages.ports)
						}}</span>

						<div class="flex w-full flex-col gap-2 sm:flex-row sm:items-center">
							<Input
								v-model="createAllocationName"
								v-tooltip="advancedActionTooltip"
								wrapper-class="w-full sm:w-auto sm:grow sm:max-w-[400px]"
								:maxlength="32"
								:disabled="!canUseAdvancedSettings"
								:placeholder="formatMessage(hostingMessages.allocationExample)"
							/>

							<Button
								v-tooltip="createAllocationTooltip"
								type="colored"
								color="brand"
								class="!w-full sm:!w-auto"
								:disabled="!createAllocationName || creatingAllocation || !canUseAdvancedSettings"
								@click="addNewAllocation"
							>
								<PlusIcon />
								<span>{{ formatMessage(hostingMessages.createPort) }}</span>
							</Button>
						</div>

						<div class="flex flex-col gap-3 sm:hidden">
							<div
								v-for="row in allocationRows"
								:key="row.port"
								class="card-surface flex min-w-0 flex-col gap-3 rounded-[20px] border-surface-5 p-4"
								:class="cardSurfaceClass"
							>
								<div class="flex min-w-0 items-center justify-between gap-2">
									<TagItem v-if="row.primary" class="!font-medium">{{
										formatMessage(hostingMessages.primary)
									}}</TagItem>
									<span v-else class="min-w-0 truncate font-semibold">{{ row.name }}</span>
									<div class="flex shrink-0 items-center gap-2">
										<IconButton
											type="quiet"
											:label="formatMessage(hostingMessages.copyValue)"
											@click="copyText(`${serverIP}:${row.port}`)"
										>
											<CopyIcon />
										</IconButton>
										<template v-if="!row.primary">
											<IconButton
												v-tooltip="advancedActionTooltip"
												type="quiet"
												:label="advancedActionTooltip"
												:disabled="!canUseAdvancedSettings"
												@click="showEditAllocationModal(row.port)"
											>
												<PencilIcon />
											</IconButton>
											<IconButton
												v-tooltip="advancedActionTooltip"
												type="outlined"
												:label="advancedActionTooltip"
												:disabled="!canUseAdvancedSettings"
												class="!text-red [&>svg]:!text-red !shadow-[inset_0_0_0_1px_var(--color-red)]"
												@click="showConfirmDeleteModal(row.port)"
											>
												<TrashIcon />
											</IconButton>
										</template>
									</div>
								</div>
								<div class="flex flex-col gap-1">
									<span class="text-sm font-semibold text-secondary">{{
										formatMessage(hostingMessages.port)
									}}</span>
									<span class="font-medium">{{ row.port }}</span>
								</div>
							</div>
						</div>

						<Table
							class="hidden sm:block"
							:class="{ 'shadow-none': isApp }"
							:columns="allocationColumns"
							:data="allocationRows"
							row-key="port"
						>
							<template #cell-name="{ row }">
								<TagItem v-if="row.primary" class="!font-medium">{{
									formatMessage(hostingMessages.primary)
								}}</TagItem>
								<span v-else class="font-semibold">{{ row.name }}</span>
							</template>
							<template #cell-port="{ row }">
								<span class="font-medium">{{ row.port }}</span>
							</template>
							<template #cell-actions="{ row }">
								<div class="flex items-center justify-end gap-2">
									<IconButton
										type="quiet"
										:label="formatMessage(hostingMessages.copyValue)"
										@click="copyText(`${serverIP}:${row.port}`)"
									>
										<CopyIcon />
									</IconButton>
									<template v-if="!row.primary">
										<IconButton
											v-tooltip="advancedActionTooltip"
											type="quiet"
											:label="advancedActionTooltip"
											:disabled="!canUseAdvancedSettings"
											@click="showEditAllocationModal(row.port)"
										>
											<PencilIcon />
										</IconButton>
										<IconButton
											v-tooltip="advancedActionTooltip"
											type="outlined"
											:label="advancedActionTooltip"
											:disabled="!canUseAdvancedSettings"
											class="!text-red [&>svg]:!text-red !shadow-[inset_0_0_0_1px_var(--color-red)]"
											@click="showConfirmDeleteModal(row.port)"
										>
											<TrashIcon />
										</IconButton>
									</template>
								</div>
							</template>
						</Table>
						<span>
							{{ formatMessage(hostingMessages.extraPorts) }}
						</span>
					</div>

					<!-- DNS records section -->
					<div class="flex flex-col gap-2.5">
						<label for="user-domain" class="flex flex-col gap-2">
							<span class="text-lg font-semibold text-contrast">{{
								formatMessage(hostingMessages.dns)
							}}</span>
						</label>
						<div class="flex w-full flex-col gap-2 sm:flex-row sm:items-center">
							<Input
								id="user-domain"
								v-model="userDomain"
								wrapper-class="w-full sm:w-auto sm:grow sm:max-w-[400px]"
								:maxlength="64"
								:placeholder="exampleDomain"
							/>

							<Button
								class="!w-full sm:!w-auto"
								:disabled="userDomain == ''"
								@click="exportDnsRecords"
							>
								<UploadIcon />
								<span>{{ formatMessage(hostingMessages.exportDns) }}</span>
							</Button>
						</div>

						<div class="flex flex-col gap-3 sm:hidden">
							<div
								v-for="record in dnsRecords"
								:key="`${record.type}-${record.name}`"
								class="card-surface flex min-w-0 flex-col gap-3 rounded-[20px] border-surface-5 p-4"
								:class="cardSurfaceClass"
							>
								<TagItem
									v-if="record.type === 'SRV'"
									class="w-fit border border-purple bg-highlight-purple !font-medium"
									:style="`--_color: var(--color-purple)`"
								>
									{{ record.type }}
								</TagItem>
								<TagItem
									v-else
									class="w-fit border border-blue bg-highlight-blue !font-medium"
									:style="`--_color: var(--color-blue)`"
								>
									{{ record.type }}
								</TagItem>
								<div class="flex min-w-0 flex-col gap-1">
									<span class="text-sm font-semibold text-secondary">{{
										formatMessage(hostingMessages.name)
									}}</span>
									<CopyCode :text="record.name" class="max-w-full [&>span]:break-all" />
								</div>
								<div class="flex min-w-0 flex-col gap-1">
									<span class="text-sm font-semibold text-secondary">{{
										formatMessage(hostingMessages.content)
									}}</span>
									<CopyCode :text="record.content" class="max-w-full [&>span]:break-all" />
								</div>
							</div>
						</div>

						<Table
							class="hidden sm:block"
							:class="{ 'shadow-none': isApp }"
							:columns="dnsColumns"
							:data="dnsRecords"
						>
							<template #cell-type="{ row }">
								<TagItem
									v-if="row.type === 'SRV'"
									class="border border-purple bg-highlight-purple !font-medium"
									:style="`--_color: var(--color-purple)`"
								>
									{{ row.type }}
								</TagItem>
								<TagItem
									v-else
									class="border border-blue bg-highlight-blue !font-medium"
									:style="`--_color: var(--color-blue)`"
								>
									{{ row.type }}
								</TagItem>
							</template>
							<template #cell-name="{ row }">
								<span
									class="block cursor-pointer truncate pr-8 font-semibold"
									@click="copyText(row.name)"
								>
									{{ row.name }}
								</span>
							</template>
							<template #cell-content="{ row }">
								<span
									class="block cursor-pointer truncate pr-8 font-semibold"
									@click="copyText(row.content)"
								>
									{{ row.content }}
								</span>
							</template>
						</Table>

						<span>
							{{ formatMessage(hostingMessages.domain) }}
						</span>
					</div>
				</div>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	CheckCircleIcon,
	CopyIcon,
	InfoIcon,
	IssuesIcon,
	PencilIcon,
	PlusIcon,
	RefreshCwIcon,
	SaveIcon,
	TrashIcon,
	UploadIcon,
	XCircleIcon,
} from '@modrinth/assets'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, ref, watch } from 'vue'

import { ConfirmModal, CopyCode, Input, NewModal, Table, TagItem } from '#ui/components'
import type { TableColumn } from '#ui/components/base'
import { Button, IconButton } from '#ui/components/base/buttons'
import Toggle from '#ui/components/base/Toggle.vue'
import { hostingMessages } from '#ui/composables/hosting-messages'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { useServerPermissions } from '#ui/composables/server-permissions'
import { injectServerSettings } from '#ui/layouts/shared/server-settings/providers/server-settings'
import {
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
} from '#ui/providers'

const { addNotification } = injectNotificationManager()
const { server, serverId } = injectModrinthServerContext()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const { formatMessage } = useVIntl()
const isLocalServer = computed(() => serverId.startsWith('local-'))

const localNetworkMessages = defineMessages({
	portTitle: {
		id: 'servers.settings.network.local.port.title',
		defaultMessage: 'Server port',
	},
	portDescription: {
		id: 'servers.settings.network.local.port.description',
		defaultMessage:
			'TCP port used by the Minecraft server (default: 25565). Restart after changing.',
	},
	lanTitle: {
		id: 'servers.settings.network.local.lan.title',
		defaultMessage: 'Allow connections over the network',
	},
	lanDescription: {
		id: 'servers.settings.network.local.lan.description',
		defaultMessage: 'Bind to all network interfaces (0.0.0.0) so players on your LAN can join.',
	},
	addressesTitle: {
		id: 'servers.settings.network.local.addresses.title',
		defaultMessage: 'Connection addresses',
	},
	thisPcLabel: {
		id: 'servers.settings.network.local.addresses.this-pc',
		defaultMessage: 'This PC',
	},
	lanLabel: {
		id: 'servers.settings.network.local.addresses.lan',
		defaultMessage: 'Local network (LAN)',
	},
	externalLabel: {
		id: 'servers.settings.network.local.addresses.external',
		defaultMessage: 'Public IP (UPnP)',
	},
	upnpTitle: {
		id: 'servers.settings.network.local.upnp.title',
		defaultMessage: 'Automatic port forwarding (UPnP)',
	},
	upnpDescription: {
		id: 'servers.settings.network.local.upnp.description',
		defaultMessage:
			'Ask your router to forward the server port automatically while the server is running so friends outside your LAN can join.',
	},
	checkNetworkButton: {
		id: 'servers.settings.network.local.check-button',
		defaultMessage: 'Check port & UPnP',
	},
	portAvailableStatus: {
		id: 'servers.settings.network.local.status.port-available',
		defaultMessage: 'Port is ready to use.',
	},
	portBusyStatus: {
		id: 'servers.settings.network.local.status.port-busy',
		defaultMessage: 'Port is already in use by another application.',
	},
	upnpMappedStatus: {
		id: 'servers.settings.network.local.status.upnp-mapped',
		defaultMessage: 'UPnP router found and port forwarding succeeded.',
	},
	upnpAvailableStatus: {
		id: 'servers.settings.network.local.status.upnp-available',
		defaultMessage: 'UPnP router detected.',
	},
	upnpUnavailableStatus: {
		id: 'servers.settings.network.local.status.upnp-unavailable',
		defaultMessage: 'UPnP router not detected (you may need manual port forwarding or a tunnel).',
	},
	saveButton: {
		id: 'servers.settings.network.local.save',
		defaultMessage: 'Save',
	},
	savedTitle: {
		id: 'servers.settings.network.local.saved-title',
		defaultMessage: 'Network settings saved',
	},
	cgnatWarning: {
		id: 'servers.settings.network.local.cgnat-warning',
		defaultMessage:
			'Your ISP appears to use CGNAT (carrier-grade NAT / private WAN IP). UPnP port forwarding will not be reachable from the internet — use a tunnel such as playit.gg, Radmin VPN, or ZeroTier.',
	},
})

const localNetHelper = client.archon.servers_v0 as unknown as {
	getLocalConfig?: (id: string) => Promise<{
		directory: string
		memoryMib: number
		maxMemoryMib: number
		port: number
		allowNetwork: boolean
		upnpEnabled?: boolean
		javaMajor: number
		lanIp: string | null
		running: boolean
	}>
	updateLocalConfig?: (
		id: string,
		patch: { port?: number; allowNetwork?: boolean; upnpEnabled?: boolean },
	) => Promise<void>
	checkLocalNetwork?: (
		id: string,
		tryMap?: boolean,
	) => Promise<{
		lanIp: string | null
		externalIp: string | null
		publicIp?: string | null
		cgnatSuspected?: boolean
		upnpAvailable: boolean
		upnpMapped: boolean
		portAvailable: boolean
		message: string | null
	}>
}

const { data: localNetworkConfig, refetch: refetchLocalNetworkConfig } = useQuery({
	queryKey: ['servers', 'local-config', serverId] as const,
	queryFn: () => localNetHelper.getLocalConfig!(serverId),
	enabled: computed(() => isLocalServer.value && Boolean(localNetHelper.getLocalConfig)),
})

const localPort = ref<number | undefined>(25565)
const localAllowNetwork = ref(true)
const localUpnpEnabled = ref(false)
const savingLocalNetwork = ref(false)
const checkingLocalNetwork = ref(false)
const localNetworkCheck = ref<{
	lanIp: string | null
	externalIp: string | null
	publicIp?: string | null
	cgnatSuspected?: boolean
	upnpAvailable: boolean
	upnpMapped: boolean
	portAvailable: boolean
	message: string | null
} | null>(null)

watch(
	localNetworkConfig,
	(cfg) => {
		if (cfg) {
			localPort.value = cfg.port
			localAllowNetwork.value = cfg.allowNetwork
			localUpnpEnabled.value = Boolean(cfg.upnpEnabled)
		}
	},
	{ immediate: true },
)

const thisPcAddress = computed(() => {
	const port = localPort.value ?? 25565
	return port === 25565 ? 'localhost' : `localhost:${port}`
})

const lanAddress = computed(() => {
	const ip = localNetworkConfig.value?.lanIp ?? '127.0.0.1'
	const port = localPort.value ?? 25565
	return port === 25565 ? ip : `${ip}:${port}`
})

const externalAddress = computed(() => {
	const ip = localNetworkCheck.value?.publicIp || localNetworkCheck.value?.externalIp
	if (!ip) return null
	const port = localPort.value ?? 25565
	return port === 25565 ? ip : `${ip}:${port}`
})

const localPortInvalid = computed(
	() =>
		localPort.value === undefined ||
		!Number.isInteger(localPort.value) ||
		localPort.value < 1 ||
		localPort.value > 65535,
)

const localNetworkChanged = computed(
	() =>
		localNetworkConfig.value !== undefined &&
		(localPort.value !== localNetworkConfig.value.port ||
			localAllowNetwork.value !== localNetworkConfig.value.allowNetwork ||
			localUpnpEnabled.value !== Boolean(localNetworkConfig.value.upnpEnabled)),
)

async function runLocalNetworkCheck() {
	if (checkingLocalNetwork.value || !localNetHelper.checkLocalNetwork) return
	checkingLocalNetwork.value = true
	try {
		localNetworkCheck.value = await localNetHelper.checkLocalNetwork(
			serverId,
			localUpnpEnabled.value && localAllowNetwork.value,
		)
	} catch (error) {
		addNotification({
			type: 'error',
			title: formatMessage(localNetworkMessages.checkNetworkButton),
			text: error instanceof Error ? error.message : String(error),
		})
	} finally {
		checkingLocalNetwork.value = false
	}
}

async function saveLocalNetwork() {
	if (savingLocalNetwork.value || localPortInvalid.value || localPort.value === undefined) return
	savingLocalNetwork.value = true
	try {
		await localNetHelper.updateLocalConfig?.(serverId, {
			port: localPort.value,
			allowNetwork: localAllowNetwork.value,
			upnpEnabled: localAllowNetwork.value && localUpnpEnabled.value,
		})
		await Promise.all([
			refetchLocalNetworkConfig(),
			queryClient.invalidateQueries({ queryKey: ['servers', 'detail', serverId] }),
			queryClient.invalidateQueries({ queryKey: ['servers', 'v1', 'detail', serverId] }),
		])
		addNotification({
			type: 'success',
			title: formatMessage(localNetworkMessages.savedTitle),
		})
	} catch (error) {
		addNotification({
			type: 'error',
			title: formatMessage(localNetworkMessages.portTitle),
			text: error instanceof Error ? error.message : String(error),
		})
	} finally {
		savingLocalNetwork.value = false
	}
}
const { canUseAdvancedSettings, permissionDeniedMessage } = useServerPermissions()
const { isApp } = injectServerSettings()
const cardSurfaceClass = computed(() => (isApp.value ? 'shadow-none' : 'bg-surface-2'))

const data = server

const serverIP = ref(data?.value?.net?.ip ?? '')
const serverPrimaryPort = ref(data?.value?.net?.port ?? 0)
const userDomain = ref('')
const exampleDomain = 'play.example.com'

const {
	data: allocationsData,
	error: allocationsError,
	refetch: refetchAllocations,
} = useQuery({
	queryKey: ['servers', 'allocations', serverId] as const,
	queryFn: () => client.archon.servers_v0.getAllocations(serverId),
	enabled: computed(() => !isLocalServer.value),
})
const allocations = allocationsData

const allocationColumns: TableColumn[] = [
	{ key: 'name', label: formatMessage(hostingMessages.name), width: '40%' },
	{ key: 'port', label: formatMessage(hostingMessages.port) },
	{ key: 'actions', label: formatMessage(hostingMessages.actions), width: '33%', align: 'right' },
]

const allocationRows = computed(() => {
	const primary = {
		name: 'Primary allocation',
		port: serverPrimaryPort.value,
		primary: true,
	}
	const extra = (allocations.value ?? []).map((a) => ({
		name: a.name,
		port: a.port,
		primary: false,
	}))
	return [primary, ...extra]
})

const dnsColumns: TableColumn[] = [
	{ key: 'type', label: formatMessage(hostingMessages.type), width: '20%' },
	{ key: 'name', label: formatMessage(hostingMessages.name), width: '35%' },
	{ key: 'content', label: formatMessage(hostingMessages.content) },
]

const editAllocationModal = ref<typeof NewModal>()
const confirmDeleteModal = ref<typeof ConfirmModal>()
const editAllocationInput = ref<HTMLInputElement | null>(null)
const createAllocationName = ref('')
const editAllocationName = ref('')
const newAllocationPort = ref(0)
const allocationToDelete = ref<number | null>(null)
const creatingAllocation = ref(false)
const advancedActionTooltip = computed(() =>
	canUseAdvancedSettings.value ? undefined : permissionDeniedMessage.value,
)
const createAllocationTooltip = computed(() => {
	if (!canUseAdvancedSettings.value) return permissionDeniedMessage.value
	if (!createAllocationName.value) return 'Enter a name to create an allocation'
	return undefined
})

const addNewAllocation = async () => {
	if (!canUseAdvancedSettings.value) return
	if (!createAllocationName.value) return
	creatingAllocation.value = true

	try {
		await client.archon.servers_v0.reserveAllocation(serverId, createAllocationName.value)
		await queryClient.invalidateQueries({ queryKey: ['servers', 'allocations', serverId] })

		createAllocationName.value = ''

		addNotification({
			type: 'success',
			title: formatMessage(hostingMessages.reserve),
			text: formatMessage(hostingMessages.reserved),
		})
	} catch (error) {
		console.error('Failed to reserve new allocation:', error)
	} finally {
		creatingAllocation.value = false
	}
}

const showEditAllocationModal = (port: number) => {
	if (!canUseAdvancedSettings.value) return
	newAllocationPort.value = port
	editAllocationName.value = allocations.value?.find((a) => a.port === port)?.name ?? ''
	editAllocationModal.value?.show()
	nextTick(() => {
		setTimeout(() => {
			editAllocationInput.value?.focus()
		}, 100)
	})
}

const showConfirmDeleteModal = (port: number) => {
	if (!canUseAdvancedSettings.value) return
	allocationToDelete.value = port
	confirmDeleteModal.value?.show()
}

const confirmDeleteAllocation = async () => {
	if (!canUseAdvancedSettings.value) return
	if (allocationToDelete.value === null) return

	await client.archon.servers_v0.deleteAllocation(serverId, allocationToDelete.value)
	await queryClient.invalidateQueries({ queryKey: ['servers', 'allocations', serverId] })

	addNotification({
		type: 'success',
		title: formatMessage(hostingMessages.remove),
		text: formatMessage(hostingMessages.removed),
	})

	allocationToDelete.value = null
}

const editAllocation = async () => {
	if (!canUseAdvancedSettings.value) return
	if (!editAllocationName.value) return
	creatingAllocation.value = true

	try {
		await client.archon.servers_v0.updateAllocation(
			serverId,
			newAllocationPort.value,
			editAllocationName.value,
		)
		await queryClient.invalidateQueries({ queryKey: ['servers', 'allocations', serverId] })

		editAllocationModal.value?.hide()
		editAllocationName.value = ''

		addNotification({
			type: 'success',
			title: formatMessage(hostingMessages.update),
			text: formatMessage(hostingMessages.updated),
		})
	} catch (error) {
		console.error('Failed to reserve new allocation:', error)
	} finally {
		creatingAllocation.value = false
	}
}

const dnsRecords = computed(() => {
	const domain = userDomain.value === '' ? exampleDomain : userDomain.value
	return [
		{
			type: 'A',
			name: `${domain}`,
			content: data.value?.net?.ip ?? '',
		},
		{
			type: 'SRV',
			name: `_minecraft._tcp.${domain}`,
			content: `0 10 ${data.value?.net?.port} ${domain}`,
		},
	]
})

type DnsRecord = {
	type: string
	name: string
	content: string
}

const exportDnsRecords = () => {
	const records = dnsRecords.value.reduce(
		(acc, record) => {
			const type = record.type
			if (!acc[type]) {
				acc[type] = []
			}
			acc[type].push(record)
			return acc
		},
		{} as Record<string, DnsRecord[]>,
	)

	const text = Object.entries(records)
		.map(([type, records]) => {
			return `; ${type} Records\n${records.map((record) => `${record.name}.\t1\tIN\t${record.type} ${record.content}${record.type === 'SRV' ? '.' : ''}`).join('\n')}\n`
		})
		.join('\n')
	const blob = new Blob([text], { type: 'text/plain' })
	const a = document.createElement('a')
	a.href = window.URL.createObjectURL(blob)
	a.download = `${userDomain.value}.txt`
	a.click()
	a.remove()
}

const copyText = (text: string) => {
	navigator.clipboard.writeText(text)
	addNotification({
		type: 'success',
		title: formatMessage(hostingMessages.textCopied),
		text: `${text} has been copied to your clipboard`,
	})
}
</script>
