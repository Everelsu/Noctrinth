/**
 * The launcher's own reading of a crash.
 *
 * The native analyzer reads the crash report, JVM error file, and local logs.
 */
import { invoke } from '@tauri-apps/api/core'

export type CrashSeverity = 'note' | 'warning' | 'critical'
export type CrashSourceKind = 'crash_report' | 'log' | 'jvm_error' | 'launcher_log' | 'win_event'

export interface CrashFinding {
	rule: string
	severity: CrashSeverity
	source: CrashSourceKind
	source_name: string
	evidence: string
	values: Record<string, string>
}

export interface CrashSourceFile {
	kind: CrashSourceKind
	name: string
	modified: number
}

/** How the last run ended, as the launcher saw it. */
export interface CrashExit {
	status: string
	success: boolean
	/** The player stopped it from the launcher. */
	stopped: boolean
	graceful_shutdown?: boolean
}

export interface CrashDiagnosis {
	findings: CrashFinding[]
	sources: CrashSourceFile[]
	exit: CrashExit | null
	confirmed_crash: boolean
}

const EMPTY: CrashDiagnosis = { findings: [], sources: [], exit: null, confirmed_crash: false }

export function crashed(diagnosis: CrashDiagnosis): boolean {
	return diagnosis.confirmed_crash
}

export function hasUnexplainedExit(diagnosis: CrashDiagnosis): boolean {
	return (
		!diagnosis.confirmed_crash &&
		!!diagnosis.exit &&
		!diagnosis.exit.success &&
		!diagnosis.exit.stopped &&
		!diagnosis.exit.graceful_shutdown
	)
}

/** Reads the files the last run left behind and reports what it recognised. */
export async function analyzeInstanceCrash(instanceId: string): Promise<CrashDiagnosis> {
	try {
		return await invoke<CrashDiagnosis>('plugin:noctrinth-crash|crash_analyze_instance', {
			instanceId,
		})
	} catch (error) {
		// A diagnosis that cannot be made is not worth a notification: the log
		// the player came here to read is on screen either way.
		console.warn('Could not read the crash files for a diagnosis', error)
		return EMPTY
	}
}

/** The same rules, against text already in hand. */
export async function analyzeCrashText(
	text: string,
	kind: CrashSourceKind,
	sourceName: string,
	/** The instance the file belongs to, so a culprit can be named from its mods. */
	instanceId?: string,
): Promise<CrashDiagnosis> {
	if (!text.trim()) return EMPTY

	try {
		if (instanceId) {
			return await invoke<CrashDiagnosis>('plugin:noctrinth-crash|crash_analyze_file', {
				instanceId,
				text,
				kind,
				sourceName,
			})
		}
		return await invoke<CrashDiagnosis>('plugin:noctrinth-crash|crash_analyze_text', {
			text,
			kind,
			sourceName,
		})
	} catch (error) {
		console.warn('Could not analyse the log', error)
		return EMPTY
	}
}

/** Which of two diagnoses to lead with, worst first. */
const SEVERITY_ORDER: Record<CrashSeverity, number> = {
	critical: 0,
	warning: 1,
	note: 2,
}

export function sortFindings(findings: CrashFinding[]): CrashFinding[] {
	return [...findings].sort((a, b) => SEVERITY_ORDER[a.severity] - SEVERITY_ORDER[b.severity])
}

export async function deleteBrokenConfig(instanceId: string, relativePath: string): Promise<void> {
	await invoke('plugin:noctrinth-crash|crash_delete_config', { instanceId, relativePath })
}

export async function addCrashJvmArg(instanceId: string, arg: string): Promise<void> {
	await invoke('plugin:noctrinth-crash|crash_add_jvm_arg', { instanceId, arg })
}

export async function fixFerriteCoreConfig(instanceId: string): Promise<void> {
	await invoke('plugin:noctrinth-crash|crash_fix_ferritecore', { instanceId })
}

export async function keepLatestDuplicate(instanceId: string, files: string[]): Promise<string> {
	return await invoke<string>('plugin:noctrinth-crash|crash_keep_latest_duplicate', {
		instanceId,
		files,
	})
}

export interface ModClassReference {
	file: string
	name: string
	referencing_class: string
}

export interface CrashBundleFile {
	kind: CrashSourceKind
	name: string
	content: string
}

export interface UploadedCrashLog {
	name: string
	url: string
}

export async function findClassDependents(
	instanceId: string,
	symbol: string,
): Promise<ModClassReference[]> {
	return await invoke<ModClassReference[]>('plugin:noctrinth-crash|crash_find_class_dependents', {
		instanceId,
		symbol,
	})
}

export async function collectCrashLogs(instanceId: string): Promise<CrashBundleFile[]> {
	return await invoke<CrashBundleFile[]>('plugin:noctrinth-crash|crash_collect_logs', {
		instanceId,
	})
}

/** Uploads every log related to the latest crash to mclo.gs in parallel. */
export async function uploadAllCrashLogs(
	instanceId: string,
): Promise<{ uploaded: UploadedCrashLog[]; summary: string; total: number }> {
	const files = await collectCrashLogs(instanceId)
	if (!files.length) return { uploaded: [], summary: '', total: 0 }

	const uploaded: UploadedCrashLog[] = []
	await Promise.all(
		files.map(async (file) => {
			try {
				const response = await fetch('https://api.mclo.gs/1/log', {
					method: 'POST',
					headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
					body: new URLSearchParams({ content: file.content }),
				})
				if (!response.ok) return
				const data = (await response.json()) as { success?: boolean; url?: string }
				if (data.success && data.url) {
					uploaded.push({ name: file.name, url: data.url })
				}
			} catch (error) {
				console.warn(`Could not upload ${file.name} to mclo.gs`, error)
			}
		}),
	)

	const order = new Map(files.map((file, idx) => [file.name, idx]))
	uploaded.sort((a, b) => (order.get(a.name) ?? 99) - (order.get(b.name) ?? 99))
	const summary = uploaded.map((item) => `${item.name}: ${item.url}`).join('\n')
	return { uploaded, summary, total: files.length }
}
