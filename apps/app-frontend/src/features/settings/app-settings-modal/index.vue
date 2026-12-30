<script setup lang="ts">
import {
	BookOpenIcon,
	CodeIcon,
	CoffeeIcon,
	CurseForgeIcon,
	EyeOffIcon,
	GaugeIcon,
	HeartHandshakeIcon,
	LanguagesIcon,
	LightBulbIcon,
	NewspaperIcon,
	PaintbrushIcon,
	PlugIcon,
	RefreshCwIcon,
	Settings2Icon,
	ShieldIcon,
	ToggleRightIcon,
	UserIcon,
	WindowIcon,
	WrenchIcon,
} from '@modrinth/assets'
import {
	commonMessages,
	commonSettingsMessages,
	defineMessage,
	defineMessages,
	injectNotificationManager,
	LoadingIndicator,
	ProgressBar,
	TabbedModal,
	UnsavedChangesPopup,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { getVersion } from '@tauri-apps/api/app'
import { platform as getOsPlatform, version as getOsVersion } from '@tauri-apps/plugin-os'
import { computed, defineAsyncComponent, ref, watch } from 'vue'

import NoctrinthIcon from '@/assets/noctrinth-icon.svg?component'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { troubleshootingMessages } from '@/features/debug-info/messages'
import { guideMessages } from '@/features/guides/guide-messages'
import type { InstanceDefaultsTab } from '@/features/settings/settings-actions'
import type { SettingsField, SettingsTabEntry } from '@/features/settings/settings-search'
import { appSettingsKeys, appSettingsQueryOptions, set } from '@/helpers/settings.ts'
import { injectAppUpdateDownloadProgress } from '@/providers/download-progress.ts'
import { useUnsavedChangesHost } from '@/shared/unsaved-changes/use-unsaved-changes-host'

import { provideAppSettingsModal } from './context'

const PrivacySettings = defineAsyncComponent(
	() => import('@/features/settings/account/privacy-settings.vue'),
)
const ProfileSettings = defineAsyncComponent(
	() => import('@/features/settings/account/profile-settings.vue'),
)
const SocialSettings = defineAsyncComponent(
	() => import('@/features/settings/account/social-settings.vue'),
)
const AppearanceSettings = defineAsyncComponent(
	() => import('@/features/settings/display/appearance-settings.vue'),
)
const BehaviorSettings = defineAsyncComponent(
	() => import('@/features/settings/display/behavior-settings.vue'),
)
const ChangelogSettings = defineAsyncComponent(
	() => import('@/features/settings/display/ChangelogSettings.vue'),
)
const GuidesSettings = defineAsyncComponent(
	() => import('@/features/settings/display/GuidesSettings.vue'),
)
const FeatureFlagSettings = defineAsyncComponent(
	() => import('@/features/settings/display/feature-flag-settings.vue'),
)
const FeaturesSettings = defineAsyncComponent(
	() => import('@/features/settings/display/features-settings.vue'),
)
const LanguageSettings = defineAsyncComponent(
	() => import('@/features/settings/display/language-settings.vue'),
)
const JavaAndMemorySettings = defineAsyncComponent(
	() => import('@/features/settings/instance-defaults/java-and-memory-settings/index.vue'),
)
const LaunchHooksSettings = defineAsyncComponent(
	() => import('@/features/settings/instance-defaults/launch-hooks-settings.vue'),
)
const SandboxSettings = defineAsyncComponent(
	() => import('@/features/settings/instance-defaults/sandbox-settings.vue'),
)
const WindowSettings = defineAsyncComponent(
	() => import('@/features/settings/instance-defaults/window-settings.vue'),
)
const SyncingSettings = defineAsyncComponent(
	() => import('@/features/settings/syncing/syncing-settings.vue'),
)
const CurseforgeSettings = defineAsyncComponent(
	() => import('@/features/settings/system/CurseforgeSettings.vue'),
)
const PluginsSettings = defineAsyncComponent(
	() => import('@/features/settings/system/PluginsSettings.vue'),
)
const ResourceManagementSettings = defineAsyncComponent(
	() => import('@/features/settings/system/resource-management-settings/index.vue'),
)
const TroubleshootingSettings = defineAsyncComponent(
	() => import('@/features/settings/system/troubleshooting-settings.vue'),
)

// TODO: Apply COMPONENT_STRUCTURE.md here and extract out common setting option components
const appSettings = useAppSettings()

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const queryClient = useQueryClient()

const devModeCounter = ref(0)

const developerModeEnabled = defineMessage({
	id: 'app.settings.developer-mode-enabled',
	defaultMessage: 'Developer mode enabled.',
})

const tabCategories = defineMessages({
	display: {
		id: 'settings.sidebar.label.display',
		defaultMessage: 'Display',
	},
	account: {
		id: 'settings.sidebar.label.account',
		defaultMessage: 'Account',
	},
	instanceDefaults: {
		id: 'app.settings.sidebar.label.instance-defaults',
		defaultMessage: 'Instance defaults',
	},
	system: {
		id: 'app.settings.sidebar.label.system',
		defaultMessage: 'System',
	},
})

const tabs = [
	{
		name: defineMessage({
			id: 'app.settings.tabs.appearance',
			defaultMessage: 'Appearance',
		}),
		category: tabCategories.display,
		icon: PaintbrushIcon,
		content: AppearanceSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.features',
			defaultMessage: 'Features',
		}),
		category: tabCategories.display,
		icon: LightBulbIcon,
		content: FeaturesSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.behavior',
			defaultMessage: 'Behavior',
		}),
		category: tabCategories.display,
		icon: Settings2Icon,
		content: BehaviorSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.language',
			defaultMessage: 'Language',
		}),
		category: tabCategories.display,
		icon: LanguagesIcon,
		content: LanguageSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.changelog',
			defaultMessage: 'Changelog',
		}),
		category: tabCategories.display,
		icon: NewspaperIcon,
		content: ChangelogSettings,
	},
	{
		name: guideMessages.hubHeader,
		category: tabCategories.display,
		icon: BookOpenIcon,
		content: GuidesSettings,
	},
	{
		name: commonSettingsMessages.featureFlags,
		category: tabCategories.display,
		icon: ToggleRightIcon,
		content: FeatureFlagSettings,
		developerOnly: true,
	},
	{
		name: commonSettingsMessages.profile,
		category: tabCategories.account,
		icon: UserIcon,
		content: ProfileSettings,
	},
	{
		name: commonSettingsMessages.social,
		category: tabCategories.account,
		icon: HeartHandshakeIcon,
		content: SocialSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.privacy',
			defaultMessage: 'Privacy',
		}),
		category: tabCategories.account,
		icon: EyeOffIcon,
		content: PrivacySettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.sandbox',
			defaultMessage: 'Sandboxing',
		}),
		category: tabCategories.instanceDefaults,
		icon: ShieldIcon,
		content: SandboxSettings,
		badge: commonMessages.beta,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.java-and-memory',
			defaultMessage: 'Java and memory',
		}),
		category: tabCategories.instanceDefaults,
		icon: CoffeeIcon,
		content: JavaAndMemorySettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.window',
			defaultMessage: 'Window',
		}),
		category: tabCategories.instanceDefaults,
		icon: WindowIcon,
		content: WindowSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.launch-hooks',
			defaultMessage: 'Launch hooks',
		}),
		category: tabCategories.instanceDefaults,
		icon: CodeIcon,
		content: LaunchHooksSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.syncing',
			defaultMessage: 'Syncing',
		}),
		category: tabCategories.instanceDefaults,
		icon: RefreshCwIcon,
		content: SyncingSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.resources',
			defaultMessage: 'Resources',
		}),
		category: tabCategories.system,
		icon: GaugeIcon,
		content: ResourceManagementSettings,
	},
	{
		name: troubleshootingMessages.tabTitle,
		category: tabCategories.system,
		icon: WrenchIcon,
		content: TroubleshootingSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.curseforge',
			defaultMessage: 'CurseForge',
		}),
		category: tabCategories.system,
		icon: CurseForgeIcon,
		content: CurseforgeSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.plugins',
			defaultMessage: 'Plugins',
		}),
		category: tabCategories.system,
		icon: PlugIcon,
		content: PluginsSettings,
	},
]

