<script setup lang="ts">
import { ArrowLeftIcon, ChevronRightIcon, LogInIcon, SpinnerIcon, UserIcon } from '@modrinth/assets'
import { Admonition, Button, defineMessages, Input, NewModal, useVIntl } from '@modrinth/ui'
import { computed, nextTick, ref } from 'vue'

import draslLogo from '@/assets/drasl.png'
import {
	cancelYggdrasilLogin,
	inspectYggdrasilServer,
	selectYggdrasilProfile,
	signInToYggdrasil,
	type YggdrasilProfile,
	type YggdrasilServer,
} from '@/platform/app-lib/yggdrasil/commands'

const DRASL_ORIGIN = 'https://drasl.unmojang.org'

const messages = defineMessages({
	title: { id: 'app.yggdrasil.title', defaultMessage: 'Sign in to a Yggdrasil server' },
	address: { id: 'app.yggdrasil.address', defaultMessage: 'Server address' },
	addressHint: {
		id: 'app.yggdrasil.address-hint',
		defaultMessage: 'Enter the server website or its authlib-injector URL.',
	},
	continue: { id: 'app.yggdrasil.continue', defaultMessage: 'Find server' },
	back: { id: 'app.yggdrasil.back', defaultMessage: 'Back' },
	username: { id: 'app.yggdrasil.username', defaultMessage: 'Username or email' },
	password: { id: 'app.yggdrasil.password', defaultMessage: 'Password or login token' },
	signIn: { id: 'app.yggdrasil.sign-in', defaultMessage: 'Sign in' },
	chooseProfile: {
		id: 'app.yggdrasil.choose-profile',
		defaultMessage: 'Choose a Minecraft profile',
	},
	inspectError: {
		id: 'app.yggdrasil.inspect-error',
		defaultMessage: 'Could not detect the Yggdrasil server.',
	},
	signInError: {
		id: 'app.yggdrasil.sign-in-error',
		defaultMessage: 'Could not sign in to this server.',
	},
})

const emit = defineEmits<{ 'logged-in': [] }>()
const { formatMessage } = useVIntl()
const modal = ref<InstanceType<typeof NewModal>>()
const addressInput = ref<InstanceType<typeof Input>>()
const usernameInput = ref<InstanceType<typeof Input>>()
const profiles = ref<HTMLElement>()
const address = ref('')
const username = ref('')
const password = ref('')
const server = ref<YggdrasilServer>()
const profileSelection = ref<{ requestId: string; profiles: YggdrasilProfile[] }>()
const busy = ref(false)
const error = ref('')
const errorDetails = ref('')
const isOfficialDrasl = computed(
	() => server.value && new URL(server.value.api_root).origin === DRASL_ORIGIN,
)
const canSubmit = computed(
	() =>
		!busy.value &&
		(server.value
			? Boolean(username.value.trim() && password.value)
			: Boolean(address.value.trim())),
)

function reset() {
	if (profileSelection.value) {
		void cancelYggdrasilLogin(profileSelection.value.requestId).catch(() => undefined)
	}
	profileSelection.value = undefined
	server.value = undefined
	address.value = ''
	username.value = ''
	password.value = ''
	error.value = ''
	errorDetails.value = ''
}

function show() {
	reset()
	modal.value?.show()
}

function errorText(cause: unknown) {
	return cause && typeof cause === 'object' && 'message' in cause ? String(cause.message) : ''
}

async function submit() {
	if (!canSubmit.value) return
	busy.value = true
	error.value = ''
	errorDetails.value = ''
	try {
		if (!server.value) {
			server.value = await inspectYggdrasilServer(address.value.trim())
			busy.value = false
			await nextTick()
			usernameInput.value?.focus()
			return
		}
		const result = await signInToYggdrasil(
			server.value.api_root,
			username.value.trim(),
			password.value,
		)
		password.value = ''
		if (result.status === 'select_profile') {
			profileSelection.value = { requestId: result.request_id, profiles: result.profiles }
			busy.value = false
			await nextTick()
			profiles.value?.querySelector('button')?.focus()
		} else {
			await finish()
		}
	} catch (cause) {
		error.value = formatMessage(server.value ? messages.signInError : messages.inspectError)
		errorDetails.value = errorText(cause)
	} finally {
		busy.value = false
	}
}

function chooseDrasl() {
	if (busy.value) return
	address.value = DRASL_ORIGIN
	void submit()
}

