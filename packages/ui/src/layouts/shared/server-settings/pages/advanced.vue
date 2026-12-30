<template>
	<div class="relative h-full w-full">
		<ConfirmModal
			ref="rollSftpModal"
			:title="formatMessage(messages.rollCredentialsModalTitle)"
			:description="formatMessage(messages.rollCredentialsModalDescription)"
			:proceed-label="formatMessage(messages.rollCredentials)"
			:proceed-icon="RefreshCwIcon"
			:markdown="false"
			@proceed="confirmRollSftp"
		/>

		<div class="flex h-full w-full flex-col gap-4">
			<div class="flex flex-col gap-6">
				<!-- Local server hardware & folder section -->
				<div v-if="isLocalServer" class="flex flex-col gap-6">
					<div class="flex flex-col gap-2">
						<div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
							<span class="text-lg font-semibold text-contrast">
								{{ formatMessage(messages.localFolderTitle) }}
							</span>
							<Button class="!w-full sm:!w-auto" @click="openLocalFolder">
								<FolderOpenIcon class="h-5 w-5" aria-hidden="true" />
								{{ formatMessage(messages.openFolderButton) }}
							</Button>
						</div>
						<div
							class="card-surface flex flex-col gap-2.5 border-surface-5 p-4"
							:class="{ 'bg-surface-2': !isApp, 'shadow-none': isApp }"
						>
							<Button
								native-type="button"
								size="lg"
								class="w-full !justify-between text-left"
								:disabled="!localConfig?.directory"
								@click="copyToClipboard('Server folder', localConfig?.directory)"
							>
								<span class="min-w-0 truncate font-mono text-sm font-semibold text-primary">
									{{ localConfig?.directory ?? '' }}
								</span>
								<ClipboardCopyIcon class="size-5 shrink-0 text-secondary" aria-hidden="true" />
							</Button>
						</div>
					</div>

					<div class="flex flex-col gap-2.5">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<label for="local-server-memory-mib" class="text-lg font-semibold text-contrast">
								{{ formatMessage(messages.localMemoryTitle) }}
							</label>
						</div>
						<div
							class="card-surface flex flex-col gap-3 border-surface-5 p-4"
							:class="{ 'bg-surface-2': !isApp, 'shadow-none': isApp }"
						>
							<div class="flex flex-wrap items-center gap-3">
								<Slider
									v-model="localMemoryMib"
									:min="512"
									:max="localMaxMemoryMib"
									:step="256"
									unit="MiB"
									class="min-w-[200px] flex-1"
								/>
								<Input
									id="local-server-memory-mib"
									v-model="localMemoryMib"
									type="number"
									:min="512"
									:max="localMaxMemoryMib"
									:step="256"
									wrapper-class="w-32"
								/>
							</div>
							<span class="text-sm text-secondary">
								{{
									formatMessage(messages.localMemoryDescription, {
										max: localMaxMemoryMib,
									})
								}}
							</span>
						</div>
					</div>
				</div>

				<!-- SFTP section -->
				<div v-else class="flex flex-col gap-2">
					<div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
						<span class="text-lg font-semibold text-contrast">SFTP</span>
						<div class="flex w-full flex-col gap-2 sm:w-auto sm:flex-row">
							<Button
								v-tooltip="sftpRollTooltip"
								class="!w-full sm:!w-auto"
								:disabled="!canWriteFiles || isRollingSftp"
								:loading="isRollingSftp"
								@click="showRollSftpModal"
							>
								<RefreshCwIcon class="h-5 w-5" />
								{{ formatMessage(messages.rollCredentials) }}
							</Button>
							<ButtonLink
								v-tooltip="sftpActionTooltip"
								class="!w-full sm:!w-auto"
								:class="{ 'opacity-60': !canWriteFiles }"
								:href="canWriteFiles ? sftpUrl : undefined"
								:aria-disabled="!canWriteFiles"
								target="_blank"
								@click="handleSftpLaunchClick"
							>
								<ExternalIcon class="h-5 w-5" />
								{{ formatMessage(hostingMessages.launchSftp) }}
							</ButtonLink>
						</div>
					</div>

					<div
						class="card-surface flex flex-col gap-2.5 border-surface-5 p-4"
						:class="{ 'bg-surface-2': !isApp, 'shadow-none': isApp }"
					>
						<span class="text-lg font-semibold text-contrast">{{
							formatMessage(hostingMessages.serverAddress)
						}}</span>
						<Button
							v-tooltip="sftpCopyTooltip('Copy SFTP server address')"
							native-type="button"
							size="lg"
							class="w-full !justify-between text-left"
							:disabled="!canWriteFiles"
							@click="copyToClipboard('Server address', server?.sftp_host)"
						>
							<span class="min-w-0 truncate text-base font-semibold text-primary">
								{{ server?.sftp_host }}
							</span>
							<ClipboardCopyIcon class="size-5 shrink-0 text-secondary" aria-hidden="true" />
						</Button>
						<div class="flex flex-col gap-2 sm:mt-0 sm:flex-row">
							<div class="flex w-full flex-col justify-center gap-2">
								<span class="text-lg font-semibold text-contrast">{{
									formatMessage(hostingMessages.username)
								}}</span>
								<Button
									v-tooltip="sftpCopyTooltip('Copy SFTP username')"
									native-type="button"
									size="lg"
									class="w-full !justify-between text-left"
									:disabled="!canWriteFiles"
									@click="copyToClipboard('Username', server?.sftp_username)"
								>
									<span class="min-w-0 truncate text-base font-semibold text-primary">
										{{ server?.sftp_username }}
									</span>
									<ClipboardCopyIcon class="size-5 shrink-0 text-secondary" aria-hidden="true" />
								</Button>
							</div>
							<div class="flex w-full flex-col justify-center gap-2">
								<span class="text-lg font-semibold text-contrast">{{
									formatMessage(hostingMessages.password)
								}}</span>
								<div class="flex items-center gap-1.5">
									<Button
										v-tooltip="sftpCopyTooltip('Copy SFTP password')"
										native-type="button"
										size="lg"
										class="min-w-0 grow !justify-between text-left"
										:disabled="!canWriteFiles"
										@click="copyToClipboard('Password', server?.sftp_password)"
									>
										<span class="min-w-0 truncate text-base font-semibold text-primary">
											{{
												showPassword
													? server?.sftp_password
													: '*'.repeat(server?.sftp_password?.length ?? 0)
											}}
										</span>
										<ClipboardCopyIcon class="size-5 shrink-0 text-secondary" aria-hidden="true" />
									</Button>
									<IconButton
										v-tooltip="passwordVisibilityTooltip"
										:label="passwordVisibilityTooltip"
										size="lg"
										:disabled="!canWriteFiles"
										@click="togglePasswordVisibility"
									>
										<EyeIcon v-if="showPassword" />
										<EyeOffIcon v-else />
									</IconButton>
								</div>
							</div>
						</div>
					</div>
				</div>

				<!-- Startup command section -->
				<div class="flex flex-col gap-2.5">
					<div class="flex min-h-10 items-center justify-between gap-4">
						<label for="startup-command-field" class="mb-0.5 flex flex-col gap-2">
							<span class="text-lg font-semibold text-contrast">{{
								formatMessage(hostingMessages.command)
							}}</span>
						</label>
						<Button
							v-if="startupCommand !== defaultStartupCommand"
							v-tooltip="advancedActionTooltip"
							type="quiet"
							:disabled="
								isStartupLoading ||
								startupCommand === defaultStartupCommand ||
								!canUseAdvancedSettings
							"
							class="relative shrink-0"
							@click="resetToDefault"
						>
							<UpdatedIcon class="h-5 w-5" />
							{{ formatMessage(hostingMessages.defaultValue) }}
						</Button>
					</div>
					<div class="relative">
						<Textarea
							id="startup-command-field"
							v-model="startupCommand"
							v-tooltip="advancedActionTooltip"
							resize="vertical"
							input-class="font-mono field-sizing-content"
							:disabled="isStartupLoading || !canUseAdvancedSettings"
						/>
						<div
							v-if="isStartupLoading"
							class="bg-bg/50 absolute inset-0 flex items-center justify-center rounded-xl"
						>
							<SpinnerIcon class="h-6 w-6 animate-spin text-secondary" />
						</div>
					</div>
					<div v-if="isLocalServer" class="flex flex-wrap gap-2">
						<Button size="sm" type="outlined" @click="applyJvmPreset('default')">
							{{ formatMessage(messages.jvmPresetDefault) }}
						</Button>
						<Button size="sm" type="outlined" @click="applyJvmPreset('aikar')">
							{{ formatMessage(messages.jvmPresetAikar) }}
						</Button>
						<Button size="sm" type="outlined" @click="applyJvmPreset('zgc')">
							{{ formatMessage(messages.jvmPresetZgc) }}
						</Button>
					</div>
					<span> {{ formatMessage(hostingMessages.commandDescription) }} </span>
				</div>

				<!-- Java version section -->
				<div class="flex flex-col gap-2.5">
					<div class="flex flex-col gap-2">
						<span class="text-lg font-semibold text-contrast">{{
							formatMessage(hostingMessages.java)
						}}</span>
					</div>
					<div class="relative max-w-xs">
						<Combobox
							:id="'java-version-field'"
							v-model="javaVersion"
							v-tooltip="advancedActionTooltip"
							name="java-version"
							:options="displayedJavaVersions"
							:display-value="javaVersionLabel ?? 'Java Version'"
							:disabled="isStartupLoading || !canUseAdvancedSettings"
							trigger-type="base"
						>
							<template #dropdown-footer>
								<button
									class="flex w-full cursor-pointer items-center justify-center gap-1.5 border-0 border-t border-surface-5 bg-transparent py-3 text-center text-sm font-semibold text-secondary transition-colors hover:text-contrast"
									@mousedown.prevent
									@click="showAllVersions = !showAllVersions"
								>
									<EyeOffIcon v-if="showAllVersions" class="size-4" />
									<EyeIcon v-else class="size-4" />
									{{
										showAllVersions
											? formatMessage(hostingMessages.hideExtra)
											: formatMessage(hostingMessages.showAll)
									}}
								</button>
							</template>
						</Combobox>
						<div
							v-if="isStartupLoading"
							class="bg-bg/50 absolute inset-0 flex items-center justify-center rounded-xl"
						>
							<SpinnerIcon class="h-5 w-5 animate-spin text-secondary" />
						</div>
					</div>
					<span> {{ formatMessage(hostingMessages.javaDescription) }} </span>
				</div>

				<!-- Custom Java executable path (local servers) / Java runtime vendor (cloud) -->
				<div v-if="isLocalServer" class="flex flex-col gap-2.5">
					<label for="local-java-path" class="text-lg font-semibold text-contrast">
						{{ formatMessage(messages.localJavaPathTitle) }}
					</label>
					<Input
						id="local-java-path"
						v-model="localJavaPath"
						wrapper-class="w-full max-w-xl"
						:placeholder="formatMessage(messages.localJavaPathPlaceholder)"
					/>
					<span class="text-sm text-secondary">
						{{ formatMessage(messages.localJavaPathDescription) }}
					</span>
				</div>
				<div v-else class="flex flex-col gap-2.5">
					<div class="flex flex-col gap-2">
						<span class="text-lg font-semibold text-contrast">{{
							formatMessage(hostingMessages.runtime)
						}}</span>
					</div>
					<div class="relative max-w-xs">
						<Combobox
							:id="'runtime-field'"
							v-model="jreVendor"
							v-tooltip="advancedActionTooltip"
							name="runtime"
							:options="JRE_VENDORS"
							:display-value="jreVendorLabel ?? 'Runtime'"
							:disabled="isStartupLoading || !canUseAdvancedSettings"
							trigger-type="base"
						/>
						<div
							v-if="isStartupLoading"
							class="bg-bg/50 absolute inset-0 flex items-center justify-center rounded-xl"
						>
							<SpinnerIcon class="h-5 w-5 animate-spin text-secondary" />
						</div>
					</div>
					<span> {{ formatMessage(hostingMessages.runtimeDescription) }} </span>
				</div>
			</div>
		</div>
		<SaveBanner
			:is-visible="!!hasUnsavedChanges || isPending"
			:has-errors="isLocalServer && localMemoryInvalid"
			:server-id="serverId"
			:is-updating="isPending"
			:restart="isLocalServer"
			:save="saveStartup"
			:reset="resetStartup"
		/>
	</div>
