use std::sync::Arc;

use reqwest::{Client, Method, StatusCode};
use serde::Deserialize;
use tokio::net::TcpStream;
use url::Url;
use uuid::Uuid;

use super::service::{RequestStatus, write_response};

pub(super) const YGGDRASIL_PATH: &str = "/sandbox-yggdrasil/";
const JOIN: &str = "sessionserver/session/minecraft/join";
const PROFILE: &str = "sessionserver/session/minecraft/profile/";
const LOOKUP: &str = "api/users/profiles/minecraft/";
const SERVICES_LOOKUP: &str = "minecraftservices/minecraft/profile/lookup/name/";
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

pub struct SandboxYggdrasil {
    pub upstream: Url,
    pub access_token: String,
    pub metadata: String,
    pub allow_network: bool,
}

pub(super) struct YggdrasilChild {
    config: SandboxYggdrasil,
    profile_id: Uuid,
    dummy_token: Arc<str>,
}

impl std::fmt::Debug for YggdrasilChild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YggdrasilChild").finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JoinRequest<'a> {
    access_token: &'a str,
    selected_profile: Uuid,
    server_id: &'a str,
}

impl YggdrasilChild {
    pub(super) fn new(
        config: SandboxYggdrasil,
        profile_id: Uuid,
        dummy_token: Arc<str>,
    ) -> Self {
        Self {
            config,
            profile_id,
            dummy_token,
        }
    }

    pub(super) async fn handle(
        &self,
        client: &Client,
        request: &httparse::Request<'_, '_>,
        body: &[u8],
        endpoint: &str,
        query: &str,
        stream: TcpStream,
    ) {
        match self.request(client, request, body, endpoint, query).await {
            Ok((status, content)) => send(stream, status, &content).await,
            Err(status) => status.write(stream).await,
        }
    }

