<template>
	<PageHeader :title="instance.name" row-class="md:items-center">
		<template #leading>
			<PageHeaderBackButton
				:label="formatMessage(commonMessages.backButton)"
				:hidden="!browseTransition.active"
				inert
				aria-hidden="true"
			/>
			<Avatar
				:src="iconSrc"
				:alt="instance.name"
				size="64px"
				:tint-by="instance.id"
				pad-transparent-corners
			/>
		</template>

		<template #badges>
			<InstanceHeaderBadges :instance="instance" />
		</template>

		<template #metadata>
			<InstanceHeaderServerMetadata
				v-if="isServerInstance"
				:loading-server-ping="loadingServerPing"
				:players-online="playersOnline"
				:status-online="statusOnline"
				:hosting-status="hostingStatus"
				:ping="ping"
				:minecraft-server="minecraftServer"
				:show-instance-play-time="showInstancePlayTime"
				:playtime-label="playtimeLabel ?? formatMessage(playtimeMessages.neverPlayed)"
			>
				<PageHeaderMetadataFadeItem :shown="browseTransition.active">
					{{ browseHeading }}
				</PageHeaderMetadataFadeItem>
			</InstanceHeaderServerMetadata>
			<PageHeaderMetadata v-else>
				<InstanceMetadataItems
					:instance="instance"
					:show-instance-play-time="showInstancePlayTime"
				/>
				<PageHeaderMetadataFadeItem :shown="browseTransition.active">
					{{ browseHeading }}
				</PageHeaderMetadataFadeItem>
			</PageHeaderMetadata>
		</template>

		<template v-if="!hideActions" #actions>
			<PageHeaderActions :fade-in="browseTransition.arrived" :fade-out="browseTransition.leaving">
				<!--
					Play, Starting, Installing and Stop are one shape that flows between
					them, with the second copy's button running out of it; see
					NoctrinthLaunchButton. What it does not cover keeps upstream's buttons.
				-->
				<NoctrinthLaunchButton
					v-if="launchState"
					:state="launchState"
					:again-visible="playing && !isInstalling"
					:again-disabled="loading"
					:again-busy="playing && loading"
					:labels="launchLabels"
					@play="emit('play')"
					@stop="(event) => emit('stop', event)"
					@again="emit('playAgain')"
				/>
				<Transition v-else name="nm-swap-seq" mode="out-in">
					<Button
						v-if="instance.launch_blocked"
						v-tooltip="formatMessage(messages.lockedPlayTooltip)"
						type="colored"
						color="brand"
						size="xl"
						native-type="button"
						disabled
					>
						<PlayIcon />
						{{ formatMessage(commonMessages.playButton) }}
					</Button>
					<Button
						v-else-if="instance.install_stage !== 'installed'"
						type="colored"
						color="brand"
						size="xl"
						native-type="button"
						@click="emit('repair')"
					>
						<DownloadIcon />
						{{ formatMessage(messages.repair) }}
					</Button>
					<SplitButton
						v-else
						type="colored"
						color="brand"
						size="xl"
						:options="serverPlayOptions"
						:menu-label="formatMessage(messages.launchInstance)"
						@click="emit('playServer')"
					>
						<PlayIcon />
						{{ formatMessage(commonMessages.playButton) }}
					</SplitButton>
				</Transition>

				<Button
					v-for="action in headerPluginActions"
					:key="`${action.pluginId}:${action.actionId}`"
					v-tooltip="action.tooltip"
					type="outlined"
					size="lg"
					native-type="button"
					@click="
						invokePluginAction(action.pluginId, action.actionId, {
							instanceId: instance.id,
							instanceName: instance.name,
							gameVersion: instance.game_version,
							loader: instance.loader,
						})
					"
				>
					{{ action.label }}
				</Button>
				<IconButton
					v-tooltip="formatMessage(messages.instanceSettings)"
					data-guide="instance-settings-btn"
					size="xl"
					:label="formatMessage(messages.instanceSettings)"
					native-type="button"
					@click="emit('settings')"
				>
					<SettingsIcon />
				</IconButton>
				<TeleportOverflowMenu
					data-guide="instance-more-menu"
					type="quiet"
					size="xl"
					:label="formatMessage(messages.moreActions)"
					:tooltip="formatMessage(messages.moreActions)"
					:options="moreActions"
				>
					<MoreVerticalIcon />
				</TeleportOverflowMenu>
			</PageHeaderActions>
		</template>
	</PageHeader>
</template>

