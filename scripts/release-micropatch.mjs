import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { copyFile, mkdir, readdir, readFile, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { releaseAssetVersion, releaseInstallers } from './lib/release-installers.mjs'

const MAC_UPDATER_CANONICAL = 'Noctrinth_universal.app.tar.gz'
const MAC_UPDATER_CANDIDATES = ['Noctrinth.app.tar.gz', MAC_UPDATER_CANONICAL]

function sleep(ms) {
	return new Promise((resolve) => setTimeout(resolve, ms))
}

async function withRetry(label, fn, delaysMs = [3000, 8000, 15000]) {
	for (let attempt = 0; attempt <= delaysMs.length; attempt++) {
		try {
			return await fn()
		} catch (error) {
			if (attempt === delaysMs.length) throw error
			const delay = delaysMs[attempt]
			console.warn(
				`[retry] ${label} failed (attempt ${attempt + 1}/${delaysMs.length + 1}): ${error.message}. Retrying in ${delay}ms...`,
			)
			await sleep(delay)
		}
	}
}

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

	const stagedList = () => [...staged.keys()].sort().join(', ') || '(none)'
	const downloadNames = releaseInstallers(version).map((installer) => installer[3])
	const [windows, windowsArm, dmg, appimage, deb, rpm, appimageArm, debArm, rpmArm] = downloadNames
	const macUpdater = MAC_UPDATER_CANONICAL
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
		'linux-x86_64-rpm': rpm,
		'linux-aarch64-rpm': rpmArm,
		'darwin-x86_64-app': macUpdater,
		'darwin-aarch64-app': macUpdater,
	}

	const assets = new Map()
	await mkdir(output, { recursive: true })
	for (const name of [...downloadNames, macUpdater]) {
		const candidates = name === macUpdater ? MAC_UPDATER_CANDIDATES : [name]
		const matchedName = candidates.find((candidate) => staged.has(candidate))
		const source = matchedName && staged.get(matchedName)
		if (!source || (await stat(source)).size === 0) {
			throw new Error(`Missing installer ${name}. Staged files: ${stagedList()}`)
		}
		let signature
		if (name !== dmg) {
			const signatureFile = staged.get(`${matchedName}.sig`)
			signature = signatureFile && (await readFile(signatureFile, 'utf8')).trim()
			if (!signature) {
				throw new Error(
					`Missing updater signature for ${name} (expected ${matchedName}.sig). Staged files: ${stagedList()}`,
				)
			}
		}

		const assetVersion = releaseAssetVersion(declared)
		const releaseName =
			name === macUpdater
				? `Noctrinth_${assetVersion}_universal.app.tar.gz`
				: name.startsWith(`Noctrinth-${version}-`)
					? `Noctrinth-${assetVersion}${name.slice(`Noctrinth-${version}`.length)}`
					: `Noctrinth_${assetVersion}${name.slice(`Noctrinth_${version}`.length)}`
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
		withRetry('list release assets', () =>
			new Map(
				JSON.parse(
					gh('api', `repos/${GH_REPO}/releases/${RELEASE_ID}/assets`, '--paginate', '--slurp'),
				)
					.flat()
					.map((asset) => [asset.name, asset]),
			),
		)

	const before = await listAssets()
	const toUpload = []
	for (const asset of assets.values()) {
		const existing = before.get(asset.name)
		if (!existing) {
			toUpload.push(asset)
		} else if (existing.state !== 'uploaded') {
			console.warn(`Removing incomplete release asset ${asset.name} (state=${existing.state})`)
			await withRetry(`delete incomplete ${asset.name}`, () =>
				gh('release', 'delete-asset', TAG, asset.name, '--yes'),
			)
			toUpload.push(asset)
		} else if (existing.digest !== asset.digest) {
			throw new Error(`${asset.name} exists with different bytes. Use a new +build number.`)
		}
	}

	for (const asset of toUpload) {
		await withRetry(`upload ${asset.name}`, async () => {
			const current = (await listAssets()).get(asset.name)
			if (current?.state === 'uploaded' && current.digest === asset.digest) return
			if (current && current.state !== 'uploaded') {
				gh('release', 'delete-asset', TAG, asset.name, '--yes')
			}
			gh('release', 'upload', TAG, asset.path)
		})
	}

	const after = await listAssets()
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
