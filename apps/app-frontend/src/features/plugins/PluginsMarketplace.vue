<script setup lang="ts">
import {
	CheckIcon,
	CodeIcon,
	CopyIcon,
	DiscordIcon,
	DownloadIcon,
	ExternalIcon,
	FolderOpenIcon,
	GlobeIcon,
	MoreVerticalIcon,
	PaintbrushIcon,
	PlugIcon,
	PlusIcon,
	RefreshCwIcon,
	SearchIcon,
	SettingsIcon,
	SlidersVerticalIcon,
	TrashIcon,
	UndoIcon,
	UnlinkIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	type ButtonMenuOption,
	Collapsible,
	Combobox,
	ConfirmModal,
	defineMessages,
	EmptyState,
	FilterPills,
	IconButton,
	injectNotificationManager,
	Input,
	NewModal,
	SegmentedControl,
	TeleportOverflowMenu,
	Textarea,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, onMounted, onUnmounted, ref } from 'vue'

import {
	type CatalogPluginEntry,
	catalogPlugins,
	clearPluginLogs,
	createDevPluginTemplate,
	DEFAULT_PLUGIN_CATALOG_URL,
	enablePluginsSafeMode,
	exitPluginsSafeMode,
	fetchPluginCatalog,
	getEffectivePluginSettingsFields,
	getPluginDir,
	getPluginsDir,
	inspectPluginPackage,
	type InstalledPlugin,
	installedPlugins,
	installPluginPackage,
	installPluginRemote,
	linkDevPluginFolder,
	listInstalledPlugins,
	type NoctrinthPluginType,
	pluginCatalogUrl,
	pluginLogs,
	type PluginPackageInspection,
	pluginRuntimeErrors,
	pluginsSafeMode,
	pluginUpdates,
	quickCssContent,
	quickCssEnabled,
	reloadPlugin,
	removePlugin,
	setDevPluginWatching,
	setPluginEnabled,
	unlinkDevPluginFolder,
	updateAllPlugins,
} from '@/helpers/noctrinth-plugins'
import sdkTypesRaw from '@/helpers/noctrinth-plugins/sdk.d.ts?raw'
import { openPath } from '@/helpers/utils.js'
import { NOCTRINTH_DISCORD_URL } from '@/platform/external-links'

import PluginAnalyzerModal from './PluginAnalyzerModal.vue'
import PluginSettingsForm from './PluginSettingsForm.vue'

const PLUGIN_DOCS_URL = 'https://everelsu.github.io/Noctrinth-Plugins/'
const QUICK_CSS_PLACEHOLDER = ':root {\n  --color-brand: #a855f7;\n}'

const { formatMessage } = useVIntl()
const { handleError, addNotification } = injectNotificationManager()

