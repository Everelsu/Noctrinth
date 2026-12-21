#!/usr/bin/env node
// Build the static GitHub Pages site:
//
//   /                      the front page (scripts/lib/site-home.mjs)
//   /news/                 Noctrinth's news, from news/ (scripts/lib/site-news.mjs)
//   /news/feed/            the same as JSON for the launcher's sidebar, and RSS
//   /changelog/            every Noctrinth and upstream Modrinth App release note
//   /changelog.json        Noctrinth's release notes for the launcher's Changelog tab
//
// Styled after Modrinth's own site, with Noctrinth's purple. Runs on a bare Node
// with no install, which is how the Pages workflow runs it.
//
// Usage:
//   node scripts/build-changelog-site.mjs [output-dir]
//   Defaults to ./site

import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { NOCTRINTH_CHANGELOG_SRC, parseEntries } from './lib/changelog-entries.mjs'
import { renderDocsPage } from './lib/site-docs.mjs'
import { homePath, languages } from './lib/site-languages.mjs'
import { renderHome } from './lib/site-home.mjs'
import { escapeHtml, renderMarkdown } from './lib/site-markdown.mjs'
import {
	copyArticleAssets,
	NEWS_CSS,
	newsFeed,
	readArticles,
	renderArticle,
	renderNewsIndex,
	rssFeed,
} from './lib/site-news.mjs'
import { renderPluginsPage } from './lib/site-plugins.mjs'
import { page, SITE_URL, translator } from './lib/site-style.mjs'
import de from './lib/site-releases-de.mjs'
import ru from './lib/site-releases-ru.mjs'
import uk from './lib/site-releases-uk.mjs'

const translations = { de, uk }
const OUT_DIR = process.argv[2] ?? 'site'
const MODRINTH_SRC = 'packages/blog/changelog.ts'
/** Our Russian translation of upstream's app entries, by version. */
const MODRINTH_RU_SRC = 'apps/app-frontend/src/helpers/modrinth-changelog-ru.ts'
const LOGO_SRC = 'apps/app/icons/noctrinth.svg'
/** Screenshots, referenced from entries as `/changelog/screenshots/<file>`. */
const SCREENSHOT_DIR = 'apps/app-frontend/src/changelog/screenshots'
/** Where those land on the site, and the prefix an entry has to use. */
const SCREENSHOT_PATH = 'changelog/screenshots'
/** Pictures the front page shows, copied next to it under assets/. */
const SITE_ASSETS = [
	'.github/assets/social-preview.png',
	'.github/assets/screenshots/curseforge-packs.jpg',
	'.github/assets/screenshots/modpacks.jpg',
	'.github/assets/screenshots/appearance.jpg',
]

const noctrinth = parseEntries(readFileSync(NOCTRINTH_CHANGELOG_SRC, 'utf-8')).map((entry) => ({
	...entry,
	source: 'noctrinth',
}))
const modrinthRu = new Map(
	parseEntries(readFileSync(MODRINTH_RU_SRC, 'utf-8')).map((e) => [e.version, e.body]),
)
const modrinth = parseEntries(readFileSync(MODRINTH_SRC, 'utf-8'))
	.filter((e) => e.product === 'app')
	.map((e) => ({ ...e, body_ru: modrinthRu.get(e.version), source: 'modrinth' }))

const all = [...noctrinth, ...modrinth]
	.filter((e) => e.date)
	.sort((a, b) => new Date(b.date) - new Date(a.date))

function formatLongDate(iso, language) {
	const d = new Date(iso)
	return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString(language, { dateStyle: 'long' })
}

const oneWeekMs = 7 * 24 * 60 * 60 * 1000
const isRecent = (iso) => Date.now() - new Date(iso).getTime() < oneWeekMs

const SOURCE_LABEL = { noctrinth: 'Noctrinth', modrinth: 'Modrinth App' }

function renderBody(entry, language) {
	const dictionary = translations[language]
	let body = language === 'ru' ? entry.body_ru ?? entry.body : entry.body
	if (dictionary) {
		body = body.split('\n').map(line => Object.hasOwn(dictionary, line) ? dictionary[line] : line).join('\n')
	}
	const root = language === 'en' ? '../' : '../../'
	if (entry.source === 'modrinth') {
		body = body.replace(/\]\(\/news\//g, '](https://modrinth.com/news/')
			.replace(/\]\(@([\w-]+)\)/g, '](https://github.com/$1)')
	}
	const html = renderMarkdown(body, url => {
		if (entry.source === 'modrinth' && url.startsWith('/')) return 'https://modrinth.com' + url
		return url.startsWith('/') ? root + url.slice(1) : url
	})
	const summary = language === 'ru' && entry.source === 'noctrinth' && !entry.body_ru && ru[entry.version]
	const content = summary
		? `<p>${escapeHtml(summary)}</p><details><summary>Полный текст на английском</summary><div lang="en">${html}</div></details>`
		: html
	return `<div class="entry__body markdown">${content}</div>`
}

