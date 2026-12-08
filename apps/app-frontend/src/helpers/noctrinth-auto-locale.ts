import { LOCALES } from '@modrinth/ui'
import { languageCoverage } from '@modrinth/ui/src/layouts/wrapped/settings/language-settings/language-settings-coverage.generated'

const AUTO_LOCALE_APPLIED_KEY = 'noctrinth.locale.auto-detected.v1'
const MIN_TRANSLATION_COVERAGE = 100

function isFullyTranslatedAppLocale(code: string): boolean {
	if (code === 'en-US') return true
	const stats = languageCoverage.app[code as keyof typeof languageCoverage.app]
	return Boolean(stats && stats.translationCoverage >= MIN_TRANSLATION_COVERAGE)
}

const eligibleLocales = LOCALES.map((l) => l.code).filter(isFullyTranslatedAppLocale)

function matchEligibleLocale(rawTag: string): string | null {
	const normalized = rawTag.trim().replace('_', '-').toLowerCase()
	if (!normalized) return null

	const exact = eligibleLocales.find((code) => code.toLowerCase() === normalized)
	if (exact) return exact

	const base = normalized.split('-')[0]
	if (!base) return null

	return eligibleLocales.find((code) => code.toLowerCase().split('-')[0] === base) ?? null
}

/**
 * Picks a system-matching locale on first launch, restricted to high-coverage
 * app translations so partial languages are never auto-selected. Runs at most
 * once per profile and never overrides a user's chosen language.
 */
export function detectInitialSystemLocale(
	currentSavedLocale: string | null | undefined,
): string | null {
	try {
		if (window.localStorage.getItem(AUTO_LOCALE_APPLIED_KEY) === '1') {
			return null
		}
		window.localStorage.setItem(AUTO_LOCALE_APPLIED_KEY, '1')
	} catch {
		return null
	}

	if (currentSavedLocale && currentSavedLocale !== 'en-US') {
		return null
	}

	const preferred = navigator.languages?.length ? navigator.languages : [navigator.language]
	for (const lang of preferred) {
		if (!lang) continue
		const match = matchEligibleLocale(lang)
		if (match) {
			return match === 'en-US' ? null : match
		}
	}

	return null
}
