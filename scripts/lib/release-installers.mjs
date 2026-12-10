export function releaseInstallers(version, { universalMac = false } = {}) {
	const prefix = `Noctrinth_${version}`
	return [
		['Windows', 'x64 (Intel / AMD)', '.exe', `${prefix}_x64-setup.exe`],
		['Windows', 'ARM64', '.exe', `${prefix}_arm64-setup.exe`],
		...(universalMac
			? [['macOS', 'Universal (Intel / Apple Silicon)', '.dmg', `${prefix}_universal.dmg`]]
			: [
					['macOS', 'Apple Silicon', '.dmg', `${prefix}_aarch64.dmg`],
					['macOS', 'Intel', '.dmg', `${prefix}_x64.dmg`],
				]),
		['Linux', 'x64 (Intel / AMD)', 'AppImage', `${prefix}_amd64.AppImage`],
		['Linux', 'x64 (Intel / AMD)', '.deb', `${prefix}_amd64.deb`],
		['Linux', 'ARM64', 'AppImage', `${prefix}_aarch64.AppImage`],
		['Linux', 'ARM64', '.deb', `${prefix}_arm64.deb`],
	]
}

export function releaseAssetVersion(declared) {
	return declared.replace('+', '-build.')
}
