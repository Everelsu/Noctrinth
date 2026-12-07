<script setup lang="ts">
import { CompassIcon, XIcon } from '@modrinth/assets'
import { Button, IconButton, useVIntl } from '@modrinth/ui'

import NoctrinthMark from '@/assets/noctrinth-icon.svg?component'

import { guideMessages } from './guide-messages'

const emit = defineEmits<{
	accept: []
	dismiss: []
}>()

const { formatMessage } = useVIntl()
</script>

<template>
	<div
		class="flex w-full flex-col gap-3 overflow-hidden rounded-2xl border border-solid border-surface-5 bg-bg-raised p-4 shadow-xl"
	>
		<div class="flex w-full flex-col gap-2">
			<div class="flex items-center justify-between gap-2.5">
				<div class="flex min-w-0 flex-1 items-center gap-2">
					<NoctrinthMark class="size-5 shrink-0 text-brand" aria-hidden="true" />
					<span class="text-base font-semibold leading-snug text-contrast">
						{{ formatMessage(guideMessages.promptTitle) }}
					</span>
				</div>
				<IconButton
					type="quiet"
					size="sm"
					class="-m-1.5 -mx-2 shrink-0"
					:label="formatMessage(guideMessages.overlayClose)"
					@click="emit('dismiss')"
				>
					<XIcon />
				</IconButton>
			</div>
			<p class="m-0 text-sm leading-snug text-primary">
				{{ formatMessage(guideMessages.promptBody) }}
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button type="colored" color="brand" class="flex-1" @click="emit('accept')">
				<CompassIcon />
				{{ formatMessage(guideMessages.promptAccept) }}
			</Button>
			<Button @click="emit('dismiss')">
				{{ formatMessage(guideMessages.promptDismiss) }}
			</Button>
		</div>
	</div>
</template>
