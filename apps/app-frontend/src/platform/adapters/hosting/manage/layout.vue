<template>
	<div
		v-if="authUser"
		class="w-full pt-6"
		:class="isOverviewRoute ? 'flex min-h-full flex-col' : 'h-full'"
	>
		<p
			v-if="isLocalServer && isOverviewRoute"
			class="mx-6 mb-3 mt-0 flex items-center gap-2 text-sm text-secondary"
		>
			<span class="rounded-full bg-surface-4 px-2 py-1 text-xs font-bold text-orange">WIP</span>
			{{ formatMessage(messages.localWarning) }}
		</p>
		<ServersManageRootLayout
			:server-id="serverId"
			:layout-mode="isOverviewRoute ? 'fill' : 'page'"
			:reload-page="() => router.go(0)"
			:resolve-viewer="resolveViewer"
			:show-copy-id-action="appSettings.devMode"
			:site-url="config.siteUrl"
			:auth-user="authUser"
			:navigate-to-billing="() => openUrl('https://modrinth.com/settings/billing')"
			:navigate-to-admin-billing="
				(ownerId: string) => openUrl(`https://modrinth.com/admin/billing/${ownerId}`)
			"
			:navigate-to-servers="() => router.push('/hosting/manage')"
			:browse-modpacks="
				({ serverId: sid, worldId: wid, from }) => {
					router.push({
						path: '/browse/modpack',
						query: { sid, wid: wid ?? undefined, from },
					})
				}
			"
			:browse-content="
				({ serverId: sid, worldId: wid, type }) => {
					router.push({
						path: `/browse/${type}`,
						query: { sid, wid: wid ?? undefined },
					})
				}
			"
		>
			<template #default>
				<RouterView v-slot="{ Component }">
					<template v-if="Component">
						<Suspense>
							<component :is="Component" />
						</Suspense>
					</template>
				</RouterView>
			</template>
		</ServersManageRootLayout>
	</div>
	<section v-else-if="authReady" class="grid h-full place-content-center p-6 text-center">
		<h1 class="m-0 mb-4 text-3xl font-semibold text-contrast">
			{{ formatMessage(messages.title) }}
		</h1>
		<Button type="colored" color="brand" @click="auth.requestSignIn(route.fullPath)">
			<LogInIcon aria-hidden="true" />
			{{ formatMessage(messages.signIn) }}
		</Button>
	</section>
</template>

<script setup lang="ts">
import type { Archon, Labrinth } from '@modrinth/api-client'
import { LogInIcon, ServerStackIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	injectAuth,
	injectModrinthClient,
	serverKeys,
	ServersManageRootLayout,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import { config } from '@/config'
import { get_user } from '@/helpers/cache'
import { get as getCreds } from '@/helpers/mr_auth'
import { isLocalServerId } from '@/platform/app-lib/local-server/commands'
import { LOCAL_OWNER_ID } from '@/platform/local-hosting/mappers'
import { provideBreadcrumbParent, useBreadcrumb, useRootBreadcrumb } from '@/shared/breadcrumbs'
import { useCachedServerIcon } from '@/shared/composables/use-cached-server-icon'

const route = useRoute()
const router = useRouter()
const auth = injectAuth()
const authReady = computed(() => auth.isReady?.value ?? true)
const client = injectModrinthClient()
const queryClient = useQueryClient()
const appSettings = useAppSettings()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	hosting: { id: 'app.hosting.title', defaultMessage: 'Hosting' },
	localWarning: {
		id: 'noctrinth.local-server.wip',
		defaultMessage: 'Self-hosting is still in development. Some features are unavailable.',
	},
	thisPC: { id: 'servers.settings.network.local.addresses.this-pc', defaultMessage: 'This PC' },
	title: { id: 'servers.list-empty.modrinth-hosting-label', defaultMessage: 'Modrinth Hosting' },
	signIn: { id: 'servers.list-empty.sign-in-button', defaultMessage: 'Sign in to Modrinth' },
})

const serverRoute = shallowRef(router.currentRoute.value)
watch(
	router.currentRoute,
	(nextRoute) => {
		if (nextRoute.matched.some((record) => record.name === 'ServerManage')) {
			serverRoute.value = nextRoute
		}
	},
	{ flush: 'sync' },
)

const isOverviewRoute = computed(() => serverRoute.value.name === 'ServerManageOverview')

