<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	CheckIcon,
	CompassIcon,
	CurseForgeIcon,
	ExternalIcon,
	FilterIcon,
	GlobeIcon,
	PlugIcon,
	PlusIcon,
	ServerStackIcon,
	SpinnerIcon,
	TrashIcon,
} from '@modrinth/assets'
import type {
	BrowseInstallContentType,
	CardAction,
	ComboboxOption,
	ProjectType,
	ServerContentEnvironment,
	Tags,
} from '@modrinth/ui'
import {
	BrowsePageLayout,
	BrowseSidebar,
	Button,
	Combobox,
	commonMessages,
	ContextMenu,
	CreationFlowModal,
	defineMessages,
	formatProjectTypeSentence,
	getHostingModEnvironmentOverride,
	getLatestMatchingInstallVersion,
	getProjectVersionFilterQuery,
	getSelectedInstallPreferences,
	getTargetInstallPreferences,
	injectNotificationManager,
	isServerContentEnvironmentProjectType,
	parseServerContentEnvironment,
	preferencesDiffer,
	provideBrowseManager,
	requestInstall,
	resolveInstallPlan,
	stripServerRuntimeInstallFilters,
	stripServerRuntimeInstallOverrides,
	useBrowseSearch,
	useDebugLogger,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import type { Ref } from 'vue'
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import type { LocationQuery } from 'vue-router'
import { useRoute, useRouter } from 'vue-router'

import FtbPlatformIcon from '@/assets/icons/ftb-platform.svg'
import ModrinthPlatformIcon from '@/assets/icons/modrinth-platform.svg'
import { useAppEvent } from '@/composables/use-app-event'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { ftbHit, ftbId, ftbProjectPath, ftbSearchPage, ftbVersions } from '@/features/ftb/queries'
import { get_project, get_search_results_v3, get_version_many } from '@/helpers/cache.js'
import {
	type BrowseSource,
	CURSEFORGE_PROJECT_TYPES,
	curseforgeCategoriesQueryOptions,
	curseforgeEnabled,
	curseforgeFilesIn,
	curseforgeIdOf,
	curseforgeKeys,
	curseforgeProjectQueryOptions,
	curseforgeSearch,
	isCurseforgeContent,
	isCurseforgeId,
} from '@/helpers/curseforge'
import { curseforgeSettings } from '@/helpers/curseforge-settings'
import {
	get as getInstance,
	get_content_items,
	get_installed_project_ids as getInstalledProjectIds,
	get_linked_modpack_content,
	getInstanceIconUrl,
	list as listInstances,
	remove_project,
} from '@/helpers/instance'
import { get_loader_versions as getLoaderManifest } from '@/helpers/metadata'
import { browseFiltersHidden } from '@/helpers/noctrinth-browse-ui'
import {
	invokePluginAction,
	pluginContentSources,
	searchPluginContentSource,
} from '@/helpers/noctrinth-plugins'
import { get as getSettings, set as setSettings } from '@/helpers/settings.ts'
import { get_categories, get_game_versions, get_loaders } from '@/helpers/tags'
import { get_instance_worlds } from '@/helpers/worlds'
import {
	instanceDetailQueryOptions,
	instanceKeys,
	instanceLinkedProjectQueryOptions,
} from '@/pages/instance/query-options'
import { injectContentInstall } from '@/providers/content-install'
import { injectServerInstall } from '@/providers/server-install'
import { type BreadcrumbDefinition, injectBreadcrumbManager } from '@/shared/breadcrumbs'
import { useCachedServerIcon } from '@/shared/composables/use-cached-server-icon'

import { provideServerInstallContent, useServerInstallContent } from './server-install-content'
import { useAppServerBrowse } from './use-app-server-browse'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const { installingServerProjects, playServerProject, showAddServerToInstanceModal } =
	injectServerInstall()
const { install: installVersion } = injectContentInstall()
const queryClient = useQueryClient()
const debugLog = useDebugLogger('Browse')

const router = useRouter()
const route = useRoute()
const displayedBrowseRoute = shallowRef(router.currentRoute.value)
watch(
	() => router.currentRoute.value,
	(nextRoute) => {
		if (nextRoute.path.startsWith('/browse/')) {
			displayedBrowseRoute.value = nextRoute
		}
	},
	{ immediate: true },
)
const breadcrumbMessages = defineMessages({
	discoverProjectType: {
		id: 'app.browse.discover-project-type',
		defaultMessage: 'Discover {projectType}',
	},
	discoverServers: {
		id: 'app.browse.discover-servers',
		defaultMessage: 'Discover servers',
	},
})
const breadcrumbLabel = computed(() => {
	const browseRoute = displayedBrowseRoute.value
	if (browseRoute.query.from === 'worlds' || browseRoute.params.projectType === 'server') {
		return formatMessage(breadcrumbMessages.discoverServers)
	}

	return formatMessage(breadcrumbMessages.discoverProjectType, {
		projectType: formatProjectTypeSentence(
			formatMessage,
			String(browseRoute.params.projectType ?? ''),
			2,
		),
	})
})
const appSettings = useAppSettings()
const browseRouteActive = computed(() => route.path.startsWith('/browse/'))
const serverSetupModalRef = ref<InstanceType<typeof CreationFlowModal> | null>(null)
const serverInstallContent = useServerInstallContent({ serverSetupModalRef })
provideServerInstallContent(serverInstallContent)
const {
	serverIdQuery,
	serverFlowFrom,
	isFromWorlds,
	isServerContext,
	isSetupServerContext,
	effectiveServerWorldId,
	serverContextServerData,
	serverContextPlatform,
	serverContentProjectIds,
	queuedServerInstallRootProjectIds,
	queuedServerInstallProjectIds,
	queuedServerInstallCount,
	selectedServerInstallProjects,
	isInstallingQueuedServerInstalls,
	queuedInstallProgress,
	serverBackUrl,
	serverBackLabel,
	serverBrowseHeading,
	clearQueuedServerInstalls,
	removeQueuedServerInstall,
	flushQueuedServerInstalls,
	discardQueuedServerInstallsAndBack,
	installQueuedServerInstallsAndBack,
	initServerContext,
	watchServerContextChanges,
	getServerProjectVersions,
	getServerUpdateChannel,
	enforceServerSetupRoute,
	getQueuedServerInstallPlans,
	setQueuedServerInstallPlans,
	resolveQueuedServerInstallPlan,
	activeServerModpackInstallProjectId,
	openServerModpackInstallFlow,
	onServerFlowHide,
	onServerFlowBack,
	handleServerModpackFlowCreate,
	markServerProjectInstalled,
} = serverInstallContent

const initialInstanceId = computed(() => String(route.query.i ?? ''))
const instanceQuery = useQuery(
	computed(() => ({
		...instanceDetailQueryOptions(initialInstanceId.value),
		enabled: !!initialInstanceId.value,
	})),
)
const instance = computed(() => instanceQuery.data.value ?? null)
const linkedInstanceProjectId = computed(() => instance.value?.link?.project_id ?? '')
const linkedInstanceProjectQuery = useQuery(
	computed(() => ({
		...instanceLinkedProjectQueryOptions(linkedInstanceProjectId.value),
		enabled: !!linkedInstanceProjectId.value,
	})),
)
const installedProjectIds: Ref<string[] | null> = ref(null)
const instanceHideInstalled = ref(route.query.ai === 'true')
const newlyInstalled = ref<string[]>([])
const newlyInstalledInstances = ref<Map<string, Set<string>>>(new Map())
const removingProjectIds = ref<Set<string>>(new Set())
const hiddenInstanceProjectIds = ref<Set<string>>(new Set())
const hiddenInstanceProjectIdsInitialized = ref(false)
const isServerInstance = computed(
	() => linkedInstanceProjectQuery.data.value?.minecraft_server != null,
)

const breadcrumbManager = injectBreadcrumbManager()
const instanceBreadcrumbDefinition = {
	slot: 'instance',
	id: () => `instance:${String(displayedBrowseRoute.value.query.i ?? '')}`,
	label: () => instance.value?.name ?? formatMessage(commonMessages.loadingLabel),
	visual: () => ({
		type: 'image' as const,
		src: getInstanceIconUrl(instance.value?.icon_path),
		alt: instance.value?.name,
		tintBy: String(displayedBrowseRoute.value.query.i ?? ''),
	}),
	to: () => {
		const instancePath = `/instance/${encodeURIComponent(
			String(displayedBrowseRoute.value.query.i ?? ''),
		)}`
		return displayedBrowseRoute.value.query.from === 'worlds'
			? `${instancePath}/worlds`
			: instancePath
	},
} satisfies BreadcrumbDefinition
const serversBreadcrumbDefinition = {
	slot: 'root',
	id: 'servers',
	label: 'Hosting',
	to: '/hosting/manage/',
	visual: { type: 'icon', component: ServerStackIcon },
} satisfies BreadcrumbDefinition
const serverBreadcrumbTo = ref(serverBackUrl.value)
watch(serverBackUrl, (value) => {
	if (route.path.startsWith('/browse/')) {
		serverBreadcrumbTo.value = value
	}
})
const serverIcon = useCachedServerIcon(() => String(displayedBrowseRoute.value.query.sid ?? ''))
const serverBreadcrumbDefinition = {
	slot: 'server',
	id: () => `server:${String(displayedBrowseRoute.value.query.sid ?? '')}`,
	label: () => serverContextServerData.value?.name ?? formatMessage(commonMessages.loadingLabel),
	visual: () => ({
		type: 'image' as const,
		src: serverIcon.value,
		alt: serverContextServerData.value?.name,
	}),
	to: serverBreadcrumbTo,
} satisfies BreadcrumbDefinition
const breadcrumbDefinition = {
	slot: 'browse',
	id: () =>
		`browse:${String(displayedBrowseRoute.value.params.projectType ?? '')}:${String(
			displayedBrowseRoute.value.query.i ?? '',
		)}:${String(displayedBrowseRoute.value.query.sid ?? '')}:${String(
			displayedBrowseRoute.value.query.from ?? '',
		)}`,
	label: breadcrumbLabel,
	to: () => displayedBrowseRoute.value.fullPath,
	visual: { type: 'icon', component: CompassIcon },
} satisfies BreadcrumbDefinition

function syncBreadcrumbs() {
	if (displayedBrowseRoute.value.query.i) {
		const instanceBreadcrumb = breadcrumbManager.reset(instanceBreadcrumbDefinition)
		breadcrumbManager.push(breadcrumbDefinition, { parent: instanceBreadcrumb })
		return
	}

	if (displayedBrowseRoute.value.query.sid) {
		const serversBreadcrumb = breadcrumbManager.reset(serversBreadcrumbDefinition)
		const serverBreadcrumb = breadcrumbManager.push(serverBreadcrumbDefinition, {
			parent: serversBreadcrumb,
		})
		breadcrumbManager.push(breadcrumbDefinition, { parent: serverBreadcrumb })
		return
	}

	breadcrumbManager.reset(breadcrumbDefinition)
}

watch(displayedBrowseRoute, syncBreadcrumbs, { immediate: true, flush: 'sync' })

debugLog('fetching tags (categories, loaders, gameVersions)')
const [categories, loaders, availableGameVersions] = await Promise.all([
	get_categories()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.Category[]>),
	get_loaders()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.Loader[]>),
	get_game_versions()
		.catch(handleError)
		.then(ref<Labrinth.Tags.v2.GameVersion[]>),
])

