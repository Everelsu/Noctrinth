//! Reads what the game left behind after a bad run and says what went wrong.
//!
//! A crash leaves three kinds of trace: the game's own crash report, the log it
//! was writing at the time, and — when the JVM itself died rather than the game
//! — an `hs_err_pid*.log` beside them. Between them the cause is almost always
//! written down plainly, a few hundred lines from the end, in words that mean
//! nothing to the person reading them.
//!
//! This finds the lines that matter and names the cause. Nothing here writes
//! prose: a rule reports its own id and whatever it captured, and the words a
//! player reads live in the interface with the rest of the translations. That
//! is also what keeps this honest about what it knows — a rule either matched
//! or it did not.
//!
//! Everything is local. The launcher already sends a log to mclo.gs when asked,
//! which is the better answer for anything unusual; this is the answer for the
//! usual, and it works with no connection at all.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::State;
use crate::api::crash_culprits::{self, ModIndex};
use crate::state::{MemorySettings, ModLoader};
use crate::util::io::{self, IOError};

/// How much of a log is worth reading.
///
/// The cause of a crash is written at the end, and a log that has been running
/// for hours can be tens of megabytes of chat and chunk noise before it.
const LOG_TAIL_BYTES: u64 = 512 * 1024;

/// How much of a JVM error file is worth reading, from the top.
///
/// Everything that says why it died — the signal, the problematic frame, the
/// failing library — is in the header. What follows is the state of every
/// thread in the process.
const JVM_ERROR_HEAD_BYTES: u64 = 96 * 1024;

/// How many findings are worth showing at once.
const MAX_FINDINGS: usize = 10;

/// How many mods a crash is allowed to blame at once. Past two, a list of
/// names stops being a lead and starts being the mod list.
const MAX_SUSPECTS: usize = 2;

/// Written into the launcher's log of a run when the player stopped it, so a
/// run that was ended on purpose is not read as one that crashed.
pub const STOPPED_FROM_LAUNCHER: &str = "# Stopped from the launcher";

/// The line the launcher ends its log of every run with.
static EXIT_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^# Process exited with status: (?P<status>.+?)\s*$")
        .expect("exit line pattern is valid")
});

static GAME_STOPPING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\[\d{2}:\d{2}:\d{2}\] \[Render thread(?:/INFO\]|\] \[net\.minecraft\.client\.Minecraft/INFO\]): Stopping![ \t]*\r?$")
        .expect("shutdown line pattern is valid")
});

const RUN_HEADER: &str = "# Minecraft launcher log started at ";
const PID_HEADER: &str = "# Process PID: ";

static FATAL_LOG_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?mx)
        ^ (?:
            ----\ Minecraft\ Crash\ Report\ ----
            | \#\ A\ fatal\ error\ has\ been\ detected\ by\ the\ Java\ Runtime\ Environment
            | Exception\ in\ thread\ "(?:main|Render\ thread)"
            | (?:Error:\ )?Could\ not\ create\ the\ Java\ Virtual\ Machine\.
            | net\.fabricmc\.loader\.impl\.FormattedException:\ Some\ of\ your\ mods\ are\ incompatible
            | \[\d{2}:\d{2}:\d{2}\]\ \[[^\r\n]+?\]:\x20
                (?:Incompatible\ mods\ found!|Failed\ to\ start\ Minecraft|Reported\ exception\ thrown!)
        )
        "#,
    )
    .expect("fatal log line pattern is valid")
});

/// How far from the log a crash report may have been written and still be about
/// the same run.
///
/// Crash reports pile up in a folder and are never cleared, so the newest one
/// can be from a week ago while the game has run fine since. The game writes it
/// as it goes down, moments after the last line of the log; anything older than
/// this is somebody else's crash and saying otherwise would be worse than
/// saying nothing.
const SAME_RUN_SECONDS: u64 = 5 * 60;

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum CrashSeverity {
    /// Worth knowing, not the cause on its own.
    Note,
    /// Likely to be the cause, or to have made it worse.
    Warning,
    /// This is why the game is not running.
    Critical,
}

#[derive(
    Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum CrashSourceKind {
    /// `crash-reports/crash-*.txt`, written by the game itself.
    CrashReport,
    /// `logs/latest.log`, or whichever log was asked about.
    Log,
    /// `hs_err_pid*.log`, written by the JVM when it died.
    JvmError,
    /// `logs/launcher_log.txt`: everything the game printed during the run,
    /// written by the launcher, which also records how the process ended.
    LauncherLog,
    /// Windows Application Event Log entries recorded for the crashed JVM.
    WinEvent,
}

/// One thing that was recognised, and where.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashFinding {
    /// Which rule matched. The interface has the words for it.
    pub rule: String,
    pub severity: CrashSeverity,
    pub source: CrashSourceKind,
    /// The file it was found in, by name.
    pub source_name: String,
    /// The line that matched, so the reader can see it for themselves.
    pub evidence: String,
    /// What the rule pulled out of that line, to fill in its text.
    pub values: BTreeMap<String, String>,
}

/// A file that was read, and how recently the game wrote it.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashSourceFile {
    pub kind: CrashSourceKind,
    pub name: String,
    /// Seconds since the epoch, or 0 when the filesystem would not say.
    pub modified: u64,
}

/// How the last run of the game ended.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CrashExit {
    /// As the operating system reported it: `exit code: 0xcfffffff`.
    pub status: String,
    pub success: bool,
    /// The player stopped it from the launcher.
    pub stopped: bool,
    /// Minecraft began its normal shutdown without evidence of a crash.
    #[serde(default)]
    pub graceful_shutdown: bool,
}

