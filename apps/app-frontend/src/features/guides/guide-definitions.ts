import type { MessageDescriptor } from '@modrinth/ui'

import { guideMessages } from './guide-messages'

export type GuideId = 'first-screen' | 'modpack' | 'first-mod' | 'after-launch'

export type GuideActionId =
	| 'open-create-modal'
	| 'open-create-custom'
	| 'close-create-modal'
	| 'open-account-modal'
	| 'close-account-modal'
	| 'open-settings'
	| 'open-settings-memory'
	| 'close-settings'

export type GuideModalId = 'account-provider' | 'create-custom' | 'settings-memory'

export type GuideInstanceSubroute = '' | 'logs'

export type GuideCategory = 'orientation' | 'topic'

export interface GuideStep {
	id: string
	targetSelector: string
	fallbackSelector?: string
	route?: string
	instanceRoute?: GuideInstanceSubroute
	modal?: GuideModalId
	openTriggerSelector?: string
	openTriggerFallbackSelector?: string
	title: MessageDescriptor
	body: MessageDescriptor
}

export interface GuideDefinition {
	id: GuideId
	category: GuideCategory
	title: MessageDescriptor
	description: MessageDescriptor
	steps: GuideStep[]
}

export const GUIDE_DEFINITIONS: GuideDefinition[] = [
	{
		id: 'first-screen',
		category: 'orientation',
		title: guideMessages.tourFirstScreenTitle,
		description: guideMessages.tourFirstScreenDesc,
		steps: [
			{
				id: 'login-minecraft',
				route: '/',
				targetSelector: '[data-guide="onboarding-login-minecraft"]',
				fallbackSelector: '[data-guide="minecraft-account"]',
				title: guideMessages.tourFirstScreenS1Title,
				body: guideMessages.tourFirstScreenS1Body,
			},
			{
				id: 'provider-microsoft',
				route: '/',
				modal: 'account-provider',
				openTriggerSelector: '[data-guide="onboarding-login-minecraft"]',
				openTriggerFallbackSelector: '[data-guide="minecraft-account"]',
				targetSelector: '[data-guide="account-provider-microsoft"]',
				title: guideMessages.tourAccountMicrosoftTitle,
				body: guideMessages.tourAccountMicrosoftBody,
			},
			{
				id: 'provider-ely',
				route: '/',
				modal: 'account-provider',
				targetSelector: '[data-guide="account-provider-ely"]',
				title: guideMessages.tourAccountElyTitle,
				body: guideMessages.tourAccountElyBody,
			},
			{
				id: 'provider-offline',
				route: '/',
				modal: 'account-provider',
				targetSelector: '[data-guide="account-provider-offline"]',
				title: guideMessages.tourAccountOfflineTitle,
				body: guideMessages.tourAccountOfflineBody,
			},
			{
				id: 'login-modrinth',
				route: '/',
				targetSelector: '[data-guide="onboarding-login-modrinth"]',
				fallbackSelector: '[data-guide="nav-modrinth-account"]',
				title: guideMessages.tourFirstScreenS2Title,
				body: guideMessages.tourFirstScreenS2Body,
			},
			{
				id: 'create-name',
				route: '/',
				modal: 'create-custom',
				openTriggerSelector: '[data-guide="welcome-create-instance"]',
				openTriggerFallbackSelector: '[data-guide="nav-create"]',
				targetSelector: '[data-guide="create-name"]',
				title: guideMessages.tourCreateNameTitle,
				body: guideMessages.tourCreateNameBody,
			},
			{
				id: 'create-loader',
				route: '/',
				modal: 'create-custom',
				targetSelector: '[data-guide="create-loader"]',
				title: guideMessages.tourCreateLoaderTitle,
				body: guideMessages.tourCreateLoaderBody,
			},
			{
				id: 'create-version',
				route: '/',
				modal: 'create-custom',
				targetSelector: '[data-guide="create-game-version"]',
				title: guideMessages.tourCreateVersionTitle,
				body: guideMessages.tourCreateVersionBody,
			},
		],
	},
	{
		id: 'modpack',
		category: 'topic',
		title: guideMessages.tourModpackTitle,
		description: guideMessages.tourModpackDesc,
		steps: [
			{
				id: 'open-discover',
				route: '/browse/modpack',
				targetSelector: '[data-guide="browse-tabs"]',
				fallbackSelector: '[data-guide="nav-discover"]',
				title: guideMessages.tourModpackS1Title,
				body: guideMessages.tourModpackS1Body,
			},
			{
				id: 'source-switcher',
				route: '/browse/modpack',
				targetSelector: '[data-guide="browse-source"]',
				fallbackSelector: '[data-guide="browse-page"]',
				title: guideMessages.tourModpackS2Title,
				body: guideMessages.tourModpackS2Body,
			},
			{
				id: 'filters',
				route: '/browse/modpack',
				targetSelector: '[data-guide="browse-filters"]',
				fallbackSelector: '[data-guide="browse-filter-toggle"]',
				title: guideMessages.tourModpackS3Title,
				body: guideMessages.tourModpackS3Body,
			},
			{
				id: 'install-pack',
				route: '/browse/modpack',
				targetSelector: '[data-guide="browse-page"]',
				title: guideMessages.tourModpackS4Title,
				body: guideMessages.tourModpackS4Body,
			},
		],
	},
	{
		id: 'first-mod',
		category: 'topic',
		title: guideMessages.tourFirstModTitle,
		description: guideMessages.tourFirstModDesc,
		steps: [
			{
				id: 'open-mods',
				route: '/browse/mod',
				targetSelector: '[data-guide="browse-tabs"]',
				fallbackSelector: '[data-guide="nav-discover"]',
				title: guideMessages.tourFirstModS2Title,
				body: guideMessages.tourFirstModS2Body,
			},
			{
				id: 'match-version',
				route: '/browse/mod',
				targetSelector: '[data-guide="browse-filters"]',
				fallbackSelector: '[data-guide="browse-filter-toggle"]',
				title: guideMessages.tourFirstModS3Title,
				body: guideMessages.tourFirstModS3Body,
			},
			{
				id: 'install-mod',
				route: '/browse/mod',
				instanceRoute: '',
				targetSelector: '[data-guide="instance-add-content"]',
				fallbackSelector: '[data-guide="instance-content"]',
				title: guideMessages.tourFirstModS4Title,
				body: guideMessages.tourFirstModS4Body,
			},
		],
	},
	{
		id: 'after-launch',
		category: 'topic',
		title: guideMessages.tourAfterLaunchTitle,
		description: guideMessages.tourAfterLaunchDesc,
		steps: [
			{
				id: 'packs-and-shaders',
				route: '/browse/resourcepack',
				targetSelector: '[data-guide="browse-tabs"]',
				fallbackSelector: '[data-guide="nav-discover"]',
				title: guideMessages.tourAfterLaunchS1Title,
				body: guideMessages.tourAfterLaunchS1Body,
			},
			{
				id: 'ram-settings',
				route: '/',
				modal: 'settings-memory',
				openTriggerSelector: '[data-guide="nav-settings"]',
				targetSelector: '[data-settings-search="memory"]',
				fallbackSelector: '[data-guide="nav-settings"]',
				title: guideMessages.tourAfterLaunchS2Title,
				body: guideMessages.tourAfterLaunchS2Body,
			},
			{
				id: 'instance-folder',
				route: '/',
				instanceRoute: '',
				targetSelector: '[data-guide="instance-more-menu"]',
				fallbackSelector: '[data-guide="instance-header"]',
				title: guideMessages.tourAfterLaunchS3Title,
				body: guideMessages.tourAfterLaunchS3Body,
			},
			{
				id: 'logs-and-crashes',
				route: '/',
				instanceRoute: 'logs',
				targetSelector: '[data-guide="instance-logs-diagnosis"]',
				fallbackSelector: '[data-guide="instance-logs"]',
				title: guideMessages.tourAfterLaunchS4Title,
				body: guideMessages.tourAfterLaunchS4Body,
			},
		],
	},
]

export function getGuideById(id: GuideId): GuideDefinition | undefined {
	return GUIDE_DEFINITIONS.find((guide) => guide.id === id)
}
