import vue from '@vitejs/plugin-vue'
import { existsSync, readFileSync } from 'fs'
import { resolve } from 'path'
import { defineConfig, normalizePath } from 'vite'
import svgLoader from 'vite-svg-loader'

import tauriConf from '../app/tauri.conf.json'

const projectRootDir = resolve(__dirname)
const repoVersionFile = resolve(projectRootDir, '../../VERSION')
const noctrinthVersion = existsSync(repoVersionFile)
	? readFileSync(repoVersionFile, 'utf-8').trim()
	: ''
const appLibEnvDir = resolve(projectRootDir, '../../packages/app-lib')
const apiClientSource = resolve(projectRootDir, '../../packages/api-client/src/index.ts')
const desktopRinthbotDir = normalizePath(resolve(projectRootDir, 'src/assets/rinthbot'))

// Load .env from app-lib manually instead of using Vite's envDir, which would auto-load .env.local and override values
const envFilePath = resolve(appLibEnvDir, '.env')
if (existsSync(envFilePath)) {
	for (const line of readFileSync(envFilePath, 'utf-8').split('\n')) {
		const trimmed = line.trim()
		if (!trimmed || trimmed.startsWith('#')) continue
		const eqIndex = trimmed.indexOf('=')
		if (eqIndex === -1) continue
		const key = trimmed.slice(0, eqIndex)
		const value = trimmed.slice(eqIndex + 1)
		if (!(key in process.env)) {
			process.env[key] = value
		}
	}
}

// Read the CurseForge API key from .env.local *raw*, bypassing Vite's
// dotenv-expand. CurseForge keys are bcrypt-style (`$2a$10$…`); dotenv-expand
// would otherwise treat each `$xx` as an (undefined) variable and mangle the
// key. Injected below via `define` so the key can be pasted verbatim.
let curseForgeApiKey = ''
const localEnvFilePath = resolve(projectRootDir, '.env.local')
if (existsSync(localEnvFilePath)) {
	for (const line of readFileSync(localEnvFilePath, 'utf-8').split('\n')) {
		const trimmed = line.trim()
		if (!trimmed || trimmed.startsWith('#')) continue
		if (!trimmed.startsWith('VITE_CURSEFORGE_API_KEY=')) continue
		curseForgeApiKey = trimmed
			.slice('VITE_CURSEFORGE_API_KEY='.length)
			.trim()
			.replace(/^['"]|['"]$/g, '')
	}
}

// https://vitejs.dev/config/
export default defineConfig({
	css: {
		preprocessorOptions: {
			scss: {
				// TODO: dont forget about this
				silenceDeprecations: ['import'],
			},
		},
	},
	resolve: {
		alias: [
			{
				find: /^\.\/branding\/rinthbot\/([^/]+\.webp)$/,
				replacement: `${desktopRinthbotDir}/$1`,
			},
			{
				find: '@modrinth/api-client',
				replacement: apiClientSource,
			},
			{
				find: '@',
				replacement: resolve(projectRootDir, 'src'),
			},
		],
	},
	plugins: [
		vue({
			template: {
				compilerOptions: {
					// What @tresjs/core's templateCompilerOptions does: the skin preview's
					// Tres* tags are three.js objects for its renderer, not Vue components.
					isCustomElement: (tag) =>
						(tag.startsWith('Tres') && tag !== 'TresCanvas') || tag === 'primitive',
				},
			},
		}),
		svgLoader({
			svgoConfig: {
				plugins: [
					{
						name: 'preset-default',
						params: {
							overrides: {
								removeViewBox: false,
								cleanupIds: {
									minify: false,
								},
							},
						},
					},
				],
			},
		}),
	],

	// Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
	// prevent vite from obscuring rust errors
	clearScreen: false,
	// tauri expects a fixed port, fail if that port is not available
	server: {
		// Bind IPv4 loopback explicitly. Vite's default host of `localhost` resolves
		// verbatim on Node >= 17, which on Windows binds `::1` only, while the Tauri
		// CLI probes `devUrl` over 127.0.0.1 and never sees the server.
		host: '127.0.0.1',
		port: 1420,
		strictPort: true,
		headers: {
			'content-security-policy': Object.entries(tauriConf.app.security.csp)
				.map(([directive, sources]) => {
					// An additional websocket connect-src is required for Vite dev tools to work
					if (directive === 'connect-src') {
						sources = Array.isArray(sources) ? sources : [sources]
						sources.push('ws://localhost:1420')
					}

					return Array.isArray(sources)
						? `${directive} ${sources.join(' ')}`
						: `${directive} ${sources}`
				})
				.join('; '),
		},
	},
	// to make use of `TAURI_ENV_DEBUG` and other env variables
	// https://v2.tauri.app/reference/environment-variables/#tauri-cli-hook-commands
	envPrefix: ['VITE_', 'TAURI_', 'MODRINTH_', 'SHARED_INSTANCES_'],
	define: {
		// CurseForge key — read raw above to survive dotenv-expand untouched
		__NOCTRINTH_CURSEFORGE_KEY__: JSON.stringify(curseForgeApiKey),
		__NOCTRINTH_VERSION__: JSON.stringify(noctrinthVersion),
	},
	build: {
		rolldownOptions: {
			onwarn(warning, defaultHandler) {
				if (warning.code === 'INEFFECTIVE_DYNAMIC_IMPORT') return
				defaultHandler(warning)
			},
		},
		// Tauri supports es2021
		target: process.env.TAURI_ENV_PLATFORM == 'windows' ? 'chrome105' : 'safari13', // eslint-disable-line turbo/no-undeclared-env-vars
		// don't minify for debug builds
		minify: !process.env.TAURI_ENV_DEBUG, // eslint-disable-line turbo/no-undeclared-env-vars
		// produce sourcemaps for debug builds
		sourcemap: !!process.env.TAURI_ENV_DEBUG, // eslint-disable-line turbo/no-undeclared-env-vars
	},
})
