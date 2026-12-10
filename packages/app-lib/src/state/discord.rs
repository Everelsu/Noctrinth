use std::sync::mpsc;

use chrono::Utc;
use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, Assets, Button, Timestamps},
};
use sqlx::SqlitePool;

use crate::state::{
    ContentSet, DiscordRpcConfig, Instance, ModLoader, ProcessManager,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct PresencePayload {
    details: Option<String>,
    state: Option<String>,
    large_image_text: String,
    started_at: Option<i64>,
    button: Option<(String, String)>,
}

enum Presence {
    Activity {
        payload: PresencePayload,
        reconnect_if_fail: bool,
    },
    Clear,
}

#[derive(Debug, Default)]
struct TemplateContext<'a> {
    instance: &'a str,
    version: &'a str,
    loader: &'a str,
    loader_version: &'a str,
    account: &'a str,
}

/// Talks to Discord from a thread of its own. Every call into
/// `discord-rich-presence` is a blocking read on the IPC pipe with no timeout,
/// and a Discord that accepts the pipe but never answers the handshake holds
/// that read forever — so nothing here is ever awaited: callers queue what the
/// presence should be and move on, and a stuck pipe only stalls the presence.
pub struct DiscordGuard {
    sender: mpsc::Sender<Presence>,
    app_started_at: i64,
}

impl DiscordGuard {
    /// Starts the Discord thread. It connects on the first activity it is
    /// given, and never just to clear one.
    pub fn init() -> crate::Result<DiscordGuard> {
        // Noctrinth's own Discord application, registered at
        // https://discord.com/developers/applications — not Modrinth's, which
        // is where the name Discord shows on the presence comes from.
        //
        // The application is also where the picture comes from: `large_image`
        // below is a key into that application's Rich Presence → Art Assets,
        // not a file in this repository, and a key with nothing uploaded under
        // it draws no picture at all rather than failing in any visible way.
        let client = DiscordIpcClient::new("1505548256585846974");

        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || run(client, receiver))?;

        Ok(DiscordGuard {
            sender,
            app_started_at: Utc::now().timestamp(),
        })
    }

    /// Set the activity to the given message, or clear it if Discord RPC is
    /// disabled in the settings.
    pub async fn set_activity(
        &self,
        msg: &str,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        let _ = self.sender.send(if settings.discord_rpc {
            let config = &settings.discord_rpc_config;
            let payload = PresencePayload {
                details: None,
                state: normalize_discord_field(msg),
                large_image_text: normalized_tooltip(&config.large_image_text),
                started_at: Some(self.app_started_at),
                button: valid_button(config),
            };
            Presence::Activity {
                payload,
                reconnect_if_fail,
            }
        } else {
            Presence::Clear
        });
        Ok(())
    }

    /// Set the activity for a running Minecraft instance using the user's
    /// configured templates.
    pub async fn set_instance_activity(
        &self,
        instance: &Instance,
        content_set: &ContentSet,
        account_name: &str,
        started_at: i64,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        let presence = if settings.discord_rpc {
            let ctx = TemplateContext {
                instance: &instance.name,
                version: &content_set.game_version,
                loader: loader_display_name(content_set.loader),
                loader_version: content_set
                    .loader_version
                    .as_deref()
                    .unwrap_or(""),
                account: account_name,
            };
            Presence::Activity {
                payload: build_playing_payload(
                    &settings.discord_rpc_config,
                    &ctx,
                    started_at,
                ),
                reconnect_if_fail,
            }
        } else {
            Presence::Clear
        };
        let _ = self.sender.send(presence);
        Ok(())
    }

    /// Update the activity to match the current running instance (if any) or
    /// the configured idle state.
    pub async fn clear_to_default(
        &self,
        reconnect_if_fail: bool,
        pool: &SqlitePool,
        process_manager: &ProcessManager,
    ) -> crate::Result<()> {
        let settings = crate::state::Settings::get(pool).await?;
        if !settings.discord_rpc {
            let _ = self.sender.send(Presence::Clear);
            return Ok(());
        }

        let running_instances = process_manager.get_all();
        if let Some(existing_child) = running_instances.first() {
            let started_at = existing_child.start_time.timestamp();
            if let Ok(Some(meta)) = crate::state::instances::get_instance(
                &existing_child.instance_id,
                pool,
            )
            .await
            {
                let ctx = TemplateContext {
                    instance: &meta.instance.name,
                    version: &meta.applied_content_set.game_version,
                    loader: loader_display_name(
                        meta.applied_content_set.loader,
                    ),
                    loader_version: meta
                        .applied_content_set
                        .loader_version
                        .as_deref()
                        .unwrap_or(""),
                    account: &existing_child.account_name,
                };
                let _ = self.sender.send(Presence::Activity {
                    payload: build_playing_payload(
                        &settings.discord_rpc_config,
                        &ctx,
                        started_at,
                    ),
                    reconnect_if_fail,
                });
            } else {
                let ctx = TemplateContext {
                    instance: &existing_child.instance_name,
                    account: &existing_child.account_name,
                    ..TemplateContext::default()
                };
                let _ = self.sender.send(Presence::Activity {
                    payload: build_playing_payload(
                        &settings.discord_rpc_config,
                        &ctx,
                        started_at,
                    ),
                    reconnect_if_fail,
                });
            }
            return Ok(());
        }

        let config = &settings.discord_rpc_config;
        if !config.show_when_idle {
            let _ = self.sender.send(Presence::Clear);
            return Ok(());
        }

        let _ = self.sender.send(Presence::Activity {
            payload: build_idle_payload(config, self.app_started_at),
            reconnect_if_fail,
        });
        Ok(())
    }
}

