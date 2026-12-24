import type { Labrinth } from '@modrinth/api-client'
import {
	BookmarkIcon,
	CheckIcon,
	ClipboardCopyIcon,
	CurseForgeIcon,
	DownloadIcon,
	GlobeIcon,
	HeartIcon,
	PlugIcon,
	PlusIcon,
	SpinnerIcon,
	StarIcon,
	TrashIcon,
} from '@modrinth/assets'
import type {
	BrowseHit,
	BrowseInstallCapability,
	BrowseInstallContentType,
	BrowseInstallState,
	BrowseProjectTypeLink,
	BrowseSearchResults,
	BrowseTags,
	BrowseToggle,
	ButtonMenuOption,
	CardAction,
	ComboboxOption,
	ServerInstallRequest,
} from '@modrinth/ui'
import {
	alternateSearchLayout,
	commonMessages,
	defineMessages,
	getLatestMatchingInstallVersion,
	getProjectVersionFilterQuery,
	getSelectedInstallPreferences,
	getTargetInstallPreferences,
	injectNotificationManager,
	isServerContentEnvironmentProjectType,
	preferencesDiffer,
	provideBrowseManager,
	resolveInstallPlan,
	serverLockedFilterMessages,
	useBrowseViewState,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { useEventListener } from '@vueuse/core'
import type { Ref } from 'vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import FtbPlatformIcon from '@/assets/icons/ftb-platform.svg'
import ModrinthPlatformIcon from '@/assets/icons/modrinth-platform.svg'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { ftbHit, ftbId, ftbProjectPath, ftbSearchPage, ftbVersions } from '@/features/ftb/queries'
import { instanceKeys } from '@/features/instances/queries'
import { useAppSettingsPatch } from '@/features/settings/use-app-settings-patch'
import { get_project, get_search_results_v3, get_version_many } from '@/helpers/cache.js'
import {
	type BrowseSource,
	CURSEFORGE_PROJECT_TYPES,
	curseforgeCategoriesQueryOptions,
	curseforgeEnabled,
	curseforgeFilesQueryOptions,
	curseforgeIdOf,
	curseforgeKeys,
	curseforgeNumericId,
	curseforgeProjectQueryOptions,
	curseforgeSearch,
	type CurseforgeSearchHit,
	isCurseforgeContent,
	isCurseforgeId,
	useCurseforgeFavorites,
} from '@/helpers/curseforge'
import { curseforgeSettings } from '@/helpers/curseforge-settings'
import { get_content_items, remove_project } from '@/helpers/instance'
import { followProject, getUserFollowedProjects, unfollowProject } from '@/helpers/modrinth-api'
import { get as getCreds } from '@/helpers/mr_auth.ts'
import {
	invokePluginAction,
	pluginContentSources,
	searchPluginContentSource,
} from '@/helpers/noctrinth-plugins'
import { openExternalUrl } from '@/platform/external-links'
import { injectContentInstall } from '@/providers/content-install'
import { injectServerInstall } from '@/providers/server-install'

import { downloadProjectFileToDisk } from './download-project-file'
import { browseTagsQueryOptions, installedProjectIdsQueryOptions, settleQuery } from './queries'
import type { AppBrowseTargets } from './use-app-browse-targets'
import { useAppServerBrowse } from './use-app-server-browse'

export type EffectiveBrowseSource = BrowseSource | 'ftb' | `plugin:${string}`

const CURSEFORGE_FILTER_TYPES = ['game_version', 'mod_loader', 'modpack_loader']
const isCurseforgeFilterType = (id: string) =>
	CURSEFORGE_FILTER_TYPES.includes(id) || id.startsWith('category_')

interface ProjectTypeTab {
	label: string
	type: string
	shown?: boolean
}

const SERVER_INSTALL_TYPES: BrowseInstallContentType[] = [
	'modpack',
	'mod',
	'plugin',
	'datapack',
	'resourcepack',
	'shader',
]

const messages = defineMessages({
	addToAnInstance: {
		id: 'app.browse.add-to-an-instance',
		defaultMessage: 'Add to an instance',
	},
	chooseVersion: {
		id: 'browse.install.choose-version',
		defaultMessage: 'Choose version',
	},
	environmentProvidedByServer: {
		id: 'search.filter.locked.server-environment.title',
		defaultMessage: 'Only client-side mods can be added to the server instance',
	},
	gameVersionProvidedByInstance: {
		id: 'search.filter.locked.instance-game-version.title',
		defaultMessage: 'Game version is provided by the instance',
	},
	modLoaderProvidedByInstance: {
		id: 'search.filter.locked.instance-loader.title',
		defaultMessage: 'Loader is provided by the instance',
	},
	providedByInstance: {
		id: 'search.filter.locked.instance',
		defaultMessage: 'Provided by the instance',
	},
	syncFilterButton: {
		id: 'search.filter.locked.instance.sync',
		defaultMessage: 'Sync with instance',
	},
	hideAddedServers: {
		id: 'app.browse.hide-added-servers',
		defaultMessage: 'Hide servers already added',
	},
	hideInstalledModpacks: {
		id: 'app.browse.hide-installed-modpacks',
		defaultMessage: 'Hide already installed',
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
	saveToCollection: {
		id: 'app.browse.context.save-to-collection',
		defaultMessage: 'Save to collection',
	},
	signInToFollow: {
		id: 'app.project.sign-in-to-follow',
		defaultMessage: 'Sign in to follow',
	},
	signInToSave: {
		id: 'app.collection.save-button.sign-in',
		defaultMessage: 'Sign in to Modrinth to save projects.',
	},
	downloadFile: {
		id: 'app.browse.context.download-file',
		defaultMessage: 'Download file…',
	},
	downloadUnavailable: {
		id: 'app.browse.context.download-unavailable',
		defaultMessage: 'No downloadable file was found for this project.',
	},
	downloadSaved: {
		id: 'app.browse.context.download-saved',
		defaultMessage: 'File downloaded',
	},
	openOnCurseforge: {
		id: 'app.browse.context.open-on-curseforge',
		defaultMessage: 'Open on CurseForge',
	},
	addFavorite: {
		id: 'app.curseforge.project.add-favorite',
		defaultMessage: 'Add to favorites',
	},
	removeFavorite: {
		id: 'app.curseforge.project.remove-favorite',
		defaultMessage: 'Remove from favorites',
	},
	linkCopied: {
		id: 'app.project.copy-link.copied',
		defaultMessage: 'Link copied to clipboard',
	},
})

export function useBrowseTags() {
	const { handleError } = injectNotificationManager()
	const tagsQuery = useQuery(browseTagsQueryOptions())

	watch(tagsQuery.error, (error) => {
		if (error) handleError(error)
	})

	const tags = computed<BrowseTags>(() => ({
		categories: tagsQuery.data.value?.categories ?? [],
		loaders: tagsQuery.data.value?.loaders ?? [],
		gameVersions: tagsQuery.data.value?.gameVersions ?? [],
	}))

	return {
		tags,
		ready: () => settleQuery(tagsQuery),
	}
}

async function getInstallProjectVersions(projectId: string) {
	const project = await get_project(projectId, 'must_revalidate')
	return (await get_version_many(
		project.versions,
		'must_revalidate',
	)) as Labrinth.Versions.v2.Version[]
}

const prefetchingInstallVersions = new Set<string>()

function prefetchInstallProjectVersions(projectId: string) {
	if (prefetchingInstallVersions.has(projectId)) return
	prefetchingInstallVersions.add(projectId)
	getInstallProjectVersions(projectId)
		.catch(() => {})
		.finally(() => prefetchingInstallVersions.delete(projectId))
}

export function useAppBrowseManager({
	tags,
	targets,
	openSaveToCollection,
}: {
	tags: Readonly<Ref<BrowseTags>>
	targets: AppBrowseTargets
	openSaveToCollection?: (projectId: string, projectTitle: string, event?: MouseEvent) => void
}) {
	const { formatMessage } = useVIntl()
	const { handleError, addNotification } = injectNotificationManager()
	const curseforgeFavorites = useCurseforgeFavorites()
	const currentUserId = ref<string | null>(null)
	const followedProjectIds = ref<Set<string>>(new Set())

	void getCreds()
		.then(async (creds) => {
			if (!creds) return
			currentUserId.value = creds.user_id
			const followed = await getUserFollowedProjects(creds.user_id).catch(() => [])
			followedProjectIds.value = new Set(followed.map((p) => p.id))
		})
		.catch(() => {})
	const { installingServerProjects, playServerProject, showAddServerToInstanceModal } =
		injectServerInstall()
	const { install: installVersion } = injectContentInstall()
	const queryClient = useQueryClient()
	const route = useRoute()
	const router = useRouter()
	const appSettings = useAppSettings()
	const patchSettings = useAppSettingsPatch()

	const { active, projectType, server, instanceTarget, serverFilters, providedFilters, target } =
		targets
	const { serverInstall } = server
	const { instance, isServerInstance } = instanceTarget
	const isServerContext = server.isServerContext
	const isSetup = serverInstall.isSetup
	const isFromWorlds = server.isFromWorlds

	const appServerBrowse = useAppServerBrowse({
		instance,
		isFromWorlds,
		allInstalledIds: instanceTarget.installedIds,
		markInstalled: instanceTarget.markInstalled,
		installingServerProjects,
		playServerProject,
		showAddServerToInstanceModal,
		handleError,
		router,
	})

	const offline = ref(!navigator.onLine)
	useEventListener(window, 'offline', () => (offline.value = true))
	useEventListener(window, 'online', () => (offline.value = false))

	const newlyInstalled = ref<string[]>([])
	const newlyInstalledInstances = ref<Map<string, Set<string>>>(new Map())
	const removingProjectIds = ref<Set<string>>(new Set())

	watch(
		() => instance.value?.id,
		() => {
			newlyInstalled.value = []
			newlyInstalledInstances.value = new Map()
			removingProjectIds.value = new Set()
		},
	)

	const availablePluginSources = computed(() =>
		isServerContext.value || route.query.i
			? []
			: pluginContentSources.value.filter((s) => s.projectTypes.includes(projectType.value)),
	)

	const ftbOffered = computed(
		() => projectType.value === 'modpack' && !isServerContext.value && !route.query.i,
	)

	const curseforgeOffered = computed(
		() =>
			curseforgeEnabled() &&
			!isServerContext.value &&
			(CURSEFORGE_PROJECT_TYPES as readonly string[]).includes(projectType.value),
	)

	const browseSourceOptions = computed<ComboboxOption<EffectiveBrowseSource>[]>(() => {
		const opts: ComboboxOption<EffectiveBrowseSource>[] = [
			{ value: 'modrinth', label: 'Modrinth', icon: ModrinthPlatformIcon },
		]
		if (curseforgeOffered.value) {
			opts.push({ value: 'curseforge', label: 'CurseForge', icon: CurseForgeIcon })
		}
		if (ftbOffered.value) {
			opts.push({ value: 'ftb', label: 'Feed The Beast', icon: FtbPlatformIcon })
		}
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

	function sourceQuery(source: EffectiveBrowseSource) {
		if (source === 'ftb' || source.startsWith('plugin:')) return source
		if (source === curseforgeSettings.defaultSource) return undefined
		return source === 'curseforge' ? 'cf' : 'mr'
	}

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

	const isCurseforge = computed(
		() => curseforgeOffered.value && browseSource.value === 'curseforge',
	)

	const effectiveSourceKey = computed(() =>
		isFtb.value
			? 'ftb'
			: activePluginSourceId.value
				? `plugin:${activePluginSourceId.value}`
				: isCurseforge.value
					? 'curseforge'
					: 'v3',
	)

	const curseforgeCategoriesQuery = useQuery(
		computed(() => ({
			...curseforgeCategoriesQueryOptions(projectType.value),
			enabled: isCurseforge.value,
		})),
	)
	const curseforgeCategories = computed(() => curseforgeCategoriesQuery.data.value ?? [])

	const effectiveTags = computed<BrowseTags>(() =>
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

	const sourcePageSizes = computed(() =>
		isFtb.value
			? [5, 10, 15, 20]
			: isCurseforge.value
				? [5, 10, 15, 20, 50]
				: [5, 10, 15, 20, 50, 100],
	)

	let ftbSearchController: AbortController | undefined
	let hoverPrefetchTimer: ReturnType<typeof setTimeout> | undefined
	onBeforeUnmount(() => {
		ftbSearchController?.abort()
		clearTimeout(hoverPrefetchTimer)
	})

	function prefetchCurseforgeProject(hit: BrowseHit) {
		clearTimeout(hoverPrefetchTimer)
		if (document.documentElement.classList.contains('os-linux') || !isCurseforgeId(hit.project_id))
			return
		hoverPrefetchTimer = setTimeout(
			() => void queryClient.prefetchQuery(curseforgeProjectQueryOptions(hit.project_id)),
			250,
		)
	}

	async function searchModrinth(params: string): Promise<BrowseSearchResults> {
		const response = (await get_search_results_v3(params, 'must_revalidate')) as {
			result: Labrinth.Search.v3.SearchResults
		} | null
		const hits = response?.result.hits ?? []
		for (const hit of hits) {
			for (const identifier of [hit.project_id, hit.slug]) {
				if (identifier) queryClient.setQueryData(['projects', 'summary', identifier], hit)
			}
		}
		return { hits, total_hits: response?.result.total_hits ?? 0 }
	}

	async function searchCurseforge(requestParams: string): Promise<BrowseSearchResults> {
		const params = new URLSearchParams(requestParams.replace(/^\?/, ''))
		const provided = providedFilters.value.filter(
			(filter) => !view.overriddenProvidedFilterTypes.value.includes(filter.type),
		)
		const filters = [
			...view.filters.value.filter((filter) => !provided.some((p) => p.type === filter.type)),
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
		for (const hit of results.hits) {
			queryClient.setQueryData(curseforgeKeys.summary(hit.project_id), hit)
		}

		const hideInstalled =
			(instance.value || projectType.value === 'modpack') &&
			(projectType.value === 'modpack'
				? instanceTarget.hideInstalledModpacks.value
				: instanceTarget.hideInstalled.value)
		const filtered = hideInstalled
			? results.hits.filter(
					(hit) =>
						!instanceTarget.hiddenIds.value.has(hit.project_id) &&
						!instanceTarget.hiddenIds.value.has(hit.project_id.slice(3)),
				)
			: results.hits
		return {
			hits: filtered.map((hit) => ({
				...hit,
				follows: undefined as unknown as number,
			})),
			total_hits: results.total_hits,
		}
	}

	async function searchPluginSource(
		pluginId: string,
		requestParams: string,
	): Promise<BrowseSearchResults> {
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
		})) as unknown as BrowseHit[]
		return {
			hits,
			total_hits: result.total_hits ?? hits.length,
		}
	}

	async function searchFtb(requestParams: string): Promise<BrowseSearchResults> {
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
			hits: packs.filter((pack) => !pack.private && ftbVersions(pack).length > 0).map(ftbHit),
			total_hits: total,
		}
	}

	async function searchOnce(params: string): Promise<BrowseSearchResults> {
		if (isFtb.value) return searchFtb(params)
		if (activePluginSourceId.value) return searchPluginSource(activePluginSourceId.value, params)
		if (isCurseforge.value) return searchCurseforge(params)
		return searchModrinth(params)
	}

	async function search(params: string): Promise<BrowseSearchResults> {
		let response = await searchOnce(params)
		if (response.total_hits === 0 && active.value) {
			const searchParams = new URLSearchParams(params.replace(/^\?/, ''))
			const alternate = alternateSearchLayout(searchParams.get('query') ?? '')
			if (alternate) {
				searchParams.set('query', alternate)
				const prefix = params.startsWith('?') ? '?' : ''
				try {
					const retry = await searchOnce(prefix + searchParams.toString())
					if (retry.total_hits > 0) response = retry
				} catch {
					// Keep zero-hit response if alternate-layout retry fails
				}
			}
		}
		return response
	}

	const projectTypeTabs = computed<ProjectTypeTab[]>(() => {
		const tab = (label: string, type: string, shown?: boolean) => ({ label, type, shown })
		const shownForEnvironment = (type: string) =>
			isServerContentEnvironmentProjectType(serverFilters.environment.value, type)

		if (isSetup.value) {
			return [
				tab(formatMessage(messages.modpacksProjectType), 'modpack'),
				tab(formatMessage(messages.modsProjectType), 'mod'),
				tab(formatMessage(messages.pluginsProjectType), 'plugin', shownForEnvironment('plugin')),
				tab(
					formatMessage(messages.dataPacksProjectType),
					'datapack',
					shownForEnvironment('datapack'),
				),
			]
		}

		if (isServerContext.value) {
			const serverLoader = server.platform.value.loader?.toLowerCase()
			return [
				tab(formatMessage(messages.modsProjectType), 'mod'),
				tab(
					formatMessage(messages.pluginsProjectType),
					'plugin',
					shownForEnvironment('plugin') &&
						tags.value.loaders.some(
							(loader) =>
								loader.name === serverLoader && loader.supported_project_types.includes('plugin'),
						),
				),
				tab(
					formatMessage(messages.resourcePacksProjectType),
					'resourcepack',
					shownForEnvironment('resourcepack'),
				),
				tab(
					formatMessage(messages.dataPacksProjectType),
					'datapack',
					shownForEnvironment('datapack'),
				),
				tab(formatMessage(messages.shadersProjectType), 'shader', shownForEnvironment('shader')),
			]
		}

		if (isFromWorlds.value) {
			return [tab(formatMessage(messages.serversProjectType), 'server')]
		}

		const current = instance.value
		const gameVersions = tags.value.gameVersions
		const supportsDataPacks =
			!current ||
			(gameVersions.findIndex((version) => version.version === current.game_version) <=
				gameVersions.findIndex((version) => version.version === '1.13') &&
				!isServerInstance.value)

		return [
			tab(formatMessage(messages.modpacksProjectType), 'modpack', !current),
			tab(formatMessage(messages.modsProjectType), 'mod', !current || current.loader !== 'vanilla'),
			tab(formatMessage(messages.resourcePacksProjectType), 'resourcepack'),
			tab(formatMessage(messages.dataPacksProjectType), 'datapack', supportsDataPacks),
			tab(formatMessage(messages.shadersProjectType), 'shader'),
			tab(formatMessage(messages.serversProjectType), 'server', !current),
		]
	})

	const projectTypes = computed<BrowseProjectTypeLink[]>(() => {
		const params = new URLSearchParams()
		for (const key of ['i', 'ai', 'from', 'sid', 'src'] as const) {
			const value = route.query[key]
			if (typeof value === 'string' && value) params.set(key, value)
		}
		if (server.worldId.value) params.set('wid', server.worldId.value)
		if (serverFilters.showEnvironment.value && serverFilters.environment.value) {
			params.set('env', serverFilters.environment.value)
		}
		const queryString = params.toString()
		const suffix = queryString ? `?${queryString}` : ''
		return projectTypeTabs.value.map(({ label, type, shown }) => ({
			label,
			href: `/browse/${type}${suffix}`,
			shown,
		}))
	})

	const view = useBrowseViewState({
		projectType,
		tags: effectiveTags,
		maxResultsOptions: sourcePageSizes,
		searchQuery: (params) => ({
			queryKey: ['search', effectiveSourceKey.value, params],
			queryFn: () => search(params),
			staleTime: 30_000,
			networkMode: 'always',
		}),
		providedFilters,
		environmentOverride: serverFilters.environmentOverride,
		active,
		persistentQueryParams: ['i', 'ai', 'shi', 'env', 'sid', 'wid', 'from', 'src'],
		extraQueryParams: () => ({
			src: sourceQuery(browseSource.value),
			sid: server.serverId.value || undefined,
			wid: server.worldId.value || undefined,
			ai: instanceTarget.hideInstalled.value ? 'true' : undefined,
			shi: serverFilters.hideInstalled.value ? 'true' : undefined,
			env: (serverFilters.showEnvironment.value && serverFilters.environment.value) || undefined,
		}),
		initialServerFilters: instance.value?.game_version
			? [{ type: 'server_game_version', option: instance.value.game_version }]
			: [],
		prefetch: {
			projectTypes: computed(() =>
				isCurseforge.value || isFtb.value || activePluginSourceId.value
					? []
					: projectTypeTabs.value.filter((tab) => tab.shown !== false).map((tab) => tab.type),
			),
			providedFilters: targets.providedFiltersFor,
			environmentOverride: serverFilters.environmentOverrideFor,
		},
	})

	const effectiveSortTypes = computed(() =>
		activePluginSourceId.value
			? view.sortTypes.value.filter(({ name }) =>
					['relevance', 'updated', 'downloads', 'newest'].includes(name),
				)
			: isFtb.value
				? view.sortTypes.value.filter(({ name }) => ['relevance', 'updated'].includes(name))
				: view.sortTypes.value,
	)

	watch(browseSource, async (source) => {
		if (source !== 'ftb') ftbSearchController?.abort()
		if (source === 'ftb' && !['relevance', 'updated'].includes(view.sort.value.name)) {
			const relevance = effectiveSortTypes.value.find(({ name }) => name === 'relevance')
			if (relevance) view.sort.value = relevance
		}
		view.filters.value = view.filters.value.filter((filter) => !filter.type.startsWith('category_'))
		await view.setPage(1)
		await router.replace({
			query: { ...route.query, src: sourceQuery(source) },
		})
	})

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

	watch(
		view.hits,
		(hits) => {
			if (view.isServerType.value) appServerBrowse.updateServerHits(hits)
		},
		{ immediate: true },
	)

	watch(
		[view.query, view.filters, projectType],
		() => {
			if (isServerContext.value && projectType.value !== 'modpack') {
				serverFilters.syncHiddenInstalledIds()
			} else if (instance.value || projectType.value === 'modpack') {
				instanceTarget.syncHiddenIds()
			}
		},
		{ deep: true },
	)

	const clientFilterPreselectedFor = ref<string | null>(null)
	watch(
		[instance, projectType],
		([current, type]) => {
			if (current?.shared_instance?.role !== 'member' || type !== 'mod') return
			if (clientFilterPreselectedFor.value === current.id) return
			clientFilterPreselectedFor.value = current.id
			if (view.filters.value.some((filter) => filter.type === 'environment')) return
			view.filters.value = [
				...view.filters.value,
				{ type: 'environment', option: 'client', negative: false },
			]
		},
		{ immediate: true },
	)

	const instanceInstallingIds = ref(new Set<string>())

	function setInstanceInstalling(projectId: string, installing: boolean) {
		const next = new Set(instanceInstallingIds.value)
		if (installing) next.add(projectId)
		else next.delete(projectId)
		instanceInstallingIds.value = next
	}

	function selectedPreferences(type: string) {
		return getSelectedInstallPreferences({
			contentType: type,
			selectedFilters: view.filters.value,
			providedFilters: providedFilters.value,
			overriddenProvidedFilterTypes: view.overriddenProvidedFilterTypes.value,
		})
	}

	async function chooseInstanceVersion(hit: BrowseHit, type: string) {
		const current = instance.value
		if (!current) return null

		const selected = selectedPreferences(type)
		const targetPreferences = getTargetInstallPreferences(
			{ gameVersion: current.game_version, loader: current.loader },
			type,
		)
		if (!preferencesDiffer(selected, targetPreferences)) return null

		const version = getLatestMatchingInstallVersion(
			await getInstallProjectVersions(hit.project_id),
			selected,
			current.update_channel,
		)
		return version?.id ?? null
	}

	async function chooseModpackVersion(hit: BrowseHit, type: string) {
		const plan = await resolveInstallPlan({
			project: { project_id: hit.project_id, name: hit.name, icon_url: hit.icon_url },
			contentType: type as BrowseInstallContentType,
			selectedFilters: view.filters.value,
			providedFilters: providedFilters.value,
			overriddenProvidedFilterTypes: view.overriddenProvidedFilterTypes.value,
			targetPreferences: {},
			getProjectVersions: getInstallProjectVersions,
		})
		return plan.versionId
	}

	function onSearchResultsInstalled(ids: string[], targetInstanceId?: string) {
		const expandedIds = Array.from(
			new Set([...ids, ...ids.filter((id) => /^\d+$/.test(id)).map(curseforgeIdOf)]),
		)
		instanceTarget.markInstalled(expandedIds)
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

	function canRemoveNewlyInstalled(projectId: string): boolean {
		const targetInstances = newlyInstalledInstances.value.get(projectId)
		return !!targetInstances && targetInstances.size > 0
	}

	async function removeNewlyInstalledProject(hit: BrowseHit) {
		const projectId = hit.project_id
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
							isCurseforgeProject &&
							isCurseforgeContent(item) &&
							curseforgeIdOf(itemId) === projectId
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

			newlyInstalled.value = newlyInstalled.value.filter((id) => !matchingIds.has(id))
			const nextInstances = new Map(newlyInstalledInstances.value)
			for (const id of matchingIds) {
				nextInstances.delete(id)
			}
			newlyInstalledInstances.value = nextInstances
			queryClient.setQueryData<string[]>(
				installedProjectIdsQueryOptions(instance.value?.id ?? '', isFromWorlds.value).queryKey,
				(ids) => (ids ? ids.filter((id) => !matchingIds.has(id)) : ids),
			)
		} catch (error) {
			handleError(error instanceof Error ? error : new Error(String(error)))
		} finally {
			setProjectRemoving(projectId, false)
		}
	}

	async function installToInstance(hit: BrowseHit, type: string, chooseVersion = false) {
		const isModpack = hit.project_types?.includes('modpack')
		if (!chooseVersion) setInstanceInstalling(hit.project_id, true)
		try {
			const versionId = chooseVersion
				? null
				: instance.value
					? await chooseInstanceVersion(hit, type)
					: isModpack
						? await chooseModpackVersion(hit, type)
						: null
			const selected = selectedPreferences(type)
			await installVersion(
				hit.project_id,
				versionId,
				instance.value ? instance.value.id : null,
				'SearchCard',
				(installedVersionId, installedProjectIds, targetInstanceId) => {
					setInstanceInstalling(hit.project_id, false)
					if (installedVersionId) {
						onSearchResultsInstalled(
							installedProjectIds ?? [hit.project_id],
							targetInstanceId ?? instance.value?.id,
						)
					}
				},
				(profile) => {
					router.push(`/instance/${profile}`)
				},
				{
					preferredLoader: instance.value?.loader ?? selected.loaders?.[0],
					preferredGameVersion: instance.value?.game_version ?? selected.gameVersions?.[0],
					chooseVersion,
					onInstallStart: () => setInstanceInstalling(hit.project_id, true),
				},
			)
		} catch (error) {
			setInstanceInstalling(hit.project_id, false)
			handleError(error instanceof Error ? error : new Error(String(error)))
		}
	}

	function isInstalled(hit: BrowseHit) {
		const id = hit.project_id
		const cfRaw = isCurseforgeId(id) ? id.slice(3) : null
		return (
			newlyInstalled.value.includes(id) ||
			instanceTarget.installedIds.value.has(id) ||
			(cfRaw !== null && instanceTarget.installedIds.value.has(cfRaw)) ||
			server.installedProjectIds.value.has(id) ||
			server.serverData.value?.upstream?.project_id === id
		)
	}

	function installsToServer(type: string) {
		return isServerContext.value && SERVER_INSTALL_TYPES.includes(type as BrowseInstallContentType)
	}

	async function runExternalInstall(
		hit: BrowseHit,
		currentProjectType: string,
		chooseVersion = false,
	) {
		if (!chooseVersion) setInstanceInstalling(hit.project_id, true)
		try {
			const selected = selectedPreferences(currentProjectType)
			await installVersion(
				hit.project_id,
				null,
				instance.value ? instance.value.id : null,
				'SearchCard',
				(versionId, installedProjectIds, targetInstanceId) => {
					setInstanceInstalling(hit.project_id, false)
					if (versionId) {
						onSearchResultsInstalled(
							installedProjectIds ?? [hit.project_id],
							targetInstanceId ?? instance.value?.id,
						)
					}
				},
				(profile) => {
					router.push(`/instance/${encodeURIComponent(profile)}`)
				},
				{
					preferredLoader: instance.value?.loader ?? selected.loaders?.[0],
					preferredGameVersion: instance.value?.game_version ?? selected.gameVersions?.[0],
					chooseVersion,
					onInstallStart: () => setInstanceInstalling(hit.project_id, true),
				},
			)
		} catch (error) {
			setInstanceInstalling(hit.project_id, false)
			handleError(error instanceof Error ? error : new Error(String(error)))
		}
	}

	function getExternalSourceCardActions(hit: BrowseHit, currentProjectType: string): CardAction[] {
		const isModpack = currentProjectType === 'modpack'
		const isInstalling = instanceInstallingIds.value.has(hit.project_id)
		const isRemoving = removingProjectIds.value.has(hit.project_id)
		const installed = !isModpack && isInstalled(hit)
		const shouldUseInstallIcon = !!instance.value || isModpack
		const canRemove = installed && canRemoveNewlyInstalled(hit.project_id)
		const canChooseVersion = isCurseforgeId(hit.project_id) && !!instance.value && !isModpack

		return [
			{
				key: 'install',
				label: formatMessage(
					isRemoving
						? commonMessages.removeButton
						: isInstalling
							? commonMessages.installingLabel
							: installed
								? commonMessages.installedLabel
								: shouldUseInstallIcon
									? commonMessages.installButton
									: messages.addToAnInstance,
				),
				icon: isInstalling || isRemoving ? SpinnerIcon : installed ? CheckIcon : PlusIcon,
				iconClass: isInstalling || isRemoving ? 'animate-spin' : undefined,
				hoverLabel:
					canRemove && !isRemoving ? formatMessage(commonMessages.removeButton) : undefined,
				hoverIcon: canRemove && !isRemoving ? TrashIcon : undefined,
				hoverColor: canRemove && !isRemoving ? 'red' : undefined,
				disabled: (installed && !canRemove) || isInstalling || isRemoving,
				color: isRemoving ? 'red' : 'brand',
				type: 'outlined',
				onClick: async () => {
					if (canRemove) {
						await removeNewlyInstalledProject(hit)
						return
					}
					await runExternalInstall(hit, currentProjectType, false)
				},
				dropdown: canChooseVersion
					? {
							label: formatMessage(messages.chooseVersion),
							hidden: installed,
							onClick: () => runExternalInstall(hit, currentProjectType, true),
							onHover: () =>
								void queryClient.prefetchQuery(curseforgeFilesQueryOptions(hit.project_id)),
						}
					: undefined,
			},
		]
	}

	function getCardActions(hit: BrowseHit): CardAction[] {
		if (view.isServerType.value) return appServerBrowse.getServerCardActions(hit)
		if (hit.project_id.startsWith('plugin:')) {
			const item = (
				hit as BrowseHit & {
					pluginItem?: { sourceId: string; projectId: string; installable: boolean }
				}
			).pluginItem
			const source = availablePluginSources.value.find(
				({ pluginId }) => pluginId === item?.sourceId,
			)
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
		if (ftbId(hit.project_id) !== null || isCurseforgeId(hit.project_id)) {
			return getExternalSourceCardActions(hit, projectType.value)
		}
		const type = projectType.value
		const isRemoving = removingProjectIds.value.has(hit.project_id)
		if (!installsToServer(type) && isRemoving) {
			return [
				{
					key: 'install',
					label: formatMessage(commonMessages.removeButton),
					icon: SpinnerIcon,
					iconClass: 'animate-spin',
					disabled: true,
					color: 'red',
					type: 'outlined',
					onClick: () => {},
				},
			]
		}
		return []
	}

	const install: BrowseInstallCapability = {
		state: (hit): BrowseInstallState | null => {
			if (
				view.isServerType.value ||
				hit.project_id.startsWith('plugin:') ||
				ftbId(hit.project_id) !== null ||
				isCurseforgeId(hit.project_id)
			) {
				return null
			}
			const type = projectType.value
			const installed = isInstalled(hit) && type !== 'modpack' && !isSetup.value

			if (installsToServer(type)) {
				return serverInstall.stateOf(hit.project_id, { installed, contentType: type })
			}
			if (removingProjectIds.value.has(hit.project_id)) return null
			if (instanceInstallingIds.value.has(hit.project_id)) return 'installing'
			return installed ? 'installed' : 'idle'
		},
		run: (hit) => {
			const type = projectType.value
			if (installsToServer(type)) return serverInstall.install(hit, serverInstallRequest(type))
			return installToInstance(hit, type)
		},
		removable: (hit) =>
			!installsToServer(projectType.value) && canRemoveNewlyInstalled(hit.project_id),
		remove: (hit) => removeNewlyInstalledProject(hit),
		idleLabel: (hit) =>
			isServerContext.value || instance.value || hit.project_types?.includes('modpack')
				? formatMessage(commonMessages.installButton)
				: formatMessage(messages.addToAnInstance),
		chooseVersion: {
			available: () => {
				const type = projectType.value
				return installsToServer(type) ? serverInstall.canChooseVersion(type) : !!instance.value
			},
			run: (hit) => {
				const type = projectType.value
				if (installsToServer(type)) {
					return serverInstall.chooseVersion(hit, serverInstallRequest(type))
				}
				return installToInstance(hit, type, true)
			},
			prefetch: (hit) =>
				installsToServer(projectType.value)
					? serverInstall.prefetchVersions(hit.project_id)
					: prefetchInstallProjectVersions(hit.project_id),
		},
	}

	function serverInstallRequest(type: string): ServerInstallRequest {
		return {
			contentType: type as BrowseInstallContentType,
			selectedFilters: view.filters.value,
			providedFilters: providedFilters.value,
			overriddenProvidedFilterTypes: view.overriddenProvidedFilterTypes.value,
			getProjectVersions: getInstallProjectVersions,
		}
	}

	const toggles = computed<BrowseToggle[]>(() => {
		if (isFtb.value || activePluginSourceId.value) return []
		const result: BrowseToggle[] = []
		if (projectType.value === 'modpack') {
			result.push({
				id: 'hide-installed',
				label: formatMessage(messages.hideInstalledModpacks),
				model: instanceTarget.hideInstalledModpacks,
			})
		} else if (isServerContext.value) {
			result.push({
				id: 'hide-installed',
				label: formatMessage(commonMessages.hideInstalledContentLabel),
				model: serverFilters.hideInstalled,
			})
			if (serverInstall.plans.value.size > 0) {
				result.push({
					id: 'hide-selected',
					label: formatMessage(commonMessages.hideSelectedContentLabel),
					model: serverFilters.hideSelected,
				})
			}
		} else if (instance.value) {
			result.push({
				id: 'hide-installed',
				label: formatMessage(
					isFromWorlds.value ? messages.hideAddedServers : commonMessages.hideInstalledContentLabel,
				),
				model: instanceTarget.hideInstalled,
			})
		}
		return result
	})

	const lockedFilterMessages = computed(() => {
		const fromServer = isServerContext.value
		return {
			gameVersion: formatMessage(
				fromServer
					? serverLockedFilterMessages.gameVersionProvidedByServer
					: messages.gameVersionProvidedByInstance,
			),
			modLoader: formatMessage(
				fromServer
					? serverLockedFilterMessages.loaderProvidedByServer
					: messages.modLoaderProvidedByInstance,
			),
			environment: formatMessage(messages.environmentProvidedByServer),
			syncButton: formatMessage(
				fromServer ? serverLockedFilterMessages.syncWithServer : messages.syncFilterButton,
			),
			providedBy: formatMessage(
				fromServer ? serverLockedFilterMessages.providedByServer : messages.providedByInstance,
			),
		}
	})

	function savedSetting<
		K extends 'advancedFiltersCollapsed' | 'dismissedPhotosensitivityFilterWarning',
	>(
		key: K,
		settingsKey: 'advanced_filters_collapsed' | 'dismissed_photosensitivity_filter_warning',
	) {
		return computed({
			get: () => appSettings[key],
			set: (value: boolean) => {
				const previous = appSettings[key]
				appSettings[key] = value
				patchSettings({ [settingsKey]: value }, () => {
					appSettings[key] = previous
				})
			},
		})
	}

	const showEnvironmentFilter = computed(
		() => serverFilters.showEnvironment.value && projectType.value !== 'modpack',
	)

	function projectBrowseQuery() {
		if (!active.value || !target.value) return undefined
		return { ...route.query, b: route.fullPath }
	}

	provideBrowseManager({
		view: { ...view, sortTypes: effectiveSortTypes },
		tags: effectiveTags,
		projectType,
		projectTypes,
		selection: serverInstall.selection,
		install,
		actions: getCardActions,
		providedFilters,
		hiddenFilterTypes: computed(() => {
			if (isFtb.value || activePluginSourceId.value) {
				return view.filterTypes.value.map(({ id }) => id)
			}
			if (isCurseforge.value) {
				return view.filterTypes.value
					.map(({ id }) => id)
					.filter((id) => !isCurseforgeFilterType(id))
			}
			return showEnvironmentFilter.value ? ['environment'] : []
		}),
		lockedFilterMessages,
		toggles,
		serverEnvironment: {
			selected: serverFilters.environment,
			shown: showEnvironmentFilter,
		},
		links: {
			project: (hit) => {
				if (hit.project_id.startsWith('plugin:')) {
					const url = (hit as BrowseHit & { external_url?: string }).external_url
					return url?.startsWith('https://') ? url : undefined
				}
				const packId = ftbId(hit.project_id)
				if (packId !== null) return { path: ftbProjectPath(packId), query: projectBrowseQuery() }
				return {
					path: isCurseforgeId(hit.project_id)
						? `/curseforge/${hit.project_id}`
						: `/project/${hit.project_id ?? hit.slug}`,
					query: {
						...projectBrowseQuery(),
						...getProjectVersionFilterQuery({
							contentType: projectType.value,
							selectedFilters: view.filters.value,
							providedFilters: providedFilters.value,
							overriddenProvidedFilterTypes: view.overriddenProvidedFilterTypes.value,
						}),
					},
				}
			},
			server: (hit) => ({
				path: `/project/${hit.slug ?? hit.project_id}`,
				query: projectBrowseQuery(),
			}),
			organization: (organizationId) => `https://modrinth.com/organization/${organizationId}`,
		},
		serverPings: appServerBrowse.serverPings,
		serverModpackContent: appServerBrowse.getServerModpackContent,
		preferences: {
			advancedFiltersCollapsed: savedSetting(
				'advancedFiltersCollapsed',
				'advanced_filters_collapsed',
			),
			dismissedPhotosensitivityWarning: savedSetting(
				'dismissedPhotosensitivityFilterWarning',
				'dismissed_photosensitivity_filter_warning',
			),
		},
		offline,
		onHover: prefetchCurseforgeProject,
		onHoverEnd: () => clearTimeout(hoverPrefetchTimer),
		onContextMenu: (event, hit) => {
			if (hit.project_id.startsWith('plugin:') || ftbId(hit.project_id) !== null) return
			openProjectContextMenu(event, hit)
		},
	})

	function openProjectContextMenu(event: MouseEvent, hit: BrowseHit) {
		const isCf = isCurseforgeId(hit.project_id)
		const isServer = hit.project_types?.includes('minecraft_java_server')
		const projectUrl = isCf
			? ((hit as CurseforgeSearchHit).website_url ??
				`https://www.curseforge.com/projects/${curseforgeNumericId(hit.project_id)}`)
			: `https://modrinth.com/${hit.project_types?.[0] ?? 'project'}/${hit.slug ?? hit.project_id}`

		const menuOptions: ButtonMenuOption[] = []

		if (isCf) {
			const fav = curseforgeFavorites.isFavorite(hit.project_id)
			menuOptions.push({
				id: 'favorite',
				label: formatMessage(fav ? messages.removeFavorite : messages.addFavorite),
				icon: StarIcon,
				action: () => curseforgeFavorites.toggleFavorite(hit.project_id),
			})
		} else {
			const signedIn = !!currentUserId.value
			const following = followedProjectIds.value.has(hit.project_id)
			menuOptions.push({
				id: 'follow',
				label: formatMessage(
					following ? commonMessages.unfollowButton : commonMessages.followButton,
				),
				icon: HeartIcon,
				disabled: !signedIn,
				tooltip: !signedIn ? formatMessage(messages.signInToFollow) : undefined,
				action: async () => {
					try {
						if (following) {
							await unfollowProject(hit.project_id)
							const next = new Set(followedProjectIds.value)
							next.delete(hit.project_id)
							followedProjectIds.value = next
						} else {
							await followProject(hit.project_id)
							const next = new Set(followedProjectIds.value)
							next.add(hit.project_id)
							followedProjectIds.value = next
						}
					} catch (error) {
						handleError(error)
					}
				},
			})

			if (openSaveToCollection) {
				menuOptions.push({
					id: 'save_to_collection',
					label: formatMessage(messages.saveToCollection),
					icon: BookmarkIcon,
					disabled: !signedIn,
					tooltip: !signedIn ? formatMessage(messages.signInToSave) : undefined,
					action: () => openSaveToCollection(hit.project_id, hit.name ?? hit.slug ?? '', event),
				})
			}
		}

		if (!isServer) {
			menuOptions.push({
				id: 'download_file',
				label: formatMessage(messages.downloadFile),
				icon: DownloadIcon,
				action: async () => {
					try {
						const outcome = await downloadProjectFileToDisk({
							hit,
							projectType: projectType.value,
							selectedFilters: view.filters.value,
							providedFilters: providedFilters.value,
							overriddenProvidedFilterTypes: view.overriddenProvidedFilterTypes.value,
						})
						if (outcome === 'unavailable') {
							addNotification({
								title: hit.name ?? hit.slug ?? '',
								text: formatMessage(messages.downloadUnavailable),
								type: 'warning',
							})
						} else if (outcome === 'saved') {
							addNotification({
								title: formatMessage(messages.downloadSaved),
								text: hit.name ?? hit.slug ?? '',
								type: 'success',
							})
						}
					} catch (error) {
						handleError(error)
					}
				},
			})
		}

		menuOptions.push(
			{ type: 'divider' },
			{
				id: 'open_link',
				label: formatMessage(
					isCf ? messages.openOnCurseforge : commonMessages.openInModrinthButton,
				),
				icon: GlobeIcon,
				action: () => void openExternalUrl(projectUrl),
			},
			{
				id: 'copy_link',
				label: formatMessage(commonMessages.copyLinkButton),
				icon: ClipboardCopyIcon,
				action: () => {
					void navigator.clipboard.writeText(projectUrl)
					addNotification({
						title: formatMessage(messages.linkCopied),
						type: 'success',
					})
				},
			},
		)

		appServerBrowse.contextMenuRef.value?.open(event, menuOptions)
	}

	return {
		contextMenuRef: appServerBrowse.contextMenuRef,
		view,
		browseSource,
		browseSourceOptions,
		curseforgeOffered,
		ftbOffered,
		availablePluginSources,
		activePluginSourceId,
		isFtb,
		isCurseforge,
	}
}
