use std::sync::LazyLock;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail, ensure};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::State;
use crate::state::{Credentials, MinecraftProfile};
use crate::util::authlib_injector::InjectorProfile;

const API_LOCATION: &str = "x-authlib-injector-api-location";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    crate::install_crypto_provider();
    let builder = crate::util::fetch::reqwest_client_builder();
    #[cfg(test)]
    let builder = builder.no_proxy();
    builder
        .redirect(reqwest::redirect::Policy::none())
        .timeout(REQUEST_TIMEOUT)
        .build()
        .expect("Yggdrasil HTTP client")
});
static PENDING_LOGIN: Mutex<Option<PendingLogin>> = Mutex::const_new(None);
static REFRESH_LOCK: Mutex<()> = Mutex::const_new(());

#[derive(Clone, Serialize)]
pub struct Server {
    api_root: Url,
    name: String,
}

struct ResolvedServer {
    info: Server,
    metadata: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Profile {
    id: Uuid,
    name: String,
}

#[derive(Serialize)]
pub struct Account {
    account_id: Uuid,
    profile: Profile,
    server: Server,
    active: bool,
    auth_provider: &'static str,
}

#[derive(sqlx::FromRow)]
pub(crate) struct StoredAccount {
    account_id: String,
    api_root: String,
    server_name: String,
    metadata: String,
    profile_id: String,
    profile_name: String,
    access_token: String,
    client_token: String,
    active: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    access_token: String,
    client_token: String,
    selected_profile: Option<Profile>,
    #[serde(default)]
    available_profiles: Vec<Profile>,
}

struct PendingLogin {
    id: Uuid,
    created: Instant,
    server: ResolvedServer,
    auth: AuthResponse,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LoginResult {
    SignedIn {
        account: Account,
    },
    SelectProfile {
        request_id: Uuid,
        profiles: Vec<Profile>,
    },
}

fn checked_url(url: Url) -> anyhow::Result<Url> {
    let loopback = match url.host() {
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        Some(url::Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        None => false,
    };

    ensure!(
        url.host().is_some()
            && (url.scheme() == "https"
                || (url.scheme() == "http" && loopback)),
        "Use an HTTPS Yggdrasil server address (HTTP is supported on localhost)"
    );
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "The Yggdrasil address must not contain credentials, a query, or a fragment"
    );
    Ok(url)
}

fn endpoint(root: &Url, path: &[&str]) -> Url {
    let mut result = root.clone();
    result
        .path_segments_mut()
        .expect("HTTP URL")
        .pop_if_empty()
        .extend(path.iter().copied());
    result
}

async fn response_body(
    mut response: reqwest::Response,
) -> anyhow::Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .context("Could not read the Yggdrasil response")?
    {
        ensure!(
            body.len() + chunk.len() <= MAX_RESPONSE_BYTES,
            "The Yggdrasil response is too large"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn discover_get(mut url: Url) -> anyhow::Result<reqwest::Response> {
    for _ in 0..5 {
        let response = CLIENT
            .get(url.clone())
            .send()
            .await
            .context("Could not reach the Yggdrasil server")?;
        if !response.status().is_redirection() {
            return Ok(response);
        }
        let next = response
            .headers()
            .get(reqwest::header::LOCATION)
            .context("Yggdrasil redirect has no location")?
            .to_str()?;
        url = checked_url(url.join(next)?)?;
    }
    bail!("Too many redirects from the Yggdrasil server")
}

async fn metadata_from(
    response: reqwest::Response,
) -> anyhow::Result<ResolvedServer> {
    let api_root = checked_url(response.url().clone())?;
    ensure!(
        response.status().is_success(),
        "Yggdrasil metadata request returned HTTP {}",
        response.status()
    );
    let metadata = String::from_utf8(response_body(response).await?)
        .context("Yggdrasil metadata must be UTF-8")?;
    let json: serde_json::Value = serde_json::from_str(&metadata)
        .context("The server did not return Yggdrasil metadata")?;
    ensure!(
        json.get("meta").is_some_and(serde_json::Value::is_object)
            || json
                .get("skinDomains")
                .is_some_and(serde_json::Value::is_array)
            || json
                .get("signaturePublickey")
                .is_some_and(serde_json::Value::is_string),
        "The server did not return Yggdrasil metadata"
    );
    let name = json
        .pointer("/meta/serverName")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(api_root.host_str().unwrap_or("Yggdrasil"))
        .chars()
        .filter(|c| !c.is_control())
        .take(128)
        .collect();
    Ok(ResolvedServer {
        info: Server { api_root, name },
        metadata,
    })
}

fn parse_address(address: &str) -> anyhow::Result<Url> {
    let address = address.trim();
    let decoded;
    let address = if let Some(encoded) =
        address.strip_prefix("authlib-injector:yggdrasil-server:")
    {
        decoded = urlencoding::decode(encoded)
            .context("Invalid authlib-injector server link")?;
        decoded.as_ref()
    } else {
        address
    };
    let input = if address.contains("://") {
        Url::parse(address)
    } else {
        Url::parse(&format!("https://{address}"))
    }
    .context("Enter a valid Yggdrasil server address")?;
    checked_url(input)
}

async fn resolve(address: &str) -> anyhow::Result<ResolvedServer> {
    let first = discover_get(parse_address(address)?).await?;
    let location = first.url().clone();
    if let Some(header) = first.headers().get(API_LOCATION) {
        let advertised = checked_url(location.join(header.to_str()?)?)?;
        if advertised != location {
            return metadata_from(discover_get(advertised).await?).await;
        }
    }

    match metadata_from(first).await {
        Err(_) if location.path() == "/" => {
            metadata_from(
                discover_get(endpoint(&location, &["authlib-injector"]))
                    .await?,
            )
            .await
        }
        result => result,
    }
}

pub async fn inspect(address: &str) -> crate::Result<Server> {
    Ok(resolve(address).await?.info)
}

async fn auth_request(
    root: &Url,
    operation: &str,
    body: &serde_json::Value,
) -> anyhow::Result<reqwest::Response> {
    CLIENT
        .post(endpoint(root, &["authserver", operation]))
        .json(body)
        .send()
        .await
        .map_err(|_| {
            anyhow!("Could not reach the Yggdrasil authentication server")
        })
}

async fn auth_response(
    response: reqwest::Response,
    expected_client: &str,
) -> anyhow::Result<AuthResponse> {
    let status = response.status();
    ensure!(
        status.is_success(),
        "Yggdrasil authentication returned HTTP {status}"
    );
    let result: AuthResponse = serde_json::from_slice(
        &response_body(response).await?,
    )
    .map_err(|_| anyhow!("Invalid Yggdrasil authentication response"))?;
    ensure!(
        !result.access_token.trim().is_empty()
            && result.client_token == expected_client,
        "The Yggdrasil server returned an invalid token pair"
    );
    Ok(result)
}

pub async fn login(
    api_root: &str,
    username: &str,
    password: &str,
) -> crate::Result<LoginResult> {
    let client_token = Uuid::new_v4().to_string();
    let root = checked_url(
        Url::parse(api_root).context("Invalid Yggdrasil API address")?,
    )?;
    // Credentials only go to the API address already displayed in the dialog.
    // The authentication client does not follow redirects.
    let server = metadata_from(
        CLIENT
            .get(root)
            .send()
            .await
            .context("Could not read Yggdrasil metadata")?,
    )
    .await?;
    let response = auth_request(
        &server.info.api_root,
        "authenticate",
        &serde_json::json!({
            "username": username.trim(),
            "password": password,
            "clientToken": client_token,
            "requestUser": true,
            "agent": { "name": "Minecraft", "version": 1 },
        }),
    )
    .await?;
    let auth = auth_response(response, &client_token).await?;
    if let Some(profile) = auth.selected_profile.clone() {
        return Ok(LoginResult::SignedIn {
            account: save(server, auth, profile).await?,
        });
    }
    if auth.available_profiles.is_empty() {
        bail!("This Yggdrasil account has no Minecraft profile");
    }
    let id = Uuid::new_v4();
    let profiles = auth.available_profiles.clone();
    *PENDING_LOGIN.lock().await = Some(PendingLogin {
        id,
        created: Instant::now(),
        server,
        auth,
    });
    Ok(LoginResult::SelectProfile {
        request_id: id,
        profiles,
    })
}

pub async fn select_profile(
    request_id: Uuid,
    profile_id: Uuid,
) -> crate::Result<Account> {
    let attempt = {
        let mut pending = PENDING_LOGIN.lock().await;
        if pending.as_ref().is_none_or(|job| job.id != request_id) {
            bail!("Yggdrasil sign-in has expired. Start again");
        }
        pending.take().expect("checked pending login")
    };
    if attempt.created.elapsed() > Duration::from_secs(300) {
        bail!("Yggdrasil sign-in has expired. Start again");
    }
    let profile = attempt
        .auth
        .available_profiles
        .iter()
        .find(|p| p.id == profile_id)
        .context(
            "This Minecraft profile was not offered by the Yggdrasil server",
        )?;
    let auth = refresh(
        &attempt.server.info.api_root,
        &attempt.auth.access_token,
        &attempt.auth.client_token,
        Some(profile),
    )
    .await?
    .context("The Yggdrasil server rejected the profile selection")?;
    save(attempt.server, auth, profile.clone()).await
}

pub async fn cancel_login(request_id: Uuid) {
    let mut pending = PENDING_LOGIN.lock().await;
    if pending.as_ref().is_some_and(|job| job.id == request_id) {
        *pending = None;
    }
}

async fn refresh(
    root: &Url,
    access_token: &str,
    client_token: &str,
    selected: Option<&Profile>,
) -> anyhow::Result<Option<AuthResponse>> {
    let mut body = serde_json::json!({
        "accessToken": access_token,
        "clientToken": client_token,
        "requestUser": true,
    });
    if let Some(profile) = selected {
        body["selectedProfile"] = serde_json::json!({ "id": profile.id.simple().to_string(), "name": profile.name });
    }

    let response = auth_request(root, "refresh", &body).await?;
    if response.status() == StatusCode::FORBIDDEN
        || response.status() == StatusCode::UNAUTHORIZED
    {
        return Ok(None);
    }
    let auth = auth_response(response, client_token).await?;
    if let Some(expected) = selected {
        ensure!(
            auth.selected_profile
                .as_ref()
                .is_some_and(|actual| expected.id == actual.id),
            "The Yggdrasil server did not select the requested Minecraft profile"
        );
    }
    Ok(Some(auth))
}

async fn save(
    server: ResolvedServer,
    auth: AuthResponse,
    profile: Profile,
) -> crate::Result<Account> {
    let state = State::get().await?;
    let profile = auth.selected_profile.unwrap_or(profile);
    let mut tx = state.pool.begin().await?;
    let account_id: String = sqlx::query_scalar(
        "INSERT INTO yggdrasil_users
         (account_id, api_root, server_name, metadata, profile_id, profile_name, access_token, client_token)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(api_root, profile_id) DO UPDATE SET
             server_name = excluded.server_name, metadata = excluded.metadata,
             profile_name = excluded.profile_name, access_token = excluded.access_token,
             client_token = excluded.client_token
         RETURNING account_id",
    )
    .bind(Uuid::new_v4().to_string()).bind(server.info.api_root.as_str())
    .bind(&server.info.name).bind(&server.metadata)
    .bind(profile.id.to_string()).bind(&profile.name)
    .bind(auth.access_token).bind(auth.client_token)
    .fetch_one(&mut *tx).await?;
    make_active(&account_id, &mut tx).await?;
    tx.commit().await?;
    if let Err(error) =
        crate::onboarding_checklist::mark_logged_into_minecraft().await
    {
        tracing::warn!("Could not update Minecraft account checklist: {error}");
    }
    Ok(Account {
        account_id: Uuid::parse_str(&account_id)
            .context("Invalid stored account ID")?,
        profile,
        server: server.info,
        active: true,
        auth_provider: "yggdrasil",
    })
}

async fn make_active(
    id: &str,
    connection: &mut SqliteConnection,
) -> crate::Result<()> {
    for statement in [
        "UPDATE yggdrasil_users SET active = FALSE WHERE active = TRUE",
        "UPDATE minecraft_users SET active = FALSE WHERE active = TRUE",
        "UPDATE ely_users SET active = FALSE WHERE active = TRUE",
        "UPDATE offline_users SET active = FALSE WHERE active = TRUE",
    ] {
        sqlx::query(statement).execute(&mut *connection).await?;
    }
    let changed = sqlx::query(
        "UPDATE yggdrasil_users SET active = TRUE WHERE account_id = ?",
    )
    .bind(id)
    .execute(&mut *connection)
    .await?;
    if changed.rows_affected() != 1 {
        bail!("Yggdrasil account not found");
    }
    Ok(())
}

pub async fn set_default_user(id: Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    let mut tx = state.pool.begin().await?;
    make_active(&id.to_string(), &mut tx).await?;
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn clear_default_user(pool: &SqlitePool) -> crate::Result<()> {
    sqlx::query(
        "UPDATE yggdrasil_users SET active = FALSE WHERE active = TRUE",
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove(id: Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    sqlx::query("DELETE FROM yggdrasil_users WHERE account_id = ?")
        .bind(id.to_string())
        .execute(&state.pool)
        .await?;
    Ok(())
}

pub async fn users() -> crate::Result<Vec<Account>> {
    let state = State::get().await?;
    let accounts =
        sqlx::query_as::<_, StoredAccount>("SELECT * FROM yggdrasil_users")
            .fetch_all(&state.pool)
            .await?;
    accounts
        .into_iter()
        .map(|row| {
            Ok(Account {
                account_id: Uuid::parse_str(&row.account_id)
                    .context("Invalid stored account ID")?,
                profile: Profile {
                    id: Uuid::parse_str(&row.profile_id)
                        .context("Invalid stored profile ID")?,
                    name: row.profile_name,
                },
                server: Server {
                    api_root: Url::parse(&row.api_root)
                        .context("Invalid stored server URL")?,
                    name: row.server_name,
                },
                active: row.active,
                auth_provider: "yggdrasil",
            })
        })
        .collect()
}

pub(crate) async fn redaction_tokens(
    pool: &SqlitePool,
) -> crate::Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT access_token FROM yggdrasil_users UNION SELECT client_token FROM yggdrasil_users")
        .fetch_all(pool).await?)
}

pub(crate) async fn active_for_launch(
    pool: &SqlitePool,
) -> crate::Result<Option<(Credentials, InjectorProfile)>> {
    let _refresh_guard = REFRESH_LOCK.lock().await;
    let account = sqlx::query_as::<_, StoredAccount>(
        "SELECT * FROM yggdrasil_users WHERE active = TRUE",
    )
    .fetch_optional(pool)
    .await?;
    let Some(mut account) = account else {
        return Ok(None);
    };
    let root = checked_url(
        Url::parse(&account.api_root).context("Invalid stored server URL")?,
    )?;
    let credentials = serde_json::json!({
        "accessToken": account.access_token,
        "clientToken": account.client_token,
    });
    let (validation, current_metadata) =
        tokio::join!(auth_request(&root, "validate", &credentials), async {
            let response = CLIENT.get(root.clone()).send().await?;
            metadata_from(response).await
        },);
    if let Ok(current) = current_metadata
        && (current.metadata != account.metadata
            || current.info.name != account.server_name)
    {
        sqlx::query(
            "UPDATE yggdrasil_users SET metadata = ?, server_name = ?
                     WHERE account_id = ? AND metadata = ?",
        )
        .bind(&current.metadata)
        .bind(&current.info.name)
        .bind(&account.account_id)
        .bind(&account.metadata)
        .execute(pool)
        .await?;
        account.metadata = current.metadata;
    }
    match validation {
        Ok(response)
            if matches!(
                response.status(),
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED
            ) =>
        {
            match refresh(
                &root,
                &account.access_token,
                &account.client_token,
                None,
            )
            .await
            {
                Ok(Some(auth)) => {
                    if let Some(profile) = auth.selected_profile {
                        if profile.id.to_string() != account.profile_id {
                            bail!(
                                "The Yggdrasil server changed the Minecraft profile; sign in again"
                            );
                        }
                        account.profile_name = profile.name;
                    }
                    sqlx::query("UPDATE yggdrasil_users SET access_token = ?, profile_name = ? WHERE account_id = ? AND access_token = ?")
                        .bind(&auth.access_token).bind(&account.profile_name)
                        .bind(&account.account_id).bind(&account.access_token).execute(pool).await?;
                    account.access_token = auth.access_token;
                }
                Ok(None) => {
                    bail!("Your Yggdrasil session expired; sign in again");
                }
                Err(_) => {}
            }
        }
        _ => {}
    }
    let profile = MinecraftProfile {
        id: Uuid::parse_str(&account.profile_id)
            .context("Invalid stored profile ID")?,
        name: account.profile_name,
        ..Default::default()
    };
    Ok(Some((
        Credentials {
            offline_profile: profile,
            access_token: account.access_token,
            refresh_token: String::new(),
            expires: chrono::Utc::now() + chrono::Duration::weeks(52),
            active: true,
        },
        InjectorProfile {
            api_root: root.to_string(),
            prefetched: Some(BASE64.encode(account.metadata)),
        },
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    async fn serve(
        replies: Vec<(&'static str, &'static str, &'static str)>,
    ) -> (Url, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root =
            Url::parse(&format!("http://{}", listener.local_addr().unwrap()))
                .unwrap();
        let server = tokio::spawn(async move {
            for (expected_request, status_and_headers, body) in replies {
                let (stream, _) = listener.accept().await.unwrap();
                let mut connection = BufReader::new(stream);
                let mut request = String::new();
                let mut length = 0;
                connection.read_line(&mut request).await.unwrap();
                assert!(request.starts_with(expected_request), "{request}");
                loop {
                    let mut header = String::new();
                    let read = connection.read_line(&mut header).await.unwrap();
                    assert!(read > 0);
                    if header == "\r\n" {
                        break;
                    }
                    if let Some(value) = header
                        .to_ascii_lowercase()
                        .strip_prefix("content-length:")
                    {
                        length = value.trim().parse().unwrap();
                    }
                }
                if length > 0 {
                    let mut request_body = vec![0; length];
                    connection.read_exact(&mut request_body).await.unwrap();
                    assert!(
                        serde_json::from_slice::<serde_json::Value>(
                            &request_body
                        )
                        .is_ok()
                    );
                }
                let response = format!(
                    "HTTP/1.1 {status_and_headers}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                connection
                    .get_mut()
                    .write_all(response.as_bytes())
                    .await
                    .unwrap();
            }
        });
        (root, server)
    }

    #[tokio::test]
    async fn discovers_relative_ali_after_redirect_and_keeps_metadata() {
        let (root, server) = serve(vec![
            ("GET / ", "302 Found\r\nLocation: /skin/", ""),
            ("GET /skin/ ", "200 OK\r\nX-Authlib-Injector-API-Location: ../authlib-injector", ""),
            ("GET /authlib-injector ", "200 OK", r#"{"meta":{"serverName":"Local Drasl"},"signaturePublickey":"test key"}"#),
        ]).await;
        let resolved = resolve(root.as_str()).await.unwrap();
        assert_eq!(resolved.info.name, "Local Drasl");
        assert_eq!(
            resolved.info.api_root,
            root.join("authlib-injector").unwrap()
        );
        assert!(resolved.metadata.contains("test key"));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn authentication_does_not_follow_redirects() {
        let (root, server) = serve(vec![(
            "POST /authserver/authenticate ",
            "307 Temporary Redirect\r\nLocation: /other",
            "",
        )])
        .await;
        let result = auth_request(
            &root,
            "authenticate",
            &serde_json::json!({ "password": "fixture" }),
        )
        .await
        .unwrap();
        assert_eq!(result.status(), StatusCode::TEMPORARY_REDIRECT);
        assert!(auth_response(result, "client").await.is_err());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn requires_an_explicit_choice_when_the_server_returns_multiple_profiles()
     {
        let (root, server) = serve(vec![
            ("POST /authserver/authenticate ", "200 OK", r#"{"accessToken":"fixture-access","clientToken":"fixture-client","availableProfiles":[{"id":"ada2111f841b479f9ea76a52f59d3077","name":"Alex"},{"id":"eeee111f841b479f9ea76a52f59d3077","name":"Steve"}]}"#),
            ("POST /authserver/refresh ", "200 OK", r#"{"accessToken":"refreshed-access","clientToken":"fixture-client","selectedProfile":{"id":"eeee111f841b479f9ea76a52f59d3077","name":"Steve"}}"#),
        ]).await;
        let response = auth_request(
            &root,
            "authenticate",
            &serde_json::json!({ "clientToken": "fixture-client" }),
        )
        .await
        .unwrap();
        let auth = auth_response(response, "fixture-client").await.unwrap();
        assert!(auth.selected_profile.is_none());
        let selected = &auth.available_profiles[1];
        let refreshed = refresh(
            &root,
            &auth.access_token,
            &auth.client_token,
            Some(selected),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(refreshed.selected_profile.unwrap().id, selected.id);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rolls_back_a_missing_selection_and_switches_providers_together() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!(
            "../../migrations/20261207121500_yggdrasil-users.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::raw_sql(
            "CREATE TABLE minecraft_users (active BOOLEAN NOT NULL);
             CREATE TABLE ely_users (active BOOLEAN NOT NULL);
             CREATE TABLE offline_users (active BOOLEAN NOT NULL);
             INSERT INTO minecraft_users VALUES (TRUE);
             INSERT INTO ely_users VALUES (TRUE);
             INSERT INTO offline_users VALUES (TRUE);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let mut invalid = pool.begin().await.unwrap();
        assert!(make_active("not-stored", &mut invalid).await.is_err());
        invalid.rollback().await.unwrap();
        let microsoft: bool =
            sqlx::query_scalar("SELECT active FROM minecraft_users")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(microsoft);

        sqlx::query("INSERT INTO yggdrasil_users VALUES ('account', 'https://example.test', 'Server', '{}', 'profile', 'Player', 'private-access', 'private-client', FALSE)").execute(&pool).await.unwrap();
        let mut tx = pool.begin().await.unwrap();
        make_active("account", &mut tx).await.unwrap();
        tx.commit().await.unwrap();
        let active: bool = sqlx::query_scalar(
            "SELECT active FROM yggdrasil_users WHERE account_id = 'account'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(active);
        let active_flags: Vec<bool> = sqlx::query_scalar(
            "SELECT active FROM minecraft_users
             UNION ALL SELECT active FROM ely_users
             UNION ALL SELECT active FROM offline_users",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(active_flags, vec![false, false, false]);
        let tokens = redaction_tokens(&pool).await.unwrap();
        assert!(tokens.contains(&"private-access".to_string()));
        assert!(tokens.contains(&"private-client".to_string()));
    }

    #[test]
    fn accepts_https_and_loopback_but_rejects_credential_bearing_urls() {
        for valid in [
            "https://example.test/authlib-injector",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
        ] {
            assert!(checked_url(Url::parse(valid).unwrap()).is_ok(), "{valid}");
        }
        for invalid in [
            "http://example.test",
            "https://user:secret@example.test",
            "https://example.test/?token=secret",
            "file:///etc/hosts",
        ] {
            assert!(
                checked_url(Url::parse(invalid).unwrap()).is_err(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn accepts_shared_authlib_injector_links_and_defaults_to_https() {
        for address in [
            "example.test/authlib-injector",
            "authlib-injector:yggdrasil-server:https%3A%2F%2Fexample.test%2Fauthlib-injector",
        ] {
            assert_eq!(
                parse_address(address).unwrap().as_str(),
                "https://example.test/authlib-injector"
            );
        }
    }

    #[test]
    fn joins_auth_endpoint_below_an_api_root_with_or_without_a_slash() {
        for address in [
            "https://example.test/authlib-injector",
            "https://example.test/authlib-injector/",
        ] {
            let url = endpoint(
                &Url::parse(address).unwrap(),
                &["authserver", "authenticate"],
            );
            assert_eq!(
                url.as_str(),
                "https://example.test/authlib-injector/authserver/authenticate"
            );
        }
    }
}
