<script setup lang="ts">
import {
	CheckIcon,
	ChevronDownIcon,
	DiscordIcon,
	EyeOffIcon,
	RotateCounterClockwiseIcon,
	TagCategoryGamepad2Icon,
} from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	Input,
	NewModal,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, ref, useId, useTemplateRef, watch } from 'vue'

import NoctrinthIcon from '@/assets/noctrinth-icon.svg?component'
import { DEFAULT_DISCORD_RPC_CONFIG, type DiscordRpcConfig } from '@/helpers/settings'

import DiscordTemplateField from './DiscordTemplateField.vue'

const config = defineModel<DiscordRpcConfig>('config', { required: true })
const enabled = defineModel<boolean>('enabled', { required: true })
const props = defineProps<{ saveStatus: 'idle' | 'saving' | 'saved' | 'error' }>()
const { formatMessage } = useVIntl()
const uid = useId()
const modes = ['playing', 'idle'] as const
const mode = ref<(typeof modes)[number]>('playing')
const sample = {
	'{instance}': 'Create Skyblock',
	'{version}': '1.21.4',
	'{loader}': 'Fabric',
	'{loader_version}': '0.16.10',
	'{account}': 'Steve',
}
const variables = Object.entries(sample)
const messages = defineMessages({
	discordRichPresenceTitle: {
		id: 'app.settings.privacy.discord-rich-presence.title',
		defaultMessage: 'Discord Rich Presence',
	},
	discordEditorPreview: {
		id: 'app.settings.privacy.discord-rich-presence.editor.preview',
		defaultMessage: 'Activity preview',
	},
	discordEditorPreviewPlaying: {
		id: 'app.settings.privacy.discord-rich-presence.editor.preview-playing',
		defaultMessage: 'In game',
	},
	discordEditorPreviewIdle: {
		id: 'app.settings.privacy.discord-rich-presence.editor.preview-idle',
		defaultMessage: 'In launcher',
	},
	discordEditorPreviewHidden: {
		id: 'app.settings.privacy.discord-rich-presence.editor.preview-hidden',
		defaultMessage: 'Activity hidden while idling',
	},
	discordEditorPreviewElapsed: {
		id: 'app.settings.privacy.discord-rich-presence.editor.preview-elapsed',
		defaultMessage: '{time} elapsed',
	},
	discordEditorShowWhenIdle: {
		id: 'app.settings.privacy.discord-rich-presence.editor.show-when-idle',
		defaultMessage: 'Launcher activity',
	},
	discordEditorDetailsLabel: {
		id: 'app.settings.privacy.discord-rich-presence.editor.details-label',
		defaultMessage: 'Top line',
	},
	discordEditorStateLabel: {
		id: 'app.settings.privacy.discord-rich-presence.editor.state-label',
		defaultMessage: 'Bottom line',
	},
	discordEditorVariablesHint: {
		id: 'app.settings.privacy.discord-rich-presence.editor.variables-hint',
		defaultMessage: 'Insert variable',
	},
	discordEditorTooltipLabel: {
		id: 'app.settings.privacy.discord-rich-presence.editor.tooltip-label',
		defaultMessage: 'Icon hover text',
	},
	discordEditorButtonSection: {
		id: 'app.settings.privacy.discord-rich-presence.editor.button-section',
		defaultMessage: 'Link button',
	},
	discordEditorButtonLabel: {
		id: 'app.settings.privacy.discord-rich-presence.editor.button-label',
		defaultMessage: 'Button label',
	},
	discordEditorButtonUrl: {
		id: 'app.settings.privacy.discord-rich-presence.editor.button-url',
		defaultMessage: 'Button URL',
	},
	discordEditorButtonUrlInvalid: {
		id: 'app.settings.privacy.discord-rich-presence.editor.button-url-invalid',
		defaultMessage: 'Enter a valid http:// or https:// URL.',
	},
	discordEditorReset: {
		id: 'app.settings.privacy.discord-rich-presence.editor.reset',
		defaultMessage: 'Reset to defaults',
	},
	disabled: {
		id: 'app.settings.privacy.discord-rich-presence.editor.disabled',
		defaultMessage: 'Turn on Rich Presence to edit your activity.',
	},
	playingTitle: {
		id: 'app.settings.privacy.discord-rich-presence.editor.playing-title',
		defaultMessage: 'Playing',
	},
	advancedGroup: {
		id: 'app.settings.privacy.discord-rich-presence.editor.advanced-group',
		defaultMessage: 'Advanced',
	},
	minLength: {
		id: 'app.settings.privacy.discord-rich-presence.editor.min-length',
		defaultMessage: 'Use at least 2 characters.',
	},
	clearField: {
		id: 'app.settings.privacy.discord-rich-presence.editor.clear-field',
		defaultMessage: 'Clear field',
	},
	variableExample: {
		id: 'app.settings.privacy.discord-rich-presence.editor.variable-example',
		defaultMessage: '{token} → {value}',
	},
	saving: {
		id: 'app.settings.privacy.discord-rich-presence.editor.saving',
		defaultMessage: 'Saving…',
	},
	saved: {
		id: 'app.settings.privacy.discord-rich-presence.editor.saved',
		defaultMessage: 'Saved',
	},
	saveError: {
		id: 'app.settings.privacy.discord-rich-presence.editor.save-error',
		defaultMessage: 'Could not save',
	},
	resetConfirmation: {
		id: 'app.settings.privacy.discord-rich-presence.editor.reset-confirmation',
		defaultMessage: 'Restore the default text, display options and link?',
	},
})

