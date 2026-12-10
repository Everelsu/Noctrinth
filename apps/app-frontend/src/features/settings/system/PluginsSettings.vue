<script setup lang="ts">
import {
	CheckIcon,
	CodeIcon,
	DiscordIcon,
	DownloadIcon,
	ExternalIcon,
	FolderOpenIcon,
	GlobeIcon,
	MoreVerticalIcon,
	IssuesIcon,
	PaintbrushIcon,
	PlugIcon,
	RefreshCwIcon,
	SearchIcon,
	SettingsIcon,
	ShieldIcon,
	TrashIcon,
	UndoIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	type ButtonMenuOption,
	Collapsible,
	Combobox,
	ConfirmModal,
	defineMessages,
	FilterPills,
	IconButton,
	injectNotificationManager,
	Input,
	NewModal,
	SegmentedControl,
	TeleportOverflowMenu,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, onMounted, ref } from 'vue'

import {
	applyPluginPreset,
	type CatalogPluginEntry,
	clearPluginLogs,
	DEFAULT_PLUGIN_CATALOG_URL,
	exitPluginsSafeMode,
	fetchPluginCatalog,
	getPluginsDir,
	getPluginSettings,
	grantPluginFolder,
	type InstalledPlugin,
	installedPlugins,
	inspectPluginZip,
	installPluginRemote,
	installPluginZip,
	listInstalledPlugins,
	type NoctrinthPluginType,
	pluginCatalogUrl,
	pluginLogs,
	pluginRuntimeErrors,
	type PluginZipInspection,
	pluginsSafeMode,
	pluginUpdates,
	quickCssContent,
	quickCssEnabled,
	reloadPlugin,
	removePlugin,
	revokePluginFolder,
	setPluginEnabled,
	setPluginFullAccess,
	setPluginSetting,
	updateAllPlugins,
} from '@/helpers/noctrinth-plugins'
import { openPath } from '@/helpers/utils.js'
import { NOCTRINTH_DISCORD_URL } from '@/platform/external-links'

import PluginPermissions from './PluginPermissions.vue'

const { formatMessage } = useVIntl()
const { handleError, addNotification } = injectNotificationManager()

