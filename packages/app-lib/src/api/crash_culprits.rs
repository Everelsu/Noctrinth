//! Which installed mod a crash points at.
//!
//! A stack trace names classes, a mixin failure names a config file, a Fabric
//! mixin handler carries its mod's id in its own method name, and a loader
//! error names a mod id. None of those is something a player can find in their
//! mod list. This maps each onto the jar in `mods/` that holds it, so the
//! answer is a file that can be switched off rather than a name to go and
//! search for.
//!
//! Reading a jar's directory is cheap — the central directory sits at the end
//! of the file and nothing is decompressed but the small metadata files — so a
//! pack of a few hundred mods is indexed in well under a second.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

/// One jar in `mods/`, and what it answers for.
#[derive(Debug, Default)]
pub struct ModJar {
    /// Relative to the instance, as the content API names it: `mods/x.jar`.
    pub file: String,
    /// What the mod calls itself, or the file name when it does not say.
    pub name: String,
    pub ids: Vec<String>,
    /// Mod ids declared inside nested jar-in-jar archives. Kept separate from
    /// `ids` so shared bundled libraries never trigger duplicate-mod warnings.
    pub nested_ids: Vec<String>,
    /// Version of the primary mod declared in this jar, if known.
    pub version: Option<String>,
    /// True when this jar declares Fabric/Quilt metadata and no Forge/NeoForge
    /// metadata.
    pub is_fabric_only: bool,
    packages: HashSet<String>,
    mixin_configs: HashSet<String>,
}

#[derive(Debug, Default)]
pub struct ModIndex {
    pub jars: Vec<ModJar>,
    /// Jars that could not be opened as archives at all.
    pub broken: Vec<String>,
}

/// A mod the crash points at, and what gave it away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suspect {
    pub file: String,
    pub name: String,
    /// The class or handler in the trace that belongs to it.
    pub clue: String,
}

/// An installed mod JAR whose `.class` bytecode references a queried class or
/// package (native equivalent of `jdeps` dependency scanning).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModClassReference {
    pub file: String,
    pub name: String,
    pub referencing_class: String,
}

/// An addon JAR that references classes under a base mod's package namespace
/// which do not exist in the currently installed base mod JAR (native Rust port
/// of Crash Assistant's `DependenciesAnalysisGUIBase`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncompatibleAddon {
    pub file: String,
    pub name: String,
    pub missing_class: String,
}

/// Packages that are the game, a loader or a library everything shares. A
/// frame in one of these is where the crash passed through, not who caused it —
/// and Fabric API does sit in `mods/`, so it has to be named here.
const FRAMEWORK_PREFIXES: &[&str] = &[
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "com.sun.",
    "net.minecraft.",
    "com.mojang.",
    "net.minecraftforge.",
    "net.neoforged.",
    "net.fabricmc.",
    "org.quiltmc.",
    "org.spongepowered.",
    "cpw.mods.",
    "org.lwjgl.",
    "io.netty.",
    "com.google.",
    "org.apache.",
    "it.unimi.",
    "org.objectweb.",
    "com.llamalad7.",
    "org.slf4j.",
    "kotlin.",
    "kotlinx.",
    "scala.",
    "org.jetbrains.",
    "com.electronwill.",
    "oshi.",
    "com.github.benmanes.",
];

fn is_framework(class: &str) -> bool {
    FRAMEWORK_PREFIXES
        .iter()
        .any(|prefix| class.starts_with(prefix))
}

