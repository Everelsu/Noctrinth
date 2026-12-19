import { createRouter, createWebHistory } from 'vue-router'

import { get as getCreds } from '@/helpers/mr_auth'

/**
 * Loads each page when its route is visited.
 */
export default new createRouter({
	history: createWebHistory(),
	routes: [
		{
			path: '/',
			name: 'Home',
			component: () => import('@/features/library/pages/library-page/index.vue'),
			meta: {
				manualScroll: true,
			},
		},
		{
			path: '/hosting/manage/',
			name: 'Servers',
			component: () => import('@/platform/adapters/hosting/servers-page.vue'),
		},
		{
			path: '/hosting/manage/:id',
			name: 'ServerManage',
			component: () => import('@/platform/adapters/hosting/manage/layout.vue'),
			children: [
				{
					path: 'play',
					name: 'ServerManagePlay',
					component: () => import('@/platform/adapters/hosting/manage/play-page.vue'),
				},
				{
					path: '',
					name: 'ServerManageOverview',
					component: () => import('@/platform/adapters/hosting/manage/overview-page.vue'),
				},
				{
					path: 'content',
					name: 'ServerManageContent',
					component: () => import('@/platform/adapters/hosting/manage/content-page.vue'),
				},
				{
					path: 'files',
					name: 'ServerManageFiles',
					component: () => import('@/platform/adapters/hosting/manage/files-page.vue'),
				},
				{
					path: 'backups',
					name: 'ServerManageBackups',
					component: () => import('@/platform/adapters/hosting/manage/backups-page.vue'),
				},
				{
					path: 'access',
					name: 'ServerManageAccess',
					component: () => import('@/platform/adapters/hosting/manage/access-page.vue'),
				},
			],
		},
		{
			path: '/browse/:projectType',
			name: 'Discover content',
			component: () => import('@/features/browse/pages/BrowsePage.vue'),
			meta: {
				saveScroll: true,
			},
		},
		{
			path: '/dashboard',
			name: 'Dashboard',
			component: () => import('@/pages/dashboard/Index.vue'),
			redirect: '/dashboard/notifications',
			children: [
				{
					path: 'collections',
					name: 'Collections',
					component: () => import('@/pages/User.vue'),
					beforeEnter: async () => {
						const creds = await getCreds()
						return creds ? `/user/${encodeURIComponent(creds.user_id)}/collections` : '/'
					},
				},
				{
					path: 'notifications',
					name: 'Notifications',
					component: () => import('@/pages/dashboard/Notifications.vue'),
				},
			],
		},
		{
			path: '/collection/:id/:projectType?',
			name: 'Collection',
			component: () => import('@/pages/dashboard/Collection.vue'),
		},
		{
			path: '/skins',
			name: 'Skin selector',
			component: () => import('@/pages/Skins.vue'),
		},
		{
			path: '/screenshots',
			name: 'Screenshots',
			component: () => import('@/pages/Screenshots.vue'),
		},
		{
			path: '/plugin-page/:pluginId/:pageId',
			name: 'Plugin page',
			component: () => import('@/pages/PluginPage.vue'),
		},
		{
			path: '/user/:user/:projectType?',
			name: 'User',
			component: () => import('@/pages/User.vue'),
		},
		{
			path: '/organization/:organization/:projectType?',
			name: 'Organization',
			component: () => import('@/pages/Organization.vue'),
		},
		{
			path: '/:projectType(mod|plugin|datapack|resourcepack|shader|modpack)/:id/:rest(.*)*',
			redirect: (to) => {
				const rest = to.params.rest ? `/${[].concat(to.params.rest).join('/')}` : ''
				return { path: `/project/${to.params.id}${rest}`, query: to.query, hash: to.hash }
			},
		},
		{
			path: '/project/:id',
			name: 'Project',
			component: () => import('@/pages/project/Index.vue'),
			props: true,
			children: [
				{
					path: '',
					name: 'Description',
					component: () => import('@/pages/project/Description.vue'),
				},
				{
					path: 'versions',
					name: 'Versions',
					component: () => import('@/pages/project/Versions.vue'),
				},
				{
					path: 'version/:version',
					name: 'Version',
					component: () => import('@/pages/project/Version.vue'),
					props: true,
				},
				{
					path: 'gallery',
					name: 'Gallery',
					component: () => import('@/pages/project/Gallery.vue'),
				},
			],
		},
		{
			path: '/project/ftb/:id(\\d+)/:tab(versions|gallery)?',
			name: 'FtbProject',
			component: () => import('@/features/ftb/pages/ftb-project-page.vue'),
			props: true,
		},
		// Noctrinth's own: a CurseForge project, drawn with the same pieces as a
		// Modrinth one. Description and gallery are the very same tabs.
		{
			path: '/curseforge/:id',
			name: 'CurseforgeProject',
			component: () => import('@/pages/curseforge/Index.vue'),
			props: true,
			children: [
				{
					path: '',
					name: 'CurseforgeDescription',
					component: () => import('@/pages/project/Description.vue'),
				},
				{
					path: 'versions',
					name: 'CurseforgeVersions',
					component: () => import('@/pages/curseforge/Versions.vue'),
				},
				{
					path: 'version/:version',
					name: 'CurseforgeVersion',
					component: () => import('@/pages/curseforge/Version.vue'),
				},
				{
					path: 'gallery',
					name: 'CurseforgeGallery',
					component: () => import('@/pages/project/Gallery.vue'),
				},
			],
		},
		{
			path: '/guide-demo/:tab(content|logs)?',
			name: 'GuideDemoInstance',
			component: () => import('@/features/guides/GuideDemoInstancePage.vue'),
		},
		{
			path: '/instance/:id',
			name: 'Instance',
			component: () => import('@/pages/instance/layout.vue'),
			children: [
				{
					path: 'worlds',
					name: 'InstanceWorlds',
					component: () => import('@/features/instances/pages/quickplay-page/index.vue'),
				},
				{
					path: 'share',
					name: 'InstanceShare',
					component: () => import('@/pages/instance/share/index.vue'),
				},
				{
					path: '',
					name: 'InstanceContent',
					component: () => import('@/features/instances/pages/ContentPage.vue'),
					meta: {
						saveScroll: true,
					},
				},
				{
					path: 'projects/:type',
					name: 'InstanceContentFilter',
					component: () => import('@/features/instances/pages/ContentPage.vue'),
					meta: {
						saveScroll: true,
					},
				},
				{
					path: 'files',
					name: 'InstanceFiles',
					component: () => import('@/pages/instance/files/index.vue'),
				},
				{
					path: 'screenshots',
					name: 'InstanceScreenshots',
					component: () => import('@/pages/instance/screenshots/index.vue'),
				},
				{
					path: 'logs',
					name: 'InstanceLogs',
					component: () => import('@/pages/instance/logs/index.vue'),
					meta: {
						renderMode: 'fill',
					},
				},
			],
		},
	],
	linkActiveClass: 'router-link-active',
	linkExactActiveClass: 'router-link-exact-active',
})