<script setup lang="ts">
import type { Labrinth, SharedInstances } from '@modrinth/api-client'
import {
	DownloadIcon,
	MoreVerticalIcon,
	PackageIcon,
	PlayIcon,
	ReportIcon,
	SettingsIcon,
} from '@modrinth/assets'
import { Button, IconButton, SplitButton, TeleportOverflowMenu } from '@modrinth/ui'
import {
	Avatar,
	type ButtonMenuOption,
	commonMessages,
	defineMessages,
	PageHeader,
	PageHeaderActions,
	PageHeaderBackButton,
	PageHeaderMetadata,
	PageHeaderMetadataFadeItem,
	type RouteLinkTransition,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import NoctrinthLaunchButton, { type LaunchState } from '@/components/ui/NoctrinthLaunchButton.vue'
import { instanceBrowseHeadingMessage } from '@/features/browse/use-instance-browse-target'
import InstanceHeaderBadges from '@/features/instances/InstanceHeaderBadges.vue'
import InstanceMetadataItems from '@/features/instances/InstanceMetadataItems.vue'
import { formatPlaytime, playtimeMessages } from '@/features/instances/playtime'
import { useInstanceMenu } from '@/features/instances/use-instance-menu'
import { useHiddenInstances } from '@/features/library/hidden-instances/use-hidden-instances'
import { invokePluginAction, pluginActions } from '@/helpers/noctrinth-plugins'
import type { GameInstance } from '@/helpers/types'

import InstanceHeaderServerMetadata from './instance-page-header-server-metadata.vue'

const headerPluginActions = computed(() =>
	pluginActions.value.filter((a) => a.slot === 'instance-header'),
)

const messages = defineMessages({
	exportModpack: {
		id: 'instance.action.export-modpack',
		defaultMessage: 'Export modpack',
	},
	instanceSettings: {
		id: 'instance.action.settings',
		defaultMessage: 'Instance settings',
	},
	launchInstance: {
		id: 'instance.action.launch-instance',
		defaultMessage: 'Launch instance',
	},
	moreActions: {
		id: 'instance.action.more-actions',
		defaultMessage: 'More actions',
	},
	repair: {
		id: 'instance.action.repair',
		defaultMessage: 'Repair',
	},
	lockedPlayTooltip: {
		id: 'instance.locked.play-tooltip',
		defaultMessage: 'This instance has been locked',
	},
	starting: {
		id: 'instance.action.starting',
		defaultMessage: 'Starting...',
	},
	stopping: {
		id: 'instance.action.stopping',
		defaultMessage: 'Stopping...',
	},
	playAgain: {
		id: 'instance.action.play-again',
		defaultMessage: 'Launch another copy',
	},
})

const props = withDefaults(
	defineProps<{
		instance: GameInstance
		iconSrc?: string | null
		isServerInstance?: boolean
		showInstancePlayTime?: boolean
		timePlayed?: number
		playing?: boolean
		loading?: boolean
		stopping?: boolean
		loadingServerPing?: boolean
		playersOnline?: number
		hostingStatus?: SharedInstances.Instances.v1.OnlineStatus
		statusOnline?: boolean
		ping?: number
		minecraftServer?: Labrinth.Projects.v3.Project['minecraft_server']
		hideActions?: boolean
		browseTransition: RouteLinkTransition
	}>(),
	{
		iconSrc: null,
		isServerInstance: false,
		showInstancePlayTime: false,
		timePlayed: 0,
		playing: false,
		loading: false,
		stopping: false,
		loadingServerPing: false,
		playersOnline: undefined,
		statusOnline: false,
		hostingStatus: undefined,
		ping: undefined,
		minecraftServer: undefined,
	},
)

const emit = defineEmits<{
	repair: []
	stop: [event?: MouseEvent]
	play: []
	playAgain: []
	playServer: []
	settings: []
	openFolder: []
	export: []
	report: [event?: MouseEvent]
}>()

const installingStages = ['installing', 'pack_installing', 'minecraft_installing']

const { formatMessage } = useVIntl()
const { getDuplicateOption, getCreateShortcutOption, getOpenFolderOption, getEditIconOption } =
	useInstanceMenu()
const { getVisibilityOption } = useHiddenInstances()

const browseHeading = computed(() =>
	formatMessage(
		instanceBrowseHeadingMessage(props.browseTransition.route?.query.from === 'worlds'),
	),
)

const isInstalling = computed(() => installingStages.includes(props.instance.install_stage))
const playtimeLabel = computed(() => formatPlaytime(props.timePlayed, formatMessage))

/**
 * Which state the launch button is in, or null where an upstream button stands
 * instead: a locked instance, one to repair, and a server's split button.
 */
const launchState = computed<LaunchState | null>(() => {
	if (props.playing) return props.stopping ? 'stopping' : 'stop'
	if (isInstalling.value) return 'installing'
	if (props.instance.launch_blocked || props.instance.install_stage !== 'installed') return null
	if (props.loading) return 'starting'
	if (props.isServerInstance) return null
	return 'play'
})

const launchLabels = computed(() => ({
	play: formatMessage(commonMessages.playButton),
	starting: formatMessage(messages.starting),
	installing: formatMessage(commonMessages.installingLabel),
	stop: formatMessage(commonMessages.stopButton),
	stopping: formatMessage(messages.stopping),
	again: formatMessage(messages.playAgain),
}))
const serverPlayOptions = computed<ButtonMenuOption[]>(() => [
	{
		id: 'launch_instance',
		label: formatMessage(messages.launchInstance),
		icon: PlayIcon,
		action: () => emit('play'),
	},
])
const moreActions = computed<ButtonMenuOption[]>(() => {
	const actions: ButtonMenuOption[] = [
		getOpenFolderOption(props.instance.id, () => emit('openFolder')),
		getEditIconOption(props.instance),
		getDuplicateOption(props.instance),
	]

	if (!props.instance.launch_blocked) {
		actions.push({
			id: 'export-mrpack',
			label: formatMessage(messages.exportModpack),
			icon: PackageIcon,
			action: () => emit('export'),
		})
	}

	actions.push(getCreateShortcutOption(props.instance), getVisibilityOption(props.instance.id))

	if (props.instance.shared_instance?.role === 'member') {
		actions.push(
			{ type: 'divider' },
			{
				id: 'report-shared-instance',
				label: formatMessage(commonMessages.reportButton),
				icon: ReportIcon,
				tone: 'red',
				action: (event) => emit('report', event),
			},
		)
	}

	return actions
})
</script>
