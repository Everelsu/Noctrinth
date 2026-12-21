export function releaseInstallers(version) {
	const prefix = `Noctrinth_${version}`
	const rpmPrefix = `Noctrinth-${version}`
	return [
		['Windows', 'x64 (Intel / AMD)', '.exe', `${prefix}_x64-setup.exe`],
		['Windows', 'ARM64', '.exe', `${prefix}_arm64-setup.exe`],
		['macOS', 'Universal (Intel / Apple Silicon)', '.dmg', `${prefix}_universal.dmg`],
		['Linux', 'x64 (Intel / AMD)', 'AppImage', `${prefix}_amd64.AppImage`],
		['Linux', 'x64 (Intel / AMD)', '.deb', `${prefix}_amd64.deb`],
		['Linux', 'x64 (Intel / AMD)', '.rpm', `${rpmPrefix}-1.x86_64.rpm`],
		['Linux', 'ARM64', 'AppImage', `${prefix}_aarch64.AppImage`],
		['Linux', 'ARM64', '.deb', `${prefix}_arm64.deb`],
		['Linux', 'ARM64', '.rpm', `${rpmPrefix}-1.aarch64.rpm`],
	]
}

export function releaseAssetVersion(declared) {
	return declared.replace('+', '-build.')
}