impl ModIndex {
    /// Reads every enabled jar in `mods_dir`. Blocking; run it off the runtime.
    pub fn read(mods_dir: &Path) -> ModIndex {
        let mut index = ModIndex::default();
        let Ok(entries) = std::fs::read_dir(mods_dir) else {
            return index;
        };

        let mut files: Vec<_> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension().is_some_and(|extension| extension == "jar")
            })
            .collect();
        files.sort();

        // A few hundred archives read one after another is seconds of disk
        // and inflating; spread over the cores it is a fraction of that.
        let workers = std::thread::available_parallelism()
            .map_or(4, |count| count.get())
            .min(8);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut read: Vec<(usize, Option<ModJar>)> =
            std::thread::scope(|scope| {
                let handles: Vec<_> = (0..workers)
                    .map(|_| {
                        scope.spawn(|| {
                            let mut done = Vec::new();
                            loop {
                                let at = next.fetch_add(
                                    1,
                                    std::sync::atomic::Ordering::Relaxed,
                                );
                                let Some(path) = files.get(at) else {
                                    return done;
                                };
                                done.push((at, read_jar(path)));
                            }
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|handle| handle.join().unwrap_or_default())
                    .collect()
            });
        read.sort_by_key(|(at, _)| *at);

        for (at, jar) in read {
            let file_name = files[at]
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            let relative = format!("mods/{file_name}");

            match jar {
                Some(mut jar) => {
                    if jar.name.is_empty() {
                        jar.name =
                            file_name.trim_end_matches(".jar").to_string();
                    }
                    jar.ids.sort();
                    jar.ids.dedup();
                    jar.nested_ids.sort();
                    jar.nested_ids.dedup();
                    jar.file = relative;
                    index.jars.push(jar);
                }
                None => index.broken.push(relative),
            }
        }

        index
    }

    pub fn by_id(&self, id: &str) -> Option<&ModJar> {
        self.jars
            .iter()
            .find(|jar| jar.ids.iter().any(|known| known == id))
            .or_else(|| {
                self.jars
                    .iter()
                    .find(|jar| jar.nested_ids.iter().any(|known| known == id))
            })
    }

    pub fn has_id(&self, id: &str) -> bool {
        self.by_id(id).is_some()
    }

    pub fn by_mixin_config(&self, config: &str) -> Option<&ModJar> {
        let config = config.rsplit('/').next().unwrap_or(config);
        self.jars
            .iter()
            .find(|jar| jar.mixin_configs.contains(config))
    }

    /// All jars whose classes belong to `package` (dotted or slash-separated).
    pub fn all_by_package(&self, package: &str) -> Vec<&ModJar> {
        let dotted = package.replace('/', ".");
        let trimmed = dotted.trim_end_matches('.');
        if trimmed.is_empty() {
            return Vec::new();
        }
        self.jars
            .iter()
            .filter(|jar| {
                jar.packages.contains(trimmed)
                    || jar.packages.iter().any(|pkg| {
                        pkg.starts_with(trimmed)
                            && pkg.as_bytes().get(trimmed.len()) == Some(&b'.')
                    })
            })
            .collect()
    }

    /// The jar a class, or a member of one, comes from.
    pub fn by_symbol(&self, symbol: &str) -> Option<&ModJar> {
        let dotted = symbol.replace('/', ".");
        let parts: Vec<&str> = dotted.split('.').collect();

        // `pkg.Class` or `pkg.Class.member`: the package is everything before
        // the first capitalised part, or failing that, all but the last one or
        // two parts.
        let candidates =
            [parts.len().saturating_sub(1), parts.len().saturating_sub(2)];
        let capitalised = parts
            .iter()
            .position(|part| part.starts_with(char::is_uppercase));

        capitalised
            .into_iter()
            .chain(candidates)
            .filter(|&length| length > 0)
            .find_map(|length| {
                let package = parts[..length].join(".");
                self.jars.iter().find(|jar| jar.packages.contains(&package))
            })
    }

    /// Mod ids declared by more than one jar, with the jars that declare them.
    pub fn duplicate_ids(&self) -> Vec<(String, Vec<&ModJar>)> {
        let mut owners: HashMap<&str, Vec<&ModJar>> = HashMap::new();
        for jar in &self.jars {
            for id in &jar.ids {
                let jars = owners.entry(id).or_default();
                if !jars.iter().any(|known| known.file == jar.file) {
                    jars.push(jar);
                }
            }
        }

        let mut duplicates: Vec<_> = owners
            .into_iter()
            .filter(|(_, jars)| jars.len() > 1)
            .map(|(id, jars)| (id.to_string(), jars))
            .collect();
        duplicates.sort_by(|a, b| a.0.cmp(&b.0));
        duplicates
    }
}

const MAX_NESTED_JAR_BYTES: u64 = 16 * 1024 * 1024;

fn mod_version(value: &str) -> Option<semver::Version> {
    let value = value.trim().strip_prefix('v').unwrap_or(value.trim());
    if let Ok(version) = semver::Version::parse(value) {
        return Some(version);
    }

    // Some mods publish a version with just major and minor components.
    let core_end = value.find(['-', '+']).unwrap_or(value.len());
    let (core, suffix) = value.split_at(core_end);
    let (major, minor) = core.split_once('.')?;
    if major.is_empty()
        || minor.is_empty()
        || !major
            .bytes()
            .chain(minor.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    semver::Version::parse(&format!("{core}.0{suffix}")).ok()
}

/// Selects a unique newest JAR only when all candidates share a declared mod ID
/// and all of their metadata versions can be compared.
pub(super) fn newest_duplicate_index(jars: &[ModJar]) -> Option<usize> {
    let id = jars.first()?.ids.first()?;
    if !jars.iter().all(|jar| {
        !jar.ids.is_empty() && jar.ids.iter().all(|candidate| candidate == id)
    }) {
        return None;
    }

    let mut ranked = jars
        .iter()
        .enumerate()
        .map(|(index, jar)| {
            Some((index, mod_version(jar.version.as_deref()?)?))
        })
        .collect::<Option<Vec<_>>>()?;
    ranked.sort_by(|(_, a), (_, b)| a.cmp_precedence(b));
    let (index, newest) = ranked.pop()?;
    let (_, previous) = ranked.last()?;
    newest.cmp_precedence(previous).is_gt().then_some(index)
}

pub(super) fn read_jar(path: &Path) -> Option<ModJar> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut jar = ModJar::default();
    let mut has_fabric = false;
    let mut has_forge = false;
    index_zip_archive(
        &mut archive,
        &mut jar,
        false,
        &mut has_fabric,
        &mut has_forge,
    );
    jar.is_fabric_only = has_fabric && !has_forge;
    Some(jar)
}

fn index_zip_archive<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    jar: &mut ModJar,
    nested: bool,
    has_fabric: &mut bool,
    has_forge: &mut bool,
) {
    let mut metadata = Vec::new();
    let mut nested_jars = Vec::new();
    let mut last_package = String::new();

    for index in 0..archive.len() {
        let Some(Ok(entry_name)) = archive.name_for_index(index) else {
            continue;
        };
        let name: &str = &entry_name;

        if let Some(class) = name.strip_suffix(".class") {
            if name.starts_with("META-INF/") {
                continue;
            }
            if let Some((package, _)) = class.rsplit_once('/')
                && package != last_package
            {
                package.clone_into(&mut last_package);
                jar.packages.insert(package.replace('/', "."));
            }
        } else if !name.contains('/')
            && name.ends_with(".json")
            && name.contains("mixin")
            && !name.contains("refmap")
        {
            jar.mixin_configs.insert(name.to_string());
        } else if matches!(
            name,
            "fabric.mod.json"
                | "quilt.mod.json"
                | "META-INF/mods.toml"
                | "META-INF/neoforge.mods.toml"
        ) {
            if !nested {
                if name.ends_with(".json") {
                    *has_fabric = true;
                } else {
                    *has_forge = true;
                }
            }
            metadata.push((index, name.to_string()));
        } else if !nested
            && name.ends_with(".jar")
            && (name.starts_with("META-INF/jarjar/")
                || name.starts_with("META-INF/jars/"))
        {
            nested_jars.push(index);
        }
    }

    for (index, name) in metadata {
        let mut text = String::new();
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if entry
            .by_ref()
            .take(256 * 1024)
            .read_to_string(&mut text)
            .is_err()
        {
            continue;
        }

        if name.ends_with(".json") {
            read_json_metadata(&text, jar, nested);
        } else {
            read_toml_metadata(&text, jar, nested);
        }
    }

    for index in nested_jars {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if entry.size() > MAX_NESTED_JAR_BYTES {
            continue;
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        if entry
            .by_ref()
            .take(MAX_NESTED_JAR_BYTES)
            .read_to_end(&mut bytes)
            .is_err()
        {
            continue;
        }
        if let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        {
            index_zip_archive(&mut inner, jar, true, has_fabric, has_forge);
        }
    }
}

fn read_json_metadata(text: &str, jar: &mut ModJar, nested: bool) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };

    // Quilt nests the same things one level down.
    let loader = value.get("quilt_loader").unwrap_or(&value);
    if let Some(id) = loader.get("id").and_then(|id| id.as_str()) {
        if nested {
            jar.nested_ids.push(id.to_string());
        } else {
            jar.ids.push(id.to_string());
        }
    }
    if !nested {
        if let Some(version) = loader.get("version").and_then(|v| v.as_str())
            && jar.version.is_none()
        {
            jar.version = Some(version.to_string());
        }
        let name = loader
            .get("metadata")
            .unwrap_or(loader)
            .get("name")
            .and_then(|name| name.as_str());
        if let Some(name) = name
            && jar.name.is_empty()
        {
            jar.name = name.to_string();
        }
    }

    let mixins = value.get("mixins").or_else(|| loader.get("mixin"));
    if let Some(mixins) = mixins.and_then(|mixins| mixins.as_array()) {
        for mixin in mixins {
            let config = mixin
                .as_str()
                .or_else(|| mixin.get("config").and_then(|c| c.as_str()));
            if let Some(config) = config {
                let config = config.rsplit('/').next().unwrap_or(config);
                jar.mixin_configs.insert(config.to_string());
            }
        }
    }
}

