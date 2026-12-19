<script setup lang="ts">
import { useDroppable } from '@dnd-kit/vue'
import { EditIcon, PlusIcon, SquarePlusIcon, TrashIcon, XIcon } from '@modrinth/assets'
import {
	Accordion,
	Button,
	CollapsibleGroupHeader,
	commonMessages,
	ContextMenu,
	contextMenuEventForElement,
	defineMessages,
	groupingMessages,
	injectNotificationManager,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, ref, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import { injectInstanceCreation } from '@/features/instances/instance-creation-context'
import { isUninstalledSharedInstance } from '@/features/library/library-instance'
import { libraryGroupMessages } from '@/features/library/messages'
import {
	FAVORITES_GROUP_ID,
	MAX_INSTANCE_GROUP_NAME_LENGTH,
} from '@/platform/app-lib/instance-groups/types'

import {
	injectInstanceGroupDrag,
	injectLibraryActions,
	injectLibraryGroups,
	injectLibraryView,
} from '../../library-context'
import { type InstanceGroup as InstanceGroupType, UNGROUPED_GROUP_ID } from '../../types'
import LibraryGrid from '../LibraryGrid.vue'
import GroupActionButtons from './group-action-buttons.vue'
import InstanceCard from './instance-card.vue'
import UninstalledSharedInstanceCard from './uninstalled-shared-instance-card.vue'

const props = withDefaults(
	defineProps<{
		canDragReorder?: boolean
		hideHeader?: boolean
		instanceGroup: InstanceGroupType
		selectionAnchorInstanceId?: string | null
	}>(),
	{
		canDragReorder: false,
		hideHeader: false,
		selectionAnchorInstanceId: null,
	},
)

const { formatMessage } = useVIntl()
const appSettings = useAppSettings()
const compactMode = computed(() => appSettings.compactInstanceCards)
const { addNotification } = injectNotificationManager()
const { isSectionCollapsed, setSectionCollapsed, isSearching, displayState } = injectLibraryView()
const {
	deleteGroup,
	renameGroup,
	canMoveGroupUp,
	canMoveGroupDown,
	moveGroup,
	groupIdPendingNameEdit,
	completePendingGroupNameEdit,
} = injectLibraryGroups()
const { activeInstanceGroupDrag, instanceGroupDragTarget, getInstanceGroupDropState } =
	injectInstanceGroupDrag()
const { openGroupInstancesModal, openNewGroupModal } = injectLibraryActions()
const instanceCreation = injectInstanceCreation()

const groupDropTarget = ref<HTMLElement>()
const groupAccordion = ref<InstanceType<typeof Accordion>>()
const groupOptions = ref<InstanceType<typeof ContextMenu>>()
const groupHeader = ref<InstanceType<typeof CollapsibleGroupHeader>>()
const groupNameInput = computed(() => groupHeader.value?.titleInput)
const confirmDeleteGroupModal = ref<InstanceType<typeof NewModal>>()

const deletingGroup = ref(false)
const isUngrouped = computed(() => props.instanceGroup.id === UNGROUPED_GROUP_ID)
const isFavorites = computed(() => props.instanceGroup.id === FAVORITES_GROUP_ID)
const isCustomGroup = computed(
	() => displayState.value.group === 'Group' && !isUngrouped.value && !isFavorites.value,
)
const isReorderableGroup = computed(
	() => displayState.value.group === 'Group' && !isFavorites.value,
)
const groupContextMenuOpen = ref(false)
const isGroupToggleBlocked = computed(
	() => isSearching.value || groupContextMenuOpen.value || Boolean(groupNameInput.value?.isEditing),
)
let shouldSkipGroupToggle = false
let groupToggleEventToSkip: MouseEvent | undefined

const emit = defineEmits<{
	(e: 'toggle-selection', instanceId: string, shiftKey: boolean): void
}>()

useDroppable({
	id: computed(() => `instance-group:${props.instanceGroup.id}`),
	element: groupDropTarget,
	disabled: computed(() => displayState.value.group !== 'Group'),
	data: computed(() => ({
		groupId: props.instanceGroup.id,
	})),
})

const messages = defineMessages({
	favorites: {
		id: 'app.library.group.favorites',
		defaultMessage: 'Favorites',
	},
	renameGroupFailed: {
		id: 'app.library.group.rename-failed',
		defaultMessage: 'Unable to rename group',
	},
	groupNameEmpty: {
		id: 'app.library.group.name-empty',
		defaultMessage: 'Group names cannot be empty.',
	},
	groupNameTooLong: {
		id: 'app.library.group.name-too-long',
		defaultMessage: 'Group names cannot be longer than {maxLength} characters.',
	},
	groupNameReserved: {
		id: 'app.library.group.name-reserved',
		defaultMessage: '"None" is reserved and cannot be used as a group name.',
	},
	deleteGroupDescription: {
		id: 'app.library.group.delete-description',
		defaultMessage: 'Instances in this group will be ungrouped.',
	},
	emptyGroup: {
		id: 'app.library.group.empty',
		defaultMessage: 'Drag and drop to add instances.',
	},
	groupActionsLabel: {
		id: 'app.library.group.actions.label',
		defaultMessage: 'Group actions',
	},
})

function handleInstanceKeyboardContextMenu(event: KeyboardEvent) {
	if (event.key !== 'Enter' || !event.shiftKey) return

	event.preventDefault()
	event.stopPropagation()

	const target =
		(event.currentTarget as HTMLElement).querySelector<HTMLElement>(
			'[data-library-instance-card]',
		) ?? (event.currentTarget as HTMLElement)
	target.dispatchEvent(contextMenuEventForElement(target))
}

async function removeGroup() {
	if (deletingGroup.value) return

	deletingGroup.value = true
	const deleted = await deleteGroup(props.instanceGroup.id)
	deletingGroup.value = false

	if (deleted) {
		confirmDeleteGroupModal.value?.hide()
	}
}

function requestGroupDeletion() {
	if (isUngrouped.value || isFavorites.value) return

	if (props.instanceGroup.instances.length > 0) {
		confirmDeleteGroupModal.value?.show()
	} else {
		void removeGroup()
	}
}

function openGroupContextMenu(event: MouseEvent) {
	groupContextMenuOpen.value = true
	groupOptions.value?.open(event, [
		{
			id: 'new_instance',
			label: formatMessage(commonMessages.newInstanceButton),
			icon: PlusIcon,
			action: () => instanceCreation.showCreationModal(),
		},
		{
			id: 'new_group',
			label: formatMessage(groupingMessages.newGroup),
			icon: SquarePlusIcon,
			action: () => openNewGroupModal(),
		},
		{
			id: 'add_instances',
			label: formatMessage(libraryGroupMessages.addToGroup),
			icon: SquarePlusIcon,
			shown: isCustomGroup.value,
			action: () => openGroupInstancesModal(props.instanceGroup.id),
		},
		{
			id: 'edit_name',
			label: formatMessage(libraryGroupMessages.editName),
			icon: EditIcon,
			shown: isCustomGroup.value,
			action: () => void groupNameInput.value?.startEditing(),
		},
		{ type: 'divider', shown: isCustomGroup.value },
		{
			id: 'delete_group',
			label: formatMessage(groupingMessages.deleteGroup),
			icon: TrashIcon,
			shown: isCustomGroup.value,
			tone: 'red',
			hoverFilledOnly: true,
			action: requestGroupDeletion,
		},
	])
}

function prepareGroupToggle(event: PointerEvent) {
	const editor = groupNameInput.value
	const contextMenuWasOpen = groupContextMenuOpen.value
	if (contextMenuWasOpen) {
		groupOptions.value?.close()
	}

	shouldSkipGroupToggle = Boolean(
		contextMenuWasOpen ||
		(editor?.isEditing && event.target instanceof Node && !editor.$el.contains(event.target)),
	)
}

function captureGroupClick(event: MouseEvent) {
	groupToggleEventToSkip = shouldSkipGroupToggle ? event : undefined
	shouldSkipGroupToggle = false
}

function toggleGroup(event: MouseEvent) {
	if (event === groupToggleEventToSkip) {
		groupToggleEventToSkip = undefined
		return
	}
	if (isSearching.value) return

	if (groupAccordion.value?.isOpen) {
		groupAccordion.value.close()
	} else {
		groupAccordion.value?.open()
	}
}

function validateGroupName(value: string) {
	const normalizedGroupName = value.trim()
	let reason: string | undefined

	if (normalizedGroupName.length === 0) {
		reason = formatMessage(messages.groupNameEmpty)
	} else if (normalizedGroupName.length > MAX_INSTANCE_GROUP_NAME_LENGTH) {
		reason = formatMessage(messages.groupNameTooLong, {
			maxLength: MAX_INSTANCE_GROUP_NAME_LENGTH,
		})
	} else if (normalizedGroupName.toLowerCase() === 'none') {
		reason = formatMessage(messages.groupNameReserved)
	}

	if (reason) {
		addNotification({
			type: 'error',
			title: formatMessage(messages.renameGroupFailed),
			text: reason,
		})
		return false
	}

	return true
}

async function updateGroupName(value: string) {
	return await renameGroup(props.instanceGroup.id, value)
}

watch(
	[() => props.instanceGroup.id, groupIdPendingNameEdit],
	async ([groupId, pendingGroupId]) => {
		if (groupId !== pendingGroupId) return

		await nextTick()
		groupDropTarget.value?.scrollIntoView({ block: 'nearest' })
		await groupNameInput.value?.startEditing()
		completePendingGroupNameEdit(groupId)
	},
	{ immediate: true, flush: 'post' },
)

watch(
	() => props.hideHeader,
	(hideHeader) => {
		if (hideHeader) {
			groupAccordion.value?.open()
		}
	},
	{ flush: 'post' },
)
</script>

<template>
	<div
		ref="groupDropTarget"
		class="instance-group group/instance-container relative select-none pb-3"
		@contextmenu.prevent.stop="openGroupContextMenu"
	>
		<Transition
			enter-active-class="transition-opacity duration-150 ease-out"
			enter-from-class="!opacity-0"
			enter-to-class="opacity-100"
			leave-active-class="transition-opacity duration-150 ease-in"
			leave-from-class="opacity-100"
			leave-to-class="!opacity-0"
		>
			<div
				v-if="
					activeInstanceGroupDrag &&
					instanceGroupDragTarget === instanceGroup.id &&
					getInstanceGroupDropState(instanceGroup.id).canDrop
				"
				class="pointer-events-none absolute -inset-2 inset-y-0 z-20 rounded-xl border-2 opacity-40 border-dashed border-contrast bg-transparent"
			/>
		</Transition>
		<CollapsibleGroupHeader
			v-if="!hideHeader"
			ref="groupHeader"
			:class="{
				'instance-group-reorder-handle': isReorderableGroup && canDragReorder,
			}"
			:title="instanceGroup.key"
			:count="instanceGroup.instances.length"
			:open="groupAccordion?.isOpen"
			:editable="!isUngrouped && !isFavorites"
			:max-title-length="MAX_INSTANCE_GROUP_NAME_LENGTH"
			:validate-title="validateGroupName"
			:on-title-change="updateGroupName"
			:toggle-disabled="isGroupToggleBlocked"
			toggle-variant="icon-button"
			@toggle="toggleGroup"
			@target-click="captureGroupClick"
			@target-pointerdown="prepareGroupToggle"
		>
			<template v-if="isUngrouped || isFavorites" #title>
				<span
					v-if="isUngrouped"
					class="text-base font-semibold text-primary select-none group-hover/open-target:text-contrast"
				>
					{{ formatMessage(groupingMessages.ungrouped) }}
				</span>
				<span
					v-else
					class="flex items-center gap-1.5 text-base font-semibold text-primary select-none group-hover/open-target:text-contrast"
				>
					{{ formatMessage(messages.favorites) }}
				</span>
			</template>
			<template v-if="isCustomGroup || isUngrouped" #actions>
				<GroupActionButtons
					:can-move-down="canMoveGroupDown(instanceGroup.id)"
					:can-move-up="canMoveGroupUp(instanceGroup.id)"
					:deleting="deletingGroup"
					:on-add-to-group="() => openGroupInstancesModal(instanceGroup.id)"
					:on-delete-group="requestGroupDeletion"
					:on-edit-group-name="() => groupNameInput?.startEditing()"
					:on-move-down="() => moveGroup(instanceGroup.id, 1)"
					:on-move-up="() => moveGroup(instanceGroup.id, -1)"
					:show-delete="!isUngrouped"
					:show-edit="!isUngrouped"
				/>
			</template>
		</CollapsibleGroupHeader>
		<Accordion
			ref="groupAccordion"
			:open-by-default="hideHeader || !isSectionCollapsed(instanceGroup.id)"
			:force-open="isSearching"
			overflow-visible
			class="w-full"
			@on-open="setSectionCollapsed(instanceGroup.id, false)"
			@on-close="setSectionCollapsed(instanceGroup.id, true)"
		>
			<LibraryGrid
				:compact="compactMode"
				class="min-h-[45px] p-2 -mx-2 -mb-2"
				:class="hideHeader ? '-mt-2' : 'mt-0.5'"
			>
				<div
					v-for="instance in instanceGroup.instances"
					:key="instance.id"
					class="min-w-0"
					@keydown.capture="handleInstanceKeyboardContextMenu"
				>
					<UninstalledSharedInstanceCard
						v-if="isUninstalledSharedInstance(instance)"
						:instance="instance"
						:instance-group-id="instanceGroup.id"
						:is-selection-anchor="selectionAnchorInstanceId === instance.id"
						@toggle-selection="
							(shiftKey: boolean) => emit('toggle-selection', instance.id, shiftKey)
						"
					/>
					<InstanceCard
						v-else
						:instance="instance"
						:instance-group-id="instanceGroup.id"
						:is-selection-anchor="selectionAnchorInstanceId === instance.id"
						@toggle-selection="
							(shiftKey: boolean) => emit('toggle-selection', instance.id, shiftKey)
						"
					/>
				</div>
				<p
					v-if="instanceGroup.instances.length === 0"
					class="col-span-full m-0 pt-1 pl-0.5 text-base font-base text-secondary opacity-80"
				>
					{{ formatMessage(messages.emptyGroup) }}
				</p>
			</LibraryGrid>
		</Accordion>
	</div>

	<ContextMenu
		ref="groupOptions"
		:label="formatMessage(messages.groupActionsLabel)"
		@close="groupContextMenuOpen = false"
	/>

	<NewModal
		ref="confirmDeleteGroupModal"
		:header="formatMessage(groupingMessages.deleteGroup)"
		fade="danger"
		width="500px"
	>
		<p class="m-0 text-base text-primary">
			{{ formatMessage(messages.deleteGroupDescription) }}
		</p>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="confirmDeleteGroupModal?.hide()">
					<XIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="red" :loading="deletingGroup" @click="removeGroup">
					<TrashIcon aria-hidden="true" />
					{{ formatMessage(groupingMessages.deleteGroup) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