const playing = computed(() => mode.value === 'playing')
const hidden = computed(() => !playing.value && !config.value.show_when_idle)
const detailsField = computed(() => (playing.value ? 'playing_details' : 'idle_details'))
const stateField = computed(() => (playing.value ? 'playing_state' : 'idle_state'))
const detailsTooShort = computed(() => [...config.value[detailsField.value].trim()].length === 1)
const stateTooShort = computed(() => [...config.value[stateField.value].trim()].length === 1)
const previewDetails = computed(() => previewText(config.value[detailsField.value]))
const previewState = computed(() => previewText(config.value[stateField.value]))
const tooltip = computed(() => previewText(config.value.large_image_text) || 'Noctrinth')
const activeField = ref<'top' | 'bottom' | 'tooltip'>('top')
const topField = useTemplateRef('topField')
const bottomField = useTemplateRef('bottomField')
const tooltipField = useTemplateRef('tooltipField')
const resetModal = useTemplateRef<InstanceType<typeof NewModal>>('resetModal')
const isDefault = computed(() =>
	(Object.keys(DEFAULT_DISCORD_RPC_CONFIG) as (keyof DiscordRpcConfig)[]).every(
		(key) => config.value[key] === DEFAULT_DISCORD_RPC_CONFIG[key],
	),
)
const buttonUrl = computed(() => config.value.button_url.trim())
const buttonUrlInvalid = computed(() => {
	if (!buttonUrl.value) return false
	if (
		!/^https?:\/\//.test(buttonUrl.value) ||
		new TextEncoder().encode(buttonUrl.value).length > 512
	) {
		return true
	}
	try {
		return !new URL(buttonUrl.value).hostname
	} catch {
		return true
	}
})
const previewButton = computed(() => {
	const label = config.value.button_label.trim()
	return label && [...label].length <= 32 && buttonUrl.value && !buttonUrlInvalid.value ? label : ''
})
const hasAdvancedOptions = computed(
	() =>
		config.value.large_image_text !== DEFAULT_DISCORD_RPC_CONFIG.large_image_text ||
		Boolean(config.value.button_label.trim() || buttonUrl.value),
)
const advancedOpen = ref(hasAdvancedOptions.value)
watch(hasAdvancedOptions, (hasOptions) => {
	if (hasOptions) advancedOpen.value = true
})

