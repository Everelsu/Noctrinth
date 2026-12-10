<script setup lang="ts">
import { defineMessages, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

import type { NoctrinthPluginManifest } from '@/helpers/noctrinth-plugins/types'

const props = defineProps<{ manifest: NoctrinthPluginManifest }>()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	permissionsDomains: {
		id: 'app.plugins.permissions.domains',
		defaultMessage: 'Network: {domains}',
	},
	permissionsEvents: {
		id: 'app.plugins.permissions.events',
		defaultMessage: 'Events: {events}',
	},
	permissionsInstances: {
		id: 'app.plugins.permissions.instances',
		defaultMessage: 'Instances: {perms}',
	},
	permissionsUi: {
		id: 'app.plugins.permissions.ui',
		defaultMessage: 'UI: {perms}',
	},
	permissionsFiles: {
		id: 'app.plugins.permissions.files',
		defaultMessage: 'Files: {perms}',
	},
	permissionsFullAccess: {
		id: 'app.plugins.permissions.full-access',
		defaultMessage: 'Full access',
	},
	themeCss: {
		id: 'app.plugins.permissions.theme-css',
		defaultMessage: 'Can apply CSS to the launcher interface',
	},
	none: {
		id: 'app.plugins.permissions.none',
		defaultMessage: 'No additional permissions requested.',
	},
	scope: {
		id: 'app.plugins.permissions.scope',
		defaultMessage: 'This report covers the plugin manifest only.',
	},
})

const permissions = computed(() => {
	const declared = props.manifest.permissions
	const rows = [
		{
			id: 'network',
			text:
				declared?.domains?.length &&
				formatMessage(messages.permissionsDomains, { domains: declared.domains.join(', ') }),
		},
		{
			id: 'events',
			text:
				declared?.events?.length &&
				formatMessage(messages.permissionsEvents, { events: declared.events.join(', ') }),
		},
		{
			id: 'instances',
			text:
				declared?.instances?.length &&
				formatMessage(messages.permissionsInstances, { perms: declared.instances.join(', ') }),
		},
		{
			id: 'files',
			text:
				declared?.files?.length &&
				formatMessage(messages.permissionsFiles, { perms: declared.files.join(', ') }),
		},
		{
			id: 'ui',
			text:
				declared?.ui?.length &&
				formatMessage(messages.permissionsUi, { perms: declared.ui.join(', ') }),
		},
		{ id: 'css', text: props.manifest.styles?.length && formatMessage(messages.themeCss) },
		{
			id: 'full-access',
			text: declared?.fullAccess && formatMessage(messages.permissionsFullAccess),
		},
	]
	return rows.filter((row) => row.text)
})
</script>

<template>
	<div class="flex min-w-0 flex-col gap-2 text-sm">
		<ul v-if="permissions.length" class="m-0 flex list-none flex-col gap-1 p-0">
			<li
				v-for="permission in permissions"
				:key="permission.id"
				class="break-words rounded-lg bg-surface-2 px-3 py-2"
				:class="{ 'font-semibold text-orange': permission.id === 'full-access' }"
			>
				{{ permission.text }}
			</li>
		</ul>
		<p v-else class="m-0 text-primary">{{ formatMessage(messages.none) }}</p>
		<p class="m-0 text-xs text-secondary">{{ formatMessage(messages.scope) }}</p>
	</div>
</template>
