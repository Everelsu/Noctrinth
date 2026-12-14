<script setup lang="ts">
/**
 * Noctrinth's own: a CurseForge project's page.
 *
 * Built from the pieces a Modrinth project's page is built from — the same
 * header, compatibility sidebar, tabs, description and gallery — so a project
 * found on CurseForge looks like any other. What CurseForge does not have
 * (followers as Modrinth counts them, a team, licences) is simply not drawn.
 *
 * Nothing here waits before the page is drawn. The header comes straight from
 * the search hit that was clicked, if there was one, and everything else
 * fills in as it arrives — usually already there, because the browse page
 * starts loading a project the moment its card is hovered.
 */
import {
	CalendarIcon,
	CheckIcon,
	ClipboardCopyIcon,
	DownloadIcon,
	ExternalIcon,
	MoreVerticalIcon,
	SpinnerIcon,
	StarIcon,
	VersionIcon,
} from '@modrinth/assets'
import {
	BrowseInstallHeader,
	Button,
	commonMessages,
	defineMessages,
	IconButton,
	injectNotificationManager,
	NavTabs,
	ProjectPageHeader,
	ProjectSidebarCompatibility,
	ProjectSidebarCreators,
	ProjectSidebarLinks,
	ProjectSidebarTags,
	TeleportOverflowMenu,
	useFormatDateTime,
	useRelativeTime,
	useVIntl,
} from '@modrinth/ui'
import { capitalizeString } from '@modrinth/utils'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import {
	curseforgeDescriptionQueryOptions,
	curseforgeFilesIn,
	curseforgeIdOf,
	curseforgeKeys,
	curseforgeProjectQueryOptions,
	type CurseforgeSearchHit,
	useCurseforgeFavorites,
} from '@/helpers/curseforge'
import {
	get as getInstance,
	get_linked_modpack_content,
	get_projects as getInstanceProjects,
	getInstanceIconUrl,
} from '@/helpers/instance'
import { get_game_versions, get_loaders } from '@/helpers/tags'
import type { GameInstance } from '@/helpers/types'
import { injectContentInstall } from '@/providers/content-install'
import { provideBreadcrumbParent, useBreadcrumb } from '@/shared/breadcrumbs'

const props = defineProps<{ id: string }>()

const { handleError, addNotification } = injectNotificationManager()
const { formatMessage } = useVIntl()
const route = useRoute()
const router = useRouter()
const queryClient = useQueryClient()
const { install: installVersion } = injectContentInstall()

const messages = defineMessages({
	backToBrowse: {
		id: 'app.project.install-context.back-to-browse',
		defaultMessage: 'Back to discover',
	},
	backToInstance: {
		id: 'app.project.install-context.back-to-instance',
		defaultMessage: 'Back to instance',
	},
	// The Modrinth project page's own ids, so their translations apply here too.
	descriptionTab: { id: 'app.project.tab.description', defaultMessage: 'Description' },
	versionsTab: { id: 'app.project.tab.versions', defaultMessage: 'Versions' },
	galleryTab: { id: 'app.project.tab.gallery', defaultMessage: 'Gallery' },
	openOnCurseforge: {
		id: 'app.curseforge.project.open-on-curseforge',
		defaultMessage: 'Open on CurseForge',
	},
	moreOptions: { id: 'app.project.more-options', defaultMessage: 'More options' },
	linkCopied: { id: 'app.project.copy-link.copied', defaultMessage: 'Link copied to clipboard' },
	addFavorite: {
		id: 'app.curseforge.project.add-favorite',
		defaultMessage: 'Add to favorites',
	},
	removeFavorite: {
		id: 'app.curseforge.project.remove-favorite',
		defaultMessage: 'Remove from favorites',
	},
	loadError: {
		id: 'app.curseforge.project.load-error',
		defaultMessage: 'This CurseForge project could not be loaded.',
	},
})

