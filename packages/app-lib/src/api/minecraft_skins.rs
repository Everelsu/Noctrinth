//! # Minecraft Skins API
//!
//! ## Data Flow
//!
//! 1. Frontend calls `get_available_skins()` and `get_available_capes()`
//! 2. Backend gets the selected Minecraft account and a recent Mojang profile.
//!    If skins and capes load at the same time, they share the recent profile
//!    instead of sending the same request twice.
//! 3. The skin list is built from three places:
//!    - saved skin rows in the local app database
//!    - bundled Minecraft default skins
//!    - the active Mojang skin, if its texture is not represented by a saved
//!      skin or matching bundled default
//! 4. While building the list, any saved skin with Mojang's active texture is
//!    updated to Mojang's current model variant and cape, then returned as the
//!    equipped skin.
//! 5. Before changing a skin, the current non-default Mojang skin is preserved
//!    locally so switching away from an external skin does not lose it.
//! 6. After a Mojang change, the returned profile is saved in memory when
//!    possible. If that response cannot be read, or a later step fails, the
//!    backend asks Mojang for the profile again.
//!
//! ## Ownership
//!
//! Mojang decides which skin and cape are currently equipped. The local database
//! stores saved skin rows. A saved skin is the same saved skin when its
//! `texture_key` matches; changing its model variant or cape updates that saved
//! skin instead of creating another row.
//! When a refreshed Mojang profile reports the same texture as a saved skin but
//! a different cape or model variant, the saved skin is updated to match Mojang
//! and returned as the equipped skin.
//! A bundled default skin with no cape is redundant, so it is removed from the
//! saved-skin database and represented by the default skin list instead. A
//! bundled default skin with a cape is stored so the cape stays associated with
//! that default card, but it is still returned as a default skin rather than a
//! saved custom skin.
//!
//! `cape_id = Some(_)` means a skin should apply that specific cape.
//! `cape_id = None` means the skin should have no cape.
//!
//! ## Consistency
//!
//! A Mojang request and a SQLite write cannot be one all-or-nothing operation.
//! The backend handles this by reconciling refreshed Mojang profile data with
//! saved rows, saving skins that might be lost before changing Mojang, saving
//! uploaded skins with the texture key Mojang returns, and asking Mojang for the
//! latest profile again whenever the result is unclear.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

use anyhow::{Context, anyhow, bail};
pub use bytes::Bytes;
use futures::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use tokio::sync::Mutex;
use url::Url;
use uuid::Uuid;

pub use crate::state::MinecraftSkinVariant;
use crate::{
    ErrorKind, State,
    state::{
        MinecraftCharacterExpressionState, MinecraftProfile,
        minecraft_skins::{
            CustomMinecraftSkin, CustomMinecraftSkinInsertPosition, mojang_api,
        },
    },
};

use super::data::Credentials;

mod assets {
    mod default {
        mod default_skins;
        pub use default_skins::DEFAULT_SKINS;
    }
    pub use default::DEFAULT_SKINS;
}

mod png_util;
mod render_cache;
mod rendering;

pub use rendering::{
    SkinEars, get_skin_ears, prewarm_skin_previews, render_skin_head,
    render_skin_preview,
};

const SKIN_CHANGE_DEBOUNCE: Duration = Duration::from_secs(10);

/// A failed upload is retried with an exponential backoff starting at
/// [`SKIN_CHANGE_DEBOUNCE`] and capped here. Without the backoff an account
/// that simply has no network retries every 10 seconds forever, and every
/// attempt holds [`SKIN_CHANGE_FLUSH_LOCK`] for as long as the request takes to
/// time out — which starves anything else waiting on that lock.
const SKIN_CHANGE_MAX_RETRY_BACKOFF: Duration = Duration::from_secs(320);

/// Consecutive failures after which the pending change is dropped rather than
/// retried again. Retrying forever kept a dead change queued for the whole
/// session, so closing the app could block on it indefinitely.
const SKIN_CHANGE_MAX_ATTEMPTS: u32 = 6;

static PENDING_SKIN_CHANGE: LazyLock<Mutex<PendingSkinChangeState>> =
    LazyLock::new(|| Mutex::new(PendingSkinChangeState::default()));
static SKIN_CHANGE_FLUSH_LOCK: LazyLock<Mutex<()>> =
    LazyLock::new(|| Mutex::new(()));

#[derive(Debug, Default)]
struct PendingSkinChangeState {
    pending: HashMap<Uuid, PendingSkinChangeEntry>,
}

#[derive(Debug)]
struct PendingSkinChangeEntry {
    change: PendingSkinChange,
    generation: u64,
    /// Consecutive failed upload attempts, used to back the retries off.
    attempts: u32,
}

enum PendingEffectiveSkinChange {
    AddAndEquipCustom {
        texture_key: Arc<str>,
        texture_blob: Bytes,
        variant: MinecraftSkinVariant,
        cape_id: Option<Uuid>,
    },
    Equip {
        skin: Skin,
    },
    Unequip,
}

impl PendingEffectiveSkinChange {
    fn is_unequip(&self) -> bool {
        matches!(self, Self::Unequip)
    }

    fn cape_id(&self) -> Option<Uuid> {
        match self {
            Self::AddAndEquipCustom { cape_id, .. } => *cape_id,
            Self::Equip { skin } => skin.cape_id,
            Self::Unequip => None,
        }
    }

    fn skin(&self) -> Option<Skin> {
        match self {
            Self::AddAndEquipCustom {
                texture_key,
                texture_blob,
                variant,
                cape_id,
            } => Some(Skin {
                texture_key: Arc::clone(texture_key),
                name: None,
                section: None,
                variant: *variant,
                cape_id: *cape_id,
                texture: png_util::blob_to_data_url(texture_blob)
                    .or_else(|| {
                        png_util::blob_to_data_url(include_bytes!(
                            "minecraft_skins/assets/default/MissingNo.png"
                        ))
                    })
                    .unwrap(),
                source: SkinSource::Custom,
                is_equipped: true,
            }),
            Self::Equip { skin } => Some(skin.clone()),
            Self::Unequip => None,
        }
    }
}

#[derive(Debug)]
enum PendingSkinChange {
    AddAndEquipCustom {
        selected_credentials: Credentials,
        texture_blob: Bytes,
        variant: MinecraftSkinVariant,
        cape_id: Option<Uuid>,
        local_texture_key: Arc<str>,
    },
    Equip {
        selected_credentials: Credentials,
        skin: Skin,
    },
    Unequip {
        selected_credentials: Credentials,
    },
}