</template>

<script setup lang="ts">
import type { Archon } from '@modrinth/api-client'
import {
	ClipboardCopyIcon,
	ExternalIcon,
	EyeIcon,
	EyeOffIcon,
	FolderOpenIcon,
	RefreshCwIcon,
	SpinnerIcon,
	UpdatedIcon,
} from '@modrinth/assets'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'

import { Combobox, ConfirmModal, Textarea } from '#ui/components'
import { Button, ButtonLink, IconButton } from '#ui/components/base/buttons'
import { Input } from '#ui/components/base/inputs'
import Slider from '#ui/components/base/Slider.vue'
import SaveBanner from '#ui/components/servers/SaveBanner.vue'
import { hostingMessages } from '#ui/composables/hosting-messages'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { useServerPermissions } from '#ui/composables/server-permissions'
import { injectServerSettings } from '#ui/layouts/shared/server-settings/providers/server-settings'
import {
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
} from '#ui/providers'

const { addNotification } = injectNotificationManager()
const { server, serverId, worldId } = injectModrinthServerContext()
const { isApp } = injectServerSettings()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const { formatMessage } = useVIntl()
const { canUseAdvancedSettings, canWriteFiles, permissionDeniedMessage } = useServerPermissions()

const messages = defineMessages({
	rollCredentials: {
		id: 'servers.settings.advanced.sftp.roll-credentials',
		defaultMessage: 'Rotate credentials',
	},
	rollCredentialsModalTitle: {
		id: 'servers.settings.advanced.sftp.roll-credentials-modal-title',
		defaultMessage: 'Rotate credentials',
	},
	rollCredentialsModalDescription: {
		id: 'servers.settings.advanced.sftp.roll-credentials-modal-description',
		defaultMessage: 'The previous username and password will stop working.',
	},
	rollCredentialsSuccessTitle: {
		id: 'servers.settings.advanced.sftp.roll-credentials-success-title',
		defaultMessage: 'SFTP credentials rotated',
	},
	rollCredentialsSuccessText: {
		id: 'servers.settings.advanced.sftp.roll-credentials-success-text',
		defaultMessage: 'Your SFTP username and password have been regenerated.',
	},
	rollCredentialsErrorTitle: {
		id: 'servers.settings.advanced.sftp.roll-credentials-error-title',
		defaultMessage: 'Failed to rotate SFTP credentials',
	},
	rollCredentialsErrorText: {
		id: 'servers.settings.advanced.sftp.roll-credentials-error-text',
		defaultMessage: 'Please try again later.',
	},
	localFolderTitle: {
		id: 'servers.settings.advanced.local.folder.title',
		defaultMessage: 'Server folder',
	},
	openFolderButton: {
		id: 'servers.settings.advanced.local.folder.open',
		defaultMessage: 'Open folder',
	},
	localMemoryTitle: {
		id: 'servers.settings.advanced.local.memory.title',
		defaultMessage: 'Memory allocation (RAM)',
	},
	localMemoryDescription: {
		id: 'servers.settings.advanced.local.memory.description',
		defaultMessage:
			'Maximum RAM allocated to this local server (up to {max} MiB). Restart the server after changing.',
	},
	saveMemoryButton: {
		id: 'servers.settings.advanced.local.memory.save',
		defaultMessage: 'Save',
	},
	saveMemorySuccessTitle: {
		id: 'servers.settings.advanced.local.memory.saved-title',
		defaultMessage: 'Memory limit updated',
	},
	localJavaPathTitle: {
		id: 'servers.settings.advanced.local.java-path.title',
		defaultMessage: 'Custom Java executable (optional)',
	},
	localJavaPathPlaceholder: {
		id: 'servers.settings.advanced.local.java-path.placeholder',
		defaultMessage: 'Leave empty to use launcher-managed Java automatically',
	},
	localJavaPathDescription: {
		id: 'servers.settings.advanced.local.java-path.description',
		defaultMessage:
			'Full path to a specific java / javaw executable if you want to override the auto-selected JRE.',
	},
	jvmPresetDefault: {
		id: 'servers.settings.advanced.local.jvm-preset.default',
		defaultMessage: 'Default flags',
	},
	jvmPresetAikar: {
		id: 'servers.settings.advanced.local.jvm-preset.aikar',
		defaultMessage: "Aikar's Flags (G1GC)",
	},
	jvmPresetZgc: {
		id: 'servers.settings.advanced.local.jvm-preset.zgc',
		defaultMessage: 'Generational ZGC (Java 21+)',
	},
})

