import assert from 'node:assert/strict'
import { setImmediate } from 'node:timers/promises'
import test from 'node:test'
import vm from 'node:vm'

import { renderDocsPage } from './site-docs.mjs'
import { renderHome } from './site-home.mjs'
import { homePath, languages } from './site-languages.mjs'
import { renderPluginsPage } from './site-plugins.mjs'
import { DISCORD_INVITE_URL, REPO, SITE_URL } from './site-style.mjs'

const releasePage = 'https://github.com/Everelsu/Noctrinth/releases/latest'
const files = [
	'Noctrinth_0.23.3_arm64-setup.exe',
	'Noctrinth_0.23.3_x64-setup.exe',
	'Noctrinth_0.23.3_universal.dmg',
	'Noctrinth_0.23.3_aarch64.AppImage',
	'Noctrinth_0.23.3_amd64.AppImage',
	'Noctrinth_0.23.3_arm64.deb',
	'Noctrinth_0.23.3_amd64.deb',
	'Noctrinth-0.23.3-1.aarch64.rpm',
	'Noctrinth-0.23.3-1.x86_64.rpm',
]

async function browser({ ua, entropy, assets = files, body, fail = false, slowEntropy = false }) {
	const html = renderHome({ version: '0.23.99', articles: [] })
	const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].at(-1)[1]
	const links = Object.fromEntries(
		[
			'windows',
			'windowsArm',
			'macos',
			'appimage',
			'appimageArm',
			'deb',
			'debArm',
			'rpm',
			'rpmArm',
		].map((key) => [key, { href: releasePage, hidden: key.endsWith('Arm') }]),
	)
	const main = { href: releasePage }
	const label = {}
	const platform = {}
	const context = {
		navigator: {
			userAgent: ua,
			...(entropy
				? {
						userAgentData: {
							getHighEntropyValues: async () => {
								if (slowEntropy) await setImmediate()
								return entropy
							},
						},
					}
				: {}),
		},
		document: {
			getElementById: (id) => ({ 'download-main': main, 'download-label': label, 'download-os': platform })[id],
			querySelector: (selector) => links[/data-os="([^"]+)/.exec(selector)[1]],
		},
		fetch: async () => {
			if (fail) throw new Error('offline')
			return {
				ok: true,
				json: async () => ({
					tag_name: 'noctrinth-v0.23.3',
					html_url: releasePage,
					body,
					assets: assets.map((name) => ({
						name,
						browser_download_url: 'https://example.test/' + name,
					})),
				}),
			}
		},
	}
	vm.runInNewContext(script, context)
	await setImmediate()
	await setImmediate()
	return { html, main, label, links }
}

test('only the activated micropatch supplies site downloads', async () => {
	const assets = [
		'Noctrinth_0.23.3-build.2_x64-setup.exe',
		...files,
		...files.map((file) =>
			file.replace('Noctrinth_0.23.3_', 'Noctrinth_0.23.3-build.1_').replace('Noctrinth-0.23.3-', 'Noctrinth-0.23.3-build.1-'),
		),
	]
	const ua = 'Windows NT 10.0; Win64; x64'
	const before = await browser({ ua, assets })
	const after = await browser({ ua, assets, body: 'Notes\n\n<!-- noctrinth-build:1 -->\n' })
	assert.match(before.links.windows.href, /Noctrinth_0\.23\.3_x64-setup\.exe$/)
	assert.match(after.links.windows.href, /Noctrinth_0\.23\.3-build\.1_x64-setup\.exe$/)
	assert.match(before.links.rpm.href, /Noctrinth-0\.23\.3-1\.x86_64\.rpm$/)
	assert.match(after.links.rpm.href, /Noctrinth-0\.23\.3-build\.1-1\.x86_64\.rpm$/)
})

for (const [name, ua, entropy, expected] of [
	[
		'Windows x64',
		'Windows NT 10.0; Win64; x64',
		{ architecture: 'x86', bitness: '64' },
		'_x64-setup.exe',
	],
	[
		'Windows ARM with frozen x64 UA',
		'Windows NT 10.0; Win64; x64',
		{ architecture: 'arm', bitness: '64' },
		'_arm64-setup.exe',
	],
	['Linux x64', 'Linux x86_64', undefined, '_amd64.AppImage'],
	['Linux ARM', 'Linux aarch64', undefined, '_aarch64.AppImage'],
	['macOS Intel', 'Macintosh; Intel Mac OS X', undefined, '_universal.dmg'],
	['macOS ARM', 'Macintosh', { architecture: 'arm', bitness: '64' }, '_universal.dmg'],
]) {
	test(name, async () => {
		const { main, label } = await browser({ ua, entropy })
		assert.ok(main.href.endsWith(expected), main.href)
		assert.match(label.textContent, /v0\.23\.3$/)
	})
}