impl PendingSkinChange {
    fn profile_id(&self) -> Uuid {
        match self {
            Self::AddAndEquipCustom {
                selected_credentials,
                ..
            }
            | Self::Equip {
                selected_credentials,
                ..
            }
            | Self::Unequip {
                selected_credentials,
            } => selected_credentials.offline_profile.id,
        }
    }

    fn matches_skin(&self, skin: &Skin) -> bool {
        match self {
            Self::AddAndEquipCustom {
                local_texture_key, ..
            } => local_texture_key.as_ref() == skin.texture_key.as_ref(),
            Self::Equip {
                skin: pending_skin, ..
            } => pending_skin.texture_key == skin.texture_key,
            Self::Unequip { .. } => false,
        }
    }
}

#[derive(Clone, Deserialize, Serialize, Debug)]
pub struct Cape {
    /// An identifier for this cape, potentially unique to the owning player.
    pub id: Uuid,
    /// The name of the cape.
    pub name: Arc<str>,
    /// The URL of the cape PNG texture.
    pub texture: Arc<Url>,
    /// Whether the cape is currently equipped in the Minecraft profile of its corresponding
    /// player.
    pub is_equipped: bool,
}

#[derive(Clone, Deserialize, Serialize, Debug)]
pub struct Skin {
    /// A key used to recognize this skin texture.
    pub texture_key: Arc<str>,
    /// The name of the skin, if available.
    pub name: Option<Arc<str>>,
    /// The section this skin should be grouped under, if available.
    #[serde(default)]
    pub section: Option<Arc<str>>,
    /// The variant of the skin model.
    pub variant: MinecraftSkinVariant,
    /// The UUID of the cape that this skin uses, if any.
    ///
    /// If `None`, this skin uses no cape.
    pub cape_id: Option<Uuid>,
    /// The URL of the skin PNG texture. Can also be a data URL.
    pub texture: Arc<Url>,
    /// The source of the skin, which represents how the app knows about it.
    pub source: SkinSource,
    /// Whether the skin is currently equipped in the Minecraft profile of its corresponding
    /// player.
    pub is_equipped: bool,
}

#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SkinSource {
    /// A default Minecraft skin, which may be assigned to players at random by default.
    Default,
    /// A skin that is not the default, but is not a custom skin managed by our app either.
    CustomExternal,
    /// A custom skin we have set up in our app.
    Custom,
}

/// Represents either a URL or a blob for a Minecraft skin PNG texture.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum UrlOrBlob {
    Url(Url),
    Blob(Bytes),
}

