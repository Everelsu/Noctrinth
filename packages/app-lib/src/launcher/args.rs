//! Minecraft CLI argument logic
use crate::instance::QuickPlayType;
use crate::launcher::library::LibraryExt;
use crate::launcher::quick_play_version::QuickPlayServerVersion;
use crate::launcher::{QuickPlayVersion, parse_rules};
use crate::{
    state::{MemorySettings, WindowSize},
    util::{io::IOError, platform::classpath_separator},
};

use anyhow::Context;
use dunce::canonicalize;
use itertools::Itertools;
use minecraft_meta_manifest::{
    minecraft::{Argument, ArgumentValue, Library, VersionType},
    profile::SidedDataEntry,
    util::get_path_from_artifact,
};
use modrinth_sandbox::minecraft::JVM_ARGUMENTS;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use uuid::Uuid;

// Replaces the space separator with a newline character, as to not split the arguments
const TEMPORARY_REPLACE_CHAR: &str = "\n";

/// Where the game looks a player's skin up when the server sent none.
///
/// A server in offline mode hands out profiles without textures, and the client
/// asks nobody about it, so everyone there is Steve. Given this, the agent in
/// `theseus.jar` fills those profiles in by name.
///
/// Ely.by answers by name and serves its own users' skins, and Mojang stands
/// behind it for the licensed players it has never heard of. Ely.by proxies
/// Mojang itself, but not reliably enough to be the only way there вЂ” a licensed
/// player is exactly who is missing when that proxy is having a bad day.
/// OptiFine's capes come last because they are only capes: the sources before
/// it speak for the skin, and each kind of texture goes to the first source
/// listed that has one. A great many players have a cape there and nowhere
/// else, and it is answered by name, which is what makes it work on a world
/// opened to LAN вЂ” where nobody's id is the one Mojang issued.
///
/// LittleSkin answers by name too, for the players who keep their skin there
/// rather than on Ely.by, and is asked after Mojang so a licensed player's own
/// skin still wins. LabyMod, MinecraftCapes and SkinMC come after OptiFine:
/// capes their own mods draw, handed to everyone who does not have those mods. They are the same sources,
/// in the same order, as the launcher's preview in `api/player_capes.rs`, so a
/// cape seen there is the cape seen in game.
pub const UNIVERSAL_SKINS_SOURCE: &str = "https://skinsystem.ely.by,mojang,littleskin,optifine,labymod,minecraftcapes,skinmc";

/// Everything the agent in `theseus.jar` needs to look a skin up.
///
/// Passed only when the feature is on, so its absence is what turns the agent
/// off вЂ” the game is then left exactly as vanilla has it.
pub struct SkinLookup<'a> {
    /// Where to ask, in order. See [`UNIVERSAL_SKINS_SOURCE`].
    pub sources: &'a str,
    /// Whose skin the game will want first, so it can be had before it is asked
    /// for: the player's own arm is on screen the moment they spawn.
    pub player_name: &'a str,
    /// Skins put there by hand, asked before anything on the network.
    pub local_dir: PathBuf,
    /// Where answers are kept between runs, so a session does not start by
    /// looking everyone up again.
    pub cache_file: PathBuf,
    /// The proxy the launcher's own requests take, for the lookups to take
    /// too. Only the lookups: the game's own connections are left as they were.
    pub proxy: Option<String>,
}

const LAUNCHER_MANAGED_JVM_ARGUMENTS: &[&str] = &[
    "-Dmodrinth.internal.ipc.host",
    "-Dmodrinth.internal.ipc.port",
];

/// Builds the classpath for a launch.
///
/// `local_libraries_path` is the instance's own `libraries` folder, which is
/// where version patches keep the jars they mark with `MMC-hint: local`.
pub fn get_class_paths(
    libraries_path: &Path,
    local_libraries_path: &Path,
    libraries: &[Library],
    java_arch: &str,
    minecraft_updated: bool,
) -> crate::Result<Vec<PathBuf>> {
    libraries
        .iter()
        .filter_map(|library| {
            if let Some(rules) = &library.rules
                && !parse_rules(
                    rules,
                    java_arch,
                    &QuickPlayType::None,
                    minecraft_updated,
                )
            {
                return None;
            }

            if !library.include_in_classpath || library.is_native() {
                return None;
            }

            if library.is_local() {
                return Some(
                    get_local_lib_path(local_libraries_path, &library.name)
                        .map(PathBuf::from),
                );
            }

            Some(
                get_lib_path(libraries_path, &library.name, false)
                    .map(PathBuf::from),
            )
        })
        .process_results(|iter| iter.unique().collect())
}

