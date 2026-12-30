<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { RightArrowIcon, ServerStackIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	injectModrinthClient,
	ServersManagePageIndex,
	useDebugLogger,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'

import { config } from '@/config'
import { createLocalServerShell, listLocalServers } from '@/platform/app-lib/local-server/commands'
import { toArchonServerV0 } from '@/platform/local-hosting/mappers'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'

const messages = defineMessages({
	breadcrumb: { id: 'app.hosting.title', defaultMessage: 'Hosting' },
	localTitle: { id: 'noctrinth.local-server.title', defaultMessage: 'Host on this PC' },
	localDescription: {
		id: 'noctrinth.local-server.description',
		defaultMessage: 'Run a Minecraft Java server on your computer without a hosting subscription.',
	},
})

const { formatMessage } = useVIntl()
const router = useRouter()
const queryClient = useQueryClient()

const stripePublishableKey = (config.stripePublishableKey as string) || ''

const client = injectModrinthClient()
const creatingLocal = ref(false)
const debug = useDebugLogger('Hosting')
debug('Initializing server list')
onMounted(() => debug('Server list mounted'))

useRootBreadcrumb({
	slot: 'root',
	id: 'servers',
	label: () => formatMessage(messages.breadcrumb),
	to: '/hosting/manage/',
	visual: { type: 'icon', component: ServerStackIcon },
})

const { data: localServers, isPending: localPending } = useQuery({
	queryKey: ['servers', 'local'],
	queryFn: listLocalServers,
	networkMode: 'always',
	select: (servers) => servers.map(toArchonServerV0),
	refetchInterval: 5000,
	staleTime: 0,
})

const { data: products } = useQuery({
	queryKey: ['billing', 'products'],
	queryFn: () => client.labrinth.billing_internal.getProducts(),
})

const resolvedProducts = computed<Labrinth.Billing.Internal.Product[]>(() => products.value ?? [])

async function createAndOpenLocalServer(close?: () => boolean | undefined) {
	if (creatingLocal.value) return
	creatingLocal.value = true
	try {
		const created = await createLocalServerShell()
		close?.()
		void queryClient.invalidateQueries({ queryKey: ['servers'] })
		await router.push(`/hosting/manage/${encodeURIComponent(created.id)}`)
	} finally {
		creatingLocal.value = false
	}
}
</script>

<template>
	<ServersManagePageIndex
		:stripe-publishable-key="stripePublishableKey"
		:products="resolvedProducts"
		:local-servers="localServers"
		:local-pending="localPending"
		allow-offline-server-list
	>
		<template #local-server="{ close }">
			<div
				class="card-surface shadow-none bg-surface-2 mt-4 flex flex-wrap items-center justify-between gap-4 border-2 border-transparent p-5"
			>
				<div class="flex min-w-0 flex-[1_1_20rem] flex-col gap-1">
					<div class="flex flex-wrap items-center gap-2 text-2xl font-semibold text-contrast">
						{{ formatMessage(messages.localTitle) }}
					</div>
					<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.localDescription) }}</p>
				</div>
				<Button class="shrink-0" :loading="creatingLocal" @click="createAndOpenLocalServer(close)">
					{{ formatMessage(commonMessages.continueButton) }}
					<RightArrowIcon class="size-4" aria-hidden="true" />
				</Button>
			</div>
		</template>
		<template #local-server-unavailable-hosting>
			<Button
				type="outlined"
				class="mt-3"
				:loading="creatingLocal"
				@click="createAndOpenLocalServer()"
			>
				{{ formatMessage(messages.localTitle) }}
			</Button>
		</template>
	</ServersManagePageIndex>
</template>
