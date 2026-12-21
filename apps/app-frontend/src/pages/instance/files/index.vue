<script setup lang="ts">
import type { ContentItem, FileItem, FileItemDescription, UploadState } from '@modrinth/ui'
import {
	commonMessages,
	defineMessages,
	FilePageLayout,
	injectNotificationManager,
	provideFileManager,
	ReadyTransition,
	useDebugLogger,
	useFileRouteState,
	useVIntl,
} from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { useAppEvent } from '@/composables/use-app-event'
import { injectInstancePage } from '@/features/instances/instance-context'
import InstanceListSkeleton from '@/features/instances/InstanceListSkeleton.vue'
import { instanceContentQueryOptions, instanceKeys } from '@/features/instances/queries'
import { curseforgeIdOf, isCurseforgeContent } from '@/helpers/curseforge'
import { get_full_path, get_linked_modpack_content } from '@/helpers/instance'
import { highlightInFolder } from '@/helpers/utils'

const instancePage = injectInstancePage()
const instanceId = instancePage.instanceId

const { formatMessage } = useVIntl()
const { addNotification } = injectNotificationManager()
const debug = useDebugLogger('Files')

const messages = defineMessages({
	readOnly: {
		id: 'instance.files.managed-content-read-only',
		defaultMessage: 'Manage your installed content via the Content tab',
	},
	saveAs: {
		id: 'instance.files.save-as',
		defaultMessage: 'Save as...',
	},
	addingFiles: {
		id: 'instance.files.adding-files',
		defaultMessage: 'Adding files ({completed}/{total})',
	},
})

const instanceRootQuery = useQuery(
	computed(() => ({
		queryKey: instanceKeys.rootPath(instancePage.instanceId.value),
		networkMode: 'always' as const,
		queryFn: () => get_full_path(instancePage.instanceId.value),
		enabled: !!instancePage.instanceId.value,
		staleTime: Infinity,
	})),
)
const instanceRoot = computed(() => instanceRootQuery.data.value ?? '')
const items = ref<FileItem[]>([])
/** True until the first directory read for the current instance path finishes (initial load only). */
const firstPaintPending = ref(true)
const loading = ref(true)
const error = ref<Error | null>(null)
const routeState = useFileRouteState()
const currentPath = computed(() => routeState.currentPath.value.replace(/^\/+/, ''))

debug('setup: start, instance.id =', instanceId.value)

// Noctrinth's own: inside a content folder, a file the Content tab knows is
// drawn as that project — icon, name, version and author, each opening its
// page — from the same listing the Content tab reads, not a second one.
const CONTENT_FOLDERS = ['mods', 'resourcepacks', 'shaderpacks']
const router = useRouter()
const inContentFolder = computed(() =>
	CONTENT_FOLDERS.includes(currentPath.value.replace(/^\/+/, '').split('/')[0]),
)
const contentQuery = useQuery(
	computed(() => ({
		...instanceContentQueryOptions(instanceId.value),
		enabled: !!instanceId.value && inContentFolder.value,
	})),
)
const linkedContentQuery = useQuery(
	computed(() => ({
		queryKey: instanceKeys.linkedContent(instanceId.value),
		networkMode: 'always' as const,
		queryFn: () => get_linked_modpack_content(instanceId.value),
		enabled: !!instanceId.value && inContentFolder.value && !!instancePage.instance.value?.link,
	})),
)
const contentByPath = computed(() => {
	const byPath = new Map<string, ContentItem>()
	for (const item of [
		...(linkedContentQuery.data.value ?? []),
		...(contentQuery.data.value?.contentItems ?? []),
	]) {
		if (item.file_path && item.project) byPath.set(normalizePath(item.file_path), item)
	}
	return byPath
})

function normalizePath(path: string) {
	return path.replace(/\\/g, '/').replace(/^\/+/, '')
}

// Pictures show themselves, as on the Screenshots tab. A row asks for its
// thumbnail when first drawn; the list only draws the rows in view.
const IMAGE_EXTENSIONS = /\.(png|jpe?g|webp|gif|bmp)$/i
const thumbnails = ref(new Map<string, string>())
const thumbnailsAsked = new Set<string>()
let thumbnailQueue: Promise<void> = Promise.resolve()

