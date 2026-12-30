<script setup lang="ts">
import {
	CheckCircleIcon,
	DownloadIcon,
	FileCodeIcon,
	GlobeIcon,
	ShieldAlertIcon,
	ShieldCheckIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	defineMessages,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import type { PluginPackageInspection } from '@/helpers/noctrinth-plugins'

const emit = defineEmits<{
	confirm: [payload: { filePath: string; inspection: PluginPackageInspection }]
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: { id: 'app.plugins.analyzer.header', defaultMessage: 'Install local package' },
	riskLow: { id: 'app.plugins.analyzer.risk.low', defaultMessage: 'Low risk' },
	riskMedium: { id: 'app.plugins.analyzer.risk.medium', defaultMessage: 'Medium risk' },
	riskHigh: { id: 'app.plugins.analyzer.risk.high', defaultMessage: 'High risk' },
	highRiskWarningTitle: {
		id: 'app.plugins.analyzer.high-warning.title',
		defaultMessage: 'Static analyzer flagged potentially sensitive code',
	},
	highRiskWarningBody: {
		id: 'app.plugins.analyzer.high-warning.body',
		defaultMessage:
			'Local plugins run with full access to Noctrinth. Only install packages from authors you trust.',
	},
	cleanSummary: {
		id: 'app.plugins.analyzer.clean',
		defaultMessage: 'No suspicious patterns detected across {count} scanned files.',
	},
	findingsTitle: {
		id: 'app.plugins.analyzer.findings',
		defaultMessage: 'Analyzer findings ({count})',
	},
	domainsTitle: {
		id: 'app.plugins.analyzer.domains',
		defaultMessage: 'External hosts referenced',
	},
	singleFileBadge: {
		id: 'app.plugins.analyzer.single-file',
		defaultMessage: 'Single-file plugin',
	},
	installAnyway: {
		id: 'app.plugins.analyzer.install-anyway',
		defaultMessage: 'Trust & install',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()
const filePath = ref('')
const inspection = ref<PluginPackageInspection | null>(null)
const installing = ref(false)

const report = computed(() => inspection.value?.report ?? null)
const manifest = computed(() => inspection.value?.manifest ?? null)

function show(path: string, data: PluginPackageInspection) {
	filePath.value = path
	inspection.value = data
	installing.value = false
	modal.value?.show()
}

function hide() {
	installing.value = false
	modal.value?.hide()
}

function setInstalling(val: boolean) {
	installing.value = val
}

function confirmInstall() {
	if (!inspection.value || installing.value) return
	installing.value = true
	emit('confirm', { filePath: filePath.value, inspection: inspection.value })
}

function severityTextClass(severity: string) {
	if (severity === 'high') return 'text-red'
	if (severity === 'medium') return 'text-orange'
	return 'text-secondary'
}

defineExpose({ show, hide, setInstalling })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		max-width="600px"
		width="100%"
		scrollable
	>
		<div v-if="manifest && report" class="flex flex-col gap-5">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div class="min-w-0 flex-1">
					<div class="flex flex-wrap items-baseline gap-2">
						<span class="text-lg font-bold text-contrast">{{ manifest.name }}</span>
						<span class="text-sm text-secondary">v{{ manifest.version }}</span>
					</div>
					<p v-if="manifest.description" class="m-0 mt-1 text-sm text-secondary">
						{{ manifest.description }}
					</p>
					<div class="mt-2 flex flex-wrap items-center gap-2 text-xs text-secondary">
						<span>{{ manifest.id }}</span>
						<span v-if="manifest.author">· {{ manifest.author }}</span>
						<span v-if="inspection?.isSingleFile" class="inline-flex items-center gap-1">
							· <FileCodeIcon class="size-3.5" aria-hidden="true" />
							{{ formatMessage(messages.singleFileBadge) }}
						</span>
					</div>
				</div>

				<div
					class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-button-bg px-3 py-1 text-xs font-semibold"
					:class="
						report.riskLevel === 'high'
							? 'text-red'
							: report.riskLevel === 'medium'
								? 'text-orange'
								: 'text-green'
					"
				>
					<ShieldAlertIcon v-if="report.riskLevel === 'high'" class="size-4" aria-hidden="true" />
					<TriangleAlertIcon
						v-else-if="report.riskLevel === 'medium'"
						class="size-4"
						aria-hidden="true"
					/>
					<ShieldCheckIcon v-else class="size-4" aria-hidden="true" />
					{{
						report.riskLevel === 'high'
							? formatMessage(messages.riskHigh)
							: report.riskLevel === 'medium'
								? formatMessage(messages.riskMedium)
								: formatMessage(messages.riskLow)
					}}
				</div>
			</div>

			<Admonition
				v-if="report.riskLevel === 'high'"
				type="warning"
				:header="formatMessage(messages.highRiskWarningTitle)"
			>
				{{ formatMessage(messages.highRiskWarningBody) }}
			</Admonition>

			<div
				v-if="report.findings.length === 0"
				class="flex items-center gap-2 border-0 border-t border-solid border-divider pt-4 text-sm text-primary"
			>
				<CheckCircleIcon class="size-4 shrink-0 text-green" aria-hidden="true" />
				<span>{{ formatMessage(messages.cleanSummary, { count: report.filesScanned }) }}</span>
			</div>

			<div v-else class="flex flex-col gap-2 border-0 border-t border-solid border-divider pt-4">
				<span class="text-sm font-semibold text-contrast">
					{{ formatMessage(messages.findingsTitle, { count: report.findings.length }) }}
				</span>
				<div class="flex max-h-60 flex-col divide-y divide-divider overflow-y-auto pr-1">
					<div
						v-for="(finding, idx) in report.findings"
						:key="`${finding.code}-${finding.file}-${idx}`"
						class="flex flex-col gap-1 py-2.5 text-xs first:pt-1 last:pb-1"
					>
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="font-medium text-contrast">{{ finding.message }}</span>
							<span class="font-semibold" :class="severityTextClass(finding.severity)">
								{{ finding.severity }}
							</span>
						</div>
						<div class="font-mono text-secondary">
							{{ finding.file }}<span v-if="finding.line">:{{ finding.line }}</span>
						</div>
						<code
							v-if="finding.snippet"
							class="mt-0.5 block truncate rounded-lg bg-surface-1 px-2.5 py-1.5 font-mono text-xs text-primary"
						>
							{{ finding.snippet }}
						</code>
					</div>
				</div>
			</div>

			<div
				v-if="report.domains.length > 0"
				class="flex flex-col gap-2 border-0 border-t border-solid border-divider pt-4"
			>
				<span class="text-sm font-semibold text-contrast">
					{{ formatMessage(messages.domainsTitle) }}
				</span>
				<div class="flex flex-wrap gap-1.5">
					<span
						v-for="domain in report.domains"
						:key="domain"
						class="inline-flex items-center gap-1 rounded-full bg-button-bg px-2.5 py-0.5 font-mono text-xs text-secondary"
					>
						<GlobeIcon class="size-3" aria-hidden="true" />
						{{ domain }}
					</span>
				</div>
			</div>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button :disabled="installing" @click="hide">
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					type="colored"
					:color="report?.riskLevel === 'high' ? 'orange' : 'brand'"
					:disabled="installing"
					@click="confirmInstall"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(messages.installAnyway) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
