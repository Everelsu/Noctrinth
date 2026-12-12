<script setup lang="ts">
import { CpuIcon, GlobeIcon, ServerStackIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	ButtonLink,
	commonMessages,
	ConfirmModal,
	ConsolePageLayout,
	defineMessages,
	injectNotificationManager,
	type LogLine,
	NavTabs,
	provideConsoleManager,
	ServerStatCard,
	useVIntl,
} from '@modrinth/ui'
import { useIntervalFn } from '@vueuse/core'
import { computed, onMounted, reactive, ref, useTemplateRef, watch } from 'vue'
import { useRoute } from 'vue-router'

import { toError } from '@/helpers/errors'
import {
	configureLocalServer,
	createLocalServerBackup,
	getLocalServerAccess,
	getLocalServerStatus,
	listLocalServerBackups,
	type LocalServerAccess,
	type LocalServerAccessGroup,
	type LocalServerFile,
	type LocalServerLoader,
	type LocalServerStatus,
	openLocalServerDirectory,
	restoreLocalServerBackup,
	sendLocalServerCommand,
	setLocalServerLoader,
	startLocalServer,
	stopLocalServer,
} from '@/platform/app-lib/local-server/commands'
import { useBreadcrumb, useRootBreadcrumb } from '@/shared/breadcrumbs'

import LocalServerContent from './local-server-content.vue'
import LocalServerFiles from './local-server-files.vue'

const messages = defineMessages({
	hosting: { id: 'app.hosting.title', defaultMessage: 'Hosting' },
	title: { id: 'noctrinth.local-server.panel-title', defaultMessage: 'Local server' },
	overview: { id: 'noctrinth.local-server.overview', defaultMessage: 'Overview' },
	content: { id: 'noctrinth.local-server.content', defaultMessage: 'Content' },
	files: { id: 'noctrinth.local-server.files', defaultMessage: 'Files' },
	backups: { id: 'noctrinth.local-server.backups', defaultMessage: 'Backups' },
	access: { id: 'noctrinth.local-server.access', defaultMessage: 'Access' },
	settings: { id: 'noctrinth.local-server.settings', defaultMessage: 'Settings' },
	start: { id: 'noctrinth.local-server.start', defaultMessage: 'Start server' },
	stop: { id: 'noctrinth.local-server.stop', defaultMessage: 'Stop server' },
	restart: { id: 'noctrinth.local-server.restart', defaultMessage: 'Restart server' },
	running: { id: 'noctrinth.local-server.running', defaultMessage: 'Server process running' },
	stopping: { id: 'noctrinth.local-server.stopping', defaultMessage: 'Saving world and stopping…' },
	stopped: { id: 'noctrinth.local-server.stopped', defaultMessage: 'Server stopped' },
	starting: {
		id: 'noctrinth.local-server.starting',
		defaultMessage: 'Preparing Java and starting the server…',
	},
	missing: {
		id: 'noctrinth.local-server.missing',
		defaultMessage: 'Create a local server from Hosting → New server.',
	},
	version: { id: 'noctrinth.local-server.version', defaultMessage: 'Minecraft version' },
	loader: { id: 'noctrinth.local-server.loader', defaultMessage: 'Server software' },
	address: { id: 'noctrinth.local-server.address', defaultMessage: 'Connect from this PC' },
	console: { id: 'noctrinth.local-server.console', defaultMessage: 'Server console' },
	memory: { id: 'noctrinth.local-server.memory', defaultMessage: 'Memory limit (MiB)' },
	port: { id: 'noctrinth.local-server.port', defaultMessage: 'Server port' },
	network: {
		id: 'noctrinth.local-server.network',
		defaultMessage: 'Allow connections over the network',
	},
	openFolder: { id: 'noctrinth.local-server.open-folder', defaultMessage: 'Open server folder' },
	exitCode: {
		id: 'noctrinth.local-server.exit-code',
		defaultMessage: 'Server exited with code {code}.',
	},
	stopToEdit: {
		id: 'noctrinth.local-server.stop-to-edit',
		defaultMessage: 'Stop the server to change these settings or manage backups.',
	},
	startForAccess: {
		id: 'noctrinth.local-server.start-for-access',
		defaultMessage: 'Start the server to change player access.',
	},
	backup: { id: 'noctrinth.local-server.create-backup', defaultMessage: 'Create backup' },
	noBackups: { id: 'noctrinth.local-server.no-backups', defaultMessage: 'No local backups yet.' },
	restore: { id: 'noctrinth.local-server.restore', defaultMessage: 'Restore backup' },
	restoreWarning: {
		id: 'noctrinth.local-server.restore-warning',
		defaultMessage:
			'Restore the world and settings from this backup? The current server will be saved as a separate backup.',
	},
	operators: { id: 'noctrinth.local-server.operators', defaultMessage: 'Operators' },
	whitelist: { id: 'noctrinth.local-server.whitelist', defaultMessage: 'Allowlist' },
	banned: { id: 'noctrinth.local-server.banned', defaultMessage: 'Banned players' },
	player: { id: 'noctrinth.local-server.player', defaultMessage: 'Minecraft username' },
	addPlayer: { id: 'noctrinth.local-server.add-player', defaultMessage: 'Add player' },
	removePlayer: { id: 'noctrinth.local-server.remove-player', defaultMessage: 'Remove player' },
	whitelistOn: { id: 'noctrinth.local-server.whitelist-on', defaultMessage: 'Enable allowlist' },
	whitelistOff: { id: 'noctrinth.local-server.whitelist-off', defaultMessage: 'Disable allowlist' },
	properties: { id: 'noctrinth.local-server.properties', defaultMessage: 'Edit server.properties' },
	error: {
		id: 'noctrinth.local-server.panel-error',
		defaultMessage: 'Local server operation failed',
	},
})