const tags: Ref<Tags> = computed(() => ({
	gameVersions: availableGameVersions.value ?? [],
	loaders: loaders.value ?? [],
	categories: categories.value ?? [],
}))

if (isFromWorlds.value && route.params.projectType !== 'server') {
	router.replace({
		path: '/browse/server',
		query: route.query,
	})
}

enforceServerSetupRoute(route.params.projectType as string | undefined)

const allInstalledIds = computed(
	() => new Set([...newlyInstalled.value, ...(installedProjectIds.value ?? [])]),
)

function syncHiddenInstanceProjectIds() {
	hiddenInstanceProjectIds.value = new Set([
		...(installedProjectIds.value ?? []),
		...newlyInstalled.value,
	])
	hiddenInstanceProjectIdsInitialized.value = true
}

watch(
	installedProjectIds,
	(ids) => {
		if (!ids) return
		if (!hiddenInstanceProjectIdsInitialized.value) {
			syncHiddenInstanceProjectIds()
		}
	},
	{ immediate: true },
)

watchServerContextChanges()

await initInstanceContext()

async function refreshInstalledProjectIds() {
	if (!route.query.i) {
		const instances = await queryClient
			.fetchQuery({
				networkMode: 'always' as const,
				queryKey: [...instanceKeys.all, 'installed-project-ids'],
				queryFn: listInstances,
				staleTime: 0,
			})
			.catch(handleError)
		if (!instances) return

		const ids = instances
			.map((gameInstance) => gameInstance.link?.project_id)
			.filter((id): id is string => !!id)
		debugLog('installedInstanceProjectIds loaded', { count: ids.length })
		installedProjectIds.value = ids
		return
	}

	if (route.query.from === 'worlds') {
		const targetInstanceId = route.query.i as string
		const worlds = await queryClient
			.fetchQuery({
				networkMode: 'always' as const,
				queryKey: instanceKeys.installedProjectIds(targetInstanceId, 'worlds'),
				queryFn: () => get_instance_worlds(targetInstanceId),
				staleTime: 0,
			})
			.catch(handleError)
		if (!worlds) return

		const serverProjectIds = worlds
			.filter((w) => w.type === 'server' && 'project_id' in w && w.project_id)
			.map((w) => (w as { project_id: string }).project_id)
		debugLog('installedServerProjectIds loaded', { count: serverProjectIds.length })
		installedProjectIds.value = serverProjectIds
		return
	}

	const targetInstanceId = route.query.i as string
	const ids = await queryClient
		.fetchQuery({
			networkMode: 'always' as const,
			queryKey: instanceKeys.installedProjectIds(targetInstanceId, 'content'),
			queryFn: () => getInstalledProjectIds(targetInstanceId),
			staleTime: 0,
		})
		.catch(handleError)
	if (!ids) return

	debugLog('installedProjectIds loaded', { count: ids.length })
	// Noctrinth's own: a CurseForge file's entry carries CurseForge's bare
	// numeric id, while a CurseForge search hit is `cf-<id>`; both forms are
	// kept so either one is recognised as installed.
	// A pack from a CurseForge zip records its files only by fingerprint, so
	// its listing is asked which CurseForge projects they are. A Modrinth
	// pack's files carry their ids, so it is not asked.
	const link = (await getInstance(targetInstanceId).catch(() => null))?.link
	const packContent =
		link && link.type !== 'modrinth_modpack'
			? await queryClient
					.fetchQuery({
						queryKey: instanceKeys.linkedContent(targetInstanceId),
						queryFn: () => get_linked_modpack_content(targetInstanceId),
						staleTime: 30_000,
					})
					.catch(() => null)
			: null
	installedProjectIds.value = [
		...ids,
		...ids.filter((id) => /^\d+$/.test(id)).map(curseforgeIdOf),
		...curseforgeFilesIn(packContent ?? []).map(([id]) => id),
	]
}

async function initInstanceContext() {
	debugLog('initInstanceContext', {
		queryI: route.query.i,
		queryAi: route.query.ai,
		querySid: route.query.sid,
		queryWid: route.query.wid,
		queryFrom: route.query.from,
	})
	await Promise.all([
		initServerContext(),
		refreshInstalledProjectIds(),
		route.query.i ? instanceQuery.suspense().catch(handleError) : Promise.resolve(),
	])

	if (route.query.i) {
		debugLog('instance loaded', {
			name: instance.value?.name,
			loader: instance.value?.loader,
			gameVersion: instance.value?.game_version,
		})

		if (instance.value?.link?.project_id) {
			await linkedInstanceProjectQuery.suspense().catch(handleError)
		}
	}
}

function setHideInstalledModpacks(value: boolean) {
	appSettings.hideInstalledModpacks = value
	getSettings()
		.then((settings) => {
			settings.hide_installed_modpacks = value
			return setSettings(settings)
		})
		.catch(handleError)
}

const hideInstalledModpacks = computed({
	get: () => appSettings.hideInstalledModpacks,
	set: (value: boolean) => setHideInstalledModpacks(value),
})

const instanceFilters = computed(() => {
	const filters = []

	if (instance.value && projectType.value !== 'resourcepack') {
		const isVanillaShader = projectType.value === 'shader' && instance.value.loader === 'vanilla'
		const gameVersion = instance.value.game_version
		if (gameVersion && !isVanillaShader) {
			filters.push({ type: 'game_version', option: gameVersion })
		}

		const platform = instance.value.loader
		const supportedModLoaders = ['fabric', 'forge', 'quilt', 'neoforge']

		if (platform && projectType.value === 'mod' && supportedModLoaders.includes(platform)) {
			filters.push({ type: 'mod_loader', option: platform })
		}
		if (isVanillaShader) {
			filters.push({ type: 'shader_loader', option: 'vanilla' })
		}

		if (isServerInstance.value) {
			filters.push({ type: 'environment', option: 'client' })
		}
	}

	if (
		(instance.value || projectType.value === 'modpack') &&
		(projectType.value === 'modpack' ? hideInstalledModpacks.value : instanceHideInstalled.value) &&
		hiddenInstanceProjectIds.value.size > 0
	) {
		for (const id of hiddenInstanceProjectIds.value) {
			filters.push({ type: 'project_id', option: `project_id:${id}`, negative: true })
		}
	}

	return filters
})

const showServerEnvironment = computed(() => isServerContext.value && !isSetupServerContext.value)
const serverEnvironment = ref<ServerContentEnvironment | null>(
	parseServerContentEnvironment(route.query.env),
)
watch(
	() => route.query.env,
	(value) => {
		serverEnvironment.value = parseServerContentEnvironment(value)
	},
)
const serverEnvironmentOverride = computed(() =>
	showServerEnvironment.value && projectType.value === 'mod'
		? getHostingModEnvironmentOverride(serverEnvironment.value)
		: isSetupServerContext.value
			? getHostingModEnvironmentOverride(null)
			: undefined,
)
const serverHideInstalled = ref(false)
const hideSelectedServerInstalls = ref(false)
if (route.query.shi) {
	serverHideInstalled.value = route.query.shi === 'true'
}
const hiddenServerContentProjectIds = ref<Set<string>>(new Set())
const hiddenServerContentProjectIdsInitialized = ref(false)

function syncHiddenServerContentProjectIds() {
	hiddenServerContentProjectIds.value = new Set(serverContentProjectIds.value)
	hiddenServerContentProjectIdsInitialized.value = true
}

