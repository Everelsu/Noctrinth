<script setup lang="ts">
import { CheckIcon, DropdownIcon } from '@modrinth/assets'
import {
	AppearanceSettingsLayout,
	Collapsible,
	Combobox,
	commonMessages,
	defineMessages,
	injectAuth,
	injectUserPreferences,
	isSeasonalAppearanceTheme,
	provideAppearanceSettings,
	SegmentedControl,
	Toggle,
	useSavable,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { platform } from '@tauri-apps/plugin-os'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import NoctrinthColorWheel from '@/components/ui/NoctrinthColorWheel.vue'
import {
	ACCENT_PRESETS,
	accentColorFor,
	accentColorOf,
	type AccentContrastMode,
	type AccentPreset,
	DEFAULT_ACCENT_PRESET,
	findAccentPreset,
	isCustomAccent,
	setAccentContrastMode,
	setAccentPreset,
	useAccentPreset,
} from '@/composables/use-accent.ts'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import {
	FONT_PRESETS,
	fontFamilyCss,
	installedFontFamilies,
	setInterfaceFont,
	useInterfaceFont,
} from '@/composables/use-font.ts'
import { type ColorTheme, isDarkTheme, useTheme } from '@/composables/use-theme.ts'
import { injectAppSettingsModal } from '@/features/settings/app-settings-modal/context'
import NoctrinthBackgroundSettings from '@/features/settings/display/NoctrinthBackgroundSettings.vue'
import { type AppSettings, get, set } from '@/helpers/settings.ts'

const theme = useTheme()
const appSettings = useAppSettings()
const auth = injectAuth()
const { updatePreferences } = injectUserPreferences()
const settingsModal = injectAppSettingsModal()
const os = platform()
const accent = useAccentPreset()
const interfaceFont = useInterfaceFont()

// The accent lives in a store of its own that the picker repaints as you move
// through it, so what was saved has to be kept apart from it — otherwise the
// preview would read back as the saved value and nothing would count as a
// change. Upstream keeps the theme apart the same way, through `theme.preview`.
const savedAccent = ref({
	preset:
		isCustomAccent(accent.id.value) || findAccentPreset(accent.id.value)
			? accent.id.value
			: DEFAULT_ACCENT_PRESET,
	tint: accent.tintBackground.value,
})
// Kept apart from the live font for the same reason as the accent.
const savedFont = ref(interfaceFont.value)

const { formatMessage } = useVIntl()

const messages = defineMessages({
	winterSnow: {
		id: 'noctrinth.settings.appearance.winter.snow',
		defaultMessage: 'Show falling snow',
	},
	accentTitle: {
		id: 'app.appearance-settings.accent.title',
		defaultMessage: 'Accent colour',
	},
	accentDescription: {
		id: 'app.appearance-settings.accent.description',
		defaultMessage:
			'The colour the interface is picked out in. Each one is drawn deeper on light themes and brighter on dark ones.',
	},
	accentTintTitle: {
		id: 'app.appearance-settings.accent-tint.title',
		defaultMessage: 'Tint the background too',
	},
	accentTextTitle: {
		id: 'app.appearance-settings.accent-text.title',
		defaultMessage: 'Accent button text',
	},
	accentTextDescription: {
		id: 'app.appearance-settings.accent-text.description',
		defaultMessage:
			'Choose whether text and icons on accent buttons are automatic, dark, or light.',
	},
	accentTextAuto: {
		id: 'app.appearance-settings.accent-text.auto',
		defaultMessage: 'Auto',
	},
	accentTextDark: {
		id: 'app.appearance-settings.accent-text.dark',
		defaultMessage: 'Dark',
	},
	accentTextLight: {
		id: 'app.appearance-settings.accent-text.light',
		defaultMessage: 'Light',
	},
	fontTitle: {
		id: 'app.appearance-settings.font.title',
		defaultMessage: 'Interface font',
	},
	fontDescription: {
		id: 'app.appearance-settings.font.description',
		defaultMessage:
			'The typeface the app is set in. A letter the chosen font does not have is drawn in Inter.',
	},
	fontDefault: { id: 'app.appearance-settings.font.default', defaultMessage: 'Inter' },
	fontSystem: { id: 'app.appearance-settings.font.system', defaultMessage: 'System' },
	fontMinecraft: { id: 'app.appearance-settings.font.minecraft', defaultMessage: 'Minecraft' },
	fontMontserrat: { id: 'app.appearance-settings.font.montserrat', defaultMessage: 'Montserrat' },
	fontCustom: { id: 'app.appearance-settings.font.custom', defaultMessage: 'Custom' },
	fontDefaultBadge: { id: 'app.appearance-settings.font.default.badge', defaultMessage: 'Default' },
	fontCustomPlaceholder: {
		id: 'app.appearance-settings.font.custom.placeholder',
		defaultMessage: 'Choose a font installed on this computer',
	},
	fontCustomSearch: {
		id: 'app.appearance-settings.font.custom.search',
		defaultMessage: 'Search fonts',
	},
	fontCustomNone: {
		id: 'app.appearance-settings.font.custom.none',
		defaultMessage: 'No installed font is called that',
	},
	accentTintDescription: {
		id: 'app.appearance-settings.accent-tint.description',
		defaultMessage:
			"Gives the app's greys — its backgrounds and its panels — a faint cast of the same colour. The accent, the sidebar and the loading bar follow the preset either way.",
	},
})

// Names live in their own map so each preset carries a message id of its own,
// rather than being labelled by whatever its list entry happens to say.
const presetNames = defineMessages({
	theme: { id: 'app.appearance-settings.accent.theme', defaultMessage: 'Theme' },
	nightshade: { id: 'app.appearance-settings.accent.nightshade', defaultMessage: 'Nightshade' },
	midnight: { id: 'app.appearance-settings.accent.midnight', defaultMessage: 'Midnight' },
	verdant: { id: 'app.appearance-settings.accent.verdant', defaultMessage: 'Verdant' },
	lantern: { id: 'app.appearance-settings.accent.lantern', defaultMessage: 'Lantern' },
	ember: { id: 'app.appearance-settings.accent.ember', defaultMessage: 'Ember' },
	rose: { id: 'app.appearance-settings.accent.rose', defaultMessage: 'Rose' },
	teal: { id: 'app.appearance-settings.accent.teal', defaultMessage: 'Teal' },
	ruby: { id: 'app.appearance-settings.accent.ruby', defaultMessage: 'Ruby' },
	custom: { id: 'app.appearance-settings.accent.custom', defaultMessage: 'Custom' },
})

function presetName(preset: AccentPreset): string {
	const message = presetNames[preset.id as keyof typeof presetNames]
	return message ? formatMessage(message) : preset.name
}

type AppearanceSettingsState = {
	theme: ColorTheme
	syncAcrossDevices: boolean
	advancedRendering: boolean
	zoom: number
	nativeDecorations: boolean
	accentPreset: string
	accentTintBackground: boolean
	interfaceFont: string
	winterSnow: boolean
}

function getAppearanceSettingsState(): AppearanceSettingsState {
	return {
		theme: theme.preferred,
		syncAcrossDevices: theme.syncAcrossDevices,
		advancedRendering: theme.advancedRendering,
		zoom: appSettings.appZoom,
		nativeDecorations: appSettings.nativeDecorations,
		accentPreset: savedAccent.value.preset,
		accentTintBackground: savedAccent.value.tint,
		interfaceFont: savedFont.value,
		winterSnow: theme.winterSnow,
	}
}

const { saved, current, changes, saving, hasChanges, reset, save } = useSavable(
	getAppearanceSettingsState,
	async (appearanceChanges) => {
		const value = current.value
		if (
			!isSeasonalAppearanceTheme(value.theme) &&
			value.syncAcrossDevices &&
			auth.user.value &&
			(appearanceChanges.theme !== undefined || appearanceChanges.syncAcrossDevices !== undefined)
		) {
			await updatePreferences({
				appearance: value.theme === 'system' ? { auto: true } : { auto: false, theme: value.theme },
			})
		}

		const nextSettings: AppSettings = {
			...(await get()),
			theme: value.theme,
			sync_theme_across_devices: value.syncAcrossDevices,
			advanced_rendering: value.advancedRendering,
			app_zoom: value.zoom,
			native_decorations: value.nativeDecorations,
			accent_preset: value.accentPreset,
			accent_tint_background: value.accentTintBackground,
			interface_font: value.interfaceFont.trim(),
		}

		await set(nextSettings)
		if (isDarkTheme(value.theme)) {
			theme.preferredDark = value.theme
		}
		theme.preferred = value.theme
		theme.syncAcrossDevices = value.syncAcrossDevices
		theme.advancedRendering = value.advancedRendering
		theme.winterSnow = value.winterSnow
		appSettings.nativeDecorations = value.nativeDecorations
		appSettings.appZoom = value.zoom
		savedAccent.value = { preset: value.accentPreset, tint: value.accentTintBackground }
		savedFont.value = value.interfaceFont.trim()
	},
)

const themeOptions = computed(() =>
	theme.options.filter(
		(option) => option !== 'retro' || appSettings.devMode || current.value.theme === 'retro',
	),
)

const preferredDarkTheme = computed(() =>
	isDarkTheme(current.value.theme) ? current.value.theme : theme.preferredDark,
)

const customSelected = computed(() => isCustomAccent(current.value.accentPreset))
const customAccentOpen = ref(customSelected.value)

function chooseAccentPreset(id: string): void {
	customAccentOpen.value = false
	current.value.accentPreset = id
}

const customColor = computed({
	get: () => accentColorOf(current.value.accentPreset, theme.active) ?? '#8e32f3',
	set: (color: string) => (current.value.accentPreset = color),
})

function toggleCustomAccent(): void {
	if (!customSelected.value) current.value.accentPreset = customColor.value
	customAccentOpen.value = !customAccentOpen.value
}

const fontOptions = computed(() => [
	{ id: '', label: formatMessage(messages.fontDefault), family: 'Inter', isDefault: true },
	{ id: 'system', label: formatMessage(messages.fontSystem), family: 'system-ui' },
	{
		id: 'minecraft',
		label: formatMessage(messages.fontMinecraft),
		family: fontFamilyCss('minecraft'),
	},
	{
		id: 'montserrat',
		label: formatMessage(messages.fontMontserrat),
		family: fontFamilyCss('montserrat'),
	},
])

const customFontSelected = computed(
	() => !(FONT_PRESETS as readonly string[]).includes(current.value.interfaceFont),
)
// The picker stays open while Custom is chosen, and can be opened before a font
// is picked, without the app changing font until one is.
const customFontOpen = ref(customFontSelected.value)
const installedFonts = useQuery({
	queryKey: ['noctrinth', 'installed-font-families'],
	queryFn: installedFontFamilies,
	enabled: customFontOpen,
	staleTime: Infinity,
})
const installedFontOptions = computed(() =>
	(installedFonts.data.value ?? []).map((family) => ({ label: family, value: family })),
)

function chooseFont(id: string): void {
	customFontOpen.value = false
	current.value.interfaceFont = id
}

function setTheme(value: ColorTheme): void {
	current.value.theme = value
}

function setSyncAcrossDevices(enabled: boolean): void {
	current.value.syncAcrossDevices = enabled
}

function setAdvancedRendering(enabled: boolean): void {
	current.value.advancedRendering = enabled
}

function setNativeDecorations(enabled: boolean): void {
	current.value.nativeDecorations = enabled
}

// The accent is previewed the same way the theme is: the whole app recolours
// while the slider moves, and closing the tab without saving puts back what was
// saved — which `useSavable` has already restored into `saved` by then.
watch(
	[() => current.value.accentPreset, () => current.value.accentTintBackground],
	([id, tint], [previousId, previousTint]) => {
		if (!isCustomAccent(id)) customAccentOpen.value = false
		const animate = !isCustomAccent(id) || !isCustomAccent(previousId) || tint !== previousTint
		setAccentPreset(id, tint, { animate })
	},
)

watch(
	() => current.value.interfaceFont,
	(name) => setInterfaceFont(name),
)

watch(
	[() => current.value.theme, () => saved.value.theme],
	([selectedTheme, savedTheme]) => {
		theme.preview = selectedTheme === savedTheme ? null : selectedTheme
	},
	{ immediate: true },
)

const accentContrastItems: AccentContrastMode[] = ['auto', 'dark', 'light']

function formatAccentContrast(mode: AccentContrastMode): string {
	switch (mode) {
		case 'dark':
			return formatMessage(messages.accentTextDark)
		case 'light':
			return formatMessage(messages.accentTextLight)
		default:
			return formatMessage(messages.accentTextAuto)
	}
}

const accentContrastModel = computed<AccentContrastMode>({
	get: () => accent.contrastMode.value,
	set: (value) => setAccentContrastMode(value),
})

async function saveAppearanceSettings(): Promise<void> {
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
		save: saveAppearanceSettings,
	})
})