const messages = defineMessages({
	title: { id: 'app.plugins.title', defaultMessage: 'Plugins' },
	description: {
		id: 'app.plugins.description',
		defaultMessage: 'Extend Noctrinth with themes, content sources, and sandboxed extensions.',
	},
	disclaimerHeader: {
		id: 'app.plugins.disclaimer.header',
		defaultMessage: 'Third-party plugins',
	},
	disclaimerBody: {
		id: 'app.plugins.disclaimer.body',
		defaultMessage:
			'Plugins are created by third-party authors. Noctrinth is not responsible for the safety, reliability, data loss, or any malicious code in installed plugins. Only install plugins from sources you trust.',
	},
	safeModeHeader: {
		id: 'app.plugins.safe-mode.header',
		defaultMessage: 'Safe Mode is active',
	},
	safeModeBody: {
		id: 'app.plugins.safe-mode.body',
		defaultMessage:
			'All plugins and Quick CSS are temporarily paused. Press Ctrl+Shift+Alt+P anytime if a broken theme or plugin locks up the UI.',
	},
	safeModeExit: {
		id: 'app.plugins.safe-mode.exit',
		defaultMessage: 'Exit Safe Mode',
	},
	safeModeHint: {
		id: 'app.plugins.safe-mode.hint',
		defaultMessage:
			'Safe Mode: press Ctrl+Shift+Alt+P anytime (or launch with --safe-mode) to disable all plugins and Quick CSS if something breaks the UI.',
	},
	tabInstalled: { id: 'app.plugins.tab.installed', defaultMessage: 'Installed' },
	tabCatalog: { id: 'app.plugins.tab.catalog', defaultMessage: 'Catalog' },
	installZip: { id: 'app.plugins.action.install-zip', defaultMessage: 'Install from .zip' },
	openFolder: { id: 'app.plugins.action.open-folder', defaultMessage: 'Open folder' },
	openDocs: { id: 'app.plugins.action.docs', defaultMessage: 'Docs' },
	browseCatalog: { id: 'app.plugins.action.browse-catalog', defaultMessage: 'Browse catalog' },
	refresh: { id: 'app.plugins.action.refresh', defaultMessage: 'Refresh' },
	reload: { id: 'app.plugins.action.reload', defaultMessage: 'Reload plugin' },
	reloadedToast: { id: 'app.plugins.toast.reloaded', defaultMessage: 'Reloaded "{name}"' },
	updateAll: { id: 'app.plugins.action.update-all', defaultMessage: 'Update all ({count})' },
	updatedAllToast: {
		id: 'app.plugins.toast.updated-all',
		defaultMessage: 'Updated {count} plugin(s)',
	},
	logs: { id: 'app.plugins.action.logs', defaultMessage: 'Plugin logs' },
	logsEmpty: { id: 'app.plugins.logs.empty', defaultMessage: 'No log output yet.' },
	logsClear: { id: 'app.plugins.logs.clear', defaultMessage: 'Clear' },
	quickCssTitle: { id: 'app.plugins.quick-css.title', defaultMessage: 'Quick CSS' },
	quickCssDescription: {
		id: 'app.plugins.quick-css.description',
		defaultMessage: 'Custom CSS applied live on top of the current theme.',
	},
	quickCssClear: { id: 'app.plugins.quick-css.clear', defaultMessage: 'Clear' },
	install: { id: 'app.plugins.action.install', defaultMessage: 'Install' },
	update: { id: 'app.plugins.action.update', defaultMessage: 'Update' },
	installedBadge: { id: 'app.plugins.badge.installed', defaultMessage: 'Installed' },
	localBadge: { id: 'app.plugins.badge.local', defaultMessage: 'Local' },
	typeAll: { id: 'app.plugins.type.all', defaultMessage: 'All' },
	typeTheme: { id: 'app.plugins.type.theme', defaultMessage: 'Theme' },
	typeContentSource: { id: 'app.plugins.type.content-source', defaultMessage: 'Content source' },
	typeExtension: { id: 'app.plugins.type.extension', defaultMessage: 'Extension' },
	emptyInstalledHeading: {
		id: 'app.plugins.empty.installed.heading',
		defaultMessage: 'No plugins installed',
	},
	emptyInstalledDescription: {
		id: 'app.plugins.empty.installed.description',
		defaultMessage: 'Install a verified plugin from the catalog or load a local .zip archive.',
	},
	searchPlaceholder: { id: 'app.plugins.catalog.search', defaultMessage: 'Search plugins...' },
	catalogUrlLabel: { id: 'app.plugins.catalog.url', defaultMessage: 'Catalog index URL' },
	catalogUrlDescription: {
		id: 'app.plugins.catalog.url.description',
		defaultMessage: 'JSON index used to discover and verify community plugins.',
	},
	catalogReset: { id: 'app.plugins.catalog.reset', defaultMessage: 'Reset' },
	catalogLoadError: {
		id: 'app.plugins.catalog.error',
		defaultMessage: 'Could not load the plugin catalog.',
	},
	catalogEmpty: {
		id: 'app.plugins.catalog.empty',
		defaultMessage: 'No plugins match your search.',
	},
	permissions: { id: 'app.plugins.permissions.title', defaultMessage: 'Permissions' },
	moreActions: { id: 'app.plugins.action.more', defaultMessage: 'More actions' },
	homepage: { id: 'app.plugins.action.homepage', defaultMessage: 'Plugin website' },
	safeModeTitle: { id: 'app.plugins.safe-mode.title', defaultMessage: 'Safe Mode' },
	reviewZip: {
		id: 'app.plugins.install.review',
		defaultMessage: 'Review {name} v{version}',
	},
	reviewZipFile: {
		id: 'app.plugins.install.review-file',
		defaultMessage: 'Archive: {file}',
	},
	grantedFoldersTitle: {
		id: 'app.plugins.folders.title',
		defaultMessage: 'Granted folders',
	},
	grantedFoldersEmpty: {
		id: 'app.plugins.folders.empty',
		defaultMessage: 'No folders granted yet. Choose a folder to let this plugin access it.',
	},
	grantFolderReadOnly: {
		id: 'app.plugins.folders.add-readonly',
		defaultMessage: 'Add read-only folder',
	},
	grantFolderReadWrite: {
		id: 'app.plugins.folders.add-readwrite',
		defaultMessage: 'Add folder',
	},
	folderReadOnlyBadge: {
		id: 'app.plugins.folders.badge-readonly',
		defaultMessage: 'Read-only',
	},
	folderReadWriteBadge: {
		id: 'app.plugins.folders.badge-readwrite',
		defaultMessage: 'Read & write',
	},
	revokeFolder: {
		id: 'app.plugins.folders.revoke',
		defaultMessage: 'Revoke',
	},
	fullAccessTitle: {
		id: 'app.plugins.full-access.title',
		defaultMessage: 'Full access mode',
	},
	fullAccessApproved: {
		id: 'app.plugins.full-access.approved',
		defaultMessage: 'Approved for v{version} ({sha})',
	},
	fullAccessNeedsReapproval: {
		id: 'app.plugins.full-access.reapproval',
		defaultMessage:
			'This plugin was updated to v{version}. Re-approve full access to allow its external program to run.',
	},
	fullAccessInactive: {
		id: 'app.plugins.full-access.inactive',
		defaultMessage:
			'Allows this plugin to run an external program with your user permissions. Approval is pinned to this exact release.',
	},
	fullAccessConfirmTitle: {
		id: 'app.plugins.full-access.confirm-title',
		defaultMessage: 'Allow full access for "{name}"?',
	},
	fullAccessConfirmDesc: {
		id: 'app.plugins.full-access.confirm-desc',
		defaultMessage:
			'"{name}" v{version} (SHA-256: {sha}) will be allowed to launch an external program with your OS user permissions. Approval applies only to this exact release and is revoked on update.',
	},
	fullAccessConfirmButton: {
		id: 'app.plugins.full-access.confirm-button',
		defaultMessage: 'Allow full access',
	},
	pluginSettings: {
		id: 'app.plugins.settings',
		defaultMessage: 'Plugin settings',
	},
	removeConfirmTitle: {
		id: 'app.plugins.remove.title',
		defaultMessage: 'Remove plugin?',
	},
	removeConfirmDesc: {
		id: 'app.plugins.remove.description',
		defaultMessage: 'Remove "{name}" from Noctrinth? Its files will be deleted.',
	},
	removeConfirmButton: {
		id: 'app.plugins.remove.confirm',
		defaultMessage: 'Remove',
	},
	installedToast: {
		id: 'app.plugins.toast.installed',
		defaultMessage: 'Installed "{name}"',
	},
	removedToast: {
		id: 'app.plugins.toast.removed',
		defaultMessage: 'Removed "{name}"',
	},
})

const PLUGIN_DOCS_URL = 'https://everelsu.github.io/Noctrinth/docs/'
const DISCLAIMER_DISMISSED_KEY = 'noctrinth.plugins.disclaimerDismissed'
const disclaimerDismissed = ref(
	typeof localStorage !== 'undefined' && localStorage.getItem(DISCLAIMER_DISMISSED_KEY) === '1',
)
function dismissDisclaimer() {
	disclaimerDismissed.value = true
	try {
		localStorage.setItem(DISCLAIMER_DISMISSED_KEY, '1')
	} catch {
		// ignore storage errors
	}
}

const activeTab = ref<'installed' | 'catalog'>('installed')
const tabItems: ('installed' | 'catalog')[] = ['installed', 'catalog']
function formatTabLabel(tab: 'installed' | 'catalog'): string {
	return tab === 'installed'
		? `${formatMessage(messages.tabInstalled)} (${installedPlugins.value.length})`
		: formatMessage(messages.tabCatalog)
}

const busy = ref(false)
const updatingAll = ref(false)
const reloadingId = ref<string | null>(null)
const installingId = ref<string | null>(null)
const pendingRemove = ref<InstalledPlugin | null>(null)
const removeModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const pendingFullAccess = ref<InstalledPlugin | null>(null)
const fullAccessModal = ref<InstanceType<typeof ConfirmModal> | null>(null)
const openSettingsPluginId = ref<string | null>(null)
const openLogsPluginId = ref<string | null>(null)
const settingsRevision = ref(0)