fn read_toml_metadata(text: &str, jar: &mut ModJar, nested: bool) {
    let Ok(value) = text.parse::<toml::Table>() else {
        return;
    };

    if let Some(mods) = value.get("mods").and_then(|mods| mods.as_array()) {
        for entry in mods {
            if let Some(id) = entry.get("modId").and_then(|id| id.as_str()) {
                if nested {
                    jar.nested_ids.push(id.to_string());
                } else {
                    jar.ids.push(id.to_string());
                }
            }
            if !nested {
                if let Some(version) =
                    entry.get("version").and_then(|v| v.as_str())
                    && !version.starts_with("${")
                    && jar.version.is_none()
                {
                    jar.version = Some(version.to_string());
                }
                if let Some(name) =
                    entry.get("displayName").and_then(|name| name.as_str())
                    && jar.name.is_empty()
                {
                    jar.name = name.to_string();
                }
            }
        }
    }

    if let Some(mixins) = value.get("mixins").and_then(|m| m.as_array()) {
        for mixin in mixins {
            if let Some(config) = mixin.get("config").and_then(|c| c.as_str()) {
                let config = config.rsplit('/').next().unwrap_or(config);
                jar.mixin_configs.insert(config.to_string());
            }
        }
    }
}

/// The part of a crash that is about the crash.
///
/// A crash report goes on to list every mod and resource pack after the
/// exception. For ordinary logs, use the last non-warning stack trace and
/// stop at the next log entry.
pub fn crash_excerpt(text: &str) -> &str {
    if let Some(start) = text.rfind("---- Minecraft Crash Report ----") {
        let report = &text[start..];
        let end = report.find("-- System Details --").unwrap_or(report.len());
        return &report[..end];
    }

    let lines: Vec<(usize, &str)> = text
        .split_inclusive('\n')
        .scan(0, |offset, line| {
            let at = *offset;
            *offset += line.len();
            Some((at, line))
        })
        .collect();

    let is_frame = |line: &str| {
        let line = line.trim_start();
        line.starts_with("at ") || line.starts_with("... ")
    };

    // The last line that heads a trace: not a frame, not a cause, and followed
    // by a frame.
    let head = lines.windows(2).rposition(|pair| {
        let (_, line) = pair[0];
        let (_, next) = pair[1];
        !is_frame(line)
            && !line.trim_start().starts_with("Caused by")
            && !line.trim_start().starts_with("Suppressed:")
            && !non_error_log_entry(line)
            && (is_frame(next) || next.trim_start().starts_with("Caused by:"))
    });

    let Some(head) = head else { return "" };
    let end = lines[head + 1..]
        .iter()
        .find(|(_, line)| log_level(line).is_some())
        .map_or(text.len(), |(offset, _)| *offset);
    &text[lines[head].0..end]
}