impl CrashExit {
    /// A run that ended on its own, and not well.
    pub fn crashed(&self) -> bool {
        !self.success && !self.stopped && !self.graceful_shutdown
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct CrashDiagnosis {
    pub findings: Vec<CrashFinding>,
    pub sources: Vec<CrashSourceFile>,
    /// Absent when the launcher has no record of the run ending.
    pub exit: Option<CrashExit>,
    #[serde(default)]
    pub confirmed_crash: bool,
}

impl CrashDiagnosis {
    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }
}

/// One thing worth recognising.
struct Rule {
    id: &'static str,
    severity: CrashSeverity,
    /// The line that gives the rule away. Named captures are handed to the
    /// interface as the values its text is filled in with.
    pattern: &'static str,
    /// A second thing that has to be somewhere in the same file, when one line
    /// on its own would be too easy to mistake.
    also: Option<&'static str>,
    /// Something that, if it is in the same file, means this rule is wrong.
    ///
    /// A log records what is installed as readily as what went wrong, so a rule
    /// looking for a name finds it in the mod list of every run that was fine.
    /// This is how a rule says what it is not about — and a wrong finding costs
    /// more than a missing one, because somebody acts on it.
    unless: Option<&'static str>,
    /// Kinds of file this rule speaks about; empty means all of them.
    kinds: &'static [CrashSourceKind],
}

/// Rules about an exception, which a log is full of whether or not it is the
/// one the game died of: a mod checking whether another is installed throws a
/// `ClassNotFoundException` it expects, and prints it. These read only the
/// crash itself — see `crash_culprits::crash_excerpt`.
const EXCERPT_ONLY: &[&str] = &["missing_class", "mod_for_other_version"];

/// Rules that must only match the `# Problematic frame:` line of an `hs_err`
/// report, never the `Dynamic libraries:` list or unrelated thread stacks.
const HS_ERR_PROBLEMATIC_FRAME_ONLY: &[&str] = &[
    "gpu_driver_amd",
    "gpu_driver_nvidia",
    "gpu_driver_intel",
    "gpu_driver_generic",
    "native_allocator",
    "native_audio",
    "native_window_linux",
    "native_shader_macos",
    "wrong_jdk_apple_silicon",
    "jvm_itself_failed",
    "jvm_problematic_frame",
    "spark_profiler_crash",
];

/// Rules that should pick the last match in a log rather than the first, so
/// earlier recovered errors do not overshadow the fatal one.
const LAST_MATCH: &[&str] = &[
    "mixin_failed",
    "mixin_injection_failed",
    "mixin_invalid_injection",
    "mixin_java_version",
    "java_module_error",
];

const IGNORE_NON_ERROR_ENTRIES: &[&str] = &[
    "mixin_failed",
    "mixin_injection_failed",
    "mixin_invalid_injection",
    "mixin_java_version",
    "mixin_config_corrupted",
    "out_of_memory_heap",
    "out_of_memory_metaspace",
    "corrupted_archive",
    "config_unreadable",
    "config_truncated",
    "server_config_broken",
    "duplicate_mods",
    "file_locked",
    "kubejs_datapack",
    "missing_indium",
    "oculus_without_embeddium",
    "feature_order_cycle",
    "resource_location_invalid",
    "ferritecore_neighbor_table",
    "jna_blocked",
    "too_many_block_ids",
    "groovy_mod_loader_ipv6",
    "mcda_mcdw_vs_clumps",
    "medieval_origins_vs_forge_origins",
];

/// The rules, in the order their findings are shown when they tie on severity.
static RULES: &[Rule] = &[
    // What the game itself said, which is a headline rather than a diagnosis.
    Rule {
        id: "crash_description",
        severity: CrashSeverity::Note,
        pattern: r"(?m)^Description: (?P<description>.+)$",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::CrashReport],
    },
    // Forge and NeoForge work some of this out themselves and say so.
    Rule {
        id: "loader_suggestion",
        severity: CrashSeverity::Warning,
        pattern: r"(?m)^\s*A potential solution has been determined[:,]?\s*(?P<suggestion>.*)$",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "suspected_mods",
        severity: CrashSeverity::Warning,
        pattern: r"(?m)^\s*Suspected Mods?: (?P<mods>.+)$",
        also: None,
        unless: None,
        kinds: &[],
    },
    // Memory.
    Rule {
        id: "out_of_memory_heap",
        severity: CrashSeverity::Critical,
        pattern: r"java\.lang\.OutOfMemoryError: Java heap space",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "out_of_memory_metaspace",
        severity: CrashSeverity::Critical,
        pattern: r"java\.lang\.OutOfMemoryError: (?:Metaspace|Compressed class space)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "out_of_memory_system",
        severity: CrashSeverity::Critical,
        pattern: r"(?:There is insufficient memory for the Java Runtime Environment|Native memory allocation \(\w+\) failed|Failed to reserve shared memory)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "heap_too_large_to_start",
        severity: CrashSeverity::Critical,
        pattern: r"Could not reserve enough space for (?P<size>[\w ]+) object heap",
        also: None,
        unless: None,
        kinds: &[],
    },
    // Java itself.
    Rule {
        id: "java_too_old",
        severity: CrashSeverity::Critical,
        pattern: r"(?:UnsupportedClassVersionError: (?P<symbol>[\w./$]+) has been compiled by a more recent version of the Java Runtime \()?class file version (?P<class_version>\d+)(?:\.\d+)?\), this version of the Java Runtime only recognizes class file versions up to (?P<runtime_version>\d+)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "java_unsupported_class",
        severity: CrashSeverity::Critical,
        pattern: r"java\.lang\.UnsupportedClassVersionError: (?P<class_name>[\w./$]+)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "sandbox_forge_bootstrap",
        severity: CrashSeverity::Critical,
        pattern: r"UnionFileSystem\$NoSuchFileException: /META-INF/versions",
        also: Some(r"(?s)/sandbox-yggdrasil/.*?BootstrapLauncher"),
        unless: None,
        kinds: &[],
    },
    // Mods that are missing, doubled, or built for something else.
    Rule {
        id: "fabric_missing_dependency",
        severity: CrashSeverity::Critical,
        pattern: r"(?m)^\s*-\s*Mod '(?P<mod_name>[^']+)' \((?P<mod_id>[^)]+)\)[^\n]*? requires [^\n]*? of (?:mod )?'?(?P<dependency>[\w\-.]+)'?, which is missing",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "fabric_wrong_dependency_version",
        severity: CrashSeverity::Critical,
        pattern: r"(?m)^\s*-\s*Mod '(?P<mod_name>[^']+)' \((?P<mod_id>[^)]+)\)[^\n]*? requires (?P<requirement>[^\n]+?) of (?:mod )?'?(?P<dependency>[\w\-.]+)'?, but only the wrong version",
        also: None,
        unless: None,
        kinds: &[],
    },
    // The game's own libraries missing from the loader's point of view: the
    // install is incomplete, not a mod.
    Rule {
        id: "install_incomplete",
        severity: CrashSeverity::Critical,
        pattern: r"Mod ID: '(?:minecraft|neoforge|forge)', Requested by: [^\n]*?Actual version: '\[MISSING\]'",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "forge_missing_dependency",
        severity: CrashSeverity::Critical,
        pattern: r"Mod ID: '(?P<dependency>[^'\r\n]+)', Requested by: '(?P<mod_id>[^'\r\n]+)'[^\r\n]*?Actual version: '\[MISSING\]'",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "duplicate_mods",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?:Found duplicate mods:|EarlyLoadingException: Duplicate mods found|Duplicate mods? found[:!]?\s*(?P<mods>[^\n]*))",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mod_for_other_version",
        severity: CrashSeverity::Warning,
        pattern: r"java\.lang\.(?:NoSuchMethodError|NoClassDefFoundError|NoSuchFieldError): [^\n]*?(?P<symbol>net[/.]minecraft[\w./$;()\[\]<>]*)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mixin_failed",
        severity: CrashSeverity::Critical,
        pattern: r"Mixin (?:apply|prepare|transformation) (?:for|of)?\s*[^\n]*?(?P<config>[\w\-.]+\.mixins?\.json)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "neoforge_dependency_version",
        severity: CrashSeverity::Critical,
        pattern: r"Mod ID: '(?P<dependency>[^'\r\n]+)', Requested by: '(?P<mod_id>[^'\r\n]+)', Expected range: '(?P<expected>[^'\r\n]+)', Actual version: '(?P<actual>[^\['\r\n][^'\r\n]*)'",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mod_incompatible",
        severity: CrashSeverity::Critical,
        pattern: r"(?m)^\s*-\s*Mod '(?P<mod_name>[^']+)' \((?P<mod_id>[^)]+)\)[^\n]*? is incompatible with [^\n]*?'?(?P<conflict>[\w\-.]+)'?",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "not_a_mod_file",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<file>[\w\-. ]+\.jar)[^\n]{0,40}?is not a valid (?:mod|jar) file",
        also: None,
        unless: None,
        kinds: &[],
    },
    // Mixins, which is what most mod conflicts actually look like.
    Rule {
        id: "mixin_java_version",
        severity: CrashSeverity::Critical,
        pattern: r"The requested compatibility level (?P<level>JAVA_\d+) could not be set\. Level is not supported by the active JRE",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mixin_config_corrupted",
        severity: CrashSeverity::Critical,
        pattern: r"The specified resource '(?P<config>[^']+)' was invalid or could not be read",
        also: Some(r"Error initialising mixin config"),
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mixin_injection_failed",
        severity: CrashSeverity::Critical,
        pattern: r"Critical injection failure: [^\n]*?(?P<config>[\w\-.]+\.mixins?\.json)[^\n]*?(?:->|::)?\s*(?P<mixin>[\w$]+)?",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mixin_invalid_injection",
        severity: CrashSeverity::Critical,
        pattern: r"org\.spongepowered\.asm\.mixin\.[\w.]*?(?P<exception>InvalidInjectionException|InjectionError|MixinApplyError|MixinTransformerError)",
        also: None,
        unless: None,
        kinds: &[],
    },
    // Java that is too new, which reads nothing like Java that is too old.
    Rule {
        id: "java_too_new",
        severity: CrashSeverity::Critical,
        pattern: r"Unsupported class file major version (?P<major>\d+)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "missing_main_class",
        severity: CrashSeverity::Critical,
        pattern: r"Could not find or load main class (?P<class_name>[\w./$]+)",
        also: None,
        unless: None,
        kinds: &[],
    },
    // Graphics, from the line the game writes about what it is drawing on.
    Rule {
        id: "software_renderer",
        severity: CrashSeverity::Critical,
        pattern: r"(?:Renderer: '(?P<renderer>[^']*(?:Microsoft Basic Render|llvmpipe|GDI Generic|SwiftShader)[^']*)'|GL info: (?P<renderer_gl>[^\r\n']*(?:Microsoft Basic Render|llvmpipe|GDI Generic|SwiftShader)[^\r\n']*?) GL version)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "integrated_gpu_in_use",
        severity: CrashSeverity::Note,
        pattern: r"(?:Renderer: '(?P<renderer>[^']*(?:Intel\(R\) (?:UHD|HD|Iris) Graphics|AMD Radeon\(TM\) Graphics)[^']*)'|GL info: (?P<renderer_gl>[^\r\n']*(?:Intel\(R\) (?:UHD|HD|Iris) Graphics|AMD Radeon\(TM\) Graphics)[^\r\n']*?) GL version)",
        also: None,
        unless: None,
        kinds: &[],
    },
    // The world, which is the other thing a player can lose.
    Rule {
        id: "datapack_blocked_world",
        severity: CrashSeverity::Critical,
        pattern: r"Errors in currently selected datapacks prevented the world from loading",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "chunk_unreadable",
        severity: CrashSeverity::Warning,
        pattern: r"(?i)Chunk file at \[?(?P<chunk>-?\d+,\s*-?\d+)\]? is (?P<problem>missing|in the wrong location)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "config_unreadable",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?:Failed to load config|Error parsing config|ConfigLoadingException)[^\n]{0,80}?(?P<file>[\w\-./]+\.(?:toml|json5?|cfg|properties))",
        also: None,
        unless: None,
        kinds: &[],
    },
    // A resource name the game will not accept, which on a Windows install is
    // almost always the player's own folder name.
    Rule {
        id: "resource_location_invalid",
        severity: CrashSeverity::Critical,
        pattern: r"(?:Caused by: net\.minecraft\.ResourceLocationException: (?P<problem>Non \[[^\]]+\] character in path of location: (?P<value>[^\n]+))|ResourceLocationException: (?P<problem_alt>Non \[[^\]]+\] character[^\n]*))",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "language_provider_mismatch",
        severity: CrashSeverity::Critical,
        pattern: r"(?:Mod File [^\r\n]+ )?(?:needs|requires) language provider (?P<provider>[\w]+):(?P<wanted>[\d.,\[\])(]+)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "java_module_error",
        severity: CrashSeverity::Critical,
        pattern: r"java\.lang\.module\.(?P<exception>FindException|ResolutionException|InvalidModuleDescriptorException)(?:: (?P<detail>[^\n]+))?",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "oculus_without_embeddium",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?:\boculus\b[^\n]{0,60}?\brequires\b[^\n]{0,40}?\b(?:embeddium|rubidium)\b|Error loading class: net/caffeinemc/mods/sodium/api/memory/MemoryIntrinsics|NoClassDefFoundError: net/caffeinemc/mods/sodium/api/vertex/buffer/VertexBufferWriter)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "missing_indium",
        severity: CrashSeverity::Critical,
        pattern: r#"(?i)(?:requires[^\n]{0,40}?indium|Indium is required|No fabric renderer found|RendererAccess\.getRenderer\(\)" is null|fabric-renderer-api-v1[^\n]{0,60}?(?:missing|not (?:found|installed)))"#,
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "too_many_block_ids",
        severity: CrashSeverity::Critical,
        pattern: r"(?:Invalid id (?P<id>\d{4,}) - maximum id range exceeded|maximum (?:block|item) id range exceeded)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "groovy_mod_loader_ipv6",
        severity: CrashSeverity::Critical,
        pattern: r"at (?:org\.groovymc|com\.matyrobbrt)\.gml\.mappings\.(?:MappingsProvider\.(?:downloadFile|loadLayeredMappings)|MappingMetaClassCreationHandle\.applyCreationHandle)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "watermedia_vlc_missing",
        severity: CrashSeverity::Critical,
        pattern: r"doesn't contains VLC binaries for your OS and ARCH",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "simple_clouds_shaders",
        severity: CrashSeverity::Critical,
        pattern: r"Simple Clouds does not currently support shaders with Distant Horizons",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "mcda_mcdw_vs_clumps",
        severity: CrashSeverity::Critical,
        pattern: r"Caused by: java\.lang\.ClassNotFoundException: com\.blamejared\.clumps\.api\.",
        also: Some(
            r"Could not execute entrypoint stage 'main' due to errors, provided by 'mcd",
        ),
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "medieval_origins_vs_forge_origins",
        severity: CrashSeverity::Critical,
        pattern: r"Caused by: java\.lang\.ClassCastException: class net\.minecraft\.world\.item\.ItemStack cannot be cast to class io\.github\.apace100\.apoli\.access\.EntityLinkedItemStack",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "server_thread_stuck",
        severity: CrashSeverity::Critical,
        pattern: r"(?:A single server tick (?:took|has taken) (?P<seconds>[\d.]+) seconds|Considering it to be crashed, server will forcibly shutdown|watchdog[^\n]{0,40}?(?:deadlock|stuck))",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "feature_order_cycle",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?:Feature order cycle found|Cycle while building feature order|A feature cycle was found)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "optifine_present",
        severity: CrashSeverity::Warning,
        pattern: r"(?P<frame>(?:at\s+(?:net\.)?optifine\.|OptiFine_1\.\d+)[\w.$]*)",
        also: Some(r"(?i)(?:exception|error|crash)"),
        unless: Some(
            r"(?:ClassNotFoundException|NoClassDefFoundError):[^\n]*optifine",
        ),
        kinds: &[],
    },
    Rule {
        id: "connector_fabric_mod",
        severity: CrashSeverity::Warning,
        // Sinytra Connector failing, rather than Sinytra Connector existing.
        // The old rule looked for its name next to Sodium's or Iris's, and a
        // log names every mod that loaded — so it fired on runs where nothing
        // was wrong and told people to replace mods that were working. What it
        // looks for now is Connector saying it could not carry something.
        pattern: r"(?i)(?:dev\.su5ed\.sinytra|org\.sinytra)[\w.]*?(?P<exception>\w*(?:Exception|Error))|Connector (?:failed to|could not) [^\n]+",
        also: None,
        // The official NeoForge builds do not go through Connector at all. A
        // pack can carry both — Connector for something else entirely — and
        // blaming it for a crash it had no part in is the mistake this rule was
        // making before.
        unless: Some(
            r"(?i)(?:sodium|iris)[\w\-]*?neoforge|neoforge[\w\-]*?(?:sodium|iris)",
        ),
        kinds: &[],
    },
    // The files under the game.
    Rule {
        id: "corrupted_archive",
        severity: CrashSeverity::Critical,
        pattern: r"(?:java\.util\.zip\.ZipException|Invalid CEN header|zip END header not found|zip file is empty|error in opening zip file|Failed to create secure jar for|UnionFileSystem\$UncheckedIOException)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "disk_full",
        severity: CrashSeverity::Critical,
        pattern: r"(?:No space left on device|There is not enough space on the disk|ENOSPC)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "file_locked",
        severity: CrashSeverity::Warning,
        pattern: r"(?:FileSystemException: (?P<file>[^\n]+?): )?The process cannot access the file because it is being used by another process",
        also: None,
        unless: None,
        kinds: &[],
    },
    // The machine the game is drawn on.
    Rule {
        id: "gpu_driver_amd",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<library>ati[a-z0-9]*\.dll|amdvlk[a-z0-9]*\.dll|amdxx[a-z0-9]*\.dll)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "gpu_driver_nvidia",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<library>nvoglv(?:32|64)\.dll|nvd3dum\.dll)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "gpu_driver_intel",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<library>ig[a-z0-9]*icd(?:32|64)\.dll|igd[a-z0-9]*\.dll)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "opengl_unsupported",
        severity: CrashSeverity::Critical,
        pattern: r"(?:GLFW error 6554[0-9]|WGL: The driver does not appear to support OpenGL|Pixel format not accelerated|Failed to create window|requires OpenGL 3\.2|OpenGL 3\.2[^\n]{0,40}?not supported|GL_ARB_framebuffer_object[^\n]{0,40}?not supported)",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "missing_native_library",
        severity: CrashSeverity::Critical,
        pattern: r"(?:java\.lang\.UnsatisfiedLinkError|no lwjgl(?:64)? in java\.library\.path|Failed to locate library)",
        also: None,
        unless: None,
        kinds: &[],
    },
    // The JVM died rather than the game, and said where.
    // Native frames that name their own cause, which the generic frame rule
    // below would only quote.
    Rule {
        id: "native_allocator",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<library>jemalloc[\w.]*\.(?:dll|so|dylib))",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "native_audio",
        severity: CrashSeverity::Critical,
        pattern: r"(?i)(?P<library>(?:soft_)?oal[\w.]*\.dll|libopenal[\w.]*\.so|OpenAL[\w.]*\.dylib)|alc?[A-Z]\w*Cleanup",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "native_window_linux",
        severity: CrashSeverity::Critical,
        pattern: r"(?P<library>libglfw[\w.]*\.so|libX11[\w.]*\.so|libGLX[\w.]*\.so)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "native_shader_macos",
        severity: CrashSeverity::Critical,
        pattern: r"(?P<library>libGLProgrammability\.dylib)[^\r\n]*glpLLVMGetFunctionGlobalVariableUse",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "wrong_jdk_apple_silicon",
        severity: CrashSeverity::Critical,
        pattern: r"~StubRoutines::SafeFetch32",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "jvm_itself_failed",
        severity: CrashSeverity::Warning,
        pattern: r"(?m)^#\s*[CJV]\s+\[?(?P<library>jvm\.dll|libjvm\.so)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "jvm_problematic_frame",
        severity: CrashSeverity::Warning,
        pattern: r"(?m)^#\s*(?:C|J|V|j)\s+(?P<frame>.+)$",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "jvm_signal",
        severity: CrashSeverity::Note,
        pattern: r"(?m)^#\s*(?P<signal>(?:EXCEPTION_|SIG)[A-Z_]+) \(0x[0-9a-fA-F]+\)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    // A class that is not where a mod expected it. The Minecraft case is the
    // rule above; this is the one where the class belongs to another mod — an
    // addon built for a different Create, say — or to a mod that is not
    // installed at all. Which of the two it is, the jar index settles.
    Rule {
        id: "missing_class",
        severity: CrashSeverity::Critical,
        pattern: r"(?:java\.lang\.|throwables\.)(?P<exception>NoClassDefFoundError|ClassNotFoundException|NoSuchMethodError|NoSuchFieldError|ClassMetadataNotFoundException): [^\n]*?(?P<symbol>[a-z][\w$]*(?:[./][\w$]+){2,})",
        also: None,
        // Java's own messages for a class that failed to initialise say
        // nothing about which mod is missing; the JNA rule below owns that one.
        unless: Some(r"Could not initialize class com\.sun\.jna\."),
        kinds: &[],
    },
    // A server config lives in the world's own folder, not in `config/`, and
    // a game that went down while saving leaves it empty.
    Rule {
        id: "server_config_broken",
        severity: CrashSeverity::Critical,
        pattern: r"Failed loading config file (?P<file>[^\s]+) of type SERVER for modid (?P<mod_id>[\w\-]+)",
        also: Some(
            r"com\.electronwill\.nightconfig\.core\.io\.ParsingException",
        ),
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "config_truncated",
        severity: CrashSeverity::Critical,
        pattern: r"(?:ParsingException: Not enough data available|Failed loading config file (?P<file>[^\s]+))",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "ferritecore_neighbor_table",
        severity: CrashSeverity::Critical,
        pattern: r"UnsupportedOperationException: [^\n]{0,400}FerriteCore config",
        also: None,
        unless: None,
        kinds: &[],
    },
    // JNA unpacks a native library into the temporary folder on first use; an
    // antivirus or a locked-down temporary folder stops it.
    Rule {
        id: "jna_blocked",
        severity: CrashSeverity::Critical,
        pattern: r"NoClassDefFoundError: Could not initialize class com\.sun\.jna\.",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "kubejs_datapack",
        severity: CrashSeverity::Critical,
        pattern: r"Failed to parse (?P<file>[^\s]+) from pack KubeJS Resource Pack",
        also: None,
        unless: None,
        kinds: &[],
    },
    Rule {
        id: "gpu_driver_generic",
        severity: CrashSeverity::Critical,
        pattern: r"(?m)(?:nglMultiDrawElementsBaseVertex|^#\s+C\s+\[glfw\.dll)",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    // Spark's profiler loads a native library that newer Java versions take
    // down with them.
    Rule {
        id: "spark_profiler_crash",
        severity: CrashSeverity::Critical,
        pattern: r"libasyncProfiler\.so",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError],
    },
    Rule {
        id: "al_lib_alc_cleanup",
        severity: CrashSeverity::Warning,
        pattern: r"AL lib: \(EE\) alc_cleanup: 1 device not closed",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::JvmError, CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "win_event_physx",
        severity: CrashSeverity::Critical,
        pattern: r"ModuleName: PhysX_64\.dll",
        also: None,
        unless: None,
        kinds: &[CrashSourceKind::LauncherLog, CrashSourceKind::WinEvent],
    },
    // How the process ended, which only the launcher saw. Each is skipped when
    // the player stopped the run themselves.
    Rule {
        id: "exit_not_responding",
        severity: CrashSeverity::Critical,
        pattern: r"# Process exited with status: exit code: (?:0xcfffffff|-805306369)",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "exit_killed_by_system",
        severity: CrashSeverity::Critical,
        pattern: r"# Process exited with status: signal: 9 \(SIGKILL\)",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "exit_missing_system_library",
        severity: CrashSeverity::Critical,
        pattern: r"# Process exited with status: exit code: (?P<code>0xc0000135|0xc0000142|0xc000007b)",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "exit_stack_buffer_overrun",
        severity: CrashSeverity::Warning,
        pattern: r"# Process exited with status: exit code: 0xc0000409",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "exit_access_violation",
        severity: CrashSeverity::Warning,
        pattern: r"# Process exited with status: (?:exit code: 0xc0000005|signal: 11 \(SIGSEGV\))",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
    Rule {
        id: "exit_stack_overflow",
        severity: CrashSeverity::Warning,
        pattern: r"# Process exited with status: exit code: 0xc00000fd",
        also: None,
        unless: Some(STOPPED_FROM_LAUNCHER),
        kinds: &[CrashSourceKind::LauncherLog],
    },
];

type CompiledRule = (Regex, Option<Regex>, Option<Regex>);

static COMPILED: LazyLock<Vec<CompiledRule>> = LazyLock::new(|| {
    let compile = |pattern: &str| {
        Regex::new(pattern).expect("a crash rule pattern is a valid regex")
    };

    RULES
        .iter()
        .map(|rule| {
            (
                compile(rule.pattern),
                rule.also.map(&compile),
                rule.unless.map(&compile),
            )
        })
        .collect()
});

/// Everything the rules recognise in one file's worth of text.
///
/// A rule speaks once per file, on the first line it matched: a mixin failure
/// that took ten mods down with it is one thing that went wrong, not ten.
pub fn findings_in(
    full_text: &str,
    kind: CrashSourceKind,
    source_name: &str,
) -> Vec<CrashFinding> {
    let mut findings = Vec::new();
    let excerpt = LazyLock::new(|| crash_culprits::crash_excerpt(full_text));
    let error_entries = LazyLock::new(|| error_entries(full_text));
    let hs_err_frame =
        LazyLock::new(|| crash_culprits::hs_err_problematic_frame(full_text));

    for (rule, (pattern, also, unless)) in RULES.iter().zip(COMPILED.iter()) {
        if !rule.kinds.is_empty() && !rule.kinds.contains(&kind) {
            continue;
        }

        let text = if kind == CrashSourceKind::JvmError
            && HS_ERR_PROBLEMATIC_FRAME_ONLY.contains(&rule.id)
        {
            let Some(frame) = *hs_err_frame else {
                continue;
            };
            frame
        } else if EXCERPT_ONLY.contains(&rule.id) {
            *excerpt
        } else if matches!(
            kind,
            CrashSourceKind::Log | CrashSourceKind::LauncherLog
        ) && IGNORE_NON_ERROR_ENTRIES.contains(&rule.id)
        {
            error_entries.as_str()
        } else {
            full_text
        };

        if let Some(also) = also
            && !also.is_match(text)
        {
            continue;
        }

        if let Some(unless) = unless
            && unless.is_match(text)
        {
            continue;
        }

        let captures = if LAST_MATCH.contains(&rule.id) {
            pattern.captures_iter(text).last()
        } else {
            pattern.captures(text)
        };
        let Some(captures) = captures else {
            continue;
        };

        let mut values = BTreeMap::new();
        for name in pattern.capture_names().flatten() {
            if let Some(value) = captures.name(name) {
                let key = match name {
                    "renderer_gl" => "renderer",
                    "problem_alt" => "problem",
                    "symbol_alt" => "symbol",
                    other => other,
                };
                values
                    .entry(key.to_string())
                    .or_insert_with(|| value.as_str().trim().to_string());
            }
        }

        if rule.id == "out_of_memory_system"
            && kind == CrashSourceKind::JvmError
            && crash_culprits::hs_err_page_file_disabled(full_text)
        {
            values.insert("page_file_disabled".to_string(), "true".to_string());
        }

        if rule.id == "jvm_itself_failed"
            && kind == CrashSourceKind::JvmError
            && (full_text.contains("17.0.7")
                || full_text.contains("17.0.8")
                || full_text.contains("17.0.9"))
        {
            values.insert("buggy_java_17".to_string(), "true".to_string());
        }

        findings.push(CrashFinding {
            rule: rule.id.to_string(),
            severity: rule.severity,
            source: kind,
            source_name: source_name.to_string(),
            evidence: evidence_line(
                text,
                captures.get(0).map_or(0, |m| m.start()),
            ),
            values,
        });
    }

    // Crash-Assistant's `nglMultiDrawElementsBaseVertex` check: a null native
    // frame `# C  0x0000...` is only a GPU driver crash when the Java frames
    // below it are inside `GL32C.nglMultiDrawElementsBaseVertex`.
    if kind == CrashSourceKind::JvmError
        && !findings.iter().any(|f| f.rule == "gpu_driver_generic")
        && let Some(frame) = *hs_err_frame
        && (frame.contains("# C  0x0000") || frame.contains("# C 0x0000"))
        && crash_culprits::hs_err_java_frames(full_text).is_some_and(|frames| {
            frames.contains(
                "org.lwjgl.opengl.GL32C.nglMultiDrawElementsBaseVertex",
            )
        })
    {
        findings.push(CrashFinding {
            rule: "gpu_driver_generic".to_string(),
            severity: CrashSeverity::Critical,
            source: kind,
            source_name: source_name.to_string(),
            evidence: frame.trim().to_string(),
            values: BTreeMap::new(),
        });
    }

    if kind == CrashSourceKind::CrashReport {
        extract_ticking_culprit(full_text, source_name, &mut findings);
    }

    findings
}