fn loader_display_name(loader: ModLoader) -> &'static str {
    match loader {
        ModLoader::Vanilla => "Vanilla",
        ModLoader::Forge => "Forge",
        ModLoader::Fabric => "Fabric",
        ModLoader::Quilt => "Quilt",
        ModLoader::NeoForge => "NeoForge",
    }
}

fn render_template(template: &str, ctx: &TemplateContext<'_>) -> String {
    let replaced = template
        .replace("{instance}", ctx.instance)
        .replace("{version}", ctx.version)
        .replace("{loader_version}", ctx.loader_version)
        .replace("{loader}", ctx.loader)
        .replace("{account}", ctx.account);
    replaced
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Discord IPC rejects `details` / `state` values shorter than 2 bytes and
/// truncates anything over 128 bytes.
fn normalize_discord_field(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.chars().count() < 2 {
        return None;
    }
    let truncated: String = trimmed.chars().take(128).collect();
    Some(truncated)
}

fn normalized_tooltip(value: &str) -> String {
    normalize_discord_field(value).unwrap_or_else(|| "Noctrinth".to_string())
}

fn valid_button(config: &DiscordRpcConfig) -> Option<(String, String)> {
    let label = config.button_label.trim();
    let url = config.button_url.trim();
    if label.is_empty() || label.chars().count() > 32 {
        return None;
    }
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.len() > 512
    {
        return None;
    }
    Some((label.to_string(), url.to_string()))
}

fn build_playing_payload(
    config: &DiscordRpcConfig,
    ctx: &TemplateContext<'_>,
    started_at: i64,
) -> PresencePayload {
    let details =
        normalize_discord_field(&render_template(&config.playing_details, ctx));
    let state =
        normalize_discord_field(&render_template(&config.playing_state, ctx));
    let tooltip_rendered = render_template(&config.large_image_text, ctx);
    PresencePayload {
        details,
        state,
        large_image_text: normalized_tooltip(&tooltip_rendered),
        started_at: Some(started_at),
        button: valid_button(config),
    }
}

fn build_idle_payload(
    config: &DiscordRpcConfig,
    app_started_at: i64,
) -> PresencePayload {
    let details = normalize_discord_field(&config.idle_details);
    let state = normalize_discord_field(&config.idle_state);
    PresencePayload {
        details,
        state,
        large_image_text: normalized_tooltip(&config.large_image_text),
        started_at: Some(app_started_at),
        button: valid_button(config),
    }
}

fn run<C: DiscordIpc>(mut client: C, receiver: mpsc::Receiver<Presence>) {
    let mut connected = false;
    while let Ok(mut presence) = receiver.recv() {
        // Only the newest request matters once the thread has fallen behind.
        while let Ok(newer) = receiver.try_recv() {
            presence = newer;
        }

        match presence {
            Presence::Activity {
                payload,
                reconnect_if_fail,
            } => {
                // The client can panic when used without ever having connected.
                if !connected {
                    connected = client.connect().is_ok();
                    if !connected {
                        continue;
                    }
                }

                let mut activity = Activity::new().assets(
                    Assets::new()
                        .large_image("noctrinth_simple")
                        .large_text(&payload.large_image_text),
                );
                if let Some(details) = payload.details.as_deref() {
                    activity = activity.details(details);
                }
                if let Some(state) = payload.state.as_deref() {
                    activity = activity.state(state);
                }
                if let Some(started_at) = payload.started_at {
                    activity = activity
                        .timestamps(Timestamps::new().start(started_at));
                }
                let buttons;
                if let Some((label, url)) = payload.button.as_ref() {
                    buttons = vec![Button::new(label, url)];
                    activity = activity.buttons(buttons);
                }

                if client.set_activity(activity.clone()).is_err()
                    && reconnect_if_fail
                {
                    connected = client.reconnect().is_ok()
                        && client.set_activity(activity).is_ok();
                }
            }
            Presence::Clear => {
                if connected && client.clear_activity().is_err() {
                    connected = client.reconnect().is_ok()
                        && client.clear_activity().is_ok();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use discord_rich_presence::error::Error;
    use serde_json::Value;
    use std::time::Duration;

    struct RecordingIpc(mpsc::Sender<Value>);

    impl DiscordIpc for RecordingIpc {
        fn connect(&mut self) -> Result<(), Error> {
            Ok(())
        }

        fn send(&mut self, data: Value, _: u8) -> Result<(), Error> {
            self.0.send(data).unwrap();
            Ok(())
        }

        fn get_client_id(&self) -> &str {
            unreachable!()
        }

        fn connect_ipc(&mut self) -> Result<(), Error> {
            unreachable!()
        }

        fn write(&mut self, _: &[u8]) -> Result<(), Error> {
            unreachable!()
        }

        fn read(&mut self, _: &mut [u8]) -> Result<(), Error> {
            unreachable!()
        }

        fn close(&mut self) -> Result<(), Error> {
            Ok(())
        }
    }

    #[test]
    fn disables_timer_without_clearing_activity() {
        let (command_tx, command_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::channel();
        let worker =
            std::thread::spawn(move || run(RecordingIpc(frame_tx), command_rx));
        let send = |show_elapsed_time| {
            let config = DiscordRpcConfig {
                show_elapsed_time,
                ..DiscordRpcConfig::default()
            };
            command_tx
                .send(Presence::Activity {
                    payload: build_idle_payload(&config, 1_700_000_000),
                    reconnect_if_fail: true,
                })
                .unwrap();
        };
        let activity = || {
            let frame = frame_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(frame["cmd"], "SET_ACTIVITY");
            frame["args"]["activity"].clone()
        };

        send(true);
        assert_eq!(activity()["timestamps"]["start"], 1_700_000_000);
        send(false);
        let without_timer = activity();
        assert!(without_timer.is_object());
        assert!(without_timer.get("timestamps").is_none());
        send(false);
        assert_eq!(activity(), without_timer);
        send(true);
        assert_eq!(activity()["timestamps"]["start"], 1_700_000_000);

        drop(command_tx);
        worker.join().unwrap();
    }

    #[test]
    fn renders_playing_templates_and_collapses_empty_tokens() {
        let config = DiscordRpcConfig {
            playing_details: "Playing {instance}".to_string(),
            playing_state: "{loader} {loader_version} · {version}".to_string(),
            large_image_text: "Noctrinth ({account})".to_string(),
            button_label: "Get Noctrinth".to_string(),
            button_url: "https://everelsu.github.io/Noctrinth/".to_string(),
            ..DiscordRpcConfig::default()
        };
        let ctx = TemplateContext {
            instance: "Create Skyblock",
            version: "1.21.4",
            loader: "Fabric",
            loader_version: "0.16.10",
            account: "Steve",
        };
        let payload = build_playing_payload(&config, &ctx, 1_700_000_000);
        assert_eq!(payload.details.as_deref(), Some("Playing Create Skyblock"));
        assert_eq!(payload.state.as_deref(), Some("Fabric 0.16.10 · 1.21.4"));
        assert_eq!(payload.large_image_text, "Noctrinth (Steve)");
        assert_eq!(payload.started_at, Some(1_700_000_000));
        assert_eq!(
            payload.button,
            Some((
                "Get Noctrinth".to_string(),
                "https://everelsu.github.io/Noctrinth/".to_string()
            ))
        );
    }

    #[test]
    fn rejects_invalid_button_urls_and_single_char_fields() {
        let config = DiscordRpcConfig {
            idle_details: "x".to_string(),
            idle_state: "  ".to_string(),
            button_label: "Click".to_string(),
            button_url: "javascript:alert(1)".to_string(),
            ..DiscordRpcConfig::default()
        };
        let payload = build_idle_payload(&config, 1_700_000_000);
        assert_eq!(payload.details, None);
        assert_eq!(payload.state, None);
        assert_eq!(payload.started_at, Some(1_700_000_000));
        assert_eq!(payload.button, None);
    }
}
