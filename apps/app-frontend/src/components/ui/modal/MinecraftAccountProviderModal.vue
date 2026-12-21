<script setup lang="ts">
import { MicrosoftColorIcon, ServerIcon, UserIcon } from '@modrinth/assets'
import { Button, defineMessages, NewModal, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'

import YggdrasilLoginModal from '@/features/minecraft-accounts/yggdrasil-login-modal.vue'

import OfflineAccountModal from './OfflineAccountModal.vue'

const emit = defineEmits<{
	microsoft: []
	ely: []
	'account-added': []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'app.account-provider.header',
		defaultMessage: 'Add an account',
	},
	description: {
		id: 'app.account-provider.description',
		defaultMessage: 'Which account do you play with?',
	},
	microsoft: {
		id: 'app.account-provider.microsoft',
		defaultMessage: 'Microsoft account',
	},
	microsoftHint: {
		id: 'app.account-provider.microsoft-hint',
		defaultMessage: 'A Minecraft account bought from Mojang.',
	},
	ely: {
		id: 'app.account-provider.ely',
		defaultMessage: 'Ely.by account',
	},
	yggdrasil: {
		id: 'app.account-provider.yggdrasil',
		defaultMessage: 'Custom Yggdrasil server',
	},
	yggdrasilHint: {
		id: 'app.account-provider.yggdrasil-hint',
		defaultMessage: 'Use an account from Drasl or another compatible server.',
	},
	offline: {
		id: 'app.account-provider.offline',
		defaultMessage: 'Offline account',
	},
	offlineHint: {
		id: 'app.account-provider.offline-hint',
		defaultMessage: 'Just a name. Singleplayer and servers in offline mode.',
	},
	elyHint: {
		id: 'app.account-provider.ely-hint',
		defaultMessage: 'Plays on servers that accept Ely.by.',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()
const yggdrasilLoginModal = ref<InstanceType<typeof YggdrasilLoginModal>>()
const offlineAccountModal = ref<InstanceType<typeof OfflineAccountModal>>()

function choose(provider: 'microsoft' | 'ely' | 'yggdrasil' | 'offline'): void {
	if (!modal.value?.hide()) return
	if (provider === 'yggdrasil') yggdrasilLoginModal.value?.show()
	else if (provider === 'offline') offlineAccountModal.value?.show()
	else emit(provider)
}

defineExpose({
	show: () => modal.value?.show(),
	hide: () => modal.value?.hide(),
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		max-width="480px"
		width="100%"
		scrollable
	>
		<div class="flex w-full flex-col gap-4">
			<p class="m-0 text-base leading-6 text-primary">
				{{ formatMessage(messages.description) }}
			</p>
			<div class="flex flex-col gap-2">
				<Button
					data-guide="account-provider-microsoft"
					type="colored"
					color="brand"
					size="lg"
					class="!h-auto min-w-0 !justify-start !whitespace-normal !px-4 !py-3 !text-left"
					native-type="button"
					@click="choose('microsoft')"
				>
					<span class="provider-mark bg-white"><MicrosoftColorIcon aria-hidden="true" /></span>
					<span class="min-w-0 flex-1 break-words">
						<span class="block font-semibold leading-5">{{
							formatMessage(messages.microsoft)
						}}</span>
						<span class="block text-sm font-normal leading-5 opacity-80">
							{{ formatMessage(messages.microsoftHint) }}
						</span>
					</span>
				</Button>
				<Button
					data-guide="account-provider-ely"
					size="lg"
					class="!h-auto min-w-0 !justify-start !whitespace-normal !px-4 !py-3 !text-left"
					native-type="button"
					@click="choose('ely')"
				>
					<span class="provider-mark ely-mark" aria-hidden="true">E</span>
					<span class="min-w-0 flex-1 break-words">
						<span class="block font-semibold leading-5">{{ formatMessage(messages.ely) }}</span>
						<span class="block text-sm font-normal leading-5 text-secondary">
							{{ formatMessage(messages.elyHint) }}
						</span>
					</span>
				</Button>
				<Button
					data-guide="account-provider-yggdrasil"
					size="lg"
					class="!h-auto min-w-0 !justify-start !whitespace-normal !px-4 !py-3 !text-left"
					native-type="button"
					@click="choose('yggdrasil')"
				>
					<span
						class="provider-mark border border-solid border-surface-5 bg-surface-3 text-contrast"
					>
						<ServerIcon aria-hidden="true" />
					</span>
					<span class="min-w-0 flex-1 break-words">
						<span class="block font-semibold leading-5">{{
							formatMessage(messages.yggdrasil)
						}}</span>
						<span class="block text-sm font-normal leading-5 text-secondary">
							{{ formatMessage(messages.yggdrasilHint) }}
						</span>
					</span>
				</Button>
				<Button
					data-guide="account-provider-offline"
					size="lg"
					class="!h-auto min-w-0 !justify-start !whitespace-normal !px-4 !py-3 !text-left"
					native-type="button"
					@click="choose('offline')"
				>
					<span
						class="provider-mark border border-solid border-surface-5 bg-surface-3 text-contrast"
					>
						<UserIcon aria-hidden="true" />
					</span>
					<span class="min-w-0 flex-1 break-words">
						<span class="block font-semibold leading-5">{{ formatMessage(messages.offline) }}</span>
						<span class="block text-sm font-normal leading-5 text-secondary">
							{{ formatMessage(messages.offlineHint) }}
						</span>
					</span>
				</Button>
			</div>
		</div>
	</NewModal>
	<YggdrasilLoginModal ref="yggdrasilLoginModal" @logged-in="emit('account-added')" />
	<OfflineAccountModal ref="offlineAccountModal" @added="emit('account-added')" />
</template>

<style scoped>
.provider-mark {
	display: flex;
	flex: none;
	align-items: center;
	justify-content: center;
	width: 2rem;
	height: 2rem;
	border-radius: 0.5rem;

	svg {
		width: 1.25rem;
		height: 1.25rem;
	}
}

/* Ely.by's own green, as its mark wears it. */
.ely-mark {
	background: #207e5c;
	color: #fff;
	font-weight: 800;
	font-size: 1.1rem;
}
</style>
