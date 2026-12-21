// Plugin developer documentation (/docs/): complete guide for building,
// testing, publishing, and updating themes, content sources, and extensions.

import { icon, page, PLUGINS_REPO, TEMPLATE_REPO, translator } from './site-style.mjs'

const DOCS_CSS = `
	.docs-layout {
		display: grid;
		grid-template-columns: 16rem minmax(0, 1fr);
		gap: 2.5rem;
		margin-top: 2rem;
		align-items: start;
	}
	.docs-toc {
		position: sticky;
		top: 5.25rem;
		max-height: calc(100dvh - 6.25rem);
		overflow: auto;
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		padding: 1rem;
		border-radius: var(--radius-lg);
		background: var(--surface-2);
		border: 1px solid var(--button-border);
	}
	.docs-toc__title {
		font-size: 1rem;
		font-weight: 600;
		color: var(--text-secondary);
		margin: 0 0 0.4rem 0.5rem;
	}
	.docs-toc a {
		padding: 0.38rem 0.6rem;
		border-radius: 0.5rem;
		color: var(--text);
		font-size: 0.88rem;
		font-weight: 500;
	}
	.docs-toc a:hover { background: var(--surface-3); color: var(--text-contrast); text-decoration: none; }

	.docs-content { min-width: 0; }
	.docs-section { overflow-wrap: anywhere; margin-bottom: 3.25rem; }
	.docs-section h2 {
		margin: 0 0 0.9rem;
		padding-bottom: 0.45rem;
		border-bottom: 1px solid var(--divider);
		font-size: 1.5rem;
		font-weight: 600;
		color: var(--text-contrast);
	}
	.docs-section h3 {
		margin: 1.6rem 0 0.5rem;
		font-size: 1.12rem;
		font-weight: 600;
		color: var(--text-contrast);
	}
	.docs-section p { margin: 0.65rem 0; line-height: 1.65; }
	.docs-section ul, .docs-section ol { margin: 0.65rem 0; padding-left: 1.35rem; line-height: 1.65; }
	.docs-section li { margin: 0.35rem 0; }
	.docs-table-wrap { overflow-x: auto; margin: 1rem 0; border-radius: var(--radius-lg); border: 1px solid var(--button-border); }
	.docs-table { min-width: 35rem; width: 100%; border-collapse: collapse; font-size: 0.9rem; background: var(--surface-2); }
	.docs-table th, .docs-table td {
		text-align: left;
		padding: 0.65rem 0.85rem;
		border-bottom: 1px solid var(--divider);
		vertical-align: top;
	}
	.docs-table th { color: var(--text-contrast); font-weight: 600; background: var(--surface-3); }
	.docs-table tr:last-child td { border-bottom: 0; }

	@media (max-width: 900px) {
		.docs-layout { grid-template-columns: minmax(0, 1fr); gap: 1.5rem; }
		.docs-toc { position: static; max-height: none; }
		.docs-toc__title { width: 100%; }
	}
`

