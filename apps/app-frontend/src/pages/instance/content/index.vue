<template>
	<ReadyTransition :pending="loading">
		<ContentPageLayout :highlighted-item-id="highlightedItemId">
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
			<template #modals>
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
				<ShareModalWrapper
					ref="shareModal"
					:share-title="formatMessage(messages.shareTitle)"
					:share-text="formatMessage(messages.shareText)"
					:open-in-new-tab="false"
				/>
				<ManagedContentModal
					ref="managedContentModal"
					:header="managedContentModalHeader"
					:source-name="managedContent?.card.manager.name"
					:source-icon-url="managedContent?.card.manager.iconUrl"
					:enable-toggle="!isServerInstance && !isSharedMember && !isContentLocked"
					:action-disabled="isBulkOperating || isInstanceBusy"
					override-files
					:get-overflow-options="getOverflowOptions"
					:switch-version="
						isServerInstance || isSharedMember || isContentLocked ? undefined : handleSwitchVersion
					"
					@update:enabled="handleManagedContentToggle"
					@bulk:enable="(items) => handleManagedContentBulkToggle(items, true)"
					@bulk:disable="(items) => handleManagedContentBulkToggle(items, false)"
				/>
				<ConfirmDisableModal
					ref="sharedDisableConfirmModal"
					:count="pendingManagedContentDisableItems.length"
					:item-type="formatMessage(messages.contentTypeProject)"
					:warning="managedContentPolicy.disableWarning(pendingManagedContentDisableItems)"
					:action-disabled="isInstanceBusy"
					@disable="confirmPendingManagedContentDisable"
				/>
				<ConfirmModpackUpdateModal
					ref="modpackUpdateConfirmModal"
					:downgrade="isModpackUpdateDowngrade"
					:backup-tip="
						[displayedModpackProject?.title, pendingModpackUpdateVersion?.version_number]
							.filter(Boolean)
							.join(' ')
					"
					@confirm="handleModpackUpdateConfirm"
					@cancel="handleModpackUpdateCancel"
				/>
				<ExportModal
					v-if="projects.length > 0 && !instance.quarantined"
					ref="exportModal"
					:instance="instance"
				/>
				<ContentUpdaterModal
					v-if="updatingProject || updatingModpack"
					ref="contentUpdaterModal"
					:versions="updatingProjectVersions"
					:current-game-version="instance.game_version"
					:current-loader="instance.loader"
					:current-version-id="
						updatingModpack
							? (instance.link?.version_id ?? '')
							: (updatingProject?.version?.id ?? '')
					"
					:is-app="true"
					:project-type="updatingModpack ? 'modpack' : updatingProject?.project_type"
					:project-icon-url="
						updatingModpack ? displayedModpackProject?.icon_url : updatingProject?.project?.icon_url
					"
					:project-name="
						updatingModpack
							? (displayedModpackProject?.title ?? formatMessage(commonMessages.modpackLabel))
							: (updatingProject?.project?.title ?? updatingProject?.file_name)
					"
					:loading="loadingVersions"
					:loading-changelog="loadingChangelog"
					@update="handleModalUpdate"
					@cancel="resetUpdateState"
					@version-select="handleVersionSelect"
					@version-hover="handleVersionHover"
				/>
			</template>
		</ContentPageLayout>
	</ReadyTransition>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ClipboardCopyIcon,
	DownloadIcon,
	FolderOpenIcon,
	LockIcon,
	LockOpenIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	type ButtonMenuOption,
	commonMessages,
	ConfirmDisableModal,
	ConfirmModpackUpdateModal,
	ContentCardLayout as ContentPageLayout,
	type ContentItem,
	type ContentOwner,
	ContentUpdaterModal,
	dedupeManagedContentItems,
	defineMessages,
	injectNotificationManager,
	type ManagedContentData,
	ManagedContentModal,
	type ManagedContentModalState,
	type ManagedContentProject,
	type ManagedContentVersion,
	provideContentManager,
	ReadyTransition,
	summarizeManagedContentCounts,
	UnknownFileWarningModal,
	type UpdateAllSelection,
	useDebugLogger,
	useVIntl,
	versionChangesGameVersion,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import CurseforgePendingFilesModal from '@/components/ui/curseforge/CurseforgePendingFilesModal.vue'
import ExportModal from '@/components/ui/ExportModal.vue'
import SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import ShareModalWrapper from '@/components/ui/modal/ShareModalWrapper.vue'
import { useManagedContentPolicy } from '@/composables/instances/use-managed-content-policy'
import { useSyncedPackActions } from '@/composables/instances/use-synced-pack-actions'
import { useAppEvent } from '@/composables/use-app-event'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import {
	indexedLinkedModpackContentQueryOptions,
	instanceContentKeys,
} from '@/features/instances/queries'
import { enableInstanceSandbox } from '@/features/sandbox/enable-instance-sandbox'
import { useOfferSandbox } from '@/features/sandbox/use-offer-sandbox'
import { get_project_versions, get_version, get_version_many } from '@/helpers/cache.js'
import {
	curseforgeForInstallFlow,
	curseforgeGetFiles,
	curseforgeGetRequiredFileDependencies,
	curseforgeIdOf,
	curseforgePendingFiles,
	type CurseforgeProject,
	curseforgeVersionQueryOptions,
	isCurseforgeContent,
	isCurseforgeId,
} from '@/helpers/curseforge'
import { install_bulk_update_content } from '@/helpers/install'
import {
	add_project_from_path,
	edit,
	get_linked_modpack_content,
	get_shared_instance_publish_preview,
	getInstanceIconUrl,
	is_file_on_modrinth,
	remove_project,
	set_project_locked,
	switch_project_version_with_dependencies,
	toggle_disable_project,
	update_managed_modrinth_version,
} from '@/helpers/instance'
import { type InstanceContentData, loadInstanceContentData } from '@/helpers/instance-content'
import { listenNativeDragDrop } from '@/helpers/native-drag-drop'
import { invokePluginAction, pluginActions } from '@/helpers/noctrinth-plugins'
import { get as getSettings, set as setSettings } from '@/helpers/settings'
import { set_synced_pack_enabled, syncedPackKeys } from '@/helpers/synced-packs'
import type { CacheBehaviour } from '@/helpers/types'
import { highlightModInInstance } from '@/helpers/utils.js'
import { injectContentInstall } from '@/providers/content-install'

import { injectInstancePage } from '../instance-context'
import { instanceContentQueryOptions, instanceKeys } from '../query-options'
import { injectSharedInstance } from '../shared-instance-context'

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
	modpackContentHeader: {
		id: 'app.instance.content.managed-content.modpack-header',
		defaultMessage: 'Modpack content',
	},
	sharedContentHeader: {
		id: 'app.instance.content.managed-content.shared-header',
		defaultMessage: 'Shared content',
	},
	shareTitle: {
		id: 'app.instance.mods.share-title',
		defaultMessage: 'Sharing modpack content',
	},
	shareText: {
		id: 'app.instance.mods.share-text',
		defaultMessage: "Check out the projects I'm using in my modpack!",
	},
	successfullyUploaded: {
		id: 'app.instance.mods.successfully-uploaded',
		defaultMessage: 'Successfully uploaded',
	},
	projectWasAdded: {
		id: 'app.instance.mods.project-was-added',
		defaultMessage: '"{name}" was added',
	},
	projectsWereAdded: {
		id: 'app.instance.mods.projects-were-added',
		defaultMessage: '{count} projects were added',
	},
	lockedContent: {
		id: 'app.instance.mods.locked-content',
		defaultMessage: 'Content in locked instances cannot be changed.',
	},
	freezeContent: {
		id: 'app.instance.mods.freeze-content',
		defaultMessage: 'Freeze version',
	},
	unfreezeContent: {
		id: 'app.instance.mods.unfreeze-content',
		defaultMessage: 'Unfreeze version',
	},
	contentTypeProject: {
		id: 'app.instance.mods.content-type-project',
		defaultMessage: 'project',
	},
})

let savedModalState: ManagedContentModalState | null = null

/**
 * Noctrinth's own: a CurseForge row's files, in the shape the updater lists
 * Modrinth versions in. Every game version, as Modrinth's list has, so its
 * "show incompatible" means the same; a mod's only for this loader, which
 * keeps the list to what could ever be picked. Changelogs come when a
 * version is picked.
 */
async function curseforgeUpdaterVersions(item: ContentItem) {
	const id = curseforgeIdOf(item.project!.id)
	const isMod = item.project_type === 'mod'
	const files = await curseforgeGetFiles(
		id,
		null,
		isMod && instance.value.loader !== 'vanilla' ? instance.value.loader : null,
	).catch((err) => {
		handleError(err)
		return []
	})
	const project = { id, project_type: isMod ? 'mod' : item.project_type } as CurseforgeProject
	return curseforgeForInstallFlow(project, files).versions.map((version) => ({
		...version,
		changelog: null as unknown as string,
	}))
}

/** A CurseForge file's changelog, kept like any other CurseForge answer. */
async function curseforgeChangelog(projectId: string, fileId: string) {
	const file = await queryClient.fetchQuery(
		curseforgeVersionQueryOptions(curseforgeIdOf(projectId), fileId),
	)
	return file.changelog
}

