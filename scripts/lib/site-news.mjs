// Noctrinth's news: articles, as opposed to the changelog's release notes.
//
// One folder per article under news/, the way Modrinth's own blog keeps them
// (packages/blog): `article.md` with a title, summary and date at the top, an
// optional `article.ru.md` in Russian, a `thumbnail.svg` (or .webp/.png/.jpg) and
// any pictures the text shows. The site gets a page per article and a feed in
// the same shape as modrinth.com/news/feed/articles.json, which is what the
// launcher reads to put these in its News sidebar next to Modrinth's.

import { cpSync, existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

import { escapeHtml, parseFrontmatter, renderMarkdown } from './site-markdown.mjs'
import { dateTag, icon, SITE_URL, translator } from './site-style.mjs'

export const NEWS_DIR = 'news'
const THUMBNAIL_NAMES = ['thumbnail.svg', 'thumbnail.webp', 'thumbnail.png', 'thumbnail.jpg']

function readArticleFile(path) {
	if (!existsSync(path)) return null
	const { data, content } = parseFrontmatter(readFileSync(path, 'utf-8'))
	return { ...data, content }
}

/** Every article, newest first. Fails the build on one missing what a card needs. */
export function readArticles(dir = NEWS_DIR) {
	if (!existsSync(dir)) return []

	const articles = []
	for (const slug of readdirSync(dir)) {
		const folder = join(dir, slug)
		if (!statSync(folder).isDirectory()) continue

		const en = readArticleFile(join(folder, 'article.md'))
		if (!en) continue
		const ru = readArticleFile(join(folder, 'article.ru.md'))
		const uk = readArticleFile(join(folder, 'article.uk.md'))
		const de = readArticleFile(join(folder, 'article.de.md'))
		if (!en.title || !en.summary || !en.date) {
			console.error(`News article ${slug} needs a title, summary and date at the top of article.md`)
			process.exit(1)
		}

		const thumbnail = THUMBNAIL_NAMES.find((name) => existsSync(join(folder, name)))
		articles.push({
			slug,
			folder,
			en,
			ru,
			uk,
			de,
			date: en.date,
			thumbnail,
			unlisted: en.unlisted === 'true',
		})
	}

	return articles
		.filter((article) => !article.unlisted)
		.sort((a, b) => new Date(b.date) - new Date(a.date))
}

function thumbnailUrl(article, prefix, language) {
	return article.thumbnail
		? `${prefix}news/article/${article.slug}/${article.thumbnail}`
		: `${prefix}${language === 'en' ? '' : '../'}assets/social-preview.png`
}

/** A card the way Modrinth's NewsArticleCard draws one. */
export function articleCard(article, prefix, language = 'en') {
	const text = field => escapeHtml(article[language]?.[field] || article.en[field])
	return `
		<a class="news-card" href="${prefix}news/article/${article.slug}/">
			<article>
				<img src="${thumbnailUrl(article, prefix, language)}" alt="" loading="lazy">
				<h3>${text('title')}</h3>
				<p>${text('summary')}</p>
				<span class="news-card__date">${dateTag(article.date)}</span>
			</article>
		</a>`
}

export const NEWS_CSS = `
	.news-header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 1rem; }
	.news-header h1, .news-header__link { margin: 0; font-size: clamp(2rem, 4.25vw, 3.75rem); font-weight: 500; color: var(--text-contrast); }
	.icon-buttons { display: flex; gap: 0.5rem; }
	.icon-buttons .btn { width: 2.25rem; padding: 0; }

	.featured { margin-top: 1.5rem; padding-block: 1rem; }
	.featured a { display: block; color: inherit; transition: filter 0.15s ease, transform 0.1s ease; }
	.featured a:hover { filter: brightness(1.25); text-decoration: none; }
	.featured a:hover h3 { text-decoration: underline; }
	.featured a:active { transform: scale(0.99); }
	.featured article { display: flex; flex-wrap: wrap; gap: 1rem; }
	.featured img { flex: 1; min-width: 0; width: 100%; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 1rem; border: 1px solid var(--button-border); }
	.featured__content { flex: 1; min-width: min(100%, 16rem); display: flex; flex-direction: column; gap: 0.5rem; }
	.featured__content .eyebrow { margin: 0; font-weight: 700; color: var(--text); }
	.featured__content h3 { margin: 0; font-size: 1.875rem; line-height: 1.2; color: var(--text-contrast); }
	.featured__content p { margin: 0; font-size: 1.125rem; line-height: 1.3; }
	.featured__content .news-card__date { margin-top: auto; color: var(--text-secondary); }

	.news-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 17.5rem), 1fr)); gap: 1.25rem; margin-top: 1rem; }
	.news-card { display: flex; color: inherit; transition: filter 0.15s ease, transform 0.1s ease; }
	.news-card:hover { filter: brightness(1.25); text-decoration: none; }
	.news-card:hover h3 { text-decoration: underline; }
	.news-card:active { transform: scale(0.99); }
	.news-card article { display: flex; flex-direction: column; gap: 0.6rem; width: 100%; }
	.news-card img { width: 100%; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 0.75rem; border: 1px solid var(--button-border); }
	.news-card h3 { margin: 0.4rem 0 0; font-size: 1rem; line-height: 1.25; color: var(--text-contrast); }
	.news-card p { margin: 0; font-size: 0.875rem; line-height: 1.3; color: var(--text); }
	.news-card__date { margin-top: auto; font-size: 0.875rem; color: var(--text-secondary); }

	.article { display: flex; flex-direction: column; gap: 1rem; margin: clamp(2rem, 5vw, 4rem) auto 0; max-width: 50rem; overflow-wrap: anywhere; }
	.article__title { margin: 0; font-size: clamp(2rem, 4vw, 3rem); font-weight: 600; line-height: 1.12; color: var(--text-contrast); letter-spacing: -0.035em; text-wrap: balance; }
	.article__summary { margin: 0; font-size: clamp(1.125rem, 2vw, 1.375rem); line-height: 1.45; }
	.article__date { display: flex; align-items: center; flex-wrap: wrap; gap: 0.75rem; color: var(--text-secondary); font-size: 0.9375rem; }
	.article__date a { display: inline-flex; gap: 0.5rem; align-items: center; font-weight: 600; color: var(--text-contrast); }
	.article__cover { display: block; width: 100%; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 1rem; margin: 0.5rem 0; }
	.markdown { max-width: 52rem; font-size: 1.05rem; line-height: 1.7; }
	.markdown h2, .markdown h3 { color: var(--text-contrast); margin: 2rem 0 0.5rem; line-height: 1.25; }
	.markdown h2 { font-size: 1.5rem; padding-bottom: 0.4rem; border-bottom: 1px solid var(--divider); }
	.markdown h3 { font-size: 1.2rem; }
	.markdown p { margin: 0.75rem 0; }
	.markdown ul { margin: 0.75rem 0; padding-left: 1.4rem; }
	.markdown li { margin: 0.35rem 0; }
	.markdown strong { color: var(--text-contrast); }
	.markdown figure { margin: 1.25rem 0; }
	.markdown figure img, .markdown p img { border-radius: 0.75rem; border: 1px solid var(--button-border); }
	.markdown blockquote { margin: 1rem 0; padding: 0.25rem 1rem; border-left: 3px solid var(--brand); background: var(--surface-2); border-radius: 0 0.75rem 0.75rem 0; }
	.article__back { margin-top: 2.5rem; padding-top: 1.5rem; border-top: 1px solid var(--divider); }
	.empty { margin-top: 3rem; text-align: center; color: var(--text-secondary); }

	@media (max-width: 640px) {
		.featured article { flex-direction: column; }
		.featured__content { min-width: 0; }
	}
`

function newsHeader(prefix, titleLink, language) {
	const t = translator(language)
	const root = prefix + (language === 'en' ? '' : '../')
	const changes = t('Changelog', 'Список изменений', 'Історія змін', 'Änderungen')
	const title = t('News', 'Новости', 'Новини', 'Neuigkeiten')
	return `
	<div class="page-hero"><div class="container container--wide news-header">
		${titleLink ? `<a class="news-header__link" href="${prefix}news/">${title}</a>` : `<h1>${title}</h1>`}
		<div class="icon-buttons">
			<a class="btn" href="${root}news/feed/rss.xml" aria-label="RSS" title="RSS">${icon('rss')}</a>
			<a class="btn" href="${prefix}changelog/" aria-label="${changes}" title="${changes}">${icon('changelog')}</a>
		</div>
	</div></div>`
}

/** The news index: the newest article featured on the brand band, the rest in a grid. */
export function renderNewsIndex(articles, language = 'en') {
	const t = translator(language)
	const prefix = '../'
	if (articles.length === 0) {
		return `${newsHeader(prefix, false, language)}<p class="container container--wide empty">${t('No news yet.', 'Новостей пока нет.', 'Новин поки немає.', 'Noch keine Neuigkeiten.')}</p>`
	}

	const [featured, ...rest] = articles
	return `
	${newsHeader(prefix, false, language)}
	<div class="featured">
		<div class="container container--wide">
			<a href="${prefix}news/article/${featured.slug}/">
				<article>
					<img src="${thumbnailUrl(featured, prefix, language)}" alt="">
					<div class="featured__content">
						<p class="eyebrow">${t('Featured article', 'Главная новость', 'Головна новина', 'Im Fokus')}</p>
						<h3>${escapeHtml((featured[language] || featured.en).title)}</h3>
						<p>${escapeHtml((featured[language] || featured.en).summary)}</p>
						<span class="news-card__date">${dateTag(featured.date)}</span>
					</div>
				</article>
			</a>
		</div>
	</div>
	${
		rest.length
			? `<div class="container container--wide" style="margin-top:1.5rem">
		<h2 class="section-heading">${t('More articles', 'Ещё статьи', 'Інші статті', 'Weitere Artikel')}</h2>
		<div class="news-grid">${rest.map((article) => articleCard(article, prefix, language)).join('')}</div>
	</div>`
			: ''
	}`
}

/** One article's page. Its own pictures sit beside it, so their paths stay as written. */
export function renderArticle(article, language = 'en') {
	const prefix = '../../../'
	const root = prefix + (language === 'en' ? '' : '../')
	const t = translator(language)
	const text = article[language] || article.en
	const content = renderMarkdown(text.content)
	return `
	${newsHeader(prefix, true, language)}
	<main class="container">
		<article class="article">
			<h1 class="article__title">${escapeHtml(text.title)}</h1>
			<p class="article__summary">${escapeHtml(text.summary)}</p>
			<div class="article__date">
				<a href="${prefix}"><img width="24" height="24" src="${root}logo.svg" alt="">Noctrinth</a>
				<span aria-hidden="true">·</span>${dateTag(article.date)}
			</div>
			${article.thumbnail ? `<img class="article__cover" src="${article.thumbnail}" alt="">` : ''}
			<div class="markdown">${content}</div>
			<div class="article__back"><a class="btn" href="${prefix}news/">← ${t('All news', 'Все новости', 'Усі новини', 'Alle Neuigkeiten')}</a></div>
		</article>
	</main>`
}

/**
 * The feed the launcher reads, in modrinth.com/news/feed/articles.json's shape.
 *
 * `title_ru` and `summary_ru` are Noctrinth's own additions, for a launcher in
 * Russian; anything that only knows Modrinth's shape reads past them.
 */
export function newsFeed(articles) {
	return {
		articles: articles.map((article) => ({
			title: article.en.title,
			summary: article.en.summary,
			thumbnail: article.thumbnail
				? `${SITE_URL}/news/article/${article.slug}/${article.thumbnail}`
				: `${SITE_URL}/assets/social-preview.png`,
			date: article.date,
			link: `${SITE_URL}/news/article/${article.slug}/`,
			...(article.ru?.title ? { title_ru: article.ru.title } : {}),
			...(article.ru?.summary ? { summary_ru: article.ru.summary } : {}),
		})),
	}
}

export function rssFeed(articles) {
	const items = articles
		.map(
			(article) => `
		<item>
			<title>${escapeHtml(article.en.title)}</title>
			<link>${SITE_URL}/news/article/${article.slug}/</link>
			<guid>${SITE_URL}/news/article/${article.slug}/</guid>
			<pubDate>${new Date(article.date).toUTCString()}</pubDate>
			<description>${escapeHtml(article.en.summary)}</description>
		</item>`,
		)
		.join('')
	return `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
	<channel>
		<title>Noctrinth News</title>
		<link>${SITE_URL}/news/</link>
		<description>News from Noctrinth, a Modrinth App fork.</description>${items}
	</channel>
</rss>
`
}

/** Each article's folder, pictures and all, copied to where its page is. */
export function copyArticleAssets(articles, outDir) {
	for (const article of articles) {
		cpSync(article.folder, join(outDir, 'news', 'article', article.slug), {
			recursive: true,
			filter: (src) => !src.endsWith('.md'),
		})
	}
}
