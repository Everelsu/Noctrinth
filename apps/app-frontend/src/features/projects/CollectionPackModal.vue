<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	BoxPlusIcon,
	CheckCircleIcon,
	DownloadIcon,
	getLoaderIcon,
	IssuesIcon,
	RefreshCwIcon,
	SpinnerIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	type ComboboxOption,
	commonMessages,
	defineMessages,
	formatLoader,
	injectModrinthClient,
	injectNotificationManager,
	injectTags,
	Input,
	NewModal,
	ProgressBar,
	TagItem,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { computed, h, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useRouter } from 'vue-router'

import ExportModal from '@/components/ui/ExportModal.vue'
import {
	install_create_instance,
	installJobInstanceId,
	wait_for_install_job,
} from '@/helpers/install'
import { add_project_from_version, get, remove } from '@/helpers/instance'
import type { GameInstance, InstanceLoader } from '@/helpers/types'
import { injectAppEvents } from '@/providers/app-events'

import {
	bestCollectionTarget,
	type CollectionContentKind,
	type CollectionPackPlan,
	getProjectContentKind,
	isProjectInstallable,
	mightSupportTarget,
	MOD_LOADERS,
	planCollectionPack,
} from './collection-pack'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const client = injectModrinthClient()
const tags = injectTags()
const events = injectAppEvents()
const router = useRouter()
const modal = ref<InstanceType<typeof NewModal>>()
const exportModal = ref<InstanceType<typeof ExportModal>>()

const sectionClass =
	'flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4'

const messages = defineMessages({
	title: { id: 'collection.pack.title', defaultMessage: 'Create instance from collection' },
	loader: { id: 'collection.pack.loader', defaultMessage: 'Loader' },
	chooseVersion: {
		id: 'collection.pack.choose-version',
		defaultMessage: 'Select a Minecraft version',
	},
	projectCount: {
		id: 'collection.pack.project-count',
		defaultMessage: '{count, plural, one {# compatible project} other {# compatible projects}}',
	},
	dependenciesToggle: {
		id: 'collection.pack.dependencies-toggle',
		defaultMessage: 'Include dependencies',
	},
	dependenciesToggleDescription: {
		id: 'collection.pack.dependencies-toggle-description',
		defaultMessage: 'Adds the mods that the included mods need to run.',
	},
	included: { id: 'collection.pack.included', defaultMessage: 'Included' },
	dependencyTag: { id: 'collection.pack.dependency-tag', defaultMessage: 'Dependency' },
	resolvingProgress: {
		id: 'collection.pack.resolving-progress',
		defaultMessage: 'Finding the right versions… {done, number} of {total, number}',
	},
	noneIncluded: {
		id: 'collection.pack.none-included',
		defaultMessage: 'No project has a version for this game version and loader.',
	},
	notCompatible: { id: 'collection.pack.not-compatible', defaultMessage: 'Not compatible' },
	notCompatibleDescription: {
		id: 'collection.pack.not-compatible-description',
		defaultMessage: 'No version for {loader} {gameVersion}.',
	},
	notCompatibleVersionDescription: {
		id: 'collection.pack.not-compatible-version-description',
		defaultMessage: 'No version for {gameVersion}.',
	},
	cantInclude: { id: 'collection.pack.cant-include', defaultMessage: "Can't be included" },
	cantIncludeDescription: {
		id: 'collection.pack.cant-include-description',
		defaultMessage: "Plugins and modpacks don't go into an instance.",
	},
	kindMod: { id: 'collection.pack.kind.mod', defaultMessage: 'Mod' },
	kindResourcepack: { id: 'collection.pack.kind.resourcepack', defaultMessage: 'Resource pack' },
	kindShader: { id: 'collection.pack.kind.shader', defaultMessage: 'Shader' },
	kindDatapack: { id: 'collection.pack.kind.datapack', defaultMessage: 'Data pack' },
	previewError: {
		id: 'collection.pack.preview-error',
		defaultMessage: 'Could not check compatibility. Try again.',
	},
	createCount: {
		id: 'collection.pack.create-count',
		defaultMessage: 'Create instance ({count, plural, one {# project} other {# projects}})',
	},
	conflict: {
		id: 'collection.pack.conflict',
		defaultMessage: 'Conflicts with another project',
	},
	dependency: {
		id: 'collection.pack.dependency',
		defaultMessage: 'Missing required dependency',
	},
	progress: {
		id: 'collection.pack.progress',
		defaultMessage: 'Installed {completed} of {total} projects',
	},
	creating: { id: 'collection.pack.creating', defaultMessage: 'Creating instance…' },
	success: { id: 'collection.pack.success', defaultMessage: '{name} is ready to play.' },
	failure: {
		id: 'collection.pack.failure',
		defaultMessage: 'Could not create the instance. You can try again.',
	},
	partial: {
		id: 'collection.pack.partial',
		defaultMessage: 'Installation stopped and the incomplete instance could not be removed.',
	},
	open: { id: 'collection.pack.open', defaultMessage: 'Open instance' },
	export: { id: 'collection.pack.export', defaultMessage: 'Export modpack' },
})

