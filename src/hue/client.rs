use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::runtime::Runtime;

use super::types::*;

/// Shared Tokio runtime so GPUI (smol-based) can run reqwest/Tokio futures seamlessly.
pub fn tokio_runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("hue-tokio")
            .build()
            .expect("failed to initialize Tokio runtime for Hue client")
    })
}

/// Spawn a future on the Tokio runtime and await its result from any executor (including GPUI).
pub async fn run_on_tokio<F, T>(fut: F) -> Result<T>
where
    F: std::future::Future<Output = Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio_runtime().spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx.await.map_err(|_| anyhow!("background Hue task cancelled"))?
}

/// Async client for the Philips Hue CLIP v2 local HTTPS API.
#[derive(Clone)]
pub struct HueClient {
    http: Client,
    bridge_ip: String,
    app_key: String,
}

#[derive(Debug, Deserialize)]
struct LegacyAuthEntry {
    success: Option<LegacyAuthSuccess>,
    error: Option<LegacyAuthError>,
}

#[derive(Debug, Deserialize)]
struct LegacyAuthSuccess {
    username: String,
}

#[derive(Debug, Deserialize)]
struct LegacyAuthError {
    #[serde(rename = "type")]
    error_type: i32,
    description: String,
}

impl HueClient {
    pub fn new(bridge_ip: impl Into<String>, app_key: impl Into<String>) -> Result<Self> {
        let http = Self::build_http_client()?;
        Ok(Self {
            http,
            bridge_ip: bridge_ip.into().trim().to_string(),
            app_key: app_key.into().trim().to_string(),
        })
    }

    fn build_http_client() -> Result<Client> {
        // Hue Bridges serve a local self-signed HTTPS certificate bound to the bridge ID.
        Client::builder()
            .danger_accept_invalid_certs(true)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .build()
            .context("failed to build HTTPS client")
    }

    fn build_sse_client() -> Result<Client> {
        Client::builder()
            .danger_accept_invalid_certs(true)
            .connect_timeout(Duration::from_secs(6))
            .build()
            .context("failed to build SSE HTTPS client")
    }

    fn resource_url(&self, path: &str) -> String {
        format!("https://{}/clip/v2/resource/{}", self.bridge_ip, path)
    }

