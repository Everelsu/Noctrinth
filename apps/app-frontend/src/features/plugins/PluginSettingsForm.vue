<script setup lang="ts">
import { RefreshCwIcon, RotateCounterClockwiseIcon } from '@modrinth/assets'
import {
	Button,
	Combobox,
	defineMessages,
	IconButton,
	Input,
	Textarea,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref, watch } from 'vue'

import {
	applyPluginPreset,
	conditionMatches,
	getEffectivePluginSettingsFields,
	getPluginSettings,
	type InstalledPlugin,
	invokePluginAction,
	type NoctrinthPluginPreset,
	type NoctrinthPluginSettingField,
	setPluginSetting,
} from '@/helpers/noctrinth-plugins'

const props = defineProps<{
	plugin: InstalledPlugin
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	presets: { id: 'app.plugins.settings.presets', defaultMessage: 'Presets' },
	resetField: { id: 'app.plugins.settings.reset-field', defaultMessage: 'Reset to default' },
	resetAll: { id: 'app.plugins.settings.reset-all', defaultMessage: 'Reset all' },
	runAction: { id: 'app.plugins.settings.run-action', defaultMessage: 'Run' },
	empty: { id: 'app.plugins.settings.empty', defaultMessage: 'No configurable settings.' },
})

const values = ref<Record<string, unknown>>({})

function refreshValues() {
	values.value = { ...getPluginSettings(props.plugin) }
}

watch(
	() => props.plugin,
	() => refreshValues(),
	{ immediate: true, deep: true },
)

const fields = computed<NoctrinthPluginSettingField[]>(() =>
	getEffectivePluginSettingsFields(props.plugin),
)

const visibleFields = computed(() =>
	fields.value.filter((field) => conditionMatches(field.when, values.value)),
)

const presets = computed<NoctrinthPluginPreset[]>(() => props.plugin.manifest.presets ?? [])

function updateValue(key: string, val: unknown) {
	values.value = { ...values.value, [key]: val }
	setPluginSetting(props.plugin.manifest.id, key, val)
}

function resetField(field: NoctrinthPluginSettingField) {
	if (field.default !== undefined) {
		updateValue(field.key, field.default)
	}
}

function resetAll() {
	const defaults: Record<string, string | boolean | number> = {}
	for (const field of fields.value) {
		if (field.default !== undefined) {
			defaults[field.key] = field.default
		}
	}
	applyPluginPreset(props.plugin.manifest.id, defaults)
	refreshValues()
}

function selectPreset(preset: NoctrinthPluginPreset) {
	applyPluginPreset(props.plugin.manifest.id, preset.values)
	refreshValues()
}

function isPresetActive(preset: NoctrinthPluginPreset): boolean {
	return Object.entries(preset.values).every(([k, v]) => values.value[k] === v)
}

function handleFieldButton(field: NoctrinthPluginSettingField) {
	if (typeof field.onClick === 'function') {
		void field.onClick()
		return
	}
	if (field.actionId) {
		invokePluginAction(props.plugin.manifest.id, field.actionId, {
			from: 'settings',
			key: field.key,
		})
	}
}
</script>