    async fn request(
        &self,
        client: &Client,
        request: &httparse::Request<'_, '_>,
        body: &[u8],
        endpoint: &str,
        query: &str,
    ) -> Result<(StatusCode, Vec<u8>), RequestStatus> {
        let method = request.method.ok_or(RequestStatus::BadRequest)?;
        if endpoint.is_empty() && method == "GET" && query.is_empty() {
            return Ok((
                StatusCode::OK,
                self.config.metadata.as_bytes().to_vec(),
            ));
        }
        if endpoint == "authserver/validate"
            && method == "POST"
            && query.is_empty()
        {
            let body = serde_json::from_slice::<serde_json::Value>(body)
                .map_err(|_| RequestStatus::BadRequest)?;
            if body.get("accessToken").and_then(serde_json::Value::as_str)
                != Some(self.dummy_token.as_ref())
            {
                return Err(RequestStatus::Unauthorized);
            }
            return Ok((StatusCode::NO_CONTENT, Vec::new()));
        }
        if !self.config.allow_network {
            return Err(RequestStatus::Forbidden);
        }

        let mut upstream = self.config.upstream.clone();
        upstream
            .path_segments_mut()
            .map_err(|_| RequestStatus::BadRequest)?
            .pop_if_empty()
            .extend(endpoint.split('/'));

        let forwarded = match (method, endpoint) {
            ("POST", JOIN) if query.is_empty() => {
                let join = serde_json::from_slice::<JoinRequest<'_>>(body)
                    .map_err(|_| RequestStatus::BadRequest)?;
                if join.selected_profile != self.profile_id
                    || join.access_token != &*self.dummy_token
                {
                    return Err(RequestStatus::Unauthorized);
                }
                let hash =
                    join.server_id.strip_prefix('-').unwrap_or(join.server_id);
                if hash.is_empty()
                    || hash.len() > 40
                    || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    return Err(RequestStatus::BadRequest);
                }
                client.post(upstream).json(&serde_json::json!({
                    "accessToken": self.config.access_token,
                    "selectedProfile": self.profile_id.simple().to_string(),
                    "serverId": join.server_id,
                }))
            }
            ("GET", path)
                if path
                    .strip_prefix(PROFILE)
                    .is_some_and(|id| Uuid::parse_str(id).is_ok()) =>
            {
                match query {
                    "" => {}
                    "unsigned=true" | "unsigned=false" => {
                        upstream.set_query(Some(query))
                    }
                    _ => return Err(RequestStatus::BadRequest),
                }
                client.get(upstream)
            }
            ("GET", path)
                if query.is_empty()
                    && path
                        .strip_prefix(LOOKUP)
                        .or_else(|| path.strip_prefix(SERVICES_LOOKUP))
                        .is_some_and(valid_name) =>
            {
                client.get(upstream)
            }
            (
                "POST",
                "api/profiles/minecraft"
                | "minecraftservices/minecraft/profile/lookup/bulk/byname",
            ) if query.is_empty() => {
                let names = serde_json::from_slice::<Vec<&str>>(body)
                    .map_err(|_| RequestStatus::BadRequest)?;
                if names.len() > 10
                    || !names.iter().all(|name| valid_name(name))
                {
                    return Err(RequestStatus::BadRequest);
                }
                client.post(upstream).json(&names)
            }
            (
                "GET",
                "sessionserver/blockedservers" | "minecraftservices/publickeys",
            ) if query.is_empty() => client.get(upstream),
            (
                "GET",
                "minecraftservices/minecraft/profile"
                | "minecraftservices/player/attributes"
                | "minecraftservices/privileges"
                | "minecraftservices/privacy/blocklist",
            )
            | ("POST", "minecraftservices/player/certificates")
                if query.is_empty() =>
            {
                let bearer = request
                    .headers
                    .iter()
                    .find(|header| {
                        header.name.eq_ignore_ascii_case("Authorization")
                    })
                    .and_then(|header| std::str::from_utf8(header.value).ok())
                    .and_then(|value| value.split_once(' '))
                    .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("Bearer"))
                    .map(|(_, token)| token.trim());
                if bearer != Some(&*self.dummy_token) {
                    return Err(RequestStatus::Unauthorized);
                }
                let method = if method == "GET" {
                    Method::GET
                } else {
                    Method::POST
                };
                client
                    .request(method, upstream)
                    .bearer_auth(&self.config.access_token)
            }
            _ => return Err(RequestStatus::NotFound),
        };

        let mut response = forwarded
            .send()
            .await
            .map_err(|_| RequestStatus::InternalServerError)?;
        let status = response.status();
        if status.is_redirection() {
            return Err(RequestStatus::Forbidden);
        }
        if endpoint == JOIN || !status.is_success() {
            return Ok((status, Vec::new()));
        }

        let mut content = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| RequestStatus::InternalServerError)?
        {
            if content.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err(RequestStatus::InternalServerError);
            }
            content.extend_from_slice(&chunk);
        }
        if !self.config.access_token.is_empty()
            && content
                .windows(self.config.access_token.len())
                .any(|bytes| bytes == self.config.access_token.as_bytes())
        {
            return Err(RequestStatus::InternalServerError);
        }
        Ok((status, content))
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 16
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

async fn send(mut stream: TcpStream, status: StatusCode, body: &[u8]) {
    let mut response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status.as_u16(), status.canonical_reason().unwrap_or(""), body.len(),
    ).into_bytes();
    response.extend_from_slice(body);
    write_response(&mut stream, &response).await;
}

#[cfg(test)]
mod tests {
    use reqwest::redirect::Policy;
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    use super::*;

    fn child(root: Url, network: bool, dummy: &str) -> YggdrasilChild {
        YggdrasilChild::new(
            SandboxYggdrasil {
                upstream: root,
                access_token: "provider-token".into(),
                metadata: r#"{"meta":{"serverName":"Test"}}"#.into(),
                allow_network: network,
            },
            Uuid::from_u128(1),
            dummy.into(),
        )
    }