static LOG_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\[(?:\d{2}:\d{2}:\d{2}(?:\.\d+)?|\d{2}[A-Za-z]{3}\d{4}\s+\d{2}:\d{2}:\d{2}(?:\.\d+)?)\] \[[^\]\r\n]+(?:\] \[[^\]\r\n]+)?/(?P<level>TRACE|DEBUG|INFO|WARN|ERROR|FATAL)\](?: \[[^\]\r\n]+\])?:",
    )
    .expect("log level pattern is valid")
});

/// Extracts the `# Problematic frame:` line from an `hs_err_pid*.log` file,
/// matching Crash-Assistant's `HsErrParser`.
pub(super) fn hs_err_problematic_frame(text: &str) -> Option<&str> {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.contains("# Problematic frame:") {
            let next = lines.next()?;
            if next.trim() == "#"
                && let Some(after) = lines.next()
                && after.contains("error occurred during error reporting")
            {
                return Some(after);
            }
            return Some(next);
        }
        if line.contains(
            "# There is insufficient memory for the Java Runtime Environment to continue.",
        ) {
            return None;
        }
    }
    None
}

/// Extracts the `Java frames:` section from an `hs_err_pid*.log` file.
pub(super) fn hs_err_java_frames(text: &str) -> Option<&str> {
    let start = text.find("Java frames:")?;
    let rest = &text[start..];
    let end = rest
        .find("\n\n")
        .or_else(|| rest.find("\r\n\r\n"))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

/// Returns true when an `hs_err` file reports Windows virtual memory with no
/// page file backing (`TotalPageFile size <= physical` memory).
pub(super) fn hs_err_page_file_disabled(text: &str) -> bool {
    static MEM_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"Memory:[^\r\n]*physical (?P<phys>\d+)M[^\r\n]*\r?\nTotalPageFile size (?P<page>\d+)M",
        )
        .expect("hs_err memory pattern is valid")
    });
    let Some(caps) = MEM_RE.captures(text) else {
        return false;
    };
    let Ok(phys) = caps["phys"].parse::<u64>() else {
        return false;
    };
    let Ok(page) = caps["page"].parse::<u64>() else {
        return false;
    };
    phys > 0 && page <= phys
}

/// Compares the leading `major.minor.patch` tuple of a mod version string
/// (such as `0.5.11+mc1.20.1`) against `target`.
pub(super) fn semver_lt(version: &str, target: (u64, u64, u64)) -> bool {
    semver_tuple(version).is_some_and(|v| v < target)
}

pub(super) fn semver_le(version: &str, target: (u64, u64, u64)) -> bool {
    semver_tuple(version).is_some_and(|v| v <= target)
}

fn semver_tuple(version: &str) -> Option<(u64, u64, u64)> {
    let core = version
        .trim_start_matches('v')
        .split(['+', '-', ' '])
        .next()
        .unwrap_or(version);
    let mut parts = core.split('.').filter_map(|p| p.parse::<u64>().ok());
    let major = parts.next()?;
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    Some((major, minor, patch))
}

pub(super) fn log_level(line: &str) -> Option<&str> {
    LOG_LEVEL
        .captures(line)
        .and_then(|captures| captures.name("level"))
        .map(|level| level.as_str())
}

pub(super) fn non_error_log_entry(line: &str) -> bool {
    matches!(log_level(line), Some("TRACE" | "DEBUG" | "INFO" | "WARN"))
}

static FRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\s*(?:at|j)\s+(?:[\w.\-]+(?:@[\w.\-]*)?/)*(?P<class>[\w$]+(?:\.[\w$]+)+)\.(?P<method>[\w$<>]+)\(",
    )
    .expect("frame pattern is valid")
});

/// Fabric names a mixin's injected method after the mod that owns it:
/// `handler$zzb000$sodium$onRender`.
static MIXIN_HANDLER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$[a-z]{3}\d{3}\$(?P<mod_id>[a-z][a-z0-9_]*)\$")
        .expect("mixin handler pattern is valid")
});

/// Scans enabled `.jar` files in `mods_dir` in parallel and returns every mod
/// whose `.class` constant pool references `target_symbol` (class or package
/// prefix, dotted or slash-separated). Native Rust equivalent of Crash
/// Assistant's `jdeps` dependency finder.
pub fn find_referencing_mods(
    mods_dir: &Path,
    target_symbol: &str,
    exclude_ids: &[&str],
    limit: usize,
) -> Vec<ModClassReference> {
    let needle = normalize_jvm_symbol(target_symbol);
    if needle.len() < 4 {
        return Vec::new();
    }

    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jar"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Vec::new();
    }

    let workers = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut matches: Vec<(usize, ModClassReference)> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut found = Vec::new();
                        loop {
                            let at = next.fetch_add(
                                1,
                                std::sync::atomic::Ordering::Relaxed,
                            );
                            let Some(path) = files.get(at) else {
                                return found;
                            };
                            if let Some(hit) =
                                scan_jar_for_symbol(path, &needle, exclude_ids)
                            {
                                found.push((at, hit));
                            }
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });

    matches.sort_by_key(|(at, _)| *at);
    matches.into_iter().take(limit).map(|(_, m)| m).collect()
}