/** Puts another version of a row in place: through CurseForge for its files. */
function switchContentVersion(mod: ContentItem, versionId: string) {
	return isCurseforgeContent(mod) && mod.project?.id
		? installCurseforgeFile(instance.value.id, curseforgeIdOf(mod.project.id), versionId)
		: switch_project_version_with_dependencies(instance.value.id, mod.file_path, versionId)
}

function contentOwnerLink(owner: ContentOwner): NonNullable<ContentOwner['link']> {
	// Noctrinth's own: an author who is not a Modrinth user has no page in the
	// app to route to, so their own is opened instead.
	if (owner.external_url) {
		const url = owner.external_url
		return () => {
			void openUrl(url)
		}
	}
	if (owner.type === 'user') return `/user/${encodeURIComponent(owner.id)}`
	return `/organization/${encodeURIComponent(owner.id)}`
}

const { formatMessage } = useVIntl()
const { handleError, addNotification } = injectNotificationManager()
const {
	installingItems,
	installRevisionByInstance,
	installFailureRevisionByInstance,
	installCurseforgeFile,
} = injectContentInstall()
const router = useRouter()
const route = useRoute()
const queryClient = useQueryClient()
const debug = useDebugLogger('Mods:ContentUpdate')
const appSettings = useAppSettings()
const skipNonEssentialWarnings = computed(() => appSettings.skipNonEssentialWarnings)

const instancePage = injectInstancePage()
const sharedInstanceState = injectSharedInstance()
const instance = instancePage.instance
const offerSandbox = useOfferSandbox(() => instance.value?.sandbox)
const isServerInstance = instancePage.isServerInstance
const openSettings = () => instancePage.openSettings(1)
const managedContentPolicy = useManagedContentPolicy(computed(() => instance.value))
const {
	isManagedModpack: isSharedMember,
	isContentLocked,
	canMutateContent,
	canUpdateContent: canUpdateProject,
} = managedContentPolicy

const contentQuery = useQuery(
	computed(() => ({
		...instanceContentQueryOptions(instancePage.instanceId.value),
		enabled: !!instancePage.instanceId.value,
	})),
)
const loading = ref(contentQuery.data.value === undefined)
const projects = ref<ContentItem[]>([])

const installingBuffer = ref<ContentItem[]>([])
const handledInstallRevision = ref(0)

watch(
	() => installingItems.value.get(instance.value.id),
	(items) => {
		if (items && items.length > 0) {
			installingBuffer.value = [...items]
		}
	},
	{ immediate: true, deep: true },
)

watch(projects, (newProjects) => {
	if (installingBuffer.value.length === 0) return
	const realProjectIds = new Set(newProjects.map((p) => p.project?.id).filter(Boolean))
	if (installingBuffer.value.every((item) => realProjectIds.has(item.project?.id))) {
		installingBuffer.value = []
	}
})

const mergedProjects = computed<ContentItem[]>(() => {
	const managedFiles = new Set(managedContentItems.value.map((item) => item.file_path))
	const additionalProjects = projects.value.filter((item) => !managedFiles.has(item.file_path))
	const active = installingItems.value.get(instance.value.id)
	const pending = (active ?? installingBuffer.value).filter(
		(item) => !managedFiles.has(item.file_path),
	)
	if (pending.length === 0) return additionalProjects
	const pendingProjectIds = new Set(pending.map((p) => p.project?.id).filter(Boolean))
	const displayProjects = additionalProjects.map((project) =>
		project.project?.id && pendingProjectIds.has(project.project.id)
			? { ...project, installing: true }
			: project,
	)
	const realProjectIds = new Set(displayProjects.map((p) => p.project?.id).filter(Boolean))
	const placeholders = pending.filter((item) => !realProjectIds.has(item.project?.id))
	return placeholders.length > 0 ? [...displayProjects, ...placeholders] : displayProjects
})

const highlightedItemId = computed(() => {
	const path = route.query.highlight
	if (typeof path !== 'string') return undefined
	return mergedProjects.value.find(matchesHighlightedFile)?.file_path ?? path
})

function matchesHighlightedFile(item: ContentItem) {
	const path = route.query.highlight
	return (
		typeof path === 'string' && (item.file_path === path || item.file_path === `${path}.disabled`)
	)
}

watch(
	() => installFailureRevisionByInstance.value.get(instance.value.id) ?? 0,
	(revision, previousRevision) => {
		if (revision === previousRevision) return
		installingBuffer.value = []
	},
)

const linkedModpackProject = ref<ManagedContentProject | null>(null)
const linkedModpackVersion = ref<ManagedContentVersion | null>(null)
const linkedModpackUpdateVersionId = ref<string | null>(null)
const localImportedModpackUnlinked = ref(false)

const localImportedModpackProject = computed<ManagedContentProject | null>(() => {
	const link = instance.value.link
	if (localImportedModpackUnlinked.value || link?.type !== 'imported_modpack') return null

	return {
		id: link.filename ?? instance.value.id,
		slug: link.filename ?? instance.value.id,
		title: link.name ?? instance.value.name,
		icon_url: getInstanceIconUrl(instance.value.icon_path) ?? undefined,
		filename: link.filename ?? undefined,
	}
})

const displayedModpackProject = computed(
	() => linkedModpackProject.value ?? localImportedModpackProject.value,
)
const isCurseforgeLinkedModpack = computed(
	() =>
		instance.value.link?.type === 'imported_modpack' &&
		isCurseforgeId(instance.value.link.project_id),
)

watch(
	() => instance.value.link,
	() => {
		localImportedModpackUnlinked.value = false
	},
)

const isModpackUpdating = ref(false)
const isBulkOperating = ref(false)
const isInstanceBusy = computed(() => instance.value?.install_stage !== 'installed')
const showSharedContentFilter = computed(() => instance.value.shared_instance?.role === 'member')
const isPackLocked = computed(
	() =>
		instance.value.content_locked ||
		instance.value?.link?.type === 'modrinth_modpack' ||
		instance.value?.link?.type === 'server_project_modpack',
)

const shareModal = ref<InstanceType<typeof ShareModalWrapper> | null>()
const exportModal = ref(null)
const contentUpdaterModal = ref<InstanceType<typeof ContentUpdaterModal> | null>()
const managedContentModal = ref<InstanceType<typeof ManagedContentModal> | null>()
const modpackUpdateConfirmModal = ref<InstanceType<typeof ConfirmModpackUpdateModal> | null>()
const sharedDisableConfirmModal = ref<InstanceType<typeof ConfirmDisableModal> | null>()
const pendingManagedContentDisableItems = ref<ContentItem[]>([])
const unknownFileWarningModal = ref<InstanceType<typeof UnknownFileWarningModal> | null>()
const unknownFileName = ref('')
let unknownFileInstanceId: string | null = null
let resolveUnknownFileConfirmation: ((confirmed: boolean) => void) | null = null
let isInstallingFiles = false

const modpackContentEnabled = computed(
	() =>
		!!instance.value?.id && !!instance.value?.link && instance.value.install_stage === 'installed',
)
const indexedModpackContentQuery = useQuery(
	computed(() => ({
		...indexedLinkedModpackContentQueryOptions(instance.value.id),
		enabled: modpackContentEnabled.value,
	})),
)
const modpackContentQuery = useQuery(
	computed(() => {
		const instanceId = instance.value.id
		return {
			queryKey: instanceKeys.linkedContent(instanceId),
			queryFn: () => get_linked_modpack_content(instanceId),
			enabled: modpackContentEnabled.value && !indexedModpackContentQuery.isPending.value,
			retry: false,
		}
	}),
)

const hasSharedManagedContent = computed(() => {
	if (instance.value.shared_instance?.role === 'owner') return false

	const linkType = instance.value.link?.type
	return (
		!!instance.value.shared_instance ||
		linkType === 'server_project' ||
		linkType === 'server_project_modpack'
	)
})

const sourcedManagedContentItems = computed(() =>
	hasSharedManagedContent.value
		? projects.value.filter((item) =>
				['server_project', 'shared_instance'].includes(item.source_kind ?? ''),
			)
		: [],
)

const linkedContentItems = computed(() => {
	if (!instance.value.link) return undefined
	const indexed = indexedModpackContentQuery.data.value
	const enriched = modpackContentQuery.data.value
	if (!indexed || !enriched) return indexed ?? enriched
	if (modpackContentQuery.dataUpdatedAt.value >= indexedModpackContentQuery.dataUpdatedAt.value) {
		return enriched
	}
	const metadata = new Map(enriched.map((item) => [item.file_path, item]))
	return indexed.map((item) => {
		const previous = metadata.get(item.file_path)
		return previous?.id === item.id
			? { ...previous, enabled: item.enabled, locked: item.locked }
			: item
	})
})
const managedContentItems = computed(() =>
	dedupeManagedContentItems([
		...(linkedContentItems.value ?? []),
		...sourcedManagedContentItems.value,
	]),
)
watch(managedContentItems, (items) => managedContentModal.value?.setItems(items))