watch(
	serverContentProjectIds,
	() => {
		if (!hiddenServerContentProjectIdsInitialized.value) {
			syncHiddenServerContentProjectIds()
		}
	},
	{ immediate: true },
)

const serverContextFilters = computed(() => {
	const filters: { type: string; option: string; negative?: boolean }[] = []
	if (!serverContextServerData.value) return filters
	const pt = projectType.value

	if (pt !== 'modpack' && !isSetupServerContext.value) {
		const gameVersion = serverContextPlatform.value.gameVersion
		if (gameVersion) filters.push({ type: 'game_version', option: gameVersion })

		const platform = serverContextPlatform.value.loader?.toLowerCase()
		if (pt === 'mod' && platform && ['fabric', 'forge', 'quilt', 'neoforge'].includes(platform))
			filters.push({ type: 'mod_loader', option: platform })
		if (pt === 'plugin' && platform && ['paper', 'purpur'].includes(platform))
			filters.push({ type: 'plugin_loader', option: platform })

		if (hideSelectedServerInstalls.value && queuedServerInstallProjectIds.value.size > 0) {
			for (const id of queuedServerInstallProjectIds.value) {
				filters.push({ type: 'project_id', option: `project_id:${id}`, negative: true })
			}
		}
	}

	if (pt === 'modpack') {
		filters.push({ type: 'environment', option: 'server' })

		if (hideInstalledModpacks.value && hiddenInstanceProjectIds.value.size > 0) {
			for (const id of hiddenInstanceProjectIds.value) {
				filters.push({ type: 'project_id', option: `project_id:${id}`, negative: true })
			}
		}
	}

	if (
		!isSetupServerContext.value &&
		serverHideInstalled.value &&
		hiddenServerContentProjectIds.value.size > 0
	) {
		for (const id of hiddenServerContentProjectIds.value) {
			filters.push({ type: 'project_id', option: `project_id:${id}`, negative: true })
		}
	}

	return filters
})

const combinedProvidedFilters = computed(() =>
	isServerContext.value ? serverContextFilters.value : instanceFilters.value,
)

const {
	serverPings,
	contextMenuRef,
	updateServerHits,
	getServerModpackContent,
	getServerCardActions,
	handleRightClick,
} = useAppServerBrowse({
	instance,
	isFromWorlds,
	allInstalledIds,
	newlyInstalled,
	installingServerProjects,
	playServerProject,
	showAddServerToInstanceModal,
	handleError,
	router,
})

const offline = ref(!navigator.onLine)
const handleOffline = () => {
	debugLog('went offline')
	offline.value = true
}
const handleOnline = () => {
	debugLog('went online')
	offline.value = false
}
window.addEventListener('offline', handleOffline)
window.addEventListener('online', handleOnline)

onBeforeUnmount(() => {
	window.removeEventListener('offline', handleOffline)
	window.removeEventListener('online', handleOnline)
})

const messages = defineMessages({
	addServersToInstance: {
		id: 'app.browse.add-servers-to-instance',
		defaultMessage: 'Adding server to instance',
	},
	projectActionsLabel: {
		id: 'app.browse.project-actions.label',
		defaultMessage: 'Project actions',
	},
	addToAnInstance: {
		id: 'app.browse.add-to-an-instance',
		defaultMessage: 'Add to an instance',
	},
	environmentProvidedByServer: {
		id: 'search.filter.locked.server-environment.title',
		defaultMessage: 'Only client-side mods can be added to the server instance',
	},
	gameVersionProvidedByServer: {
		id: 'search.filter.locked.server-game-version.title',
		defaultMessage: 'Game version is provided by the server',
	},
	modLoaderProvidedByServer: {
		id: 'search.filter.locked.server-loader.title',
		defaultMessage: 'Loader is provided by the server',
	},
	providedByServer: {
		id: 'search.filter.locked.server',
		defaultMessage: 'Provided by the server',
	},
	syncWithServer: {
		id: 'search.filter.locked.server.sync',
		defaultMessage: 'Sync with server',
	},
	gameVersionProvidedByInstance: {
		id: 'search.filter.locked.instance-game-version.title',
		defaultMessage: 'Game version is provided by the instance',
	},
	hideAddedServers: {
		id: 'app.browse.hide-added-servers',
		defaultMessage: 'Hide servers already added',
	},
	hideInstalledModpacks: {
		id: 'app.browse.hide-installed-modpacks',
		defaultMessage: 'Hide already installed',
	},
	installingToServer: {
		id: 'app.browse.server.installing',
		defaultMessage: 'Installing',
	},
	backToInstance: {
		id: 'app.browse.back-to-instance',
		defaultMessage: 'Back to instance',
	},
	serverInstanceContentWarning: {
		id: 'app.browse.server-instance-content-warning',
		defaultMessage:
			'Adding content may prevent you from joining this server. Any content you add will be removed when the managed server content is updated.',
	},
	modLoaderProvidedByInstance: {
		id: 'search.filter.locked.instance-loader.title',
		defaultMessage: 'Loader is provided by the instance',
	},
	modpacksProjectType: {
		id: 'app.browse.project-type.modpacks',
		defaultMessage: 'Modpacks',
	},
	pluginsProjectType: {
		id: 'app.browse.project-type.plugins',
		defaultMessage: 'Plugins',
	},
	modsProjectType: { id: 'app.browse.project-type.mods', defaultMessage: 'Mods' },
	resourcePacksProjectType: {
		id: 'app.browse.project-type.resource-packs',
		defaultMessage: 'Resource Packs',
	},
	dataPacksProjectType: {
		id: 'app.browse.project-type.data-packs',
		defaultMessage: 'Data Packs',
	},
	shadersProjectType: { id: 'app.browse.project-type.shaders', defaultMessage: 'Shaders' },
	serversProjectType: { id: 'app.browse.project-type.servers', defaultMessage: 'Servers' },
	providedByInstance: {
		id: 'search.filter.locked.instance',
		defaultMessage: 'Provided by the instance',
	},
	syncFilterButton: {
		id: 'search.filter.locked.instance.sync',
		defaultMessage: 'Sync with instance',
	},
	browseSourceLabel: {
		id: 'app.browse.source.label',
		defaultMessage: 'Where to browse',
	},
	showFiltersLabel: {
		id: 'app.browse.filters.show',
		defaultMessage: 'Show filters',
	},
	hideFiltersLabel: {
		id: 'app.browse.filters.hide',
		defaultMessage: 'Hide filters',
	},
})

const projectType = ref<ProjectType>(route.params.projectType as ProjectType)

// Noctrinth's own: CurseForge as a second place to browse. Only offered when
// the build has a key, only for the project types CurseForge has, and never
// while adding to a server, whose flow is Modrinth's from end to end.
type EffectiveBrowseSource = BrowseSource | 'ftb' | `plugin:${string}`

const availablePluginSources = computed(() =>
	isServerContext.value || route.query.i
		? []
		: pluginContentSources.value.filter((s) => s.projectTypes.includes(projectType.value)),
)

const ftbOffered = computed(
	() => projectType.value === 'modpack' && !isServerContext.value && !route.query.i,
)

const browseSourceOptions = computed<ComboboxOption<EffectiveBrowseSource>[]>(() => {
	const opts: ComboboxOption<EffectiveBrowseSource>[] = [
		{ value: 'modrinth', label: 'Modrinth', icon: ModrinthPlatformIcon },
	]
	if (curseforgeOffered.value) {
		opts.push({ value: 'curseforge', label: 'CurseForge', icon: CurseForgeIcon })
	}
	if (ftbOffered.value) opts.push({ value: 'ftb', label: 'Feed The Beast', icon: FtbPlatformIcon })
	for (const source of availablePluginSources.value) {
		opts.push({
			value: `plugin:${source.pluginId}`,
			label: source.label,
			icon: PlugIcon,
		})
	}
	return opts
})
const browseSource = ref<EffectiveBrowseSource>(
	route.query.src === 'ftb' && ftbOffered.value
		? 'ftb'
		: curseforgeEnabled() &&
			  (route.query.src === 'cf' ||
					(route.query.src === undefined && curseforgeSettings.defaultSource === 'curseforge'))
			? 'curseforge'
			: 'modrinth',
)
/** The source in the URL; only the one that is not the default is written. */
function sourceQuery(source: EffectiveBrowseSource) {
	if (source === 'ftb' || source.startsWith('plugin:')) return source
	if (source === curseforgeSettings.defaultSource) return undefined
	return source === 'curseforge' ? 'cf' : 'mr'
}
const curseforgeOffered = computed(
	() =>
		curseforgeEnabled() &&
		!isServerContext.value &&
		(CURSEFORGE_PROJECT_TYPES as readonly string[]).includes(projectType.value),
)
const activePluginSourceId = computed(
	() =>
		availablePluginSources.value.find(
			(source) => browseSource.value === `plugin:${source.pluginId}`,
		)?.pluginId ?? null,
)
const isFtb = computed(() => ftbOffered.value && browseSource.value === 'ftb')
watch(ftbOffered, (available) => {
	if (!available && browseSource.value === 'ftb') browseSource.value = 'modrinth'
})
const isCurseforge = computed(() => curseforgeOffered.value && browseSource.value === 'curseforge')
// The filters CurseForge can search by; every other one is hidden while
// browsing it rather than silently ignored. Categories are CurseForge's own,
// swapped in below.
const CURSEFORGE_FILTER_TYPES = ['game_version', 'mod_loader', 'modpack_loader']
const isCurseforgeFilterType = (id: string) =>
	CURSEFORGE_FILTER_TYPES.includes(id) || id.startsWith('category_')

