<script setup lang="ts">
import { ChevronsUpDownIcon, ExternalIcon, FilterIcon, GlobeIcon } from '@modrinth/assets'
import type { ButtonMenuOption, ServerSetupModalHandle } from '@modrinth/ui'
import {
	BrowseInstallHeader,
	BrowsePageLayout,
	BrowseSidebar,
	Button,
	ContextMenu,
	defineMessages,
	LegacyBrowseSidebar,
	ServerInstallSetupModal,
	ServerInstallVersionModal,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import SaveToCollectionModal from '@/components/ui/modal/SaveToCollectionModal.vue'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import InstanceHeaderBadges from '@/features/instances/InstanceHeaderBadges.vue'
import InstanceMetadataItems from '@/features/instances/InstanceMetadataItems.vue'
import { get_loader_versions as getLoaderManifest } from '@/helpers/metadata'
import { browseFiltersHidden } from '@/helpers/noctrinth-browse-ui'

import StickyBrowseHeader from '../StickyBrowseHeader.vue'
import { useAppBrowseManager, useBrowseTags } from '../use-app-browse-manager'
import { useAppBrowseTargets } from '../use-app-browse-targets'

const messages = defineMessages({
	projectActionsLabel: {
		id: 'app.browse.project-actions.label',
		defaultMessage: 'Project actions',
	},
	browseSourceLabel: {
		id: 'app.browse.source.label',
		defaultMessage: 'Source',
	},
	showFiltersLabel: {
		id: 'app.browse.filters.show',
		defaultMessage: 'Show filters',
	},
	hideFiltersLabel: {
		id: 'app.browse.filters.hide',
		defaultMessage: 'Hide filters',
	},
})

const { formatMessage } = useVIntl()
const appSettings = useAppSettings()

const setupModal = ref<ServerSetupModalHandle | null>(null)
const saveToCollectionModal = ref<InstanceType<typeof SaveToCollectionModal> | null>(null)
const browseTags = useBrowseTags()
const targets = useAppBrowseTargets({ setupModal })
const { active, server, target } = targets
const { instance } = targets.instanceTarget
const { serverInstall } = server

await Promise.all([browseTags.ready(), targets.ready()])

const {
	contextMenuRef,
	view,
	browseSource,
	browseSourceOptions,
	curseforgeOffered,
	ftbOffered,
	availablePluginSources,
	activePluginSourceId,
	isFtb,
} = useAppBrowseManager({
	tags: browseTags.tags,
	targets,
	openSaveToCollection: (projectId, projectTitle, event) =>
		saveToCollectionModal.value?.show(projectId, projectTitle, event),
})

const activeBrowseSource = computed(() =>
	browseSourceOptions.value.find((option) => option.value === browseSource.value),
)

const browseSourceMenuOptions = computed<ButtonMenuOption[]>(() =>
	browseSourceOptions.value.map((option) => ({
		id: option.value,
		label: option.label,
		icon: option.icon,
		selected: option.value === browseSource.value,
		action: () => {
			browseSource.value = option.value
		},
	})),
)
</script>

<template>
	<div data-guide="browse-page" class="flex flex-col gap-2 p-6">
		<StickyBrowseHeader v-if="target" class="mb-2">
			<BrowseInstallHeader
				:target="target"
				:selection="serverInstall.selection"
				:skip-leave-prompt="appSettings.skipNonEssentialWarnings"
			>
				<template v-if="!server.isServerContext.value && instance" #badges>
					<InstanceHeaderBadges :instance="instance" />
				</template>
				<template v-if="!server.isServerContext.value && instance" #metadata>
					<InstanceMetadataItems
						:instance="instance"
						:show-instance-play-time="appSettings.showPlayTime"
					/>
				</template>
			</BrowseInstallHeader>
		</StickyBrowseHeader>
		<BrowsePageLayout dense sidebar-to="#sidebar-teleport-target">
			<template
				v-if="
					curseforgeOffered ||
					ftbOffered ||
					availablePluginSources.length > 0 ||
					(!isFtb && !activePluginSourceId)
				"
				#tabs-end
			>
				<Button
					v-if="!isFtb && !activePluginSourceId"
					data-guide="browse-filter-toggle"
					:type="browseFiltersHidden ? 'outlined' : 'base'"
					size="lg"
					:aria-pressed="!browseFiltersHidden"
					@click="browseFiltersHidden = !browseFiltersHidden"
				>
					<FilterIcon aria-hidden="true" />
					<span>{{
						formatMessage(
							browseFiltersHidden ? messages.showFiltersLabel : messages.hideFiltersLabel,
						)
					}}</span>
					<span
						v-if="browseFiltersHidden && view.filters.value.length > 0"
						class="ml-0.5 rounded-full bg-brand-highlight px-1.5 py-0.5 text-[11px] font-semibold text-brand tabular-nums"
					>
						{{ view.filters.value.length }}
					</span>
				</Button>
				<div
					v-if="curseforgeOffered || ftbOffered || availablePluginSources.length > 0"
					data-guide="browse-source"
					class="shrink-0"
				>
					<TeleportOverflowMenu
						type="base"
						size="lg"
						:label="formatMessage(messages.browseSourceLabel)"
						:options="browseSourceMenuOptions"
						:icon-only="false"
						animate-width
					>
						<component
							:is="activeBrowseSource.icon"
							v-if="activeBrowseSource?.icon"
							aria-hidden="true"
						/>
						<span>{{ activeBrowseSource?.label }}</span>
						<ChevronsUpDownIcon aria-hidden="true" />
					</TeleportOverflowMenu>
				</div>
			</template>
			<template v-if="active && !isFtb && !activePluginSourceId" #sidebar>
				<div data-guide="browse-filters">
					<BrowseSidebar
						v-if="appSettings.getFeatureFlag('filter_sidebar_redesign')"
						:locked-by="target?.name"
					/>
					<LegacyBrowseSidebar v-else layout="app" />
				</div>
			</template>
			<template #after>
				<ContextMenu ref="contextMenuRef" :label="formatMessage(messages.projectActionsLabel)">
					<template #open_link="{ option }">
						<GlobeIcon /> {{ option.label }} <ExternalIcon />
					</template>
				</ContextMenu>
				<SaveToCollectionModal ref="saveToCollectionModal" />
			</template>
		</BrowsePageLayout>
		<ServerInstallSetupModal
			v-if="server.isServerContext.value"
			ref="setupModal"
			:server-install="serverInstall"
			:get-project-versions="server.getServerProjectVersions"
			:get-loader-manifest="getLoaderManifest"
		/>
		<ServerInstallVersionModal
			v-if="server.isServerContext.value"
			:server-install="serverInstall"
		/>
	</div>
</template>
