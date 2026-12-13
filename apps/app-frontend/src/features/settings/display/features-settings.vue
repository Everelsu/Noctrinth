<script setup lang="ts">
import {
	defineMessages,
	injectAuth,
	injectNotificationManager,
	injectUserPreferences,
	Slider,
	Toggle,
	useSavable,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { onBeforeUnmount, onMounted } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings.ts'
import {
	QUICK_INSTANCE_LIMIT_MAX,
	useQuickInstanceLimit,
} from '@/composables/use-quick-instance-limit.ts'
import { injectAppSettingsModal } from '@/features/settings/app-settings-modal/context'
import { type GlobalSyncedOptions, set_global_synced_option } from '@/helpers/instance.ts'
import {
	type AppSettings,
	appSettingsKeys,
	appSettingsQueryOptions,
	get,
	set,
} from '@/helpers/settings.ts'
import { globalSyncedOptionsQueryOptions, syncedOptionsKeys } from '@/helpers/synced-options'
import { screenshotKeys } from '@/pages/instance/query-options.ts'

const appSettings = useAppSettings()
const { formatMessage } = useVIntl()
const auth = injectAuth()
const { handleError } = injectNotificationManager()
const { updatePreferences } = injectUserPreferences()
const settingsModal = injectAppSettingsModal()
const quickInstances = useQuickInstanceLimit()
const queryClient = useQueryClient()

const messages = defineMessages({
	syncAcrossDevicesTitle: {
		id: 'app.features-settings.sync-across-devices.title',
		defaultMessage: 'Sync features across devices',
	},
	syncAcrossDevicesDescription: {
		id: 'app.features-settings.sync-across-devices.description',
		defaultMessage:
			"Use these feature settings everywhere you're signed in. Turn this off to keep separate settings on this device.",
	},
	syncAcrossDevicesSignedOutTooltip: {
		id: 'app.features-settings.sync-across-devices.signed-out-tooltip',
		defaultMessage: 'Sign into a Modrinth account to sync settings.',
	},
	instancePagesTitle: {
		id: 'app.features-settings.instance-pages.title',
		defaultMessage: 'Instances',
	},
	showWorldsTabTitle: {
		id: 'app.features-settings.show-worlds-tab.title',
		defaultMessage: 'Show Worlds tab in instances',
	},
	showFilesTabTitle: {
		id: 'app.features-settings.show-files-tab.title',
		defaultMessage: 'Show Files tab in instances',
	},
	showScreenshotsTabTitle: {
		id: 'app.features-settings.show-screenshots-tab.title',
		defaultMessage: 'Show Screenshots tab in instances',
	},
	sidebarTitle: {
		id: 'app.features-settings.sidebar.title',
		defaultMessage: 'Sidebar',
	},
	showAllScreenshotsTitle: {
		id: 'app.features-settings.show-all-screenshots.title',
		defaultMessage: 'Show all screenshots in sidebar',
	},
	showAllScreenshotsDescription: {
		id: 'app.features-settings.show-all-screenshots.description',
		defaultMessage:
			'Show a button in the left sidebar to view screenshots from all your instances.',
	},
	showSkinSelectorTitle: {
		id: 'app.features-settings.show-skin-selector.title',
		defaultMessage: 'Show skin selector in sidebar',
	},
	showSkinSelectorDescription: {
		id: 'app.features-settings.show-skin-selector.description',
		defaultMessage: 'Show a button in the left sidebar to open the skin selector.',
	},
	gettingStarted: {
		id: 'onboarding-checklist.title',
		defaultMessage: 'Getting started',
	},
	showSidebarNews: {
		id: 'noctrinth.settings.appearance.show-sidebar-news',
		defaultMessage: 'Show news in the sidebar',
	},
	showSidebarNewsDescription: {
		id: 'noctrinth.settings.appearance.show-sidebar-news.description',
		defaultMessage: 'Show the latest Noctrinth and Modrinth news in the right sidebar.',
	},
	showHosting: {
		id: 'noctrinth.settings.appearance.show-hosting',
		defaultMessage: 'Show Modrinth Hosting in the sidebar',
	},
	showHostingDescription: {
		id: 'noctrinth.settings.appearance.show-hosting.description',
		defaultMessage: 'Show a button in the left sidebar to open Modrinth Hosting.',
	},
	quickInstancesTitle: {
		id: 'app.features-settings.quick-instances.title',
		defaultMessage: 'Quick instances in sidebar',
	},
	quickInstancesDescription: {
		id: 'app.features-settings.quick-instances.description',
		defaultMessage:
			'Choose the maximum number of recent instances shown in the left sidebar. You can also adjust this by dragging the divider.',
	},
	playPageTitle: {
		id: 'app.features-settings.play-page.title',
		defaultMessage: 'Play page',
	},
	showJumpInTitle: {
		id: 'app.features-settings.show-jump-in.title',
		defaultMessage: 'Show Jump in section',
	},
	showJumpInDescription: {
		id: 'app.features-settings.show-jump-in.description',
		defaultMessage: 'Show recently played worlds and instances at the top of the Play page.',
	},
})

type FeaturesSettingsState = {
	syncFeaturesAcrossDevices: boolean
	showFilesTab: boolean
	showWorldsTab: boolean
	showScreenshotsTab: boolean
	showAllScreenshots: boolean
	showSkinSelector: boolean
	showModrinthHosting: boolean
	showSidebarNews: boolean
	quickInstanceCount: number
	showJumpIn: boolean
}

const settingsQuery = useQuery(appSettingsQueryOptions())
const globalOptionsQuery = useQuery(globalSyncedOptionsQueryOptions())
await Promise.all([settingsQuery.suspense(), globalOptionsQuery.suspense()])

function getFeaturesSettingsState(
	settings: AppSettings,
	globalSyncedOptions: GlobalSyncedOptions,
): FeaturesSettingsState {
	return {
		syncFeaturesAcrossDevices: settings.sync_features_across_devices,
		showFilesTab: settings.show_files_tab_in_instances,
		showWorldsTab: settings.show_worlds_tab_in_instances,
		showScreenshotsTab: settings.show_screenshots_tab_in_instances,
		showAllScreenshots: globalSyncedOptions.screenshots,
		showSkinSelector: settings.show_skin_selector_in_sidebar,
		showModrinthHosting: appSettings.showModrinthHosting,
		showSidebarNews: appSettings.showSidebarNews,
		quickInstanceCount: quickInstances.limit.value ?? QUICK_INSTANCE_LIMIT_MAX,
		showJumpIn: settings.show_jump_in,
	}
}

const settingsMutation = useMutation({
	mutationKey: appSettingsKeys.update,
	scope: { id: 'app-settings' },
	mutationFn: async ({
		value,
		updateQuickInstanceCount,
	}: {
		value: FeaturesSettingsState
		updateQuickInstanceCount: boolean
	}) => {
		if (value.syncFeaturesAcrossDevices && auth.user.value) {
			await updatePreferences({
				behavior: {
					show_jump_in: value.showJumpIn,
					show_files_tab_in_instances: value.showFilesTab,
					show_worlds_tab_in_instances: value.showWorldsTab,
					show_screenshots_tab_in_instances: value.showScreenshotsTab,
					show_all_screenshots: value.showAllScreenshots,
					show_skin_selector_in_sidebar: value.showSkinSelector,
					quick_instance_count: value.quickInstanceCount,
				},
			})
		}

		const latestSettings = await get()
		const nextSettings: AppSettings = {
			...latestSettings,
			sync_features_across_devices: value.syncFeaturesAcrossDevices,
			show_files_tab_in_instances: value.showFilesTab,
			show_worlds_tab_in_instances: value.showWorldsTab,
			show_screenshots_tab_in_instances: value.showScreenshotsTab,
			show_skin_selector_in_sidebar: value.showSkinSelector,
			show_jump_in: value.showJumpIn,
		}

		const screenshotsChanged =
			value.showAllScreenshots !== globalOptionsQuery.data.value!.screenshots
		const [, updatedGlobalSyncedOptions] = await Promise.all([
			set(nextSettings),
			screenshotsChanged
				? set_global_synced_option('screenshots', value.showAllScreenshots)
				: Promise.resolve(globalOptionsQuery.data.value!),
		])
		queryClient.setQueryData(appSettingsKeys.all, nextSettings)
		queryClient.setQueryData(syncedOptionsKeys.global, updatedGlobalSyncedOptions)
		if (screenshotsChanged) {
			await queryClient.invalidateQueries({ queryKey: screenshotKeys.all })
		}
		appSettings.setFeaturesSyncAcrossDevices(value.syncFeaturesAcrossDevices)
		appSettings.showFilesTabInInstances = value.showFilesTab
		appSettings.showWorldsTabInInstances = value.showWorldsTab
		appSettings.showScreenshotsTabInInstances = value.showScreenshotsTab
		appSettings.showSkinSelectorInSidebar = value.showSkinSelector
		appSettings.showJumpIn = value.showJumpIn

		if (updateQuickInstanceCount) {
			quickInstances.setLimit(value.quickInstanceCount)
		}
	},
	onMutate: () =>
		Promise.all([
			queryClient.cancelQueries({ queryKey: appSettingsKeys.all }),
			queryClient.cancelQueries({ queryKey: syncedOptionsKeys.global }),
		]),
	onError: handleError,
	onSettled: () =>
		Promise.all([
			queryClient.invalidateQueries({ queryKey: appSettingsKeys.all }),
			queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.global }),
		]),
})