// CurseForge's categories for the current type, in the shape the sidebar
// draws Modrinth's in, so the very same filter list shows them.
const curseforgeCategoriesQuery = useQuery(
	computed(() => ({
		...curseforgeCategoriesQueryOptions(projectType.value),
		enabled: isCurseforge.value,
	})),
)
// CurseForge's own categories, with their own names and pictures, in the
// shape the sidebar draws Modrinth's in.
const curseforgeCategories = computed(() => curseforgeCategoriesQuery.data.value ?? [])
const browseTags: Ref<Tags> = computed(() =>
	isCurseforge.value
		? {
				...tags.value,
				categories: curseforgeCategories.value.map((category) => ({
					icon: '',
					icon_url: category.iconUrl,
					name: category.name,
					project_type: projectType.value,
					header: 'categories',
				})),
			}
		: tags.value,
)

function resetInstanceContext() {
	debugLog('instance context removed, resetting')
	installedProjectIds.value = null
	instanceHideInstalled.value = false
	newlyInstalled.value = []
	newlyInstalledInstances.value = new Map()
	removingProjectIds.value = new Set()
	hiddenInstanceProjectIds.value = new Set()
	hiddenInstanceProjectIdsInitialized.value = false
	// isServerInstance and the breadcrumbs follow the route by themselves; the
	// old reset here named a breadcrumb that no longer exists and threw.
	void refreshInstalledProjectIds()
}

watch(
	() => route.params.projectType as ProjectType,
	async (newType) => {
		if (!browseRouteActive.value) {
			return
		}
		if (isSetupServerContext.value) {
			enforceServerSetupRoute(newType)
			if (!['modpack', 'mod', 'plugin', 'datapack'].includes(newType)) return
		}

		if (!newType || newType === projectType.value) return

		debugLog('projectType route param changed', { from: projectType.value, to: newType })
		projectType.value = newType
	},
)

watch(
	[serverEnvironment, projectType, showServerEnvironment],
	([environment, type, show]) => {
		if (!show || !browseRouteActive.value) return
		if (type !== 'modpack' && isServerContentEnvironmentProjectType(environment, type)) return
		router.replace({
			path: '/browse/mod',
			query: { ...route.query, env: environment ?? undefined },
		})
	},
	{ immediate: true },
)

watch(
	() => route.query.i,
	async (nextInstanceId, previousInstanceId) => {
		if (!route.path.startsWith('/browse') || nextInstanceId === previousInstanceId) return
		if (!nextInstanceId) {
			resetInstanceContext()
			return
		}

		installedProjectIds.value = null
		hiddenInstanceProjectIdsInitialized.value = false
		await Promise.all([instanceQuery.suspense().catch(handleError), refreshInstalledProjectIds()])
		if (instance.value?.link?.project_id) {
			await linkedInstanceProjectQuery.suspense().catch(handleError)
		}
	},
)

const selectableProjectTypes = computed(() => {
	let dataPacks = false,
		mods = false,
		modpacks = false

	if (instance.value) {
		if (
			availableGameVersions.value &&
			availableGameVersions.value.findIndex((x) => x.version === instance.value?.game_version) <=
				availableGameVersions.value.findIndex((x) => x.version === '1.13') &&
			!isServerInstance.value
		) {
			dataPacks = true
		}

		if (instance.value.loader !== 'vanilla') {
			mods = true
		}
	} else {
		dataPacks = true
		mods = true
		modpacks = true
	}

	const params: LocationQuery = {}

	if (route.query.i) params.i = route.query.i
	if (route.query.ai) params.ai = route.query.ai
	if (route.query.from) params.from = route.query.from
	if (route.query.sid) params.sid = route.query.sid
	if (effectiveServerWorldId.value) params.wid = effectiveServerWorldId.value
	if (showServerEnvironment.value && serverEnvironment.value) params.env = serverEnvironment.value

	const queryString = new URLSearchParams(params as Record<string, string>).toString()
	const suffix = queryString ? `?${queryString}` : ''

	if (isSetupServerContext.value) {
		return [
			{ label: formatMessage(messages.modpacksProjectType), href: `/browse/modpack${suffix}` },
			{ label: formatMessage(messages.modsProjectType), href: `/browse/mod${suffix}` },
			{ label: formatMessage(messages.pluginsProjectType), href: `/browse/plugin${suffix}` },
			{ label: formatMessage(messages.dataPacksProjectType), href: `/browse/datapack${suffix}` },
		]
	}

	if (isServerContext.value) {
		const shownForEnvironment = (type: string) =>
			isServerContentEnvironmentProjectType(serverEnvironment.value, type)
		return [
			{ label: formatMessage(messages.modsProjectType), href: `/browse/mod${suffix}` },
			{
				label: formatMessage(messages.pluginsProjectType),
				href: `/browse/plugin${suffix}`,
				shown:
					shownForEnvironment('plugin') &&
					tags.value.loaders.some(
						(loader) =>
							loader.name === serverContextPlatform.value.loader?.toLowerCase() &&
							loader.supported_project_types.includes('plugin'),
					),
			},
			{
				label: formatMessage(messages.resourcePacksProjectType),
				href: `/browse/resourcepack${suffix}`,
				shown: shownForEnvironment('resourcepack'),
			},
			{
				label: formatMessage(messages.dataPacksProjectType),
				href: `/browse/datapack${suffix}`,
				shown: shownForEnvironment('datapack'),
			},
			{
				label: formatMessage(messages.shadersProjectType),
				href: `/browse/shader${suffix}`,
				shown: shownForEnvironment('shader'),
			},
		]
	}

	if (isFromWorlds.value) {
		return [{ label: formatMessage(messages.serversProjectType), href: `/browse/server${suffix}` }]
	}

	return [
		{
			label: formatMessage(messages.modpacksProjectType),
			href: `/browse/modpack${suffix}`,
			shown: modpacks,
		},
		{ label: formatMessage(messages.modsProjectType), href: `/browse/mod${suffix}`, shown: mods },
		{
			label: formatMessage(messages.resourcePacksProjectType),
			href: `/browse/resourcepack${suffix}`,
		},
		{
			label: formatMessage(messages.dataPacksProjectType),
			href: `/browse/datapack${suffix}`,
			shown: dataPacks,
		},
		{ label: formatMessage(messages.shadersProjectType), href: `/browse/shader${suffix}` },
		{
			label: formatMessage(messages.serversProjectType),
			href: `/browse/server${suffix}`,
			shown: !instance.value,
		},
	]
})

const installContext = computed(() => {
	if (isServerContext.value && serverContextServerData.value) {
		return {
			name: serverContextServerData.value.name,
			loader: serverContextPlatform.value.loader ?? '',
			gameVersion: serverContextPlatform.value.gameVersion ?? '',
			serverId: serverIdQuery.value,
			upstream: serverContextServerData.value.upstream,
			iconSrc: null as string | null,
			isMedal: serverContextServerData.value.is_medal,
			backUrl: serverBackUrl.value,
			backLabel: serverBackLabel.value,
			heading: serverBrowseHeading.value,
			queuedCount: queuedServerInstallCount.value,
			selectedProjects: selectedServerInstallProjects.value,
			isInstallingSelected: isInstallingQueuedServerInstalls.value,
			skipNonEssentialWarnings: appSettings.skipNonEssentialWarnings,
			installProgress: queuedInstallProgress.value,
			clearQueued: clearQueuedServerInstalls,
			clearSelected: clearQueuedServerInstalls,
			onBack: flushQueuedServerInstalls,
			discardSelectedAndBack: discardQueuedServerInstallsAndBack,
			installSelected: installQueuedServerInstallsAndBack,
		}
	}
	if (instance.value) {
		return {
			name: instance.value.name,
			loader: instance.value.loader,
			gameVersion: instance.value.game_version,
			iconSrc: getInstanceIconUrl(instance.value.icon_path),
			backUrl: `/instance/${encodeURIComponent(instance.value.id)}${isFromWorlds.value ? '/worlds' : ''}`,
			backLabel: formatMessage(messages.backToInstance),
			heading: formatMessage(
				isFromWorlds.value ? messages.addServersToInstance : commonMessages.installingContentLabel,
			),
			warning:
				isServerInstance.value && instance.value.loader !== 'vanilla' && !isFromWorlds.value
					? formatMessage(messages.serverInstanceContentWarning)
					: undefined,
		}
	}
	return null
})

const installingProjectIds = ref<Set<string>>(new Set())

function setProjectInstalling(projectId: string, installing: boolean) {
	const next = new Set(installingProjectIds.value)
	if (installing) {
		next.add(projectId)
	} else {
		next.delete(projectId)
	}
	installingProjectIds.value = next
}

const serverInstallQueue = {
	get: getQueuedServerInstallPlans,
	set: setQueuedServerInstallPlans,
}

function getCurrentSelectedInstallPreferences(projectTypeValue: string) {
	return getSelectedInstallPreferences({
		contentType: projectTypeValue,
		selectedFilters: searchState.currentFilters.value,
		providedFilters: combinedProvidedFilters.value,
		overriddenProvidedFilterTypes: searchState.overriddenProvidedFilterTypes.value,
	})
}