onBeforeUnmount(() => {
	theme.preview = null
	theme.winterSnowPreview = null
	setAccentPreset(saved.value.accentPreset, saved.value.accentTintBackground, { animate: true })
	setInterfaceFont(saved.value.interfaceFont)
	settingsModal.registerUnsavedChangesController(null)
})

watch([() => current.value.winterSnow, () => saved.value.winterSnow], ([enabled, savedSnow]) => {
	theme.winterSnowPreview = enabled === savedSnow ? null : enabled
})

provideAppearanceSettings({
	deferPersistence: true,
	theme: {
		current: computed(() => current.value.theme),
		options: themeOptions,
		system: computed(() => (theme.native === 'light' ? 'light' : preferredDarkTheme.value)),
		preferredDark: preferredDarkTheme,
		set: setTheme,
		syncAcrossDevices: {
			value: computed(() => current.value.syncAcrossDevices),
			set: setSyncAcrossDevices,
		},
		syncDisabled: computed(() => !auth.user.value),
	},
	zoom: {
		value: computed(() => current.value.zoom),
		set: (value) => {
			current.value.zoom = value
		},
		enabled: computed(() => appSettings.getFeatureFlag('app_zoom')),
	},
	advancedRendering: {
		value: computed(() => current.value.advancedRendering),
		set: setAdvancedRendering,
	},
	nativeDecorations:
		os !== 'macos'
			? {
					value: computed(() => current.value.nativeDecorations),
					set: setNativeDecorations,
				}
			: undefined,
	updatePreferences,
})
</script>

