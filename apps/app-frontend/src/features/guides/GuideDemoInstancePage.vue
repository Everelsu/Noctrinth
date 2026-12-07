<script setup lang="ts">
import {
	BoxIcon,
	FolderOpenIcon,
	GlobeIcon,
	ImageIcon,
	TerminalSquareIcon,
	UserPlusIcon,
} from '@modrinth/assets'
import {
	ConsolePageLayout,
	type ContentItem,
	ContentPageLayout,
	NavTabs,
	provideConsoleManager,
	provideContentManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'

import NoctrinthCrashDiagnosis from '@/components/ui/NoctrinthCrashDiagnosis.vue'
import type { CrashFinding } from '@/helpers/noctrinth-crash'
import type { GameInstance } from '@/helpers/types'
import InstancePageHeader from '@/pages/instance/components/page-header/index.vue'

const route = useRoute()
const { formatMessage } = useVIntl()

const activeTab = computed(() => (route.params.tab === 'logs' ? 'logs' : 'content'))

const demoInstance = {
	id: '__guide_demo__',
	name: 'Fabric 1.21.1',
	game_version: '1.21.1',
	loader: 'fabric',
	loader_version: '0.16.9',
	install_stage: 'installed',
	icon_path: null,
	created: new Date().toISOString(),
	modified: new Date().toISOString(),
	last_played: null,
	recent_time_played: 0,
	submitted_time_played: 0,
	groups: [],
	hooks: {},
	memory: null,
	java_path: null,
	extra_launch_args: null,
	custom_env_vars: null,
	force_fullscreen: null,
	game_resolution: null,
	linked_data: null,
	quarantined: false,
	launch_blocked: false,
} as unknown as GameInstance

const tabs = computed(() => [
	{
		label: formatMessage({ id: 'app.instance.tab.content', defaultMessage: 'Content' }),
		href: '/guide-demo',
		icon: BoxIcon,
		shown: true,
	},
	{
		label: formatMessage({ id: 'app.instance.tab.files', defaultMessage: 'Files' }),
		href: '/guide-demo/files',
		icon: FolderOpenIcon,
		shown: true,
	},
	{
		label: formatMessage({ id: 'app.instance.tab.screenshots', defaultMessage: 'Screenshots' }),
		href: '/guide-demo/screenshots',
		icon: ImageIcon,
		shown: true,
	},
	{
		label: formatMessage({ id: 'app.instance.tab.worlds', defaultMessage: 'Worlds' }),
		href: '/guide-demo/worlds',
		icon: GlobeIcon,
		shown: true,
	},
	{
		label: formatMessage({ id: 'app.instance.tab.logs', defaultMessage: 'Logs' }),
		href: '/guide-demo/logs',
		icon: TerminalSquareIcon,
		shown: true,
	},
	{
		label: formatMessage({ id: 'app.instance.tab.share', defaultMessage: 'Share' }),
		href: '/guide-demo/share',
		icon: UserPlusIcon,
		shown: true,
	},
])

const demoItems = ref<ContentItem[]>([
	{
		id: 'mods/sodium-fabric-0.6.5+mc1.21.1.jar',
		file_name: 'sodium-fabric-0.6.5+mc1.21.1.jar',
		project_type: 'mod',
		enabled: true,
		has_update: false,
		update_version_id: null,
		project: {
			id: 'AANobbMI',
			slug: 'sodium',
			title: 'Sodium',
			icon_url: null,
		},
		version: {
			id: 'demo-v1',
			version_number: 'mc1.21.1-0.6.5-fabric',
			file_name: 'sodium-fabric-0.6.5+mc1.21.1.jar',
		},
		owner: {
			id: 'jellysquid3',
			name: 'jellysquid3',
			type: 'user',
		},
	},
	{
		id: 'mods/iris-fabric-1.8.1+mc1.21.1.jar',
		file_name: 'iris-fabric-1.8.1+mc1.21.1.jar',
		project_type: 'mod',
		enabled: true,
		has_update: true,
		update_version_id: 'demo-v2-new',
		project: {
			id: 'YL57xq9U',
			slug: 'iris',
			title: 'Iris Shaders',
			icon_url: null,
		},
		version: {
			id: 'demo-v2',
			version_number: '1.8.1+1.21.1-fabric',
			file_name: 'iris-fabric-1.8.1+mc1.21.1.jar',
		},
		owner: {
			id: 'coderbot',
			name: 'coderbot',
			type: 'user',
		},
	},
	{
		id: 'mods/jei-1.21.1-fabric-19.21.0.jar',
		file_name: 'jei-1.21.1-fabric-19.21.0.jar',
		project_type: 'mod',
		enabled: true,
		has_update: false,
		update_version_id: null,
		project: {
			id: 'u6dRKJwZ',
			slug: 'jei',
			title: 'Just Enough Items (JEI)',
			icon_url: null,
		},
		version: {
			id: 'demo-v3',
			version_number: '19.21.0',
			file_name: 'jei-1.21.1-fabric-19.21.0.jar',
		},
		owner: {
			id: 'mezz',
			name: 'mezz',
			type: 'user',
		},
	},
])

provideContentManager({
	items: demoItems,
	loading: ref(false),
	error: ref(null),
	managedContent: ref(null),
	isPackLocked: ref(false),
	isBusy: ref(false),
	contentTypeLabel: ref(
		formatMessage({ id: 'app.instance.content.type.project', defaultMessage: 'project' }),
	),
	currentGameVersion: ref('1.21.1'),
	currentLoader: ref('fabric'),
	toggleEnabled: async (item) => {
		item.enabled = !item.enabled
	},
	deleteItem: async () => {},
	refresh: async () => {},
	browse: () => {},
	uploadFiles: () => {},
	hasUpdateSupport: true,
	updateItem: () => {},
	mapToTableItem: (item) => ({
		id: item.id,
		project: item.project,
		projectType: item.project_type,
		version: item.version,
		owner: item.owner,
		enabled: item.enabled,
		hasUpdate: item.has_update,
		hideSwitchVersion: false,
	}),
})

const demoLogLines = ref([
	{
		text: '[20:14:02] [main/INFO]: Loading Minecraft 1.21.1 with Fabric Loader 0.16.9',
		level: 'info' as const,
	},
	{
		text: '[20:14:02] [main/INFO]: Loading 3 mods: sodium 0.6.5, iris 1.8.1, jei 19.21.0',
		level: 'info' as const,
	},
	{
		text: '[20:14:04] [Render thread/WARN]: Allocated memory is low for current render distance (16 chunks)',
		level: 'warn' as const,
	},
	{
		text: '[20:14:09] [Server thread/ERROR]: java.lang.OutOfMemoryError: Java heap space',
		level: 'error' as const,
	},
	{
		text: '[20:14:09] [main/ERROR]: Process exited with code 1.',
		level: 'error' as const,
	},
])

const demoLogSources = computed(() => [
	{
		id: 'live',
		name: formatMessage({ id: 'app.instance.logs.live', defaultMessage: 'Live Log' }),
		live: true,
	},
	{
		id: 'latest.log',
		name: 'latest.log',
		live: false,
	},
])

provideConsoleManager({
	logLines: demoLogLines,
	logSources: demoLogSources,
	activeLogSourceIndex: ref(0),
	showCommandInput: false,
	loading: ref(false),
	onClear: () => {},
	shareDisabled: ref(true),
	emptyStateType: 'instance',
})

const demoFindings: CrashFinding[] = [
	{
		rule: 'out_of_memory_heap',
		severity: 'critical',
		source: 'log',
		source_name: 'latest.log',
		evidence: 'java.lang.OutOfMemoryError: Java heap space',
		values: {},
	},
]
</script>

<template>
	<div class="flex h-full flex-col">
		<div class="p-6 pr-2 pb-4 shrink-0">
			<div data-guide="instance-header">
				<InstancePageHeader
					:instance="demoInstance"
					:icon-src="undefined"
					:is-server-instance="false"
					:show-instance-play-time="false"
					:time-played="0"
					:playing="false"
					:loading="false"
					:stopping="false"
					:loading-server-ping="false"
					:players-online="0"
					:status-online="false"
					:can-hide-from-library="false"
					:hidden-from-library="false"
				/>
			</div>
		</div>

		<div class="px-6 shrink-0">
			<NavTabs data-guide="instance-tabs" :links="tabs" />
		</div>

		<div class="p-6 pt-4 flex min-h-0 flex-1 flex-col overflow-y-auto">
			<div
				v-if="activeTab === 'logs'"
				data-guide="instance-logs"
				class="flex h-full min-h-0 min-w-0 flex-col gap-3"
			>
				<div data-guide="instance-logs-diagnosis">
					<NoctrinthCrashDiagnosis
						instance-id="__guide_demo__"
						:findings="demoFindings"
						collapsible
					/>
				</div>
				<ConsolePageLayout />
			</div>

			<div v-else data-guide="instance-content">
				<ContentPageLayout />
			</div>
		</div>
	</div>
</template>