fn extract_ticking_culprit(
    report: &str,
    source_name: &str,
    findings: &mut Vec<CrashFinding>,
) {
    if let Some(section) = report.split("-- Entity being ticked --").nth(1) {
        let block = section.split("\n-- ").next().unwrap_or(section);
        let entity = block.lines().find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("Entity Type:")
                .or_else(|| trimmed.strip_prefix("Name:"))
                .map(|s| s.trim().to_string())
        });
        let location = block.lines().find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("Entity's Exact location:")
                .or_else(|| trimmed.strip_prefix("Entity's Block location:"))
                .map(|s| s.trim().to_string())
        });
        if let Some(entity) = entity
            && !entity.is_empty()
        {
            let mut values = BTreeMap::new();
            values.insert("entity".to_string(), entity.clone());
            if let Some(loc) = location.clone() {
                values.insert("location".to_string(), loc);
            }
            let evidence = match location {
                Some(loc) => format!("{entity} at {loc}"),
                None => entity,
            };
            findings.push(CrashFinding {
                rule: "erroring_entity".to_string(),
                severity: CrashSeverity::Warning,
                source: CrashSourceKind::CrashReport,
                source_name: source_name.to_string(),
                evidence,
                values,
            });
        }
    }

    if let Some(section) =
        report.split("-- Block entity being ticked --").nth(1)
    {
        let block = section.split("\n-- ").next().unwrap_or(section);
        let name = block.lines().find_map(|line| {
            line.trim()
                .strip_prefix("Name:")
                .map(|s| s.trim().to_string())
        });
        let location = block.lines().find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("Block location:")
                .or_else(|| trimmed.strip_prefix("World:"))
                .map(|s| s.trim().to_string())
        });
        if let Some(name) = name
            && !name.is_empty()
        {
            let mut values = BTreeMap::new();
            values.insert("block".to_string(), name.clone());
            if let Some(loc) = location.clone() {
                values.insert("location".to_string(), loc);
            }
            let evidence = match location {
                Some(loc) => format!("{name} at {loc}"),
                None => name,
            };
            findings.push(CrashFinding {
                rule: "erroring_block_entity".to_string(),
                severity: CrashSeverity::Warning,
                source: CrashSourceKind::CrashReport,
                source_name: source_name.to_string(),
                evidence,
                values,
            });
        }
    }
}

fn error_entries(text: &str) -> String {
    let mut result = String::new();
    let mut include = true;
    for line in text.split_inclusive('\n') {
        if let Some(level) = crash_culprits::log_level(line) {
            include = matches!(level, "ERROR" | "FATAL");
        } else if FATAL_LOG_LINE.is_match(line) {
            include = true;
        }
        if include {
            result.push_str(line);
        }
    }
    result
}

/// The line the match sits on, trimmed and shortened to something readable.
fn evidence_line(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let end = text[at..].find('\n').map_or(text.len(), |index| at + index);

    let line = text[start..end].trim();
    if line.chars().count() <= 300 {
        return line.to_string();
    }

    line.chars().take(300).collect::<String>() + "…"
}

/// Reads what the last run left behind and says what it recognises.
#[tracing::instrument]
pub async fn analyze_instance(
    instance_id: &str,
) -> crate::Result<CrashDiagnosis> {
    let state = State::get().await?;

    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Ok(CrashDiagnosis::default());
    };
    let instance_path = context.instance.path.clone();

    let instance_dir = state.directories.instances_dir().join(&instance_path);
    let logs_dir = state.directories.instance_logs_dir(&instance_path);
    let crash_reports_dir = state.directories.crash_reports_dir(&instance_path);

    let mut diagnosis = CrashDiagnosis::default();
    let mut texts: Vec<(CrashSourceKind, String, String)> = Vec::new();

    // The launcher's own log is started over on every launch and ends with how
    // the process did, so it is what everything else is dated against. The
    // game's `latest.log` is not rewritten when Java fails before the game
    // starts, and an older one would describe somebody else's crash.
    let launcher_log = logs_dir.join("launcher_log.txt");
    let latest_log = logs_dir.join("latest.log");
    let mut run_started = None;
    let mut run_pid_val = None;
    if launcher_log.is_file() {
        read_into(
            &mut diagnosis,
            &mut texts,
            &launcher_log,
            CrashSourceKind::LauncherLog,
            ReadFrom::End(LOG_TAIL_BYTES),
        )
        .await;
        run_started = texts.first().and_then(|(_, _, text)| run_start(text));
        run_pid_val = texts.first().and_then(|(_, _, text)| run_pid(text));
        if (run_started.is_none() || run_pid_val.is_none())
            && let Ok(header) =
                read_part(&launcher_log, ReadFrom::Start(4096)).await
        {
            if run_started.is_none() {
                run_started = run_start(&header);
            }
            if run_pid_val.is_none() {
                run_pid_val = run_pid(&header);
            }
        }
    }
    let anchor = if launcher_log.is_file() {
        Some(modified_seconds(&launcher_log).await)
    } else if latest_log.is_file() {
        Some(modified_seconds(&latest_log).await)
    } else {
        None
    };

    // The game's own report first, when it belongs to the same run: it names
    // the exception, which the log around it often does not.
    if let Some(report) = newest_file(&crash_reports_dir, |name| {
        name.starts_with("crash-") && name.ends_with(".txt")
    })
    .await
        && is_same_run(&report, anchor, run_started).await
    {
        read_into(
            &mut diagnosis,
            &mut texts,
            &report,
            CrashSourceKind::CrashReport,
            ReadFrom::Start(LOG_TAIL_BYTES),
        )
        .await;
    }

    // Then the JVM's, which exists only when the process died under the game.
    if let Some(jvm_error) = newest_file(&instance_dir, |name| {
        name.starts_with("hs_err_pid") && name.ends_with(".log")
    })
    .await
        && is_same_run(&jvm_error, anchor, run_started).await
    {
        read_into(
            &mut diagnosis,
            &mut texts,
            &jvm_error,
            CrashSourceKind::JvmError,
            ReadFrom::Start(JVM_ERROR_HEAD_BYTES),
        )
        .await;
    }

    // And the game's log, which is where anything the others missed was
    // printed on the way down.
    if latest_log.is_file()
        && is_same_run(&latest_log, anchor, run_started).await
    {
        read_into(
            &mut diagnosis,
            &mut texts,
            &latest_log,
            CrashSourceKind::Log,
            ReadFrom::End(LOG_TAIL_BYTES),
        )
        .await;
    }

    let launcher_text = texts
        .iter()
        .find(|(kind, _, _)| *kind == CrashSourceKind::LauncherLog)
        .map(|(_, _, text)| text.as_str());
    diagnosis.exit = launcher_text.and_then(exit_of);

    if diagnosis.exit.as_ref().is_none_or(CrashExit::crashed) {
        let win_events =
            crate::api::crash_win_events::findings_for_run(anchor, run_pid_val)
                .await;
        if !win_events.is_empty() {
            diagnosis.findings.extend(win_events);
            diagnosis.sources.push(CrashSourceFile {
                kind: CrashSourceKind::WinEvent,
                name: "Windows Event Log".to_string(),
                modified: anchor.unwrap_or(0),
            });
        }
    }

    let has_crash_artifact = diagnosis.sources.iter().any(|source| {
        matches!(
            source.kind,
            CrashSourceKind::CrashReport
                | CrashSourceKind::JvmError
                | CrashSourceKind::WinEvent
        )
    });
    let fatal_log = texts.iter().any(|(kind, _, text)| {
        matches!(kind, CrashSourceKind::LauncherLog | CrashSourceKind::Log)
            && FATAL_LOG_LINE.is_match(text)
    });
    if !has_crash_artifact
        && !fatal_log
        && diagnosis.findings.is_empty()
        && let (Some(exit), Some(launcher_text)) =
            (&mut diagnosis.exit, launcher_text)
    {
        exit.graceful_shutdown = is_graceful_shutdown(exit, launcher_text);
    }
    if diagnosis.exit.as_ref().is_some_and(|exit| !exit.crashed()) {
        diagnosis.findings.clear();
        return Ok(diagnosis);
    }
    diagnosis.confirmed_crash =
        confirmed_crash(&diagnosis, has_crash_artifact, fatal_log);

    if !diagnosis.confirmed_crash {
        diagnosis.findings.clear();
        return Ok(diagnosis);
    }
    let mods_dir = instance_dir.join("mods");
    let mods_dir_for_index = mods_dir.clone();
    let index = tokio::task::spawn_blocking(move || {
        ModIndex::read(&mods_dir_for_index)
    })
    .await
    .unwrap_or_default();
    let instance_ctx = InstanceContext {
        loader: context.applied_content_set.loader,
        game_version: context.applied_content_set.game_version.clone(),
        loader_version: context.applied_content_set.loader_version.clone(),
    };
    attribute(&mut diagnosis, &texts, &index, Some(&instance_ctx), true);
    resolve_bytecode_dependents(
        &mut diagnosis,
        &instance_dir,
        &mods_dir,
        &index,
    )
    .await;
    verify_integrated_gpu(
        &mut diagnosis,
        context.launch_overrides.java_path.as_deref(),
    );
    advise_memory(
        &mut diagnosis,
        &instance_dir,
        context.launch_overrides.memory,
        &state,
    )
    .await;
    find_empty_configs(&mut diagnosis, &instance_dir, &texts).await;
    compare_with_working_mods(
        &mut diagnosis,
        &state,
        &instance_path,
        &instance_dir,
    )
    .await;
    warn_about_unstable_cpu(&mut diagnosis);

    finish(&mut diagnosis);
    Ok(diagnosis)
}

/// How the run ended, from the line the launcher closed its log with.
fn exit_of(launcher_log: &str) -> Option<CrashExit> {
    let status = EXIT_LINE
        .captures_iter(launcher_log)
        .last()?
        .name("status")?
        .as_str()
        .to_string();

    Some(CrashExit {
        success: matches!(
            status.as_str(),
            "exit code: 0" | "exit status: 0" | "exitcode=0"
        ),
        stopped: launcher_log.contains(STOPPED_FROM_LAUNCHER),
        graceful_shutdown: false,
        status,
    })
}

fn confirmed_crash(
    diagnosis: &CrashDiagnosis,
    has_crash_artifact: bool,
    fatal_log: bool,
) -> bool {
    diagnosis.exit.as_ref().is_some_and(CrashExit::crashed)
        && (has_crash_artifact
            || fatal_log
            || diagnosis.findings.iter().any(|finding| {
                finding.source == CrashSourceKind::LauncherLog
                    && finding.rule.starts_with("exit_")
            }))
}

fn is_graceful_shutdown(exit: &CrashExit, launcher_log: &str) -> bool {
    if !matches!(
        exit.status.as_str(),
        "exitcode=1" | "exit code: 1" | "exit status: 1"
    ) || !crash_culprits::crash_excerpt(launcher_log).is_empty()
    {
        return false;
    }

    GAME_STOPPING
        .find_iter(launcher_log)
        .last()
        .is_some_and(|line| {
            launcher_log[line.end()..].lines().all(|line| {
                let line = line.trim();
                line.is_empty()
                    || line.starts_with("WARNING: ")
                    || line.starts_with("# Process exited with status: ")
                    || line.split_once("]: ").is_some_and(|(header, _)| {
                        header.starts_with('[') && header.ends_with("/INFO")
                    })
            })
        })
}

fn finding(
    rule: &str,
    severity: CrashSeverity,
    source_name: &str,
    evidence: String,
    values: &[(&str, String)],
) -> CrashFinding {
    CrashFinding {
        rule: rule.to_string(),
        severity,
        source: CrashSourceKind::LauncherLog,
        source_name: source_name.to_string(),
        evidence,
        values: values
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
    }
}

/// Rules that already explain the crash via environment, resources,
/// dependencies, or native drivers, where blaming a random mod frame from the
/// stack trace would be misleading.
const SKIP_SUSPECT_MOD_RULES: &[&str] = &[
    "out_of_memory_heap",
    "out_of_memory_metaspace",
    "out_of_memory_system",
    "heap_too_large_to_start",
    "disk_full",
    "java_too_old",
    "java_too_new",
    "java_unsupported_class",
    "mixin_java_version",
    "fabric_missing_dependency",
    "fabric_wrong_dependency_version",
    "forge_missing_dependency",
    "neoforge_dependency_version",
    "install_incomplete",
    "mod_incompatible",
    "gpu_driver_amd",
    "gpu_driver_nvidia",
    "gpu_driver_intel",
    "gpu_driver_generic",
    "opengl_unsupported",
    "native_allocator",
    "native_audio",
    "native_window_linux",
    "native_shader_macos",
    "wrong_jdk_apple_silicon",
    "exit_missing_system_library",
    "groovy_mod_loader_ipv6",
    "watermedia_vlc_missing",
    "simple_clouds_shaders",
];

fn extract_mixin_conflict<'a>(
    evidence: &str,
    config: Option<&str>,
    mod_file: Option<&str>,
    texts: &[(CrashSourceKind, String, String)],
    index: &'a ModIndex,
) -> Option<&'a crash_culprits::ModJar> {
    for marker in [
        " merged by ",
        " was not located in the target class ",
        " previously written by ",
    ] {
        if let Some((_, rest)) = evidence.split_once(marker) {
            let token = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|c: char| {
                    !c.is_alphanumeric() && !matches!(c, '.' | '/' | '_' | '$')
                });
            if !token.is_empty()
                && !token.starts_with("net.minecraft")
                && !token.starts_with("net/minecraft")
                && let Some(jar) = index.by_symbol(token)
                && mod_file != Some(jar.file.as_str())
            {
                return Some(jar);
            }
        }
    }

    let config = config?;
    static JSON_CONFIG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b[\w.\-]+\.json\b").expect("json config pattern is valid")
    });
    for (_, _, text) in texts {
        for line in text.lines().rev() {
            if !line.contains(config) || !line.contains(" conflict. Skipping ")
            {
                continue;
            }
            for matched in JSON_CONFIG.find_iter(line) {
                let candidate = matched.as_str();
                if candidate == config || candidate.contains("refmap") {
                    continue;
                }
                if let Some(jar) = index.by_mixin_config(candidate)
                    && mod_file != Some(jar.file.as_str())
                {
                    return Some(jar);
                }
            }
        }
    }

    None
}

fn resolve_module_error_mods(
    detail: &str,
    index: &ModIndex,
) -> Option<(String, String)> {
    for marker in [" exports package ", " export package "] {
        if let Some((_, rest)) = detail.split_once(marker) {
            let pkg =
                rest.split_whitespace().next().unwrap_or("").trim_matches(
                    |c: char| !c.is_alphanumeric() && !matches!(c, '.' | '_'),
                );
            if !pkg.is_empty() {
                let jars = index.all_by_package(pkg);
                if !jars.is_empty() {
                    let names: Vec<&str> =
                        jars.iter().take(4).map(|j| j.name.as_str()).collect();
                    return Some((pkg.to_string(), names.join(", ")));
                }
            }
        }
    }

    if let Some((_, rest)) = detail.split_once("Module ")
        && let Some((missing, _)) = rest.split_once(" not found, required by ")
    {
        let missing = missing.trim();
        let jars = index.all_by_package(missing);
        if !jars.is_empty() {
            let names: Vec<&str> =
                jars.iter().take(4).map(|j| j.name.as_str()).collect();
            return Some((missing.to_string(), names.join(", ")));
        }
    }

    None
}

struct InstanceContext {
    loader: ModLoader,
    game_version: String,
    loader_version: Option<String>,
}

const STARTUP_ONLY_RULES: &[&str] = &[
    "duplicate_mods",
    "language_provider_mismatch",
    "java_module_error",
    "install_incomplete",
    "forge_missing_dependency",
    "neoforge_dependency_version",
    "fabric_missing_dependency",
    "fabric_wrong_dependency_version",
];