fn normalize_jvm_symbol(symbol: &str) -> String {
    let trimmed = symbol
        .trim()
        .trim_start_matches('L')
        .trim_end_matches(';')
        .replace('.', "/");
    trimmed
}

fn scan_jar_for_symbol(
    path: &Path,
    needle: &str,
    exclude_ids: &[&str],
) -> Option<ModClassReference> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;

    // Read metadata first so we can skip excluded base mods and get a friendly
    // display name.
    let mut meta_jar = ModJar::default();
    let mut meta_indices = Vec::new();
    let mut class_indices = Vec::new();
    for index in 0..archive.len() {
        let Some(Ok(entry_name)) = archive.name_for_index(index) else {
            continue;
        };
        let name: &str = &entry_name;
        if matches!(
            name,
            "fabric.mod.json"
                | "quilt.mod.json"
                | "META-INF/mods.toml"
                | "META-INF/neoforge.mods.toml"
        ) {
            meta_indices.push((index, name.to_string()));
        } else if name.ends_with(".class") && !name.starts_with("META-INF/") {
            class_indices.push((index, name.to_string()));
        }
    }

    for (index, name) in meta_indices {
        let mut text = String::new();
        if let Ok(mut entry) = archive.by_index(index)
            && entry
                .by_ref()
                .take(256 * 1024)
                .read_to_string(&mut text)
                .is_ok()
        {
            if name.ends_with(".json") {
                read_json_metadata(&text, &mut meta_jar, false);
            } else {
                read_toml_metadata(&text, &mut meta_jar, false);
            }
        }
    }

    if meta_jar
        .ids
        .iter()
        .any(|id| exclude_ids.iter().any(|ex| ex.eq_ignore_ascii_case(id)))
    {
        return None;
    }

    let mut buf = Vec::new();
    for (index, class_entry_name) in class_indices {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        // Skip absurdly huge generated classes; constant pools are at the head.
        if entry.size() > 4 * 1024 * 1024 {
            continue;
        }
        buf.clear();
        if entry.read_to_end(&mut buf).is_err() {
            continue;
        }
        if class_constant_pool_contains(&buf, needle) {
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let display_name = if meta_jar.name.is_empty() {
                file_name.trim_end_matches(".jar").to_string()
            } else {
                meta_jar.name
            };
            let referencing_class = class_entry_name
                .trim_end_matches(".class")
                .replace('/', ".");
            return Some(ModClassReference {
                file: format!("mods/{file_name}"),
                name: display_name,
                referencing_class,
            });
        }
    }

    None
}

/// Parses the JVM `.class` Constant Pool (JVMS §4.4) and checks whether any
/// `CONSTANT_Utf8` entry references `needle` (in slash-separated JVM form).
pub(super) fn class_constant_pool_contains(bytes: &[u8], needle: &str) -> bool {
    // Magic (4) + minor (2) + major (2) + constant_pool_count (2) = 10 bytes.
    if bytes.len() < 10 || &bytes[0..4] != b"\xCA\xFE\xBA\xBE" {
        return false;
    }
    let cp_count = u16::from_be_bytes([bytes[8], bytes[9]]) as usize;
    let mut pos = 10;
    let mut i = 1;

    while i < cp_count && pos < bytes.len() {
        let tag = bytes[pos];
        pos += 1;
        match tag {
            // CONSTANT_Utf8
            1 => {
                if pos + 2 > bytes.len() {
                    return false;
                }
                let len =
                    u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
                pos += 2;
                if pos + len > bytes.len() {
                    return false;
                }
                if let Ok(s) = std::str::from_utf8(&bytes[pos..pos + len])
                    && s.contains(needle)
                {
                    return true;
                }
                pos += len;
            }
            // CONSTANT_Integer, Float, Fieldref, Methodref, InterfaceMethodref,
            // NameAndType, Dynamic, InvokeDynamic
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => pos += 4,
            // CONSTANT_Long, Double (occupies two constant pool slots)
            5 | 6 => {
                pos += 8;
                i += 1;
            }
            // CONSTANT_Class, String, MethodType, Module, Package
            7 | 8 | 16 | 19 | 20 => pos += 2,
            // CONSTANT_MethodHandle
            15 => pos += 3,
            _ => return false,
        }
        i += 1;
    }

    false
}

/// Collects all `.class` internal names (without `.class`) declared in `jar_path`
/// and any nested jar-in-jar archives it bundles (such as Flywheel/Ponder/Catnip
/// inside Create 6).
fn collect_jar_class_names(jar_path: &Path) -> HashSet<String> {
    let mut classes = HashSet::new();
    let Ok(file) = std::fs::File::open(jar_path) else {
        return classes;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return classes;
    };
    collect_zip_class_names(&mut archive, &mut classes, false);
    classes
}