const isOpen = ref(false)
const loader = ref<InstanceLoader>('fabric')
const gameVersion = ref('')
const name = ref('')
const withDependencies = ref(true)
const projects = shallowRef<Labrinth.Projects.v3.Project[]>([])
const missingIds = shallowRef<string[]>([])
const plan = shallowRef<CollectionPackPlan | null>(null)
const instance = shallowRef<GameInstance>()
const partialInstanceId = ref<string>()
const resolving = ref(false)
const resolveProgress = ref({ done: 0, total: 0 })
const resolveFailed = ref(false)
const installing = ref(false)
const installFailed = ref(false)
const completed = ref(0)
let resolveController: AbortController | null = null

const releaseVersions = computed(() =>
	(tags.gameVersions.value ?? [])
		.filter(({ version_type }) => version_type === 'release')
		.map(({ version }) => version),
)

const installableProjects = computed(() => projects.value.filter(isProjectInstallable))
const unsupportedProjects = computed(() => projects.value.filter((p) => !isProjectInstallable(p)))
const hasMods = computed(() =>
	installableProjects.value.some((p) => getProjectContentKind(p) === 'mod'),
)

function countFor(targetLoader: InstanceLoader, targetVersion: string): number {
	let count = 0
	for (const project of installableProjects.value) {
		if (mightSupportTarget(project, { loader: targetLoader, gameVersion: targetVersion })) count++
	}
	return count
}

function formatProjectCount(count: number): string {
	return formatMessage(messages.projectCount, { count })
}

function loaderIcon(value: string) {
	const icon = getLoaderIcon(value)
	if (!icon) return undefined
	return () => h(icon, { style: { color: `var(--color-platform-${value})` } })
}

const gameVersionOptions = computed<ComboboxOption<string>[]>(() => {
	const activeLoader = hasMods.value ? loader.value : 'vanilla'
	const matching = releaseVersions.value.flatMap((version) => {
		const count = countFor(activeLoader, version)
		return count > 0
			? [{ value: version, label: version, subLabel: formatProjectCount(count) }]
			: []
	})
	if (matching.length > 0) return matching
	return releaseVersions.value.map((version) => ({ value: version, label: version }))
})

const loaderOptions = computed<ComboboxOption<InstanceLoader>[]>(() =>
	MOD_LOADERS.map((value) => ({
		value,
		label: formatLoader(formatMessage, value),
		subLabel: gameVersion.value
			? formatProjectCount(countFor(value, gameVersion.value))
			: undefined,
		icon: loaderIcon(value),
	})),
)

const included = computed(() => plan.value?.included ?? [])

const incompatible = computed(() =>
	(plan.value?.skipped ?? []).filter((item) => item.reason !== 'unsupported'),
)

const incompatibleDescription = computed(() => {
	if (!gameVersion.value) return ''
	return hasMods.value
		? formatMessage(messages.notCompatibleDescription, {
				loader: formatLoader(formatMessage, loader.value),
				gameVersion: gameVersion.value,
			})
		: formatMessage(messages.notCompatibleVersionDescription, {
				gameVersion: gameVersion.value,
			})
})

function kindLabel(kind: CollectionContentKind): string {
	switch (kind) {
		case 'mod':
			return formatMessage(messages.kindMod)
		case 'resourcepack':
			return formatMessage(messages.kindResourcepack)
		case 'shader':
			return formatMessage(messages.kindShader)
		case 'datapack':
			return formatMessage(messages.kindDatapack)
	}
}

function abortResolve() {
	resolveController?.abort()
	resolveController = null
	resolving.value = false
}

