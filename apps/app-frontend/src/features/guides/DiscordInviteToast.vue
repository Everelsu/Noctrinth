<script setup lang="ts">
import { DiscordIcon, XIcon } from '@modrinth/assets'
import { Button, defineMessages, IconButton, useVIntl } from '@modrinth/ui'

const emit = defineEmits<{
	join: []
	decline: []
	dismiss: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: {
		id: 'app.discord-invite.title',
		defaultMessage: 'Join our Discord server',
	},
	body: {
		id: 'app.discord-invite.body',
		defaultMessage:
			'Update news, help with crashes, and chat with other players. If you change your mind later, the link is in Settings under Plugins.',
	},
	join: {
		id: 'app.discord-invite.join',
		defaultMessage: 'Join Discord',
	},
	decline: {
		id: 'app.discord-invite.decline',
		defaultMessage: 'No thanks',
	},
	close: {
		id: 'app.discord-invite.close',
		defaultMessage: 'Close',
	},
})
</script>

<template>
	<div
		class="flex w-full flex-col gap-3 overflow-hidden rounded-2xl border border-solid border-surface-5 bg-bg-raised p-4 shadow-xl"
	>
		<div class="flex w-full flex-col gap-2">
			<div class="flex items-center justify-between gap-2.5">
				<div class="flex min-w-0 flex-1 items-center gap-2">
					<DiscordIcon class="size-5 shrink-0 text-brand" aria-hidden="true" />
					<span class="text-base font-semibold leading-snug text-contrast">
						{{ formatMessage(messages.title) }}
					</span>
				</div>
				<IconButton
					type="quiet"
					size="sm"
					class="-m-1.5 -mx-2 shrink-0"
					:label="formatMessage(messages.close)"
					@click="emit('dismiss')"
				>
					<XIcon />
				</IconButton>
			</div>
			<p class="m-0 text-sm leading-snug text-primary">
				{{ formatMessage(messages.body) }}
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button type="colored" color="brand" class="flex-1" @click="emit('join')">
				<DiscordIcon aria-hidden="true" />
				{{ formatMessage(messages.join) }}
			</Button>
			<Button @click="emit('decline')">
				{{ formatMessage(messages.decline) }}
			</Button>
		</div>
	</div>
</template>
