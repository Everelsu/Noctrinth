<script setup lang="ts">
/**
 * Noctrinth's own: quick search over whatever page is open, on Ctrl+K (⌘K on
 * macOS). Mounted once for the whole app; on the library's page the shortcut
 * focuses the library's own field instead, which shows the same results.
 */
import { SearchIcon } from '@modrinth/assets'
import { defineMessages, Input, NewModal, useModalStack, useVIntl } from '@modrinth/ui'
import { useEventListener } from '@vueuse/core'
import { ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import QuickSearchResults from '@/components/ui/quick-search/QuickSearchResults.vue'
import { openQuickSearch, quickSearchOpen } from '@/composables/use-quick-search'

const { formatMessage } = useVIntl()
const route = useRoute()

const messages = defineMessages({
	placeholder: {
		id: 'noctrinth.quick-search.placeholder',
		defaultMessage: 'Search instances, what is installed in them, and settings',
	},
})

const query = ref('')
const modal = ref<InstanceType<typeof NewModal> | null>(null)
const inputArea = ref<HTMLElement | null>(null)
const results = ref<InstanceType<typeof QuickSearchResults> | null>(null)
const { hasModal } = useModalStack()

/** Whether a key press is Ctrl+K, by the key's place so any layout works. */
function isShortcut(event: KeyboardEvent): boolean {
	return (
		(event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.code === 'KeyK'
	)
}

useEventListener(
	window,
	'keydown',
	(event: KeyboardEvent) => {
		if (!isShortcut(event)) return
		event.preventDefault()
		event.stopPropagation()
		if (event.repeat) return
		if (quickSearchOpen.value) close()
		else openQuickSearch(hasModal.value)
	},
	{ capture: true },
)

function close() {
	if (quickSearchOpen.value) modal.value?.hide()
}

watch(
	quickSearchOpen,
	(open) => {
		if (!open) return
		query.value = ''
		modal.value?.show()
	},
	{ flush: 'sync' },
)

// Leaving the page closes it, whichever result led there.
watch(() => route.fullPath, close)
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.placeholder)"
		hide-header
		no-padding
		width="40rem"
		max-width="calc(100vw - 2rem)"
		:animate-resize="false"
		:initial-focus="() => inputArea?.querySelector('input') ?? null"
		:on-hide="() => (quickSearchOpen = false)"
	>
		<div ref="inputArea" class="border-0 border-b border-solid border-surface-5 p-2">
			<Input
				v-model="query"
				:icon="SearchIcon"
				:placeholder="formatMessage(messages.placeholder)"
				wrapper-class="w-full"
				@keydown="results?.onKeydown($event)"
			/>
		</div>
		<QuickSearchResults ref="results" :query="query" :active="quickSearchOpen" @done="close" />
	</NewModal>
</template>