fn collect_zip_class_names<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    out: &mut HashSet<String>,
    nested: bool,
) {
    let mut nested_indices = Vec::new();
    for index in 0..archive.len() {
        let Some(Ok(entry_name)) = archive.name_for_index(index) else {
            continue;
        };
        let name: &str = &entry_name;
        if let Some(class) = name.strip_suffix(".class") {
            if !name.starts_with("META-INF/") {
                out.insert(class.to_string());
            }
        } else if !nested
            && name.ends_with(".jar")
            && (name.starts_with("META-INF/jarjar/")
                || name.starts_with("META-INF/jars/"))
        {
            nested_indices.push(index);
        }
    }
    for index in nested_indices {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if entry.size() > MAX_NESTED_JAR_BYTES {
            continue;
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        if entry
            .by_ref()
            .take(MAX_NESTED_JAR_BYTES)
            .read_to_end(&mut bytes)
            .is_err()
        {
            continue;
        }
        if let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        {
            collect_zip_class_names(&mut inner, out, true);
        }
    }
}

/// Parses `CONSTANT_Class` references in a `.class` file's Constant Pool and
/// returns the first referenced class starting with one of `prefixes` that is
/// missing from `available_classes`.
pub(super) fn find_missing_class_ref_in_bytecode(
    bytes: &[u8],
    prefixes: &[&str],
    available_classes: &HashSet<String>,
) -> Option<String> {
    if bytes.len() < 10 || &bytes[0..4] != b"\xCA\xFE\xBA\xBE" {
        return None;
    }
    let cp_count = u16::from_be_bytes([bytes[8], bytes[9]]) as usize;
    let mut utf8s: Vec<Option<&str>> = vec![None; cp_count];
    let mut class_name_indices: Vec<usize> = Vec::new();
    let mut pos = 10;
    let mut i = 1;

    while i < cp_count && pos < bytes.len() {
        let tag = bytes[pos];
        pos += 1;
        match tag {
            1 => {
                if pos + 2 > bytes.len() {
                    return None;
                }
                let len =
                    u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
                pos += 2;
                if pos + len > bytes.len() {
                    return None;
                }
                utf8s[i] = std::str::from_utf8(&bytes[pos..pos + len]).ok();
                pos += len;
            }
            7 => {
                if pos + 2 > bytes.len() {
                    return None;
                }
                let idx =
                    u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
                class_name_indices.push(idx);
                pos += 2;
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => pos += 4,
            5 | 6 => {
                pos += 8;
                i += 1;
            }
            8 | 16 | 19 | 20 => pos += 2,
            15 => pos += 3,
            _ => return None,
        }
        i += 1;
    }

    for idx in class_name_indices {
        let Some(Some(raw)) = utf8s.get(idx) else {
            continue;
        };
        // Array descriptors look like `[Lcom/simibubi/create/Foo;`.
        let class_name = raw
            .trim_start_matches('[')
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
            .unwrap_or(raw);
        if class_name == "com/simibubi/create/foundation/ponder/PonderWorld" {
            continue;
        }
        if prefixes.iter().any(|p| class_name.starts_with(p))
            && !available_classes.contains(class_name)
        {
            return Some(class_name.to_string());
        }
    }

    None
}

/// Scans all installed mods in `mods_dir` against the actual `.class` set of
/// `base_jar_files` (e.g. Create + Flywheel, Epic Fight, or AzureLib) to find
/// every addon JAR referencing a class that does not exist in the installed
/// version of the base mod.
pub fn find_incompatible_addons(
    mods_dir: &Path,
    base_jar_paths: &[PathBuf],
    prefixes: &[&str],
    exclude_ids: &[&str],
    limit: usize,
) -> Vec<IncompatibleAddon> {
    let mut available_classes = HashSet::new();
    for path in base_jar_paths {
        available_classes.extend(collect_jar_class_names(path));
    }
    if available_classes.is_empty() {
        return Vec::new();
    }

    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jar"))
        .collect();
    files.sort();

    let workers = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut matches: Vec<(usize, IncompatibleAddon)> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| {
                        let mut found = Vec::new();
                        loop {
                            let at = next.fetch_add(
                                1,
                                std::sync::atomic::Ordering::Relaxed,
                            );
                            let Some(path) = files.get(at) else {
                                return found;
                            };
                            if base_jar_paths.contains(path) {
                                continue;
                            }
                            if let Some(hit) = scan_jar_for_missing_base_class(
                                path,
                                prefixes,
                                exclude_ids,
                                &available_classes,
                            ) {
                                found.push((at, hit));
                            }
                        }
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });

    matches.sort_by_key(|(at, _)| *at);
    matches.into_iter().take(limit).map(|(_, m)| m).collect()
}

fn scan_jar_for_missing_base_class(
    path: &Path,
    prefixes: &[&str],
    exclude_ids: &[&str],
    available_classes: &HashSet<String>,
) -> Option<IncompatibleAddon> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;

    let mut meta_jar = ModJar::default();
    let mut meta_indices = Vec::new();
    let mut class_indices = Vec::new();
    for index in 0..archive.len() {
        let Some(Ok(entry_name)) = archive.name_for_index(index) else {
            continue;
        };
        let name: &str = &entry_name;
        if matches!(
            name,
            "fabric.mod.json"
                | "quilt.mod.json"
                | "META-INF/mods.toml"
                | "META-INF/neoforge.mods.toml"
        ) {
            meta_indices.push((index, name.to_string()));
        } else if name.ends_with(".class") && !name.starts_with("META-INF/") {
            class_indices.push(index);
        }
    }

    for (index, name) in meta_indices {
        let mut text = String::new();
        if let Ok(mut entry) = archive.by_index(index)
            && entry
                .by_ref()
                .take(256 * 1024)
                .read_to_string(&mut text)
                .is_ok()
        {
            if name.ends_with(".json") {
                read_json_metadata(&text, &mut meta_jar, false);
            } else {
                read_toml_metadata(&text, &mut meta_jar, false);
            }
        }
    }

    if meta_jar
        .ids
        .iter()
        .any(|id| exclude_ids.iter().any(|ex| ex.eq_ignore_ascii_case(id)))
    {
        return None;
    }

    let mut buf = Vec::new();
    for index in class_indices {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if entry.size() > 4 * 1024 * 1024 {
            continue;
        }
        buf.clear();
        if entry.read_to_end(&mut buf).is_err() {
            continue;
        }
        if let Some(missing_class) = find_missing_class_ref_in_bytecode(
            &buf,
            prefixes,
            available_classes,
        ) {
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let display_name = if meta_jar.name.is_empty() {
                file_name.trim_end_matches(".jar").to_string()
            } else {
                meta_jar.name
            };
            return Some(IncompatibleAddon {
                file: format!("mods/{file_name}"),
                name: display_name,
                missing_class,
            });
        }
    }

    None
}