/// Gets the capes for the selected Minecraft profile.
/// Only one cape can be equipped.
#[tracing::instrument]
pub async fn get_available_capes() -> crate::Result<Vec<Cape>> {
    let state = State::get().await?;

    let selected_credentials = Credentials::get_default_credential(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?;

    let Some(profile) = selected_credentials.online_profile_fresh().await
    else {
        return Ok(Vec::new());
    };

    let pending_skin_change = pending_effective_skin_change(profile.id).await;
    let pending_cape_id = pending_skin_change
        .as_ref()
        .map(PendingEffectiveSkinChange::cape_id);

    Ok(profile
        .capes
        .iter()
        .map(|cape| Cape {
            id: cape.id,
            name: Arc::clone(&cape.name),
            texture: Arc::clone(&cape.url),
            is_equipped: pending_cape_id.map_or_else(
                || cape.state == MinecraftCharacterExpressionState::Active,
                |cape_id| cape_id == Some(cape.id),
            ),
        })
        .collect())
}

enum ActiveSkinAccount {
    Microsoft(Credentials),
    Yggdrasil(Uuid),
}

impl ActiveSkinAccount {
    fn owner_id(&self) -> Uuid {
        match self {
            Self::Microsoft(credentials) => credentials.offline_profile.id,
            Self::Yggdrasil(account_id) => *account_id,
        }
    }
}

async fn active_skin_account(
    pool: &sqlx::SqlitePool,
) -> crate::Result<Option<ActiveSkinAccount>> {
    if let Some(credentials) = Credentials::get_default_credential(pool).await?
    {
        return Ok(Some(ActiveSkinAccount::Microsoft(credentials)));
    }
    if let Some(account_id) =
        crate::api::yggdrasil_auth::active_account_id(pool).await?
    {
        return Ok(Some(ActiveSkinAccount::Yggdrasil(account_id)));
    }
    Ok(None)
}

fn decode_rgba_pixels(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img =
        image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
            .ok()?
            .to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

async fn read_texture_bytes(url: &Url) -> crate::Result<Vec<u8>> {
    Ok(png_util::url_to_data_stream(url)
        .await?
        .try_fold(Vec::new(), |mut texture, chunk| async move {
            texture.extend_from_slice(&chunk);
            Ok(texture)
        })
        .await?)
}

async fn get_available_skins_for_yggdrasil(
    state: &State,
    account_id: Uuid,
) -> crate::Result<Vec<Skin>> {
    let textures =
        crate::api::yggdrasil_auth::profile_textures(account_id)
            .await
            .ok();

    let active_skin = match textures.as_ref().and_then(|t| t.skin.as_deref()) {
        Some(data_url) => Url::parse(data_url).ok().map(|url| {
            let variant = if textures.as_ref().is_some_and(|t| t.slim) {
                MinecraftSkinVariant::Slim
            } else {
                MinecraftSkinVariant::Classic
            };
            (url, variant)
        }),
        None => None,
    };

    let active_bytes = match &active_skin {
        Some((url, _)) => read_texture_bytes(url).await.ok(),
        None => None,
    };
    let active_texture_key = active_bytes
        .as_deref()
        .map(local_skin_texture_key);
    let active_rgba = active_bytes.as_deref().and_then(decode_rgba_pixels);
    let active_variant = active_skin.as_ref().map(|(_, variant)| *variant);

    let mut found_equipped_skin = false;
    let mut available_skins = Vec::new();
    let mut custom_entries: Vec<(Skin, Vec<u8>)> = Vec::new();

    for custom_skin in CustomMinecraftSkin::get_all(account_id, &state.pool)
        .await?
        .collect::<Vec<_>>()
        .await
    {
        if is_bundled_skin(&custom_skin.texture_key, custom_skin.variant) {
            continue;
        }

        let texture_blob = custom_skin.texture_blob(&state.pool).await?;
        let is_equipped = !found_equipped_skin
            && active_texture_key
                .as_deref()
                .is_some_and(|key| key == custom_skin.texture_key.as_str())
            && active_variant == Some(custom_skin.variant);
        found_equipped_skin |= is_equipped;

        let skin = Skin {
            name: None,
            section: None,
            variant: custom_skin.variant,
            cape_id: None,
            texture: png_util::blob_to_data_url(&texture_blob)
                .or_else(|| {
                    png_util::blob_to_data_url(include_bytes!(
                        "minecraft_skins/assets/default/MissingNo.png"
                    ))
                })
                .unwrap(),
            source: SkinSource::Custom,
            is_equipped,
            texture_key: custom_skin.texture_key.into(),
        };
        custom_entries.push((skin, texture_blob));
    }

    if !found_equipped_skin
        && let (Some(target_rgba), Some(target_variant)) =
            (active_rgba.as_ref(), active_variant)
    {
        for (skin, blob) in &mut custom_entries {
            if skin.variant == target_variant
                && decode_rgba_pixels(blob).as_ref() == Some(target_rgba)
            {
                skin.is_equipped = true;
                found_equipped_skin = true;
                break;
            }
        }
    }

    available_skins.extend(custom_entries.into_iter().map(|(skin, _)| skin));

    let fallback_default_skin = get_fallback_default_skin()?;
    for default_skin in assets::DEFAULT_SKINS.iter() {
        let mut is_equipped = false;
        if !found_equipped_skin {
            if active_skin.is_none() {
                is_equipped = default_skin.texture_key
                    == fallback_default_skin.texture_key
                    && default_skin.variant == fallback_default_skin.variant;
            } else if active_variant == Some(default_skin.variant) {
                if active_texture_key.as_deref()
                    == Some(default_skin.texture_key.as_ref())
                {
                    is_equipped = true;
                } else if let Some(target_rgba) = active_rgba.as_ref()
                    && let Ok(default_bytes) =
                        read_texture_bytes(&default_skin.texture).await
                    && decode_rgba_pixels(&default_bytes).as_ref()
                        == Some(target_rgba)
                {
                    is_equipped = true;
                }
            }
        }
        found_equipped_skin |= is_equipped;

        available_skins.push(Skin {
            texture_key: Arc::clone(&default_skin.texture_key),
            name: default_skin.name.as_ref().cloned(),
            section: default_skin.section.as_ref().cloned(),
            variant: default_skin.variant,
            cape_id: None,
            texture: Arc::clone(&default_skin.texture),
            source: SkinSource::Default,
            is_equipped,
        });
    }

    if !found_equipped_skin
        && let (Some((url, variant)), Some(key)) =
            (active_skin, active_texture_key)
    {
        available_skins.insert(
            0,
            Skin {
                texture_key: key,
                name: None,
                section: None,
                variant,
                cape_id: None,
                texture: Arc::new(url),
                source: SkinSource::CustomExternal,
                is_equipped: true,
            },
        );
    }

    Ok(available_skins)
}

/// Gets the skins for the selected Minecraft profile.
/// Returns saved custom skins, bundled default skins, and the active Mojang skin if its texture
/// is not represented by a saved skin or matching bundled default.
///
/// Saved skins are identified by texture key. If Mojang reports that a saved skin is active with
/// a different model variant or cape, the saved row is updated and returned as equipped.
/// Exactly one returned skin is marked as equipped.
#[tracing::instrument]
pub async fn get_available_skins() -> crate::Result<Vec<Skin>> {
    let state = State::get().await?;

    let selected_credentials = match active_skin_account(&state.pool).await? {
        Some(ActiveSkinAccount::Microsoft(credentials)) => credentials,
        Some(ActiveSkinAccount::Yggdrasil(account_id)) => {
            return get_available_skins_for_yggdrasil(&state, account_id).await;
        }
        None => {
            let fallback_default_skin = get_fallback_default_skin()?;

            return Ok(assets::DEFAULT_SKINS
                .iter()
                .map(|skin| Skin {
                    is_equipped: skin.texture_key
                        == fallback_default_skin.texture_key
                        && skin.variant == fallback_default_skin.variant,
                    ..skin.clone()
                })
                .collect());
        }
    };

    let online_profile = selected_credentials.online_profile_fresh().await;
    let profile_id = online_profile
        .as_ref()
        .map_or(selected_credentials.offline_profile.id, |profile| {
            profile.id
        });

    let current_skin = online_profile
        .as_ref()
        .map(|profile| profile.current_skin())
        .transpose()?;
    let current_cape_id = online_profile
        .as_ref()
        .and_then(|profile| profile.current_cape())
        .map(|cape| cape.id);
    let pending_skin_change = pending_effective_skin_change(profile_id).await;
    let pending_unequip = pending_skin_change
        .as_ref()
        .is_some_and(PendingEffectiveSkinChange::is_unequip);
    let pending_skin = pending_skin_change
        .as_ref()
        .and_then(PendingEffectiveSkinChange::skin);

    let fallback_default_skin = get_fallback_default_skin()?;
    let current_skin_texture_key = pending_skin.as_ref().map_or_else(
        || {
            if pending_unequip {
                Arc::clone(&fallback_default_skin.texture_key)
            } else if let Some(current_skin) = current_skin {
                current_skin.texture_key()
            } else {
                Arc::clone(&fallback_default_skin.texture_key)
            }
        },
        |skin| skin.texture_key.clone(),
    );
    let current_skin_variant = pending_skin.as_ref().map_or_else(
        || {
            if pending_unequip {
                fallback_default_skin.variant
            } else if let Some(current_skin) = current_skin {
                current_skin.variant
            } else {
                fallback_default_skin.variant
            }
        },
        |skin| skin.variant,
    );
    let current_cape_id = pending_skin.as_ref().map_or(
        if pending_unequip {
            None
        } else if current_skin.is_some() {
            current_cape_id
        } else {
            None
        },
        |skin| skin.cape_id,
    );
    let mut found_equipped_skin = false;
    let mut available_skins = Vec::new();
    let mut custom_skins = Vec::new();
    let mut saved_default_skins = Vec::new();

    for mut custom_skin in CustomMinecraftSkin::get_all(profile_id, &state.pool)
        .await?
        .collect::<Vec<_>>()
        .await
    {
        let is_saved_default_skin =
            is_bundled_skin(&custom_skin.texture_key, custom_skin.variant);
        let current_skin_sync =
            if pending_skin.is_some() || current_skin.is_none() {
                SavedSkinSync {
                    is_current_skin: custom_skin.texture_key
                        == current_skin_texture_key.as_ref()
                        && custom_skin.variant == current_skin_variant
                        && custom_skin.cape_id == current_cape_id,
                    settings_changed: false,
                }
            } else {
                sync_saved_skin_with_current_profile(
                    &mut custom_skin,
                    &current_skin_texture_key,
                    current_skin_variant,
                    current_cape_id,
                )
            };

        let synced_texture_blob = if current_skin_sync.settings_changed {
            let texture_blob = custom_skin.texture_blob(&state.pool).await?;

            if is_saved_default_skin && custom_skin.cape_id.is_none() {
                custom_skin.remove(profile_id, &state.pool).await?;
            } else {
                CustomMinecraftSkin::add(
                    profile_id,
                    &custom_skin.texture_key,
                    &texture_blob,
                    custom_skin.variant,
                    custom_skin.cape_id,
                    CustomMinecraftSkinInsertPosition::Bottom,
                    &state.pool,
                )
                .await?;
            }

            Some(texture_blob)
        } else {
            None
        };

        if is_saved_default_skin {
            if custom_skin.cape_id.is_some() {
                saved_default_skins.push(custom_skin);
            }
            continue;
        }

        let is_equipped =
            !found_equipped_skin && current_skin_sync.is_current_skin;

        found_equipped_skin |= is_equipped;

        let texture_blob = match synced_texture_blob {
            Some(texture_blob) => texture_blob,
            None => custom_skin.texture_blob(&state.pool).await?,
        };

        custom_skins.push(Skin {
            name: None,
            section: None,
            variant: custom_skin.variant,
            cape_id: custom_skin.cape_id,
            texture: png_util::blob_to_data_url(texture_blob)
                .or_else(|| {
                    png_util::blob_to_data_url(include_bytes!(
                        "minecraft_skins/assets/default/MissingNo.png"
                    ))
                })
                .unwrap(),
            source: SkinSource::Custom,
            is_equipped,
            texture_key: custom_skin.texture_key.into(),
        });
    }

    available_skins.extend(custom_skins);

    for default_skin in assets::DEFAULT_SKINS.iter() {
        let is_equipped = !found_equipped_skin
            && default_skin.texture_key == current_skin_texture_key
            && default_skin.variant == current_skin_variant;
        let saved_cape_id = saved_default_skins
            .iter()
            .find(|skin| {
                skin.texture_key.as_str() == default_skin.texture_key.as_ref()
                    && skin.variant == default_skin.variant
            })
            .and_then(|skin| skin.cape_id);

        found_equipped_skin |= is_equipped;

        available_skins.push(Skin {
            texture_key: Arc::clone(&default_skin.texture_key),
            name: default_skin.name.as_ref().cloned(),
            section: default_skin.section.as_ref().cloned(),
            variant: default_skin.variant,
            cape_id: if is_equipped {
                current_cape_id
            } else {
                saved_cape_id
            },
            texture: Arc::clone(&default_skin.texture),
            source: SkinSource::Default,
            is_equipped,
        });
    }

    // Keep the active Mojang skin visible even if the app has never saved it.
    if !found_equipped_skin {
        if let Some(mut skin) = pending_skin {
            skin.is_equipped = true;
            available_skins.push(skin);
        } else if let Some(current_skin) = current_skin {
            available_skins.push(Skin {
                texture_key: current_skin_texture_key,
                name: current_skin.name.as_deref().map(Arc::from),
                section: None,
                variant: current_skin_variant,
                cape_id: current_cape_id,
                texture: Arc::clone(&current_skin.url),
                source: SkinSource::CustomExternal,
                is_equipped: true,
            });
        }
    }

    Ok(available_skins)
}

/// Adds or updates a skin in the app database and equips it for the current profile.
/// Bundled default skins are only persisted when they have an associated cape.
#[tracing::instrument(skip(texture_blob))]
pub async fn add_and_equip_custom_skin(
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape: Option<Cape>,
) -> crate::Result<Skin> {
    let (skin_width, skin_height) = png_util::dimensions(&texture_blob)?;
    if skin_width != 64 || ![32, 64].contains(&skin_height) {
        bail!(ErrorKind::InvalidSkinTexture);
    }

    let state = State::get().await?;
    let active_account = active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?;
    let local_texture_key = local_skin_texture_key(&texture_blob);

    match active_account {
        ActiveSkinAccount::Microsoft(selected_credentials) => {
            let cape_id = cape.map(|cape| cape.id);
            CustomMinecraftSkin::add(
                selected_credentials.offline_profile.id,
                &local_texture_key,
                &texture_blob,
                variant,
                cape_id,
                CustomMinecraftSkinInsertPosition::Top,
                &state.pool,
            )
            .await?;

            set_pending_skin_change(PendingSkinChange::AddAndEquipCustom {
                selected_credentials,
                texture_blob: Bytes::clone(&texture_blob),
                variant,
                cape_id,
                local_texture_key: Arc::clone(&local_texture_key),
            })
            .await;

            Ok(Skin {
                texture_key: local_texture_key,
                name: None,
                section: None,
                variant,
                cape_id,
                texture: png_util::blob_to_data_url(texture_blob)
                    .or_else(|| {
                        png_util::blob_to_data_url(include_bytes!(
                            "minecraft_skins/assets/default/MissingNo.png"
                        ))
                    })
                    .unwrap(),
                source: SkinSource::Custom,
                is_equipped: true,
            })
        }
        ActiveSkinAccount::Yggdrasil(account_id) => {
            CustomMinecraftSkin::add(
                account_id,
                &local_texture_key,
                &texture_blob,
                variant,
                None,
                CustomMinecraftSkinInsertPosition::Top,
                &state.pool,
            )
            .await?;

            crate::api::yggdrasil_auth::upload_skin(
                account_id,
                texture_blob.to_vec(),
                variant == MinecraftSkinVariant::Slim,
            )
            .await?;

            Ok(Skin {
                texture_key: local_texture_key,
                name: None,
                section: None,
                variant,
                cape_id: None,
                texture: png_util::blob_to_data_url(texture_blob)
                    .or_else(|| {
                        png_util::blob_to_data_url(include_bytes!(
                            "minecraft_skins/assets/default/MissingNo.png"
                        ))
                    })
                    .unwrap(),
                source: SkinSource::Custom,
                is_equipped: true,
            })
        }
    }
}

async fn add_and_equip_custom_skin_now(
    selected_credentials: &Credentials,
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape_id: Option<Uuid>,
    local_texture_key: &str,
) -> crate::Result<()> {
    let state = State::get().await?;

    let previous_profile = selected_credentials
        .online_profile_fresh()
        .await
        .ok_or(ErrorKind::OnlineMinecraftProfileUnavailable {
            user_name: selected_credentials.offline_profile.name.clone(),
        })?;

    preserve_current_profile_skin(&state, &previous_profile).await?;

    // Mojang only gives us the new texture key after accepting the uploaded skin.
    // Use the profile from that response when possible, and fetch it only if that
    // response cannot be read.
    let profile = mojang_api::MinecraftSkinOperation::equip(
        selected_credentials,
        stream::iter([Ok::<_, String>(Bytes::clone(&texture_blob))]),
        variant,
    )
    .await?;

    let profile = match profile {
        Some(profile) => profile,
        None => selected_credentials.refresh_online_profile().await.ok_or(
            ErrorKind::OnlineMinecraftProfileUnavailable {
                user_name: selected_credentials.offline_profile.name.clone(),
            },
        )?,
    };

    let equipped_skin = profile.current_skin()?;
    let equipped_skin_texture_key = equipped_skin.texture_key();
    let equipped_skin_variant = equipped_skin.variant;
    let insert_position = if local_texture_key
        != equipped_skin_texture_key.as_ref()
    {
        CustomMinecraftSkin::get_by_texture(
            profile.id,
            local_texture_key,
            &state.pool,
        )
        .await?
        .map_or(CustomMinecraftSkinInsertPosition::Top, |skin| {
            CustomMinecraftSkinInsertPosition::At(skin.display_order)
        })
    } else {
        CustomMinecraftSkinInsertPosition::Top
    };

    let persistence_result = if cape_id.is_none()
        && is_bundled_skin(&equipped_skin_texture_key, equipped_skin_variant)
    {
        CustomMinecraftSkin {
            texture_key: equipped_skin_texture_key.to_string(),
            variant: equipped_skin_variant,
            cape_id: None,
            display_order: 0,
        }
        .remove(profile.id, &state.pool)
        .await
    } else {
        CustomMinecraftSkin::add(
            profile.id,
            &equipped_skin_texture_key,
            &texture_blob,
            variant,
            cape_id,
            insert_position,
            &state.pool,
        )
        .await
    };

    if let Err(error) = persistence_result {
        refresh_profile_cache(selected_credentials).await;
        return Err(error);
    }

    if local_texture_key != equipped_skin_texture_key.as_ref() {
        CustomMinecraftSkin {
            texture_key: local_texture_key.to_string(),
            variant,
            cape_id,
            display_order: 0,
        }
        .remove(profile.id, &state.pool)
        .await?;
    }

    if let Err(error) = sync_cape(selected_credentials, &profile, cape_id).await
    {
        refresh_profile_cache(selected_credentials).await;
        return Err(error);
    }

    Ok(())
}

/// Equips the given skin for the currently selected Minecraft profile, then applies its cape.
/// If the skin is already equipped, it will be re-equipped.
///
/// This does not check whether a custom skin exists in the app database.
#[tracing::instrument]
pub async fn equip_skin(skin: Skin) -> crate::Result<()> {
    let state = State::get().await?;
    match active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?
    {
        ActiveSkinAccount::Microsoft(selected_credentials) => {
            set_pending_skin_change(PendingSkinChange::Equip {
                selected_credentials,
                skin,
            })
            .await;
            Ok(())
        }
        ActiveSkinAccount::Yggdrasil(account_id) => {
            let texture_blob = read_texture_bytes(&skin.texture).await?;
            crate::api::yggdrasil_auth::upload_skin(
                account_id,
                texture_blob,
                skin.variant == MinecraftSkinVariant::Slim,
            )
            .await?;
            Ok(())
        }
    }
}

async fn equip_skin_now(
    selected_credentials: &Credentials,
    skin: &Skin,
) -> crate::Result<()> {
    let state = State::get().await?;

    let profile = selected_credentials.online_profile_fresh().await.ok_or(
        ErrorKind::OnlineMinecraftProfileUnavailable {
            user_name: selected_credentials.offline_profile.name.clone(),
        },
    )?;

    preserve_current_profile_skin(&state, &profile).await?;

    let texture_blob = png_util::url_to_data_stream(&skin.texture)
        .await?
        .try_fold(Vec::new(), |mut texture, chunk| async move {
            texture.extend_from_slice(&chunk);
            Ok(texture)
        })
        .await?;

    let profile = mojang_api::MinecraftSkinOperation::equip(
        selected_credentials,
        stream::iter([Ok::<_, String>(Bytes::from(texture_blob.clone()))]),
        skin.variant,
    )
    .await?;

    let profile = match profile {
        Some(profile) => profile,
        None => selected_credentials.refresh_online_profile().await.ok_or(
            ErrorKind::OnlineMinecraftProfileUnavailable {
                user_name: selected_credentials.offline_profile.name.clone(),
            },
        )?,
    };

    if let Err(error) =
        persist_equipped_skin(&state, &profile, skin, &texture_blob).await
    {
        refresh_profile_cache(selected_credentials).await;
        return Err(error);
    }

    if let Err(error) =
        sync_cape(selected_credentials, &profile, skin.cape_id).await
    {
        refresh_profile_cache(selected_credentials).await;
        return Err(error);
    }

    Ok(())
}

async fn persist_equipped_skin(
    state: &State,
    profile: &MinecraftProfile,
    skin: &Skin,
    texture_blob: &[u8],
) -> crate::Result<()> {
    let equipped_skin = profile.current_skin()?;
    let equipped_skin_texture_key = equipped_skin.texture_key();
    let equipped_skin_variant = equipped_skin.variant;
    let texture_key_changed =
        skin.texture_key.as_ref() != equipped_skin_texture_key.as_ref();
    let insert_position = if texture_key_changed {
        CustomMinecraftSkin::get_by_texture(
            profile.id,
            &skin.texture_key,
            &state.pool,
        )
        .await?
        .map_or(
            CustomMinecraftSkinInsertPosition::Bottom,
            |saved_skin| {
                CustomMinecraftSkinInsertPosition::At(saved_skin.display_order)
            },
        )
    } else {
        CustomMinecraftSkinInsertPosition::Bottom
    };

    if skin.cape_id.is_none()
        && is_bundled_skin(&equipped_skin_texture_key, equipped_skin_variant)
    {
        CustomMinecraftSkin {
            texture_key: equipped_skin_texture_key.to_string(),
            variant: equipped_skin_variant,
            cape_id: None,
            display_order: 0,
        }
        .remove(profile.id, &state.pool)
        .await?;
    } else if texture_key_changed || !matches!(&skin.source, SkinSource::Custom)
    {
        CustomMinecraftSkin::add(
            profile.id,
            &equipped_skin_texture_key,
            texture_blob,
            equipped_skin_variant,
            skin.cape_id,
            insert_position,
            &state.pool,
        )
        .await?;
    }

    if texture_key_changed {
        CustomMinecraftSkin {
            texture_key: skin.texture_key.to_string(),
            variant: skin.variant,
            cape_id: skin.cape_id,
            display_order: 0,
        }
        .remove(profile.id, &state.pool)
        .await?;
    }

    Ok(())
}

/// Removes a custom skin from the app database.
///
/// The player will continue to be equipped with the same skin and cape as before, even if
/// the currently selected skin is the one being removed. This gives frontend code more options
/// to decide between unequipping strategies: falling back to other custom skin, to a default
/// skin, letting the user choose another skin, etc.
#[tracing::instrument]
pub async fn remove_custom_skin(skin: Skin) -> crate::Result<()> {
    let state = State::get().await?;

    let active_account = active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?;
    let owner_id = active_account.owner_id();

    CustomMinecraftSkin {
        texture_key: skin.texture_key.to_string(),
        variant: skin.variant,
        cape_id: skin.cape_id,
        display_order: 0,
    }
    .remove(owner_id, &state.pool)
    .await?;

    if matches!(active_account, ActiveSkinAccount::Microsoft(_)) {
        cancel_pending_skin_change_for_skin(owner_id, &skin).await;
    }

    Ok(())
}

/// Persists the custom saved skin order for the currently selected Minecraft profile.
#[tracing::instrument]
pub async fn set_custom_skin_order(
    texture_keys: Vec<String>,
) -> crate::Result<()> {
    let state = State::get().await?;

    let owner_id = active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?
        .owner_id();

    CustomMinecraftSkin::set_order(owner_id, &texture_keys, &state.pool).await
}

/// Adds or updates a saved skin locally without applying it to Mojang.
///
/// This is used by the skin editor. If the edited skin is currently equipped, the caller should
/// queue a separate equip operation after saving the local row.
#[tracing::instrument(skip(texture_blob))]
pub async fn save_custom_skin(
    mut skin: Skin,
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape: Option<Cape>,
    replace_texture: bool,
) -> crate::Result<Skin> {
    let (skin_width, skin_height) = png_util::dimensions(&texture_blob)?;
    if skin_width != 64 || ![32, 64].contains(&skin_height) {
        bail!(ErrorKind::InvalidSkinTexture);
    }

    let state = State::get().await?;

    let active_account = active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?;
    let owner_id = active_account.owner_id();

    let old_texture_key = Arc::clone(&skin.texture_key);
    let texture_key = if replace_texture {
        local_skin_texture_key(&texture_blob)
    } else {
        Arc::clone(&skin.texture_key)
    };
    let cape_id = if matches!(active_account, ActiveSkinAccount::Microsoft(_)) {
        cape.map(|cape| cape.id)
    } else {
        None
    };
    let insert_position = if replace_texture && old_texture_key != texture_key {
        CustomMinecraftSkin::get_by_texture(
            owner_id,
            &old_texture_key,
            &state.pool,
        )
        .await?
        .map_or(CustomMinecraftSkinInsertPosition::Bottom, |skin| {
            CustomMinecraftSkinInsertPosition::At(skin.display_order)
        })
    } else {
        CustomMinecraftSkinInsertPosition::Bottom
    };

    if cape_id.is_none() && is_bundled_skin(&texture_key, variant) {
        CustomMinecraftSkin {
            texture_key: texture_key.to_string(),
            variant,
            cape_id: None,
            display_order: 0,
        }
        .remove(owner_id, &state.pool)
        .await?;
    } else {
        CustomMinecraftSkin::add(
            owner_id,
            &texture_key,
            &texture_blob,
            variant,
            cape_id,
            insert_position,
            &state.pool,
        )
        .await?;
    }

    if replace_texture && old_texture_key != texture_key {
        CustomMinecraftSkin {
            texture_key: old_texture_key.to_string(),
            variant: skin.variant,
            cape_id: skin.cape_id,
            display_order: 0,
        }
        .remove(owner_id, &state.pool)
        .await?;
    }

    skin.texture_key = texture_key;
    skin.variant = variant;
    skin.cape_id = cape_id;
    skin.texture = png_util::blob_to_data_url(texture_blob)
        .or_else(|| {
            png_util::blob_to_data_url(include_bytes!(
                "minecraft_skins/assets/default/MissingNo.png"
            ))
        })
        .unwrap();

    Ok(skin)
}

/// Unequips the currently equipped skin for the currently selected Minecraft profile, resetting
/// it to one of the default skins and unequipping any cape.
#[tracing::instrument]
pub async fn unequip_skin() -> crate::Result<()> {
    let state = State::get().await?;
    match active_skin_account(&state.pool)
        .await?
        .ok_or(ErrorKind::NotLoggedIn)?
    {
        ActiveSkinAccount::Microsoft(selected_credentials) => {
            set_pending_skin_change(PendingSkinChange::Unequip {
                selected_credentials,
            })
            .await;
            Ok(())
        }
        ActiveSkinAccount::Yggdrasil(account_id) => {
            crate::api::yggdrasil_auth::reset_skin(account_id).await?;
            Ok(())
        }
    }
}

async fn unequip_skin_now(
    selected_credentials: &Credentials,
) -> crate::Result<()> {
    let state = State::get().await?;

    let profile = selected_credentials.online_profile_fresh().await.ok_or(
        ErrorKind::OnlineMinecraftProfileUnavailable {
            user_name: selected_credentials.offline_profile.name.clone(),
        },
    )?;

    preserve_current_profile_skin(&state, &profile).await?;

    mojang_api::MinecraftSkinOperation::unequip_any(selected_credentials)
        .await?;

    if let Err(error) = sync_cape(selected_credentials, &profile, None).await {
        refresh_profile_cache(selected_credentials).await;
        return Err(error);
    }

    Ok(())
}

/// Normalizes the texture of a Minecraft skin to the modern 64x64 format, handling
/// legacy 64x32 skins as the vanilla game client does. This function prioritizes
/// PNG encoding speed over compression density, so the resulting textures are better
/// suited for display purposes, not persistent storage or transmission.
///
/// The normalized texture is returned as PNG bytes.
#[tracing::instrument]
pub async fn normalize_skin_texture(
    texture: &UrlOrBlob,
) -> crate::Result<Bytes> {
    png_util::normalize_skin_texture(texture).await
}

/// Sends any pending skin change immediately.
///
/// This is used before launching Minecraft and before closing the app so the debounced
/// skin selection is still applied for those boundary cases.
#[tracing::instrument]
pub async fn flush_pending_skin_change() -> crate::Result<()> {
    flush_pending_skin_change_inner(None).await
}

/// Sends any pending skin change for a specific Minecraft account immediately.
#[tracing::instrument]
pub async fn flush_pending_skin_change_for_profile(
    profile_id: Uuid,
) -> crate::Result<()> {
    flush_pending_skin_change_inner(Some(PendingSkinChangeFilter::Profile(
        profile_id,
    )))
    .await
}

async fn set_pending_skin_change(change: PendingSkinChange) {
    let profile_id = change.profile_id();
    let generation = {
        let mut state = PENDING_SKIN_CHANGE.lock().await;
        let generation = state
            .pending
            .get(&profile_id)
            .map_or(1, |entry| entry.generation.wrapping_add(1));

        state.pending.insert(
            profile_id,
            PendingSkinChangeEntry {
                change,
                generation,
                attempts: 0,
            },
        );

        generation
    };

    schedule_pending_skin_change_flush(
        profile_id,
        generation,
        SKIN_CHANGE_DEBOUNCE,
    );
}

/// Delay before the `attempts`-th retry, doubling from [`SKIN_CHANGE_DEBOUNCE`]
/// up to [`SKIN_CHANGE_MAX_RETRY_BACKOFF`].
fn skin_change_retry_delay(attempts: u32) -> Duration {
    SKIN_CHANGE_DEBOUNCE
        .saturating_mul(1u32 << attempts.min(5))
        .min(SKIN_CHANGE_MAX_RETRY_BACKOFF)
}

fn schedule_pending_skin_change_flush(
    profile_id: Uuid,
    generation: u64,
    delay: Duration,
) {
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;

        if let Err(error) = flush_pending_skin_change_inner(Some(
            PendingSkinChangeFilter::Generation {
                profile_id,
                generation,
            },
        ))
        .await
        {
            let _ = crate::event::emit::emit_warning(&format!(
                "Failed to apply pending Minecraft skin change: {error}"
            ))
            .await;
        }
    });
}