const messages = defineMessages({
	title: { id: 'app.plugins.marketplace.title', defaultMessage: 'Plugins & Themes' },
	tabCatalog: { id: 'app.plugins.tabs.catalog', defaultMessage: 'Catalog' },
	tabThemes: { id: 'app.plugins.tabs.themes', defaultMessage: 'Themes' },
	tabInstalled: { id: 'app.plugins.tabs.installed', defaultMessage: 'Installed' },
	tabDev: { id: 'app.plugins.tabs.dev', defaultMessage: 'Dev' },
	installFile: { id: 'app.plugins.install-file', defaultMessage: 'Install file' },
	updateAll: { id: 'app.plugins.update-all', defaultMessage: 'Update all ({count})' },
	refresh: { id: 'app.plugins.refresh', defaultMessage: 'Refresh' },
	moreActions: { id: 'app.plugins.more-actions', defaultMessage: 'More actions' },
	openFolder: { id: 'app.plugins.open-folder', defaultMessage: 'Open plugins folder' },
	openPluginFolder: { id: 'app.plugins.open-plugin-folder', defaultMessage: 'Open folder' },
	openDocs: { id: 'app.plugins.open-docs', defaultMessage: 'Plugin documentation' },
	searchPlaceholder: {
		id: 'app.plugins.search-placeholder',
		defaultMessage: 'Search plugins and themes…',
	},
	typeAll: { id: 'app.plugins.type.all', defaultMessage: 'All' },
	typeTheme: { id: 'app.plugins.type.theme', defaultMessage: 'Theme' },
	typeContentSource: { id: 'app.plugins.type.content-source', defaultMessage: 'Content source' },
	typeExtension: { id: 'app.plugins.type.extension', defaultMessage: 'Extension' },
	localBadge: { id: 'app.plugins.badge.local', defaultMessage: 'Local' },
	devBadge: { id: 'app.plugins.badge.dev', defaultMessage: 'Dev' },
	watchingBadge: { id: 'app.plugins.badge.watching', defaultMessage: 'Hot-Reload' },
	install: { id: 'app.plugins.install', defaultMessage: 'Install' },
	installed: { id: 'app.plugins.installed', defaultMessage: 'Installed' },
	updateTo: { id: 'app.plugins.update-to', defaultMessage: 'Update v{version}' },
	settings: { id: 'app.plugins.settings', defaultMessage: 'Settings' },
	customize: { id: 'app.plugins.themes.customize', defaultMessage: 'Customize' },
	reload: { id: 'app.plugins.reload', defaultMessage: 'Reload' },
	logs: { id: 'app.plugins.logs', defaultMessage: 'Logs' },
	homepage: { id: 'app.plugins.homepage', defaultMessage: 'Homepage' },
	remove: { id: 'app.plugins.remove', defaultMessage: 'Remove' },
	unlink: { id: 'app.plugins.unlink', defaultMessage: 'Unlink' },
	removeConfirmTitle: { id: 'app.plugins.remove.title', defaultMessage: 'Remove plugin?' },
	removeConfirmDesc: {
		id: 'app.plugins.remove.desc',
		defaultMessage: 'Remove "{name}" from Noctrinth? Its saved settings will stay intact.',
	},
	unlinkConfirmTitle: { id: 'app.plugins.unlink.title', defaultMessage: 'Unlink dev folder?' },
	unlinkConfirmDesc: {
		id: 'app.plugins.unlink.desc',
		defaultMessage:
			'Unlink "{name}" from Noctrinth? Your source files on disk will not be deleted.',
	},
	safeModeTitle: { id: 'app.plugins.safe-mode.title', defaultMessage: 'Safe Mode' },
	safeModeHint: {
		id: 'app.plugins.safe-mode.hint',
		defaultMessage:
			'Temporarily disable all plugins, themes, and Quick CSS if something breaks. Shortcut: Ctrl+Shift+Alt+P.',
	},
	safeModeHeader: {
		id: 'app.plugins.safe-mode.header',
		defaultMessage: 'Plugins Safe Mode is active',
	},
	safeModeBody: {
		id: 'app.plugins.safe-mode.body',
		defaultMessage:
			'All plugins, themes, and Quick CSS are temporarily paused. Press Ctrl+Shift+Alt+P anytime to enter Safe Mode.',
	},
	safeModeExit: { id: 'app.plugins.safe-mode.exit', defaultMessage: 'Exit Safe Mode' },
	dropOverlayTitle: {
		id: 'app.plugins.drop.title',
		defaultMessage: 'Drop plugin package to install',
	},
	dropOverlayHint: {
		id: 'app.plugins.drop.hint',
		defaultMessage: 'Supports .zip packages and single-file .noctrinth.js / .mjs plugins',
	},
	catalogLoadError: {
		id: 'app.plugins.catalog.error',
		defaultMessage: 'Could not load plugin catalog',
	},
	catalogEmpty: {
		id: 'app.plugins.catalog.empty',
		defaultMessage: 'No plugins match your current search.',
	},
	installedEmptyTitle: {
		id: 'app.plugins.installed.empty-title',
		defaultMessage: 'No plugins installed yet',
	},
	installedEmptyBody: {
		id: 'app.plugins.installed.empty-body',
		defaultMessage:
			'Install packages from the Catalog, drag & drop a .zip or .js file here, or link a local dev folder.',
	},
	themesInstalledHeading: {
		id: 'app.plugins.themes.installed-heading',
		defaultMessage: 'Installed themes',
	},
	themesCatalogHeading: {
		id: 'app.plugins.themes.catalog-heading',
		defaultMessage: 'Available themes',
	},
	themesEmpty: {
		id: 'app.plugins.themes.empty',
		defaultMessage: 'No themes installed yet. Pick one from the catalog or create your own in Dev.',
	},
	quickCssTitle: { id: 'app.plugins.quick-css.title', defaultMessage: 'Quick CSS' },
	quickCssDesc: {
		id: 'app.plugins.quick-css.desc',
		defaultMessage: 'Inject custom CSS tweaks directly into Noctrinth with live preview.',
	},
	quickCssClear: { id: 'app.plugins.quick-css.clear', defaultMessage: 'Clear' },
	devLinkTitle: { id: 'app.plugins.dev.link-title', defaultMessage: 'Linked dev folders' },
	devLinkDesc: {
		id: 'app.plugins.dev.link-desc',
		defaultMessage:
			'Load a plugin or theme directly from a local folder with automatic Hot-Reload when files change.',
	},
	devLinkButton: { id: 'app.plugins.dev.link-button', defaultMessage: 'Link folder' },
	devLinkEmpty: {
		id: 'app.plugins.dev.link-empty',
		defaultMessage: 'No dev folders linked yet.',
	},
	devHotReload: { id: 'app.plugins.dev.hot-reload', defaultMessage: 'Hot-Reload' },
	devTemplateTitle: {
		id: 'app.plugins.dev.template-title',
		defaultMessage: 'Create plugin template',
	},
	devTemplateDesc: {
		id: 'app.plugins.dev.template-desc',
		defaultMessage:
			'Scaffold a ready-to-edit v2 plugin or configurable theme and link it with Hot-Reload enabled.',
	},
	devTemplateId: { id: 'app.plugins.dev.template-id', defaultMessage: 'Plugin ID' },
	devTemplateName: { id: 'app.plugins.dev.template-name', defaultMessage: 'Display name' },
	devTemplateType: { id: 'app.plugins.dev.template-type', defaultMessage: 'Type' },
	devTemplateCreate: {
		id: 'app.plugins.dev.template-create',
		defaultMessage: 'Pick folder & create',
	},
	devToolsTitle: { id: 'app.plugins.dev.tools-title', defaultMessage: 'Developer utilities' },
	devCopySdk: { id: 'app.plugins.dev.copy-sdk', defaultMessage: 'Copy sdk.d.ts' },
	devSdkCopied: {
		id: 'app.plugins.dev.sdk-copied',
		defaultMessage: 'Copied sdk.d.ts to clipboard',
	},
	devCatalogUrl: { id: 'app.plugins.dev.catalog-url', defaultMessage: 'Catalog URL' },
	devCatalogReset: { id: 'app.plugins.dev.catalog-reset', defaultMessage: 'Reset' },
	devLogsTitle: { id: 'app.plugins.dev.logs-title', defaultMessage: 'Plugin console' },
	devLogsAll: { id: 'app.plugins.dev.logs-all', defaultMessage: 'All plugins' },
	devLogsClear: { id: 'app.plugins.dev.logs-clear', defaultMessage: 'Clear' },
	devLogsEmpty: {
		id: 'app.plugins.dev.logs-empty',
		defaultMessage: 'No console output recorded yet.',
	},
	installedToast: { id: 'app.plugins.toast.installed', defaultMessage: 'Installed {name}' },
	linkedToast: { id: 'app.plugins.toast.linked', defaultMessage: 'Linked dev folder: {name}' },
	createdToast: {
		id: 'app.plugins.toast.created',
		defaultMessage: 'Created & linked template: {name}',
	},
	reloadedToast: { id: 'app.plugins.toast.reloaded', defaultMessage: 'Reloaded {name}' },
	updatedAllToast: {
		id: 'app.plugins.toast.updated-all',
		defaultMessage: 'Updated {count} plugins',
	},
	runtimeErrorHeader: {
		id: 'app.plugins.runtime-error.header',
		defaultMessage: 'Runtime error',
	},
	settingsModalHeader: {
		id: 'app.plugins.settings-modal.header',
		defaultMessage: '{name} — Settings',
	},
})

type MarketplaceTab = 'catalog' | 'themes' | 'installed' | 'dev'
const activeTab = ref<MarketplaceTab>('catalog')
const tabItems: MarketplaceTab[] = ['catalog', 'themes', 'installed', 'dev']