test('late architecture information updates the selected installer', async () => {
	const { main } = await browser({
		ua: 'Windows Win64 x64',
		entropy: { architecture: 'arm', bitness: '64' },
		slowEntropy: true,
	})
	assert.ok(main.href.endsWith('_arm64-setup.exe'))
})

test('unavailable ARM installers stay hidden and are never selected', async () => {
	const { main, links } = await browser({
		ua: 'Linux aarch64',
		assets: files.filter((name) => !/arm64|aarch64/.test(name)),
	})
	assert.equal(main.href, releasePage)
	assert.equal(links.appimageArm.hidden, true)
	assert.equal(links.windowsArm.hidden, true)
	assert.equal(links.debArm.hidden, true)
	assert.equal(links.rpmArm.hidden, true)
})

test('unknown Windows architecture uses the release page and explicit choices', async () => {
	const { main, links } = await browser({ ua: 'Windows NT 10.0; Win64; x64' })
	assert.equal(main.href, releasePage)
	assert.ok(links.windows.href.endsWith('_x64-setup.exe'))
	assert.ok(links.windowsArm.href.endsWith('_arm64-setup.exe'))
})

test('API failure and no JavaScript never link to an unreleased build', async () => {
	const { html, main, label } = await browser({ ua: 'Linux x86_64', fail: true })
	assert.equal(main.href, releasePage)
	assert.doesNotMatch(html, /releases\/latest\/download\//)
	assert.doesNotMatch(label.textContent, /0\.23\.99/)
})

test('mobile devices get platform choices instead of a desktop installer', async () => {
	for (const ua of ['iPhone like Mac OS X', 'Linux Android aarch64']) {
		const { main } = await browser({ ua })
		assert.equal(main.href, '#install')
	}
})

test('localized homepages provide crawlable links and matching app metadata', () => {
	for (const language of ['en', 'ru', 'uk', 'de']) {
		const html = renderHome({ articles: [], language })
		const url = 'https://noctrinth.com/' + (language === 'en' ? '' : language + '/')
		assert.ok(html.includes('<html lang="' + language + '"'))
		assert.ok(html.includes('rel="canonical" href="' + url + '"'))
		assert.ok(html.includes('hreflang="ru" href="https://noctrinth.com/ru/"'))
		assert.ok(html.includes('hreflang="en" href="https://noctrinth.com/"'))
		assert.equal(html.match(/<h1>/g).length, 1)
		assert.equal(html.match(/<a [^>]+data-os="/g).length, 9)
		assert.ok(!html.includes('undefined'))
		for (const code of ['en', 'ru', 'uk', 'de']) {
			assert.ok(html.includes('hreflang="' + code + '"'))
		}
		const app = JSON.parse(html.match(/<script type="application\/ld\+json">(.+?)<\/script>/)[1])
		assert.equal(app.downloadUrl, url + '#install')
		assert.equal(app.inLanguage, language)
		assert.ok(html.includes('id="install"'))
	}
})

test('launcher previews open the same full-size images in all locales', () => {
	for (const language of ['en', 'ru', 'uk', 'de']) {
		const html = renderHome({ articles: [], language })
		const shots = [...html.matchAll(/<a class="shot [^"]+" href="([^"]+)">\s*<img src="([^"]+)"/g)]
		assert.equal(shots.length, 5)
		for (const [, href, src] of shots) {
			assert.equal(href, src)
			assert.equal(src.startsWith('../'), language !== 'en')
		}
		assert.match(html, /<dialog class="lightbox"/)
	}
})

test('plugin pages link to the same section in every language', () => {
	for (const language of Object.keys(languages)) {
		for (const [section, render] of [['docs', renderDocsPage], ['plugins', renderPluginsPage]]) {
			const html = render(language)
			assert.ok(html.includes('<html lang="' + language + '"'))
			assert.ok(html.includes('class="page-hero"'))
			for (const code of Object.keys(languages)) {
				const url = SITE_URL + '/' + homePath(code) + section + '/'
				assert.ok(html.includes('hreflang="' + code + '" href="' + url + '"'))
			}
			for (const [, script] of html.matchAll(/<script>([\s\S]*?)<\/script>/g)) {
				assert.doesNotThrow(() => new vm.Script(script))
			}
		}
	}
})

test('crash help offers both GitHub and Discord in every locale', () => {
	for (const language of Object.keys(languages)) {
		const html = renderHome({ articles: [], language })
		const answers = [...html.matchAll(/<details>([\s\S]*?)<\/details>/g)]
		assert.ok(answers.some(([, answer]) =>
			answer.includes(REPO + '/issues') && answer.includes(DISCORD_INVITE_URL),
		))
	}
})
