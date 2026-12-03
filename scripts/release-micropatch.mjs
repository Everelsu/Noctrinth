import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { copyFile, mkdir, readdir, readFile, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { releaseAssetVersion, releaseInstallers } from './lib/release-installers.mjs'

export async function collectMicropatch(directory, output, declared) {
	const [version, patch] = declared.split('+')
	if (!/^\d+\.\d+\.\d+\+[1-9]\d*$/.test(declared) || Number(patch) > 4294967295) {
		throw new Error('VERSION must contain a stable version and a positive 32-bit build number.')
	}

	const staged = new Map()
	for (const entry of await readdir(directory, { recursive: true, withFileTypes: true })) {
		if (!entry.isFile()) continue
		if (staged.has(entry.name)) throw new Error(`Duplicate staged file ${entry.name}`)
		staged.set(entry.name, join(entry.parentPath, entry.name))
	}

	const downloadNames = releaseInstallers(version).map((installer) => installer[3])
	const [windows, windowsArm, dmg, appimage, deb, appimageArm, debArm] = downloadNames
	const macUpdater = 'Noctrinth_universal.app.tar.gz'
	const platformFiles = {
		'windows-x86_64': windows,
		'windows-aarch64': windowsArm,
		'linux-x86_64': appimage,
		'linux-aarch64': appimageArm,
		'darwin-x86_64': macUpdater,
		'darwin-aarch64': macUpdater,
		'windows-x86_64-nsis': windows,
		'windows-aarch64-nsis': windowsArm,
		'linux-x86_64-appimage': appimage,
		'linux-aarch64-appimage': appimageArm,
		'linux-x86_64-deb': deb,
		'linux-aarch64-deb': debArm,
		'darwin-x86_64-app': macUpdater,
		'darwin-aarch64-app': macUpdater,
	}
	const assets = new Map()
	await mkdir(output, { recursive: true })
	for (const name of [...downloadNames, macUpdater]) {
		const source = staged.get(name)
		if (!source || (await stat(source)).size === 0) throw new Error(`Missing installer ${name}`)
		let signature
		if (name !== dmg) {
			const signatureFile = staged.get(`${name}.sig`)
			signature = signatureFile && (await readFile(signatureFile, 'utf8')).trim()
			if (!signature) throw new Error(`Missing updater signature for ${name}`)
		}

		const suffix = name.slice(
			name === macUpdater ? 'Noctrinth'.length : `Noctrinth_${version}`.length,
		)
		const releaseName = `Noctrinth_${releaseAssetVersion(declared)}${suffix}`
		const path = join(output, releaseName)
		await copyFile(source, path)
		const digest = createHash('sha256')
		for await (const chunk of createReadStream(path)) digest.update(chunk)
		assets.set(name, {
			name: releaseName,
			path,
			signature,
			digest: `sha256:${digest.digest('hex')}`,
		})
	}

	return { version, assets, platformFiles }
}

async function uploadMicropatch() {
	const [directory, manifest] = process.argv.slice(2)
	const { GH_REPO, RELEASE_ID, TAG } = process.env
	const declared = (await readFile('VERSION', 'utf8')).trim()
	const { version, assets, platformFiles } = await collectMicropatch(
		directory,
		'release-files',
		declared,
	)

	const gh = (...args) =>
		execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] })
	const listAssets = () =>
		new Map(
			JSON.parse(
				gh('api', `repos/${GH_REPO}/releases/${RELEASE_ID}/assets`, '--paginate', '--slurp'),
			)
				.flat()
				.map((asset) => [asset.name, asset]),
		)
	const before = listAssets()
	const missing = []
	for (const asset of assets.values()) {
		const existing = before.get(asset.name)
		if (!existing) missing.push(asset.path)
		else if (existing.digest !== asset.digest) {
			throw new Error(`${asset.name} exists with different bytes. Use a new +build number.`)
		}
	}
	if (missing.length) gh('release', 'upload', TAG, ...missing)

	const after = listAssets()
	for (const asset of assets.values()) {
		const uploaded = after.get(asset.name)
		if (uploaded?.state !== 'uploaded' || uploaded.digest !== asset.digest) {
			throw new Error(`GitHub did not store the expected bytes for ${asset.name}`)
		}
		asset.url = uploaded.browser_download_url
	}
	const platforms = Object.fromEntries(
		Object.entries(platformFiles).map(([platform, source]) => {
			const { url, signature } = assets.get(source)
			return [platform, { url, signature }]
		}),
	)
	await writeFile(manifest, JSON.stringify({ version, platforms }) + '\n')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	await uploadMicropatch()
}