const highlightedManagedItemId = computed(() =>
	mergedProjects.value.some(matchesHighlightedFile)
		? undefined
		: managedContentItems.value.find(matchesHighlightedFile)?.id,
)

watch(
	[highlightedManagedItemId, managedContentModal],
	([id, modal]) => {
		if (id && modal) modal.show(managedContentItems.value, id)
	},
	{ flush: 'post' },
)

const managedContentSummary = computed(() =>
	modpackContentEnabled.value &&
	!linkedContentItems.value &&
	indexedModpackContentQuery.isLoading.value
		? undefined
		: summarizeManagedContentCounts({}, managedContentItems.value),
)

const managedContent = computed<ManagedContentData | null>(() => {
	const attachment = instance.value.shared_instance
	const sharedManager = sharedInstanceState.manager.value
	const linkedProject = instancePage.linkedProject.value
	const linkType = instance.value.link?.type
	const isSharedOwner = attachment?.role === 'owner'

	if (
		(linkType === 'server_project' || linkType === 'server_project_modpack') &&
		!managedContentSummary.value?.length
	) {
		return null
	}

	if (
		!isSharedOwner &&
		(attachment || linkType === 'server_project' || linkType === 'server_project_modpack')
	) {
		const serverManaged =
			sharedManager?.type === 'server' ||
			!!attachment?.server_manager_name ||
			linkType === 'server_project' ||
			linkType === 'server_project_modpack' ||
			(!attachment && isServerInstance.value)
		const managerName = serverManaged
			? (sharedManager?.name ??
				attachment?.server_manager_name ??
				linkedProject?.name ??
				instance.value.name)
			: (sharedManager?.name ?? instance.value.name)
		const managerIcon = serverManaged
			? (sharedManager?.avatarUrl ??
				getInstanceIconUrl(attachment?.server_manager_icon_url) ??
				linkedProject?.icon_url ??
				undefined)
			: (sharedManager?.avatarUrl ?? getInstanceIconUrl(instance.value.icon_path) ?? undefined)
		const managerLink = serverManaged
			? linkedProject
				? {
						path: `/project/${linkedProject.slug ?? linkedProject.id}`,
						query: { i: instancePage.instanceId.value },
					}
				: undefined
			: sharedManager?.type === 'user'
				? `/user/${encodeURIComponent(sharedManager.name)}`
				: undefined

		return {
			card: {
				kind: serverManaged ? 'server' : 'shared-instance',
				installing: isInstanceBusy.value,
				manager: {
					name: managerName,
					iconUrl: managerIcon,
					link: managerLink,
				},
				summary: managedContentSummary.value,
				syncedAt: sharedInstanceState.lastUpdateCheckAt.value,
				updateAvailable: instancePage.sharedInstanceUpdateAvailable.value,
			},
			disabled: attachment?.status === 'applying' || isInstanceBusy.value,
			disabledText: formatMessage(commonMessages.updatingLabel),
		}
	}

	const project = displayedModpackProject.value
	if (!project) return null

	return {
		card: {
			kind: 'modpack',
			installing: isInstanceBusy.value,
			manager: {
				name: project.title,
				iconUrl: project.icon_url ?? undefined,
				link: linkedModpackProject.value
					? {
							path: isCurseforgeLinkedModpack.value
								? `/curseforge/${project.id}`
								: `/project/${project.slug ?? project.id}`,
							query: { i: instancePage.instanceId.value },
						}
					: undefined,
			},
			summary: managedContentSummary.value,
			versionNumber:
				linkedModpackVersion.value?.version_number ??
				(instance.value.link?.type === 'imported_modpack'
					? (instance.value.link.version_number ?? undefined)
					: undefined),
			versionLink:
				linkedModpackProject.value && linkedModpackVersion.value
					? {
							path: isCurseforgeLinkedModpack.value
								? `/curseforge/${linkedModpackProject.value.id}/version/${linkedModpackVersion.value.id}`
								: `/project/${linkedModpackProject.value.slug ?? linkedModpackProject.value.id}/version/${linkedModpackVersion.value.id}`,
							query: { i: instancePage.instanceId.value },
						}
					: undefined,
			updatedAt: linkedModpackVersion.value?.date_published,
		},
		disabled: isModpackUpdating.value || isInstanceBusy.value,
		disabledText: formatMessage(commonMessages.updatingLabel),
	}
})

const managedContentModalHeader = computed(() =>
	formatMessage(
		managedContent.value?.card.kind === 'modpack'
			? messages.modpackContentHeader
			: messages.sharedContentHeader,
	),
)

// TODO: Extract content operation and updater modal state into composables; this page currently owns file mutations, dependency installs, busy flags, and version selection flow.
const updatingProject = ref<ContentItem | null>(null)
const updatingProjectVersions = ref<Labrinth.Versions.v2.Version[]>([])
const loadingVersions = ref(false)
const loadingChangelog = ref(false)
const updatingModpack = ref(false)
const pendingModpackUpdateVersion = ref<Labrinth.Versions.v2.Version | null>(null)
const isModpackUpdateDowngrade = ref(false)
const activeContentOperationKeys = ref(new Set<string>())

let activeBulkContentOperationCount = 0
let updateRequestId = 0
const activeUpdateRequestId = ref(0)

function fileNameFromPath(path: string) {
	return path.split('/').pop() ?? path
}

function matchesContentItem(
	item: ContentItem,
	target: ContentItem,
	originalFileName: string,
	originalFilePath?: string,
) {
	if (originalFilePath && item.file_path) {
		return item.file_path === originalFilePath || item.file_path === target.file_path
	}
	if (item.file_name === originalFileName) return true

	const projectId = target.project?.id
	if (!projectId || item.project?.id !== projectId) return false

	const versionId = target.version?.id
	return !versionId || item.version?.id === versionId
}

function updateLinkedModpackContentCache(
	instanceId: string,
	target: ContentItem,
	originalFileName: string,
	originalFilePath: string | undefined,
	updates: Partial<ContentItem>,
) {
	for (const key of [
		instanceKeys.linkedContent(instanceId),
		instanceContentKeys.indexedLinkedContent(instanceId),
	]) {
		queryClient.setQueryData<ContentItem[]>(key, (items) =>
			items?.map((item) =>
				matchesContentItem(item, target, originalFileName, originalFilePath)
					? { ...item, ...updates }
					: item,
			),
		)
	}
}

function getContentItemId(item: ContentItem | null | undefined) {
	return item?.file_path ?? item?.file_name ?? item?.id ?? ''
}

function getContentOperationKeys(item: ContentItem) {
	return [getContentItemId(item), item.file_path, item.file_name].filter(
		(key): key is string => !!key,
	)
}

function hasContentOperation(item: ContentItem) {
	const keys = getContentOperationKeys(item)
	return keys.some((key) => activeContentOperationKeys.value.has(key))
}

function canDeleteContent(item: ContentItem) {
	return canMutateContent(item)
}

function canToggleContent(item: ContentItem) {
	return canMutateContent(item)
}

function canChangeContentVersion(item: ContentItem) {
	return canMutateContent(item) && !item.locked
}

async function reconcileSharedInstancePublishState() {
	if (instance.value.shared_instance?.role !== 'owner') return

	await get_shared_instance_publish_preview(instance.value.id).catch((error) => {
		debug('Failed to reconcile shared instance publish state', { error })
	})
}

function setContentItemBusy(
	item: ContentItem,
	busy: boolean,
	originalFileName = item.file_name,
	showInstalling = true,
) {
	item.installing = busy && showInstalling
	managedContentModal.value?.updateItem(originalFileName, {
		installing: item.installing,
		disabled: busy,
	})
	if (item.file_name !== originalFileName) {
		managedContentModal.value?.updateItem(item.file_name, {
			installing: item.installing,
			disabled: busy,
		})
	}
}

function beginContentOperation(item: ContentItem, blocksList = true) {
	if (hasContentOperation(item)) return null

	const keys = getContentOperationKeys(item)
	activeContentOperationKeys.value = new Set([...activeContentOperationKeys.value, ...keys])
	if (blocksList) {
		activeBulkContentOperationCount++
		isBulkOperating.value = true
	}
	setContentItemBusy(item, true, item.file_name, blocksList)

	return { keys, originalFileName: item.file_name, blocksList }
}

function finishContentOperation(
	item: ContentItem,
	operation: { keys: string[]; originalFileName: string; blocksList: boolean },
) {
	const nextKeys = new Set(activeContentOperationKeys.value)
	for (const key of operation.keys) {
		nextKeys.delete(key)
	}
	activeContentOperationKeys.value = nextKeys
	if (operation.blocksList) {
		activeBulkContentOperationCount = Math.max(0, activeBulkContentOperationCount - 1)
		isBulkOperating.value = activeBulkContentOperationCount > 0
	}
	setContentItemBusy(item, false, operation.originalFileName)
}

function beginUpdateRequest() {
	updateRequestId++
	activeUpdateRequestId.value = updateRequestId
	return updateRequestId
}

function isActiveUpdateRequest(requestId: number) {
	return activeUpdateRequestId.value === requestId
}

function sortVersionsByPublishedDate(versions: Labrinth.Versions.v2.Version[]) {
	return [...versions].sort(
		(a, b) => new Date(b.date_published).getTime() - new Date(a.date_published).getTime(),
	)
}

