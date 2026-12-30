<script setup lang="ts">
import { GlobeIcon, UploadIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
	ServersManageFilesPage,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'

import {
	copyLocalServerFileFromHost,
	importLocalServerWorld,
	isLocalServerId,
} from '@/platform/app-lib/local-server/commands'

const client = injectModrinthClient()
const { serverId, isServerRunning } = injectModrinthServerContext()
const { addNotification, handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const queryClient = useQueryClient()
const route = useRoute()
const isLocalServer = computed(() => isLocalServerId(serverId))

const messages = defineMessages({
	uploadLargeButton: {
		id: 'servers.local.files.upload-large',
		defaultMessage: 'Copy file from disk',
	},
	uploadLargeSuccess: {
		id: 'servers.local.files.upload-large.success',
		defaultMessage: 'Copied {count, plural, one {# file} other {# files}} to server',
	},
	importWorldButton: {
		id: 'servers.local.files.import-world',
		defaultMessage: 'Import world folder',
	},
	importWorldStopFirst: {
		id: 'servers.local.files.import-world.stop-first',
		defaultMessage: 'Stop the server before importing a world',
	},
	importWorldSuccess: {
		id: 'servers.local.files.import-world.success',
		defaultMessage: 'World imported successfully',
	},
})

try {
	await queryClient.ensureQueryData({
		queryKey: ['files', serverId, '/'],
		queryFn: () => client.kyros.files_v0.listDirectory('/', 1, 2000),
		staleTime: 30_000,
	})
} catch {
	// Let mounted layouts' useQuery surface errors; do not fail route setup.
}

const copyingFromDisk = ref(false)
const importingWorld = ref(false)

async function copyFilesFromDisk() {
	if (copyingFromDisk.value) return
	const selected = await open({ multiple: true, directory: false })
	if (!selected) return
	const paths = Array.isArray(selected) ? selected : [selected]
	if (paths.length === 0) return

	const rawPath = Array.isArray(route.query.path) ? route.query.path[0] : route.query.path
	const currentDir = typeof rawPath === 'string' && rawPath.startsWith('/') ? rawPath : '/'
	copyingFromDisk.value = true
	try {
		for (const hostPath of paths) {
			const fileName = hostPath.split(/[\\/]/).pop()
			if (!fileName) continue
			const dest = `${currentDir.replace(/\/$/, '')}/${fileName}`
			await copyLocalServerFileFromHost(serverId, hostPath, dest)
		}
		await queryClient.invalidateQueries({ queryKey: ['files', serverId] })
		addNotification({
			type: 'success',
			title: formatMessage(messages.uploadLargeSuccess, { count: paths.length }),
		})
	} catch (error) {
		handleError(error)
	} finally {
		copyingFromDisk.value = false
	}
}

async function importWorldFolder() {
	if (importingWorld.value || isServerRunning.value) return
	const selected = await open({ multiple: false, directory: true })
	if (!selected || typeof selected !== 'string') return

	importingWorld.value = true
	try {
		await importLocalServerWorld(serverId, selected)
		await queryClient.invalidateQueries({ queryKey: ['files', serverId] })
		addNotification({
			type: 'success',
			title: formatMessage(messages.importWorldSuccess),
		})
	} catch (error) {
		handleError(error)
	} finally {
		importingWorld.value = false
	}
}
</script>

<template>
	<ServersManageFilesPage>
		<template v-if="isLocalServer" #navbar-extra-actions>
			<Button type="outlined" :loading="copyingFromDisk" @click="copyFilesFromDisk">
				<UploadIcon class="size-4" aria-hidden="true" />
				{{ formatMessage(messages.uploadLargeButton) }}
			</Button>
			<Button
				v-tooltip="isServerRunning ? formatMessage(messages.importWorldStopFirst) : undefined"
				type="outlined"
				:disabled="isServerRunning"
				:loading="importingWorld"
				@click="importWorldFolder"
			>
				<GlobeIcon class="size-4" aria-hidden="true" />
				{{ formatMessage(messages.importWorldButton) }}
			</Button>
		</template>
	</ServersManageFilesPage>
</template>