async fn pending_effective_skin_change(
    profile_id: Uuid,
) -> Option<PendingEffectiveSkinChange> {
    let state = PENDING_SKIN_CHANGE.lock().await;

    state
        .pending
        .get(&profile_id)
        .map(|entry| match &entry.change {
            PendingSkinChange::AddAndEquipCustom {
                texture_blob,
                variant,
                cape_id,
                local_texture_key,
                ..
            } => PendingEffectiveSkinChange::AddAndEquipCustom {
                texture_key: Arc::clone(local_texture_key),
                texture_blob: Bytes::clone(texture_blob),
                variant: *variant,
                cape_id: *cape_id,
            },
            PendingSkinChange::Equip { skin, .. } => {
                PendingEffectiveSkinChange::Equip { skin: skin.clone() }
            }
            PendingSkinChange::Unequip { .. } => {
                PendingEffectiveSkinChange::Unequip
            }
        })
}

async fn cancel_pending_skin_change_for_skin(profile_id: Uuid, skin: &Skin) {
    let mut state = PENDING_SKIN_CHANGE.lock().await;
    let should_cancel = state
        .pending
        .get(&profile_id)
        .is_some_and(|entry| entry.change.matches_skin(skin));

    if should_cancel {
        state.pending.remove(&profile_id);
    }
}