const isLocalServer = computed(() => serverId.startsWith('local-'))
const localHelper = client.archon.servers_v0 as unknown as {
	openLocalFolder?: (id: string) => Promise<void>
	getLocalConfig?: (id: string) => Promise<{
		directory: string
		memoryMib: number
		maxMemoryMib: number
		port: number
		allowNetwork: boolean
		javaMajor: number
		javaPath?: string | null
		lanIp: string | null
		running: boolean
	}>
	updateLocalConfig?: (
		id: string,
		patch: { memoryMib?: number; javaPath?: string },
	) => Promise<void>
}

const { data: localConfig, refetch: refetchLocalConfig } = useQuery({
	queryKey: ['servers', 'local-config', serverId] as const,
	queryFn: () => localHelper.getLocalConfig!(serverId),
	enabled: computed(() => isLocalServer.value && Boolean(localHelper.getLocalConfig)),
})

const localMemoryMib = ref<number>(2048)
const localJavaPath = ref<string>('')
const localMaxMemoryMib = computed(() => Math.max(2048, localConfig.value?.maxMemoryMib ?? 8192))

watch(
	localConfig,
	(cfg) => {
		if (cfg) {
			localMemoryMib.value = cfg.memoryMib
			localJavaPath.value = cfg.javaPath ?? ''
		}
	},
	{ immediate: true },
)

