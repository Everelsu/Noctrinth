export const languages = { en: 'English', ru: 'Русский', uk: 'Українська', de: 'Deutsch' }

export function homePath(code) {
	return code === 'en' ? '' : code + '/'
}

const messages = {
	close: {
		en: 'Close', ru: 'Закрыть', uk: 'Закрити', de: 'Schließen',
	},
	heroAlt: {
		en: 'Choosing a modpack source in Noctrinth with CurseForge selected',
		ru: 'Выбор источника сборок в Noctrinth с открытым каталогом CurseForge',
		uk: 'Вибір джерела збірок у Noctrinth із відкритим каталогом CurseForge',
		de: 'Auswahl der Modpack-Quelle in Noctrinth mit geöffnetem CurseForge-Katalog',
	},
	appearanceAlt: {
		en: 'Themes and accent colors in Noctrinth settings',
		ru: 'Темы и цвета интерфейса в настройках Noctrinth',
		uk: 'Теми й кольори інтерфейсу в налаштуваннях Noctrinth',
		de: 'Designs und Akzentfarben in den Noctrinth-Einstellungen',
	},
	title: {
		en: 'Noctrinth – Minecraft Java launcher for Modrinth and CurseForge',
		ru: 'Noctrinth — лаунчер Minecraft Java с Modrinth и CurseForge',
		uk: 'Noctrinth — лаунчер Minecraft Java з Modrinth і CurseForge',
		de: 'Noctrinth – Minecraft-Java-Launcher für Modrinth und CurseForge',
	},
	description: {
		en: 'Download Noctrinth for Windows, macOS or Linux. Import your Modrinth instances, install CurseForge modpacks and play with Microsoft, Ely.by or offline accounts.',
		ru: 'Скачай Noctrinth для Windows, macOS или Linux. Перенеси сборки из Modrinth App, установи моды с CurseForge и играй с аккаунтом Microsoft, Ely.by или по нику.',
		uk: 'Завантаж Noctrinth для Windows, macOS або Linux. Імпортуй збірки з Modrinth App, установлюй моди з CurseForge та грай через Microsoft, Ely.by або за ніком.',
		de: 'Lade Noctrinth für Windows, macOS oder Linux herunter. Importiere Modrinth-Instanzen, installiere CurseForge-Modpacks und spiele mit Microsoft, Ely.by oder einem Offline-Konto.',
	},
	windows: {
		en: 'Check whether your PC uses x64 or ARM64 under Settings → System → About → System type. Run the matching setup.exe and follow the installer.',
		ru: 'В разделе «Параметры → Система → О системе» проверь тип процессора. Скачай версию x64 или ARM64, запусти файл setup.exe и следуй подсказкам.',
		uk: 'У меню «Параметри → Система → Про систему» перевір тип процесора. Завантаж версію x64 або ARM64 і запусти інсталятор.',
		de: 'Prüfe unter Einstellungen → System → Info den Systemtyp. Lade die passende Version für x64 oder ARM64 herunter und starte die Installation.',
	},
	mac: {
		en: 'Open the universal .dmg and drag Noctrinth into Applications. The same file works on Intel and Apple Silicon.',
		ru: 'Открой файл .dmg и перетащи Noctrinth в папку «Программы». Один установщик подходит для Intel и Apple Silicon.',
		uk: 'Відкрий файл .dmg і перетягни Noctrinth до папки «Програми». Файл підходить для Intel і Apple Silicon.',
		de: 'Öffne die .dmg-Datei und ziehe Noctrinth in den Ordner Programme. Die Datei funktioniert mit Intel und Apple Silicon.',
	},
	linux: {
		en: 'Open the .deb on Debian or Ubuntu, or the .rpm on Fedora, in your software installer. For AppImage, allow execution in the file properties, then double-click the file.',
		ru: 'В Debian и Ubuntu открой .deb, в Fedora — .rpm через установщик пакетов. Для AppImage разреши запуск в свойствах файла и дважды нажми на него.',
		uk: 'У Debian та Ubuntu відкрий пакет .deb, у Fedora — .rpm. Для AppImage дозволь виконання у властивостях файлу й двічі клацни його.',
		de: 'Öffne unter Debian oder Ubuntu die .deb-Datei, unter Fedora die .rpm-Datei. Für AppImage erlaube in den Dateieigenschaften die Ausführung und starte die Datei per Doppelklick.',
	},
	firstLaunch: {
		en: 'First launch and import',
		ru: 'Первый запуск и перенос сборок',
		uk: 'Перший запуск та імпорт',
		de: 'Erster Start und Import',
	},
	firstSteps: {
		en: 'Add an account, then select Create instance → Import. Choose Modrinth App, Prism, MultiMC, ATLauncher, GDLauncher or CurseForge and select your instances. To start fresh, install a modpack from Discover.',
		ru: 'Добавь аккаунт и открой «Создать сборку → Импорт». Выбери Modrinth App, Prism, MultiMC, ATLauncher, GDLauncher или CurseForge и отметь нужные сборки. Можно начать с нуля и установить сборку из раздела «Исследование».',
		uk: 'Додай обліковий запис і відкрий «Створити збірку → Імпорт». Вибери Modrinth App, Prism, MultiMC, ATLauncher, GDLauncher або CurseForge і познач потрібні збірки. Нову збірку можна встановити в розділі пошуку.',
		de: 'Füge ein Konto hinzu und wähle „Instanz erstellen → Importieren“. Wähle deine Instanzen aus Modrinth App, Prism, MultiMC, ATLauncher, GDLauncher oder CurseForge aus. Neue Modpacks findest du unter „Entdecken“.',
	},
	forkQuestion: {
		en: 'Is Noctrinth part of Modrinth?',
		ru: 'Noctrinth — официальный лаунчер Modrinth?',
		uk: 'Чи належить Noctrinth до Modrinth?',
		de: 'Gehört Noctrinth zu Modrinth?',
	},
	forkAnswer: {
		en: 'Noctrinth is a free, independent fork of the Modrinth App. It follows upstream releases and adds CurseForge, Ely.by and launcher plugins. The source is on <a href="{repo}">GitHub</a>.',
		ru: 'Noctrinth — бесплатный независимый форк Modrinth App. Мы переносим обновления оригинала и поддерживаем CurseForge, Ely.by и плагины лаунчера. Исходный код доступен на <a href="{repo}">GitHub</a>.',
		uk: 'Noctrinth — безкоштовний незалежний форк Modrinth App із підтримкою CurseForge, Ely.by та плагінів. Код доступний на <a href="{repo}">GitHub</a>.',
		de: 'Noctrinth ist ein kostenloser, unabhängiger Fork der Modrinth App mit Unterstützung für CurseForge, Ely.by und Launcher-Plugins. Den Quellcode findest du auf <a href="{repo}">GitHub</a>.',
	},
	javaQuestion: {
		en: 'Can I use a newer Java runtime for old modpacks?',
		ru: 'Можно ли запустить старую сборку на новой Java?',
		uk: 'Як запустити стару збірку на новій Java?',
		de: 'Kann ich alte Modpacks mit neuerem Java spielen?',
	},
	javaAnswer: {
		en: 'For Minecraft 1.7.10, install lwjgl3ify. For 1.12.2, use Cleanroom. Noctrinth can install both and lets you choose a graphics adapter for each Java runtime on Windows.',
		ru: 'Для Minecraft 1.7.10 установи lwjgl3ify, для 1.12.2 — Cleanroom. Оба варианта доступны в лаунчере. В Windows для каждой версии Java можно выбрать отдельную видеокарту.',
		uk: 'Установи lwjgl3ify для Minecraft 1.7.10 або Cleanroom для 1.12.2. У Windows для кожної версії Java можна вибрати окрему відеокарту.',
		de: 'Installiere im Launcher lwjgl3ify für Minecraft 1.7.10 oder Cleanroom für 1.12.2. Unter Windows kannst du für jede Java-Version eine Grafikkarte wählen.',
	},
	updateQuestion: {
		en: 'How do I update Noctrinth?',
		ru: 'Как обновить Noctrinth?',
		uk: 'Як оновити Noctrinth?',
		de: 'Wie aktualisiere ich Noctrinth?',
	},
	updateAnswer: {
		en: 'The launcher checks GitHub Releases for signed stable updates. To try a pre-release, download it manually.',
		ru: 'Лаунчер проверяет подписанные стабильные обновления на GitHub Releases. Тестовые версии устанавливаются вручную.',
		uk: 'Лаунчер перевіряє підписані стабільні оновлення на GitHub Releases. Тестові версії встановлюються вручну.',
		de: 'Der Launcher sucht auf GitHub Releases nach signierten stabilen Updates. Testversionen installierst du manuell.',
	},
	pluginQuestion: {
		en: 'How do I disable a broken plugin?',
		ru: 'Что делать, если плагин мешает запустить лаунчер?',
		uk: 'Як вимкнути несправний плагін?',
		de: 'Wie deaktiviere ich ein fehlerhaftes Plugin?',
	},
	pluginAnswer: {
		en: 'Press <code>Ctrl+Shift+Alt+P</code> or start Noctrinth with <code>--safe-mode</code>. This pauses all plugins and custom styles so you can change your settings.',
		ru: 'Нажми <code>Ctrl+Shift+Alt+P</code> или запусти Noctrinth с аргументом <code>--safe-mode</code>. Лаунчер временно отключит плагины и стили, чтобы можно было изменить настройки.',
		uk: 'Натисни <code>Ctrl+Shift+Alt+P</code> або запусти Noctrinth з аргументом <code>--safe-mode</code>, щоб тимчасово вимкнути всі плагіни й стилі.',
		de: 'Drücke <code>Strg+Umschalt+Alt+P</code> oder starte Noctrinth mit <code>--safe-mode</code>, um Plugins und eigene Stile vorübergehend zu deaktivieren.',
	},
	crashQuestion: {
		en: 'Where can I report a crash?',
		ru: 'Куда сообщить о сбое?',
		uk: 'Куди повідомити про збій?',
		de: 'Wo kann ich einen Absturz melden?',
	},
	crashAnswer: {
		en: 'Check the Logs tab for the cause. Export debug info under Settings → Resource management and open an <a href="{repo}/issues">issue on GitHub</a>. You can also <a href="{discord}">join our Discord</a> to ask for help and discuss the crash with other players.',
		ru: 'Проверь причину на вкладке «Логи». В разделе «Настройки → Управление ресурсами» экспортируй отладочную информацию и опиши проблему <a href="{repo}/issues">на GitHub</a>. Можно также <a href="{discord}">присоединиться к нашему Discord</a>, чтобы задать вопрос и вместе разобраться в причине сбоя.',
		uk: 'Перевір причину на вкладці «Журнали». У розділі «Налаштування → Керування ресурсами» експортуй діагностичні дані й опиши проблему на <a href="{repo}/issues">GitHub</a>. Можеш також <a href="{discord}">приєднатися до нашого Discord</a> і попросити допомоги в інших гравців.',
		de: 'Prüfe die Protokolle, exportiere die Debug-Informationen unter Einstellungen → Ressourcenverwaltung und melde den Fehler auf <a href="{repo}/issues">GitHub</a>. Du kannst auch <a href="{discord}">unserem Discord beitreten</a> und andere Spieler um Hilfe bitten.',
	},
	heading: {
		en: 'Download Noctrinth',
		ru: 'Скачать Noctrinth',
		uk: 'Завантажити Noctrinth',
		de: 'Noctrinth herunterladen',
	},
	intro: {
		en: 'A free Minecraft Java launcher based on the Modrinth App. Install mods from Modrinth and CurseForge, then play with Microsoft, Ely.by or an offline account.',
		ru: 'Бесплатный лаунчер Minecraft Java на базе Modrinth App. Ставь моды с Modrinth и CurseForge, играй через Microsoft, Ely.by или по нику.',
		uk: 'Безкоштовний лаунчер Minecraft Java на базі Modrinth App. Установлюй моди з Modrinth і CurseForge та грай через Microsoft, Ely.by або за ніком.',
		de: 'Ein kostenloser Minecraft-Java-Launcher auf Basis der Modrinth App. Installiere Mods von Modrinth und CurseForge und spiele mit Microsoft, Ely.by oder offline.',
	},
	download: {
		en: 'Download',
		ru: 'Скачать',
		uk: 'Завантажити',
		de: 'Herunterladen',
	},
	setup: {
		en: 'All platforms',
		ru: 'Все платформы',
		uk: 'Усі платформи',
		de: 'Alle Plattformen',
	},
	libraryAlt: {
		en: 'Noctrinth library with recent worlds and installed modpacks',
		ru: 'Библиотека Noctrinth с недавними мирами и установленными сборками',
		uk: 'Бібліотека Noctrinth з останніми світами й установленими збірками',
		de: 'Noctrinth-Bibliothek mit zuletzt gespielten Welten und Modpacks',
	},
	searchTitle: {
		en: 'Search by installed mod',
		ru: 'Поиск по установленным модам',
		uk: 'Пошук за встановленими модами',
		de: 'Nach installierten Mods suchen',
	},
	searchHint: {
		en: 'In your library, type <code>@sodium</code> to search by installed mod. In the launcher, <code>!outdated</code> finds instances with updates and <code>Ctrl+K</code> opens quick search.',
		ru: 'Введи <code>@sodium</code> в библиотеке, чтобы найти сборки с Sodium. Запрос <code>!outdated</code> покажет сборки с обновлениями, а <code>Ctrl+K</code> откроет быстрый поиск.',
		uk: 'Введи назву збірки або <code>@sodium</code>, щоб шукати за модом. У лаунчері <code>!outdated</code> показує доступні оновлення, а <code>Ctrl+K</code> відкриває швидкий пошук.',
		de: 'Suche nach einem Namen oder gib <code>@sodium</code> ein, um nach einer Mod zu suchen. Im Launcher zeigt <code>!outdated</code> verfügbare Updates an. <code>Strg+K</code> öffnet die Schnellsuche.',
	},
	importTitle: {
		en: 'Modrinth and CurseForge modpacks',
		ru: 'Сборки с Modrinth и CurseForge',
		uk: 'Збірки з Modrinth і CurseForge',
		de: 'Modpacks von Modrinth und CurseForge',
	},
	importHint: {
		en: 'Import a CurseForge profile code or a .zip archive. Switch catalogs in Discover to install mods, resource packs and shaders. You can update them or roll back to an earlier version from the launcher.',
		ru: 'Импортируй сборку по коду профиля CurseForge или из архива .zip. В разделе «Исследование» переключайся между каталогами, чтобы ставить моды, ресурспаки и шейдеры. Там же можно обновить их или вернуть прежнюю версию.',
		uk: 'Імпортуй збірку за кодом профілю або з архіву .zip. Перемикай каталоги, щоб установлювати й оновлювати моди, пакети ресурсів і шейдери.',
		de: 'Importiere ein Modpack per Profilcode oder .zip-Datei. Wechsle unter „Entdecken“ den Katalog, um Mods, Ressourcenpakete und Shader zu installieren und zu aktualisieren.',
	},
	catalogAlt: {
		en: 'Modrinth modpacks filtered by version and loader',
		ru: 'Каталог сборок Modrinth с фильтрами по версии и загрузчику',
		uk: 'Каталог збірок Modrinth із фільтрами за версією та завантажувачем',
		de: 'Modrinth-Modpacks mit Versions- und Loaderfiltern',
	},
	skinsTitle: {
		en: 'Switch accounts and skins',
		ru: 'Смена аккаунтов и скинов',
		uk: 'Облікові записи та скіни',
		de: 'Konten und Skins wechseln',
	},
	skinsHint: {
		en: 'Sign in with Microsoft or Ely.by and change skins in the launcher. For singleplayer or offline-mode servers you can also use a nickname. Noctrinth looks up skins by name on Ely.by, Mojang and LittleSkin.',
		ru: 'Войди через Microsoft или Ely.by и меняй скины в лаунчере. Для одиночной игры и офлайн-серверов можно указать ник. По нему Noctrinth ищет скины в Ely.by, Mojang и LittleSkin.',
		uk: 'Увійди через Microsoft або Ely.by та змінюй скіни в лаунчері. Для одиночної гри й офлайн-серверів достатньо ніка. За ним Noctrinth шукає скіни в Ely.by, Mojang і LittleSkin.',
		de: 'Melde dich über Microsoft oder Ely.by an und wechsle Skins im Launcher. Im Einzelspieler und auf Offline-Servern genügt ein Name. Noctrinth sucht damit bei Ely.by, Mojang und LittleSkin nach Skins.',
	},
	skinsAlt: {
		en: 'Saved Ely.by skins in Noctrinth',
		ru: 'Сохранённые скины Ely.by в Noctrinth',
		uk: 'Збережені скіни Ely.by',
		de: 'Gespeicherte Ely.by-Skins',
	},
	themesTitle: {
		en: 'Themes and launcher plugins',
		ru: 'Темы и плагины лаунчера',
		uk: 'Теми й плагіни лаунчера',
		de: 'Designs und Launcher-Plugins',
	},
	themesHint: {
		en: 'Change the accent, font or video background in Settings. Open Plugins to install a theme, add a new source to Discover or test your own styles in Quick CSS.',
		ru: 'В настройках можно сменить цвет интерфейса, шрифт и поставить видео на фон. В разделе «Плагины» установи тему, добавь источник модов или попробуй свои стили в Quick CSS.',
		uk: 'Зміни колір, шрифт або відеофон у налаштуваннях. У розділі плагінів можна встановити тему, додати джерело модів або спробувати Quick CSS.',
		de: 'Ändere Akzentfarbe, Schrift und Videohintergrund in den Einstellungen. Unter Plugins kannst du Designs installieren, Mod-Quellen hinzufügen und Quick CSS ausprobieren.',
	},
	browse: {
		en: 'Browse plugins',
		ru: 'Каталог плагинов',
		uk: 'Каталог плагінів',
		de: 'Plugins durchsuchen',
	},
	build: {
		en: 'Build a plugin',
		ru: 'Как написать плагин',
		uk: 'Створити плагін',
		de: 'Plugin entwickeln',
	},
	install: {
		en: 'How to install Noctrinth',
		ru: 'Как установить Noctrinth',
		uk: 'Як установити Noctrinth',
		de: 'Noctrinth installieren',
	},
	releases: {
		en: 'All releases',
		ru: 'Все релизы',
		uk: 'Усі випуски',
		de: 'Alle Versionen',
	},
	news: {
		en: 'News',
		ru: 'Новости',
		uk: 'Новини',
		de: 'Neuigkeiten',
	},
	allNews: {
		en: 'All news',
		ru: 'Все новости',
		uk: 'Усі новини',
		de: 'Alle Neuigkeiten',
	},
	faq: {
		en: 'Frequently asked questions',
		ru: 'Частые вопросы',
		uk: 'Часті запитання',
		de: 'Häufige Fragen',
	},
}

export function homeCopy(language, repo, discord) {
	return Object.fromEntries(
		Object.entries(messages).map(([key, values]) => [key, values[language].replaceAll('{repo}', repo).replaceAll('{discord}', discord)]),
	)
}
