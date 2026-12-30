<script setup>
import { ModrinthApiError } from '@modrinth/api-client'
import {
	ArrowLeftRightIcon,
	CompassIcon,
	ImageIcon,
	LogInIcon,
	LogOutIcon,
	PlayIcon,
	PlugIcon,
	PlusIcon,
	RefreshCwIcon,
	ServerStackIcon,
	SettingsIcon,
	ShirtIcon,
	SpinnerIcon,
	ToggleRightIcon,
	UserIcon,
	UserPlusIcon,
	XIcon,
} from '@modrinth/assets'
import {
	AccountSwitchOverlay,
	Admonition,
	Avatar,
	Button,
	commonMessages,
	commonSettingsMessages,
	ContentInstallModal,
	ContentUpdaterModal,
	createServerInviteHandoff,
	createServerOnboardingFlow,
	CreationFlowModal,
	defineMessages,
	I18nDebugPanel,
	IconButton,
	LoadingBar,
	MarkdownBody,
	NotificationPanel,
	PopupNotificationPanel,
	provideFileDownload,
	provideIconCache,
	provideLoadingState,
	provideModalBehavior,
	provideModrinthClient,
	provideNotificationManager,
	providePageContext,
	providePopupNotificationManager,
	provideServerInviteHandoff,
	provideServerOnboardingFlow,
	provideServerPlay,
	ServerOnboardingModal,
	TeleportOverflowMenu,
	TooltipDirective,
	useDebugLogger,
	useFormatBytes,
	useHostingIntercom,
	UserRoleIcon,
	useVIntl,
} from '@modrinth/ui'
import { dismissTooltip } from '@modrinth/ui/src/providers/tooltip'
import { renderString } from '@modrinth/utils/parse'
import { useQueries, useQuery, useQueryClient } from '@tanstack/vue-query'
import { getVersion } from '@tauri-apps/api/app'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { openUrl } from '@tauri-apps/plugin-opener'
import { saveWindowState, StateFlags } from '@tauri-apps/plugin-window-state'
import { computed, defineAsyncComponent, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { RouterView, useRoute, useRouter } from 'vue-router'

import { getReusableStoredAccount } from '@/app/runtime/reusable-stored-account'
import { useAppZoom } from '@/app/runtime/use-app-zoom'
import { useRouteLoading } from '@/app/runtime/use-route-loading'
import { useSharedInstanceLockSync } from '@/app/runtime/use-shared-instance-lock-sync'
import RouteScope from '@/app/shell/RouteScope.vue'
import AppSidebar from '@/app/shell/sidebar/index.vue'
import { useSidebarSize } from '@/app/shell/sidebar/sidebar-size'
import AppTitleBar from '@/app/shell/title-bar/index.vue'
import CurseforgePendingFilesModal from '@/components/ui/curseforge/CurseforgePendingFilesModal.vue'
import { trackExternalFileDownload } from '@/components/ui/download-manager/external-file-downloads'
import ErrorModal from '@/components/ui/ErrorModal.vue'
import HostingUpdateRequired from '@/components/ui/HostingUpdateRequired.vue'
import AddServerToInstanceModal from '@/components/ui/install_flow/AddServerToInstanceModal.vue'
import UnknownPackWarningModal from '@/components/ui/install_flow/UnknownPackWarningModal.vue'
import IconEditorModal from '@/components/ui/instance_settings/InstanceIconEditorModal.vue'
import MinecraftAuthErrorModal from '@/components/ui/minecraft-auth-error-modal/MinecraftAuthErrorModal.vue'
import MinecraftRequiredModal from '@/components/ui/minecraft-required-modal/MinecraftRequiredModal.vue'
import InstallToPlayModal from '@/components/ui/modal/InstallToPlayModal.vue'
import MinecraftAccountProviderModal from '@/components/ui/modal/MinecraftAccountProviderModal.vue'
import ModpackAlreadyInstalledModal from '@/components/ui/modal/ModpackAlreadyInstalledModal.vue'
import ModrinthAccountRequiredModal from '@/components/ui/modal/ModrinthAccountRequiredModal.vue'
import UpdateToPlayModal from '@/components/ui/modal/UpdateToPlayModal.vue'
import NavButton from '@/components/ui/NavButton.vue'
import NoctrinthBackdrop from '@/components/ui/NoctrinthBackdrop.vue'
import NoctrinthSwipeNavigation from '@/components/ui/NoctrinthSwipeNavigation.vue'
import QuickInstanceSwitcher from '@/components/ui/QuickInstanceSwitcher.vue'
import SharedInstanceInviteHandler from '@/components/ui/shared-instances/shared-instance-invite-handler/index.vue'
import SplashScreen from '@/components/ui/SplashScreen.vue'
import SurveyPopup from '@/components/ui/SurveyPopup.vue'
import { useCheckDisableMouseover } from '@/composables/macCssFix.js'
import { setAccentPreset } from '@/composables/use-accent.ts'
import { useAppEvent } from '@/composables/use-app-event'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { useError } from '@/composables/use-error.js'
import { setInterfaceFont } from '@/composables/use-font.ts'
import { useInstanceMetadataRefresh } from '@/composables/use-instance-metadata-refresh'
import { useQuickInstanceLimit } from '@/composables/use-quick-instance-limit.ts'
import { isDarkTheme, useTheme } from '@/composables/use-theme.ts'
import { config } from '@/config'
import { useBrowseRoutePrefetch } from '@/features/browse/use-browse-route-prefetch'
import { useInteractiveGuide } from '@/features/guides/use-interactive-guide'
import ServerPlayHandler from '@/features/hosting/play-handler.vue'
import { prefetchHostingData } from '@/features/hosting/prefetch'
import InstanceActionModals from '@/features/instances/instance-actions/instance-action-modals.vue'
import {
	createInstanceLaunchState,
	provideInstanceLaunchState,
} from '@/features/instances/launch-state'
import {
	instanceKeys,
	instanceListQueryOptions,
	screenshotKeys,
} from '@/features/instances/queries'
import SharedInstanceLockNotice from '@/features/instances/SharedInstanceLockNotice.vue'
import { maxMemoryQueryOptions } from '@/features/java/queries'
import SharedInstanceModals from '@/features/library/shared-instances/SharedInstanceModals.vue'
import { provideMinecraftAccounts } from '@/features/minecraft-accounts/context'
import NotificationsIndicator from '@/features/notifications/NotificationsIndicator.vue'
import AppSettingsModal from '@/features/settings/app-settings-modal/index.vue'
import { provideSettingsActions } from '@/features/settings/settings-actions'
import NewUpdateModal from '@/features/updates/new-update-modal/index.vue'
import { getAccountAppearance, rememberAccountAppearance } from '@/helpers/account-appearance.ts'
import {
	hide_ads_window,
	init_ads_window,
	perform_ads_consent_action,
	release_ads_window_hold,
	should_show_ads_consent_popup,
	take_ads_window_hold,
} from '@/helpers/ads.js'
import { check_reachable } from '@/helpers/auth.js'
import { get_user, get_user_many, get_version } from '@/helpers/cache.js'
import {
	CURSEFORGE_ID_PREFIX,
	curseforgeEnabled,
	downloadCurseforgeProfile,
} from '@/helpers/curseforge'
import { applyCurseforgeSettings } from '@/helpers/curseforge-settings'
import { gameSettingsQueryOptions } from '@/helpers/game-options'
import {
	install_create_modpack_instance,
	install_get_modpack_preview,
	packLocationFromFile,
} from '@/helpers/install'
import {
	can_current_user_use_shared_instances,
	get as getInstance,
	run,
	set_global_synced_option,
} from '@/helpers/instance'
import {
	get as getCreds,
	getAll as getAllCreds,
	login,
	logout,
	removeUser,
	reportSessionValidation,
	setActive,
} from '@/helpers/mr_auth.ts'
import { detectInitialSystemLocale } from '@/helpers/noctrinth-auto-locale'
import { loadBackground } from '@/helpers/noctrinth-background'
import { browseFiltersHidden } from '@/helpers/noctrinth-browse-ui'
import {
	emitPluginEvent,
	initNoctrinthPlugins,
	installPluginById,
	invokePluginAction,
	pluginActions,
	pluginPages,
	refreshPluginThemePatches,
	runPluginHooks,
	setPluginAppContext,
	setPluginLaunchAccountProvider,
	setPluginNotificationHandler,
} from '@/helpers/noctrinth-plugins'
import { prefetchRouteChunks, startProjectHoverPrefetch } from '@/helpers/noctrinth-prefetch'
import { cacheSplashCubeChoice } from '@/helpers/noctrinth-splash-cube'
import { markThemeSettled, revealMainWindow } from '@/helpers/noctrinth-window-reveal'
import { mergeUrlQuery, parseModrinthLink } from '@/helpers/project-links.ts'
import { proxiedFetch as tauriFetch } from '@/helpers/proxy-fetch'
import {
	appSettingsKeys,
	appSettingsQueryOptions,
	get as getSettings,
	set as setSettings,
} from '@/helpers/settings.ts'
import { debugStartup, traceStartupStep } from '@/helpers/startup-debug'
import { get_opening_command, initialize_state } from '@/helpers/state'
import {
	gameOptionsSyncSourcesQueryOptions,
	globalSyncedOptionsQueryOptions,
	initializedSyncedOptionsQueryOptions,
	syncedOptionsKeys,
	syncedServersQueryOptions,
} from '@/helpers/synced-options'
import { syncedPackQueryOptions } from '@/helpers/synced-packs'
import { hasActivePride26Midas, hasMidasBadge } from '@/helpers/user-campaigns.ts'
import { get_user_preferences } from '@/helpers/user-preferences.ts'
import { parseModrinthProfileLink } from '@/helpers/users'
import {
	areUpdatesEnabled,
	enqueueUpdateForInstallation,
	getUpdateSize,
	isNetworkMetered,
	setRestartAfterPendingUpdate,
} from '@/helpers/utils.js'
import i18n, { setLocale } from '@/i18n.config'
import { createFileDownload } from '@/platform/adapters/file-download'
import { createIconCache } from '@/platform/adapters/icon-cache'
import { startJoinServer, startJoinSingleplayerWorld } from '@/platform/app-lib/worlds/commands'
import { createAppClient } from '@/platform/modrinth-client'
import { initializeStartupWindow } from '@/platform/startup-window'
import {
	appUpdateState,
	downloadAvailableAppUpdate,
	getNextAppUpdatePopupTime,
	installAvailableAppUpdate,
	markAppUpdateActionable,
	markAppUpdatePopupShown,
	openAppUpdateChangelog,
	setAppUpdateActions,
} from '@/providers/app-update.ts'
import { createContentInstall, provideContentInstall } from '@/providers/content-install'
import {
	provideAppUpdateDownloadProgress,
	subscribeToDownloadProgress,
} from '@/providers/download-progress.ts'
import { createServerInstall, provideServerInstall } from '@/providers/server-install'
import { setupProviders } from '@/providers/setup'
import { setupAppEventsProvider } from '@/providers/setup/app-events'
import { setupAuthProvider } from '@/providers/setup/auth'
import { setupAppUserPreferencesProvider } from '@/providers/setup/user-preferences.ts'
import { createBreadcrumbManager, provideBreadcrumbManager } from '@/shared/breadcrumbs'
import { appMessages } from '@/utils/app-messages'

import { AppNotificationManager } from './providers/app-notifications'
import { AppPopupNotificationManager } from './providers/app-popup-notifications'

const NoctrinthCrashModal = defineAsyncComponent(
	() => import('@/components/ui/NoctrinthCrashModal.vue'),
)
const NoctrinthPluginModal = defineAsyncComponent(
	() => import('@/components/ui/NoctrinthPluginModal.vue'),
)
const NoctrinthPluginPanel = defineAsyncComponent(
	() => import('@/components/ui/NoctrinthPluginPanel.vue'),
)
const QuickSearchPalette = defineAsyncComponent(
	() => import('@/components/ui/quick-search/QuickSearchPalette.vue'),
)
const GuideHubModal = defineAsyncComponent(() => import('@/features/guides/GuideHubModal.vue'))
const GuideSpotlightOverlay = defineAsyncComponent(
	() => import('@/features/guides/GuideSpotlightOverlay.vue'),
)
const WinterSnow = defineAsyncComponent(() => import('@/features/settings/display/WinterSnow.vue'))

debugStartup('App setup entered')
const appSettings = useAppSettings()
const appTheme = useTheme()
const quickInstances = useQuickInstanceLimit()
const router = useRouter()
const route = useRoute()
const { channel: appEventChannel, events: appEvents } = setupAppEventsProvider()
useInstanceMetadataRefresh(appEvents)
const breadcrumbManager = createBreadcrumbManager()
provideBreadcrumbManager(breadcrumbManager)
let fullscreenAdsWindowHold = false

async function handleFullscreenChange() {
	const fullscreen = document.fullscreenElement !== null
	if (fullscreen === fullscreenAdsWindowHold) return

	fullscreenAdsWindowHold = fullscreen
	try {
		if (fullscreen) {
			await take_ads_window_hold()
		} else {
			await release_ads_window_hold()
		}
	} catch (error) {
		fullscreenAdsWindowHold = !fullscreen
		handleError(error)
	}
}

const APP_LEFT_NAV_WIDTH = '4rem'
const INTERCOM_BUBBLE_DEFAULT_PADDING = 20
const credentials = ref()
const storedModrinthAccounts = ref([])
let credentialsRefreshId = 0
let startupCredentialsChecked = false
const sidebarToggled = ref(true)
watch(
	() => appSettings.toggleSidebar,
	(toggleSidebar) => {
		sidebarToggled.value = !toggleSidebar
	},
)
const isBrowseRoute = computed(() => route.path.startsWith('/browse'))
const sidebarPluginActions = computed(() => pluginActions.value.filter((a) => a.slot === 'sidebar'))
const forceSidebar = computed(
	() =>
		route.path.startsWith('/project') ||
		// Noctrinth's own: a CurseForge project's page has the same sidebar.
		route.path.startsWith('/curseforge') ||
		route.path.startsWith('/user') ||
		route.name === 'Collection' ||
		route.name === 'Organization',
)
const sidebarVisible = computed(() =>
	isBrowseRoute.value ? !browseFiltersHidden.value : sidebarToggled.value || forceSidebar.value,
)
const showSidebarToggle = computed(
	() => isBrowseRoute.value || (!forceSidebar.value && appSettings.toggleSidebar),
)
const effectiveSidebarToggled = computed(() =>
	isBrowseRoute.value ? !browseFiltersHidden.value : sidebarToggled.value,
)
function handleToggleSidebar() {
	if (isBrowseRoute.value) {
		browseFiltersHidden.value = !browseFiltersHidden.value
	} else {
		sidebarToggled.value = !sidebarToggled.value
	}
}
const hostingRouteActive = computed(() => route.path.startsWith('/hosting'))
const hostingUpdateRequired = computed(
	() =>
		hostingRouteActive.value &&
		!!appUpdateState.availableUpdate.value &&
		appUpdateState.updatesEnabled.value,
)
const hostingIntercomIdentityKey = computed(() => {
	const rawServerId = route.params.id
	const serverId = Array.isArray(rawServerId) ? rawServerId[0] : rawServerId
	const userId = credentials.value?.user_id ?? credentials.value?.user?.id ?? 'anonymous'
	return `${userId}:${serverId ?? 'hosting'}`
})
const hostingIntercom = useHostingIntercom({
	enabled: computed(
		() => hostingRouteActive.value && !hostingUpdateRequired.value && !!credentials.value?.session,
	),
	appId: 'ykeritl9',
	fetchToken: fetchIntercomToken,
	identityKey: hostingIntercomIdentityKey,
	horizontalPadding: computed(() =>
		sidebarVisible.value
			? sidebarWidth.value + INTERCOM_BUBBLE_DEFAULT_PADDING
			: INTERCOM_BUBBLE_DEFAULT_PADDING,
	),
})

const notificationManager = new AppNotificationManager()
provideNotificationManager(notificationManager)
const { handleError, addNotification } = notificationManager
useAppZoom(handleError)

useAppEvent(
	'warning',
	(event) =>
		addNotification({
			title: formatMessage(messages.warning),
			text: event.message,
			type: 'warning',
		}),
	appEvents,
)

const popupNotificationManager = new AppPopupNotificationManager()
providePopupNotificationManager(popupNotificationManager)
const { addPopupNotification } = popupNotificationManager
let adsConsentPopupId = null
useAppEvent('ads_consent_required', handleAdsConsentRequired, appEvents)

const tauriApiClient = createAppClient()
provideModrinthClient(tauriApiClient)
useBrowseRoutePrefetch(tauriApiClient)
provideServerOnboardingFlow(createServerOnboardingFlow())
provideServerInviteHandoff(createServerInviteHandoff())
provideFileDownload(createFileDownload(tauriApiClient, trackExternalFileDownload))
const iconCache = createIconCache()
provideIconCache(iconCache)
provideInstanceLaunchState(createInstanceLaunchState())
const serverPlayHandler = ref()
const serverPlay = {
	async play(target) {
		if (!serverPlayHandler.value) throw new Error('Server play handler is not ready.')
		await serverPlayHandler.value.play(target)
	},
}
provideServerPlay(serverPlay)
const { data: authenticatedModrinthUser } = useQuery({
	queryKey: computed(() => ['authenticated-user', 'campaigns', credentials.value?.user?.id]),
	queryFn: () => tauriApiClient.labrinth.users_v3.getAuthenticated(),
	enabled: () => !!credentials.value?.session,
	retry: false,
})
useQuery({
	queryKey: computed(() => instanceKeys.sharedEligibility(credentials.value?.user?.id)),
	queryFn: can_current_user_use_shared_instances,
	enabled: () => !!credentials.value?.session && !!credentials.value?.user?.id,
	retry: false,
	staleTime: Infinity,
	refetchOnMount: false,
	refetchOnWindowFocus: false,
	refetchOnReconnect: false,
})
const hasPlus = computed(
	() =>
		!!credentials.value?.user &&
		(hasMidasBadge(credentials.value.user) ||
			hasActivePride26Midas(authenticatedModrinthUser.value?.campaigns?.pride_26)),
)
// Noctrinth does not serve Modrinth's ads. Upstream's gating is kept intact
// behind this flag so the sync stays a one-line diff — flip it to re-enable
// the ad window, the consent popup and the Modrinth+ upsell.
const ADS_ENABLED = false
const { width: sidebarWidth, animatedWidth: animatedSidebarWidth } = useSidebarSize(hasPlus)
const sidebarWidthPx = computed(() => `${animatedSidebarWidth.value}px`)
const offline = ref(!navigator.onLine)
function handleWindowOffline() {
	offline.value = true
}
function handleWindowOnline() {
	offline.value = false
}
window.addEventListener('offline', handleWindowOffline)
window.addEventListener('online', handleWindowOnline)

const showAd = computed(
	() =>
		ADS_ENABLED &&
		sidebarVisible.value &&
		!hasPlus.value &&
		credentials.value !== undefined &&
		!offline.value,
)
const adConsentAvailable = computed(
	() => ADS_ENABLED && credentials.value !== undefined && !hasPlus.value,
)
providePageContext({
	hierarchicalSidebarAvailable: ref(true),
	showAds: showAd,
	adConsentAvailable,
	floatingActionBarOffsets: {
		left: ref(APP_LEFT_NAV_WIDTH),
		right: computed(() => (sidebarVisible.value ? sidebarWidthPx.value : '0px')),
	},
	intercomBubble: hostingIntercom.intercomBubble,
	featureFlags: {
		serverRamAsBytesAlwaysOn: computed(() =>
			appSettings.getFeatureFlag('server_ram_as_bytes_always_on'),
		),
	},
	openExternalUrl: (url) => void openUrl(url),
})
provideModalBehavior({
	noblur: computed(() => !appTheme.advancedRendering),
	onShow: () => {
		// A dialog covers whatever was hovered without the pointer moving, so the
		// tooltip that was up never hears it left — and the settings cog's stayed
		// on screen for the rest of the session, with nothing left to hide it.
		dismissTooltip()
		take_ads_window_hold()
	},
	onHide: () => {
		dismissTooltip()
		release_ads_window_hold()
	},
})

const creationIconEditorModal = ref(null)
const creationGeneratedIcon = ref(null)
const creationIconTarget = ref('creation-flow')

const {
	installationModal,
	unknownPackWarningModal,
	fetchExistingInstanceNames,
	customInstanceActions,
	handleCreate,
	handleBrowseModpacks,
	searchProjects,
	getLoaderManifest,
	setModpackAlreadyInstalledModal,
	handleModpackDuplicateCreateAnyway,
	handleModpackDuplicateGoToInstance,
	onboardingChecklist,
	tags,
} = setupProviders(
	tauriApiClient,
	notificationManager,
	popupNotificationManager,
	appEvents,
	(iconPath) =>
		creationGeneratedIcon.value?.path === iconPath ? creationGeneratedIcon.value.config : null,
)

async function randomizeCreationIcon() {
	const generated = await creationIconEditorModal.value?.randomizeAndSave()
	if (!generated) return null

	creationGeneratedIcon.value = { path: generated.iconPath, config: generated.config }
	return {
		path: generated.iconPath,
		previewUrl: convertFileSrc(generated.iconPath),
	}
}

function customizeCreationIcon() {
	creationIconTarget.value = 'creation-flow'
	creationIconEditorModal.value?.show()
}

function customizeContentInstallIcon() {
	creationIconTarget.value = 'content-install'
	creationIconEditorModal.value?.show()
}

function onCreationIconSaved(iconPath, config) {
	creationGeneratedIcon.value = { path: iconPath, config }
	if (creationIconTarget.value === 'content-install') {
		modInstallModal.value?.setIcon(iconPath, convertFileSrc(iconPath))
		return
	}

	const context = installationModal.value?.ctx
	if (!context) return

	context.instanceIcon.value = null
	context.instanceIconUrl.value = convertFileSrc(iconPath)
	context.instanceIconPath.value = iconPath
}

const displayedServerInviteNotifications = new Set()
const serverInvitePopupNotificationIds = new Set()
let liveNotificationGeneration = 0
let liveNotificationsEnabled = true

watch(
	() => appTheme.advancedRendering,
	(enabled) => {
		const root = document.documentElement
		root.classList.toggle('disable-advanced-rendering', !enabled)
		root.classList.toggle('modrinth-parent__no-modal-blurs', !enabled)
	},
	{ immediate: true },
)

let linuxUpdateCheckInterval = null
let updateCheckTimeout = null
const os = ref('')
const isDevEnvironment = ref(false)

const stateInitialized = ref(false)
const globalSyncedOptionsQuery = useQuery({
	...globalSyncedOptionsQueryOptions(),
	enabled: computed(() => stateInitialized.value),
})
useQueries({
	queries: computed(() =>
		[
			appSettingsQueryOptions(),
			instanceListQueryOptions(),
			maxMemoryQueryOptions(),
			gameSettingsQueryOptions(),
			initializedSyncedOptionsQueryOptions(),
			gameOptionsSyncSourcesQueryOptions(),
			syncedServersQueryOptions(),
			syncedPackQueryOptions('resourcepack'),
			syncedPackQueryOptions('datapack'),
		].map((options) => ({
			...options,
			enabled: stateInitialized.value && options.enabled !== false,
		})),
	),
})

const criticalErrorMessage = ref()

const isMaximized = ref(false)
const isFullscreen = ref(false)
const splashRevealing = ref(false)

function onSplashDismissed() {
	splashRevealing.value = false
	if (!document.documentElement.classList.contains('os-linux')) prefetchRouteChunks(router)
}

watch([os, isFullscreen], ([osName, fullscreen]) => {
	document.documentElement.classList.toggle('mac-traffic-lights', osName === 'macos' && !fullscreen)
})

const sidebar = ref(null)
const minecraftAccounts = computed(() => sidebar.value?.minecraftAccounts ?? null)

// What the banner warns about is signing in and playing with a Microsoft
// account. With an Ely.by or offline account selected nothing rides on it, so
// it is not asked every thirty seconds and not shown.
const microsoftAccountSelected = computed(() => {
	const selected = minecraftAccounts.value?.selectedAccount
	return !selected || !('auth_provider' in selected)
})

const authUnreachableDebug = useDebugLogger('AuthReachableChecker')
const authServerQuery = useQuery({
	queryKey: ['authServerReachability'],
	queryFn: async () => {
		await check_reachable()
		authUnreachableDebug('Auth servers are reachable')
		return true
	},
	// Every five minutes while it answers, every thirty seconds once it does
	// not, so the banner leaves soon after the servers come back.
	refetchInterval: (query) => (query.state.status === 'error' ? 30 * 1000 : 5 * 60 * 1000),
	// One dropped request is not an outage.
	retry: 1,
	retryDelay: 3000,
	refetchOnWindowFocus: false,
	enabled: microsoftAccountSelected,
})

const authUnreachableDismissed = ref(false)
watch(
	() => authServerQuery.isError.value,
	(isError) => {
		if (!isError) authUnreachableDismissed.value = false
	},
)

watch(
	() => authServerQuery.error.value,
	(error) => {
		if (error) console.warn('Failed to reach auth servers', error)
	},
)

const authUnreachable = computed(
	() =>
		microsoftAccountSelected.value &&
		authServerQuery.isError.value &&
		!authServerQuery.isLoading.value &&
		!authUnreachableDismissed.value,
)

let unlistenEditMenu
let stopProjectHoverPrefetch

function handleEditMenuAction(action) {
	const event = new CustomEvent(`edit-menu:${action}`, { cancelable: true })
	if (document.dispatchEvent(event)) document.execCommand(action)
}

onMounted(async () => {
	try {
		const listeners = await Promise.all([
			listen('edit-menu://undo', () => handleEditMenuAction('undo')),
			listen('edit-menu://redo', () => handleEditMenuAction('redo')),
		])
		unlistenEditMenu = () => listeners.forEach((unlisten) => unlisten())
	} catch (error) {
		handleError(error)
	}

	await useCheckDisableMouseover()
	// Upstream now delivers consent prompts through `useAppEvent`, so the manual
	// listener this fork used is gone; the fork's ads-off gate stays.
	if (ADS_ENABLED) {
		try {
			handleAdsConsentRequired(await should_show_ads_consent_popup())
		} catch (error) {
			handleError(error)
		}
	}

	document.querySelector('body').addEventListener('click', handleClick)
	document.querySelector('body').addEventListener('auxclick', handleAuxClick)
	document.querySelector('body').addEventListener('contextmenu', handleContextMenu)
	document.addEventListener('fullscreenchange', handleFullscreenChange)

	checkUpdates()
})

onUnmounted(async () => {
	window.removeEventListener('offline', handleWindowOffline)
	window.removeEventListener('online', handleWindowOnline)
	if (linuxUpdateCheckInterval) {
		clearInterval(linuxUpdateCheckInterval)
		linuxUpdateCheckInterval = null
	}
	if (updateCheckTimeout) {
		clearTimeout(updateCheckTimeout)
		updateCheckTimeout = null
	}
	document.querySelector('body').removeEventListener('click', handleClick)
	document.querySelector('body').removeEventListener('auxclick', handleAuxClick)
	document.querySelector('body').removeEventListener('contextmenu', handleContextMenu)
	document.removeEventListener('fullscreenchange', handleFullscreenChange)
	unlistenEditMenu?.()
	stopProjectHoverPrefetch?.()
	clearDelayedUpdatePopup()

	if (fullscreenAdsWindowHold) {
		fullscreenAdsWindowHold = false
		await release_ads_window_hold().catch(handleError)
	}
	await unlistenUpdateDownload?.()
})

const { formatMessage } = useVIntl()
const formatBytes = useFormatBytes()

const messages = defineMessages({
	warning: { id: 'app.notification.warning', defaultMessage: 'Warning' },
	updateDownloadMissingVersion: {
		id: 'app.update.download-error.missing-version',
		defaultMessage: 'Failed to download update: no version available',
	},
	updateInstalledToastTitle: {
		id: 'app.update.complete-toast.title',
		defaultMessage: 'Version {version} was successfully installed!',
	},
	updateInstalledToastText: {
		id: 'app.update.complete-toast.text',
		defaultMessage: 'Click here to view the changelog.',
	},
	authUnreachableHeader: {
		id: 'app.auth-servers.unreachable.header',
		defaultMessage: 'Cannot reach authentication servers',
	},
	authUnreachableBody: {
		id: 'app.auth-servers.unreachable.body',
		defaultMessage:
			'Minecraft authentication servers may be down right now. Check your internet connection and try again later.',
	},
	authUnreachableScope: {
		id: 'noctrinth.auth-servers.unreachable.scope',
		defaultMessage:
			'Signing in and playing with a Microsoft account may fail until then. Offline and Ely.by accounts are not affected.',
	},
	authUnreachableRetry: {
		id: 'noctrinth.auth-servers.unreachable.retry',
		defaultMessage: 'Check again',
	},
	adsConsentTitle: {
		id: 'app.ads-consent.title',
		defaultMessage: 'Your privacy and how ads support Modrinth',
	},
	adsConsentBody: {
		id: 'app.ads-consent.body',
		defaultMessage:
			'Ads make Modrinth possible and fund creator payouts. Our partners may store or access cookies in the app to personalize ads and measure performance.',
	},
	adsConsentManage: {
		id: 'app.ads-consent.manage',
		defaultMessage: 'Manage preferences',
	},
	adsConsentReject: {
		id: 'app.ads-consent.reject',
		defaultMessage: 'Reject all',
	},
	adsConsentAccept: {
		id: 'app.ads-consent.accept',
		defaultMessage: 'Accept all',
	},
	home: {
		id: 'app.nav.home',
		defaultMessage: 'Home',
	},
	modrinthHosting: {
		id: 'app.nav.modrinth-hosting',
		defaultMessage: 'Modrinth Hosting',
	},
	screenshots: {
		id: 'app.nav.screenshots',
		defaultMessage: 'Screenshots',
	},
	createNewInstance: {
		id: 'app.nav.create-new-instance',
		defaultMessage: 'Create new instance',
	},
	modrinthAccount: {
		id: 'app.nav.modrinth-account',
		defaultMessage: 'Modrinth account',
	},
	viewProfile: {
		id: 'app.nav.view-profile',
		defaultMessage: 'View profile',
	},
	addFriend: {
		id: 'friends.action.add-friend',
		defaultMessage: 'Add a friend',
	},
	signInToModrinthAccount: {
		id: 'app.nav.sign-in-to-modrinth-account',
		defaultMessage: 'Sign into Modrinth',
	},
	loadingProfile: {
		id: 'app.nav.loading-profile',
		defaultMessage: 'Loading profile...',
	},
	addAccount: {
		id: 'app.nav.add-account',
		defaultMessage: 'Add account',
	},
	removeAccount: {
		id: 'app.nav.remove-account',
		defaultMessage: 'Remove account',
	},
	restarting: {
		id: 'app.restarting',
		defaultMessage: 'Restarting...',
	},
	upgradeToModrinthPlus: {
		id: 'app.nav.upgrade-to-modrinth-plus',
		defaultMessage: 'Upgrade to Modrinth+',
	},
})

function handleAdsConsentRequired(required) {
	if (!required) {
		if (adsConsentPopupId !== null) {
			popupNotificationManager.removeNotification(adsConsentPopupId)
			adsConsentPopupId = null
		}
		return
	}

	if (
		adsConsentPopupId !== null &&
		popupNotificationManager.getNotifications().some((item) => item.id === adsConsentPopupId)
	) {
		return
	}

	const notification = addPopupNotification({
		contentType: 'standard',
		title: formatMessage(messages.adsConsentTitle),
		text: formatMessage(messages.adsConsentBody),
		type: 'info',
		hideIcon: true,
		autoCloseMs: null,
		dismissible: false,
		buttons: [
			{
				label: formatMessage(messages.adsConsentManage),
				action: () => perform_ads_consent_action('manage').catch(handleError),
				color: 'standard',
				keepOpen: true,
			},
			{
				label: formatMessage(messages.adsConsentReject),
				action: () => perform_ads_consent_action('reject').catch(handleError),
				color: 'brand',
				keepOpen: true,
			},
			{
				label: formatMessage(messages.adsConsentAccept),
				action: () => perform_ads_consent_action('accept').catch(handleError),
				color: 'brand',
				keepOpen: true,
			},
		],
	})

	adsConsentPopupId = notification.id
}

async function setupApp() {
	const startupCredentials = traceStartupStep('Refresh startup credentials', fetchCredentials)
	tags.initialize()
	await traceStartupStep('Initialize onboarding checklist', () => onboardingChecklist.initialize())

	const {
		native_decorations,
		theme,
		locale,
		hide_nametag_skins_page,
		advanced_rendering,
		app_zoom,
		toggle_sidebar,
		sync_theme_across_devices,
		sync_behavior_across_devices,
		sync_features_across_devices,
		show_files_tab_in_instances,
		show_worlds_tab_in_instances,
		show_screenshots_tab_in_instances,
		show_skin_selector_in_sidebar,
		refocus_on_game_close,
		compact_instance_cards,
		show_play_time,
		warn_on_unknown_modpacks,
		skip_non_essential_warnings,
		show_jump_in,
		always_show_copy_details,
		hide_installed_modpacks,
		advanced_filters_collapsed,
		dismissed_photosensitivity_filter_warning,
		friends_active_collapsed,
		friends_online_collapsed,
		friends_offline_collapsed,
		friends_pending_collapsed,
		friends_requests_collapsed,
		developer_mode,
		feature_flags,
		pending_update_toast_for_version,
		accent_preset,
		accent_tint_background,
		interface_font,
		splash_cube,
		background_blur,
		background_dim,
	} = await traceStartupStep('Read startup settings', getSettings)

	// Before anything else that waits: the window opens once the splash is in
	// these colours, rather than in whatever the last session left cached.
	appTheme.preferred = theme
	setAccentPreset(accent_preset, accent_tint_background)
	setInterfaceFont(interface_font)
	markThemeSettled()
	cacheSplashCubeChoice(splash_cube)
	loadBackground(background_blur, background_dim).catch((error) =>
		console.warn('Failed to load the background picture:', error),
	)

	// Initialize locale from saved settings (or auto-detect on first launch)
	const detectedLocale = detectInitialSystemLocale(locale)
	const effectiveLocale = detectedLocale ?? locale
	if (detectedLocale) {
		getSettings()
			.then((settings) => {
				settings.locale = detectedLocale
				return setSettings(settings)
			})
			.catch((error) => console.warn('Failed to persist detected locale:', error))
	}
	const [windowState] = await Promise.all([
		traceStartupStep('Initialize startup window', () =>
			initializeStartupWindow(native_decorations),
		),
		effectiveLocale && traceStartupStep('Apply startup locale', () => setLocale(effectiveLocale)),
	])

	appSettings.appZoom = app_zoom
	Object.assign(appSettings.featureFlags, feature_flags)
	const { osType, version } = windowState
	isMaximized.value = windowState.maximized
	isFullscreen.value = windowState.fullscreen
	os.value = osType
	isDevEnvironment.value = windowState.dev
	document.documentElement.classList.add(osType === 'macos' ? 'mac' : 'windows')
	appSettings.nativeDecorations = native_decorations

	appTheme.advancedRendering = advanced_rendering
	appTheme.syncAcrossDevices = sync_theme_across_devices
	appSettings.syncBehaviorAcrossDevices = sync_behavior_across_devices
	appSettings.syncFeaturesAcrossDevices = sync_features_across_devices
	appSettings.hideNametagSkinsPage = hide_nametag_skins_page
	appSettings.toggleSidebar = toggle_sidebar
	appSettings.showFilesTabInInstances = show_files_tab_in_instances
	appSettings.showWorldsTabInInstances = show_worlds_tab_in_instances
	appSettings.showScreenshotsTabInInstances = show_screenshots_tab_in_instances
	appSettings.showSkinSelectorInSidebar = show_skin_selector_in_sidebar
	appSettings.refocusOnGameClose = refocus_on_game_close
	appSettings.compactInstanceCards = compact_instance_cards
	appSettings.showPlayTime = show_play_time
	appSettings.warnOnUnknownModpacks = warn_on_unknown_modpacks
	appSettings.skipNonEssentialWarnings = skip_non_essential_warnings
	appSettings.showJumpIn = show_jump_in
	appSettings.alwaysShowCopyDetails = always_show_copy_details
	appSettings.hideInstalledModpacks = hide_installed_modpacks
	appSettings.advancedFiltersCollapsed = advanced_filters_collapsed
	appSettings.dismissedPhotosensitivityFilterWarning = dismissed_photosensitivity_filter_warning
	appSettings.friendsActiveCollapsed = friends_active_collapsed
	appSettings.friendsOnlineCollapsed = friends_online_collapsed
	appSettings.friendsOfflineCollapsed = friends_offline_collapsed
	appSettings.friendsPendingCollapsed = friends_pending_collapsed
	appSettings.friendsRequestsCollapsed = friends_requests_collapsed
	appSettings.devMode = developer_mode
	await startupCredentials
	stateInitialized.value = true
	debugStartup('App state initialized')
	await traceStartupStep('Render initialized app', nextTick)
	await newUpdateModal.value?.notifyForVersion(version, pending_update_toast_for_version)

	await traceStartupStep('Register window resize listener', () =>
		getCurrentWindow().onResized(async () => {
			isMaximized.value = await getCurrentWindow().isMaximized()
			isFullscreen.value = await getCurrentWindow().isFullscreen()
		}),
	)

	const initPluginsAndPrefetch = () => {
		setPluginAppContext({ router, queryClient })
		setPluginNotificationHandler(addNotification)
		setPluginLaunchAccountProvider(() => {
			const account = minecraftAccounts.value?.selectedAccount
			if (!account) return undefined
			return 'auth_provider' in account ? account.auth_provider : 'microsoft'
		})
		void initNoctrinthPlugins().then(() => refreshPluginThemePatches(route.path))
		router.afterEach((to, from) => {
			void refreshPluginThemePatches(to.path)
			void runPluginHooks('onNavigate', {
				path: to.path,
				fullPath: to.fullPath,
				from: from.fullPath,
			})
		})
		if (osType === 'linux') return

		const loaders = [
			() => import('@/features/browse/pages/BrowsePage.vue'),
			() => import('@/pages/instance/layout.vue'),
			() => import('@/features/instances/pages/ContentPage.vue'),
			() => import('@/pages/project/Index.vue'),
			() => import('@/pages/curseforge/Index.vue'),
			() => import('@/pages/Skins.vue'),
			() => import('@/pages/Screenshots.vue'),
		]
		for (const load of loaders) {
			void load().catch(() => {})
		}
	}
	if (typeof requestIdleCallback === 'function') {
		requestIdleCallback(initPluginsAndPrefetch, { timeout: 1500 })
	} else {
		setTimeout(initPluginsAndPrefetch, 400)
	}

	fetch(`https://api.modrinth.com/appCriticalAnnouncement.json?version=${version}`)
		.then((response) => response.json())
		.then((res) => {
			if (res && res.header && res.body) {
				criticalErrorMessage.value = res
			}
		})
		.catch(() => {
			console.log(
				`No critical announcement found at https://api.modrinth.com/appCriticalAnnouncement.json?version=${version}`,
			)
		})

	traceStartupStep('Read opening command', get_opening_command).then(handleCommand)

	if (pending_update_toast_for_version !== null) {
		const settings = await traceStartupStep(
			'Read settings to clear update notification',
			getSettings,
		)
		settings.pending_update_toast_for_version = null
		await traceStartupStep('Clear update notification', () => setSettings(settings))
	}
}

const stateFailed = ref(false)
const {
	loading,
	canNavigateBack,
	canNavigateForward,
	onboardingPageReady,
	onSuspensePending,
	onSuspenseResolve,
} = useRouteLoading({ stateInitialized, stateFailed })
useSharedInstanceLockSync()
provideLoadingState(loading)

traceStartupStep('Initialize backend state', () => initialize_state(appEventChannel))
	.then(() => {
		// Noctrinth's own: the CurseForge key lives in the frontend bundle, and
		// the backend needs it to name installed CurseForge content. Nothing
		// waits on it — a listing drawn before it lands simply has filenames in
		// it, and redraws with names once the answers are cached.
		void traceStartupStep('Register CurseForge key', applyCurseforgeSettings).catch((err) =>
			console.warn('Could not register the CurseForge key', err),
		)
		traceStartupStep('Initialize frontend state', setupApp).catch((err) => {
			stateFailed.value = true
			console.error(err)
			error.showError(err, null, false, 'state_init')
		})
	})
	.catch((err) => {
		stateFailed.value = true
		console.error('Failed to initialize app', err)
		error.showError(err, null, false, 'state_init')
	})

const handleClose = async () => {
	await saveWindowState(StateFlags.ALL)
	await getCurrentWindow().close()
}

const queryClient = useQueryClient()

watch(
	() => stateInitialized.value && credentials.value?.session,
	(session) => {
		if (!session) return

		void prefetchHostingData(
			queryClient,
			tauriApiClient,
			iconCache,
			() => credentials.value?.session === session,
		)
	},
)

const error = useError()
const errorModal = ref()
const minecraftAuthErrorModal = ref()
const minecraftRequiredModal = ref()

const contentInstall = createContentInstall({
	router,
	handleError,
	appEvents,
	warn: (title, text) => addNotification({ title, text, type: 'warning' }),
})
provideContentInstall(contentInstall)
const {
	instances: contentInstallInstances,
	loaders: contentInstallAllLoaders,
	compatibleLoaders: contentInstallLoaders,
	gameVersions: contentInstallGameVersions,
	loading: contentInstallLoading,
	defaultTab: contentInstallDefaultTab,
	preferredLoader: contentInstallPreferredLoader,
	preferredGameVersion: contentInstallPreferredGameVersion,
	releaseGameVersions: contentInstallReleaseGameVersions,
	projectInfo: contentInstallProjectInfo,
	handleInstallToInstance,
	handleCreateAndInstall,
	prepareNewInstance,
	handleNavigate: handleContentInstallNavigate,
	handleCancel: handleContentInstallCancel,
	setContentInstallModal,
	setModpackAlreadyInstalledModal: setContentInstallModpackAlreadyInstalledModal,
	handleModpackDuplicateCreateAnyway: handleContentInstallModpackDuplicateCreateAnyway,
	handleModpackDuplicateGoToInstance: handleContentInstallModpackDuplicateGoToInstance,
	setIncompatibilityWarningModal: setContentIncompatibilityWarningModal,
	incompatibilityWarningMode: contentInstallIncompatibilityWarningMode,
	incompatibilityWarningVersions: contentInstallIncompatibilityWarningVersions,
	incompatibilityWarningCurrentGameVersion: contentInstallIncompatibilityWarningCurrentGameVersion,
	incompatibilityWarningCurrentLoader: contentInstallIncompatibilityWarningCurrentLoader,
	incompatibilityWarningProjectType: contentInstallIncompatibilityWarningProjectType,
	incompatibilityWarningProjectIconUrl: contentInstallIncompatibilityWarningProjectIconUrl,
	incompatibilityWarningProjectName: contentInstallIncompatibilityWarningProjectName,
	incompatibilityWarningMessage: contentInstallIncompatibilityWarningMessage,
	incompatibilityWarningInstalling: contentInstallIncompatibilityWarningInstalling,
	handleIncompatibilityWarningInstall: handleContentInstallIncompatibilityWarningInstall,
	handleIncompatibilityWarningCancel: handleContentInstallIncompatibilityWarningCancel,
} = contentInstall

async function prepareCreationProjectInstall(projectId, projectType) {
	if (projectType === 'modpack') {
		await contentInstall.install(
			projectId,
			null,
			null,
			'CreationModalProject',
			undefined,
			(instanceId) => void router.push(`/instance/${encodeURIComponent(instanceId)}`),
		)
		return null
	}

	await prepareNewInstance(projectId)
	const info = contentInstallProjectInfo.value
	if (!info) throw new Error(`Project information is unavailable: '${projectId}'`)

	return {
		projectId,
		title: info.title,
		iconUrl: info.iconUrl,
		link: info.link,
		owner: info.owner,
		compatibleLoaders: [...contentInstallLoaders.value],
		gameVersions: [...contentInstallGameVersions.value],
		releaseGameVersions: new Set(contentInstallReleaseGameVersions.value),
	}
}

const serverInstall = createServerInstall({
	router,
	handleError,
	popupNotificationManager,
	appEvents,
})
provideServerInstall(serverInstall)
const {
	setInstallToPlayModal: setServerInstallToPlayModal,
	setUpdateToPlayModal: setServerUpdateToPlayModal,
	setAddServerToInstanceModal: setServerAddServerToInstanceModal,
	playServerProject,
} = serverInstall

const modInstallModal = ref()
const curseforgePendingModal = ref()
const modpackAlreadyInstalledModal = ref()
const contentInstallModpackAlreadyInstalledModal = ref()
const addServerToInstanceModal = ref()
const incompatibilityWarningModal = ref()
const installToPlayModal = ref()
const sharedInstanceInviteHandler = ref()
const sharedInstanceLockNotice = ref()
const updateToPlayModal = ref()

const modrinthLoginModal = ref()
const appSettingsModal = ref()
const newUpdateModal = ref()

const settingsActions = provideSettingsActions({
	openSettings: () => appSettingsModal.value?.show(),
	openProfile: () => appSettingsModal.value?.showProfile(),
	openFeatureFlags: () => appSettingsModal.value?.showFeatureFlags(),
	openSyncedOptions: () => appSettingsModal.value?.showSyncedOptions(),
	openInstanceDefaults: (tab) => appSettingsModal.value?.showInstanceDefaults(tab),
	openSettingsTab: (id, anchor) => appSettingsModal.value?.showTab(id, anchor),
	settingsTabs: () => appSettingsModal.value?.searchTabs ?? [],
})

watch(incompatibilityWarningModal, (modal) => {
	if (modal) {
		setContentIncompatibilityWarningModal(modal)
	}
})

const authProvider = setupAuthProvider(credentials, async (_redirectPath, flow, options) => {
	if (options?.showModal === false) {
		await signIn(flow)
	} else {
		await requestSignIn(flow)
	}
})

const userPreferences = setupAppUserPreferencesProvider(authProvider, notificationManager)
let userPreferencesSync = Promise.resolve()

watch(
	[userPreferences.preferences, stateInitialized],
	([preferences, initialized]) => {
		if (!preferences || !initialized) return

		userPreferencesSync = userPreferencesSync
			.then(async () => {
				const settings = await getSettings()
				const selectedTheme = preferences.appearance.auto ? 'system' : preferences.appearance.theme
				const userId = credentials.value?.user_id ?? credentials.value?.user?.id
				if (userId) {
					rememberAccountAppearance(userId, preferences.appearance)
				}
				if (appTheme.canSyncAccountTheme && isDarkTheme(preferences.appearance.theme)) {
					appTheme.preferredDark = preferences.appearance.theme
				}
				const locale = preferences.localization.locale
				const behavior = preferences.behavior
				let settingsChanged = false

				if (appTheme.canSyncAccountTheme && appTheme.preferred !== selectedTheme) {
					appTheme.preferred = selectedTheme
				}
				if (i18n.global.locale.value !== locale) {
					await setLocale(locale)
				}

				if (appTheme.canSyncAccountTheme && settings.theme !== selectedTheme) {
					settings.theme = selectedTheme
					settingsChanged = true
				}
				if (settings.locale !== locale) {
					settings.locale = locale
					settingsChanged = true
				}

				if (behavior && appSettings.syncBehaviorAcrossDevices) {
					const behaviorSettings = {
						refocus_on_game_close: 'refocusOnGameClose',
						compact_instance_cards: 'compactInstanceCards',
						show_play_time: 'showPlayTime',
						warn_on_unknown_modpacks: 'warnOnUnknownModpacks',
						skip_non_essential_warnings: 'skipNonEssentialWarnings',
					}
					for (const [key, stateKey] of Object.entries(behaviorSettings)) {
						const value = behavior[key] ?? settings[key]
						appSettings[stateKey] = value
						if (settings[key] !== value) {
							settings[key] = value
							settingsChanged = true
						}
					}

					appSettings.toggleSidebar = behavior.hide_right_sidebar
					appSettings.hideNametagSkinsPage = behavior.hide_nametag

					if (settings.hide_on_process_start !== behavior.minimize_app) {
						settings.hide_on_process_start = behavior.minimize_app
						settingsChanged = true
					}
					if (settings.toggle_sidebar !== behavior.hide_right_sidebar) {
						settings.toggle_sidebar = behavior.hide_right_sidebar
						settingsChanged = true
					}
					if (settings.hide_nametag_skins_page !== behavior.hide_nametag) {
						settings.hide_nametag_skins_page = behavior.hide_nametag
						settingsChanged = true
					}
				}

				if (behavior && appSettings.syncFeaturesAcrossDevices) {
					const featureSettings = {
						show_jump_in: 'showJumpIn',
						show_files_tab_in_instances: 'showFilesTabInInstances',
						show_worlds_tab_in_instances: 'showWorldsTabInInstances',
						show_screenshots_tab_in_instances: 'showScreenshotsTabInInstances',
						show_skin_selector_in_sidebar: 'showSkinSelectorInSidebar',
					}
					for (const [key, stateKey] of Object.entries(featureSettings)) {
						const value = behavior[key] ?? settings[key]
						appSettings[stateKey] = value
						if (settings[key] !== value) {
							settings[key] = value
							settingsChanged = true
						}
					}
					if (typeof behavior.quick_instance_count === 'number') {
						quickInstances.setLimit(behavior.quick_instance_count)
					}

					const showAllScreenshots = behavior.show_all_screenshots
					if (typeof showAllScreenshots === 'boolean') {
						const globalSyncedOptions =
							globalSyncedOptionsQuery.data.value ??
							(await queryClient.fetchQuery(globalSyncedOptionsQueryOptions()))
						if (globalSyncedOptions.screenshots !== showAllScreenshots) {
							const updatedGlobalSyncedOptions = await set_global_synced_option(
								'screenshots',
								showAllScreenshots,
							)
							queryClient.setQueryData(syncedOptionsKeys.global, updatedGlobalSyncedOptions)
							await queryClient.invalidateQueries({ queryKey: screenshotKeys.all })
						}
					}
				}

				if (settingsChanged) {
					await setSettings(settings)
					queryClient.setQueryData(appSettingsKeys.all, settings)
				}
			})
			.catch(handleError)
	},
	{ immediate: true },
)

async function validateSession(sessionToken) {
	try {
		const response = await tauriFetch(`${config.labrinthBaseUrl}/v2/user`, {
			method: 'GET',
			headers: { Authorization: sessionToken },
		})
		if (response.status === 401) return 'invalid'
		if (response.ok) return 'valid'
		return 'unknown'
	} catch {
		return 'unknown'
	}
}

async function fetchCredentials(verifiedCredentials) {
	const isStartupCheck = !startupCredentialsChecked
	startupCredentialsChecked = true
	const hadSession = !!credentials.value?.session
	const refreshId = ++credentialsRefreshId
	credentials.value = undefined

	const creds =
		verifiedCredentials ??
		(await traceStartupStep('Read stored credentials', getCreds).catch(handleError))
	if (refreshId !== credentialsRefreshId) return
	if (!creds && hadSession) clearLiveNotifications()

	if (creds && creds.user_id) {
		const validation =
			!verifiedCredentials && creds.session
				? await traceStartupStep('Validate stored session', () => validateSession(creds.session))
				: null
		if (refreshId !== credentialsRefreshId) return
		if (validation && isStartupCheck) {
			reportSessionValidation(validation).catch(() => {})
		}
		if (validation === 'invalid') {
			clearLiveNotifications()
			await removeUser(creds.user_id, true).catch(handleError)
			if (refreshId !== credentialsRefreshId) return

			credentials.value = null
			liveNotificationsEnabled = false
			await fetchStoredModrinthAccounts()
			return
		}
		creds.user = await traceStartupStep('Fetch signed-in user', () =>
			get_user(creds.user_id, 'bypass').catch(() => get_user(creds.user_id)),
		).catch(() => undefined)
		creds.user ??= storedModrinthAccounts.value.find((account) => account.user_id === creds.user_id)
			?.user ?? { id: creds.user_id, username: creds.user_id, avatar_url: null }
		if (refreshId !== credentialsRefreshId) return
	}
	credentials.value = creds ?? null
	liveNotificationsEnabled = !!creds?.session
	await traceStartupStep('Load stored account profiles', fetchStoredModrinthAccounts)
}

async function signIn(flow = 'sign-in', addAccount = false) {
	try {
		const signedIn = await login(flow, addAccount)
		await fetchCredentials(signedIn)
		return credentials.value?.session === signedIn.session
	} catch (error) {
		if (error?.code === 'login_canceled') {
			// user closed the login window
		} else {
			handleError(error)
		}
		return false
	}
}

async function requestSignIn(flow = 'sign-in', addAccount = false) {
	const reusableAccount = getReusableStoredAccount(
		{ flow, addAccount, hasSession: !!credentials.value?.session },
		storedModrinthAccounts.value,
	)
	if (reusableAccount) {
		await switchModrinthAccount(reusableAccount)
		return
	}

	await modrinthLoginModal.value?.showSigningIn(flow, addAccount)
}

async function requestModrinthAuth(flow = 'sign-in', addAccount = false) {
	return await signIn(flow, addAccount)
}

async function logOut() {
	if (!credentials.value?.user) return
	await completeAccountSwitch(() => logout())
}

async function fetchStoredModrinthAccounts() {
	const all = (await getAllCreds().catch(handleError)) ?? []
	const ids = all.map((account) => account.user_id)
	const users = ids.length ? ((await get_user_many(ids).catch(handleError)) ?? []) : []
	const usersById = new Map(users.map((user) => [user.id, user]))

	storedModrinthAccounts.value = all.map((account) => ({
		...account,
		user: usersById.get(account.user_id) ?? {
			id: account.user_id,
			username: account.user_id,
			avatar_url: null,
			role: 'developer',
		},
	}))
}

const accountSwitcherAccounts = computed(() => {
	const currentId = credentials.value?.session ? credentials.value.user_id : null

	return storedModrinthAccounts.value.map((account) => ({
		...account,
		optionId: `account-${account.user_id}`,
		current: account.user_id === currentId,
	}))
})

const profileButtonTooltip = computed(() => {
	if (credentials.value === undefined) return formatMessage(messages.loadingProfile)
	if (credentials.value?.user) return formatMessage(messages.modrinthAccount)
	return formatMessage(messages.signInToModrinthAccount)
})

const accountSwitcherOptions = computed(() => [
	...accountSwitcherAccounts.value.map((account) => ({
		id: account.optionId,
		label: account.user.username,
		selected: account.current,
		action: () => switchModrinthAccount(account),
		trailingAction: {
			label: formatMessage(messages.removeAccount),
			icon: XIcon,
			color: 'red',
			action: () => forgetModrinthAccount(account.user_id),
		},
	})),
	{
		type: 'divider',
	},
	{
		id: 'add-account',
		label: formatMessage(messages.addAccount),
		icon: PlusIcon,
		action: () => requestSignIn('sign-in', true),
	},
])

const isSwitchingAccount = ref(false)

async function persistAppearanceTheme(appearance) {
	const selectedTheme = appTheme.applyAccountAppearance(appearance)
	if (!selectedTheme) return
	const settings = await getSettings()
	if (settings.theme !== selectedTheme) {
		settings.theme = selectedTheme
		await setSettings(settings)
	}
}

async function completeAccountSwitch(task) {
	isSwitchingAccount.value = true
	await nextTick()
	try {
		await task()
		window.location.reload()
	} catch (error) {
		isSwitchingAccount.value = false
		handleError(error)
	}
}

async function switchModrinthAccount(account) {
	if (account.current) return

	const cached = getAccountAppearance(account.user_id)
	if (cached) await persistAppearanceTheme(cached)
	await nextTick()

	await completeAccountSwitch(async () => {
		await setActive(account.user_id)
		if (cached) return

		try {
			const preferences = await get_user_preferences(account.user_id)
			rememberAccountAppearance(account.user_id, preferences.appearance)
			await persistAppearanceTheme(preferences.appearance)
			await nextTick()
		} catch {
			// no saved appearance for this account
		}
	})
}

async function forgetModrinthAccount(userId) {
	const isCurrent = credentials.value?.user_id === userId && !!credentials.value?.session
	if (isCurrent) {
		await completeAccountSwitch(() => removeUser(userId))
		return
	}

	await removeUser(userId).catch(handleError)
	await fetchStoredModrinthAccounts()
}

const modrinthAccountMenuOptions = computed(() => [
	{
		id: 'view-profile',
		label: formatMessage(messages.viewProfile),
		icon: UserIcon,
		action: () => router.push(`/user/${encodeURIComponent(credentials.value.user.username)}`),
	},
	{
		id: 'add-friend',
		label: formatMessage(messages.addFriend),
		icon: UserPlusIcon,
		action: () => sidebar.value?.showAddFriendModal(),
	},
	{
		id: 'flags',
		label: formatMessage(commonSettingsMessages.featureFlags),
		icon: ToggleRightIcon,
		shown: appSettings.devMode,
		action: settingsActions.openFeatureFlags,
	},
	{
		type: 'divider',
	},
	{
		id: 'switch-account',
		label: formatMessage(commonMessages.switchAccountButton),
		icon: ArrowLeftRightIcon,
		type: 'submenu',
		options: accountSwitcherOptions.value,
	},
	{
		id: 'sign-out',
		label: formatMessage(commonMessages.signOutButton),
		icon: LogOutIcon,
		tone: 'red',
		action: () => logOut(),
	},
])

async function fetchIntercomToken() {
	const creds = await getCreds()
	if (!creds?.session) {
		throw new Error('Not authenticated')
	}

	const params = new URLSearchParams()
	const rawServerId = route.params.id
	const serverId = Array.isArray(rawServerId) ? rawServerId[0] : rawServerId
	if (route.path.startsWith('/hosting/manage/') && typeof serverId === 'string') {
		params.set('server_id', serverId)
	}
	const query = params.size > 0 ? `?${params.toString()}` : ''

	const response = await tauriFetch(`${config.siteUrl}/api/intercom/messenger-jwt${query}`, {
		method: 'GET',
		headers: {
			Authorization: `Bearer ${creds.session}`,
		},
	})
	if (!response.ok) {
		throw new Error(`Failed to fetch Intercom token: ${response.status}`)
	}
	return await response.json()
}

watch(
	[stateInitialized, showAd, adConsentAvailable],
	async ([ready, showAds, canManageConsent]) => {
		if (!ready) return

		if (showAds) {
			await init_ads_window(true)
			return
		}

		await hide_ads_window(true)
		if (canManageConsent) {
			await init_ads_window()
		}
	},
	{ immediate: true },
)

onMounted(() => {
	void revealMainWindow()
	if (!document.documentElement.classList.contains('os-linux')) {
		stopProjectHoverPrefetch = startProjectHoverPrefetch(queryClient)
	}

	error.setErrorModal(errorModal.value)
	error.setMinecraftAuthErrorModal(minecraftAuthErrorModal.value)
	error.setMinecraftRequiredModal(minecraftRequiredModal.value)

	setContentIncompatibilityWarningModal(incompatibilityWarningModal.value)
	setContentInstallModal(modInstallModal.value)
	contentInstall.setCurseforgePendingModal(curseforgePendingModal.value)
	setContentInstallModpackAlreadyInstalledModal(contentInstallModpackAlreadyInstalledModal.value)
	setModpackAlreadyInstalledModal(modpackAlreadyInstalledModal.value)
	setServerAddServerToInstanceModal(addServerToInstanceModal.value)
	setServerInstallToPlayModal(installToPlayModal.value)
	setServerUpdateToPlayModal(updateToPlayModal.value)
})

const accountProviderModal = ref(null)
provideMinecraftAccounts(minecraftAccounts)

useAppEvent('command', handleCommand, appEvents)
useAppEvent('notification', handleLiveNotification, appEvents)
useAppEvent(
	'process',
	(e) => {
		if (e.event === 'launched') {
			emitPluginEvent('instance:launch', { instanceId: e.instance_id, uuid: e.uuid })
		} else if (e.event === 'finished') {
			emitPluginEvent('instance:exit', { instanceId: e.instance_id, uuid: e.uuid })
			void runPluginHooks('afterInstanceExit', { instanceId: e.instance_id, uuid: e.uuid })
		}
	},
	appEvents,
)
useAppEvent(
	'loading',
	(e) => {
		if (e.fraction == null) {
			emitPluginEvent('download:complete', {
				loaderUuid: e.loader_uuid,
				event: e.event,
				message: e.message,
			})
		}
	},
	appEvents,
)

async function markLiveNotificationRead(notification) {
	try {
		await tauriApiClient.labrinth.notifications_v2.markAsRead(notification.id)
	} catch (error) {
		if (error instanceof ModrinthApiError && error.statusCode === 404) {
			console.warn(`notification ${notification.id} could not be marked as read`, error)
			return
		}
		throw error
	}
}

async function respondToServerInvite(notification, action) {
	const serverId = notification.body?.server_id
	if (typeof serverId !== 'string') {
		throw new Error('Missing server ID for invite notification.')
	}

	await tauriApiClient.request(`/servers/${serverId}/invites/${action}`, {
		api: 'archon',
		version: 1,
		method: 'POST',
	})
	await markLiveNotificationRead(notification)

	return serverId
}

async function acceptServerInviteNotification(notification) {
	try {
		const serverId = await respondToServerInvite(notification, 'accept')
		await router.push(`/hosting/manage/${encodeURIComponent(serverId)}`)
		queryClient.invalidateQueries({ queryKey: ['servers'] })
	} catch (error) {
		handleError(error)
	}
}

async function declineServerInviteNotification(notification) {
	try {
		await respondToServerInvite(notification, 'decline')
	} catch (error) {
		handleError(error)
	}
}

function openServerInviteInviterProfile(inviterName) {
	if (!inviterName) return
	void router.push(`/user/${encodeURIComponent(inviterName)}`)
}

async function handleLiveNotification(notification) {
	if (!liveNotificationsEnabled || !notification?.body || notification.read) return
	if (await sharedInstanceInviteHandler.value?.handleNotification(notification)) return
	if (await sharedInstanceLockNotice.value?.handleNotification(notification)) return

	if (notification.body.type === 'server_invite') {
		if (displayedServerInviteNotifications.has(notification.id)) return

		const generation = liveNotificationGeneration
		displayedServerInviteNotifications.add(notification.id)

		const serverName =
			typeof notification.body.server_name === 'string' ? notification.body.server_name : 'a server'
		const inviterId = notification.body.invited_by
		const invitedBy =
			typeof inviterId === 'string' ? await get_user(inviterId, 'bypass').catch(() => null) : null
		if (generation !== liveNotificationGeneration) return

		const popupNotification = addPopupNotification({
			contentType: 'toast',
			title: serverName,
			type: 'server-invite',
			actorName: invitedBy?.username ?? null,
			actorAvatarUrl: invitedBy?.avatar_url ?? null,
			entityName: serverName,
			autoCloseMs: null,
			onAccept: () => acceptServerInviteNotification(notification),
			onDecline: () => declineServerInviteNotification(notification),
			onOpenActor: () => openServerInviteInviterProfile(invitedBy?.username ?? null),
		})
		serverInvitePopupNotificationIds.add(popupNotification.id)
	}
}

function clearLiveNotifications() {
	liveNotificationGeneration++
	liveNotificationsEnabled = false
	for (const id of serverInvitePopupNotificationIds) {
		popupNotificationManager.removeNotification(id)
	}
	displayedServerInviteNotifications.clear()
	serverInvitePopupNotificationIds.clear()
	sharedInstanceInviteHandler.value?.clearNotifications()
	sharedInstanceLockNotice.value?.clearNotifications()
}

async function handleCommand(e) {
	if (!e) return

	if (e.event === 'RunMRPack') {
		// RunMRPack should directly install a local mrpack given a path
		if (e.path.endsWith('.mrpack')) {
			const location = packLocationFromFile(e.path)
			const preview = await install_get_modpack_preview(location).catch(handleError)
			if (preview?.unknownFile || preview?.externalFilesInModpack.length > 0) {
				const splitPath = e.path.split(/[\\/]/)
				const fileName = splitPath ? splitPath[splitPath.length - 1] : e.path
				unknownPackWarningModal.value?.show(
					() => install_create_modpack_instance(location),
					fileName,
					preview.externalFilesInModpack,
				)
			} else {
				await install_create_modpack_instance(location).catch(handleError)
			}
		}
	} else if (e.event === 'LaunchInstance') {
		const instance = await getInstance(e.id).catch(handleError)
		if (!instance || instance.launch_blocked) return

		if (e.server) {
			await startJoinServer(e.id, e.server).catch(handleError)
		} else if (e.singleplayer_world) {
			await startJoinSingleplayerWorld(e.id, e.singleplayer_world).catch(handleError)
		} else {
			await run(e.id).catch(handleError)
		}
	} else if (e.event === 'PlayHostingServer') {
		await serverPlay.play({ serverId: e.server_id, worldId: e.world_id }).catch(handleError)
	} else if (e.event === 'InstallSharedInstanceInvite') {
		await sharedInstanceInviteHandler.value?.installFromInviteId(e.invite_id)
	} else if (e.event === 'InstallServer') {
		await router.push(`/project/${e.id}`)
		await playServerProject(e.id).catch(handleError)
	} else if (e.event === 'OpenCurseforgeProject') {
		// The Install button on CurseForge's site: the project, at the file it was for.
		const project = `/curseforge/${CURSEFORGE_ID_PREFIX}${e.project_id}`
		await router.push(e.file_id ? `${project}/version/${e.file_id}` : project)
	} else if (e.event === 'InstallPlugin') {
		try {
			const installed = await installPluginById(e.id)
			addNotification({
				title: installed.manifest.name,
				text: `v${installed.manifest.version}`,
				type: 'success',
			})
		} catch (error) {
			handleError(error)
		}
	} else if (e.event === 'InstallVersion') {
		const version = await get_version(e.id, 'must_revalidate').catch(handleError)
		if (version) {
			await contentInstall
				.install(version.project_id, version.id, null, 'URLConfirmModal', undefined, undefined, {
					showProjectInfo: true,
				})
				.catch(handleError)
		}
	} else {
		await contentInstall
			.install(e.id, null, null, 'URLConfirmModal', undefined, undefined, { showProjectInfo: true })
			.catch(handleError)
	}
}

const appUpdateDownload = {
	progress: appUpdateState.progress,
	version: ref(),
}
let unlistenUpdateDownload

const {
	metered,
	finishedDownloading,
	downloading,
	restarting,
	availableUpdate,
	updateSize,
	updatesEnabled,
} = appUpdateState
/**
 * Whether the last download attempt for the known update failed.
 *
 * Kept here rather than in the shared update state because it only matters to
 * the retry decision in the check loop.
 */
const updateDownloadFailed = ref(false)
let delayedUpdatePopupTimeout = null

const updatePopupMessages = defineMessages({
	updateAvailable: {
		id: 'app.update-popup.title',
		defaultMessage: 'Update available',
	},
	downloadComplete: {
		id: 'app.update-popup.download-complete',
		defaultMessage: 'Download complete',
	},
	body: {
		id: 'app.update-popup.body',
		defaultMessage:
			'Noctrinth v{version} is ready to install! Reload to update now, or automatically when you close Noctrinth.',
	},
	meteredBody: {
		id: 'app.update-popup.body.metered',
		defaultMessage: `Noctrinth v{version} is available now! Since you're on a metered network, we didn't automatically download it.`,
	},
	downloadedBody: {
		id: 'app.update-popup.body.download-complete',
		defaultMessage: `Noctrinth v{version} has finished downloading. Reload to update now, or automatically when you close Noctrinth.`,
	},
	downloading: {
		id: 'app.update-popup.downloading',
		defaultMessage: 'Downloading update',
	},
	downloadingBody: {
		id: 'app.update-popup.body.downloading',
		defaultMessage: 'Noctrinth v{version} — {downloaded} of {size}',
	},
	downloadingBodyUnknownSize: {
		id: 'app.update-popup.body.downloading-unknown-size',
		defaultMessage: 'Noctrinth v{version} is downloading…',
	},
	linuxBody: {
		id: 'app.update-popup.body.linux',
		defaultMessage:
			'Noctrinth v{version} is available. Use your package manager to update for the latest features and fixes!',
	},
	reload: {
		id: 'app.update-popup.reload',
		defaultMessage: 'Reload to update',
	},
	download: {
		id: 'app.update-popup.download',
		defaultMessage: 'Download ({size})',
	},
	changelog: {
		id: 'app.update-popup.changelog',
		defaultMessage: 'Changelog',
	},
})

function clearDelayedUpdatePopup() {
	if (delayedUpdatePopupTimeout !== null) {
		clearTimeout(delayedUpdatePopupTimeout)
		delayedUpdatePopupTimeout = null
	}
}

function getCurrentUpdatePromptStage() {
	return finishedDownloading.value ? 'downloaded' : 'available'
}

function scheduleDelayedUpdatePopup() {
	clearDelayedUpdatePopup()

	const version = availableUpdate.value?.version
	if (!version) {
		return
	}

	const nextPopupTime = getNextAppUpdatePopupTime(version, getCurrentUpdatePromptStage())
	if (nextPopupTime === null) {
		return
	}

	const delay = nextPopupTime - Date.now()
	if (delay <= 0) {
		showDelayedUpdatePopup()
		return
	}

	delayedUpdatePopupTimeout = setTimeout(showDelayedUpdatePopup, Math.min(delay, 2_147_483_647))
}

function showDelayedUpdatePopup() {
	const update = availableUpdate.value
	if (!update) {
		return
	}

	const stage = getCurrentUpdatePromptStage()
	const nextPopupTime = getNextAppUpdatePopupTime(update.version, stage)
	if (nextPopupTime === null) {
		return
	}

	if (Date.now() < nextPopupTime) {
		scheduleDelayedUpdatePopup()
		return
	}

	if (metered.value && !finishedDownloading.value) {
		addPopupNotification({
			contentType: 'standard',
			title: formatMessage(updatePopupMessages.updateAvailable),
			text: formatMessage(updatePopupMessages.meteredBody, { version: update.version }),
			type: 'info',
			autoCloseMs: null,
			buttons: [
				{
					label: formatMessage(updatePopupMessages.download, {
						size: formatBytes(updateSize.value ?? 0),
					}),
					action: () => downloadAvailableAppUpdate(),
					color: 'brand',
				},
				{
					label: formatMessage(updatePopupMessages.changelog),
					action: () => openAppUpdateChangelog(),
					keepOpen: true,
				},
			],
		})
	} else if (finishedDownloading.value) {
		addPopupNotification({
			contentType: 'standard',
			title: formatMessage(updatePopupMessages.downloadComplete),
			text: formatMessage(updatePopupMessages.downloadedBody, {
				version: update.version,
			}),
			type: 'success',
			autoCloseMs: null,
			buttons: [
				{
					label: formatMessage(updatePopupMessages.reload),
					action: () => installAvailableAppUpdate(),
					color: 'brand',
				},
				{
					label: formatMessage(updatePopupMessages.changelog),
					action: () => openAppUpdateChangelog(),
					keepOpen: true,
				},
			],
		})
	} else {
		scheduleDelayedUpdatePopup()
		return
	}

	markAppUpdatePopupShown(update.version, stage)
}

async function checkUpdates() {
	if (!(await areUpdatesEnabled())) {
		console.log('Skipping update check as updates are disabled in this build or environment')
		updatesEnabled.value = false

		if (os.value === 'linux' && !isDevEnvironment.value) {
			checkLinuxUpdates()
			if (!linuxUpdateCheckInterval) {
				linuxUpdateCheckInterval = setInterval(checkLinuxUpdates, 5 * 60 * 1000)
			}
		}
		return
	}

	async function performCheck() {
		const update = await invoke('plugin:updater|check')
		if (!update) {
			console.log('No update available')
			return
		}

		const isExistingUpdate = update.version === availableUpdate.value?.version

		if (isExistingUpdate) {
			// A release whose assets are not published yet answers the manifest
			// but 404s the download. That is the normal case for a draft, and
			// it used to stick: the version was already known, so every later
			// check took this branch and the download was never attempted
			// again until the app restarted. Retry it instead.
			if (updateDownloadFailed.value && !downloading.value && !finishedDownloading.value) {
				console.log(`Retrying the download of update ${update.version}`)
				updateDownloadFailed.value = false
				appUpdateDownload.progress.value = 0
				availableUpdate.value = update
				downloadUpdate(update)
				return
			}

			console.log('Update is already known')
			scheduleDelayedUpdatePopup()
			return
		}

		appUpdateDownload.progress.value = 0
		finishedDownloading.value = false
		downloading.value = false
		updateDownloadFailed.value = false
		updateSize.value = null
		availableUpdate.value = update

		console.log(`Update ${update.version} is available.`)

		metered.value = await isNetworkMetered().catch((err) => {
			console.warn('Failed to detect metered network, assuming unmetered:', err)
			return false
		})
		if (!metered.value) {
			console.log('Starting download of update')
			downloadUpdate(update)
		} else {
			console.log(`Metered connection detected, not auto-downloading update.`)
			markAppUpdateActionable(update.version)
			scheduleDelayedUpdatePopup()
		}

		getUpdateSize(update.rid).then((size) => (updateSize.value = size))
	}

	try {
		await performCheck()
	} catch (error) {
		// Losing a check must not lose the schedule with it: an unreachable
		// manifest used to end the polling until the next launch.
		console.warn('Update check failed', error)
	} finally {
		if (updateCheckTimeout) clearTimeout(updateCheckTimeout)
		updateCheckTimeout = setTimeout(
			() => {
				checkUpdates()
			},
			5 /* min */ * 60 /* sec */ * 1000 /* ms */,
		)
	}
}

async function checkLinuxUpdates() {
	try {
		const [response, currentVersion] = await Promise.all([
			fetch('https://launcher-files.modrinth.com/updates.json'),
			getVersion(),
		])
		const updates = await response.json()
		const latestVersion = updates?.version

		if (latestVersion && latestVersion !== currentVersion) {
			markAppUpdateActionable(latestVersion)
			const nextPopupTime = getNextAppUpdatePopupTime(latestVersion)
			if (nextPopupTime !== null && Date.now() >= nextPopupTime) {
				addPopupNotification({
					contentType: 'standard',
					title: formatMessage(updatePopupMessages.updateAvailable),
					text: formatMessage(updatePopupMessages.linuxBody, { version: latestVersion }),
					type: 'info',
					autoCloseMs: null,
				})
				markAppUpdatePopupShown(latestVersion)
			}
		}
	} catch (e) {
		console.error('Failed to check for updates:', e)
	}
}

async function downloadAvailableUpdate() {
	return downloadUpdate(availableUpdate.value)
}

/**
 * The popup that carries the update download while it runs, if it is still there.
 *
 * Kept as a plain id rather than a ref: nothing renders off it, it only points
 * back at the notification the manager owns.
 */
let updateDownloadNotificationId = null

function getUpdateDownloadNotification() {
	if (updateDownloadNotificationId === null) {
		return null
	}

	const notification = popupNotificationManager
		.getNotifications()
		.find((candidate) => candidate.id === updateDownloadNotificationId)

	// Dismissed by hand, or cleared with the rest of the stack. Forget it
	// instead of putting it back on the next progress tick.
	if (!notification) {
		updateDownloadNotificationId = null
		return null
	}

	return notification.contentType === 'standard' ? notification : null
}

function updateDownloadFraction() {
	return Math.min(Math.max(appUpdateDownload.progress.value, 0), 1)
}

function updateDownloadText(version) {
	const size = updateSize.value

	// The size is fetched alongside the download rather than before it, so the
	// first ticks have nothing to count against.
	if (!size) {
		return formatMessage(updatePopupMessages.downloadingBodyUnknownSize, { version })
	}

	return formatMessage(updatePopupMessages.downloadingBody, {
		version,
		downloaded: formatBytes(Math.round(updateDownloadFraction() * size)),
		size: formatBytes(size),
	})
}

/**
 * Shows the update download in the notification stack.
 *
 * The update pill only appears once the download has finished, or when a
 * metered connection stopped it from starting at all, so an update downloading
 * in the background was invisible until it was already done — including the
 * bandwidth it was spending. This reports it while it runs, and takes itself
 * away however the download ends.
 */
function showUpdateDownloadNotification(version) {
	if (getUpdateDownloadNotification()) {
		return
	}

	const notification = addPopupNotification({
		contentType: 'standard',
		title: formatMessage(updatePopupMessages.downloading),
		text: updateDownloadText(version),
		type: 'info',
		autoCloseMs: null,
		progress: updateDownloadFraction(),
		waiting: updateDownloadFraction() <= 0,
		buttons: [
			{
				label: formatMessage(updatePopupMessages.changelog),
				action: () => openAppUpdateChangelog(),
				keepOpen: true,
			},
		],
	})

	updateDownloadNotificationId = notification.id
}

function refreshUpdateDownloadNotification() {
	const notification = getUpdateDownloadNotification()
	const version = availableUpdate.value?.version
	if (!notification || !version) {
		return
	}

	notification.text = updateDownloadText(version)
	notification.progress = updateDownloadFraction()
	notification.waiting = updateDownloadFraction() <= 0
}

function removeUpdateDownloadNotification() {
	if (updateDownloadNotificationId === null) {
		return
	}

	popupNotificationManager.removeNotification(updateDownloadNotificationId)
	updateDownloadNotificationId = null
}

// The size lands after the download has already started, so it is watched
// alongside the progress rather than read once.
watch([appUpdateDownload.progress, updateSize], () => refreshUpdateDownloadNotification())

async function downloadUpdate(versionToDownload) {
	if (!versionToDownload) {
		handleError(formatMessage(messages.updateDownloadMissingVersion))
		return
	}

	if (downloading.value || appUpdateDownload.progress.value !== 0) {
		console.error(`Update ${versionToDownload.version} already downloading`)
		return
	}

	console.log(`Downloading update ${versionToDownload.version}`)
	downloading.value = true
	showUpdateDownloadNotification(versionToDownload.version)

	try {
		enqueueUpdateForInstallation(versionToDownload.rid)
			.then(() => {
				removeUpdateDownloadNotification()
				downloading.value = false
				finishedDownloading.value = true
				// `AppEvents.on` hands back a plain synchronous unsubscribe, so
				// there is nothing to await here. Treating it as a promise threw
				// on the very line that was meant to clean it up, which aborted
				// the rest of this handler: the listener stayed subscribed, the
				// update was never marked actionable, and the user got an error
				// toast for an update that had in fact downloaded fine.
				unlistenUpdateDownload?.()
				unlistenUpdateDownload = null
				console.log('Finished downloading!')
				markAppUpdateActionable(versionToDownload.version, 'downloaded')
				scheduleDelayedUpdatePopup()
			})
			.catch((e) => {
				removeUpdateDownloadNotification()
				downloading.value = false
				appUpdateDownload.progress.value = 0
				updateDownloadFailed.value = true
				handleError(e)
			})
		unlistenUpdateDownload = await subscribeToDownloadProgress(
			appEvents,
			appUpdateDownload,
			versionToDownload.version,
		)
	} catch (e) {
		removeUpdateDownloadNotification()
		downloading.value = false
		appUpdateDownload.progress.value = 0
		updateDownloadFailed.value = true
		handleError(e)
	}
}

async function installUpdate() {
	restarting.value = true

	try {
		await setRestartAfterPendingUpdate(true)
	} catch (e) {
		restarting.value = false
		handleError(e)
		return
	}
	setTimeout(async () => {
		await handleClose()
	}, 250)
}

setAppUpdateActions({
	download: downloadAvailableUpdate,
	install: installUpdate,
	changelog: () => openUrl('https://noctrinth.com/changelog/'),
})

async function openModrinthProjectLinkInApp(parsed) {
	const { slug, pathSuffix, url } = parsed
	const loadToken = loading.begin()
	try {
		const { id } = await tauriApiClient.labrinth.projects_v2.check(slug)
		const query = mergeUrlQuery(route.query, url)
		await router.push({
			path: `/project/${id}${pathSuffix}`,
			query,
			hash: url.hash || undefined,
		})
	} catch (err) {
		if (err instanceof ModrinthApiError && err.statusCode === 404) {
			openUrl(url.href)
		} else {
			handleError(err)
		}
	} finally {
		loading.end(loadToken)
	}
}

function handleClick(e) {
	let target = e.target
	while (target != null) {
		if (target.matches('a')) {
			if (
				target.href &&
				['http://', 'https://', 'mailto:', 'tel:'].some((v) => target.href.startsWith(v)) &&
				!target.classList.contains('router-link-active') &&
				!target.href.startsWith(window.location.origin) &&
				!target.href.startsWith('http://localhost') &&
				!target.href.startsWith('http://127.0.0.1') &&
				!target.href.startsWith('https://tauri.localhost') &&
				!target.href.startsWith('http://tauri.localhost')
			) {
				const profilePath = parseModrinthProfileLink(target.href)
				const parsed = parseModrinthLink(target.href)
				if (profilePath) {
					void router.push(profilePath)
				} else if (target.target !== '_blank' && parsed) {
					void openModrinthProjectLinkInApp(parsed)
				} else {
					openUrl(target.href)
				}
			}
			e.preventDefault()
			break
		}
		target = target.parentElement
	}
}

function handleAuxClick(e) {
	// disables middle click -> new tab
	if (e.button === 1) {
		e.preventDefault()
		// instead do a left click
		const event = new MouseEvent('click', {
			view: window,
			bubbles: true,
			cancelable: true,
		})
		e.target.dispatchEvent(event)
	}
}

function handleContextMenu(event) {
	const target = event.target
	if (target instanceof Element) {
		if (target.closest('img, textarea, [contenteditable="true"]')) return
		const input = target.closest('input')
		if (
			input &&
			!['button', 'checkbox', 'radio', 'submit', 'reset', 'file', 'range'].includes(input.type)
		) {
			return
		}
	}

	const selection = window.getSelection()
	if (
		target instanceof Node &&
		selection &&
		!selection.isCollapsed &&
		selection.containsNode(target, true)
	) {
		return
	}

	event.preventDefault()
}

provideAppUpdateDownloadProgress(appUpdateDownload)

const { registerGuideActions } = useInteractiveGuide()
registerGuideActions({
	'open-create-modal': () => installationModal.value?.show(),
	'open-create-custom': () =>
		installationModal.value?.show((ctx) => {
			ctx.setSetupType('custom')
		}),
	'close-create-modal': () => installationModal.value?.hide(),
	'open-account-modal': () => accountProviderModal.value?.show(),
	'close-account-modal': () => accountProviderModal.value?.hide(),
	'open-settings': () => settingsActions.openSettings(),
	'open-settings-memory': () =>
		appSettingsModal.value?.showTab('app.settings.tabs.java-and-memory', 'memory'),
	'close-settings': () => {
		appSettingsModal.value?.close()
	},
})
</script>

<template>
	<TooltipDirective />
	<SplashScreen
		v-if="!stateFailed"
		data-tauri-drag-region
		@leaving="splashRevealing = true"
		@dismissed="onSplashDismissed"
	/>
	<div id="teleports"></div>
	<AccountSwitchOverlay :show="isSwitchingAccount" />
	<NoctrinthBackdrop />
	<QuickSearchPalette />
	<div
		v-if="stateInitialized"
		class="app-grid-layout relative"
		:class="{
			'disable-advanced-rendering': !appTheme.advancedRendering,
			'is-splash-revealing': splashRevealing,
		}"
		:style="{ '--right-bar-width': sidebarWidthPx }"
	>
		<Transition name="fade">
			<div
				v-if="restarting"
				data-tauri-drag-region
				class="inset-0 fixed bg-black/80 backdrop-blur z-[200] flex items-center justify-center"
			>
				<span
					data-tauri-drag-region
					class="flex items-center gap-4 text-contrast font-semibold text-xl select-none cursor-default"
				>
					<RefreshCwIcon data-tauri-drag-region class="animate-spin w-6 h-6" />
					{{ formatMessage(messages.restarting) }}
				</span>
			</div>
		</Transition>
		<AppSettingsModal ref="appSettingsModal" />
		<NewUpdateModal ref="newUpdateModal" />
		<Suspense>
			<ModrinthAccountRequiredModal ref="modrinthLoginModal" :request-auth="requestModrinthAuth" />
		</Suspense>
		<!-- Outside the Suspense above: its default slot takes one root, and a
		     second sibling left both without a usable ref — which is every way
		     into signing in on a first launch. -->
		<MinecraftAccountProviderModal
			ref="accountProviderModal"
			@microsoft="minecraftAccounts?.login()"
			@ely="minecraftAccounts?.showElyLogin()"
			@account-added="minecraftAccounts?.refreshValues()"
		/>
		<CreationFlowModal
			ref="installationModal"
			type="instance"
			show-snapshot-toggle
			:fetch-existing-instance-names="fetchExistingInstanceNames"
			:custom-instance-actions="customInstanceActions"
			:search-projects="searchProjects"
			:prepare-project-install="prepareCreationProjectInstall"
			:create-project-install="handleCreateAndInstall"
			:get-loader-manifest="getLoaderManifest"
			:randomize-instance-icon="randomizeCreationIcon"
			:customize-instance-icon="customizeCreationIcon"
			:download-curseforge-profile="curseforgeEnabled() ? downloadCurseforgeProfile : undefined"
			@create="handleCreate"
			@browse-modpacks="handleBrowseModpacks"
		/>
		<ServerOnboardingModal
			browse-path="/browse/modpack"
			:get-loader-manifest="getLoaderManifest"
			:navigate="(to) => router.push(to)"
			:page-ready="onboardingPageReady"
		/>
		<IconEditorModal
			ref="creationIconEditorModal"
			:config="creationGeneratedIcon?.config"
			@saved="onCreationIconSaved"
		/>
		<UnknownPackWarningModal ref="unknownPackWarningModal" />
		<InstanceActionModals ref="instanceActionModals" />
		<SharedInstanceModals ref="sharedInstanceModals" />
		<div
			data-noctrinth-nav
			class="app-grid-navbar bg-bg-raised flex flex-col p-[0.5rem] pt-[0.25rem] gap-[0.25rem] w-[--left-bar-width]"
		>
			<NavButton
				v-tooltip.right="formatMessage(messages.home)"
				data-guide="nav-home"
				to="/"
				:is-primary="(route) => route.path === '/'"
			>
				<PlayIcon class="ml-0.5" />
			</NavButton>
			<NavButton
				v-tooltip.right="formatMessage(commonMessages.discoverContentLabel)"
				data-guide="nav-discover"
				to="/browse/modpack"
				:is-primary="() => route.path.startsWith('/browse') && !route.query.i && !route.query.sid"
				:is-subpage="
					(route) =>
						(route.path.startsWith('/project') || route.path.startsWith('/curseforge')) &&
						!route.query.i &&
						!route.query.sid
				"
			>
				<CompassIcon />
			</NavButton>
			<NavButton
				v-if="appSettings.showSkinSelectorInSidebar"
				v-tooltip.right="formatMessage(appMessages.skinSelectorLabel)"
				to="/skins"
			>
				<ShirtIcon />
			</NavButton>
			<NavButton
				v-if="globalSyncedOptionsQuery.data.value?.screenshots"
				v-tooltip.right="formatMessage(messages.screenshots)"
				to="/screenshots"
			>
				<ImageIcon />
			</NavButton>
			<NavButton
				v-if="appSettings.showModrinthHosting"
				v-tooltip.right="formatMessage(messages.modrinthHosting)"
				to="/hosting/manage"
				:is-primary="(r) => r.path === '/hosting/manage' || r.path === '/hosting/manage/'"
				:is-subpage="
					(r) =>
						(r.path.startsWith('/hosting/manage/') && r.path !== '/hosting/manage/') ||
						r.name === 'LocalHosting' ||
						((r.path.startsWith('/browse') || r.path.startsWith('/project')) && r.query.sid)
				"
			>
				<ServerStackIcon />
			</NavButton>
			<suspense>
				<QuickInstanceSwitcher>
					<NavButton
						v-tooltip.right="formatMessage(messages.createNewInstance)"
						data-guide="nav-create"
						:to="() => installationModal?.show()"
						:disabled="offline"
					>
						<PlusIcon />
					</NavButton>
				</QuickInstanceSwitcher>
			</suspense>
			<NavButton
				v-for="page in pluginPages"
				:key="`page:${page.pluginId}:${page.pageId}`"
				v-tooltip.right="page.tooltip || page.title"
				:to="`/plugin-page/${encodeURIComponent(page.pluginId)}/${encodeURIComponent(page.pageId)}`"
			>
				<PlugIcon />
			</NavButton>
			<NavButton
				v-for="action in sidebarPluginActions"
				:key="`${action.pluginId}:${action.actionId}`"
				v-tooltip.right="action.tooltip || action.label"
				:to="() => invokePluginAction(action.pluginId, action.actionId)"
			>
				<PlugIcon />
			</NavButton>
			<NotificationsIndicator />
			<NavButton
				v-tooltip.right="formatMessage(commonMessages.settingsLabel)"
				data-guide="nav-settings"
				:to="settingsActions.openSettings"
			>
				<SettingsIcon />
			</NavButton>
			<div data-guide="nav-modrinth-account" class="flex flex-col">
				<IconButton
					v-if="credentials === undefined"
					v-tooltip.right="profileButtonTooltip"
					type="quiet"
					size="xl"
					disabled
					class="pointer-events-none"
					:label="formatMessage(messages.loadingProfile)"
				>
					<SpinnerIcon class="animate-spin" />
				</IconButton>
				<TeleportOverflowMenu
					v-else-if="credentials?.user"
					v-tooltip.right="profileButtonTooltip"
					type="quiet"
					size="xl"
					:label="formatMessage(messages.modrinthAccount)"
					:options="modrinthAccountMenuOptions"
					placement="right-end"
					:distance="4"
					class="brightness-100 hover:!brightness-100 focus-visible:!brightness-100"
				>
					<Avatar
						:src="credentials?.user?.avatar_url"
						alt=""
						size="32px"
						circle
						no-shadow
						class="pointer-events-none !size-8"
					/>
					<template
						v-for="account in accountSwitcherAccounts"
						:key="account.user_id"
						#[account.optionId]
					>
						<Avatar :src="account.user.avatar_url" size="1.25rem" aria-hidden="true" circle />
						{{ account.user.username }}
						<UserRoleIcon :role="account.user.role" />
					</template>
				</TeleportOverflowMenu>
				<TeleportOverflowMenu
					v-else-if="accountSwitcherAccounts.length > 0"
					v-tooltip.right="profileButtonTooltip"
					type="quiet"
					size="xl"
					:label="formatMessage(messages.signInToModrinthAccount)"
					:options="accountSwitcherOptions"
					placement="right-end"
					:distance="4"
				>
					<LogInIcon class="!text-brand" />
					<template
						v-for="account in accountSwitcherAccounts"
						:key="account.user_id"
						#[account.optionId]
					>
						<Avatar :src="account.user.avatar_url" size="1.25rem" aria-hidden="true" circle />
						{{ account.user.username }}
						<UserRoleIcon :role="account.user.role" />
					</template>
				</TeleportOverflowMenu>
				<NavButton v-else v-tooltip.right="profileButtonTooltip" :to="() => requestSignIn()">
					<LogInIcon class="text-brand" />
				</NavButton>
			</div>
		</div>
		<AppTitleBar
			:can-navigate-back="canNavigateBack"
			:can-navigate-forward="canNavigateForward"
			:show-sidebar-toggle="showSidebarToggle"
			:sidebar-toggled="effectiveSidebarToggled"
			@toggle-sidebar="handleToggleSidebar"
		/>
	</div>
	<div
		v-if="stateInitialized"
		data-noctrinth-contents
		class="app-contents"
		:class="{
			'sidebar-enabled': sidebarVisible,
			'disable-advanced-rendering': !appTheme.advancedRendering,
		}"
		:style="{ '--right-bar-width': sidebarWidthPx }"
	>
		<div data-noctrinth-main class="app-viewport flex-grow router-view">
			<WinterSnow v-if="appTheme.showWinterSnow" :sidebar-visible="sidebarVisible" />
			<SurveyPopup />
			<div
				class="loading-indicator-container h-8 fixed z-50 pointer-events-none"
				:style="{
					top: 'calc(var(--top-bar-height))',
					left: 'calc(var(--left-bar-width))',
					width: 'calc(100% - var(--left-bar-width) - var(--right-bar-width))',
				}"
			>
				<LoadingBar position="absolute" />
			</div>
			<div
				v-if="appSettings.featureFlags.page_path"
				class="absolute bottom-0 left-0 m-2 bg-tooltip-bg text-tooltip-text font-semibold rounded-full px-2 py-1 text-xs z-50"
			>
				{{ route.fullPath }}
			</div>
			<div
				id="background-teleport-target"
				class="absolute h-full -z-10 rounded-tl-[--radius-xl] overflow-hidden"
				:style="{
					width: 'calc(100% - var(--right-bar-width))',
				}"
			></div>
			<Admonition
				v-if="criticalErrorMessage"
				type="critical"
				:header="criticalErrorMessage.header"
				class="m-6 mb-0"
			>
				<MarkdownBody class="text-primary" :html="renderString(criticalErrorMessage.body ?? '')" />
			</Admonition>
			<Transition name="nm-rise">
				<Admonition
					v-if="authUnreachable"
					type="warning"
					:header="formatMessage(messages.authUnreachableHeader)"
					class="m-6 mb-0"
					dismissible
					inline-actions
					@dismiss="authUnreachableDismissed = true"
				>
					{{ formatMessage(messages.authUnreachableBody) }}
					{{ formatMessage(messages.authUnreachableScope) }}
					<template #actions>
						<Button :disabled="authServerQuery.isFetching.value" @click="authServerQuery.refetch()">
							<RefreshCwIcon :class="{ 'animate-spin': authServerQuery.isFetching.value }" />
							{{ formatMessage(messages.authUnreachableRetry) }}
						</Button>
					</template>
				</Admonition>
			</Transition>
			<HostingUpdateRequired v-if="hostingUpdateRequired" />
			<RouterView v-else v-slot="{ Component, route: viewRoute }">
				<template v-if="Component">
					<Suspense @pending="onSuspensePending" @resolve="onSuspenseResolve">
						<RouteScope :key="viewRoute.matched[0]?.path ?? viewRoute.path" :route="viewRoute">
							<component :is="Component" />
						</RouteScope>
					</Suspense>
				</template>
			</RouterView>
		</div>
		<AppSidebar
			ref="sidebar"
			:credentials="credentials"
			:has-plus="hasPlus"
			:show-ad="showAd"
			:visible="sidebarVisible"
			:request-sign-in="() => requestSignIn()"
			@create-instance="installationModal?.show()"
			@login-modrinth="signIn"
			@add-minecraft-account="accountProviderModal?.show()"
		/>
	</div>
	<I18nDebugPanel />
	<NotificationPanel
		:has-sidebar="sidebarVisible"
		:style="{ '--right-bar-width': sidebarWidthPx }"
	/>
	<PopupNotificationPanel :has-sidebar="sidebarVisible" />
	<ErrorModal ref="errorModal" />
	<NoctrinthCrashModal />
	<NoctrinthPluginModal />
	<NoctrinthPluginPanel />
	<NoctrinthSwipeNavigation />
	<MinecraftAuthErrorModal ref="minecraftAuthErrorModal" />
	<MinecraftRequiredModal ref="minecraftRequiredModal" />
	<ContentInstallModal
		ref="modInstallModal"
		:instances="contentInstallInstances"
		:loaders="contentInstallAllLoaders"
		:compatible-loaders="contentInstallLoaders"
		:game-versions="contentInstallGameVersions"
		:loading="contentInstallLoading"
		:default-tab="contentInstallDefaultTab"
		:preferred-loader="contentInstallPreferredLoader"
		:preferred-game-version="contentInstallPreferredGameVersion"
		:release-game-versions="contentInstallReleaseGameVersions"
		:project-info="contentInstallProjectInfo"
		:randomize-icon="randomizeCreationIcon"
		:customize-icon="customizeContentInstallIcon"
		@install="handleInstallToInstance"
		@create-and-install="handleCreateAndInstall"
		@navigate="handleContentInstallNavigate"
		@cancel="handleContentInstallCancel"
	/>
	<ModpackAlreadyInstalledModal
		ref="modpackAlreadyInstalledModal"
		@create-anyway="handleModpackDuplicateCreateAnyway"
		@go-to-instance="handleModpackDuplicateGoToInstance"
	/>
	<CurseforgePendingFilesModal ref="curseforgePendingModal" />
	<AddServerToInstanceModal ref="addServerToInstanceModal" />
	<ContentUpdaterModal
		ref="incompatibilityWarningModal"
		:mode="contentInstallIncompatibilityWarningMode"
		:versions="contentInstallIncompatibilityWarningVersions"
		:current-game-version="contentInstallIncompatibilityWarningCurrentGameVersion"
		:current-loader="contentInstallIncompatibilityWarningCurrentLoader"
		current-version-id=""
		:is-app="true"
		:project-type="contentInstallIncompatibilityWarningProjectType"
		:project-icon-url="contentInstallIncompatibilityWarningProjectIconUrl"
		:project-name="contentInstallIncompatibilityWarningProjectName"
		:warning="contentInstallIncompatibilityWarningMessage"
		:action-loading="contentInstallIncompatibilityWarningInstalling"
		@update="handleContentInstallIncompatibilityWarningInstall"
		@cancel="handleContentInstallIncompatibilityWarningCancel"
	/>
	<ModpackAlreadyInstalledModal
		ref="contentInstallModpackAlreadyInstalledModal"
		@create-anyway="handleContentInstallModpackDuplicateCreateAnyway"
		@go-to-instance="handleContentInstallModpackDuplicateGoToInstance"
	/>
	<ServerPlayHandler ref="serverPlayHandler" />
	<SharedInstanceInviteHandler ref="sharedInstanceInviteHandler" />
	<SharedInstanceLockNotice ref="sharedInstanceLockNotice" />
	<InstallToPlayModal ref="installToPlayModal" :show-external-warnings="false" />
	<UpdateToPlayModal ref="updateToPlayModal" :show-external-warnings="false" />
	<GuideHubModal />
	<GuideSpotlightOverlay />