function mergeVersionIntoList(
	versions: Labrinth.Versions.v2.Version[],
	version: Labrinth.Versions.v2.Version,
) {
	const existingIndex = versions.findIndex((v) => v.id === version.id)
	if (existingIndex === -1) {
		return sortVersionsByPublishedDate([version, ...versions])
	}

	const mergedVersions = [...versions]
	mergedVersions[existingIndex] = version
	return sortVersionsByPublishedDate(mergedVersions)
}

async function getUpdaterProjectVersions(projectId: string, pinnedVersionId?: string) {
	let fetchError: unknown = null
	let versions = (await get_project_versions(projectId, 'bypass').catch((err) => {
		fetchError = err
		return null
	})) as Labrinth.Versions.v2.Version[] | null

	if (!versions) {
		versions = (await get_project_versions(projectId).catch(() => null)) as
			| Labrinth.Versions.v2.Version[]
			| null
	}

	if (!versions && fetchError) {
		handleError(fetchError as Error)
	}

	let mergedVersions = sortVersionsByPublishedDate(versions ?? [])

	if (pinnedVersionId && !mergedVersions.some((version) => version.id === pinnedVersionId)) {
		const pinnedVersion = (await get_version(pinnedVersionId, 'bypass').catch(
			() => null,
		)) as Labrinth.Versions.v2.Version | null

		if (pinnedVersion) {
			mergedVersions = mergeVersionIntoList(mergedVersions, pinnedVersion)
		}
	}

	return mergedVersions
}

async function handleBrowseContent() {
	if (!instance.value || instance.value.content_locked) return
	await instancePage.browseContent(instance.value.loader === 'vanilla' ? 'resourcepack' : 'mod')
}

async function handleUploadFiles() {
	if (!instance.value || instance.value.content_locked) return
	const files = await open({ multiple: true })
	if (!files) return
	const paths: string[] = []
	for (const file of files) {
		const path = (file as { path?: string }).path ?? file
		if (typeof path === 'string') paths.push(path)
	}
	await installFilesFromPaths(paths)
}

async function installFilesFromPaths(paths: string[]) {
	if (isInstallingFiles) return
	isInstallingFiles = true
	try {
		await addFilesFromPaths(paths)
	} finally {
		isInstallingFiles = false
	}
}

async function addFilesFromPaths(paths: string[]) {
	const instanceId = instance.value?.id
	if (!instanceId || instance.value.content_locked || paths.length === 0) return
	const stillCurrent = () =>
		!isUnmounted && instance.value?.id === instanceId && !instance.value.content_locked
	const selectedFiles = paths.map((path) => ({
		path,
		filename: path.split(/[\\/]/).pop() ?? path,
	}))

	const fileRecognition = await Promise.all(
		selectedFiles.map(async ({ path }) => {
			try {
				return await is_file_on_modrinth(path)
			} catch {
				return false
			}
		}),
	)

	const confirmedFiles: Array<{ path: string; filename: string }> = []
	for (const [index, { path, filename }] of selectedFiles.entries()) {
		if (!stillCurrent()) return
		if (!fileRecognition[index] && !(await confirmUnknownFileInstallation(instanceId, filename))) {
			continue
		}
		confirmedFiles.push({ path, filename })
	}

	if (!stillCurrent()) return

	const addedFiles = (
		await Promise.all(
			confirmedFiles.map(async ({ path, filename }) => {
				try {
					const installedPath = await add_project_from_path(instanceId, path)
					return { filename, installedPath }
				} catch (error) {
					handleError(error as Error)
					return null
				}
			}),
		)
	).filter((result): result is { filename: string; installedPath: string } => result !== null)
	const uniqueAddedFiles = [
		...new Map(addedFiles.map((file) => [file.installedPath, file])).values(),
	]

	if (!stillCurrent()) return
	await initProjects('must_revalidate')

	if (uniqueAddedFiles.length > 0) {
		const names = uniqueAddedFiles.map(({ filename, installedPath }) => {
			const item = projects.value.find((project) => project.file_path === installedPath)
			return item?.project?.title ?? filename
		})
		addNotification({
			type: 'success',
			title: formatMessage(messages.successfullyUploaded),
			text:
				names.length === 1
					? formatMessage(messages.projectWasAdded, { name: names[0] })
					: formatMessage(messages.projectsWereAdded, { count: names.length }),
		})
	}
}

function confirmUnknownFileInstallation(instanceId: string, fileName: string) {
	if (!appSettings.warnOnUnknownModpacks) {
		return Promise.resolve(true)
	}

	unknownFileName.value = fileName
	unknownFileInstanceId = instanceId
	return new Promise<boolean>((resolve) => {
		resolveUnknownFileConfirmation = resolve
		void nextTick(() => unknownFileWarningModal.value?.show())
	})
}

function resolveUnknownFileWarning(confirmed: boolean) {
	const resolve = resolveUnknownFileConfirmation
	resolveUnknownFileConfirmation = null
	unknownFileInstanceId = null
	unknownFileName.value = ''
	resolve?.(confirmed)
}

async function handleUnknownFileContinue(dontShowAgain: boolean) {
	if (dontShowAgain) {
		appSettings.warnOnUnknownModpacks = false
		try {
			const settings = await getSettings()
			settings.warn_on_unknown_modpacks = false
			await setSettings(settings)
		} catch (error) {
			handleError(error as Error)
		}
	}
	resolveUnknownFileWarning(true)
}

async function handleUnknownFileSandbox() {
	const instanceId = unknownFileInstanceId
	if (!instanceId || instance.value?.id !== instanceId) {
		resolveUnknownFileWarning(false)
		return
	}
	try {
		await enableInstanceSandbox(instanceId)
	} catch (error) {
		handleError(error as Error)
		resolveUnknownFileWarning(false)
		return
	}
	resolveUnknownFileWarning(true)
}

type ContentToggleVariables = {
	mod: ContentItem
	instanceId: string
	originalFileName: string
	originalFilePath: string
	enabled: boolean
	previousEnabled: ContentItem['enabled']
	reconcileSharedState: boolean
}

function updateToggledContent(
	{ mod, instanceId, originalFileName, originalFilePath }: ContentToggleVariables,
	updates: Partial<ContentItem>,
) {
	Object.assign(mod, updates)
	managedContentModal.value?.updateItem(originalFileName, updates)
	updateLinkedModpackContentCache(instanceId, mod, originalFileName, originalFilePath, updates)
	queryClient.setQueryData<InstanceContentData>(instanceKeys.content(instanceId), (data) => {
		if (!data) return data
		return {
			...data,
			contentItems:
				data.contentItems?.map((item) =>
					matchesContentItem(item, mod, originalFileName, originalFilePath)
						? { ...item, ...updates }
						: item,
				) ?? null,
		}
	})
}

const toggleContentMutation = useMutation({
	mutationKey: ['instances', 'toggle-content'],
	networkMode: 'always',
	onMutate: async (variables: ContentToggleVariables) => {
		await Promise.all([
			queryClient.cancelQueries({ queryKey: instanceKeys.content(variables.instanceId) }),
			queryClient.cancelQueries({ queryKey: instanceKeys.linkedContent(variables.instanceId) }),
		])
		updateToggledContent(variables, { enabled: variables.enabled })
		return { previousEnabled: variables.previousEnabled }
	},
	mutationFn: async (variables: ContentToggleVariables) => {
		const { mod, instanceId, originalFilePath, enabled } = variables
		const packSyncOption = mod.project_type === 'resourcepack' ? 'resource_packs' : 'data_packs'
		if (mod.synced_pack && instance.value.synced_options[packSyncOption]) {
			await set_synced_pack_enabled(mod.synced_pack.id, enabled)
			return null
		}
		return toggle_disable_project(instanceId, originalFilePath, enabled)
	},
	onSuccess: async (newPath, variables) => {
		const { enabled, reconcileSharedState } = variables
		if (newPath !== null) {
			updateToggledContent(variables, {
				file_path: newPath,
				file_name: fileNameFromPath(newPath),
				enabled,
			})
		} else {
			await refreshContentState('must_revalidate')
			await queryClient.invalidateQueries({ queryKey: syncedPackKeys.all })
		}
		if (reconcileSharedState) await reconcileSharedInstancePublishState()
	},
	onError: (error, variables, context) => {
		updateToggledContent(variables, {
			enabled: context?.previousEnabled ?? variables.previousEnabled,
		})
		handleError(error)
	},
	onSettled: (_data, _error, { instanceId }) => {
		return Promise.all([
			queryClient.invalidateQueries({
				queryKey: instanceKeys.content(instanceId),
				refetchType: 'none',
			}),
			queryClient.invalidateQueries({
				queryKey: instanceKeys.linkedContent(instanceId),
				refetchType: 'none',
			}),
		])
	},
})