pub fn get_class_paths_jar<T: AsRef<str>>(
    libraries_path: &Path,
    libraries: &[T],
    java_arch: &str,
) -> crate::Result<String> {
    let cps = libraries
        .iter()
        .map(|library| get_lib_path(libraries_path, library.as_ref(), false))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(cps.join(classpath_separator(java_arch)))
}

/// Resolves a library the instance ships itself. MultiMC keeps these flat in
/// the instance's `libraries` folder, keyed by file name rather than by the
/// maven tree the shared library cache uses.
fn get_local_lib_path(
    local_libraries_path: &Path,
    lib: &str,
) -> crate::Result<String> {
    let path = local_libraries_path
        .join(crate::launcher::patches::maven_file_name(lib));

    let path = canonicalize(&path).map_err(|err| {
        crate::ErrorKind::LauncherError(format!(
            "Could not find instance-local library {lib} at {}: {err}",
            path.display()
        ))
    })?;

    Ok(path.to_string_lossy().to_string())
}

pub fn get_lib_path(
    libraries_path: &Path,
    lib: &str,
    allow_not_exist: bool,
) -> crate::Result<String> {
    let path = libraries_path.join(get_path_from_artifact(lib)?);

    let path = match canonicalize(&path) {
        Ok(p) => p,
        Err(err) if err.kind() == ErrorKind::NotFound && allow_not_exist => {
            path
        }
        Err(err) => {
            return Err(err).context(crate::ErrorKind::LauncherError(format!(
                "could not canonicalize library path {}",
                path.display()
            )));
        }
    };

    Ok(path.to_string_lossy().to_string())
}

pub fn get_jvm_arguments(
    arguments: Option<&[Argument]>,
    natives_path: &Path,
    libraries_path: &Path,
    version_name: &str,
    memory: MemorySettings,
    custom_args: Vec<String>,
    java_arch: &str,
    java_major_version: u32,
    quick_play_type: &QuickPlayType,
    quick_play_version: QuickPlayVersion,
    skins: Option<&SkinLookup<'_>>,
) -> crate::Result<Vec<String>> {
    let mut parsed_arguments = Vec::new();

    if let Some(args) = arguments {
        parse_arguments(
            args,
            &mut parsed_arguments,
            |arg| {
                parse_jvm_argument(
                    arg.to_string(),
                    natives_path,
                    libraries_path,
                    version_name,
                    java_arch,
                )
            },
            java_arch,
            quick_play_type,
        )?;
        parsed_arguments.retain(|argument| {
            !is_launcher_managed_jvm_argument(argument)
                && (java_major_version >= MIN_JAVA_FOR_BASE64_INTRINSICS_FLAG
                    || argument != DISABLE_BASE64_INTRINSICS)
        });
    }

    parsed_arguments.push(format!("-Xmx{}M", memory.maximum));
    parsed_arguments.push(format!(
        "-Dmodrinth.internal.quickPlay.serverVersion={}",
        serde_json::to_value(quick_play_version.server)?
            .as_str()
            .unwrap()
    ));
    if let QuickPlayType::Server(server) = quick_play_type
        && quick_play_version.server == QuickPlayServerVersion::Injected
    {
        let (host, port) = server.require_resolved()?;
        parsed_arguments.extend_from_slice(&[
            format!("-Dmodrinth.internal.quickPlay.host={host}"),
            format!("-Dmodrinth.internal.quickPlay.port={port}"),
        ]);
    }

    // Ahead of the instance's own arguments, so anyone who would rather name
    // their own skin system can still do it with a `-D` of their own.
    if let Some(skins) = skins {
        parsed_arguments.extend_from_slice(&[
            format!("-Dnoctrinth.skins.source={}", skins.sources),
            format!("-Dnoctrinth.skins.self={}", skins.player_name),
            format!("-Dnoctrinth.skins.local={}", skins.local_dir.display()),
            format!("-Dnoctrinth.skins.cache={}", skins.cache_file.display()),
        ]);
        if let Some(proxy) = &skins.proxy {
            parsed_arguments.push(format!("-Dnoctrinth.skins.proxy={proxy}"));
        }
    }

    if java_major_version >= MIN_JAVA_FOR_BASE64_INTRINSICS_FLAG
        && !parsed_arguments
            .iter()
            .any(|arg| arg == DISABLE_BASE64_INTRINSICS)
    {
        parsed_arguments.push(DISABLE_BASE64_INTRINSICS.to_string());
    }

    for argument in custom_args {
        if argument.is_empty() {
            continue;
        }
        if is_launcher_managed_jvm_argument(&argument) {
            return Err(crate::ErrorKind::LauncherError(format!(
                "Java argument `{argument}` overrides a launcher-managed option"
            ))
            .into());
        }
        parsed_arguments.push(argument);
    }

    Ok(parsed_arguments)
}

