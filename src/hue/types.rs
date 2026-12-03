use serde::{Deserialize, Serialize};

use super::color::{CieXy, Rgb8, mirek_to_rgb, xy_to_rgb};

/// Generic Philips Hue CLIP v2 response wrapper.
#[derive(Debug, Clone, Deserialize)]
pub struct ClipResponse<T> {
    #[serde(default)]
    pub errors: Vec<ClipError>,
    #[serde(default = "Vec::new")]
    pub data: Vec<T>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClipError {
    pub description: String,
}

/// Resource reference (`rid` + `rtype`) used across CLIP v2 relationships.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResourceIdentifier {
    pub rid: String,
    pub rtype: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ResourceMetadata {
    pub name: String,
    #[serde(default)]
    pub archetype: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
pub struct OnState {
    pub on: bool,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct DimmingState {
    pub brightness: f32,
    #[serde(default)]
    pub min_dim_level: Option<f32>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct MirekSchema {
    pub mirek_minimum: u16,
    pub mirek_maximum: u16,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ColorTemperatureState {
    #[serde(default)]
    pub mirek: Option<u16>,
    #[serde(default)]
    pub mirek_valid: bool,
    #[serde(default)]
    pub mirek_schema: Option<MirekSchema>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ColorState {
    pub xy: CieXy,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EffectsState {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub effect_values: Vec<String>,
    #[serde(default)]
    pub status_values: Vec<String>,
}

/// Philips Hue CLIP v2 Light resource.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Light {
    pub id: String,
    #[serde(default)]
    pub owner: Option<ResourceIdentifier>,
    pub metadata: ResourceMetadata,
    pub on: OnState,
    #[serde(default)]
    pub dimming: Option<DimmingState>,
    #[serde(default)]
    pub color_temperature: Option<ColorTemperatureState>,
    #[serde(default)]
    pub color: Option<ColorState>,
    #[serde(default)]
    pub effects: Option<EffectsState>,
}

impl Light {
    pub fn brightness(&self) -> f32 {
        self.dimming
            .map(|d| d.brightness.clamp(0.0, 100.0))
            .unwrap_or(if self.on.on { 100.0 } else { 0.0 })
    }

    pub fn supports_dimming(&self) -> bool {
        self.dimming.is_some()
    }

    pub fn supports_color(&self) -> bool {
        self.color.is_some()
    }

    pub fn supports_color_temp(&self) -> bool {
        self.color_temperature.is_some()
    }

    pub fn mirek_range(&self) -> (u16, u16) {
        self.color_temperature
            .and_then(|ct| ct.mirek_schema)
            .map(|s| (s.mirek_minimum.min(s.mirek_maximum), s.mirek_maximum.max(s.mirek_minimum)))
            .unwrap_or((153, 500))
    }

    pub fn active_effect(&self) -> &str {
        self.effects
            .as_ref()
            .and_then(|e| e.status.as_deref())
            .unwrap_or("no_effect")
    }

    pub fn available_effects(&self) -> Vec<String> {
        let Some(effects) = &self.effects else {
            return Vec::new();
        };
        if !effects.effect_values.is_empty() {
            effects.effect_values.clone()
        } else {
            effects.status_values.clone()
        }
    }

    /// Best-effort preview sRGB color representing this light's current appearance.
    pub fn preview_rgb(&self) -> Rgb8 {
        if let Some(ct) = self.color_temperature
            && ct.mirek_valid
            && let Some(mirek) = ct.mirek
        {
            return mirek_to_rgb(mirek);
        }
        if let Some(color) = self.color {
            return xy_to_rgb(color.xy, 1.0);
        }
        if let Some(ct) = self.color_temperature
            && let Some(mirek) = ct.mirek
        {
            return mirek_to_rgb(mirek);
        }
        Rgb8::from_hex(0xFFE4B5)
    }

    pub fn archetype_label(&self) -> String {
        let raw = self
            .metadata
            .archetype
            .as_deref()
            .unwrap_or("bulb")
            .replace('_', " ");
        raw.split_whitespace()
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    None => String::new(),
                    Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Philips Hue CLIP v2 Device resource (maps rooms -> devices -> lights).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Device {
    pub id: String,
    #[serde(default)]
    pub metadata: Option<ResourceMetadata>,
    #[serde(default)]
    pub services: Vec<ResourceIdentifier>,
}

/// Philips Hue CLIP v2 Room / Zone resource.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RoomOrZone {
    pub id: String,
    pub metadata: ResourceMetadata,
    #[serde(default)]
    pub children: Vec<ResourceIdentifier>,
    #[serde(default)]
    pub services: Vec<ResourceIdentifier>,
}

impl RoomOrZone {
    pub fn grouped_light_id(&self) -> Option<&str> {
        self.services
            .iter()
            .find(|s| s.rtype == "grouped_light")
            .map(|s| s.rid.as_str())
    }
}

/// Philips Hue CLIP v2 BridgeHome resource (provides the whole-home `grouped_light`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BridgeHome {
    pub id: String,
    #[serde(default)]
    pub services: Vec<ResourceIdentifier>,
}

impl BridgeHome {
    pub fn grouped_light_id(&self) -> Option<&str> {
        self.services
            .iter()
            .find(|s| s.rtype == "grouped_light")
            .map(|s| s.rid.as_str())
    }
}

/// Philips Hue CLIP v2 GroupedLight resource.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GroupedLight {
    pub id: String,
    #[serde(default)]
    pub on: Option<OnState>,
    #[serde(default)]
    pub dimming: Option<DimmingState>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScenePaletteColor {
    pub color: ColorState,
    #[serde(default)]
    pub dimming: Option<DimmingState>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ScenePaletteColorTemp {
    pub color_temperature: ScenePaletteMirek,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ScenePaletteMirek {
    #[serde(default)]
    pub mirek: Option<u16>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ScenePalette {
    #[serde(default)]
    pub color: Vec<ScenePaletteColor>,
    #[serde(default)]
    pub color_temperature: Vec<ScenePaletteColorTemp>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SceneStatus {
    #[serde(default)]
    pub active: Option<String>,
}

/// Philips Hue CLIP v2 Scene resource.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Scene {
    pub id: String,
    pub metadata: ResourceMetadata,
    pub group: ResourceIdentifier,
    #[serde(default)]
    pub palette: Option<ScenePalette>,
    #[serde(default)]
    pub status: Option<SceneStatus>,
    #[serde(default)]
    pub speed: Option<f32>,
}

impl Scene {
    pub fn is_active(&self) -> bool {
        self.status
            .as_ref()
            .and_then(|s| s.active.as_deref())
            .is_some_and(|a| a == "static" || a == "dynamic_palette")
    }

    pub fn is_dynamic_active(&self) -> bool {
        self.status
            .as_ref()
            .and_then(|s| s.active.as_deref())
            .is_some_and(|a| a == "dynamic_palette")
    }

    /// Extract up to 4 swatch colors representing this scene's palette.
    pub fn swatch_colors(&self) -> Vec<Rgb8> {
        let mut swatches = Vec::new();
        if let Some(palette) = &self.palette {
            for c in palette.color.iter().take(4) {
                swatches.push(xy_to_rgb(c.color.xy, 1.0));
            }
            if swatches.is_empty() {
                for ct in palette.color_temperature.iter().take(4) {
                    if let Some(mirek) = ct.color_temperature.mirek {
                        swatches.push(mirek_to_rgb(mirek));
                    }
                }
            }
        }
        if swatches.is_empty() {
            swatches.push(Rgb8::from_hex(0xFFB84D));
            swatches.push(Rgb8::from_hex(0xF97316));
        }
        swatches
    }
}

/// Complete snapshot of all Hue resources loaded from the bridge or demo state.
#[derive(Debug, Clone, Default)]
pub struct HueState {
    pub lights: Vec<Light>,
    pub rooms: Vec<RoomOrZone>,
    pub zones: Vec<RoomOrZone>,
    pub devices: Vec<Device>,
    pub grouped_lights: Vec<GroupedLight>,
    pub scenes: Vec<Scene>,
    pub bridge_home_grouped_light_id: Option<String>,
}

impl HueState {
    /// Resolve all lights belonging to a room (via device children) or zone (direct light children).
    pub fn lights_for_group(&self, group: &RoomOrZone) -> Vec<&Light> {
        let mut light_ids = Vec::new();

        for child in &group.children {
            if child.rtype == "light" {
                light_ids.push(child.rid.as_str());
            } else if child.rtype == "device"
                && let Some(device) = self.devices.iter().find(|d| d.id == child.rid)
            {
                for svc in &device.services {
                    if svc.rtype == "light" {
                        light_ids.push(svc.rid.as_str());
                    }
                }
            }
        }

        self.lights
            .iter()
            .filter(|l| light_ids.contains(&l.id.as_str()))
            .collect()
    }

    pub fn scenes_for_group(&self, group_id: &str) -> Vec<&Scene> {
        self.scenes
            .iter()
            .filter(|s| s.group.rid == group_id)
            .collect()
    }

    pub fn light_by_id(&self, id: &str) -> Option<&Light> {
        self.lights.iter().find(|l| l.id == id)
    }

    pub fn light_by_id_mut(&mut self, id: &str) -> Option<&mut Light> {
        self.lights.iter_mut().find(|l| l.id == id)
    }

    pub fn room_by_id(&self, id: &str) -> Option<&RoomOrZone> {
        self.rooms.iter().find(|r| r.id == id)
    }

    pub fn zone_by_id(&self, id: &str) -> Option<&RoomOrZone> {
        self.zones.iter().find(|z| z.id == id)
    }
}

/// Request payload for `PUT /clip/v2/resource/light/{id}`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LightUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<OnState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimming: Option<DimmingPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_temperature: Option<MirekPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effects: Option<EffectPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsPayload>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DimmingPayload {
    pub brightness: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct MirekPayload {
    pub mirek: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectPayload {
    pub effect: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DynamicsPayload {
    /// Transition duration in milliseconds.
    pub duration: u32,
}

/// Request payload for `PUT /clip/v2/resource/grouped_light/{id}`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GroupedLightUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<OnState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimming: Option<DimmingPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<DynamicsPayload>,
}

/// Request payload for `PUT /clip/v2/resource/scene/{id}`.
#[derive(Debug, Clone, Serialize)]
pub struct SceneRecallPayload {
    pub recall: SceneRecallAction,
}

#[derive(Debug, Clone, Serialize)]
pub struct SceneRecallAction {
    pub action: String,
}

/// Discovered Hue bridge from local network scanning (mDNS, SSDP, subnet sweep) or MeetHue cloud.
#[derive(Debug, Clone, Deserialize)]
pub struct DiscoveredBridge {
    pub id: String,
    #[serde(rename = "internalipaddress")]
    pub internal_ip_address: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// SSE event envelope from `GET /eventstream/clip/v2`.
#[derive(Debug, Clone, Deserialize)]
pub struct HueEventEnvelope {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default)]
    pub data: Vec<serde_json::Value>,
}

/// Parsed live state delta received from the bridge's SSE event stream.
#[derive(Debug, Clone)]
pub enum LiveEvent {
    LightUpdated {
        id: String,
        on: Option<bool>,
        brightness: Option<f32>,
        xy: Option<CieXy>,
        mirek: Option<u16>,
        mirek_valid: Option<bool>,
        effect: Option<String>,
    },
    GroupedLightUpdated {
        id: String,
        on: Option<bool>,
        brightness: Option<f32>,
    },
    SceneUpdated {
        id: String,
        active: Option<String>,
    },
    /// Structural resource change (`add` / `delete` of light, room, zone, or scene).
    TopologyChanged,
    Connected,
    Disconnected,
}
