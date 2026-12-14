<script setup lang="ts">
import { ExternalIcon } from '@modrinth/assets'
import { getChangelog } from '@modrinth/blog'
import {
	Button,
	defineMessages,
	IconButton,
	SegmentedControl,
	useFormatDateTime,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { getVersion } from '@tauri-apps/api/app'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, onMounted, ref } from 'vue'

import { noctrinthChangelogFeedQueryOptions } from '@/features/news/noctrinth-news'
import { MODRINTH_CHANGELOG_RU_BY_VERSION } from '@/helpers/modrinth-changelog-ru'
import { NOCTRINTH_CHANGELOG } from '@/helpers/noctrinth-changelog'
import { renderChangelog } from '@/helpers/render-changelog'

const { formatMessage, locale } = useVIntl()
const formatDate = useFormatDateTime({ dateStyle: 'medium' })

/** Landing page of the fork's author, linked from the changelog header. */
const AUTHOR_URL = 'https://everelsu.github.io/RelsevLink/'

/** Where whoever wants to can support the fork. Offered once, quietly, beside the author. */
const BOOSTY_URL = 'https://boosty.to/relsev'

declare const __NOCTRINTH_VERSION__: string

/** The version this build is, to mark it in the list. */
const installedBaseVersion = ref<string | null>(null)
const installedFullVersion = computed<string | null>(() => {
	const baked = typeof __NOCTRINTH_VERSION__ === 'string' ? __NOCTRINTH_VERSION__.trim() : ''
	if (baked) return baked
	return installedBaseVersion.value
})
onMounted(async () => {
	installedBaseVersion.value = await getVersion().catch(() => null)
})

/** Whether an entry is the version running now; Noctrinth matches the exact `+patch`, Modrinth matches the base version. */
function isInstalled(version: string | undefined): boolean {
	if (!version) return false
	if (source.value === 'noctrinth') {
		return !!installedFullVersion.value && version === installedFullVersion.value
	}
	const base = installedBaseVersion.value ?? installedFullVersion.value?.split('+')[0] ?? null
	return !!base && version === base
}

const messages = defineMessages({
	author: { id: 'app.changelog.author', defaultMessage: 'Author' },
	support: { id: 'app.changelog.support', defaultMessage: 'Support on Boosty' },
	installed: { id: 'app.changelog.installed', defaultMessage: 'Installed' },
	sourceNoctrinth: { id: 'app.changelog.source.noctrinth', defaultMessage: 'Noctrinth' },
	sourceModrinth: { id: 'app.changelog.source.modrinth', defaultMessage: 'Modrinth' },
	modrinthNote: {
		id: 'app.changelog.modrinth-note',
		defaultMessage:
			'Showing recent releases. The full Modrinth App changelog is available on their website.',
	},
	openModrinthChangelog: {
		id: 'app.changelog.open-modrinth',
		defaultMessage: 'Open Modrinth changelog',
	},
	noctrinthNote: {
		id: 'app.changelog.noctrinth-note',
		defaultMessage: 'The full Noctrinth changelog is also available online.',
	},
	openNoctrinthChangelog: {
		id: 'app.changelog.open-noctrinth',
		defaultMessage: 'Open Noctrinth changelog',
	},
})

interface ChangelogSection {
	title: string
	/** Rendered markdown, so entries can carry links and screenshots. */
	html: string
}

interface ChangelogEntry {
	version?: string
	date?: string
	sections: ChangelogSection[]
}

type ChangelogSource = 'noctrinth' | 'modrinth'

const source = ref<ChangelogSource>('noctrinth')
const sourceOptions: ChangelogSource[] = ['noctrinth', 'modrinth']

function formatSourceLabel(option: ChangelogSource): string {
	return formatMessage(option === 'noctrinth' ? messages.sourceNoctrinth : messages.sourceModrinth)
}

const NEWLINE = String.fromCharCode(10)

/**
 * Splits a changelog body on its section headings and renders each part.
 *
 * The split exists only so the headings can be styled; everything under one is
 * markdown, so an entry can carry links, emphasis and screenshots.
 */
