<template>
	<div data-guide="instance-logs" class="flex flex-1 min-h-0 min-w-0 flex-col gap-3">
		<!--
			One console is two games talking over each other once an instance is
			running twice, so each copy gets its own. One copy, or none, is the page
			as it has always been: the live log alongside every log kept on disk.
		-->
		<NoctrinthCopiesConsole v-if="runningCopies.length > 1" :copies="runningCopies" />
		<ConsolePageLayout v-else hide-share min-log-height="550px" />
	</div>
</template>

<script setup>
import {
	ConsolePageLayout,
	defineMessages,
	injectNotificationManager,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, shallowRef, triggerRef, watch, watchEffect } from 'vue'

import NoctrinthCopiesConsole from '@/components/ui/NoctrinthCopiesConsole.vue'
import { useAppEvent } from '@/composables/use-app-event'
import { useInstanceConsole } from '@/composables/useInstanceConsole'
import { injectInstancePage } from '@/features/instances/instance-context'
import { useHistoricalLog } from '@/features/instances/logs/use-historical-log'
import { instanceKeys, instanceProcessesQueryOptions } from '@/features/instances/queries'
import { get_full_path } from '@/helpers/instance'
import { delete_logs_by_filename } from '@/helpers/logs.js'
import { highlightInFolder, openPath } from '@/helpers/utils.js'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	liveLog: { id: 'app.instance.logs.live', defaultMessage: 'Live Log' },
	unknownLog: { id: 'app.instance.logs.unknown-file', defaultMessage: 'Unknown' },
	openLogFile: { id: 'noctrinth.instance.logs.open-file', defaultMessage: 'Open file' },
	openLogsFolder: { id: 'noctrinth.instance.logs.open-folder', defaultMessage: 'Logs folder' },
})
const { handleError } = injectNotificationManager()
const instancePage = injectInstancePage()
const instanceId = instancePage.instanceId
const {
	liveConsole,
	historicalConsole,
	hydrate,
	getHistoricalLogs,
	invalidate,
	clearLive,
	release,
} = useInstanceConsole(instanceId.value)
onBeforeUnmount(release)

const consoleHydrationQuery = useQuery({
	queryKey: computed(() => instanceKeys.console(instanceId.value)),
	networkMode: 'always',
	queryFn: async () => {
		await hydrate()
		return true
	},
	staleTime: 0,
	refetchOnMount: 'always',
})

void consoleHydrationQuery.suspense()

function buildLogList(rawLogs) {
	return [
		{ name: formatMessage(messages.liveLog), live: true },
		...rawLogs
			.filter(
				(log) =>
					log.filename !== 'latest_stdout.log' &&
					log.filename !== 'latest_stdout' &&
					log.filename !== 'launcher_log.txt' &&
					(log.output == null || log.output !== '') &&
					(log.filename.includes('.log') || log.filename.endsWith('.txt')),
			)
			.map((log) => ({
				...log,
				name: log.filename || formatMessage(messages.unknownLog),
			})),
	]
}

const logs = ref(buildLogList([]))
const historicalLogsQuery = useQuery({
	queryKey: computed(() => instanceKeys.logs(instanceId.value)),
	networkMode: 'always',
	queryFn: getHistoricalLogs,
	staleTime: 0,
})
watch(
	historicalLogsQuery.data,
	(allLogs) => {
		if (allLogs) logs.value = buildLogList(allLogs)
	},
	{ immediate: true },
)
watch(historicalLogsQuery.error, (error) => {
	if (error) handleError(error)
})

// The copies of this instance that are running, which is what decides whether
// this page shows one console or one per copy.
const processesQuery = useQuery(
	computed(() => ({
		...instanceProcessesQueryOptions(instanceId.value),
		enabled: !!instanceId.value,
	})),
)
// Oldest first, so the panes keep their places instead of swapping about
// whenever the list is fetched again.
const runningCopies = computed(() =>
	[...(processesQuery.data.value ?? [])].sort((a, b) =>
		String(a.start_time ?? '').localeCompare(String(b.start_time ?? '')),
	),
)

const selectedLogIndex = ref(0)
const isLive = computed(() => selectedLogIndex.value === 0)

