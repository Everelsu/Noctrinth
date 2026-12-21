// The site's look, aligned with Noctrinth's dark obsidian + amethyst palette,
// and the shared page frame: sticky navigation bar, footer, and language menu.

import { homePath, languages } from './site-languages.mjs'
import { escapeHtml } from './site-markdown.mjs'

export const REPO = 'https://github.com/Everelsu/Noctrinth'
export const PLUGINS_REPO = 'https://github.com/Everelsu/Noctrinth-Plugins'
export const TEMPLATE_REPO = 'https://github.com/Everelsu/Noctrinth-Plugin-Template'
export const CATALOG_URL = 'https://everelsu.github.io/Noctrinth-Plugins/index.json'
/** Where the site is published, for the links that have to be absolute (the news feed). */
export const SITE_URL = 'https://noctrinth.com'
export const APP_SCREENSHOT = 'assets/curseforge-packs.jpg'
export const DISCORD_INVITE_URL = 'https://discord.gg/jfsRQ2Qu9G'

export function translator(language) {
	return (en, ru, uk, de) => ({ en, ru, uk, de })[language]
}

const LANG_MENU = `
	(function () {
		const menu = document.querySelector('.languages')
		const links = menu.querySelectorAll('a')
		function syncLinks() {
			for (const link of links) {
				link.hash = location.hash
				link.search = location.search
			}
		}
		if (location.protocol === 'file:') {
			for (const link of document.querySelectorAll('a[href$="/"]')) {
				if (link.protocol === 'file:') link.href += 'index.html'
			}
		}
		syncLinks()
		window.addEventListener('hashchange', syncLinks)
		window.addEventListener('locationchange', syncLinks)
		document.addEventListener('click', event => {
			if (!menu.contains(event.target)) menu.open = false
		})
		document.addEventListener('keydown', event => {
			if (event.key === 'Escape' && menu.open) {
				menu.open = false
				menu.querySelector('summary').focus()
			}
		})
		menu.addEventListener('focusout', event => {
			if (event.relatedTarget && !menu.contains(event.relatedTarget)) menu.open = false
		})
	})()
`

/**
 * Smooth page transition fallback for browsers without cross-document View
 * Transitions (such as Firefox / Gecko). Chromium and Safari use native
 * `@view-transition { navigation: auto; }` instead.
 */
const PAGE_TRANSITION_SCRIPT = `
	(function () {
		if ('onpageswap' in window) return;
		if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		var root = document.documentElement;
		root.classList.add('site-page-enter');
		window.addEventListener('pageshow', function (event) {
			root.classList.remove('site-page-leaving');
			if (event.persisted) root.classList.remove('site-page-enter');
		});
		document.addEventListener('click', function (event) {
			if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
			var link = event.target && event.target.closest ? event.target.closest('a[href]') : null;
			if (!link || link.target || link.hasAttribute('download')) return;
			var url;
			try { url = new URL(link.href, location.href); } catch { return; }
			if (url.origin !== location.origin) return;
			if (url.pathname === location.pathname && url.search === location.search) return;
			event.preventDefault();
			root.classList.add('site-page-leaving');
			setTimeout(function () { location.href = url.href; }, 120);
		});
	})();
`

/** Dates written in the page's language, from \`<time datetime>\` elements. */
const DATE_SCRIPT = `
	(function () {
		var lang = document.documentElement.lang;
		var fmt = new Intl.DateTimeFormat(lang, { year: 'numeric', month: 'long', day: 'numeric' });
		function update() {
			lang = document.documentElement.lang;
			fmt = new Intl.DateTimeFormat(lang, { year: 'numeric', month: 'long', day: 'numeric' });
			var nodes = document.querySelectorAll('time[datetime][data-date]');
			for (var i = 0; i < nodes.length; i++) {
				var d = new Date(nodes[i].getAttribute('datetime'));
				if (!isNaN(d.getTime())) nodes[i].textContent = fmt.format(d);
			}
		}
		update();
		new MutationObserver(update).observe(document.documentElement, { attributes: true, attributeFilter: ['data-lang'] });
	})();
`

