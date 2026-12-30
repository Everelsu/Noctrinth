<script setup lang="ts">
import { NewModal, useVIntl } from '@modrinth/ui'
import { computed, ref, watch } from 'vue'

import { guideMessages } from './guide-messages'
import GuideHubContent from './GuideHubContent.vue'
import { useDiscordInviteToast } from './use-discord-invite-toast'
import { useInteractiveGuide } from './use-interactive-guide'

const { formatMessage } = useVIntl()
const { hubOpen, closeHub, startGuide } = useInteractiveGuide()
useDiscordInviteToast()

const modal = ref<InstanceType<typeof NewModal>>()
const showCheatsheet = ref(false)

const modalHeader = computed(() =>
	formatMessage(showCheatsheet.value ? guideMessages.cheatsheetTitle : guideMessages.hubHeader),
)

watch(hubOpen, (open) => {
	if (open) {
		showCheatsheet.value = false
		modal.value?.show()
	} else {
		modal.value?.hide()
	}
})

function handleHide() {
	showCheatsheet.value = false
	if (hubOpen.value) {
		closeHub()
	}
}
</script>

<template>
	<NewModal
		ref="modal"
		:header="modalHeader"
		max-width="540px"
		width="100%"
		scrollable
		@hide="handleHide"
	>
		<GuideHubContent v-model:show-cheatsheet="showCheatsheet" @start-guide="startGuide" />
	</NewModal>
</template>
