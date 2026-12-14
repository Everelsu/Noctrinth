<script setup lang="ts">
/**
 * What the launcher makes of the files a crashed run left behind.
 *
 * The rules live in Rust — see `crash_analysis.rs` — and report an id and what
 * they captured. The words are here, so that they can be translated and so that
 * a fix can be a button rather than a sentence telling somebody where to look.
 */
import {
	CheckIcon,
	ChevronDownIcon,
	ClipboardCopyIcon,
	CodeIcon,
	FolderOpenIcon,
	InfoIcon,
	IssuesIcon,
	MemoryStickIcon,
	PowerOffIcon,
	SettingsIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	Collapsible,
	defineMessages,
	IconButton,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import { edit, toggle_disable_project } from '@/helpers/instance'
import { set_gpu_preference } from '@/helpers/jre'
import {
	addCrashJvmArg,
	type CrashFinding,
	type CrashSeverity,
	deleteBrokenConfig,
	fixFerriteCoreConfig,
	keepLatestDuplicate,
} from '@/helpers/noctrinth-crash'
import { showInstanceInFolder } from '@/helpers/utils.js'
import { injectContentInstall } from '@/providers/content-install'

const props = defineProps<{
	instanceId: string
	findings: CrashFinding[]
	/** Opens the instance's settings, on the tab a fix belongs to. */
	onOpenSettings?: (tab?: number) => void
	/** Hides the dismiss button, for where the diagnosis is the whole view. */
	permanent?: boolean
	/** Starts collapsed as a compact bar so logs stay visible; list scrolls when expanded. */
	collapsible?: boolean
	/** Renders cards directly without an outer summary header (used inside NoctrinthCrashModal). */
	embedded?: boolean
}>()

const emit = defineEmits<{ dismiss: [] }>()

const { formatMessage, locale } = useVIntl()
const { handleError } = injectNotificationManager()
const contentInstall = injectContentInstall()
const pendingDependency = ref<string | null>(null)
const requestedDependencies = ref(new Set<string>())
const dependencyProjects = new Map([
	['fabric-api', 'fabric-api'],
	['fabric-language-kotlin', 'fabric-language-kotlin'],
	['cloth-config', 'cloth-config'],
	['cloth_config', 'cloth-config'],
	['architectury', 'architectury-api'],
	['geckolib', 'geckolib'],
	['yet_another_config_lib_v3', 'yacl'],
])

function dependencyProject(finding: CrashFinding) {
	if (finding.rule !== 'fabric_missing_dependency' && finding.rule !== 'forge_missing_dependency')
		return
	return dependencyProjects.get(finding.values.dependency)
}

async function installMissingDependency(project: string) {
	if (pendingDependency.value || requestedDependencies.value.has(project)) return
	pendingDependency.value = project
	try {
		await contentInstall.install(
			project,
			null,
			props.instanceId,
			'CrashMissingDependency',
			(versionId) => {
				if (versionId) requestedDependencies.value.add(project)
			},
		)
	} catch (error) {
		handleError(error as Error)
	} finally {
		pendingDependency.value = null
	}
}

/**
 * The settings tab Java and memory live on.
 *
 * Upstream moved them into the overrides tab in 0.20.0; a fix that opens the
 * wrong tab is worse than one that opens none, so this is checked against
 * `settings-modal/index.vue` when that page changes.
 */
const JAVA_SETTINGS_TAB = 2

const messages = defineMessages({
	sandbox_forge_bootstrap: {
		id: 'app.crash.rule.sandbox-forge-bootstrap.title',
		defaultMessage: 'Forge could not open a startup library in the sandbox',
	},
	sandbox_forge_bootstrap_fix: {
		id: 'app.crash.rule.sandbox-forge-bootstrap.fix',
		defaultMessage:
			'If you trust this modpack, retry with the sandbox disabled for this instance to check whether it is the cause.',
	},
	installMissingDependency: {
		id: 'app.crash.install-missing-dependency',
		defaultMessage: 'Download missing mod',
	},
	headerCount: {
		id: 'app.crash.header-count',
		defaultMessage:
			'{count, plural, one {The launcher found a likely cause} other {The launcher found # likely causes}}',
	},
	gameSaid: { id: 'app.crash.game-said', defaultMessage: 'The game said: {description}' },
	showMore: { id: 'app.crash.show-more', defaultMessage: 'Show {count} more' },
	showLess: { id: 'app.crash.show-less', defaultMessage: 'Show less' },
	headerNote: {
		id: 'app.crash.header-note',
		defaultMessage: 'Worth knowing about this run',
	},
	showEvidence: { id: 'app.crash.show-evidence', defaultMessage: 'Show the line' },
	hideEvidence: { id: 'app.crash.hide-evidence', defaultMessage: 'Hide the line' },
	openSettings: { id: 'app.crash.open-settings', defaultMessage: 'Open settings' },
	openFolder: { id: 'app.crash.open-folder', defaultMessage: 'Open instance folder' },
	dismiss: { id: 'app.crash.dismiss', defaultMessage: 'Dismiss' },
	foundIn: { id: 'app.crash.found-in', defaultMessage: 'In {file}' },
	severityCritical: { id: 'app.crash.severity.critical', defaultMessage: 'Critical' },
	severityWarning: { id: 'app.crash.severity.warning', defaultMessage: 'Warning' },
	severityNote: { id: 'app.crash.severity.note', defaultMessage: 'Note' },
	primaryCause: { id: 'app.crash.primary-cause', defaultMessage: 'Most likely cause' },
	otherCauses: { id: 'app.crash.other-causes', defaultMessage: 'Other possible causes ({count})' },
	details: { id: 'app.crash.details', defaultMessage: 'Details' },
	hideDetails: { id: 'app.crash.hide-details', defaultMessage: 'Collapse' },
	copyLine: { id: 'app.crash.copy-line', defaultMessage: 'Copy line' },
	copiedLine: { id: 'app.crash.copied-line', defaultMessage: 'Copied' },

	// One title and one fix per rule. A rule with nothing useful to suggest has
	// no fix line rather than a filler one.
	crash_description: {
		id: 'app.crash.rule.crash-description.title',
		defaultMessage: 'The game described it as: {description}',
	},
	loader_suggestion: {
		id: 'app.crash.rule.loader-suggestion.title',
		defaultMessage: 'The mod loader worked out a fix itself',
	},
	loader_suggestion_fix: {
		id: 'app.crash.rule.loader-suggestion.fix',
		defaultMessage: '{suggestion}',
	},
	suspected_mods: {
		id: 'app.crash.rule.suspected-mods.title',
		defaultMessage: 'The mod loader suspects: {mods}',
	},
	suspected_mods_fix: {
		id: 'app.crash.rule.suspected-mods.fix',
		defaultMessage: 'Turn those off first, one at a time, and launch again after each.',
	},
	out_of_memory_heap: {
		id: 'app.crash.rule.out-of-memory-heap.title',
		defaultMessage: 'The game ran out of the memory it was given',
	},
	out_of_memory_heap_fix: {
		id: 'app.crash.rule.out-of-memory-heap.fix',
		defaultMessage:
			'Give this instance more memory, or ask less of it: a lower render distance and fewer world-generation mods are what usually costs the most.',
	},
	out_of_memory_metaspace: {
		id: 'app.crash.rule.out-of-memory-metaspace.title',
		defaultMessage: 'The game ran out of room for the code it was loading',
	},
	out_of_memory_metaspace_fix: {
		id: 'app.crash.rule.out-of-memory-metaspace.fix',
		defaultMessage:
			'This is a very large modpack on a small allocation. Raise the memory for this instance.',
	},
	out_of_memory_system: {
		id: 'app.crash.rule.out-of-memory-system.title',
		defaultMessage: 'The machine had no memory left to give',
	},
	out_of_memory_system_fix: {
		id: 'app.crash.rule.out-of-memory-system.fix',
		defaultMessage:
			'Lower the memory this instance asks for, or close what else is running. Asking for more than the machine has is what stops it starting at all.',
	},
	out_of_memory_system_pagefile: {
		id: 'app.crash.rule.out-of-memory-system-pagefile.title',
		defaultMessage: 'The machine ran out of memory and the Windows page file is disabled',
	},
	out_of_memory_system_pagefile_fix: {
		id: 'app.crash.rule.out-of-memory-system-pagefile.fix',
		defaultMessage:
			'Re-enable automatic page file management in Windows Virtual Memory settings, or lower the memory allocation for this instance.',
	},
	heap_too_large_to_start: {
		id: 'app.crash.rule.heap-too-large-to-start.title',
		defaultMessage: 'The instance asked for more memory than could be reserved ({size})',
	},
	heap_too_large_to_start_fix: {
		id: 'app.crash.rule.heap-too-large-to-start.fix',
		defaultMessage: 'Lower the allocation for this instance and launch again.',
	},
	java_too_old: {
		id: 'app.crash.rule.java-too-old.title',
		defaultMessage: 'Something needs Java {needs}, and the instance ran on Java {has}',
	},
	java_too_old_fix: {
		id: 'app.crash.rule.java-too-old.fix',
		defaultMessage: 'Point this instance at a Java {needs} installation, or let it download one.',
	},
	java_too_old_mod: {
		id: 'app.crash.rule.java-too-old-mod.title',
		defaultMessage: '{owner_name} needs Java {needs}, and the instance ran on Java {has}',
	},
	java_too_old_mod_fix: {
		id: 'app.crash.rule.java-too-old-mod.fix',
		defaultMessage:
			'Point this instance at a Java {needs} installation, or use a build of {owner_name} made for Java {has}.',
	},
	java_unsupported_class: {
		id: 'app.crash.rule.java-unsupported-class.title',
		defaultMessage: 'A mod was built for a newer Java than the one that ran',
	},
	java_unsupported_class_fix: {
		id: 'app.crash.rule.java-unsupported-class.fix',
		defaultMessage: 'Change the Java this instance uses in its settings.',
	},
	fabric_missing_dependency: {
		id: 'app.crash.rule.fabric-missing-dependency.title',
		defaultMessage: '{mod_name} needs {dependency}, which is not installed',
	},
	fabric_missing_dependency_fix: {
		id: 'app.crash.rule.fabric-missing-dependency.fix',
		defaultMessage: 'Install {dependency}, or remove {mod_name}.',
	},
	fabric_wrong_dependency_version: {
		id: 'app.crash.rule.fabric-wrong-dependency-version.title',
		defaultMessage: '{mod_name} needs another version of {dependency}',
	},
	fabric_wrong_dependency_version_fix: {
		id: 'app.crash.rule.fabric-wrong-dependency-version.fix',
		defaultMessage: 'Update {dependency} to {requirement}, or use a build of {mod_name} that fits.',
	},
	forge_missing_dependency: {
		id: 'app.crash.rule.forge-missing-dependency.title',
		defaultMessage: '{mod_id} needs {dependency}, which is missing',
	},
	forge_missing_dependency_fix: {
		id: 'app.crash.rule.forge-missing-dependency.fix',
		defaultMessage: 'Install {dependency}, or remove {mod_id}.',
	},
	duplicate_mods: {
		id: 'app.crash.rule.duplicate-mods.title',
		defaultMessage: 'The same mod is installed more than once',
	},
	duplicate_mods_fix: {
		id: 'app.crash.rule.duplicate-mods.fix',
		defaultMessage:
			'Open the mods folder and leave one copy of each — two versions of the same file is the usual cause.',
	},
	mod_for_other_version: {
		id: 'app.crash.rule.mod-for-other-version.title',
		defaultMessage: 'A mod was built for a different version of Minecraft',
	},
	mod_for_other_version_fix: {
		id: 'app.crash.rule.mod-for-other-version.fix',
		defaultMessage:
			'It went looking for {symbol}, which this version does not have. Update the mod, or use the version of it built for this one.',
	},
	mixin_failed: {
		id: 'app.crash.rule.mixin-failed.title',
		defaultMessage: 'A mod could not patch the game ({config})',
	},
	mixin_failed_fix: {
		id: 'app.crash.rule.mixin-failed.fix',
		defaultMessage:
			'The name in front of .mixins.json is the mod to update or remove first; when two mods patch the same thing, it is the pair that has to change.',
	},
	mixin_failed_conflict: {
		id: 'app.crash.rule.mixin-failed-conflict.title',
		defaultMessage: '{mod_name} clashed with {conflict_name} while patching the game',
	},
	mixin_failed_conflict_fix: {
		id: 'app.crash.rule.mixin-failed-conflict.fix',
		defaultMessage:
			'Both mods modified the same part of the game ({config}). Update both, or disable one of them.',
	},
	mixin_java_version: {
		id: 'app.crash.rule.mixin-java-version.title',
		defaultMessage: 'A mod’s mixin requires {level}, which this Java cannot run',
	},
	mixin_java_version_fix: {
		id: 'app.crash.rule.mixin-java-version.fix',
		defaultMessage: 'Switch this instance to a newer Java version in its settings.',
	},
	mixin_config_corrupted: {
		id: 'app.crash.rule.mixin-config-corrupted.title',
		defaultMessage: 'A mod’s mixin config is missing or unreadable ({config})',
	},
	mixin_config_corrupted_fix: {
		id: 'app.crash.rule.mixin-config-corrupted.fix',
		defaultMessage:
			'The mod jar carrying this mixin config is damaged or incompatible with this loader. Re-download or disable it.',
	},
	connector_incompatible_fabric_mod: {
		id: 'app.crash.rule.connector-incompatible-fabric-mod.title',
		defaultMessage: '{mod_name} (Fabric) cannot run on Forge through Sinytra Connector',
	},
	connector_incompatible_fabric_mod_fix: {
		id: 'app.crash.rule.connector-incompatible-fabric-mod.fix',
		defaultMessage:
			'Remove {mod_name} and install its native Forge equivalent ({alternative}) instead.',
	},
	mcda_mcdw_vs_clumps: {
		id: 'app.crash.rule.mcda-mcdw-vs-clumps.title',
		defaultMessage: 'MC Dungeons Armors/Weapons conflicted with Clumps',
	},
	mcda_mcdw_vs_clumps_fix: {
		id: 'app.crash.rule.mcda-mcdw-vs-clumps.fix',
		defaultMessage: 'Update or remove Clumps or the MC Dungeons mod that failed to load.',
	},
	medieval_origins_vs_forge_origins: {
		id: 'app.crash.rule.medieval-origins-vs-forge-origins.title',
		defaultMessage: 'Medieval Origins (Fabric) conflicted with Origins (Forge)',
	},
	medieval_origins_vs_forge_origins_fix: {
		id: 'app.crash.rule.medieval-origins-vs-forge-origins.fix',
		defaultMessage:
			'Use matching Forge builds of Origins and Medieval Origins, or remove one of them.',
	},
	optifine_present: {
		id: 'app.crash.rule.optifine-present.title',
		defaultMessage: 'OptiFine was loaded when this went wrong',
	},
	optifine_present_fix: {
		id: 'app.crash.rule.optifine-present.fix',
		defaultMessage:
			'OptiFine breaks against most modern mods. Sodium with Iris, or Embeddium with Oculus, do the same job and are made to sit beside them.',
	},
	connector_fabric_mod: {
		id: 'app.crash.rule.connector-fabric-mod.title',
		defaultMessage: 'Sinytra Connector could not carry a Fabric mod ({exception})',
	},
	connector_fabric_mod_fix: {
		id: 'app.crash.rule.connector-fabric-mod.fix',
		defaultMessage:
			"On NeoForge, install the mod's own NeoForge build where there is one — Sodium and Iris both have official ones, and they do not go through Connector. On Forge 1.20.1 and older the equivalents are Embeddium and Oculus.",
	},
	corrupted_archive: {
		id: 'app.crash.rule.corrupted-archive.title',
		defaultMessage: 'A file the game had to read is damaged or half-downloaded',
	},
	corrupted_archive_fix: {
		id: 'app.crash.rule.corrupted-archive.fix',
		defaultMessage:
			'Repair the instance so the launcher fetches it again. A download that was interrupted leaves exactly this.',
	},
	disk_full: {
		id: 'app.crash.rule.disk-full.title',
		defaultMessage: 'The disk is full',
	},
	disk_full_fix: {
		id: 'app.crash.rule.disk-full.fix',
		defaultMessage: 'Free some space on the drive the instance is on and launch again.',
	},
	file_locked: {
		id: 'app.crash.rule.file-locked.title',
		defaultMessage: 'Another program was holding one of the game’s files',
	},
	file_locked_fix: {
		id: 'app.crash.rule.file-locked.fix',
		defaultMessage:
			'Close other launchers and any copy of the game still running, and check whether an antivirus is scanning this folder.',
	},
	gpu_driver_amd: {
		id: 'app.crash.rule.gpu-driver-amd.title',
		defaultMessage: 'The AMD graphics driver crashed ({library})',
	},
	gpu_driver_nvidia: {
		id: 'app.crash.rule.gpu-driver-nvidia.title',
		defaultMessage: 'The NVIDIA graphics driver crashed ({library})',
	},
	gpu_driver_intel: {
		id: 'app.crash.rule.gpu-driver-intel.title',
		defaultMessage: 'The Intel graphics driver crashed ({library})',
	},
	gpu_driver_fix: {
		id: 'app.crash.rule.gpu-driver.fix',
		defaultMessage:
			'Update the graphics driver from the maker’s site rather than through Windows Update, and turn off shaders while testing.',
	},
	opengl_unsupported: {
		id: 'app.crash.rule.opengl-unsupported.title',
		defaultMessage: 'The graphics driver could not give the game the OpenGL it needs',
	},
	opengl_unsupported_fix: {
		id: 'app.crash.rule.opengl-unsupported.fix',
		defaultMessage:
			'Update the graphics driver. On a laptop with two GPUs, make sure the game is set to run on the faster one.',
	},
	missing_native_library: {
		id: 'app.crash.rule.missing-native-library.title',
		defaultMessage: 'A library the game loads from disk could not be loaded',
	},
	missing_native_library_fix: {
		id: 'app.crash.rule.missing-native-library.fix',
		defaultMessage:
			'Repair the instance. If it happens again, check that an antivirus is not quarantining the natives folder.',
	},
	jvm_problematic_frame: {
		id: 'app.crash.rule.jvm-problematic-frame.title',
		defaultMessage: 'Java itself stopped in {frame}',
	},
	jvm_signal: {
		id: 'app.crash.rule.jvm-signal.title',
		defaultMessage: 'The process was stopped by {signal}',
	},

	neoforge_dependency_version: {
		id: 'app.crash.rule.neoforge-dependency-version.title',
		defaultMessage: '{mod_id} needs {dependency} {expected}, and found {actual}',
	},
	neoforge_dependency_version_fix: {
		id: 'app.crash.rule.neoforge-dependency-version.fix',
		defaultMessage:
			'Update {dependency} to a version in that range, or roll {mod_id} back to one that accepts what you have.',
	},
	mod_incompatible: {
		id: 'app.crash.rule.mod-incompatible.title',
		defaultMessage: '{mod_name} refuses to run alongside {conflict}',
	},
	mod_incompatible_fix: {
		id: 'app.crash.rule.mod-incompatible.fix',
		defaultMessage:
			'The two cannot both be installed. Keep whichever you need and remove the other.',
	},
	not_a_mod_file: {
		id: 'app.crash.rule.not-a-mod-file.title',
		defaultMessage: '{file} is not a mod',
	},
	not_a_mod_file_fix: {
		id: 'app.crash.rule.not-a-mod-file.fix',
		defaultMessage:
			'Usually a download that saved the web page instead of the file, or a resource pack put in the mods folder by mistake. Remove it and download it again.',
	},
	mixin_injection_failed: {
		id: 'app.crash.rule.mixin-injection-failed.title',
		defaultMessage: 'A mod could not patch the game where it expected to ({config})',
	},
	mixin_injection_failed_fix: {
		id: 'app.crash.rule.mixin-injection-failed.fix',
		defaultMessage:
			'Almost always the mod behind that file being built for a different version of the game or of another mod. Update it, and if it is already current, remove the mod it clashes with.',
	},
	mixin_invalid_injection: {
		id: 'app.crash.rule.mixin-invalid-injection.title',
		defaultMessage: 'Two mods changed the same part of the game',
	},
	mixin_invalid_injection_fix: {
		id: 'app.crash.rule.mixin-invalid-injection.fix',
		defaultMessage:
			'Look at the mods named in the lines below and update them. If one of them is a performance or rendering mod, try without it first — those touch the most.',
	},
	java_too_new: {
		id: 'app.crash.rule.java-too-new.title',
		defaultMessage: 'This Java is newer than the game can use',
	},
	java_too_new_fix: {
		id: 'app.crash.rule.java-too-new.fix',
		defaultMessage:
			'Older versions of Minecraft need an older Java. Let the launcher install the one this version expects.',
	},
	missing_main_class: {
		id: 'app.crash.rule.missing-main-class.title',
		defaultMessage: 'The game could not be started at all ({class_name} is missing)',
	},
	missing_main_class_fix: {
		id: 'app.crash.rule.missing-main-class.fix',
		defaultMessage:
			'The instance is incomplete — usually an install that was interrupted. Repair or reinstall it.',
	},
	software_renderer: {
		id: 'app.crash.rule.software-renderer.title',
		defaultMessage: 'The game is drawing without a graphics driver ({renderer})',
	},
	software_renderer_fix: {
		id: 'app.crash.rule.software-renderer.fix',
		defaultMessage:
			'Windows is falling back to software rendering, which Minecraft cannot run on. Install the driver for your graphics card from its maker.',
	},
	integrated_gpu_in_use: {
		id: 'app.crash.rule.integrated-gpu-in-use.title',
		defaultMessage: 'The game is running on the built-in graphics chip ({renderer})',
	},
	integrated_gpu_in_use_fix: {
		id: 'app.crash.rule.integrated-gpu-in-use.fix',
		defaultMessage:
			'If this computer also has a separate graphics card, the game is using the slower one. The launcher can ask Windows to use the other.',
	},
	integrated_gpu_in_use_discrete: {
		id: 'app.crash.rule.integrated-gpu-in-use-discrete.title',
		defaultMessage: 'The game used {renderer} instead of {discrete_gpu}',
	},
	integrated_gpu_in_use_discrete_fix: {
		id: 'app.crash.rule.integrated-gpu-in-use-discrete.fix',
		defaultMessage:
			'Windows handed Java the integrated graphics chip even though {discrete_gpu} is available. Switch Java to High Performance GPU and launch again.',
	},
	useDiscreteGpu: {
		id: 'app.crash.use-discrete-gpu',
		defaultMessage: 'Use {gpu}',
	},
	discreteGpuSet: {
		id: 'app.crash.discrete-gpu-set',
		defaultMessage: 'High-performance GPU enabled for Java',
	},
	datapack_blocked_world: {
		id: 'app.crash.rule.datapack-blocked-world.title',
		defaultMessage: 'The world would not load because a datapack has errors',
	},
	datapack_blocked_world_fix: {
		id: 'app.crash.rule.datapack-blocked-world.fix',
		defaultMessage:
			'A mod that adds recipes or world generation was removed or changed. Put it back, or open the world with "safe mode" to load it without the broken datapack.',
	},
	chunk_unreadable: {
		id: 'app.crash.rule.chunk-unreadable.title',
		defaultMessage: 'Part of the world could not be read (chunk {chunk})',
	},
	chunk_unreadable_fix: {
		id: 'app.crash.rule.chunk-unreadable.fix',
		defaultMessage:
			'Back the world up before doing anything else. A single damaged region file can be deleted and regenerated, losing only what was built there.',
	},
	config_unreadable: {
		id: 'app.crash.rule.config-unreadable.title',
		defaultMessage: 'A settings file is damaged ({file})',
	},
	config_unreadable_fix: {
		id: 'app.crash.rule.config-unreadable.fix',
		defaultMessage:
			'Delete that file and start the game again — the mod will write a fresh one with its defaults.',
	},

	native_allocator: {
		id: 'app.crash.rule.native-allocator.title',
		defaultMessage: 'The memory allocator brought the process down ({library})',
	},
	native_allocator_fix: {
		id: 'app.crash.rule.native-allocator.fix',
		defaultMessage:
			'Almost always failing memory or a memory overclock. Run a RAM test, and turn off XMP or EXPO in the BIOS to see if it stops.',
	},
	native_audio: {
		id: 'app.crash.rule.native-audio.title',
		defaultMessage: 'The sound system brought the process down',
	},
	native_audio_fix: {
		id: 'app.crash.rule.native-audio.fix',
		defaultMessage:
			'Usually the audio device changing while the game runs — headphones unplugged, a Bluetooth speaker going to sleep. Update the sound driver, and set a fixed output device.',
	},
	native_window_linux: {
		id: 'app.crash.rule.native-window-linux.title',
		defaultMessage: 'A system graphics library brought the process down ({library})',
	},
	native_window_linux_fix: {
		id: 'app.crash.rule.native-window-linux.fix',
		defaultMessage:
			'Update the graphics driver and Mesa. On Wayland, running the game through XWayland avoids most of these.',
	},
	native_shader_macos: {
		id: 'app.crash.rule.native-shader-macos.title',
		defaultMessage: 'The macOS graphics layer brought the process down',
	},
	native_shader_macos_fix: {
		id: 'app.crash.rule.native-shader-macos.fix',
		defaultMessage:
			'A shader pack macOS cannot compile. Turn shaders off — most packs are written for drivers Apple does not ship.',
	},
	wrong_jdk_apple_silicon: {
		id: 'app.crash.rule.wrong-jdk-apple-silicon.title',
		defaultMessage: 'Java is the wrong build for this Mac',
	},
	wrong_jdk_apple_silicon_fix: {
		id: 'app.crash.rule.wrong-jdk-apple-silicon.fix',
		defaultMessage:
			'An Apple Silicon Mac running an Intel Java, or the reverse. Let the launcher install Java for this instance rather than using one already on the system.',
	},
	jvm_itself_failed: {
		id: 'app.crash.rule.jvm-itself-failed.title',
		defaultMessage: 'Java itself stopped, not the game',
	},
	jvm_itself_failed_fix: {
		id: 'app.crash.rule.jvm-itself-failed.fix',
		defaultMessage:
			'A crash inside Java itself is either failing hardware or a bug in that Java build. Test the memory first; if it is clean, install a different Java version for this instance.',
	},
	jvm_itself_failed_java17: {
		id: 'app.crash.rule.jvm-itself-failed-java17.title',
		defaultMessage: 'Java 17.0.7–17.0.9 crashed due to a known JVM bug',
	},
	jvm_itself_failed_java17_fix: {
		id: 'app.crash.rule.jvm-itself-failed-java17.fix',
		defaultMessage:
			'This specific Java 17 build has a known Hotspot crash bug. Update to a newer Java 17 release (17.0.10+) in the instance settings.',
	},
	resource_location_invalid: {
		id: 'app.crash.rule.resource-location-invalid.title',
		defaultMessage: 'A name the game cannot use got into a path',
	},
	resource_location_invalid_fix: {
		id: 'app.crash.rule.resource-location-invalid.fix',
		defaultMessage:
			'Minecraft only accepts lowercase Latin letters, digits and a few symbols in these names. The usual cause is the Windows account being named in another alphabet, which puts those letters in the path to everything. Move the launcher folder somewhere with a plain Latin path.',
	},
	language_provider_mismatch: {
		id: 'app.crash.rule.language-provider-mismatch.title',
		defaultMessage: 'A mod was built for a different version of the loader',
	},
	language_provider_mismatch_fix: {
		id: 'app.crash.rule.language-provider-mismatch.fix',
		defaultMessage:
			'The lines below name what it wanted. Either update the loader for this instance, or take the build of that mod made for the loader you have.',
	},
	java_module_error: {
		id: 'app.crash.rule.java-module-error.title',
		defaultMessage: 'Two mods shipped the same library ({exception})',
	},
	java_module_error_fix: {
		id: 'app.crash.rule.java-module-error.fix',
		defaultMessage:
			'Java refuses to start when two files claim the same module. The detail below names it — find which mods carry it and keep the newer one.',
	},
	java_module_error_mods: {
		id: 'app.crash.rule.java-module-error-mods.title',
		defaultMessage: 'Mods conflicted over the same library ({mods})',
	},
	java_module_error_mods_fix: {
		id: 'app.crash.rule.java-module-error-mods.fix',
		defaultMessage:
			'These mods both expose package {package}. Update them, or remove one of the conflicting mods.',
	},
	groovy_mod_loader_ipv6: {
		id: 'app.crash.rule.groovy-mod-loader-ipv6.title',
		defaultMessage: 'Groovy Mod Loader could not download mappings over IPv6',
	},
	groovy_mod_loader_ipv6_fix: {
		id: 'app.crash.rule.groovy-mod-loader-ipv6.fix',
		defaultMessage:
			'Add -Djava.net.preferIPv4Stack=true to this instance’s Java arguments, or check your network connection.',
	},
	watermedia_vlc_missing: {
		id: 'app.crash.rule.watermedia-vlc-missing.title',
		defaultMessage: 'WATERMeDIA could not find VLC for this system',
	},
	watermedia_vlc_missing_fix: {
		id: 'app.crash.rule.watermedia-vlc-missing.fix',
		defaultMessage: 'Install VLC media player for your OS and architecture, then launch again.',
	},
	simple_clouds_shaders: {
		id: 'app.crash.rule.simple-clouds-shaders.title',
		defaultMessage: 'Simple Clouds cannot run with shaders and Distant Horizons',
	},
	simple_clouds_shaders_fix: {
		id: 'app.crash.rule.simple-clouds-shaders.fix',
		defaultMessage:
			'Remove Oculus/Iris to play with Simple Clouds and Distant Horizons, or remove Simple Clouds to keep shaders.',
	},
	oculus_without_embeddium: {
		id: 'app.crash.rule.oculus-without-embeddium.title',
		defaultMessage: 'Oculus is installed without Embeddium',
	},
	oculus_without_embeddium_fix: {
		id: 'app.crash.rule.oculus-without-embeddium.fix',
		defaultMessage:
			'Oculus draws through Embeddium and cannot start without it. Install Embeddium, or on NeoForge use the official Sodium and Iris builds instead of either.',
	},
	missing_indium: {
		id: 'app.crash.rule.missing-indium.title',
		defaultMessage: 'A mod needs Indium to draw with Sodium',
	},
	missing_indium_fix: {
		id: 'app.crash.rule.missing-indium.fix',
		defaultMessage:
			'Sodium leaves out the rendering interface some mods draw through, and Indium puts it back. Install Indium for the same Minecraft version.',
	},
	too_many_block_ids: {
		id: 'app.crash.rule.too-many-block-ids.title',
		defaultMessage: 'The pack ran out of ids for blocks or items',
	},
	too_many_block_ids_fix: {
		id: 'app.crash.rule.too-many-block-ids.fix',
		defaultMessage:
			'Old versions of Minecraft have a hard limit here. Remove some content mods, or install one that raises the limit for that version.',
	},
	server_thread_stuck: {
		id: 'app.crash.rule.server-thread-stuck.title',
		defaultMessage: 'The world stopped responding and was shut down',
	},
	server_thread_stuck_fix: {
		id: 'app.crash.rule.server-thread-stuck.fix',
		defaultMessage:
			'Something took so long that the game gave up waiting — usually world generation on a slow disk, or one mod stuck in a loop. The lines below name what it was doing.',
	},
	feature_order_cycle: {
		id: 'app.crash.rule.feature-order-cycle.title',
		defaultMessage: 'Two world-generation mods disagree about what comes first',
	},
	feature_order_cycle_fix: {
		id: 'app.crash.rule.feature-order-cycle.fix',
		defaultMessage:
			'Each is waiting for the other, so no order exists. Remove one of the world-generation mods, or install a mod that resolves the ordering.',
	},

	disableMod: { id: 'app.crash.disable-mod', defaultMessage: 'Disable {mod}' },
	modDisabled: { id: 'app.crash.mod-disabled', defaultMessage: '{mod} is disabled' },
	setMemory: { id: 'app.crash.set-memory', defaultMessage: 'Give it {gb} GB' },
	memorySet: { id: 'app.crash.memory-set', defaultMessage: 'Memory set to {gb} GB' },
	memoryHint: {
		id: 'app.crash.memory-hint',
		defaultMessage:
			'It had {current} GB for {mods} mods. {gb} GB is what a pack this size usually needs, and this computer has it to spare.',
	},

	suspect_mod: {
		id: 'app.crash.rule.suspect-mod.title',
		defaultMessage: 'The crash happened inside {mod_name}',
	},
	suspect_mod_fix: {
		id: 'app.crash.rule.suspect-mod.fix',
		defaultMessage:
			'Its own code was running when the game went down. Update it first; if that changes nothing, disable it and launch again to be sure.',
	},
	missing_class: {
		id: 'app.crash.rule.missing-class.title',
		defaultMessage: 'A mod needs something that is not installed',
	},
	missing_class_fix: {
		id: 'app.crash.rule.missing-class.fix',
		defaultMessage:
			'It looked for {symbol} and no installed mod has it. Install the mod it depends on, or remove the one that needs it.',
	},
	missing_class_owner: {
		id: 'app.crash.rule.missing-class-owner.title',
		defaultMessage: 'A mod was built for a different version of {owner_name}',
	},
	missing_class_owner_fix: {
		id: 'app.crash.rule.missing-class-owner.fix',
		defaultMessage:
			'It expected {symbol}, which the installed {owner_name} does not have. An addon has to match the version of the mod it extends: update both, or roll {owner_name} back to what the addon was made for.',
	},
	missing_class_referencing: {
		id: 'app.crash.rule.missing-class-referencing.title',
		defaultMessage: '{referencing_mods} needs something that is not installed',
	},
	missing_class_referencing_fix: {
		id: 'app.crash.rule.missing-class-referencing.fix',
		defaultMessage:
			'Bytecode analysis found {referencing_mods} referencing {symbol}. Install its missing dependency or disable it.',
	},
	create6_addon_incompatible: {
		id: 'app.crash.rule.create6-addon-incompatible.title',
		defaultMessage: 'A Create addon does not match your Create version',
	},
	create6_addon_incompatible_fix: {
		id: 'app.crash.rule.create6-addon-incompatible.fix',
		defaultMessage:
			'Missing class {symbol}. Create 6 broke compatibility with older Create 0.5 addons — update your Create addons or downgrade Create.',
	},
	create6_addon_incompatible_found: {
		id: 'app.crash.rule.create6-addon-incompatible-found.title',
		defaultMessage: 'Incompatible Create addon detected: {referencing_mods}',
	},
	create6_addon_incompatible_found_fix: {
		id: 'app.crash.rule.create6-addon-incompatible-found.fix',
		defaultMessage:
			'Bytecode scan found {referencing_mods} referencing {symbol}, which does not exist in your installed Create version. Update or disable it.',
	},
	epicfight_addon_incompatible: {
		id: 'app.crash.rule.epicfight-addon-incompatible.title',
		defaultMessage: 'An Epic Fight addon does not match your Epic Fight version',
	},
	epicfight_addon_incompatible_fix: {
		id: 'app.crash.rule.epicfight-addon-incompatible.fix',
		defaultMessage:
			'Missing class {symbol}. Update your Epic Fight addons to match the installed Epic Fight version.',
	},
	epicfight_addon_incompatible_found: {
		id: 'app.crash.rule.epicfight-addon-incompatible-found.title',
		defaultMessage: 'Incompatible Epic Fight addon detected: {referencing_mods}',
	},
	epicfight_addon_incompatible_found_fix: {
		id: 'app.crash.rule.epicfight-addon-incompatible-found.fix',
		defaultMessage:
			'Bytecode scan found {referencing_mods} referencing {symbol}, which does not exist in your installed Epic Fight version. Update or disable it.',
	},
	azurelib_addon_incompatible: {
		id: 'app.crash.rule.azurelib-addon-incompatible.title',
		defaultMessage: 'An AzureLib addon does not match your AzureLib version',
	},
	azurelib_addon_incompatible_fix: {
		id: 'app.crash.rule.azurelib-addon-incompatible.fix',
		defaultMessage:
			'Missing class {symbol}. Update the mod that depends on AzureLib or match the AzureLib version it expects.',
	},
	azurelib_addon_incompatible_found: {
		id: 'app.crash.rule.azurelib-addon-incompatible-found.title',
		defaultMessage: 'Incompatible AzureLib mod detected: {referencing_mods}',
	},
	azurelib_addon_incompatible_found_fix: {
		id: 'app.crash.rule.azurelib-addon-incompatible-found.fix',
		defaultMessage:
			'Bytecode scan found {referencing_mods} referencing {symbol}, which does not exist in your installed AzureLib version. Update or disable it.',
	},
	server_config_broken: {
		id: 'app.crash.rule.server-config-broken.title',
		defaultMessage: 'A world’s settings file is damaged ({file})',
	},
	server_config_broken_fix: {
		id: 'app.crash.rule.server-config-broken.fix',
		defaultMessage:
			'It lives in that world’s serverconfig folder, not in config. Delete the file and open the world again — the mod writes a fresh one.',
	},
	config_truncated: {
		id: 'app.crash.rule.config-truncated.title',
		defaultMessage: 'A settings file is empty or cut short',
	},
	config_truncated_fix: {
		id: 'app.crash.rule.config-truncated.fix',
		defaultMessage:
			'The game went down while saving it. Delete the file named in the line below and it will be written again with defaults.',
	},
	ferritecore_neighbor_table: {
		id: 'app.crash.rule.ferritecore-neighbor-table.title',
		defaultMessage: 'A mod clashed with FerriteCore’s memory savings',
	},
	ferritecore_neighbor_table_fix: {
		id: 'app.crash.rule.ferritecore-neighbor-table.fix',
		defaultMessage:
			'Enable populateNeighborTable = true in config/ferritecore-mixin.toml until the mod named in the line below is fixed.',
	},
	al_lib_alc_cleanup: {
		id: 'app.crash.rule.al-lib-alc-cleanup.title',
		defaultMessage: 'The JVM exited abnormally before audio could close',
	},
	al_lib_alc_cleanup_fix: {
		id: 'app.crash.rule.al-lib-alc-cleanup.fix',
		defaultMessage:
			'Usually caused by too much or too little memory allocated to the game. Check your instance memory settings.',
	},
	win_event_physx: {
		id: 'app.crash.rule.win-event-physx.title',
		defaultMessage: 'Physics Mod’s native PhysX library crashed ({library})',
	},
	win_event_physx_fix: {
		id: 'app.crash.rule.win-event-physx.fix',
		defaultMessage:
			'Update Physics Mod or switch its physics backend / disable it if the crash keeps happening.',
	},
	win_event_faulting_module: {
		id: 'app.crash.rule.win-event-faulting-module.title',
		defaultMessage: 'Windows reported a native crash in {library}',
	},
	win_event_faulting_module_fix: {
		id: 'app.crash.rule.win-event-faulting-module.fix',
		defaultMessage:
			'If this library belongs to an overlay or recorder (RivaTuner, MSI Afterburner, Discord, OBS, Nahimic), disable the overlay; otherwise update the driver or software that owns it.',
	},
	erroring_entity: {
		id: 'app.crash.rule.erroring-entity.title',
		defaultMessage: 'An entity in the world caused the crash ({entity})',
	},
	erroring_entity_fix: {
		id: 'app.crash.rule.erroring-entity.fix',
		defaultMessage:
			'Location: {location}. Update or disable the mod that adds this entity, or remove the entity from the world.',
	},
	erroring_block_entity: {
		id: 'app.crash.rule.erroring-block-entity.title',
		defaultMessage: 'A block entity in the world caused the crash ({block})',
	},
	erroring_block_entity_fix: {
		id: 'app.crash.rule.erroring-block-entity.fix',
		defaultMessage:
			'Location: {location}. Update or disable the mod that adds this block, or remove it from the world.',
	},
	geckolib_oculus_compat: {
		id: 'app.crash.rule.geckolib-oculus-compat.title',
		defaultMessage: '{mod_name} is unnecessary on 1.20.1+ and can cause crashes',
	},
	geckolib_oculus_compat_fix: {
		id: 'app.crash.rule.geckolib-oculus-compat.fix',
		defaultMessage:
			'GeckoLib and Oculus already work together on Minecraft 1.20.1 and newer. Disable {mod_name}.',
	},
	irlandacore_backdoor: {
		id: 'app.crash.rule.irlandacore-backdoor.title',
		defaultMessage: 'IrlandaCore ({mod_name}) is a known malicious mod',
	},
	irlandacore_backdoor_fix: {
		id: 'app.crash.rule.irlandacore-backdoor.fix',
		defaultMessage: 'Disable and remove {mod_name} immediately.',
	},
	version_1_21_0: {
		id: 'app.crash.rule.version-1-21-0.title',
		defaultMessage: 'This instance uses Minecraft 1.21 instead of 1.21.1',
	},
	version_1_21_0_fix: {
		id: 'app.crash.rule.version-1-21-0.fix',
		defaultMessage:
			'Most mods targeting 1.21 are built for 1.21.1 and crash on 1.21.0. Switch the instance to Minecraft 1.21.1.',
	},
	deleteConfig: {
		id: 'app.crash.delete-config',
		defaultMessage: 'Reset damaged config (keep backup)',
	},
	configDeleted: {
		id: 'app.crash.config-deleted',
		defaultMessage: 'Config backed up (.broken.bak) — it will regenerate on launch',
	},
	addIpv4Arg: {
		id: 'app.crash.add-ipv4-arg',
		defaultMessage: 'Add -Djava.net.preferIPv4Stack=true',
	},
	ipv4ArgAdded: {
		id: 'app.crash.ipv4-arg-added',
		defaultMessage: 'IPv4 JVM argument added',
	},
	fixFerriteCore: {
		id: 'app.crash.fix-ferritecore',
		defaultMessage: 'Enable populateNeighborTable',
	},
	ferriteCoreFixed: {
		id: 'app.crash.ferritecore-fixed',
		defaultMessage: 'FerriteCore config updated',
	},
	keepLatestDuplicate: {
		id: 'app.crash.keep-latest-duplicate',
		defaultMessage: 'Keep latest & disable older copies',
	},
	duplicatesCleaned: {
		id: 'app.crash.duplicates-cleaned',
		defaultMessage: 'Kept {file} and disabled older copies',
	},
	install_incomplete: {
		id: 'app.crash.rule.install-incomplete.title',
		defaultMessage: 'The game or its loader is not fully installed',
	},
	install_incomplete_fix: {
		id: 'app.crash.rule.install-incomplete.fix',
		defaultMessage:
			'The loader could not find Minecraft itself. Repair the instance so the launcher installs it again.',
	},
	jna_blocked: {
		id: 'app.crash.rule.jna-blocked.title',
		defaultMessage: 'A library could not unpack itself into the temporary folder',
	},
	jna_blocked_fix: {
		id: 'app.crash.rule.jna-blocked.fix',
		defaultMessage:
			'An antivirus, or a temporary folder without write permission, stops it. Add the launcher folder to the antivirus exclusions and check that the Windows TEMP folder is writable.',
	},
	kubejs_datapack: {
		id: 'app.crash.rule.kubejs-datapack.title',
		defaultMessage: 'A KubeJS script produced a broken datapack file ({file})',
	},
	kubejs_datapack_fix: {
		id: 'app.crash.rule.kubejs-datapack.fix',
		defaultMessage:
			'The file comes from a script in the kubejs folder. Fix or remove that script; a pack’s own scripts usually break after one of its mods is updated.',
	},
	gpu_driver_generic: {
		id: 'app.crash.rule.gpu-driver-generic.title',
		defaultMessage: 'The graphics driver crashed',
	},
	spark_profiler_crash: {
		id: 'app.crash.rule.spark-profiler-crash.title',
		defaultMessage: 'Spark’s profiler brought the process down',
	},
	spark_profiler_crash_fix: {
		id: 'app.crash.rule.spark-profiler-crash.fix',
		defaultMessage:
			'Its native profiler does not work on newer Java. Update Spark, or run this instance on Java 21.',
	},
	exit_not_responding: {
		id: 'app.crash.rule.exit-not-responding.title',
		defaultMessage: 'Windows closed the game because it stopped responding',
	},
	exit_not_responding_fix: {
		id: 'app.crash.rule.exit-not-responding.fix',
		defaultMessage:
			'Large packs freeze for a while when a world loads, and clicking the window then makes Windows offer to close it. Leave it alone while it loads. If it froze for good, it was most likely short of memory.',
	},
	exit_killed_by_system: {
		id: 'app.crash.rule.exit-killed-by-system.title',
		defaultMessage: 'The system ended the game to free memory',
	},
	exit_killed_by_system_fix: {
		id: 'app.crash.rule.exit-killed-by-system.fix',
		defaultMessage:
			'The computer ran out of memory as a whole. Give the game less, or close what else is running.',
	},
	exit_missing_system_library: {
		id: 'app.crash.rule.exit-missing-system-library.title',
		defaultMessage: 'Java could not load a system library ({code})',
	},
	exit_missing_system_library_fix: {
		id: 'app.crash.rule.exit-missing-system-library.fix',
		defaultMessage:
			'Install the latest Microsoft Visual C++ Redistributable (x64), then let the launcher reinstall Java for this instance.',
	},
	exit_stack_buffer_overrun: {
		id: 'app.crash.rule.exit-stack-buffer-overrun.title',
		defaultMessage: 'Something hooked into the game crashed it',
	},
	exit_stack_buffer_overrun_fix: {
		id: 'app.crash.rule.exit-stack-buffer-overrun.fix',
		defaultMessage:
			'Usually an overlay or recorder hooking the game — MSI Afterburner, RivaTuner, OBS, the Discord overlay — or the graphics driver. Turn overlays off and update the driver.',
	},
	exit_access_violation: {
		id: 'app.crash.rule.exit-access-violation.title',
		defaultMessage: 'Native code crashed the game without a report',
	},
	exit_access_violation_fix: {
		id: 'app.crash.rule.exit-access-violation.fix',
		defaultMessage:
			'Most often the graphics driver or an overlay. Update the driver, turn shaders and overlays off, and launch again.',
	},
	exit_stack_overflow: {
		id: 'app.crash.rule.exit-stack-overflow.title',
		defaultMessage: 'The game ran out of stack',
	},
	exit_stack_overflow_fix: {
		id: 'app.crash.rule.exit-stack-overflow.fix',
		defaultMessage:
			'Two mods calling each other endlessly, most of the time. Look at the mods changed since it last worked.',
	},
	duplicate_mod_files: {
		id: 'app.crash.rule.duplicate-mod-files.title',
		defaultMessage: '{mod_name} is installed more than once',
	},
	duplicate_mod_files_fix: {
		id: 'app.crash.rule.duplicate-mod-files.fix',
		defaultMessage: 'Keep one of these and remove the rest: {files}',
	},
	broken_mod_file: {
		id: 'app.crash.rule.broken-mod-file.title',
		defaultMessage: '{mod_file} is damaged',
	},
	broken_mod_file_fix: {
		id: 'app.crash.rule.broken-mod-file.fix',
		defaultMessage:
			'It is not a readable archive — a download that was cut off. Disable it and download it again.',
	},
	config_file_empty: {
		id: 'app.crash.rule.config-file-empty.title',
		defaultMessage: '{file} is empty',
	},
	config_file_empty_fix: {
		id: 'app.crash.rule.config-file-empty.fix',
		defaultMessage:
			'The game went down while saving it. Delete it and the mod will write it again with defaults.',
	},
	config_corrupted: {
		id: 'app.crash.rule.config-corrupted.title',
		defaultMessage: '{file} has invalid syntax and cannot be parsed',
	},
	config_corrupted_fix: {
		id: 'app.crash.rule.config-corrupted.fix',
		defaultMessage:
			'Reset this damaged config (a .broken.bak backup is kept) so the mod generates a clean default file.',
	},
	outdated_forge_1_20_1: {
		id: 'app.crash.rule.outdated-forge-1-20-1.title',
		defaultMessage: 'Forge/NeoForge {loader_version} on 1.20.1 is outdated',
	},
	outdated_forge_1_20_1_fix: {
		id: 'app.crash.rule.outdated-forge-1-20-1.fix',
		defaultMessage:
			'Many modern 1.20.1 mods require Forge 47.3.0 or newer. Update the loader version in instance settings.',
	},
	mods_changed_since_working: {
		id: 'app.crash.rule.mods-changed-since-working.title',
		defaultMessage: 'Mods changed since this instance last ran without crashing',
	},
	mods_changed_since_working_fix: {
		id: 'app.crash.rule.mods-changed-since-working.fix',
		defaultMessage:
			'Added: {added_count}, removed: {removed_count}. If nothing else here explains the crash, start with these — the list is in the lines below.',
	},
	intel_cpu_instability: {
		id: 'app.crash.rule.intel-cpu-instability.title',
		defaultMessage: 'This processor ({model}) is known to become unstable',
	},
	intel_cpu_instability_fix: {
		id: 'app.crash.rule.intel-cpu-instability.fix',
		defaultMessage:
			'Intel 13th and 14th generation desktop processors degrade and crash under load. Update the motherboard BIOS to one with Intel’s microcode fix; no change to mods helps if this is the cause.',
	},
	intel_cpu_instability_microcode: {
		id: 'app.crash.rule.intel-cpu-instability-microcode.title',
		defaultMessage: 'This processor ({model}) is running vulnerable microcode ({microcode})',
	},
	intel_cpu_instability_microcode_fix: {
		id: 'app.crash.rule.intel-cpu-instability-microcode.fix',
		defaultMessage:
			'Intel 13th and 14th generation CPUs need BIOS microcode 0x129 or newer to prevent voltage instability crashes. Update your motherboard BIOS; changing mods will not fix this.',
	},
})

/** Rules whose fix is a page of this launcher rather than a sentence. */
const ACTIONS: Record<string, 'settings' | 'folder'> = {
	out_of_memory_heap: 'settings',
	out_of_memory_metaspace: 'settings',
	out_of_memory_system: 'settings',
	heap_too_large_to_start: 'settings',
	java_too_old: 'settings',
	java_unsupported_class: 'settings',
	duplicate_mods: 'folder',
	corrupted_archive: 'folder',
	missing_native_library: 'folder',
	file_locked: 'folder',
	java_too_new: 'settings',
	integrated_gpu_in_use: 'settings',
	not_a_mod_file: 'folder',
	config_unreadable: 'folder',
	chunk_unreadable: 'folder',
	wrong_jdk_apple_silicon: 'settings',
	jvm_itself_failed: 'settings',
	server_config_broken: 'folder',
	config_truncated: 'folder',
	config_file_empty: 'folder',
	config_corrupted: 'folder',
	outdated_forge_1_20_1: 'settings',
	ferritecore_neighbor_table: 'folder',
	kubejs_datapack: 'folder',
	duplicate_mod_files: 'folder',
	broken_mod_file: 'folder',
	install_incomplete: 'folder',
	spark_profiler_crash: 'settings',
	mixin_java_version: 'settings',
	mixin_config_corrupted: 'folder',
	groovy_mod_loader_ipv6: 'settings',
	simple_clouds_shaders: 'folder',
}

/**
 * Rules whose `mod_file` is the one to switch off. A rule that only names a
 * mod in passing — the one a missing dependency belongs to, say — is not here.
 */
const DISABLE_RULES = new Set([
	'suspect_mod',
	'broken_mod_file',
	'fabric_missing_dependency',
	'fabric_wrong_dependency_version',
	'forge_missing_dependency',
	'neoforge_dependency_version',
	'mod_incompatible',
	'mixin_failed',
	'mixin_injection_failed',
	'connector_incompatible_fabric_mod',
	'create6_railways_mismatch',
	'rubidium_present',
	'geckolib_oculus_compat',
	'irlandacore_backdoor',
	'create6_addon_incompatible',
	'epicfight_addon_incompatible',
	'azurelib_addon_incompatible',
	'missing_class',
])

const CONFIG_DELETE_RULES = new Set([
	'config_file_empty',
	'config_corrupted',
	'server_config_broken',
	'config_unreadable',
	'config_truncated',
])

const disabled = ref(new Set<string>())
const deletedConfigs = ref(new Set<string>())
const memorySetTo = ref<number | null>(null)
const gpuSwitchedPath = ref<string | null>(null)
const ipv4ArgAdded = ref(false)
const ferriteCoreFixed = ref(false)
const duplicateKept = ref<Record<string, string>>({})
const busy = ref(false)

function gigabytes(mb: string | number | undefined): string {
	const value = Number(mb) / 1024
	return Number.isFinite(value)
		? new Intl.NumberFormat(locale.value, { maximumFractionDigits: 1 }).format(value)
		: '?'
}

function modToDisable(finding: CrashFinding): string | undefined {
	return DISABLE_RULES.has(finding.rule) ? finding.values.mod_file : undefined
}

function modLabel(finding: CrashFinding): string {
	return finding.values.mod_name ?? finding.values.mod_file ?? ''
}

async function disableMod(finding: CrashFinding) {
	const file = modToDisable(finding)
	if (!file || busy.value) return
	busy.value = true
	try {
		await toggle_disable_project(props.instanceId, file, false)
		disabled.value = new Set([...disabled.value, file])
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function giveMemory(finding: CrashFinding) {
	const maximum = Number(finding.values.recommended_mb)
	if (!Number.isFinite(maximum) || busy.value) return
	busy.value = true
	try {
		await edit(props.instanceId, { memory: { maximum } })
		memorySetTo.value = maximum
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function useDiscreteGpu(finding: CrashFinding) {
	const javaPath = finding.values.java_path
	if (!javaPath || busy.value) return
	busy.value = true
	try {
		await set_gpu_preference(javaPath, 'high_performance')
		gpuSwitchedPath.value = javaPath
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

function configToDelete(finding: CrashFinding): string | undefined {
	return CONFIG_DELETE_RULES.has(finding.rule) ? finding.values.file : undefined
}

async function deleteConfig(finding: CrashFinding) {
	const file = configToDelete(finding)
	if (!file || busy.value) return
	busy.value = true
	try {
		await deleteBrokenConfig(props.instanceId, file)
		deletedConfigs.value = new Set([...deletedConfigs.value, file])
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function applyIpv4Fix() {
	if (busy.value) return
	busy.value = true
	try {
		await addCrashJvmArg(props.instanceId, '-Djava.net.preferIPv4Stack=true')
		ipv4ArgAdded.value = true
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

async function applyFerriteCoreFix() {
	if (busy.value) return
	busy.value = true
	try {
		await fixFerriteCoreConfig(props.instanceId)
		ferriteCoreFixed.value = true
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

function duplicateFilesOf(finding: CrashFinding): string[] {
	if (finding.rule !== 'duplicate_mod_files' && finding.rule !== 'duplicate_mods') return []
	const raw = finding.values.files
	if (!raw) return []
	return raw
		.split(',')
		.map((f) => f.trim())
		.filter((f) => f.startsWith('mods/') && f.endsWith('.jar'))
}

async function cleanDuplicates(finding: CrashFinding) {
	const files = duplicateFilesOf(finding)
	if (files.length < 2 || busy.value) return
	busy.value = true
	try {
		const kept = await keepLatestDuplicate(props.instanceId, files)
		duplicateKept.value = { ...duplicateKept.value, [finding.values.files]: kept }
	} catch (error) {
		handleError(error as Error)
	} finally {
		busy.value = false
	}
}

/** A class file version is its Java version plus forty-four. */
function javaOf(classVersion: string | undefined): string {
	const version = Number(classVersion)
	return Number.isFinite(version) && version > 44 ? String(version - 44) : (classVersion ?? '?')
}

function values(finding: CrashFinding): Record<string, string> {
	const filled = { ...finding.values }

	if (finding.rule === 'java_too_old') {
		filled.needs = javaOf(finding.values.class_version)
		filled.has = javaOf(finding.values.runtime_version)
	}

	return filled
}

function messageFor(key: string, finding: CrashFinding): string | undefined {
	const message = (messages as Record<string, { id: string; defaultMessage: string }>)[key]
	if (!message) return undefined

	return formatMessage(message, values(finding))
}

/** The message key a finding reads under, where one rule has two readings. */
function keyOf(finding: CrashFinding): string {
	if (finding.rule === 'missing_class' && finding.values.owner_name) return 'missing_class_owner'
	if (finding.rule === 'missing_class' && finding.values.referencing_mods) {
		return 'missing_class_referencing'
	}
	if (
		(finding.rule === 'create6_addon_incompatible' ||
			finding.rule === 'epicfight_addon_incompatible' ||
			finding.rule === 'azurelib_addon_incompatible') &&
		finding.values.referencing_mods
	) {
		return `${finding.rule}_found`
	}
	if (finding.rule === 'java_too_old' && finding.values.owner_name) return 'java_too_old_mod'
	if (
		(finding.rule === 'mixin_failed' || finding.rule === 'mixin_injection_failed') &&
		finding.values.conflict_name &&
		finding.values.mod_name
	) {
		return 'mixin_failed_conflict'
	}
	if (finding.rule === 'java_module_error' && finding.values.mods) return 'java_module_error_mods'
	if (finding.rule === 'integrated_gpu_in_use' && finding.values.discrete_gpu) {
		return 'integrated_gpu_in_use_discrete'
	}
	if (finding.rule === 'out_of_memory_system' && finding.values.page_file_disabled === 'true') {
		return 'out_of_memory_system_pagefile'
	}
	if (finding.rule === 'intel_cpu_instability' && finding.values.microcode) {
		return 'intel_cpu_instability_microcode'
	}
	if (finding.rule === 'jvm_itself_failed' && finding.values.buggy_java_17 === 'true') {
		return 'jvm_itself_failed_java17'
	}
	return finding.rule
}

function titleOf(finding: CrashFinding): string {
	return messageFor(keyOf(finding), finding) ?? finding.evidence
}

function fixOf(finding: CrashFinding): string | undefined {
	if (finding.rule.startsWith('gpu_driver_')) return messageFor('gpu_driver_fix', finding)
	return messageFor(`${keyOf(finding)}_fix`, finding)
}

function memoryHintOf(finding: CrashFinding): string | undefined {
	if (!finding.values.recommended_mb) return undefined
	return formatMessage(messages.memoryHint, {
		current: gigabytes(finding.values.current_mb),
		mods: finding.values.mod_count,
		gb: gigabytes(finding.values.recommended_mb),
	})
}

/** Rules that only describe the crash, shown under the heading instead of as a finding. */
const HEADLINE_RULES = new Set(['crash_description'])

const headline = computed(() => props.findings.find((finding) => HEADLINE_RULES.has(finding.rule)))
const listed = computed(() => props.findings.filter((finding) => !HEADLINE_RULES.has(finding.rule)))
const primaryFinding = computed(() => listed.value[0] ?? null)
const primaryRepair = computed(() => {
	const finding = primaryFinding.value
	if (!finding) return null
	if (finding.values.recommended_mb && Number(finding.values.recommended_mb) > 0) {
		return {
			label: formatMessage(messages.setMemory, { gb: gigabytes(finding.values.recommended_mb) }),
			done:
				memorySetTo.value === null
					? null
					: formatMessage(messages.memorySet, { gb: gigabytes(memorySetTo.value) }),
			icon: MemoryStickIcon,
			apply: () => giveMemory(finding),
		}
	}
	const mod = modToDisable(finding)
	if (mod) {
		return {
			label: formatMessage(messages.disableMod, { mod: modLabel(finding) }),
			done: disabled.value.has(mod)
				? formatMessage(messages.modDisabled, { mod: modLabel(finding) })
				: null,
			icon: PowerOffIcon,
			apply: () => disableMod(finding),
		}
	}
	if (
		finding.rule === 'integrated_gpu_in_use' &&
		finding.values.java_path &&
		finding.values.discrete_gpu
	) {
		return {
			label: formatMessage(messages.useDiscreteGpu, { gpu: finding.values.discrete_gpu }),
			done:
				gpuSwitchedPath.value === finding.values.java_path
					? formatMessage(messages.discreteGpuSet)
					: null,
			icon: SettingsIcon,
			apply: () => useDiscreteGpu(finding),
		}
	}
	const config = configToDelete(finding)
	if (config) {
		return {
			label: formatMessage(messages.deleteConfig),
			done: deletedConfigs.value.has(config) ? formatMessage(messages.configDeleted) : null,
			icon: XIcon,
			apply: () => deleteConfig(finding),
		}
	}
	if (finding.rule === 'groovy_mod_loader_ipv6') {
		return {
			label: formatMessage(messages.addIpv4Arg),
			done: ipv4ArgAdded.value ? formatMessage(messages.ipv4ArgAdded) : null,
			icon: SettingsIcon,
			apply: applyIpv4Fix,
		}
	}
	if (finding.rule === 'ferritecore_neighbor_table') {
		return {
			label: formatMessage(messages.fixFerriteCore),
			done: ferriteCoreFixed.value ? formatMessage(messages.ferriteCoreFixed) : null,
			icon: SettingsIcon,
			apply: applyFerriteCoreFix,
		}
	}
	if (duplicateFilesOf(finding).length >= 2) {
		const kept = duplicateKept.value[finding.values.files]
		return {
			label: formatMessage(messages.keepLatestDuplicate),
			done: kept ? formatMessage(messages.duplicatesCleaned, { file: kept }) : null,
			icon: PowerOffIcon,
			apply: () => cleanDuplicates(finding),
		}
	}
	return null
})

const hasPrimaryRepair = computed(
	() => primaryRepair.value !== null && primaryRepair.value.done === null,
)
defineExpose({ hasPrimaryRepair })

const secondaryFindings = computed(() => listed.value.slice(1))
const isOpen = ref(true)
const showSecondary = ref(false)
const firstFindingPreview = computed(() =>
	primaryFinding.value ? titleOf(primaryFinding.value) : headline.value?.values.description,
)

const worst = computed<CrashSeverity>(() =>
	listed.value.some((finding) => finding.severity === 'critical')
		? 'critical'
		: listed.value.some((finding) => finding.severity === 'warning')
			? 'warning'
			: 'note',
)

const TONES: Record<CrashSeverity, { icon: string; badge: string; pill: string; border: string }> =
	{
		critical: {
			icon: 'text-red',
			badge: 'bg-highlight-red',
			pill: 'bg-highlight-red text-red',
			border: 'border-red/30',
		},
		warning: {
			icon: 'text-orange',
			badge: 'bg-highlight-orange',
			pill: 'bg-highlight-orange text-orange',
			border: 'border-orange/30',
		},
		note: {
			icon: 'text-blue',
			badge: 'bg-highlight-blue',
			pill: 'bg-highlight-blue text-blue',
			border: 'border-blue/30',
		},
	}

function severityLabel(severity: CrashSeverity): string {
	if (severity === 'critical') return formatMessage(messages.severityCritical)
	if (severity === 'warning') return formatMessage(messages.severityWarning)
	return formatMessage(messages.severityNote)
}

function keyOfFinding(finding: CrashFinding, index: number): string {
	return [finding.rule, finding.values.mod_file ?? finding.values.file ?? '', index].join(':')
}

const shownEvidence = ref<string | null>(null)
const copiedEvidenceKey = ref<string | null>(null)
let copiedResetTimer: ReturnType<typeof setTimeout> | null = null

function toggleEvidence(key: string) {
	shownEvidence.value = shownEvidence.value === key ? null : key
}

async function copyEvidence(key: string, text: string) {
	try {
		await navigator.clipboard.writeText(text)
		copiedEvidenceKey.value = key
		if (copiedResetTimer) clearTimeout(copiedResetTimer)
		copiedResetTimer = setTimeout(() => {
			if (copiedEvidenceKey.value === key) copiedEvidenceKey.value = null
		}, 1800)
	} catch (error) {
		handleError(error as Error)
	}
}

function runAction(finding: CrashFinding) {
	const action = ACTIONS[finding.rule]
	if (action === 'settings') {
		props.onOpenSettings?.(JAVA_SETTINGS_TAB)
	} else if (action === 'folder') {
		void showInstanceInFolder(props.instanceId).catch(handleError)
	}
}
</script>

<template>
	<Transition name="nm-rise" appear>
		<section
			v-if="listed.length || headline"
			class="flex shrink-0 flex-col"
			:class="[
				embedded ? 'gap-3' : 'overflow-hidden rounded-2xl border border-solid bg-surface-3',
				!embedded && (collapsible ? TONES[worst].border : 'border-surface-5'),
			]"
		>
			<header
				v-if="!embedded"
				class="flex items-center gap-3"
				:class="[
					collapsible
						? 'cursor-pointer select-none items-start px-4 py-3 transition-colors hover:bg-surface-4/60'
						: 'items-start p-4',
				]"
				@click="collapsible && (isOpen = !isOpen)"
			>
				<div
					class="grid shrink-0 place-items-center rounded-xl"
					:class="[collapsible ? 'size-8' : 'size-10', TONES[worst].badge]"
				>
					<IssuesIcon
						v-if="worst !== 'note'"
						:class="[collapsible ? 'size-4' : 'size-5', TONES[worst].icon]"
					/>
					<InfoIcon v-else :class="[collapsible ? 'size-4' : 'size-5', TONES[worst].icon]" />
				</div>
				<div class="flex min-w-0 flex-1 flex-col gap-0.5">
					<div
						class="flex min-w-0 items-center gap-x-2 gap-y-1"
						:class="{ 'flex-wrap': collapsible }"
					>
						<span
							v-if="collapsible"
							class="shrink-0 rounded-full px-2 py-0.5 text-[11px] font-semibold"
							:class="TONES[worst].pill"
						>
							{{ severityLabel(worst) }}
						</span>
						<span
							v-if="collapsible && primaryFinding?.source_name"
							class="min-w-0 max-w-full truncate font-mono text-xs text-secondary"
							:title="primaryFinding.source_name"
						>
							{{ primaryFinding.source_name }}
						</span>
						<h3
							class="m-0 min-w-0 font-semibold text-contrast"
							:class="
								collapsible
									? 'order-last basis-full break-words text-sm leading-snug'
									: 'truncate text-base'
							"
							:title="collapsible ? firstFindingPreview : undefined"
						>
							{{
								collapsible && firstFindingPreview
									? firstFindingPreview
									: worst === 'note'
										? formatMessage(messages.headerNote)
										: formatMessage(messages.headerCount, { count: listed.length })
							}}
						</h3>
						<span
							v-if="collapsible && secondaryFindings.length > 0"
							class="shrink-0 rounded-full bg-surface-4 px-2 py-0.5 text-xs font-medium text-secondary tabular-nums"
						>
							+{{ secondaryFindings.length }}
						</span>
					</div>
					<p
						v-if="headline && !collapsible"
						class="m-0 truncate text-sm text-secondary"
						:title="headline.values.description"
					>
						{{ formatMessage(messages.gameSaid, { description: headline.values.description }) }}
					</p>
				</div>
				<div class="flex shrink-0 items-center gap-1" @click.stop>
					<Button
						v-if="collapsible"
						type="quiet"
						size="sm"
						:aria-expanded="isOpen"
						@click="isOpen = !isOpen"
					>
						<span>{{ formatMessage(isOpen ? messages.hideDetails : messages.details) }}</span>
						<ChevronDownIcon
							class="size-4 transition-transform duration-150"
							:class="{ 'rotate-180': isOpen }"
						/>
					</Button>
					<IconButton
						v-if="!permanent"
						v-tooltip="formatMessage(messages.dismiss)"
						:label="formatMessage(messages.dismiss)"
						type="quiet"
						@click="emit('dismiss')"
					>
						<XIcon />
					</IconButton>
				</div>
			</header>

			<Collapsible :collapsed="collapsible && !isOpen">
				<div
					class="flex flex-col gap-3"
					:class="[
						collapsible
							? 'max-h-[min(34vh,16rem)] overflow-y-auto px-4 pb-3 sm:pl-[3.75rem]'
							: !embedded && 'border-0 border-t border-solid border-surface-5 p-3.5',
					]"
				>
					<p
						v-if="headline && (collapsible || embedded)"
						class="m-0 rounded-xl bg-surface-2.5 px-3 py-2 text-xs text-secondary"
						:class="{ 'order-last': collapsible && primaryFinding }"
						:title="headline.values.description"
					>
						{{ formatMessage(messages.gameSaid, { description: headline.values.description }) }}
					</p>

					<div
						v-if="primaryFinding"
						class="flex min-w-0 flex-col gap-2"
						:class="[
							!collapsible && 'rounded-xl border border-solid p-3.5',
							!collapsible && (embedded ? 'bg-surface-3' : 'bg-surface-2.5'),
							!collapsible && TONES[primaryFinding.severity].border,
						]"
					>
						<div v-if="!collapsible" class="flex flex-wrap items-center justify-between gap-2">
							<div class="flex items-center gap-2">
								<span
									class="rounded-full px-2 py-0.5 text-[11px] font-semibold"
									:class="TONES[primaryFinding.severity].pill"
								>
									{{ severityLabel(primaryFinding.severity) }}
								</span>
								<span class="text-xs font-medium text-secondary">
									{{ formatMessage(messages.primaryCause) }}
								</span>
							</div>
							<span
								class="max-w-[45%] truncate rounded-full bg-surface-4 px-2 py-0.5 font-mono text-[11px] text-secondary"
								:title="primaryFinding.source_name"
							>
								{{ primaryFinding.source_name }}
							</span>
						</div>

						<div v-if="!collapsible" class="text-[15px] font-semibold leading-snug text-contrast">
							{{ titleOf(primaryFinding) }}
						</div>

						<p v-if="fixOf(primaryFinding)" class="m-0 text-sm leading-relaxed text-secondary">
							{{ fixOf(primaryFinding) }}
						</p>
						<p
							v-if="memoryHintOf(primaryFinding)"
							class="m-0 text-sm leading-relaxed text-secondary"
						>
							{{ memoryHintOf(primaryFinding) }}
						</p>

						<div class="flex flex-wrap items-center justify-between gap-2 pt-1">
							<div class="flex flex-wrap items-center gap-2">
								<template v-if="primaryRepair">
									<span
										v-if="primaryRepair.done"
										role="status"
										class="flex items-center gap-1 text-sm text-brand"
									>
										<CheckIcon aria-hidden="true" />
										{{ primaryRepair.done }}
									</span>
									<Button
										v-else
										type="colored"
										color="brand"
										size="sm"
										:disabled="busy"
										@click="primaryRepair.apply()"
									>
										<component :is="primaryRepair.icon" aria-hidden="true" />
										{{ primaryRepair.label }}
									</Button>
								</template>
								<Button
									v-if="ACTIONS[primaryFinding.rule] === 'settings' && onOpenSettings"
									type="outlined"
									size="sm"
									@click="runAction(primaryFinding)"
								>
									<SettingsIcon aria-hidden="true" />
									{{ formatMessage(messages.openSettings) }}
								</Button>
								<Button
									v-if="ACTIONS[primaryFinding.rule] === 'folder'"
									type="outlined"
									size="sm"
									@click="runAction(primaryFinding)"
								>
									<FolderOpenIcon aria-hidden="true" />
									{{ formatMessage(messages.openFolder) }}
								</Button>
							</div>

							<Button
								type="quiet"
								size="sm"
								@click="toggleEvidence(keyOfFinding(primaryFinding, 0))"
							>
								<CodeIcon aria-hidden="true" />
								{{
									formatMessage(
										shownEvidence === keyOfFinding(primaryFinding, 0)
											? messages.hideEvidence
											: messages.showEvidence,
									)
								}}
							</Button>
						</div>

						<Collapsible :collapsed="shownEvidence !== keyOfFinding(primaryFinding, 0)">
							<div class="relative mt-1">
								<pre
									class="m-0 overflow-x-auto whitespace-pre rounded-xl border border-solid border-surface-5 bg-surface-2 p-3 pr-10 font-mono text-xs text-primary"
									>{{ primaryFinding.evidence }}</pre
								>
								<IconButton
									v-tooltip="
										formatMessage(
											copiedEvidenceKey === keyOfFinding(primaryFinding, 0)
												? messages.copiedLine
												: messages.copyLine,
										)
									"
									:label="formatMessage(messages.copyLine)"
									type="quiet"
									size="sm"
									class="!absolute right-1.5 top-1.5"
									@click="copyEvidence(keyOfFinding(primaryFinding, 0), primaryFinding.evidence)"
								>
									<CheckIcon
										v-if="copiedEvidenceKey === keyOfFinding(primaryFinding, 0)"
										class="size-3.5 text-brand"
									/>
									<ClipboardCopyIcon v-else class="size-3.5" />
								</IconButton>
							</div>
						</Collapsible>
					</div>

					<div v-if="secondaryFindings.length > 0" class="flex flex-col gap-2">
						<button
							type="button"
							class="flex w-fit cursor-pointer items-center gap-1.5 border-0 bg-transparent px-1 py-0.5 text-xs font-semibold text-secondary transition-colors hover:text-contrast"
							@click="showSecondary = !showSecondary"
						>
							<ChevronDownIcon
								class="size-3.5 transition-transform duration-150"
								:class="{ 'rotate-180': showSecondary }"
							/>
							{{ formatMessage(messages.otherCauses, { count: secondaryFindings.length }) }}
						</button>

						<Collapsible :collapsed="!showSecondary">
							<ol class="m-0 flex list-none flex-col gap-2 p-0">
								<li
									v-for="(finding, idx) in secondaryFindings"
									:key="keyOfFinding(finding, idx + 1)"
									class="flex flex-col gap-1.5 rounded-xl border border-solid border-surface-5 bg-surface-2.5 p-3"
								>
									<div class="flex items-center justify-between gap-2">
										<div class="flex min-w-0 items-center gap-2">
											<span
												class="shrink-0 rounded-full px-2 py-0.5 text-[11px] font-semibold"
												:class="TONES[finding.severity].pill"
											>
												{{ severityLabel(finding.severity) }}
											</span>
											<span class="min-w-0 truncate text-sm font-semibold text-contrast">
												{{ titleOf(finding) }}
											</span>
										</div>
										<span
											class="max-w-[35%] shrink-0 truncate rounded-full bg-surface-4 px-2 py-0.5 font-mono text-[11px] text-secondary"
											:title="finding.source_name"
										>
											{{ finding.source_name }}
										</span>
									</div>

									<p v-if="fixOf(finding)" class="m-0 text-xs leading-relaxed text-secondary">
										{{ fixOf(finding) }}
									</p>
									<p
										v-if="memoryHintOf(finding)"
										class="m-0 text-xs leading-relaxed text-secondary"
									>
										{{ memoryHintOf(finding) }}
									</p>

									<div class="flex flex-wrap items-center justify-between gap-2 pt-0.5">
										<div class="flex flex-wrap items-center gap-2">
											<Button
												v-if="dependencyProject(finding)"
												size="sm"
												:disabled="
													pendingDependency !== null ||
													requestedDependencies.has(dependencyProject(finding)!)
												"
												@click="installMissingDependency(dependencyProject(finding)!)"
											>
												{{ formatMessage(messages.installMissingDependency) }}
											</Button>
											<template v-if="finding.values.recommended_mb">
												<span v-if="memorySetTo" class="flex items-center gap-1 text-xs text-brand">
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.memorySet, { gb: gigabytes(memorySetTo) }) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="giveMemory(finding)"
												>
													<MemoryStickIcon aria-hidden="true" />
													{{
														formatMessage(messages.setMemory, {
															gb: gigabytes(finding.values.recommended_mb),
														})
													}}
												</Button>
											</template>
											<template v-if="modToDisable(finding)">
												<span
													v-if="disabled.has(modToDisable(finding)!)"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.modDisabled, { mod: modLabel(finding) }) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="disableMod(finding)"
												>
													<PowerOffIcon aria-hidden="true" />
													{{ formatMessage(messages.disableMod, { mod: modLabel(finding) }) }}
												</Button>
											</template>
											<template
												v-if="
													finding.rule === 'integrated_gpu_in_use' &&
													finding.values.java_path &&
													finding.values.discrete_gpu
												"
											>
												<span
													v-if="gpuSwitchedPath === finding.values.java_path"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.discreteGpuSet) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="useDiscreteGpu(finding)"
												>
													<SettingsIcon aria-hidden="true" />
													{{
														formatMessage(messages.useDiscreteGpu, {
															gpu: finding.values.discrete_gpu,
														})
													}}
												</Button>
											</template>
											<template v-if="configToDelete(finding)">
												<span
													v-if="deletedConfigs.has(configToDelete(finding)!)"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.configDeleted) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="deleteConfig(finding)"
												>
													<XIcon aria-hidden="true" />
													{{ formatMessage(messages.deleteConfig) }}
												</Button>
											</template>
											<template v-if="finding.rule === 'groovy_mod_loader_ipv6'">
												<span
													v-if="ipv4ArgAdded"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.ipv4ArgAdded) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="applyIpv4Fix()"
												>
													<SettingsIcon aria-hidden="true" />
													{{ formatMessage(messages.addIpv4Arg) }}
												</Button>
											</template>
											<template v-if="finding.rule === 'ferritecore_neighbor_table'">
												<span
													v-if="ferriteCoreFixed"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{ formatMessage(messages.ferriteCoreFixed) }}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="applyFerriteCoreFix()"
												>
													<SettingsIcon aria-hidden="true" />
													{{ formatMessage(messages.fixFerriteCore) }}
												</Button>
											</template>
											<template v-if="duplicateFilesOf(finding).length >= 2">
												<span
													v-if="duplicateKept[finding.values.files]"
													class="flex items-center gap-1 text-xs text-brand"
												>
													<CheckIcon aria-hidden="true" />
													{{
														formatMessage(messages.duplicatesCleaned, {
															file: duplicateKept[finding.values.files],
														})
													}}
												</span>
												<Button
													v-else
													type="outlined"
													size="sm"
													:disabled="busy"
													@click="cleanDuplicates(finding)"
												>
													<PowerOffIcon aria-hidden="true" />
													{{ formatMessage(messages.keepLatestDuplicate) }}
												</Button>
											</template>
											<Button
												v-if="ACTIONS[finding.rule] === 'settings' && onOpenSettings"
												type="outlined"
												size="sm"
												@click="runAction(finding)"
											>
												<SettingsIcon aria-hidden="true" />
												{{ formatMessage(messages.openSettings) }}
											</Button>
											<Button
												v-if="ACTIONS[finding.rule] === 'folder'"
												type="outlined"
												size="sm"
												@click="runAction(finding)"
											>
												<FolderOpenIcon aria-hidden="true" />
												{{ formatMessage(messages.openFolder) }}
											</Button>
										</div>

										<Button
											type="quiet"
											size="sm"
											@click="toggleEvidence(keyOfFinding(finding, idx + 1))"
										>
											<CodeIcon aria-hidden="true" />
											{{
												formatMessage(
													shownEvidence === keyOfFinding(finding, idx + 1)
														? messages.hideEvidence
														: messages.showEvidence,
												)
											}}
										</Button>
									</div>

									<Collapsible :collapsed="shownEvidence !== keyOfFinding(finding, idx + 1)">
										<div class="relative mt-1">
											<pre
												class="m-0 overflow-x-auto whitespace-pre rounded-xl border border-solid border-surface-5 bg-surface-2 p-2.5 pr-10 font-mono text-xs text-primary"
												>{{ finding.evidence }}</pre
											>
											<IconButton
												v-tooltip="
													formatMessage(
														copiedEvidenceKey === keyOfFinding(finding, idx + 1)
															? messages.copiedLine
															: messages.copyLine,
													)
												"
												:label="formatMessage(messages.copyLine)"
												type="quiet"
												size="sm"
												class="!absolute right-1.5 top-1.5"
												@click="copyEvidence(keyOfFinding(finding, idx + 1), finding.evidence)"
											>
												<CheckIcon
													v-if="copiedEvidenceKey === keyOfFinding(finding, idx + 1)"
													class="size-3.5 text-brand"
												/>
												<ClipboardCopyIcon v-else class="size-3.5" />
											</IconButton>
										</div>
									</Collapsible>
								</li>
							</ol>
						</Collapsible>
					</div>
				</div>
			</Collapsible>
		</section>
	</Transition>
</template>
