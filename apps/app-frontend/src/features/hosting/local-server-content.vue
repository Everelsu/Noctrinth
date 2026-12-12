<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	Admonition,
	Button,
	commonMessages,
	type ContentItem,
	ContentPageLayout,
	defineMessages,
	injectModrinthClient,
	injectNotificationManager,
	NewModal,
	provideContentManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref, useTemplateRef, watch } from 'vue'

import { toError } from '@/helpers/errors'
import {
	installLocalServerContent,
	listLocalServerFiles,
	localServerContentPath,
	type LocalServerDownload,
	type LocalServerStatus,
	moveLocalServerItem,
	removeLocalServerItem,
	writeLocalServerFile,
} from '@/platform/app-lib/local-server/commands'
import { createLocalServerItem } from '@/platform/app-lib/local-server/commands'

const props = defineProps<{ server: LocalServerStatus }>()
const messages = defineMessages({
	mods: { id: 'noctrinth.local-server.mods', defaultMessage: 'Mods' },
	datapacks: { id: 'noctrinth.local-server.datapacks', defaultMessage: 'Data packs' },
	browse: { id: 'noctrinth.local-server.browse', defaultMessage: 'Browse Modrinth' },
	search: { id: 'noctrinth.local-server.search', defaultMessage: 'Search on Modrinth' },
	versions: {
		id: 'noctrinth.local-server.content-versions',
		defaultMessage: 'Compatible versions',
	},
	install: { id: 'noctrinth.local-server.install', defaultMessage: 'Install on server' },
	noResults: {
		id: 'noctrinth.local-server.no-results',
		defaultMessage: 'No compatible projects found.',
	},
	noVersion: {
		id: 'noctrinth.local-server.no-version',
		defaultMessage: 'No compatible version was found for {name}.',
	},
	failed: {
		id: 'noctrinth.local-server.content-error',
		defaultMessage: 'Could not change server content',
	},
	stopFirst: {
		id: 'noctrinth.local-server.content-stop-first',
		defaultMessage: 'Stop the server before installing or changing content.',
	},
})

const { formatMessage } = useVIntl()
const { addNotification } = injectNotificationManager()
const client = injectModrinthClient()
const datapacks = computed(() => props.server.config.loader === 'vanilla')
const type = computed(() => (datapacks.value ? 'datapack' : 'mod'))
const loader = computed(() => (datapacks.value ? 'datapack' : props.server.config.loader))
const folder = ref('')
const items = ref<ContentItem[]>([])
const loading = ref(false)
const error = ref<Error | null>(null)
const mutating = ref(false)
const upload = useTemplateRef<HTMLInputElement>('upload')
const browseModal = useTemplateRef<InstanceType<typeof NewModal>>('browseModal')

async function refresh() {
	loading.value = true
	error.value = null
	try {
		folder.value = await localServerContentPath(datapacks.value)
		const extension = datapacks.value ? /\.zip(?:\.disabled)?$/i : /\.jar(?:\.disabled)?$/i
		const files = await listLocalServerFiles(folder.value)
		items.value = files
			.filter((file) => file.type === 'file' && extension.test(file.name))
			.map((file) => ({
				id: file.path,
				file_name: file.name,
				file_path: file.path,
				size: file.size,
				project: {
					id: file.path,
					title: file.name.replace(/\.disabled$/, ''),
					slug: '',
					icon_url: null,
				},
				project_type: type.value,
				projectType: type.value,
				has_update: false,
				update_version_id: null,
				enabled: !file.name.endsWith('.disabled'),
				external: true,
				source_kind: 'local',
			}))
	} catch (cause) {
		error.value = toError(cause)
	} finally {
		loading.value = false
	}
}
watch(datapacks, refresh, { immediate: true })

async function mutate(operation: () => Promise<void>) {
	mutating.value = true
	try {
		await operation()
		await refresh()
	} finally {
		mutating.value = false
	}
}

