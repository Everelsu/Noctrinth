import { readFileSync } from 'node:fs'

import { articleCard, NEWS_CSS } from './site-news.mjs'
import { homeCopy, homePath } from './site-languages.mjs'
import { DISCORD_INVITE_URL, icon, APP_SCREENSHOT, page, REPO, SITE_URL } from './site-style.mjs'

function asset(path) {
	return readFileSync(new URL('../../packages/assets/' + path + '.svg', import.meta.url), 'utf8')
		.trim().replace('<svg ', '<svg aria-hidden="true" ')
}

const HOME_CSS = `
	.hero { position: relative; isolation: isolate; text-align: center; padding: clamp(3rem, 6vw, 5rem) 1rem 0; }
	.hero::before {
		content: ''; position: absolute; inset: 0; z-index: -1;
		background: #100e17 var(--maze) center top / max(100%, 95rem) auto no-repeat;
		mask-image: linear-gradient(black 15%, transparent 65%);
	}
	.hero h1, .home h2, .home h3 { margin: 0; color: var(--text-contrast); font-weight: 600; text-wrap: balance; }
	.hero h1 { font-size: clamp(2.25rem, 6.25vw, 5.25rem); letter-spacing: -0.045em; line-height: 1.06; }
	.hero p { max-width: 56rem; margin: 1.5rem auto; font-size: clamp(1.05rem, 1.8vw, 1.5rem); line-height: 1.4; text-wrap: balance; }
	.actions, .options { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.75rem; }
	.actions .btn { padding: 0.875rem 1.5rem; border-radius: 0.875rem; }
	.actions .btn + .btn { background: var(--surface-1); border-color: var(--surface-5); }
	.actions .btn[href="#install"] + .btn, #download-os:empty, .home [hidden] { display: none; }
	.preview { display: block; max-width: 65rem; margin: 2.5rem auto 0; box-shadow: 0 1rem 3rem #0004; }
	.shot { display: block; border-radius: 0.875rem; overflow: hidden; cursor: zoom-in; }
	.shot img { display: block; width: 100%; height: auto; }
	.lightbox {
		width: min(96vw, 120rem); max-width: none; max-height: 96dvh; padding: 0; border: 0; background: transparent;
		opacity: 0; transform: scale(0.96);
		transition: opacity 180ms ease, transform 200ms cubic-bezier(0.22, 1, 0.36, 1), overlay 180ms allow-discrete, display 180ms allow-discrete;
	}
	.lightbox[open] { opacity: 1; transform: scale(1); }
	.lightbox::backdrop {
		background: #07080be8; opacity: 0;
		transition: opacity 180ms ease, overlay 180ms allow-discrete, display 180ms allow-discrete;
	}
	.lightbox[open]::backdrop { opacity: 1; }
	@starting-style {
		.lightbox[open] { opacity: 0; transform: scale(0.96); }
		.lightbox[open]::backdrop { opacity: 0; }
	}
	.lightbox img { display: block; margin: auto; max-height: 95dvh; border-radius: 0.75rem; cursor: zoom-out; }
	.lightbox button { position: fixed; top: 1rem; right: 1rem; padding: 0; width: 2.75rem; height: 2.75rem; }
	body:has(.lightbox[open]) { overflow: hidden; }
	.home { max-width: 68rem; }
	.home > section { margin-top: clamp(3rem, 7vw, 6rem); }
	.home h2 { font-size: clamp(1.75rem, 3.4vw, 2.75rem); line-height: 1.14; letter-spacing: -0.035em; }
	.home .feature-panel h2, .home h3 { font-size: 1.375rem; line-height: 1.25; letter-spacing: -0.02em; }
	.features, .platforms { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; }
	.feature-panel, .platform, .faq-list { background: var(--surface-2); border-radius: var(--radius-lg); }
	.feature-panel { display: flex; flex-direction: column; padding: 1.5rem; }
	.feature-panel p, .platform p, .faq p { margin: 0.75rem 0 0; line-height: 1.6; }
	.feature-panel .shot { margin-top: auto; }
	.feature-panel > div { margin-bottom: 1.5rem; }
	.feature-panel .shot { aspect-ratio: 16 / 9; background: var(--surface-1); }
	.shot--settings img { width: 152%; max-width: none; margin-left: -26%; margin-top: -3%; }
	.shot--skins img { width: 145%; max-width: none; margin-top: -3%; }
	.shot--library img { width: 125%; max-width: none; margin-top: -13%; }
	.platforms { grid-template-columns: repeat(3, minmax(0, 1fr)); margin-block: 1.5rem; }
	.platform { display: flex; flex-direction: column; padding: 1.25rem; }
	.platform h3 { display: flex; align-items: center; gap: 0.75rem; }
	.platform h3 svg { width: 1.5rem; height: 1.5rem; }
	.platform p { font-size: 0.9375rem; margin-bottom: 1.5rem; }
	.options { margin-top: auto; flex-direction: column; gap: 0.5rem; }
	.options .btn { min-height: 2.75rem; }
	.platform:last-child .options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
	.platform:last-child .btn { font-size: 0.8125rem; padding: 0.5rem 0.25rem; }
	.section-row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 1rem; }
	.home .news-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 1rem; margin-top: 1.5rem; }
	.home .news-card h3 { font-size: 1.125rem; }
	.faq { max-width: 52rem; margin-inline: auto; }
	.faq-list { margin-top: 1.5rem; padding-inline: clamp(1rem, 3vw, 1.5rem); }
	.faq details + details { border-top: 1px solid var(--divider); }
	.faq summary { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding-block: 1.25rem; color: var(--text-contrast); cursor: pointer; list-style: none; font-weight: 600; }
	.faq summary::-webkit-details-marker { display: none; }
	.faq summary svg { color: var(--text-secondary); width: 1.25rem; height: 1.25rem; flex-shrink: 0; transition: transform 160ms ease; }
	.faq summary:hover svg { color: var(--brand); }
	.faq details[open] summary svg { transform: rotate(180deg); }
	.faq details::details-content {
		block-size: 0;
		opacity: 0;
		overflow: clip;
		transition:
			block-size 240ms cubic-bezier(0.22, 1, 0.36, 1),
			opacity 200ms ease,
			content-visibility 240ms allow-discrete;
	}
	.faq details[open]::details-content {
		block-size: auto;
		opacity: 1;
	}
	.faq p { margin: -0.5rem 0 0; padding: 0 1.5rem 1.25rem 0; }
	@media (prefers-reduced-motion: reduce) {
		.faq summary svg, .faq details::details-content, .lightbox, .lightbox::backdrop { transition: none; }
	}
	@media (max-width: 960px) {
		.platforms { grid-template-columns: 1fr; }
		.platform:last-child .options { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.platform p { margin-bottom: 1rem; }
	}
	@media (max-width: 740px) {
		.features, .home .news-grid { grid-template-columns: minmax(0, 1fr); }
		.feature-panel { padding: 1rem; }
		.faq p { padding-right: 0; }
		.home .news-grid { gap: 2rem; }
		.hero h1 { overflow-wrap: anywhere; }
	}
	@media (max-width: 560px) {
		.actions .btn { width: 100%; padding-inline: 0.75rem; flex-wrap: wrap; }
		.preview { margin-top: 1.75rem; }
		.shot { border-radius: 0.625rem; }
	}
`