export function renderDocsPage(language = 'en') {
	const t = translator(language)
	return page({
		language,
		title: t('Plugin Documentation', 'Документация по плагинам', 'Документація плагінів', 'Plugin-Dokumentation') + ' — Noctrinth',
		description: t('Develop and publish plugins for Noctrinth.', 'Создание и публикация плагинов для Noctrinth.', 'Створення й публікація плагінів для Noctrinth.', 'Plugins für Noctrinth entwickeln und veröffentlichen.'),
		prefix: '../',
		current: 'docs',
		css: DOCS_CSS,
		body: `
		<header class="page-hero">
			<div class="container container--wide">
				<h1>${t('Plugin Documentation', 'Документация по плагинам', 'Документація плагінів', 'Plugin-Dokumentation')}</h1>
				<p>${t('Complete guide to building, debugging, publishing, and updating CSS themes, Discover content sources, and sandboxed JavaScript extensions for Noctrinth (API v1).', 'Полное руководство по созданию, отладке, публикации и обновлению CSS-тем, источников контента в «Исследовании» и изолированных JS-расширений для Noctrinth (API v1).', 'Як створювати, налагоджувати, публікувати й оновлювати CSS-теми, джерела контенту й ізольовані JavaScript-розширення для Noctrinth (API v1).', 'CSS-Designs, Inhaltsquellen und isolierte JavaScript-Erweiterungen für Noctrinth entwickeln, testen, veröffentlichen und aktualisieren (API v1).')}</p>
				<div class="page-actions">
					<a class="btn btn--brand" href="${TEMPLATE_REPO}" target="_blank" rel="noopener">${icon('github')} ${t('Use Starter Template', 'Открыть шаблон', 'Відкрити шаблон', 'Vorlage öffnen')}</a>
					<a class="btn" href="${PLUGINS_REPO}" target="_blank" rel="noopener">${icon('external')} ${t('Plugin Catalog Repo', 'Репозиторий каталога', 'Репозиторій каталогу', 'Katalog-Repository')}</a>
					<a class="btn" href="../plugins/">${icon('plug')} ${t('Browse Catalog', 'Смотреть каталог', 'Переглянути каталог', 'Zum Katalog')}</a>
				</div>
			</div>
		</header>

		<main class="container container--wide docs-layout">
			<aside class="docs-toc">
				<p class="docs-toc__title">${t('On this page', 'Содержание', 'На цій сторінці', 'Auf dieser Seite')}</p>
				<a href="#quickstart">${t('1. Quick start & dev loop', '1. Быстрый старт и отладка', '1. Початок роботи', '1. Einstieg')}</a>
				<a href="#manifest">${t('2. Manifest (plugin.json)', '2. Манифест (plugin.json)', '2. Маніфест (plugin.json)', '2. Manifest (plugin.json)')}</a>
				<a href="#themes">${t('3. CSS themes & settings', '3. CSS-темы и настройки', '3. CSS-теми й налаштування', '3. CSS und Einstellungen')}</a>
				<a href="#permissions">${t('4. Permissions & limits', '4. Права и ограничения', '4. Дозволи й обмеження', '4. Rechte und Grenzen')}</a>
				<a href="#sdk">${t('5. JavaScript SDK', '5. JavaScript SDK', '5. JavaScript SDK', '5. JavaScript-SDK')}</a>
				<a href="#publish">${t('6. Publishing to catalog', '6. Публикация в каталог', '6. Публікація в каталозі', '6. Veröffentlichung')}</a>
				<a href="#updating">${t('7. Updating your plugin', '7. Как выпускать обновления', '7. Оновлення плагіна', '7. Updates')}</a>
				<a href="#troubleshooting">${t('8. Troubleshooting', '8. Частые ошибки', '8. Усунення несправностей', '8. Fehlerbehebung')}</a>
			</aside>

			<div class="docs-content">
				<section class="docs-section" id="quickstart">
					<h2>${t('1. Quick start & local dev loop', '1. Быстрый старт и локальная отладка', '1. Початок роботи й локальна розробка', '1. Einstieg und lokale Entwicklung')}</h2>
					<p>${t('A Noctrinth plugin is a plain folder (or <code>.zip</code>) with a <code>plugin.json</code> at its root. No build step is required unless you want TypeScript or a bundler.', 'Плагин Noctrinth — это обычная папка (или <code>.zip</code>-архив) с файлом <code>plugin.json</code> в корне. Сборщик не обязателен, если вам не нужен TypeScript.', 'Плагін Noctrinth — це папка або архів <code>.zip</code> із файлом <code>plugin.json</code> у корені. Окремий етап збирання потрібен лише для TypeScript або пакувальника.', 'Ein Noctrinth-Plugin ist ein Ordner oder ein <code>.zip</code>-Archiv mit einer <code>plugin.json</code> im Stammverzeichnis. Einen Build brauchst du nur für TypeScript oder einen Bundler.')}</p>
<pre><code>my-plugin/
├── plugin.json   # ${t('Required manifest', 'Обязательный манифест', 'Обов’язковий маніфест', 'Erforderliches Manifest')}
├── theme.css     # ${t('Optional stylesheet(s)', 'Стили (необязательно)', 'Стилі (необов’язково)', 'Optionales Stylesheet')}
├── index.js      # ${t('Optional JS worker script', 'JS-воркер (необязательно)', 'JS-воркер (необов’язково)', 'Optionaler JS-Worker')}
├── icon.png      # ${t('Optional square icon for catalog cards', 'Квадратная иконка для каталога (необязательно)', 'Квадратна піктограма для каталогу (необов’язково)', 'Optionales quadratisches Symbol für den Katalog')}
└── preview.jpg   # ${t('Optional 16:9 banner preview for catalog cards', 'Баннер 16:9 для каталога (необязательно)', 'Банер 16:9 для каталогу (необов’язково)', 'Optionales Vorschaubild im Format 16:9')}</code></pre>
					<ol>
						<li>${t(`Click <strong>Use this template</strong> on <a href="${TEMPLATE_REPO}" target="_blank" rel="noopener">Noctrinth-Plugin-Template</a> and clone your new repository.`, `Нажмите <strong>Use this template</strong> в <a href="${TEMPLATE_REPO}" target="_blank" rel="noopener">Noctrinth-Plugin-Template</a> и склонируйте свой репозиторий.`, `Натисни <strong>Use this template</strong> у <a href="${TEMPLATE_REPO}" target="_blank" rel="noopener">Noctrinth-Plugin-Template</a> і клонуй свій новий репозиторій.`, `Klicke in <a href="${TEMPLATE_REPO}" target="_blank" rel="noopener">Noctrinth-Plugin-Template</a> auf <strong>Use this template</strong> und klone dein neues Repository.`)}</li>
						<li>${t('Edit <code>plugin.json</code> (change <code>id</code>, <code>name</code>, <code>author</code>, and <code>homepage</code>).', 'Отредактируйте <code>plugin.json</code> (задайте свой <code>id</code>, <code>name</code>, <code>author</code> и <code>homepage</code>).', 'Зміни <code>id</code>, <code>name</code>, <code>author</code> і <code>homepage</code> у <code>plugin.json</code>.', 'Passe <code>id</code>, <code>name</code>, <code>author</code> und <code>homepage</code> in <code>plugin.json</code> an.')}</li>
						<li>${t('Zip the files directly (make sure <code>plugin.json</code> is at the <strong>root</strong> of the archive, not inside a nested subfolder) and install via <strong>Settings → Plugins → Install from .zip</strong>.', 'Упакуйте файлы в <code>.zip</code> (важно: <code>plugin.json</code> должен лежать прямо в <strong>корне</strong> архива, а не внутри вложенной папки) и установите через <strong>Настройки → Плагины → Установить из .zip</strong>.', 'Запакуй файли так, щоб <code>plugin.json</code> був у <strong>корені</strong> архіву. Вибери <strong>Налаштування → Плагіни → Установити з .zip</strong>.', 'Packe die Dateien so, dass <code>plugin.json</code> im <strong>Stammverzeichnis</strong> des Archivs liegt. Wähle <strong>Einstellungen → Plugins → Aus .zip installieren</strong>.')}</li>
						<li>${t('For fast iteration, click <strong>Open folder</strong> in Settings → Plugins, edit your plugin files directly in place, and press the <strong>Reload</strong> icon on the plugin card. Both CSS and the JS worker reload immediately without restarting Noctrinth.', 'Для быстрой итерации нажмите <strong>Папка плагинов</strong>, правьте файлы прямо там и нажимайте кнопку <strong>Перезагрузить</strong> на карточке плагина — CSS и JS-воркер перезапустятся мгновенно без перезапуска лаунчера.', 'У розділі «Налаштування → Плагіни» натисни <strong>Відкрити папку</strong>, відредагуй файли й натисни <strong>Перезавантажити</strong> на картці плагіна. CSS і JS-воркер оновляться без перезапуску Noctrinth.', 'Klicke unter Einstellungen → Plugins auf <strong>Ordner öffnen</strong>, bearbeite die Dateien und klicke auf der Plugin-Karte auf <strong>Neu laden</strong>. CSS und JS-Worker laden sofort neu, ohne Noctrinth neu zu starten.')}</li>
						<li>${t('Click the <strong>Logs</strong> icon (<code>&lt;/&gt;</code>) on your plugin card to inspect live <code>console.log / warn / error</code> output from the worker.', 'Нажмите иконку <strong>логов</strong> (<code>&lt;/&gt;</code>) на карточке плагина, чтобы в реальном времени видеть вывод <code>console.log / warn / error</code> из воркера.', 'Відкрий <strong>Журнали</strong> (<code>&lt;/&gt;</code>) на картці плагіна, щоб бачити повідомлення воркера з <code>console.log / warn / error</code>.', 'Öffne die <strong>Protokolle</strong> (<code>&lt;/&gt;</code>) auf der Plugin-Karte, um die Ausgaben von <code>console.log / warn / error</code> aus dem Worker zu sehen.')}</li>
					</ol>
				</section>

				<section class="docs-section" id="manifest">
					<h2>${t('2. Manifest (plugin.json)', '2. Манифест (plugin.json)', '2. Маніфест (plugin.json)', '2. Manifest (plugin.json)')}</h2>
					<p>${t('Include <code>$schema</code> at the top of <code>plugin.json</code> to get live validation and autocomplete in VS Code / WebStorm:', 'Добавьте <code>$schema</code> в начало <code>plugin.json</code> — редактор сам подскажет поля и проверит ошибки:', 'Додай <code>$schema</code> на початку <code>plugin.json</code> для перевірки й автодоповнення у VS Code або WebStorm.', 'Setze <code>$schema</code> an den Anfang von <code>plugin.json</code>, um Validierung und Autovervollständigung in VS Code oder WebStorm zu aktivieren.')}</p>
<pre><code>{
  "$schema": "https://everelsu.github.io/Noctrinth-Plugins/plugin-schema.json",
  "id": "my-awesome-plugin",
  "name": "My Awesome Plugin",
  "version": "1.0.0",
  "apiVersion": 1,
  "type": "extension",
  "author": "YourName",
  "description": "Short summary of what this plugin does.",
  "homepage": "https://github.com/You/My-Awesome-Plugin",
  "repository": "https://github.com/You/My-Awesome-Plugin",
  "icon": "icon.png",
  "banner": "preview.jpg",
  "tags": ["utility", "ui"],
  "styles": ["theme.css"],
  "entry": "index.js",
  "permissions": {
    "domains": ["api.example.com"],
    "events": ["instance:launch", "instance:crash"],
    "instances": ["read"],
    "ui": ["notifications", "actions", "modal", "settings"]
  }
}</code></pre>
					<div class="docs-table-wrap">
						<table class="docs-table">
							<thead>
								<tr>
									<th>${t('Field', 'Поле', 'Поле', 'Feld')}</th>
									<th>${t('Required', 'Обяз.', 'Обов’язкове', 'Pflicht')}</th>
									<th>${t('Description', 'Описание', 'Опис', 'Beschreibung')}</th>
								</tr>
							</thead>
							<tbody>
								<tr><td><code>id</code></td><td>${t('Yes', 'Да', 'Так', 'Ja')}</td><td>${t('Unique kebab-case ID (3–64 lowercase chars, digits, hyphens). Never change it after publishing.', 'Уникальный kebab-case ID (3–64 строчных символа, цифры, дефисы). Не меняйте его после публикации.', 'Унікальний ідентифікатор у kebab-case (3–64 малі латинські літери, цифри або дефіси). Не змінюй його після публікації.', 'Eindeutige ID in kebab-case (3–64 Kleinbuchstaben, Ziffern oder Bindestriche). Nach der Veröffentlichung nicht mehr ändern.')}</td></tr>
								<tr><td><code>name</code></td><td>${t('Yes', 'Да', 'Так', 'Ja')}</td><td>${t('Human-readable display name (up to 80 chars).', 'Отображаемое название (до 80 символов).', 'Назва для відображення, до 80 символів.', 'Anzeigename mit bis zu 80 Zeichen.')}</td></tr>
								<tr><td><code>version</code></td><td>${t('Yes', 'Да', 'Так', 'Ja')}</td><td>${t('Semantic version (<code>1.0.0</code>, <code>1.2.0-beta.1</code>). Bump this on every release so users get the Update button.', 'Версия по SemVer (<code>1.0.0</code>, <code>1.2.0-beta.1</code>). Повышайте при каждом обновлении, чтобы у юзеров появилась кнопка «Обновить».', 'Семантична версія (<code>1.0.0</code>, <code>1.2.0-beta.1</code>). Підвищуй її з кожним випуском, щоб з’являлася кнопка оновлення.', 'Semantische Version (<code>1.0.0</code>, <code>1.2.0-beta.1</code>). Erhöhe sie bei jeder Veröffentlichung, damit die Schaltfläche für Updates erscheint.')}</td></tr>
								<tr><td><code>apiVersion</code></td><td>${t('Yes', 'Да', 'Так', 'Ja')}</td><td>${t('Must be <code>1</code>.', 'Должно быть <code>1</code>.', 'Має дорівнювати <code>1</code>.', 'Muss <code>1</code> sein.')}</td></tr>
								<tr><td><code>type</code></td><td>${t('Yes', 'Да', 'Так', 'Ja')}</td><td><code>"theme"</code> | <code>"content-source"</code> | <code>"extension"</code></td></tr>
								<tr><td><code>icon</code> / <code>banner</code></td><td>${t('No', 'Нет', 'Ні', 'Nein')}</td><td>${t('Relative image paths inside your repo (e.g. <code>icon.png</code>, <code>preview.jpg</code>) or HTTPS URLs. The catalog builder automatically copies local images for the website and app.', 'Относительные пути к картинкам в репо (<code>icon.png</code>, <code>preview.jpg</code>) или HTTPS-ссылки. Сборщик каталога сам скопирует локальные картинки для сайта и приложения.', 'Відносні шляхи до зображень у репозиторії (<code>icon.png</code>, <code>preview.jpg</code>) або HTTPS-адреси. Під час збирання каталогу локальні зображення копіюються для сайту й застосунку.', 'Relative Bildpfade im Repository (<code>icon.png</code>, <code>preview.jpg</code>) oder HTTPS-URLs. Beim Katalog-Build werden lokale Bilder für Website und App kopiert.')}</td></tr>
								<tr><td><code>styles</code></td><td>${t('No', 'Нет', 'Ні', 'Nein')}</td><td>${t('Array of relative CSS files injected while the plugin is enabled.', 'Массив относительных CSS-файлов, подключаемых при включении плагина.', 'Масив відносних шляхів до CSS-файлів, які підключаються, коли плагін увімкнено.', 'Liste relativer CSS-Dateipfade, die bei aktiviertem Plugin eingebunden werden.')}</td></tr>
								<tr><td><code>entry</code></td><td>${t('No', 'Нет', 'Ні', 'Nein')}</td><td>${t('Relative JS file executed inside a sandboxed Web Worker.', 'Относительный JS-файл, запускаемый в изолированном Web Worker.', 'Відносний шлях до JS-файлу, який виконується в ізольованому Web Worker.', 'Relativer Pfad zur JS-Datei, die in einem isolierten Web Worker läuft.')}</td></tr>
								<tr><td><code>tags</code></td><td>${t('No', 'Нет', 'Ні', 'Nein')}</td><td>${t('Short search tags displayed on the catalog card.', 'Короткие теги для поиска и отображения на карточке в каталоге.', 'Короткі пошукові теги на картці каталогу.', 'Kurze Suchbegriffe auf der Katalogkarte.')}</td></tr>
							</tbody>
						</table>
					</div>
				</section>

				<section class="docs-section" id="themes">
					<h2>${t('3. CSS themes & live settings', '3. CSS-темы и живые настройки', '3. CSS-теми й налаштування в реальному часі', '3. CSS-Designs und Live-Einstellungen')}</h2>
					<p>${t('Pure themes (<code>"type": "theme"</code>) need zero JavaScript. Every field you declare in <code>settings</code> is automatically rendered in the plugin card and projected onto <code>&lt;html&gt;</code> in real time:', 'Чистым темам (<code>"type": "theme"</code>) не нужен JS. Каждое поле из <code>settings</code> автоматически превращается в контрол на карточке плагина и проецируется на <code>&lt;html&gt;</code> в реальном времени:', 'Для тем (<code>"type": "theme"</code>) JavaScript не потрібен. Поля з <code>settings</code> автоматично з’являються на картці плагіна, а їхні значення одразу застосовуються до <code>&lt;html&gt;</code>.', 'Designs (<code>"type": "theme"</code>) brauchen kein JavaScript. Alle Felder aus <code>settings</code> erscheinen auf der Plugin-Karte und wirken sich direkt auf <code>&lt;html&gt;</code> aus.')}</p>
					<ul>
						<li><code>data-plugin-&lt;id&gt;-&lt;key&gt;="&lt;value&gt;"</code> — ${t('great for toggling CSS rules with <code>boolean</code> or <code>select</code>.', 'идеально для переключения блоков CSS через <code>boolean</code> или <code>select</code>.', 'перемикає CSS-правила через <code>boolean</code> або <code>select</code>.', 'schaltet CSS-Regeln mit <code>boolean</code> oder <code>select</code> um.')}</li>
						<li><code>--noctrinth-plugin-&lt;id&gt;-&lt;key&gt;</code> — ${t('automatic CSS custom property.', 'автоматическая CSS-переменная.', 'автоматична CSS-змінна.', 'automatisch erzeugte CSS-Variable.')}</li>
						<li><code>cssVar</code> — ${t('optional custom CSS variable name (e.g. <code>--fb-radius</code> or <code>--color-brand</code>).', 'необязательное своё имя CSS-переменной (например, <code>--fb-radius</code> или <code>--color-brand</code>).', 'власна назва CSS-змінної, наприклад <code>--fb-radius</code> або <code>--color-brand</code>.', 'optionaler Name einer CSS-Variablen wie <code>--fb-radius</code> oder <code>--color-brand</code>.')}</li>
						<li><code>group</code> &amp; <code>when</code> — ${t('organize settings into titled groups and conditionally show fields with <code>when: { "key": "...", "equals": true }</code>.', 'группируйте настройки по разделам и скрывайте зависимые поля через <code>when: { "key": "...", "equals": true }</code>.', 'групуй налаштування під заголовками й показуй поля за умовою <code>when: { "key": "...", "equals": true }</code>.', 'gruppiert Einstellungen unter Überschriften und zeigt Felder abhängig von <code>when: { "key": "...", "equals": true }</code> an.')}</li>
						<li><code>presets</code> — ${t('one-click preset buttons in plugin settings that apply a bundle of setting values at once.', 'готовые пресеты в один клик, применяющие сразу набор настроек темы.', 'кнопки для одночасного застосування кількох значень.', 'Schaltflächen zum gleichzeitigen Anwenden mehrerer Werte.')}</li>
						<li>${t('<strong>Local assets in CSS:</strong> relative <code>url("./fonts/my.woff2")</code> or <code>url("./bg.png")</code> references in your stylesheets are automatically inlined from your plugin folder (up to 4 MB per file).', '<strong>Локальные ассеты в CSS:</strong> относительные ссылки <code>url("./fonts/my.woff2")</code> или <code>url("./bg.png")</code> в стилях автоматически подгружаются из папки плагина (до 4 МБ на файл).', '<strong>Локальні ресурси в CSS.</strong> Відносні посилання <code>url("./fonts/my.woff2")</code> і <code>url("./bg.png")</code> автоматично вбудовують файли з папки плагіна розміром до 4 МБ кожен.', '<strong>Lokale CSS-Ressourcen.</strong> Relative Verweise wie <code>url("./fonts/my.woff2")</code> oder <code>url("./bg.png")</code> betten Dateien aus dem Plugin-Ordner automatisch ein (bis 4 MB pro Datei).')}</li>
					</ul>
<pre><code>"settings": [
  {
    "key": "floating",
    "type": "boolean",
    "label": "Floating layout",
    "default": true
  },
  {
    "key": "radius",
    "type": "select",
    "label": "Corner radius",
    "default": "16px",
    "cssVar": "--fb-radius",
    "options": [
      { "value": "10px", "label": "Compact (10px)" },
      { "value": "16px", "label": "Rounded (16px)" }
    ]
  },
  {
    "key": "borderAccent",
    "type": "color",
    "label": "Border tint",
    "default": "#a855f7",
    "cssVar": "--fb-accent"
  }
]</code></pre>
					<h3>${t('Useful Noctrinth selectors & variables', 'Полезные селекторы и переменные Noctrinth', 'Селектори й змінні Noctrinth', 'Selektoren und Variablen in Noctrinth')}</h3>
					<p>${t('You can prototype CSS live in <strong>Settings → Plugins → Quick CSS</strong> before copying it into your <code>theme.css</code>:', 'Удобно набрасывать стили прямо в <strong>Настройки → Плагины → Свой CSS (Quick CSS)</strong>, а потом переносить в <code>theme.css</code>:', 'Перевір CSS у розділі <strong>Налаштування → Плагіни → Quick CSS</strong>, а потім скопіюй у <code>theme.css</code>.', 'Teste CSS unter <strong>Einstellungen → Plugins → Quick CSS</strong> und übertrage es anschließend in <code>theme.css</code>.')}</p>
					<div class="docs-table-wrap">
						<table class="docs-table">
							<thead>
								<tr>
									<th>${t('Selector / Variable', 'Селектор / переменная', 'Селектор / змінна', 'Selektor / Variable')}</th>
									<th>${t('What it targets', 'За что отвечает', 'Призначення', 'Ziel')}</th>
								</tr>
							</thead>
							<tbody>
								<tr><td><code>.app-grid-layout</code></td><td>${t('Outer window shell grid.', 'Внешняя сетка окна приложения.', 'Зовнішня сітка вікна.', 'Äußeres Fensterraster.')}</td></tr>
								<tr><td><code>.app-title-bar</code></td><td>${t('Top title bar (logo, back/forward, breadcrumbs, actions).', 'Верхняя панель (логотип, навигация, хлебные крошки).', 'Верхня панель із логотипом, навігацією та діями.', 'Titelleiste mit Logo, Navigation, Pfad und Aktionen.')}</td></tr>
								<tr><td><code>.app-window-controls</code></td><td>${t('Minimize / maximize / close buttons (teleported to <code>body</code>).', 'Кнопки свернуть/развернуть/закрыть (телепортируются в <code>body</code>).', 'Кнопки згортання, розгортання та закриття, перенесені в <code>body</code>.', 'Schaltflächen zum Minimieren, Maximieren und Schließen in <code>body</code>.')}</td></tr>
								<tr><td><code>.app-grid-navbar</code></td><td>${t('Left navigation rail.', 'Левая боковая панель навигации.', 'Ліва панель навігації.', 'Linke Navigationsleiste.')}</td></tr>
								<tr><td><code>.app-contents</code> / <code>.app-viewport</code></td><td>${t('Main content area wrapper and scrollable page viewport.', 'Обёртка основного контента и скроллируемая область страниц.', 'Контейнер вмісту та область прокручування.', 'Inhaltsbereich und scrollbarer Seitenausschnitt.')}</td></tr>
								<tr><td><code>.app-sidebar</code></td><td>${t('Right collapsible sidebar (accounts, friends, news, Discover filters).', 'Правый сворачиваемый сайдбар (аккаунты, друзья, новости, фильтры).', 'Права згортана панель з обліковими записами, друзями, новинами й фільтрами.', 'Einklappbare rechte Seitenleiste mit Konten, Freunden, News und Filtern.')}</td></tr>
								<tr><td><code>--color-bg</code>, <code>--color-raised-bg</code>, <code>--color-brand</code>, <code>--surface-1..5</code></td><td>${t('Core theme tokens that adapt to the user’s chosen accent and dark/light mode.', 'Основные токены темы, подстраивающиеся под выбранный акцент и режим.', 'Основні змінні теми, що залежать від акцентного кольору та світлого чи темного режиму.', 'Zentrale Designvariablen für Akzentfarbe und hellen oder dunklen Modus.')}</td></tr>
							</tbody>
						</table>
					</div>
				</section>

				<section class="docs-section" id="permissions">
					<h2>${t('4. Permissions & runtime limits', '4. Права и ограничения рантайма', '4. Дозволи й обмеження виконання', '4. Berechtigungen und Laufzeitgrenzen')}</h2>
					<p>${t('Scripts run inside an isolated Web Worker with no direct DOM, Node, or filesystem access. Every host capability requires an explicit permission in <code>plugin.json</code>:', 'Скрипты работают в изолированном Web Worker без прямого доступа к DOM, Node или файловой системе. Любая возможность требует явного права в <code>plugin.json</code>:', 'Скрипти працюють в ізольованому Web Worker без прямого доступу до DOM, Node чи файлової системи. Для кожної можливості потрібен явний дозвіл у <code>plugin.json</code>.', 'Skripte laufen in einem isolierten Web Worker ohne direkten Zugriff auf DOM, Node oder Dateisystem. Jede Host-Funktion erfordert eine ausdrückliche Berechtigung in <code>plugin.json</code>.')}</p>
					<ul>
						<li><code>permissions.domains</code> — ${t('HTTPS host allowlist enforced in Rust for <code>noctrinth.fetch()</code> (e.g. <code>["api.github.com"]</code>). Local HTTP is also allowed for <code>"localhost"</code> / <code>"127.0.0.1"</code> (e.g. Ollama or LM Studio).', 'белый список HTTPS-доменов для <code>noctrinth.fetch()</code>, проверяется в Rust (например, <code>["api.github.com"]</code>). Для <code>"localhost"</code> / <code>"127.0.0.1"</code> разрешён и локальный HTTP (например, Ollama или LM Studio).', 'Дозволені HTTPS-хости для <code>noctrinth.fetch()</code> перевіряє Rust (наприклад, <code>["api.github.com"]</code>). Для <code>"localhost"</code> і <code>"127.0.0.1"</code> дозволено локальний HTTP, наприклад для Ollama чи LM Studio.', 'Rust prüft die erlaubten HTTPS-Hosts für <code>noctrinth.fetch()</code>, etwa <code>["api.github.com"]</code>. Für <code>"localhost"</code> und <code>"127.0.0.1"</code> ist HTTP zulässig, etwa für Ollama oder LM Studio.')}</li>
						<li><code>permissions.events</code> — <code>instance:launch</code>, <code>instance:exit</code>, <code>instance:crash</code>, <code>download:complete</code>.</li>
						<li><code>permissions.instances</code> — <code>read</code> (${t('list, inspect, logs, list/read instance files', 'список, свойства, логи, чтение файлов сборки', 'список і відомості про збірки, журнали, перегляд і читання файлів', 'Instanzen auflisten, Details und Protokolle anzeigen, Dateien auflisten und lesen')}), <code>write</code> (${t('toggle/remove mods, write text/config files inside an instance', 'вкл/выкл/удаление модов, запись текстовых конфигов в папке сборки', 'вмикання, вимикання й видалення модів, запис текстових файлів і конфігурацій у збірці', 'Mods umschalten oder entfernen, Text- und Konfigurationsdateien der Instanz schreiben')}), <code>launch</code>.</li>
						<li><code>permissions.ui</code> — <code>notifications</code>, <code>actions</code>, <code>settings</code>, <code>modal</code>, <code>panel</code> (${t('sandboxed slide-over HTML drawer', 'изолированная выдвижная HTML-панель', 'ізольована висувна HTML-панель', 'isolierter HTML-Einschub')}), <code>page</code> (${t('dedicated full-page sidebar view', 'отдельная страница в левом сайдбаре', 'окрема сторінка в бічній панелі', 'eigene Seite in der Seitenleiste')}), <code>clipboard</code>.</li>
					</ul>
					<div class="callout">
						<strong>${t('Built-in safeguards:', 'Встроенная защита:', 'Вбудовані обмеження', 'Integrierte Schutzmaßnahmen')}</strong>
						${t(' Up to 60 RPC calls/sec (excessive floods >200/sec stop the worker), up to 6 toast notifications per 10 seconds (extra toasts are silently throttled), 15s timeout on Discover searches, automatic Circuit Breaker that disables crashing plugins, and emergency <strong>Safe Mode</strong> via <code>Ctrl+Shift+Alt+P</code> or <code>--safe-mode</code>.', ' До 60 RPC-вызовов/с (злостный флуд >200/с останавливает воркер), до 6 уведомлений за 10 секунд (лишние мягко пропускаются), таймаут 15с на поиск в «Исследовании», автоматический Circuit Breaker при падении и аварийный <strong>Безопасный режим</strong> по <code>Ctrl+Shift+Alt+P</code> или флагу <code>--safe-mode</code>.', ' До 60 RPC-викликів на секунду (понад 200 зупиняють воркер), 6 сповіщень за 10 секунд (зайві пропускаються), 15 секунд на пошук. Плагіни, що аварійно завершуються, вимикаються автоматично. <strong>Безпечний режим</strong> вмикається через <code>Ctrl+Shift+Alt+P</code> або <code>--safe-mode</code>.', ' Bis zu 60 RPC-Aufrufe pro Sekunde (über 200 stoppen den Worker), 6 Benachrichtigungen in 10 Sekunden (weitere werden verworfen) und 15 Sekunden Zeitlimit für Suchanfragen. Abstürzende Plugins werden automatisch deaktiviert. Den <strong>abgesicherten Modus</strong> startest du mit <code>Strg+Umschalt+Alt+P</code> oder <code>--safe-mode</code>.')}
					</div>
				</section>

				<section class="docs-section" id="sdk">
					<h2>${t('5. JavaScript SDK (noctrinth.*)', '5. JavaScript SDK (noctrinth.*)', '5. JavaScript SDK (noctrinth.*)', '5. JavaScript-SDK (noctrinth.*)')}</h2>
					<p>${t('Full TypeScript definitions are shipped in <code>sdk/index.d.ts</code> inside the starter template. Top-level <code>await</code> is supported out of the box.', 'Полные TypeScript-типы лежат в <code>sdk/index.d.ts</code> внутри шаблона. Top-level <code>await</code> поддерживается из коробки.', 'Повні типи TypeScript є в <code>sdk/index.d.ts</code> початкового шаблону. Підтримується <code>await</code> на верхньому рівні.', 'Alle TypeScript-Typen findest du in <code>sdk/index.d.ts</code> in der Vorlage. <code>await</code> auf oberster Ebene wird unterstützt.')}</p>
					<h3>${t('UI Actions & Declarative Modals', 'Кнопки UI и декларативные модалки', 'Дії інтерфейсу й декларативні діалоги', 'UI-Aktionen und deklarative Dialoge')}</h3>
					<p>${t('Available action slots: <code>"sidebar"</code> (left nav rail), <code>"instance-header"</code> (receives <code>{ instanceId, instanceName }</code>), and <code>"mod-menu"</code> (receives <code>{ instanceId, filePath, projectName }</code>).', 'Доступные слоты кнопок: <code>"sidebar"</code> (левая панель), <code>"instance-header"</code> (получает <code>{ instanceId, instanceName }</code>) и <code>"mod-menu"</code> (получает <code>{ instanceId, filePath, projectName }</code>).', 'Місця для дій — <code>"sidebar"</code> (ліва панель), <code>"instance-header"</code> (отримує <code>{ instanceId, instanceName }</code>) і <code>"mod-menu"</code> (отримує <code>{ instanceId, filePath, projectName }</code>).', 'Verfügbare Positionen sind <code>"sidebar"</code> (linke Navigation), <code>"instance-header"</code> (erhält <code>{ instanceId, instanceName }</code>) und <code>"mod-menu"</code> (erhält <code>{ instanceId, filePath, projectName }</code>).')}</p>
<pre><code>await noctrinth.ui.registerAction(
  { id: 'summary', slot: 'sidebar', label: 'My Plugin', tooltip: 'Open overview' },
  async () => {
    const instances = await noctrinth.instances.list()
    const choice = await noctrinth.ui.showModal({
      title: 'Instances Overview',
      description: 'Rendered natively by Noctrinth.',
      blocks: [
        { type: 'text', text: 'Installed instances: ' + instances.length },
        { type: 'progress', label: 'Status', value: 100, max: 100 },
        { type: 'list', items: instances.slice(0, 5).map((i) => ({ title: i.name, subtitle: i.game_version })) },
        { type: 'code', text: JSON.stringify({ count: instances.length }, null, 2) }
      ],
      actions: [
        { id: 'toast', label: 'Send toast', color: 'brand' },
        { id: 'close', label: 'Close' }
      ]
    })
    if (choice === 'toast') {
      await noctrinth.notify({ title: 'Done', text: 'Modal action clicked', type: 'success' })
    }
  }
)</code></pre>
					<h3>${t('Network, Storage, Settings & Events', 'Сеть, хранилище, настройки и события', 'Мережа, сховище, налаштування й події', 'Netzwerk, Speicher, Einstellungen und Ereignisse')}</h3>
<pre><code>// ${t('HTTP fetch (domain must be listed in permissions.domains)', 'HTTP-запрос к домену из permissions.domains', 'HTTP-запит до домену з permissions.domains', 'HTTP-Anfrage an eine Domain aus permissions.domains')}
const res = await noctrinth.fetch('https://api.example.com/status')
const json = JSON.parse(res.body)

// ${t('Per-plugin persistent key-value storage', 'Постоянное хранилище пар ключ-значение для плагина', 'Постійне сховище пар ключ-значення для плагіна', 'Dauerhafter Schlüssel-Wert-Speicher pro Plugin')}
await noctrinth.storage.set('lastSync', String(Date.now()))
const lastSync = await noctrinth.storage.get('lastSync')

// ${t('Read settings & react to live changes', 'Чтение настроек и обработка изменений', 'Читання налаштувань і обробка змін', 'Einstellungen lesen und auf Änderungen reagieren')}
const allSettings = await noctrinth.settings.getAll()
noctrinth.on('settings:change', ({ key, value }) => {
  console.log('Setting updated:', key, value)
})

// ${t('React to launcher events (requires permissions.events)', 'События лаунчера (нужно permissions.events)', 'Події лаунчера (потрібне permissions.events)', 'Launcher-Ereignisse (erfordert permissions.events)')}
noctrinth.on('instance:crash', ({ instanceId, summary }) => {
  console.warn('Crash detected in', instanceId, summary)
})</code></pre>
					<h3>${t('Sandboxed Custom UI: Panels & Dedicated Pages', 'Свой изолированный UI: выдвижные панели и страницы', 'Ізольований інтерфейс, панелі й окремі сторінки', 'Isolierte Oberflächen mit Panels und eigenen Seiten')}</h3>
					<p>${t('Need a full custom interface such as an AI chat, server monitor, or config editor? Plugins can open a slide-over drawer (<code>noctrinth.ui.openPanel</code>) or add a dedicated page to the left navigation rail (<code>noctrinth.ui.registerPage</code> or <code>pages</code> in <code>plugin.json</code>). Your HTML runs inside a sandboxed <code>iframe</code> with Noctrinth’s live theme CSS variables and communicates with your worker via <code>window.noctrinthPanel</code>.', 'Нужен свой полноценный интерфейс — например, ИИ-чат, монитор серверов или редактор конфигов? Плагин может открыть выдвижную панель (<code>noctrinth.ui.openPanel</code>) или добавить отдельную страницу в левый сайдбар (<code>noctrinth.ui.registerPage</code> или поле <code>pages</code> в <code>plugin.json</code>). HTML работает в изолированном <code>iframe</code> с живыми CSS-переменными темы Noctrinth и общается с воркером через <code>window.noctrinthPanel</code>.', 'Для чату, моніторингу сервера чи редактора конфігурацій відкрий висувну панель (<code>noctrinth.ui.openPanel</code>) або додай сторінку до лівої панелі (<code>noctrinth.ui.registerPage</code> чи <code>pages</code> у <code>plugin.json</code>). HTML працює в ізольованому <code>iframe</code> зі змінними CSS поточної теми та обмінюється даними з воркером через <code>window.noctrinthPanel</code>.', 'Für einen Chat, Servermonitor oder Konfigurationseditor kannst du ein Panel öffnen (<code>noctrinth.ui.openPanel</code>) oder eine Seite links einfügen (<code>noctrinth.ui.registerPage</code> oder <code>pages</code> in <code>plugin.json</code>). Dein HTML läuft in einem isolierten <code>iframe</code> mit den aktuellen CSS-Variablen und kommuniziert über <code>window.noctrinthPanel</code> mit dem Worker.')}</p>
<pre><code>// ${t('main.js (Worker) — requires permissions.ui: ["actions", "panel"]', 'main.js (воркер) — нужно permissions.ui: ["actions", "panel"]', 'main.js (воркер) — потрібне permissions.ui: ["actions", "panel"]', 'main.js (Worker) — erfordert permissions.ui: ["actions", "panel"]')}
await noctrinth.ui.registerAction(
  { id: 'ai-chat', slot: 'sidebar', label: 'AI Chat', tooltip: 'Open AI assistant' },
  async () => {
    await noctrinth.ui.openPanel({
      id: 'chat',
      title: 'AI Assistant',
      entry: 'panel.html', // ${t('loaded from your plugin folder', 'из папки плагина', 'з теки плагіна', 'aus dem Plugin-Ordner')}
      width: 440
    })
  }
)

noctrinth.ui.onPanelMessage(async (msg, panelId) => {
  if (msg.type === 'ask') {
    await noctrinth.fetchStream(
      'http://localhost:11434/api/generate',
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ model: 'llama3', prompt: msg.text, stream: true })
      },
      async (chunk) => {
        for (const line of chunk.split('\n').filter(Boolean)) {
          const token = JSON.parse(line).response
          if (token) await noctrinth.ui.postPanelMessage({ type: 'token', text: token }, panelId)
        }
      }
    )
  }
})</code></pre>
<pre><code>&lt;!-- panel.html (runs inside sandboxed iframe) --&gt;
&lt;input id="q" placeholder="Ask something..." /&gt;
&lt;button onclick="out.textContent=''; noctrinthPanel.send({ type: 'ask', text: q.value })"&gt;Send&lt;/button&gt;
&lt;pre id="out"&gt;&lt;/pre&gt;
&lt;script&gt;
  noctrinthPanel.onMessage((msg) =&gt; {
    if (msg.type === 'token') document.getElementById('out').textContent += msg.text
  })
&lt;/script&gt;</code></pre>
					<h3>${t('Interactive Forms, Instance Configs & App Info', 'Интерактивные формы, файлы сборок и данные приложения', 'Інтерактивні форми, конфігурації збірок і дані застосунку', 'Interaktive Formulare, Instanzkonfiguration und App-Informationen')}</h3>
<pre><code>// ${t('Interactive form modal with input fields + live updates', 'Диалог с полями ввода и обновлением в реальном времени', 'Діалог із полями введення й оновленням у реальному часі', 'Dialog mit Eingabefeldern und Live-Aktualisierung')}
const form = await noctrinth.ui.showForm({
  title: 'Configure endpoint',
  blocks: [
    { type: 'input', id: 'url', label: 'Server URL', placeholder: 'https://...' },
    { type: 'input', id: 'notes', label: 'Notes', multiline: true }
  ],
  actions: [{ id: 'save', label: 'Save', color: 'brand' }]
})

// ${t('Read & write config files safely inside an instance folder', 'Чтение и запись конфигурации в папке сборки', 'Читання й запис конфігурації в теці збірки', 'Konfigurationsdateien im Instanzordner lesen und schreiben')}
const files = await noctrinth.instances.listFiles(instanceId, 'config')
const cfg = await noctrinth.instances.readFile(instanceId, 'options.txt')
await noctrinth.instances.writeFile(instanceId, 'config/my-plugin.json', JSON.stringify({ ok: true }))

// ${t('Read and write binary files (Uint8Array, up to 8 MiB per file)', 'Двоичные файлы (Uint8Array, до 8 МиБ на файл)', 'Двійкові файли (Uint8Array, до 8 МіБ на файл)', 'Binärdateien lesen und schreiben (Uint8Array, bis 8 MiB je Datei)')}
const icon = await noctrinth.instances.readFileBytes(instanceId, 'icon.png')
await noctrinth.instances.writeFileBytes(instanceId, 'config/icon-copy.png', icon)

// ${t('User-granted folders, cross-scope copy/rename, and large file streaming (up to 4 GiB)', 'Выбранные папки, копирование и переименование между ними, потоковая передача до 4 ГиБ', 'Вибрані теки, копіювання й перейменування між ними, потокове передавання до 4 ГіБ', 'Freigegebene Ordner, Kopieren und Umbenennen über Bereichsgrenzen hinweg, Streaming bis 4 GiB')}
const folders = await noctrinth.files.listFolders()
if (folders.length > 0) {
  await noctrinth.files.copy(
    { type: 'instance', instanceId, path: 'saves/MyWorld' },
    { type: 'folder', folderId: folders[0].id, path: 'backups/MyWorld' },
    { overwrite: true },
  )
  const writer = await noctrinth.files.openWriteStream(folders[0].id, 'export.bin')
  await noctrinth.instances.readFileStream(instanceId, 'saves/MyWorld/level.dat', async (chunk) => {
    await writer.write(chunk)
  })
  await writer.close()
}

// ${t('Full-access host process (NDJSON JSON-RPC over stdin/stdout, pinned per release)', 'Процесс с полным доступом (NDJSON JSON-RPC через stdin/stdout, привязан к выпуску)', 'Процес із повним доступом (NDJSON JSON-RPC через stdin/stdout, прив’язаний до випуску)', 'Hostprozess mit Vollzugriff (NDJSON JSON-RPC über stdin/stdout, pro Version festgelegt)')}
if (await noctrinth.host.isGranted()) {
  noctrinth.host.onEvent((event, data) => noctrinth.log('host event:', event, data))
  const res = await noctrinth.host.call('ping', { from: noctrinth.id })
  noctrinth.log('host reply:', res)
}

// ${t('Clipboard & read-only app info (locale, theme)', 'Буфер обмена и сведения о приложении (язык и тема, только чтение)', 'Буфер обміну й дані застосунку (мова й тема, лише читання)', 'Zwischenablage und schreibgeschützte App-Informationen (Sprache und Design)')}
await noctrinth.clipboard.writeText('Copied from plugin')
const info = await noctrinth.app.getInfo()</code></pre>
					<h3>${t('Custom Discover Content Source', 'Свой источник контента в «Исследовании»', 'Власне джерело контенту', 'Eigene Inhaltsquelle für „Entdecken“')}</h3>
<pre><code>await noctrinth.contentSource.register({
  label: 'Hangar',
  projectTypes: ['mod', 'plugin'],
  async search({ query, projectType, offset, limit }) {
    const res = await noctrinth.fetch('https://hangar.papermc.io/api/v1/projects?q=' + encodeURIComponent(query))
    const data = JSON.parse(res.body)
    return {
      hits: (data.result || []).map((item) => ({
        id: item.namespace.slug,
        title: item.name,
        description: item.description,
        author: item.namespace.owner,
        icon_url: item.avatarUrl,
        downloads: item.stats.downloads,
        external_url: 'https://hangar.papermc.io/' + item.namespace.owner + '/' + item.namespace.slug
      })),
      total_hits: data.pagination?.count || 0,
      offset,
      limit
    }
  }
})</code></pre>
				</section>

				<section class="docs-section" id="publish">
					<h2>${t('6. Publishing to the Official Catalog', '6. Публикация в официальный каталог', '6. Публікація в офіційному каталозі', '6. Im offiziellen Katalog veröffentlichen')}</h2>
					<p>${t(`Official community plugins live in <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> as <strong>Git submodules</strong> (see <a href="https://github.com/Everelsu/Noctrinth-Floating-Bars" target="_blank" rel="noopener">Noctrinth-Floating-Bars</a> for a live example). This keeps every plugin pinned to a reviewed commit.`, `Плагины сообщества добавляются в <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> как <strong>Git Submodule</strong> (пример — <a href="https://github.com/Everelsu/Noctrinth-Floating-Bars" target="_blank" rel="noopener">Noctrinth-Floating-Bars</a>). Так каждый плагин зафиксирован на проверенном коммите.`, `Плагіни спільноти додано в <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> як <strong>підмодулі Git</strong> (приклад — <a href="https://github.com/Everelsu/Noctrinth-Floating-Bars" target="_blank" rel="noopener">Noctrinth-Floating-Bars</a>). Це фіксує перевірений коміт кожного плагіна.`, `Die Community-Plugins sind in <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> als <strong>Git-Submodule</strong> eingebunden (Beispiel <a href="https://github.com/Everelsu/Noctrinth-Floating-Bars" target="_blank" rel="noopener">Noctrinth-Floating-Bars</a>). Jedes Plugin verweist so auf einen geprüften Commit.`)}</p>
					<ol>
						<li>${t('Push your plugin to a public GitHub repository.', 'Выгрузите плагин в публичный репозиторий на GitHub.', 'Надішли плагін у публічний репозиторій GitHub.', 'Lade dein Plugin in ein öffentliches GitHub-Repository hoch.')}</li>
						<li>${t(`Fork <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> and add your repository as a submodule under <code>plugins/&lt;your-plugin-id&gt;</code>:`, `Сделайте форк <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> и добавьте свой репозиторий как submodule в <code>plugins/&lt;your-plugin-id&gt;</code>:`, `Створи форк <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> й додай свій репозиторій як підмодуль у <code>plugins/&lt;your-plugin-id&gt;</code>.`, `Erstelle einen Fork von <a href="${PLUGINS_REPO}" target="_blank" rel="noopener">Everelsu/Noctrinth-Plugins</a> und füge dein Repository als Submodul unter <code>plugins/&lt;your-plugin-id&gt;</code> hinzu.`)}</li>
					</ol>
<pre><code>git clone https://github.com/YOUR_USER/Noctrinth-Plugins.git
cd Noctrinth-Plugins
git submodule add https://github.com/YOUR_USER/your-plugin-repo.git plugins/your-plugin-id
git commit -m "Add your-plugin-id"
git push</code></pre>
					<p>${t('Open a Pull Request. Once reviewed and merged, GitHub Actions automatically packages the archive, copies your local <code>icon</code> / <code>banner</code>, and publishes the updated catalog within ~30 seconds.', 'Откройте Pull Request. После ревью и мержа GitHub Actions автоматически соберёт архив, скопирует локальные <code>icon</code> / <code>banner</code> и обновит каталог примерно за 30 секунд.', 'Створи pull request. Після перевірки й злиття GitHub Actions запакує архів, скопіює локальні <code>icon</code> та <code>banner</code> й опублікує каталог приблизно за 30 секунд.', 'Eröffne einen Pull Request. Nach Prüfung und Merge erstellt GitHub Actions das Archiv, kopiert lokale Dateien für <code>icon</code> und <code>banner</code> und veröffentlicht den Katalog in etwa 30 Sekunden.')}</p>
					<p>${t('You can also put a one-click install link in your README or website: <code>noctrinth://plugin/install/your-plugin-id</code>.', 'В свой README или на сайт можно добавить ссылку установки в один клик: <code>noctrinth://plugin/install/your-plugin-id</code>.', 'Додай посилання на встановлення до README або на сайт — <code>noctrinth://plugin/install/your-plugin-id</code>.', 'Verlinke die direkte Installation in deiner README oder auf der Website mit <code>noctrinth://plugin/install/your-plugin-id</code>.')}</p>
				</section>

				<section class="docs-section" id="updating">
					<h2>${t('7. How to update a published plugin', '7. Как выпускать обновления плагина', '7. Оновлення опублікованого плагіна', '7. Ein veröffentlichtes Plugin aktualisieren')}</h2>
					<p>${t('Because the catalog pins your plugin to a specific Git commit, pushing new commits to your own repository will <strong>not</strong> auto-update the catalog until you bump the submodule pointer in <code>Noctrinth-Plugins</code>:', 'Поскольку каталог фиксирует плагин на конкретном коммите, пуш в ваш репозиторий <strong>не</strong> обновит каталог автоматически — нужно обновить указатель submodule в <code>Noctrinth-Plugins</code>:', 'Каталог фіксує конкретний коміт. Нові коміти у твоєму репозиторії <strong>не оновлять</strong> каталог, доки ти не зміниш посилання на підмодуль у <code>Noctrinth-Plugins</code>.', 'Der Katalog verweist auf einen festen Commit. Neue Commits aktualisieren ihn <strong>erst</strong>, wenn du den Submodul-Verweis in <code>Noctrinth-Plugins</code> anpasst.')}</p>
					<ol>
						<li>${t('Make your changes in your plugin repository and <strong>bump <code>version</code> in <code>plugin.json</code></strong> (for example <code>1.0.0</code> → <code>1.0.1</code>). Noctrinth compares <code>version</code> against the catalog to show the <strong>Update</strong> / <strong>Update all</strong> button.', 'Внесите правки в своём репозитории и <strong>обязательно повысьте <code>version</code> в <code>plugin.json</code></strong> (например, <code>1.0.0</code> → <code>1.0.1</code>). Именно по смене <code>version</code> Noctrinth показывает пользователям кнопку <strong>Обновить</strong> и <strong>Обновить все</strong>.', 'Внеси зміни й <strong>підвищ <code>version</code> у <code>plugin.json</code></strong>, наприклад з <code>1.0.0</code> до <code>1.0.1</code>. Noctrinth порівнює версії з каталогом, щоб показати <strong>Оновити</strong> або <strong>Оновити все</strong>.', 'Ändere das Plugin und <strong>erhöhe <code>version</code> in <code>plugin.json</code></strong>, etwa von <code>1.0.0</code> auf <code>1.0.1</code>. Noctrinth vergleicht die Versionen und zeigt <strong>Aktualisieren</strong> oder <strong>Alle aktualisieren</strong> an.')}</li>
						<li>${t('Commit and push your changes to your plugin repo.', 'Закоммитьте и запушьте изменения в свой репозиторий плагина.', 'Створи коміт і надішли зміни до репозиторію плагіна.', 'Committe die Änderungen und pushe sie ins Plugin-Repository.')}</li>
						<li>${t('Update the submodule commit in your fork of <code>Noctrinth-Plugins</code>:', 'Обновите коммит submodule в своём форке <code>Noctrinth-Plugins</code>:', 'Онови коміт підмодуля у своєму форку <code>Noctrinth-Plugins</code>.', 'Aktualisiere den Submodul-Commit in deinem Fork von <code>Noctrinth-Plugins</code>.')}</li>
					</ol>
<pre><code>cd Noctrinth-Plugins
git pull upstream main
git submodule update --remote plugins/your-plugin-id
git add plugins/your-plugin-id
git commit -m "Update your-plugin-id to 1.0.1"
git push</code></pre>
					<ol start="4">
						<li>${t('Open a Pull Request to <code>Everelsu/Noctrinth-Plugins</code> with a short summary of what changed. Once merged, every user with your plugin installed will see the update automatically.', 'Откройте Pull Request в <code>Everelsu/Noctrinth-Plugins</code> с кратким описанием изменений. После мержа у всех пользователей с установленным плагином автоматически появится обновление.', 'Створи pull request до <code>Everelsu/Noctrinth-Plugins</code> із коротким описом змін. Після злиття користувачі плагіна побачать оновлення.', 'Eröffne einen Pull Request für <code>Everelsu/Noctrinth-Plugins</code> mit einer kurzen Beschreibung. Nach dem Merge sehen alle Nutzer des Plugins das Update.')}</li>
					</ol>
				</section>

				<section class="docs-section" id="troubleshooting">
					<h2>${t('8. Troubleshooting', '8. Частые ошибки и отладка', '8. Усунення несправностей', '8. Fehlerbehebung')}</h2>
					<ul>
						<li><strong>${t('“Missing plugin.json” on .zip install:', '«Missing plugin.json» при установке .zip:', '«Missing plugin.json» під час установлення з .zip.', '„Missing plugin.json“ bei der ZIP-Installation.')}</strong> ${t('Make sure you zipped the files themselves, not the parent folder.', 'Убедитесь, что вы заархивировали сами файлы, а не родительскую папку целиком.', 'Запакуй самі файли без батьківської папки.', 'Packe die Dateien selbst ohne den übergeordneten Ordner ins Archiv.')}</li>
						<li><strong>${t('Plugin auto-disabled after error:', 'Плагин отключился сам после ошибки:', 'Плагін автоматично вимкнувся після помилки.', 'Das Plugin wurde nach einem Fehler deaktiviert.')}</strong> ${t('Check the red error banner on the plugin card and open the <code>&lt;/&gt;</code> Logs panel to see the exact exception or missing permission.', 'Посмотрите красную плашку на карточке плагина и откройте консоль логов <code>&lt;/&gt;</code> — там будет точная ошибка или недостающее право.', 'Переглянь червоне повідомлення на картці й відкрий журнали <code>&lt;/&gt;</code>, щоб побачити виняток або відсутній дозвіл.', 'Prüfe den roten Hinweis auf der Plugin-Karte. Öffne die Protokolle über <code>&lt;/&gt;</code>, um die Ausnahme oder fehlende Berechtigung zu finden.')}</li>
						<li><strong>${t('CSS theme broke the interface:', 'CSS-тема сломала интерфейс:', 'CSS-тема порушила роботу інтерфейсу.', 'Das CSS-Design stört die Oberfläche.')}</strong> ${t('Press <code>Ctrl+Shift+Alt+P</code> (or launch with <code>--safe-mode</code>) to pause all plugins and Quick CSS immediately.', 'Нажмите <code>Ctrl+Shift+Alt+P</code> (или запустите с <code>--safe-mode</code>) — все плагины и Quick CSS мгновенно отключатся.', 'Натисни <code>Ctrl+Shift+Alt+P</code> або запусти з <code>--safe-mode</code>, щоб призупинити плагіни та Quick CSS.', 'Drücke <code>Strg+Umschalt+Alt+P</code> oder starte mit <code>--safe-mode</code>, um Plugins und Quick CSS anzuhalten.')}</li>
						<li><strong>${t('Update didn’t appear for users:', 'Обновление не появилось у пользователей:', 'Користувачі не бачать оновлення.', 'Das Update wird nicht angezeigt.')}</strong> ${t('Verify that <code>version</code> in <code>plugin.json</code> changed and that the submodule PR in <code>Noctrinth-Plugins</code> was merged.', 'Проверьте, что вы повысили <code>version</code> в <code>plugin.json</code> и что PR с обновлением submodule в <code>Noctrinth-Plugins</code> был принят.', 'Переконайся, що <code>version</code> у <code>plugin.json</code> змінено, а pull request підмодуля в <code>Noctrinth-Plugins</code> злито.', 'Prüfe, ob sich <code>version</code> in <code>plugin.json</code> geändert hat und der Pull Request für das Submodul in <code>Noctrinth-Plugins</code> angenommen wurde.')}</li>
					</ul>
				</section>
			</div>
		</main>`,
	})
}
