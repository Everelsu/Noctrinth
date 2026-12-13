<script setup lang="ts">
import { hostingMessages } from '#ui/composables/hosting-messages'
import IntlFormatted from '#ui/components/base/IntlFormatted.vue'
import { useVIntl } from '#ui/composables/i18n'

import { ModrinthIcon, RightArrowIcon, XIcon } from '@modrinth/assets'

import { ButtonLink, IconButton } from '#ui/components/base/buttons'

const { formatMessage } = useVIntl()

const emit = defineEmits<{
	(e: 'close'): void
}>()

withDefaults(
	defineProps<{
		link: string
		closable?: boolean
	}>(),
	{
		closable: true,
	},
)
</script>
<template>
	<div
		class="card-surface brand-gradient-bg bg-bg relative p-4 border-brand grid grid-cols-[1fr_auto] overflow-hidden"
	>
		<ModrinthIcon
			class="absolute -top-12 -right-12 size-48 text-brand-highlight opacity-25"
			fill="none"
			stroke="var(--color-brand)"
			stroke-width="4"
		/>
		<div class="flex flex-col gap-2">
			<span class="text-lg leading-tight font-extrabold text-contrast"
				><IntlFormatted :message-id="hostingMessages.promo"
					><template #friends="{ children }"
						><br /><span class="text-brand"
							><component :is="() => children" /></span></template></IntlFormatted
			></span>
			<span class="text-sm font-medium">{{ formatMessage(hostingMessages.promoDesc) }}</span>
		</div>
		<div class="flex flex-col items-end justify-end z-10">
			<ButtonLink type="colored" color="brand" :to="link">
				{{ formatMessage(hostingMessages.plans) }} <RightArrowIcon />
			</ButtonLink>
		</div>
		<div class="absolute top-2 right-2 z-10">
			<IconButton
				v-if="closable"
				v-tooltip="`Don't show again`"
				class="!size-6"
				size="xs"
				:label="`Don't show again`"
				@click="emit('close')"
			>
				<XIcon aria-hidden="true" />
			</IconButton>
		</div>
	</div>
</template>
<style scoped>
.brand-gradient-bg {
	background-image: linear-gradient(
		to top right,
		var(--color-brand-highlight) -80%,
		var(--color-bg)
	);
	--color-button-bg: var(--brand-gradient-button);
}
</style>
