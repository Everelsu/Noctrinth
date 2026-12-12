<script setup lang="ts">
import {
	defineMessages,
	type EditingFile,
	type FileItem,
	FilePageLayout,
	injectNotificationManager,
	provideFileManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref, watch } from 'vue'

import { toError } from '@/helpers/errors'
import {
	createLocalServerItem,
	listLocalServerFiles,
	moveLocalServerItem,
	readLocalServerFile,
	removeLocalServerItem,
	writeLocalServerFile,
} from '@/platform/app-lib/local-server/commands'

const props = defineProps<{ running: boolean }>()
const messages = defineMessages({
	readOnly: {
		id: 'noctrinth.local-server.files-read-only',
		defaultMessage: 'Stop the server to change its files.',
	},
	error: {
		id: 'noctrinth.local-server.files-error',
		defaultMessage: 'Could not change server files',
	},
})
const { formatMessage } = useVIntl()
const { addNotification } = injectNotificationManager()
const items = ref<FileItem[]>([])
const loading = ref(false)
const error = ref<Error | null>(null)
const currentPath = ref('/')
const editingFile = ref<EditingFile | null>(null)
const mutating = ref(false)
const pathFor = (parent: string, name: string) => `${parent.replace(/\/$/, '')}/${name}`
let lastRead = 0

async function refresh() {
	const readId = ++lastRead
	loading.value = true
	error.value = null
	try {
		const result = await listLocalServerFiles(currentPath.value)
		if (readId === lastRead) items.value = result
	} catch (cause) {
		if (readId === lastRead) error.value = toError(cause)
	} finally {
		if (readId === lastRead) loading.value = false
	}
}
watch(currentPath, refresh, { immediate: true })

async function mutate(operation: () => Promise<void>) {
	mutating.value = true
	try {
		await operation()
		await refresh()
	} finally {
		mutating.value = false
	}
}

async function downloadFile(path: string, name: string) {
	const url = URL.createObjectURL(await readLocalServerFile(path))
	const anchor = document.createElement('a')
	anchor.href = url
	anchor.download = name
	anchor.click()
	setTimeout(() => URL.revokeObjectURL(url), 1000)
}

function uploadFiles(files: File[]) {
	const directory = currentPath.value
	void mutate(async () => {
		for (const file of files) await writeLocalServerFile(pathFor(directory, file.name), file)
	}).catch((cause) =>
		addNotification({
			title: formatMessage(messages.error),
			text: toError(cause).message,
			type: 'error',
		}),
	)
}

provideFileManager({
	items,
	loading,
	error,
	currentPath,
	editingFile,
	navigateTo: (path) => {
		currentPath.value = path
	},
	startEditing: (file) => {
		editingFile.value = file
	},
	stopEditing: () => {
		editingFile.value = null
	},
	createItem: (name, type) =>
		mutate(() => createLocalServerItem(pathFor(currentPath.value, name), type)),
	renameItem: (path, name) =>
		mutate(() => moveLocalServerItem(path, pathFor(path.slice(0, path.lastIndexOf('/')), name))),
	moveItem: (source, destination) => mutate(() => moveLocalServerItem(source, destination)),
	deleteItem: (path, recursive) => mutate(() => removeLocalServerItem(path, recursive)),
	readFile: async (path) => (await readLocalServerFile(path)).text(),
	readFileAsBlob: readLocalServerFile,
	writeFile: (path, content) => mutate(() => writeLocalServerFile(path, new Blob([content]))),
	downloadFile,
	uploadFiles,
	refresh,
	isBusy: computed(() => props.running || mutating.value),
	isReadOnly: (path) => props.running || !!items.value.find((item) => item.path === path)?.readOnly,
	readOnlyReason: computed(() => formatMessage(messages.readOnly)),
})
</script>

<template>
	<FilePageLayout show-refresh-button />
</template>
