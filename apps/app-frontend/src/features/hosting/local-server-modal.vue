<script setup lang="ts">
import { ChevronRightIcon, DownloadIcon, ExternalIcon, LoaderCircleIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	ButtonLink,
	Checkbox,
	Chips,
	Combobox,
	type ComboboxOption,
	commonMessages,
	defineMessages,
	InlineValidationMessage,
	Input,
	NewModal,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, reactive, ref, useTemplateRef } from 'vue'
import { useRouter } from 'vue-router'

import { toError } from '@/helpers/errors'
import {
	createLocalServerV2,
	listLocalServerVersions,
	type LocalServerLoader,
} from '@/platform/app-lib/local-server/commands'

const messages = defineMessages({
	title: { id: 'noctrinth.local-server.title', defaultMessage: 'Host on this PC' },
	setup: { id: 'noctrinth.local-server.setup', defaultMessage: 'Setup' },
	launch: { id: 'noctrinth.local-server.launch', defaultMessage: 'Launch' },
	name: { id: 'noctrinth.local-server.name', defaultMessage: 'Server name' },
	namePlaceholder: {
		id: 'noctrinth.local-server.name-placeholder',
		defaultMessage: 'My Local Server',
	},
	version: { id: 'noctrinth.local-server.version', defaultMessage: 'Minecraft version' },
	versionPlaceholder: {
		id: 'noctrinth.local-server.version-placeholder',
		defaultMessage: 'Select a Minecraft version',
	},
	loader: { id: 'noctrinth.local-server.loader', defaultMessage: 'Server software' },
	memory: { id: 'noctrinth.local-server.memory', defaultMessage: 'Memory limit (MiB)' },
	memoryError: {
		id: 'noctrinth.local-server.memory-error',
		defaultMessage: 'Enter at least 512 MiB.',
	},
	port: { id: 'noctrinth.local-server.port', defaultMessage: 'Server port' },
	portError: {
		id: 'noctrinth.local-server.port-error',
		defaultMessage: 'Enter a port between 1 and 65535.',
	},
	network: {
		id: 'noctrinth.local-server.network',
		defaultMessage: 'Allow connections over the network',
	},
	networkDescription: {
		id: 'noctrinth.local-server.network-description',
		defaultMessage: 'Bind to all network interfaces so friends on your LAN can join.',
	},
	eula: { id: 'noctrinth.local-server.eula', defaultMessage: 'I accept the Minecraft EULA' },
	readEula: { id: 'noctrinth.local-server.read-eula', defaultMessage: 'Read the Minecraft EULA' },
	create: { id: 'noctrinth.local-server.create', defaultMessage: 'Download and create server' },
	downloading: {
		id: 'noctrinth.local-server.downloading',
		defaultMessage: 'Downloading the server from Mojang…',
	},
	retry: { id: 'noctrinth.local-server.retry', defaultMessage: 'Try again' },
})

const LOADERS: LocalServerLoader[] = ['fabric', 'quilt', 'paper', 'purpur', 'vanilla']

const { formatMessage } = useVIntl()
const router = useRouter()
const queryClient = useQueryClient()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const versions = ref<string[]>([])
const busy = ref<'loading' | 'creating' | null>(null)
const error = ref('')

const setup = reactive<{
	name: string
	version: string
	loader: LocalServerLoader
	memoryMib: number | undefined
	port: number | undefined
	allowNetwork: boolean
	acceptedEula: boolean
}>({
	name: '',
	version: '',
	loader: 'fabric',
	memoryMib: 2048,
	port: 25565,
	allowNetwork: false,
	acceptedEula: false,
})

const versionOptions = computed<ComboboxOption<string>[]>(() =>
	versions.value.map((version) => ({ value: version, label: version })),
)

const memoryError = computed(() => {
	if (setup.memoryMib === undefined) return formatMessage(messages.memoryError)
	if (!Number.isInteger(setup.memoryMib) || setup.memoryMib < 512) {
		return formatMessage(messages.memoryError)
	}
	return ''
})

const portError = computed(() => {
	if (setup.port === undefined) return formatMessage(messages.portError)
	if (!Number.isInteger(setup.port) || setup.port < 1 || setup.port > 65535) {
		return formatMessage(messages.portError)
	}
	return ''
})

const canCreate = computed(
	() =>
		!busy.value &&
		setup.acceptedEula &&
		versions.value.includes(setup.version) &&
		!memoryError.value &&
		!portError.value,
)

async function perform(action: NonNullable<typeof busy.value>, operation: () => Promise<void>) {
	if (busy.value) return
	busy.value = action
	error.value = ''
	try {
		await operation()
	} catch (cause) {
		error.value = toError(cause).message
	} finally {
		busy.value = null
	}
}

async function load() {
	await perform('loading', async () => {
		if (versions.value.length) return
		versions.value = await listLocalServerVersions()
		setup.version = versions.value[0] ?? ''
	})
}

async function openPanel(serverId: string) {
	modal.value?.hide()
	await queryClient.invalidateQueries({ queryKey: ['servers'] })
	await router.push(`/hosting/manage/${encodeURIComponent(serverId)}`)
}

function show(event?: MouseEvent) {
	error.value = ''
	modal.value?.show(event)
	void load()
}

function create() {
	if (!canCreate.value || setup.memoryMib === undefined || setup.port === undefined) return
	void perform('creating', async () => {
		const created = await createLocalServerV2({
			name: setup.name,
			version: setup.version,
			loader: setup.loader,
			memoryMib: setup.memoryMib!,
			port: setup.port!,
			allowNetwork: setup.allowNetwork,
			acceptedEula: setup.acceptedEula,
		})
		await openPanel(created.id)
	})
}