function renderEntry(entry, index, language) {
	// Filled with the source's colour when recent or first, hollow otherwise —
	// the way Modrinth's changelog timeline marks them.
	const dotClass =
		isRecent(entry.date) || index === 0 ? `entry__dot--${entry.source}` : 'entry__dot--muted'
	const id = `${entry.source === 'noctrinth' ? 'v' : 'modrinth-'}${entry.version ?? entry.date}`

	return `
		<div class="entry" id="${escapeHtml(id)}" data-source="${entry.source}">
			<div class="entry__head">
				<div class="entry__dot ${dotClass}"></div>
				<h2>
					<span class="entry__type entry__type--${entry.source}">${SOURCE_LABEL[entry.source]}</span>
					<span class="entry__version">${escapeHtml(entry.version ?? formatLongDate(entry.date, language))}</span>
				</h2>
				<time class="entry__date" datetime="${escapeHtml(entry.date)}" data-relative>${formatLongDate(entry.date, language)}</time>
			</div>
			${renderBody(entry, language)}
		</div>`
}

/**
 * Every image an entry points at, checked against what is actually here.
 *
 * A screenshot is only visible once the site carries it, so a typo in a path
 * is invisible until after a deploy. Catching it at build time costs nothing.
 */
function checkScreenshots(entries) {
	const problems = []

	for (const entry of entries) {
		for (const [, url] of [entry.body, entry.body_ru ?? '']
			.join(' ')
			.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)) {
			if (/^https?:\/\//.test(url)) continue

			const path = url.startsWith('/') ? url.slice(1) : url
			if (!path.startsWith(`${SCREENSHOT_PATH}/`)) {
				problems.push(`${entry.version ?? entry.date}: ${url} is not under /${SCREENSHOT_PATH}/`)
				continue
			}

			const file = join(SCREENSHOT_DIR, path.slice(SCREENSHOT_PATH.length + 1))
			if (!existsSync(file)) {
				problems.push(`${entry.version ?? entry.date}: ${url} has no file at ${file}`)
			}
		}
	}

	if (problems.length > 0) {
		console.error(`Changelog screenshots that would not load:\n  ${problems.join('\n  ')}`)
		process.exit(1)
	}
}

checkScreenshots(noctrinth)

/**
 * A recent entry says how long ago it was ("3 days ago"); the build cannot,
 * since a static page never rebuilds, so it is worked out on load in the page's
 * own language, with the exact date and time on hover.
 */
const RELATIVE_TIME_SCRIPT = `
	(function () {
		function lang() { return document.documentElement.lang; }
		function update() {
			var rtf = new Intl.RelativeTimeFormat(lang(), { numeric: 'auto' });
			var longFmt = new Intl.DateTimeFormat(lang(), { year: 'numeric', month: 'long', day: 'numeric' });
			var absFmt = new Intl.DateTimeFormat(lang(), { year: 'numeric', month: 'long', day: 'numeric', hour: 'numeric', minute: '2-digit' });
			var nodes = document.querySelectorAll('time[data-relative]');
			for (var i = 0; i < nodes.length; i++) {
				var date = new Date(nodes[i].getAttribute('datetime'));
				if (isNaN(date.getTime())) continue;
				var day = (date.getTime() - Date.now()) / 86400000;
				var text = longFmt.format(date);
				if (Math.abs(day) < 1) text = rtf.format(Math.round(day * 24), 'hour');
				else if (Math.abs(day) < 7) text = rtf.format(Math.round(day), 'day');
				nodes[i].textContent = text;
				nodes[i].title = absFmt.format(date);
			}
		}
		update();
		setInterval(update, 60000);
	})();
`

