<script setup lang="ts">
import {
	BoxIcon,
	BoxPlusIcon,
	CalendarIcon,
	EditIcon,
	ExternalIcon,
	GlobeIcon,
	HeartMinusIcon,
	LibraryIcon,
	LinkIcon,
	LockIcon,
	MoreVerticalIcon,
	SearchIcon,
	TrashIcon,
	UpdatedIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	catalogProjectTypes,
	commonMessages,
	createSearchMatcher,
	defineMessages,
	DropdownSelect,
	filterProjectsByType,
	getProjectTypeCategoryMessage,
	injectAuth,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	LoadingIndicator,
	NavTabs,
	NormalPage,
	PageHeader,
	PageHeaderActions,
	PageHeaderMetadata,
	PageHeaderMetadataItem,
	parseProjectTypeRouteParam,
	ProjectList,
	SidebarCard,
	TeleportOverflowMenu,
	useRelativeTime,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import CollectionDeleteModal from '@/components/ui/modal/CollectionDeleteModal.vue'
import CollectionEditModal from '@/components/ui/modal/CollectionEditModal.vue'
import { rememberProjects } from '@/features/projects/catalog-queries'
import CollectionPackModal from '@/features/projects/CollectionPackModal.vue'
import { invalidateCollectionLists, useFollowingCollection } from '@/features/projects/collections'
import {
	type Collection,
	removeProjectFromCollection,
	unfollowProject,
} from '@/helpers/modrinth-api'
import { useBreadcrumb } from '@/shared/breadcrumbs'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()
const route = useRoute()
const router = useRouter()
const client = injectModrinthClient()
const auth = injectAuth()
const cache = useQueryClient()
const following = useFollowingCollection()
const messages = defineMessages({
	createdAtLabel: {
		id: 'collection.label.created-at',
		defaultMessage: 'Created {ago}',
	},
	updatedAtLabel: { id: 'collection.label.updated-at', defaultMessage: 'Updated {ago}' },
	curatedByLabel: {
		id: 'collection.label.curated-by',
		defaultMessage: 'Curated by',
	},
	projectsCount: {
		id: 'app.organization.projects.count',
		defaultMessage: '{count, plural, one {# project} other {# projects}}',
	},
	more: { id: 'app.organization.more-options', defaultMessage: 'More options' },
	unavailable: {
		id: 'app.collection.unavailable',
		defaultMessage: 'This collection is unavailable. It may be private or deleted.',
	},
	edit: { id: 'collection.edit', defaultMessage: 'Edit' },
	delete: { id: 'collection.delete', defaultMessage: 'Delete' },
	openOnWeb: { id: 'collection.open-on-web', defaultMessage: 'Open on web' },
	noMatching: { id: 'collection.no-matching', defaultMessage: 'No matching projects' },
	noFollowed: {
		id: 'collection.no-followed',
		defaultMessage: "You haven't followed any projects yet",
	},
	noProjects: { id: 'collection.no-projects', defaultMessage: 'No projects in this collection' },
	unfollowProject: { id: 'collection.unfollow-project', defaultMessage: 'Unfollow project' },
	removeProject: { id: 'collection.remove-project', defaultMessage: 'Remove project' },
	sortBy: { id: 'collection.sort-by', defaultMessage: 'Sort by: ' },
	sortByName: { id: 'collection.sort-by-name', defaultMessage: 'Sort by' },
	sortNameAsc: { id: 'collection.sort.name', defaultMessage: 'Name (A-Z)' },
	sortDownloads: { id: 'collection.sort.downloads', defaultMessage: 'Downloads' },
	sortFollowers: { id: 'collection.sort.followers', defaultMessage: 'Followers' },
	sortUpdated: { id: 'collection.sort.updated', defaultMessage: 'Recently updated' },
	searchPlaceholder: { id: 'collection.search-placeholder', defaultMessage: 'Search projects...' },
	createPack: { id: 'collection.pack.action', defaultMessage: 'Create instance from collection' },
})

const searchQuery = ref('')

type SortMode = 'name' | 'downloads' | 'followers' | 'updated'
const SORT_OPTIONS: SortMode[] = ['name', 'downloads', 'followers', 'updated']
const SORT_STORAGE_KEY = 'noctrinth:collection:followed-sort'

function loadInitialSort(): SortMode {
	try {
		const raw = localStorage.getItem(SORT_STORAGE_KEY)
		if (raw && (SORT_OPTIONS as string[]).includes(raw)) return raw as SortMode
	} catch {
		// ignore
	}
	return 'downloads'
}

const sortMode = ref<SortMode>(loadInitialSort())

function setSortMode(value: SortMode) {
	sortMode.value = value
	try {
		localStorage.setItem(SORT_STORAGE_KEY, value)
	} catch {
		// ignore
	}
}

function formatSortOption(option: SortMode): string {
	switch (option) {
		case 'name':
			return formatMessage(messages.sortNameAsc)
		case 'downloads':
			return formatMessage(messages.sortDownloads)
		case 'followers':
			return formatMessage(messages.sortFollowers)
		case 'updated':
			return formatMessage(messages.sortUpdated)
	}
}

const editModal = ref<InstanceType<typeof CollectionEditModal>>()
const deleteModal = ref<InstanceType<typeof CollectionDeleteModal>>()
const packModal = ref<InstanceType<typeof CollectionPackModal>>()

function openPackModal(event: MouseEvent) {
	if (!collection.value || !projects.value?.length) return
	packModal.value?.show(event, collection.value.name, projects.value, collection.value.projects)
}

const id = ref(String(route.params.id))
const path = ref(route.fullPath)
watch(
	() => route.fullPath,
	(next) => {
		if (route.name !== 'Collection') return
		if (id.value !== route.params.id) searchQuery.value = ''
		id.value = String(route.params.id)
		path.value = next
	},
	{ flush: 'sync' },
)

const isFollowing = computed(() => id.value === 'following')
const viewer = computed(() => auth.user.value?.id)
const key = computed(() => ['collection', viewer.value, id.value])
const {
	data: collection,
	isPending,
	refetch,
} = useQuery({
	queryKey: key,
	queryFn: async (): Promise<Collection> => {
		if (!isFollowing.value) return client.labrinth.collections.get(encodeURIComponent(id.value))
		if (!viewer.value) throw new Error('Sign in required')
		return {
			...following.value,
			user: viewer.value,
			status: 'private',
			color: null,
			created: '',
			updated: '',
			projects: [],
		}
	},
	retry: false,
	staleTime: 0,
})
const isOwner = computed(
	() => !isFollowing.value && !!viewer.value && viewer.value === collection.value?.user,
)
const { data: creator } = useQuery({
	queryKey: computed(() => ['user', collection.value?.user]),
	queryFn: () => client.labrinth.users_v3.get(collection.value!.user),
	enabled: computed(() => !!collection.value?.user && !isFollowing.value),
	staleTime: 30_000,
})
async function fetchProjectsByIds(projectIds: string[]) {
	const segmentSize = 800
	const segments = []
	for (let i = 0; i < projectIds.length; i += segmentSize) {
		segments.push(projectIds.slice(i, i + segmentSize))
	}
	const results = await Promise.all(
		segments.map((ids) => client.labrinth.projects_v3.getMultiple(ids)),
	)
	return results.flat()
}

const projectKey = computed(() => [...key.value, 'projects', collection.value?.projects])
const {
	data: projects,
	isPending: loadingProjects,
	refetch: retryProjects,
} = useQuery({
	queryKey: projectKey,
	enabled: computed(() => !!collection.value),
	queryFn: async ({ signal }) => {
		const current = collection.value!
		const list = isFollowing.value
			? await client.labrinth.users_v3.getFollowedProjects(current.user)
			: await fetchProjectsByIds(current.projects)
		signal.throwIfAborted()
		rememberProjects(cache, list)
		return list
	},
	staleTime: computed(() => (isFollowing.value ? 0 : 60_000)),
})
const tabs = computed(() => {
	const base = `/collection/${encodeURIComponent(id.value)}`
	return [
		{ label: formatMessage(commonMessages.allProjectType), href: base },
		...catalogProjectTypes(projects.value ?? []).map((type) => ({
			label: formatMessage(getProjectTypeCategoryMessage(type)),
			href: `${base}/${type}s`,
		})),
	]
})
const filteredProjects = computed(() => {
	const matches = createSearchMatcher(searchQuery.value)
	return filterProjectsByType(
		projects.value ?? [],
		parseProjectTypeRouteParam(route.params.projectType),
	)
		.filter((project) => matches(project.name, project.summary))
		.sort((a, b) => {
			switch (sortMode.value) {
				case 'downloads':
					return b.downloads - a.downloads
				case 'followers':
					return b.followers - a.followers
				case 'updated':
					return Date.parse(b.updated) - Date.parse(a.updated)
				default:
					return a.name.localeCompare(b.name)
			}
		})
})
const options = computed(() => [
	{
		id: 'web',
		label: formatMessage(messages.openOnWeb),
		icon: ExternalIcon,
		action: () => {
			void openUrl(`https://modrinth.com/collection/${encodeURIComponent(id.value)}`)
		},
	},
	...(isOwner.value
		? [
				{
					id: 'delete',
					label: formatMessage(messages.delete),
					icon: TrashIcon,
					action: () => deleteModal.value?.show(collection.value!),
				},
			]
		: []),
])
useBreadcrumb({
	slot: 'collection',
	id: () => `collection:${id.value}`,
	label: () => collection.value?.name || id.value,
	visual: () =>
		collection.value?.icon_url
			? { type: 'image', src: collection.value.icon_url, alt: collection.value.name }
			: { type: 'icon', component: LibraryIcon },
	to: path,
})

function onEditSaved(updated: Collection) {
	cache.setQueryData(['collection', updated.user, updated.id], updated)
	invalidateCollectionLists(cache)
}
function onDeleted(deleted: Collection) {
	cache.removeQueries({ queryKey: ['collection', deleted.user, deleted.id] })
	invalidateCollectionLists(cache)
	void router.replace(`/user/${encodeURIComponent(deleted.user)}/collections`)
}

const removingId = ref<string | null>(null)
async function removeProject(projectId: string) {
	const current = collection.value
	if (!current || removingId.value || (!isFollowing.value && !isOwner.value)) return
	const target = projectKey.value
	const remaining = projects.value?.filter((p) => p.id !== projectId)
	removingId.value = projectId
	try {
		if (current.id === 'following') {
			await unfollowProject(projectId)
			cache.setQueryData(target, remaining)
		} else {
			await removeProjectFromCollection(current.id, projectId, current.projects)
			const ids = current.projects.filter((id) => id !== projectId)
			cache.setQueryData(['collection', current.user, current.id, 'projects', ids], remaining)
			onEditSaved({ ...current, projects: ids, updated: new Date().toISOString() })
		}
	} catch (error) {
		handleError(error)
	} finally {
		removingId.value = null
	}
}
</script>

<template>
	<div class="w-full min-h-full p-2 !animate-none">
		<CollectionEditModal ref="editModal" @saved="onEditSaved" />
		<CollectionDeleteModal ref="deleteModal" @deleted="onDeleted" />
		<CollectionPackModal ref="packModal" />
		<div v-if="isPending" class="flex justify-center py-16"><LoadingIndicator /></div>
		<div v-else-if="!collection" class="py-12 text-center">
			<Button v-if="isFollowing && !viewer" @click="auth.requestSignIn(route.fullPath)">{{
				formatMessage(commonMessages.signInButton)
			}}</Button>
			<template v-else>
				<p>{{ formatMessage(messages.unavailable) }}</p>
				<Button @click="refetch()">{{ formatMessage(commonMessages.retryButton) }}</Button>
			</template>
		</div>
		<NormalPage v-else sidebar="right" full-width>
			<template #header>
				<PageHeader :title="collection.name">
					<template #leading
						><Avatar
							:src="collection.icon_url"
							:alt="collection.name"
							size="64px"
							:tint-by="collection.id"
					/></template>
					<template #metadata>
						<PageHeaderMetadata>
							<PageHeaderMetadataItem v-if="collection.status === 'private'" :icon="LockIcon">{{
								formatMessage(commonMessages.privateLabel)
							}}</PageHeaderMetadataItem>
							<PageHeaderMetadataItem
								v-else-if="collection.status === 'unlisted'"
								:icon="LinkIcon"
								>{{ formatMessage(commonMessages.unlistedLabel) }}</PageHeaderMetadataItem
							>
							<PageHeaderMetadataItem v-else-if="collection.status === 'rejected'" :icon="XIcon">{{
								formatMessage(commonMessages.rejectedLabel)
							}}</PageHeaderMetadataItem>
							<PageHeaderMetadataItem v-else-if="isOwner" :icon="GlobeIcon">{{
								formatMessage(commonMessages.publicLabel)
							}}</PageHeaderMetadataItem>
							<PageHeaderMetadataItem v-if="projects" :icon="BoxIcon">{{
								formatMessage(messages.projectsCount, { count: projects.length })
							}}</PageHeaderMetadataItem>
						</PageHeaderMetadata>
					</template>
					<template #actions>
						<PageHeaderActions>
							<Button v-if="projects?.length" @click="openPackModal">
								<BoxPlusIcon />{{ formatMessage(messages.createPack) }}
							</Button>
							<Button v-if="isOwner" @click="editModal?.show(collection)"
								><EditIcon />{{ formatMessage(messages.edit) }}</Button
							>
							<TeleportOverflowMenu
								v-if="!isFollowing"
								:options="options"
								:label="formatMessage(messages.more)"
								type="quiet"
								size="xl"
								><MoreVerticalIcon
							/></TeleportOverflowMenu>
						</PageHeaderActions>
					</template>
				</PageHeader>
			</template>
			<template #sidebar>
				<SidebarCard
					v-if="collection.description"
					:title="formatMessage(commonMessages.descriptionLabel)"
					class="border-0 border-b border-solid border-[--brand-gradient-border]"
				>
					<p class="m-0 whitespace-pre-line break-words">{{ collection.description }}</p>
				</SidebarCard>
				<SidebarCard
					v-if="creator && !isFollowing"
					:title="formatMessage(messages.curatedByLabel)"
					class="border-0 border-b border-solid border-[--brand-gradient-border]"
				>
					<RouterLink
						:to="`/user/${encodeURIComponent(creator.username)}`"
						class="flex items-center gap-2 text-primary hover:underline"
					>
						<Avatar :src="creator.avatar_url" size="32px" circle />
						<span class="truncate">{{ creator.username }}</span>
					</RouterLink>
				</SidebarCard>
				<SidebarCard v-if="!isFollowing" :title="formatMessage(commonMessages.detailsLabel)">
					<span class="flex items-center gap-2"
						><CalendarIcon />{{
							formatMessage(messages.createdAtLabel, {
								ago: formatRelativeTime(collection.created),
							})
						}}</span
					>
					<span v-if="collection.updated !== collection.created" class="flex items-center gap-2"
						><UpdatedIcon />{{
							formatMessage(messages.updatedAtLabel, {
								ago: formatRelativeTime(collection.updated),
							})
						}}</span
					>
				</SidebarCard>
			</template>
			<NavTabs v-if="tabs.length > 2 || route.params.projectType" :links="tabs" replace page-nav />
			<div v-if="loadingProjects" class="flex justify-center py-12"><LoadingIndicator /></div>
			<Button v-else-if="!projects" @click="retryProjects()">{{
				formatMessage(commonMessages.retryButton)
			}}</Button>
			<template v-else>
				<div v-if="projects.length" class="mb-3 flex flex-wrap items-center gap-3">
					<Input
						v-model="searchQuery"
						:icon="SearchIcon"
						type="text"
						clearable
						:placeholder="formatMessage(messages.searchPlaceholder)"
						wrapper-class="min-w-0 flex-[1_1_15rem]"
					/>
					<DropdownSelect
						v-slot="{ selected }"
						:model-value="sortMode"
						class="!w-auto ml-auto"
						:name="formatMessage(messages.sortByName)"
						:options="SORT_OPTIONS"
						:display-name="formatSortOption"
						@update:model-value="setSortMode"
					>
						<span class="font-semibold text-primary">{{ formatMessage(messages.sortBy) }}</span>
						<span class="font-semibold text-secondary">{{ selected }}</span>
					</DropdownSelect>
				</div>
				<div v-if="!filteredProjects.length" class="card-surface p-8 text-center text-secondary">
					{{
						formatMessage(
							projects.length
								? messages.noMatching
								: isFollowing
									? messages.noFollowed
									: messages.noProjects,
						)
					}}
				</div>
				<ProjectList v-else :projects="filteredProjects" link-mode="app">
					<template v-if="isOwner || isFollowing" #actions="{ project }">
						<Button
							:disabled="!!removingId"
							:loading="removingId === project.id"
							@click.stop.prevent="removeProject(project.id)"
						>
							<HeartMinusIcon v-if="isFollowing" /><XIcon v-else />
							{{ formatMessage(isFollowing ? messages.unfollowProject : messages.removeProject) }}
						</Button>
					</template>
				</ProjectList>
			</template>
		</NormalPage>
	</div>
</template>