// CVE-2026-114938
const DISABLE_BASE64_INTRINSICS: &str = "-XX:-UseBASE64Intrinsics";
const MIN_JAVA_FOR_BASE64_INTRINSICS_FLAG: u32 = 17;

fn parse_jvm_argument(
    mut argument: String,
    natives_path: &Path,
    libraries_path: &Path,
    version_name: &str,
    java_arch: &str,
) -> crate::Result<String> {
    argument.retain(|c| !c.is_whitespace());
    Ok(argument
        .replace(
            "${natives_directory}",
            &canonicalize(natives_path)
                .context(crate::ErrorKind::LauncherError(format!(
                    "specified natives path {} does not exist",
                    natives_path.display()
                )))?
                .to_string_lossy(),
        )
        .replace(
            "${library_directory}",
            &canonicalize(libraries_path)
                .context(crate::ErrorKind::LauncherError(format!(
                    "specified libraries path {} does not exist",
                    libraries_path.display()
                )))?
                .to_string_lossy(),
        )
        .replace("${classpath_separator}", classpath_separator(java_arch))
        .replace("${launcher_name}", "theseus")
        .replace("${launcher_version}", env!("CARGO_PKG_VERSION"))
        .replace("${version_name}", version_name))
}

fn is_launcher_managed_jvm_argument(argument: &str) -> bool {
    let argument_name = argument
        .find(['=', ':'])
        .map_or(argument, |separator| &argument[..separator]);
    let argument_name = match argument_name {
        "--class-path" | "-classpath" => "-cp",
        argument_name => argument_name,
    };

    JVM_ARGUMENTS.contains(&argument_name)
        || LAUNCHER_MANAGED_JVM_ARGUMENTS.contains(&argument_name)
        || argument.contains("${classpath}")
        || argument.contains("${natives_directory}")
        || argument.contains("${library_directory}")
}

#[allow(clippy::too_many_arguments)]
pub fn get_minecraft_arguments(
    arguments: Option<&[Argument]>,
    legacy_arguments: Option<&str>,
    access_token: &str,
    user_type: &str,
    username: &str,
    uuid: Uuid,
    version: &str,
    asset_index_name: &str,
    game_directory: &Path,
    assets_directory: &Path,
    version_type: &VersionType,
    resolution: WindowSize,
    java_arch: &str,
    quick_play_type: &QuickPlayType,
    quick_play_version: QuickPlayVersion,
) -> crate::Result<Vec<String>> {
    let mut parsed_arguments = Vec::new();

    if let Some(arguments) = arguments {
        parse_arguments(
            arguments,
            &mut parsed_arguments,
            |arg| {
                parse_minecraft_argument(
                    arg,
                    access_token,
                    user_type,
                    username,
                    uuid,
                    version,
                    asset_index_name,
                    game_directory,
                    assets_directory,
                    version_type,
                    resolution,
                    quick_play_type,
                )
            },
            java_arch,
            quick_play_type,
        )?;
    } else if let Some(legacy_arguments) = legacy_arguments {
        for x in legacy_arguments.split(' ') {
            parsed_arguments.push(parse_minecraft_argument(
                &x.replace(' ', TEMPORARY_REPLACE_CHAR),
                access_token,
                user_type,
                username,
                uuid,
                version,
                asset_index_name,
                game_directory,
                assets_directory,
                version_type,
                resolution,
                quick_play_type,
            )?);
        }
    }

    if let QuickPlayType::Server(server) = quick_play_type
        && quick_play_version.server == QuickPlayServerVersion::BuiltinLegacy
    {
        let (host, port) = server.require_resolved()?;
        parsed_arguments.extend_from_slice(&[
            "--server".to_string(),
            host.to_string(),
            "--port".to_string(),
            port.to_string(),
        ]);
    }

    Ok(parsed_arguments)
}

