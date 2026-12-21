import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { parse } from 'yaml'

import { parseAurVersion, renderAurFiles } from './generate-aur-pkgbuild.mjs'

const x86Sha256 = 'a'.repeat(64)
const armSha256 = 'b'.repeat(64)

test('generates PKGBUILD and .SRCINFO for a standard release', () => {
	const { pkgbuild, srcinfo, pkgver, pkgrel } = renderAurFiles({
		version: '0.25.0',
		tag: 'v0.25.0',
		x86Sha256,
		armSha256,
	})
	assert.equal(pkgver, '0.25.0')
	assert.equal(pkgrel, 1)
	assert.match(pkgbuild, /^pkgname=noctrinth-bin$/m)
	assert.match(pkgbuild, /^pkgver=0\.25\.0$/m)
	assert.match(pkgbuild, /^pkgrel=1$/m)
	assert.match(pkgbuild, /^_assetver=0\.25\.0$/m)
	assert.match(pkgbuild, /export MODRINTH_EXTERNAL_UPDATE_PROVIDER=1/)
	assert.match(pkgbuild, /options=\('!strip' '!debug'\)/)
	assert.match(srcinfo, /^\tpkgver = 0\.25\.0$/m)
	assert.match(srcinfo, /^\tpkgrel = 1$/m)
	assert.match(
		srcinfo,
		/^\tsource_x86_64 = https:\/\/github\.com\/Everelsu\/Noctrinth\/releases\/download\/v0\.25\.0\/Noctrinth_0\.25\.0_amd64\.deb$/m,
	)
	assert.match(
		srcinfo,
		/^\tsource_aarch64 = https:\/\/github\.com\/Everelsu\/Noctrinth\/releases\/download\/v0\.25\.0\/Noctrinth_0\.25\.0_arm64\.deb$/m,
	)
	assert.match(srcinfo, new RegExp(`^\tsha256sums_x86_64 = ${x86Sha256}$`, 'm'))
	assert.match(srcinfo, new RegExp(`^\tsha256sums_aarch64 = ${armSha256}$`, 'm'))
})

test('increments pkgrel and uses -build.N asset names for micropatches', () => {
	const { pkgbuild, srcinfo, pkgver, pkgrel } = renderAurFiles({
		version: '0.24.2+2',
		tag: 'v0.24.2',
		x86Sha256,
		armSha256,
	})
	assert.equal(pkgver, '0.24.2')
	assert.equal(pkgrel, 3)
	assert.match(pkgbuild, /^pkgrel=3$/m)
	assert.match(pkgbuild, /^_assetver=0\.24\.2-build\.2$/m)
	assert.match(srcinfo, /^\tpkgrel = 3$/m)
	assert.match(srcinfo, /Noctrinth_0\.24\.2-build\.2_amd64\.deb/)
	assert.match(srcinfo, /Noctrinth_0\.24\.2-build\.2_arm64\.deb/)
})

test('rejects prerelease versions and malformed checksums', () => {
	assert.throws(() => parseAurVersion('0.25.0-beta.1'), /stable versions/)
	assert.throws(
		() => renderAurFiles({ version: '0.25.0', x86Sha256: 'not-a-sha', armSha256 }),
		/Invalid x86_64 SHA-256/,
	)
})

test('release workflow publishes Arch pacman repo on arch-repo branch for stable releases', () => {
	const workflow = parse(
		readFileSync(new URL('../.github/workflows/noctrinth-release.yml', import.meta.url), 'utf8'),
	)
	const step = workflow.jobs.publish.steps.find((s) => s.name === 'Publish Arch pacman repository')
	assert.ok(step)
	assert.equal(step.if, "needs.prepare.outputs.prerelease == 'false'")
	assert.equal(step['continue-on-error'], true)
	assert.match(step.run, /archlinux:base-devel/)
	assert.match(step.run, /repo-add/)
	assert.match(step.run, /git push --force origin arch-repo/)
})