const localMemoryChanged = computed(
	() => localConfig.value !== undefined && localMemoryMib.value !== localConfig.value.memoryMib,
)
const localJavaPathChanged = computed(
	() =>
		localConfig.value !== undefined &&
		localJavaPath.value.trim() !== (localConfig.value.javaPath ?? '').trim(),
)
const localMemoryInvalid = computed(
	() =>
		!Number.isInteger(localMemoryMib.value) ||
		localMemoryMib.value < 512 ||
		localMemoryMib.value > localMaxMemoryMib.value,
)

function openLocalFolder() {
	void localHelper.openLocalFolder?.(serverId)
}

function applyJvmPreset(preset: 'default' | 'aikar' | 'zgc') {
	if (preset === 'default') {
		startupCommand.value = ''
	} else if (preset === 'aikar') {
		startupCommand.value =
			'-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1'
	} else {
		startupCommand.value = '-XX:+UseZGC -XX:+ZGenerational -XX:+AlwaysPreTouch'
	}
}

const showPassword = ref(false)
const rollSftpModal = ref<InstanceType<typeof ConfirmModal>>()
const sftpUrl = computed(() => `sftp://${server.value?.sftp_username}@${server.value?.sftp_host}`)
const advancedActionTooltip = computed(() =>
	canUseAdvancedSettings.value ? undefined : permissionDeniedMessage.value,
)
const sftpActionTooltip = computed(() =>
	canWriteFiles.value
		? 'This button only works with compatible SFTP clients (e.g. WinSCP)'
		: permissionDeniedMessage.value,
)
const sftpRollTooltip = computed(() =>
	canWriteFiles.value ? undefined : permissionDeniedMessage.value,
)
const sftpCopyTooltip = (label: string) =>
	canWriteFiles.value ? label : permissionDeniedMessage.value