function getServerInstallTargetPreferences(contentType: BrowseInstallContentType) {
	if (isSetupServerContext.value) return {}
	return getTargetInstallPreferences(
		{
			gameVersion: serverContextPlatform.value.gameVersion,
			loader: serverContextPlatform.value.loader,
		},
		contentType,
	)
}

function getInstanceInstallTargetPreferences(projectTypeValue: string) {
	return getTargetInstallPreferences(
		{
			gameVersion: instance.value?.game_version,
			loader: instance.value?.loader,
		},
		projectTypeValue,
	)
}

async function getInstallProjectVersions(projectId: string) {
	const project = await get_project(projectId, 'must_revalidate')
	return (await get_version_many(
		project.versions,
		'must_revalidate',
	)) as Labrinth.Versions.v2.Version[]
}

async function chooseInstanceInstallVersion(
	project: Labrinth.Search.v3.ResultSearchProject,
	projectTypeValue: string,
) {
	const targetInstance = instance.value
	if (!targetInstance) {
		return { versionId: null as string | null }
	}

	const selectedPreferences = getCurrentSelectedInstallPreferences(projectTypeValue)
	const targetPreferences = getInstanceInstallTargetPreferences(projectTypeValue)
	if (!preferencesDiffer(selectedPreferences, targetPreferences)) {
		return { versionId: null as string | null }
	}

	const selectedVersion = getLatestMatchingInstallVersion(
		await getInstallProjectVersions(project.project_id),
		selectedPreferences,
		targetInstance.update_channel,
	)

	if (!selectedVersion) {
		return { versionId: null as string | null }
	}

	return { versionId: selectedVersion.id }
}

async function chooseFilterMatchingInstallVersion(
	project: Labrinth.Search.v3.ResultSearchProject,
	projectTypeValue: string,
) {
	const plan = await resolveInstallPlan({
		project: {
			project_id: project.project_id,
			title: project.title,
			icon_url: project.icon_url,
		},
		contentType: projectTypeValue as BrowseInstallContentType,
		selectedFilters: searchState.currentFilters.value,
		providedFilters: combinedProvidedFilters.value,
		overriddenProvidedFilterTypes: searchState.overriddenProvidedFilterTypes.value,
		targetPreferences: {},
		getProjectVersions: getInstallProjectVersions,
	})

	return { versionId: plan.versionId }
}

function getCardActions(
	result: Labrinth.Search.v3.ResultSearchProject,
	currentProjectType: string,
): CardAction[] {
	if (result.project_id.startsWith('plugin:')) {
		const item = (
			result as typeof result & {
				pluginItem?: { sourceId: string; projectId: string; installable: boolean }
			}
		).pluginItem
		const source = availablePluginSources.value.find(({ pluginId }) => pluginId === item?.sourceId)
		if (!item?.installable || !source?.installAction) return []
		const { pluginId, installAction } = source
		return [
			{
				key: 'install',
				label: formatMessage(commonMessages.installButton),
				icon: PlusIcon,
				type: 'outlined',
				color: 'brand',
				onClick: () => invokePluginAction(pluginId, installAction, { projectId: item.projectId }),
			},
		]
	}
	if (currentProjectType === 'server') {
		return getServerCardActions(result)
	}

	if (ftbId(result.project_id) !== null || isCurseforgeId(result.project_id)) {
		return getExternalSourceCardActions(result, currentProjectType)
	}

	const projectResult = result as Labrinth.Search.v3.ResultSearchProject & {
		installed?: boolean
		installing?: boolean
	}
	const isInstalled =
		projectResult.installed ||
		allInstalledIds.value.has(projectResult.project_id || '') ||
		serverContentProjectIds.value.has(projectResult.project_id || '') ||
		serverContextServerData.value?.upstream?.project_id === projectResult.project_id
	const isInstalling =
		installingProjectIds.value.has(projectResult.project_id) ||
		activeServerModpackInstallProjectId.value === projectResult.project_id
	const showAsInstalled =
		isInstalled && currentProjectType !== 'modpack' && !isSetupServerContext.value

	if (
		isServerContext.value &&
		['modpack', 'mod', 'plugin', 'datapack', 'resourcepack', 'shader'].includes(currentProjectType)
	) {
		const isQueued =
			!isSetupServerContext.value &&
			queuedServerInstallProjectIds.value.has(projectResult.project_id)
		const isQueuedRoot =
			!isSetupServerContext.value &&
			queuedServerInstallRootProjectIds.value.has(projectResult.project_id)
		const isInstallingSelection = isInstallingQueuedServerInstalls.value
		const showAsInstalling = isInstalling || (isInstallingSelection && isQueuedRoot)
		const validatingInstall =
			isInstalling && currentProjectType !== 'modpack' && !isInstallingSelection
		const installLabel = showAsInstalled
			? commonMessages.installedLabel
			: isQueued
				? showAsInstalling
					? validatingInstall
						? commonMessages.validatingLabel
						: messages.installingToServer
					: commonMessages.selectedLabel
				: showAsInstalling
					? validatingInstall
						? commonMessages.validatingLabel
						: messages.installingToServer
					: commonMessages.installButton
		return [
			{
				key: 'install',
				label: formatMessage(installLabel),
				icon: showAsInstalling ? SpinnerIcon : isQueued || showAsInstalled ? CheckIcon : PlusIcon,
				iconClass: showAsInstalling ? 'animate-spin' : undefined,
				disabled:
					showAsInstalled || isInstalling || isInstallingSelection || (isQueued && !isQueuedRoot),
				color: isQueued && !showAsInstalling ? 'green' : 'brand',
				type: 'outlined',
				onClick: async () => {
					if (isQueuedRoot) {
						removeQueuedServerInstall(projectResult.project_id)
						return
					}
					if (isQueued) return

					const contentType = currentProjectType as BrowseInstallContentType
					const isModpack = contentType === 'modpack'
					const shouldShowInstalling = isModpack || !isQueued
					if (shouldShowInstalling) {
						setProjectInstalling(projectResult.project_id, true)
					}
					try {
						const plan = await requestInstall({
							project: projectResult,
							contentType,
							mode: isModpack || isSetupServerContext.value ? 'immediate' : 'queue',
							selectedFilters: isModpack
								? []
								: stripServerRuntimeInstallFilters(searchState.currentFilters.value),
							providedFilters: isModpack ? [] : combinedProvidedFilters.value,
							overriddenProvidedFilterTypes: isModpack
								? []
								: stripServerRuntimeInstallOverrides(
										searchState.overriddenProvidedFilterTypes.value,
									),
							targetPreferences: getServerInstallTargetPreferences(contentType),
							updateChannel: await getServerUpdateChannel(),
							getProjectVersions: getInstallProjectVersions,
							queue: serverInstallQueue,
							install: (plan) =>
								openServerModpackInstallFlow({
									projectId: plan.projectId,
									contentType: plan.contentType,
									versionId: plan.versionId,
									name: plan.project.name,
									iconUrl: plan.project.icon_url ?? undefined,
								}),
						})
						if (!isModpack && !isSetupServerContext.value)
							await resolveQueuedServerInstallPlan(plan)
					} catch (err) {
						if (!isModpack) removeQueuedServerInstall(projectResult.project_id)
						handleError(err as Error)
					} finally {
						if (shouldShowInstalling) {
							setProjectInstalling(projectResult.project_id, false)
						}
					}
				},
			},
		]
	}

	const isModpack = projectResult.project_types?.includes('modpack')
	const shouldUseInstallIcon = !!instance.value || isModpack
	const isRemoving = removingProjectIds.value.has(projectResult.project_id)
	const canRemove = showAsInstalled && canRemoveNewlyInstalled(projectResult.project_id)

	return [
		{
			key: 'install',
			label: formatMessage(
				isRemoving
					? commonMessages.removeButton
					: isInstalling
						? messages.installingToServer
						: showAsInstalled
							? commonMessages.installedLabel
							: shouldUseInstallIcon
								? commonMessages.installButton
								: messages.addToAnInstance,
			),
			icon: isInstalling || isRemoving ? SpinnerIcon : showAsInstalled ? CheckIcon : PlusIcon,
			iconClass: isInstalling || isRemoving ? 'animate-spin' : undefined,
			hoverLabel: canRemove && !isRemoving ? formatMessage(commonMessages.removeButton) : undefined,
			hoverIcon: canRemove && !isRemoving ? TrashIcon : undefined,
			hoverColor: canRemove && !isRemoving ? 'red' : undefined,
			disabled: (showAsInstalled && !canRemove) || isInstalling || isRemoving,
			color: isRemoving ? 'red' : 'brand',
			type: 'outlined',
			onClick: async () => {
				if (canRemove) {
					await removeNewlyInstalledProject(projectResult)
					return
				}
				setProjectInstalling(projectResult.project_id, true)
				try {
					const selectedInstall = instance.value
						? await chooseInstanceInstallVersion(projectResult, currentProjectType)
						: isModpack
							? await chooseFilterMatchingInstallVersion(projectResult, currentProjectType)
							: { versionId: null as string | null }
					if (selectedInstall === null) {
						setProjectInstalling(projectResult.project_id, false)
						return
					}
					const selectedPreferences = getCurrentSelectedInstallPreferences(currentProjectType)
					await installVersion(
						projectResult.project_id,
						selectedInstall.versionId,
						instance.value ? instance.value.id : null,
						'SearchCard',
						(versionId, installedProjectIds, targetInstanceId) => {
							setProjectInstalling(projectResult.project_id, false)
							if (versionId) {
								onSearchResultsInstalled(
									installedProjectIds ?? [projectResult.project_id],
									targetInstanceId ?? instance.value?.id,
								)
							}
						},
						(profile) => {
							router.push(`/instance/${profile}`)
						},
						{
							preferredLoader: instance.value?.loader ?? selectedPreferences.loaders?.[0],
							preferredGameVersion:
								instance.value?.game_version ?? selectedPreferences.gameVersions?.[0],
						},
					)
				} catch (err) {
					setProjectInstalling(projectResult.project_id, false)
					handleError(err)
				}
			},
		},
	]
}