const route = useRoute()
const { formatMessage, formatDate } = useVIntl()
const { addNotification } = injectNotificationManager()
const sections = ['overview', 'content', 'files', 'backups', 'access', 'settings'] as const
const section = computed(() => sections.find((key) => key === route.query.tab) ?? 'overview')
const tabs = computed(() =>
	sections.map((key) => ({
		href: key === 'overview' ? '' : key,
		label: formatMessage(messages[key]),
	})),
)
const rootBreadcrumb = useRootBreadcrumb({
	slot: 'root',
	id: 'servers',
	label: () => formatMessage(messages.hosting),
	to: '/hosting/manage/',
	visual: { type: 'icon', component: ServerStackIcon },
})
useBreadcrumb(
	{
		slot: 'server',
		id: 'local-server',
		label: () => formatMessage(messages.title),
		to: '/hosting/local',
	},
	{ parent: rootBreadcrumb },
)

const server = ref<LocalServerStatus | null>(null)
const initial = ref(true)
const busy = ref(false)
const starting = ref(false)
const error = ref('')
const logs = ref<LogLine[]>([])
const backups = ref<LocalServerFile[]>([])
const access = ref<LocalServerAccess>({ operators: [], whitelist: [], banned: [] })
const groups = ['operators', 'whitelist', 'banned'] as const
const usernames = reactive({ operators: '', whitelist: '', banned: '' })
const draft = reactive({
	loader: 'fabric' as LocalServerLoader,
	memoryMib: 2048,
	port: 25565,
	allowNetwork: false,
})
const backupToRestore = ref<string | null>(null)
const confirmation = useTemplateRef<InstanceType<typeof ConfirmModal>>('confirmation')
const isRunning = computed(() => !!server.value?.running)
const locked = computed(() => isRunning.value || busy.value)
const configuredLoader = computed(() =>
	server.value?.config.loader === 'fabric' ? 'Fabric' : 'Vanilla',
)

function showError(cause: unknown) {
	error.value = toError(cause).message
}

async function refresh() {
	const latest = await getLocalServerStatus()
	if (latest?.console !== server.value?.console) {
		logs.value = (latest?.console ?? '')
			.split(/\r?\n/)
			.filter(Boolean)
			.map((text) => ({
				text,
				level: /\bERROR\b/.test(text)
					? 'error'
					: /\bWARN\b/.test(text)
						? 'warn'
						: /\bINFO\b/.test(text)
							? 'info'
							: null,
			}))
	}
	if (latest && !server.value) Object.assign(draft, latest.config)
	server.value = latest
}

async function refreshSection() {
	if (section.value === 'backups') backups.value = await listLocalServerBackups()
	if (section.value === 'access') access.value = await getLocalServerAccess()
}

async function run(operation: () => Promise<void>) {
	if (busy.value) return
	busy.value = true
	error.value = ''
	try {
		await operation()
		await refresh()
		await refreshSection()
	} catch (cause) {
		showError(cause)
	} finally {
		busy.value = false
		initial.value = false
	}
}

onMounted(() => void run(async () => {}))
watch(section, () => {
	if (server.value && !busy.value) void refreshSection().catch(showError)
})
let polling = false
useIntervalFn(async () => {
	if (!isRunning.value || polling || busy.value) return
	polling = true
	try {
		await refresh()
		if (section.value === 'access') await refreshSection()
	} catch (cause) {
		showError(cause)
	} finally {
		polling = false
	}
}, 1200)

provideConsoleManager({
	logLines: logs,
	showCommandInput: true,
	disableCommandInput: computed(() => !isRunning.value || !!server.value?.stopping),
	emptyStateType: 'server',
	shareDisabled: ref(true),
	sendCommand: (text) => {
		void sendLocalServerCommand(text).catch((cause) =>
			addNotification({
				title: formatMessage(messages.error),
				text: toError(cause).message,
				type: 'error',
			}),
		)
	},
})

