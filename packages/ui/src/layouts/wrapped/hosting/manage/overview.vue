<template>
	<div
		class="relative flex select-none flex-col gap-6"
		:class="fillConsole ? 'flex-1' : ''"
		data-pyro-server-manager-root
	>
		<div class="flex flex-col gap-4" :class="fillConsole ? 'flex-1' : ''">
			<ServerManageStats
				class="shrink-0"
				:data="!isWsAuthIncorrect ? stats : undefined"
				:loading="isWsAuthIncorrect"
			/>

			<div class="flex flex-col gap-2" :class="fillConsole ? 'flex-1' : 'min-h-[700px]'">
				<span class="shrink-0 text-2xl font-semibold text-contrast">{{
					formatMessage(hostingMessages.console)
				}}</span>

				<ConsolePageLayout :min-log-height="fillConsole ? '28rem' : undefined" />
			</div>
		</div>

		<div
			v-if="isWsAuthIncorrect"
			class="absolute inset-0 flex flex-col items-center justify-center bg-bg"
		>
			<h2>{{ formatMessage(hostingMessages.connection) }}</h2>
			<p>
				{{ formatMessage(hostingMessages.wsAuth) }}
			</p>
		</div>

		<button
			v-if="showAdvancedDebugInfo"
			class="self-start rounded-lg bg-surface-3 px-3 py-1 text-sm text-contrast hover:brightness-125"
			@click="downloadLog4jDebug"
		>
			{{ formatMessage(hostingMessages.debug) }}
		</button>
	</div>
</template>

<script setup lang="ts">
import type { Mclogs } from '@modrinth/api-client'
import { useStorage } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

import ServerManageStats from '#ui/components/servers/ServerManageStats.vue'
import { useModrinthServersConsole } from '#ui/composables'
import { hostingMessages } from '#ui/composables/hosting-messages'
import { useVIntl } from '#ui/composables/i18n'
import { useServerPermissions } from '#ui/composables/server-permissions'
import { ConsolePageLayout, provideConsoleManager } from '#ui/layouts/shared/console'
import { injectModrinthClient, injectModrinthServerContext } from '#ui/providers'

const { formatMessage } = useVIntl()

const props = withDefaults(
	defineProps<{
		showAdvancedDebugInfo?: boolean
		fillConsole?: boolean
	}>(),
	{
		showAdvancedDebugInfo: false,
		fillConsole: false,
	},
)

const client = injectModrinthClient()
const {
	server: _serverData,
	serverId,
	isConnected,
	isWsAuthIncorrect,
	stats,
	powerState: serverPowerState,
	powerStateDetails: _powerStateDetails,
} = injectModrinthServerContext()
const modrinthServersConsole = useModrinthServersConsole()
const { canUsePowerActions, permissionDeniedMessage } = useServerPermissions()

watch(
	() => props.showAdvancedDebugInfo,
	(enabled) => {
		modrinthServersConsole.setWsEventCaptureEnabled(enabled)
	},
	{ immediate: true },
)

const crashAnalysis = ref<Mclogs.Insights.v1.InsightsResponse | null>(null)
const DISMISS_DURATION_MS = 30 * 60 * 1000
const dismissedUntil = useStorage(`modrinth-crash-dismissed-${serverId}`, 0)

const isDismissed = () => Date.now() < dismissedUntil.value