    #[tokio::test]
    async fn join_only_replaces_a_token_for_its_own_sandbox_and_profile() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = Url::parse(&format!(
            "http://{}/authlib-injector",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(socket);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            assert_eq!(
                line,
                format!("POST /authlib-injector/{JOIN} HTTP/1.1\r\n")
            );
            let mut len = 0;
            loop {
                line.clear();
                assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) =
                    line.to_ascii_lowercase().strip_prefix("content-length:")
                {
                    len = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            stream.read_exact(&mut body).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
                serde_json::json!({
                    "accessToken": "provider-token",
                    "selectedProfile": "00000000000000000000000000000001",
                    "serverId": "-abc",
                })
            );
            stream.get_mut().write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 14\r\nConnection: close\r\n\r\nprovider-token").await.unwrap();
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .build()
            .unwrap();
        let child = child(root, true, "sandbox-one");
        let mut headers = [];
        let mut request = httparse::Request::new(&mut headers);
        request.method = Some("POST");
        for (token, profile) in
            [("sandbox-two", 1), ("sandbox-one", 2), ("sandbox-one", 1)]
        {
            let body = serde_json::json!({
                "accessToken": token,
                "selectedProfile": Uuid::from_u128(profile),
                "serverId": "-abc",
            })
            .to_string();
            let result = child
                .request(&client, &request, body.as_bytes(), JOIN, "")
                .await;
            if token == "sandbox-one" && profile == 1 {
                assert_eq!(result.ok(), Some((StatusCode::OK, Vec::new())));
            } else {
                assert!(matches!(result, Err(RequestStatus::Unauthorized)));
            }
        }
        server.await.unwrap();
    }

    #[tokio::test]
    async fn denies_network_when_disabled_and_does_not_offer_account_mutations()
    {
        let client = Client::builder().no_proxy().build().unwrap();
        let root = Url::parse("http://127.0.0.1:1/server").unwrap();
        let offline = child(root.clone(), false, "temporary");
        let online = child(root, true, "temporary");
        let mut headers = [];
        let mut request = httparse::Request::new(&mut headers);
        request.method = Some("GET");
        assert!(
            offline
                .request(&client, &request, &[], "", "")
                .await
                .is_ok()
        );
        assert!(matches!(
            offline
                .request(
                    &client,
                    &request,
                    &[],
                    "minecraftservices/publickeys",
                    ""
                )
                .await,
            Err(RequestStatus::Forbidden)
        ));
        request.method = Some("POST");
        assert!(matches!(
            online
                .request(&client, &request, &[], "authserver/refresh", "")
                .await,
            Err(RequestStatus::NotFound)
        ));
        assert!(matches!(
            online
                .request(
                    &client,
                    &request,
                    &[],
                    "sessionserver/session/minecraft/../join",
                    ""
                )
                .await,
            Err(RequestStatus::NotFound)
        ));
    }

    #[tokio::test]
    async fn forwards_minecraftservices_single_name_lookup() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = Url::parse(&format!(
            "http://{}/authlib-injector",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(socket);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            assert_eq!(
                line,
                format!("GET /authlib-injector/{SERVICES_LOOKUP}Steve HTTP/1.1\r\n")
            );
            loop {
                line.clear();
                assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
            let body = r#"{"id":"00000000000000000000000000000001","name":"Steve"}"#;
            stream
                .get_mut()
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .build()
            .unwrap();
        let child = child(root, true, "sandbox-one");
        let mut headers = [];
        let mut request = httparse::Request::new(&mut headers);
        request.method = Some("GET");
        let (status, body) = child
            .request(&client, &request, &[], &format!("{SERVICES_LOOKUP}Steve"), "")
            .await
            .ok()
            .expect("single-name lookup should succeed");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({
                "id": "00000000000000000000000000000001",
                "name": "Steve",
            })
        );
        assert!(matches!(
            child
                .request(
                    &client,
                    &request,
                    &[],
                    &format!("{SERVICES_LOOKUP}bad/name"),
                    ""
                )
                .await,
            Err(RequestStatus::NotFound)
        ));
        server.await.unwrap();
    }
}