#[derive(Clone, Copy, Debug)]
enum PendingSkinChangeFilter {
    Generation { profile_id: Uuid, generation: u64 },
    Profile(Uuid),
}

async fn flush_pending_skin_change_inner(
    filter: Option<PendingSkinChangeFilter>,
) -> crate::Result<()> {
    let _guard = SKIN_CHANGE_FLUSH_LOCK.lock().await;

    loop {
        let entry = {
            let mut state = PENDING_SKIN_CHANGE.lock().await;

            match filter {
                Some(PendingSkinChangeFilter::Generation {
                    profile_id,
                    generation,
                }) => {
                    let Some(entry) = state.pending.get(&profile_id) else {
                        return Ok(());
                    };

                    if entry.generation != generation {
                        return Ok(());
                    }

                    state.pending.remove(&profile_id)
                }
                Some(PendingSkinChangeFilter::Profile(profile_id)) => {
                    state.pending.remove(&profile_id)
                }
                None => {
                    let profile_id = state.pending.keys().next().copied();
                    profile_id.and_then(|profile_id| {
                        state.pending.remove(&profile_id)
                    })
                }
            }
        };

        let Some(entry) = entry else {
            return Ok(());
        };

        if let Err(error) = execute_pending_skin_change(&entry.change).await {
            let profile_id = entry.change.profile_id();
            let generation = entry.generation;
            let attempts = entry.attempts.saturating_add(1);

            if attempts >= SKIN_CHANGE_MAX_ATTEMPTS {
                tracing::warn!(
                    "Giving up on the pending Minecraft skin change for {profile_id} after {attempts} attempts: {error}"
                );

                return Err(error);
            }

            let mut state = PENDING_SKIN_CHANGE.lock().await;
            state
                .pending
                .entry(profile_id)
                .or_insert(PendingSkinChangeEntry { attempts, ..entry });
            drop(state);

            schedule_pending_skin_change_flush(
                profile_id,
                generation,
                skin_change_retry_delay(attempts),
            );

            return Err(error);
        }

        if filter.is_some() {
            return Ok(());
        }
    }
}