function thumbnailOf(file: FileItem): string | undefined {
	const path = `${instanceRoot.value}/${normalizePath(file.path)}`
	const known = thumbnails.value.get(path)
	if (known || thumbnailsAsked.has(path)) return known
	thumbnailsAsked.add(path)
	thumbnailQueue = thumbnailQueue.then(async () => {
		const url = await invoke<string>('plugin:utils|get_image_thumbnail', { path, size: 64 }).catch(
			() => null,
		)
		if (url) thumbnails.value = new Map(thumbnails.value).set(path, url)
	})
	return undefined
}

function describeItem(file: FileItem): FileItemDescription | undefined {
	if (file.type === 'file' && IMAGE_EXTENSIONS.test(file.name)) {
		const iconUrl = thumbnailOf(file)
		return iconUrl ? { iconUrl } : undefined
	}
	if (file.type !== 'file' || !inContentFolder.value) return undefined
	const item = contentByPath.value.get(normalizePath(file.path))
	const project = item?.project
	if (!item || !project) return undefined
	const query = { i: instanceId.value }
	const owner = item.owner
	return {
		title: project.title,
		iconUrl: project.icon_url,
		version: item.version?.version_number,
		open: () => {
			if (isCurseforgeContent(item)) {
				void router.push({ path: `/curseforge/${curseforgeIdOf(project.id)}`, query })
			} else if (project.external_url) {
				void openUrl(project.external_url)
			} else {
				void router.push({ path: `/project/${project.id}`, query })
			}
		},
		author: owner
			? {
					name: owner.name,
					open: () => {
						if (owner.external_url) void openUrl(owner.external_url)
						else if (owner.type === 'user')
							void router.push(`/user/${encodeURIComponent(owner.id)}`)
						else void router.push(`/organization/${encodeURIComponent(owner.id)}`)
					},
				}
			: null,
	}
}

async function listDirectory(dirPath: string): Promise<FileItem[]> {
	return invoke('plugin:files|file_list', { instanceId: instanceId.value, path: dirPath })
}

function isReadOnly(path: string): boolean {
	const normalized = path.startsWith('/') ? path.slice(1) : path
	return (
		normalized.split('/')[0].toLowerCase() === 'mods' ||
		items.value.some((item) => item.path === normalized && item.readOnly === true)
	)
}

async function writeBytes(path: string, bytes: Uint8Array, createOnly = false) {
	await invoke('plugin:files|file_write', {
		instanceId: instanceId.value,
		path,
		bytes: Array.from(bytes),
		createOnly,
	})
}

const queryClient = useQueryClient()

const directoryQuery = useQuery(
	computed(() => ({
		queryKey: instanceKeys.files(instancePage.instanceId.value, currentPath.value),
		networkMode: 'always' as const,
		queryFn: () => listDirectory(currentPath.value),
		enabled: !!instanceRoot.value,
		staleTime: 30_000,
	})),
)

watch(
	directoryQuery.data,
	(data) => {
		if (!data) return
		items.value = data
		firstPaintPending.value = false
	},
	{ immediate: true },
)
watch(
	directoryQuery.isPending,
	(pending) => {
		loading.value = pending
	},
	{ immediate: true },
)
watch(directoryQuery.error, (queryError) => {
	error.value = queryError
	if (queryError) items.value = []
})

void instanceRootQuery
	.suspense()
	.then(() => (directoryQuery.data.value ? undefined : directoryQuery.suspense()))
	.finally(() => {
		firstPaintPending.value = false
	})

async function refresh() {
	debug('refresh: called, currentPath =', currentPath.value, 'instanceRoot =', instanceRoot.value)
	await queryClient.invalidateQueries({ queryKey: instanceKeys.allFiles(instanceId.value) })
}