const passwordVisibilityTooltip = computed(() =>
	canWriteFiles.value
		? showPassword.value
			? formatMessage(hostingMessages.hidePassword)
			: formatMessage(hostingMessages.showPassword)
		: permissionDeniedMessage.value,
)

function handleSftpLaunchClick(event: MouseEvent) {
	if (canWriteFiles.value) return
	event.preventDefault()
}

function applySftpCredentials(credentials: Archon.Servers.v1.SftpCredentials) {
	queryClient.setQueryData<Archon.Servers.v0.Server>(['servers', 'detail', serverId], (current) =>
		current ? { ...current, ...credentials } : current,
	)
	queryClient.setQueryData<Archon.Servers.v1.ServerFull>(
		['servers', 'v1', 'detail', serverId],
		(current) => (current ? { ...current, ...credentials } : current),
	)
}

const { mutate: rollSftpMutation, isPending: isRollingSftp } = useMutation({
	mutationFn: () => client.archon.servers_v1.rollSftp(serverId),
	onSuccess: (credentials) => {
		applySftpCredentials(credentials)
		addNotification({
			type: 'success',
			title: formatMessage(messages.rollCredentialsSuccessTitle),
			text: formatMessage(messages.rollCredentialsSuccessText),
		})
	},
	onError: (error) => {
		console.error(error)
		addNotification({
			type: 'error',
			title: formatMessage(messages.rollCredentialsErrorTitle),
			text: formatMessage(messages.rollCredentialsErrorText),
		})
	},
})