const projectQuery = useQuery(computed(() => curseforgeProjectQueryOptions(props.id)))
const descriptionQuery = useQuery(computed(() => curseforgeDescriptionQueryOptions(props.id)))
const project = computed(() => projectQuery.data.value ?? null)
/** The search hit that led here, enough to draw the header while loading. */
const summary = computed(
	() => queryClient.getQueryData<CurseforgeSearchHit>(curseforgeKeys.summary(props.id)) ?? null,
)

const allLoaders = ref<unknown[]>([])
const allGameVersions = ref<unknown[]>([])
get_loaders()
	.then((loaders) => (allLoaders.value = loaders ?? []))
	.catch(handleError)
get_game_versions()
	.then((versions) => (allGameVersions.value = versions ?? []))
	.catch(handleError)

const instanceId = computed(() => (typeof route.query.i === 'string' ? route.query.i : null))
const instance = ref<GameInstance | null>(null)
/** Each CurseForge project in the instance, by `cf-` id, to its file id. */
const installedFiles = ref<Map<string, string | null>>(new Map())
const installing = ref(false)

async function refreshInstance() {
	if (!instanceId.value) {
		instance.value = null
		installedFiles.value = new Map()
		return
	}
	try {
		const [loaded, files] = await Promise.all([
			getInstance(instanceId.value),
			getInstanceProjects(instanceId.value),
		])
		instance.value = loaded
		// A pack's own files, from a CurseForge zip, are known only to its listing.
		const packFiles =
			loaded?.link && loaded.link.type !== 'modrinth_modpack'
				? curseforgeFilesIn(
						(await get_linked_modpack_content(instanceId.value).catch(() => null)) ?? [],
					)
				: []
		installedFiles.value = new Map([
			...packFiles,
			...Object.values(files).flatMap((file) =>
				file.metadata && /^\d+$/.test(file.metadata.project_id)
					? [[curseforgeIdOf(file.metadata.project_id), file.metadata.version_id ?? null] as const]
					: [],
			),
		])
	} catch (err) {
		handleError(err)
	}
}
watch(instanceId, refreshInstance, { immediate: true })

const formatRelativeTime = useRelativeTime()
const formatDateTime = useFormatDateTime({ dateStyle: 'long', timeStyle: 'short' })

const projectType = computed(
	() => project.value?.project_type ?? summary.value?.project_types[0] ?? 'mod',
)
const isModpack = computed(() => projectType.value === 'modpack')
const installed = computed(() => !isModpack.value && installedFiles.value.has(props.id))
const installedVersion = computed(() => installedFiles.value.get(props.id) ?? null)
const websiteUrl = computed(() => project.value?.website_url ?? summary.value?.website_url ?? null)

/** Its CurseForge categories, by CurseForge's own names. */
const categoryTags = computed(() => [
	...new Set((project.value?.categories ?? []).map((c) => c.name)),
])

/** The project in the shape the shared header reads. */
const headerProject = computed(() => {
	if (project.value) {
		return {
			id: project.value.id,
			title: project.value.name,
			description: project.value.summary,
			icon_url: project.value.icon_url,
			raw_icon_url: project.value.icon_url,
			downloads: project.value.downloads,
			// CurseForge counts likes, not followers; the header leaves it out.
			followers: undefined as unknown as number,
			categories: categoryTags.value,
		}
	}
	if (summary.value) {
		return {
			id: summary.value.project_id,
			title: summary.value.name,
			description: summary.value.summary,
			icon_url: summary.value.icon_url,
			raw_icon_url: summary.value.icon_url,
			downloads: summary.value.downloads,
			followers: undefined as unknown as number,
			categories: summary.value.categories,
		}
	}
	return null
})
// The title bar names the project, as it does on a Modrinth project's page.
const breadcrumb = useBreadcrumb({
	slot: 'project',
	id: () => `curseforge:${props.id}`,
	label: () => headerProject.value?.title ?? props.id,
	visual: () => ({
		type: 'image' as const,
		src: headerProject.value?.icon_url ?? undefined,
		alt: headerProject.value?.title ?? props.id,
		tintBy: props.id,
	}),
	to: () => route.fullPath,
})
provideBreadcrumbParent(breadcrumb)