async function launch() {
	starting.value = true
	try {
		await startLocalServer()
	} finally {
		starting.value = false
	}
}

async function restart() {
	await stopLocalServer()
	for (let retry = 0; retry < 120; retry++) {
		await refresh()
		if (!isRunning.value) return launch()
		await new Promise((resolve) => setTimeout(resolve, 500))
	}
}

function requestRestore(id: string) {
	backupToRestore.value = id
	confirmation.value?.show()
}

function restore() {
	const id = backupToRestore.value
	if (id)
		void run(async () => {
			await restoreLocalServerBackup(id)
			const snapshot = await getLocalServerStatus()
			if (snapshot) Object.assign(draft, snapshot.config)
		})
}

function changeAccess(group: LocalServerAccessGroup, change: 'add' | 'remove', name: string) {
	if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) return
	const commands = {
		operators: { add: 'op', remove: 'deop' },
		whitelist: { add: 'whitelist add', remove: 'whitelist remove' },
		banned: { add: 'ban', remove: 'pardon' },
	}
	void run(async () => {
		await sendLocalServerCommand(`${commands[group][change]} ${name}`)
		if (change === 'add') usernames[group] = ''
	})
}

function saveSettings() {
	void run(async () => {
		await configureLocalServer({
			memoryMib: draft.memoryMib,
			port: draft.port,
			allowNetwork: draft.allowNetwork,
		})
		await setLocalServerLoader(draft.loader)
	})
}
</script>

