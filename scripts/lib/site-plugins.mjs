// The Plugins catalog page (/plugins/): live search and filter over
// https://everelsu.github.io/Noctrinth-Plugins/index.json with one-click
// noctrinth://plugin/install/<id> deep links.

import {
	CATALOG_URL,
	DISCORD_INVITE_URL,
	icon,
	page,
	PLUGINS_REPO,
	TEMPLATE_REPO,
	translator,
} from './site-style.mjs'

const PLUGINS_CSS = `
	.plugins-toolbar {
		margin-top: 2rem;
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
	}
	.search-box {
		position: relative;
		display: flex;
		align-items: center;
	}
	.search-box svg {
		position: absolute;
		left: 1rem;
		width: 1.1rem;
		height: 1.1rem;
		color: var(--text-secondary);
		pointer-events: none;
	}
	.search-box input {
		width: 100%;
		padding: 0.78rem 1rem 0.78rem 2.75rem;
		border-radius: var(--radius-lg);
		border: 1px solid var(--button-border);
		background: var(--surface-2);
		color: var(--text-contrast);
		font: inherit;
		outline: none;
		transition: border-color 0.15s ease, box-shadow 0.15s ease;
	}
	.search-box input::placeholder { color: var(--text-secondary); }
	.search-box input:focus {
		border-color: var(--brand);
		box-shadow: 0 0 0 3px rgba(192, 132, 252, 0.18);
	}

	.filter-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.75rem;
	}
	@media (max-width: 620px) {
		.filter-row .filter-pills { width: 100%; }
	}
	.plugins-count { color: var(--text-secondary); font-size: 0.88rem; }

	.plugins-grid {
		margin-top: 1.5rem;
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(100%, 20rem), 1fr));
		gap: 1rem;
	}
	.plugin-card--cta { justify-content: center; align-items: flex-start; }
	.plugin-card--cta h3 { margin: 0; font-size: 1.125rem; color: var(--text-contrast); }
	.plugin-card--cta p { margin: 0; font-size: 0.9375rem; line-height: 1.55; }
	.plugin-card {
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
		padding: 1.25rem;
		border-radius: var(--radius-lg);
		background: var(--surface-2);
		border: 1px solid var(--button-border);
		overflow: hidden;
		overflow-wrap: anywhere;
	}
	.plugin-card__banner {
		width: calc(100% + 2.5rem);
		max-width: none;
		margin: -1.25rem -1.25rem 0.15rem;
		aspect-ratio: 16 / 9;
		object-fit: cover;
		border-radius: var(--radius-lg) var(--radius-lg) 0 0;
		border-bottom: 1px solid var(--button-border);
		display: block;
	}

	.plugin-card__head {
		display: flex;
		align-items: flex-start;
		gap: 0.85rem;
	}
	.plugin-card__icon {
		width: 44px;
		height: 44px;
		border-radius: 0.85rem;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		font-weight: 800;
		overflow: hidden;
	}
	.plugin-card__icon img { width: 100%; height: 100%; object-fit: cover; }
	.plugin-card__icon--theme { background: rgba(192, 132, 252, 0.16); color: #d8b4fe; }
	.plugin-card__icon--content-source { background: rgba(96, 165, 250, 0.16); color: #93c5fd; }
	.plugin-card__icon--extension { background: rgba(74, 222, 128, 0.16); color: #86efac; }
	.plugin-card__title-wrap { min-width: 0; flex: 1; }
	.plugin-card__title-row { display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; }
	.plugin-card__title {
		margin: 0;
		font-size: 1.08rem;
		font-weight: 600;
		color: var(--text-contrast);
	}
	.badge {
		display: inline-flex;
		align-items: center;
		padding: 0.12rem 0.5rem;
		border-radius: 6px;
		font-size: 0.74rem;
		font-weight: 600;
	}
	.badge--version {
		background: var(--surface-3);
		color: var(--text-secondary);
		font-family: 'JetBrains Mono', ui-monospace, monospace;
	}
	.badge--theme { background: rgba(192, 132, 252, 0.16); color: #d8b4fe; }
	.badge--content-source { background: rgba(96, 165, 250, 0.16); color: #93c5fd; }
	.badge--extension { background: rgba(74, 222, 128, 0.16); color: #86efac; }
	.plugin-card__author { font-size: 0.84rem; color: var(--text-secondary); margin-top: 0.15rem; }
	.plugin-card__desc { margin: 0; font-size: 0.92rem; line-height: 1.5; color: var(--text); }
	.plugin-card__tags { display: flex; flex-wrap: wrap; gap: 0.35rem; }
	.plugin-card__tag {
		padding: 0.12rem 0.5rem;
		border-radius: 6px;
		background: var(--surface-3);
		color: var(--text-secondary);
		font-size: 0.76rem;
	}
	.plugin-card__actions {
		margin-top: auto;
		padding-top: 0.75rem;
		border-top: 1px solid var(--divider);
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.45rem;
	}
	.plugin-card__actions .btn { min-height: 2.5rem; padding: 0.5rem 0.75rem; font-size: 0.875rem; }
	.plugin-card__actions .btn--brand { flex: 1 1 auto; }

	.plugins-state {
		margin-top: 2rem;
		padding: 2.5rem 1.5rem;
		text-align: center;
		border-radius: var(--radius-lg);
		border: 1px dashed var(--button-border);
		background: var(--surface-2);
		color: var(--text-secondary);
	}
	.plugins-disclaimer {
		margin-top: 1.5rem;
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 0.75rem;
	}
	.plugins-disclaimer[hidden] { display: none; }
	.plugins-disclaimer__close {
		flex-shrink: 0;
		width: 1.75rem;
		height: 1.75rem;
		border-radius: 999px;
		border: 1px solid rgba(251, 191, 36, 0.28);
		background: transparent;
		color: #fde68a;
		font: inherit;
		font-size: 1.05rem;
		line-height: 1;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		transition: background 0.15s ease;
	}
	.plugins-disclaimer__close:hover { background: rgba(251, 191, 36, 0.14); }
`

