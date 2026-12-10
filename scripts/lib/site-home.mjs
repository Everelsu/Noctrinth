// The site's front page: what Noctrinth is, the download for this computer,
// what it adds over the Modrinth App, the latest news and a few answers.

import { articleCard, NEWS_CSS } from './site-news.mjs'
import { icon, page, REPO, t } from './site-style.mjs'

const HERO_FEATURES = [
	{
		media: 'assets/accounts.png',
		title: t('Microsoft, Ely.by or just a name', 'Microsoft, Ely.by или просто ник'),
		text: t(
			'Add a Microsoft account, sign in with Ely.by, or play singleplayer and offline servers under any name. All of them sit in one list and you switch with a click.',
			'Добавь аккаунт Microsoft, войди через Ely.by или играй в одиночку и на офлайн-серверах под любым ником. Все аккаунты в одном списке, переключение в один клик.',
		),
	},
	{
		media: 'assets/curseforge-discover.jpg',
		title: t('CurseForge, right next to Modrinth', 'CurseForge прямо рядом с Modrinth'),
		text: t(
			'Switch between Modrinth and CurseForge right on the Discover page to browse and install mods, modpacks, resource packs and shaders. CurseForge files get updates and version switching just like Modrinth ones, restricted mods are automatically matched on Modrinth when available (or picked up from Downloads), and CurseForge profile codes and <code>.zip</code> packs install straight from disk.',
			'Переключайся между Modrinth и CurseForge прямо в «Исследовании» и ставь моды, сборки, ресурспаки и шейдеры в один клик. Файлы с CurseForge обновляются и переключаются по версиям так же, как с Modrinth, ограниченные моды автоматически подхватываются с Modrinth (или из «Загрузок»), а коды профилей и <code>.zip</code>-сборки ставятся прямо с диска.',
		),
	},
	{
		media: 'assets/plugins-settings.jpg',
		title: t('Plugins, themes & Quick CSS', 'Плагины, темы и Quick CSS'),
		text: t(
			'Customize the launcher with pure CSS themes, add new content sources to Discover, or install sandboxed extensions. Browse the <a href="plugins/">Plugin Catalog</a> or build your own using the <a href="docs/">Plugin Docs</a>.',
			'Настраивай внешний вид лаунчера CSS-темами с живыми параметрами, добавляй новые источники в «Исследование» и ставь расширения. Загляни в <a href="plugins/">каталог плагинов</a> или напиши свой по <a href="docs/">документации</a>.',
		),
	},
]

const BENTO_FEATURES = [
	{
		media: 'assets/ely-by-skins.png',
		title: t('Ely.by skins in the launcher', 'Скины Ely.by в лаунчере'),
		text: t(
			'Browse, wear, upload and delete your Ely.by skins in the same grid the Microsoft account uses, without opening the website.',
			'Смотри, надевай, загружай и удаляй скины Ely.by в той же сетке, что и у аккаунта Microsoft, не открывая сайт.',
		),
	},
	{
		media: 'assets/skin-preview.gif',
		title: t('Everyone sees everyone', 'Все видят всех'),
		text: t(
			'Offline servers send no skins, so everyone is Steve. Noctrinth finds each player by name on Ely.by, Mojang and LittleSkin, with capes from OptiFine, LabyMod and MinecraftCapes. No mod needed.',
			'Офлайн-серверы не передают скины, и все ходят Стивами. Noctrinth находит каждого игрока по нику в Ely.by, Mojang и LittleSkin, а плащи берёт из OptiFine, LabyMod и MinecraftCapes. Моды не нужны.',
		),
	},
	{
		media: 'assets/library-search.gif',
		title: t('A library that understands mods', 'Библиотека, которая понимает моды'),
		text: t(
			'<code>@sodium</code> finds every instance with a mod, <code>#shader</code> filters by type, <code>!outdated</code> by state.',
			'<code>@sodium</code> находит все сборки с модом, <code>#shader</code> фильтрует по типу, <code>!outdated</code> по состоянию.',
		),
	},
	{
		media: 'assets/translate.gif',
		title: t('Descriptions in your language', 'Описания на твоём языке'),
		text: t(
			'One button translates a project description with Google Translate or DeepL, and one more brings the original back.',
			'Одна кнопка переводит описание проекта через Google Translate или DeepL, ещё одна возвращает оригинал.',
		),
	},
	{
		media: 'assets/accents.gif',
		wide: true,
		title: t('Made to look like yours', 'Выглядит так, как хочешь ты'),
		text: t(
			'Pick an accent from the presets or any colour on a colour wheel: the whole interface, its backgrounds, the splash screen and the taskbar icon follow it. Put a picture, an animated GIF or a looping video behind the launcher, blurred and darkened as you like, and set the interface in Inter, the system font, the Minecraft font or any font on your computer.',
			'Выбери акцент из готовых или любой цвет на цветовом круге: за ним следует весь интерфейс, его фоны, заставка и иконка на панели задач. Поставь за лаунчером картинку, анимированную GIF или зацикленное видео с размытием и затемнением на вкус и выбери шрифт: Inter, системный, шрифт Minecraft или любой установленный.',
		),
	},
]