export const BASE_CSS = `
	@view-transition { navigation: auto; }
	:root {
		interpolate-size: allow-keywords;
		--surface-1: #15161a;
		--surface-2: #202126;
		--surface-3: #2a2b31;
		--surface-4: #35363e;
		--surface-5: #484952;
		--bg: var(--surface-1);
		--bg-raised: var(--surface-3);
		--button-bg: var(--surface-3);
		--button-border: rgba(205, 190, 240, 0.12);
		--divider: rgba(205, 190, 240, 0.1);
		--text: #c2c5cf;
		--text-contrast: #f8f7fc;
		--text-secondary: #a3a6b3;
		--brand: #c084fc;
		--brand-strong: #a855f7;
		--brand-highlight: rgba(192, 132, 252, 0.18);
		--brand-gradient-bg: radial-gradient(900px 420px at 50% -10%, rgba(168, 85, 247, 0.2), transparent 70%), linear-gradient(180deg, rgba(35, 18, 58, 0.35) 0%, rgba(17, 16, 23, 0) 100%);
		--brand-gradient-border: rgba(192, 132, 252, 0.14);
		--link: #c792ff;
		--radius-md: 0.75rem;
		--radius-lg: 1rem;
		--radius-xl: 1.25rem;
	}

	* { box-sizing: border-box; }
	html { scroll-padding-top: 5rem; }
	:focus-visible { outline: 3px solid var(--brand); outline-offset: 3px; }
	@media (prefers-reduced-motion: no-preference) {
		html { scroll-behavior: smooth; }
		::view-transition-old(root) { animation: site-vt-out 160ms cubic-bezier(0.4, 0, 1, 1) both; }
		::view-transition-new(root) { animation: site-vt-in 220ms cubic-bezier(0.22, 1, 0.36, 1) both; }
		html.site-page-enter main,
		html.site-page-enter .hero,
		html.site-page-enter .page-hero {
			animation: site-vt-in 220ms cubic-bezier(0.22, 1, 0.36, 1) both;
		}
		html.site-page-leaving main,
		html.site-page-leaving .hero,
		html.site-page-leaving .page-hero {
			animation: site-vt-out 120ms cubic-bezier(0.4, 0, 1, 1) both;
		}
	}
	@keyframes site-vt-out { to { opacity: 0; transform: translateY(-4px); } }
	@keyframes site-vt-in { from { opacity: 0; transform: translateY(6px); } }
	html, body {
		margin: 0;
		background: var(--bg);
		color: var(--text);
		font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
		font-size: 16px;
		line-height: 1.55;
		-webkit-font-smoothing: antialiased;
	}
	.page-hero {
		background: #100e17 var(--maze) center / cover no-repeat;
		padding-block: clamp(2rem, 4vw, 3.5rem);
	}
	.page-hero h1 {
		font-size: clamp(2rem, 4.25vw, 3.75rem);
		font-weight: 500;
		line-height: 1.12;
		letter-spacing: -0.035em;
		color: var(--text-contrast);
		margin: 0;
		text-wrap: balance;
		overflow-wrap: anywhere;
	}
	.page-hero p { margin: 0.875rem 0 0; max-width: 46rem; font-size: 1.0625rem; line-height: 1.6; }
	.page-actions { display: flex; flex-wrap: wrap; gap: 0.625rem; margin-top: 1.5rem; }
	.page-actions .btn { min-height: 2.75rem; }
	.filter-pills { display: flex; flex-wrap: wrap; gap: 0.5rem; }
	.filter-pills .btn { min-height: 2.5rem; font-size: 0.9375rem; padding: 0.5rem 0.875rem; }
	.filter-pills .btn[aria-pressed="true"] { background: var(--brand-highlight); color: var(--brand); border-color: transparent; }
	@media (max-width: 540px) {
		.page-actions, .filter-pills { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.page-actions .btn, .filter-pills .btn { padding-inline: 0.5rem; text-align: center; overflow-wrap: anywhere; }
		.page-actions .btn:first-child:nth-last-child(odd), .filter-pills .btn:first-child:nth-last-child(odd) { grid-column: 1 / -1; }
	}
	a { color: var(--link); text-decoration: none; }
	a:hover { text-decoration: underline; }
	img { max-width: 100%; }
	code {
		background: var(--surface-2);
		border: 1px solid var(--button-border);
		padding: 0.08rem 0.38rem;
		border-radius: 6px;
		font-size: 0.86em;
		color: #e9d5ff;
		font-family: 'JetBrains Mono', ui-monospace, Menlo, monospace;
	}
	pre {
		margin: 1rem 0;
		padding: 1rem 1.15rem;
		border-radius: var(--radius-lg);
		background: #0c0b12;
		border: 1px solid var(--button-border);
		overflow-x: auto;
		line-height: 1.55;
	}
	pre code {
		background: none;
		border: 0;
		padding: 0;
		color: #e4dff2;
		font-size: 0.85rem;
	}

	.container { max-width: 58rem; margin-inline: auto; padding-inline: 1.5rem; }
	.container--wide { max-width: 74rem; }

	.nav {
		position: sticky;
		top: 0;
		z-index: 30;
		background: var(--surface-2);
		border-bottom: 1px solid var(--divider);
		view-transition-name: site-nav;
	}
	.nav__inner { display: flex; align-items: center; gap: 1.25rem; height: 4rem; }
	.nav__brand {
		display: inline-flex;
		align-items: center;
		gap: 0.6rem;
		min-height: 2.25rem;
		padding: 0.25rem 0.35rem;
		margin-left: -0.35rem;
		border-radius: 0.75rem;
		color: var(--text-contrast);
		font-weight: 800;
		font-size: 1.12rem;
		letter-spacing: -0.02em;
		flex-shrink: 0;
		transition: background 0.15s ease;
	}
	.nav__brand:hover { background: var(--surface-3); text-decoration: none; }
	.nav__logo {
		width: 28px;
		height: 28px;
		flex-shrink: 0;
		display: block;
	}
	.nav__links {
		display: flex;
		align-items: center;
		gap: 0.25rem;
		margin-right: auto;
		min-width: 0;
		overflow-x: auto;
		scrollbar-width: none;
	}
	.nav__links::-webkit-scrollbar { display: none; }
	.nav__links a {
		color: var(--text);
		font-weight: 600;
		font-size: 0.94rem;
		padding: 0.45rem 0.85rem;
		border-radius: 0.625rem;
		white-space: nowrap;
		transition: background 0.15s ease, color 0.15s ease;
	}
	.nav__links a:hover { background: var(--surface-3); color: var(--text-contrast); text-decoration: none; }
	.nav__links a[aria-current="page"] { background: var(--brand-highlight); color: var(--brand); }
	.nav__actions { display: flex; gap: 0.5rem; align-items: center; flex-shrink: 0; }

	.btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		min-height: 2.25rem;
		padding: 0.5rem 1rem;
		border-radius: 0.625rem;
		border: 1px solid var(--button-border);
		background: var(--button-bg);
		color: var(--text-contrast);
		font: inherit;
		font-size: 0.93rem;
		font-weight: 600;
		cursor: pointer;
		transition: background 0.15s ease, border-color 0.15s ease, filter 0.15s ease, transform 0.1s ease;
	}
	.btn:hover { filter: brightness(1.14); border-color: rgba(192, 132, 252, 0.35); text-decoration: none; }
	.btn:active { transform: scale(0.97); }
	.btn--brand {
		background: var(--brand);
		border-color: transparent;
		color: #160c26;
	}
	.btn--brand:hover { filter: brightness(1.07); border-color: transparent; }
	.btn--xl { min-height: 3.1rem; padding: 0.75rem 1.65rem; font-size: 1.05rem; }
	.btn--disabled,
	.btn[disabled] {
		opacity: 0.55;
		cursor: not-allowed;
		border-style: dashed;
	}
	.btn--disabled:hover,
	.btn[disabled]:hover { filter: none; border-color: var(--button-border); }
	.btn--disabled:active,
	.btn[disabled]:active { transform: none; }
	.btn__tag {
		padding: 0.08rem 0.42rem;
		border-radius: 999px;
		background: var(--surface-4);
		color: var(--text-secondary);
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.02em;
	}
	.btn svg { width: 1.1em; height: 1.1em; flex-shrink: 0; }

	.page-title { margin: 2rem 0 0; font-size: 1.875rem; font-weight: 700; color: var(--text-contrast); letter-spacing: -0.02em; }
	.section-heading { margin: 0 0 1rem; font-size: 1.35rem; font-weight: 800; color: var(--text-contrast); letter-spacing: -0.02em; }

	.full-width-bg { background: var(--brand-gradient-bg); border-block: 1px solid var(--brand-gradient-border); }

	.callout {
		padding: 1rem 1.2rem;
		border-radius: var(--radius-lg);
		border: 1px solid var(--button-border);
		background: var(--surface-2);
		font-size: 0.94rem;
		line-height: 1.6;
	}
	.callout strong { color: var(--text-contrast); }
	.callout--warn {
		border-color: rgba(251, 191, 36, 0.28);
		background: rgba(251, 191, 36, 0.07);
	}
	.callout--warn strong { color: #fde68a; }

	.footer {
		margin-top: 5rem;
		padding: 2.25rem 0 3rem;
		border-top: 1px solid var(--divider);
		color: var(--text-secondary);
		font-size: 0.9rem;
	}
	.footer__row { display: flex; flex-wrap: wrap; gap: 0.75rem 1.5rem; align-items: center; justify-content: space-between; }
	.footer a { color: var(--text); }
	.footer a:hover { color: var(--text-contrast); }

	.nav__actions .btn { height: 2.5rem; min-width: 2.5rem; padding: 0.5rem; }
	.nav__actions .btn svg { width: 1.25rem; height: 1.25rem; }
	.languages { position: relative; }
	.languages summary { list-style: none; user-select: none; font-size: 0.875rem; }
	.languages summary::-webkit-details-marker { display: none; }
	.languages summary svg:last-child { transform: rotate(90deg); transition: transform 160ms ease; }
	.languages[open] summary svg:last-child { transform: rotate(-90deg); }
	.languages > div { position: absolute; right: 0; top: calc(100% + 0.5rem); padding: 0.375rem; min-width: 10rem; border: 1px solid var(--surface-4); background: var(--surface-2); border-radius: 0.875rem; box-shadow: 0 12px 32px #0005; }
	.languages a { display: flex; justify-content: space-between; align-items: center; padding: 0.625rem 0.75rem; border-radius: 0.5rem; color: var(--text-contrast); }
	.languages a:hover { background: var(--surface-3); text-decoration: none; }
	.languages a[aria-current] { color: var(--brand); background: var(--brand-highlight); }
	.languages a[aria-current]::after { content: '✓'; }
	@media (prefers-reduced-motion: no-preference) {
		.languages[open] > div, .home details[open] > p { animation: nm-hero-in 180ms ease-out; }
	}
	@media (max-width: 900px) {
		html { scroll-padding-top: 8rem; }
		.container { padding-inline: 1rem; }
		.nav__inner { flex-wrap: wrap; gap: 0.5rem; padding-block: 0.625rem 0.375rem; height: auto; }
		.nav__links { order: 3; width: 100%; justify-content: space-between; flex-wrap: wrap; }
		.nav__links a { padding: 0.5rem 0.25rem; font-size: 0.875rem; }
		.nav__actions { margin-left: auto; }
	}
	@media (max-width: 420px) {
		.nav__brand { gap: 0.375rem; font-size: 1rem; }
		.nav__links a { padding-inline: 0.375rem; font-size: 0.8125rem; }
		.nav__actions { gap: 0.25rem; }
		.languages summary svg:first-child { display: none; }
	}
	@media (max-width: 389px) {
		.nav__links { display: grid; grid-template-columns: repeat(2, 1fr); text-align: center; }
		html { scroll-padding-top: 11rem; }
	}
	@media (prefers-reduced-motion: reduce) {
		*, *::before, *::after { animation: none !important; transition: none !important; }
	}

	@keyframes nm-hero-in {
		from { opacity: 0; transform: translateY(14px); }
		to { opacity: 1; transform: translateY(0); }
	}

`

