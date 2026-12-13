<template>
	<div class="w-full min-h-full p-2 !animate-none">
		<Teleport v-if="orgPending" to="#sidebar-teleport-target">
			<div class="p-4">
				<ProjectSidebarCreators
					loading
					:heading="formatMessage(messages.membersHeading)"
					:members="[]"
					:org-link="(slug) => `/organization/${encodeURIComponent(slug)}`"
					:user-link="(username) => `/user/${encodeURIComponent(username)}`"
				/>
			</div>
		</Teleport>
		<div v-if="orgPending" class="flex items-center justify-center py-16">
			<SpinnerIcon class="size-8 animate-spin text-secondary" aria-hidden="true" />
		</div>
		<div v-else-if="!organization" class="mx-auto max-w-lg py-12 text-center">
			<h1 class="m-0 text-2xl font-bold text-contrast">
				{{ formatMessage(messages.notFoundTitle) }}
			</h1>
			<p class="mt-2 text-secondary">
				{{ formatMessage(messages.notFoundDescription) }}
			</p>
			<Button type="outlined" class="mt-4" @click="router.back()">
				{{ formatMessage(commonMessages.backButton) }}
			</Button>
		</div>
		<NormalPage v-else sidebar="right" full-width>
			<template #header>
				<PageHeader :title="organization.name" :summary="organization.description">
					<template #leading>
						<Avatar
							:src="organization.icon_url"
							:alt="organization.name"
							:tint-by="organization.id"
							size="96px"
						/>
					</template>
					<template #badges>
						<PageHeaderBadgeItem :icon="OrganizationIcon" class="px-0 text-primary">
							{{ formatMessage(messages.organizationBadge) }}
						</PageHeaderBadgeItem>
					</template>
					<template #metadata>
						<PageHeaderMetadata>
							<PageHeaderMetadataItem :icon="UsersIcon">
								{{ formatMessage(messages.membersCount, { count: sortedMembers.length }) }}
							</PageHeaderMetadataItem>
							<PageHeaderMetadataItem v-if="projectsData" :icon="BoxIcon">
								{{ formatMessage(messages.projectsCount, { count: projects.length }) }}
							</PageHeaderMetadataItem>
							<PageHeaderMetadataItem v-if="projectsData" :icon="DownloadIcon">
								{{
									formatMessage(messages.downloadsCount, {
										count: formatCompactNumber(totalDownloads),
									})
								}}
							</PageHeaderMetadataItem>
						</PageHeaderMetadata>
					</template>
					<template #actions>
						<PageHeaderActions>
							<TeleportOverflowMenu
								:options="headerMenuOptions"
								:label="formatMessage(messages.moreOptionsLabel)"
								type="quiet"
								size="xl"
							>
								<MoreVerticalIcon />
							</TeleportOverflowMenu>
						</PageHeaderActions>
					</template>
				</PageHeader>
			</template>

			<NavTabs v-if="projectTabs.length > 2" :links="projectTabs" replace page-nav />
			<div v-if="projectsPending" class="flex items-center justify-center py-12">
				<SpinnerIcon class="size-6 animate-spin text-secondary" aria-hidden="true" />
			</div>
			<Button v-else-if="projectsError && !projectsData" @click="refetch()">{{
				formatMessage(commonMessages.retryButton)
			}}</Button>
			<div
				v-else-if="filteredProjects.length === 0"
				class="card-surface bg-surface-2 p-8 text-center text-secondary"
			>
				{{ formatMessage(messages.noProjects) }}
			</div>
			<ProjectList v-else :projects="filteredProjects" link-mode="app">
				<template #actions="{ project }">
					<Button
						v-if="project.minecraft_server == null"
						type="outlined"
						class="!text-brand [&>svg]:!text-brand !shadow-[inset_0_0_0_1px_var(--color-brand)]"
						:loading="installingIds.has(project.id)"
						@click.stop="installProject(project)"
					>
						<DownloadIcon v-if="project.project_types.includes('modpack')" aria-hidden="true" />
						<PlusIcon v-else aria-hidden="true" />
						{{
							formatMessage(
								project.project_types.includes('modpack')
									? commonMessages.installButton
									: messages.installToInstance,
							)
						}}
					</Button>
				</template>
			</ProjectList>

			<template #sidebar>
				<ProjectSidebarCreators
					v-if="sortedMembers.length"
					:heading="formatMessage(messages.membersHeading)"
					:members="sortedMembers"
					:org-link="(slug) => `/organization/${encodeURIComponent(slug)}`"
					:user-link="(username) => `/user/${encodeURIComponent(username)}`"
					preserve-order
					class="gap-2 border-0 border-b border-solid border-[--brand-gradient-border] p-4"
				/>
			</template>
		</NormalPage>
	</div>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	BoxIcon,
	CopyIcon,
	DownloadIcon,
	ExternalIcon,
	MoreVerticalIcon,
	OrganizationIcon,
	PlusIcon,
	SpinnerIcon,
	UsersIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	commonMessages,
	defineMessages,
	getProjectTypeCategoryMessage,
	injectModrinthClient,
	injectNotificationManager,
	NavTabs,
	NormalPage,
	PageHeader,
	PageHeaderActions,
	PageHeaderBadgeItem,
	PageHeaderMetadata,
	ProjectList,
	ProjectSidebarCreators,
	catalogProjectTypes,
	filterProjectsByType,
	parseProjectTypeRouteParam,
	PageHeaderMetadataItem,
	useCompactNumber,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { organizationOptions, rememberProjects } from '@/features/projects/catalog-queries'
import { injectContentInstall } from '@/providers/content-install'
import { useBreadcrumb } from '@/shared/breadcrumbs'