defineExpose({ show })
</script>

<template>
	<NewModal
		ref="modal"
		width="min(34rem, calc(95vw - 10rem))"
		:disable-close="!!busy"
		:close-on-click-outside="false"
	>
		<template #title>
			<div class="flex flex-wrap items-center gap-1 font-bold text-secondary">
				<span>{{ formatMessage(messages.title) }}</span>
				<ChevronRightIcon class="size-5" aria-hidden="true" />
				<span class="text-contrast">{{ formatMessage(messages.setup) }}</span>
				<ChevronRightIcon class="size-5" aria-hidden="true" />
				<span>{{ formatMessage(messages.launch) }}</span>
			</div>
		</template>

		<div class="flex flex-col gap-5">
			<Admonition v-if="error" type="critical" :body="error" />

			<div
				v-if="busy === 'loading'"
				role="status"
				class="flex items-center gap-2 py-6 text-secondary"
			>
				<LoaderCircleIcon class="size-5 animate-spin" aria-hidden="true" />
				<span>{{ formatMessage(commonMessages.loadingLabel) }}</span>
			</div>

			<div v-else-if="!versions.length" class="py-4">
				<Button @click="load">{{ formatMessage(messages.retry) }}</Button>
			</div>

			<form v-else id="local-server-create-form" class="flex flex-col gap-4" @submit.prevent="create">
				<div class="flex flex-col gap-1.5">
					<label for="local-server-name" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.name) }}
					</label>
					<Input
						id="local-server-name"
						v-model="setup.name"
						name="serverName"
						autocomplete="off"
						:placeholder="formatMessage(messages.namePlaceholder)"
						:disabled="!!busy"
						wrapper-class="w-full"
					/>
				</div>

				<div class="flex flex-col gap-1.5">
					<span class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.loader) }}
					</span>
					<Chips
						v-model="setup.loader"
						:items="LOADERS"
						:disabled-items="busy ? LOADERS : []"
						:aria-label="formatMessage(messages.loader)"
						:never-empty="true"
					/>
				</div>

				<div class="flex flex-col gap-1.5">
					<label for="local-server-version" class="text-sm font-semibold text-contrast">
						{{ formatMessage(messages.version) }}
					</label>
					<Combobox
						id="local-server-version"
						v-model="setup.version"
						:options="versionOptions"
						:searchable="true"
						:placeholder="formatMessage(messages.versionPlaceholder)"
						:disabled="!!busy"
					/>
				</div>

				<div class="grid grid-cols-2 gap-3">
					<div class="flex flex-col gap-1.5">
						<label for="local-server-memory" class="text-sm font-semibold text-contrast">
							{{ formatMessage(messages.memory) }}
						</label>
						<Input
							id="local-server-memory"
							v-model="setup.memoryMib"
							name="memoryMib"
							type="number"
							:min="512"
							:step="128"
							:error="Boolean(memoryError)"
							:aria-describedby="memoryError ? 'local-server-memory-error' : undefined"
							:disabled="!!busy"
							wrapper-class="w-full"
						/>
						<InlineValidationMessage
							v-if="memoryError"
							id="local-server-memory-error"
							:message="memoryError"
						/>
					</div>
					<div class="flex flex-col gap-1.5">
						<label for="local-server-port" class="text-sm font-semibold text-contrast">
							{{ formatMessage(messages.port) }}
						</label>
						<Input
							id="local-server-port"
							v-model="setup.port"
							name="port"
							type="number"
							:min="1"
							:max="65535"
							:step="1"
							:error="Boolean(portError)"
							:aria-describedby="portError ? 'local-server-port-error' : undefined"
							:disabled="!!busy"
							wrapper-class="w-full"
						/>
						<InlineValidationMessage
							v-if="portError"
							id="local-server-port-error"
							:message="portError"
						/>
					</div>
				</div>

				<div
					class="card-surface shadow-none bg-surface-2 flex items-center justify-between gap-4 rounded-xl px-4 py-3"
				>
					<div class="flex flex-col gap-0.5">
						<span class="text-sm font-semibold text-contrast">
							{{ formatMessage(messages.network) }}
						</span>
						<span class="text-xs text-secondary">
							{{ formatMessage(messages.networkDescription) }}
						</span>
					</div>
					<Toggle v-model="setup.allowNetwork" :disabled="!!busy" />
				</div>

				<div class="flex flex-wrap items-center justify-between gap-2 pt-1">
					<Checkbox
						v-model="setup.acceptedEula"
						:label="formatMessage(messages.eula)"
						:disabled="!!busy"
					/>
					<ButtonLink
						href="https://www.minecraft.net/en-us/eula"
						target="_blank"
						type="quiet"
						size="sm"
					>
						{{ formatMessage(messages.readEula) }}
						<ExternalIcon class="size-4" aria-hidden="true" />
					</ButtonLink>
				</div>

				<p v-if="busy === 'creating'" role="status" class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.downloading) }}
				</p>
			</form>
		</div>

		<template #actions>
			<div class="flex items-center justify-end gap-2">
				<Button type="outlined" :disabled="!!busy" @click="modal?.hide()">
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					color="brand"
					type="colored"
					native-type="submit"
					form="local-server-create-form"
					:loading="busy === 'creating'"
					:disabled="!canCreate"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(messages.create) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