const CHANGELOG_CSS = `
	.filters { margin: 1.75rem 0; }
	html[data-filter="noctrinth"] .entry[data-source="modrinth"],
	html[data-filter="modrinth"] .entry[data-source="noctrinth"] { display: none; }

	.timeline { position: relative; display: flex; flex-direction: column; gap: 1.25rem; padding-bottom: 1.5rem; isolation: isolate; }
	.timeline::before {
		content: '';
		position: absolute;
		left: 7px;
		top: 1rem;
		height: calc(100% - 1rem);
		width: 2px;
		background: var(--button-border);
		mask-image: linear-gradient(to bottom, black calc(100% - 8rem), transparent 100%);
		z-index: -1;
	}
	.entry { padding-left: 2rem; position: relative; overflow-wrap: anywhere; display: flex; flex-direction: column; }
	.entry__head { display: flex; align-items: center; flex-wrap: wrap; gap: 0.5rem 0.9rem; }
	.entry__dot { position: absolute; left: 0; width: 16px; height: 16px; flex-shrink: 0; border-radius: 50%; border: 2px solid var(--button-border); }
	.entry__dot--noctrinth { background: var(--brand); }
	.entry__dot--modrinth { background: #1bd96a; }
	.entry__dot--muted { background: var(--button-bg); }
	.entry__head h2 { display: flex; flex-wrap: wrap; align-items: center; gap: 0.6rem; margin: 0; font-size: 1.25rem; font-weight: 800; color: var(--text-contrast); }
	.entry__type { font-size: 0.75rem; font-weight: 700; padding: 0.15rem 0.55rem; border-radius: 999px; }
	.entry__type--noctrinth { background: var(--brand-highlight); color: var(--brand); }
	.entry__type--modrinth { background: rgba(27, 217, 106, 0.15); color: #1bd96a; }
	.entry__date { color: var(--text-secondary); font-size: 0.9rem; }
	.entry__body { margin: 0.75rem 0 0; padding: 1rem 1.25rem; border-radius: var(--radius-xl); background: var(--surface-2); border: 1px solid var(--button-border); font-size: 0.98rem; }
	.entry__body :is(h2, h3) { margin: 1rem 0 0.25rem; font-size: 1.0625rem; color: var(--text-contrast); border: 0; }
	.entry__body :is(h2, h3):first-child { margin-top: 0; }
	.entry__body summary { cursor: pointer; color: var(--brand); padding-block: 0.5rem; }
	.entry__body > :first-child { margin-top: 0; }
	.entry__body ul { margin: 0.25rem 0; }
	.entry__body img { border-radius: var(--radius-md); }
`

const FILTER_SCRIPT = `
	(function () {
		var buttons = document.querySelectorAll('[data-filter-button]');
		function set(value) {
			document.documentElement.setAttribute('data-filter', value);
			for (var i = 0; i < buttons.length; i++) {
				buttons[i].setAttribute('aria-pressed', String(buttons[i].getAttribute('data-filter-button') === value));
			}
		}
		for (var i = 0; i < buttons.length; i++) {
			buttons[i].addEventListener('click', function () {
				var value = this.getAttribute('data-filter-button');
				set(value);
				if (value === 'all') url.searchParams.delete('source');
				else url.searchParams.set('source', value);
				url.hash = '';
				history.replaceState(null, '', url);
				window.dispatchEvent(new Event('locationchange'));
			});
		}
		var url = new URL(location.href);
		var source = url.searchParams.get('source');
		set(['modrinth', 'noctrinth'].includes(source) ? source : 'all');
	})();
`

function renderChangelog(language) {
	const t = translator(language)
	const title = t('Changelog', 'Список изменений', 'Список змін', 'Änderungsprotokoll')
	const description = t(
		'New features and fixes in Noctrinth and the Modrinth App.',
		'Новые возможности и исправления в Noctrinth и Modrinth App.',
		'Нові можливості та виправлення в Noctrinth і Modrinth App.',
		'Neue Funktionen und Fehlerbehebungen in Noctrinth und der Modrinth App.',
	)
	const note = t('', '', 'Примітки до випусків перекладено автоматично.', 'Die Versionshinweise wurden maschinell übersetzt.')
	return page({
		language,
		title: title + ' — Noctrinth',
		description,
		prefix: '../',
		current: 'changelog',
		css: NEWS_CSS + CHANGELOG_CSS,
		body: `
		<header class="page-hero">
			<div class="container container--wide">
				<h1>${title}</h1>
				<p>${description}</p>
			</div>
		</header>
		<main class="container container--wide">
			<div class="filters filter-pills">
				<button class="btn" type="button" data-filter-button="all">${t('All', 'Все', 'Усі', 'Alle')}</button>
				<button class="btn" type="button" data-filter-button="noctrinth">Noctrinth</button>
				<button class="btn" type="button" data-filter-button="modrinth">Modrinth App</button>
			</div>
			${note ? `<p>${note} <a href="../../changelog/" hreflang="en">${t('', '', 'Оригінал', 'Original')}</a></p>` : ''}
			<div class="timeline">${all.map((entry, i) => renderEntry(entry, i, language)).join('\n')}</div>
		</main>`,
		scripts: `<script>${RELATIVE_TIME_SCRIPT}</script><script>${FILTER_SCRIPT}</script>`,
	})
}