<template>
	<div class="flex flex-col gap-5">
		<div v-if="presets.length > 0" class="flex flex-col gap-2">
			<span class="text-sm font-semibold text-contrast">
				{{ formatMessage(messages.presets) }}
			</span>
			<div class="flex flex-wrap gap-2">
				<Button
					v-for="preset in presets"
					:key="preset.id"
					size="sm"
					:type="isPresetActive(preset) ? 'colored' : 'outlined'"
					:color="isPresetActive(preset) ? 'brand' : undefined"
					@click="selectPreset(preset)"
				>
					{{ preset.name }}
				</Button>
			</div>
		</div>

		<div v-if="visibleFields.length === 0" class="text-sm text-secondary">
			{{ formatMessage(messages.empty) }}
		</div>

		<div v-else class="flex flex-col gap-4">
			<template v-for="field in visibleFields" :key="field.key">
				<div
					v-if="field.type === 'divider'"
					class="my-1 border-0 border-t border-solid border-divider"
				/>

				<div v-else-if="field.type === 'header'" class="pt-2">
					<h4 class="m-0 text-base font-semibold text-contrast">{{ field.label }}</h4>
					<p v-if="field.description" class="m-0 mt-0.5 text-sm text-secondary">
						{{ field.description }}
					</p>
				</div>

				<div v-else-if="field.type === 'text'">
					<div class="text-sm font-medium text-contrast">{{ field.label }}</div>
					<p v-if="field.description" class="m-0 mt-0.5 text-sm text-secondary">
						{{ field.description }}
					</p>
				</div>

				<div v-else-if="field.type === 'boolean'" class="flex items-center justify-between gap-4">
					<div class="min-w-0">
						<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
						<p v-if="field.description" class="m-0 mt-0.5 text-xs text-secondary">
							{{ field.description }}
						</p>
					</div>
					<Toggle
						:id="`plugin-setting-${plugin.manifest.id}-${field.key}`"
						:model-value="Boolean(values[field.key])"
						@update:model-value="updateValue(field.key, Boolean($event))"
					/>
				</div>

				<div v-else-if="field.type === 'slider'" class="flex flex-col gap-2">
					<div class="flex items-center justify-between gap-2">
						<div class="min-w-0">
							<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
							<p v-if="field.description" class="m-0 mt-0.5 text-xs text-secondary">
								{{ field.description }}
							</p>
						</div>
						<div class="flex shrink-0 items-center gap-1.5">
							<span class="text-sm tabular-nums text-primary">
								{{ values[field.key] ?? field.default ?? 0 }}{{ field.unit ?? '' }}
							</span>
							<IconButton
								v-if="field.default !== undefined && values[field.key] !== field.default"
								v-tooltip="formatMessage(messages.resetField)"
								type="quiet"
								size="xs"
								:label="formatMessage(messages.resetField)"
								@click="resetField(field)"
							>
								<RotateCounterClockwiseIcon class="size-3.5" aria-hidden="true" />
							</IconButton>
						</div>
					</div>
					<input
						type="range"
						class="w-full accent-[var(--color-brand)]"
						:min="field.min ?? 0"
						:max="field.max ?? 100"
						:step="field.step ?? 1"
						:value="Number(values[field.key] ?? field.default ?? 0)"
						@input="updateValue(field.key, Number(($event.target as HTMLInputElement).value))"
					/>
				</div>

				<div
					v-else-if="field.type === 'color'"
					class="flex flex-wrap items-center justify-between gap-3"
				>
					<div class="min-w-0 flex-1">
						<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
						<p v-if="field.description" class="m-0 mt-0.5 text-xs text-secondary">
							{{ field.description }}
						</p>
					</div>
					<div class="flex items-center gap-2">
						<input
							type="color"
							class="h-8 w-10 cursor-pointer rounded-lg border border-solid border-button-border bg-transparent p-0.5"
							:value="String(values[field.key] ?? field.default ?? '#8b5cf6')"
							@input="updateValue(field.key, ($event.target as HTMLInputElement).value)"
						/>
						<Input
							:model-value="String(values[field.key] ?? '')"
							wrapper-class="w-28"
							:placeholder="field.placeholder ?? '#8b5cf6'"
							@update:model-value="updateValue(field.key, String($event ?? ''))"
						/>
						<IconButton
							v-if="field.default !== undefined && values[field.key] !== field.default"
							v-tooltip="formatMessage(messages.resetField)"
							type="quiet"
							size="sm"
							:label="formatMessage(messages.resetField)"
							@click="resetField(field)"
						>
							<RotateCounterClockwiseIcon class="size-4" aria-hidden="true" />
						</IconButton>
					</div>
				</div>

				<div
					v-else-if="field.type === 'select'"
					class="flex flex-wrap items-center justify-between gap-3"
				>
					<div class="min-w-0 flex-1">
						<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
						<p v-if="field.description" class="m-0 mt-0.5 text-xs text-secondary">
							{{ field.description }}
						</p>
					</div>
					<Combobox
						:model-value="String(values[field.key] ?? field.default ?? '')"
						:options="field.options ?? []"
						:display-value="
							(field.options ?? []).find((o) => o.value === String(values[field.key] ?? ''))
								?.label ?? String(values[field.key] ?? '')
						"
						class="w-52"
						@update:model-value="updateValue(field.key, String($event ?? ''))"
					/>
				</div>

				<div v-else-if="field.type === 'textarea'" class="flex flex-col gap-1.5">
					<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
					<p v-if="field.description" class="m-0 text-xs text-secondary">
						{{ field.description }}
					</p>
					<Textarea
						:model-value="String(values[field.key] ?? '')"
						:placeholder="field.placeholder ?? ''"
						:rows="4"
						@update:model-value="updateValue(field.key, String($event ?? ''))"
					/>
				</div>

				<div v-else-if="field.type === 'button'" class="flex items-center justify-between gap-4">
					<div class="min-w-0">
						<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
						<p v-if="field.description" class="m-0 mt-0.5 text-xs text-secondary">
							{{ field.description }}
						</p>
					</div>
					<Button size="sm" @click="handleFieldButton(field)">
						{{ field.buttonLabel ?? formatMessage(messages.runAction) }}
					</Button>
				</div>

				<div v-else class="flex flex-col gap-1.5">
					<div class="text-sm font-semibold text-contrast">{{ field.label }}</div>
					<p v-if="field.description" class="m-0 text-xs text-secondary">
						{{ field.description }}
					</p>
					<Input
						:type="field.type === 'number' ? 'number' : 'text'"
						:model-value="String(values[field.key] ?? '')"
						:placeholder="field.placeholder ?? ''"
						@update:model-value="
							updateValue(
								field.key,
								field.type === 'number' ? Number($event) : String($event ?? ''),
							)
						"
					/>
				</div>
			</template>
		</div>

		<div
			v-if="visibleFields.length > 0"
			class="flex justify-end border-0 border-t border-solid border-divider pt-3"
		>
			<Button type="quiet" size="sm" @click="resetAll">
				<RefreshCwIcon aria-hidden="true" />
				{{ formatMessage(messages.resetAll) }}
			</Button>
		</div>
	</div>
</template>