async function handleCreateItem(name: string, type: 'file' | 'directory') {
	const targetPath = currentPath.value ? `${currentPath.value}/${name}` : name
	try {
		if (type === 'directory') {
			await invoke('plugin:files|file_create_directory', {
				instanceId: instanceId.value,
				path: targetPath,
			})
		} else {
			await writeBytes(targetPath, new Uint8Array(), true)
		}
		await refresh()
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.createFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleRenameItem(path: string, newName: string) {
	const parentDir = path.includes('/') ? path.substring(0, path.lastIndexOf('/')) : ''
	const newPath = parentDir ? `${parentDir}/${newName}` : newName
	try {
		await invoke('plugin:files|file_rename', {
			instanceId: instanceId.value,
			source: path,
			destination: newPath,
		})
		await refresh()
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.renameFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleMoveItem(source: string, destination: string) {
	try {
		await invoke('plugin:files|file_rename', { instanceId: instanceId.value, source, destination })
		await refresh()
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.moveFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleDeleteItem(path: string, recursive: boolean) {
	try {
		await invoke('plugin:files|file_delete', { instanceId: instanceId.value, path, recursive })
		await refresh()
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.deleteFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleReadFile(path: string): Promise<string> {
	const bytes = await invoke<number[]>('plugin:files|file_read', {
		instanceId: instanceId.value,
		path,
	})
	return new TextDecoder().decode(new Uint8Array(bytes))
}

async function handleReadFileAsBlob(path: string): Promise<Blob> {
	const bytes = await invoke<number[]>('plugin:files|file_read', {
		instanceId: instanceId.value,
		path,
	})
	return new Blob([new Uint8Array(bytes)])
}

async function handleWriteFile(path: string, content: string) {
	await writeBytes(path, new TextEncoder().encode(content))
}

async function handleDownloadFile(path: string, _fileName: string) {
	await invoke('plugin:files|file_save_as', {
		instanceId: instanceId.value,
		filePath: path,
	})
}

const uploadState = ref<UploadState>({
	isUploading: false,
	currentFileName: null,
	currentFileProgress: 0,
	uploadedBytes: 0,
	totalBytes: 0,
	completedFiles: 0,
	totalFiles: 0,
})

async function handleUploadFiles(files: File[]) {
	if (files.length === 0) return

	uploadState.value = {
		isUploading: true,
		currentFileName: '',
		currentFileProgress: 0,
		uploadedBytes: 0,
		totalBytes: files.reduce((sum, f) => sum + f.size, 0),
		completedFiles: 0,
		totalFiles: files.length,
	}
	try {
		for (const file of files) {
			uploadState.value.currentFileName = file.name
			const buffer = await file.arrayBuffer()
			const targetPath = currentPath.value ? `${currentPath.value}/${file.name}` : file.name
			await writeBytes(targetPath, new Uint8Array(buffer))
			uploadState.value.completedFiles++
			uploadState.value.uploadedBytes += file.size
			uploadState.value.currentFileProgress = 1
		}
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.uploadFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	} finally {
		uploadState.value.isUploading = false
		await refresh()
	}
}

async function handleExtractFile(path: string, override: boolean, dry: boolean) {
	try {
		return await invoke('plugin:files|file_extract_zip', {
			instanceId: instanceId.value,
			filePath: path,
			overrideConflicts: override,
			dryRun: dry,
		})
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.extractFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

useAppEvent('instance', async (event) => {
	debug('app event: instance =', event.event, 'path =', event.instance_id)
	if (event.instance_id === instanceId.value && event.event === 'synced') {
		debug('app event: synced instance matched, calling refresh')
		await refresh()
	}
})

watch(instanceId, async () => {
	debug('watch instance.id: changed to', instanceId.value)
	firstPaintPending.value = true
	await instanceRootQuery.refetch()
	await refresh()
})

provideFileManager({
	isReadOnly,
	describeItem,
	readOnlyReason: computed(() => formatMessage(messages.readOnly)),
	items,
	loading,
	error,
	currentPath,
	navigateTo: routeState.navigateTo,
	editingFile: routeState.editingFile,
	startEditing: routeState.startEditing,
	stopEditing: routeState.stopEditing,
	createItem: handleCreateItem,
	renameItem: handleRenameItem,
	moveItem: handleMoveItem,
	deleteItem: handleDeleteItem,
	readFile: handleReadFile,
	readFileAsBlob: handleReadFileAsBlob,
	writeFile: handleWriteFile,
	downloadFile: handleDownloadFile,
	uploadFiles: handleUploadFiles,
	uploadState,
	extractFile: handleExtractFile,
	refresh,
	basePath: instanceRoot,
	openInFolder: (path: string) => highlightInFolder(path),
	downloadButtonLabel: formatMessage(messages.saveAs),
	uploadingLabel: (completed: number, total: number) =>
		formatMessage(messages.addingFiles, { completed, total }),
})
</script>

<template>
	<ReadyTransition :pending="firstPaintPending">
		<template #pending>
			<InstanceListSkeleton variant="files" />
		</template>
		<div>
			<FilePageLayout :show-refresh-button="true" />
		</div>
	</ReadyTransition>
</template>
