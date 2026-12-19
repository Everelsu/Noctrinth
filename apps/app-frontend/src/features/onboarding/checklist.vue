<script setup lang="ts">
import { BookOpenIcon, CheckIcon, RadioButtonIcon, XIcon } from '@modrinth/assets'
import { Accordion, commonMessages, defineMessages, useVIntl } from '@modrinth/ui'
import { computed, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import { guideMessages } from '@/features/guides/guide-messages'
import { useInteractiveGuide } from '@/features/guides/use-interactive-guide'
import { injectOnboardingChecklist } from '@/providers/onboarding-checklist'

const emit = defineEmits<{
	dismiss: []
	'create-instance': []
	'login-minecraft': []
	'login-modrinth': []
}>()

const { formatMessage } = useVIntl()
const { openHub: openGuideHub } = useInteractiveGuide()
const route = useRoute()
const {
	hasCreatedInstance,
	hasLoggedIntoMinecraft,
	hasLoggedIntoModrinth,
	isReady,
	showChecklist,
} = injectOnboardingChecklist()
const onLibrary = computed(() => route.path === '/')
const collapsedCornersVisible = ref(!onLibrary.value)
let collapseTimer: ReturnType<typeof setTimeout> | undefined

const messages = defineMessages({
	title: {
		id: 'onboarding-checklist.title',
		defaultMessage: 'Getting started',
	},
	createInstance: {
		id: 'onboarding-checklist.create-instance',
		defaultMessage: 'Create first instance',
	},
	loginMinecraft: {
		id: 'onboarding-checklist.login-minecraft',
		defaultMessage: 'Sign in to Minecraft',
	},
	loginModrinth: {
		id: 'onboarding-checklist.login-modrinth',
		defaultMessage: 'Sign in to Modrinth',
	},
})

const steps = computed(() => [
	{
		id: 'create-instance',
		label: formatMessage(messages.createInstance),
		complete: hasCreatedInstance.value,
		action: () => emit('create-instance'),
	},
	{
		id: 'login-minecraft',
		label: formatMessage(messages.loginMinecraft),
		complete: hasLoggedIntoMinecraft.value,
		action: () => emit('login-minecraft'),
	},
	{
		id: 'login-modrinth',
		label: formatMessage(messages.loginModrinth),
		complete: hasLoggedIntoModrinth.value,
		action: () => emit('login-modrinth'),
	},
])

const accordionButtonClass = computed(
	() =>
		`flex w-full cursor-pointer items-center justify-between !pr-12 rounded-t-2xl border border-button-border bg-button-bg p-3 text-left text-contrast transition-[filter] hover:brightness-110${collapsedCornersVisible.value ? ' rounded-b-2xl' : ''}`,
)

function handleAccordionOpen() {
	clearTimeout(collapseTimer)
	collapsedCornersVisible.value = false
}

function handleAccordionClose() {
	clearTimeout(collapseTimer)
	collapseTimer = setTimeout(() => {
		collapsedCornersVisible.value = true
	}, 300)
}

watch(onLibrary, (library) => (library ? handleAccordionOpen() : handleAccordionClose()))

onUnmounted(() => clearTimeout(collapseTimer))
</script>

<template>
	<div
		v-if="isReady && showChecklist"
		data-guide="onboarding-checklist"
		class="border-0 border-b border-[--brand-gradient-border] relative px-3 p-4"
	>
		<Accordion
			:open-by-default="onLibrary"
			class="card-surface border-0 bg-transparent w-full overflow-hidden text-base"
			:button-class="accordionButtonClass"
			content-class="flex flex-col gap-2 rounded-b-2xl border border-t-0 border-surface-5 bg-button-bg p-3"
			@on-open="handleAccordionOpen"
			@on-close="handleAccordionClose"
		>
			<template #title>
				<span class="font-semibold leading-6">{{ formatMessage(messages.title) }}</span>
			</template>
			<button
				v-for="step in steps"
				:key="step.id"
				:data-guide="`onboarding-${step.id}`"
				type="button"
				class="flex h-10 w-full items-center gap-2 rounded-xl border border-button-border bg-button-bg px-4 py-2.5 text-left text-primary shadow-[0_1px_0.5px_rgb(0_0_0_/_12%)] transition-[filter]"
				:class="
					step.complete
						? '!cursor-default opacity-50'
						: 'cursor-pointer hover:brightness-110 active:brightness-90'
				"
				:disabled="step.complete"
				@click="step.action"
			>
				<span
					v-if="step.complete"
					class="flex size-[18px] items-center justify-center rounded-full bg-primary mr-0.5 relative left-px"
				>
					<CheckIcon class="size-3 invert [stroke-width:3] top-px" />
				</span>
				<RadioButtonIcon v-else class="size-5 shrink-0" />
				<span
					class="min-w-0 truncate font-medium leading-5"
					:class="{ 'text-secondary line-through': step.complete }"
				>
					{{ step.label }}
				</span>
			</button>
			<button
				type="button"
				class="flex h-10 w-full items-center gap-2 rounded-xl border border-solid border-button-border bg-button-bg px-4 py-2.5 text-left text-primary shadow-[0_1px_0.5px_rgb(0_0_0_/_12%)] cursor-pointer transition-[filter] hover:brightness-110 active:brightness-90"
				@click="openGuideHub"
			>
				<BookOpenIcon class="size-5 shrink-0 text-secondary" />
				<span class="min-w-0 truncate font-medium leading-5">
					{{ formatMessage(guideMessages.checklistOpenGuides) }}
				</span>
			</button>
		</Accordion>
		<button
			v-tooltip="formatMessage(commonMessages.closeButton)"
			type="button"
			class="absolute right-5 top-6 flex size-8 items-center justify-center rounded-full border-0 bg-transparent text-secondary hover:bg-button-bg hover:text-contrast"
			:aria-label="formatMessage(commonMessages.closeButton)"
			@click="emit('dismiss')"
		>
			<XIcon class="size-4" />
		</button>
	</div>
</template>