function showRollSftpModal() {
	if (!canWriteFiles.value || isRollingSftp.value) return
	rollSftpModal.value?.show()
}

function confirmRollSftp() {
	if (!canWriteFiles.value) return
	rollSftpMutation()
}

const copyToClipboard = (name: string, textToCopy?: string) => {
	if (!canWriteFiles.value) return
	navigator.clipboard.writeText(textToCopy || '')
	addNotification({
		type: 'success',
		title: `${name} copied to clipboard!`,
	})
}

function togglePasswordVisibility() {
	if (!canWriteFiles.value) return
	showPassword.value = !showPassword.value
}

// Startup state
const startupQueryKey = computed(() => ['servers', 'startup', 'v1', serverId, worldId.value])

const { data: startupData, isLoading: isStartupLoading } = useQuery({
	queryKey: startupQueryKey,
	queryFn: () => client.archon.options_v1.getStartup(serverId, worldId.value!),
	enabled: computed(() => worldId.value !== null),
})

const JAVA_VERSIONS = [
	{ value: 8, label: 'Java 8' },
	{ value: 11, label: 'Java 11' },
	{ value: 17, label: 'Java 17' },
	{ value: 21, label: 'Java 21' },
	{ value: 25, label: 'Java 25' },
]

const showAllVersions = ref(false)

type MinecraftReleaseVersion = {
	major: number
	minor: number
}

function parseMinecraftReleaseVersion(version: string): MinecraftReleaseVersion | null {
	const [majorPart, minorPart] = version.split('.')

	if (!majorPart || !minorPart) return null

	const major = Number(majorPart)
	const minor = Number(minorPart)

	if (!Number.isInteger(major) || !Number.isInteger(minor)) return null

	return { major, minor }
}

function filterJavaVersions(compatibleVersions: number[]) {
	return JAVA_VERSIONS.filter((version) => compatibleVersions.includes(version.value))
}

const displayedJavaVersions = computed(() => {
	if (showAllVersions.value) return JAVA_VERSIONS

	const mcVersion = server.value?.mc_version ?? ''
	if (!mcVersion) return JAVA_VERSIONS

	const releaseVersion = parseMinecraftReleaseVersion(mcVersion)
	if (!releaseVersion) return JAVA_VERSIONS

	if (releaseVersion.major > 1) {
		if (releaseVersion.major >= 26) {
			return filterJavaVersions([25])
		}

		return JAVA_VERSIONS
	}

	if (releaseVersion.minor >= 20) return filterJavaVersions([21])
	if (releaseVersion.minor >= 17) return filterJavaVersions([17, 21])
	if (releaseVersion.minor >= 12) return filterJavaVersions([8, 11, 17, 21])
	if (releaseVersion.minor >= 6) return filterJavaVersions([8, 11])
	return filterJavaVersions([8])
})