fn game_launched_successfully(
    texts: &[(CrashSourceKind, String, String)],
) -> bool {
    texts.iter().any(|(kind, _, text)| {
        matches!(kind, CrashSourceKind::Log | CrashSourceKind::LauncherLog)
            && (text.contains("Sound engine started")
                || text.contains("Starting integrated minecraft server")
                || text.contains("Saving chunks for level")
                || (text.contains("OpenAL initialized")
                    && text.contains("Created: ")))
    })
}

/// Checks whether the machine actually has a discrete GPU before warning about
/// integrated graphics, and attaches the discrete GPU name and Java binary path
/// so the UI can switch Windows's GPU preference in one click.
fn verify_integrated_gpu(
    diagnosis: &mut CrashDiagnosis,
    java_path: Option<&str>,
) {
    if !diagnosis
        .findings
        .iter()
        .any(|f| f.rule == "integrated_gpu_in_use")
    {
        return;
    }

    let adapters = crate::api::gpu::list_adapters();
    if adapters.is_empty() {
        return;
    }

    let Some(discrete) = adapters.iter().find(|a| a.likely_discrete) else {
        diagnosis
            .findings
            .retain(|f| f.rule != "integrated_gpu_in_use");
        return;
    };

    for finding in &mut diagnosis.findings {
        if finding.rule == "integrated_gpu_in_use" {
            finding
                .values
                .insert("discrete_gpu".into(), discrete.name.clone());
            if let Some(java_path) = java_path
                && Path::new(java_path).is_file()
            {
                finding.values.insert("java_path".into(), java_path.into());
            }
        }
    }
}

/// Puts a file to every finding that names a mod some other way, and names the
/// mods the crash itself points at.
fn attribute(
    diagnosis: &mut CrashDiagnosis,
    texts: &[(CrashSourceKind, String, String)],
    index: &ModIndex,
    ctx: Option<&InstanceContext>,
    crashed: bool,
) {
    let duplicates = index.duplicate_ids();
    let game_launched = game_launched_successfully(texts);

    if game_launched {
        diagnosis.findings.retain(|finding| {
            !STARTUP_ONLY_RULES.contains(&finding.rule.as_str())
                || finding.source == CrashSourceKind::CrashReport
        });
    }

    if let Some(ctx) = ctx {
        diagnosis
            .findings
            .retain(|finding| match finding.rule.as_str() {
                "missing_indium" => {
                    matches!(ctx.loader, ModLoader::Fabric | ModLoader::Quilt)
                }
                "oculus_without_embeddium" => ctx.loader == ModLoader::Forge,
                "too_many_block_ids" => {
                    ctx.loader == ModLoader::Forge
                        && crash_culprits::semver_le(
                            &ctx.game_version,
                            (1, 12, 2),
                        )
                }
                _ => true,
            });
    }

    if !index.jars.is_empty() {
        diagnosis
            .findings
            .retain(|finding| match finding.rule.as_str() {
                "optifine_present" => {
                    index.has_id("optifine")
                        || finding.evidence.contains("at net.optifine.")
                        || finding.evidence.contains("at optifine.")
                }
                "oculus_without_embeddium" => {
                    index.has_id("oculus")
                        && !index.has_id("embeddium")
                        && !index.has_id("xenon")
                        && !index.has_id("rubidium")
                }
                "missing_indium" => {
                    if index.has_id("indium") {
                        return false;
                    }
                    let Some(sodium) = index.by_id("sodium") else {
                        return false;
                    };
                    sodium
                        .version
                        .as_deref()
                        .is_none_or(|v| crash_culprits::semver_lt(v, (0, 6, 0)))
                }
                _ => true,
            });
    }

    for finding in &mut diagnosis.findings {
        let values = &mut finding.values;

        let named = values
            .get("mod_id")
            .and_then(|id| index.by_id(id))
            .or_else(|| {
                values
                    .get("config")
                    .and_then(|config| index.by_mixin_config(config))
            });
        if let Some(jar) = named {
            values.insert("mod_file".into(), jar.file.clone());
            values.insert("mod_name".into(), jar.name.clone());
        }

        if let Some(owner) = values
            .get("symbol")
            .and_then(|symbol| index.by_symbol(symbol))
        {
            let (name, file) = (owner.name.clone(), owner.file.clone());
            values.insert("owner_name".into(), name);
            values.insert("owner_file".into(), file);
        }

        // Upgrade `missing_class` to specialized Create / Epic Fight / AzureLib
        // addon incompatibility findings when the base mod IS installed (just
        // like Crash-Assistant's `Create6Addons`, `EpicFightAddons`, and
        // `AzureLibAddons`).
        if finding.rule == "missing_class"
            && let Some(sym) = values.get("symbol")
        {
            let norm = sym.replace('.', "/");
            if index.has_id("create")
                && !norm.starts_with(
                    "com/simibubi/create/foundation/ponder/PonderWorld",
                )
                && (norm.starts_with("com/simibubi/create/")
                    || norm.starts_with("com/jozufozu/flywheel")
                    || norm.starts_with("dev/engine_room/flywheel")
                    || norm.starts_with("net/createmod"))
            {
                finding.rule = "create6_addon_incompatible".to_string();
            } else if index.has_id("epicfight")
                && norm.starts_with("yesman/epicfight")
            {
                finding.rule = "epicfight_addon_incompatible".to_string();
            } else if index.has_id("azurelib")
                && norm.starts_with("mod/azure/azurelib")
            {
                finding.rule = "azurelib_addon_incompatible".to_string();
            }
        }

        if matches!(
            finding.rule.as_str(),
            "mixin_failed" | "mixin_injection_failed"
        ) {
            let config = values.get("config").map(String::as_str);
            let mod_file = values.get("mod_file").map(String::as_str);
            if let Some(conflict) = extract_mixin_conflict(
                &finding.evidence,
                config,
                mod_file,
                texts,
                index,
            ) {
                values.insert("conflict_name".into(), conflict.name.clone());
                values.insert("conflict_file".into(), conflict.file.clone());
            }
        }

        if finding.rule == "java_module_error"
            && let Some(detail) = values.get("detail").cloned()
            && let Some((pkg, mods)) = resolve_module_error_mods(&detail, index)
        {
            values.insert("package".into(), pkg);
            values.insert("mods".into(), mods);
        }

        if finding.rule == "duplicate_mods"
            && let [(_, jars)] = duplicates.as_slice()
        {
            let files: Vec<&str> =
                jars.iter().map(|jar| jar.file.as_str()).collect();
            values.insert("files".into(), files.join(", "));
        }
    }

    if !crashed {
        return;
    }

    if let Some(ctx) = ctx {
        if ctx.loader == ModLoader::Forge
            && (index.has_id("connectormod") || index.has_id("connector"))
        {
            for (fabric_id, alternative) in [
                ("sodium", "Embeddium"),
                ("iris", "Oculus"),
                ("lithium", "Radium"),
            ] {
                if let Some(jar) = index.by_id(fabric_id)
                    && jar.is_fabric_only
                    && let Some(file_name) = Path::new(&jar.file)
                        .file_name()
                        .and_then(|name| name.to_str())
                    && let Some(cause) = diagnosis.findings.iter().find(|f| {
                        f.rule == "connector_fabric_mod"
                            && f.evidence.contains(file_name)
                    })
                {
                    let mut diagnosis_for_mod = finding(
                        "connector_incompatible_fabric_mod",
                        CrashSeverity::Critical,
                        &cause.source_name,
                        cause.evidence.clone(),
                        &[
                            ("mod_file", jar.file.clone()),
                            ("mod_name", jar.name.clone()),
                            ("alternative", alternative.to_string()),
                        ],
                    );
                    diagnosis_for_mod.source = cause.source;
                    diagnosis.findings.push(diagnosis_for_mod);
                }
            }
        }

        if !crash_culprits::semver_lt(&ctx.game_version, (1, 20, 1))
            && let Some(gecko) = index.by_id("geckoanimfix")
        {
            diagnosis.findings.push(finding(
                "geckolib_oculus_compat",
                CrashSeverity::Warning,
                "mods",
                gecko.file.clone(),
                &[
                    ("mod_file", gecko.file.clone()),
                    ("mod_name", gecko.name.clone()),
                ],
            ));
        }

        if matches!(ctx.loader, ModLoader::Forge | ModLoader::NeoForge)
            && let Some(irlanda) = index.by_id("irlandacore")
        {
            diagnosis.findings.push(finding(
                "irlandacore_backdoor",
                CrashSeverity::Critical,
                "mods",
                irlanda.file.clone(),
                &[
                    ("mod_file", irlanda.file.clone()),
                    ("mod_name", irlanda.name.clone()),
                ],
            ));
        }

        if ctx.game_version == "1.21" {
            diagnosis.findings.push(finding(
                "version_1_21_0",
                CrashSeverity::Note,
                "instance",
                "Minecraft 1.21".to_string(),
                &[],
            ));
        }

        if ctx.game_version == "1.20.1"
            && matches!(ctx.loader, ModLoader::Forge | ModLoader::NeoForge)
            && let Some(loader_ver) = ctx.loader_version.as_deref()
            && loader_ver.starts_with("47.")
            && crash_culprits::semver_lt(loader_ver, (47, 3, 0))
        {
            diagnosis.findings.push(finding(
                "outdated_forge_1_20_1",
                CrashSeverity::Warning,
                "instance",
                format!("Forge/NeoForge {loader_ver} on 1.20.1"),
                &[("loader_version", loader_ver.to_string())],
            ));
        }
    }

    let skip_suspects = diagnosis
        .findings
        .iter()
        .any(|f| SKIP_SUSPECT_MOD_RULES.contains(&f.rule.as_str()));

    // What the crash itself points at: the game's report when there is one,
    // the log otherwise.
    let source = if skip_suspects {
        None
    } else {
        [
            CrashSourceKind::CrashReport,
            CrashSourceKind::LauncherLog,
            CrashSourceKind::Log,
            CrashSourceKind::JvmError,
        ]
        .iter()
        .find_map(|kind| {
            texts.iter().find(|(text_kind, _, text)| {
                text_kind == kind
                    && !crash_culprits::crash_excerpt(text).is_empty()
            })
        })
    };

    if let Some((kind, name, text)) = source {
        let excerpt = crash_culprits::crash_excerpt(text);
        let named: Vec<String> = diagnosis
            .findings
            .iter()
            .filter_map(|finding| finding.values.get("mod_file").cloned())
            .collect();

        for suspect in crash_culprits::suspects(excerpt, index, MAX_SUSPECTS)
            .into_iter()
            .filter(|suspect| !named.contains(&suspect.file))
        {
            let evidence = excerpt
                .lines()
                .find(|line| line.contains(suspect.clue.as_str()))
                .map_or_else(
                    || suspect.clue.clone(),
                    |line| line.trim().to_string(),
                );
            let mut suspect_finding = finding(
                "suspect_mod",
                CrashSeverity::Warning,
                name,
                evidence,
                &[
                    ("mod_file", suspect.file),
                    ("mod_name", suspect.name),
                    ("clue", suspect.clue),
                ],
            );
            suspect_finding.source = *kind;
            diagnosis.findings.push(suspect_finding);
        }
    }

    if duplicates.len() > 1
        || !diagnosis
            .findings
            .iter()
            .any(|finding| finding.rule == "duplicate_mods")
    {
        for (id, jars) in duplicates.iter().take(2) {
            let files: Vec<&str> =
                jars.iter().map(|jar| jar.file.as_str()).collect();
            diagnosis.findings.push(finding(
                "duplicate_mod_files",
                CrashSeverity::Critical,
                "mods",
                files.join("\n"),
                &[
                    ("mod_id", id.clone()),
                    ("mod_name", jars[0].name.clone()),
                    ("files", files.join(", ")),
                ],
            ));
        }
    }

    for file in index.broken.iter().take(3) {
        diagnosis.findings.push(finding(
            "broken_mod_file",
            CrashSeverity::Critical,
            "mods",
            file.clone(),
            &[("mod_file", file.clone())],
        ));
    }
}

/// How much memory a pack of this many mods wants to load a world without
/// running out, in MiB.
///
/// Not a measurement: the usual advice for modded Minecraft, which is what
/// packs of these sizes turn out to need in practice.
pub fn recommended_memory_mb(mod_count: usize) -> u32 {
    match mod_count {
        0..100 => 4096,
        100..200 => 6144,
        200..300 => 8192,
        _ => 10240,
    }
}

/// The most that can be given to the game while leaving the system, and the
/// launcher, enough to run.
async fn memory_ceiling_mb() -> u32 {
    let total_mb = crate::api::jre::get_max_memory()
        .await
        .map_or(0, |kib| kib / 1024) as u32;
    total_mb.saturating_sub((total_mb / 4).max(3072))
}

async fn enabled_mod_files(mods_dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let Ok(mut entries) = tokio::fs::read_dir(mods_dir).await else {
        return files;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".jar") {
            files.push(name);
        }
    }
    files.sort();
    files
}

/// The memory a launch uses when the instance does not set its own: the
/// global default, raised to what a pack of this size needs when the machine
/// has it.
///
/// A default is picked for a machine, not for a pack, and 4 GB that suits a
/// light one is not enough for three hundred mods. Loading the world is where
/// that shows: the game either runs out outright or spends so long collecting
/// garbage that Windows decides it has stopped responding and closes it.
pub async fn memory_for_pack(
    instance_dir: &Path,
    default: MemorySettings,
) -> MemorySettings {
    let mod_count = enabled_mod_files(&instance_dir.join("mods")).await.len();
    let wanted =
        recommended_memory_mb(mod_count).min(memory_ceiling_mb().await);

    if wanted > default.maximum {
        tracing::info!(
            "Raising memory from {} MB to {wanted} MB for a pack of {mod_count} mods",
            default.maximum
        );
        MemorySettings { maximum: wanted }
    } else {
        default
    }
}

/// Offers more memory where the crash is one more memory would have avoided.
async fn advise_memory(
    diagnosis: &mut CrashDiagnosis,
    instance_dir: &Path,
    configured: Option<MemorySettings>,
    state: &State,
) {
    const MEMORY_RULES: &[&str] = &[
        "out_of_memory_heap",
        "out_of_memory_metaspace",
        "exit_not_responding",
        "server_thread_stuck",
    ];

    if !diagnosis
        .findings
        .iter()
        .any(|finding| MEMORY_RULES.contains(&finding.rule.as_str()))
    {
        return;
    }

    let current = match configured {
        Some(memory) => memory.maximum,
        None => match crate::state::Settings::get(&state.pool).await {
            Ok(settings) => {
                memory_for_pack(instance_dir, settings.memory).await.maximum
            }
            Err(_) => return,
        },
    };

    let mod_count = enabled_mod_files(&instance_dir.join("mods")).await.len();
    // Past what the pack should need, one more step is still worth offering
    // while the machine has it: the rule of thumb is not the pack.
    let recommended = recommended_memory_mb(mod_count)
        .max(current + 2048)
        .min(memory_ceiling_mb().await);

    if recommended <= current {
        return;
    }

    for finding in &mut diagnosis.findings {
        if MEMORY_RULES.contains(&finding.rule.as_str()) {
            finding
                .values
                .insert("recommended_mb".into(), recommended.to_string());
            finding
                .values
                .insert("current_mb".into(), current.to_string());
            finding
                .values
                .insert("mod_count".into(), mod_count.to_string());
        }
    }
}

/// A config file that is empty or zeroed, which is what a game that went down
/// while saving leaves behind, and what a mod then refuses to start on.
///
/// Server configs are looked for too: those live in each world's
/// `serverconfig/`, and a broken one stops that world opening while every other
/// world loads fine.
async fn find_empty_configs(
    diagnosis: &mut CrashDiagnosis,
    instance_dir: &Path,
    texts: &[(CrashSourceKind, String, String)],
) {
    const CONFIG_EXTENSIONS: &[&str] = &["toml", "json", "json5", "snbt"];

    let has_config_signal = diagnosis.findings.iter().any(|f| {
        matches!(
            f.rule.as_str(),
            "config_unreadable" | "config_truncated" | "server_config_broken"
        )
    }) || texts.iter().any(|(_, _, text)| {
        text.contains("ParsingException")
            || text.contains("ConfigLoadingException")
            || text.contains("JsonSyntaxException")
            || text.contains("MalformedJsonException")
    });
    let has_other_critical = diagnosis
        .findings
        .iter()
        .any(|f| f.severity == CrashSeverity::Critical);
    if !has_config_signal && has_other_critical {
        return;
    }

    let mut pending = vec![instance_dir.join("config")];
    if let Ok(mut worlds) =
        tokio::fs::read_dir(instance_dir.join("saves")).await
    {
        while let Ok(Some(world)) = worlds.next_entry().await {
            pending.push(world.path().join("serverconfig"));
        }
    }
    let mut empty = Vec::new();
    let mut corrupted = Vec::new();

    while let Some(dir) = pending.pop() {
        let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };
            if file_type.is_dir() {
                pending.push(path);
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !CONFIG_EXTENSIONS.contains(&ext) {
                continue;
            }

            let Ok(metadata) = entry.metadata().await else {
                continue;
            };
            if metadata.len() > 512 * 1024 {
                continue;
            }
            let Ok(bytes) = tokio::fs::read(&path).await else {
                continue;
            };
            let relative = path
                .strip_prefix(instance_dir)
                .map_or_else(|_| path.clone(), Path::to_path_buf)
                .to_string_lossy()
                .replace('\\', "/");

            if bytes
                .iter()
                .all(|byte| *byte == 0 || byte.is_ascii_whitespace())
            {
                empty.push(relative);
                continue;
            }

            if has_config_signal && let Ok(text) = std::str::from_utf8(&bytes) {
                let broken = match ext {
                    "toml" => text.parse::<toml::Table>().is_err(),
                    "json" => {
                        serde_json::from_str::<serde_json::Value>(text).is_err()
                    }
                    "json5" => {
                        json5::from_str::<serde_json::Value>(text).is_err()
                    }
                    _ => false,
                };
                if broken {
                    corrupted.push(relative);
                }
            }
        }
    }

    empty.sort();
    for file in empty.into_iter().take(3) {
        diagnosis.findings.push(finding(
            "config_file_empty",
            CrashSeverity::Critical,
            "config",
            file.clone(),
            &[("file", file)],
        ));
    }

    corrupted.sort();
    for file in corrupted.into_iter().take(3) {
        diagnosis.findings.push(finding(
            "config_corrupted",
            CrashSeverity::Critical,
            "config",
            file.clone(),
            &[("file", file)],
        ));
    }
}

