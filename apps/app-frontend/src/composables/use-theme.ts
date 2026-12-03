import { isSeasonalAppearanceTheme, prepareThemeColorTransition } from '@modrinth/ui'
import { computed, reactive, ref, watch } from 'vue'

export const THEME_OPTIONS = [
	'dark',
	'light',
	'oled',
	'retro',
	'winter',
	'holiday',
	'system',
] as const
export const DARK_THEMES = ['dark', 'oled', 'retro'] as const

export type ColorTheme = (typeof THEME_OPTIONS)[number]
export type DarkTheme = (typeof DARK_THEMES)[number]
type Theme = Exclude<ColorTheme, 'system'>
type NativeTheme = 'light' | 'dark'

const PREFERRED_THEME_KEY = 'modrinth-theme'
const PREFERRED_DARK_THEME_KEY = 'modrinth-preferred-dark-theme'
const WINTER_SNOW_KEY = 'noctrinth-winter-snow'

export function isDarkTheme(theme: string): theme is DarkTheme {
	return (DARK_THEMES as readonly string[]).includes(theme)
}

function loadPreferredTheme(): ColorTheme {
	try {
		const stored = window.localStorage.getItem(PREFERRED_THEME_KEY)
		if (stored && (THEME_OPTIONS as readonly string[]).includes(stored)) {
			return stored as ColorTheme
		}
	} catch {
		// storage blocked or full
	}

	for (const option of THEME_OPTIONS) {
		if (option !== 'system' && document.documentElement.classList.contains(`${option}-mode`)) {
			return option
		}
	}

	return 'dark'
}

function loadPreferredDarkTheme(): DarkTheme {
	try {
		const stored = window.localStorage.getItem(PREFERRED_DARK_THEME_KEY)
		if (stored && isDarkTheme(stored)) {
			return stored
		}
	} catch {
		// storage blocked or full
	}

	return 'dark'
}

const preferred = ref<ColorTheme>(loadPreferredTheme())
const preview = ref<ColorTheme | null>(null)
const preferredDark = ref<DarkTheme>(loadPreferredDarkTheme())
const advancedRendering = ref(true)
const syncAcrossDevices = ref(false)
const winterSnow = ref(true)
try {
	winterSnow.value = window.localStorage.getItem(WINTER_SNOW_KEY) !== 'false'
} catch {
	// Retain the default if local storage is unavailable.
}
const winterSnowPreview = ref<boolean | null>(null)
const canSyncAccountTheme = computed(
	() => syncAcrossDevices.value && !isSeasonalAppearanceTheme(preferred.value),
)
const nativeThemeQuery = window.matchMedia('(prefers-color-scheme: dark)')
const native = ref<NativeTheme>(nativeThemeQuery.matches ? 'dark' : 'light')
const active = computed<Theme>(() => {
	const selectedTheme = preview.value ?? preferred.value
	if (selectedTheme !== 'system') {
		return selectedTheme
	}

	return native.value === 'light' ? 'light' : preferredDark.value
})
const showWinterSnow = computed(
	() => isSeasonalAppearanceTheme(active.value) && (winterSnowPreview.value ?? winterSnow.value),
)

watch(winterSnow, (enabled) => {
	try {
		window.localStorage.setItem(WINTER_SNOW_KEY, String(enabled))
	} catch {
		// The setting remains active for the current session.
	}
})

nativeThemeQuery.addEventListener('change', (event) => {
	native.value = event.matches ? 'dark' : 'light'
})

watch([preferred, preview], ([selectedPreferred, selectedPreview]) => {
	const selectedTheme = selectedPreview ?? selectedPreferred
	if (isDarkTheme(selectedTheme)) {
		preferredDark.value = selectedTheme
	}
})

watch(
	preferred,
	(theme) => {
		try {
			window.localStorage.setItem(PREFERRED_THEME_KEY, theme)
		} catch {
			// storage blocked or full
		}
	},
	{ immediate: true },
)

watch(preferredDark, (theme) => {
	try {
		window.localStorage.setItem(PREFERRED_DARK_THEME_KEY, theme)
	} catch {
		// storage blocked or full
	}
})

watch(
	active,
	(theme, previousTheme) => {
		if (previousTheme && previousTheme !== theme) {
			prepareThemeColorTransition()
		}

		const html = document.documentElement
		for (const option of THEME_OPTIONS) {
			html.classList.remove(`${option}-mode`)
		}
		html.classList.add(`${theme}-mode`)
	},
	{ immediate: true },
)

function applyAccountAppearance(appearance: {
	auto: boolean
	theme: string
}): ColorTheme | undefined {
	if (isSeasonalAppearanceTheme(preferred.value)) return
	const selectedTheme = appearance.auto ? 'system' : appearance.theme
	if (
		isSeasonalAppearanceTheme(selectedTheme) ||
		!(THEME_OPTIONS as readonly string[]).includes(selectedTheme)
	)
		return

	if (isDarkTheme(appearance.theme)) {
		preferredDark.value = appearance.theme
	}
	preferred.value = selectedTheme as ColorTheme
	return preferred.value
}

const theme = reactive({
	preferred,
	preview,
	preferredDark,
	active,
	native,
	syncAcrossDevices,
	canSyncAccountTheme,
	advancedRendering,
	winterSnow,
	winterSnowPreview,
	showWinterSnow,
	options: THEME_OPTIONS,
	applyAccountAppearance,
})

export function useTheme() {
	return theme
}