/**
 * Noctrinth's own: the install button on a CurseForge result.
 *
 * It goes through the same install flow a Modrinth result does, so the user
 * gets the same instance picker with its compatibility and "already
 * installed" checks, the same incompatible-version warning, and a modpack
 * becomes a new instance through the CurseForge pack installer.
 */
function getExternalSourceCardActions(
	result: Labrinth.Search.v3.ResultSearchProject,
	currentProjectType: string,
): CardAction[] {
	const projectResult = result as Labrinth.Search.v3.ResultSearchProject & { installed?: boolean }
	const isModpack = currentProjectType === 'modpack'
	const isInstalling = installingProjectIds.value.has(projectResult.project_id)
	const isRemoving = removingProjectIds.value.has(projectResult.project_id)
	const isInstalled =
		!isModpack && (projectResult.installed || allInstalledIds.value.has(projectResult.project_id))
	const shouldUseInstallIcon = !!instance.value || isModpack
	const canRemove = isInstalled && canRemoveNewlyInstalled(projectResult.project_id)

	return [
		{
			key: 'install',
			label: formatMessage(
				isRemoving
					? commonMessages.removeButton
					: isInstalling
						? messages.installingToServer
						: isInstalled
							? commonMessages.installedLabel
							: shouldUseInstallIcon
								? commonMessages.installButton
								: messages.addToAnInstance,
			),
			icon: isInstalling || isRemoving ? SpinnerIcon : isInstalled ? CheckIcon : PlusIcon,
			iconClass: isInstalling || isRemoving ? 'animate-spin' : undefined,
			hoverLabel: canRemove && !isRemoving ? formatMessage(commonMessages.removeButton) : undefined,
			hoverIcon: canRemove && !isRemoving ? TrashIcon : undefined,
			hoverColor: canRemove && !isRemoving ? 'red' : undefined,
			disabled: (isInstalled && !canRemove) || isInstalling || isRemoving,
			color: isRemoving ? 'red' : 'brand',
			type: 'outlined',
			onClick: async () => {
				if (canRemove) {
					await removeNewlyInstalledProject(projectResult)
					return
				}
				setProjectInstalling(projectResult.project_id, true)
				try {
					const selectedPreferences = getCurrentSelectedInstallPreferences(currentProjectType)
					await installVersion(
						projectResult.project_id,
						null,
						instance.value ? instance.value.id : null,
						'SearchCard',
						(versionId, installedProjectIds, targetInstanceId) => {
							setProjectInstalling(projectResult.project_id, false)
							if (versionId) {
								onSearchResultsInstalled(
									installedProjectIds ?? [projectResult.project_id],
									targetInstanceId ?? instance.value?.id,
								)
							}
						},
						(profile) => {
							router.push(`/instance/${encodeURIComponent(profile)}`)
						},
						{
							preferredLoader: instance.value?.loader ?? selectedPreferences.loaders?.[0],
							preferredGameVersion:
								instance.value?.game_version ?? selectedPreferences.gameVersions?.[0],
						},
					)
				} catch (err) {
					setProjectInstalling(projectResult.project_id, false)
					handleError(err)
				}
			},
		},
	]
}

/** Loads a CurseForge project's page ahead of a click on its card. */
// Only a card the pointer rests on is loaded ahead, not every card it crosses.
let hoverPrefetchTimer: ReturnType<typeof setTimeout> | undefined
function prefetchCurseforgeProject(result: Labrinth.Search.v3.ResultSearchProject) {
	clearTimeout(hoverPrefetchTimer)
	if (!isCurseforgeId(result.project_id)) return
	hoverPrefetchTimer = setTimeout(
		() => void queryClient.prefetchQuery(curseforgeProjectQueryOptions(result.project_id)),
		250,
	)
}

function onSearchResultInstalled(id: string) {
	if (isServerContext.value) {
		markServerProjectInstalled(id)
		return
	}
	if (!newlyInstalled.value.includes(id)) {
		newlyInstalled.value = [...newlyInstalled.value, id]
	}
}

function onSearchResultsInstalled(ids: string[], targetInstanceId?: string) {
	if (isServerContext.value) {
		for (const id of ids) {
			markServerProjectInstalled(id)
		}
		return
	}
	const expandedIds = Array.from(
		new Set([...ids, ...ids.filter((id) => /^\d+$/.test(id)).map(curseforgeIdOf)]),
	)
	newlyInstalled.value = Array.from(new Set([...newlyInstalled.value, ...expandedIds]))
	if (targetInstanceId) {
		const next = new Map(newlyInstalledInstances.value)
		for (const id of expandedIds) {
			const instanceIds = new Set(next.get(id) ?? [])
			instanceIds.add(targetInstanceId)
			next.set(id, instanceIds)
		}
		newlyInstalledInstances.value = next
	}
}

function setProjectRemoving(projectId: string, removing: boolean) {
	const next = new Set(removingProjectIds.value)
	if (removing) next.add(projectId)
	else next.delete(projectId)
	removingProjectIds.value = next
}

async function removeNewlyInstalledProject(
	projectResult: Labrinth.Search.v3.ResultSearchProject & { installed?: boolean },
) {
	const projectId = projectResult.project_id
	const instanceIds = Array.from(newlyInstalledInstances.value.get(projectId) ?? [])
	if (instanceIds.length === 0 || removingProjectIds.value.has(projectId)) return

	const isCurseforgeProject = isCurseforgeId(projectId)
	const matchingIds = new Set<string>([projectId])
	if (isCurseforgeProject) {
		matchingIds.add(projectId.slice(3))
	}

	setProjectRemoving(projectId, true)
	try {
		for (const targetInstanceId of instanceIds) {
			const items = await get_content_items(targetInstanceId, 'bypass')
			const matchingPaths = items
				.filter((item) => {
					const itemId = item.project?.id
					if (!itemId || !item.file_path) return false
					if (itemId === projectId) return true
					return (
						isCurseforgeProject && isCurseforgeContent(item) && curseforgeIdOf(itemId) === projectId
					)
				})
				.map((item) => item.file_path)
			for (const filePath of matchingPaths) {
				await remove_project(targetInstanceId, filePath)
			}
			await Promise.all([
				queryClient.invalidateQueries({
					queryKey: instanceKeys.installedProjectIds(targetInstanceId, 'content'),
				}),
				queryClient.invalidateQueries({
					queryKey: instanceKeys.content(targetInstanceId),
				}),
			])
		}

		projectResult.installed = false
		newlyInstalled.value = newlyInstalled.value.filter((id) => !matchingIds.has(id))
		const nextInstances = new Map(newlyInstalledInstances.value)
		for (const id of matchingIds) {
			nextInstances.delete(id)
		}
		newlyInstalledInstances.value = nextInstances
		if (installedProjectIds.value) {
			installedProjectIds.value = installedProjectIds.value.filter((id) => !matchingIds.has(id))
		}
	} catch (err) {
		handleError(err as Error)
	} finally {
		setProjectRemoving(projectId, false)
	}
}

function canRemoveNewlyInstalled(projectId: string): boolean {
	const targetInstances = newlyInstalledInstances.value.get(projectId)
	return !!targetInstances && targetInstances.size > 0
}

/**
 * Noctrinth's own: the same search, asked of CurseForge.
 *
 * Paging, sort and the typed query come from the very request string a
 * Modrinth search is sent; filters are read from the structured list instead,
 * since CurseForge only understands a game version and loaders. What comes
 * back is already in Labrinth's search-hit shape, so the cards cannot tell.
 */
async function searchCurseforge(requestParams: string) {
	const params = new URLSearchParams(requestParams.replace(/^\?/, ''))
	const provided = combinedProvidedFilters.value.filter(
		(filter) => !searchState.overriddenProvidedFilterTypes.value.includes(filter.type),
	)
	const filters = [
		...searchState.currentFilters.value.filter(
			(filter) => !provided.some((p) => p.type === filter.type),
		),
		...provided,
	].filter((filter) => !filter.negative)
	const optionsOf = (...types: string[]) =>
		filters.filter((filter) => types.includes(filter.type)).map((filter) => filter.option)
	const categoryIds = filters
		.filter((filter) => filter.type.startsWith('category_'))
		.map((filter) => curseforgeCategories.value.find((c) => c.name === filter.option)?.id)
		.filter((id): id is number => id !== undefined)

	const query = {
		query: params.get('query'),
		project_type: projectType.value,
		game_versions: optionsOf('game_version'),
		loaders: optionsOf('mod_loader', 'modpack_loader'),
		category_ids: categoryIds,
		sort: params.get('index') ?? 'relevance',
		offset: Number(params.get('offset') ?? 0),
		limit: Number(params.get('limit') ?? 20),
	}
	const results = await queryClient.fetchQuery({
		queryKey: ['search', 'curseforge', query],
		queryFn: () => curseforgeSearch(query),
		staleTime: 30_000,
	})
	// So a project's page can draw its header the moment its card is clicked.
	for (const hit of results.hits) {
		queryClient.setQueryData(curseforgeKeys.summary(hit.project_id), hit)
	}

	const installedIds = new Set([...newlyInstalled.value, ...(installedProjectIds.value ?? [])])
	// CurseForge's search cannot leave projects out, so "hide installed" drops
	// them from the page it answered, which then holds fewer than asked for.
	const hideInstalled =
		(instance.value || projectType.value === 'modpack') &&
		(projectType.value === 'modpack' ? hideInstalledModpacks.value : instanceHideInstalled.value)
	const hits = hideInstalled
		? results.hits.filter((hit) => !hiddenInstanceProjectIds.value.has(hit.project_id))
		: results.hits
	return {
		projectHits: hits.map((hit) => ({
			...hit,
			// CurseForge counts likes, not followers, so the card shows none.
			follows: undefined as unknown as number,
			installed: projectType.value !== 'modpack' && installedIds.has(hit.project_id),
		})),
		serverHits: [],
		total_hits: results.total_hits,
		per_page: results.hits_per_page,
	}
}