async fn execute_pending_skin_change(
    change: &PendingSkinChange,
) -> crate::Result<()> {
    match change {
        PendingSkinChange::AddAndEquipCustom {
            selected_credentials,
            texture_blob,
            variant,
            cape_id,
            local_texture_key,
        } => {
            add_and_equip_custom_skin_now(
                selected_credentials,
                Bytes::clone(texture_blob),
                *variant,
                *cape_id,
                local_texture_key,
            )
            .await
        }
        PendingSkinChange::Equip {
            selected_credentials,
            skin,
        } => equip_skin_now(selected_credentials, skin).await,
        PendingSkinChange::Unequip {
            selected_credentials,
        } => unequip_skin_now(selected_credentials).await,
    }
}

/// Reads and validates a skin texture file from the given path.
/// Returns the file content as bytes if it's a valid skin texture (PNG with 64x64 or 64x32 dimensions).
#[tracing::instrument]
pub async fn get_dragged_skin_data(
    path: &std::path::Path,
) -> crate::Result<Bytes> {
    if let Some(extension) = path.extension() {
        if extension.to_string_lossy().to_lowercase() != "png" {
            bail!(ErrorKind::InvalidSkinTexture);
        }
    } else {
        bail!(ErrorKind::InvalidSkinTexture);
    }

    tracing::debug!("Reading file: {:?}", path);

    if !path.exists() {
        return Err(anyhow!("file {} does not exist", path.display()))
            .context(ErrorKind::InvalidSkinTexture);
    }

    let data = tokio::fs::read(path)
        .await
        .context(format!("failed to read file {}", path.display()))?;
    tracing::debug!("File read successfully, size: {} bytes", data.len());

    let url_or_blob = UrlOrBlob::Blob(data.clone().into());

    normalize_skin_texture(&url_or_blob)
        .await
        .context("failed to normalize skin texture")
        .context(ErrorKind::InvalidSkinTexture)?;
    Ok(data.into())
}