const { saved, current, changes, saving, hasChanges, reset, save } = useSavable(
	() => getFeaturesSettingsState(settingsQuery.data.value!, globalOptionsQuery.data.value!),
	async ({ showModrinthHosting, showSidebarNews, ...otherChanges }) => {
		if (Object.keys(otherChanges).length > 0) {
			await settingsMutation.mutateAsync({
				value: { ...current.value },
				updateQuickInstanceCount: otherChanges.quickInstanceCount !== undefined,
			})
		}

		if (showModrinthHosting !== undefined) appSettings.showModrinthHosting = showModrinthHosting
		if (showSidebarNews !== undefined) appSettings.showSidebarNews = showSidebarNews
	},
)

async function saveFeaturesSettings(): Promise<void> {
	try {
		await save()
	} catch {
		return
	}
}

onMounted(() => {
	settingsModal.registerUnsavedChangesController({
		hasChanges: () => hasChanges.value,
		getOriginal: () => saved.value,
		getModified: () => changes.value,
		isSaving: () => saving.value,
		reset,
		save: saveFeaturesSettings,
	})
})

onBeforeUnmount(() => {
	settingsModal.registerUnsavedChangesController(null)
})
</script>

<template>
	<section class="border-0 border-b border-solid border-surface-5 pb-6">
		<div class="flex items-center justify-between gap-4">
			<div>
				<h2 id="sync-features-across-devices-label" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.syncAcrossDevicesTitle) }}
				</h2>
				<p class="m-0 mt-1 text-secondary">
					{{ formatMessage(messages.syncAcrossDevicesDescription) }}
				</p>
			</div>
			<span
				v-tooltip="
					!auth.user.value ? formatMessage(messages.syncAcrossDevicesSignedOutTooltip) : undefined
				"
				class="inline-flex shrink-0"
			>
				<Toggle
					id="sync-features-across-devices"
					:model-value="Boolean(auth.user.value) && current.syncFeaturesAcrossDevices"
					:disabled="!auth.user.value"
					aria-labelledby="sync-features-across-devices-label"
					@update:model-value="current.syncFeaturesAcrossDevices = $event"
				/>
			</span>
		</div>
	</section>

	<section class="mt-6">
		<h2 class="m-0 text-xl font-semibold text-contrast">
			{{ formatMessage(messages.instancePagesTitle) }}
		</h2>
		<div class="mt-4 flex flex-col gap-6">
			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showWorldsTabTitle) }}
					</h3>
				</div>
				<Toggle
					id="show-worlds-tab-in-instances"
					v-model="current.showWorldsTab"
					:aria-label="formatMessage(messages.showWorldsTabTitle)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showFilesTabTitle) }}
					</h3>
				</div>
				<Toggle
					id="show-files-tab-in-instances"
					v-model="current.showFilesTab"
					:aria-label="formatMessage(messages.showFilesTabTitle)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showScreenshotsTabTitle) }}
					</h3>
				</div>
				<Toggle
					id="show-screenshots-tab-in-instances"
					v-model="current.showScreenshotsTab"
					:aria-label="formatMessage(messages.showScreenshotsTabTitle)"
				/>
			</div>
		</div>
	</section>

	<section class="mt-8 border-0 border-t border-solid border-surface-5 pt-6">
		<h2 class="m-0 text-xl font-semibold text-contrast">
			{{ formatMessage(messages.sidebarTitle) }}
		</h2>
		<div class="mt-4 flex flex-col gap-6">
			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showAllScreenshotsTitle) }}
					</h3>
					<p class="m-0 mt-1">
						{{ formatMessage(messages.showAllScreenshotsDescription) }}
					</p>
				</div>
				<Toggle
					id="show-all-screenshots"
					v-model="current.showAllScreenshots"
					:aria-label="formatMessage(messages.showAllScreenshotsTitle)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showSkinSelectorTitle) }}
					</h3>
					<p class="m-0 mt-1">{{ formatMessage(messages.showSkinSelectorDescription) }}</p>
				</div>
				<Toggle
					id="show-skin-selector-in-sidebar"
					v-model="current.showSkinSelector"
					:aria-label="formatMessage(messages.showSkinSelectorTitle)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<div>
					<h3
						data-settings-search="sidebar-hosting"
						class="m-0 text-lg font-semibold text-contrast"
					>
						{{ formatMessage(messages.showHosting) }}
					</h3>
					<p class="m-0 mt-1">{{ formatMessage(messages.showHostingDescription) }}</p>
				</div>
				<Toggle
					id="show-modrinth-hosting"
					v-model="current.showModrinthHosting"
					:aria-label="formatMessage(messages.showHosting)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<div>
					<h3 data-settings-search="sidebar-news" class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(messages.showSidebarNews) }}
					</h3>
					<p class="m-0 mt-1">{{ formatMessage(messages.showSidebarNewsDescription) }}</p>
				</div>
				<Toggle
					id="show-sidebar-news"
					v-model="current.showSidebarNews"
					:aria-label="formatMessage(messages.showSidebarNews)"
				/>
			</div>

			<div class="flex items-center justify-between gap-4">
				<label for="show-getting-started" class="text-lg font-semibold text-contrast">
					{{ formatMessage(messages.gettingStarted) }}
				</label>
				<Toggle
					id="show-getting-started"
					v-model="appSettings.showGettingStarted"
					:aria-label="formatMessage(messages.gettingStarted)"
				/>
			</div>

			<div class="flex flex-col gap-2.5">
				<h3 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.quickInstancesTitle) }}
				</h3>
				<Slider
					id="quick-instances-in-sidebar"
					v-model="current.quickInstanceCount"
					:aria-label="formatMessage(messages.quickInstancesTitle)"
					:min="0"
					:max="QUICK_INSTANCE_LIMIT_MAX"
					:step="1"
				/>
				<p class="m-0 leading-tight">
					{{ formatMessage(messages.quickInstancesDescription) }}
				</p>
			</div>
		</div>
	</section>

	<section class="mt-8 border-0 border-t border-solid border-surface-5 pt-6">
		<h2 class="m-0 text-xl font-semibold text-contrast">
			{{ formatMessage(messages.playPageTitle) }}
		</h2>
		<div class="mt-4 flex items-center justify-between gap-4">
			<div>
				<h3 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.showJumpInTitle) }}
				</h3>
				<p class="m-0 mt-1">{{ formatMessage(messages.showJumpInDescription) }}</p>
			</div>
			<Toggle
				id="show-jump-in-section"
				v-model="current.showJumpIn"
				:aria-label="formatMessage(messages.showJumpInTitle)"
			/>
		</div>
	</section>
</template>