const catalogCopy = (t) => ({
	title: t('Plugin catalog', 'Каталог плагинов', 'Каталог плагінів', 'Plugin-Katalog'),
	intro: t(
		'Browse themes, content sources and extensions. Choose Install to open a plugin in Noctrinth.',
		'Темы, источники контента и расширения для лаунчера. Нажми «Установить», чтобы открыть плагин в Noctrinth.',
		'Теми, джерела контенту й розширення для лаунчера. Натисни «Установити», щоб відкрити плагін у Noctrinth.',
		'Designs, Inhaltsquellen und Erweiterungen für den Launcher. Wähle „Installieren“, um ein Plugin in Noctrinth zu öffnen.',
	),
	docs: t('Documentation', 'Документация', 'Документація', 'Dokumentation'),
	submit: t('Submit a plugin', 'Добавить плагин', 'Додати плагін', 'Plugin einreichen'),
	template: t('Template', 'Шаблон', 'Шаблон', 'Vorlage'),
	disclaimer: t(
		'Community plugins can contain errors or harmful code. Check permissions and only install plugins from authors you trust.',
		'В плагинах сообщества могут быть ошибки или вредоносный код. Проверяй разрешения и устанавливай плагины только от авторов, которым доверяешь.',
		'Плагіни спільноти можуть містити помилки або шкідливий код. Перевіряй дозволи й установлюй плагіни лише від авторів, яким довіряєш.',
		'Community-Plugins können Fehler oder Schadcode enthalten. Prüfe die Berechtigungen und installiere nur Plugins von vertrauenswürdigen Autoren.',
	),
	close: t('Dismiss', 'Закрыть', 'Закрити', 'Schließen'),
	search: t('Search plugins, authors or tags', 'Поиск по плагинам, авторам и тегам', 'Пошук за плагінами, авторами й тегами', 'Plugins, Autoren oder Tags suchen'),
	all: t('All', 'Все', 'Усі', 'Alle'),
	themes: t('Themes', 'Темы', 'Теми', 'Designs'),
	sources: t('Content sources', 'Источники', 'Джерела', 'Quellen'),
	extensions: t('Extensions', 'Расширения', 'Розширення', 'Erweiterungen'),
	theme: t('Theme', 'Тема', 'Тема', 'Design'),
	source: t('Content source', 'Источник', 'Джерело', 'Quelle'),
	extension: t('Extension', 'Расширение', 'Розширення', 'Erweiterung'),
	count: t('Results', 'Найдено', 'Знайдено', 'Treffer'),
	install: t('Install', 'Установить', 'Установити', 'Installieren'),
	homepage: t('Website', 'Сайт', 'Сайт', 'Website'),
	loading: t('Loading catalog…', 'Загрузка каталога…', 'Завантаження каталогу…', 'Katalog wird geladen…'),
	empty: t('No matching plugins.', 'Плагины не найдены.', 'Плагінів не знайдено.', 'Keine passenden Plugins gefunden.'),
	error: t(
		'Could not load the catalog. Try again later or visit GitHub.',
		'Не удалось загрузить каталог. Попробуй позже или открой GitHub.',
		'Не вдалося завантажити каталог. Спробуй пізніше або відкрий GitHub.',
		'Der Katalog konnte nicht geladen werden. Versuche es später erneut oder öffne GitHub.',
	),
	create: t('Build a plugin or theme', 'Создай плагин или тему', 'Створи плагін або тему', 'Plugin oder Design entwickeln'),
	how: t(
		'Start from the template and submit a pull request for review.',
		'Возьми шаблон за основу и отправь плагин на проверку через pull request.',
		'Скористайся шаблоном і надішли плагін на перевірку через pull request.',
		'Nutze die Vorlage und reiche dein Plugin per Pull Request zur Prüfung ein.',
	),
	descriptions: {
		'Detaches the top bar, navigation rail, main viewport, and right sidebar into rounded floating islands with customizable corner radius and accent border.': t(
			'Separates the toolbar, navigation, content and sidebar into panels with adjustable corners and borders.',
			'Разделяет верхнюю панель, навигацию, содержимое и правую колонку на отдельные панели. Можно настроить скругление углов и цвет рамки.',
			'Розділяє верхню панель, навігацію, вміст і праву колонку на окремі панелі. Можна змінити заокруглення кутів і колір рамки.',
			'Trennt Symbolleiste, Navigation, Inhalt und Seitenleiste in einzelne Bereiche mit einstellbaren Ecken und Rahmen.',
		),
	},
})

