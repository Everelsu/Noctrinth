import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync, mkdirSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import vm from 'node:vm'
import { parse } from 'yaml'

import { releaseInstallers } from './lib/release-installers.mjs'
import { collectMicropatch } from './release-micropatch.mjs'

const workflow = parse(
	readFileSync(new URL('../.github/workflows/noctrinth-release.yml', import.meta.url), 'utf8'),
)
const build = workflow.jobs.release
const publish = workflow.jobs.publish
const script = publish.steps.find(
	(step) => step.name === 'Verify signed installers and update release',
).run
const updater = publish.steps.find((step) => step.name === 'Publish stable updater')
const validate = /--slurpfile release release.json '([\s\S]*?)' manifest\/latest.json/.exec(
	script,
)[1]
const normalizeMac = /jq -e '([\s\S]*?)' manifest\/latest.json > manifest\/universal.json/.exec(
	script,
)[1]
const staleMac = /jq -r --arg version "\$version" '([\s\S]*?)' release.json/.exec(script)[1]
const publicRelease = /jq -e '([^']+)' release\.json/.exec(updater.run)[1]
const keys = [
	'windows-x86_64',
	'windows-aarch64',
	'linux-x86_64',
	'linux-aarch64',
	'darwin-x86_64',
	'darwin-aarch64',
	'windows-x86_64-nsis',
	'windows-aarch64-nsis',
	'linux-x86_64-appimage',
	'linux-aarch64-appimage',
	'linux-x86_64-deb',
	'linux-aarch64-deb',
	'linux-x86_64-rpm',
	'linux-aarch64-rpm',
	'darwin-x86_64-app',
	'darwin-aarch64-app',
]
const macKeys = keys.filter((key) => key.startsWith('darwin-'))
const mac = { signature: 'signed-mac', url: 'https://example.test/Noctrinth.app.tar.gz' }

function checkManifest(change = () => {}) {
	const manifest = {
		version: '0.23.3',
		platforms: Object.fromEntries(
			keys.map((key) => [
				key,
				macKeys.includes(key)
					? { ...mac }
					: { signature: 'signed-' + key, url: 'https://example.test/' + key },
			]),
		),
	}
	const release = {
		isDraft: false,
		isPrerelease: false,
		assets: [...new Set(Object.values(manifest.platforms).map((platform) => platform.url))].map(
			(url) => ({ url }),
		),
	}
	change(manifest, release)
	const directory = mkdtempSync(join(tmpdir(), 'noctrinth-manifest-'))
	try {
		const file = join(directory, 'release.json')
		writeFileSync(file, JSON.stringify(release))
		const result = spawnSync(
			process.env.JQ || 'jq',
			[
				'-e',
				'--arg',
				'version',
				'0.23.3',
				'--arg',
				'tag',
				'v0.23.3',
				'--slurpfile',
				'release',
				file,
				validate,
			],
			{ input: JSON.stringify(manifest), encoding: 'utf8' },
		)
		assert.ifError(result.error)
		return result.status
	} finally {
		rmSync(directory, { recursive: true, force: true })
	}
}

test('the release workflow starts only by manual dispatch', () => {
	assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch'])
	const { mode } = workflow.on.workflow_dispatch.inputs
	assert.deepEqual(mode.options, ['verify', 'release', 'micropatch'])
	assert.equal(mode.default, 'verify')
	assert.equal(workflow.concurrency.group, 'noctrinth-release')
	assert.equal(workflow.concurrency['cancel-in-progress'], false)
})

test('verification builds five targets without attaching to a release', () => {
	assert.equal(build.strategy.matrix.include.length, 5)
	assert.deepEqual(
		build.strategy.matrix.include.filter((job) => job.platform.startsWith('macos-')),
		[{ platform: 'macos-latest', args: '--features updater --target universal-apple-darwin' }],
	)
	assert.match(
		build.steps.find((step) => step.name === 'Add macOS universal targets').run,
		/aarch64-apple-darwin x86_64-apple-darwin/,
	)
	const prepare = workflow.jobs.prepare.steps.find((step) => step.id === 'release').run
	assert.ok(prepare.indexOf('[[ "$MODE" == verify ]]') < prepare.indexOf('gh release view'))
	const tauri = build.steps.find((step) => step.uses?.startsWith('tauri-apps/tauri-action'))
	const { releaseId, tagName, releaseDraft, releaseName } = tauri.with
	for (const mode of ['verify', 'release', 'micropatch']) {
		const context = {
			inputs: { mode },
			needs: { prepare: { outputs: { release_id: '123', tag: 'v0.24.0' } } },
		}
		assert.equal(
			vm.runInNewContext(releaseId.slice(3, -2), context),
			mode === 'release' ? '123' : '',
		)
		assert.equal(
			vm.runInNewContext(tagName.slice(3, -2), context),
			mode === 'release' ? 'v0.24.0' : '',
		)
	}
	assert.equal(releaseName, undefined)
	assert.equal(releaseDraft, "${{ inputs.mode == 'release' }}")
	assert.equal(tauri.with.updaterJsonKeepUniversal, "${{ matrix.platform == 'macos-latest' }}")
	assert.equal(
		publish.if,
		"always() && !cancelled() && inputs.mode != 'verify' && needs.prepare.result == 'success' && (needs.release.result == 'success' || (inputs.mode == 'micropatch' && inputs.source_run_id != '' && needs.release.result == 'skipped'))",
	)
	const preflight = workflow.jobs['production-frontend']
	assert.equal(preflight.if, "inputs.mode != 'micropatch' || inputs.source_run_id == ''")
	assert.equal(preflight.needs, 'prepare')
	assert.deepEqual(build.needs, ['prepare', 'production-frontend'])
})

