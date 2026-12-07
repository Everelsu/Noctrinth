<template>
	<div data-guide="instance-logs" class="flex h-full min-h-0 min-w-0 flex-col gap-3">
		<div
			v-if="isLive && (unexplainedExit || canAnalyseWithMclogs)"
			class="flex flex-wrap items-center justify-between gap-2"
		>
			<p v-if="unexplainedExit" class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.unexplainedExit, { status: unexplainedExit }) }}
			</p>
			<ButtonStyled v-if="canAnalyseWithMclogs" class="ml-auto">
				<button type="button" :disabled="analysingWithMclogs" @click="analyseForCrash">
					{{ formatMessage(messages.analyseWithMclogs) }}
				</button>
			</ButtonStyled>
		</div>
		<p v-if="isLive && remoteAnalysisMessage" class="m-0 text-sm text-secondary" role="status">
			{{ formatMessage(remoteAnalysisMessage) }}
		</p>
		<NoctrinthCrashDiagnosis
			v-if="localFindings.length"
			:instance-id="instanceId"
			:findings="localFindings"
			:on-open-settings="instancePage.openSettings"
			collapsible
			@dismiss="dismissLocalFindings"
		/>
		<!--
			One console is two games talking over each other once an instance is
			running twice, so each copy gets its own. One copy, or none, is the page
			as it has always been: the live log alongside every log kept on disk.
		-->
		<NoctrinthCopiesConsole v-if="runningCopies.length > 1" :copies="runningCopies" />
		<ConsolePageLayout v-else />
	</div>
</template>

<script setup>
import {
	ButtonStyled,
	ConsolePageLayout,
	defineMessages,
	injectModrinthClient,
	injectNotificationManager,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, shallowRef, triggerRef, watch, watchEffect } from 'vue'

import NoctrinthCopiesConsole from '@/components/ui/NoctrinthCopiesConsole.vue'
import NoctrinthCrashDiagnosis from '@/components/ui/NoctrinthCrashDiagnosis.vue'
import { useAppEvent } from '@/composables/use-app-event'
import { useInstanceConsole } from '@/composables/useInstanceConsole'
import { useHistoricalLog } from '@/features/instances/logs/use-historical-log'
import { get_full_path } from '@/helpers/instance'
import { delete_logs_by_filename, get_live_log_buffer } from '@/helpers/logs.js'
import { analyzeInstanceCrash, hasUnexplainedExit } from '@/helpers/noctrinth-crash'
import { highlightInFolder, openPath } from '@/helpers/utils.js'

import { injectInstancePage } from '../instance-context'
import { instanceKeys, instanceProcessesQueryOptions } from '../query-options'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	liveLog: { id: 'app.instance.logs.live', defaultMessage: 'Live Log' },
	unknownLog: { id: 'app.instance.logs.unknown-file', defaultMessage: 'Unknown' },
	openLogFile: { id: 'noctrinth.instance.logs.open-file', defaultMessage: 'Open file' },
	openLogsFolder: { id: 'noctrinth.instance.logs.open-folder', defaultMessage: 'Logs folder' },
	unexplainedExit: {
		id: 'noctrinth.instance.logs.unexplained-exit',
		defaultMessage: 'Minecraft exited with status {status}. The cause could not be determined.',
	},
	analyseWithMclogs: {
		id: 'noctrinth.instance.logs.analyse-with-mclogs',
		defaultMessage: 'Analyse log with mclo.gs',
	},
	noRemoteFindings: {
		id: 'noctrinth.instance.logs.no-remote-findings',
		defaultMessage: 'mclo.gs found no known issues in this log.',
	},
	remoteAnalysisFailed: {
		id: 'noctrinth.instance.logs.remote-analysis-failed',
		defaultMessage: 'Could not analyse the log with mclo.gs.',
	},
})

const client = injectModrinthClient()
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

const crashAnalysis = ref(null)
const analysingWithMclogs = ref(false)
const remoteAnalysisMessage = shallowRef(null)
const unexplainedExit = ref(null)
const canAnalyseWithMclogs = computed(
	() => !instancePage.offline.value && liveConsole.output.value.length > 0,
)
let diagnosisRequest = 0
let remoteAnalysisRequest = 0

const localFindings = ref([])
const currentDiagnosisFingerprint = ref(null)