</template>

<style scoped>
.app-grid-layout,
.app-contents {
	--top-bar-height: 3rem;
	--left-bar-width: 4rem;
}

.app-grid-layout {
	display: grid;
	grid-template: 'status status' 'nav dummy';
	grid-template-columns: auto 1fr;
	grid-template-rows: auto minmax(0, 1fr);
	position: relative;
	/*z-index: 0; */
	background-color: var(--color-raised-bg);
	height: 100vh;
}

.app-grid-layout.is-splash-revealing {
	animation: splash-app-reveal 460ms cubic-bezier(0.22, 1, 0.36, 1) both;
	will-change: transform, opacity;
}

@keyframes splash-app-reveal {
	from {
		opacity: 0.65;
		transform: scale(0.98);
	}
	to {
		opacity: 1;
		transform: scale(1);
	}
}

@media (prefers-reduced-motion: reduce) {
	.app-grid-layout.is-splash-revealing {
		animation: none;
		will-change: auto;
	}
}

.app-grid-navbar {
	grid-area: nav;
	min-height: 0;
	position: relative;
	z-index: 2;

	& > :deep(*) {
		flex-shrink: 0;
	}
}

[data-tauri-drag-region-exclude] {
	-webkit-app-region: no-drag;
}

.app-contents {
	position: absolute;
	z-index: 1;
	left: var(--left-bar-width);
	top: var(--top-bar-height);
	right: 0;
	bottom: 0;
	height: calc(100vh - var(--top-bar-height));
	background-color: var(--color-bg);
	border-top-left-radius: var(--radius-xl);

	display: grid;
	grid-template-columns: 1fr 0px;
	/* The column itself opens and closes: the page narrows and widens in step
	 * with the sidebar sliding in, rather than jumping before or after it. The
	 * sidebar keeps its width and is uncovered by the column, which is the slide. */
	transition: grid-template-columns 0.42s var(--nm-sheet);

	&.sidebar-enabled {
		grid-template-columns: 1fr var(--right-bar-width);

		.app-sidebar {
			opacity: 1;
		}
	}

	@media (prefers-reduced-motion) {
		transition: none;

		.app-sidebar {
			transition: none;
		}
	}
}