const sidebarProject = computed(() =>
	project.value
		? {
				project_type: project.value.project_type,
				versions: project.value.game_versions,
				game_versions: project.value.game_versions,
				loaders: project.value.loaders,
				client_side: 'unknown',
				server_side: 'unknown',
			}
		: null,
)
/** What the shared links section reads; CurseForge's page is its site. */
const linksProject = computed(() =>
	project.value
		? {
				issues_url: project.value.issues_url ?? '',
				source_url: project.value.source_url ?? '',
				wiki_url: project.value.wiki_url ?? '',
				discord_url: '',
				site_url: project.value.website_url ?? undefined,
				donation_urls: [],
			}
		: null,
)

/**
 * Its authors in the shape the shared creators section reads. CurseForge
 * lists the owner first and has no roles; each opens their CurseForge page.
 */
const creators = computed(() =>
	(project.value?.authors ?? []).map((author, index) => ({
		id: author.id ?? author.name,
		team_id: '',
		user: {
			id: author.id ?? author.name,
			username: author.name,
			avatar_url: author.avatar_url ?? undefined,
		},
		role: '',
		is_owner: index === 0,
		accepted: true,
		ordering: index,
	})),
)
function authorLink(username: string) {
	const author = project.value?.authors.find((a) => a.name === username)
	return author?.url ?? project.value?.website_url ?? ''
}

const createdAt = computed(() => project.value?.date_created ?? null)
const updatedAt = computed(() => project.value?.date_modified ?? null)

/** What the shared Description and Gallery tabs, and the versions tabs, read. */
const tabProject = computed(() => ({
	id: props.id,
	title: headerProject.value?.title ?? '',
	project_type: projectType.value,
	website_url: websiteUrl.value,
	authors: project.value?.authors ?? [],
	body: descriptionQuery.data.value ?? '',
	gallery: (project.value?.gallery ?? []).map((image) => ({
		url: image.url,
		raw_url: image.url,
		title: image.title,
		description: image.description,
		created: null,
	})),
}))

const browseBackUrl = computed(() => {
	const browsePath = route.query.b
	return typeof browsePath === 'string' && browsePath.startsWith('/browse/') ? browsePath : null
})

const installContext = computed(() => {
	const target = instance.value
	if (!target || target.id !== instanceId.value) return null
	return {
		name: target.name,
		loader: target.loader,
		gameVersion: target.game_version,
		iconSrc: getInstanceIconUrl(target.icon_path),
		heading: formatMessage(commonMessages.installingContentLabel),
		backUrl: browseBackUrl.value ?? `/instance/${encodeURIComponent(target.id)}`,
		backLabel: formatMessage(browseBackUrl.value ? messages.backToBrowse : messages.backToInstance),
	}
})

function projectTabSuffix(filterForInstance = false) {
	const params = new URLSearchParams()
	if (instanceId.value) params.set('i', instanceId.value)
	if (browseBackUrl.value) params.set('b', browseBackUrl.value)
	const target = instance.value
	if (filterForInstance && target && target.id === instanceId.value) {
		params.set('g', target.game_version)
		if (projectType.value === 'mod' && target.loader !== 'vanilla') params.set('l', target.loader)
	}
	return params.size ? `?${params}` : ''
}

const tabSuffix = computed(() => projectTabSuffix())
const versionsSuffix = computed(() => projectTabSuffix(true))
const tabs = computed(() => [
	{
		label: formatMessage(messages.descriptionTab),
		href: `/curseforge/${props.id}${tabSuffix.value}`,
	},
	{
		label: formatMessage(messages.versionsTab),
		href: `/curseforge/${props.id}/versions${versionsSuffix.value}`,
	},
	{
		label: formatMessage(messages.galleryTab),
		href: `/curseforge/${props.id}/gallery${tabSuffix.value}`,
		shown: (project.value?.gallery.length ?? 0) > 0,
	},
])

const { isFavorite, toggleFavorite } = useCurseforgeFavorites()
const favorite = computed(() => isFavorite(props.id))