const elapsed = ref(0)
const startedAt = Date.now()
watch(
	() => enabled.value && !hidden.value,
	(running, _, onCleanup) => {
		if (!running) return
		const tick = () => {
			elapsed.value = Math.floor((Date.now() - startedAt) / 1000)
		}
		tick()
		const interval = setInterval(tick, 1000)
		onCleanup(() => clearInterval(interval))
	},
	{ immediate: true },
)
const time = computed(() => {
	const hours = Math.floor(elapsed.value / 3600)
	const minutes = Math.floor((elapsed.value % 3600) / 60)
	const seconds = String(elapsed.value % 60).padStart(2, '0')
	return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${seconds}` : `${minutes}:${seconds}`
})
const saveLabel = computed(() => {
	switch (props.saveStatus) {
		case 'saving':
			return formatMessage(messages.saving)
		case 'saved':
			return formatMessage(messages.saved)
		case 'error':
			return formatMessage(messages.saveError)
		default:
			return ''
	}
})

function previewText(text: string) {
	if (playing.value) {
		for (const [token, value] of variables) text = text.replaceAll(token, value)
		text = text.replace(/\s+/g, ' ')
	}
	const characters = [...text.trim()]
	return characters.length < 2 ? '' : characters.slice(0, 128).join('')
}

function setMode(nextMode: (typeof modes)[number]) {
	if (mode.value === nextMode) return
	mode.value = nextMode
	activeField.value = 'top'
}

async function handleTabKey(event: KeyboardEvent) {
	let nextMode: (typeof modes)[number]
	switch (event.key) {
		case 'Home':
			nextMode = 'playing'
			break
		case 'End':
			nextMode = 'idle'
			break
		case 'ArrowLeft':
		case 'ArrowRight':
			nextMode = playing.value ? 'idle' : 'playing'
			break
		default:
			return
	}
	event.preventDefault()
	setMode(nextMode)
	await nextTick()
	document.getElementById(`${uid}-tab-${nextMode}`)?.focus()
}

function insertVariable(token: string) {
	const field = {
		top: topField.value,
		bottom: bottomField.value,
		tooltip: advancedOpen.value ? tooltipField.value : topField.value,
	}[activeField.value]
	void field?.insert(token)
}

function reset() {
	config.value = { ...DEFAULT_DISCORD_RPC_CONFIG }
	advancedOpen.value = false
	resetModal.value?.hide()
}
</script>

<template>
	<section class="discord-settings" :aria-labelledby="`${uid}-title`">
		<div class="flex items-center gap-3">
			<DiscordIcon class="size-6 shrink-0 text-contrast" aria-hidden="true" />
			<h2 :id="`${uid}-title`" class="m-0 min-w-0 flex-1 text-xl font-semibold text-contrast">
				{{ formatMessage(messages.discordRichPresenceTitle) }}
			</h2>
			<Toggle id="disable-discord-rpc" v-model="enabled" :aria-labelledby="`${uid}-title`" />
		</div>

		<p v-if="!enabled" role="status" class="mb-0 mt-2 text-sm text-secondary">
			{{ formatMessage(messages.disabled) }}
		</p>

		<div class="discord-body mt-4" :inert="!enabled" :class="{ 'opacity-50': !enabled }">
			<div class="discord-preview-area min-w-0">
				<div
					role="tablist"
					:aria-label="formatMessage(messages.discordEditorPreview)"
					class="mb-2 grid grid-cols-2 gap-1 rounded-xl bg-surface-3 p-1"
					@keydown="handleTabKey"
				>
					<Button
						v-for="item in modes"
						:id="`${uid}-tab-${item}`"
						:key="item"
						role="tab"
						size="sm"
						:type="mode === item ? 'base' : 'quiet'"
						:aria-selected="mode === item"
						:aria-controls="`${uid}-panel`"
						:tabindex="mode === item ? 0 : -1"
						class="min-w-0"
						@click="setMode(item)"
					>
						{{
							formatMessage(
								item === 'playing'
									? messages.discordEditorPreviewPlaying
									: messages.discordEditorPreviewIdle,
							)
						}}
					</Button>
				</div>

				<div
					class="rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4 text-contrast"
				>
					<template v-if="!hidden">
						<p class="m-0 mb-2 text-xs font-semibold text-contrast">
							{{ formatMessage(messages.playingTitle) }}
						</p>
						<div class="flex items-center gap-3">
							<div class="grid size-20 shrink-0 place-items-center text-brand" :title="tooltip">
								<NoctrinthIcon class="size-full" aria-hidden="true" />
							</div>
							<div class="min-w-0 flex-1 text-sm leading-snug">
								<strong class="block text-contrast">Noctrinth</strong>
								<div class="relative break-words">
									<Transition name="nm-swap">
										<span
											v-if="previewDetails"
											:key="previewDetails"
											class="block w-full text-contrast"
										>
											{{ previewDetails }}
										</span>
									</Transition>
								</div>
								<div class="relative break-words">
									<Transition name="nm-swap">
										<span
											v-if="previewState"
											:key="previewState"
											class="block w-full text-secondary"
										>
											{{ previewState }}
										</span>
									</Transition>
								</div>
								<div
									class="mt-1 flex items-center gap-1 text-xs tabular-nums text-green"
									:title="formatMessage(messages.discordEditorPreviewElapsed, { time })"
								>
									<TagCategoryGamepad2Icon class="size-3.5 shrink-0" aria-hidden="true" />
									<span>{{ time }}</span>
								</div>
								<Button
									v-if="previewButton"
									size="sm"
									aria-disabled="true"
									tabindex="-1"
									class="pointer-events-none mt-2 w-full !opacity-100"
								>
									<span class="min-w-0 break-words">{{ previewButton }}</span>
								</Button>
							</div>
						</div>
					</template>
					<div v-else class="flex min-h-16 items-center gap-3 text-secondary">
						<EyeOffIcon class="size-5 shrink-0" aria-hidden="true" />
						<p class="m-0 text-sm">{{ formatMessage(messages.discordEditorPreviewHidden) }}</p>
					</div>
				</div>
			</div>

			<div
				:id="`${uid}-panel`"
				role="tabpanel"
				:aria-labelledby="`${uid}-tab-${mode}`"
				class="flex min-w-0 flex-col gap-4"
				tabindex="0"
			>
				<div>
					<div class="discord-fields grid gap-4">
						<DiscordTemplateField
							:key="detailsField"
							ref="topField"
							v-model="config[detailsField]"
							:label="formatMessage(messages.discordEditorDetailsLabel)"
							:placeholder="DEFAULT_DISCORD_RPC_CONFIG[detailsField]"
							:clear-label="formatMessage(messages.clearField)"
							:described-by="detailsTooShort ? `${uid}-minimum` : undefined"
							@activate="activeField = 'top'"
						/>
						<DiscordTemplateField
							:key="stateField"
							ref="bottomField"
							v-model="config[stateField]"
							:label="formatMessage(messages.discordEditorStateLabel)"
							:placeholder="DEFAULT_DISCORD_RPC_CONFIG[stateField]"
							:clear-label="formatMessage(messages.clearField)"
							:described-by="stateTooShort ? `${uid}-minimum` : undefined"
							@activate="activeField = 'bottom'"
						/>
					</div>
					<p
						v-if="detailsTooShort || stateTooShort"
						:id="`${uid}-minimum`"
						class="mb-0 mt-2 text-sm text-secondary"
					>
						{{ formatMessage(messages.minLength) }}
					</p>
					<div
						v-if="playing"
						class="mt-3 flex flex-wrap items-center gap-1.5"
						role="group"
						:aria-label="formatMessage(messages.discordEditorVariablesHint)"
					>
						<Button
							v-for="[token, value] in variables"
							:key="token"
							v-tooltip="formatMessage(messages.variableExample, { token, value })"
							size="sm"
							class="!px-2 font-mono"
							@click="insertVariable(token)"
							@pointerdown.prevent
							>{{ token }}</Button
						>
					</div>
				</div>

				<div
					v-if="!playing"
					class="flex items-center justify-between gap-4 border-0 border-t border-solid border-divider pt-4"
				>
					<label
						:id="`${uid}-idle-label`"
						:for="`${uid}-idle`"
						class="text-lg font-semibold text-contrast"
					>
						{{ formatMessage(messages.discordEditorShowWhenIdle) }}
					</label>
					<Toggle
						:id="`${uid}-idle`"
						v-model="config.show_when_idle"
						:aria-labelledby="`${uid}-idle-label`"
					/>
				</div>

				<details
					:open="advancedOpen"
					class="discord-advanced"
					@toggle="advancedOpen = ($event.currentTarget as HTMLDetailsElement).open"
				>
					<summary
						class="flex cursor-pointer list-none items-center gap-2 rounded-lg text-lg font-semibold text-contrast"
					>
						<span class="flex-1">{{ formatMessage(messages.advancedGroup) }}</span>
						<span
							v-if="previewButton && !advancedOpen"
							class="max-w-[45%] truncate rounded-md bg-surface-4 px-2 py-1 text-sm font-medium text-secondary"
							:title="previewButton || undefined"
						>
							{{ previewButton }}
						</span>
						<ChevronDownIcon class="size-4 shrink-0 text-secondary" aria-hidden="true" />
					</summary>
					<div class="mt-3 flex flex-col gap-4">
						<DiscordTemplateField
							ref="tooltipField"
							v-model="config.large_image_text"
							:label="formatMessage(messages.discordEditorTooltipLabel)"
							:placeholder="DEFAULT_DISCORD_RPC_CONFIG.large_image_text"
							:clear-label="formatMessage(messages.clearField)"
							@activate="activeField = 'tooltip'"
						/>
						<fieldset class="m-0 min-w-0 border-0 p-0">
							<legend class="mb-3 p-0 text-lg font-semibold text-contrast">
								{{ formatMessage(messages.discordEditorButtonSection) }}
							</legend>
							<div class="discord-fields grid gap-4">
								<div class="flex min-w-0 flex-col gap-2">
									<label :for="`${uid}-link-label`" class="text-base font-medium text-contrast">{{
										formatMessage(messages.discordEditorButtonLabel)
									}}</label>
									<Input :id="`${uid}-link-label`" v-model="config.button_label" :maxlength="32" />
								</div>
								<div class="flex min-w-0 flex-col gap-2">
									<label :for="`${uid}-link-url`" class="text-base font-medium text-contrast">{{
										formatMessage(messages.discordEditorButtonUrl)
									}}</label>
									<Input
										:id="`${uid}-link-url`"
										v-model="config.button_url"
										type="url"
										:maxlength="512"
										:error="buttonUrlInvalid"
										:aria-invalid="buttonUrlInvalid"
										:aria-describedby="buttonUrlInvalid ? `${uid}-url-error` : undefined"
									/>
									<p v-if="buttonUrlInvalid" :id="`${uid}-url-error`" class="m-0 text-sm text-red">
										{{ formatMessage(messages.discordEditorButtonUrlInvalid) }}
									</p>
								</div>
							</div>
						</fieldset>
					</div>
				</details>
			</div>
		</div>

		<div class="mt-3 flex flex-wrap items-center justify-between gap-2">
			<div class="text-sm text-secondary">
				<p
					v-if="saveLabel"
					role="status"
					class="m-0 flex items-center gap-1"
					:class="{ 'text-red': saveStatus === 'error' }"
				>
					<CheckIcon v-if="saveStatus === 'saved'" class="size-3" aria-hidden="true" />
					{{ saveLabel }}
				</p>
			</div>
			<Button type="quiet" :disabled="!enabled || isDefault" @click="resetModal?.show()">
				<RotateCounterClockwiseIcon aria-hidden="true" />
				{{ formatMessage(messages.discordEditorReset) }}
			</Button>
		</div>

		<NewModal
			ref="resetModal"
			:header="formatMessage(messages.discordEditorReset)"
			max-width="28rem"
		>
			<p class="m-0 mb-4">{{ formatMessage(messages.resetConfirmation) }}</p>
			<div class="flex flex-wrap justify-end gap-2">
				<Button @click="resetModal?.hide()">{{
					formatMessage(commonMessages.cancelButton)
				}}</Button>
				<Button type="colored" color="brand" @click="reset">{{
					formatMessage(messages.discordEditorReset)
				}}</Button>
			</div>
		</NewModal>
	</section>
</template>

<style scoped>
.discord-settings {
	container-type: inline-size;
}

.discord-body {
	display: grid;
	align-items: start;
	gap: 0.875rem;
	transition: opacity 160ms ease-out;
}

.discord-advanced summary::-webkit-details-marker {
	display: none;
}

.discord-advanced[open] summary > svg {
	transform: rotate(180deg);
}

.discord-settings :deep(:is(button, input, summary, [role='tabpanel']):focus-visible) {
	outline: 2px solid var(--color-brand);
	outline-offset: 2px;
}

.discord-settings :deep(*) {
	transition-property: transform, opacity;
}

@container (min-width: 32rem) {
	.discord-fields {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
}

@container (min-width: 56.25rem) {
	.discord-body {
		grid-template-columns: minmax(17rem, 0.85fr) minmax(0, 1.15fr);
	}

	.discord-preview-area {
		position: sticky;
		top: 0;
	}
}

@media (prefers-reduced-motion: reduce) {
	.discord-body,
	.discord-settings :deep(*) {
		animation: none !important;
		transition: none !important;
	}
}
</style>