function shortSha(sha: string): string {
	const trimmed = sha.trim()
	return trimmed ? trimmed.slice(0, 12) : 'local'
}

async function handleGrantFolder(plugin: InstalledPlugin, readOnly: boolean) {
	try {
		const selected = await open({
			directory: true,
			multiple: false,
		})
		if (!selected || Array.isArray(selected)) return
		await grantPluginFolder(plugin.manifest.id, selected, readOnly)
	} catch (error) {
		handleError(error)
	}
}

async function handleRevokeFolder(plugin: InstalledPlugin, folderId: string) {
	try {
		await revokePluginFolder(plugin.manifest.id, folderId)
	} catch (error) {
		handleError(error)
	}
}

async function handleToggleFullAccess(plugin: InstalledPlugin, nextValue: boolean) {
	if (nextValue) {
		pendingFullAccess.value = plugin
		fullAccessModal.value?.show()
		return
	}
	try {
		await setPluginFullAccess(plugin.manifest.id, false)
	} catch (error) {
		handleError(error)
	}
}

async function confirmEnableFullAccess() {
	const target = pendingFullAccess.value
	pendingFullAccess.value = null
	if (!target) return
	try {
		await setPluginFullAccess(target.manifest.id, true, {
			version: target.manifest.version,
			sha256: target.sha256,
		})
	} catch (error) {
		handleError(error)
	}
}

function readSettingValue(plugin: InstalledPlugin, key: string) {
	void settingsRevision.value
	return getPluginSettings(plugin)[key]
}

function updateSettingValue(pluginId: string, key: string, value: unknown) {
	setPluginSetting(pluginId, key, value)
	settingsRevision.value++
}

function handleApplyPreset(pluginId: string, values: Record<string, string | boolean | number>) {
	applyPluginPreset(pluginId, values)
	settingsRevision.value++
}

function groupedVisibleSettings(plugin: InstalledPlugin) {
	void settingsRevision.value
	const values = getPluginSettings(plugin)
	const visible = (plugin.manifest.settings ?? []).filter((field) => {
		if (!field.when) return true
		return values[field.when.key] === field.when.equals
	})
	const groups: Array<{ name: string | null; fields: typeof visible }> = []
	const byName = new Map<string, (typeof groups)[number]>()
	for (const field of visible) {
		const groupName = field.group?.trim() || ''
		let bucket = byName.get(groupName)
		if (!bucket) {
			bucket = { name: groupName || null, fields: [] }
			byName.set(groupName, bucket)
			groups.push(bucket)
		}
		bucket.fields.push(field)
	}
	return groups
}

function formatLogTime(ts: number): string {
	const d = new Date(ts)
	return d.toTimeString().slice(0, 8)
}

const catalogLoading = ref(false)
const catalogError = ref<string | null>(null)
const catalogItems = ref<CatalogPluginEntry[]>([])
const catalogQuery = ref('')
const catalogTypeFilter = ref<string[]>([])

const installedById = computed(() => {
	const map = new Map<string, InstalledPlugin>()
	for (const p of installedPlugins.value) map.set(p.manifest.id, p)
	return map
})

const updatesById = computed(() => {
	const map = new Map<string, CatalogPluginEntry>()
	for (const entry of pluginUpdates.value) map.set(entry.id, entry)
	return map
})

const typeFilterOptions = computed(() => [
	{ id: 'theme', label: formatMessage(messages.typeTheme) },
	{ id: 'content-source', label: formatMessage(messages.typeContentSource) },
	{ id: 'extension', label: formatMessage(messages.typeExtension) },
])

const filteredCatalog = computed(() => {
	const q = catalogQuery.value.trim().toLowerCase()
	const types = new Set(catalogTypeFilter.value)
	return catalogItems.value.filter((item) => {
		if (types.size > 0 && !types.has(item.type)) return false
		if (!q) return true
		return (
			item.name.toLowerCase().includes(q) ||
			item.id.toLowerCase().includes(q) ||
			(item.description ?? '').toLowerCase().includes(q) ||
			(item.author ?? '').toLowerCase().includes(q) ||
			(item.tags ?? []).some((t) => t.toLowerCase().includes(q))
		)
	})
})

function typeLabel(type: NoctrinthPluginType): string {
	if (type === 'theme') return formatMessage(messages.typeTheme)
	if (type === 'content-source') return formatMessage(messages.typeContentSource)
	return formatMessage(messages.typeExtension)
}

function typeIcon(type: NoctrinthPluginType) {
	if (type === 'theme') return PaintbrushIcon
	if (type === 'content-source') return GlobeIcon
	return PlugIcon
}

function typeBadgeClass(type: NoctrinthPluginType): string {
	if (type === 'theme') return 'bg-highlight-purple text-purple'
	if (type === 'content-source') return 'bg-highlight-blue text-blue'
	return 'bg-highlight-green text-green'
}

async function refreshInstalled() {
	try {
		await listInstalledPlugins()
	} catch (error) {
		handleError(error as Error)
	}
}

async function loadCatalog() {
	catalogLoading.value = true
	catalogError.value = null
	try {
		const data = await fetchPluginCatalog(pluginCatalogUrl.value)
		catalogItems.value = data.plugins
	} catch (error) {
		catalogError.value =
			error instanceof Error ? error.message : formatMessage(messages.catalogLoadError)
	} finally {
		catalogLoading.value = false
	}
}

const installModal = ref<InstanceType<typeof NewModal> | null>(null)
const pendingZip = ref<(PluginZipInspection & { path: string }) | null>(null)
const openPermissionsPluginId = ref<string | null>(null)

const toolbarOptions = computed<ButtonMenuOption[]>(() => [
	{
		id: 'folder',
		label: formatMessage(messages.openFolder),
		icon: FolderOpenIcon,
		action: handleOpenPluginsFolder,
	},
	{
		id: 'docs',
		label: formatMessage(messages.openDocs),
		icon: ExternalIcon,
		action: () => openUrl(PLUGIN_DOCS_URL).catch(handleError),
	},
	{
		id: 'discord',
		label: 'Discord',
		icon: DiscordIcon,
		action: () => openUrl(NOCTRINTH_DISCORD_URL).catch(handleError),
	},
])

