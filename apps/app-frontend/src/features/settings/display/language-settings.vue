<script setup lang="ts">
import { DropdownIcon, SearchIcon } from '@modrinth/assets'
import {
	Admonition,
	AutoLink,
	buildLocaleMessages,
	CheckCircleButton,
	Collapsible,
	commonSettingsMessages,
	createSearchMatcher,
	defineMessages,
	injectI18n,
	injectUserPreferences,
	Input,
	IntlFormatted,
	languageCoverage,
	type LanguageCoverageStats,
	languageSelectorMessages,
	LOCALES,
	metaLocaleModules,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, reactive, ref } from 'vue'

import { get, set } from '@/helpers/settings.ts'

import NoctrinthTranslationSettings from './NoctrinthTranslationSettings.vue'

const { formatMessage } = useVIntl()
const { locale, setLocale } = injectI18n()
const { updatePreferences } = injectUserPreferences()

const messages = defineMessages({
	appCoverageTooltip: {
		id: 'settings.language.coverage.app-tooltip',
		defaultMessage: 'About {percentage}% of the Modrinth App is available in this language.',
	},
})

interface LocaleInfo {
	tag: string
	displayName: string
	translatedName?: string
	flagUrl?: string
	searchTerms: string[]
	coverage?: LanguageCoverageStats
}

const localeMetas = buildLocaleMessages(metaLocaleModules)

const localeFlagRegions: Record<string, string> = {
	'es-419': 'mx',
	'sr-CS': 'rs',
}

function getFlagUrl(tag: string): string | undefined {
	const region = localeFlagRegions[tag] ?? tag.split('-').at(-1)
	if (!region || !/^[a-z]{2}$/i.test(region)) return undefined
	return `https://flagcdn.com/${region.toLowerCase()}.svg`
}

const locales = computed<LocaleInfo[]>(() =>
	LOCALES.map((loc) => {
		const meta = localeMetas[loc.code] ?? null
		const displayName = meta?.displayName ?? loc.name
		const translatedName = formatMessage(loc.translatedName)
		const extraTerms = meta?.searchTerms === '-' ? [] : (meta?.searchTerms?.split('\n') ?? [])
		const sameName =
			translatedName.localeCompare(displayName, undefined, { sensitivity: 'base' }) === 0

		return {
			tag: loc.code,
			displayName,
			translatedName: sameName ? undefined : translatedName,
			flagUrl: getFlagUrl(loc.code),
			searchTerms: [loc.code, translatedName, ...extraTerms],
			coverage: languageCoverage.app[loc.code],
		}
	}).sort(
		(a, b) => (b.coverage?.translationCoverage ?? -1) - (a.coverage?.translationCoverage ?? -1),
	),
)

const failedFlags = reactive(new Set<string>())

function flagOf(info: LocaleInfo | undefined): string | undefined {
	return info?.flagUrl && !failedFlags.has(info.flagUrl) ? info.flagUrl : undefined
}

const changingTo = ref<string>()
const activeTag = computed(() => changingTo.value ?? locale.value)
const selected = computed(() => locales.value.find((info) => info.tag === activeTag.value))

const open = ref(false)
const query = ref('')
const searchInput = ref<InstanceType<typeof Input>>()

const shown = computed(() => {
	if (!query.value.trim()) return locales.value
	const matches = createSearchMatcher(query.value)
	return locales.value.filter((info) => matches(info.displayName, ...info.searchTerms))
})

async function toggle(): Promise<void> {
	open.value = !open.value
	query.value = ''
	if (open.value) {
		await nextTick()
		searchInput.value?.focus()
	}
}

function coverageTooltip(coverage: LanguageCoverageStats): string {
	return formatMessage(messages.appCoverageTooltip, { percentage: coverage.translationCoverage })
}

const platform = computed(() => formatMessage(languageSelectorMessages.platformApp))

async function choose(tag: string): Promise<void> {
	if (changingTo.value != null) return
	open.value = false
	if (tag === locale.value) return
	changingTo.value = tag
	try {
		await updatePreferences({ localization: { locale: tag } })
		await setLocale(tag, { persist: true })
		const settings = await get()
		if (settings.locale !== tag) await set({ ...settings, locale: tag })
	} finally {
		changingTo.value = undefined
	}
}

function chooseFirstMatch(): void {
	const first = shown.value[0]
	if (first) void choose(first.tag)
}
</script>

