<template>
	<div class="flex flex-col">
		<Draggable
			v-if="isEditing"
			v-model="draggableCardIds"
			:item-key="(id: SidebarCardId) => id"
			handle=".sidebar-drag-handle"
			:animation="180"
			:force-fallback="true"
			:fallback-tolerance="3"
			ghost-class="sidebar-card-ghost"
			chosen-class="sidebar-card-chosen"
			class="flex flex-col gap-2.5 px-3 py-3"
		>
			<template #item="{ element: cardId }">
				<div class="flex items-start gap-1.5">
					<div
						class="min-w-0 flex-1 rounded-2xl border border-dashed p-3.5 transition-opacity"
						:class="
							isHidden(cardId)
								? 'border-surface-5 bg-surface-2 opacity-45'
								: 'border-brand bg-surface-3'
						"
					>
						<div class="pointer-events-none">
							<slot v-if="cardId === 'compatibility'" name="compatibility" />
							<slot v-else-if="cardId === 'links'" name="links" />
							<slot v-else-if="cardId === 'tags'" name="tags" />
							<slot v-else-if="cardId === 'creators'" name="creators" />
							<slot v-else-if="cardId === 'details'" name="details" />
							<ProjectExtrasTools
								v-else-if="cardId === 'tools'"
								:project-slug="projectSlug"
								:project-type="projectType"
								:latest-jar-url="latestJarUrl"
								:platform="platform"
								:variant="variant"
							/>
							<ProjectExtrasDependencies
								v-else-if="cardId === 'dependencies'"
								:project-id="projectId"
								:version-id="versionId"
								:platform="platform"
								:variant="variant"
							/>
							<ProjectExtrasModpacks
								v-else-if="cardId === 'modpacks'"
								:project-id="projectId"
								:variant="variant"
							/>
							<ProjectExtrasPlatforms
								v-else-if="cardId === 'platforms'"
								:project-title="projectTitle"
								:project-slug="projectSlug"
								:project-type="projectType"
								:authors="authors"
								:current-platform="platform"
								:variant="variant"
							/>
							<ProjectExtrasRepository
								v-else-if="cardId === 'repository'"
								:source-url="sourceUrl"
								:variant="variant"
							/>
							<ProjectExtrasDiscord
								v-else-if="cardId === 'discord'"
								:discord-url="discordUrl"
								:variant="variant"
							/>
							<ProjectExtrasModgrade
								v-else-if="cardId === 'modgrade'"
								:project-slug="projectSlug"
								:variant="variant"
							/>
						</div>
					</div>
					<div class="flex shrink-0 flex-col items-center gap-1 pt-1">
						<button
							type="button"
							class="sidebar-drag-handle flex size-8 cursor-grab items-center justify-center rounded-lg border-0 bg-transparent p-0 text-secondary transition-colors hover:bg-surface-3 hover:text-primary active:cursor-grabbing"
							:aria-label="formatMessage(messages.dragToReorder)"
						>
							<GripVerticalIcon aria-hidden="true" class="size-4" />
						</button>
						<IconButton
							type="quiet"
							size="sm"
							:label="
								isHidden(cardId)
									? formatMessage(messages.showCard)
									: formatMessage(messages.hideCard)
							"
							@click="toggleHidden(cardId)"
						>
							<EyeOffIcon v-if="isHidden(cardId)" aria-hidden="true" />
							<EyeIcon v-else aria-hidden="true" />
						</IconButton>
					</div>
				</div>
			</template>
		</Draggable>

		<div v-else class="sidebar-sections-list flex flex-col">
			<template v-for="cardId in visibleCardIds" :key="cardId">
				<div :class="sectionWrapperClass">
					<slot v-if="cardId === 'compatibility'" name="compatibility" />
					<slot v-else-if="cardId === 'links'" name="links" />
					<slot v-else-if="cardId === 'tags'" name="tags" />
					<slot v-else-if="cardId === 'creators'" name="creators" />
					<slot v-else-if="cardId === 'details'" name="details" />
					<ProjectExtrasTools
						v-else-if="cardId === 'tools'"
						:project-slug="projectSlug"
						:project-type="projectType"
						:latest-jar-url="latestJarUrl"
						:platform="platform"
						:variant="variant"
					/>
					<ProjectExtrasDependencies
						v-else-if="cardId === 'dependencies'"
						:project-id="projectId"
						:version-id="versionId"
						:platform="platform"
						:variant="variant"
						@open-graph="emit('open-graph', $event)"
					/>
					<ProjectExtrasModpacks
						v-else-if="cardId === 'modpacks'"
						:project-id="projectId"
						:variant="variant"
					/>
					<ProjectExtrasPlatforms
						v-else-if="cardId === 'platforms'"
						:project-title="projectTitle"
						:project-slug="projectSlug"
						:project-type="projectType"
						:authors="authors"
						:current-platform="platform"
						:variant="variant"
					/>
					<ProjectExtrasRepository
						v-else-if="cardId === 'repository'"
						:source-url="sourceUrl"
						:variant="variant"
					/>
					<ProjectExtrasDiscord
						v-else-if="cardId === 'discord'"
						:discord-url="discordUrl"
						:variant="variant"
					/>
					<ProjectExtrasModgrade
						v-else-if="cardId === 'modgrade'"
						:project-slug="projectSlug"
						:variant="variant"
					/>
				</div>
			</template>
		</div>

		<div :class="footerWrapperClass">
			<div class="flex items-center justify-center gap-2">
				<template v-if="isEditing">
					<Button type="quiet" size="sm" color="red" @click="revertEditMode">
						<UndoIcon aria-hidden="true" />
						{{ formatMessage(messages.revert) }}
					</Button>
					<Button type="quiet" size="sm" color="brand" @click="finishEditMode">
						<CheckIcon aria-hidden="true" />
						{{ formatMessage(messages.done) }}
					</Button>
				</template>
				<Button v-else type="quiet" size="sm" class="w-full justify-center" @click="enterEditMode">
					<EditIcon aria-hidden="true" />
					{{ formatMessage(messages.customizeSidebar) }}
				</Button>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	CheckIcon,
	EditIcon,
	EyeIcon,
	EyeOffIcon,
	GripVerticalIcon,
	UndoIcon,
} from '@modrinth/assets'
import {
	Button,
	defineMessages,
	IconButton,
	type ProjectSidebarVariant,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'
import Draggable from 'vuedraggable'

import { detectRepository, extractDiscordInviteCode } from './external-apis'
import ProjectExtrasDependencies from './ProjectExtrasDependencies.vue'
import ProjectExtrasDiscord from './ProjectExtrasDiscord.vue'
import ProjectExtrasModgrade from './ProjectExtrasModgrade.vue'
import ProjectExtrasModpacks from './ProjectExtrasModpacks.vue'
import ProjectExtrasPlatforms from './ProjectExtrasPlatforms.vue'
import ProjectExtrasRepository from './ProjectExtrasRepository.vue'
import ProjectExtrasTools from './ProjectExtrasTools.vue'
import { type SidebarCardId, useProjectSidebarLayout } from './sidebar-layout'

const props = withDefaults(
	defineProps<{
		projectId: string
		projectTitle: string
		projectSlug: string
		projectType: string
		platform?: 'modrinth' | 'curseforge'
		isServerProject?: boolean
		authors: string[]
		hasVersions: boolean
		hasCompatibility?: boolean
		hasLinks: boolean
		hasTags: boolean
		hasCreators?: boolean
		hasDetails?: boolean
		versionId?: string
		sourceUrl?: string | null
		discordUrl?: string | null
		latestJarUrl?: string | null
		variant?: ProjectSidebarVariant
	}>(),
	{
		hasCompatibility: true,
		hasCreators: true,
		hasDetails: true,
	},
)

const emit = defineEmits<{
	'open-graph': [event: MouseEvent]
}>()

const { formatMessage } = useVIntl()
const browse = computed(() => props.variant === 'browse')

const sectionWrapperClass = computed(() =>
	browse.value
		? 'sidebar-section-browse mx-4 py-4 empty:hidden'
		: 'p-4 flex flex-col gap-2 border-0 border-b border-solid border-[--brand-gradient-border] empty:hidden',
)

const footerWrapperClass = computed(() =>
	browse.value ? 'mx-4 py-4 border-0 border-t border-solid border-surface-5' : 'p-4',
)

const messages = defineMessages({
	customizeSidebar: {
		id: 'app.project.extras.sidebar.customize',
		defaultMessage: 'Customize sidebar',
	},
	revert: { id: 'app.project.extras.sidebar.revert', defaultMessage: 'Revert' },
	done: { id: 'app.project.extras.sidebar.done', defaultMessage: 'Done' },
	dragToReorder: {
		id: 'app.project.extras.sidebar.drag-to-reorder',
		defaultMessage: 'Drag to reorder',
	},
	showCard: { id: 'app.project.extras.sidebar.show-card', defaultMessage: 'Show section' },
	hideCard: { id: 'app.project.extras.sidebar.hide-card', defaultMessage: 'Hide section' },
})

const {
	isEditing,
	orderedCards,
	isHidden,
	enterEditMode,
	finishEditMode,
	revertEditMode,
	toggleHidden,
	applySubsetOrder,
} = useProjectSidebarLayout()

const hasRepo = computed(() => detectRepository(props.sourceUrl) !== null)
const hasDiscord = computed(() => extractDiscordInviteCode(props.discordUrl) !== null)

const availableCardIds = computed<SidebarCardId[]>(() =>
	orderedCards.value.filter((id) => {
		if (id === 'compatibility' && props.hasCompatibility === false) return false
		if (id === 'links' && !props.hasLinks) return false
		if (id === 'tags' && !props.hasTags) return false
		if (id === 'creators' && props.hasCreators === false) return false
		if (id === 'details' && props.hasDetails === false) return false
		if (props.isServerProject) {
			return (
				id === 'compatibility' ||
				id === 'links' ||
				id === 'tags' ||
				id === 'creators' ||
				id === 'details'
			)
		}
		if (props.platform === 'curseforge') {
			if (id === 'modpacks' || id === 'discord' || id === 'modgrade') {
				return false
			}
			if (id === 'dependencies' && !props.hasVersions) return false
			if (id === 'tools' && !props.projectSlug && !props.latestJarUrl) return false
			if (id === 'repository' && !hasRepo.value) return false
			return true
		}
		if (id === 'dependencies' && !props.hasVersions) return false
		if (id === 'modpacks' && props.projectType === 'modpack') return false
		if (id === 'repository' && !hasRepo.value) return false
		if (id === 'discord' && !hasDiscord.value) return false
		return true
	}),
)

const visibleCardIds = computed<SidebarCardId[]>(() =>
	availableCardIds.value.filter((id) => !isHidden(id)),
)

const draggableCardIds = computed<SidebarCardId[]>({
	get: () => availableCardIds.value,
	set: (next) => applySubsetOrder(next),
})
</script>

<style scoped>
.sidebar-sections-list > .sidebar-section-browse + .sidebar-section-browse {
	@apply border-0 border-t border-solid border-surface-5;
}

.sidebar-card-ghost {
	opacity: 0.35;
}

.sidebar-card-chosen {
	z-index: 20;
}
</style>