async function copyProjectLink() {
	if (!websiteUrl.value) return
	try {
		await navigator.clipboard.writeText(websiteUrl.value)
		addNotification({
			title: formatMessage(messages.linkCopied),
			text: websiteUrl.value,
			type: 'success',
		})
	} catch (err) {
		handleError(err)
	}
}

/** The header's ⋮ menu, as a Modrinth project's page has it. */
const moreActions = computed(() => [
	{
		id: 'copy-link',
		label: formatMessage(commonMessages.copyLinkButton),
		icon: ClipboardCopyIcon,
		action: copyProjectLink,
	},
	{
		id: 'open-in-browser',
		label: formatMessage(messages.openOnCurseforge),
		icon: ExternalIcon,
		action: () => websiteUrl.value && openUrl(websiteUrl.value),
	},
])

/**
 * Install the project, or one file of it, through the same flow a Modrinth
 * project's page uses: with its instance picker and compatibility checks when
 * the page was not opened from an instance, its incompatible-version warning
 * when it was, and a new instance for a modpack.
 */
async function install(fileId: string | null = null) {
	if (installing.value) return
	installing.value = true
	try {
		await installVersion(
			props.id,
			fileId,
			instanceId.value,
			'ProjectPage',
			(versionId) => {
				installing.value = false
				if (versionId) void refreshInstance()
			},
			(createdInstanceId) => {
				router.push(`/instance/${encodeURIComponent(createdInstanceId)}`)
			},
			{ showProjectInfo: !instanceId.value },
		)
	} catch (err) {
		handleError(err)
	} finally {
		installing.value = false
	}
}
</script>

