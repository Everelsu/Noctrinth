<script setup lang="ts">
import { injectNotificationManager } from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { useOnline } from '@vueuse/core'
import { computed, nextTick, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import IconEditorModal from '@/components/ui/instance_settings/InstanceIconEditorModal.vue'
import ConfirmDeleteInstanceModal from '@/components/ui/modal/ConfirmDeleteInstanceModal.vue'
import DuplicateInstanceModal from '@/features/instances/duplicate-instance-modal.vue'
import InstanceSettingsModal from '@/features/instances/settings-modal/index.vue'
import { toError } from '@/helpers/errors'
import { remove } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'
import { instanceDetailQueryOptions, instanceKeys } from '@/pages/instance/query-options'

const { handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const route = useRoute()
const router = useRouter()
const online = useOnline()
const offline = computed(() => !online.value)

const deleteModal = ref<InstanceType<typeof ConfirmDeleteInstanceModal>>()
const iconEditorModal = ref<InstanceType<typeof IconEditorModal>>()
const duplicateModal = ref<InstanceType<typeof DuplicateInstanceModal>>()
const settingsModal = ref<InstanceType<typeof InstanceSettingsModal>>()
const instanceToDelete = ref<GameInstance | null>(null)
const iconEditorInstance = ref<GameInstance | null>(null)
const settingsInstanceId = ref<string | null>(null)
const settingsInstanceSeed = ref<GameInstance | null>(null)
const instancesToDelete = computed(() => (instanceToDelete.value ? [instanceToDelete.value] : []))

const settingsDetailQuery = useQuery(
	computed(() => ({
		...instanceDetailQueryOptions(settingsInstanceId.value ?? ''),
		enabled: !!settingsInstanceId.value,
	})),
)

const settingsInstance = computed(
	() => settingsDetailQuery.data.value ?? settingsInstanceSeed.value,
)

function confirmDelete(instance: GameInstance) {
	instanceToDelete.value = instance
	deleteModal.value?.show()
}

async function deleteInstance() {
	const target = instanceToDelete.value
	instanceToDelete.value = null
	if (!target) return

	if (settingsInstanceId.value === target.id) {
		settingsInstanceId.value = null
		settingsInstanceSeed.value = null
	}
	await Promise.all([
		queryClient.cancelQueries({ queryKey: instanceKeys.detail(target.id) }),
		queryClient.cancelQueries({ queryKey: instanceKeys.content(target.id) }),
		queryClient.cancelQueries({ queryKey: instanceKeys.linkedContent(target.id) }),
		queryClient.cancelQueries({ queryKey: ['linkedModpackInfo', target.id] }),
		queryClient.cancelQueries({ queryKey: ['curseforge', 'pending', target.id] }),
	])
	if (route.path.startsWith(`/instance/${encodeURIComponent(target.id)}`)) {
		await router.push({ path: '/' })
	}
	await remove(target.id).catch((error) => handleError(toError(error)))
}

async function editIcon(instance: GameInstance) {
	iconEditorInstance.value = instance
	await nextTick()
	iconEditorModal.value?.show()
}

function duplicateInstance(instance: GameInstance) {
	duplicateModal.value?.show(instance)
}

async function openSettings(instance: GameInstance, tab?: number) {
	settingsInstanceSeed.value = instance
	settingsInstanceId.value = instance.id
	queryClient.setQueryData(instanceKeys.detail(instance.id), instance)
	await nextTick()
	settingsModal.value?.show(tab)
}

async function handleSettingsUnlinked() {
	const instanceId = settingsInstanceId.value
	if (!instanceId) return
	await Promise.all([
		queryClient.invalidateQueries({ queryKey: instanceKeys.detail(instanceId) }),
		queryClient.invalidateQueries({ queryKey: instanceKeys.list() }),
	])
}

defineExpose({ confirmDelete, editIcon, duplicateInstance, openSettings })
</script>

<template>
	<ConfirmDeleteInstanceModal
		ref="deleteModal"
		:instances="instancesToDelete"
		@delete="deleteInstance"
	/>
	<IconEditorModal
		ref="iconEditorModal"
		:instance-id="iconEditorInstance?.id"
		:config="iconEditorInstance?.icon_config"
	/>
	<DuplicateInstanceModal ref="duplicateModal" />
	<InstanceSettingsModal
		v-if="settingsInstance"
		:key="settingsInstance.id"
		ref="settingsModal"
		:instance="settingsInstance"
		:offline="offline"
		@unlinked="handleSettingsUnlinked"
	/>
</template>