    /// Discover Hue Bridges on the local network using MeetHue's discovery endpoint.
    pub async fn discover_bridges() -> Result<Vec<DiscoveredBridge>> {
        let http = Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .context("failed to create discovery client")?;

        let resp = http
            .get("https://discovery.meethue.com/")
            .send()
            .await
            .context("failed to query discovery.meethue.com")?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "MeetHue discovery returned HTTP {}",
                resp.status()
            ));
        }

        let bridges: Vec<DiscoveredBridge> = resp
            .json()
            .await
            .context("failed to parse bridge discovery response")?;
        Ok(bridges)
    }

    /// Pair with a Hue Bridge after pressing the physical Link button on top of the bridge.
    /// Returns the newly generated `hue-application-key`.
    pub async fn pair_with_bridge(bridge_ip: &str) -> Result<String> {
        let http = Self::build_http_client()?;
        let url = format!("https://{}/api", bridge_ip.trim());
        let body = serde_json::json!({
            "devicetype": "hue_gpui#desktop",
            "generateclientkey": true
        });

        let resp = http
            .post(&url)
            .json(&body)
            .send()
            .await
            .with_context(|| format!("could not reach Hue Bridge at {bridge_ip}"))?;

        let entries: Vec<LegacyAuthEntry> = resp
            .json()
            .await
            .context("unexpected response while pairing with Hue Bridge")?;

        for entry in entries {
            if let Some(success) = entry.success {
                return Ok(success.username);
            }
            if let Some(err) = entry.error {
                if err.error_type == 101 {
                    return Err(anyhow!(
                        "Link button not pressed yet — press the round button on your Hue Bridge, then click Pair again."
                    ));
                }
                return Err(anyhow!("Bridge error {}: {}", err.error_type, err.description));
            }
        }

        Err(anyhow!("Bridge returned an empty pairing response"))
    }

    async fn get_resource<T: DeserializeOwned>(&self, resource: &str) -> Result<Vec<T>> {
        let resp = self
            .http
            .get(self.resource_url(resource))
            .header("hue-application-key", &self.app_key)
            .send()
            .await
            .with_context(|| format!("failed to GET {resource}"))?;

        let status = resp.status();
        if status.as_u16() == 403 {
            return Err(anyhow!(
                "Authentication failed (HTTP 403) — check your Hue app key or re-pair."
            ));
        }
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Hue API {resource} failed ({status}): {text}"));
        }

        let clip: ClipResponse<T> = resp
            .json()
            .await
            .with_context(|| format!("failed to decode {resource} JSON"))?;

        if clip.data.is_empty() && !clip.errors.is_empty() {
            let msg = clip
                .errors
                .into_iter()
                .map(|e| e.description)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(anyhow!("Hue API error on {resource}: {msg}"));
        }

        Ok(clip.data)
    }

    async fn get_optional_resource<T: DeserializeOwned>(&self, resource: &str) -> Vec<T> {
        self.get_resource(resource).await.unwrap_or_default()
    }

    async fn put_resource<B: serde::Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let resp = self
            .http
            .put(self.resource_url(path))
            .header("hue-application-key", &self.app_key)
            .json(body)
            .send()
            .await
            .with_context(|| format!("failed to PUT {path}"))?;

        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("Hue PUT {path} failed ({status}): {text}"));
        }
        // CLIP v2 can return HTTP 200/207 with errors when a resource rejects a field.
        if let Ok(clip) = serde_json::from_str::<ClipResponse<serde_json::Value>>(&text)
            && clip.data.is_empty()
            && !clip.errors.is_empty()
        {
            let msg = clip
                .errors
                .into_iter()
                .map(|e| e.description)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(anyhow!("Hue PUT {path} error: {msg}"));
        }
        Ok(())
    }

    /// Fetch the entire bridge state concurrently (lights, rooms, zones, devices, grouped_lights, scenes, bridge_home).
    pub async fn fetch_state(&self) -> Result<HueState> {
        let (lights, rooms, devices, grouped_lights, scenes) = tokio::try_join!(
            self.get_resource::<Light>("light"),
            self.get_resource::<RoomOrZone>("room"),
            self.get_resource::<Device>("device"),
            self.get_resource::<GroupedLight>("grouped_light"),
            self.get_resource::<Scene>("scene"),
        )?;

        let (zones, bridge_homes) = tokio::join!(
            self.get_optional_resource::<RoomOrZone>("zone"),
            self.get_optional_resource::<BridgeHome>("bridge_home"),
        );

        let bridge_home_grouped_light_id = bridge_homes
            .iter()
            .find_map(|bh| bh.grouped_light_id().map(String::from));

        let mut state = HueState {
            lights,
            rooms,
            zones,
            devices,
            grouped_lights,
            scenes,
            bridge_home_grouped_light_id,
        };

        state
            .lights
            .sort_by_key(|a| a.metadata.name.to_lowercase());
        state
            .rooms
            .sort_by_key(|a| a.metadata.name.to_lowercase());
        state
            .zones
            .sort_by_key(|a| a.metadata.name.to_lowercase());
        state
            .scenes
            .sort_by_key(|a| a.metadata.name.to_lowercase());

        Ok(state)
    }

    pub async fn update_light(&self, light_id: &str, update: &LightUpdate) -> Result<()> {
        self.put_resource(&format!("light/{light_id}"), update).await
    }

    pub async fn update_grouped_light(
        &self,
        grouped_light_id: &str,
        update: &GroupedLightUpdate,
    ) -> Result<()> {
        self.put_resource(&format!("grouped_light/{grouped_light_id}"), update)
            .await
    }

    pub async fn recall_scene(&self, scene_id: &str, dynamic: bool) -> Result<()> {
        let payload = SceneRecallPayload {
            recall: SceneRecallAction {
                action: if dynamic {
                    "dynamic_palette".to_string()
                } else {
                    "active".to_string()
                },
            },
        };
        self.put_resource(&format!("scene/{scene_id}"), &payload)
            .await
    }

    /// Spawn a background Tokio task that listens to `/eventstream/clip/v2` SSE events
    /// and forwards parsed `LiveEvent` updates over an `async_channel`.
    pub fn spawn_event_stream(
        &self,
        tx: async_channel::Sender<LiveEvent>,
    ) -> tokio::task::JoinHandle<()> {
        let bridge_ip = self.bridge_ip.clone();
        let app_key = self.app_key.clone();

        tokio_runtime().spawn(async move {
            let Ok(client) = Self::build_sse_client() else {
                let _ = tx.send(LiveEvent::Disconnected).await;
                return;
            };

            let url = format!("https://{bridge_ip}/eventstream/clip/v2");

            loop {
                if tx.is_closed() {
                    break;
                }

                let resp = client
                    .get(&url)
                    .header("hue-application-key", &app_key)
                    .header("Accept", "text/event-stream")
                    .send()
                    .await;

                match resp {
                    Ok(response) if response.status().is_success() => {
                        let _ = tx.send(LiveEvent::Connected).await;
                        let mut stream = response.bytes_stream();
                        let mut buf: Vec<u8> = Vec::new();

                        while let Some(chunk) = stream.next().await {
                            if tx.is_closed() {
                                return;
                            }
                            match chunk {
                                Ok(bytes) => {
                                    buf.extend_from_slice(&bytes);
                                    while let Some((split_at, sep_len)) = find_sse_delimiter(&buf) {
                                        let frame_bytes: Vec<u8> =
                                            buf.drain(..split_at + sep_len).collect();
                                        let frame =
                                            String::from_utf8_lossy(&frame_bytes[..split_at]);
                                        for event in parse_sse_frame(&frame) {
                                            if tx.send(event).await.is_err() {
                                                return;
                                            }
                                        }
                                    }
                                }
                                Err(_) => {
                                    break;
                                }
                            }
                        }
                        let _ = tx.send(LiveEvent::Disconnected).await;
                    }
                    Ok(_) | Err(_) => {
                        let _ = tx.send(LiveEvent::Disconnected).await;
                    }
                }

                tokio::time::sleep(Duration::from_secs(4)).await;
            }
        })
    }
}

