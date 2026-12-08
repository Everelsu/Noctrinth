<script setup lang="ts">
import {
	BoxesIcon,
	BoxIcon,
	ChevronLeftIcon,
	ImageIcon,
	LayersIcon,
	SparklesIcon,
} from '@modrinth/assets'
import { Button, useVIntl } from '@modrinth/ui'

import { guideMessages } from './guide-messages'

const emit = defineEmits<{
	back: []
}>()

const { formatMessage } = useVIntl()

const items = [
	{
		id: 'modpack',
		icon: BoxesIcon,
		name: guideMessages.cheatsheetModpackName,
		desc: guideMessages.cheatsheetModpackDesc,
	},
	{
		id: 'mod',
		icon: BoxIcon,
		name: guideMessages.cheatsheetModName,
		desc: guideMessages.cheatsheetModDesc,
	},
	{
		id: 'resourcepack',
		icon: ImageIcon,
		name: guideMessages.cheatsheetResourcepackName,
		desc: guideMessages.cheatsheetResourcepackDesc,
	},
	{
		id: 'shader',
		icon: SparklesIcon,
		name: guideMessages.cheatsheetShaderName,
		desc: guideMessages.cheatsheetShaderDesc,
	},
	{
		id: 'datapack',
		icon: LayersIcon,
		name: guideMessages.cheatsheetDatapackName,
		desc: guideMessages.cheatsheetDatapackDesc,
	},
]
</script>

<template>
	<div class="flex w-full flex-col gap-3">
		<div
			v-for="item in items"
			:key="item.id"
			class="flex items-start gap-3 rounded-[20px] bg-surface-4 p-3 shadow-[inset_0_0_0_1px_var(--surface-5),0_1px_1px_rgba(0,0,0,0.12)]"
		>
			<div
				class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-solid border-surface-5"
			>
				<component
					:is="item.icon"
					class="size-6 text-secondary"
					stroke-width="1.5"
					aria-hidden="true"
				/>
			</div>
			<div class="flex min-w-0 flex-1 flex-col gap-0.5">
				<span class="text-base font-semibold text-contrast">{{ formatMessage(item.name) }}</span>
				<span class="text-sm leading-5 text-primary">{{ formatMessage(item.desc) }}</span>
			</div>
		</div>
		<div class="flex justify-start pt-1">
			<Button size="md" @click="emit('back')">
				<ChevronLeftIcon />
				{{ formatMessage(guideMessages.overlayBack) }}
			</Button>
		</div>
	</div>
</template>