const JRE_VENDORS: { value: Archon.Content.v1.JreVendor; label: string }[] = [
	{ value: 'corretto', label: 'Corretto' },
	{ value: 'temurin', label: 'Temurin' },
	{ value: 'graal', label: 'GraalVM' },
]

const savedStartupCommand = computed(() => startupData.value?.startup_command ?? '')
const savedJavaVersion = computed(() => startupData.value?.java_version ?? undefined)
const savedJreVendor = computed(() => startupData.value?.jre_vendor ?? undefined)
const defaultStartupCommand = computed(
	() => startupData.value?.original_invocation ?? savedStartupCommand.value,
)

const startupCommand = ref('')
const javaVersion = ref<number>()
const jreVendor = ref<Archon.Content.v1.JreVendor>()

const javaVersionLabel = computed(
	() => JAVA_VERSIONS.find((v) => v.value === javaVersion.value)?.label,
)
const jreVendorLabel = computed(() => JRE_VENDORS.find((v) => v.value === jreVendor.value)?.label)

function syncFormFromData() {
	startupCommand.value = savedStartupCommand.value
	javaVersion.value = savedJavaVersion.value
	jreVendor.value = savedJreVendor.value
	if (localConfig.value) {
		localMemoryMib.value = localConfig.value.memoryMib
		localJavaPath.value = localConfig.value.javaPath ?? ''
	}
}

watch(
	startupData,
	(newData, oldData) => {
		if (newData && !oldData) {
			syncFormFromData()
		}
	},
	{ immediate: true },
)

const hasUnsavedChanges = computed(
	() =>
		startupCommand.value !== savedStartupCommand.value ||
		javaVersion.value !== savedJavaVersion.value ||
		(!isLocalServer.value && jreVendor.value !== savedJreVendor.value) ||
		(isLocalServer.value && (localMemoryChanged.value || localJavaPathChanged.value)),
)

const { mutateAsync: saveStartupMutation, isPending } = useMutation({
	mutationFn: async () => {
		await client.archon.options_v1.patchStartup(serverId, worldId.value!, {
			startup_command: startupCommand.value || null,
			java_version: javaVersion.value ?? null,
			jre_vendor: jreVendor.value ?? null,
		})
		if (isLocalServer.value && (localMemoryChanged.value || localJavaPathChanged.value)) {
			await localHelper.updateLocalConfig?.(serverId, {
				...(localMemoryChanged.value ? { memoryMib: localMemoryMib.value } : {}),
				...(localJavaPathChanged.value ? { javaPath: localJavaPath.value.trim() } : {}),
			})
		}
	},
	onSuccess: async () => {
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: startupQueryKey.value }),
			...(isLocalServer.value
				? [
						refetchLocalConfig(),
						queryClient.invalidateQueries({ queryKey: ['servers', 'detail', serverId] }),
						queryClient.invalidateQueries({ queryKey: ['servers', 'v1', 'detail', serverId] }),
					]
				: []),
		])
		syncFormFromData()
		addNotification({
			type: 'success',
			title: formatMessage(hostingMessages.settingsUpdated),
			text: formatMessage(hostingMessages.settingsSaved),
		})
	},
	onError: (error) => {
		console.error(error)
		addNotification({
			type: 'error',
			title: 'Failed to update server arguments',
			text: error instanceof Error ? error.message : 'Please try again later.',
		})
	},
})

async function saveStartup() {
	if (!canUseAdvancedSettings.value) return false
	if (isLocalServer.value && localMemoryInvalid.value) return false
	await saveStartupMutation()
}

function resetStartup() {
	syncFormFromData()
}

function resetToDefault() {
	if (!canUseAdvancedSettings.value) return
	startupCommand.value = defaultStartupCommand.value
}
</script>
