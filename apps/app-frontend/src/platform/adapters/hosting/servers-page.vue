<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { ServerStackIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectModrinthClient,
	ServersManagePageIndex,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

import { config } from '@/config'
import { createLocalServerShell } from '@/platform/app-lib/local-server/commands'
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

useRootBreadcrumb({
	slot: 'root',
	id: 'servers',
	label: () => formatMessage(messages.breadcrumb),
	to: '/hosting/manage/',
	visual: { type: 'icon', component: ServerStackIcon },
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
		await queryClient.invalidateQueries({ queryKey: ['servers'] })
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
		allow-offline-server-list
	>
		<template #local-server="{ close }">
			<div
				class="card-surface shadow-none bg-surface-2 mt-4 flex flex-wrap items-center justify-between gap-4 p-4"
			>
				<p class="m-0 text-secondary">{{ formatMessage(messages.localDescription) }}</p>
				<Button
					type="outlined"
					:loading="creatingLocal"
					@click="createAndOpenLocalServer(close)"
				>
					<ServerStackIcon aria-hidden="true" />
					{{ formatMessage(messages.localTitle) }}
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