const SMALL_FEATURES = [
	t(
		'Instances from Prism, MultiMC, ATLauncher, GDLauncher and CurseForge',
		'Сборки из Prism, MultiMC, ATLauncher, GDLauncher и CurseForge',
	),
	t('Two copies of one instance on two accounts', 'Две копии одной сборки на двух аккаунтах'),
	t('Modern Java for 1.7.10 in one click', 'Современная Java для 1.7.10 в один клик'),
	t('A graphics adapter per Java runtime', 'Своя видеокарта для каждой Java'),
	t('Touchpad swipes back and forward', 'Жесты тачпада: назад и вперёд'),
	t('A proxy for blocked regions', 'Прокси для заблокированных регионов'),
	t(
		'Java from Azul, Temurin, Mojang or a mirror, whichever answers',
		'Java из Azul, Temurin, Mojang или зеркала — откуда скачается',
	),
	t('Changelogs in Russian, Modrinth’s too', 'Списки изменений на русском, и Modrinth тоже'),
	t('Collections and notifications built in', 'Коллекции и уведомления внутри'),
	t('Animated instance icons', 'Анимированные иконки сборок'),
	t('Quick CSS & Safe Mode (Ctrl+Shift+Alt+P)', 'Quick CSS и безопасный режим (Ctrl+Shift+Alt+P)'),
	t('No ads', 'Без рекламы'),
]

const FAQ = [
	{
		q: t('Is this the Modrinth App?', 'Это Modrinth App?'),
		a: t(
			'It is a fork of it. Noctrinth follows every Modrinth App release and keeps its version number, and adds what is listed above. It is not affiliated with Modrinth.',
			'Это его форк. Noctrinth повторяет каждый релиз Modrinth App с тем же номером версии и добавляет то, что перечислено выше. С Modrinth он не связан.',
		),
	},
	{
		q: t('Do I need a licensed Minecraft account?', 'Нужен ли лицензионный аккаунт?'),
		a: t(
			'No. A Microsoft account, an Ely.by account or just a name for singleplayer and offline-mode servers all work.',
			'Нет. Подойдёт аккаунт Microsoft, аккаунт Ely.by или просто ник для одиночной игры и офлайн-серверов.',
		),
	},
	{
		q: t(
			'Will my instances from the Modrinth App come over?',
			'Переедут ли сборки из Modrinth App?',
		),
		a: t(
			'Yes. Open Noctrinth and a banner offers to import them. Prism, MultiMC, ATLauncher, GDLauncher and CurseForge are under Create instance → Import.',
			'Да. Открой Noctrinth, и баннер предложит их импортировать. Prism, MultiMC, ATLauncher, GDLauncher и CurseForge — в «Создать сборку → Импорт».',
		),
	},
	{
		q: t('How does it update?', 'Как он обновляется?'),
		a: t(
			'By itself. Updates are signed and delivered through GitHub Releases; there is nothing to reinstall.',
			'Сам. Обновления подписаны и приходят через GitHub Releases, переустанавливать ничего не нужно.',
		),
	},
	{
		q: t('Something broke. Where do I report it?', 'Что-то сломалось. Куда писать?'),
		a: t(
			`Open an issue on <a href="${REPO}/issues" rel="noopener">GitHub</a>. Settings → Resource management → Export debug info gathers what is needed to look into it.`,
			`Открой issue на <a href="${REPO}/issues" rel="noopener">GitHub</a>. «Настройки → Управление ресурсами → Экспорт отладочной информации» соберёт всё, что нужно для разбора.`,
		),
	},
]

