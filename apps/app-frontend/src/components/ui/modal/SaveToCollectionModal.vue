<script setup lang="ts">
import { CheckIcon, PlusIcon, SearchIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import CollectionCreateModal from '@/components/ui/modal/CollectionCreateModal.vue'
import { invalidateCollectionLists } from '@/features/projects/collections'
import {
	addProjectToCollection,
	type Collection,
	getUserCollections,
	removeProjectFromCollection,
} from '@/helpers/modrinth-api'
import { get as getCreds } from '@/helpers/mr_auth.ts'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const cache = useQueryClient()

const messages = defineMessages({
	header: { id: 'app.collection.save-modal.header', defaultMessage: 'Save to collection' },
	searchPlaceholder: { id: 'app.collection.save-button.search', defaultMessage: 'Search...' },
	signInHint: {
		id: 'app.collection.save-button.sign-in',
		defaultMessage: 'Sign in to Modrinth to save projects.',
	},
	loading: { id: 'app.collection.save-button.loading', defaultMessage: 'Loading collections...' },
	noMatches: {
		id: 'app.collection.save-button.no-matches',
		defaultMessage: 'No collections match your search.',
	},
	noCollections: {
		id: 'app.collection.save-button.empty',
		defaultMessage: "You don't have any collections yet.",
	},
	createNew: {
		id: 'app.collection.save-button.create',
		defaultMessage: 'Create new collection',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()
const createModal = ref<InstanceType<typeof CollectionCreateModal>>()
const projectId = ref('')
const projectTitle = ref('')
const collections = ref<Collection[]>([])
const loading = ref(false)
const signedIn = ref(false)
const filter = ref('')
const togglingId = ref<string | null>(null)

const containsProject = (c: Collection): boolean =>
	!!projectId.value && (c.projects || []).includes(projectId.value)

const filtered = computed(() => {
	const q = filter.value.trim().toLowerCase()
	if (!q) return collections.value
	return collections.value.filter((c) => c.name.toLowerCase().includes(q))
})

async function load() {
	loading.value = true
	try {
		const creds = await getCreds()
		if (!creds) {
			signedIn.value = false
			collections.value = []
			return
		}
		signedIn.value = true
		collections.value = await getUserCollections(creds.user_id)
	} catch (e) {
		handleError(e)
	} finally {
		loading.value = false
	}
}

async function toggle(c: Collection) {
	if (togglingId.value || !projectId.value) return
	togglingId.value = c.id
	const isMember = containsProject(c)
	try {
		if (isMember) {
			await removeProjectFromCollection(c.id, projectId.value, c.projects)
			c.projects = c.projects.filter((p) => p !== projectId.value)
		} else {
			await addProjectToCollection(c.id, projectId.value, c.projects)
			c.projects = [...c.projects, projectId.value]
		}
		invalidateCollectionLists(cache)
		void cache.invalidateQueries({ queryKey: ['collection', c.user, c.id], exact: true })
	} catch (e) {
		handleError(e)
	} finally {
		togglingId.value = null
	}
}

function onCreated(collection: Collection) {
	if (!projectId.value) return
	collection.projects = [...(collection.projects || []), projectId.value]
	collections.value = [collection, ...collections.value]
	addProjectToCollection(collection.id, projectId.value, [])
		.catch(handleError)
		.finally(() => invalidateCollectionLists(cache))
}

function show(id: string, title = '', event?: MouseEvent) {
	projectId.value = id
	projectTitle.value = title
	filter.value = ''
	modal.value?.show(event)
	void load()
}

defineExpose({ show })
</script>

<template>
	<CollectionCreateModal ref="createModal" @created="onCreated" />
	<NewModal
		ref="modal"
		:header="
			projectTitle
				? `${formatMessage(messages.header)} · ${projectTitle}`
				: formatMessage(messages.header)
		"
		width="26rem"
	>
		<div class="flex flex-col gap-3">
			<Input
				v-model="filter"
				:icon="SearchIcon"
				type="text"
				clearable
				:placeholder="formatMessage(messages.searchPlaceholder)"
			/>
			<div class="flex max-h-64 flex-col gap-1 overflow-y-auto">
				<p v-if="!signedIn && !loading" class="m-0 py-2 text-sm text-secondary">
					{{ formatMessage(messages.signInHint) }}
				</p>
				<p v-else-if="loading" class="m-0 py-2 text-sm text-secondary">
					{{ formatMessage(messages.loading) }}
				</p>
				<p v-else-if="filtered.length === 0" class="m-0 py-2 text-sm text-secondary">
					{{ formatMessage(filter ? messages.noMatches : messages.noCollections) }}
				</p>
				<button
					v-for="c in filtered"
					v-else
					:key="c.id"
					type="button"
					class="flex w-full cursor-pointer items-center gap-2.5 rounded-xl border border-solid border-transparent bg-surface-2 px-3 py-2 text-left text-sm font-medium text-primary transition-colors hover:bg-surface-3 disabled:cursor-progress disabled:opacity-60"
					:disabled="togglingId === c.id"
					@click="toggle(c)"
				>
					<span
						class="flex size-5 shrink-0 items-center justify-center rounded border border-solid transition-colors"
						:class="
							containsProject(c)
								? 'border-brand bg-brand text-[--color-accent-contrast]'
								: 'border-surface-5 bg-checkbox-bg text-contrast'
						"
						aria-hidden="true"
					>
						<CheckIcon v-if="containsProject(c)" class="size-3.5" />
					</span>
					<span class="min-w-0 flex-1 truncate">{{ c.name }}</span>
				</button>
			</div>
		</div>
		<template #actions>
			<div class="flex w-full items-center justify-between gap-2">
				<Button v-if="signedIn" type="outlined" size="md" @click="createModal?.show()">
					<PlusIcon aria-hidden="true" />
					{{ formatMessage(messages.createNew) }}
				</Button>
				<Button class="ml-auto" size="md" @click="modal?.hide()">
					{{ formatMessage(commonMessages.closeButton) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