:global(:root:is(.os-linux, .noctrinth-backdrop-active)) .app-contents {
	transition: none;
}

.loading-indicator-container {
	border-top-left-radius: var(--radius-xl);
	overflow: hidden;
}

.app-sidebar {
	opacity: 0;
	transition: opacity 0.32s ease;
}

.disable-advanced-rendering {
	&.app-contents::before {
		box-shadow: none;
	}

	& *,
	& :deep(*) {
		box-shadow: none !important;
		--tw-drop-shadow:;
	}
}

.app-viewport {
	flex-grow: 1;
	height: 100%;
	overflow: auto;
	overflow-x: hidden;
	overscroll-behavior: none;
	scrollbar-gutter: stable;
}

.app-contents::before {
	z-index: 30;
	content: '';
	position: fixed;
	left: var(--left-bar-width);
	top: var(--top-bar-height);
	right: calc(-1 * var(--left-bar-width));
	bottom: calc(-1 * var(--left-bar-width));
	border-radius: var(--radius-xl);
	box-shadow: 1px 1px 15px rgba(0, 0, 0, 0.1) inset;
	border-color: var(--surface-5);
	border-width: 1px;
	border-style: solid;
	pointer-events: none;
}

:global(:root.os-linux) .app-contents::before,
:global(:root.noctrinth-backdrop-active) .app-contents::before {
	box-shadow: none;
}