const HOME_CSS = `
	.download__others [hidden] { display: none; }
	.hero { border-bottom: 1px solid var(--brand-gradient-border); background: var(--brand-gradient-bg); padding-top: 1.5rem; }
	.hero__banner-wrap { max-width: 74rem; margin: 0 auto; padding-inline: 1.5rem; }
	.hero__banner { display: block; width: 100%; height: auto; max-height: 360px; object-fit: cover; border-radius: var(--radius-xl); border: 1px solid var(--brand-gradient-border); box-shadow: 0 24px 60px -24px rgba(0, 0, 0, 0.75); }
	.hero__body { text-align: center; padding: 2rem 1.5rem 3rem; }
	.hero__lead { max-width: 44rem; margin: 0 auto; font-size: clamp(1.15rem, 2.4vw, 1.5rem); font-weight: 600; line-height: 1.4; color: var(--text-contrast); }
	.hero__sub { margin: 0.75rem auto 0; max-width: 38rem; color: var(--text-secondary); }
	.download { margin-top: 1.75rem; display: flex; flex-direction: column; align-items: center; gap: 0.9rem; }
	.download__main { box-shadow: 0 10px 40px -12px rgba(199, 138, 255, 0.7); }
	.download__main small { font-weight: 600; opacity: 0.7; }
	.download__others { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.5rem; }
	.download__others .btn { min-height: 2rem; padding: 0.35rem 0.85rem; font-size: 0.875rem; }

	.home-section { margin-top: 4.25rem; }
	.home-section > .section-heading { font-size: 1.85rem; text-align: center; margin-bottom: 2rem; }
	.feature { display: grid; grid-template-columns: 1.15fr 1fr; gap: 2rem; align-items: center; margin-bottom: 1.35rem; padding: 1.35rem; background: var(--surface-2); border: 1px solid var(--button-border); border-radius: var(--radius-xl); transition: border-color 0.2s ease, transform 0.2s ease, box-shadow 0.2s ease; }
	.feature:hover { border-color: rgba(192, 132, 252, 0.3); box-shadow: 0 14px 36px -18px rgba(0, 0, 0, 0.7); }
	.feature--flip { grid-template-columns: 1fr 1.15fr; }
	.feature--flip .feature__media { order: 2; }
	.feature__media { aspect-ratio: 16 / 10; display: flex; align-items: center; justify-content: center; overflow: hidden; border-radius: var(--radius-lg); background: #0d0c13; border: 1px solid var(--button-border); }
	.feature__media img { width: 100%; height: 100%; object-fit: contain; }
	.feature h3 { margin: 0 0 0.5rem; font-size: 1.35rem; font-weight: 700; letter-spacing: -0.015em; color: var(--text-contrast); }
	.feature p { margin: 0; line-height: 1.65; }

	.bento-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1.25rem; margin-top: 1.35rem; }
	.bento-card { display: flex; flex-direction: column; gap: 1rem; padding: 1.25rem; background: var(--surface-2); border: 1px solid var(--button-border); border-radius: var(--radius-xl); transition: border-color 0.2s ease, transform 0.2s ease, box-shadow 0.2s ease; }
	.bento-card:hover { border-color: rgba(192, 132, 252, 0.3); box-shadow: 0 14px 36px -18px rgba(0, 0, 0, 0.7); }
	.bento-card--wide { grid-column: 1 / -1; display: grid; grid-template-columns: 1.15fr 1fr; gap: 2rem; align-items: center; }
	.bento-card h3 { margin: 0 0 0.45rem; font-size: 1.2rem; font-weight: 700; letter-spacing: -0.015em; color: var(--text-contrast); }
	.bento-card p { margin: 0; font-size: 0.96rem; line-height: 1.6; }

	.chips { list-style: none; padding: 0; margin: 2rem 0 0; display: flex; flex-wrap: wrap; justify-content: center; gap: 0.5rem; }
	.chips li { padding: 0.45rem 0.95rem; border-radius: 999px; background: var(--surface-3); border: 1px solid var(--button-border); color: var(--text-contrast); font-size: 0.9rem; font-weight: 500; }
	.section-row { display: flex; align-items: center; justify-content: space-between; gap: 1rem; margin-bottom: 0.5rem; }
	.section-row .section-heading { margin: 0; font-size: 1.75rem; }
	.faq { display: flex; flex-direction: column; gap: 0.65rem; max-width: 52rem; margin: 0 auto; }
	.faq details { background: var(--surface-2); border: 1px solid var(--button-border); border-radius: var(--radius-lg); padding: 0.95rem 1.25rem; }
	.faq summary { list-style: none; cursor: pointer; font-weight: 700; color: var(--text-contrast); display: flex; align-items: center; justify-content: space-between; gap: 1rem; }
	.faq summary::-webkit-details-marker { display: none; }
	.faq__chevron { width: 1.1rem; height: 1.1rem; flex-shrink: 0; color: var(--text-secondary); transition: transform 0.2s ease, color 0.2s ease; transform: rotate(90deg); }
	.faq details[open] .faq__chevron { transform: rotate(-90deg); color: var(--brand); }
	.faq p { margin: 0.7rem 0 0; line-height: 1.65; }

	@media (max-width: 760px) {
		.hero__banner-wrap { padding-inline: 1rem; }
		.feature, .feature--flip, .bento-grid, .bento-card--wide { grid-template-columns: 1fr; }
		.feature--flip .feature__media { order: 0; }
	}
`