const ICONS = {
	github:
		'<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.38-3.88-1.38-.53-1.33-1.28-1.69-1.28-1.69-1.05-.71.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.71 1.26 3.37.96.1-.75.4-1.26.73-1.55-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.29 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.8 1.19 1.83 1.19 3.09 0 4.42-2.7 5.39-5.26 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5Z"/></svg>',
	download:
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/></svg>',
	rss: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 11a9 9 0 0 1 9 9"/><path d="M4 4a16 16 0 0 1 16 16"/><circle cx="5" cy="19" r="1"/></svg>',
	changelog:
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="5" cy="6" r="3"/><path d="M5 9v6"/><circle cx="5" cy="18" r="3"/><path d="M12 3v18"/><circle cx="19" cy="6" r="3"/><path d="M16 15.7A9 9 0 0 0 19 9"/></svg>',
	chevron:
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>',
	plug: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>',
	book: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/></svg>',
	external:
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>',
	search:
		'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>',
	discord:
		'<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.32 4.37a19.8 19.8 0 0 0-4.89-1.52.07.07 0 0 0-.08.04c-.21.38-.45.87-.61 1.25a18.27 18.27 0 0 0-5.49 0 12.64 12.64 0 0 0-.62-1.25.08.08 0 0 0-.08-.04A19.74 19.74 0 0 0 3.67 4.37a.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.22-2a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13c.13-.09.25-.19.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01c.12.1.25.2.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.37 1.22 2a.08.08 0 0 0 .08.03 19.83 19.83 0 0 0 6-3.03.08.08 0 0 0 .03-.06c.5-5.18-.84-9.68-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.95 2.42-2.16 2.42Z"/></svg>',
}

