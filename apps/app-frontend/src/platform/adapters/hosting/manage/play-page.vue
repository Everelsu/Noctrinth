<script setup lang="ts">
import {
	injectFileDownload,
	injectModrinthServerContext,
	injectServerPlay,
	ServersManagePlayPage,
} from '@modrinth/ui'
import { computed } from 'vue'

import { config } from '@/config'
import { isLocalServerId } from '@/platform/app-lib/local-server/commands'

import LocalServerPlayPage from './LocalServerPlayPage.vue'

const { play } = injectServerPlay()
const fileDownload = injectFileDownload()
const { serverId, server } = injectModrinthServerContext()
const isLocalServer = computed(() => isLocalServerId(serverId))

async function downloadMrpack(instanceId: string, version: number, filename: string) {
	await fileDownload.download({
		type: 'mrpack',
		instanceId,
		version,
		filename,
		serverId,
		serverName: server.value.name,
	})
}
</script>

<template>
	<LocalServerPlayPage v-if="isLocalServer" />
	<ServersManagePlayPage
		v-else
		:on-play-server="play"
		:on-download-mrpack="downloadMrpack"
		:site-url="config.siteUrl"
	/>
</template>