function parseBody(body: string): ChangelogSection[] {
	const sections: { title: string; lines: string[] }[] = []
	let current: { title: string; lines: string[] } | null = null

	for (const line of body.split(NEWLINE)) {
		const heading = /^\s*#{2,3}\s+(.*)$/.exec(line)
		if (heading) {
			current = { title: heading[1].trim(), lines: [] }
			sections.push(current)
			continue
		}

		if (!current) {
			current = { title: '', lines: [] }
			sections.push(current)
		}
		current.lines.push(line)
	}

	return sections
		.map((section) => ({
			title: section.title,
			html: renderChangelog(section.lines.join(NEWLINE).trim()),
		}))
		.filter((section) => section.title || section.html)
}

/**
 * The changelog as it stands on the site, which is newer than this build's
 * whenever a release has come out since, or an entry was corrected. Shared with
 * the sidebar's News, so the two read one fetch.
 */
const feed = useQuery(noctrinthChangelogFeedQueryOptions())

const noctrinthChangelog = computed<ChangelogEntry[]>(() =>
	(feed.data.value ?? NOCTRINTH_CHANGELOG).map((entry) => ({
		version: entry.version,
		date: entry.date ? formatDate(new Date(entry.date)) : undefined,
		sections: parseBody((locale.value.startsWith('ru') && entry.body_ru) || entry.body),
	})),
)

// Modrinth App changelog — pulled from @modrinth/blog, the exact source the
// modrinth.com changelog page renders from, in Russian from our own translation
// where there is one. Capped to the most recent releases.
const modrinthChangelog = computed<ChangelogEntry[]>(() =>
	getChangelog()
		.filter((entry) => entry.product === 'app')
		.slice(0, 25)
		.map((entry) => ({
			version: entry.version,
			date: entry.date ? formatDate(new Date(entry.date)) : undefined,
			sections: parseBody(
				(locale.value.startsWith('ru') &&
					entry.version &&
					MODRINTH_CHANGELOG_RU_BY_VERSION.get(entry.version)) ||
					entry.body,
			),
		})),
)

/**
 * Drops a screenshot that did not load.
 *
 * Screenshots are served by the changelog site rather than shipped, so they are
 * missing while offline, and for an entry describing a version whose site build
 * has not run yet. An empty space says less than a broken tile does, and the
 * words are the entry anyway.
 *
 * Listened for in the capture phase because an image's `error` does not bubble.
 */
function hideUnloadableImage(event: Event): void {
	const image = event.target
	if (image instanceof HTMLImageElement) {
		image.remove()
	}
}

const entries = computed<ChangelogEntry[]>(() =>
	source.value === 'noctrinth' ? noctrinthChangelog.value : modrinthChangelog.value,
)
</script>