async function uploadSelected(event: Event) {
	const input = event.target as HTMLInputElement
	const files = Array.from(input.files ?? [])
	input.value = ''
	try {
		await mutate(async () => {
			await ensureContentDirectory(folder.value)
			for (const file of files) await writeLocalServerFile(`${folder.value}/${file.name}`, file)
		})
	} catch (cause) {
		addNotification({
			title: formatMessage(messages.failed),
			text: toError(cause).message,
			type: 'error',
		})
	}
}

async function ensureContentDirectory(path: string) {
	const parent = path.slice(0, path.lastIndexOf('/')) || '/'
	const name = path.split('/').pop()
	if (parent !== '/') await ensureContentDirectory(parent)
	if (
		!(await listLocalServerFiles(parent)).some(
			(entry) => entry.name === name && entry.type === 'directory',
		)
	) {
		await createLocalServerItem(path, 'directory')
	}
}

provideContentManager({
	items,
	loading,
	error,
	refresh,
	managedContent: ref(null),
	isPackLocked: ref(false),
	isBusy: computed(() => props.server.running || mutating.value),
	busyMessage: computed(() => (props.server.running ? formatMessage(messages.stopFirst) : null)),
	contentTypeLabel: computed(() =>
		formatMessage(datapacks.value ? messages.datapacks : messages.mods),
	),
	currentGameVersion: computed(() => props.server.config.version),
	currentLoader: computed(() => props.server.config.loader),
	browse: () => {
		browseModal.value?.show()
		if (!hits.value.length) void search()
	},
	uploadFiles: () => upload.value?.click(),
	toggleEnabled: (item) =>
		mutate(() =>
			moveLocalServerItem(
				item.id,
				item.enabled ? `${item.id}.disabled` : item.id.replace(/\.disabled$/, ''),
			),
		),
	deleteItem: (item) => mutate(() => removeLocalServerItem(item.id, false)),
	mapToTableItem: (item) => ({ ...item, externalFile: true }),
	hasUpdateSupport: false,
	deletionContext: 'server',
})

type Hit = Labrinth.Projects.v2.SearchResultHit
type Version = Labrinth.Versions.v2.Version
const query = ref('')
const hits = ref<Hit[]>([])
const selected = ref<Hit | null>(null)
const versions = ref<Version[]>([])
const selectedVersion = ref('')
const browsing = ref(false)
const browseError = ref('')
const triedSearch = ref(false)

function compatible(id: string) {
	return client.labrinth.versions_v2.getProjectVersions(id, {
		game_versions: [props.server.config.version],
		loaders: [loader.value],
		include_changelog: false,
	})
}

async function browseAction(operation: () => Promise<void>) {
	if (browsing.value) return
	browsing.value = true
	browseError.value = ''
	try {
		await operation()
	} catch (cause) {
		browseError.value = toError(cause).message
	} finally {
		browsing.value = false
	}
}

function search() {
	return browseAction(async () => {
		selected.value = null
		const facets = [[`project_type:${type.value}`], [`versions:${props.server.config.version}`]]
		if (!datapacks.value)
			facets.push([`categories:${loader.value}`], ['server_side:required', 'server_side:optional'])
		hits.value = (
			await client.labrinth.projects_v2.search({ query: query.value.trim(), facets, limit: 24 })
		).hits
		triedSearch.value = true
	})
}

function choose(project: Hit) {
	return browseAction(async () => {
		selected.value = project
		versions.value = []
		selectedVersion.value = ''
		versions.value = await compatible(project.project_id)
		selectedVersion.value = versions.value[0]?.id ?? ''
		if (!selectedVersion.value)
			throw new Error(formatMessage(messages.noVersion, { name: project.title }))
	})
}