function formatTabLabel(tab: MarketplaceTab): string {
	switch (tab) {
		case 'catalog':
			return formatMessage(messages.tabCatalog)
		case 'themes':
			return installedThemes.value.length > 0
				? `${formatMessage(messages.tabThemes)} (${installedThemes.value.length})`
				: formatMessage(messages.tabThemes)
		case 'installed':
			return installedPlugins.value.length > 0
				? `${formatMessage(messages.tabInstalled)} (${installedPlugins.value.length})`
				: formatMessage(messages.tabInstalled)
		case 'dev':
			return devPlugins.value.length > 0
				? `${formatMessage(messages.tabDev)} (${devPlugins.value.length})`
				: formatMessage(messages.tabDev)
	}
}

const busy = ref(false)
const catalogLoading = ref(false)
const catalogError = ref<string | null>(null)
const catalogQuery = ref('')
const catalogTypeFilter = ref<string[]>([])
const installedQuery = ref('')
const installingId = ref<string | null>(null)
const updatingAll = ref(false)
const reloadingId = ref<string | null>(null)
const isDraggingFile = ref(false)

const analyzerModal = ref<InstanceType<typeof PluginAnalyzerModal>>()
const removeModal = ref<InstanceType<typeof ConfirmModal>>()
const settingsModal = ref<InstanceType<typeof NewModal>>()

const pendingRemove = ref<InstalledPlugin | null>(null)
const activeSettingsPluginId = ref<string | null>(null)
const expandedThemeIds = ref<Record<string, boolean>>({})

const templateId = ref('my-noctrinth-plugin')
const templateName = ref('My Noctrinth Plugin')
const templateType = ref<NoctrinthPluginType>('extension')
const creatingTemplate = ref(false)

const selectedLogPluginId = ref<string>('__all__')

const installedById = computed(
	() => new Map(installedPlugins.value.map((plugin) => [plugin.manifest.id, plugin])),
)
const updatesById = computed(() => new Map(pluginUpdates.value.map((entry) => [entry.id, entry])))
const installedThemes = computed(() =>
	installedPlugins.value.filter((plugin) => plugin.manifest.type === 'theme'),
)
const devPlugins = computed(() =>
	installedPlugins.value.filter((plugin) => Boolean(plugin.dev_path)),
)

const activeSettingsPlugin = computed(
	() => installedPlugins.value.find((p) => p.manifest.id === activeSettingsPluginId.value) ?? null,
)

const typeFilterOptions = computed(() => [
	{ id: 'theme', label: formatMessage(messages.typeTheme) },
	{ id: 'content-source', label: formatMessage(messages.typeContentSource) },
	{ id: 'extension', label: formatMessage(messages.typeExtension) },
])

const templateTypeOptions = computed(() => [
	{ value: 'extension', label: formatMessage(messages.typeExtension) },
	{ value: 'theme', label: formatMessage(messages.typeTheme) },
	{ value: 'content-source', label: formatMessage(messages.typeContentSource) },
])

const filteredCatalog = computed(() => {
	const q = catalogQuery.value.trim().toLowerCase()
	return catalogPlugins.value.filter((entry) => {
		if (catalogTypeFilter.value.length > 0 && !catalogTypeFilter.value.includes(entry.type)) {
			return false
		}
		if (!q) return true
		return (
			entry.name.toLowerCase().includes(q) ||
			entry.id.toLowerCase().includes(q) ||
			(entry.description ?? '').toLowerCase().includes(q) ||
			(entry.author ?? '').toLowerCase().includes(q) ||
			(entry.tags ?? []).some((tag) => tag.toLowerCase().includes(q))
		)
	})
})

const catalogThemes = computed(() => catalogPlugins.value.filter((entry) => entry.type === 'theme'))

const filteredInstalled = computed(() => {
	const q = installedQuery.value.trim().toLowerCase()
	if (!q) return installedPlugins.value
	return installedPlugins.value.filter(
		(plugin) =>
			plugin.manifest.name.toLowerCase().includes(q) ||
			plugin.manifest.id.toLowerCase().includes(q) ||
			(plugin.manifest.description ?? '').toLowerCase().includes(q) ||
			(plugin.manifest.author ?? '').toLowerCase().includes(q),
	)
})

const logPluginOptions = computed(() => [
	{ value: '__all__', label: formatMessage(messages.devLogsAll) },
	...installedPlugins.value.map((plugin) => ({
		value: plugin.manifest.id,
		label: `${plugin.manifest.name} (${pluginLogs.value[plugin.manifest.id]?.length ?? 0})`,
	})),
])

const mergedLogs = computed(() => {
	if (selectedLogPluginId.value !== '__all__') {
		return (pluginLogs.value[selectedLogPluginId.value] ?? []).map((entry) => ({
			...entry,
			pluginId: selectedLogPluginId.value,
		}))
	}
	const all: Array<{
		pluginId: string
		timestamp: number
		level: 'info' | 'warn' | 'error'
		message: string
	}> = []
	for (const [pluginId, entries] of Object.entries(pluginLogs.value)) {
		for (const entry of entries) {
			all.push({ ...entry, pluginId })
		}
	}
	return all.sort((a, b) => a.timestamp - b.timestamp).slice(-200)
})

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

function typeIcon(type: NoctrinthPluginType) {
	if (type === 'theme') return PaintbrushIcon
	if (type === 'content-source') return GlobeIcon
	return PlugIcon
}

function typeLabel(type: NoctrinthPluginType): string {
	if (type === 'theme') return formatMessage(messages.typeTheme)
	if (type === 'content-source') return formatMessage(messages.typeContentSource)
	return formatMessage(messages.typeExtension)
}

function hasConfigurableSettings(plugin: InstalledPlugin): boolean {
	return (
		getEffectivePluginSettingsFields(plugin).length > 0 ||
		(plugin.manifest.presets?.length ?? 0) > 0
	)
}

function formatLogTime(ts: number): string {
	const d = new Date(ts)
	return d.toLocaleTimeString([], {
		hour12: false,
		hour: '2-digit',
		minute: '2-digit',
		second: '2-digit',
	})
}

