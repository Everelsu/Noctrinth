import { invoke } from '@tauri-apps/api/core'

import type {
	InstalledPlugin,
	NoctrinthPluginSettingCondition,
	NoctrinthPluginSettingField,
	NoctrinthPluginThemePatch,
} from './types'

const appliedSettingAttrs = new Map<string, { attrs: string[]; vars: string[] }>()
const activeThemePlugins = new Map<string, InstalledPlugin>()
let currentRoutePath = '/'

function sanitizeToken(raw: string): string {
	return raw.toLowerCase().replace(/[^a-z0-9-]/g, '-')
}

export function conditionMatches(
	when: NoctrinthPluginSettingCondition | undefined,
	values: Record<string, unknown>,
): boolean {
	if (!when) return true
	return values[when.key] === when.equals
}

function formatCssValue(field: NoctrinthPluginSettingField, raw: unknown): string {
	if ((field.type === 'slider' || field.type === 'number') && field.unit) {
		return `${raw}${field.unit}`
	}
	return String(raw)
}

export function removePluginSettingVars(pluginId: string): void {
	if (typeof document === 'undefined') return
	const tracked = appliedSettingAttrs.get(pluginId)
	if (!tracked) return
	const root = document.documentElement
	for (const attr of tracked.attrs) root.removeAttribute(attr)
	for (const cssVar of tracked.vars) root.style.removeProperty(cssVar)
	appliedSettingAttrs.delete(pluginId)
}

export function applyPluginSettingVars(
	plugin: InstalledPlugin,
	values: Record<string, unknown>,
): void {
	if (typeof document === 'undefined') return
	const id = plugin.manifest.id
	removePluginSettingVars(id)
	const fields = plugin.manifest.settings ?? []
	if (fields.length === 0) return

	const root = document.documentElement
	const attrs: string[] = []
	const vars: string[] = []
	const safeId = sanitizeToken(id)

	for (const field of fields) {
		if (
			field.type === 'header' ||
			field.type === 'divider' ||
			field.type === 'text' ||
			field.type === 'button'
		) {
			continue
		}
		if (!conditionMatches(field.when, values)) continue
		const val = values[field.key]
		if (val === undefined || val === null || val === '') continue
		const rawStr = String(val)
		const cssStr = formatCssValue(field, val)
		const safeKey = sanitizeToken(field.key)

		const attrName = `data-plugin-${safeId}-${safeKey}`
		root.setAttribute(attrName, rawStr)
		attrs.push(attrName)

		if (field.dataAttr) {
			const themeAttr = `data-noctrinth-theme-${safeId}-${sanitizeToken(field.dataAttr)}`
			root.setAttribute(themeAttr, rawStr)
			attrs.push(themeAttr)
		}

		const autoVar = `--noctrinth-plugin-${safeId}-${safeKey}`
		root.style.setProperty(autoVar, cssStr)
		vars.push(autoVar)

		if (field.cssVar && /^--[a-zA-Z0-9-]+$/.test(field.cssVar)) {
			root.style.setProperty(field.cssVar, cssStr)
			vars.push(field.cssVar)
		}
	}

	appliedSettingAttrs.set(id, { attrs, vars })
}

export function removePluginStyles(id: string): void {
	activeThemePlugins.delete(id)
	if (typeof document === 'undefined') return
	document
		.querySelectorAll(
			`style[data-noctrinth-plugin="${CSS.escape(id)}"], style[data-noctrinth-plugin-patch="${CSS.escape(id)}"]`,
		)
		.forEach((el) => {
			el.remove()
		})
}

function resolveRelativeAssetPath(baseFile: string, rawRef: string): string | null {
	const cleaned = rawRef.split('#')[0].split('?')[0].trim()
	if (!cleaned) return null
	const baseParts = baseFile.replace(/\\/g, '/').split('/')
	baseParts.pop()
	const refParts = cleaned.replace(/\\/g, '/').split('/')
	const combined = cleaned.startsWith('/') ? refParts.slice(1) : [...baseParts, ...refParts]
	const out: string[] = []
	for (const part of combined) {
		if (!part || part === '.') continue
		if (part === '..') {
			if (out.length === 0) return null
			out.pop()
		} else {
			out.push(part)
		}
	}
	return out.length > 0 ? out.join('/') : null
}