async function toggleDisableMod(
	mod: ContentItem,
	desiredEnabled?: boolean,
	reconcileSharedState = true,
) {
	if (!mod.file_path || !canToggleContent(mod)) return
	const variables: ContentToggleVariables = {
		mod,
		instanceId: instance.value.id,
		originalFileName: mod.file_name,
		originalFilePath: mod.file_path,
		enabled: desiredEnabled ?? !mod.enabled,
		previousEnabled: mod.enabled,
		reconcileSharedState,
	}
	const operation = beginContentOperation(mod, false)
	if (!operation) return

	try {
		await toggleContentMutation.mutateAsync(variables)
	} catch {
		// The mutation rolls back and reports the error.
	} finally {
		finishContentOperation(mod, operation)
	}
}

const toggleDisableDebounced = toggleDisableMod

async function removeMod(mod: ContentItem) {
	if (!mod.file_path || !canDeleteContent(mod)) return
	const operation = beginContentOperation(mod)
	if (!operation) return

	try {
		const removedPath = mod.file_path
		if (!(await packActions.deleteSyncedItem(mod))) {
			await remove_project(instance.value.id, removedPath)
		}
		if (mod.synced_pack) {
			await refreshContentState('must_revalidate')
			await queryClient.invalidateQueries({ queryKey: syncedPackKeys.all })
		} else {
			projects.value = projects.value.filter((x) => removedPath !== x.file_path)
		}
	} catch (err) {
		handleError(err as Error)
	} finally {
		finishContentOperation(mod, operation)
	}
}

function isBreakingDependency(dependency: Labrinth.Versions.v2.Dependency) {
	return dependency.dependency_type === 'required' || dependency.dependency_type === 'embedded'
}

function dependencyTargetsItem(dependency: Labrinth.Versions.v2.Dependency, item: ContentItem) {
	return (
		(!!dependency.project_id && dependency.project_id === item.project?.id) ||
		('version_id' in dependency &&
			!!dependency.version_id &&
			dependency.version_id === item.version?.id)
	)
}

async function getDeleteDependencyWarning(items: ContentItem[]) {
	if (isServerInstance.value) return null

	const deletingIds = new Set(items.map(getContentItemId))
	const remainingItems = projects.value.filter((item) => !deletingIds.has(getContentItemId(item)))
	const hasModrinthTarget = items.some(
		(item) => !isCurseforgeContent(item) && (item.project?.id || item.version?.id),
	)
	const hasCurseforgeTarget = items.some((item) => isCurseforgeContent(item) && item.project?.id)
	const versionIds = hasModrinthTarget
		? [
				...new Set(
					remainingItems.flatMap((item) =>
						!isCurseforgeContent(item) && item.version?.id ? [item.version.id] : [],
					),
				),
			]
		: []
	const modrinthVersions =
		versionIds.length > 0
			? get_version_many(versionIds).catch((err) => {
					handleError(err)
					return []
				})
			: Promise.resolve([])
	const curseforgeFiles: [string, string][] = hasCurseforgeTarget
		? remainingItems.flatMap((item) =>
				isCurseforgeContent(item) && item.project?.id && item.version?.id
					? [[curseforgeIdOf(item.project.id), item.version.id] as [string, string]]
					: [],
			)
		: []

	const [versions, curseforgeFilesWithDependencies] = await Promise.all([
		modrinthVersions,
		curseforgeFiles.length
			? curseforgeGetRequiredFileDependencies(curseforgeFiles).catch((error) => {
					handleError(error)
					return []
				})
			: Promise.resolve([]),
	])
	const curseforgeDependencies = new Map(
		curseforgeFilesWithDependencies.map((file) => [
			`${file.project_id}:${file.file_id}`,
			new Set(file.required_project_ids),
		]),
	)
	const versionsById = new Map(
		(versions as Labrinth.Versions.v2.Version[]).map((version) => [version.id, version]),
	)

	const dependents = remainingItems.flatMap((candidate) => {
		const curseforge = isCurseforgeContent(candidate)
		const curseforgeRefs =
			curseforge && candidate.project?.id && candidate.version?.id
				? curseforgeDependencies.get(
						`${curseforgeIdOf(candidate.project.id)}:${candidate.version.id}`,
					)
				: undefined
		const version =
			!curseforge && candidate.version?.id ? versionsById.get(candidate.version.id) : null
		const dependencies = items.filter((item) => {
			if (curseforge)
				return !!(
					isCurseforgeContent(item) &&
					item.project?.id &&
					curseforgeRefs?.has(curseforgeIdOf(item.project.id))
				)
			return (
				!isCurseforgeContent(item) &&
				version?.dependencies?.some(
					(dependency) =>
						isBreakingDependency(dependency) && dependencyTargetsItem(dependency, item),
				)
			)
		})
		return dependencies.length ? [{ item: candidate, dependencies }] : []
	})
	return dependents.length ? { items, dependents } : null
}

const bulkUpdateMutation = useMutation({
	mutationFn: ({
		instanceId,
		updates,
	}: {
		instanceId: string
		updates: Parameters<typeof install_bulk_update_content>[1]
	}) => install_bulk_update_content(instanceId, updates),
	onError: (error) => handleError(error),
})

async function bulkUpdateSelections(selections: UpdateAllSelection[]) {
	if (isInstanceBusy.value || bulkUpdateMutation.isPending.value) return
	const instanceId = instance.value.id
	// Noctrinth's own: CurseForge rows are updated one by one through
	// CurseForge; the bulk update only knows Modrinth versions.
	const curseforgeUpdates: { item: ContentItem; versionId: string }[] = []
	const updates = selections.flatMap((selection) => {
		const item =
			projects.value.find((project) => getContentItemId(project) === selection.id) ??
			projects.value.find((project) => project.project?.id === selection.projectId)
		if (
			!item ||
			!canChangeContentVersion(item) ||
			!item.file_path ||
			item.version?.id === selection.version.id
		)
			return []
		if (isCurseforgeContent(item)) {
			curseforgeUpdates.push({ item, versionId: selection.version.id })
			return []
		}
		return [{ project_path: item.file_path, version_id: selection.version.id }]
	})
	for (const { item, versionId } of curseforgeUpdates) {
		await switchContentVersion(item, versionId).catch(handleError)
	}
	if (curseforgeUpdates.length > 0) await refreshContentState('must_revalidate')
	if (!updates.length) return
	await bulkUpdateMutation.mutateAsync({ instanceId, updates })
}

async function updateProject(mod: ContentItem) {
	if (!canUpdateProject(mod) || mod.locked) return
	const operation = beginContentOperation(mod)
	if (!operation) return

	try {
		await switchContentVersion(mod, mod.update_version_id!)
	} catch (err) {
		handleError(err as Error)
		throw err
	} finally {
		await refreshContentState('must_revalidate')
		finishContentOperation(mod, operation)
	}
}

async function switchProjectVersion(mod: ContentItem, version: Labrinth.Versions.v2.Version) {
	if (!canChangeContentVersion(mod)) return
	if (!mod.file_path) return
	const operation = beginContentOperation(mod)
	if (!operation) return

	const oldPath = mod.file_path

	try {
		await switchContentVersion({ ...mod, file_path: oldPath }, version.id)
	} catch (err) {
		handleError(err as Error)
	} finally {
		await refreshContentState('must_revalidate')
		finishContentOperation(mod, operation)
	}
}

async function handleUpdate(id: string) {
	const item = projects.value.find((p) => getContentItemId(p) === id)
	if (!item || item.locked || !canUpdateProject(item) || !item.project?.id || !item.version?.id)
		return

	const requestId = beginUpdateRequest()
	const itemId = getContentItemId(item)

	debug('handleUpdate triggered', {
		fileName: item.file_name,
		projectType: item.project_type,
		projectId: item.project.id,
		projectTitle: item.project.title,
		currentVersionId: item.version.id,
		currentVersionNumber: item.version.version_number,
		updateVersionId: item.update_version_id,
		instanceGameVersion: instance.value.game_version,
		instanceLoader: instance.value.loader,
	})

	updatingModpack.value = false
	updatingProject.value = item
	updatingProjectVersions.value = []
	loadingVersions.value = true
	loadingChangelog.value = false

	await nextTick()

	const initialVersionId = item.update_version_id ?? undefined
	debug('handleUpdate: opening content updater modal', {
		type: 'content',
		initialVersionId,
		item: {
			id: item.id,
			fileName: item.file_name,
			projectType: item.project_type,
			projectId: item.project.id,
			projectTitle: item.project.title,
			currentVersionId: item.version.id,
			currentVersionNumber: item.version.version_number,
			updateVersionId: item.update_version_id,
		},
		instance: {
			path: instance.value.id,
			name: instance.value.name,
			gameVersion: instance.value.game_version,
			loader: instance.value.loader,
			link: instance.value.link,
		},
		modalStateBeforeFetch: {
			updatingModpack: updatingModpack.value,
			updatingProjectId: updatingProject.value?.id,
			updatingProjectVersions: updatingProjectVersions.value.map((version) => ({
				id: version.id,
				versionNumber: version.version_number,
				gameVersions: version.game_versions,
				loaders: version.loaders,
				datePublished: version.date_published,
			})),
		},
	})
	contentUpdaterModal.value?.show(initialVersionId)

	const versions = isCurseforgeContent(item)
		? await curseforgeUpdaterVersions(item)
		: await getUpdaterProjectVersions(item.project.id, initialVersionId)

	if (!isActiveUpdateRequest(requestId) || getContentItemId(updatingProject.value) !== itemId)
		return

	loadingVersions.value = false

	if (versions.length === 0) {
		debug('handleUpdate: no versions returned', { projectId: item.project.id })
		return
	}

	debug('handleUpdate: fetched versions', {
		projectId: item.project.id,
		projectType: item.project_type,
		totalVersions: versions.length,
		versionSample: versions.slice(0, 5).map((v) => ({
			id: v.id,
			number: v.version_number,
			loaders: v.loaders,
			gameVersions: v.game_versions,
		})),
		currentVersionInList: versions.some((v) => v.id === item.version?.id),
		updateVersionInList: versions.some((v) => v.id === item.update_version_id),
	})

	const preselectedVersion =
		versions.find((version) => version.id === initialVersionId) ?? versions[0] ?? null
	debug('handleUpdate: resolved content updater preselection', {
		type: 'content',
		initialVersionId,
		foundInitialVersion: versions.some((version) => version.id === initialVersionId),
		preselectedVersion: preselectedVersion
			? {
					id: preselectedVersion.id,
					versionNumber: preselectedVersion.version_number,
					gameVersions: preselectedVersion.game_versions,
					loaders: preselectedVersion.loaders,
					datePublished: preselectedVersion.date_published,
				}
			: null,
		versionCount: versions.length,
		currentVersionId: item.version.id,
		updateVersionId: item.update_version_id,
	})

	updatingProjectVersions.value = versions
	// Modrinth's versions come with their changelogs; CurseForge's are asked
	// for, so the one the dialog opens on is asked for at once.
	if (isCurseforgeContent(item) && preselectedVersion) void handleVersionSelect(preselectedVersion)
}

