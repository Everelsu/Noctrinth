#!/usr/bin/env node
// Generate PKGBUILD and .SRCINFO for the Arch User Repository `noctrinth-bin`
// package from a Noctrinth release version and the SHA-256 digests of its
// official Debian packages (`amd64.deb` and `arm64.deb`).
//
// Usage:
//   node scripts/generate-aur-pkgbuild.mjs \
//     --version <VERSION> \
//     --tag <TAG> \
//     --x86-sha256 <SHA256> \
//     --arm-sha256 <SHA256> \
//     [--out-dir <DIR>]
//
// Defaults: --version reads root VERSION, --tag is v<baseVersion>, --out-dir is aur.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { releaseAssetVersion } from './lib/release-installers.mjs'

const REPO = 'Everelsu/Noctrinth'
const PKGNAME = 'noctrinth-bin'
const PKGDESC = 'Modrinth App fork with Ely.by, offline accounts, CurseForge, and plugins'
const URL = 'https://noctrinth.com'
const LICENSE = 'GPL-3.0-only'
const DEPENDS = [
	'cairo',
	'desktop-file-utils',
	'gdk-pixbuf2',
	'glib2',
	'gtk3',
	'hicolor-icon-theme',
	'libayatana-appindicator',
	'libseccomp',
	'libsoup3',
	'openssl',
	'pango',
	'webkit2gtk-4.1',
]
const SHA256_RE = /^[0-9a-f]{64}$/i

export function parseAurVersion(declared) {
	const trimmed = String(declared).trim()
	const match = /^(\d+\.\d+\.\d+)(?:\+([1-9]\d*))?$/.exec(trimmed)
	if (!match) {
		throw new Error(
			`AUR packages only support stable versions (X.Y.Z or X.Y.Z+N); got ${JSON.stringify(declared)}`,
		)
	}
	const pkgver = match[1]
	const patch = match[2] ? Number(match[2]) : 0
	const pkgrel = patch + 1
	const assetVersion = releaseAssetVersion(trimmed)
	return { pkgver, pkgrel, patch, assetVersion }
}

export function renderAurFiles({ version, tag, x86Sha256, armSha256 }) {
	const { pkgver, pkgrel, assetVersion } = parseAurVersion(version)
	const releaseTag = tag || `v${pkgver}`
	const x86Sum = String(x86Sha256 || '')
		.trim()
		.toLowerCase()
	const armSum = String(armSha256 || '')
		.trim()
		.toLowerCase()
	if (!SHA256_RE.test(x86Sum)) {
		throw new Error(`Invalid x86_64 SHA-256 digest: ${JSON.stringify(x86Sha256)}`)
	}
	if (!SHA256_RE.test(armSum)) {
		throw new Error(`Invalid aarch64 SHA-256 digest: ${JSON.stringify(armSha256)}`)
	}

	const baseUrl = `https://github.com/${REPO}/releases/download/${releaseTag}`
	const x86Asset = `Noctrinth_${assetVersion}_amd64.deb`
	const armAsset = `Noctrinth_${assetVersion}_arm64.deb`
	const x86Source = `${baseUrl}/${x86Asset}`
	const armSource = `${baseUrl}/${armAsset}`

	const pkgbuild = `# Maintainer: Everelsu <https://github.com/${REPO}>
pkgname=${PKGNAME}
pkgver=${pkgver}
pkgrel=${pkgrel}
_tag=${releaseTag}
_assetver=${assetVersion}
pkgdesc="${PKGDESC}"
arch=('x86_64' 'aarch64')
url="${URL}"
license=('${LICENSE}')
depends=(${DEPENDS.map((dep) => `'${dep}'`).join(' ')})
provides=('noctrinth')
conflicts=('noctrinth')
options=('!strip' '!debug')
source_x86_64=("https://github.com/${REPO}/releases/download/\${_tag}/Noctrinth_\${_assetver}_amd64.deb")
source_aarch64=("https://github.com/${REPO}/releases/download/\${_tag}/Noctrinth_\${_assetver}_arm64.deb")
sha256sums_x86_64=('${x86Sum}')
sha256sums_aarch64=('${armSum}')

package() {
	bsdtar -xf data.tar.* -C "$pkgdir"

	install -dm755 "$pkgdir/usr/lib/noctrinth"
	mv "$pkgdir/usr/bin/Noctrinth" "$pkgdir/usr/lib/noctrinth/Noctrinth"

	cat <<'EOF' > "$pkgdir/usr/bin/Noctrinth"
#!/bin/sh
export MODRINTH_EXTERNAL_UPDATE_PROVIDER=1
exec /usr/lib/noctrinth/Noctrinth "$@"
EOF
	chmod 755 "$pkgdir/usr/bin/Noctrinth"
	ln -s Noctrinth "$pkgdir/usr/bin/noctrinth"
}
`

	const srcinfoLines = [
		`pkgbase = ${PKGNAME}`,
		`\tpkgdesc = ${PKGDESC}`,
		`\tpkgver = ${pkgver}`,
		`\tpkgrel = ${pkgrel}`,
		`\turl = ${URL}`,
		`\tarch = x86_64`,
		`\tarch = aarch64`,
		`\tlicense = ${LICENSE}`,
		...DEPENDS.map((dep) => `\tdepends = ${dep}`),
		`\tprovides = noctrinth`,
		`\tconflicts = noctrinth`,
		`\toptions = !strip`,
		`\toptions = !debug`,
		`\tsource_x86_64 = ${x86Source}`,
		`\tsha256sums_x86_64 = ${x86Sum}`,
		`\tsource_aarch64 = ${armSource}`,
		`\tsha256sums_aarch64 = ${armSum}`,
		``,
		`pkgname = ${PKGNAME}`,
		``,
	]

	return {
		pkgbuild,
		srcinfo: srcinfoLines.join('\n'),
		pkgver,
		pkgrel,
		x86Asset,
		armAsset,
	}
}

function parseArgs(argv) {
	const args = {}
	for (let i = 0; i < argv.length; i++) {
		const flag = argv[i]
		if (!flag.startsWith('--')) continue
		args[flag.slice(2)] = argv[++i]
	}
	return args
}

function main() {
	const args = parseArgs(process.argv.slice(2))
	const version = args.version || readFileSync('VERSION', 'utf8').trim()
	const outDir = args['out-dir'] || 'aur'
	const { pkgbuild, srcinfo, pkgver, pkgrel } = renderAurFiles({
		version,
		tag: args.tag,
		x86Sha256: args['x86-sha256'],
		armSha256: args['arm-sha256'],
	})
	mkdirSync(outDir, { recursive: true })
	writeFileSync(join(outDir, 'PKGBUILD'), pkgbuild)
	writeFileSync(join(outDir, '.SRCINFO'), srcinfo)
	console.log(`Wrote PKGBUILD and .SRCINFO for ${PKGNAME} ${pkgver}-${pkgrel} -> ${outDir}/`)
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	main()
}