function pluginOverflowOptions(plugin: InstalledPlugin): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = [
		{
			id: 'reload',
			label: formatMessage(messages.reload),
			icon: RefreshCwIcon,
			disabled: reloadingId.value === plugin.manifest.id,
			action: () => handleReloadPlugin(plugin),
		},
		{
			id: 'open-folder',
			label: formatMessage(messages.openPluginFolder),
			icon: FolderOpenIcon,
			action: () => handleOpenSinglePluginFolder(plugin),
		},
		{
			id: 'logs',
			label: formatMessage(messages.logs),
			icon: CodeIcon,
			action: () => {
				selectedLogPluginId.value = plugin.manifest.id
				activeTab.value = 'dev'
			},
		},
	]
	if (plugin.manifest.homepage) {
		const homepage = plugin.manifest.homepage
		options.push({
			id: 'homepage',
			label: formatMessage(messages.homepage),
			icon: ExternalIcon,
			action: () => openUrl(homepage).catch(handleError),
		})
	}
	options.push({
		id: 'remove',
		label: plugin.dev_path ? formatMessage(messages.unlink) : formatMessage(messages.remove),
		icon: plugin.dev_path ? UnlinkIcon : TrashIcon,
		tone: 'red',
		action: () => promptRemove(plugin),
	})
	return options
}

async function loadCatalog() {
	catalogLoading.value = true
	catalogError.value = null
	try {
		await fetchPluginCatalog()
	} catch (error) {
		catalogError.value = error instanceof Error ? error.message : String(error)
	} finally {
		catalogLoading.value = false
	}
}

async function refreshAll() {
	try {
		await listInstalledPlugins()
	} catch (error) {
		handleError(error as Error)
	}
	void loadCatalog()
}