const availableTabs = computed(() =>
	tabs.filter((tab) => !tab.developerOnly || appSettings.devMode),
)

const modal = ref<InstanceType<typeof TabbedModal> | null>(null)

const {
	popup: unsavedChangesPopup,
	original: originalUnsavedChangesState,
	modified: modifiedUnsavedChangesState,
	saving: savingUnsavedChanges,
	hasUnsavedChanges,
	canLeave: canLeaveCurrentTab,
	register: registerUnsavedChangesController,
	reset: resetUnsavedChanges,
	save: saveUnsavedChanges,
} = useUnsavedChangesHost()

function close(): boolean {
	return modal.value?.hide() ?? false
}

provideAppSettingsModal({
	close,
	registerUnsavedChangesController,
})

function show() {
	modal.value?.show()
}

function showProfile(): void {
	const profileTabIndex = availableTabs.value.findIndex((tab) => tab.content === ProfileSettings)
	modal.value?.show(undefined, profileTabIndex >= 0 ? profileTabIndex : undefined)
}

function showFeatureFlags(): void {
	const featureFlagsTabIndex = availableTabs.value.findIndex(
		(tab) => tab.content === FeatureFlagSettings,
	)
	modal.value?.show(undefined, featureFlagsTabIndex >= 0 ? featureFlagsTabIndex : undefined)
}

