import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import type { QueryClient } from '@tanstack/vue-query'

import { get_project, get_project_v3, get_team } from '@/helpers/cache.js'

const staleTime = 60_000

export function rememberProjects(cache: QueryClient, projects: Labrinth.Projects.v3.Project[]) {
	for (const project of projects) {
		for (const id of [project.id, project.slug]) {
			if (!id) continue
			cache.setQueryData(['projects', 'summary', id], project)
			cache.setQueryData(['projects', 'v3', id], project)
		}
	}
}

export function projectOptions(cache: QueryClient, id: string) {
	return {
		queryKey: ['projects', 'detail', id],
		networkMode: 'always' as const,
		staleTime,
		queryFn: async () => {
			const [project, details] = await Promise.all([
				get_project(id, 'must_revalidate'),
				cache
					.fetchQuery({
						queryKey: ['projects', 'v3', id],
						networkMode: 'always',
						queryFn: () => get_project_v3(id, 'must_revalidate'),
						staleTime,
					})
					.catch(() => null),
			])
			if (!project) throw new Error('Project unavailable')
			return { project, details }
		},
	}
}

export function teamOptions(id: string) {
	return {
		networkMode: 'always' as const,
		queryKey: ['teams', id],
		queryFn: () => get_team(id),
		staleTime,
	}
}

export function organizationOptions(
	client: AbstractModrinthClient,
	cache: QueryClient,
	id: string,
) {
	return {
		queryKey: ['organization', 'v3', id],
		enabled: Boolean(id),
		staleTime,
		queryFn: async ({ signal }: { signal: AbortSignal }) => {
			const org = await client.labrinth.organizations_v3.get(id, signal)
			signal.throwIfAborted()
			for (const alias of [org.id, org.slug]) {
				if (alias && alias !== id) cache.setQueryData(['organization', 'v3', alias], org)
			}
			for (const { user, accepted } of org.members ?? []) {
				if (!accepted) continue
				for (const key of [user.id, user.username]) {
					cache.setQueryData(['users', 'summary', key], user)
				}
			}
			return org
		},
	}
}