test('the release stage waits for all builds and only stable versions reach the updater', () => {
	assert.deepEqual(publish.needs, ['prepare', 'release'])
	assert.ok(script.indexOf('gh release download') < script.indexOf('--draft=false'))
	assert.ok(script.indexOf('--slurpfile release') < script.indexOf('--draft=false'))
	assert.equal(updater.if, "needs.prepare.outputs.prerelease == 'false'")
	const steps = publish.steps.map((step) => step.name)
	assert.ok(steps.indexOf('Validate and upload micropatch files') < steps.indexOf(updater.name))
	assert.ok(steps.indexOf(updater.name) < steps.indexOf('Activate micropatch downloads and notes'))
})

test('micropatch requires the complete signed set and gives every asset an independent build name', async () => {
	for (const macUpdaterName of ['Noctrinth.app.tar.gz', 'Noctrinth_universal.app.tar.gz']) {
		const root = mkdtempSync(join(tmpdir(), 'noctrinth-micropatch-'))
		try {
			const input = join(root, 'staged')
			const output = join(root, 'release-files')
			mkdirSync(input)
			const installers = releaseInstallers('0.24.0').map((installer) => installer[3])
			const files = [...installers, macUpdaterName]
			for (const file of files) {
				writeFileSync(join(input, file), 'test archive ' + file)
				if (!file.endsWith('.dmg')) writeFileSync(join(input, file + '.sig'), 'test signature')
			}
			const { assets, platformFiles } = await collectMicropatch(input, output, '0.24.0+2')
			assert.equal(assets.size, 10)
			assert.deepEqual(Object.keys(platformFiles), keys)
			for (const key of macKeys) assert.equal(platformFiles[key], 'Noctrinth_universal.app.tar.gz')
			assert.equal(
				assets.get('Noctrinth_universal.app.tar.gz').name,
				'Noctrinth_0.24.0-build.2_universal.app.tar.gz',
			)
			assert.equal(
				assets.get('Noctrinth-0.24.0-1.x86_64.rpm').name,
				'Noctrinth-0.24.0-build.2-1.x86_64.rpm',
			)
			for (const asset of assets.values()) {
				assert.match(asset.name, /^Noctrinth[_-]0\.24\.0-build\.2[_-]/)
				assert.match(asset.digest, /^sha256:[0-9a-f]{64}$/)
			}
			const signedFile = platformFiles['linux-aarch64-deb']
			rmSync(join(input, signedFile + '.sig'))
			await assert.rejects(
				collectMicropatch(input, output, '0.24.0+2'),
				/Missing updater signature/,
			)
			rmSync(join(input, signedFile))
			await assert.rejects(collectMicropatch(input, output, '0.24.0+2'), /Missing installer/)
		} finally {
			rmSync(root, { recursive: true, force: true })
		}
	}
})

test('Linux release and CI jobs install the sandbox linker dependency', () => {
	for (const [file, buildJob] of [
		['noctrinth-release.yml', 'release'],
		['noctrinth-ci.yml', 'rust'],
	]) {
		const { jobs } = parse(
			readFileSync(new URL('../.github/workflows/' + file, import.meta.url), 'utf8'),
		)
		const dependencies = jobs[buildJob].steps.find((step) =>
			step.run?.includes('libwebkit2gtk-4.1-dev'),
		)
		assert.match(dependencies.run, /\blibseccomp-dev\b/)
	}
	const config = JSON.parse(
		readFileSync(new URL('../apps/app/tauri.conf.json', import.meta.url), 'utf8'),
	)
	assert.ok(config.bundle.targets.includes('rpm'))
	assert.ok(config.bundle.linux.deb.depends.includes('libseccomp2'))
	assert.ok(config.bundle.linux.rpm.depends.includes('libseccomp.so.2()(64bit)'))
})