function showSyncedOptions(): void {
	const syncedOptionsTabIndex = availableTabs.value.findIndex(
		(tab) => tab.content === SyncingSettings,
	)
	modal.value?.show(undefined, syncedOptionsTabIndex >= 0 ? syncedOptionsTabIndex : undefined)
}

function showInstanceDefaults(tab: InstanceDefaultsTab): void {
	const content = {
		sandbox: SandboxSettings,
		java: JavaAndMemorySettings,
		window: WindowSettings,
		hooks: LaunchHooksSettings,
	}[tab]
	const tabIndex = availableTabs.value.findIndex((tab) => tab.content === content)
	modal.value?.show(undefined, tabIndex >= 0 ? tabIndex : undefined)
}

// Noctrinth's own: any tab by its name's message id, for the quick search,
// which also needs the list of tabs it can offer.
const tabContent = ref<HTMLElement>()
const searchTarget = ref<{ tabId: string; anchor: SettingsField['anchor'] }>()
const settingsOpen = ref(false)
const settingsReady = ref(false)

watch(
	[tabContent, searchTarget, settingsReady, () => modal.value?.selectedTab],
	([content, target, ready, tabIndex], _, onCleanup) => {
		if (
			!content ||
			!target ||
			!ready ||
			tabIndex === undefined ||
			availableTabs.value[tabIndex]?.name.id !== target.tabId
		)
			return
		const reveal = () => {
			const field = content.querySelector<HTMLElement>(`[data-settings-search="${target.anchor}"]`)
			if (!field || !modal.value?.scrollContentTo(field)) return
			field.animate(
				[
					{ outline: '2px solid var(--color-brand)', outlineOffset: '4px' },
					{ outline: '2px solid transparent', outlineOffset: '4px' },
				],
				{ duration: 1800, easing: 'steps(1, end)' },
			)
			searchTarget.value = undefined
		}
		const view = content.ownerDocument.defaultView
		if (!view) return
		let frame = 0
		const scheduleReveal = () => {
			view.cancelAnimationFrame(frame)
			frame = view.requestAnimationFrame(reveal)
		}
		const observer = new MutationObserver(scheduleReveal)
		observer.observe(content, { childList: true, subtree: true })
		onCleanup(() => {
			observer.disconnect()
			view.cancelAnimationFrame(frame)
		})
		scheduleReveal()
	},
	{ flush: 'post' },
)

function showTab(id: string, anchor?: SettingsField['anchor']): void {
	const tabIndex = availableTabs.value.findIndex((tab) => tab.name.id === id)
	if (tabIndex < 0 || !modal.value?.setTab(tabIndex)) return
	searchTarget.value = anchor ? { tabId: id, anchor } : undefined
	if (settingsOpen.value) modal.value.openTab(tabIndex)
	else modal.value.show(undefined, tabIndex)
}

function onSettingsHide() {
	settingsOpen.value = false
	settingsReady.value = false
	searchTarget.value = undefined
}

const searchTabs = computed<SettingsTabEntry[]>(() =>
	availableTabs.value.map((tab) => ({
		id: tab.name.id,
		name: tab.name,
		category: tab.category,
		icon: tab.icon,
	})),
)

defineExpose({
	show,
	close,
	showProfile,
	showFeatureFlags,
	showSyncedOptions,
	showInstanceDefaults,
	showTab,
	searchTabs,
})

const { progress, version: downloadingVersion } = injectAppUpdateDownloadProgress()

declare const __NOCTRINTH_VERSION__: string

const { data: appInfo } = useQuery({
	queryKey: ['app-info'],
	networkMode: 'always',
	queryFn: async () => ({
		version:
			(typeof __NOCTRINTH_VERSION__ === 'string' && __NOCTRINTH_VERSION__.trim()) ||
			(await getVersion()),
		osPlatform: getOsPlatform(),
		osVersion: getOsVersion(),
	}),
	staleTime: Infinity,
})

