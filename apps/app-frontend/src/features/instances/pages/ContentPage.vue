<template>
	<ReadyTransition :pending="loading">
		<template #pending>
			<InstanceListSkeleton variant="content" />
		</template>
		<ContentPageLayout :highlighted-item-id="highlightedItemId" :virtualized="false">
			<template v-if="contentQuery.isError.value || curseforgePending.length > 0" #notices>
				<Admonition
					v-if="contentQuery.isError.value"
					type="warning"
					:header="formatMessage(commonMessages.errorNotificationTitle)"
					inline-actions
					center-content
				>
					<template #actions>
						<Button :disabled="contentQuery.isFetching.value" @click="contentQuery.refetch()">
							{{ formatMessage(commonMessages.retryButton) }}
						</Button>
					</template>
				</Admonition>
				<Admonition
					v-if="curseforgePending.length > 0"
					type="warning"
					:header="
						formatMessage(messages.curseforgePendingHeader, { count: curseforgePending.length })
					"
					inline-actions
					center-content
				>
					{{ formatMessage(messages.curseforgePendingBody) }}
					<template #actions>
						<Button
							type="colored"
							color="orange"
							@click="curseforgePendingModal?.show(instance.id, curseforgePending)"
						>
							<DownloadIcon aria-hidden="true" />
							{{ formatMessage(messages.curseforgePendingAction) }}
						</Button>
					</template>
				</Admonition>
			</template>
			<template #modals="{ switchVersion }">
				<CurseforgePendingFilesModal
					ref="curseforgePendingModal"
					@installed="onCurseforgeFilesInstalled"
					@hide="refetchCurseforgePending"
				/>
				<SyncedContentModal ref="syncedContentModal" />
				<UnknownFileWarningModal
					ref="unknownFileWarningModal"
					mode="mod"
					:file-name="unknownFileName"
					:offer-sandbox="offerSandbox"
					@cancel="resolveUnknownFileWarning(false)"
					@continue="handleUnknownFileContinue"
					@sandbox="handleUnknownFileSandbox"
				/>
				<ManagedContentModal
					ref="managedContentModal"
					:header="managedContentModalHeader"
					:source-name="managed?.card.manager.name"
					:source-icon-url="managed?.card.manager.iconUrl"
					:enable-toggle="!isServerInstance && !isSharedMember && !isContentLocked"
					:action-disabled="isBlocking || isInstanceBusy"
					override-files
					:get-overflow-options="menu"
					:switch-version="
						isServerInstance || isSharedMember || isContentLocked ? undefined : switchVersion
					"
					@update:enabled="toggleManagedItem"
					@bulk:enable="(items) => toggleManagedItems(items, true)"
					@bulk:disable="(items) => toggleManagedItems(items, false)"
				/>
				<ConfirmDisableModal
					ref="managedDisableConfirmModal"
					:count="pendingManagedDisableItems.length"
					item-type="project"
					:warning="policy.disableWarning(pendingManagedDisableItems)"
					:action-disabled="isInstanceBusy"
					@disable="confirmManagedDisable"
				/>
				<ExportModal
					v-if="installedItems.length > 0 && !instance.quarantined"
					ref="exportModal"
					:instance="instance"
				/>
			</template>
		</ContentPageLayout>
	</ReadyTransition>
</template>

<script setup lang="ts">
import { DownloadIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	ConfirmDisableModal,
	ContentPageLayout,
	defineMessages,
	ManagedContentModal,
	provideContentManager,
	ReadyTransition,
	UnknownFileWarningModal,
	useVIntl,
} from '@modrinth/ui'
import { ref } from 'vue'

import CurseforgePendingFilesModal from '@/components/ui/curseforge/CurseforgePendingFilesModal.vue'
import ExportModal from '@/components/ui/ExportModal.vue'
import SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import InstanceListSkeleton from '@/features/instances/InstanceListSkeleton.vue'
import { useInstanceContentManager } from '@/features/instances/content/use-instance-content-manager'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	curseforgePendingHeader: {
		id: 'app.instance.content.curseforge-pending.header',
		defaultMessage:
			'{count, plural, one {# file needs} other {# files need}} to be downloaded by hand',
	},
	curseforgePendingBody: {
		id: 'app.instance.content.curseforge-pending.body',
		defaultMessage:
			"Their authors don't let launchers download them, and they weren't found anywhere on this computer.",
	},
	curseforgePendingAction: {
		id: 'app.instance.content.curseforge-pending.action',
		defaultMessage: 'Download',
	},
})

const {
	context,
	contentQuery,
	instance,
	installedItems,
	loading,
	highlightedItemId,
	isInstanceBusy,
	isContentLocked,
	isSharedMember,
	isServerInstance,
	isBlocking,
	policy,
	syncedContentModal,
	managedContentModal,
	curseforgePendingModal,
	curseforgePending,
	refetchCurseforgePending,
	onCurseforgeFilesInstalled,
	managedState,
	upload,
	menu,
} = useInstanceContentManager()

provideContentManager(context)

const {
	managedDisableConfirmModal,
	pendingManagedDisableItems,
	managed,
	managedContentModalHeader,
	toggleManagedItem,
	toggleManagedItems,
	confirmManagedDisable,
} = managedState

const {
	unknownFileWarningModal,
	unknownFileName,
	offerSandbox,
	resolveUnknownFileWarning,
	handleUnknownFileContinue,
	handleUnknownFileSandbox,
} = upload

const exportModal = ref(null)
</script>