async function filesWithDependencies(version: Version): Promise<LocalServerDownload[]> {
	const files = new Map<string, LocalServerDownload>()
	const chosen = new Map<string, string>()
	async function add(version: Version) {
		const seen = chosen.get(version.project_id)
		if (seen === version.id) return
		if (
			seen ||
			chosen.size >= 100 ||
			!version.game_versions.includes(props.server.config.version) ||
			!version.loaders.includes(loader.value)
		) {
			throw new Error(formatMessage(messages.noVersion, { name: version.name }))
		}
		chosen.set(version.project_id, version.id)
		const asset = version.files.find((file) => file.primary) ?? version.files[0]
		if (!asset) throw new Error(formatMessage(messages.noVersion, { name: version.name }))
		files.set(asset.filename, { name: asset.filename, url: asset.url, sha1: asset.hashes.sha1 })
		for (const dependency of version.dependencies.filter(
			(entry) => entry.dependency_type === 'required',
		)) {
			const next =
				'version_id' in dependency && dependency.version_id
					? await client.labrinth.versions_v2.getVersion(dependency.version_id)
					: dependency.project_id && (await compatible(dependency.project_id))[0]
			if (!next)
				throw new Error(
					formatMessage(messages.noVersion, {
						name: dependency.file_name ?? dependency.project_id,
					}),
				)
			await add(next)
		}
	}
	await add(version)
	return [...files.values()]
}

function install() {
	return browseAction(async () => {
		const version = versions.value.find((item) => item.id === selectedVersion.value)
		if (!version || props.server.running) return
		const files = await filesWithDependencies(version)
		await mutate(() => installLocalServerContent(files, datapacks.value))
		browseModal.value?.hide()
	})
}
</script>

<template>
	<input
		ref="upload"
		type="file"
		:accept="datapacks ? '.zip' : '.jar'"
		multiple
		hidden
		@change="uploadSelected"
	/>
	<NewModal ref="browseModal" :header="formatMessage(messages.browse)" :disable-close="browsing">
		<div class="flex w-[42rem] max-w-full flex-col gap-3">
			<form class="flex gap-2" @submit.prevent="search">
				<input
					v-model="query"
					class="min-w-0 flex-1 rounded-lg bg-surface-2 px-3 py-2"
					:placeholder="formatMessage(messages.search)"
					:aria-label="formatMessage(messages.search)"
				/>
				<Button native-type="submit" :loading="browsing">{{
					formatMessage(commonMessages.searchLabel)
				}}</Button>
			</form>
			<Admonition v-if="browseError" type="critical" :body="browseError" />
			<div v-if="selected" class="flex flex-col gap-3">
				<h3 class="m-0">{{ selected.title }}</h3>
				<label class="flex flex-col gap-2">
					{{ formatMessage(messages.versions) }}
					<select
						v-model="selectedVersion"
						class="rounded-lg bg-surface-2 p-2"
						:disabled="browsing"
					>
						<option v-for="version in versions" :key="version.id" :value="version.id">
							{{ version.version_number }}
						</option>
					</select>
				</label>
				<Button
					type="colored"
					color="brand"
					:disabled="!selectedVersion || server.running"
					:loading="browsing"
					@click="install"
					>{{ formatMessage(messages.install) }}</Button
				>
			</div>
			<div v-else class="flex max-h-96 flex-col gap-2 overflow-auto">
				<button
					v-for="project in hits"
					:key="project.project_id"
					type="button"
					class="card-surface flex items-center gap-3 rounded-xl p-3 text-left hover:brightness-110"
					:disabled="browsing"
					@click="choose(project)"
				>
					<img
						v-if="project.icon_url"
						:src="project.icon_url"
						alt=""
						class="size-10 shrink-0 rounded-lg"
					/>
					<div class="flex flex-col gap-1">
						<strong>{{ project.title }}</strong
						><span class="line-clamp-2 text-sm text-secondary">{{ project.description }}</span>
					</div>
				</button>
				<p v-if="!hits.length && triedSearch && !browsing">
					{{ formatMessage(messages.noResults) }}
				</p>
			</div>
		</div>
	</NewModal>
	<ContentPageLayout />
</template>
