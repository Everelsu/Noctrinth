<script setup lang="ts">
import { BookOpenIcon, CircleSlashIcon, ImportIcon, PlusIcon } from '@modrinth/assets'
import { Button, defineMessages, IntlFormatted, SplitButton, useVIntl } from '@modrinth/ui'
import { computed, inject, onMounted, onUnmounted, ref } from 'vue'

import NoctrinthMark from '@/assets/noctrinth-icon.svg?component'
import { guideMessages } from '@/features/guides/guide-messages'
import { useInteractiveGuide } from '@/features/guides/use-interactive-guide'

const showCreationModal = inject<() => void>('showCreationModal')
const showImportModal = inject<() => void>('showImportModal')

const emit = defineEmits<{
	skip: []
}>()

const { formatMessage } = useVIntl()
const { openHub: openGuideHub } = useInteractiveGuide()

const messages = defineMessages({
	welcomeTitle: {
		id: 'app.welcome-screen.title',
		defaultMessage: 'Welcome to Noctrinth',
	},
	welcomeDescription: {
		id: 'app.welcome-screen.description',
		defaultMessage: 'Ready to start playing?',
	},
	createInstance: {
		id: 'app.welcome-screen.create-instance',
		defaultMessage: 'Create an instance',
	},
	moreOptions: {
		id: 'app.welcome-screen.more-options',
		defaultMessage: 'More options',
	},
	skip: {
		id: 'app.welcome-screen.skip',
		defaultMessage: 'Skip',
	},
	quickCreateHint: {
		id: 'app.welcome-screen.quick-create-hint',
		defaultMessage: 'Press <shortcut>N</shortcut> to quick create an instance',
	},
	importPrompt: {
		id: 'app.welcome-screen.import-prompt',
		defaultMessage: 'Escaping another launcher?',
	},
	importFromLauncher: {
		id: 'app.welcome-screen.import-from-launcher',
		defaultMessage: 'Import from launcher',
	},
})

const offline = ref(!navigator.onLine)

const createOptions = computed(() => [
	{
		id: 'skip',
		label: formatMessage(messages.skip),
		icon: CircleSlashIcon,
		action: () => emit('skip'),
	},
])

function handleOffline() {
	offline.value = true
}

function handleOnline() {
	offline.value = false
}

function handleQuickCreate(event: KeyboardEvent) {
	const target = event.target as HTMLElement | null
	if (
		event.code !== 'KeyN' ||
		event.defaultPrevented ||
		event.isComposing ||
		event.repeat ||
		event.metaKey ||
		event.ctrlKey ||
		event.altKey ||
		document.querySelector('dialog:modal, [data-modal-root]') ||
		target?.isContentEditable ||
		['INPUT', 'TEXTAREA', 'SELECT'].includes(target?.tagName ?? '')
	) {
		return
	}

	if (!offline.value) {
		event.preventDefault()
		showCreationModal?.()
	}
}

onMounted(() => {
	window.addEventListener('offline', handleOffline)
	window.addEventListener('online', handleOnline)
	window.addEventListener('keydown', handleQuickCreate)
})

onUnmounted(() => {
	window.removeEventListener('offline', handleOffline)
	window.removeEventListener('online', handleOnline)
	window.removeEventListener('keydown', handleQuickCreate)
})
</script>

<template>
	<div data-guide="welcome-area" class="flex flex-col min-h-full px-6 pb-6 pt-16">
		<div class="relative flex grow items-center justify-center">
			<div class="relative isolate flex flex-col items-center gap-6">
				<div
					class="dot-pattern pointer-events-none absolute left-1/2 -top-52 -z-10 h-[29.875rem] w-[min(25.9375rem,80vw)] -translate-x-1/2 rounded-2xl [@media(max-height:700px)]:h-[23rem]"
					aria-hidden="true"
				/>
				<div class="size-[6.25rem]">
					<!-- The fork's own mark, drawn in the accent rather than shipped as a
					     picture of somebody else's. -->
					<NoctrinthMark class="pointer-events-none size-full text-brand" aria-hidden="true" />
				</div>
				<div class="flex flex-col items-center gap-2">
					<h1 class="m-0 flex items-center gap-2 text-2xl font-semibold leading-8 text-contrast">
						{{ formatMessage(messages.welcomeTitle) }}
					</h1>
					<p class="m-0 text-center text-base leading-6 text-primary">
						{{ formatMessage(messages.welcomeDescription) }}
					</p>
				</div>
				<div class="flex w-72 flex-col items-center gap-4">
					<div data-guide="welcome-create-instance" class="flex justify-center">
						<SplitButton
							type="colored"
							color="brand"
							size="lg"
							class="!shadow-none"
							:options="createOptions"
							:menu-label="formatMessage(messages.moreOptions)"
							:primary-disabled="offline"
							@click="showCreationModal?.()"
						>
							<PlusIcon />
							{{ formatMessage(messages.createInstance) }}
						</SplitButton>
					</div>
					<span class="flex items-center gap-1 text-sm leading-5 text-secondary">
						<IntlFormatted :message-id="messages.quickCreateHint">
							<template #shortcut="{ children }">
								<kbd
									class="inline-flex h-5 min-w-5 items-center justify-center rounded-md border border-solid border-surface-5 bg-button-bg px-1 text-xs font-normal leading-4 text-primary"
								>
									<component :is="() => children" />
								</kbd>
							</template>
						</IntlFormatted>
					</span>
					<Button type="quiet" size="sm" @click="openGuideHub">
						<BookOpenIcon />
						{{ formatMessage(guideMessages.welcomeOpenGuides) }}
					</Button>
				</div>
			</div>
		</div>
		<div
			class="flex flex-col h-max items-center justify-end gap-4 text-sm leading-5 text-secondary"
		>
			<span class="whitespace-nowrap">{{ formatMessage(messages.importPrompt) }}</span>
			<Button
				data-guide="welcome-import"
				size="lg"
				class="!font-medium"
				:disabled="offline"
				@click="showImportModal?.()"
			>
				<ImportIcon />
				{{ formatMessage(messages.importFromLauncher) }}
			</Button>
		</div>
	</div>
</template>

<style scoped>
.dot-pattern {
	background-image: radial-gradient(
		circle,
		color-mix(in srgb, var(--color-text-primary) 25%, transparent) 0.5px,
		transparent 0.75px
	);
	background-size: 0.5625rem 0.5625rem;
	opacity: 0.8;
	-webkit-mask-image: radial-gradient(ellipse at center, black 10%, transparent 68%);
	mask-image: radial-gradient(ellipse at center, black 10%, transparent 68%);
	-webkit-mask-repeat: no-repeat;
	mask-repeat: no-repeat;
}
</style>