const filteredLogs = computed(() =>
	instancePage.playing.value
		? logs.value.filter((l) => l.live || l.name !== 'latest.log')
		: logs.value,
)

const logSources = computed(() =>
	filteredLogs.value.map((l, i) => ({
		id: String(i),
		name: l?.name ?? `Log ${i}`,
		live: l?.live ?? false,
	})),
)

const activeConsole = computed(() => (isLive.value ? liveConsole : historicalConsole))

const logLines = shallowRef(activeConsole.value.output.value)
watchEffect(() => {
	logLines.value = activeConsole.value.output.value
	triggerRef(logLines)
})

const selectedLog = computed(() => filteredLogs.value[selectedLogIndex.value])
const history = useHistoricalLog(instanceId, selectedLog)
watch(history.output, (output) => {
	historicalConsole.clear()
	if (output) historicalConsole.addLegacyLog(output)
})
watch(history.error, (error) => {
	if (error) handleError(error)
})

const deleteDisabled = computed(() => {
	const log = selectedLog.value
	if (!log || log.live) return true
	return log.filename === 'latest.log' && instancePage.playing.value
})

async function deleteSelectedLog() {
	const log = selectedLog.value
	if (!log || log.live) return
	await delete_logs_by_filename(instanceId.value, log.log_type, log.filename)
	invalidate()
	const { data } = await historicalLogsQuery.refetch()
	if (data) logs.value = buildLogList(data)
	selectedLogIndex.value = 0
}

const openFileLabel = computed(() =>
	formatMessage(isLive.value ? messages.openLogsFolder : messages.openLogFile),
)

async function openSelectedLog() {
	try {
		const instancePath = await get_full_path(instanceId.value)
		const log = selectedLog.value
		if (log && !log.live && log.filename) {
			const folder = log.log_type === 'crash_report' ? 'crash-reports' : 'logs'
			const filePath = `${instancePath}/${folder}/${log.filename}`
			try {
				await openPath(filePath)
			} catch {
				await highlightInFolder(filePath)
			}
			return
		}
		const logsFolder = `${instancePath}/logs`
		try {
			await openPath(logsFolder)
		} catch {
			await openPath(instancePath)
		}
	} catch (error) {
		handleError(error)
	}
}

provideConsoleManager({
	logLines,
	logSources,
	activeLogSourceIndex: selectedLogIndex,
	showCommandInput: false,
	loading: history.loading,
	hasEarlier: history.hasEarlier,
	loadingEarlier: history.loadingEarlier,
	loadEarlier: history.loadEarlier,
	loadAll: history.loadAll,
	onClear: () => {
		if (!isLive.value) return
		void clearLive()
	},
	onOpenFile: openSelectedLog,
	openFileLabel,
	onDelete: deleteSelectedLog,
	deleteDisabled,
	deleteDisabledTooltip: 'Cannot delete latest.log while the instance is running',
	emptyStateType: 'instance',
})

useAppEvent('log', (payload) => {
	if (payload.instance_id !== instanceId.value) return

	// While an instance is running twice, every copy has a console of its own and
	// this one is not shown. It follows the copy that started last, which is the
	// one the buffer behind it holds, so that it is coherent the moment the other
	// copies stop and the page comes back to a single console.
	const newest = runningCopies.value[runningCopies.value.length - 1]
	if (newest && payload.process_uuid && payload.process_uuid !== newest.uuid) return

	if (payload.type === 'log4j') {
		liveConsole.addLog4jEvent(payload)
	} else if (payload.type === 'legacy') {
		liveConsole.addLegacyLog(payload.message)
	}
})

useAppEvent('process', async (e) => {
	if (e.instance_id !== instanceId.value) return
	// A copy starting or stopping is what adds or takes away a console.
	void processesQuery.refetch()
	if (e.event === 'launched') {
		liveConsole.clear()
		invalidate()
		void historicalLogsQuery.refetch()
		selectedLogIndex.value = 0
	}
	if (e.event === 'finished') {
		invalidate()
		const { data } = await historicalLogsQuery.refetch()
		if (data) logs.value = buildLogList(data)
	}
})
</script>