async function inlineCssLocalAssets(
	pluginId: string,
	cssFile: string,
	css: string,
	cache: Map<string, string>,
): Promise<string> {
	const urlRegex = /url\(\s*(['"]?)([^)'"]+)\1\s*\)/gi
	const matches = [...css.matchAll(urlRegex)]
	if (matches.length === 0) return css

	const replacements = new Map<string, string>()
	for (const match of matches) {
		const rawUrl = match[2].trim()
		if (
			!rawUrl ||
			rawUrl.startsWith('data:') ||
			rawUrl.startsWith('http://') ||
			rawUrl.startsWith('https://') ||
			rawUrl.startsWith('blob:') ||
			rawUrl.startsWith('#')
		) {
			continue
		}
		const resolved = resolveRelativeAssetPath(cssFile, rawUrl)
		if (!resolved) continue
		let dataUri = cache.get(resolved)
		if (!dataUri) {
			try {
				const asset = await invoke<{ mime: string; base64: string }>(
					'plugin:noctrinth-plugins|plugins_read_asset_base64',
					{ id: pluginId, relPath: resolved },
				)
				dataUri = `data:${asset.mime};base64,${asset.base64}`
				cache.set(resolved, dataUri)
			} catch {
				continue
			}
		}
		replacements.set(match[0], `url("${dataUri}")`)
	}

	if (replacements.size === 0) return css
	let result = css
	for (const [original, next] of replacements) {
		result = result.split(original).join(next)
	}
	return result
}

function patchMatchesRoute(patch: NoctrinthPluginThemePatch, routePath: string): boolean {
	if (!patch.route) return true
	try {
		return new RegExp(patch.route).test(routePath)
	} catch {
		return routePath.startsWith(patch.route)
	}
}

export async function applyPluginThemePatches(
	plugin: InstalledPlugin,
	values: Record<string, unknown>,
	routePath = currentRoutePath,
): Promise<void> {
	if (typeof document === 'undefined') return
	const id = plugin.manifest.id
	document
		.querySelectorAll(`style[data-noctrinth-plugin-patch="${CSS.escape(id)}"]`)
		.forEach((el) => el.remove())

	const patches = plugin.manifest.patches ?? []
	if (patches.length === 0) return

	const assetCache = new Map<string, string>()
	for (let i = 0; i < patches.length; i++) {
		const patch = patches[i]
		if (!conditionMatches(patch.when, values)) continue
		if (!patchMatchesRoute(patch, routePath)) continue

		let rawCss = patch.css ?? ''
		if (patch.file) {
			rawCss = await invoke<string>('plugin:noctrinth-plugins|plugins_read_asset', {
				id,
				relPath: patch.file,
			})
		}
		if (!rawCss.trim()) continue
		const css = await inlineCssLocalAssets(id, patch.file ?? 'patch.css', rawCss, assetCache)
		const styleEl = document.createElement('style')
		styleEl.setAttribute('data-noctrinth-plugin-patch', id)
		styleEl.setAttribute('data-noctrinth-plugin-patch-id', patch.id ?? String(i))
		styleEl.textContent = css
		document.head.appendChild(styleEl)
	}
}

export async function applyPluginStyles(
	plugin: InstalledPlugin,
	values: Record<string, unknown>,
): Promise<void> {
	if (typeof document === 'undefined') return
	const id = plugin.manifest.id
	removePluginStyles(id)
	activeThemePlugins.set(id, plugin)

	const styles = plugin.manifest.styles ?? []
	const assetCache = new Map<string, string>()
	for (const relPath of styles) {
		const rawCss = await invoke<string>('plugin:noctrinth-plugins|plugins_read_asset', {
			id,
			relPath,
		})
		const css = await inlineCssLocalAssets(id, relPath, rawCss, assetCache)
		const styleEl = document.createElement('style')
		styleEl.setAttribute('data-noctrinth-plugin', id)
		styleEl.setAttribute('data-noctrinth-plugin-file', relPath)
		styleEl.textContent = css
		document.head.appendChild(styleEl)
	}

	await applyPluginThemePatches(plugin, values, currentRoutePath)
}

export async function refreshAllThemePatchesForRoute(
	routePath: string,
	getValues: (plugin: InstalledPlugin) => Record<string, unknown>,
): Promise<void> {
	currentRoutePath = routePath
	for (const plugin of activeThemePlugins.values()) {
		if ((plugin.manifest.patches?.length ?? 0) > 0) {
			await applyPluginThemePatches(plugin, getValues(plugin), routePath)
		}
	}
}