async function handleSwitchVersion(item: ContentItem) {
	if (!canChangeContentVersion(item)) return
	if (!item.project?.id || !item.version?.id) return

	const requestId = beginUpdateRequest()
	const itemId = getContentItemId(item)

	updatingModpack.value = false
	updatingProject.value = item
	updatingProjectVersions.value = []
	loadingVersions.value = true
	loadingChangelog.value = false

	await nextTick()

	const initialVersionId = item.version.id
	contentUpdaterModal.value?.show(initialVersionId, { switchMode: true })

	const versions = isCurseforgeContent(item)
		? await curseforgeUpdaterVersions(item)
		: await getUpdaterProjectVersions(item.project.id, initialVersionId)

	if (!isActiveUpdateRequest(requestId) || getContentItemId(updatingProject.value) !== itemId)
		return

	loadingVersions.value = false

	updatingProjectVersions.value = versions
	const current = versions.find((version) => version.id === initialVersionId)
	if (isCurseforgeContent(item) && current) void handleVersionSelect(current)
}

async function handleManagedContentToggle(item: ContentItem, enabled: boolean) {
	if (!enabled && managedContentPolicy.disableWarning([item])) {
		pendingManagedContentDisableItems.value = [item]
		sharedDisableConfirmModal.value?.show()
		return
	}

	await toggleDisableDebounced(item, enabled)
}

async function handleManagedContentBulkToggle(items: ContentItem[], enabled: boolean) {
	if (!enabled && managedContentPolicy.disableWarning(items)) {
		pendingManagedContentDisableItems.value = items
		sharedDisableConfirmModal.value?.show()
		return
	}

	await setManagedContentEnabled(items, enabled)
}

async function confirmPendingManagedContentDisable() {
	const items = [...pendingManagedContentDisableItems.value]
	pendingManagedContentDisableItems.value = []
	await setManagedContentEnabled(items, false)
}

async function setManagedContentEnabled(items: ContentItem[], enabled: boolean) {
	await Promise.all(items.map((item) => toggleDisableMod(item, enabled, false)))
	await reconcileSharedInstancePublishState()
}

async function handleManagedContent() {
	const instanceId = instance.value?.id
	if (!instanceId) return

	if (!modpackContentEnabled.value || linkedContentItems.value !== undefined) {
		managedContentModal.value?.show(managedContentItems.value)
		return
	}

	managedContentModal.value?.showLoading()

	const { data, error } = await indexedModpackContentQuery.refetch({ cancelRefetch: false })
	if (instance.value?.id !== instanceId) return

	if (data !== undefined) {
		managedContentModal.value?.setItems(managedContentItems.value)
	} else {
		if (error) handleError(error)
		managedContentModal.value?.hide()
	}
}

async function refreshManagedContentItems(cacheBehaviour?: CacheBehaviour) {
	if (!modpackContentEnabled.value) return
	const instanceId = instance.value.id
	await queryClient
		.fetchQuery({ ...indexedLinkedModpackContentQueryOptions(instanceId), staleTime: 0 })
		.catch(handleError)
	if (instance.value?.id !== instanceId) return
	await queryClient
		.fetchQuery({
			queryKey: instanceKeys.linkedContent(instanceId),
			networkMode: 'offlineFirst',
			queryFn: () => get_linked_modpack_content(instanceId, cacheBehaviour),
			retry: false,
		})
		.catch(handleError)
}

async function refreshContentState(cacheBehaviour?: CacheBehaviour) {
	await Promise.all([initProjects(cacheBehaviour), refreshManagedContentItems(cacheBehaviour)])
}

watch(
	() => installRevisionByInstance.value.get(instance.value.id) ?? 0,
	async (revision) => {
		if (revision <= handledInstallRevision.value) return
		handledInstallRevision.value = revision
		await refreshContentState('must_revalidate')
	},
)

async function handleModpackUpdate() {
	if (!instance.value?.link?.project_id) return

	const requestId = beginUpdateRequest()

	updatingModpack.value = true
	updatingProject.value = null
	updatingProjectVersions.value = []
	loadingVersions.value = true
	loadingChangelog.value = false

	await nextTick()

	const initialVersionId =
		linkedModpackUpdateVersionId.value ?? instance.value?.link?.version_id ?? undefined
	debug('handleModpackUpdate: opening modpack updater modal', {
		type: 'modpack',
		initialVersionId,
		linkedModpackUpdateVersionId: linkedModpackUpdateVersionId.value,
		linkedModpackProject: linkedModpackProject.value,
		linkedModpackVersion: linkedModpackVersion.value,
		instance: {
			path: instance.value.id,
			name: instance.value.name,
			gameVersion: instance.value.game_version,
			loader: instance.value.loader,
			link: instance.value.link,
		},
		modalStateBeforeFetch: {
			updatingModpack: updatingModpack.value,
			updatingProjectId: updatingProject.value?.id,
			updatingProjectVersions: updatingProjectVersions.value.map((version) => ({
				id: version.id,
				versionNumber: version.version_number,
				gameVersions: version.game_versions,
				loaders: version.loaders,
				datePublished: version.date_published,
			})),
		},
	})
	contentUpdaterModal.value?.show(initialVersionId)

	const projectId = instance.value.link.project_id
	const versions = isCurseforgeId(projectId)
		? await curseforgeGetFiles(projectId)
				.then((files) =>
					curseforgeForInstallFlow(
						{ id: projectId, project_type: 'modpack' } as CurseforgeProject,
						files,
					).versions.map((version) => ({
						...version,
						changelog: null as unknown as string,
					})),
				)
				.catch((err) => {
					handleError(err)
					return []
				})
		: await getUpdaterProjectVersions(projectId, initialVersionId)

	if (!isActiveUpdateRequest(requestId) || !updatingModpack.value) return

	loadingVersions.value = false

	if (versions.length === 0) return

	const preselectedVersion =
		versions.find((version) => version.id === initialVersionId) ?? versions[0] ?? null
	debug('handleModpackUpdate: resolved modpack updater preselection', {
		type: 'modpack',
		initialVersionId,
		foundInitialVersion: versions.some((version) => version.id === initialVersionId),
		preselectedVersion: preselectedVersion
			? {
					id: preselectedVersion.id,
					versionNumber: preselectedVersion.version_number,
					gameVersions: preselectedVersion.game_versions,
					loaders: preselectedVersion.loaders,
					datePublished: preselectedVersion.date_published,
				}
			: null,
		versionCount: versions.length,
		linkedModpackUpdateVersionId: linkedModpackUpdateVersionId.value,
		currentLinkedVersionId: instance.value.link.version_id,
	})

	updatingProjectVersions.value = versions
}

async function fetchAndSpliceVersion(
	versionId: string,
	cacheBehaviour?: Parameters<typeof get_version>[1],
	onError?: (err: unknown) => void,
	requestId = activeUpdateRequestId.value,
) {
	const updating = updatingProject.value
	const curseforgeProjectId =
		updating && isCurseforgeContent(updating) && updating.project?.id
			? updating.project.id
			: updatingModpack.value && isCurseforgeId(instance.value?.link?.project_id)
				? instance.value.link!.project_id!
				: null
	if (curseforgeProjectId) {
		const changelog = await curseforgeChangelog(curseforgeProjectId, versionId).catch(
			onError ?? (() => null),
		)
		const listed = updatingProjectVersions.value.find((version) => version.id === versionId)
		if (!isActiveUpdateRequest(requestId) || changelog == null || !listed) return
		updatingProjectVersions.value = mergeVersionIntoList(updatingProjectVersions.value, {
			...listed,
			changelog,
		})
		return
	}
	const fullVersion = (await get_version(versionId, cacheBehaviour).catch(
		onError ?? (() => null),
	)) as Labrinth.Versions.v2.Version | null
	if (!isActiveUpdateRequest(requestId)) return
	if (!fullVersion) return
	updatingProjectVersions.value = mergeVersionIntoList(updatingProjectVersions.value, fullVersion)
}