/// Find the earliest SSE frame boundary (`\n\n` or `\r\n\r\n`) in raw bytes.
fn find_sse_delimiter(buf: &[u8]) -> Option<(usize, usize)> {
    let lf = buf.windows(2).position(|w| w == b"\n\n").map(|i| (i, 2));
    let crlf = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| (i, 4));
    match (lf, crlf) {
        (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Parse a raw SSE frame into one or more `LiveEvent` deltas.
pub fn parse_sse_frame(frame: &str) -> Vec<LiveEvent> {
    let mut data_lines = Vec::new();
    for line in frame.lines() {
        if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.trim());
        }
    }
    if data_lines.is_empty() {
        return Vec::new();
    }

    let payload = data_lines.join("\n");
    let Ok(envelopes) = serde_json::from_str::<Vec<HueEventEnvelope>>(&payload) else {
        return Vec::new();
    };

    let mut events = Vec::new();
    for env in envelopes {
        if env.event_type == "add" || env.event_type == "delete" {
            let relevant = env.data.iter().any(|item| {
                matches!(
                    item.get("type").and_then(|v| v.as_str()),
                    Some("light" | "room" | "zone" | "scene" | "device")
                )
            });
            if relevant {
                events.push(LiveEvent::TopologyChanged);
            }
            continue;
        }
        if env.event_type != "update" {
            continue;
        }
        for item in env.data {
            let Some(rtype) = item.get("type").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(id) = item.get("id").and_then(|v| v.as_str()).map(String::from) else {
                continue;
            };

            match rtype {
                "light" => {
                    let on = item
                        .get("on")
                        .and_then(|v| v.get("on"))
                        .and_then(|v| v.as_bool());
                    let brightness = item
                        .get("dimming")
                        .and_then(|v| v.get("brightness"))
                        .and_then(|v| v.as_f64())
                        .map(|b| b as f32);
                    let xy = item
                        .get("color")
                        .and_then(|v| v.get("xy"))
                        .and_then(|v| serde_json::from_value(v.clone()).ok());
                    let ct = item.get("color_temperature");
                    let mirek = ct
                        .and_then(|v| v.get("mirek"))
                        .and_then(|v| v.as_u64())
                        .map(|m| m as u16);
                    let mirek_valid = ct
                        .and_then(|v| v.get("mirek_valid"))
                        .and_then(|v| v.as_bool());
                    let effect = item
                        .get("effects")
                        .and_then(|v| v.get("status"))
                        .and_then(|v| v.as_str())
                        .map(String::from);

                    events.push(LiveEvent::LightUpdated {
                        id,
                        on,
                        brightness,
                        xy,
                        mirek,
                        mirek_valid,
                        effect,
                    });
                }
                "grouped_light" => {
                    let on = item
                        .get("on")
                        .and_then(|v| v.get("on"))
                        .and_then(|v| v.as_bool());
                    let brightness = item
                        .get("dimming")
                        .and_then(|v| v.get("brightness"))
                        .and_then(|v| v.as_f64())
                        .map(|b| b as f32);
                    events.push(LiveEvent::GroupedLightUpdated { id, on, brightness });
                }
                "scene" => {
                    let active = item
                        .get("status")
                        .and_then(|v| v.get("active"))
                        .and_then(|v| v.as_str())
                        .map(String::from);
                    events.push(LiveEvent::SceneUpdated { id, active });
                }
                _ => {}
            }
        }
    }

    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clip_v2_sse_light_update() {
        let frame = r#"id: 1732590000:0
data: [{"creationtime":"2026-11-26T10:00:00Z","data":[{"dimming":{"brightness":64.5},"id":"light-1","on":{"on":true},"type":"light"}],"id":"evt-1","type":"update"}]"#;

        let events = parse_sse_frame(frame);
        assert_eq!(events.len(), 1);
        match &events[0] {
            LiveEvent::LightUpdated {
                id,
                on,
                brightness,
                ..
            } => {
                assert_eq!(id, "light-1");
                assert_eq!(*on, Some(true));
                assert_eq!(*brightness, Some(64.5));
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn finds_crlf_and_lf_sse_delimiters() {
        assert_eq!(find_sse_delimiter(b"data: {}\n\nrest"), Some((8, 2)));
        assert_eq!(find_sse_delimiter(b"data: {}\r\n\r\nrest"), Some((8, 4)));
    }
}