fn working_mods_path(state: &State, instance_path: &str) -> PathBuf {
    state
        .directories
        .caches_dir()
        .join("noctrinth-working-mods")
        .join(format!("{instance_path}.json"))
}

/// Writes down the mods an instance just ran with, after a run that ended
/// cleanly, so that the next crash can say what has changed since.
pub async fn remember_working_mods(instance_path: &str) {
    let Ok(state) = State::get().await else {
        return;
    };
    let instance_dir = state.directories.instances_dir().join(instance_path);
    let mods = enabled_mod_files(&instance_dir.join("mods")).await;
    let path = working_mods_path(&state, instance_path);

    let result = async {
        if let Some(parent) = path.parent() {
            io::create_dir_all(parent).await?;
        }
        io::write(&path, serde_json::to_vec(&mods)?).await?;
        Ok::<_, crate::Error>(())
    }
    .await;

    if let Err(error) = result {
        tracing::warn!(
            "Could not remember the mods of {instance_path}: {error}"
        );
    }
}

/// What was added to and taken out of `mods/` since the last run that ended
/// cleanly. A pack that worked yesterday and not today usually has its answer
/// here, and it is the one thing no log can say.
async fn compare_with_working_mods(
    diagnosis: &mut CrashDiagnosis,
    state: &State,
    instance_path: &str,
    instance_dir: &Path,
) {
    let Ok(bytes) =
        tokio::fs::read(working_mods_path(state, instance_path)).await
    else {
        return;
    };
    let Ok(working) = serde_json::from_slice::<Vec<String>>(&bytes) else {
        return;
    };
    let current = enabled_mod_files(&instance_dir.join("mods")).await;

    let added: Vec<&String> = current
        .iter()
        .filter(|mod_file| !working.contains(mod_file))
        .collect();
    let removed: Vec<&String> = working
        .iter()
        .filter(|mod_file| !current.contains(mod_file))
        .collect();
    if added.is_empty() && removed.is_empty() {
        return;
    }

    let list = |files: &[&String]| {
        let mut shown: Vec<String> =
            files.iter().take(8).map(|file| (*file).clone()).collect();
        if files.len() > 8 {
            shown.push(format!("+{}", files.len() - 8));
        }
        shown.join(", ")
    };

    let evidence = added
        .iter()
        .map(|file| format!("+ {file}"))
        .chain(removed.iter().map(|file| format!("- {file}")))
        .collect::<Vec<_>>()
        .join("\n");

    diagnosis.findings.push(finding(
        "mods_changed_since_working",
        CrashSeverity::Warning,
        "mods",
        evidence,
        &[
            ("added", list(&added)),
            ("removed", list(&removed)),
            ("added_count", added.len().to_string()),
            ("removed_count", removed.len().to_string()),
        ],
    ));
}

/// Intel's 13th and 14th generation desktop processors degrade under load
/// until they crash in ways that look like anything else: Java, the driver, a
/// random mod. When Java itself went down on one of those, it is worth saying,
/// because no amount of changing mods will fix it.
fn warn_about_unstable_cpu(diagnosis: &mut CrashDiagnosis) {
    static MODEL_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?P<model>i[579]-\d+[a-z]*)\b")
            .expect("cpu pattern is valid")
    });
    const AFFECTED_MODELS: &[&str] = &[
        "i5-13600k",
        "i5-13600kf",
        "i5-14600k",
        "i5-14600kf",
        "i7-13700",
        "i7-13700f",
        "i7-13700k",
        "i7-13700kf",
        "i7-13790f",
        "i7-14700",
        "i7-14700f",
        "i7-14700k",
        "i7-14700kf",
        "i7-14790f",
        "i9-13900",
        "i9-13900f",
        "i9-13900k",
        "i9-13900kf",
        "i9-13900ks",
        "i9-14900",
        "i9-14900f",
        "i9-14900k",
        "i9-14900kf",
        "i9-14900ks",
        "i9-13950hx",
        "i9-13980hx",
        "i9-14900hx",
    ];
    const NATIVE_CRASH_RULES: &[&str] = &[
        "jvm_itself_failed",
        "jvm_problematic_frame",
        "exit_access_violation",
        "exit_stack_buffer_overrun",
    ];

    if !diagnosis
        .findings
        .iter()
        .any(|finding| NATIVE_CRASH_RULES.contains(&finding.rule.as_str()))
    {
        return;
    }

    let system = sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::nothing()
            .with_cpu(sysinfo::CpuRefreshKind::nothing()),
    );
    let Some(brand) = system
        .cpus()
        .first()
        .map(|cpu| cpu.brand().trim().to_string())
    else {
        return;
    };
    let Some(captures) = MODEL_RE.captures(&brand) else {
        return;
    };
    let model = captures["model"].to_string();
    if !AFFECTED_MODELS.contains(&model.to_ascii_lowercase().as_str()) {
        return;
    }

    const FIRST_FIXED_INTEL_MICROCODE: u32 = 0x129;
    let mut values = vec![("model", model)];
    if let Some(rev) = intel_microcode_revision() {
        if rev >= FIRST_FIXED_INTEL_MICROCODE {
            return;
        }
        values.push(("microcode", format!("0x{rev:X}")));
    }

    diagnosis.findings.push(finding(
        "intel_cpu_instability",
        CrashSeverity::Warning,
        "system",
        brand,
        &values,
    ));
}

#[cfg(target_os = "windows")]
fn intel_microcode_revision() -> Option<u32> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            KEY_READ,
        )
        .ok()?;
    let raw = key.get_raw_value("Update Revision").ok()?;
    let bytes = raw.bytes;
    if bytes.len() < 4 {
        return None;
    }
    let d0 = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    let d1 = if bytes.len() >= 8 {
        u32::from_le_bytes(bytes[4..8].try_into().ok()?)
    } else {
        0
    };
    let rev = if d0 != 0 { d0 } else { d1 };
    (rev != 0).then_some(rev)
}

#[cfg(not(target_os = "windows"))]
fn intel_microcode_revision() -> Option<u32> {
    None
}

/// The same, for text the caller already has — a log the player is looking at,
/// or the console buffer of a run that has not been written out yet.
pub fn analyze_text(
    text: &str,
    kind: CrashSourceKind,
    source_name: &str,
) -> CrashDiagnosis {
    let mut diagnosis = CrashDiagnosis {
        findings: findings_in(text, kind, source_name),
        sources: vec![CrashSourceFile {
            kind,
            name: source_name.to_string(),
            modified: 0,
        }],
        exit: None,
        confirmed_crash: false,
    };

    finish(&mut diagnosis);
    diagnosis
}

/// The same, for a file of one instance's the player picked out — an older
/// crash report, say — read against that instance's mods, so the mod it points
/// at is named and can be switched off as it would be for the latest run.
pub async fn analyze_text_for_instance(
    instance_id: &str,
    text: &str,
    kind: CrashSourceKind,
    source_name: &str,
) -> crate::Result<CrashDiagnosis> {
    let mut diagnosis = CrashDiagnosis {
        findings: findings_in(text, kind, source_name),
        sources: vec![CrashSourceFile {
            kind,
            name: source_name.to_string(),
            modified: 0,
        }],
        exit: None,
        confirmed_crash: false,
    };

    let state = State::get().await?;
    if let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    {
        let instance_dir = state
            .directories
            .instances_dir()
            .join(&context.instance.path);
        let mods_dir = instance_dir.join("mods");
        let index =
            tokio::task::spawn_blocking(move || ModIndex::read(&mods_dir))
                .await
                .unwrap_or_default();

        let instance_ctx = InstanceContext {
            loader: context.applied_content_set.loader,
            game_version: context.applied_content_set.game_version.clone(),
            loader_version: context.applied_content_set.loader_version.clone(),
        };

        // A crash report is a crash by definition; any other file only gets
        // its findings given files, not a culprit read out of its traces.
        let texts = [(kind, source_name.to_string(), text.to_string())];
        attribute(
            &mut diagnosis,
            &texts,
            &index,
            Some(&instance_ctx),
            kind == CrashSourceKind::CrashReport,
        );
        verify_integrated_gpu(&mut diagnosis, None);
        advise_memory(
            &mut diagnosis,
            &instance_dir,
            context.launch_overrides.memory,
            &state,
        )
        .await;
    }

    finish(&mut diagnosis);
    Ok(diagnosis)
}

/// Worst first, and no more than a screenful.
fn finish(diagnosis: &mut CrashDiagnosis) {
    let order: Vec<&str> = RULES.iter().map(|rule| rule.id).collect();

    // A class of the game's own is the rule for mods built for another
    // version, not for one mod missing another. Also ignore known optional
    // probe classes (Create PonderWorld, OptiFine).
    diagnosis.findings.retain(|finding| {
        finding.rule != "missing_class"
            || !finding.values.get("symbol").is_some_and(|symbol| {
                [
                    "net/minecraft",
                    "net.minecraft",
                    "com/mojang",
                    "com.mojang",
                    "com/simibubi/create/foundation/ponder/PonderWorld",
                    "com.simibubi.create.foundation.ponder.PonderWorld",
                    "net/optifine",
                    "net.optifine",
                    "optifine/",
                    "optifine.",
                ]
                .iter()
                .any(|prefix| symbol.starts_with(prefix))
            })
    });

    // Suppress redundant or generic findings when a more specific cause
    // already explains the same crash.
    let has = |rule: &str| diagnosis.findings.iter().any(|f| f.rule == rule);
    let has_specific_hs_err = diagnosis.findings.iter().any(|f| {
        matches!(
            f.rule.as_str(),
            "gpu_driver_amd"
                | "gpu_driver_nvidia"
                | "gpu_driver_intel"
                | "gpu_driver_generic"
                | "native_allocator"
                | "native_audio"
                | "native_window_linux"
                | "native_shader_macos"
                | "wrong_jdk_apple_silicon"
                | "jvm_itself_failed"
                | "spark_profiler_crash"
                | "out_of_memory_system"
                | "win_event_physx"
                | "win_event_faulting_module"
        )
    });
    let has_java_too_old = has("java_too_old");
    let has_specific_mixin = has("mixin_failed")
        || has("mixin_injection_failed")
        || has("mixin_java_version")
        || has("mixin_config_corrupted");
    let has_server_config = has("server_config_broken");
    let has_oom_system = has("out_of_memory_system");
    let has_install_incomplete = has("install_incomplete");

    let has_specific_addon = has("create6_addon_incompatible")
        || has("epicfight_addon_incompatible")
        || has("azurelib_addon_incompatible");

    diagnosis.findings.retain(|f| match f.rule.as_str() {
        "missing_class" => !has_specific_addon,
        "java_unsupported_class" => !has_java_too_old,
        "mixin_invalid_injection" => !has_specific_mixin,
        "config_truncated" | "config_unreadable" => !has_server_config,
        "jvm_problematic_frame" | "al_lib_alc_cleanup" => !has_specific_hs_err,
        "jvm_itself_failed" | "exit_killed_by_system" => !has_oom_system,
        "forge_missing_dependency" => !has_install_incomplete,
        "exit_access_violation" | "exit_stack_buffer_overrun" => {
            !has_specific_hs_err
        }
        _ => true,
    });

    diagnosis.findings.sort_by(|a, b| {
        b.severity.cmp(&a.severity).then_with(|| {
            let index = |rule: &str| {
                order
                    .iter()
                    .position(|id| *id == rule)
                    .unwrap_or(usize::MAX)
            };
            let source_priority = |source| match source {
                CrashSourceKind::CrashReport => 0,
                CrashSourceKind::JvmError => 1,
                CrashSourceKind::WinEvent => 2,
                CrashSourceKind::LauncherLog => 3,
                CrashSourceKind::Log => 4,
            };
            index(&a.rule).cmp(&index(&b.rule)).then_with(|| {
                source_priority(a.source).cmp(&source_priority(b.source))
            })
        })
    });

    // A rule speaks once, except where it is about a file: two broken jars are
    // two things to fix.
    let mut seen = Vec::new();
    diagnosis.findings.retain(|finding| {
        let file = match finding.rule.as_str() {
            "suspect_mod"
            | "broken_mod_file"
            | "connector_incompatible_fabric_mod" => {
                finding.values.get("mod_file")
            }
            "config_file_empty" | "config_corrupted" => {
                finding.values.get("file")
            }
            _ => None,
        };
        let key = (finding.rule.clone(), file.cloned());
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });

    // Two rules reading the same line are one thing that went wrong, told
    // twice. The sort above put the more specific rule first.
    let mut lines = Vec::new();
    diagnosis.findings.retain(|finding| {
        let key = (finding.source_name.clone(), finding.evidence.clone());
        if lines.contains(&key) {
            return false;
        }
        lines.push(key);
        true
    });

    diagnosis.findings.truncate(MAX_FINDINGS);
}

/// The latest launcher header records when that run began.
fn run_start(launcher_log: &str) -> Option<u64> {
    let timestamp = launcher_log
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(RUN_HEADER))?;
    let local =
        chrono::NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%d %H:%M:%S")
            .ok()?;
    local
        .and_local_timezone(chrono::Local)
        .earliest()?
        .timestamp()
        .try_into()
        .ok()
}

/// The latest launcher header records the JVM's OS process ID.
fn run_pid(launcher_log: &str) -> Option<u32> {
    launcher_log
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(PID_HEADER))?
        .trim()
        .parse::<u32>()
        .ok()
}

async fn is_same_run(
    path: &Path,
    log_modified: Option<u64>,
    run_started: Option<u64>,
) -> bool {
    let written = modified_seconds(path).await;
    belongs_to_run(written, log_modified, run_started)
}

fn belongs_to_run(
    written: u64,
    log_modified: Option<u64>,
    run_started: Option<u64>,
) -> bool {
    if let Some(started) = run_started
        && written < started
    {
        return false;
    }
    let Some(log_modified) = log_modified else {
        return true;
    };
    if written == 0 || log_modified == 0 {
        return true;
    }

    written.abs_diff(log_modified) <= SAME_RUN_SECONDS
}

enum ReadFrom {
    /// The first bytes of the file.
    Start(u64),
    /// The last bytes of the file.
    End(u64),
}

async fn read_into(
    diagnosis: &mut CrashDiagnosis,
    texts: &mut Vec<(CrashSourceKind, String, String)>,
    path: &Path,
    kind: CrashSourceKind,
    from: ReadFrom,
) {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());

    match read_part(path, from).await {
        Ok(text) => {
            diagnosis.findings.extend(findings_in(&text, kind, &name));
            diagnosis.sources.push(CrashSourceFile {
                kind,
                name: name.clone(),
                modified: modified_seconds(path).await,
            });
            texts.push((kind, name, text));
        }
        Err(error) => {
            // A file that cannot be read says nothing about the crash, and
            // failing the whole diagnosis over it would say even less.
            tracing::warn!(
                "Could not read {} for diagnosis: {error}",
                path.display()
            );
        }
    }
}

async fn read_part(path: &Path, from: ReadFrom) -> crate::Result<String> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};

    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|e| IOError::with_path(e, path))?;
    let length = file
        .metadata()
        .await
        .map_err(|e| IOError::with_path(e, path))?
        .len();

    let (offset, wanted) = match from {
        ReadFrom::Start(wanted) => (0, wanted.min(length)),
        ReadFrom::End(wanted) => {
            (length.saturating_sub(wanted), wanted.min(length))
        }
    };

    if offset > 0 {
        file.seek(SeekFrom::Start(offset))
            .await
            .map_err(|e| IOError::with_path(e, path))?;
    }

    let mut bytes = vec![0; wanted as usize];
    file.read_exact(&mut bytes)
        .await
        .map_err(|e| IOError::with_path(e, path))?;

    // A log is whatever encoding the machine writes in, and a crash is no time
    // to be strict about it.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