async function chooseProfile(profile: YggdrasilProfile) {
	if (busy.value || !profileSelection.value) return
	busy.value = true
	try {
		await selectYggdrasilProfile(profileSelection.value.requestId, profile.id)
		profileSelection.value = undefined
		await finish()
	} catch (cause) {
		profileSelection.value = undefined
		error.value = formatMessage(messages.signInError)
		errorDetails.value = errorText(cause)
	} finally {
		busy.value = false
	}
}

async function finish() {
	busy.value = false
	await nextTick()
	modal.value?.hide()
	emit('logged-in')
}

function back() {
	const previousAddress = address.value
	reset()
	address.value = previousAddress
	void nextTick(() => addressInput.value?.focus())
}

defineExpose({ show })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.title)"
		width="100%"
		max-width="480px"
		scrollable
		:disable-close="busy"
		@hide="reset"
	>
		<form id="yggdrasil-login" class="flex min-w-0 flex-col gap-4" @submit.prevent="submit">
			<div v-if="!server" class="flex flex-col gap-2">
				<Button
					native-type="button"
					class="justify-start self-start"
					:disabled="busy"
					@click="chooseDrasl"
				>
					<img :src="draslLogo" alt="" class="size-5 rounded" />
					Drasl
				</Button>
				<label for="yggdrasil-address" class="font-semibold text-contrast">{{
					formatMessage(messages.address)
				}}</label>
				<Input
					id="yggdrasil-address"
					ref="addressInput"
					v-model="address"
					placeholder="https://example.org/authlib-injector"
					aria-describedby="yggdrasil-address-hint"
					:readonly="busy"
				/>
				<p id="yggdrasil-address-hint" class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.addressHint) }}
				</p>
			</div>
			<template v-else>
				<div class="flex min-w-0 items-center gap-3 rounded-xl bg-surface-3 px-3 py-2">
					<img v-if="isOfficialDrasl" :src="draslLogo" alt="" class="size-8 shrink-0 rounded-md" />
					<div class="flex min-w-0 flex-col gap-1">
						<span class="break-words font-semibold text-contrast">{{ server.name }}</span>
						<span class="break-all text-sm text-secondary">{{ server.api_root }}</span>
					</div>
				</div>
				<div v-if="profileSelection" ref="profiles" class="flex flex-col gap-2">
					<h3 class="m-0 text-base font-semibold text-contrast">
						{{ formatMessage(messages.chooseProfile) }}
					</h3>
					<Button
						v-for="profile in profileSelection.profiles"
						:key="profile.id"
						native-type="button"
						class="justify-start"
						:disabled="busy"
						@click="chooseProfile(profile)"
					>
						<UserIcon aria-hidden="true" /> {{ profile.name }}
					</Button>
				</div>
				<div v-else class="flex flex-col gap-2">
					<label for="yggdrasil-username" class="font-semibold text-contrast">{{
						formatMessage(messages.username)
					}}</label>
					<Input
						id="yggdrasil-username"
						ref="usernameInput"
						v-model="username"
						autocomplete="username"
						:readonly="busy"
					/>
					<label for="yggdrasil-password" class="mt-2 font-semibold text-contrast">{{
						formatMessage(messages.password)
					}}</label>
					<Input
						id="yggdrasil-password"
						v-model="password"
						type="password"
						autocomplete="current-password"
						:readonly="busy"
					/>
				</div>
			</template>
			<Admonition v-if="error" type="critical" :header="error">
				<span v-if="errorDetails" class="break-words">{{ errorDetails }}</span>
			</Admonition>
		</form>
		<template #actions>
			<div class="flex flex-wrap justify-end gap-2">
				<Button v-if="server" type="outlined" :disabled="busy" @click="back">
					<ArrowLeftIcon aria-hidden="true" /> {{ formatMessage(messages.back) }}
				</Button>
				<Button
					v-if="!profileSelection"
					type="colored"
					color="brand"
					native-type="submit"
					form="yggdrasil-login"
					:disabled="!canSubmit"
				>
					<SpinnerIcon v-if="busy" class="animate-spin" aria-hidden="true" />
					<LogInIcon v-else-if="server" aria-hidden="true" />
					<ChevronRightIcon v-else aria-hidden="true" />
					{{ formatMessage(server ? messages.signIn : messages.continue) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