@keyframes pop {
	0% {
		scale: 0.5;
	}
	50% {
		opacity: 0.5;
	}
	100% {
		scale: 1.5;
	}
}

@media (prefers-reduced-motion: no-preference) {
	.nav-button-animated-enter-active {
		transition:
			transform 0.5s cubic-bezier(0.15, 1.4, 0.64, 0.96),
			scale 0.5s cubic-bezier(0.15, 1.4, 0.64, 0.96),
			translate 0.5s cubic-bezier(0.15, 1.4, 0.64, 0.96),
			opacity 0.5s cubic-bezier(0.15, 1.4, 0.64, 0.96);
	}

	.nav-button-animated-leave-active {
		transition:
			transform 0.25s ease,
			scale 0.25s ease,
			opacity 0.25s ease;
	}

	.nav-button-animated-enter-active {
		position: relative;
	}

	.nav-button-animated-enter-active::before {
		content: '';
		inset: 0;
		border-radius: 100vw;
		background-color: var(--color-brand-highlight);
		position: absolute;
		animation: pop 0.5s ease-in forwards;
		opacity: 0;
	}

	.nav-button-animated-enter-from {
		scale: 0.5;
		translate: -2rem 0;
		opacity: 0;
	}

	.nav-button-animated-leave-to {
		scale: 0.75;
		opacity: 0;
	}

	.fade-enter-active {
		transition: opacity 0.25s ease-in-out;
	}

	.fade-enter-from {
		opacity: 0;
	}
}
</style>
<style>
.os-theme-dark,
.os-theme-light {
	--os-handle-bg: var(--color-scrollbar) !important;
	--os-handle-bg-hover: var(--color-scrollbar) !important;
	--os-handle-bg-active: var(--color-scrollbar) !important;
}

.windows {
	.fake-appbar {
		height: 2.5rem !important;
	}

	.info-card {
		right: 22rem;
	}

	.profile-card {
		right: 8rem;
	}
}
</style>