function initGallery() {
	const dialog = document.querySelector('.lightbox')
	const image = dialog.querySelector('img')
	for (const link of document.querySelectorAll('.shot')) {
		link.addEventListener('click', event => {
			if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return
			event.preventDefault()
			image.src = link.href
			image.alt = link.querySelector('img').alt
			dialog.showModal()
		})
	}
	dialog.addEventListener('click', () => dialog.close())
}

function initFaq() {
	if (window.CSS && window.CSS.supports && window.CSS.supports('selector(::details-content)')) return
	if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
	for (const details of document.querySelectorAll('.faq details')) {
		const summary = details.querySelector('summary')
		if (!summary) continue
		let anim = null
		summary.addEventListener('click', event => {
			event.preventDefault()
			if (anim) anim.cancel()
			const closing = details.open
			const start = details.offsetHeight
			if (!closing) details.open = true
			const end = closing ? summary.offsetHeight : details.offsetHeight
			details.style.overflow = 'hidden'
			anim = details.animate(
				{ height: [`${start}px`, `${end}px`] },
				{ duration: 220, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
			)
			anim.onfinish = () => {
				if (closing) details.open = false
				details.style.height = ''
				details.style.overflow = ''
				anim = null
			}
			anim.oncancel = () => {
				details.style.height = ''
				details.style.overflow = ''
				anim = null
			}
		})
	}
}

export function renderHome({ articles, language = 'en' }) {
	const copy = homeCopy(language, REPO, DISCORD_INVITE_URL)
	const path = homePath(language)
	const prefix = path ? '../' : ''
	const release = REPO + '/releases/latest'
	const title = copy.title
	const description = copy.description
	const instructions = [
		['Windows', 'windows', copy.windows, { windows: 'Windows x64', windowsArm: 'Windows ARM64' }],
		['macOS', 'apple', copy.mac, { macos: 'macOS Universal' }],
		['Linux', 'linux', copy.linux, {
			appimage: 'AppImage · x64', appimageArm: 'AppImage · ARM64',
			deb: '.deb · x64', debArm: '.deb · ARM64',
			rpm: '.rpm · x64', rpmArm: '.rpm · ARM64',
		}],
	]
	const faq = [
		[copy.firstLaunch, copy.firstSteps],
		[copy.forkQuestion, copy.forkAnswer],
		[copy.javaQuestion, copy.javaAnswer],
		[copy.updateQuestion, copy.updateAnswer],
		[copy.pluginQuestion, copy.pluginAnswer],
		[copy.crashQuestion, copy.crashAnswer],
	]
	const features = [
		[copy.importTitle, copy.importHint, 'assets/modpacks.jpg', copy.catalogAlt, 'catalog'],
		[copy.searchTitle, copy.searchHint, 'changelog/screenshots/0.18.0_mainpage.png', copy.libraryAlt, 'library'],
		[copy.skinsTitle, copy.skinsHint, 'changelog/screenshots/0.18.0_elybyskin.png', copy.skinsAlt, 'skins'],
		[copy.themesTitle, copy.themesHint, 'assets/appearance.jpg', copy.appearanceAlt, 'settings'],
	]
	const body = `
	<header class="hero">
		<h1>${copy.heading}</h1>
		<p>${copy.intro}</p>
		<div class="actions">
			<a class="btn btn--brand btn--xl" id="download-main" href="${release}">
				${icon('download')} ${copy.download} <span id="download-os"></span>
			</a>
			<a class="btn btn--xl" href="#install">${asset('icons/arrow-down')} ${copy.setup}</a>
		</div>
		<a class="shot preview" href="${prefix}${APP_SCREENSHOT}">
			<img src="${prefix}${APP_SCREENSHOT}" width="1920" height="1080" fetchpriority="high" alt="${copy.heroAlt}">
		</a>
	</header>
	<dialog class="lightbox" aria-label="Noctrinth">
		<button class="btn" aria-label="${copy.close}">${asset('icons/x')}</button>
		<img alt="">
	</dialog>
	<main class="home container">
		<section class="features">
			${features.map(([heading, text, file, alt, type]) => `<article class="feature-panel">
				<div>
					<h2>${heading}</h2>
					<p>${text}</p>${type === 'settings' ? `<p><a href="plugins/">${copy.browse}</a> · <a href="docs/">${copy.build}</a></p>` : ''}
				</div>
				<a class="shot shot--${type}" href="${prefix}${file}">
					<img src="${prefix}${file}" loading="lazy" alt="${alt}">
				</a>
			</article>`).join('\n\t\t\t')}
		</section>
		<section class="install" id="install">
			<div class="section-row">
				<h2>${copy.install}</h2>
				<a class="btn" href="${REPO}/releases">${copy.releases}<small id="download-label"></small></a>
			</div>
			<div class="platforms">
				${instructions.map(([label, logo, text, installers]) => `<article class="platform">
					<h3>${asset('external/' + logo)} ${label}</h3>
					<p>${text}</p>
					<div class="options">${Object.entries(installers).map(([key, name]) =>
						`<a class="btn" href="${release}" data-os="${key}">${logo === 'linux' ? '' : icon('download')} ${name}</a>`,
					).join('')}</div>
				</article>`).join('\n\t\t\t\t')}
			</div>
		</section>
		${articles.length ? `<section>
			<div class="section-row">
				<h2>${copy.news}</h2>
				<a class="btn" href="news/">${copy.allNews} ${icon('chevron')}</a>
			</div>
			<div class="news-grid">${articles.slice(0, 3).map(article => articleCard(article, '', language)).join('')}</div>
		</section>` : ''}
		<section class="faq" id="faq">
			<h2>${copy.faq}</h2>
			<div class="faq-list">${faq.map(([label, answer]) => `<details>
				<summary>${label}${asset('icons/chevron-down')}</summary>
				<p>${answer}</p>
			</details>`).join('')}</div>
		</section>
	</main>`

	const url = SITE_URL + '/' + path
	const app = {
		'@context': 'https://schema.org',
		'@type': 'SoftwareApplication',
		name: 'Noctrinth',
		applicationCategory: 'GameApplication',
		operatingSystem: 'Windows, macOS, Linux',
		inLanguage: language,
		description,
		url,
		downloadUrl: url + '#install',
		screenshot: SITE_URL + '/' + APP_SCREENSHOT,
		offers: { '@type': 'Offer', price: 0, priceCurrency: 'USD' },
	}
	return page({
		title, description, language,
		current: 'home',
		css: NEWS_CSS + HOME_CSS,
		head: `<script type="application/ld+json">${JSON.stringify(app)}</script>`,
		body,
		scripts: `<script>(${initGallery})();(${initFaq})();</script><script>${downloadScript()}</script>`,
	})
}

/**
 * Points the main button at this computer's installer, from the latest release.
 *
 * Asked of GitHub's API, which needs no key for a public repository; if it does
 * not answer, the links baked in at build time already work.
 */
function downloadScript() {
	return `
	(function () {
		var ua = (navigator.userAgent || '').toLowerCase();
		var os = /android|iphone|ipad|ipod/.test(ua) ? null : /mac/.test(ua) ? 'macos' : /linux/.test(ua) ? 'appimage' : /windows/.test(ua) ? 'windows' : null;
		var arch = /aarch64|arm64/.test(ua) ? 'arm' : os !== 'windows' && /x86_64|amd64|x64/.test(ua) ? 'x86' : null;
		var names = { windows: 'Windows x64', windowsArm: 'Windows ARM64', macos: 'macOS Universal', appimage: 'Linux x64', appimageArm: 'Linux ARM64' };
		var main = document.getElementById('download-main');
		var label = document.getElementById('download-label');
		var platform = document.getElementById('download-os');
		var available = {};
		var version = null;
		var releasePage = ${JSON.stringify(`${REPO}/releases/latest`)};

		function apply() {
			label.textContent = version ? ' · v' + version : '';
			if (!os) { main.href = '#install'; return; }
			var key = os === 'macos' ? os : arch === 'arm' ? os + 'Arm' : arch === 'x86' ? os : null;
			main.href = key && available[key] ? available[key] : releasePage;
			platform.textContent = key && available[key] ? names[key] : os === 'macos' ? 'macOS' : os === 'windows' ? 'Windows' : 'Linux';
		}
		apply();

		if (navigator.userAgentData && navigator.userAgentData.getHighEntropyValues) {
			navigator.userAgentData.getHighEntropyValues(['architecture', 'bitness'])
				.then(function (data) {
					if (data.architecture === 'arm' || data.architecture === 'x86') {
						arch = data.bitness === '64' ? data.architecture : null;
						apply();
					}
				})
				.catch(function () {});
		}

		fetch('https://api.github.com/repos/Everelsu/Noctrinth/releases/latest')
			.then(function (r) { return r.ok ? r.json() : null; })
			.then(function (release) {
				if (!release || !Array.isArray(release.assets)) return;
				releasePage = release.html_url || releasePage;
				version = String(release.tag_name || '').replace(/^(?:noctrinth-)?v/, '');
				var patch = String(release.body || '').match(/^<!-- noctrinth-build:([1-9][0-9]*) -->$/m);
				var assetVersion = version + (patch ? '-build.' + patch[1] : '');
				var assetPrefix = 'Noctrinth_' + assetVersion + '_';
				var rpmPrefix = 'Noctrinth-' + assetVersion + '-';
				var patterns = { windowsArm: /_arm64-setup\\.exe$/, windows: /_x64-setup\\.exe$/, macos: /_universal\\.dmg$/, appimage: /_amd64\\.AppImage$/, appimageArm: /_aarch64\\.AppImage$/, deb: /_amd64\\.deb$/, debArm: /_arm64\\.deb$/, rpm: /-1\\.x86_64\\.rpm$/, rpmArm: /-1\\.aarch64\\.rpm$/ };
				for (var key in patterns) {
					var prefix = key === 'rpm' || key === 'rpmArm' ? rpmPrefix : assetPrefix;
					var asset = release.assets.find(function (a) { return a.name.startsWith(prefix) && patterns[key].test(a.name); });
					var link = document.querySelector('[data-os="' + key + '"]');
					if (asset) available[key] = asset.browser_download_url;
					if (link) {
						link.hidden = !asset;
						link.href = asset ? asset.browser_download_url : releasePage;
					}
				}
				apply();
			})
			.catch(function () {});
	})();`
}