async fn modified_seconds(path: &Path) -> u64 {
    let Ok(metadata) = io::metadata(path).await else {
        return 0;
    };

    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs())
}

/// The most recently written file in `dir` whose name the filter accepts.
async fn newest_file(
    dir: &Path,
    accept: impl Fn(&str) -> bool,
) -> Option<PathBuf> {
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    let mut newest: Option<(u64, PathBuf)> = None;

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let Some(name) = path.file_name().map(|name| name.to_string_lossy())
        else {
            continue;
        };
        if !accept(name.as_ref()) {
            continue;
        }

        let modified = modified_seconds(&path).await;
        if newest.as_ref().is_none_or(|(at, _)| modified >= *at) {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, path)| path)
}

fn is_safe_config_relative_path(relative: &str) -> bool {
    const CONFIG_EXTS: &[&str] =
        &["toml", "json", "json5", "cfg", "properties", "snbt"];
    let normalized = relative.replace('\\', "/");
    if normalized.starts_with('/')
        || normalized.contains("..")
        || normalized.contains(':')
    {
        return false;
    }
    let in_config_dir = normalized.starts_with("config/")
        || (normalized.starts_with("saves/")
            && normalized.contains("/serverconfig/"));
    if !in_config_dir {
        return false;
    }
    Path::new(&normalized)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            CONFIG_EXTS.contains(&ext.to_ascii_lowercase().as_str())
        })
}

fn unique_suffixed_path(base: &Path, suffix: &str) -> std::io::Result<PathBuf> {
    let base_str = base.to_string_lossy();
    for index in 0..1000 {
        let candidate = if index == 0 {
            PathBuf::from(format!("{base_str}{suffix}"))
        } else if suffix == ".disabled" {
            let Some(stem) = base.file_stem() else {
                continue;
            };
            let restored = base.with_file_name(format!(
                "{}.{index}.jar",
                stem.to_string_lossy()
            ));
            match restored.symlink_metadata() {
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            PathBuf::from(format!("{}{suffix}", restored.to_string_lossy()))
        } else {
            PathBuf::from(format!("{base_str}.{index}{suffix}"))
        };
        match candidate.symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(candidate);
            }
            Err(error) => return Err(error),
            Ok(_) => {}
        }
    }
    Err(std::io::Error::other("No available backup filename"))
}

async fn validate_repair_path(
    instance_dir: &Path,
    path: &Path,
) -> crate::Result<()> {
    let root = tokio::fs::canonicalize(instance_dir).await?;
    let relative_path = path
        .strip_prefix(instance_dir)
        .map_err(anyhow::Error::from)?;
    if tokio::fs::canonicalize(path).await? != root.join(relative_path) {
        return Err(
            anyhow::anyhow!("Repair path points to another location").into()
        );
    }
    Ok(())
}

/// Safely resets a corrupted or empty config file inside the instance's
/// `config/` or `saves/*/serverconfig/` directory by renaming it to a
/// recoverable `.broken.bak` backup so the mod regenerates a fresh file.
///
/// Refuses to guess if a bare filename matches multiple worlds' `serverconfig/`.
pub async fn delete_broken_config(
    instance_id: &str,
    relative_path: &str,
) -> crate::Result<()> {
    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Err(anyhow::anyhow!("Instance not found").into());
    };
    let instance_dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path);
    let normalized = relative_path.replace('\\', "/");

    let candidate = if is_safe_config_relative_path(&normalized) {
        instance_dir.join(&normalized)
    } else if !normalized.contains('/')
        && !normalized.contains("..")
        && is_safe_config_relative_path(&format!("config/{normalized}"))
    {
        let mut matches = Vec::new();
        let in_config = instance_dir.join("config").join(&normalized);
        if in_config.is_file() {
            matches.push(("config".to_string(), in_config));
        }
        if let Ok(mut saves) =
            tokio::fs::read_dir(instance_dir.join("saves")).await
        {
            while let Ok(Some(world)) = saves.next_entry().await {
                let p = world.path().join("serverconfig").join(&normalized);
                if p.is_file() {
                    let world_name =
                        world.file_name().to_string_lossy().to_string();
                    matches.push((world_name, p));
                }
            }
        }
        match matches.len() {
            0 => {
                return Err(anyhow::anyhow!(
                    "Config file not found: {relative_path}"
                )
                .into());
            }
            1 => matches.pop().expect("single match").1,
            _ => {
                let locations: Vec<String> =
                    matches.into_iter().map(|(loc, _)| loc).collect();
                return Err(anyhow::anyhow!(
                    "Multiple worlds contain {relative_path} ({}). Open the instance folder and reset the affected world's config manually.",
                    locations.join(", ")
                )
                .into());
            }
        }
    } else {
        return Err(anyhow::anyhow!(
            "Refusing to reset path outside config/serverconfig: {relative_path}"
        )
        .into());
    };

    validate_repair_path(&instance_dir, &candidate).await?;
    if !candidate.is_file() {
        return Err(anyhow::anyhow!(
            "Config path is not a file: {relative_path}"
        )
        .into());
    }
    let backup = unique_suffixed_path(&candidate, ".broken.bak")?;
    tokio::fs::rename(&candidate, &backup)
        .await
        .map_err(|e| IOError::with_path(e, &candidate))?;
    Ok(())
}

/// Appends a JVM argument (e.g. `-Djava.net.preferIPv4Stack=true`) to the
/// instance's launch overrides if not already present.
pub async fn add_jvm_arg(instance_id: &str, arg: &str) -> crate::Result<()> {
    let arg = arg.trim();
    if arg.is_empty() {
        return Ok(());
    }
    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Err(anyhow::anyhow!("Instance not found").into());
    };
    let mut args = context
        .launch_overrides
        .extra_launch_args
        .unwrap_or_default();
    if !args.iter().any(|existing| existing == arg) {
        args.push(arg.to_string());
    }
    let patch = crate::state::instances::commands::EditInstance {
        launch_overrides: Some(
            crate::state::instances::commands::InstanceLaunchOverridesPatch {
                extra_launch_args: Some(Some(args)),
                ..Default::default()
            },
        ),
        ..Default::default()
    };
    crate::state::instances::commands::edit_instance(
        instance_id,
        patch,
        &state,
    )
    .await?;
    Ok(())
}

/// Enables `populateNeighborTable = true` in `config/ferritecore-mixin.toml`
/// as recommended by FerriteCore when another mod accesses the neighbor table.
pub async fn fix_ferritecore_config(instance_id: &str) -> crate::Result<()> {
    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Err(anyhow::anyhow!("Instance not found").into());
    };
    let instance_dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path);
    let config_dir = instance_dir.join("config");
    let config_path = config_dir.join("ferritecore-mixin.toml");
    io::create_dir_all(&config_dir).await?;
    validate_repair_path(&instance_dir, &config_dir).await?;

    let current = match tokio::fs::symlink_metadata(&config_path).await {
        Ok(_) => {
            validate_repair_path(&instance_dir, &config_path).await?;
            tokio::fs::read_to_string(&config_path).await?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            String::new()
        }
        Err(error) => {
            return Err(IOError::with_path(error, &config_path).into());
        }
    };
    let updated = ferritecore_config_with_neighbor_table(&current)?;
    if updated == current {
        return Ok(());
    }

    io::write(&config_path, updated.as_bytes()).await?;
    Ok(())
}

fn ferritecore_config_with_neighbor_table(
    current: &str,
) -> anyhow::Result<String> {
    let mut expected = current.parse::<toml::Table>()?;
    let key = "populateNeighborTable";
    let updated = match expected.insert(key.into(), toml::Value::Boolean(true))
    {
        Some(toml::Value::Boolean(true)) => return Ok(current.to_owned()),
        Some(toml::Value::Boolean(false)) => {
            let assignment = Regex::new(
                r"(?m)^([ \t]*populateNeighborTable[ \t]*=[ \t]*)false\b",
            )?;
            assignment.replace(current, "${1}true").into_owned()
        }
        Some(_) => anyhow::bail!("The FerriteCore setting is not a boolean"),
        None => format!("populateNeighborTable = true\n{current}"),
    };
    anyhow::ensure!(
        updated.parse::<toml::Table>()? == expected,
        "Could not safely update the FerriteCore setting"
    );
    Ok(updated)
}

/// Keeps the uniquely newest version of one mod and disables its older JARs.
pub async fn keep_latest_duplicate(
    instance_id: &str,
    files: Vec<String>,
) -> crate::Result<String> {
    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Err(anyhow::anyhow!("Instance not found").into());
    };
    let instance_dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path);

    let mut valid: Vec<String> = files
        .into_iter()
        .map(|f| f.trim().replace('\\', "/"))
        .filter(|f| {
            f.starts_with("mods/")
                && f.ends_with(".jar")
                && !f.contains("..")
                && instance_dir.join(f).is_file()
        })
        .collect();
    valid.sort();
    valid.dedup();
    if valid.len() < 2 {
        return Err(
            anyhow::anyhow!("Need at least two duplicate mod files").into()
        );
    }

    for file in &valid {
        validate_repair_path(&instance_dir, &instance_dir.join(file)).await?;
    }
    let paths: Vec<_> =
        valid.iter().map(|file| instance_dir.join(file)).collect();
    let keep_index = tokio::task::spawn_blocking(move || {
        let jars = paths
            .iter()
            .map(|path| crash_culprits::read_jar(path))
            .collect::<Option<Vec<_>>>()?;
        crash_culprits::newest_duplicate_index(&jars)
    })
    .await?
    .ok_or_else(|| anyhow::anyhow!(
        "Could not identify one newest copy of the same mod. Open the mods folder to review the files."
    ))?;
    let kept = valid.remove(keep_index);
    let moves = valid
        .into_iter()
        .map(|file| {
            let source = instance_dir.join(file);
            let destination = unique_suffixed_path(&source, ".disabled")?;
            Ok((source, destination))
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    for (source, destination) in moves {
        tokio::fs::rename(&source, &destination)
            .await
            .map_err(|e| IOError::with_path(e, &source))?;
    }

    Ok(kept)
}

/// Uses the native JVM constant-pool scanner to pinpoint which installed addon
/// JAR(s) reference a missing Create / Epic Fight / AzureLib / general class,
/// and for Create / Epic Fight / AzureLib runs a full base-mod class-set diff
/// (port of Crash Assistant's `DependenciesAnalysisGUIBase`).
async fn resolve_bytecode_dependents(
    diagnosis: &mut CrashDiagnosis,
    instance_dir: &Path,
    mods_dir: &Path,
    index: &ModIndex,
) {
    enum ScanKind {
        Symbol {
            symbol: String,
            excludes: &'static [&'static str],
        },
        BaseModDiff {
            base_jars: Vec<PathBuf>,
            prefixes: &'static [&'static str],
            excludes: &'static [&'static str],
            fallback_symbol: String,
        },
    }

    let targets: Vec<(usize, ScanKind)> = diagnosis
        .findings
        .iter()
        .enumerate()
        .filter_map(|(idx, f)| {
            let symbol = f.values.get("symbol")?.clone();
            match f.rule.as_str() {
                "create6_addon_incompatible" => {
                    let mut base_jars = Vec::new();
                    for id in ["create", "flywheel"] {
                        if let Some(jar) = index.by_id(id) {
                            base_jars.push(instance_dir.join(&jar.file));
                        }
                    }
                    Some((
                        idx,
                        ScanKind::BaseModDiff {
                            base_jars,
                            prefixes: &[
                                "com/simibubi/create/",
                                "com/jozufozu/flywheel/",
                                "dev/engine_room/flywheel/",
                                "net/createmod/",
                            ],
                            excludes: &["create", "flywheel"],
                            fallback_symbol: symbol,
                        },
                    ))
                }
                "epicfight_addon_incompatible" => {
                    let base_jars = index
                        .by_id("epicfight")
                        .map(|jar| vec![instance_dir.join(&jar.file)])
                        .unwrap_or_default();
                    Some((
                        idx,
                        ScanKind::BaseModDiff {
                            base_jars,
                            prefixes: &["yesman/epicfight/"],
                            excludes: &["epicfight"],
                            fallback_symbol: symbol,
                        },
                    ))
                }
                "azurelib_addon_incompatible" => {
                    let base_jars = index
                        .by_id("azurelib")
                        .map(|jar| vec![instance_dir.join(&jar.file)])
                        .unwrap_or_default();
                    Some((
                        idx,
                        ScanKind::BaseModDiff {
                            base_jars,
                            prefixes: &["mod/azure/azurelib/"],
                            excludes: &["azurelib"],
                            fallback_symbol: symbol,
                        },
                    ))
                }
                "missing_class" if !f.values.contains_key("mod_file") => {
                    Some((
                        idx,
                        ScanKind::Symbol {
                            symbol,
                            excludes: &[],
                        },
                    ))
                }
                _ => None,
            }
        })
        .collect();

    if targets.is_empty() {
        return;
    }

    let mods_dir = mods_dir.to_path_buf();
    let results: Vec<(usize, Vec<(String, String)>)> =
        tokio::task::spawn_blocking(move || {
            targets
                .into_iter()
                .map(|(idx, kind)| {
                    let hits: Vec<(String, String)> = match kind {
                        ScanKind::BaseModDiff {
                            base_jars,
                            prefixes,
                            excludes,
                            fallback_symbol,
                        } => {
                            let mut addons: Vec<(String, String)> =
                                crash_culprits::find_incompatible_addons(
                                    &mods_dir, &base_jars, prefixes, excludes,
                                    8,
                                )
                                .into_iter()
                                .map(|a| (a.file, a.name))
                                .collect();
                            if addons.is_empty() {
                                addons = crash_culprits::find_referencing_mods(
                                    &mods_dir,
                                    &fallback_symbol,
                                    excludes,
                                    6,
                                )
                                .into_iter()
                                .map(|r| (r.file, r.name))
                                .collect();
                            }
                            addons
                        }
                        ScanKind::Symbol { symbol, excludes } => {
                            crash_culprits::find_referencing_mods(
                                &mods_dir, &symbol, excludes, 6,
                            )
                            .into_iter()
                            .map(|r| (r.file, r.name))
                            .collect()
                        }
                    };
                    (idx, hits)
                })
                .collect()
        })
        .await
        .unwrap_or_default();

    for (idx, hits) in results {
        if hits.is_empty() {
            continue;
        }
        let Some(finding) = diagnosis.findings.get_mut(idx) else {
            continue;
        };
        let names: Vec<&str> = hits.iter().map(|(_, n)| n.as_str()).collect();
        finding
            .values
            .insert("referencing_mods".into(), names.join(", "));
        if hits.len() == 1 && !finding.values.contains_key("mod_file") {
            finding.values.insert("mod_file".into(), hits[0].0.clone());
            finding.values.insert("mod_name".into(), hits[0].1.clone());
        }
    }
}

/// Native equivalent of `jdeps`: finds all installed mods in `instance_id`
/// whose `.class` bytecode references `symbol` (class or package prefix).
pub async fn find_class_dependents(
    instance_id: &str,
    symbol: &str,
) -> crate::Result<Vec<crash_culprits::ModClassReference>> {
    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Ok(Vec::new());
    };
    let mods_dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path)
        .join("mods");
    let symbol = symbol.to_string();
    let hits = tokio::task::spawn_blocking(move || {
        crash_culprits::find_referencing_mods(&mods_dir, &symbol, &[], 20)
    })
    .await
    .unwrap_or_default();
    Ok(hits)
}

#[derive(Serialize, Debug)]
pub struct CrashBundleFile {
    pub kind: CrashSourceKind,
    pub name: String,
    pub content: crate::api::logs::CensoredString,
}

