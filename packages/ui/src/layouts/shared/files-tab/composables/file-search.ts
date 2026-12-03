import type { Ref } from 'vue'
import { computed, ref } from 'vue'

import { createSearchMatcher } from '#ui/utils/search-text'

import type { FileItem } from '../types'

export function useFileSearch(items: Ref<FileItem[]>) {
	const searchQuery = ref('')

	const searchedItems = computed(() => {
		if (!searchQuery.value) return items.value

		const matches = createSearchMatcher(searchQuery.value)
		return items.value.filter((item) => matches(item.name))
	})

	return {
		searchQuery,
		searchedItems,
	}
}