test('drafts and prereleases cannot publish an updater', () => {
	for (const [isDraft, isPrerelease, expected] of [
		[false, false, 0],
		[true, false, 1],
		[false, true, 1],
	]) {
		const result = spawnSync(process.env.JQ || 'jq', ['-e', publicRelease], {
			input: JSON.stringify({ isDraft, isPrerelease }),
		})
		assert.ifError(result.error)
		assert.equal(result.status, expected)
	}
})

test('complete signed manifest passes', () => assert.equal(checkManifest(), 0))
test('a resumed split draft uses the signed universal updater for both architectures', () => {
	const oldIntel = { signature: 'old', url: 'https://example.test/Noctrinth_x64.app.tar.gz' }
	const result = spawnSync(process.env.JQ || 'jq', ['-e', normalizeMac], {
		input: JSON.stringify({
			platforms: {
				'darwin-x86_64': oldIntel,
				'darwin-x86_64-app': oldIntel,
				'darwin-universal-app': mac,
				'windows-x86_64': { signature: 'win', url: 'https://example.test/setup.exe' },
			},
		}),
		encoding: 'utf8',
	})
	assert.ifError(result.error)
	assert.equal(result.status, 0, result.stderr)
	const { platforms } = JSON.parse(result.stdout)
	for (const key of macKeys) assert.deepEqual(platforms[key], mac)
	assert.equal(platforms['windows-x86_64'].signature, 'win')
	assert.ok(script.indexOf('gh release upload') < script.indexOf('gh release delete-asset'))
	assert.ok(script.indexOf('gh release delete-asset') < script.indexOf('--draft=false'))
})
test('draft cleanup selects only the superseded split macOS packages', () => {
	const old = [
		'Noctrinth_0.24.1_x64.dmg',
		'Noctrinth_0.24.1_aarch64.dmg',
		'Noctrinth_x64.app.tar.gz',
		'Noctrinth_aarch64.app.tar.gz.sig',
	]
	const names = [
		...old,
		'Noctrinth_0.24.1_universal.dmg',
		'Noctrinth.app.tar.gz',
		'Noctrinth_universal.app.tar.gz.sig',
		'Noctrinth_0.24.1_x64-setup.exe',
		'Noctrinth_0.24.1_arm64.deb',
		'Noctrinth_0.24.0_x64.dmg',
		'latest.json',
	]
	const result = spawnSync(process.env.JQ || 'jq', ['-r', '--arg', 'version', '0.24.1', staleMac], {
		input: JSON.stringify({ assets: names.map((name) => ({ name })) }),
		encoding: 'utf8',
	})
	assert.ifError(result.error)
	assert.equal(result.status, 0, result.stderr)
	assert.deepEqual(result.stdout.trim().split(/\r?\n/), old)
})
test('different Intel and Apple Silicon updater archives fail validation', () =>
	assert.notEqual(
		checkManifest((manifest, release) => {
			const url = 'https://example.test/Noctrinth_x64.app.tar.gz'
			manifest.platforms['darwin-x86_64'].url = url
			release.assets.push({ url })
		}),
		0,
	))
test('validates draft asset links before GitHub replaces the temporary tag', () =>
	assert.equal(
		checkManifest((manifest, release) => {
			release.isDraft = true
			for (const asset of release.assets)
				asset.url = asset.url.replace('example.test/', 'example.test/download/untagged-abc123/')
			for (const platform of Object.values(manifest.platforms))
				platform.url = platform.url.replace('example.test/', 'example.test/download/v0.23.3/')
		}),
		0,
	))
test('missing ARM platform fails', () =>
	assert.notEqual(
		checkManifest((manifest) => {
			delete manifest.platforms['windows-aarch64']
		}),
		0,
	))
test('empty signature fails', () =>
	assert.notEqual(
		checkManifest((manifest) => {
			manifest.platforms['linux-aarch64'].signature = ''
		}),
		0,
	))
test('missing installer fails', () =>
	assert.notEqual(
		checkManifest((manifest, release) => {
			release.assets.pop()
		}),
		0,
	))
test('wrong release version fails', () =>
	assert.notEqual(
		checkManifest((manifest) => {
			manifest.version = '0.23.1'
		}),
		0,
	))

test('missing deb updater target fails', () =>
	assert.notEqual(
		checkManifest((manifest) => {
			delete manifest.platforms['linux-aarch64-deb']
		}),
		0,
	))

test('missing rpm updater target fails', () =>
	assert.notEqual(
		checkManifest((manifest) => {
			delete manifest.platforms['linux-aarch64-rpm']
		}),
		0,
	))