async function handleOpenPluginsFolder() {
	try {
		const dir = await getPluginsDir()
		await openPath(dir)
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleOpenSinglePluginFolder(plugin: InstalledPlugin) {
	try {
		const dir = await getPluginDir(plugin.manifest.id)
		await openPath(dir)
	} catch (error) {
		handleError(error as Error)
	}
}

async function inspectAndPromptPackage(filePath: string) {
	if (busy.value) return
	busy.value = true
	try {
		const inspection = await inspectPluginPackage(filePath)
		analyzerModal.value?.show(filePath, inspection)
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function handlePickLocalPackage() {
	if (busy.value) return
	try {
		const picked = await open({
			multiple: false,
			filters: [
				{
					name: 'Noctrinth Plugin (.zip, .js, .mjs)',
					extensions: ['zip', 'js', 'mjs'],
				},
			],
		})
		if (typeof picked !== 'string') return
		await inspectAndPromptPackage(picked)
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleConfirmLocalInstall(payload: {
	filePath: string
	inspection: PluginPackageInspection
}) {
	try {
		const installed = await installPluginPackage(payload.filePath, payload.inspection.sha256)
		analyzerModal.value?.hide()
		addNotification({
			title: formatMessage(messages.installedToast, { name: installed.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		analyzerModal.value?.setInstalling(false)
		handleError(error as Error)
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

async function handleToggle(plugin: InstalledPlugin, enabled: boolean) {
	try {
		await setPluginEnabled(plugin.manifest.id, enabled)
	} catch (error) {
		handleError(error as Error)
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

function openSettingsModal(plugin: InstalledPlugin) {
	activeSettingsPluginId.value = plugin.manifest.id
	settingsModal.value?.show()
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
		if (target.dev_path) {
			await unlinkDevPluginFolder(target.manifest.id)
		} else {
			await removePlugin(target.manifest.id)
		}
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleLinkDevFolder() {
	try {
		const picked = await open({ directory: true, multiple: false })
		if (typeof picked !== 'string') return
		const linked = await linkDevPluginFolder(picked)
		addNotification({
			title: formatMessage(messages.linkedToast, { name: linked.manifest.name }),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleToggleDevWatching(plugin: InstalledPlugin, watching: boolean) {
	try {
		await setDevPluginWatching(plugin.manifest.id, watching)
	} catch (error) {
		handleError(error as Error)
	}
}

async function handleCreateTemplate() {
	if (creatingTemplate.value) return
	const id = templateId.value.trim()
	const name = templateName.value.trim() || id
	if (!id) return
	creatingTemplate.value = true
	try {
		const picked = await open({ directory: true, multiple: false })
		if (typeof picked !== 'string') return
		const created = await createDevPluginTemplate(picked, id, name, templateType.value)
		addNotification({
			title: formatMessage(messages.createdToast, { name: created.manifest.name }),
			type: 'success',
		})
		if (created.dev_path) {
			await openPath(created.dev_path).catch(() => {})
		}
	} catch (error) {
		handleError(error as Error)
	} finally {
		creatingTemplate.value = false
	}
}

async function handleCopySdk() {
	try {
		await navigator.clipboard.writeText(sdkTypesRaw)
		addNotification({
			title: formatMessage(messages.devSdkCopied),
			type: 'success',
		})
	} catch (error) {
		handleError(error as Error)
	}
}

function handleClearLogs() {
	if (selectedLogPluginId.value === '__all__') {
		for (const id of Object.keys(pluginLogs.value)) {
			clearPluginLogs(id)
		}
	} else {
		clearPluginLogs(selectedLogPluginId.value)
	}
}

function handleSafeModeToggle(enabled: boolean) {
	if (enabled) {
		enablePluginsSafeMode(true)
	} else {
		void exitPluginsSafeMode()
	}
}

function isSupportedPackagePath(path: string): boolean {
	const lower = path.toLowerCase()
	return lower.endsWith('.zip') || lower.endsWith('.js') || lower.endsWith('.mjs')
}

let unlistenDragDrop: (() => void) | null = null

onMounted(async () => {
	void refreshAll()
	try {
		unlistenDragDrop = await getCurrentWindow().onDragDropEvent((event) => {
			if (event.payload.type === 'enter' || event.payload.type === 'over') {
				isDraggingFile.value = true
			} else if (event.payload.type === 'leave') {
				isDraggingFile.value = false
			} else if (event.payload.type === 'drop') {
				isDraggingFile.value = false
				const firstSupported = event.payload.paths.find((p) => isSupportedPackagePath(p))
				if (firstSupported) {
					void inspectAndPromptPackage(firstSupported)
				}
			}
		})
	} catch {
		// Ignore drag-drop registration errors outside Tauri window
	}
})

onUnmounted(() => {
	unlistenDragDrop?.()
	unlistenDragDrop = null
})
</script>

<template>
	<PluginAnalyzerModal ref="analyzerModal" @confirm="handleConfirmLocalInstall" />

	<ConfirmModal
		ref="removeModal"
		:title="
			pendingRemove?.dev_path
				? formatMessage(messages.unlinkConfirmTitle)
				: formatMessage(messages.removeConfirmTitle)
		"
		:description="
			pendingRemove?.dev_path
				? formatMessage(messages.unlinkConfirmDesc, {
						name: pendingRemove?.manifest.name ?? '',
					})
				: formatMessage(messages.removeConfirmDesc, {
						name: pendingRemove?.manifest.name ?? '',
					})
		"
		:proceed-label="
			pendingRemove?.dev_path ? formatMessage(messages.unlink) : formatMessage(messages.remove)
		"
		:proceed-icon="pendingRemove?.dev_path ? UnlinkIcon : TrashIcon"
		danger
		@proceed="confirmRemove"
	/>

	<NewModal
		ref="settingsModal"
		:header="
			activeSettingsPlugin
				? formatMessage(messages.settingsModalHeader, { name: activeSettingsPlugin.manifest.name })
				: formatMessage(messages.settings)
		"
		max-width="580px"
		width="100%"
		scrollable
	>
		<PluginSettingsForm v-if="activeSettingsPlugin" :plugin="activeSettingsPlugin" />
	</NewModal>

	<div class="relative flex flex-col gap-5">
		<div
			v-if="isDraggingFile"
			class="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-bg/80 backdrop-blur-sm"
		>
			<div
				class="flex flex-col items-center gap-2 rounded-3xl border-2 border-dashed border-brand bg-bg-raised px-10 py-8 text-center shadow-floating"
			>
				<UploadIcon class="size-10 text-brand" aria-hidden="true" />
				<span class="text-lg font-bold text-contrast">
					{{ formatMessage(messages.dropOverlayTitle) }}
				</span>
				<span class="text-sm text-secondary">
					{{ formatMessage(messages.dropOverlayHint) }}
				</span>
			</div>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-3">
			<h2 class="m-0 text-xl font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
			</h2>

			<div class="flex flex-wrap items-center gap-2">
				<Button
					v-if="pluginUpdates.length > 0"
					type="colored"
					color="green"
					size="sm"
					:disabled="updatingAll"
					@click="handleUpdateAll"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(messages.updateAll, { count: pluginUpdates.length }) }}
				</Button>
				<Button
					type="colored"
					color="brand"
					size="sm"
					:disabled="busy"
					@click="handlePickLocalPackage"
				>
					<UploadIcon aria-hidden="true" />
					{{ formatMessage(messages.installFile) }}
				</Button>
				<IconButton
					v-tooltip="formatMessage(messages.refresh)"
					:label="formatMessage(messages.refresh)"
					size="sm"
					:disabled="catalogLoading"
					@click="refreshAll"
				>
					<RefreshCwIcon :class="{ 'animate-spin': catalogLoading }" />
				</IconButton>
				<TeleportOverflowMenu
					:label="formatMessage(messages.moreActions)"
					:options="toolbarOptions"
				>
					<MoreVerticalIcon />
				</TeleportOverflowMenu>
			</div>
		</div>

		<SegmentedControl
			v-model="activeTab"
			:items="tabItems"
			:aria-label="formatMessage(messages.title)"
			:format-label="formatTabLabel"
			class="w-fit"
		/>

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

		<!-- CATALOG TAB -->
		<template v-if="activeTab === 'catalog'">
			<div class="flex flex-col gap-4">
				<div class="flex flex-wrap items-center gap-3">
					<Input
						v-model="catalogQuery"
						:icon="SearchIcon"
						:placeholder="formatMessage(messages.searchPlaceholder)"
						wrapper-class="min-w-[240px] flex-1"
						clearable
					/>
					<FilterPills v-model="catalogTypeFilter" :options="typeFilterOptions">
						<template #all>{{ formatMessage(messages.typeAll) }}</template>
					</FilterPills>
				</div>

				<Admonition
					v-if="catalogError"
					type="critical"
					:header="formatMessage(messages.catalogLoadError)"
					:body="catalogError"
				/>

				<div v-else-if="filteredCatalog.length > 0" class="flex flex-col gap-3">
					<article
						v-for="entry in filteredCatalog"
						:key="entry.id"
						class="overflow-hidden rounded-2xl bg-bg-raised shadow-card"
					>
						<div v-if="entry.banner_url" class="relative h-44 w-full overflow-hidden bg-surface-1">
							<img
								:src="entry.banner_url"
								alt=""
								loading="lazy"
								class="block size-full object-cover object-top"
							/>
							<div
								class="pointer-events-none absolute inset-x-0 bottom-0 h-14 bg-gradient-to-t from-bg-raised to-transparent"
							/>
						</div>

						<div class="flex flex-col gap-2.5 p-4" :class="{ 'pt-2': entry.banner_url }">
							<div class="flex flex-wrap items-center justify-between gap-3">
								<div class="flex min-w-0 flex-1 items-center gap-3">
									<img
										v-if="entry.icon_url"
										:src="entry.icon_url"
										alt=""
										class="size-10 shrink-0 rounded-xl bg-button-bg object-cover"
									/>
									<div
										v-else-if="!entry.banner_url"
										class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-button-bg text-primary"
									>
										<component :is="typeIcon(entry.type)" class="size-5" aria-hidden="true" />
									</div>

									<div class="min-w-0 flex-1">
										<div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
											<h3 class="m-0 text-base font-bold text-contrast">{{ entry.name }}</h3>
											<span class="text-xs text-secondary">v{{ entry.version }}</span>
										</div>
										<div class="text-xs text-secondary">
											{{ typeLabel(entry.type) }}
											<template v-if="entry.author"> · {{ entry.author }}</template>
										</div>
									</div>
								</div>

								<div class="flex shrink-0 items-center gap-1.5">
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

									<Button
										v-if="updatesById.has(entry.id)"
										type="colored"
										color="green"
										size="sm"
										:disabled="installingId === entry.id"
										@click="handleInstallFromCatalog(entry)"
									>
										<DownloadIcon aria-hidden="true" />
										{{ formatMessage(messages.updateTo, { version: entry.version }) }}
									</Button>
									<Button
										v-else-if="installedById.has(entry.id)"
										type="outlined"
										size="sm"
										disabled
									>
										<CheckIcon aria-hidden="true" />
										{{ formatMessage(messages.installed) }}
									</Button>
									<Button
										v-else
										type="colored"
										color="brand"
										size="sm"
										:disabled="installingId === entry.id"
										@click="handleInstallFromCatalog(entry)"
									>
										<DownloadIcon aria-hidden="true" />
										{{ formatMessage(messages.install) }}
									</Button>
								</div>
							</div>

							<p v-if="entry.description" class="m-0 text-sm leading-relaxed text-primary">
								{{ entry.description }}
							</p>

							<div v-if="(entry.tags ?? []).length > 0" class="flex flex-wrap items-center gap-1.5">
								<span
									v-for="tag in (entry.tags ?? []).slice(0, 5)"
									:key="tag"
									class="rounded-md bg-button-bg px-2 py-0.5 text-xs text-secondary"
								>
									{{ tag }}
								</span>
							</div>
						</div>
					</article>
				</div>

				<EmptyState
					v-else-if="!catalogLoading"
					:icon="SearchIcon"
					:heading="formatMessage(messages.catalogEmpty)"
					hide-pattern
				/>
			</div>
		</template>

		<!-- THEMES TAB -->
		<template v-else-if="activeTab === 'themes'">
			<div class="flex flex-col gap-7">
				<section class="flex flex-col gap-3">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.themesInstalledHeading) }}
					</h2>

					<div
						v-if="installedThemes.length > 0"
						class="flex flex-col divide-y divide-divider rounded-2xl bg-bg-raised shadow-card"
					>
						<div v-for="theme in installedThemes" :key="theme.manifest.id" class="p-4">
							<div class="flex items-center justify-between gap-4">
								<div class="flex min-w-0 flex-1 items-center gap-3">
									<div
										class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-button-bg text-primary"
									>
										<PaintbrushIcon class="size-5" aria-hidden="true" />
									</div>
									<div class="min-w-0 flex-1">
										<div class="flex flex-wrap items-baseline gap-2">
											<span class="font-semibold text-contrast">{{ theme.manifest.name }}</span>
											<span class="text-xs text-secondary">v{{ theme.manifest.version }}</span>
											<span v-if="theme.dev_path" class="text-xs font-medium text-brand">
												{{ formatMessage(messages.devBadge) }}
											</span>
										</div>
										<p v-if="theme.manifest.description" class="m-0 mt-0.5 text-sm text-secondary">
											{{ theme.manifest.description }}
										</p>
									</div>
								</div>

								<div class="flex shrink-0 items-center gap-2">
									<Button
										v-if="hasConfigurableSettings(theme)"
										size="sm"
										:type="expandedThemeIds[theme.manifest.id] ? 'base' : 'quiet'"
										@click="
											expandedThemeIds[theme.manifest.id] = !expandedThemeIds[theme.manifest.id]
										"
									>
										<SlidersVerticalIcon aria-hidden="true" />
										{{ formatMessage(messages.customize) }}
									</Button>
									<Toggle
										:aria-label="theme.manifest.name"
										:model-value="theme.enabled"
										@update:model-value="(val) => handleToggle(theme, Boolean(val))"
									/>
								</div>
							</div>

							<Collapsible
								v-if="hasConfigurableSettings(theme)"
								:collapsed="!expandedThemeIds[theme.manifest.id]"
							>
								<div class="mt-4 border-0 border-t border-solid border-divider pt-4">
									<PluginSettingsForm :plugin="theme" />
								</div>
							</Collapsible>
						</div>
					</div>

					<p v-else class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.themesEmpty) }}
					</p>
				</section>

				<section
					v-if="catalogThemes.length > 0"
					class="flex flex-col gap-3 border-0 border-t border-solid border-divider pt-6"
				>
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.themesCatalogHeading) }}
					</h2>
					<div class="flex flex-col gap-3">
						<article
							v-for="entry in catalogThemes"
							:key="entry.id"
							class="overflow-hidden rounded-2xl bg-bg-raised shadow-card"
						>
							<div
								v-if="entry.banner_url"
								class="relative h-40 w-full overflow-hidden bg-surface-1"
							>
								<img
									:src="entry.banner_url"
									alt=""
									loading="lazy"
									class="block size-full object-cover object-top"
								/>
								<div
									class="pointer-events-none absolute inset-x-0 bottom-0 h-12 bg-gradient-to-t from-bg-raised to-transparent"
								/>
							</div>
							<div class="flex flex-col gap-2 p-4" :class="{ 'pt-2': entry.banner_url }">
								<div class="flex flex-wrap items-center justify-between gap-3">
									<div class="min-w-0 flex-1">
										<div class="flex flex-wrap items-baseline gap-2">
											<span class="text-base font-bold text-contrast">{{ entry.name }}</span>
											<span class="text-xs text-secondary">
												<template v-if="entry.author">{{ entry.author }} · </template>
												v{{ entry.version }}
											</span>
										</div>
									</div>
									<div class="shrink-0">
										<Button
											v-if="updatesById.has(entry.id)"
											type="colored"
											color="green"
											size="sm"
											:disabled="installingId === entry.id"
											@click="handleInstallFromCatalog(entry)"
										>
											<DownloadIcon aria-hidden="true" />
											{{ formatMessage(messages.updateTo, { version: entry.version }) }}
										</Button>
										<Button
											v-else-if="installedById.has(entry.id)"
											type="outlined"
											size="sm"
											disabled
										>
											<CheckIcon aria-hidden="true" />
											{{ formatMessage(messages.installed) }}
										</Button>
										<Button
											v-else
											type="colored"
											color="brand"
											size="sm"
											:disabled="installingId === entry.id"
											@click="handleInstallFromCatalog(entry)"
										>
											<DownloadIcon aria-hidden="true" />
											{{ formatMessage(messages.install) }}
										</Button>
									</div>
								</div>
								<p v-if="entry.description" class="m-0 text-sm text-secondary">
									{{ entry.description }}
								</p>
							</div>
						</article>
					</div>
				</section>

				<section class="flex flex-col gap-3 border-0 border-t border-solid border-divider pt-6">
					<div class="flex items-center justify-between gap-4">
						<div class="min-w-0">
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.quickCssTitle) }}
							</h2>
							<p class="m-0 mt-0.5 text-sm text-secondary">
								{{ formatMessage(messages.quickCssDesc) }}
							</p>
						</div>
						<Toggle
							id="noctrinth-quick-css-toggle"
							:model-value="quickCssEnabled"
							@update:model-value="(v) => (quickCssEnabled = Boolean(v))"
						/>
					</div>

					<Textarea
						v-model="quickCssContent"
						:rows="6"
						:placeholder="QUICK_CSS_PLACEHOLDER"
						class="font-mono text-xs"
					/>
					<div v-if="quickCssContent.trim().length > 0" class="flex justify-end">
						<Button type="quiet" size="sm" @click="quickCssContent = ''">
							{{ formatMessage(messages.quickCssClear) }}
						</Button>
					</div>
				</section>
			</div>
		</template>

		<!-- INSTALLED TAB -->
		<template v-else-if="activeTab === 'installed'">
			<div class="flex flex-col gap-4">
				<Input
					v-if="installedPlugins.length > 3"
					v-model="installedQuery"
					:icon="SearchIcon"
					:placeholder="formatMessage(messages.searchPlaceholder)"
					clearable
				/>

				<div
					v-if="filteredInstalled.length > 0"
					class="flex flex-col divide-y divide-divider rounded-2xl bg-bg-raised shadow-card"
				>
					<div
						v-for="plugin in filteredInstalled"
						:key="plugin.manifest.id"
						class="flex flex-col gap-3 p-4"
					>
						<div class="flex flex-wrap items-center justify-between gap-4">
							<div class="flex min-w-0 flex-1 items-center gap-3.5">
								<div
									class="flex size-11 shrink-0 items-center justify-center rounded-xl bg-button-bg text-primary"
								>
									<component
										:is="typeIcon(plugin.manifest.type)"
										class="size-5"
										aria-hidden="true"
									/>
								</div>
								<div class="min-w-0 flex-1">
									<div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
										<span class="font-semibold text-contrast">{{ plugin.manifest.name }}</span>
										<span class="text-xs text-secondary">
											{{ typeLabel(plugin.manifest.type) }}
											· v{{ plugin.manifest.version }}
											<template v-if="plugin.manifest.author">
												· {{ plugin.manifest.author }}
											</template>
											<template v-if="plugin.dev_path">
												· {{ formatMessage(messages.devBadge) }}
											</template>
											<template v-else-if="plugin.source === 'local'">
												· {{ formatMessage(messages.localBadge) }}
											</template>
										</span>
										<span v-if="plugin.dev_watching" class="text-xs font-medium text-brand">
											{{ formatMessage(messages.watchingBadge) }}
										</span>
									</div>
									<p v-if="plugin.manifest.description" class="m-0 mt-0.5 text-sm text-secondary">
										{{ plugin.manifest.description }}
									</p>
								</div>
							</div>

							<div class="flex shrink-0 items-center gap-2">
								<Button
									v-if="updatesById.has(plugin.manifest.id)"
									type="colored"
									color="green"
									size="sm"
									:disabled="installingId === plugin.manifest.id"
									@click="handleInstallFromCatalog(updatesById.get(plugin.manifest.id)!)"
								>
									<DownloadIcon aria-hidden="true" />
									{{
										formatMessage(messages.updateTo, {
											version: updatesById.get(plugin.manifest.id)!.version,
										})
									}}
								</Button>
								<IconButton
									v-if="hasConfigurableSettings(plugin)"
									v-tooltip="formatMessage(messages.settings)"
									type="quiet"
									size="sm"
									:label="formatMessage(messages.settings)"
									@click="openSettingsModal(plugin)"
								>
									<SettingsIcon />
								</IconButton>
								<TeleportOverflowMenu
									:label="formatMessage(messages.moreActions)"
									:options="pluginOverflowOptions(plugin)"
								>
									<MoreVerticalIcon />
								</TeleportOverflowMenu>
								<Toggle
									:aria-label="plugin.manifest.name"
									:model-value="plugin.enabled"
									@update:model-value="(val) => handleToggle(plugin, Boolean(val))"
								/>
							</div>
						</div>

						<Admonition
							v-if="pluginRuntimeErrors[plugin.manifest.id]"
							type="critical"
							:header="formatMessage(messages.runtimeErrorHeader)"
							:body="pluginRuntimeErrors[plugin.manifest.id]"
						/>
					</div>
				</div>

				<EmptyState
					v-else
					:icon="PlugIcon"
					:heading="formatMessage(messages.installedEmptyTitle)"
					:description="formatMessage(messages.installedEmptyBody)"
				>
					<template #actions>
						<Button type="colored" color="brand" @click="activeTab = 'catalog'">
							{{ formatMessage(messages.tabCatalog) }}
						</Button>
						<Button @click="handlePickLocalPackage">
							<UploadIcon aria-hidden="true" />
							{{ formatMessage(messages.installFile) }}
						</Button>
					</template>
				</EmptyState>
			</div>
		</template>

		<!-- DEV TAB -->
		<template v-else>
			<div class="flex flex-col gap-7">
				<section class="flex flex-col gap-3">
					<div class="flex flex-wrap items-center justify-between gap-3">
						<div class="min-w-0">
							<h2 class="m-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.devLinkTitle) }}
							</h2>
							<p class="m-0 mt-0.5 text-sm text-secondary">
								{{ formatMessage(messages.devLinkDesc) }}
							</p>
						</div>
						<Button type="colored" color="brand" size="sm" @click="handleLinkDevFolder">
							<FolderOpenIcon aria-hidden="true" />
							{{ formatMessage(messages.devLinkButton) }}
						</Button>
					</div>

					<div
						v-if="devPlugins.length > 0"
						class="flex flex-col divide-y divide-divider rounded-2xl bg-bg-raised shadow-card"
					>
						<div
							v-for="plugin in devPlugins"
							:key="plugin.manifest.id"
							class="flex flex-wrap items-center justify-between gap-3 p-4"
						>
							<div class="min-w-0 flex-1">
								<div class="flex items-baseline gap-2">
									<span class="font-semibold text-contrast">{{ plugin.manifest.name }}</span>
									<span class="text-xs text-secondary">v{{ plugin.manifest.version }}</span>
								</div>
								<div class="truncate font-mono text-xs text-secondary">
									{{ plugin.dev_path }}
								</div>
							</div>

							<div class="flex shrink-0 items-center gap-3">
								<label class="flex items-center gap-2 text-xs text-secondary">
									<span>{{ formatMessage(messages.devHotReload) }}</span>
									<Toggle
										:id="`dev-watch-${plugin.manifest.id}`"
										:model-value="Boolean(plugin.dev_watching)"
										@update:model-value="(val) => handleToggleDevWatching(plugin, Boolean(val))"
									/>
								</label>
								<IconButton
									v-tooltip="formatMessage(messages.reload)"
									type="quiet"
									size="sm"
									:label="formatMessage(messages.reload)"
									@click="handleReloadPlugin(plugin)"
								>
									<RefreshCwIcon />
								</IconButton>
								<IconButton
									v-tooltip="formatMessage(messages.openPluginFolder)"
									type="quiet"
									size="sm"
									:label="formatMessage(messages.openPluginFolder)"
									@click="handleOpenSinglePluginFolder(plugin)"
								>
									<FolderOpenIcon />
								</IconButton>
								<IconButton
									v-tooltip="formatMessage(messages.unlink)"
									type="quiet"
									size="sm"
									:label="formatMessage(messages.unlink)"
									@click="promptRemove(plugin)"
								>
									<UnlinkIcon class="text-red" />
								</IconButton>
							</div>
						</div>
					</div>

					<p v-else class="m-0 text-sm text-secondary">
						{{ formatMessage(messages.devLinkEmpty) }}
					</p>
				</section>

				<section class="flex flex-col gap-3 border-0 border-t border-solid border-divider pt-6">
					<div>
						<h2 class="m-0 text-lg font-semibold text-contrast">
							{{ formatMessage(messages.devTemplateTitle) }}
						</h2>
						<p class="m-0 mt-0.5 text-sm text-secondary">
							{{ formatMessage(messages.devTemplateDesc) }}
						</p>
					</div>

					<div class="grid grid-cols-1 gap-3 md:grid-cols-3">
						<label class="flex flex-col gap-1 text-sm text-secondary">
							{{ formatMessage(messages.devTemplateId) }}
							<Input v-model="templateId" placeholder="my-noctrinth-plugin" />
						</label>
						<label class="flex flex-col gap-1 text-sm text-secondary">
							{{ formatMessage(messages.devTemplateName) }}
							<Input v-model="templateName" placeholder="My Noctrinth Plugin" />
						</label>
						<label class="flex flex-col gap-1 text-sm text-secondary">
							{{ formatMessage(messages.devTemplateType) }}
							<Combobox
								:model-value="templateType"
								:options="templateTypeOptions"
								@update:model-value="(v) => (templateType = v as NoctrinthPluginType)"
							/>
						</label>
					</div>

					<div>
						<Button
							type="colored"
							color="brand"
							size="sm"
							:disabled="creatingTemplate || !templateId.trim()"
							@click="handleCreateTemplate"
						>
							<PlusIcon aria-hidden="true" />
							{{ formatMessage(messages.devTemplateCreate) }}
						</Button>
					</div>
				</section>

				<section class="flex flex-col gap-4 border-0 border-t border-solid border-divider pt-6">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.devToolsTitle) }}
					</h2>

					<div class="flex flex-wrap items-center gap-2">
						<Button size="sm" @click="handleCopySdk">
							<CopyIcon aria-hidden="true" />
							{{ formatMessage(messages.devCopySdk) }}
						</Button>
						<Button size="sm" @click="handleOpenPluginsFolder">
							<FolderOpenIcon aria-hidden="true" />
							{{ formatMessage(messages.openFolder) }}
						</Button>
					</div>

					<div class="flex items-center justify-between gap-4">
						<div class="min-w-0 flex-1">
							<div class="text-sm font-semibold text-contrast">
								{{ formatMessage(messages.safeModeTitle) }}
							</div>
							<p class="m-0 mt-0.5 text-sm text-secondary">
								{{ formatMessage(messages.safeModeHint) }}
							</p>
						</div>
						<Toggle
							id="dev-safe-mode-toggle"
							:model-value="pluginsSafeMode"
							@update:model-value="(val) => handleSafeModeToggle(Boolean(val))"
						/>
					</div>

					<div class="flex flex-col gap-1.5">
						<span class="text-sm font-semibold text-contrast">
							{{ formatMessage(messages.devCatalogUrl) }}
						</span>
						<div class="flex flex-wrap items-center gap-2">
							<Input
								v-model="pluginCatalogUrl"
								wrapper-class="min-w-[260px] flex-1"
								:placeholder="DEFAULT_PLUGIN_CATALOG_URL"
							/>
							<Button
								size="sm"
								type="quiet"
								:disabled="pluginCatalogUrl === DEFAULT_PLUGIN_CATALOG_URL"
								@click="pluginCatalogUrl = DEFAULT_PLUGIN_CATALOG_URL"
							>
								<UndoIcon aria-hidden="true" />
								{{ formatMessage(messages.devCatalogReset) }}
							</Button>
						</div>
					</div>
				</section>

				<section class="flex flex-col gap-3 border-0 border-t border-solid border-divider pt-6">
					<div class="flex flex-wrap items-center justify-between gap-3">
						<h2 class="m-0 text-lg font-semibold text-contrast">
							{{ formatMessage(messages.devLogsTitle) }}
						</h2>
						<div class="flex items-center gap-2">
							<Combobox
								:model-value="selectedLogPluginId"
								:options="logPluginOptions"
								class="min-w-[200px]"
								@update:model-value="(v) => (selectedLogPluginId = String(v))"
							/>
							<Button
								size="sm"
								type="quiet"
								:disabled="mergedLogs.length === 0"
								@click="handleClearLogs"
							>
								{{ formatMessage(messages.devLogsClear) }}
							</Button>
						</div>
					</div>

					<div class="max-h-72 overflow-y-auto rounded-2xl bg-bg-raised p-3.5 font-mono text-xs">
						<div v-if="mergedLogs.length === 0" class="text-secondary">
							{{ formatMessage(messages.devLogsEmpty) }}
						</div>
						<div
							v-for="(entry, idx) in mergedLogs"
							:key="`${entry.pluginId}-${entry.timestamp}-${idx}`"
							class="flex items-start gap-2 leading-relaxed"
						>
							<span class="shrink-0 text-secondary">{{ formatLogTime(entry.timestamp) }}</span>
							<span v-if="selectedLogPluginId === '__all__'" class="shrink-0 text-brand">
								[{{ entry.pluginId }}]
							</span>
							<span
								class="shrink-0 font-semibold"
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
				</section>
			</div>
		</template>
	</div>
</template>