/// Collects all logs related to the latest crash of an instance (crash report,
/// `hs_err`, `latest.log`, `launcher_log.txt`, and an enabled-mods summary),
/// scrubbed through `CensoredString::censor_with_yggdrasil` so session tokens, usernames,
/// and Ely.by credentials are never leaked when uploading to mclo.gs.
pub async fn collect_crash_logs(
    instance_id: &str,
) -> crate::Result<Vec<CrashBundleFile>> {
    use crate::api::logs::CensoredString;
    use crate::prelude::Credentials;
    use crate::state::ElyCredentials;

    let state = State::get().await?;
    let Some(context) =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await?
    else {
        return Ok(Vec::new());
    };
    let credentials: Vec<Credentials> = Credentials::get_all(&state.pool)
        .await?
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    let ely_credentials = ElyCredentials::get_all(&state.pool).await?;
    let yggdrasil_tokens =
        crate::yggdrasil_auth::redaction_tokens(&state.pool).await?;
    let censor = |text: String| {
        CensoredString::censor_with_yggdrasil(
            text,
            &credentials,
            &ely_credentials,
            &yggdrasil_tokens,
        )
    };

    let instance_path = context.instance.path.clone();
    let instance_dir = state.directories.instances_dir().join(&instance_path);
    let logs_dir = state.directories.instance_logs_dir(&instance_path);
    let crash_reports_dir = state.directories.crash_reports_dir(&instance_path);

    let launcher_log = logs_dir.join("launcher_log.txt");
    let latest_log = logs_dir.join("latest.log");
    let mut bundle = Vec::new();
    let mut run_started = None;

    let launcher_text = if launcher_log.is_file() {
        let tail = read_part(&launcher_log, ReadFrom::End(LOG_TAIL_BYTES))
            .await
            .ok();
        run_started = tail.as_deref().and_then(run_start);
        if run_started.is_none()
            && let Ok(header) =
                read_part(&launcher_log, ReadFrom::Start(4096)).await
        {
            run_started = run_start(&header);
        }
        tail
    } else {
        None
    };

    let anchor = if launcher_log.is_file() {
        Some(modified_seconds(&launcher_log).await)
    } else if latest_log.is_file() {
        Some(modified_seconds(&latest_log).await)
    } else {
        None
    };

    if let Some(report) = newest_file(&crash_reports_dir, |name| {
        name.starts_with("crash-") && name.ends_with(".txt")
    })
    .await
        && is_same_run(&report, anchor, run_started).await
        && let Ok(content) =
            read_part(&report, ReadFrom::Start(LOG_TAIL_BYTES)).await
        && !content.trim().is_empty()
    {
        bundle.push(CrashBundleFile {
            kind: CrashSourceKind::CrashReport,
            name: report.file_name().map_or_else(
                || "crash-report.txt".into(),
                |n| n.to_string_lossy().into(),
            ),
            content: censor(content),
        });
    }

    if let Some(jvm_error) = newest_file(&instance_dir, |name| {
        name.starts_with("hs_err_pid") && name.ends_with(".log")
    })
    .await
        && is_same_run(&jvm_error, anchor, run_started).await
        && let Ok(content) =
            read_part(&jvm_error, ReadFrom::Start(JVM_ERROR_HEAD_BYTES)).await
        && !content.trim().is_empty()
    {
        bundle.push(CrashBundleFile {
            kind: CrashSourceKind::JvmError,
            name: jvm_error.file_name().map_or_else(
                || "hs_err.log".into(),
                |n| n.to_string_lossy().into(),
            ),
            content: censor(content),
        });
    }

    if latest_log.is_file()
        && is_same_run(&latest_log, anchor, run_started).await
        && let Ok(content) =
            read_part(&latest_log, ReadFrom::End(LOG_TAIL_BYTES)).await
        && !content.trim().is_empty()
    {
        bundle.push(CrashBundleFile {
            kind: CrashSourceKind::Log,
            name: "latest.log".to_string(),
            content: censor(content),
        });
    }

    if let Some(content) = launcher_text
        && !content.trim().is_empty()
    {
        bundle.push(CrashBundleFile {
            kind: CrashSourceKind::LauncherLog,
            name: "launcher_log.txt".to_string(),
            content: censor(content),
        });
    }

    let mods = enabled_mod_files(&instance_dir.join("mods")).await;
    if !mods.is_empty() {
        let mut modlist = format!(
            "Instance: {} ({} {})\nEnabled mods ({}):\n",
            context.instance.name,
            context.applied_content_set.loader.as_str(),
            context.applied_content_set.game_version,
            mods.len()
        );
        for m in &mods {
            modlist.push_str(m);
            modlist.push('\n');
        }
        bundle.push(CrashBundleFile {
            kind: CrashSourceKind::Log,
            name: "modlist.txt".to_string(),
            content: censor(modlist),
        });
    }

    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules_matching(text: &str, kind: CrashSourceKind) -> Vec<String> {
        findings_in(text, kind, "test")
            .into_iter()
            .map(|finding| finding.rule)
            .collect()
    }

    #[test]
    fn sandbox_forge_bootstrap_requires_sandbox_evidence() {
        let stack = "UnionFileSystem$NoSuchFileException: /META-INF/versions\n at BootstrapLauncher.main";
        let sandbox = format!(
            "Authentication server: http://127.0.0.1/sandbox-yggdrasil/example/\n{stack}"
        );
        assert!(
            rules_matching(&sandbox, CrashSourceKind::LauncherLog)
                .iter()
                .any(|rule| rule == "sandbox_forge_bootstrap")
        );
        assert!(
            !rules_matching(stack, CrashSourceKind::LauncherLog)
                .iter()
                .any(|rule| rule == "sandbox_forge_bootstrap")
        );
    }

    #[test]
    fn every_rule_pattern_compiles() {
        assert_eq!(COMPILED.len(), RULES.len());
    }

    #[test]
    fn a_mod_list_is_not_a_diagnosis() {
        // What a perfectly healthy NeoForge run looks like: Connector installed
        // for something else, and the official builds of the rendering mods
        // beside it. Naming Connector here is what the rule used to do, and it
        // sent people to replace mods that were doing their job.
        let text = "[12:00:01] [main/INFO]: Loading 214 mods:\n\t- connectormod 1.0\n\t- sodium 0.6.0+mc1.21.1-neoforge\n\t- iris 1.8.0+mc1.21.1-neoforge\n[12:00:44] [Render thread/ERROR]: java.lang.OutOfMemoryError: Java heap space";
        let matched = rules_matching(text, CrashSourceKind::Log);

        assert!(!matched.contains(&"connector_fabric_mod".to_string()));
        assert!(matched.contains(&"out_of_memory_heap".to_string()));
    }

    #[test]
    fn connector_is_named_when_it_is_the_one_that_failed() {
        let text = "[12:00:03] [main/ERROR]: Connector failed to transform mod file sodium-fabric.jar\ndev.su5ed.sinytra.connector.ConnectorException: no";
        assert!(
            rules_matching(text, CrashSourceKind::Log)
                .contains(&"connector_fabric_mod".to_string())
        );
    }

    #[test]
    fn a_heap_that_ran_out_is_named() {
        let text = "[15:04:22] [Render thread/ERROR]: java.lang.OutOfMemoryError: Java heap space";
        assert!(
            rules_matching(text, CrashSourceKind::Log)
                .contains(&"out_of_memory_heap".to_string())
        );
    }

    #[test]
    fn a_missing_fabric_dependency_names_both_mods() {
        let text = "Incompatible mods found!\n\t- Mod 'Sodium' (sodium) 0.5.3 requires any version of fabric-api, which is missing!";
        let findings = findings_in(text, CrashSourceKind::Log, "latest.log");
        let finding = findings
            .iter()
            .find(|finding| finding.rule == "fabric_missing_dependency")
            .expect("the missing dependency should have been recognised");

        assert_eq!(finding.values["mod_name"], "Sodium");
        assert_eq!(finding.values["mod_id"], "sodium");
        assert_eq!(finding.values["dependency"], "fabric-api");
    }

    #[test]
    fn forge_distinguishes_a_missing_mod_from_the_wrong_version() {
        let text = concat!(
            "Mod ID: 'embeddium', Requested by: 'oculus', Expected range: '[0.3,)', Actual version: '[MISSING]'\n",
            "Mod ID: 'create', Requested by: 'addon', Expected range: '[6,)', Actual version: '0.5.1'\n",
        );
        let findings = findings_in(text, CrashSourceKind::Log, "latest.log");
        let missing = findings
            .iter()
            .find(|finding| finding.rule == "forge_missing_dependency")
            .unwrap();
        let incompatible = findings
            .iter()
            .find(|finding| finding.rule == "neoforge_dependency_version")
            .unwrap();
        assert_eq!(missing.values["dependency"], "embeddium");
        assert_eq!(incompatible.values["dependency"], "create");
        assert_eq!(incompatible.values["actual"], "0.5.1");
    }

    #[test]
    fn mixin_warnings_do_not_replace_the_fatal_stack_trace() {
        let text = concat!(
            "[12:00:00] [Render thread/ERROR]: Unhandled error\n",
            "Caused by: java.lang.NoClassDefFoundError: example/required/RequiredClass\n",
            "\tat example.Game.load(Game.java:1)\n",
            "[12:00:01] [Render thread] [another.mod/WARN]: Mixin apply failed for optional.mixins.json\n",
            "Caused by: java.lang.NoClassDefFoundError: optional/optional/OptionalClass\n",
            "\tat optional.Game.load(Game.java:1)\n",
        );
        let findings =
            findings_in(text, CrashSourceKind::LauncherLog, "launcher_log.txt");
        assert!(
            !findings
                .iter()
                .any(|finding| finding.rule == "mixin_failed")
        );
        let missing = findings
            .iter()
            .find(|finding| finding.rule == "missing_class")
            .unwrap();
        assert_eq!(missing.values["symbol"], "example/required/RequiredClass");

        let fatal_mixin = text.replace("/WARN]", "/ERROR]");
        assert!(
            rules_matching(&fatal_mixin, CrashSourceKind::LauncherLog)
                .contains(&"mixin_failed".to_string())
        );
    }

    #[test]
    fn a_java_that_is_too_old_reports_both_versions() {
        let text = "java.lang.UnsupportedClassVersionError: com/example/Mod has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0";
        let findings = findings_in(text, CrashSourceKind::Log, "latest.log");
        let finding = findings
            .iter()
            .find(|finding| finding.rule == "java_too_old")
            .expect("the version mismatch should have been recognised");

        assert_eq!(finding.values["class_version"], "65");
        assert_eq!(finding.values["runtime_version"], "61");
    }

    #[test]
    fn a_driver_is_only_blamed_in_the_jvms_own_report() {
        let text = "# Problematic frame:\n# C  [nvoglv64.dll+0x8ad2f0]\n";

        assert!(
            rules_matching(text, CrashSourceKind::JvmError)
                .contains(&"gpu_driver_nvidia".to_string())
        );
        assert!(
            !rules_matching(text, CrashSourceKind::Log)
                .contains(&"gpu_driver_nvidia".to_string())
        );
    }

    #[test]
    fn loaded_driver_dll_in_hs_err_dynamic_libraries_is_not_blamed() {
        let text = concat!(
            "# A fatal error has been detected by the Java Runtime Environment:\n",
            "# Problematic frame:\n",
            "# V  [jvm.dll+0x4a210]\n",
            "#\n",
            "Dynamic libraries:\n",
            "0x00007ff00000 - 0x00007ff10000 C:\\Windows\\System32\\nvoglv64.dll\n",
            "0x00007ff20000 - 0x00007ff30000 C:\\Windows\\System32\\atio6axx.dll\n",
            "0x00007ff40000 - 0x00007ff50000 C:\\Windows\\System32\\OpenAL32.dll\n",
        );
        let matched = rules_matching(text, CrashSourceKind::JvmError);
        assert!(matched.contains(&"jvm_itself_failed".to_string()));
        assert!(!matched.contains(&"gpu_driver_nvidia".to_string()));
        assert!(!matched.contains(&"gpu_driver_amd".to_string()));
        assert!(!matched.contains(&"native_audio".to_string()));
    }

    #[test]
    fn null_frame_only_blames_gpu_driver_with_ngl_multi_draw() {
        let generic_null = concat!(
            "# Problematic frame:\n",
            "# C  0x0000000000000000\n",
            "\nJava frames:\n",
            "j  com.example.Native.call()V+0\n",
        );
        assert!(
            !rules_matching(generic_null, CrashSourceKind::JvmError)
                .contains(&"gpu_driver_generic".to_string())
        );

        let gpu_null = concat!(
            "# Problematic frame:\n",
            "# C  0x0000000000000000\n",
            "\nJava frames:\n",
            "j  org.lwjgl.opengl.GL32C.nglMultiDrawElementsBaseVertex(IJIJIJ)V+0\n",
        );
        assert!(
            rules_matching(gpu_null, CrashSourceKind::JvmError)
                .contains(&"gpu_driver_generic".to_string())
        );
    }

    #[test]
    fn missing_dependencies_header_does_not_trigger_language_provider_mismatch()
    {
        let text = "Missing or unsupported mandatory dependencies:\n\tMod ID: 'embeddium', Requested by: 'oculus', Expected range: '[0.3,)', Actual version: '[MISSING]'";
        let matched = rules_matching(text, CrashSourceKind::Log);
        assert!(matched.contains(&"forge_missing_dependency".to_string()));
        assert!(!matched.contains(&"language_provider_mismatch".to_string()));
    }

    #[test]
    fn optifine_class_not_found_probe_does_not_blame_optifine() {
        let text = "[12:00:00] [main/ERROR]: java.lang.ClassNotFoundException: net.optifine.Config";
        assert!(
            !rules_matching(text, CrashSourceKind::Log)
                .contains(&"optifine_present".to_string())
        );
    }

    #[test]
    fn warn_level_forge_log_entries_are_ignored_for_error_only_rules() {
        let text = concat!(
            "[30Sep2025 17:38:33.221] [main/WARN] [mixin/]: Mixin apply failed for optional.mixins.json\n",
            "[30Sep2025 17:38:33.225] [main/WARN] [net.minecraftforge.fml/]: java.util.zip.ZipException: zip END header not found\n",
            "[30Sep2025 17:38:33.230] [main/WARN] [net.minecraftforge.fml/]: Duplicate mod id found in jarjar\n",
        );
        let matched = rules_matching(text, CrashSourceKind::Log);
        assert!(!matched.contains(&"mixin_failed".to_string()));
        assert!(!matched.contains(&"corrupted_archive".to_string()));
        assert!(!matched.contains(&"duplicate_mods".to_string()));
    }

    #[test]
    fn finish_suppresses_redundant_generic_findings() {
        let text = concat!(
            "# Problematic frame:\n",
            "# C  [nvoglv64.dll+0x8ad2f0]\n",
            "#  EXCEPTION_ACCESS_VIOLATION (0xc0000005)\n",
        );
        let diagnosis =
            analyze_text(text, CrashSourceKind::JvmError, "hs_err_pid1.log");
        let rules: Vec<&str> =
            diagnosis.findings.iter().map(|f| f.rule.as_str()).collect();
        assert!(rules.contains(&"gpu_driver_nvidia"));
        assert!(!rules.contains(&"jvm_problematic_frame"));
    }

    #[test]
    fn new_crash_assistant_rules_match_cleanly() {
        let gml = "at org.groovymc.gml.mappings.MappingsProvider.downloadFile(MappingsProvider.groovy:120)";
        assert!(
            rules_matching(gml, CrashSourceKind::CrashReport)
                .contains(&"groovy_mod_loader_ipv6".to_string())
        );

        let mixin_java = "[12:00:00] [main/ERROR]: Caused by: java.lang.IllegalArgumentException: The requested compatibility level JAVA_21 could not be set. Level is not supported by the active JRE or ASM version";
        assert!(
            rules_matching(mixin_java, CrashSourceKind::Log)
                .contains(&"mixin_java_version".to_string())
        );

        let forge_gl = "[30Sep2025 17:38:33.221] [pool-2-thread-1/INFO] [EARLYDISPLAY/]: GL info: AMD Radeon(TM) Graphics GL version 4.6.0";
        let findings =
            findings_in(forge_gl, CrashSourceKind::Log, "latest.log");
        let gpu = findings
            .iter()
            .find(|f| f.rule == "integrated_gpu_in_use")
            .expect("Forge GL info line should be parsed");
        assert_eq!(gpu.values["renderer"], "AMD Radeon(TM) Graphics");

        let page_file_hs_err = concat!(
            "# There is insufficient memory for the Java Runtime Environment to continue.\n",
            "Memory: 4k page, system-wide physical 16384M (1200M free)\n",
            "TotalPageFile size 16384M (AvailPageFile size 400M)\n",
        );
        let oom = findings_in(
            page_file_hs_err,
            CrashSourceKind::JvmError,
            "hs_err_pid1.log",
        );
        let oom_finding = oom
            .iter()
            .find(|f| f.rule == "out_of_memory_system")
            .expect("insufficient memory should match");
        assert_eq!(
            oom_finding
                .values
                .get("page_file_disabled")
                .map(String::as_str),
            Some("true")
        );

        let corrupted_mixin = concat!(
            "org.spongepowered.asm.launch.MixinInitialisationError: Error initialising mixin config broken.mixins.json\n",
            "Caused by: java.lang.IllegalArgumentException: The specified resource 'broken.mixins.json' was invalid or could not be read\n",
        );
        assert!(
            rules_matching(corrupted_mixin, CrashSourceKind::Log)
                .contains(&"mixin_config_corrupted".to_string())
        );
    }

    #[test]
    fn startup_only_rules_are_suppressed_after_game_launched() {
        let log = concat!(
            "[12:00:01] [main/ERROR]: Found duplicate mods: stray\n",
            "[12:00:10] [Render thread/INFO]: Sound engine started\n",
            "[12:05:00] [Render thread/ERROR]: java.lang.OutOfMemoryError: Java heap space\n",
        );
        let mut diagnosis = CrashDiagnosis {
            findings: findings_in(log, CrashSourceKind::Log, "latest.log"),
            ..CrashDiagnosis::default()
        };
        let texts = [(
            CrashSourceKind::Log,
            "latest.log".to_string(),
            log.to_string(),
        )];
        attribute(&mut diagnosis, &texts, &ModIndex::default(), None, true);
        let rules: Vec<&str> =
            diagnosis.findings.iter().map(|f| f.rule.as_str()).collect();
        assert!(!rules.contains(&"duplicate_mods"));
        assert!(rules.contains(&"out_of_memory_heap"));
    }

    #[test]
    fn installed_mods_do_not_override_the_actual_crash() {
        let index = ModIndex {
            jars: [
                ("create", "6.0.0"),
                ("railways", "1.6.9"),
                ("connectormod", "1.0"),
                ("sodium", "0.5.11"),
                ("ctov", "3.0"),
                ("rubidium", "0.7"),
            ]
            .into_iter()
            .map(|(id, version)| {
                let mut jar = crash_culprits::ModJar::default();
                jar.file = format!("mods/{id}.jar");
                jar.name = id.to_string();
                jar.ids.push(id.to_string());
                jar.version = Some(version.to_string());
                jar.is_fabric_only = id == "sodium";
                jar
            })
            .collect(),
            ..ModIndex::default()
        };
        let context = InstanceContext {
            loader: ModLoader::Forge,
            game_version: "1.20.1".into(),
            loader_version: None,
        };
        for (log, expected_rule) in [
            (
                "java.lang.OutOfMemoryError: Java heap space",
                "out_of_memory_heap",
            ),
            (
                "Connector failed to transform mod file sodium.jar",
                "connector_incompatible_fabric_mod",
            ),
            (
                "Connector failed to transform mod file another.jar",
                "connector_fabric_mod",
            ),
            (
                "Mod ID: 'create', Requested by: 'railways', Expected range: '[6,)', Actual version: '0.5.1'",
                "neoforge_dependency_version",
            ),
        ] {
            let mut diagnosis =
                analyze_text(log, CrashSourceKind::Log, "latest.log");
            let texts =
                [(CrashSourceKind::Log, "latest.log".into(), log.into())];
            attribute(&mut diagnosis, &texts, &index, Some(&context), true);
            finish(&mut diagnosis);
            assert_eq!(diagnosis.findings.len(), 1, "{log}: {diagnosis:?}");
            assert_eq!(diagnosis.findings[0].rule, expected_rule, "{log}");
        }
    }

    #[test]
    fn a_rule_that_needs_a_second_signal_waits_for_it() {
        let quiet = "[12:00:00] [main/INFO]: Loading OptiFine_1.20.1_HD_U_I6";
        let crashed = "[12:00:00] [main/ERROR]: java.lang.RuntimeException: boom\n\tat net.optifine.shaders.Shaders.init(Shaders.java:10)";

        assert!(
            !rules_matching(quiet, CrashSourceKind::Log)
                .contains(&"optifine_present".to_string())
        );
        assert!(
            rules_matching(crashed, CrashSourceKind::Log)
                .contains(&"optifine_present".to_string())
        );
    }

    #[test]
    fn the_worst_finding_is_the_first_one() {
        let text = "Description: Rendering overlay\njava.lang.OutOfMemoryError: Java heap space";
        let diagnosis =
            analyze_text(text, CrashSourceKind::CrashReport, "crash.txt");

        assert_eq!(diagnosis.findings[0].rule, "out_of_memory_heap");
        assert_eq!(diagnosis.findings[0].severity, CrashSeverity::Critical);
    }

    #[test]
    fn a_rule_speaks_once_per_diagnosis() {
        let text = "java.util.zip.ZipException: zip END header not found\njava.util.zip.ZipException: error in opening zip file";
        let diagnosis = analyze_text(text, CrashSourceKind::Log, "latest.log");

        assert_eq!(
            diagnosis
                .findings
                .iter()
                .filter(|finding| finding.rule == "corrupted_archive")
                .count(),
            1
        );
    }

    #[test]
    fn evidence_is_the_line_the_rule_read() {
        let text = "[15:04:22] [main/INFO]: starting\n[15:04:23] [main/ERROR]: java.lang.OutOfMemoryError: Java heap space\n[15:04:24] [main/INFO]: stopping";
        let diagnosis = analyze_text(text, CrashSourceKind::Log, "latest.log");

        assert_eq!(
            diagnosis.findings[0].evidence,
            "[15:04:23] [main/ERROR]: java.lang.OutOfMemoryError: Java heap space"
        );
    }

    #[test]
    fn a_game_windows_closed_for_not_responding_is_named() {
        let log = "[12:00:00] [main/INFO]: Loading world\n\n# Process exited with status: exit code: 0xcfffffff\n";
        assert!(
            rules_matching(log, CrashSourceKind::LauncherLog)
                .contains(&"exit_not_responding".to_string())
        );

        let exit = exit_of(log).expect("the exit line should be read");
        assert!(exit.crashed());
        assert_eq!(exit.status, "exit code: 0xcfffffff");
    }

    #[test]
    fn a_run_the_player_stopped_is_not_a_crash() {
        let log = "[12:00:00] [main/INFO]: Loading world\n\n# Stopped from the launcher\n\n# Process exited with status: signal: 9 (SIGKILL)\n";

        assert!(rules_matching(log, CrashSourceKind::LauncherLog).is_empty());
        assert!(
            !exit_of(log)
                .expect("the exit line should be read")
                .crashed()
        );
    }

    #[test]
    fn a_clean_exit_is_success() {
        for status in ["exit code: 0", "exit status: 0", "exitcode=0"] {
            let log = format!("# Process exited with status: {status}\n");
            let exit = exit_of(&log).expect("the exit line should be read");
            assert!(exit.success && !exit.crashed(), "{status}");
        }

        let exit = exit_of("# Process exited with status: exitcode=1\n")
            .expect("the exit line should be read");
        assert!(exit.crashed());
    }

    #[test]
    fn a_sodium_warning_after_shutdown_is_not_a_crash() {
        let log = concat!(
            "[22:06:00] [Render thread] [net.minecraft.client.Minecraft/INFO]: Stopping!\r\n",
            "WARNING: sun.misc.Unsafe::putFloat has been called by net.caffeinemc.mods.sodium.api.memory.MemoryIntrinsics\r\n",
            "\r\n# Process exited with status: exitcode=1\r\n",
        );
        assert!(rules_matching(log, CrashSourceKind::LauncherLog).is_empty());
        let exit = exit_of(log).unwrap();
        assert!(is_graceful_shutdown(&exit, log));

        let failed = log.replace(
            "WARNING: sun.misc.Unsafe::putFloat",
            "[22:06:01] [Render thread/ERROR]: Failed to save world. Unsafe::putFloat",
        );
        assert!(!is_graceful_shutdown(&exit, &failed));
        assert!(
            rules_matching(
                "Mod Oculus requires Embeddium 0.3.0 or above",
                CrashSourceKind::LauncherLog,
            )
            .contains(&"oculus_without_embeddium".to_string())
        );
    }

    #[test]
    fn an_exit_code_and_a_log_hint_do_not_confirm_a_crash() {
        let diagnosis = |text| CrashDiagnosis {
            exit: exit_of(text),
            findings: findings_in(
                text,
                CrashSourceKind::LauncherLog,
                "launcher_log.txt",
            ),
            ..CrashDiagnosis::default()
        };
        let generic = "# Process exited with status: exitcode=1";
        let hint = format!("Mod Oculus requires Embeddium\n{generic}");
        let with_hint = diagnosis(&hint);
        assert!(!with_hint.findings.is_empty());
        assert!(!confirmed_crash(&with_hint, false, false));
        assert!(confirmed_crash(&diagnosis(generic), true, false));
        let fatal = format!(
            "Exception in thread \"main\" java.lang.IllegalStateException\n{generic}"
        );
        assert!(FATAL_LOG_LINE.is_match(&fatal));
        assert!(confirmed_crash(&diagnosis(&fatal), false, true));

        let signal = "# Process exited with status: signal: 11 (SIGSEGV)";
        assert!(confirmed_crash(&diagnosis(signal), false, false));
        let stopped = format!("{STOPPED_FROM_LAUNCHER}\n{signal}");
        assert!(!confirmed_crash(&diagnosis(&stopped), true, true));
    }

    #[test]
    fn crash_files_from_before_the_latest_launch_are_excluded() {
        let header = "# Minecraft launcher log started at 2026-12-05 10:00:00\n# Minecraft launcher log started at 2026-12-05 10:01:00";
        let started = run_start(header).unwrap();
        let ended = started + 30;
        assert!(!belongs_to_run(started - 1, Some(ended), Some(started)));
        assert!(belongs_to_run(started, Some(ended), Some(started)));
        assert!(!belongs_to_run(
            ended + SAME_RUN_SECONDS + 1,
            Some(ended),
            Some(started),
        ));
        assert!(belongs_to_run(started - 1, Some(ended), None));
    }

    #[test]
    fn a_missing_class_from_another_mod_is_named_and_the_games_is_not() {
        let addon = "java.lang.NoClassDefFoundError: com/simibubi/create/content/kinetics/base/KineticBlock\n\tat com.example.addon.Belt.<init>(Belt.java:1)";
        let diagnosis = analyze_text(addon, CrashSourceKind::Log, "latest.log");
        let finding = diagnosis
            .findings
            .iter()
            .find(|finding| finding.rule == "missing_class")
            .expect("the missing class should have been recognised");
        assert_eq!(
            finding.values["symbol"],
            "com/simibubi/create/content/kinetics/base/KineticBlock"
        );

        let vanilla = "java.lang.NoSuchMethodError: 'void net.minecraft.world.level.Level.tick()'\n\tat com.example.mod.Ticker.run(Ticker.java:1)";
        let rules: Vec<String> =
            analyze_text(vanilla, CrashSourceKind::Log, "latest.log")
                .findings
                .into_iter()
                .map(|finding| finding.rule)
                .collect();
        assert!(rules.contains(&"mod_for_other_version".to_string()));
        assert!(!rules.contains(&"missing_class".to_string()));
    }

    #[test]
    fn a_class_a_mod_only_checked_for_is_not_the_crash() {
        // A mod asking whether Xaero's Minimap is installed, early in a 1.7.10
        // log, and the crash that actually ended the run at the bottom.
        let log = "[10:00:01] [Client thread/INFO]: Looking for Xaero's Minimap\njava.lang.ClassNotFoundException: xaero.minimap.XaeroMinimap\n\tat java.net.URLClassLoader.findClass(URLClassLoader.java:1)\n\tat com.example.compat.Probe.check(Probe.java:2)\n[10:12:47] [Server thread/ERROR]: Encountered an unexpected exception\njava.lang.NullPointerException\n\tat com.uky.graves.GraveHandler.onTick(GraveHandler.java:3)\n";
        let rules: Vec<String> =
            analyze_text(log, CrashSourceKind::LauncherLog, "launcher_log.txt")
                .findings
                .into_iter()
                .map(|finding| finding.rule)
                .collect();

        assert!(!rules.contains(&"missing_class".to_string()));
    }

    #[test]
    fn one_line_is_one_finding() {
        let text = "Missing or unsupported mandatory dependencies:\n\tMod ID: 'minecraft', Requested by: 'create', Expected range: '[1.20.1]', Actual version: '[MISSING]'";
        let rules: Vec<String> =
            analyze_text(text, CrashSourceKind::Log, "latest.log")
                .findings
                .into_iter()
                .map(|finding| finding.rule)
                .collect();

        assert!(rules.contains(&"install_incomplete".to_string()));
        assert!(!rules.contains(&"forge_missing_dependency".to_string()));
    }

    #[test]
    fn a_bigger_pack_is_given_more_memory() {
        assert_eq!(recommended_memory_mb(40), 4096);
        assert_eq!(recommended_memory_mb(150), 6144);
        assert_eq!(recommended_memory_mb(250), 8192);
        assert_eq!(recommended_memory_mb(400), 10240);
    }

    #[test]
    fn nothing_recognised_is_no_findings_at_all() {
        let text = "[15:04:22] [main/INFO]: Stopping!";
        assert!(
            analyze_text(text, CrashSourceKind::Log, "latest.log").is_empty()
        );
    }

    #[test]
    fn ticking_entity_and_block_entity_are_extracted_from_crash_report() {
        let report = concat!(
            "---- Minecraft Crash Report ----\n",
            "Description: Ticking entity\n\n",
            "-- Entity being ticked --\n",
            "Details:\n",
            "\tEntity Type: minecraft:zombie (net.minecraft.world.entity.monster.Zombie)\n",
            "\tEntity's Exact location: 120.50, 64.00, -45.25\n",
            "-- System Details --\n",
        );
        let findings =
            findings_in(report, CrashSourceKind::CrashReport, "crash-2026.txt");
        let entity = findings
            .iter()
            .find(|f| f.rule == "erroring_entity")
            .expect("erroring_entity should be extracted");
        assert!(entity.values["entity"].contains("minecraft:zombie"));
        assert_eq!(entity.values["location"], "120.50, 64.00, -45.25");
    }

    #[test]
    fn ferritecore_repair_preserves_comments_and_sets_the_root_option() {
        let config = "# populateNeighborTable controls compatibility\n[other]\nvalue = 1\n";
        let updated = ferritecore_config_with_neighbor_table(config).unwrap();
        assert_eq!(updated, format!("populateNeighborTable = true\n{config}"));
        let disabled = "populateNeighborTable = false # manual choice\n";
        assert_eq!(
            ferritecore_config_with_neighbor_table(disabled).unwrap(),
            "populateNeighborTable = true # manual choice\n",
        );
        assert!(ferritecore_config_with_neighbor_table("malformed =").is_err());
    }

    #[tokio::test]
    async fn repairs_keep_backup_names_and_validate_nested_paths() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("mods");
        tokio::fs::create_dir(&mods).await.unwrap();
        let jar = mods.join("mod.jar");
        tokio::fs::write(&jar, []).await.unwrap();
        validate_repair_path(temp.path(), &temp.path().join("mods/mod.jar"))
            .await
            .unwrap();
        tokio::fs::write(unique_suffixed_path(&jar, ".disabled").unwrap(), [])
            .await
            .unwrap();
        assert_eq!(
            unique_suffixed_path(&jar, ".disabled").unwrap(),
            mods.join("mod.1.jar.disabled"),
        );
    }

    #[test]
    fn config_path_guard_rejects_traversal_and_non_configs() {
        assert!(is_safe_config_relative_path("config/create-client.toml"));
        assert!(is_safe_config_relative_path(
            "saves/MyWorld/serverconfig/create-server.toml"
        ));
        assert!(!is_safe_config_relative_path("../secrets.toml"));
        assert!(!is_safe_config_relative_path("mods/sodium.jar"));
        assert!(!is_safe_config_relative_path("config/readme.txt"));
    }

    #[test]
    fn run_pid_reads_latest_process_id_from_launcher_log() {
        let log = "# Minecraft launcher log started at 2026-12-06 10:00:00\n# Process PID: 1234\n# Minecraft launcher log started at 2026-12-06 10:05:00\n# Process PID: 5678\n";
        assert_eq!(run_pid(log), Some(5678));
    }

    #[test]
    fn create_epicfight_and_azurelib_addon_rules_upgrade_when_base_mod_installed()
     {
        let mut index = ModIndex::default();
        for (file, name, id) in [
            ("mods/create.jar", "Create", "create"),
            ("mods/epicfight.jar", "Epic Fight", "epicfight"),
            ("mods/azurelib.jar", "AzureLib", "azurelib"),
        ] {
            let mut jar = crash_culprits::ModJar::default();
            jar.file = file.to_string();
            jar.name = name.to_string();
            jar.ids = vec![id.to_string()];
            index.jars.push(jar);
        }

        for (log, expected) in [
            (
                "java.lang.NoClassDefFoundError: com/simibubi/create/content/kinetics/base/KineticBlock\n\tat com.example.Addon.init(Addon.java:1)",
                "create6_addon_incompatible",
            ),
            (
                "java.lang.ClassNotFoundException: yesman.epicfight.api.animation.types.StaticAnimation\n\tat com.example.Addon.init(Addon.java:1)",
                "epicfight_addon_incompatible",
            ),
            (
                "java.lang.NoClassDefFoundError: mod/azure/azurelib/animatable/GeoItem\n\tat com.example.Addon.init(Addon.java:1)",
                "azurelib_addon_incompatible",
            ),
        ] {
            let mut diagnosis = CrashDiagnosis {
                findings: findings_in(log, CrashSourceKind::Log, "latest.log"),
                ..CrashDiagnosis::default()
            };
            let texts = [(
                CrashSourceKind::Log,
                "latest.log".to_string(),
                log.to_string(),
            )];
            attribute(&mut diagnosis, &texts, &index, None, true);
            assert!(
                diagnosis.findings.iter().any(|f| f.rule == expected),
                "expected {expected} for {log}"
            );
        }
    }
}
