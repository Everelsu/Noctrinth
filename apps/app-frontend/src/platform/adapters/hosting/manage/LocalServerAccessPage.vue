<script setup lang="ts">
import {
	BanIcon,
	CrownIcon,
	PlusIcon,
	RefreshCwIcon,
	ShieldIcon,
	TrashIcon,
	UsersIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	IconButton,
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
	Input,
	TagItem,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import {
	getLocalServer,
	getLocalServerAccessV2,
	type LocalServerPlayerAction,
	runLocalServerPlayerAction,
} from '@/platform/app-lib/local-server/commands'

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const { serverId, worldId, powerState } = injectModrinthServerContext()
const client = injectModrinthClient()
const queryClient = useQueryClient()

const messages = defineMessages({
	onlineTitle: {
		id: 'servers.local.access.online.title',
		defaultMessage: 'Online players',
	},
	onlineEmptyRunning: {
		id: 'servers.local.access.online.empty-running',
		defaultMessage: 'No players are currently online.',
	},
	onlineEmptyStopped: {
		id: 'servers.local.access.online.empty-stopped',
		defaultMessage: 'Start the server to see online players.',
	},
	kickButton: {
		id: 'servers.local.access.kick',
		defaultMessage: 'Kick',
	},
	operatorsTitle: {
		id: 'servers.local.access.operators.title',
		defaultMessage: 'Operators (OP)',
	},
	operatorsDescription: {
		id: 'servers.local.access.operators.description',
		defaultMessage: 'Players with administrator commands on this server (ops.json).',
	},
	operatorsEmpty: {
		id: 'servers.local.access.operators.empty',
		defaultMessage: 'No operators added yet.',
	},
	whitelistTitle: {
		id: 'servers.local.access.whitelist.title',
		defaultMessage: 'Whitelist',
	},
	whitelistDescription: {
		id: 'servers.local.access.whitelist.description',
		defaultMessage: 'Only allow listed players to join when whitelist is enabled (whitelist.json).',
	},
	whitelistToggleLabel: {
		id: 'servers.local.access.whitelist.toggle',
		defaultMessage: 'Require whitelist',
	},
	whitelistEmpty: {
		id: 'servers.local.access.whitelist.empty',
		defaultMessage: 'Whitelist is empty.',
	},
	bannedTitle: {
		id: 'servers.local.access.banned.title',
		defaultMessage: 'Banned players',
	},
	bannedDescription: {
		id: 'servers.local.access.banned.description',
		defaultMessage: 'Players blocked from joining this server (banned-players.json).',
	},
	bannedEmpty: {
		id: 'servers.local.access.banned.empty',
		defaultMessage: 'No banned players.',
	},
	usernamePlaceholder: {
		id: 'servers.local.access.username-placeholder',
		defaultMessage: 'Minecraft username...',
	},
	banReasonPlaceholder: {
		id: 'servers.local.access.ban-reason-placeholder',
		defaultMessage: 'Reason (optional)',
	},
	addButton: {
		id: 'servers.local.access.add',
		defaultMessage: 'Add',
	},
	banButton: {
		id: 'servers.local.access.ban',
		defaultMessage: 'Ban',
	},
	removeButton: {
		id: 'servers.local.access.remove',
		defaultMessage: 'Remove',
	},
	unbanButton: {
		id: 'servers.local.access.unban',
		defaultMessage: 'Unban',
	},
	refreshButton: {
		id: 'servers.local.access.refresh',
		defaultMessage: 'Refresh',
	},
	actionSuccess: {
		id: 'servers.local.access.action-success',
		defaultMessage: 'Updated player list',
	},
})

const isRunning = computed(() => powerState.value === 'running')

const { data: statusData, refetch: refetchStatus } = useQuery({
	queryKey: computed(() => ['servers', 'local-status', serverId]),
	queryFn: () => getLocalServer(serverId),
	refetchInterval: 5000,
	networkMode: 'always',
})

const { data: accessData, refetch: refetchAccess } = useQuery({
	queryKey: computed(() => ['servers', 'local-access', serverId]),
	queryFn: () => getLocalServerAccessV2(serverId),
	networkMode: 'always',
})

const { data: propsData, refetch: refetchProps } = useQuery({
	queryKey: computed(() => ['servers', 'properties', 'v1', serverId, worldId.value]),
	queryFn: () => client.archon.properties_v1.getProperties(serverId, worldId.value!),
	enabled: computed(() => Boolean(worldId.value)),
	networkMode: 'always',
})

const whitelistEnabled = computed(() => {
	const known = propsData.value?.known as Record<string, string> | undefined
	return known?.white_list === 'true'
})

const onlinePlayers = computed(() => statusData.value?.onlinePlayers ?? [])
const operators = computed(() => accessData.value?.operators ?? [])
const whitelist = computed(() => accessData.value?.whitelist ?? [])
const banned = computed(() => accessData.value?.banned ?? [])

const newOpName = ref('')
const newWhitelistName = ref('')
const newBanName = ref('')
const newBanReason = ref('')
const busy = ref(false)

async function refreshAll() {
	await Promise.all([refetchStatus(), refetchAccess(), refetchProps()])
}

async function toggleWhitelist(enabled: boolean) {
	if (!worldId.value || busy.value) return
	busy.value = true
	try {
		await client.archon.properties_v1.patchProperties(serverId, worldId.value, {
			known: {
				white_list: enabled ? 'true' : 'false',
				enforce_whitelist: enabled ? 'true' : 'false',
			},
		})
		await queryClient.invalidateQueries({
			queryKey: ['servers', 'properties', 'v1', serverId, worldId.value],
		})
	} catch (error) {
		handleError(error)
	} finally {
		busy.value = false
	}
}

async function perform(action: LocalServerPlayerAction, playerName: string, reason?: string) {
	const trimmed = playerName.trim()
	if (!trimmed || busy.value) return
	busy.value = true
	try {
		await runLocalServerPlayerAction(serverId, action, trimmed, reason?.trim() || null)
		await Promise.all([refetchAccess(), refetchStatus()])
		addNotification({
			type: 'success',
			title: formatMessage(messages.actionSuccess),
		})
	} catch (error) {
		handleError(error)
	} finally {
		busy.value = false
	}
}

async function addOperator() {
	const name = newOpName.value.trim()
	if (!name) return
	await perform('op', name)
	newOpName.value = ''
}

async function addWhitelist() {
	const name = newWhitelistName.value.trim()
	if (!name) return
	await perform('whitelist_add', name)
	newWhitelistName.value = ''
}

async function addBan() {
	const name = newBanName.value.trim()
	if (!name) return
	await perform('ban', name, newBanReason.value)
	newBanName.value = ''
	newBanReason.value = ''
}
</script>

<template>
	<div class="flex flex-col gap-6">
		<section class="card-surface flex flex-col gap-4 rounded-2xl border-surface-5 bg-bg-raised p-5">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex items-center gap-2.5">
					<UsersIcon class="size-5 text-brand" aria-hidden="true" />
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.onlineTitle) }}
					</h2>
					<TagItem v-if="isRunning && statusData?.playersOnline != null">
						{{ statusData.playersOnline }} / {{ statusData.playersMax ?? 20 }}
					</TagItem>
				</div>
				<Button size="sm" type="outlined" @click="refreshAll">
					<RefreshCwIcon class="size-4" aria-hidden="true" />
					{{ formatMessage(messages.refreshButton) }}
				</Button>
			</div>

			<div v-if="isRunning && onlinePlayers.length > 0" class="flex flex-col gap-2">
				<div
					v-for="player in onlinePlayers"
					:key="player.uuid || player.name"
					class="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-surface-2 px-3.5 py-2.5"
				>
					<div class="flex flex-col">
						<span class="font-semibold text-contrast">{{ player.name }}</span>
						<span v-if="player.uuid" class="font-mono text-xs text-secondary">{{
							player.uuid
						}}</span>
					</div>
					<div class="flex items-center gap-1.5">
						<Button size="sm" type="outlined" :disabled="busy" @click="perform('op', player.name)">
							<CrownIcon class="size-4" aria-hidden="true" />
							OP
						</Button>
						<Button
							size="sm"
							type="outlined"
							:disabled="busy"
							@click="perform('kick', player.name)"
						>
							<XIcon class="size-4" aria-hidden="true" />
							{{ formatMessage(messages.kickButton) }}
						</Button>
						<Button
							size="sm"
							type="outlined"
							color="red"
							:disabled="busy"
							@click="perform('ban', player.name)"
						>
							<BanIcon class="size-4" aria-hidden="true" />
							{{ formatMessage(messages.banButton) }}
						</Button>
					</div>
				</div>
			</div>
			<p v-else class="m-0 text-sm text-secondary">
				{{ formatMessage(isRunning ? messages.onlineEmptyRunning : messages.onlineEmptyStopped) }}
			</p>
		</section>

		<div class="grid gap-6 lg:grid-cols-2">
			<section
				class="card-surface flex flex-col gap-4 rounded-2xl border-surface-5 bg-bg-raised p-5"
			>
				<div class="flex flex-col gap-1">
					<div class="flex items-center gap-2">
						<CrownIcon class="size-5 text-orange" aria-hidden="true" />
						<h2 class="m-0 text-lg font-semibold text-contrast">
							{{ formatMessage(messages.operatorsTitle) }}
						</h2>
					</div>
					<p class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.operatorsDescription) }}
					</p>
				</div>

				<form class="flex gap-2" @submit.prevent="addOperator">
					<Input
						v-model="newOpName"
						wrapper-class="min-w-0 flex-1"
						:placeholder="formatMessage(messages.usernamePlaceholder)"
						:disabled="busy"
					/>
					<Button
						type="colored"
						color="brand"
						native-type="submit"
						:disabled="busy || !newOpName.trim()"
					>
						<PlusIcon class="size-4" aria-hidden="true" />
						{{ formatMessage(messages.addButton) }}
					</Button>
				</form>

				<div v-if="operators.length > 0" class="flex flex-col gap-2">
					<div
						v-for="op in operators"
						:key="op.uuid || op.name"
						class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-3.5 py-2"
					>
						<div class="min-w-0">
							<div class="truncate font-semibold text-contrast">{{ op.name }}</div>
							<div v-if="op.uuid" class="truncate font-mono text-xs text-secondary">
								{{ op.uuid }}
							</div>
						</div>
						<IconButton
							type="quiet"
							color="red"
							size="sm"
							:label="formatMessage(messages.removeButton)"
							:disabled="busy"
							@click="perform('deop', op.name)"
						>
							<TrashIcon class="size-4" aria-hidden="true" />
						</IconButton>
					</div>
				</div>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.operatorsEmpty) }}
				</p>
			</section>

			<section
				class="card-surface flex flex-col gap-4 rounded-2xl border-surface-5 bg-bg-raised p-5"
			>
				<div class="flex flex-wrap items-start justify-between gap-3">
					<div class="flex flex-col gap-1">
						<div class="flex items-center gap-2">
							<ShieldIcon class="size-5 text-blue" aria-hidden="true" />
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.whitelistTitle) }}
							</h2>
						</div>
						<p class="m-0 text-sm text-secondary">
							{{ formatMessage(messages.whitelistDescription) }}
						</p>
					</div>
					<label class="flex items-center gap-2 text-sm font-medium text-contrast">
						<span>{{ formatMessage(messages.whitelistToggleLabel) }}</span>
						<Toggle
							id="local-access-whitelist-toggle"
							:model-value="whitelistEnabled"
							:disabled="busy"
							@update:model-value="toggleWhitelist(!!$event)"
						/>
					</label>
				</div>

				<form class="flex gap-2" @submit.prevent="addWhitelist">
					<Input
						v-model="newWhitelistName"
						wrapper-class="min-w-0 flex-1"
						:placeholder="formatMessage(messages.usernamePlaceholder)"
						:disabled="busy"
					/>
					<Button
						type="colored"
						color="brand"
						native-type="submit"
						:disabled="busy || !newWhitelistName.trim()"
					>
						<PlusIcon class="size-4" aria-hidden="true" />
						{{ formatMessage(messages.addButton) }}
					</Button>
				</form>

				<div v-if="whitelist.length > 0" class="flex flex-col gap-2">
					<div
						v-for="entry in whitelist"
						:key="entry.uuid || entry.name"
						class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-3.5 py-2"
					>
						<div class="min-w-0">
							<div class="truncate font-semibold text-contrast">{{ entry.name }}</div>
							<div v-if="entry.uuid" class="truncate font-mono text-xs text-secondary">
								{{ entry.uuid }}
							</div>
						</div>
						<IconButton
							type="quiet"
							color="red"
							size="sm"
							:label="formatMessage(messages.removeButton)"
							:disabled="busy"
							@click="perform('whitelist_remove', entry.name)"
						>
							<TrashIcon class="size-4" aria-hidden="true" />
						</IconButton>
					</div>
				</div>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.whitelistEmpty) }}
				</p>
			</section>
		</div>

		<section class="card-surface flex flex-col gap-4 rounded-2xl border-surface-5 bg-bg-raised p-5">
			<div class="flex flex-col gap-1">
				<div class="flex items-center gap-2">
					<BanIcon class="size-5 text-red" aria-hidden="true" />
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.bannedTitle) }}
					</h2>
				</div>
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.bannedDescription) }}
				</p>
			</div>

			<form class="flex flex-col gap-2 sm:flex-row" @submit.prevent="addBan">
				<Input
					v-model="newBanName"
					wrapper-class="min-w-0 sm:w-56"
					:placeholder="formatMessage(messages.usernamePlaceholder)"
					:disabled="busy"
				/>
				<Input
					v-model="newBanReason"
					wrapper-class="min-w-0 flex-1"
					:placeholder="formatMessage(messages.banReasonPlaceholder)"
					:disabled="busy"
				/>
				<Button
					type="colored"
					color="red"
					native-type="submit"
					:disabled="busy || !newBanName.trim()"
				>
					<BanIcon class="size-4" aria-hidden="true" />
					{{ formatMessage(messages.banButton) }}
				</Button>
			</form>

			<div v-if="banned.length > 0" class="flex flex-col gap-2">
				<div
					v-for="entry in banned"
					:key="entry.uuid || entry.name"
					class="flex items-center justify-between gap-2 rounded-xl bg-surface-2 px-3.5 py-2"
				>
					<div class="min-w-0">
						<div class="truncate font-semibold text-contrast">{{ entry.name }}</div>
						<div v-if="entry.reason" class="truncate text-xs text-secondary">
							{{ entry.reason }}
						</div>
					</div>
					<Button size="sm" type="outlined" :disabled="busy" @click="perform('pardon', entry.name)">
						{{ formatMessage(messages.unbanButton) }}
					</Button>
				</div>
			</div>
			<p v-else class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.bannedEmpty) }}
			</p>
		</section>
	</div>
</template>