/**
 * The front page.
 *
 * Download links point to the published release until GitHub provides the
 * actual installers, independently of the version used to build the site.
 */
export function renderHome({ articles }) {
	const releasePage = `${REPO}/releases/latest`
	const downloads = Object.fromEntries(
		[
			'windows',
			'windowsArm',
			'macos',
			'macosIntel',
			'macosArm',
			'appimage',
			'appimageArm',
			'deb',
			'debArm',
		].map((key) => [key, releasePage]),
	)

	const features = HERO_FEATURES.map(
		(feature, index) => `
		<section class="feature${index % 2 ? ' feature--flip' : ''}">
			<div class="feature__media"><img src="${feature.media}" alt="" loading="lazy"></div>
			<div>
				<h3>${feature.title}</h3>
				<p>${feature.text}</p>
			</div>
		</section>`,
	).join('')

	const bento = `<div class="bento-grid">${BENTO_FEATURES.map(
		(feature) => `
		<section class="bento-card${feature.wide ? ' bento-card--wide' : ''}">
			<div class="feature__media"><img src="${feature.media}" alt="" loading="lazy"></div>
			<div>
				<h3>${feature.title}</h3>
				<p>${feature.text}</p>
			</div>
		</section>`,
	).join('')}</div>`

	const news = articles.length
		? `
	<section class="container container--wide home-section">
		<div class="section-row">
			<h2 class="section-heading">${t('News', 'Новости')}</h2>
			<a class="btn" href="news/">${t('All news', 'Все новости')} ${icon('chevron')}</a>
		</div>
		<div class="news-grid">${articles
			.slice(0, 3)
			.map((article) => articleCard(article, ''))
			.join('')}</div>
	</section>`
		: ''

	const body = `
	<header class="hero">
		<div class="hero__banner-wrap">
			<img class="hero__banner" src="assets/noctrinth-banner.svg" alt="Noctrinth">
		</div>
		<div class="hero__body">
			<p class="hero__lead">${t(
				'Ely.by, offline accounts and CurseForge, in the Modrinth App you already know.',
				'Ely.by, офлайн-аккаунты и CurseForge — в том же Modrinth App, к которому ты привык.',
			)}</p>
			<p class="hero__sub">${t(
				'Free and open source. Follows every Modrinth App release.',
				'Бесплатный и с открытым кодом. Повторяет каждый релиз Modrinth App.',
			)}</p>
			<div class="download">
				<a class="btn btn--brand btn--xl download__main" id="download-main" href="${downloads.windows}">
					${icon('download')}
					<span>${t('Download', 'Скачать')}</span>
					<small id="download-label">Windows</small>
				</a>
				<div class="download__others">
					<a class="btn" href="${downloads.windows}" data-os="windows">Windows x64</a>
					<a class="btn" href="${downloads.windowsArm}" data-os="windowsArm" hidden>Windows ARM64</a>
					<a class="btn" href="${downloads.macos}" data-os="macos">macOS</a>
					<a class="btn" href="${downloads.macosArm}" data-os="macosArm" hidden>macOS Apple Silicon</a>
					<a class="btn" href="${downloads.macosIntel}" data-os="macosIntel" hidden>macOS Intel</a>
					<a class="btn" href="${downloads.appimage}" data-os="appimage">Linux x64 AppImage</a>
					<a class="btn" href="${downloads.appimageArm}" data-os="appimageArm" hidden>Linux ARM64 AppImage</a>
					<a class="btn" href="${downloads.deb}" data-os="deb">Linux x64 .deb</a>
					<a class="btn" href="${downloads.debArm}" data-os="debArm" hidden>Linux ARM64 .deb</a>
					<a class="btn" href="${REPO}/releases" rel="noopener">${t('All releases', 'Все релизы')}</a>
				</div>
			</div>
		</div>
	</header>

	<main>
		<section class="container container--wide home-section">
			<h2 class="section-heading">${t('What it adds', 'Что он добавляет')}</h2>
			${features}
			${bento}
			<ul class="chips">${SMALL_FEATURES.map((item) => `<li>${item}</li>`).join('')}</ul>
		</section>
		${news}
		<section class="container container--wide home-section" id="faq">
			<h2 class="section-heading" style="text-align:center">${t('Questions', 'Вопросы')}</h2>
			<div class="faq">${FAQ.map(
				(item) => `
				<details>
					<summary><span>${item.q}</span><span class="faq__chevron">${icon('chevron')}</span></summary>
					<p>${item.a}</p>
				</details>`,
			).join('')}</div>
		</section>
	</main>`

	return page({
		title: 'Noctrinth — Minecraft launcher',
		current: 'home',
		css: NEWS_CSS + HOME_CSS,
		body,
		scripts: `<script>${downloadScript()}</script>`,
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
		var os = ua.indexOf('mac') !== -1 ? 'macos' : ua.indexOf('linux') !== -1 && ua.indexOf('android') === -1 ? 'appimage' : 'windows';
		var arch = /aarch64|arm64/.test(ua) ? 'arm' : os !== 'windows' && /x86_64|amd64|x64/.test(ua) ? 'x86' : null;
		var names = { windows: 'Windows x64', windowsArm: 'Windows ARM64', macos: 'macOS Universal', macosIntel: 'macOS Intel', macosArm: 'macOS Apple Silicon', appimage: 'Linux x64', appimageArm: 'Linux ARM64' };
		var main = document.getElementById('download-main');
		var label = document.getElementById('download-label');
		var available = {};
		var version = null;
		var releasePage = ${JSON.stringify(`${REPO}/releases/latest`)};

		function apply() {
			var key = arch === 'arm' ? os + 'Arm' : arch === 'x86' ? os : null;
			if (os === 'macos') {
				var nativeKey = arch === 'arm' ? 'macosArm' : arch === 'x86' ? 'macosIntel' : null;
				key = nativeKey && available[nativeKey] ? nativeKey : available.macos ? 'macos' : null;
			}
			main.href = key && available[key] ? available[key] : releasePage;
			label.textContent = (key ? names[key] : os === 'macos' ? 'macOS' : os === 'windows' ? 'Windows' : 'Linux') + (key && available[key] && version ? ' · v' + version : '');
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
				var assetPrefix = 'Noctrinth_' + version + (patch ? '-build.' + patch[1] : '') + '_';
				var patterns = { windowsArm: /_arm64-setup\\.exe$/, windows: /_x64-setup\\.exe$/, macos: /_universal\\.dmg$/, macosIntel: /_x64\\.dmg$/, macosArm: /_aarch64\\.dmg$/, appimage: /_amd64\\.AppImage$/, appimageArm: /_aarch64\\.AppImage$/, deb: /_amd64\\.deb$/, debArm: /_arm64\\.deb$/ };
				for (var key in patterns) {
					var asset = release.assets.find(function (a) { return a.name.startsWith(assetPrefix) && patterns[key].test(a.name); });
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