const route = useRoute()
const router = useRouter()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const contentInstall = injectContentInstall()
const { addNotification, handleError } = injectNotificationManager()
const { formatCompactNumber } = useCompactNumber()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	organizationBadge: {
		id: 'app.organization.badge',
		defaultMessage: 'Organization',
	},
	membersHeading: {
		id: 'app.organization.members.heading',
		defaultMessage: 'Members',
	},
	membersCount: {
		id: 'app.organization.members.count',
		defaultMessage: '{count, plural, one {# member} other {# members}}',
	},
	projectsCount: {
		id: 'app.organization.projects.count',
		defaultMessage: '{count, plural, one {# project} other {# projects}}',
	},
	downloadsCount: {
		id: 'app.organization.downloads.count',
		defaultMessage: '{count} downloads',
	},
	noProjects: {
		id: 'app.organization.projects.empty',
		defaultMessage: 'This organization has no projects in this category.',
	},
	notFoundTitle: {
		id: 'app.organization.not-found.title',
		defaultMessage: 'Organization not found',
	},
	notFoundDescription: {
		id: 'app.organization.not-found.description',
		defaultMessage: 'The requested organization could not be loaded.',
	},
	moreOptionsLabel: {
		id: 'app.organization.more-options',
		defaultMessage: 'More options',
	},
	openOnWebsite: {
		id: 'app.organization.open-website',
		defaultMessage: 'Open on Modrinth',
	},
	copyId: {
		id: 'app.organization.copy-id',
		defaultMessage: 'Copy ID',
	},
	idCopied: {
		id: 'app.organization.id-copied',
		defaultMessage: 'Organization ID copied to clipboard.',
	},
	installToInstance: {
		id: 'app.user.project.install-to-instance',
		defaultMessage: 'Install to instance',
	},
})

const orgId = ref(String(route.params.organization ?? ''))
const orgPath = ref(route.fullPath)
watch(
	() => route.fullPath,
	(path) => {
		if (route.name !== 'Organization') return
		orgId.value = String(route.params.organization)
		orgPath.value = path
	},
	{ flush: 'sync' },
)

const { data: organization, isPending: orgPending } = useQuery(
	computed(() => organizationOptions(client, queryClient, orgId.value)),
)

const {
	data: projectsData,
	isPending: projectsPending,
	isError: projectsError,
	refetch,
} = useQuery({
	queryKey: computed(() => ['organization', 'v3', orgId.value, 'projects']),
	queryFn: async ({ signal }) => {
		const list = await client.labrinth.organizations_v3.getProjects(orgId.value, signal)
		signal.throwIfAborted()
		rememberProjects(queryClient, list)
		return list
	},
	enabled: computed(() => Boolean(orgId.value)),
	staleTime: 60_000,
})

const projects = computed<Labrinth.Projects.v3.Project[]>(() =>
	(projectsData.value ?? []).slice().sort((a, b) => b.downloads - a.downloads),
)

const totalDownloads = computed(() =>
	projects.value.reduce((sum, p) => sum + (p.downloads ?? 0), 0),
)

const sortedMembers = computed(() => {
	const members = organization.value?.members ?? []
	return members
		.filter((member) => member.accepted)
		.sort((a, b) => {
			if (a.is_owner !== b.is_owner) return a.is_owner ? -1 : 1
			return (a.ordering ?? 0) - (b.ordering ?? 0)
		})
})

const availableProjectTypes = computed(() => catalogProjectTypes(projects.value))

const projectTabs = computed(() => {
	const basePath = `/organization/${encodeURIComponent(orgId.value)}`
	return [
		{
			label: formatMessage(commonMessages.allProjectType),
			href: basePath,
		},
		...availableProjectTypes.value.map((type) => ({
			label: formatMessage(getProjectTypeCategoryMessage(type)),
			href: `${basePath}/${type}s`,
		})),
	]
})

const filteredProjects = computed(() =>
	filterProjectsByType(projects.value, parseProjectTypeRouteParam(route.params.projectType)),
)

const headerMenuOptions = computed(() => [
	{
		id: 'open-website',
		label: formatMessage(messages.openOnWebsite),
		icon: ExternalIcon,
		action: () => {
			const slug = organization.value?.slug || orgId.value
			void openUrl(`https://modrinth.com/organization/${encodeURIComponent(slug)}`)
		},
	},
	{
		id: 'copy-id',
		label: formatMessage(messages.copyId),
		icon: CopyIcon,
		action: () => {
			if (!organization.value?.id) return
			void navigator.clipboard.writeText(organization.value.id)
			addNotification({
				type: 'success',
				title: formatMessage(messages.copyId),
				text: formatMessage(messages.idCopied),
			})
		},
	},
])

useBreadcrumb({
	slot: 'organization',
	id: () => `organization:${orgId.value}`,
	label: () => organization.value?.name || orgId.value,
	visual: () =>
		organization.value?.icon_url
			? { type: 'image', src: organization.value.icon_url, alt: organization.value.name }
			: { type: 'icon', component: OrganizationIcon },
	to: orgPath,
})

const installingIds = ref(new Set<string>())

async function installProject(project: Labrinth.Projects.v3.Project) {
	if (installingIds.value.has(project.id)) return
	installingIds.value.add(project.id)
	try {
		await contentInstall.install(
			project.id,
			null,
			null,
			'OrganizationPage',
			() => installingIds.value.delete(project.id),
			(instanceId) => router.push(`/instance/${encodeURIComponent(instanceId)}`),
		)
	} catch (error) {
		installingIds.value.delete(project.id)
		handleError(error)
	}
}
</script>