<template>
	<!-- Screenshots are served by the site, so one listener up here drops any that did not load. -->
	<div class="flex flex-col gap-4" @error.capture="hideUnloadableImage">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<SegmentedControl
				v-model="source"
				:items="sourceOptions"
				:format-label="formatSourceLabel"
				:aria-label="formatMessage(messages.sourceNoctrinth)"
			/>
			<div class="flex items-center gap-1.5">
				<Button size="sm" @click="openUrl(AUTHOR_URL)">
					{{ formatMessage(messages.author) }}
					<ExternalIcon aria-hidden="true" />
				</Button>
				<IconButton
					v-tooltip="formatMessage(messages.support)"
					type="quiet"
					size="sm"
					:label="formatMessage(messages.support)"
					@click="openUrl(BOOSTY_URL)"
				>
					<svg viewBox="0 0 24 24" class="size-4" fill="currentColor" aria-hidden="true">
						<path
							d="M2.661 14.337 6.801 0h6.362L11.88 4.444l-.038.077-3.378 11.733h3.15c-1.321 3.289-2.35 5.867-3.086 7.733-5.816-.063-7.442-4.228-6.02-9.155M8.554 24l7.67-11.035h-3.25l2.83-7.073c4.852.508 7.137 4.33 5.791 8.952C20.16 19.81 14.344 24 8.68 24h-.127z"
						/>
					</svg>
				</IconButton>
			</div>
		</div>

		<section
			v-for="(entry, entryIdx) in entries"
			:key="`${entry.version ?? ''}-${entry.date ?? ''}-${entryIdx}`"
			class="flex flex-col gap-3 rounded-2xl border border-solid border-surface-5 bg-surface-3 p-4"
		>
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex flex-wrap items-center gap-2">
					<h2 class="m-0 text-lg font-bold text-contrast">
						{{ entry.version ? `v${entry.version}` : entry.date }}
					</h2>
					<span
						v-if="isInstalled(entry.version)"
						class="rounded-full border border-solid border-brand bg-brand-highlight px-2 py-0.5 text-xs font-semibold text-brand"
					>
						{{ formatMessage(messages.installed) }}
					</span>
				</div>
				<span v-if="entry.version && entry.date" class="text-sm text-secondary">
					{{ entry.date }}
				</span>
			</div>
			<div
				v-for="(section, sectionIdx) in entry.sections"
				:key="sectionIdx"
				class="flex flex-col gap-1.5"
			>
				<h3
					v-if="section.title"
					class="m-0 text-sm font-semibold uppercase tracking-wide text-brand"
				>
					{{ section.title }}
				</h3>
				<!-- eslint-disable-next-line vue/no-v-html -- ships with the app, sanitised in renderChangelog -->
				<div class="changelog-body text-sm text-primary" v-html="section.html" />
			</div>
		</section>

		<!-- Link to the full changelog for the selected source -->
		<div v-if="source === 'modrinth'" class="flex flex-col items-start gap-2 pt-1">
			<p class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.modrinthNote) }}
			</p>
			<Button @click="openUrl('https://modrinth.com/news/changelog?filter=app')">
				<ExternalIcon />
				{{ formatMessage(messages.openModrinthChangelog) }}
			</Button>
		</div>
		<div v-else class="flex flex-col items-start gap-2 pt-1">
			<p class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.noctrinthNote) }}
			</p>
			<Button @click="openUrl('https://everelsu.github.io/Noctrinth/changelog/')">
				<ExternalIcon />
				{{ formatMessage(messages.openNoctrinthChangelog) }}
			</Button>
		</div>
	</div>
</template>
<style scoped lang="scss">
/*
 * Rendered markdown has no classes to hang utilities on, so the body is styled
 * here: links in the brand colour so they read as links, code as code, and
 * list items with room between them.
 */
:deep(.changelog-body a) {
	color: var(--color-brand);
	font-weight: 500;
	text-decoration: underline;
	text-decoration-color: color-mix(in srgb, var(--color-brand) 40%, transparent);
	text-underline-offset: 2px;
	transition: text-decoration-color 120ms ease-out;
}

:deep(.changelog-body a:hover) {
	text-decoration-color: currentColor;
}

:deep(.changelog-body code) {
	padding: 0.05rem 0.35rem;
	border-radius: 0.375rem;
	background: var(--surface-4);
	color: var(--color-contrast);
	font-size: 0.85em;
}

:deep(.changelog-body ul) {
	margin: 0;
	padding-left: 1.25rem;
}

:deep(.changelog-body li + li) {
	margin-top: 0.35rem;
}

:deep(.changelog-body li::marker) {
	color: var(--color-secondary);
}

:deep(.changelog-body p) {
	margin: 0;
}

/*
 * Screenshots arrive at whatever size they were taken, which is wider than this
 * panel — a window capture on a high-density display more than twice as wide.
 * Sized to the column and left to keep its own proportions.
 */
:deep(.changelog-body img) {
	display: block;
	max-width: 100%;
	height: auto;
	margin-top: 0.5rem;
	border: 1px solid var(--surface-5);
	border-radius: var(--radius-md);
}
</style>