const serverId = computed(() => {
	const rawId = serverRoute.value.params.id
	return Array.isArray(rawId) ? (rawId[0] ?? '') : (rawId ?? '')
})
const isLocalServer = computed(() => isLocalServerId(serverId.value))

watch(
	serverId,
	(id) => {
		if (!isLocalServerId(id)) return
		for (const queryKey of [
			serverKeys.detail(id),
			serverKeys.detailV1(id),
			serverKeys.content(id),
			serverKeys.startup(id),
			['servers', 'local-config', id],
			['servers', 'properties', 'v1', id],
			['servers', 'users', 'v1', id],
			['files', id],
			['file-content', id],
			['backups', 'queue', id],
		]) {
			queryClient.setQueryDefaults(queryKey, { networkMode: 'always' })
		}
	},
	{ immediate: true, flush: 'sync' },
)

function getCachedServerName(id: string): string | undefined {
	return queryClient
		.getQueryData<Archon.Servers.v0.ServerGetResponse>(['servers'])
		?.servers.find((server) => server.server_id === id)?.name
}

const { data: serverData } = useQuery({
	queryKey: computed(() => ['servers', 'detail', serverId.value]),
	queryFn: () => client.archon.servers_v0.get(serverId.value),
	enabled: computed(() => Boolean((auth.user.value || isLocalServer.value) && serverId.value)),
	placeholderData: () =>
		queryClient
			.getQueryData<Archon.Servers.v0.ServerGetResponse>(['servers'])
			?.servers.find((server) => server.server_id === serverId.value),
	staleTime: 30_000,
})

const breadcrumbServerId = ref(serverId.value)
const breadcrumbLabel = ref(
	getCachedServerName(serverId.value) ?? formatMessage(commonMessages.loadingLabel),
)
watch(
	serverId,
	(value) => {
		if (!route.path.startsWith('/hosting/manage/') || route.name === 'Servers') return
		breadcrumbServerId.value = value
		breadcrumbLabel.value = getCachedServerName(value) ?? formatMessage(commonMessages.loadingLabel)
	},
	{ flush: 'sync' },
)
watch(
	serverData,
	(server) => {
		if (!route.path.startsWith('/hosting/manage/') || !server?.name) return
		breadcrumbLabel.value = server.name
	},
	{ immediate: true },
)

const serverIcon = useCachedServerIcon(() =>
	auth.user.value && !isLocalServer.value ? breadcrumbServerId.value : '',
)
const hostingBreadcrumb = useRootBreadcrumb({
	slot: 'root',
	id: 'servers',
	label: () => formatMessage(messages.hosting),
	to: '/hosting/manage/',
	visual: { type: 'icon', component: ServerStackIcon },
})
const serverBreadcrumb = useBreadcrumb(
	{
		slot: 'server',
		id: () => `server:${breadcrumbServerId.value}`,
		label: breadcrumbLabel,
		visual: () => ({
			type: 'image',
			src: serverIcon.value,
			alt: breadcrumbLabel.value,
		}),
		to: () => `/hosting/manage/${encodeURIComponent(breadcrumbServerId.value)}`,
	},
	{ parent: hostingBreadcrumb },
)
provideBreadcrumbParent(serverBreadcrumb)

watch(
	() => auth.user.value,
	(user, previousUser) => {
		if (user || !previousUser || isLocalServer.value) return
		if (route.path === '/hosting/manage' || route.path === '/hosting/manage/') return
		void router.replace('/hosting/manage')
	},
)

const authUser = computed(() => {
	if (isLocalServer.value) {
		return {
			id: LOCAL_OWNER_ID,
			username: formatMessage(messages.thisPC),
			email: '',
			created: new Date().toISOString(),
		}
	}
	const user = auth.user.value
	if (user?.id) {
		return {
			id: user.id,
			username: user.username,
			email: user.email ?? '',
			created: user.created,
		}
	}
	return undefined
})

async function resolveViewer(): Promise<{ userId: string | null; userRole: string | null }> {
	if (isLocalServer.value) return { userId: LOCAL_OWNER_ID, userRole: null }
	const credentials = await getCreds().catch(() => null)
	if (!credentials?.user_id) {
		return { userId: null, userRole: null }
	}

	const user = await get_user(credentials.user_id, 'bypass').catch(() => null)
	const typedUser = user as Labrinth.Users.v2.User | null
	return {
		userId: credentials.user_id,
		userRole: typedUser?.role ?? null,
	}
}
</script>