async function runResolve() {
	if (!isOpen.value || !gameVersion.value || installing.value || instance.value) return
	abortResolve()
	const current = new AbortController()
	resolveController = current
	resolving.value = true
	resolveFailed.value = false
	resolveProgress.value = { done: 0, total: installableProjects.value.length }

	try {
		const result = await planCollectionPack(
			client,
			projects.value,
			missingIds.value,
			{
				loader: hasMods.value ? loader.value : 'vanilla',
				gameVersion: gameVersion.value,
			},
			withDependencies.value,
			current.signal,
			(done, total) => {
				if (resolveController === current) {
					resolveProgress.value = { done, total }
				}
			},
		)
		if (!current.signal.aborted) {
			plan.value = result
		}
	} catch (error) {
		if (!current.signal.aborted) {
			resolveFailed.value = true
			plan.value = null
			handleError(error)
		}
	} finally {
		if (resolveController === current) {
			resolving.value = false
		}
	}
}

watch([loader, gameVersion, withDependencies], () => {
	if (isOpen.value && !installing.value && !instance.value) {
		void runResolve()
	}
})

onBeforeUnmount(abortResolve)

function handleHide() {
	isOpen.value = false
	abortResolve()
}

function show(
	event: MouseEvent,
	title: string,
	collectionProjects: Labrinth.Projects.v3.Project[],
	collectionIds: string[],
) {
	if (installing.value) return
	abortResolve()

	const byId = new Map((collectionProjects ?? []).map((project) => [project.id, project]))
	const ids = [...new Set([...(collectionIds ?? []), ...byId.keys()])]
	projects.value = ids.flatMap((id) => {
		const project = byId.get(id)
		return project ? [project] : []
	})
	missingIds.value = ids.filter((id) => !byId.has(id))
	name.value = title || ''
	withDependencies.value = true
	plan.value = null
	resolveFailed.value = false
	installFailed.value = false
	instance.value = undefined
	partialInstanceId.value = undefined

	const recommended = bestCollectionTarget(projects.value, releaseVersions.value)
	if (recommended) {
		loader.value = recommended.loader === 'vanilla' && hasMods.value ? 'fabric' : recommended.loader
		gameVersion.value = recommended.gameVersion
	} else {
		loader.value = hasMods.value ? 'fabric' : 'vanilla'
		gameVersion.value = releaseVersions.value[0] ?? ''
	}

	isOpen.value = true
	modal.value?.show(event)
	void runResolve()
}

async function create() {
	const currentPlan = plan.value
	if (installing.value || !name.value.trim() || !currentPlan?.included.length) return
	installing.value = true
	installFailed.value = false
	completed.value = 0
	const activeLoader = hasMods.value ? loader.value : 'vanilla'
	let instanceId: string | null = null
	let instanceReady = false
	try {
		const job = await install_create_instance({
			name: name.value.trim(),
			gameVersion: gameVersion.value,
			loader: activeLoader,
			loaderVersion: activeLoader === 'vanilla' ? null : 'stable',
			iconPath: null,
		})
		instanceId = installJobInstanceId(job)
		const finished = await wait_for_install_job(events, job.job_id)
		instanceId ??= installJobInstanceId(finished)
		if (!instanceId) throw new Error('Collection install job returned no instance ID')
		instanceReady = true
		for (const entry of currentPlan.included) {
			const parent = entry.content.dependent_on_version_id ?? undefined
			await add_project_from_version(
				instanceId,
				entry.content.version_id,
				parent ? 'dependency' : 'standalone',
				parent,
			)
			completed.value++
		}
		instance.value = (await get(instanceId)) ?? undefined
		if (!instance.value) throw new Error('Created collection instance could not be loaded')
	} catch (error) {
		installFailed.value = true
		if (instanceReady && instanceId) {
			try {
				await remove(instanceId)
			} catch (cleanupError) {
				partialInstanceId.value = instanceId
				handleError(cleanupError)
			}
		}
		handleError(error)
	} finally {
		installing.value = false
	}
}

function openInstance() {
	const id = instance.value?.id ?? partialInstanceId.value
	if (!id) return
	modal.value?.hide()
	void router.push(`/instance/${encodeURIComponent(id)}`)
}

function showExport() {
	modal.value?.hide()
	exportModal.value?.show()
}