async function searchPluginSource(pluginId: string, requestParams: string) {
	const sp = new URLSearchParams(requestParams.replace(/^\?/, ''))
	const result = await searchPluginContentSource(pluginId, {
		query: sp.get('query') ?? '',
		projectType: projectType.value,
		offset: Number(sp.get('offset') ?? 0) || 0,
		limit: Number(sp.get('limit') ?? 20) || 20,
		sort: sp.get('index') ?? undefined,
	})
	const hits = (result.hits ?? []).map((hit) => ({
		project_id: `plugin:${pluginId}:${hit.id}`,
		pluginItem: { sourceId: pluginId, projectId: hit.id, installable: hit.installable === true },
		external_url: hit.external_url,
		slug: hit.slug ?? hit.id,
		project_type: hit.project_type ?? projectType.value,
		name: hit.title,
		summary: hit.description ?? '',
		icon_url: hit.icon_url ?? null,
		author: hit.author ?? '',
		downloads: hit.downloads ?? 0,
		follows: hit.follows ?? 0,
		categories: hit.categories ?? [],
		display_categories: hit.categories ?? [],
		loaders: hit.loaders ?? [],
		versions: [],
		date_created: hit.date_created ?? '',
		date_modified: hit.date_modified ?? '',
		client_side: 'unknown',
		server_side: 'unknown',
	})) as unknown as (Labrinth.Search.v3.ResultSearchProject & { installed?: boolean })[]
	return {
		projectHits: hits,
		serverHits: [],
		total_hits: result.total_hits ?? hits.length,
		per_page: result.limit ?? 20,
	}
}

let ftbSearchController: AbortController | undefined
onBeforeUnmount(() => ftbSearchController?.abort())

async function searchFtb(requestParams: string) {
	ftbSearchController?.abort()
	ftbSearchController = new AbortController()
	const params = new URLSearchParams(requestParams.replace(/^\?/, ''))
	const offset = Number(params.get('offset') ?? 0)
	const limit = Math.min(20, Number(params.get('limit') || 20))
	const query = params.get('query')?.trim() ?? ''
	const { packs, total } = await ftbSearchPage(queryClient, {
		query,
		updated: params.get('index') === 'updated',
		offset,
		limit,
		signal: ftbSearchController.signal,
	})
	return {
		projectHits: packs.filter((pack) => !pack.private && ftbVersions(pack).length > 0).map(ftbHit),
		serverHits: [],
		total_hits: total,
		per_page: limit,
	}
}

async function search(requestParams: string) {
	if (isFtb.value) return searchFtb(requestParams)
	if (activePluginSourceId.value) {
		return await searchPluginSource(activePluginSourceId.value, requestParams)
	}
	if (isCurseforge.value) {
		return await searchCurseforge(requestParams)
	}
	debugLog('searching v3', requestParams)
	const isServer = projectType.value === 'server'

	const rawResults = await queryClient.fetchQuery({
		networkMode: 'always' as const,
		queryKey: ['search', 'v3', requestParams],
		queryFn: () =>
			get_search_results_v3(requestParams, 'must_revalidate') as Promise<{
				result: Labrinth.Search.v3.SearchResults & {
					hits: (Labrinth.Search.v3.ResultSearchProject & { installed?: boolean })[]
				}
			} | null>,
		staleTime: 30_000,
	})

	if (!rawResults) {
		return {
			projectHits: [],
			serverHits: [],
			total_hits: 0,
			per_page: 20,
		}
	}

	for (const hit of rawResults.result.hits) {
		for (const identifier of [hit.project_id, hit.slug]) {
			if (identifier) {
				queryClient.setQueryData(['projects', 'summary', identifier], hit)
			}
		}
	}

	if (isServer) {
		const hits = rawResults.result.hits ?? []
		updateServerHits(hits)
		return {
			projectHits: [],
			serverHits: hits,
			total_hits: rawResults.result.total_hits ?? 0,
			per_page: rawResults.result.hits_per_page,
		}
	}

	const hits = rawResults.result.hits.map((hit) => {
		const mapped: Labrinth.Search.v3.ResultSearchProject & { installed?: boolean } = {
			...hit,
		}

		if (instance.value || isServerContext.value || projectType.value === 'modpack') {
			const installedIds =
				isServerContext.value && projectType.value !== 'modpack'
					? serverContentProjectIds.value
					: new Set([...newlyInstalled.value, ...(installedProjectIds.value ?? [])])
			mapped.installed = installedIds.has(hit.project_id)
		}

		return mapped
	})

	return {
		projectHits: hits,
		serverHits: [],
		total_hits: rawResults.result.total_hits,
		per_page: rawResults.result.hits_per_page,
	}
}

const lockedFilterMessages = computed(() => ({
	gameVersion: formatMessage(
		isServerContext.value
			? messages.gameVersionProvidedByServer
			: messages.gameVersionProvidedByInstance,
	),
	modLoader: formatMessage(
		isServerContext.value
			? messages.modLoaderProvidedByServer
			: messages.modLoaderProvidedByInstance,
	),
	environment: formatMessage(messages.environmentProvidedByServer),
	syncButton: formatMessage(
		isServerContext.value ? messages.syncWithServer : messages.syncFilterButton,
	),
	providedBy: formatMessage(
		isServerContext.value ? messages.providedByServer : messages.providedByInstance,
	),
}))

const sourcePageSizes = computed(() =>
	isFtb.value
		? [5, 10, 15, 20]
		: isCurseforge.value
			? [5, 10, 15, 20, 50]
			: [5, 10, 15, 20, 50, 100],
)
const searchState = useBrowseSearch({
	searchAlternateLayout: true,
	maxResultsOptions: sourcePageSizes,
	projectType,
	tags: browseTags,
	active: browseRouteActive,
	providedFilters: combinedProvidedFilters,
	environmentOverride: serverEnvironmentOverride,
	search,
	persistentQueryParams: ['i', 'ai', 'shi', 'env', 'sid', 'wid', 'from', 'src'],
	getExtraQueryParams: () => ({
		src: sourceQuery(browseSource.value),
		sid: serverIdQuery.value || undefined,
		wid: effectiveServerWorldId.value || undefined,
		ai: instanceHideInstalled.value ? 'true' : undefined,
		shi: serverHideInstalled.value ? 'true' : undefined,
		env: (showServerEnvironment.value && serverEnvironment.value) || undefined,
	}),
})

watch(
	[
		() => searchState.query.value,
		() =>
			searchState.isServerType.value
				? searchState.serverCurrentFilters.value
				: searchState.currentFilters.value,
		() => projectType.value,
	],
	() => {
		if (isServerContext.value && projectType.value !== 'modpack') {
			syncHiddenServerContentProjectIds()
		} else if (instance.value || projectType.value === 'modpack') {
			syncHiddenInstanceProjectIds()
		}
	},
	{ deep: true },
)

watch(browseSource, async (source) => {
	if (source !== 'ftb') ftbSearchController?.abort()
	if (
		source === 'ftb' &&
		!['relevance', 'updated'].includes(searchState.effectiveCurrentSortType.value.name)
	) {
		const relevance = searchState.effectiveSortTypes.value.find(({ name }) => name === 'relevance')
		if (relevance) searchState.effectiveCurrentSortType.value = relevance
	}
	// The two have different categories, so none carries over; and pages do
	// not line up between them, so a switch starts from the top.
	searchState.currentFilters.value = searchState.currentFilters.value.filter(
		(filter) => !filter.type.startsWith('category_'),
	)
	await searchState.setPage(1)
	// The search only reruns by itself when its request changes, and the
	// source is not part of the request, so it is rerun here.
	await router.replace({
		query: { ...route.query, src: sourceQuery(source) },
	})
	await searchState.refreshSearch()
})

watch(queuedServerInstallCount, (count) => {
	if (count === 0) {
		hideSelectedServerInstalls.value = false
	}
})

if (instance.value?.game_version) {
	const gv = instance.value.game_version
	const alreadyHasGv = searchState.serverCurrentFilters.value.some(
		(f) => f.type === 'server_game_version' && f.option === gv,
	)
	if (!alreadyHasGv) {
		searchState.serverCurrentFilters.value.push({ type: 'server_game_version', option: gv })
	}
}

