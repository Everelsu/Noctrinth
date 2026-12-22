<template>
	<div v-if="project || error" class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">Modgrade</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">Modgrade</h2>
		<div class="flex min-w-0 max-w-full flex-col gap-3" :class="browse ? 'text-sm' : ''">
			<div v-if="error" class="flex items-center gap-2 text-secondary">
				<TriangleAlertIcon aria-hidden="true" class="size-4 shrink-0" />
				<span>{{ formatMessage(messages.loadError) }}</span>
			</div>
			<template v-else-if="project">
				<div
					v-for="row in rows"
					:key="row.key"
					v-tooltip="row.tooltip"
					class="flex w-full min-w-0 items-start gap-2 leading-[1.2]"
					:class="row.class ?? 'text-primary'"
				>
					<component
						:is="row.icon"
						aria-hidden="true"
						class="mt-0.5 size-4 shrink-0"
						:style="row.iconColor ? { color: row.iconColor } : undefined"
					/>
					<span class="flex min-w-0 flex-1 flex-col gap-1 break-words leading-tight">
						<span>{{ row.text }}</span>
						<span v-for="detail in row.details" :key="detail" class="text-xs text-secondary">
							{{ detail }}
						</span>
					</span>
				</div>
				<a
					:href="project.url"
					target="_blank"
					rel="noopener nofollow ugc"
					class="flex w-fit max-w-full items-center gap-2 font-semibold leading-[1.2] text-primary no-underline hover:underline"
				>
					<ShieldIcon aria-hidden="true" class="size-4 shrink-0" />
					<span class="truncate">{{ formatMessage(messages.viewReport) }}</span>
					<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
				</a>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	ClockIcon,
	CodeIcon,
	ExternalIcon,
	FileSearchCornerIcon,
	InfoIcon,
	ShieldAlertIcon,
	ShieldCheckIcon,
	ShieldIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import { defineMessages, type ProjectSidebarVariant, useRelativeTime, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { type Component, computed } from 'vue'

import { fetchModgradeProject, type ModgradeProject } from './external-apis'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const props = defineProps<{
	projectSlug: string
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()
const browse = computed(() => props.variant === 'browse')

const messages = defineMessages({
	loadError: {
		id: 'app.project.extras.modgrade.load-error',
		defaultMessage: 'Failed to load Modgrade data',
	},
	passed: { id: 'app.project.extras.modgrade.passed', defaultMessage: 'No issues found' },
	partlyChecked: {
		id: 'app.project.extras.modgrade.partly-checked',
		defaultMessage: 'Partly checked',
	},
	warning: { id: 'app.project.extras.modgrade.warning', defaultMessage: 'Suspicious code found' },
	malware: { id: 'app.project.extras.modgrade.malware', defaultMessage: 'Malware found' },
	possibleMalware: {
		id: 'app.project.extras.modgrade.possible-malware',
		defaultMessage: 'Possible malware in an included project',
	},
	malwareElsewhere: {
		id: 'app.project.extras.modgrade.malware-elsewhere',
		defaultMessage: 'Malware found on another platform only',
	},
	someFiles: {
		id: 'app.project.extras.modgrade.some-files',
		defaultMessage: 'Only some files are affected',
	},
	notChecked: { id: 'app.project.extras.modgrade.not-checked', defaultMessage: 'Not checked yet' },
	checked: {
		id: 'app.project.extras.modgrade.checked',
		defaultMessage:
			'{checked} of {total, plural, one {# latest file} other {# latest files}} checked',
	},
	readInPart: {
		id: 'app.project.extras.modgrade.read-in-part',
		defaultMessage: '{count, plural, one {# file} other {# files}} only partly readable',
	},
	cannotCheck: {
		id: 'app.project.extras.modgrade.cannot-check',
		defaultMessage: "{count, plural, one {# file} other {# files}} can't be downloaded for checks",
	},
	lastChecked: {
		id: 'app.project.extras.modgrade.last-checked',
		defaultMessage: 'Last checked {time}',
	},
	viewReport: { id: 'app.project.extras.modgrade.view-report', defaultMessage: 'View on Modgrade' },
})

interface Row {
	key: string
	icon: Component
	text: string
	class?: string
	iconColor?: string
	tooltip?: string
	details?: string[]
}

const modgradeQuery = useQuery(
	computed(() => ({
		queryKey: ['project', 'extras', 'modgrade', props.projectSlug],
		queryFn: () => fetchModgradeProject(props.projectSlug),
		enabled: !!props.projectSlug,
		staleTime: 10 * 60_000,
		retry: false,
	})),
)

const project = computed(() => modgradeQuery.data.value?.project ?? null)
const malwareOnModrinth = computed(() => modgradeQuery.data.value?.malwareOnModrinth ?? false)
const error = computed(() => modgradeQuery.isError.value)

function securityRow(p: ModgradeProject): Row {
	switch (p.security) {
		case 'passed':
			return {
				key: 'security',
				icon: ShieldCheckIcon,
				text: formatMessage(messages.passed),
				iconColor: 'var(--color-green)',
			}
		case 'partly_checked':
			return { key: 'security', icon: ShieldIcon, text: formatMessage(messages.partlyChecked) }
		case 'warning':
			return {
				key: 'security',
				icon: ShieldAlertIcon,
				text: formatMessage(messages.warning),
				class: 'text-orange',
				iconColor: 'var(--color-orange)',
			}
		case 'malware':
			if (!malwareOnModrinth.value) {
				return {
					key: 'security',
					icon: ShieldIcon,
					text: formatMessage(messages.malwareElsewhere),
				}
			}
			return {
				key: 'security',
				icon: ShieldAlertIcon,
				text: formatMessage(p.malware_confirmed ? messages.malware : messages.possibleMalware),
				class: p.malware_confirmed ? 'text-red' : 'text-orange',
				iconColor: p.malware_confirmed ? 'var(--color-red)' : 'var(--color-orange)',
			}
		default:
			return {
				key: 'security',
				icon: ShieldIcon,
				text: formatMessage(messages.notChecked),
				class: 'text-secondary',
			}
	}
}

const rows = computed<Row[]>(() => {
	const p = project.value
	if (!p) return []
	const out: Row[] = [securityRow(p)]

	if (p.security === 'malware' && malwareOnModrinth.value && p.malware_scope === 'some_files') {
		out.push({ key: 'scope', icon: InfoIcon, text: formatMessage(messages.someFiles) })
	}

	const coverage = p.coverage
	if (coverage && coverage.latest_files > 0) {
		out.push({
			key: 'checked',
			icon: FileSearchCornerIcon,
			text: formatMessage(messages.checked, {
				checked: coverage.checked,
				total: coverage.latest_files,
			}),
		})
		if (coverage.read_in_part > 0) {
			out.push({
				key: 'readInPart',
				icon: CodeIcon,
				text: formatMessage(messages.readInPart, { count: coverage.read_in_part }),
			})
		}
		if (coverage.cannot_check > 0) {
			out.push({
				key: 'cannotCheck',
				icon: CodeIcon,
				text: formatMessage(messages.cannotCheck, { count: coverage.cannot_check }),
			})
		}
	}

	if (p.checked_at) {
		out.push({
			key: 'lastChecked',
			icon: ClockIcon,
			text: formatMessage(messages.lastChecked, { time: formatRelativeTime(p.checked_at) }),
			tooltip: new Date(p.checked_at).toLocaleString(),
		})
	}

	return out
})
</script>