async function handleVersionSelect(version: Labrinth.Versions.v2.Version) {
	if (version.changelog != null) return
	const requestId = activeUpdateRequestId.value
	loadingChangelog.value = true
	await fetchAndSpliceVersion(
		version.id,
		'must_revalidate',
		handleError as (err: unknown) => void,
		requestId,
	)
	if (isActiveUpdateRequest(requestId)) {
		loadingChangelog.value = false
	}
}

async function handleVersionHover(version: Labrinth.Versions.v2.Version) {
	if (version.changelog != null) return
	await fetchAndSpliceVersion(version.id, undefined, undefined, activeUpdateRequestId.value)
}

function resetUpdateState() {
	activeUpdateRequestId.value = 0
	updatingModpack.value = false
	updatingProject.value = null
	updatingProjectVersions.value = []
	loadingVersions.value = false
	loadingChangelog.value = false
}

async function handleModpackUpdateRequest(selectedVersion: Labrinth.Versions.v2.Version) {
	pendingModpackUpdateVersion.value = selectedVersion

	const currentVersionId = instance.value?.link?.version_id
	const currentVersion = updatingProjectVersions.value.find((v) => v.id === currentVersionId)
	isModpackUpdateDowngrade.value = currentVersion
		? new Date(selectedVersion.date_published) < new Date(currentVersion.date_published)
		: false
	const shouldShowWarning =
		isModpackUpdateDowngrade.value ||
		versionChangesGameVersion(selectedVersion, instance.value.game_version)

	if (skipNonEssentialWarnings.value || !shouldShowWarning) {
		await handleModpackUpdateConfirm()
		return
	}

	modpackUpdateConfirmModal.value?.show()
}

async function handleModpackUpdateConfirm() {
	if (!pendingModpackUpdateVersion.value || !instance.value?.id) return

	const version = pendingModpackUpdateVersion.value
	pendingModpackUpdateVersion.value = null
	const requestId = activeUpdateRequestId.value

	contentUpdaterModal.value?.hide()
	isModpackUpdating.value = true
	try {
		await update_managed_modrinth_version(instance.value.id, version.id)
		await initProjects()
		await refetchCurseforgePending()
	} catch (err) {
		handleError(err as Error)
	} finally {
		isModpackUpdating.value = false
		if (isActiveUpdateRequest(requestId)) {
			resetUpdateState()
		}
	}
}

function handleModpackUpdateCancel() {
	pendingModpackUpdateVersion.value = null
}

async function handleModalUpdate(
	selectedVersion: Labrinth.Versions.v2.Version,
	event?: MouseEvent,
) {
	if (updatingModpack.value) {
		if (event?.shiftKey) {
			pendingModpackUpdateVersion.value = selectedVersion
			await handleModpackUpdateConfirm()
		} else {
			await handleModpackUpdateRequest(selectedVersion)
		}
	} else if (updatingProject.value) {
		const mod = updatingProject.value
		const requestId = activeUpdateRequestId.value

		try {
			if (mod.has_update && mod.update_version_id === selectedVersion.id) {
				await updateProject(mod)
			} else {
				await switchProjectVersion(mod, selectedVersion)
			}
		} finally {
			if (isActiveUpdateRequest(requestId)) {
				resetUpdateState()
			}
		}
	}
}

async function unpairInstance() {
	await edit(instance.value.id, {
		link: null as unknown as undefined,
	})
	linkedModpackProject.value = null
	linkedModpackVersion.value = null
	linkedModpackUpdateVersionId.value = null
	localImportedModpackUnlinked.value = true
	await initProjects()
}

async function handleShareItems(
	items: ContentItem[],
	format: 'names' | 'file-names' | 'urls' | 'markdown',
) {
	const source = items.length > 0 ? items : projects.value
	let text: string
	switch (format) {
		case 'names':
			text = source.map((x) => x.project?.title ?? x.file_name).join('\n')
			break
		case 'file-names':
			text = source.map((x) => x.file_name).join('\n')
			break
		case 'urls':
			text = source
				.filter((x) => x.project?.slug)
				.map((x) => `https://modrinth.com/${x.project_type}/${x.project?.slug}`)
				.join('\n')
			break
		case 'markdown':
			text = source
				.map((x) => {
					const name = x.project?.title ?? x.file_name
					if (x.project?.slug) {
						return `[${name}](https://modrinth.com/${x.project_type}/${x.project.slug})`
					}
					return name
				})
				.join('\n')
			break
	}
	await shareModal.value?.show(text)
}

const syncedContentModal = ref<InstanceType<typeof SyncedContentModal>>()
const packActions = useSyncedPackActions(instance, syncedContentModal, canMutateContent, () =>
	refreshContentState('must_revalidate'),
)

const showFileLabel = computed(() => formatMessage(commonMessages.showFileButton))
const copyLinkLabel = computed(() => formatMessage(commonMessages.copyLinkButton))
const freezeContentLabel = computed(() => formatMessage(messages.freezeContent))
const unfreezeContentLabel = computed(() => formatMessage(messages.unfreezeContent))

function getOverflowOptions(item: ContentItem): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = packActions.overflowOptions(item)

	options.push({
		id: 'show-file',
		label: showFileLabel.value,
		icon: FolderOpenIcon,
		action: () => highlightModInInstance(instance.value.id, item.file_path),
	})

	if (item.project?.slug) {
		options.push({
			id: 'copy-link',
			label: copyLinkLabel.value,
			icon: ClipboardCopyIcon,
			action: async () => {
				await navigator.clipboard.writeText(
					`https://modrinth.com/${item.project_type}/${item.project?.slug}`,
				)
			},
		})
	}

	if (canMutateContent(item)) {
		options.push(
			{ type: 'divider' },
			{
				id: item.locked ? 'unfreeze-content' : 'freeze-content',
				label: item.locked ? unfreezeContentLabel.value : freezeContentLabel.value,
				icon: item.locked ? LockOpenIcon : LockIcon,
				action: () => handleContentFreeze(item, !item.locked),
			},
		)
	}

	const modMenuPluginActions = pluginActions.value.filter((a) => a.slot === 'mod-menu')
	if (modMenuPluginActions.length > 0) {
		options.push({ type: 'divider' })
		for (const action of modMenuPluginActions) {
			options.push({
				id: `plugin:${action.pluginId}:${action.actionId}`,
				label: action.label,
				action: () =>
					invokePluginAction(action.pluginId, action.actionId, {
						instanceId: instance.value.id,
						filePath: item.file_path,
						fileName: item.file_name,
						projectId: item.project?.id ?? null,
						projectTitle: item.project?.title ?? null,
					}),
			})
		}
	}

	return options
}

async function handleContentFreeze(item: ContentItem, frozen: boolean) {
	if (!item.file_path || !canMutateContent(item)) return
	const operation = beginContentOperation(item)
	if (!operation) return
	const instanceId = instance.value.id
	const originalFilePath = item.file_path

	try {
		await set_project_locked(instanceId, item.file_path, frozen)
		item.locked = frozen
		managedContentModal.value?.updateItem(operation.originalFileName, { locked: frozen })
		updateLinkedModpackContentCache(
			instanceId,
			item,
			operation.originalFileName,
			originalFilePath,
			{
				locked: frozen,
			},
		)
	} catch (err) {
		handleError(err as Error)
	} finally {
		finishContentOperation(item, operation)
	}
}

async function initProjects(cacheBehaviour?: CacheBehaviour, staleTime = 0) {
	if (!instance.value) return

	const instanceId = instance.value.id
	const contentData = await queryClient
		.fetchQuery({
			...instanceContentQueryOptions(instanceId),
			queryFn: () => loadInstanceContentData(instanceId, cacheBehaviour, handleError),
			staleTime,
		})
		.catch(() => undefined)
	if (contentData) applyContentData(contentData)
}

function applyContentData(contentData: InstanceContentData) {
	if (contentData.path !== instance.value.id) {
		return false
	}

	projects.value = contentData.contentItems.map((item) => ({
		...item,
		has_update: canUpdateProject(item),
	}))

	if (contentData.modpack) {
		linkedModpackProject.value = contentData.modpack.project
		linkedModpackVersion.value = contentData.modpack.version
		linkedModpackUpdateVersionId.value = contentData.modpack.updateVersionId
	} else {
		linkedModpackProject.value = null
		linkedModpackVersion.value = null
		linkedModpackUpdateVersionId.value = null
	}

	loading.value = false
	return true
}

function contentVersionLabel(item: ContentItem): string {
	if (item.embedded_metadata?.version) return item.embedded_metadata.version
	return formatMessage(commonMessages.unknownLabel)
}

