<script setup lang="ts">
/**
 * Comes up by itself when a game the launcher started goes down.
 *
 * The same diagnosis the Logs tab shows, brought to the player at the moment
 * they are wondering what happened, instead of waiting for them to go looking.
 * A run the player stopped, or one that ended cleanly, raises nothing.
 */
import { CheckIcon, FileTextIcon, FolderOpenIcon, IssuesIcon, UploadIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	defineMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { ref, useTemplateRef } from 'vue'
import { useRouter } from 'vue-router'

import NoctrinthCrashDiagnosis from '@/components/ui/NoctrinthCrashDiagnosis.vue'
import { useAppEvent } from '@/composables/use-app-event'
import { get, getInstanceIconUrl } from '@/helpers/instance'
import {
	analyzeInstanceCrash,
	crashed,
	type CrashFinding,
	sortFindings,
	uploadAllCrashLogs,
	type UploadedCrashLog,
} from '@/helpers/noctrinth-crash'
import { emitPluginEvent } from '@/helpers/noctrinth-plugins'
import { showInstanceInFolder } from '@/helpers/utils.js'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const router = useRouter()

const messages = defineMessages({
	header: { id: 'app.crash-modal.header', defaultMessage: '{instance} crashed' },
	status: { id: 'app.crash-modal.status', defaultMessage: 'Exit status: {status}' },
	nothingFound: {
		id: 'app.crash-modal.nothing-found',
		defaultMessage:
			'The launcher did not recognise the cause. The log has the details, and can be shared from there.',
	},
	openLogs: { id: 'app.crash-modal.open-logs', defaultMessage: 'Open logs' },
	uploadToMclogs: {
		id: 'app.crash-modal.upload-to-mclogs',
		defaultMessage: 'Send logs to mclo.gs',
	},
	moreActions: { id: 'app.crash-modal.more-actions', defaultMessage: 'More actions' },
	uploadingAll: { id: 'app.crash-modal.uploading-all', defaultMessage: 'Uploading…' },
	uploadedCopied: {
		id: 'app.crash-modal.uploaded-copied',
		defaultMessage: '{count} log links copied to clipboard',
	},
	uploadResult: {
		id: 'app.crash-modal.upload-result',
		defaultMessage: 'Uploaded {count} of {total} log files.',
	},
	noLogs: {
		id: 'app.crash-modal.no-logs',
		defaultMessage: 'No log files are available to upload.',
	},
	openFolder: { id: 'app.crash.open-folder', defaultMessage: 'Open instance folder' },
})

const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const diagnosisPanel =
	useTemplateRef<InstanceType<typeof NoctrinthCrashDiagnosis>>('diagnosisPanel')
const crashSequence = ref(0)
const moreActionsOpen = ref(false)

const instanceId = ref('')
const instanceName = ref('')
const instanceIcon = ref<string | undefined>(undefined)
const instanceSubtitle = ref('')
const status = ref('')
const findings = ref<CrashFinding[]>([])
const uploadingAll = ref(false)
const uploadedLogs = ref<UploadedCrashLog[]>([])
const uploadTotal = ref<number | null>(null)
const copiedLinks = ref(false)
let uploadRequest = 0

useAppEvent('process', async (event) => {
	if (event.event !== 'finished') return

	const diagnosis = await analyzeInstanceCrash(event.instance_id)
	if (!crashed(diagnosis)) return

	const instance = await get(event.instance_id).catch(() => null)
	instanceId.value = event.instance_id
	instanceName.value = instance?.name ?? event.instance_id
	instanceIcon.value = getInstanceIconUrl(instance?.icon_path)
	instanceSubtitle.value = instance
		? [instance.loader, instance.game_version].filter(Boolean).join(' · ')
		: ''
	status.value = diagnosis.exit?.status ?? ''
	findings.value = sortFindings(diagnosis.findings)
	crashSequence.value++
	moreActionsOpen.value = false
	uploadRequest++
	uploadedLogs.value = []
	uploadTotal.value = null
	copiedLinks.value = false
	uploadingAll.value = false
	emitPluginEvent('instance:crash', {
		instanceId: instanceId.value,
		instanceName: instanceName.value,
		status: status.value,
		findings: findings.value.map((f) => ({ rule: f.rule, severity: f.severity })),
	})
	modal.value?.show()
})

async function openLogs() {
	modal.value?.hide()
	await router.push(`/instance/${encodeURIComponent(instanceId.value)}/logs`)
}

async function handleUploadAll() {
	if (!instanceId.value || uploadingAll.value) return
	const request = ++uploadRequest
	uploadingAll.value = true
	uploadedLogs.value = []
	uploadTotal.value = null
	copiedLinks.value = false
	try {
		const { uploaded, summary, total } = await uploadAllCrashLogs(instanceId.value)
		if (request !== uploadRequest) return
		uploadedLogs.value = uploaded
		uploadTotal.value = total
		if (summary) {
			await navigator.clipboard.writeText(summary)
			if (request === uploadRequest) copiedLinks.value = true
		}
	} catch (error) {
		if (request === uploadRequest) handleError(error as Error)
	} finally {
		if (request === uploadRequest) uploadingAll.value = false
	}
}
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { instance: instanceName })"
		scrollable
		max-width="620px"
	>
		<div class="flex flex-col gap-4">
			<div
				class="flex items-center justify-between gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 px-3.5 py-2.5"
			>
				<div class="flex min-w-0 items-center gap-3">
					<Avatar :src="instanceIcon" :alt="instanceName" size="36px" class="shrink-0" />
					<div class="flex min-w-0 flex-col">
						<span class="truncate text-sm font-semibold text-contrast">{{ instanceName }}</span>
						<span v-if="instanceSubtitle" class="truncate text-xs capitalize text-secondary">
							{{ instanceSubtitle }}
						</span>
					</div>
				</div>
				<span
					v-if="status"
					class="shrink-0 rounded-full bg-highlight-red px-2.5 py-1 font-mono text-xs font-medium text-red"
				>
					{{ formatMessage(messages.status, { status }) }}
				</span>
			</div>

			<NoctrinthCrashDiagnosis
				v-if="findings.length"
				ref="diagnosisPanel"
				:key="crashSequence"
				:instance-id="instanceId"
				:findings="findings"
				permanent
				embedded
			/>
			<div
				v-else
				class="flex items-start gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
			>
				<div class="grid size-9 shrink-0 place-items-center rounded-xl bg-highlight-orange">
					<IssuesIcon class="size-5 text-orange" />
				</div>
				<p class="m-0 text-sm leading-relaxed text-secondary">
					{{ formatMessage(messages.nothingFound) }}
				</p>
			</div>

			<div
				v-if="uploadTotal !== null"
				role="status"
				class="flex flex-col gap-1.5 rounded-2xl border border-solid border-brand/30 bg-surface-3 p-3 text-xs"
			>
				<div
					v-if="copiedLinks && uploadedLogs.length === uploadTotal"
					class="flex items-center gap-1.5 font-medium text-brand"
				>
					<CheckIcon class="size-4 shrink-0" aria-hidden="true" />
					<span>{{ formatMessage(messages.uploadedCopied, { count: uploadedLogs.length }) }}</span>
				</div>
				<span v-else-if="uploadTotal === 0">{{ formatMessage(messages.noLogs) }}</span>
				<span v-else>
					{{
						formatMessage(messages.uploadResult, { count: uploadedLogs.length, total: uploadTotal })
					}}
				</span>
				<div v-if="uploadedLogs.length" class="flex flex-wrap gap-2">
					<a
						v-for="item in uploadedLogs"
						:key="item.name"
						:href="item.url"
						target="_blank"
						rel="noopener noreferrer"
						class="rounded-lg bg-surface-4 px-2 py-1 font-mono text-[11px] text-contrast underline-offset-2 hover:underline"
					>
						{{ item.name }}
					</a>
				</div>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2">
				<Button
					type="quiet"
					:aria-expanded="moreActionsOpen"
					aria-controls="crash-more-actions"
					@click="moreActionsOpen = !moreActionsOpen"
				>
					{{ formatMessage(messages.moreActions) }}
				</Button>
				<Button
					:type="diagnosisPanel?.hasPrimaryRepair ? 'outlined' : 'colored'"
					color="brand"
					class="ml-auto"
					@click="openLogs"
				>
					<FileTextIcon aria-hidden="true" />
					{{ formatMessage(messages.openLogs) }}
				</Button>
			</div>
			<div
				v-show="moreActionsOpen"
				id="crash-more-actions"
				class="flex flex-wrap gap-2 border-0 border-t border-solid border-surface-4 pt-3"
			>
				<Button type="quiet" @click="showInstanceInFolder(instanceId)">
					<FolderOpenIcon aria-hidden="true" />
					{{ formatMessage(messages.openFolder) }}
				</Button>
				<Button type="outlined" :disabled="uploadingAll" @click="handleUploadAll">
					<UploadIcon aria-hidden="true" />
					{{ formatMessage(uploadingAll ? messages.uploadingAll : messages.uploadToMclogs) }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>