function analyzeLocalLogOffline(log: string): Mclogs.Insights.v1.InsightsResponse | null {
	const problems: Mclogs.Insights.v1.Problem[] = []
	const lines = log.split(/\r?\n/)
	const findLine = (regex: RegExp) => {
		const idx = lines.findIndex((line) => regex.test(line))
		return idx >= 0 ? idx + 1 : 1
	}

	if (/FAILED TO BIND TO PORT|Address already in use/i.test(log)) {
		problems.push({
			message: 'The server port is already in use by another process.',
			counter: 1,
			entry: {
				level: 3,
				time: null,
				prefix: '',
				lines: [
					{ number: findLine(/FAILED TO BIND TO PORT|Address already in use/i), content: '' },
				],
			},
			solutions: [
				{
					message: 'Change the server port in Settings → Network or stop the conflicting program.',
				},
			],
		})
	}
	if (/OutOfMemoryError|Java heap space/i.test(log)) {
		problems.push({
			message: 'The server ran out of allocated RAM (OutOfMemoryError).',
			counter: 1,
			entry: {
				level: 3,
				time: null,
				prefix: '',
				lines: [{ number: findLine(/OutOfMemoryError|Java heap space/i), content: '' }],
			},
			solutions: [{ message: 'Increase the RAM allocation in Settings → Advanced.' }],
		})
	}
	if (
		/UnsupportedClassVersionError|has been compiled by a more recent version of the Java Runtime/i.test(
			log,
		)
	) {
		problems.push({
			message: 'Incompatible Java version for this Minecraft server or mod.',
			counter: 1,
			entry: {
				level: 3,
				time: null,
				prefix: '',
				lines: [{ number: findLine(/UnsupportedClassVersionError/i), content: '' }],
			},
			solutions: [
				{ message: 'Select a compatible Java version (e.g. Java 21) in Settings → Advanced.' },
			],
		})
	}
	if (/You need to agree to the EULA/i.test(log)) {
		problems.push({
			message: 'Minecraft EULA is not accepted in eula.txt.',
			counter: 1,
			entry: {
				level: 3,
				time: null,
				prefix: '',
				lines: [{ number: findLine(/EULA/i), content: '' }],
			},
			solutions: [{ message: 'Open Files → eula.txt and set eula=true.' }],
		})
	}

	if (problems.length === 0) return null
	return {
		id: 'local-offline',
		name: 'Local server',
		type: 'server',
		version: null,
		title: 'Local server crash analysis',
		analysis: { problems, information: [] },
	}
}

const inspectError = async () => {
	if (isDismissed()) return

	let log = ''
	try {
		const blob = await client.kyros.files_v0.downloadFile('/logs/latest.log')
		log = await blob.text()
	} catch {
		log = modrinthServersConsole.output.value.map((l) => l.text).join('\n')
	}
	if (!log) return

	try {
		const data = await client.mclogs.insights_v1.analyse(log)
		if (data.analysis?.problems?.length) {
			crashAnalysis.value = data
			return
		}
	} catch (error) {
		console.error('Failed to analyze logs via mclogs:', error)
	}

	crashAnalysis.value = serverId.startsWith('local-') ? analyzeLocalLogOffline(log) : null
}

const dismissCrash = () => {
	dismissedUntil.value = Date.now() + DISMISS_DURATION_MS
	crashAnalysis.value = null
}

provideConsoleManager({
	logLines: modrinthServersConsole.output,
	sendCommand: (cmd: string) => {
		if (!canUsePowerActions.value) return
		try {
			client.archon.sockets.send(serverId, { event: 'command', cmd })
		} catch (error) {
			console.error('Error sending command:', error)
		}
	},
	showCommandInput: true,
	disableCommandInput: computed(
		() => !canUsePowerActions.value || serverPowerState.value !== 'running',
	),
	disableCommandInputTooltip: computed(() =>
		canUsePowerActions.value ? undefined : permissionDeniedMessage.value,
	),
	loading: computed(
		() =>
			!isConnected.value ||
			modrinthServersConsole.isInitialLogHydrating.value ||
			isWsAuthIncorrect.value,
	),
	onClear: async () => {
		if (!canUsePowerActions.value) return
		modrinthServersConsole.clear()
		try {
			await client.kyros.logs_v1.clear()
		} catch (error) {
			console.error('Failed to clear server logs:', error)
		}
	},
	clearDisabled: computed(() => !canUsePowerActions.value),
	clearDisabledTooltip: computed(() =>
		canUsePowerActions.value ? undefined : permissionDeniedMessage.value,
	),
	shareDisabled: computed(() => !isConnected.value),
	emptyStateType: 'server',
	crashAnalysis,
	onDismissCrash: dismissCrash,
})

watch(
	() => serverPowerState.value,
	(newVal) => {
		if (newVal === 'crashed') {
			void inspectError()
		} else {
			crashAnalysis.value = null
		}
	},
)

if (serverPowerState.value === 'crashed') {
	void inspectError()
}

const downloadLog4jDebug = () => {
	const events = modrinthServersConsole.getWsEventHistory()
	const blob = new Blob([JSON.stringify(events, null, 2)], { type: 'application/json' })
	const url = URL.createObjectURL(blob)
	const a = document.createElement('a')
	a.href = url
	a.download = `ws-debug-${serverId}-${Date.now()}.json`
	document.body.appendChild(a)
	a.click()
	document.body.removeChild(a)
	URL.revokeObjectURL(url)
}
</script>
