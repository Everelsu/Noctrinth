<script setup lang="ts">
import {
	BoxesIcon,
	BoxIcon,
	CompassIcon,
	DiscordIcon,
	LayersIcon,
	WrenchIcon,
} from '@modrinth/assets'
import { Button, injectNotificationManager, NewModal, useVIntl } from '@modrinth/ui'
import BigOptionButton from '@modrinth/ui/src/components/base/BigOptionButton.vue'
import { computed, ref, watch } from 'vue'

import { NOCTRINTH_DISCORD_URL, openExternalUrl } from '@/platform/external-links'

import { GUIDE_DEFINITIONS, type GuideId } from './guide-definitions'
import { guideMessages } from './guide-messages'
import { useDiscordInviteToast } from './use-discord-invite-toast'
import { useInteractiveGuide } from './use-interactive-guide'
import WhatAmIInstallingCard from './WhatAmIInstallingCard.vue'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const { hubOpen, closeHub, startGuide } = useInteractiveGuide()
useDiscordInviteToast()

const modal = ref<InstanceType<typeof NewModal>>()
const showCheatsheet = ref(false)

const orientationGuide = computed(() =>
	GUIDE_DEFINITIONS.find((guide) => guide.category === 'orientation'),
)

const topicGuides = computed(() => GUIDE_DEFINITIONS.filter((guide) => guide.category === 'topic'))

const modalHeader = computed(() =>
	formatMessage(showCheatsheet.value ? guideMessages.cheatsheetTitle : guideMessages.hubHeader),
)

function iconForGuide(id: GuideId) {
	switch (id) {
		case 'first-screen':
			return CompassIcon
		case 'modpack':
			return BoxesIcon
		case 'first-mod':
			return BoxIcon
		case 'after-launch':
			return WrenchIcon
	}
}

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
		<WhatAmIInstallingCard v-if="showCheatsheet" @back="showCheatsheet = false" />

		<div v-else class="flex w-full flex-col gap-4">
			<p class="m-0 text-sm leading-6 text-primary">
				{{ formatMessage(guideMessages.hubInstanceExplainerBody) }}
			</p>

			<BigOptionButton
				v-if="orientationGuide"
				selected
				:icon="iconForGuide(orientationGuide.id)"
				:title="formatMessage(orientationGuide.title)"
				:description="formatMessage(orientationGuide.description)"
				@click="startGuide(orientationGuide.id)"
			/>

			<div class="flex flex-col gap-3">
				<span class="font-semibold text-contrast">
					{{ formatMessage(guideMessages.hubRoutesHeading) }}
				</span>
				<div class="flex flex-col gap-3">
					<BigOptionButton
						v-for="guide in topicGuides"
						:key="guide.id"
						:icon="iconForGuide(guide.id)"
						:title="formatMessage(guide.title)"
						:description="formatMessage(guide.description)"
						@click="startGuide(guide.id)"
					/>
					<BigOptionButton
						:icon="LayersIcon"
						:title="formatMessage(guideMessages.cheatsheetTitle)"
						:description="formatMessage(guideMessages.cheatsheetSubtitle)"
						@click="showCheatsheet = true"
					/>
				</div>
			</div>
			<div class="flex border-0 border-t border-solid border-surface-4 pt-3">
				<Button
					type="quiet"
					size="sm"
					@click="openExternalUrl(NOCTRINTH_DISCORD_URL).catch(handleError)"
				>
					<DiscordIcon aria-hidden="true" />
					{{ formatMessage(guideMessages.discordCommunity) }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>