/// The mods a crash excerpt points at, most likely first.
///
/// The deepest cause is read first — that is where the failure started — and
/// within it the frames from the top down. A frame counts when the class it
/// runs is a mod's own, or when it is a method a mod's mixin put there.
pub fn suspects(excerpt: &str, index: &ModIndex, limit: usize) -> Vec<Suspect> {
    let mut found: Vec<Suspect> = Vec::new();

    let blocks: Vec<&str> = excerpt.split("Caused by").collect();
    for block in blocks.iter().rev() {
        for frame in FRAME.captures_iter(block) {
            if found.len() >= limit {
                return found;
            }

            let class = &frame["class"];
            let method = &frame["method"];

            let jar = if let Some(handler) = MIXIN_HANDLER.captures(method) {
                index.by_id(&handler["mod_id"])
            } else if is_framework(class) {
                None
            } else {
                index.by_symbol(class)
            };

            if let Some(jar) = jar
                && !found.iter().any(|suspect| suspect.file == jar.file)
            {
                found.push(Suspect {
                    file: jar.file.clone(),
                    name: jar.name.clone(),
                    clue: format!("{class}.{method}"),
                });
            }
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jar(file: &str, name: &str, id: &str, packages: &[&str]) -> ModJar {
        ModJar {
            file: file.to_string(),
            name: name.to_string(),
            ids: vec![id.to_string()],
            nested_ids: Vec::new(),
            version: None,
            is_fabric_only: false,
            packages: packages.iter().map(|p| p.to_string()).collect(),
            mixin_configs: HashSet::new(),
        }
    }

    fn index() -> ModIndex {
        ModIndex {
            jars: vec![
                jar(
                    "mods/fabric-api.jar",
                    "Fabric API",
                    "fabric-api",
                    &["net.fabricmc.fabric.impl"],
                ),
                jar(
                    "mods/create.jar",
                    "Create",
                    "create",
                    &["com.simibubi.create.content"],
                ),
                jar(
                    "mods/sodium.jar",
                    "Sodium",
                    "sodium",
                    &["net.caffeinemc.mods.sodium.client"],
                ),
            ],
            broken: Vec::new(),
        }
    }

    #[test]
    fn the_deepest_cause_names_the_mod() {
        let report = "---- Minecraft Crash Report ----\nDescription: Ticking entity\n\njava.lang.RuntimeException: wrapped\n\tat net.minecraft.world.level.Level.tick(Level.java:10)\nCaused by: java.lang.NullPointerException\n\tat net.fabricmc.fabric.impl.Event.invoke(Event.java:3)\n\tat com.simibubi.create.content.Belt.tick(Belt.java:40)\n\n-- System Details --\nMods: sodium, create";
        let found = suspects(crash_excerpt(report), &index(), 3);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].file, "mods/create.jar");
        assert_eq!(found[0].clue, "com.simibubi.create.content.Belt.tick");
    }

    #[test]
    fn a_mixin_handler_names_its_mod() {
        let text = "java.lang.IllegalStateException: boom\n\tat net.minecraft.client.renderer.LevelRenderer.handler$zzb000$sodium$onRender(LevelRenderer.java:1)\n\tat net.minecraft.client.Minecraft.run(Minecraft.java:2)";
        let found = suspects(crash_excerpt(text), &index(), 3);

        assert_eq!(found[0].name, "Sodium");
    }

    #[test]
    fn a_mod_list_after_the_trace_is_not_evidence() {
        let report = "---- Minecraft Crash Report ----\njava.lang.OutOfMemoryError: Java heap space\n\tat java.util.Arrays.copyOf(Arrays.java:1)\n\n-- System Details --\n\tat com.simibubi.create.content.Belt.tick(Belt.java:40)";
        assert!(suspects(crash_excerpt(report), &index(), 3).is_empty());
    }

    #[test]
    fn a_log_is_read_from_its_last_trace() {
        let log = "[main/WARN]: harmless\njava.lang.Exception: old\n\tat com.simibubi.create.content.Belt.tick(Belt.java:1)\n[main/INFO]: later\njava.lang.NullPointerException: new\n\tat net.caffeinemc.mods.sodium.client.Render.draw(Render.java:2)\n";
        let found = suspects(crash_excerpt(log), &index(), 3);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Sodium");
    }

    #[test]
    fn a_symbol_resolves_to_the_jar_holding_its_package() {
        let index = index();
        assert_eq!(
            index
                .by_symbol("com/simibubi/create/content/Belt")
                .map(|jar| jar.name.as_str()),
            Some("Create")
        );
        assert_eq!(
            index
                .by_symbol("com.simibubi.create.content.Belt.tick")
                .map(|jar| jar.name.as_str()),
            Some("Create")
        );
        assert!(index.by_symbol("org.example.Missing").is_none());
    }

    #[test]
    fn forge_and_neoforge_log_levels_are_recognized() {
        assert_eq!(
            log_level(
                "[30Sep2025 17:38:33.221] [main/WARN] [net.minecraftforge.fml/]: hello"
            ),
            Some("WARN")
        );
        assert_eq!(
            log_level("[12:00:00] [main/WARN] [mixin/]: optional mixin"),
            Some("WARN")
        );
        assert_eq!(
            log_level(
                "[30Sep2025 17:38:33.221] [Render thread/ERROR] [net.minecraft.client.Minecraft/]: boom"
            ),
            Some("ERROR")
        );
        assert!(non_error_log_entry(
            "[12:00:00] [main/WARN] [mixin/]: harmless"
        ));
    }

    #[test]
    fn hs_err_parser_extracts_only_problematic_frame() {
        let log = concat!(
            "# A fatal error has been detected by the Java Runtime Environment:\n",
            "#\n",
            "#  EXCEPTION_ACCESS_VIOLATION (0xc0000005)\n",
            "#\n",
            "# Problematic frame:\n",
            "# V  [jvm.dll+0x123456]\n",
            "#\n",
            "Dynamic libraries:\n",
            "0x00007ff00000 - 0x00007ff10000 C:\\Windows\\System32\\nvoglv64.dll\n",
        );
        assert_eq!(
            hs_err_problematic_frame(log),
            Some("# V  [jvm.dll+0x123456]")
        );
    }

    #[test]
    fn semver_lt_handles_minecraft_suffixes() {
        assert!(semver_lt("0.5.11+mc1.20.1", (0, 6, 0)));
        assert!(!semver_lt("0.6.0+mc1.21.1-fabric", (0, 6, 0)));
        assert!(!semver_lt("0.6.5", (0, 6, 0)));
    }

    #[test]
    fn duplicate_selection_uses_semver_and_requires_comparable_metadata() {
        let jar = |id: &str, version: Option<&str>| {
            let mut jar = ModJar::default();
            jar.ids.push(id.into());
            jar.version = version.map(str::to_string);
            jar
        };
        for (older, newer) in [
            ("1.9", "1.10"),
            ("1.10.0-rc.1", "1.10.0"),
            ("1.10.0-1", "1.10.0-alpha"),
            ("1.10.0-rc.2", "1.10.0-rc.10"),
        ] {
            assert_eq!(
                newest_duplicate_index(&[
                    jar("mod", Some(newer)),
                    jar("mod", Some(older))
                ]),
                Some(0)
            );
        }

        let mut bundled = jar("mod", Some("1.2"));
        bundled.ids.push("other".into());
        for jars in [
            [
                jar("mod", Some("1.2.0+build.1")),
                jar("mod", Some("1.2.0+build.2")),
            ],
            [jar("mod", Some("1.2")), jar("mod", Some("unknown"))],
            [jar("mod", Some("1.2")), jar("mod", None)],
            [jar("mod", Some("1.3")), bundled],
            [jar("mod", Some("1.2")), jar("other", Some("1.3"))],
        ] {
            assert_eq!(newest_duplicate_index(&jars), None);
        }
    }

    #[test]
    fn constant_pool_parser_detects_class_references() {
        let mut class_bytes = Vec::new();
        class_bytes.extend_from_slice(b"\xCA\xFE\xBA\xBE"); // magic
        class_bytes.extend_from_slice(&[0, 0, 0, 61]); // Java 17
        class_bytes.extend_from_slice(&3u16.to_be_bytes()); // 2 entries (1..3)
        // #1: CONSTANT_Utf8 "com/simibubi/create/content/kinetics/Belt"
        let sym = b"com/simibubi/create/content/kinetics/Belt";
        class_bytes.push(1);
        class_bytes.extend_from_slice(&(sym.len() as u16).to_be_bytes());
        class_bytes.extend_from_slice(sym);
        // #2: CONSTANT_Class -> #1
        class_bytes.push(7);
        class_bytes.extend_from_slice(&1u16.to_be_bytes());

        assert!(class_constant_pool_contains(
            &class_bytes,
            "com/simibubi/create/content/kinetics/Belt"
        ));
        assert!(class_constant_pool_contains(
            &class_bytes,
            "com/simibubi/create/"
        ));
        assert!(!class_constant_pool_contains(
            &class_bytes,
            "yesman/epicfight/"
        ));

        let mut available = HashSet::new();
        available.insert("com/simibubi/create/OtherClass".to_string());
        assert_eq!(
            find_missing_class_ref_in_bytecode(
                &class_bytes,
                &["com/simibubi/create/"],
                &available,
            ),
            Some("com/simibubi/create/content/kinetics/Belt".to_string())
        );
        available
            .insert("com/simibubi/create/content/kinetics/Belt".to_string());
        assert_eq!(
            find_missing_class_ref_in_bytecode(
                &class_bytes,
                &["com/simibubi/create/"],
                &available,
            ),
            None
        );
    }
}
