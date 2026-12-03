import { queryOptions } from '@tanstack/vue-query'

import { instanceKeys } from '@/pages/instance/query-options'
import { getIndexedLinkedModpackContent } from '@/platform/app-lib/instances/commands'

export const instanceContentKeys = {
	indexedLinkedContent: (instanceId: string) =>
		[...instanceKeys.linkedContent(instanceId), 'indexed'] as const,
}

export function indexedLinkedModpackContentQueryOptions(instanceId: string) {
	return queryOptions({
		queryKey: instanceContentKeys.indexedLinkedContent(instanceId),
		networkMode: 'always',
		queryFn: () => getIndexedLinkedModpackContent(instanceId),
		staleTime: 30_000,
	})
}