export function icon(name) {
	return ICONS[name]
}

/**
 * A whole page: head, the bar along the top, `body`, the footer.
 *
 * `prefix` reaches the site root from this page, since GitHub Pages serves the
 * site under `/<repo>/` and root-relative links would leave it.
 */
export function page({
	title,
	description,
	prefix = '',
	current,
	cover = APP_SCREENSHOT,
	path = current === 'home' ? '' : `${current}/`,
	language,
	css = '',
	head = '',
	body,
	scripts = '',
}) {
	const lang = language ?? 'en'
	const translate = translator(lang)
	const codes = Object.keys(languages)
	const root = prefix + (lang === 'en' ? '' : '../')
	const canonical = escapeHtml(`${SITE_URL}/${homePath(lang)}${path}`)
	const switcher = `<details class="languages">
		<summary class="btn" aria-label="${({ en: 'Language', ru: 'Язык', uk: 'Мова', de: 'Sprache' })[lang]}">
			<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="12" cy="12" r="10"/><ellipse cx="12" cy="12" rx="4" ry="10"/><path d="M2 12h20"/></svg>
			<span>${lang.toUpperCase()}</span>${icon('chevron')}
		</summary>
		<div>${codes.map(code => `<a lang="${code}" hreflang="${code}" href="${root + homePath(code) + path || './'}"${code === lang ? ' aria-current="true"' : ''}>${languages[code]}</a>`).join('')}</div>
	</details>`
	const link = (href, label, key) =>
		`<a href="${prefix}${href}"${current === key ? ' aria-current="page"' : ''}>${label}</a>`
	const desc =
		description ??
		'A Modrinth App fork with Ely.by and offline accounts, CurseForge packs, plugins, themes, and skins for everyone on offline servers.'

	return `<!DOCTYPE html>
<html lang="${lang}" data-lang="${lang}">
<head>
	<meta charset="UTF-8">
	<meta name="viewport" content="width=device-width, initial-scale=1">
	<title>${escapeHtml(title)}</title>
	<meta name="description" content="${escapeHtml(desc)}">
	<link rel="canonical" href="${canonical}">
	${codes.map(code => `<link rel="alternate" hreflang="${code}" href="${SITE_URL}/${homePath(code)}${path}">`).join('\n\t')}
	<link rel="alternate" hreflang="x-default" href="${SITE_URL}/${path}">
	<meta property="og:url" content="${canonical}">
	<meta property="og:type" content="${path.startsWith('news/article/') ? 'article' : 'website'}">
	<meta name="robots" content="max-image-preview:large">
	<meta property="og:title" content="${escapeHtml(title)}">
	<meta property="og:description" content="${escapeHtml(desc)}">
	<meta property="og:image" content="${SITE_URL}/${escapeHtml(cover)}">
	<meta name="twitter:card" content="summary_large_image">
	<meta name="google-site-verification" content="ayBhsFYwpg8Dii-9MgI3aKSmUTBK_eOpAa3P1ohrrds" />
	<link rel="icon" type="image/svg+xml" href="${root}logo.svg">
	<link rel="alternate" type="application/json" title="Noctrinth news" href="${root}news/feed/articles.json">
	<link rel="preconnect" href="https://fonts.googleapis.com">
	<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
	<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800&family=JetBrains+Mono:wght@400;500&display=swap">
	<style>:root { --maze: url('${root}assets/maze.svg'); }${BASE_CSS}${css}</style>
	${head}
</head>
<body>
	<nav class="nav">
		<div class="container container--wide nav__inner">
			<a class="nav__brand" href="${prefix || './'}" data-home aria-label="Noctrinth">
				<svg class="nav__logo" viewBox="0 0 552 552" fill="none" aria-hidden="true"><path transform="rotate(45 276 276)" fill-rule="evenodd" clip-rule="evenodd" fill="var(--brand)" d="M81 81H231V171H201V111H111V171H81ZM261 81H471V171H441V111H291V171H261ZM141 141H171V201H291V261H321V141H411V411H381V351H261V231H171V291H141ZM381 171H351V291H291V321H381ZM81 201H111V441H261V381H291V471H81ZM441 201H471V471H321V381H351V441H441ZM201 261H231V411H141V321H171V381H201Z"/></svg>
				<span class="nav__brand-name">noctrinth</span>
			</a>
			<div class="nav__links">
				${link('plugins/', translate('Plugins', 'Плагины', 'Плагіни', 'Plugins'), 'plugins')}
				${link('docs/', translate('Docs', 'Документация', 'Довідка', 'Doku'), 'docs')}
				${link('news/', translate('News', 'Новости', 'Новини', 'News'), 'news')}
				${link('changelog/', translate('Changelog', 'Изменения', 'Зміни', 'Änderungen'), 'changelog')}
			</div>
			<div class="nav__actions">
				${switcher}
				<a class="btn" href="${DISCORD_INVITE_URL}" rel="noopener" aria-label="Discord">${icon('discord')}</a>
				<a class="btn" href="${REPO}" rel="noopener" aria-label="GitHub">${icon('github')}</a>
			</div>
		</div>
	</nav>
	${body}
	<footer class="footer">
		<div class="container container--wide footer__row">
			<span>${translate(
				'Noctrinth is an independent fork of the Modrinth App, not affiliated with or endorsed by Rinth, Inc.',
				'Noctrinth — независимый форк Modrinth App, не связанный с Rinth, Inc. и не одобренный ею.',
				'Noctrinth — незалежний форк Modrinth App, не пов’язаний із Rinth, Inc. і не схвалений нею.',
				'Noctrinth ist ein unabhängiger Fork der Modrinth App und wird von Rinth, Inc. weder betrieben noch unterstützt.',
			)}</span>
			<span>
				<a href="${prefix}plugins/">${translate('Plugins', 'Плагины', 'Плагіни', 'Plugins')}</a> ·
				<a href="${prefix}docs/">${translate('Docs', 'Документация', 'Довідка', 'Doku')}</a> ·
				<a href="${REPO}" rel="noopener">GitHub</a> ·
				<a href="${REPO}/issues" rel="noopener">${translate('Issues', 'Сообщить об ошибке', 'Повідомити про помилку', 'Fehler melden')}</a> ·
				<a href="${root}news/feed/rss.xml">RSS</a> ·
				GPL-3.0
			</span>
		</div>
	</footer>
	<script>${LANG_MENU}</script>
	<script>${DATE_SCRIPT}</script>
	<script>${PAGE_TRANSITION_SCRIPT}</script>
	${scripts}
</body>
</html>
`
}

/** A date the page rewrites into its own language; the English one stands in without JavaScript. */
export function dateTag(iso) {
	const d = new Date(iso)
	const text = Number.isNaN(d.getTime())
		? ''
		: new Intl.DateTimeFormat('en-US', { year: 'numeric', month: 'long', day: 'numeric' }).format(d)
	return `<time datetime="${iso}" data-date>${text}</time>`
}
