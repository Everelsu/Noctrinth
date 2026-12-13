import type { Archon } from '@modrinth/api-client'
import {
	CardIcon,
	DatabaseBackupIcon,
	ListIcon,
	ModrinthIcon,
	SettingsIcon,
	ShieldIcon,
	TextQuoteIcon,
	UsersIcon,
	VersionIcon,
	WrenchIcon,
} from '@modrinth/assets'
import type { Component } from 'vue'

import { defineMessage, type MessageDescriptor } from '#ui/composables/i18n'

export type ServerSettingsTabId =
	| 'general'
	| 'installation'
	| 'sharing'
	| 'network'
	| 'backups'
	| 'properties'
	| 'advanced'
	| 'support'
	| 'billing'
	| 'admin-billing'

export interface ServerSettingsTabContext {
	serverId: string
	ownerId: string
	serverStatus?: Archon.Servers.v0.Status | null
	isOwner: boolean
	isAdmin: boolean
	isShared: boolean
	hideSupportFeatures: boolean
}

export interface ServerSettingsTabDefinition {
	id: ServerSettingsTabId
	label: MessageDescriptor
	icon: Component
	color?: 'orange'
	href?: (ctx: ServerSettingsTabContext) => string
	external?: boolean
	shown?: (ctx: ServerSettingsTabContext) => boolean
}

export const serverSettingsTabDefinitions: ServerSettingsTabDefinition[] = [
	{
		id: 'general',
		label: defineMessage({ id: 'server.settings.tabs.general', defaultMessage: 'General' }),
		icon: SettingsIcon,
	},
	{
		id: 'installation',
		label: defineMessage({
			id: 'server.settings.tabs.installation',
			defaultMessage: 'Installation',
		}),
		icon: WrenchIcon,
	},
	{
		id: 'sharing',
		label: defineMessage({ id: 'server.settings.tabs.sharing', defaultMessage: 'Sharing' }),
		icon: UsersIcon,
		shown: ({ isShared }) => isShared,
	},
	{
		id: 'network',
		label: defineMessage({ id: 'server.settings.tabs.network', defaultMessage: 'Network' }),
		icon: VersionIcon,
	},
	{
		id: 'backups',
		label: defineMessage({ id: 'server.settings.tabs.backups', defaultMessage: 'Backups' }),
		icon: DatabaseBackupIcon,
	},
	{
		id: 'properties',
		label: defineMessage({ id: 'server.settings.tabs.properties', defaultMessage: 'Properties' }),
		icon: ListIcon,
		shown: ({ serverStatus }) => serverStatus !== 'installing',
	},
	{
		id: 'advanced',
		label: defineMessage({ id: 'server.settings.tabs.advanced', defaultMessage: 'Advanced' }),
		icon: TextQuoteIcon,
	},
	{
		id: 'billing',
		label: defineMessage({ id: 'server.settings.tabs.billing', defaultMessage: 'Billing' }),
		icon: CardIcon,
		href: ({ serverId }) => `/settings/billing#server-${serverId}`,
		external: true,
		shown: ({ isOwner, serverId }) => isOwner && !serverId.startsWith('local-'),
	},
	{
		id: 'admin-billing',
		label: defineMessage({
			id: 'server.settings.tabs.admin-billing',
			defaultMessage: 'Admin Billing',
		}),
		icon: ModrinthIcon,
		color: 'orange',
		href: ({ ownerId }) => `/admin/billing/${ownerId}`,
		external: true,
		shown: ({ isAdmin, hideSupportFeatures, serverId }) =>
			isAdmin && !hideSupportFeatures && !serverId.startsWith('local-'),
	},
	{
		id: 'support',
		label: defineMessage({ id: 'server.settings.tabs.support', defaultMessage: 'Support' }),
		icon: ShieldIcon,
		color: 'orange',
		shown: ({ isAdmin, serverId }) => isAdmin && !serverId.startsWith('local-'),
	},
]