provideContentManager({
	items: mergedProjects,
	loading,
	error: ref(null),
	managedContent,
	isPackLocked,
	isBusy: computed(() => isInstanceBusy.value || packActions.isPending.value),
	disableAddContent: isContentLocked,
	disableAddContentTooltip: formatMessage(messages.lockedContent),
	isBulkOperating,
	skipNonEssentialWarnings,
	contentTypeLabel: ref(formatMessage(messages.contentTypeProject)),
	toggleEnabled: toggleDisableDebounced,
	bulkEnableItems: async (items: ContentItem[]) => {
		await Promise.all(
			items
				.filter((item) => canToggleContent(item) && !item.enabled)
				.map((item) => toggleDisableMod(item, true, false)),
		)
		await reconcileSharedInstancePublishState()
	},
	bulkDisableItems: async (items: ContentItem[]) => {
		await Promise.all(
			items
				.filter((item) => canToggleContent(item) && item.enabled)
				.map((item) => toggleDisableMod(item, false, false)),
		)
		await reconcileSharedInstancePublishState()
	},
	deleteItem: removeMod,
	bulkDeleteItems: (items: ContentItem[]) =>
		Promise.all(items.filter(canDeleteContent).map((item) => removeMod(item))).then(() => {}),
	canDeleteItem: canDeleteContent,
	canToggleItem: canToggleContent,
	getDeleteWarning: managedContentPolicy.deleteWarning,
	getDisableWarning: managedContentPolicy.disableWarning,
	confirmAction: packActions.confirmAction,
	confirmDeleteItems: packActions.confirmDeleteItems,
	getDeleteDependencyWarning,
	refresh: () => refreshContentState('must_revalidate'),
	browse: handleBrowseContent,
	uploadFiles: handleUploadFiles,
	hasUpdateSupport: true,
	updateItem: handleUpdate,
	bulkUpdateSelections,
	bulkUpdatesInBackground: true,
	// Noctrinth's own: CurseForge rows list CurseForge's files, never Modrinth's.
	getItemVersions: (item: ContentItem) =>
		isCurseforgeContent(item) && item.project?.id ? curseforgeUpdaterVersions(item) : null,
	getItemChangelog: (itemId: string, versionId: string) => {
		const item = projects.value.find((project) => getContentItemId(project) === itemId)
		return item && isCurseforgeContent(item) && item.project?.id
			? curseforgeChangelog(item.project.id, versionId)
			: null
	},
	currentGameVersion: computed(() => instance.value.game_version),
	currentLoader: computed(() => instance.value.loader),
	runManagedContentPrimaryAction:
		instance.value.shared_instance?.role === 'member'
			? instancePage.reviewSharedInstanceUpdate
			: (instance.value.link?.type === 'modrinth_modpack' || isCurseforgeLinkedModpack.value) &&
				  !isContentLocked.value
				? handleModpackUpdate
				: undefined,
	viewManagedContent: handleManagedContent,
	unlinkModpack: unpairInstance,
	openManagedContentSettings: openSettings,
	switchVersion: handleSwitchVersion,
	getOverflowOptions,
	shareItems: handleShareItems,
	getItemId: getContentItemId,
	mapToTableItem: (item: ContentItem) => ({
		id: getContentItemId(item),
		project: item.project ?? {
			id: item.file_name,
			slug: null,
			title: item.embedded_metadata?.name ?? item.file_name.replace('.disabled', ''),
			icon_url: item.embedded_metadata?.icon_url ?? null,
		},
		// Noctrinth's own: a CurseForge project opens its page in the app, like
		// a Modrinth one; anything else from outside links out to where it
		// lives. AutoLink opens a plain http(s) string externally.
		projectLink:
			isCurseforgeContent(item) && item.project?.id
				? {
						path: `/curseforge/${curseforgeIdOf(item.project.id)}`,
						query: { i: instancePage.instanceId.value },
					}
				: item.project?.external_url
					? item.project.external_url
					: item.project?.id
						? { path: `/project/${item.project.id}`, query: { i: instancePage.instanceId.value } }
						: undefined,
		version: item.version ?? {
			id: item.file_name,
			version_number: contentVersionLabel(item),
			file_name: item.file_name,
		},
		versionLink:
			isCurseforgeContent(item) && item.project?.id
				? {
						path: `/curseforge/${curseforgeIdOf(item.project.id)}/versions`,
						query: { i: instancePage.instanceId.value },
					}
				: item.project?.id && item.version?.id
					? {
							path: `/project/${item.project.id}/version/${item.version.id}`,
							query: { i: instancePage.instanceId.value },
						}
					: undefined,
		owner: item.owner
			? {
					...item.owner,
					link: contentOwnerLink(item.owner),
				}
			: undefined,
		external: item.external ?? !item.project,
		enabled: canMutateContent(item) ? item.enabled : undefined,
		synced: !!item.synced_pack,
		syncUpdatePending: item.synced_pack?.update_pending,
		locked: item.locked,
		installing: item.installing,
		hideDelete: !canDeleteContent(item),
		// Changing version needs a version list: Modrinth's, or CurseForge's files.
		hideSwitchVersion:
			!canChangeContentVersion(item) ||
			!item.project?.id ||
			!item.version?.id ||
			(!!item.project?.external_url && !isCurseforgeContent(item)),
		hasUpdate: canUpdateProject(item) && !item.locked,
	}),
	showSharedContentFilter,
	filterPersistKey: instance.value.id,
	searchQueryParam: 'q',
})

type UnlistenFn = () => void

const initialContentReady = loadInitialContent()
void initialContentReady.then(restoreManagedContentModalState).catch(handleError)

function getInstallRevision() {
	return installRevisionByInstance.value.get(instance.value.id) ?? 0
}

function loadInitialContent() {
	const installRevision = getInstallRevision()
	if (installRevision > handledInstallRevision.value) {
		handledInstallRevision.value = installRevision
		return initProjects('must_revalidate')
	}

	return initProjects(undefined, 30_000)
}

watch(
	contentQuery.data,
	(data) => {
		if (data) applyContentData(data)
	},
	{ immediate: true },
)
watch(contentQuery.error, (error) => {
	if (error) {
		loading.value = false
		handleError(error)
	}
})

async function restoreManagedContentModalState() {
	if (!savedModalState) return

	const stateToRestore = savedModalState
	savedModalState = null
	await nextTick()
	managedContentModal.value?.restore(stateToRestore)
}

// Save modal state when navigating away so it can be restored on back
const removeBeforeEach = router.beforeEach(() => {
	const state = managedContentModal.value?.getState()
	savedModalState = state ?? null
})

let isUnmounted = false
let unlistenDragDrop: UnlistenFn | null = null

useAppEvent('instance', async (event) => {
	if (
		instance.value &&
		event.instance_id === instance.value.id &&
		event.event === 'synced' &&
		instance.value.install_stage === 'installed' &&
		!isBulkOperating.value &&
		activeContentOperationKeys.value.size === 0
	) {
		await initProjects()
		await refetchCurseforgePending()
	}
})

// Noctrinth's own: CurseForge files this instance is waiting on because their
// author keeps them off launchers. Asked for whenever the content is.
const curseforgePendingModal = ref<InstanceType<typeof CurseforgePendingFilesModal> | null>(null)
const curseforgePendingQuery = useQuery(
	computed(() => ({
		queryKey: ['curseforge', 'pending', instancePage.instanceId.value],
		queryFn: () => curseforgePendingFiles(instancePage.instanceId.value),
		enabled: !!instancePage.instanceId.value,
		staleTime: 30_000,
	})),
)
const curseforgePending = computed(() => curseforgePendingQuery.data.value ?? [])

async function refetchCurseforgePending() {
	await curseforgePendingQuery.refetch()
}

async function onCurseforgeFilesInstalled() {
	await initProjects()
	await refetchCurseforgePending()
}

onMounted(() => {
	void listenNativeDragDrop(async (event) => {
		if (event.type !== 'drop' || !instance.value || isInstanceBusy.value) return

		await installFilesFromPaths(event.paths.filter((file) => !file.endsWith('.mrpack')))
	})
		.then((unlisten) => {
			if (isUnmounted) {
				unlisten()
				return
			}

			unlistenDragDrop = unlisten
		})
		.catch(handleError)
})

watch(
	() => instance.value?.install_stage,
	async (newStage, oldStage) => {
		if (oldStage !== 'installed' && newStage === 'installed') {
			await refreshContentState('must_revalidate')
		} else if (oldStage === 'not_installed' && newStage === 'pack_installing') {
			await initProjects()
		}
	},
)

watch(
	() => instance.value?.link,
	async (newInstanceLink, oldInstanceLink) => {
		if (oldInstanceLink && !newInstanceLink) {
			await initProjects('must_revalidate')
		}
	},
)

watch(
	() => instance.value?.update_channel,
	async (newValue, oldValue) => {
		if (newValue !== oldValue) {
			await initProjects('must_revalidate')
		}
	},
)

onUnmounted(() => {
	isUnmounted = true
	resolveUnknownFileWarning(false)
	removeBeforeEach()
	unlistenDragDrop?.()
})
</script>