#[allow(clippy::too_many_arguments)]
fn parse_minecraft_argument(
    argument: &str,
    access_token: &str,
    user_type: &str,
    username: &str,
    uuid: Uuid,
    version: &str,
    asset_index_name: &str,
    game_directory: &Path,
    assets_directory: &Path,
    version_type: &VersionType,
    resolution: WindowSize,
    quick_play_type: &QuickPlayType,
) -> crate::Result<String> {
    Ok(argument
        .replace("${accessToken}", access_token)
        .replace("${auth_access_token}", access_token)
        .replace("${auth_session}", access_token)
        .replace("${auth_player_name}", username)
        // TODO: add auth xuid eventually
        .replace("${auth_xuid}", "0")
        .replace("${auth_uuid}", &uuid.simple().to_string())
        .replace("${uuid}", &uuid.simple().to_string())
        .replace("${clientid}", "c4502edb-87c6-40cb-b595-64a280cf8906")
        .replace("${user_properties}", "{}")
        .replace("${user_type}", user_type)
        .replace("${version_name}", version)
        .replace("${assets_index_name}", asset_index_name)
        .replace("${game_directory}", &game_directory.to_string_lossy())
        .replace("${assets_root}", &assets_directory.to_string_lossy())
        .replace("${game_assets}", &assets_directory.to_string_lossy())
        .replace("${version_type}", version_type.as_str())
        .replace("${resolution_width}", &resolution.0.to_string())
        .replace("${resolution_height}", &resolution.1.to_string())
        .replace(
            "${quickPlaySingleplayer}",
            match quick_play_type {
                QuickPlayType::Singleplayer(world) => world,
                _ => "",
            },
        )
        .replace(
            "${quickPlayMultiplayer}",
            &match quick_play_type {
                QuickPlayType::Server(address) => address.to_string(),
                _ => "".to_string(),
            },
        ))
}

