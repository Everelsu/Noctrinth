import { defineMessages, useVIntl } from '@modrinth/ui'
import type { QueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'

const messages = defineMessages({
	followingName: { id: 'collection.following.name', defaultMessage: 'Followed projects' },
	followingDescription: {
		id: 'collection.following.description',
		defaultMessage: "Auto-generated collection of all the projects you're following.",
	},
})

export function useFollowingCollection() {
	const { formatMessage } = useVIntl()
	return computed(() => ({
		id: 'following',
		name: formatMessage(messages.followingName),
		description: formatMessage(messages.followingDescription),
		icon_url: 'https://cdn.modrinth.com/follow-collection.png',
	}))
}

export function invalidateCollectionLists(cache: QueryClient) {
	void cache.invalidateQueries({
		predicate: ({ queryKey }) => queryKey[0] === 'user' && queryKey[2] === 'collections',
	})
}