async fn preserve_current_profile_skin(
    state: &State,
    profile: &MinecraftProfile,
) -> crate::Result<()> {
    let current_skin = profile.current_skin()?;
    let current_skin_texture_key = current_skin.texture_key();
    let current_cape_id = profile.current_cape().map(|cape| cape.id);

    if is_bundled_skin_texture(&current_skin_texture_key) {
        return Ok(());
    }

    if let Some(saved_skin) = CustomMinecraftSkin::get_by_texture(
        profile.id,
        &current_skin_texture_key,
        &state.pool,
    )
    .await?
    {
        if saved_skin.variant == current_skin.variant
            && saved_skin.cape_id == current_cape_id
        {
            return Ok(());
        }

        let texture = saved_skin.texture_blob(&state.pool).await?;
        CustomMinecraftSkin::add(
            profile.id,
            &current_skin_texture_key,
            &texture,
            current_skin.variant,
            current_cape_id,
            CustomMinecraftSkinInsertPosition::Bottom,
            &state.pool,
        )
        .await?;

        return Ok(());
    }

    let texture = png_util::url_to_data_stream(&current_skin.url)
        .await?
        .try_fold(Vec::new(), |mut texture, chunk| async move {
            texture.extend_from_slice(&chunk);
            Ok(texture)
        })
        .await?;

    CustomMinecraftSkin::add(
        profile.id,
        &current_skin_texture_key,
        &texture,
        current_skin.variant,
        current_cape_id,
        CustomMinecraftSkinInsertPosition::Bottom,
        &state.pool,
    )
    .await?;

    Ok(())
}