<template>
	<div>
		<Teleport to="#sidebar-teleport-target">
			<ProjectSidebarCompatibility
				v-if="sidebarProject"
				:project="sidebarProject"
				:tags="{ loaders: allLoaders, gameVersions: allGameVersions }"
				class="project-sidebar-section"
			/>
			<ProjectSidebarLinks
				v-if="linksProject"
				link-target="_blank"
				:project="linksProject"
				class="project-sidebar-section"
			/>
			<ProjectSidebarTags
				v-if="categoryTags.length > 0"
				:project="{ categories: categoryTags, additional_categories: [] }"
				class="project-sidebar-section"
			/>
			<ProjectSidebarCreators
				v-if="creators.length > 0"
				:members="creators"
				:org-link="() => ''"
				:user-link="authorLink"
				link-target="_blank"
				user-link-target="_blank"
				class="project-sidebar-section"
			/>
			<div v-if="createdAt || updatedAt" class="project-sidebar-section flex flex-col gap-3">
				<h2 class="m-0 text-lg">{{ formatMessage(commonMessages.detailsLabel) }}</h2>
				<div
					class="flex flex-col gap-3 [&>div>svg]:mt-[1px] [&>div>svg]:shrink-0 [&>div]:flex [&>div]:items-start [&>div]:gap-2"
				>
					<div v-if="createdAt" v-tooltip="formatDateTime(createdAt)">
						<CalendarIcon aria-hidden="true" />
						<div>
							{{
								capitalizeString(
									formatMessage(commonMessages.projectCreated, {
										date: formatRelativeTime(createdAt),
									}),
								)
							}}
						</div>
					</div>
					<div v-if="updatedAt" v-tooltip="formatDateTime(updatedAt)">
						<VersionIcon aria-hidden="true" />
						<div>
							{{
								capitalizeString(
									formatMessage(commonMessages.projectUpdated, {
										date: formatRelativeTime(updatedAt),
									}),
								)
							}}
						</div>
					</div>
				</div>
			</div>
		</Teleport>
		<div v-if="headerProject" class="flex flex-col gap-4 p-6">
			<div
				v-if="installContext"
				class="sticky top-0 z-20 -mx-6 -mt-6 rounded-tl-[--radius-xl] border-0 border-b border-solid bg-surface-1 px-6 py-4 border-surface-5"
			>
				<BrowseInstallHeader :install-context="installContext" />
			</div>
			<ProjectPageHeader :project="headerProject">
				<template #actions>
					<Button
						type="colored"
						color="brand"
						size="xl"
						native-type="button"
						:disabled="installed || installing"
						@click="install(null)"
					>
						<SpinnerIcon v-if="installing" class="animate-spin" />
						<CheckIcon v-else-if="installed" />
						<DownloadIcon v-else />
						{{
							installed
								? formatMessage(commonMessages.installedLabel)
								: installing
									? formatMessage(commonMessages.installingLabel)
									: formatMessage(commonMessages.installButton)
						}}
					</Button>
					<IconButton
						v-tooltip="formatMessage(favorite ? messages.removeFavorite : messages.addFavorite)"
						type="quiet"
						size="xl"
						:label="formatMessage(favorite ? messages.removeFavorite : messages.addFavorite)"
						@click="toggleFavorite(props.id)"
					>
						<StarIcon :class="favorite ? 'fill-current text-brand-orange' : ''" />
					</IconButton>
					<TeleportOverflowMenu
						v-if="websiteUrl"
						type="quiet"
						size="xl"
						:label="formatMessage(messages.moreOptions)"
						:options="moreActions"
					>
						<MoreVerticalIcon />
					</TeleportOverflowMenu>
				</template>
			</ProjectPageHeader>
			<div class="flex flex-wrap items-center justify-between gap-3">
				<NavTabs :links="tabs" />
				<div id="project-tabs-actions" class="flex items-center empty:hidden" />
			</div>
			<RouterView
				v-slot="{ Component, route: tabRoute }"
				:project="tabProject"
				:instance="instance"
				:installed="installed"
				:installed-version="installedVersion"
				:installing="installing"
				:install="install"
			>
				<div v-if="Component" :key="tabRoute.path" class="nm-page-enter">
					<component
						:is="Component"
						:project="tabProject"
						:instance="instance"
						:installed="installed"
						:installed-version="installedVersion"
						:installing="installing"
						:install="install"
					/>
				</div>
			</RouterView>
		</div>
		<div
			v-else-if="projectQuery.isPending.value"
			class="flex flex-col gap-5 p-6 animate-pulse"
			aria-hidden="true"
		>
			<div class="flex flex-wrap items-center justify-between gap-4">
				<div class="flex min-w-0 flex-1 items-center gap-4">
					<div class="size-24 shrink-0 rounded-2xl bg-surface-3" />
					<div class="flex min-w-0 flex-1 flex-col gap-2.5">
						<div class="h-7 w-64 max-w-[70%] rounded-lg bg-surface-3" />
						<div class="h-4 w-96 max-w-[90%] rounded-md bg-surface-3/80" />
						<div class="flex gap-2">
							<div class="h-5 w-24 rounded-full bg-surface-3/70" />
							<div class="h-5 w-20 rounded-full bg-surface-3/70" />
							<div class="h-5 w-16 rounded-full bg-surface-3/70" />
						</div>
					</div>
				</div>
				<div class="h-11 w-36 shrink-0 rounded-xl bg-surface-3" />
			</div>
			<div class="flex gap-2">
				<div class="h-10 w-28 rounded-full bg-surface-3" />
				<div class="h-10 w-24 rounded-full bg-surface-3/70" />
			</div>
			<div
				class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-2 p-6"
			>
				<div class="h-5 w-48 rounded-md bg-surface-3" />
				<div class="h-4 w-full rounded-md bg-surface-3/80" />
				<div class="h-4 w-11/12 rounded-md bg-surface-3/80" />
				<div class="h-4 w-4/5 rounded-md bg-surface-3/70" />
				<div class="mt-2 h-40 w-full rounded-xl bg-surface-3/60" />
			</div>
		</div>
		<p v-else class="p-6 text-secondary">{{ formatMessage(messages.loadError) }}</p>
	</div>
</template>

<style scoped lang="scss">
// The same sections, spacing and dividers as a Modrinth project's sidebar.
.project-sidebar-section {
	@apply flex flex-col gap-2 border-0 border-b-[1px] border-solid border-[--brand-gradient-border] p-4;
}
</style>
