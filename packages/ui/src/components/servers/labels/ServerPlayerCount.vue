<template>
	<div class="flex gap-1 text-sm font-medium">
		<!-- indicator icon -->

		{{ currentPlayers }} / {{ maxPlayers }} {{ formatMessage(hostingMessages.players) }}
	</div>
</template>

<script setup lang="ts">
import { hostingMessages } from '#ui/composables/hosting-messages'
import { useVIntl } from '#ui/composables/i18n'

interface ServerPlayerCountProps {
	currentPlayers: number
	maxPlayers: number
	online: boolean
}

const { formatMessage } = useVIntl()

defineProps<ServerPlayerCountProps>()
</script>
