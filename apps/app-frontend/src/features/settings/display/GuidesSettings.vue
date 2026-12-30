<script setup lang="ts">
import { ref } from 'vue'

import type { GuideId } from '@/features/guides/guide-definitions'
import GuideHubContent from '@/features/guides/GuideHubContent.vue'
import { useInteractiveGuide } from '@/features/guides/use-interactive-guide'
import { injectAppSettingsModal } from '@/features/settings/app-settings-modal/context'

const { startGuide } = useInteractiveGuide()
const settingsModal = injectAppSettingsModal()
const showCheatsheet = ref(false)

function handleStartGuide(id: GuideId) {
	if (!settingsModal.close()) return
	void startGuide(id)
}
</script>

<template>
	<GuideHubContent v-model:show-cheatsheet="showCheatsheet" @start-guide="handleStartGuide" />
</template>