<template>
	<div class="flex flex-col">
		<section class="flex flex-col gap-3">
			<div>
				<h2 id="app-language-label" class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(commonSettingsMessages.language) }}
				</h2>
				<p class="m-0 mt-1 text-secondary">
					<IntlFormatted
						:message-id="languageSelectorMessages.languagesDescription"
						:values="{ platform }"
					>
						<template #~crowdin-link="{ children }">
							<AutoLink to="https://translate.modrinth.com" class="text-link">
								<component :is="() => children" />
							</AutoLink>
						</template>
					</IntlFormatted>
				</p>
			</div>

			<button
				type="button"
				class="language-option flex w-full items-center gap-3 rounded-xl border border-solid border-surface-5 bg-surface-3 p-3 text-left"
				:class="{ 'language-option--selected': open }"
				:aria-expanded="open"
				aria-controls="app-language-list"
				aria-labelledby="app-language-label"
				:disabled="changingTo != null"
				@click="toggle"
			>
				<img
					v-if="flagOf(selected)"
					:src="flagOf(selected)"
					alt=""
					aria-hidden="true"
					class="language-flag h-5 w-7"
					@error="failedFlags.add(selected!.flagUrl!)"
				/>
				<span class="flex min-w-0 flex-col">
					<span class="truncate font-semibold text-contrast">
						{{ selected?.displayName ?? activeTag }}
					</span>
					<span v-if="selected?.translatedName" class="truncate text-sm text-secondary">
						{{ selected.translatedName }}
					</span>
				</span>
				<span
					v-if="selected?.coverage"
					v-tooltip="coverageTooltip(selected.coverage)"
					class="ml-auto shrink-0 text-sm text-secondary tabular-nums"
				>
					{{ selected.coverage.translationCoverage }}%
				</span>
				<DropdownIcon
					class="size-4 shrink-0 text-secondary transition-transform"
					:class="{ 'ml-auto': !selected?.coverage, 'rotate-180': open }"
					aria-hidden="true"
				/>
			</button>

			<Collapsible :collapsed="!open" overflow-visible>
				<div
					id="app-language-list"
					class="flex flex-col gap-2 pt-1"
					@keydown.esc.stop="open = false"
				>
					<Input
						ref="searchInput"
						v-model="query"
						:icon="SearchIcon"
						type="search"
						:placeholder="formatMessage(languageSelectorMessages.searchFieldPlaceholder)"
						wrapper-class="w-full"
						@keydown.enter.prevent="chooseFirstMatch"
					/>

					<div
						v-if="shown.length"
						role="radiogroup"
						aria-labelledby="app-language-label"
						class="language-list -mr-1 flex max-h-80 flex-col gap-1 overflow-y-auto pr-1"
					>
						<CheckCircleButton
							v-for="info in shown"
							:key="info.tag"
							:checked="info.tag === activeTag"
							@click="choose(info.tag)"
						>
							<img
								v-if="flagOf(info)"
								:src="flagOf(info)"
								alt=""
								aria-hidden="true"
								loading="lazy"
								class="language-flag h-4 w-6"
								@error="failedFlags.add(info.flagUrl!)"
							/>
							<span class="flex min-w-0 flex-1 items-baseline gap-2 overflow-hidden">
								<span class="truncate">{{ info.displayName }}</span>
								<span
									v-if="info.translatedName"
									class="truncate text-sm font-normal text-secondary"
								>
									{{ info.translatedName }}
								</span>
							</span>
							<span
								v-if="info.coverage"
								v-tooltip="coverageTooltip(info.coverage)"
								class="ml-auto shrink-0 text-sm font-normal text-secondary tabular-nums"
							>
								{{ info.coverage.translationCoverage }}%
							</span>
						</CheckCircleButton>
					</div>
					<p v-else class="m-0 py-4 text-center text-sm text-secondary">
						{{ formatMessage(languageSelectorMessages.noResults) }}
					</p>
				</div>
			</Collapsible>

			<Admonition
				v-if="selected?.coverage && selected.coverage.translationCoverage < 100"
				type="warning"
			>
				{{ formatMessage(languageSelectorMessages.languageWarning, { platform }) }}
			</Admonition>
		</section>

		<NoctrinthTranslationSettings
			class="mt-6 border-0 border-t border-solid border-surface-5 pt-6"
		/>
	</div>
</template>

<style scoped>
.language-option {
	font: inherit;
	color: inherit;
	cursor: pointer;
	transition:
		border-color 150ms ease,
		box-shadow 150ms ease,
		background-color 150ms ease;
}

.language-option:hover:not(:disabled) {
	border-color: var(--color-brand);
}

.language-option:disabled {
	cursor: progress;
	opacity: 0.7;
}

.language-option--selected {
	border-color: var(--color-brand);
	box-shadow: 0 0 0 1px var(--color-brand);
}

.language-flag {
	flex-shrink: 0;
	border-radius: 0.25rem;
	object-fit: cover;
	box-shadow: 0 0 0 1px rgb(0 0 0 / 0.15);
}

.language-list {
	scrollbar-color: var(--surface-5) transparent;
	scrollbar-width: thin;
}
</style>
