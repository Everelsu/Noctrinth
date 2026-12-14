<script setup lang="ts">
import { IssuesIcon } from '@modrinth/assets'

import IntlFormatted from '#ui/components/base/IntlFormatted.vue'
import { hostingMessages } from '#ui/composables/hosting-messages'

import AutoLink from '../../base/AutoLink.vue'

defineProps<{
	backupLink: string
}>()
</script>
<template>
	<div
		class="card-surface flex gap-3 border-2 border-orange bg-bg-orange px-4 py-3 font-medium text-contrast"
	>
		<IssuesIcon class="mt-1 h-5 w-5 shrink-0 text-orange" />
		<span class="leading-normal">
			<IntlFormatted :message-id="hostingMessages.backupWarning"
				><template #backup="{ children }"
					><AutoLink
						:to="backupLink"
						class="font-semibold text-orange hover:underline active:brightness-125"
						><component :is="() => children" /></AutoLink></template
			></IntlFormatted>
		</span>
	</div>
</template>
