//! Authentication flow interface

use anyhow::Context;
use reqwest::StatusCode;

use crate::State;
use crate::analytics::{self, AppEventType, MicrosoftSignInFailureReason};
use crate::state::{
    Credentials, MinecraftAuthenticationError, MinecraftLoginFlow,
};
use crate::util::fetch::INSECURE_REQWEST_CLIENT;

#[tracing::instrument]
pub async fn check_reachable() -> crate::Result<()> {
    let resp = INSECURE_REQWEST_CLIENT
        .get("https://sessionserver.mojang.com/session/minecraft/hasJoined")
        .send()
        .await?;
    if resp.status() == StatusCode::NO_CONTENT {
        return Ok(());
    }
    resp.error_for_status()?;
    Ok(())
}

#[tracing::instrument]
pub async fn begin_login() -> crate::Result<MinecraftLoginFlow> {
    let state = State::get().await?;

    crate::state::login_begin(&state.pool).await
}

#[tracing::instrument]
pub async fn finish_login(
    code: &str,
    flow: MinecraftLoginFlow,
) -> crate::Result<Credentials> {
    let state = State::get().await?;

    let credentials =
        crate::state::login_finish(code, flow, &state.pool).await?;
    crate::yggdrasil_auth::clear_default_user(&state.pool).await?;

    if let Err(error) =
        crate::onboarding_checklist::mark_logged_into_minecraft().await
    {
        tracing::warn!(
            "Failed to mark Minecraft login in onboarding checklist: {error}"
        );
    }

    Ok(credentials)
}

#[tracing::instrument]
pub async fn get_default_user() -> crate::Result<Option<uuid::Uuid>> {
    let state = State::get().await?;
    let user = Credentials::get_default_credential(&state.pool).await?;
    Ok(user.map(|user| user.offline_profile.id))
}

#[tracing::instrument]
pub async fn set_default_user(user: uuid::Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    let users = Credentials::get_all(&state.pool).await?;
    let (_, mut user) = users
        .remove(&user)
        .context(format!("tried to get nonexistent user with ID {user}"))?;

    // Deactivate any Ely.by account: there is exactly one active account
    // across both providers, so picking a Microsoft account must unselect
    // any Ely.by account (and vice versa).
    sqlx::query!("UPDATE ely_users SET active = FALSE")
        .execute(&state.pool)
        .await?;

    user.active = true;
    user.upsert(&state.pool).await?;
    crate::yggdrasil_auth::clear_default_user(&state.pool).await?;

    Ok(())
}

/// Remove a user account from the database
#[tracing::instrument]
pub async fn remove_user(uuid: uuid::Uuid) -> crate::Result<()> {
    let state = State::get().await?;

    let users = Credentials::get_all(&state.pool).await?;

    if let Some((uuid, user)) = users.remove(&uuid) {
        Credentials::remove(uuid, &state.pool).await?;

        analytics::add_event(
            "Generic",
            AppEventType::MicrosoftSignOut {
                num_accounts_left: u32::try_from(users.len())
                    .unwrap_or(u32::MAX),
                was_active_account: user.active,
            },
        );

        if user.active
            && let Some((_, mut user)) = users.into_iter().next()
        {
            user.active = true;
            user.upsert(&state.pool).await?;
        }
    }

    Ok(())
}

/// Get a copy of the list of all user credentials
#[tracing::instrument]
pub async fn users() -> crate::Result<Vec<Credentials>> {
    let state = State::get().await?;
    let users = Credentials::get_all(&state.pool).await?;
    Ok(users.into_iter().map(|x| x.1).collect())
}

/// Resolves the selected identity for a local native game process.
pub async fn native_launch_session(
    provider: &str,
) -> crate::Result<serde_json::Value> {
    let state = State::get().await?;
    let pool = &state.pool;
    if provider == "yggdrasil"
        && let Some((credentials, provider)) =
            crate::yggdrasil_auth::active_for_launch(pool).await?
    {
        return Ok(serde_json::json!({
            "user_type": "yggdrasil",
            "name": credentials.offline_profile.name,
            "uuid": credentials.offline_profile.id,
            "access_token": credentials.access_token,
            "session_join_url": format!("{}/sessionserver/session/minecraft/join", provider.api_root.trim_end_matches('/')),
        }));
    }

    if provider == "ely_by"
        && let Some(account) =
            crate::state::ElyCredentials::get_active(pool).await?
    {
        return Ok(serde_json::json!({
            "user_type": "yggdrasil",
            "name": account.username,
            "uuid": account.uuid,
            "access_token": account.access_token,
            "session_join_url": "https://authserver.ely.by/session/join",
        }));
    }

    if provider == "offline"
        && let Some(account) =
            crate::state::OfflineCredentials::get_active(pool).await?
    {
        return Ok(serde_json::json!({
            "user_type": "offline",
            "name": account.username,
            "uuid": account.uuid,
        }));
    }

    if provider != "microsoft" {
        return Err(crate::ErrorKind::NotLoggedIn.into());
    }
    let account = Credentials::get_default_credential(pool)
        .await?
        .ok_or(crate::ErrorKind::NotLoggedIn)?;
    Ok(serde_json::json!({
        "user_type": "msa",
        "name": account.offline_profile.name,
        "uuid": account.offline_profile.id,
        "access_token": account.access_token,
    }))
}

/// Classifies why signing in to a Microsoft account failed with `error`.
#[must_use]
pub fn sign_in_failure_reason(
    error: &crate::Error,
) -> MicrosoftSignInFailureReason {
    if crate::error_kinds(error)
        .any(|kind| matches!(kind, crate::ErrorKind::NoMinecraftProfile))
    {
        return MicrosoftSignInFailureReason::NoMinecraftProfile;
    }

    match error
        .chain()
        .find_map(|cause| cause.downcast_ref::<MinecraftAuthenticationError>())
    {
        Some(error) => MicrosoftSignInFailureReason::Auth {
            code: error.error_code(),
            step: error.related_authentication_flow_step().map(Into::into),
        },
        None => MicrosoftSignInFailureReason::Other,
    }
}