defineExpose({ show })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.title)"
		width="min(38rem, calc(95vw - 4rem))"
		scrollable
		max-content-height="70vh"
		:disable-close="installing"
		:on-hide="handleHide"
	>
		<div
			v-if="instance"
			role="status"
			class="flex items-center gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4"
		>
			<CheckCircleIcon class="size-5 shrink-0 text-green" aria-hidden="true" />
			<p class="m-0 text-sm font-medium text-contrast">
				{{ formatMessage(messages.success, { name: instance.name }) }}
			</p>
		</div>

		<div
			v-else-if="partialInstanceId"
			role="alert"
			class="flex items-center gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4"
		>
			<IssuesIcon class="size-5 shrink-0 text-orange" aria-hidden="true" />
			<p class="m-0 text-sm text-contrast">{{ formatMessage(messages.partial) }}</p>
		</div>

		<div v-else class="flex flex-col gap-5">
			<div class="flex flex-col gap-2">
				<label for="collection-pack-name" class="font-semibold text-contrast">
					{{ formatMessage(commonMessages.nameLabel) }}
				</label>
				<Input
					id="collection-pack-name"
					v-model="name"
					wrapper-class="w-full"
					:disabled="installing"
					maxlength="128"
				/>
			</div>

			<div class="grid grid-cols-1 gap-4" :class="{ 'sm:grid-cols-2': hasMods }">
				<div class="flex min-w-0 flex-col gap-2">
					<span id="collection-pack-version-label" class="font-semibold text-contrast">
						{{ formatMessage(commonMessages.gameVersionLabel) }}
					</span>
					<Combobox
						v-model="gameVersion"
						:options="gameVersionOptions"
						searchable
						aria-labelledby="collection-pack-version-label"
						:placeholder="formatMessage(messages.chooseVersion)"
						:disabled="installing || !gameVersionOptions.length"
					/>
				</div>
				<div v-if="hasMods" class="flex min-w-0 flex-col gap-2">
					<span id="collection-pack-loader-label" class="font-semibold text-contrast">
						{{ formatMessage(messages.loader) }}
					</span>
					<Combobox
						v-model="loader"
						:options="loaderOptions"
						show-icon-in-selected
						aria-labelledby="collection-pack-loader-label"
						:disabled="installing"
					/>
				</div>
			</div>

			<label v-if="hasMods" class="flex cursor-pointer items-center justify-between gap-4">
				<span class="flex flex-col gap-0.5">
					<span class="font-semibold text-contrast">
						{{ formatMessage(messages.dependenciesToggle) }}
					</span>
					<span class="text-sm text-secondary">
						{{ formatMessage(messages.dependenciesToggleDescription) }}
					</span>
				</span>
				<Toggle v-model="withDependencies" :disabled="installing" />
			</label>

			<div v-if="installing && plan" role="status" :class="sectionClass">
				<ProgressBar
					full-width
					show-progress
					:progress="completed"
					:max="Math.max(1, plan.included.length)"
					:waiting="completed === 0"
					:label="
						completed
							? formatMessage(messages.progress, { completed, total: plan.included.length })
							: formatMessage(messages.creating)
					"
					label-class="text-sm font-medium text-contrast"
				/>
			</div>

			<template v-else>
				<p v-if="installFailed" class="m-0 text-sm text-red" role="alert">
					{{ formatMessage(messages.failure) }}
				</p>

				<section :class="sectionClass">
					<div class="flex items-center gap-2">
						<span class="font-semibold text-contrast">
							{{ formatMessage(messages.included) }}
						</span>
						<SpinnerIcon v-if="resolving" class="size-4 animate-spin text-secondary" />
						<TagItem v-else class="border-surface-3 bg-surface-3">
							{{ included.length }}
						</TagItem>
					</div>

					<div v-if="resolving" class="flex flex-col gap-2 text-sm text-secondary">
						<span>
							{{ formatMessage(messages.resolvingProgress, resolveProgress) }}
						</span>
						<ProgressBar
							full-width
							:progress="resolveProgress.done"
							:max="Math.max(1, resolveProgress.total)"
							:waiting="resolveProgress.total === 0"
						/>
					</div>

					<div
						v-else-if="resolveFailed"
						class="flex flex-wrap items-center justify-between gap-2 text-sm"
					>
						<span role="alert" class="text-red">{{ formatMessage(messages.previewError) }}</span>
						<Button size="sm" @click="runResolve">
							<RefreshCwIcon aria-hidden="true" />
							{{ formatMessage(commonMessages.retryButton) }}
						</Button>
					</div>

					<span v-else-if="included.length === 0" class="text-sm text-secondary">
						{{ formatMessage(messages.noneIncluded) }}
					</span>

					<ul v-else class="m-0 flex list-none flex-col gap-3 p-0">
						<li v-for="entry in included" :key="entry.id" class="flex items-center gap-3">
							<Avatar
								:src="entry.iconUrl ?? undefined"
								:alt="entry.name"
								size="2.25rem"
								no-shadow
								class="shrink-0"
							/>
							<div class="flex min-w-0 flex-1 flex-col">
								<span class="truncate font-medium text-contrast">{{ entry.name }}</span>
								<span class="truncate text-sm text-secondary">
									{{ kindLabel(entry.kind) }} · {{ entry.version }}
								</span>
							</div>
							<TagItem v-if="entry.dependency" class="shrink-0 border-surface-3 bg-surface-3">
								{{ formatMessage(messages.dependencyTag) }}
							</TagItem>
						</li>
					</ul>
				</section>

				<section v-if="!resolving && incompatible.length > 0" :class="sectionClass">
					<div class="flex flex-col gap-0.5">
						<div class="flex items-center gap-2">
							<span class="font-semibold text-contrast">
								{{ formatMessage(messages.notCompatible) }}
							</span>
							<TagItem class="border-surface-3 bg-surface-3">
								{{ incompatible.length }}
							</TagItem>
						</div>
						<span class="text-sm text-secondary">{{ incompatibleDescription }}</span>
					</div>
					<ul class="m-0 flex list-none flex-col gap-3 p-0 opacity-60">
						<li v-for="project in incompatible" :key="project.id" class="flex items-center gap-3">
							<Avatar
								:src="project.iconUrl ?? undefined"
								:alt="project.name"
								size="2.25rem"
								no-shadow
								class="shrink-0"
							/>
							<span class="min-w-0 flex-1 truncate font-medium text-contrast">
								{{ project.name }}
							</span>
							<span
								v-if="project.reason === 'conflict' || project.reason === 'dependency'"
								class="shrink-0 text-xs text-orange"
							>
								{{ formatMessage(messages[project.reason]) }}
							</span>
						</li>
					</ul>
				</section>

				<section v-if="unsupportedProjects.length > 0" :class="sectionClass">
					<div class="flex flex-col gap-0.5">
						<div class="flex items-center gap-2">
							<span class="font-semibold text-contrast">
								{{ formatMessage(messages.cantInclude) }}
							</span>
							<TagItem class="border-surface-3 bg-surface-3">
								{{ unsupportedProjects.length }}
							</TagItem>
						</div>
						<span class="text-sm text-secondary">
							{{ formatMessage(messages.cantIncludeDescription) }}
						</span>
					</div>
					<ul class="m-0 flex list-none flex-col gap-3 p-0 opacity-60">
						<li
							v-for="project in unsupportedProjects"
							:key="project.id"
							class="flex items-center gap-3"
						>
							<Avatar
								:src="project.icon_url ?? undefined"
								:alt="project.name"
								size="2.25rem"
								no-shadow
								class="shrink-0"
							/>
							<span class="min-w-0 truncate font-medium text-contrast">{{ project.name }}</span>
						</li>
					</ul>
				</section>
			</template>
		</div>

		<template #actions>
			<div class="flex flex-wrap justify-end gap-2">
				<template v-if="instance || partialInstanceId">
					<Button @click="modal?.hide()">
						<XIcon aria-hidden="true" />
						{{ formatMessage(commonMessages.closeButton) }}
					</Button>
					<Button v-if="instance" @click="showExport">
						<DownloadIcon aria-hidden="true" />
						{{ formatMessage(messages.export) }}
					</Button>
					<Button type="colored" color="brand" @click="openInstance">
						{{ formatMessage(messages.open) }}
					</Button>
				</template>
				<template v-else>
					<Button :disabled="installing" @click="modal?.hide()">
						<XIcon aria-hidden="true" />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button
						type="colored"
						color="brand"
						:loading="installing"
						:disabled="installing || resolving || !name.trim() || included.length === 0"
						@click="create"
					>
						<BoxPlusIcon aria-hidden="true" />
						{{ formatMessage(messages.createCount, { count: included.length }) }}
					</Button>
				</template>
			</div>
		</template>
	</NewModal>
	<ExportModal v-if="instance" ref="exportModal" :instance="instance" />
</template>
