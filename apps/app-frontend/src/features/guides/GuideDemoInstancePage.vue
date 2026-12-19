<script setup lang="ts">
import { BoxIcon, TerminalSquareIcon } from '@modrinth/assets'
import {
	ConsolePageLayout,
	ContentTable,
	type ContentTableItem,
	NavTabs,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'

import NoctrinthCrashDiagnosis from '@/components/ui/NoctrinthCrashDiagnosis.vue'
import type { CrashFinding } from '@/helpers/noctrinth-crash'
import type { GameInstance } from '@/helpers/types'
import InstancePageHeader from '@/pages/instance/components/page-header/index.vue'

import { guideMessages } from './guide-messages'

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
		label: formatMessage({ id: 'app.instance.tab.logs', defaultMessage: 'Logs' }),
		href: '/guide-demo/logs',
		icon: TerminalSquareIcon,
		shown: true,
	},
])

const demoItems: ContentTableItem[] = [
	{
		id: 'P7dR8mSH',
		projectType: 'mod',
		project: {
			id: 'P7dR8mSH',
			slug: 'fabric-api',
			title: 'Fabric API',
			icon_url: 'https://cdn.modrinth.com/data/P7dR8mSH/icon.png',
		},
		version: {
			id: '4AkOEqGy',
			version_number: '0.115.6+1.21.1',
			file_name: 'fabric-api-0.115.6+1.21.1.jar',
		},
	},
	{
		id: 'YL57xq9U',
		projectType: 'mod',
		project: {
			id: 'YL57xq9U',
			slug: 'iris',
			title: 'Iris Shaders',
			icon_url:
				'https://cdn.modrinth.com/data/YL57xq9U/18d0e7f076d3d6ed5bedd472b853909aac5da202_96.webp',
		},
		version: {
			id: 'IzngD3Cy',
			version_number: '1.8.1+1.21.1-fabric',
			file_name: 'iris-fabric-1.8.1+mc1.21.1.jar',
		},
	},
	{
		id: 'mOgUt4GM',
		projectType: 'mod',
		project: {
			id: 'mOgUt4GM',
			slug: 'modmenu',
			title: 'Mod Menu',
			icon_url:
				'https://cdn.modrinth.com/data/mOgUt4GM/5a20ed1450a0e1e79a1fe04e61bb4e5878bf1d20.png',
		},
		version: {
			id: 'YIfqIJ8q',
			version_number: '11.0.3',
			file_name: 'modmenu-11.0.3.jar',
		},
	},
	{
		id: 'AANobbMI',
		projectType: 'mod',
		project: {
			id: 'AANobbMI',
			slug: 'sodium',
			title: 'Sodium',
			icon_url:
				'https://cdn.modrinth.com/data/AANobbMI/295862f4724dc3f78df3447ad6072b2dcd3ef0c9_96.webp',
		},
		version: {
			id: 'r9o9ggVu',
			version_number: 'mc1.21.1-0.6.1-fabric',
			file_name: 'sodium-fabric-0.6.1+mc1.21.1.jar',
		},
	},
]

const demoLogLines = ref([
	{
		text: '[20:14:02] [main/INFO]: Loading Minecraft 1.21.1 with Fabric Loader 0.16.9',
		level: 'info' as const,
	},
	{
		text: `[20:14:02] [main/INFO]: Loading ${demoItems.length} mods: ${demoItems.map(({ project }) => project.slug).join(', ')}`,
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

const demoLogSources = ref([{ id: 'latest.log', name: 'latest.log', live: false }])

provideConsoleManager({
	logLines: demoLogLines,
	logSources: demoLogSources,
	activeLogSourceIndex: ref(0),
	showCommandInput: false,
	loading: ref(false),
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
			<p class="m-0 mb-3 text-sm font-medium text-secondary">
				{{ formatMessage(guideMessages.demoLabel) }}
			</p>
			<div data-guide="instance-header">
				<InstancePageHeader :instance="demoInstance" hide-actions />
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
						permanent
					/>
				</div>
				<ConsolePageLayout hide-share />
			</div>

			<div v-else data-guide="instance-content">
				<ContentTable
					:sections="[{ id: 'content', items: demoItems }]"
					:columns="{ version: true }"
					:virtualized="false"
				/>
			</div>
		</div>
	</div>
</template>