function pluginOptions(plugin: InstalledPlugin): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = [
		{
			id: 'reload',
			label: formatMessage(messages.reload),
			icon: RefreshCwIcon,
			disabled: reloadingId.value === plugin.manifest.id,
			action: () => handleReloadPlugin(plugin),
		},
	]
	if (plugin.manifest.homepage) {
		const homepage = plugin.manifest.homepage
		options.push({
			id: 'website',
			label: formatMessage(messages.homepage),
			icon: ExternalIcon,
			action: () => openUrl(homepage).catch(handleError),
		})
	}
	options.push({
		id: 'remove',
		label: formatMessage(messages.removeConfirmButton),
		icon: TrashIcon,
		tone: 'red',
		action: () => promptRemove(plugin),
	})
	return options
}

async function handleInstallZip() {
	if (busy.value) return
	busy.value = true
	try {
		const picked = await open({
			multiple: false,
			filters: [{ name: 'Noctrinth Plugin (.zip)', extensions: ['zip'] }],
		})
		if (typeof picked !== 'string') return
		pendingZip.value = { path: picked, ...(await inspectPluginZip(picked)) }
		installModal.value?.show()
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function confirmInstallZip() {
	const archive = pendingZip.value
	if (!archive || busy.value) return
	installModal.value?.hide()
	busy.value = true
	try {
		const installed = await installPluginZip(archive.path, archive.sha256)
		addNotification({
			title: formatMessage(messages.installedToast, { name: installed.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function handleInstallFromCatalog(entry: CatalogPluginEntry) {
	if (installingId.value) return
	installingId.value = entry.id
	try {
		const installed = await installPluginRemote(entry.download_url, entry.sha256)
		addNotification({
			title: formatMessage(messages.installedToast, { name: installed.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		installingId.value = null
	}
}

async function handleUpdateAll() {
	if (updatingAll.value || pluginUpdates.value.length === 0) return
	updatingAll.value = true
	try {
		const updated = await updateAllPlugins()
		addNotification({
			title: formatMessage(messages.updatedAllToast, { count: updated.length }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		updatingAll.value = false
	}
}

async function handleReloadPlugin(plugin: InstalledPlugin) {
	if (reloadingId.value) return
	reloadingId.value = plugin.manifest.id
	try {
		await reloadPlugin(plugin.manifest.id)
		addNotification({
			title: formatMessage(messages.reloadedToast, { name: plugin.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		reloadingId.value = null
	}
}

async function handleToggle(plugin: InstalledPlugin, enabled: boolean) {
	try {
		await setPluginEnabled(plugin.manifest.id, enabled)
	} catch (error) {
		handleError(error as Error)
	}
}

function promptRemove(plugin: InstalledPlugin) {
	pendingRemove.value = plugin
	removeModal.value?.show()
}

async function confirmRemove() {
	const target = pendingRemove.value
	if (!target) return
	pendingRemove.value = null
	try {
		await removePlugin(target.manifest.id)
		addNotification({
			title: formatMessage(messages.removedToast, { name: target.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleOpenPluginsFolder() {
	try {
		const dir = await getPluginsDir()
		await openPath(dir)
	} catch (error) {
		handleError(error as Error)
	}
}

onMounted(() => {
	void refreshInstalled()
	void loadCatalog()
})
</script>

<template>
	<NewModal
		ref="installModal"
		:header="
			pendingZip
				? formatMessage(messages.reviewZip, {
						name: pendingZip.manifest.name,
						version: pendingZip.manifest.version,
					})
				: ''
		"
		max-width="36rem"
	>
		<div v-if="pendingZip" class="flex flex-col gap-4">
			<div class="flex flex-wrap items-center gap-2 text-sm text-secondary">
				<span
					class="rounded-md px-1.5 py-0.5 text-xs font-medium"
					:class="typeBadgeClass(pendingZip.manifest.type)"
				>
					{{ typeLabel(pendingZip.manifest.type) }}
				</span>
				<span v-if="pendingZip.manifest.author">{{ pendingZip.manifest.author }}</span>
			</div>
			<p class="m-0 break-words text-sm text-secondary">
				{{
					formatMessage(messages.reviewZipFile, {
						file: pendingZip.path.split(/[\\/]/).pop() ?? pendingZip.path,
					})
				}}
			</p>
			<PluginPermissions :manifest="pendingZip.manifest" />
			<div class="flex flex-wrap justify-end gap-2">
				<Button @click="installModal?.hide()">
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="brand" :disabled="busy" @click="confirmInstallZip">
					<UploadIcon aria-hidden="true" />
					{{ formatMessage(messages.install) }}
				</Button>
			</div>
		</div>
	</NewModal>

	<ConfirmModal
		ref="removeModal"
		:title="formatMessage(messages.removeConfirmTitle)"
		:description="
			formatMessage(messages.removeConfirmDesc, {
				name: pendingRemove?.manifest.name ?? '',
			})
		"
		:proceed-label="formatMessage(messages.removeConfirmButton)"
		:proceed-icon="TrashIcon"
		danger
		@proceed="confirmRemove"
	/>

	<div class="flex flex-col gap-6">
		<section class="flex flex-col gap-4">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="min-w-0 flex-1">
					<h2 class="m-0 text-xl font-semibold text-contrast">
						{{ formatMessage(messages.title) }}
					</h2>
					<p class="m-0 mt-1 text-secondary">
						{{ formatMessage(messages.description) }}
					</p>
				</div>
				<SegmentedControl
					v-model="activeTab"
					:items="tabItems"
					:aria-label="formatMessage(messages.title)"
					:format-label="formatTabLabel"
					class="shrink-0"
				/>
			</div>

			<Admonition
				v-if="pluginsSafeMode"
				type="critical"
				:header="formatMessage(messages.safeModeHeader)"
				:body="formatMessage(messages.safeModeBody)"
			>
				<template #actions>
					<Button type="colored" color="brand" size="sm" @click="exitPluginsSafeMode">
						{{ formatMessage(messages.safeModeExit) }}
					</Button>
				</template>
			</Admonition>

			<Admonition
				v-if="!disclaimerDismissed"
				type="warning"
				dismissible
				:header="formatMessage(messages.disclaimerHeader)"
				:body="formatMessage(messages.disclaimerBody)"
				@dismiss="dismissDisclaimer"
			/>
		</section>

		<details v-if="!pluginsSafeMode" class="order-last text-sm text-secondary">
			<summary class="w-fit cursor-pointer font-medium hover:text-contrast">
				{{ formatMessage(messages.safeModeTitle) }}
			</summary>
			<p class="mb-0 mt-2">{{ formatMessage(messages.safeModeHint) }}</p>
		</details>

		<template v-if="activeTab === 'installed'">
			<section class="flex flex-col gap-4 border-0 border-t border-solid border-surface-5 pt-6">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<div class="flex flex-wrap items-center gap-2.5">
						<Button type="colored" color="brand" :disabled="busy" @click="handleInstallZip">
							<UploadIcon aria-hidden="true" />
							{{ formatMessage(messages.installZip) }}
						</Button>
						<Button
							v-if="pluginUpdates.length > 0"
							type="colored"
							color="green"
							:disabled="updatingAll"
							@click="handleUpdateAll"
						>
							<DownloadIcon aria-hidden="true" />
							{{ formatMessage(messages.updateAll, { count: pluginUpdates.length }) }}
						</Button>
					</div>
					<div class="ml-auto flex items-center gap-2">
						<IconButton
							v-tooltip="formatMessage(messages.refresh)"
							:label="formatMessage(messages.refresh)"
							@click="refreshInstalled"
						>
							<RefreshCwIcon />
						</IconButton>
						<TeleportOverflowMenu
							:label="formatMessage(messages.moreActions)"
							:options="toolbarOptions"
						>
							<MoreVerticalIcon />
						</TeleportOverflowMenu>
					</div>
				</div>

				<div v-if="installedPlugins.length > 0" class="flex flex-col gap-3">
					<div
						v-for="plugin in installedPlugins"
						:key="plugin.manifest.id"
						class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 transition-colors"
					>
						<div class="flex items-start justify-between gap-4">
							<div class="flex min-w-0 flex-1 items-start gap-3">
								<div
									class="flex size-10 shrink-0 items-center justify-center rounded-xl"
									:class="typeBadgeClass(plugin.manifest.type)"
								>
									<component
										:is="typeIcon(plugin.manifest.type)"
										class="size-5"
										aria-hidden="true"
									/>
								</div>
								<div class="flex min-w-0 flex-1 flex-col gap-1">
									<div class="flex flex-wrap items-center gap-2">
										<span class="font-semibold text-contrast">{{ plugin.manifest.name }}</span>
										<span
											class="rounded-md bg-surface-4 px-1.5 py-0.5 font-mono text-xs text-secondary"
										>
											v{{ plugin.manifest.version }}
										</span>
										<span
											class="rounded-md px-1.5 py-0.5 text-xs font-medium"
											:class="typeBadgeClass(plugin.manifest.type)"
										>
											{{ typeLabel(plugin.manifest.type) }}
										</span>
										<span
											v-if="plugin.source === 'local'"
											class="rounded-md bg-surface-4 px-1.5 py-0.5 text-xs text-secondary"
										>
											{{ formatMessage(messages.localBadge) }}
										</span>
									</div>
									<p v-if="plugin.manifest.description" class="m-0 text-sm text-secondary">
										{{ plugin.manifest.description }}
									</p>
									<span v-if="plugin.manifest.author" class="text-xs text-secondary">
										{{ plugin.manifest.author }}
									</span>
								</div>
							</div>

							<Toggle
								:aria-label="plugin.manifest.name"
								:model-value="plugin.enabled"
								@update:model-value="(val) => handleToggle(plugin, Boolean(val))"
							/>
						</div>

						<div
							class="flex flex-wrap items-center gap-2 border-0 border-t border-solid border-surface-5 pt-3"
						>
							<Button
								:type="openPermissionsPluginId === plugin.manifest.id ? 'base' : 'quiet'"
								:aria-expanded="openPermissionsPluginId === plugin.manifest.id"
								size="sm"
								@click="
									openPermissionsPluginId =
										openPermissionsPluginId === plugin.manifest.id ? null : plugin.manifest.id
								"
							>
								<ShieldIcon :class="{ 'text-orange': plugin.full_access_granted }" />
								{{ formatMessage(messages.permissions) }}
							</Button>
							<Button
								v-if="updatesById.has(plugin.manifest.id)"
								type="colored"
								color="green"
								size="sm"
								:disabled="installingId === plugin.manifest.id"
								@click="handleInstallFromCatalog(updatesById.get(plugin.manifest.id)!)"
							>
								<DownloadIcon aria-hidden="true" />
								v{{ updatesById.get(plugin.manifest.id)!.version }}
							</Button>
							<Button
								v-if="plugin.manifest.entry || (pluginLogs[plugin.manifest.id]?.length ?? 0) > 0"
								:type="openLogsPluginId === plugin.manifest.id ? 'base' : 'quiet'"
								size="sm"
								@click="
									openLogsPluginId =
										openLogsPluginId === plugin.manifest.id ? null : plugin.manifest.id
								"
							>
								<CodeIcon />
								{{ formatMessage(messages.logs) }}
							</Button>
							<Button
								v-if="plugin.manifest.settings?.length || plugin.manifest.presets?.length"
								:type="openSettingsPluginId === plugin.manifest.id ? 'base' : 'quiet'"
								size="sm"
								@click="
									openSettingsPluginId =
										openSettingsPluginId === plugin.manifest.id ? null : plugin.manifest.id
								"
							>
								<SettingsIcon />
								{{ formatMessage(messages.pluginSettings) }}
							</Button>
							<TeleportOverflowMenu
								class="ml-auto"
								type="quiet"
								size="sm"
								:label="formatMessage(messages.moreActions)"
								:options="pluginOptions(plugin)"
							>
								<MoreVerticalIcon />
							</TeleportOverflowMenu>
						</div>

						<Collapsible
							v-if="plugin.manifest.settings?.length || plugin.manifest.presets?.length"
							:collapsed="openSettingsPluginId !== plugin.manifest.id"
						>
							<div class="flex flex-col gap-3 border-0 border-t border-solid border-surface-5 pt-3">
								<div
									v-if="plugin.manifest.presets?.length"
									class="flex flex-wrap items-center gap-2 border-0 border-b border-solid border-surface-5 pb-3"
								>
									<Button
										v-for="preset in plugin.manifest.presets"
										:key="preset.id"
										v-tooltip="preset.description"
										size="sm"
										@click="handleApplyPreset(plugin.manifest.id, preset.values)"
									>
										{{ preset.name }}
									</Button>
								</div>
								<div
									v-for="(group, groupIdx) in groupedVisibleSettings(plugin)"
									:key="group.name ?? `group-${groupIdx}`"
									class="flex flex-col gap-3"
								>
									<span
										v-if="group.name"
										class="text-xs font-semibold uppercase tracking-wider text-secondary"
									>
										{{ group.name }}
									</span>
									<div
										v-for="field in group.fields"
										:key="field.key"
										class="flex flex-wrap items-center justify-between gap-3"
									>
										<div class="flex min-w-0 flex-1 flex-col gap-0.5">
											<span class="text-sm font-medium text-contrast">{{ field.label }}</span>
											<span v-if="field.description" class="text-xs text-secondary">
												{{ field.description }}
											</span>
										</div>
										<Toggle
											v-if="field.type === 'boolean'"
											:model-value="Boolean(readSettingValue(plugin, field.key))"
											@update:model-value="
												(val) => updateSettingValue(plugin.manifest.id, field.key, Boolean(val))
											"
										/>
										<Combobox
											v-else-if="field.type === 'select' && field.options?.length"
											:model-value="String(readSettingValue(plugin, field.key) ?? '')"
											:options="field.options"
											trigger-size="sm"
											class="!w-48"
											@update:model-value="
												(val) => updateSettingValue(plugin.manifest.id, field.key, String(val))
											"
										/>
										<div v-else-if="field.type === 'color'" class="flex items-center gap-2">
											<input
												type="color"
												class="size-8 cursor-pointer rounded-lg border border-solid border-surface-5 bg-transparent p-0.5"
												:value="String(readSettingValue(plugin, field.key) ?? '#a855f7')"
												@input="
													(e) =>
														updateSettingValue(
															plugin.manifest.id,
															field.key,
															(e.target as HTMLInputElement).value,
														)
												"
											/>
											<Input
												size="small"
												wrapper-class="w-28"
												:model-value="String(readSettingValue(plugin, field.key) ?? '')"
												:placeholder="field.placeholder ?? '#a855f7'"
												@update:model-value="
													(val) => updateSettingValue(plugin.manifest.id, field.key, String(val))
												"
											/>
										</div>
										<Input
											v-else-if="field.type === 'number'"
											type="number"
											size="small"
											wrapper-class="w-32"
											:model-value="String(readSettingValue(plugin, field.key) ?? '')"
											:placeholder="field.placeholder"
											@update:model-value="
												(val) => updateSettingValue(plugin.manifest.id, field.key, Number(val))
											"
										/>
										<Input
											v-else
											size="small"
											wrapper-class="w-64 max-w-full"
											:model-value="String(readSettingValue(plugin, field.key) ?? '')"
											:placeholder="field.placeholder"
											@update:model-value="
												(val) => updateSettingValue(plugin.manifest.id, field.key, String(val))
											"
										/>
									</div>
								</div>
							</div>
						</Collapsible>

						<Collapsible :collapsed="openPermissionsPluginId !== plugin.manifest.id">
							<div class="flex flex-col gap-3 border-0 border-t border-solid border-surface-5 pt-3">
								<PluginPermissions :manifest="plugin.manifest" />
								<div
									v-if="plugin.manifest.permissions?.files?.length"
									class="flex flex-col gap-2 border-0 border-t border-solid border-surface-5 pt-3"
								>
									<div class="flex flex-wrap items-center justify-between gap-2">
										<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
											{{ formatMessage(messages.grantedFoldersTitle) }}
										</span>
										<div class="flex flex-wrap items-center gap-1.5">
											<Button
												v-if="plugin.manifest.permissions.files.includes('write')"
												size="sm"
												@click="handleGrantFolder(plugin, false)"
											>
												<FolderOpenIcon aria-hidden="true" />
												{{ formatMessage(messages.grantFolderReadWrite) }}
											</Button>
											<Button
												v-if="plugin.manifest.permissions.files.includes('read')"
												type="quiet"
												size="sm"
												@click="handleGrantFolder(plugin, true)"
											>
												<FolderOpenIcon aria-hidden="true" />
												{{ formatMessage(messages.grantFolderReadOnly) }}
											</Button>
										</div>
									</div>
									<div v-if="!plugin.granted_folders?.length" class="text-xs text-secondary">
										{{ formatMessage(messages.grantedFoldersEmpty) }}
									</div>
									<div v-else class="flex flex-col gap-1.5">
										<div
											v-for="folder in plugin.granted_folders"
											:key="folder.id"
											class="flex items-center justify-between gap-2 rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-2 text-xs"
										>
											<div class="flex min-w-0 flex-1 flex-col gap-0.5">
												<div class="flex items-center gap-2">
													<span class="truncate font-medium text-contrast">{{ folder.name }}</span>
													<span
														class="shrink-0 rounded bg-surface-4 px-1.5 py-0.5 text-[10px] font-medium text-secondary"
													>
														{{
															formatMessage(
																folder.readOnly
																	? messages.folderReadOnlyBadge
																	: messages.folderReadWriteBadge,
															)
														}}
													</span>
												</div>
												<span class="truncate font-mono text-[11px] text-secondary">
													{{ folder.path }}
												</span>
											</div>
											<Button
												type="quiet"
												size="sm"
												class="hover:!text-red"
												@click="handleRevokeFolder(plugin, folder.id)"
											>
												{{ formatMessage(messages.revokeFolder) }}
											</Button>
										</div>
									</div>
								</div>

								<div
									v-if="plugin.manifest.permissions?.fullAccess"
									class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-solid border-surface-5 bg-surface-2 px-3 py-2.5"
								>
									<div class="flex min-w-0 flex-1 flex-col gap-0.5">
										<span class="text-xs font-semibold uppercase tracking-wide text-orange">
											{{ formatMessage(messages.fullAccessTitle) }}
										</span>
										<span v-if="plugin.full_access_granted" class="text-xs text-primary">
											{{
												formatMessage(messages.fullAccessApproved, {
													version: plugin.manifest.version,
													sha: shortSha(plugin.sha256),
												})
											}}
										</span>
										<span v-else-if="plugin.full_access_grant" class="text-xs text-orange">
											{{
												formatMessage(messages.fullAccessNeedsReapproval, {
													version: plugin.manifest.version,
												})
											}}
										</span>
										<span v-else class="text-xs text-secondary">
											{{ formatMessage(messages.fullAccessInactive) }}
										</span>
										<span
											v-if="plugin.manifest.host?.reason"
											class="mt-0.5 text-xs italic text-secondary"
										>
											{{ plugin.manifest.host.reason }}
										</span>
									</div>
									<Toggle
										:model-value="plugin.full_access_granted"
										@update:model-value="(val) => handleToggleFullAccess(plugin, Boolean(val))"
									/>
								</div>
							</div>
						</Collapsible>

						<Collapsible
							v-if="plugin.manifest.entry || (pluginLogs[plugin.manifest.id]?.length ?? 0) > 0"
							:collapsed="openLogsPluginId !== plugin.manifest.id"
						>
							<div class="flex flex-col gap-2 border-0 border-t border-solid border-surface-5 pt-3">
								<div class="flex items-center justify-between gap-2">
									<span class="text-xs font-semibold uppercase tracking-wide text-secondary">
										{{ formatMessage(messages.logs) }}
									</span>
									<Button
										v-if="pluginLogs[plugin.manifest.id]?.length"
										type="quiet"
										size="sm"
										@click="clearPluginLogs(plugin.manifest.id)"
									>
										{{ formatMessage(messages.logsClear) }}
									</Button>
								</div>
								<div
									class="max-h-44 overflow-y-auto rounded-xl border border-solid border-surface-5 bg-surface-1 p-2.5 font-mono text-xs"
								>
									<div v-if="!pluginLogs[plugin.manifest.id]?.length" class="text-secondary">
										{{ formatMessage(messages.logsEmpty) }}
									</div>
									<div
										v-for="(entry, idx) in pluginLogs[plugin.manifest.id]"
										:key="idx"
										class="flex items-start gap-2 leading-relaxed"
									>
										<span class="shrink-0 text-secondary">
											{{ formatLogTime(entry.timestamp) }}
										</span>
										<span
											class="shrink-0 font-semibold uppercase"
											:class="
												entry.level === 'error'
													? 'text-red'
													: entry.level === 'warn'
														? 'text-orange'
														: 'text-blue'
											"
										>
											{{ entry.level }}
										</span>
										<span class="min-w-0 break-all text-primary">{{ entry.message }}</span>
									</div>
								</div>
							</div>
						</Collapsible>

						<div
							v-if="pluginRuntimeErrors[plugin.manifest.id]"
							class="flex items-center gap-2 rounded-xl bg-highlight-red px-3 py-2 text-xs text-red"
						>
							<IssuesIcon class="size-4 shrink-0" />
							<span class="min-w-0 break-all">{{ pluginRuntimeErrors[plugin.manifest.id] }}</span>
						</div>
					</div>
				</div>

				<div
					v-else
					class="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-surface-5 bg-surface-2 px-6 py-8 text-center"
				>
					<div
						class="flex size-12 items-center justify-center rounded-2xl bg-surface-3 text-secondary"
					>
						<PlugIcon class="size-6" aria-hidden="true" />
					</div>
					<div class="flex max-w-md flex-col gap-1">
						<h3 class="m-0 text-base font-semibold text-contrast">
							{{ formatMessage(messages.emptyInstalledHeading) }}
						</h3>
						<p class="m-0 text-sm text-secondary">
							{{ formatMessage(messages.emptyInstalledDescription) }}
						</p>
					</div>
					<div class="mt-1">
						<Button type="colored" color="brand" @click="activeTab = 'catalog'">
							<SearchIcon aria-hidden="true" />
							{{ formatMessage(messages.browseCatalog) }}
						</Button>
					</div>
				</div>
			</section>

			<section class="flex flex-col gap-3 border-0 border-t border-solid border-surface-5 pt-6">
				<div class="flex items-center justify-between gap-4">
					<div class="min-w-0 flex-1">
						<h3 class="m-0 text-lg font-semibold text-contrast">
							{{ formatMessage(messages.quickCssTitle) }}
						</h3>
						<p class="m-0 mt-1 text-sm text-secondary">
							{{ formatMessage(messages.quickCssDescription) }}
						</p>
					</div>
					<Toggle v-model="quickCssEnabled" />
				</div>
				<div v-if="quickCssEnabled" class="flex flex-col gap-2">
					<textarea
						v-model="quickCssContent"
						rows="5"
						spellcheck="false"
						placeholder="/* :root { --color-brand: #a855f7; } */"
						class="w-full resize-y rounded-xl border border-solid border-surface-5 bg-surface-2 p-3 font-mono text-xs text-contrast outline-none focus:border-brand"
					/>
					<div v-if="quickCssContent.trim()" class="flex justify-end">
						<Button type="quiet" size="sm" @click="quickCssContent = ''">
							{{ formatMessage(messages.quickCssClear) }}
						</Button>
					</div>
				</div>
			</section>
		</template>

		<template v-else>
			<section class="flex flex-col gap-4 border-0 border-t border-solid border-surface-5 pt-6">
				<div class="flex flex-wrap items-center gap-2.5">
					<Input
						v-model="catalogQuery"
						:icon="SearchIcon"
						:placeholder="formatMessage(messages.searchPlaceholder)"
						wrapper-class="min-w-[220px] flex-1"
						clearable
					/>
					<Button :disabled="catalogLoading" @click="loadCatalog">
						<RefreshCwIcon :class="{ 'animate-spin': catalogLoading }" aria-hidden="true" />
						{{ formatMessage(messages.refresh) }}
					</Button>
				</div>

				<FilterPills
					:model-value="catalogTypeFilter"
					:options="typeFilterOptions"
					@update:model-value="(v) => (catalogTypeFilter = v)"
				>
					<template #all>{{ formatMessage(messages.typeAll) }}</template>
				</FilterPills>

				<Admonition
					v-if="catalogError"
					type="critical"
					:header="formatMessage(messages.catalogLoadError)"
					:body="catalogError"
				/>

				<div v-else-if="filteredCatalog.length > 0" class="flex flex-col gap-3">
					<div
						v-for="entry in filteredCatalog"
						:key="entry.id"
						class="overflow-hidden rounded-2xl border border-solid border-surface-5 bg-surface-3"
					>
						<img
							v-if="entry.banner_url"
							:src="entry.banner_url"
							alt=""
							loading="lazy"
							class="block aspect-video max-h-48 w-full border-0 border-b border-solid border-surface-5 object-cover"
						/>
						<div class="flex items-start justify-between gap-4 p-4">
							<div class="flex min-w-0 flex-1 items-start gap-3">
								<img
									v-if="entry.icon_url"
									:src="entry.icon_url"
									alt=""
									class="size-10 shrink-0 rounded-xl object-cover"
								/>
								<div
									v-else
									class="flex size-10 shrink-0 items-center justify-center rounded-xl"
									:class="typeBadgeClass(entry.type)"
								>
									<component :is="typeIcon(entry.type)" class="size-5" aria-hidden="true" />
								</div>
								<div class="flex min-w-0 flex-1 flex-col gap-1">
									<div class="flex flex-wrap items-center gap-2">
										<span class="font-semibold text-contrast">{{ entry.name }}</span>
										<span
											class="rounded-md bg-surface-4 px-1.5 py-0.5 font-mono text-xs text-secondary"
										>
											v{{ entry.version }}
										</span>
										<span
											class="rounded-md px-1.5 py-0.5 text-xs font-medium"
											:class="typeBadgeClass(entry.type)"
										>
											{{ typeLabel(entry.type) }}
										</span>
									</div>
									<p v-if="entry.description" class="m-0 text-sm text-secondary">
										{{ entry.description }}
									</p>
									<div class="flex flex-wrap items-center gap-1.5">
										<span v-if="entry.author" class="mr-1 text-xs font-medium text-primary">
											{{ entry.author }}
										</span>
										<span
											v-for="tag in entry.tags ?? []"
											:key="tag"
											class="rounded-md bg-surface-2 px-1.5 py-0.5 text-[11px] text-secondary"
										>
											#{{ tag }}
										</span>
									</div>
								</div>
							</div>

							<div class="flex shrink-0 items-center gap-2">
								<IconButton
									v-if="entry.homepage || entry.repository"
									v-tooltip="entry.homepage || entry.repository"
									type="quiet"
									size="sm"
									:label="entry.homepage || entry.repository || entry.name"
									@click="openUrl((entry.homepage || entry.repository)!)"
								>
									<ExternalIcon />
								</IconButton>
								<template v-if="installedById.has(entry.id)">
									<Button
										v-if="installedById.get(entry.id)?.manifest.version !== entry.version"
										type="colored"
										color="brand"
										:disabled="installingId === entry.id"
										@click="handleInstallFromCatalog(entry)"
									>
										<DownloadIcon aria-hidden="true" />
										{{ formatMessage(messages.update) }}
									</Button>
									<span
										v-else
										class="flex items-center gap-1.5 rounded-xl bg-surface-4 px-3 py-2 text-sm font-medium text-brand"
									>
										<CheckIcon class="size-4" aria-hidden="true" />
										{{ formatMessage(messages.installedBadge) }}
									</span>
								</template>
								<Button
									v-else
									type="colored"
									color="brand"
									:disabled="installingId === entry.id"
									@click="handleInstallFromCatalog(entry)"
								>
									<DownloadIcon aria-hidden="true" />
									{{ formatMessage(messages.install) }}
								</Button>
							</div>
						</div>
					</div>
				</div>

				<div
					v-else-if="!catalogLoading"
					class="rounded-2xl border border-dashed border-surface-5 bg-surface-2 px-6 py-8 text-center text-sm text-secondary"
				>
					{{ formatMessage(messages.catalogEmpty) }}
				</div>
			</section>

			<section class="flex flex-col gap-3 border-0 border-t border-solid border-surface-5 pt-6">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.catalogUrlLabel) }}
					</h3>
					<p class="m-0 mt-1 text-sm text-secondary">
						{{ formatMessage(messages.catalogUrlDescription) }}
					</p>
				</div>
				<div class="flex flex-wrap items-center gap-2.5">
					<Input v-model="pluginCatalogUrl" wrapper-class="min-w-[260px] flex-1" />
					<Button
						@click="
							() => {
								pluginCatalogUrl = DEFAULT_PLUGIN_CATALOG_URL
								loadCatalog()
							}
						"
					>
						<UndoIcon aria-hidden="true" />
						{{ formatMessage(messages.catalogReset) }}
					</Button>
				</div>
			</section>
		</template>
		<ConfirmModal
			ref="fullAccessModal"
			:title="
				formatMessage(messages.fullAccessConfirmTitle, {
					name: pendingFullAccess?.manifest.name ?? '',
				})
			"
			:description="
				formatMessage(messages.fullAccessConfirmDesc, {
					name: pendingFullAccess?.manifest.name ?? '',
					version: pendingFullAccess?.manifest.version ?? '',
					sha: shortSha(pendingFullAccess?.sha256 ?? ''),
				})
			"
			:proceed-label="formatMessage(messages.fullAccessConfirmButton)"
			@proceed="confirmEnableFullAccess"
		/>
	</div>
</template>