<template>
	<AppearanceSettingsLayout>
		<template #theme-extra>
			<div
				v-if="isSeasonalAppearanceTheme(current.theme)"
				class="mt-4 flex items-center justify-between gap-4"
			>
				<label for="winter-snow" class="font-semibold text-contrast">
					{{ formatMessage(messages.winterSnow) }}
				</label>
				<Toggle id="winter-snow" v-model="current.winterSnow" />
			</div>
		</template>
	</AppearanceSettingsLayout>

	<!-- Noctrinth's own: the shared layout has no notion of an accent that can
	     be chosen, so the picker is added here rather than to it. -->
	<div class="mt-6 flex flex-col gap-3">
		<div>
			<h2 data-settings-search="accent" class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.accentTitle) }}
			</h2>
			<p class="m-0 mt-1 text-secondary">
				{{ formatMessage(messages.accentDescription) }}
			</p>
		</div>
		<div class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-2">
			<button
				v-for="preset in ACCENT_PRESETS"
				:key="preset.id"
				type="button"
				class="accent-option flex items-center gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 p-3 text-left"
				:class="{ 'accent-option--selected': current.accentPreset === preset.id }"
				:style="{ '--accent-swatch': accentColorFor(preset, theme.active) }"
				:aria-pressed="current.accentPreset === preset.id"
				@click="chooseAccentPreset(preset.id)"
			>
				<span class="accent-option__swatch" aria-hidden="true">
					<CheckIcon v-if="current.accentPreset === preset.id" class="size-4 text-contrast" />
				</span>
				<span class="truncate font-medium text-contrast">{{ presetName(preset) }}</span>
			</button>
			<button
				type="button"
				class="accent-option flex items-center gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 p-3 text-left"
				:class="{ 'accent-option--selected': customSelected }"
				:style="{ '--accent-swatch': customColor }"
				:aria-pressed="customSelected"
				:aria-expanded="customAccentOpen"
				@click="toggleCustomAccent"
			>
				<span class="accent-option__swatch accent-option__swatch--custom" aria-hidden="true">
					<CheckIcon v-if="customSelected" class="size-4 text-contrast" />
				</span>
				<span class="truncate font-medium text-contrast">{{
					formatMessage(presetNames.custom)
				}}</span>
				<DropdownIcon
					class="ml-auto size-4 shrink-0 text-secondary transition-transform"
					:class="{ 'rotate-180': customAccentOpen }"
					aria-hidden="true"
				/>
			</button>
		</div>

		<Collapsible :collapsed="!customAccentOpen" base-class="custom-accent-panel" overflow-visible>
			<NoctrinthColorWheel v-model="customColor" class="custom-accent-wheel mt-1" />
		</Collapsible>

		<div class="mt-3 flex items-center justify-between gap-4">
			<div class="min-w-0">
				<h3 id="accent-tint-label" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.accentTintTitle) }}
				</h3>
				<p class="m-0 mt-1 text-secondary">
					{{ formatMessage(messages.accentTintDescription) }}
				</p>
			</div>
			<Toggle
				id="accent-tint"
				v-model="current.accentTintBackground"
				aria-labelledby="accent-tint-label"
				:disabled="current.accentPreset === DEFAULT_ACCENT_PRESET"
			/>
		</div>

		<div class="mt-3 flex flex-wrap items-center justify-between gap-4">
			<div class="min-w-0">
				<h3 id="accent-text-label" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.accentTextTitle) }}
				</h3>
				<p class="m-0 mt-1 text-secondary">
					{{ formatMessage(messages.accentTextDescription) }}
				</p>
			</div>
			<SegmentedControl
				v-model="accentContrastModel"
				:items="accentContrastItems"
				:format-label="formatAccentContrast"
				:aria-label="formatMessage(messages.accentTextTitle)"
			/>
		</div>
	</div>

	<div class="mt-6 flex flex-col gap-3">
		<div>
			<h2 data-settings-search="interface-font" class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.fontTitle) }}
			</h2>
			<p class="m-0 mt-1 text-secondary">
				{{ formatMessage(messages.fontDescription) }}
			</p>
		</div>
		<div class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-2">
			<button
				v-for="option in fontOptions"
				:key="option.id"
				type="button"
				class="accent-option flex items-center gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 p-3 text-left"
				:class="{
					'accent-option--selected': !customFontOpen && current.interfaceFont === option.id,
				}"
				:aria-pressed="!customFontOpen && current.interfaceFont === option.id"
				@click="chooseFont(option.id)"
			>
				<span class="flex min-w-0 flex-col">
					<span
						class="truncate text-lg font-medium text-contrast"
						:style="{ fontFamily: `${option.family}, Inter, sans-serif` }"
						>{{ option.label }}</span
					>
					<span v-if="option.isDefault" class="text-xs text-secondary">{{
						formatMessage(messages.fontDefaultBadge)
					}}</span>
				</span>
				<CheckIcon
					v-if="!customFontOpen && current.interfaceFont === option.id"
					class="ml-auto size-4 shrink-0 text-contrast"
				/>
			</button>
			<button
				type="button"
				class="accent-option flex items-center gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 p-3 text-left"
				:class="{ 'accent-option--selected': customFontOpen }"
				:aria-pressed="customFontSelected"
				:aria-expanded="customFontOpen"
				@click="customFontOpen = !customFontOpen || !customFontSelected"
			>
				<span
					class="truncate text-lg font-medium text-contrast"
					:style="
						customFontSelected
							? { fontFamily: `${fontFamilyCss(current.interfaceFont)}, Inter, sans-serif` }
							: undefined
					"
					>{{
						customFontSelected ? current.interfaceFont : formatMessage(messages.fontCustom)
					}}</span
				>
				<DropdownIcon
					class="ml-auto size-4 shrink-0 text-secondary transition-transform"
					:class="{ 'rotate-180': customFontOpen }"
					aria-hidden="true"
				/>
			</button>
		</div>

		<Collapsible :collapsed="!customFontOpen" overflow-visible>
			<Combobox
				class="mt-1"
				:model-value="customFontSelected ? current.interfaceFont : undefined"
				:options="installedFontOptions"
				:placeholder="formatMessage(messages.fontCustomPlaceholder)"
				:search-placeholder="formatMessage(messages.fontCustomSearch)"
				:no-options-message="
					installedFonts.isPending.value
						? formatMessage(commonMessages.loadingLabel)
						: formatMessage(messages.fontCustomNone)
				"
				:max-height="320"
				searchable
				listbox
				@update:model-value="(family?: string) => family && (current.interfaceFont = family)"
			>
				<template #option="{ item, isSelected }">
					<span
						class="truncate text-base"
						:class="isSelected ? 'text-brand' : 'text-primary'"
						:style="{ fontFamily: `${fontFamilyCss(item.value)}, Inter, sans-serif` }"
						>{{ item.label }}</span
					>
				</template>
			</Combobox>
		</Collapsible>
	</div>

	<NoctrinthBackgroundSettings />
</template>

<style scoped>
.custom-accent-wheel {
	opacity: 0;
	transform: translateY(-0.75rem);
	transition:
		opacity 240ms ease-out,
		transform 300ms ease-out;
}

:deep(.custom-accent-panel.open) .custom-accent-wheel {
	opacity: 1;
	transform: none;
}

@media (prefers-reduced-motion: reduce) {
	.custom-accent-wheel {
		transition: none;
	}
}

.accent-option {
	transition:
		border-color 150ms ease,
		box-shadow 150ms ease;
}

.accent-option:hover {
	border-color: var(--accent-swatch, var(--color-brand));
}

.accent-option--selected {
	border-color: var(--accent-swatch, var(--color-brand));
	box-shadow: 0 0 0 1px var(--accent-swatch, var(--color-brand));
}

.accent-option__swatch {
	display: grid;
	place-items: center;
	width: 1.75rem;
	height: 1.75rem;
	flex-shrink: 0;
	border-radius: 999px;
	background: var(--accent-swatch);
}

.accent-option__swatch--custom {
	background:
		radial-gradient(circle, var(--accent-swatch) 38%, transparent 40%),
		conic-gradient(red, yellow, lime, aqua, blue, magenta, red);
}
</style>