const articles = readArticles()
const routes = []
for (const language of Object.keys(languages)) {
	const t = translator(language)
	const dir = join(OUT_DIR, homePath(language))
	function emit(path, html) {
		routes.push(homePath(language) + path)
		mkdirSync(join(dir, path), { recursive: true })
		writeFileSync(join(dir, path, 'index.html'), html)
	}
	emit('', renderHome({ articles, language }))
	emit('plugins/', renderPluginsPage(language))
	emit('docs/', renderDocsPage(language))
	emit('changelog/', renderChangelog(language))
	emit('news/', page({
		language,
		title: t('Noctrinth news', 'Новости Noctrinth', 'Новини Noctrinth', 'Neuigkeiten zu Noctrinth'),
		description: t(
			'Launcher updates, plugins and new features in Noctrinth.',
			'Обновления лаунчера, плагины и новые возможности Noctrinth.',
			'Оновлення лаунчера, плагіни й нові можливості Noctrinth.',
			'Launcher-Updates, Plugins und neue Funktionen in Noctrinth.',
		),
		prefix: '../',
		current: 'news',
		css: NEWS_CSS,
		body: renderNewsIndex(articles, language),
	}))
	for (const article of articles) {
		const path = `news/article/${article.slug}/`
		const content = article[language] ?? article.en
		emit(path, page({
			language,
			path,
			title: `${content.title} — Noctrinth`,
			description: content.summary,
			cover: article.thumbnail ? homePath(language) + path + article.thumbnail : undefined,
			prefix: '../../../',
			current: 'news',
			css: NEWS_CSS,
			body: renderArticle(article, language),
		}))
	}
	copyArticleAssets(articles, dir)
}
mkdirSync(join(OUT_DIR, 'news', 'feed'), { recursive: true })
mkdirSync(join(OUT_DIR, 'assets'), { recursive: true })

const banner = readFileSync('.github/assets/noctrinth-banner.svg', 'utf8')
const wordmark = banner.lastIndexOf('<g transform=')
if (wordmark < 0) throw new Error('Missing wordmark group in Noctrinth banner')
writeFileSync(join(OUT_DIR, 'assets', 'maze.svg'), banner.slice(0, wordmark) + '</svg>\n')

writeFileSync(join(OUT_DIR, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${routes.map((path) => `	<url><loc>${SITE_URL}/${escapeHtml(path)}</loc></url>`).join('\n')}
</urlset>
`)
writeFileSync(join(OUT_DIR, 'robots.txt'), `User-agent: *\nAllow: /\nSitemap: ${SITE_URL}/sitemap.xml\n`)
writeFileSync(
	join(OUT_DIR, 'news', 'feed', 'articles.json'),
	JSON.stringify(newsFeed(articles), null, '\t'),
)
writeFileSync(join(OUT_DIR, 'news', 'feed', 'rss.xml'), rssFeed(articles))

// The same entries for the launcher to read, so a release's notes can be
// corrected, or newer ones shown to an older build, without a rebuild. The app
// still ships them too, and falls back to its own copy offline.
writeFileSync(
	join(OUT_DIR, 'changelog.json'),
	JSON.stringify(
		noctrinth.map(({ version, date, body, body_ru }) => ({ version, date, body, body_ru })),
		null,
		'	',
	),
)
copyFileSync(LOGO_SRC, join(OUT_DIR, 'logo.svg'))
for (const asset of SITE_ASSETS) {
	copyFileSync(asset, join(OUT_DIR, 'assets', asset.split('/').pop()))
}

// Screenshots live on the site rather than inside the installer, so an entry
// can carry one without every future release paying for it in download size.
if (existsSync(SCREENSHOT_DIR)) {
	cpSync(SCREENSHOT_DIR, join(OUT_DIR, SCREENSHOT_PATH), { recursive: true })
}

console.log(
	`Wrote the front page, ${articles.length} news articles and ${all.length} changelog entries (${noctrinth.length} Noctrinth) → ${OUT_DIR}/`,
)