fn parse_arguments<F>(
    arguments: &[Argument],
    parsed_arguments: &mut Vec<String>,
    parse_function: F,
    java_arch: &str,
    quick_play_type: &QuickPlayType,
) -> crate::Result<()>
where
    F: Fn(&str) -> crate::Result<String>,
{
    for argument in arguments {
        match argument {
            Argument::Normal(arg) => {
                let parsed =
                    parse_function(&arg.replace(' ', TEMPORARY_REPLACE_CHAR))?;
                for arg in parsed.split(TEMPORARY_REPLACE_CHAR) {
                    parsed_arguments.push(arg.to_string());
                }
            }
            Argument::Ruled { rules, value } => {
                if parse_rules(rules, java_arch, quick_play_type, true) {
                    match value {
                        ArgumentValue::Single(arg) => {
                            parsed_arguments.push(parse_function(
                                &arg.replace(' ', TEMPORARY_REPLACE_CHAR),
                            )?);
                        }
                        ArgumentValue::Many(args) => {
                            for arg in args {
                                parsed_arguments.push(parse_function(
                                    &arg.replace(' ', TEMPORARY_REPLACE_CHAR),
                                )?);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

pub fn get_processor_arguments(
    libraries_path: &Path,
    arguments: &[impl AsRef<str>],
    data: &indexmap::IndexMap<String, SidedDataEntry>,
) -> crate::Result<Vec<String>> {
    // We use iterator combinators to make sure that 1 input argument maps
    // to exactly 1 output argument. Otherwise you might get issues that take
    // days to debug *sigh*
    //
    // Arguments can be enclosed in square brackets [] if they are not taken
    // literally, but are actually resolved to the path of a library we
    // previously downloaded.
    // For example, `[net.neoforged:neoform:1.21.10-20251010.172816:mappings@tsrg.lzma]`.
    //
    // Otherwise, arguments may contain `{KEY}` variable placeholders, which
    // must be replaced with the corresponding value from `data`.
    // Importantly, variables might not *just* be `{KEY}`, but may also be
    // e.g. `{KEY}/some more values`. For example, `{ROOT}/libraries/`.
    // Therefore, it is important that we don't just check if the variable is
    // enclosed in `{}`s, but actually do a find-and-replace with all variables.
    //
    // Currently, we do it in a naive way where we iterate over every `data`
    // entry and just `.replace()`, which is not efficient, but we shouldn't
    // have a lot of entries in `data`, and this code is not run often anyway.

    arguments
        .iter()
        .map(|arg| {
            let arg = arg.as_ref();
            if let Some(arg) = arg.strip_prefix('[')
                && let Some(lib_key) = arg.strip_suffix(']')
            {
                // this should resolve to the path of a library
                get_lib_path(libraries_path, lib_key, true)
            } else {
                let mut arg = arg.to_string();

                // replace variables like `{PATH}` to their real values
                for (key, entry) in data {
                    let replacement = if let Some(arg) =
                        entry.client.strip_prefix('[')
                        && let Some(lib_key) = arg.strip_suffix(']')
                    {
                        // if the value of `PATH` in `data` is also a library key,
                        // it'll be enclosed in `[]`s, and we resolve it to a real lib path
                        get_lib_path(libraries_path, lib_key, true)?
                    } else {
                        // otherwise we just take the value in `data` literally
                        entry.client.clone()
                    };

                    arg = arg.replace(&format!("{{{key}}}"), &replacement);
                }

                Ok(arg)
            }
        })
        .collect::<crate::Result<Vec<_>>>()
}

pub async fn get_processor_main_class(
    path: String,
) -> crate::Result<Option<String>> {
    let main_class = tokio::task::spawn_blocking(move || {
        let zipfile = std::fs::File::open(&path)
            .map_err(|e| IOError::with_path(e, &path))?;
        let mut archive = zip::ZipArchive::new(zipfile).context(
            crate::ErrorKind::LauncherError(format!(
                "cannot read processor at {path}"
            )),
        )?;

        let file = archive.by_name("META-INF/MANIFEST.MF").context(
            crate::ErrorKind::LauncherError(format!(
                "cannot read processor manifest at {path}"
            )),
        )?;

        let reader = BufReader::new(file);

        for line in reader.lines() {
            let mut line = line.map_err(IOError::from)?;
            line.retain(|c| !c.is_whitespace());

            if line.starts_with("Main-Class:")
                && let Some(class) = line.split(':').nth(1)
            {
                return Ok(Some(class.to_string()));
            }
        }

        Ok::<Option<String>, crate::Error>(None)
    })
    .await??;

    Ok(main_class)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::quick_play_version::{
        QuickPlayServerVersion, QuickPlaySingleplayerVersion,
    };

    #[test]
    fn module_path_arguments_are_preserved() -> crate::Result<()> {
        // NeoForge passes `-p ${library_directory}/...` as separate arguments.
        // `-p` must keep its resolved value, otherwise Java fails at startup
        // with "-p requires module path specification".
        let natives = tempfile::tempdir()?;
        let libraries = tempfile::tempdir()?;
        let libraries_path = canonicalize(libraries.path())?
            .to_string_lossy()
            .to_string();

        let arguments = vec![
            Argument::Normal("-p".to_string()),
            Argument::Normal("${library_directory}/lib.jar".to_string()),
            Argument::Normal(
                "-DlibraryDirectory=${library_directory}".to_string(),
            ),
            Argument::Normal("-cp".to_string()),
            Argument::Normal("${classpath}".to_string()),
        ];

        let parsed = get_jvm_arguments(
            Some(&arguments),
            natives.path(),
            libraries.path(),
            "1.21.1",
            MemorySettings { maximum: 4096 },
            Vec::new(),
            "amd64",
            21,
            &QuickPlayType::None,
            QuickPlayVersion {
                server: QuickPlayServerVersion::Builtin,
                singleplayer: QuickPlaySingleplayerVersion::Builtin,
            },
            None,
        )?;

        assert!(parsed.iter().any(|arg| arg == "-p"));
        assert!(
            parsed
                .iter()
                .any(|arg| arg == &format!("{libraries_path}/lib.jar"))
        );
        assert!(parsed.iter().any(|arg| {
            arg == &format!("-DlibraryDirectory={libraries_path}")
        }));
        assert!(!parsed.iter().any(|arg| arg == "-cp"));
        assert!(!parsed.iter().any(|arg| arg.contains("${classpath}")));

        Ok(())
    }
}