async fn refresh_profile_cache(selected_credentials: &Credentials) {
    let _ = selected_credentials.refresh_online_profile().await;
}

fn is_bundled_skin_texture(texture_key: &str) -> bool {
    assets::DEFAULT_SKINS
        .iter()
        .any(|default_skin| default_skin.texture_key.as_ref() == texture_key)
}

fn is_bundled_skin(texture_key: &str, variant: MinecraftSkinVariant) -> bool {
    assets::DEFAULT_SKINS.iter().any(|default_skin| {
        default_skin.texture_key.as_ref() == texture_key
            && default_skin.variant == variant
    })
}

fn get_fallback_default_skin() -> crate::Result<&'static Skin> {
    assets::DEFAULT_SKINS
        .iter()
        .find(|skin| {
            skin.name.as_deref() == Some("Steve")
                && skin.variant == MinecraftSkinVariant::Classic
        })
        .or_else(|| {
            assets::DEFAULT_SKINS
                .iter()
                .find(|skin| skin.name.as_deref() == Some("Steve"))
        })
        .or_else(|| assets::DEFAULT_SKINS.first())
        .context("no bundled default skins found")
}

fn local_skin_texture_key(texture_blob: &[u8]) -> Arc<str> {
    Arc::from(format!(
        "local-{}",
        crate::util::content_hash::encode_hex(
            sha2::Sha256::digest(texture_blob).as_slice(),
        ),
    ))
}

#[derive(Debug, PartialEq, Eq)]
struct SavedSkinSync {
    is_current_skin: bool,
    settings_changed: bool,
}

fn sync_saved_skin_with_current_profile(
    saved_skin: &mut CustomMinecraftSkin,
    current_skin_texture_key: &str,
    current_skin_variant: MinecraftSkinVariant,
    current_cape_id: Option<Uuid>,
) -> SavedSkinSync {
    if saved_skin.texture_key != current_skin_texture_key {
        return SavedSkinSync {
            is_current_skin: false,
            settings_changed: false,
        };
    }

    let settings_changed = saved_skin.variant != current_skin_variant
        || saved_skin.cape_id != current_cape_id;

    if settings_changed {
        saved_skin.variant = current_skin_variant;
        saved_skin.cape_id = current_cape_id;
    }

    SavedSkinSync {
        is_current_skin: true,
        settings_changed,
    }
}

/// Sets the equipped cape to the skin's associated cape, or no cape.
async fn sync_cape(
    selected_credentials: &Credentials,
    profile: &MinecraftProfile,
    target_cape_id: Option<Uuid>,
) -> crate::Result<()> {
    let current_cape_id = profile.current_cape().map(|cape| cape.id);

    if current_cape_id != target_cape_id {
        match target_cape_id {
            Some(cape_id) => {
                mojang_api::MinecraftCapeOperation::equip(
                    selected_credentials,
                    cape_id,
                )
                .await?
            }
            None => {
                mojang_api::MinecraftCapeOperation::unequip_any(
                    selected_credentials,
                )
                .await?
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod skin_change_retry_tests {
    use super::{
        SKIN_CHANGE_DEBOUNCE, SKIN_CHANGE_MAX_ATTEMPTS,
        SKIN_CHANGE_MAX_RETRY_BACKOFF, skin_change_retry_delay,
    };

    #[test]
    fn first_retry_waits_longer_than_the_debounce() {
        assert!(skin_change_retry_delay(1) > SKIN_CHANGE_DEBOUNCE);
    }

    #[test]
    fn delay_doubles_until_it_reaches_the_cap() {
        for attempts in 1..SKIN_CHANGE_MAX_ATTEMPTS {
            let previous = skin_change_retry_delay(attempts - 1);
            let current = skin_change_retry_delay(attempts);

            assert!(
                current >= previous,
                "attempt {attempts} backed off less than the one before it"
            );
            assert!(
                current <= SKIN_CHANGE_MAX_RETRY_BACKOFF,
                "attempt {attempts} exceeded the backoff cap"
            );
        }
    }

    // A skin server that is simply unreachable used to be retried every 10
    // seconds for the rest of the session, which is what let the exit path
    // block on the flush lock forever.
    #[test]
    fn giving_up_takes_minutes_not_seconds() {
        let total: std::time::Duration = (0..SKIN_CHANGE_MAX_ATTEMPTS)
            .map(skin_change_retry_delay)
            .sum();

        assert!(
            total >= std::time::Duration::from_secs(60),
            "backoff gives up after only {total:?}"
        );
    }
}