test('release download table lists available installers without architecture images', () => {
	const directory = mkdtempSync(join(tmpdir(), 'noctrinth-notes-'))
	try {
		const file = join(directory, 'notes.md')
		const result = spawnSync(process.execPath, ['scripts/extract-changelog.mjs', '0.23.3', file], {
			env: {
				...process.env,
				RELEASE_ASSETS: JSON.stringify([
					'Noctrinth_0.23.3_x64-setup.exe',
					'Noctrinth_0.23.3_arm64.deb',
				]),
			},
			encoding: 'utf8',
		})
		assert.equal(result.status, 0, result.stderr)
		const body = readFileSync(file, 'utf8')
		assert.match(body, /Windows \| x64/)
		assert.match(body, /Linux \| ARM64/)
		assert.doesNotMatch(body, /download-windows\.svg/)
		assert.doesNotMatch(body, /_arm64-setup\.exe|_amd64\.deb|_universal\.dmg/)
	} finally {
		rmSync(directory, { recursive: true, force: true })
	}
})

test('Windows ARM uses a Java 17 x64 build tool while Rust still targets ARM64', () => {
	const java = build.steps.find((step) => step.uses?.startsWith('actions/setup-java@')).with
	assert.equal(String(java['java-version']), '17')
	const expression = java.architecture.slice(3, -2).trim()
	for (const matrix of build.strategy.matrix.include) {
		const architecture = vm.runInNewContext(expression, { matrix })
		assert.equal(architecture, matrix.platform === 'windows-11-arm' ? 'x64' : '')
		if (matrix.platform === 'windows-11-arm')
			assert.match(matrix.args, /--target aarch64-pc-windows-msvc/)
	}
})

test('Windows ARM installs frontend dependencies with Node x64 and matching Corepack shims', () => {
	const nodeIndex = build.steps.findIndex((step) => step.uses?.startsWith('actions/setup-node@'))
	const bindIndex = build.steps.findIndex((step) => step.name === 'Bind Corepack to Node x64')
	const installIndex = build.steps.findIndex((step) => step.name === 'Install dependencies')
	const expression = build.steps[nodeIndex].with.architecture.slice(3, -2).trim()
	for (const matrix of build.strategy.matrix.include)
		assert.equal(
			vm.runInNewContext(expression, { matrix }),
			matrix.platform === 'windows-11-arm' ? 'x64' : '',
		)
	assert.ok(nodeIndex < bindIndex && bindIndex < installIndex)
	const install = build.steps[installIndex].run
	assert.match(install, /--cpu=x64/)
	const cpuExpression = /\$\{\{(.*?)\}\}/.exec(install)[1]
	for (const matrix of build.strategy.matrix.include)
		assert.equal(
			vm.runInNewContext(cpuExpression, { matrix }),
			matrix.platform === 'windows-11-arm' ? '--cpu=x64' : '',
		)
	assert.equal(build.steps[bindIndex].if, "matrix.platform == 'windows-11-arm'")
	assert.match(build.steps[bindIndex].run, /corepack enable --install-directory/)
})

test('CI and release preflight build the production frontend just like Tauri', () => {
	const readWorkflow = (name) =>
		parse(readFileSync(new URL('../.github/workflows/' + name, import.meta.url), 'utf8'))
	const ci = readWorkflow('noctrinth-ci.yml').jobs
	const shared = 'noctrinth-frontend.yml'
	for (const jobs of [ci, workflow.jobs]) {
		assert.equal(jobs['production-frontend'].uses, './.github/workflows/' + shared)
	}
	const tauri = JSON.parse(
		readFileSync(new URL('../apps/app/tauri.conf.json', import.meta.url), 'utf8'),
	)
	const frontend = readWorkflow(shared).jobs.build
	for (const job of [frontend, ci['windows-arm-build-tools']]) {
		const steps = job.steps.map((step) => step.run)
		const sync = steps.indexOf('node scripts/sync-version.mjs')
		const install = steps.findIndex((run) => run?.startsWith('pnpm install --frozen-lockfile'))
		assert.ok(
			sync >= 0 && sync < install && install < steps.indexOf(tauri.build.beforeBuildCommand),
		)
	}
	assert.match(
		build.steps.find((step) => step.name === 'Install dependencies').run,
		/--frozen-lockfile/,
	)
	assert.ok(ci.rust.steps.some((step) => step.run?.includes('--features theseus_gui/updater')))
})

test('ARM build preflight uses x64 tooling', () => {
	const ci = parse(
		readFileSync(new URL('../.github/workflows/noctrinth-ci.yml', import.meta.url), 'utf8'),
	).jobs['windows-arm-build-tools']
	assert.equal(
		ci.steps.find((step) => step.name === 'Install dependencies').run,
		'pnpm install --frozen-lockfile --cpu=x64',
	)
	assert.equal(
		ci.steps.find((step) => step.uses?.startsWith('actions/setup-node@')).with.architecture,
		'x64',
	)
	assert.equal(
		ci.steps.find((step) => step.uses?.startsWith('actions/setup-java@')).with.architecture,
		'x64',
	)
})