function pluginsScript(copy) {
	return `
	(function () {
		var copy = ${JSON.stringify(copy)};
		var CATALOG = ${JSON.stringify(CATALOG_URL)};
		var grid = document.getElementById('plugins-grid');
		var stateBox = document.getElementById('plugins-state');
		var countEl = document.getElementById('plugins-count');
		var searchInput = document.getElementById('plugins-search');
		var disclaimerEl = document.getElementById('plugins-disclaimer');
		var disclaimerClose = document.getElementById('plugins-disclaimer-close');
		var pills = document.querySelectorAll('[data-type-filter]');
		var allPlugins = null;
		var activeType = 'all';

		if (disclaimerEl) {
			try {
				if (localStorage.getItem('noctrinth-plugins-disclaimer-dismissed') === '1') {
					disclaimerEl.hidden = true;
				}
			} catch (e) {}
			if (disclaimerClose) {
				disclaimerClose.addEventListener('click', function () {
					disclaimerEl.hidden = true;
					try { localStorage.setItem('noctrinth-plugins-disclaimer-dismissed', '1'); } catch (e) {}
				});
			}
		}

		function description(p) {
			return p['description_' + document.documentElement.lang] || copy.descriptions[p.description] || p.description || '';
		}

		function esc(s) {
			return String(s || '')
				.replace(/&/g, '&amp;')
				.replace(/</g, '&lt;')
				.replace(/>/g, '&gt;')
				.replace(/"/g, '&quot;');
		}

		function typeLabel(type) {
			if (type === 'theme') return copy.theme;
			if (type === 'content-source') return copy.source;
			return copy.extension;
		}

		function typeSvg(type) {
			if (type === 'theme') {
				return '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18.37 2.63 14 7l-1.59-1.59a2 2 0 0 0-2.82 0L8 7l9 9 1.59-1.59a2 2 0 0 0 0-2.82L17 10l4.37-4.37a2.12 2.12 0 1 0-3-3Z"/><path d="M9 8c-2 3-4 3.5-7 4l8 10c2-1 6-5 6-7"/><path d="M14.5 17.5 4.5 15"/></svg>';
			}
			if (type === 'content-source') {
				return '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/></svg>';
			}
			return '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>';
		}

		function render() {
			if (!allPlugins) return;
			var q = (searchInput.value || '').trim().toLowerCase();
			var list = allPlugins.filter(function (p) {
				if (activeType !== 'all' && p.type !== activeType) return false;
				if (!q) return true;
				var hay = [p.name, p.id, p.description, description(p), typeLabel(p.type), p.author, (p.tags || []).join(' ')].join(' ').toLowerCase();
				return hay.indexOf(q) !== -1;
			});

			countEl.textContent = copy.count + ' · ' + list.length;

			if (!list.length) {
				grid.innerHTML = '';
				stateBox.hidden = false;
				stateBox.textContent = copy.empty;
				return;
			}

			stateBox.hidden = true;
			var installLabel = copy.install;
			var zipLabel = '.zip';
			var repoLabel = copy.homepage;

			grid.innerHTML = list.map(function (p) {
				var bannerHtml = p.banner_url
					? '<img class="plugin-card__banner" src="' + esc(p.banner_url) + '" alt="" loading="lazy">'
					: '';
				var iconHtml = p.icon_url
					? '<img src="' + esc(p.icon_url) + '" alt="" loading="lazy">'
					: typeSvg(p.type);
				var tagsHtml = (p.tags && p.tags.length)
					? '<div class="plugin-card__tags">' + p.tags.map(function (tag) {
						return '<span class="plugin-card__tag">#' + esc(tag) + '</span>';
					}).join('') + '</div>'
					: '';
				var linkUrl = p.homepage || p.repository || '';
				var repoBtn = linkUrl
					? '<a class="btn" href="' + esc(linkUrl) + '" target="_blank" rel="noopener">' + repoLabel + '</a>'
					: '';
				return '<article class="plugin-card">' +
					bannerHtml +
					'<div class="plugin-card__head">' +
						'<div class="plugin-card__icon plugin-card__icon--' + esc(p.type) + '">' + iconHtml + '</div>' +
						'<div class="plugin-card__title-wrap">' +
							'<div class="plugin-card__title-row">' +
								'<h3 class="plugin-card__title">' + esc(p.name) + '</h3>' +
								'<span class="badge badge--version">v' + esc(p.version) + '</span>' +
								'<span class="badge badge--' + esc(p.type) + '">' + esc(typeLabel(p.type)) + '</span>' +
							'</div>' +
							(p.author ? '<div class="plugin-card__author">' + esc(p.author) + '</div>' : '') +
						'</div>' +
					'</div>' +
					(description(p) ? '<p class="plugin-card__desc">' + esc(description(p)) + '</p>' : '') +
					tagsHtml +
					'<div class="plugin-card__actions">' +
						'<a class="btn btn--brand" href="noctrinth://plugin/install/' + encodeURIComponent(p.id) + '">' + installLabel + '</a>' +
						'<a class="btn" href="' + esc(p.download_url) + '" rel="noopener">' + zipLabel + '</a>' +
						repoBtn +
					'</div>' +
				'</article>';
			}).join('') +
			(!q && activeType === 'all'
				? '<article class="plugin-card plugin-card--cta">' +
					'<h3>' + copy.create + '</h3>' +
					'<p>' + copy.how + '</p>' +
					'<div class="plugin-card__actions" style="border-top:0;padding-top:0.25rem;width:100%">' +
						'<a class="btn" href="../docs/">' + copy.docs + '</a>' +
						'<a class="btn" href="${TEMPLATE_REPO}" target="_blank" rel="noopener">' + copy.template + '</a>' +
					'</div>' +
				'</article>'
				: '');
		}

		for (var i = 0; i < pills.length; i++) {
			pills[i].addEventListener('click', function () {
				activeType = this.getAttribute('data-type-filter');
				for (var j = 0; j < pills.length; j++) {
					pills[j].setAttribute('aria-pressed', String(pills[j] === this));
				}
				render();
			});
		}

		searchInput.addEventListener('input', render);


		fetch(CATALOG)
			.then(function (r) {
				if (!r.ok) throw new Error('HTTP ' + r.status);
				return r.json();
			})
			.then(function (data) {
				allPlugins = Array.isArray(data.plugins) ? data.plugins : [];
				render();
			})
			.catch(function () {
				stateBox.hidden = false;
				stateBox.textContent = copy.error;
			});
	})();
`
}