<template>
	<div class="mx-auto flex w-full max-w-[1280px] flex-col gap-5 p-6">
		<header class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex items-center gap-3">
				<ServerStackIcon class="size-7 text-brand" />
				<h1 class="m-0 text-3xl font-semibold text-contrast">
					{{ formatMessage(messages.title) }}
				</h1>
			</div>
			<div v-if="server" class="flex flex-wrap items-center gap-2">
				<span class="text-sm text-secondary" role="status">{{
					formatMessage(
						starting
							? messages.starting
							: server.stopping
								? messages.stopping
								: server.running
									? messages.running
									: messages.stopped,
					)
				}}</span>
				<Button v-if="server.running" :disabled="busy || server.stopping" @click="run(restart)">{{
					formatMessage(messages.restart)
				}}</Button>
				<Button
					v-if="server.running"
					type="outlined"
					color="red"
					:disabled="busy || server.stopping"
					@click="run(stopLocalServer)"
					>{{ formatMessage(messages.stop) }}</Button
				>
				<Button
					v-else
					type="colored"
					color="brand"
					:loading="starting"
					:disabled="busy"
					@click="run(launch)"
					>{{ formatMessage(messages.start) }}</Button
				>
			</div>
		</header>
		<Admonition v-if="error" type="critical" :body="error" />
		<p v-if="initial" role="status">{{ formatMessage(commonMessages.loadingLabel) }}</p>
		<template v-else-if="!server">
			<p>{{ formatMessage(messages.missing) }}</p>
			<ButtonLink class="self-start" to="/hosting/manage/">{{
				formatMessage(messages.hosting)
			}}</ButtonLink>
		</template>
		<template v-else>
			<NavTabs :links="tabs" query="tab" page-nav :aria-label="formatMessage(messages.title)" />
			<template v-if="section === 'overview'">
				<div class="grid gap-3 md:grid-cols-3">
					<ServerStatCard
						:title="formatMessage(messages.version)"
						:icon="ServerStackIcon"
						:value="server.config.version"
						:secondary="configuredLoader"
					/>
					<ServerStatCard
						:title="formatMessage(messages.memory)"
						:icon="CpuIcon"
						:value="String(server.config.memoryMib)"
					/>
					<ServerStatCard
						:title="formatMessage(messages.address)"
						:icon="GlobeIcon"
						:value="'127.0.0.1:' + server.config.port"
					/>
				</div>
				<p v-if="server.exitCode" class="m-0 text-red">
					{{ formatMessage(messages.exitCode, { code: server.exitCode }) }}
				</p>
				<div class="flex items-center justify-between gap-2">
					<h2 class="m-0 text-2xl font-semibold text-contrast">
						{{ formatMessage(messages.console) }}
					</h2>
					<Button type="outlined" @click="run(() => openLocalServerDirectory(server!.directory))">{{
						formatMessage(messages.openFolder)
					}}</Button>
				</div>
				<ConsolePageLayout min-log-height="24rem" />
			</template>
			<LocalServerContent v-else-if="section === 'content'" :server="server" />
			<LocalServerFiles v-else-if="section === 'files'" :running="server.running || busy" />
			<template v-else-if="section === 'backups'">
				<Admonition v-if="isRunning" type="info" :body="formatMessage(messages.stopToEdit)" />
				<Button
					class="self-start"
					type="colored"
					color="brand"
					:disabled="locked"
					@click="run(createLocalServerBackup)"
					>{{ formatMessage(messages.backup) }}</Button
				>
				<p v-if="!backups.length">{{ formatMessage(messages.noBackups) }}</p>
				<ul v-else class="m-0 flex list-none flex-col gap-2 p-0">
					<li
						v-for="entry in backups"
						:key="entry.name"
						class="card-surface flex items-center justify-between gap-3 rounded-xl p-4"
					>
						<time :datetime="new Date(entry.modified * 1000).toISOString()">{{
							formatDate(entry.modified * 1000, { dateStyle: 'medium', timeStyle: 'short' })
						}}</time>
						<Button type="outlined" :disabled="locked" @click="requestRestore(entry.name)">{{
							formatMessage(messages.restore)
						}}</Button>
					</li>
				</ul>
				<ConfirmModal
					ref="confirmation"
					:title="formatMessage(messages.restore)"
					:description="formatMessage(messages.restoreWarning)"
					:proceed-label="formatMessage(messages.restore)"
					:markdown="false"
					@proceed="restore"
				/>
			</template>
			<template v-else-if="section === 'access'">
				<Admonition v-if="!isRunning" type="info" :body="formatMessage(messages.startForAccess)" />
				<div class="flex flex-wrap gap-2">
					<Button
						:disabled="!isRunning || busy"
						@click="run(() => sendLocalServerCommand('whitelist on'))"
						>{{ formatMessage(messages.whitelistOn) }}</Button
					>
					<Button
						:disabled="!isRunning || busy"
						@click="run(() => sendLocalServerCommand('whitelist off'))"
						>{{ formatMessage(messages.whitelistOff) }}</Button
					>
				</div>
				<section
					v-for="group in groups"
					:key="group"
					class="card-surface flex flex-col gap-3 rounded-xl p-4"
				>
					<h2 class="m-0 text-lg font-semibold">{{ formatMessage(messages[group]) }}</h2>
					<form
						class="flex flex-wrap gap-2"
						@submit.prevent="changeAccess(group, 'add', usernames[group])"
					>
						<input
							v-model.trim="usernames[group]"
							required
							pattern="[A-Za-z0-9_]{3,16}"
							class="rounded-lg bg-surface-2 px-3 py-2"
							:aria-label="formatMessage(messages.player)"
							:placeholder="formatMessage(messages.player)"
						/>
						<Button native-type="submit" :disabled="!isRunning || busy">{{
							formatMessage(messages.addPlayer)
						}}</Button>
					</form>
					<div
						v-for="player in access[group]"
						:key="player.uuid"
						class="flex items-center justify-between gap-2 rounded-lg bg-surface-2 p-2"
					>
						<span>{{ player.name }}</span
						><Button
							type="quiet"
							:disabled="!isRunning || busy"
							@click="changeAccess(group, 'remove', player.name)"
							>{{ formatMessage(messages.removePlayer) }}</Button
						>
					</div>
				</section>
			</template>
			<form
				v-else
				class="card-surface flex max-w-2xl flex-col gap-4 rounded-xl p-4"
				@submit.prevent="saveSettings"
			>
				<Admonition v-if="isRunning" type="info" :body="formatMessage(messages.stopToEdit)" />
				<label class="flex flex-col gap-2"
					>{{ formatMessage(messages.loader)
					}}<select v-model="draft.loader" :disabled="locked" class="rounded-lg bg-surface-2 p-2">
						<option value="fabric">Fabric</option>
						<option value="vanilla">Vanilla</option>
					</select></label
				>
				<label class="flex flex-col gap-2"
					>{{ formatMessage(messages.memory)
					}}<input
						v-model.number="draft.memoryMib"
						type="number"
						min="512"
						required
						:disabled="locked"
						class="rounded-lg bg-surface-2 p-2"
				/></label>
				<label class="flex flex-col gap-2"
					>{{ formatMessage(messages.port)
					}}<input
						v-model.number="draft.port"
						type="number"
						min="1"
						max="65535"
						required
						:disabled="locked"
						class="rounded-lg bg-surface-2 p-2"
				/></label>
				<label class="flex items-center gap-2"
					><input v-model="draft.allowNetwork" type="checkbox" :disabled="locked" />{{
						formatMessage(messages.network)
					}}</label
				>
				<div class="flex flex-wrap gap-2">
					<Button type="colored" color="brand" native-type="submit" :disabled="locked">{{
						formatMessage(commonMessages.saveButton)
					}}</Button>
					<ButtonLink
						type="outlined"
						:to="{ name: 'LocalHosting', query: { tab: 'files', editing: '/server.properties' } }"
						>{{ formatMessage(messages.properties) }}</ButtonLink
					>
				</div>
			</form>
		</template>
	</div>
</template>