const developerModeMutation = useMutation({
	networkMode: 'always',
	mutationKey: appSettingsKeys.update,
	scope: { id: 'app-settings' },
	mutationFn: async (enabled: boolean) => {
		const settings = await queryClient.fetchQuery(appSettingsQueryOptions())
		const nextSettings = { ...settings, developer_mode: enabled }
		await set(nextSettings)
		return nextSettings
	},
	onMutate: () => queryClient.cancelQueries({ queryKey: appSettingsKeys.all }),
	onSuccess: (settings) => {
		const selectedTab = modal.value ? availableTabs.value[modal.value.selectedTab] : undefined

		queryClient.setQueryData(appSettingsKeys.all, settings)
		appSettings.devMode = settings.developer_mode

		if (modal.value) {
			const selectedTabIndex = selectedTab ? availableTabs.value.indexOf(selectedTab) : -1
			modal.value.setTab(selectedTabIndex >= 0 ? selectedTabIndex : 0)
		}
	},
	onError: handleError,
	onSettled: () => queryClient.invalidateQueries({ queryKey: appSettingsKeys.all }),
})

function devModeCount() {
	if (developerModeMutation.isPending.value) return
	devModeCounter.value++
	if (devModeCounter.value > 5) {
		devModeCounter.value = 0
		developerModeMutation.mutate(!appSettings.devMode)
	}
}

const messages = defineMessages({
	downloading: {
		id: 'app.settings.downloading',
		defaultMessage: 'Downloading v{version}',
	},
	appVersion: {
		id: 'app.settings.app-version',
		defaultMessage: 'Noctrinth {version}',
	},
	macos: {
		id: 'app.settings.operating-system.macos',
		defaultMessage: 'macOS',
	},
	developerModeButtonLabel: {
		id: 'app.settings.developer-mode-button.label',
		defaultMessage: 'Toggle developer mode',
	},
})
</script>
<template>
	<TabbedModal
		ref="modal"
		:tabs="availableTabs"
		:header="formatMessage(commonMessages.settingsLabel)"
		:before-hide="canLeaveCurrentTab"
		:before-tab-change="canLeaveCurrentTab"
		:on-show="() => (settingsOpen = true)"
		:on-after-show="() => (settingsReady = true)"
		:on-hide="onSettingsHide"
		:floating-action-bar-shown="hasUnsavedChanges"
	>
		<template #content="{ tab }">
			<div ref="tabContent" class="flow-root">
				<Suspense>
					<component :is="tab?.content" v-if="tab?.content" />
					<template #fallback><LoadingIndicator class="py-2" /></template>
				</Suspense>
			</div>
		</template>
		<template #floating-action-bar>
			<UnsavedChangesPopup
				ref="unsavedChangesPopup"
				:original="originalUnsavedChangesState"
				:modified="modifiedUnsavedChangesState"
				:saving="savingUnsavedChanges"
				inline
				@reset="resetUnsavedChanges"
				@save="saveUnsavedChanges"
			/>
		</template>
		<template #footer>
			<div class="mt-auto text-secondary text-sm">
				<div v-if="progress > 0 && progress < 1" class="mb-3">
					<p class="m-0 mb-2">
						{{ formatMessage(messages.downloading, { version: downloadingVersion }) }}
					</p>
					<ProgressBar :progress="progress" />
				</div>
				<p v-if="appSettings.devMode" class="text-brand font-semibold m-0 mb-2">
					{{ formatMessage(developerModeEnabled) }}
				</p>
				<div class="flex items-center gap-3">
					<button
						:aria-label="formatMessage(messages.developerModeButtonLabel)"
						:disabled="developerModeMutation.isPending.value"
						class="p-0 m-0 bg-transparent border-none cursor-pointer button-animation"
						:class="{
							'text-brand': appSettings.devMode,
							'text-secondary': !appSettings.devMode,
						}"
						@click="devModeCount"
					>
						<NoctrinthIcon aria-hidden="true" class="w-6 h-6" />
					</button>
					<div v-if="appInfo" class="max-w-[200px]">
						<p class="m-0">
							{{ formatMessage(messages.appVersion, { version: appInfo.version }) }}
						</p>
						<p class="m-0">
							<span v-if="appInfo.osPlatform === 'macos'">{{ formatMessage(messages.macos) }}</span>
							<span v-else class="capitalize">{{ appInfo.osPlatform }}</span>
							{{ appInfo.osVersion }}
						</p>
					</div>
				</div>
			</div>
		</template>
	</TabbedModal>
</template>