export function renderPluginsPage(language = 'en') {
	const copy = catalogCopy(translator(language))
	return page({
		language,
		title: copy.title + ' — Noctrinth',
		description: copy.intro,
		prefix: '../',
		current: 'plugins',
		css: PLUGINS_CSS,
		body: `
		<header class="page-hero">
			<div class="container container--wide">
				<div>
					<h1>${copy.title}</h1>
					<p>${copy.intro}</p>
				</div>
				<div class="page-actions">
					<a class="btn btn--brand" href="../docs/">${icon('book')} ${copy.docs}</a>
					<a class="btn" href="${PLUGINS_REPO}" target="_blank" rel="noopener">${icon('github')} ${copy.submit}</a>
					<a class="btn" href="${TEMPLATE_REPO}" target="_blank" rel="noopener">${icon('external')} ${copy.template}</a>
					<a class="btn" href="${DISCORD_INVITE_URL}" rel="noopener">${icon('discord')} Discord</a>
				</div>
			</div>
		</header>

		<main class="container container--wide">
			<div id="plugins-disclaimer" class="callout callout--warn plugins-disclaimer">
				<div>
					${copy.disclaimer}
				</div>
				<button id="plugins-disclaimer-close" type="button" class="plugins-disclaimer__close" aria-label="${copy.close}">&times;</button>
			</div>

			<div class="plugins-toolbar">
				<div class="search-box">
					${icon('search')}
					<input id="plugins-search" type="search" placeholder="${copy.search}" aria-label="${copy.search}">
				</div>
				<div class="filter-row">
					<div class="filter-pills">
						<button class="btn" type="button" data-type-filter="all" aria-pressed="true">${copy.all}</button>
						<button class="btn" type="button" data-type-filter="theme" aria-pressed="false">${copy.themes}</button>
						<button class="btn" type="button" data-type-filter="content-source" aria-pressed="false">${copy.sources}</button>
						<button class="btn" type="button" data-type-filter="extension" aria-pressed="false">${copy.extensions}</button>
					</div>
					<span id="plugins-count" class="plugins-count"></span>
				</div>
			</div>

			<div id="plugins-state" class="plugins-state" role="status">${copy.loading}</div>
			<div id="plugins-grid" class="plugins-grid"></div>
		</main>`,
		scripts: `<script>${pluginsScript(copy)}</script>`,
	})
}