const clientFilterPreselectedInstanceId = ref<string | null>(null)
watch(
	[instance, projectType],
	([currentInstance, type]) => {
		if (currentInstance?.shared_instance?.role !== 'member' || type !== 'mod') return
		if (clientFilterPreselectedInstanceId.value === currentInstance.id) return
		clientFilterPreselectedInstanceId.value = currentInstance.id
		if (searchState.currentFilters.value.some((f) => f.type === 'environment')) return
		searchState.currentFilters.value.push({
			type: 'environment',
			option: 'client',
			negative: false,
		})
	},
	{ immediate: true },
)

watch(
	[availablePluginSources, () => route.query.src],
	([sources, requestedSource]) => {
		const match = sources.find((source) => requestedSource === `plugin:${source.pluginId}`)
		if (match) browseSource.value = `plugin:${match.pluginId}`
		else if (browseSource.value.startsWith('plugin:') && !activePluginSourceId.value)
			browseSource.value = 'modrinth'
	},
	{ immediate: true },
)

void searchState.refreshSearch()

useAppEvent('instance', async (event) => {
	if (event.event === 'created' || event.event === 'removed') {
		if (!route.query.i) {
			await refreshInstalledProjectIds()
			if (projectType.value === 'modpack') {
				if (event.event === 'removed') {
					syncHiddenInstanceProjectIds()
				}
				await searchState.refreshSearch()
			}
		}
	}

	if (instance.value && event.instance_id === instance.value.id && event.event === 'synced') {
		await refreshInstalledProjectIds()
		await searchState.refreshSearch()
	}
})

function getProjectBrowseQuery() {
	if (!browseRouteActive.value) {
		return undefined
	}
	if (!installContext.value) return undefined
	return {
		...route.query,
		b: route.fullPath,
	}
}

const advancedFiltersCollapsed = computed({
	get: () => appSettings.advancedFiltersCollapsed,
	set: (value) => {
		appSettings.advancedFiltersCollapsed = value
		getSettings()
			.then((settings) => {
				settings.advanced_filters_collapsed = value
				return setSettings(settings)
			})
			.catch(handleError)
	},
})

const dismissedPhotosensitivityFilterWarning = computed({
	get: () => appSettings.dismissedPhotosensitivityFilterWarning,
	set: (value) => {
		appSettings.dismissedPhotosensitivityFilterWarning = value
		getSettings()
			.then((settings) => {
				settings.dismissed_photosensitivity_filter_warning = value
				return setSettings(settings)
			})
			.catch(handleError)
	},
})

provideBrowseManager({
	tags: browseTags,
	projectType,
	...searchState,
	advancedFiltersCollapsed,
	dismissedPhotosensitivityFilterWarning,
	getProjectLink: (result: Labrinth.Search.v3.ResultSearchProject) => {
		if (result.project_id.startsWith('plugin:')) {
			const url = (result as typeof result & { external_url?: string }).external_url
			return url?.startsWith('https://') ? url : undefined
		}
		const packId = ftbId(result.project_id)
		if (packId !== null) return { path: ftbProjectPath(packId), query: getProjectBrowseQuery() }
		return {
			path: isCurseforgeId(result.project_id)
				? `/curseforge/${result.project_id}`
				: `/project/${result.project_id ?? result.slug}`,
			query: {
				...getProjectBrowseQuery(),
				...getProjectVersionFilterQuery({
					contentType: projectType.value,
					selectedFilters: searchState.currentFilters.value,
					providedFilters: combinedProvidedFilters.value,
					overriddenProvidedFilterTypes: searchState.overriddenProvidedFilterTypes.value,
				}),
			},
		}
	},
	onProjectHover: prefetchCurseforgeProject,
	maxResultsOptions: sourcePageSizes,
	getServerProjectLink: (result: Labrinth.Search.v3.ResultSearchProject) => ({
		path: `/project/${result.slug ?? result.project_id}`,
		query: getProjectBrowseQuery(),
	}),
	selectableProjectTypes,
	showProjectTypeTabs: computed(() => true),
	variant: 'app',
	getCardActions,
	installContext,
	providedFilters: combinedProvidedFilters,
	serverEnvironment,
	showServerEnvironment,
	hiddenFilterTypes: computed(() => {
		if (isFtb.value || activePluginSourceId.value)
			return searchState.filters.value.map(({ id }) => id)
		if (isCurseforge.value)
			return searchState.filters.value
				.map(({ id }) => id)
				.filter((id) => !isCurseforgeFilterType(id))
		return showServerEnvironment.value ? ['environment'] : []
	}),
	effectiveSortTypes: computed(() =>
		activePluginSourceId.value
			? searchState.effectiveSortTypes.value.filter(({ name }) =>
					['relevance', 'updated', 'downloads', 'newest'].includes(name),
				)
			: isFtb.value
				? searchState.effectiveSortTypes.value.filter(({ name }) =>
						['relevance', 'updated'].includes(name),
					)
				: searchState.effectiveSortTypes.value,
	),
	hideInstalled: computed({
		get: () => {
			if (projectType.value === 'modpack') return hideInstalledModpacks.value
			if (isServerContext.value) return serverHideInstalled.value
			return instanceHideInstalled.value
		},
		set: (val: boolean) => {
			if (projectType.value === 'modpack') {
				hideInstalledModpacks.value = val
				if (val) syncHiddenInstanceProjectIds()
				return
			}
			if (isServerContext.value) {
				serverHideInstalled.value = val
				if (val) syncHiddenServerContentProjectIds()
			} else {
				instanceHideInstalled.value = val
				if (val) syncHiddenInstanceProjectIds()
			}
		},
	}),
	showHideInstalled: computed(
		() =>
			!isFtb.value &&
			!activePluginSourceId.value &&
			(projectType.value === 'modpack' ||
				(isServerContext.value && projectType.value !== 'modpack') ||
				!!instance.value),
	),
	hideInstalledLabel: computed(() =>
		formatMessage(
			isFromWorlds.value
				? messages.hideAddedServers
				: projectType.value === 'modpack'
					? messages.hideInstalledModpacks
					: commonMessages.hideInstalledContentLabel,
		),
	),
	hideSelected: hideSelectedServerInstalls,
	showHideSelected: computed(
		() =>
			isServerContext.value &&
			projectType.value !== 'modpack' &&
			queuedServerInstallCount.value > 0,
	),
	hideSelectedLabel: computed(() => formatMessage(commonMessages.hideSelectedContentLabel)),
	onInstalled: onSearchResultInstalled,
	serverPings,
	getServerModpackContent,
	onContextMenu: (event, result) => {
		if (!result.project_id.startsWith('plugin:') && ftbId(result.project_id) === null) {
			handleRightClick(event, result)
		}
	},
	offline,
	lockedFilterMessages,
})
</script>

<template>
	<div data-guide="browse-page" class="flex flex-col gap-2 p-6">
		<BrowsePageLayout>
			<template
				v-if="curseforgeOffered || ftbOffered || availablePluginSources.length > 0"
				#tabs-end
			>
				<div data-guide="browse-source" class="shrink-0">
					<Combobox
						v-model="browseSource"
						:options="browseSourceOptions"
						:aria-label="formatMessage(messages.browseSourceLabel)"
						show-icon-in-selected
						trigger-size="sm"
						trigger-type="base"
						dropdown-align="right"
						:dropdown-min-width="190"
						class="!w-auto shrink-0"
						trigger-class="!rounded-full !px-3.5"
					/>
				</div>
			</template>
			<template v-if="!isFtb && !activePluginSourceId" #toolbar-actions>
				<Button
					data-guide="browse-filter-toggle"
					:type="browseFiltersHidden ? 'outlined' : 'base'"
					size="md"
					:aria-pressed="!browseFiltersHidden"
					@click="browseFiltersHidden = !browseFiltersHidden"
				>
					<FilterIcon class="size-4" aria-hidden="true" />
					<span>{{
						formatMessage(
							browseFiltersHidden ? messages.showFiltersLabel : messages.hideFiltersLabel,
						)
					}}</span>
					<span
						v-if="browseFiltersHidden && searchState.currentFilters.value.length > 0"
						class="ml-0.5 rounded-full bg-brand-highlight px-1.5 py-0.5 text-[11px] font-semibold text-brand tabular-nums"
					>
						{{ searchState.currentFilters.value.length }}
					</span>
				</Button>
			</template>
			<template #after>
				<ContextMenu ref="contextMenuRef" :label="formatMessage(messages.projectActionsLabel)">
					<template #open_link="{ option }">
						<GlobeIcon /> {{ option.label }} <ExternalIcon />
					</template>
				</ContextMenu>
			</template>
		</BrowsePageLayout>
		<CreationFlowModal
			v-if="isServerContext && serverFlowFrom !== 'onboarding'"
			ref="serverSetupModalRef"
			:type="serverFlowFrom === 'reset-server' ? 'reset-server' : 'server-onboarding'"
			:available-loaders="['vanilla', 'fabric', 'neoforge', 'forge', 'quilt', 'paper', 'purpur']"
			:show-snapshot-toggle="true"
			:on-back="onServerFlowBack"
			:get-project-versions="getServerProjectVersions"
			:get-loader-manifest="getLoaderManifest"
			@hide="onServerFlowHide"
			@browse-modpacks="() => {}"
			@create="handleServerModpackFlowCreate"
		/>
		<Teleport v-if="browseRouteActive" to="#sidebar-teleport-target">
			<div v-if="!isFtb && !activePluginSourceId" data-guide="browse-filters">
				<BrowseSidebar />
			</div>
		</Teleport>
	</div>
</template>