function diagnosisFingerprint(diagnosis) {
	const latestModified = diagnosis.sources.reduce((max, s) => Math.max(max, s.modified || 0), 0)
	const rules = diagnosis.findings.map((f) => f.rule).join(',')
	return `${latestModified}:${rules}`
}

function dismissedCrashKey() {
	return `noctrinth:dismissed-crash:${instanceId.value}`
}

function dismissLocalFindings() {
	if (isLive.value && currentDiagnosisFingerprint.value) {
		try {
			localStorage.setItem(dismissedCrashKey(), currentDiagnosisFingerprint.value)
		} catch {
			// Ignore storage quota errors
		}
	}
	localFindings.value = []
}

/**
 * Reads what the instance left on disk: the crash report, the JVM error file
 * and the tail of the log. Runs when the page opens and when a run ends, which
 * is when those files are complete.
 */
async function diagnoseInstance() {
	if (!isLive.value) return
	const request = ++diagnosisRequest
	const diagnosis = await analyzeInstanceCrash(instanceId.value)
	if (request !== diagnosisRequest || !isLive.value) return
	unexplainedExit.value = hasUnexplainedExit(diagnosis) ? diagnosis.exit.status : null
	if (!diagnosis.findings.length) {
		currentDiagnosisFingerprint.value = null
		localFindings.value = []
		return
	}
	const fingerprint = diagnosisFingerprint(diagnosis)
	currentDiagnosisFingerprint.value = fingerprint
	try {
		if (localStorage.getItem(dismissedCrashKey()) === fingerprint) {
			localFindings.value = []
			return
		}
	} catch {
		// Ignore storage access errors
	}
	localFindings.value = diagnosis.findings
}

async function analyseForCrash() {
	if (!isLive.value || !canAnalyseWithMclogs.value || analysingWithMclogs.value) return
	const request = ++remoteAnalysisRequest
	analysingWithMclogs.value = true
	remoteAnalysisMessage.value = null
	crashAnalysis.value = null
	try {
		const content = await get_live_log_buffer(instanceId.value)
		if (request !== remoteAnalysisRequest || !isLive.value) return
		if (!content) {
			remoteAnalysisMessage.value = messages.remoteAnalysisFailed
			return
		}
		const data = await client.mclogs.insights_v1.analyse(content)
		if (request !== remoteAnalysisRequest) return
		if (data.analysis?.problems?.length > 0) {
			crashAnalysis.value = data
		} else {
			remoteAnalysisMessage.value = messages.noRemoteFindings
		}
	} catch {
		if (request === remoteAnalysisRequest) {
			remoteAnalysisMessage.value = messages.remoteAnalysisFailed
		}
	} finally {
		if (request === remoteAnalysisRequest) analysingWithMclogs.value = false
	}
}

function resetDiagnosis() {
	diagnosisRequest++
	remoteAnalysisRequest++
	localFindings.value = []
	unexplainedExit.value = null
	currentDiagnosisFingerprint.value = null
	crashAnalysis.value = null
	remoteAnalysisMessage.value = null
	analysingWithMclogs.value = false
}

const selectedLog = computed(() => filteredLogs.value[selectedLogIndex.value])
const history = useHistoricalLog(instanceId, selectedLog)
watch(history.output, (output) => {
	historicalConsole.clear()
	if (output) historicalConsole.addLegacyLog(output)
})
watch(history.diagnosis, (diagnosis) => {
	if (!isLive.value && diagnosis) localFindings.value = diagnosis.findings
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
	shareDisabled: instancePage.offline,
	emptyStateType: 'instance',
	crashAnalysis,
	onDismissCrash: () => {
		crashAnalysis.value = null
	},
})

watch(selectedLogIndex, (newIndex) => {
	resetDiagnosis()
	if (newIndex === 0) void diagnoseInstance()
})

selectedLogIndex.value = 0

if (!instancePage.playing.value) {
	void diagnoseInstance()
}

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
		resetDiagnosis()
		invalidate()
		void historicalLogsQuery.refetch()
		selectedLogIndex.value = 0
	}
	if (e.event === 'finished') {
		invalidate()
		const { data } = await historicalLogsQuery.refetch()
		if (data) logs.value = buildLogList(data)
		void diagnoseInstance()
	}
})
</script>
