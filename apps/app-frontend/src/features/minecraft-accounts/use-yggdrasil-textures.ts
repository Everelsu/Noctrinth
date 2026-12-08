import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

import {
	getYggdrasilProfileTextures,
	type YggdrasilAccount,
} from '@/platform/app-lib/yggdrasil/commands'

export function isYggdrasilAccount(account: unknown): account is YggdrasilAccount {
	return (
		!!account &&
		typeof account === 'object' &&
		'auth_provider' in account &&
		account.auth_provider === 'yggdrasil'
	)
}

export function useYggdrasilTextures(selectedAccount: () => unknown) {
	return useQuery(
		computed(() => {
			const account = selectedAccount()
			const id = isYggdrasilAccount(account) ? account.account_id : undefined
			return {
				queryKey: ['minecraft-accounts', 'yggdrasil-textures', id],
				enabled: !!id,
				queryFn: () => (id ? getYggdrasilProfileTextures(id) : null),
				staleTime: 60_000,
				retry: false,
				networkMode: 'always' as const,
			}
		}),
	)
}
