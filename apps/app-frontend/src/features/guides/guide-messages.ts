import { defineMessages } from '@modrinth/ui'

export const guideMessages = defineMessages({
	navTooltip: {
		id: 'app.guides.nav.tooltip',
		defaultMessage: 'Guides',
	},
	hubHeader: {
		id: 'app.guides.hub.header',
		defaultMessage: 'Guides',
	},
	hubInstanceExplainerBody: {
		id: 'app.guides.hub.instance-explainer.body',
		defaultMessage:
			'An instance in your library works like a separate Minecraft install with its own version, mods, and worlds. Even plain Minecraft without mods runs as an instance.',
	},
	hubRoutesHeading: {
		id: 'app.guides.hub.routes-heading',
		defaultMessage: 'Specific topics',
	},
	checklistOpenGuides: {
		id: 'app.guides.checklist.open-guides',
		defaultMessage: 'Open guides',
	},
	welcomeOpenGuides: {
		id: 'app.guides.welcome.open-guides',
		defaultMessage: 'How does this work?',
	},
	discordCommunity: {
		id: 'app.guides.hub.discord',
		defaultMessage: 'Noctrinth on Discord',
	},
	demoLabel: {
		id: 'app.guides.demo.label',
		defaultMessage: 'Example instance',
	},
	demoContentBody: {
		id: 'app.guides.demo.content',
		defaultMessage:
			'This example shows where installed mods appear. In your own instance, you can add, update, disable, or remove mods in the Content tab.',
	},
	demoFolderBody: {
		id: 'app.guides.demo.folder',
		defaultMessage:
			'In your own instance, use the three-dot menu and choose Open folder. Back up the saves folder before updating a modpack.',
	},

	overlayStepCounter: {
		id: 'app.guides.overlay.step-counter',
		defaultMessage: '{current, number} / {total, number}',
	},
	overlayBack: {
		id: 'app.guides.overlay.back',
		defaultMessage: 'Back',
	},
	overlayNext: {
		id: 'app.guides.overlay.next',
		defaultMessage: 'Next',
	},
	overlayFinish: {
		id: 'app.guides.overlay.finish',
		defaultMessage: 'Done',
	},
	overlayAllGuides: {
		id: 'app.guides.overlay.all-guides',
		defaultMessage: 'All guides',
	},
	overlayClose: {
		id: 'app.guides.overlay.close',
		defaultMessage: 'Close guide',
	},

	cheatsheetTitle: {
		id: 'app.guides.cheatsheet.title',
		defaultMessage: 'What am I installing?',
	},
	cheatsheetSubtitle: {
		id: 'app.guides.cheatsheet.subtitle',
		defaultMessage: 'Modpacks, mods, resource packs, shaders, and data packs explained.',
	},
	cheatsheetModpackName: {
		id: 'app.guides.cheatsheet.modpack.name',
		defaultMessage: 'Modpack',
	},
	cheatsheetModpackDesc: {
		id: 'app.guides.cheatsheet.modpack.desc',
		defaultMessage:
			'A ready-to-play instance with a game version, loader, and mods. Appears as its own card in the library.',
	},
	cheatsheetModName: {
		id: 'app.guides.cheatsheet.mod.name',
		defaultMessage: 'Mod',
	},
	cheatsheetModDesc: {
		id: 'app.guides.cheatsheet.mod.desc',
		defaultMessage:
			'Adds gameplay or boosts FPS. Needs a loader (Fabric, NeoForge, or Forge) and goes into the instance Content tab.',
	},
	cheatsheetResourcepackName: {
		id: 'app.guides.cheatsheet.resourcepack.name',
		defaultMessage: 'Resource pack',
	},
	cheatsheetResourcepackDesc: {
		id: 'app.guides.cheatsheet.resourcepack.desc',
		defaultMessage:
			'Changes textures and sounds, no loader required. Enable it inside Minecraft Options.',
	},
	cheatsheetShaderName: {
		id: 'app.guides.cheatsheet.shader.name',
		defaultMessage: 'Shader',
	},
	cheatsheetShaderDesc: {
		id: 'app.guides.cheatsheet.shader.desc',
		defaultMessage:
			'Changes lighting, shadows, and water. Needs a shader mod like Iris or Oculus, enabled in Video Settings.',
	},
	cheatsheetDatapackName: {
		id: 'app.guides.cheatsheet.datapack.name',
		defaultMessage: 'Data pack',
	},
	cheatsheetDatapackDesc: {
		id: 'app.guides.cheatsheet.datapack.desc',
		defaultMessage:
			'Changes world generation or rules for a specific world. Stored inside saves/<world>/datapacks.',
	},

	// Shared live-modal steps: Accounts
	tourAccountMicrosoftTitle: {
		id: 'app.guides.account.microsoft.title',
		defaultMessage: 'Microsoft (official license)',
	},
	tourAccountMicrosoftBody: {
		id: 'app.guides.account.microsoft.body',
		defaultMessage:
			'Use this if you bought Minecraft. Signing in opens your browser on Microsoft.com, then your profile shows up in the launcher with access to all licensed servers and skins.',
	},
	tourAccountElyTitle: {
		id: 'app.guides.account.ely.title',
		defaultMessage: 'Ely.by (free account with skins)',
	},
	tourAccountElyBody: {
		id: 'app.guides.account.ely.body',
		defaultMessage:
			'A free alternative account system. It keeps your skin and works on servers that support Ely.by.',
	},
	tourAccountYggdrasilTitle: {
		id: 'app.guides.account.yggdrasil.title',
		defaultMessage: 'Drasl and other Yggdrasil servers',
	},
	tourAccountYggdrasilBody: {
		id: 'app.guides.account.yggdrasil.body',
		defaultMessage:
			'Use an account from Drasl or another compatible server. Pick Drasl or enter the server address, then sign in with that server’s account.',
	},
	tourAccountOfflineTitle: {
		id: 'app.guides.account.offline.title',
		defaultMessage: 'Offline mode (nickname only)',
	},
	tourAccountOfflineBody: {
		id: 'app.guides.account.offline.body',
		defaultMessage:
			'No registration or password needed. Use it for singleplayer, LAN, or non-licensed (offline-mode) servers. Official licensed servers will not let offline accounts join.',
	},

	// Shared live-modal steps: Instance creation fields
	tourCreateNameTitle: {
		id: 'app.guides.create.name.title',
		defaultMessage: 'Instance name',
	},
	tourCreateNameBody: {
		id: 'app.guides.create.name.body',
		defaultMessage:
			'Give your instance a clear name so you can tell it apart in the library, like "Vanilla 1.21" or "Mods with friends". If left empty, Noctrinth picks one automatically.',
	},
	tourCreateLoaderTitle: {
		id: 'app.guides.create.loader.title',
		defaultMessage: 'Mod loader',
	},
	tourCreateLoaderBody: {
		id: 'app.guides.create.loader.body',
		defaultMessage:
			'Leave this unselected for plain Vanilla Minecraft. Pick Fabric for modern versions and FPS mods, or NeoForge / Forge for large tech and magic mods.',
	},
	tourCreateVersionTitle: {
		id: 'app.guides.create.version.title',
		defaultMessage: 'Minecraft version',
	},
	tourCreateVersionBody: {
		id: 'app.guides.create.version.body',
		defaultMessage:
			'Pick the Minecraft release you want to play. If you plan to join a server or use specific mods, choose the exact version they support.',
	},

	// Tour 1: First screen
	tourFirstScreenTitle: {
		id: 'app.guides.tour.first-screen.title',
		defaultMessage: 'I opened the launcher. What next?',
	},
	tourFirstScreenDesc: {
		id: 'app.guides.tour.first-screen.desc',
		defaultMessage:
			'Account login (Microsoft, Ely.by, Yggdrasil, offline) and creating an instance field by field.',
	},
	tourFirstScreenS1Title: {
		id: 'app.guides.tour.first-screen.s1.title',
		defaultMessage: 'Start by adding a Minecraft account',
	},
	tourFirstScreenS1Body: {
		id: 'app.guides.tour.first-screen.s1.body',
		defaultMessage:
			'Click here whenever you want to add or switch your Minecraft account. On the next steps we will open the account menu and look at each option.',
	},
	tourFirstScreenS2Title: {
		id: 'app.guides.tour.first-screen.s2.title',
		defaultMessage: 'Modrinth account (optional)',
	},
	tourFirstScreenS2Body: {
		id: 'app.guides.tour.first-screen.s2.body',
		defaultMessage:
			'This is for the Modrinth service, not for launching Minecraft. You can skip it unless you want friends, collections, settings sync, or shared instances.',
	},

	// Tour 2: Ready-made Modpack
	tourModpackTitle: {
		id: 'app.guides.tour.modpack.title',
		defaultMessage: 'Play a ready-made modpack',
	},
	tourModpackDesc: {
		id: 'app.guides.tour.modpack.desc',
		defaultMessage: 'Find a modpack on Modrinth, CurseForge, or FTB and install it.',
	},
	tourModpackS1Title: {
		id: 'app.guides.tour.modpack.s1.title',
		defaultMessage: 'Modpack catalog',
	},
	tourModpackS1Body: {
		id: 'app.guides.tour.modpack.s1.body',
		defaultMessage:
			'A modpack already includes a matching Minecraft version, loader, mods, and configs. You do not have to configure anything by hand.',
	},
	tourModpackS2Title: {
		id: 'app.guides.tour.modpack.s2.title',
		defaultMessage: 'Pick Modrinth, CurseForge, or FTB',
	},
	tourModpackS2Body: {
		id: 'app.guides.tour.modpack.s2.body',
		defaultMessage: 'Use this dropdown to switch between Modrinth, CurseForge, and FTB catalogs.',
	},
	tourModpackS3Title: {
		id: 'app.guides.tour.modpack.s3.title',
		defaultMessage: 'Filter by Minecraft version',
	},
	tourModpackS3Body: {
		id: 'app.guides.tour.modpack.s3.body',
		defaultMessage:
			'Use the sidebar filters to narrow down by Minecraft version or genre. Note that the Minecraft version (like 1.21.1) and the modpack version (like 2.4) are separate numbers.',
	},
	tourModpackS4Title: {
		id: 'app.guides.tour.modpack.s4.title',
		defaultMessage: 'Install and play from Home',
	},
	tourModpackS4Body: {
		id: 'app.guides.tour.modpack.s4.body',
		defaultMessage:
			'Click Install on any pack. Once the download finishes, switch back to Home and press Play.',
	},

	// Tour 3: Own Modded Setup
	tourFirstModTitle: {
		id: 'app.guides.tour.first-mod.title',
		defaultMessage: 'Install your own mods',
	},
	tourFirstModDesc: {
		id: 'app.guides.tour.first-mod.desc',
		defaultMessage: 'Find compatible mods, manage them in Content, or add .jar files.',
	},
	tourFirstModS2Title: {
		id: 'app.guides.tour.first-mod.s2.title',
		defaultMessage: 'Find compatible mods',
	},
	tourFirstModS2Body: {
		id: 'app.guides.tour.first-mod.s2.body',
		defaultMessage:
			'You can browse Mods here, or open your instance and click "Add content" inside the Content tab so only matching versions appear.',
	},
	tourFirstModS3Title: {
		id: 'app.guides.tour.first-mod.s3.title',
		defaultMessage: 'Match version and loader',
	},
	tourFirstModS3Body: {
		id: 'app.guides.tour.first-mod.s3.body',
		defaultMessage:
			'A Fabric mod will not run on Forge, and a 1.20.1 mod will not run on 1.21.4. Noctrinth checks compatibility and pulls required library mods automatically.',
	},
	tourFirstModS4Title: {
		id: 'app.guides.tour.first-mod.s4.title',
		defaultMessage: 'Manage mods or add .jar files',
	},
	tourFirstModS4Body: {
		id: 'app.guides.tour.first-mod.s4.body',
		defaultMessage:
			'Inside your instance Content tab you can toggle mods off, update them, delete them, or drop your own .jar files straight into the mods folder.',
	},

	// Tour 6: After first launch
	tourAfterLaunchTitle: {
		id: 'app.guides.tour.after-launch.title',
		defaultMessage: 'What comes up after the first launch?',
	},
	tourAfterLaunchDesc: {
		id: 'app.guides.tour.after-launch.desc',
		defaultMessage: 'Shaders, RAM allocation, world backups, and crash logs.',
	},
	tourAfterLaunchS1Title: {
		id: 'app.guides.tour.after-launch.s1.title',
		defaultMessage: 'Resource packs, shaders, and servers',
	},
	tourAfterLaunchS1Body: {
		id: 'app.guides.tour.after-launch.s1.body',
		defaultMessage:
			'In Discover you can switch to Resource Packs, Shaders, Data Packs, and Servers. Shaders need a mod like Iris (on Fabric) or Oculus (on Forge) and are turned on in Minecraft Video Settings.',
	},
	tourAfterLaunchS2Title: {
		id: 'app.guides.tour.after-launch.s2.title',
		defaultMessage: 'Memory (RAM)',
	},
	tourAfterLaunchS2Body: {
		id: 'app.guides.tour.after-launch.s2.body',
		defaultMessage:
			'Default RAM lives in Settings under Java and memory, and you can override it per instance. Usually 2 to 4 GB is enough for Vanilla, 4 to 6 GB for medium packs, and 6 to 8 GB for heavy ones. Leave memory for Windows too.',
	},
	tourAfterLaunchS3Title: {
		id: 'app.guides.tour.after-launch.s3.title',
		defaultMessage: 'Worlds folder and backups',
	},
	tourAfterLaunchS3Body: {
		id: 'app.guides.tour.after-launch.s3.body',
		defaultMessage:
			'Open the three-dots menu here and click "Open folder" (or switch to the Files tab). Worlds live in "saves", screenshots in "screenshots". Copy the "saves" folder before updating a modpack.',
	},
	tourAfterLaunchS4Title: {
		id: 'app.guides.tour.after-launch.s4.title',
		defaultMessage: 'Logs and crash diagnosis',
	},
	tourAfterLaunchS4Body: {
		id: 'app.guides.tour.after-launch.s4.body',
		defaultMessage:
			'Every instance has a Logs tab. If the game crashes, Noctrinth reads the log, points out the likely cause, and lets you copy or share it.',
	},
})
