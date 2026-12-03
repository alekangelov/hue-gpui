use super::color::{CieXy, Rgb8, rgb_to_xy};
use super::types::*;

/// Build a realistic virtual Philips Hue home for instant Demo Mode testing.
pub fn build_demo_state() -> HueState {
    let std_effects = vec![
        "no_effect".to_string(),
        "candle".to_string(),
        "fire".to_string(),
        "prism".to_string(),
        "sparkle".to_string(),
        "opal".to_string(),
        "glisten".to_string(),
    ];

    let make_color_light = |id: &str,
                            dev_id: &str,
                            name: &str,
                            archetype: &str,
                            on: bool,
                            brightness: f32,
                            hex: u32,
                            mirek: Option<u16>,
                            effect: &str| Light {
        id: id.to_string(),
        owner: Some(ResourceIdentifier {
            rid: dev_id.to_string(),
            rtype: "device".to_string(),
        }),
        metadata: ResourceMetadata {
            name: name.to_string(),
            archetype: Some(archetype.to_string()),
        },
        on: OnState { on },
        dimming: Some(DimmingState {
            brightness,
            min_dim_level: Some(1.0),
        }),
        color_temperature: Some(ColorTemperatureState {
            mirek,
            mirek_valid: mirek.is_some(),
            mirek_schema: Some(MirekSchema {
                mirek_minimum: 153,
                mirek_maximum: 500,
            }),
        }),
        color: Some(ColorState {
            xy: rgb_to_xy(Rgb8::from_hex(hex)),
        }),
        effects: Some(EffectsState {
            status: Some(effect.to_string()),
            effect_values: std_effects.clone(),
            status_values: std_effects.clone(),
        }),
    };

    let make_device = |dev_id: &str, light_id: &str, name: &str| Device {
        id: dev_id.to_string(),
        metadata: Some(ResourceMetadata {
            name: name.to_string(),
            archetype: None,
        }),
        services: vec![ResourceIdentifier {
            rid: light_id.to_string(),
            rtype: "light".to_string(),
        }],
    };

    let lights = vec![
        // Living Room
        make_color_light(
            "light-living-arc",
            "dev-living-arc",
            "Arc Floor Lamp",
            "floor_shade",
            true,
            82.0,
            0xFF8C42,
            None,
            "no_effect",
        ),
        make_color_light(
            "light-living-tv",
            "dev-living-tv",
            "TV Play Gradient",
            "hue_play",
            true,
            74.0,
            0xA855F7,
            None,
            "prism",
        ),
        make_color_light(
            "light-living-shelf",
            "dev-living-shelf",
            "Bookshelf Strip",
            "hue_lightstrip",
            true,
            58.0,
            0xFF5E7E,
            None,
            "no_effect",
        ),
        // Studio Desk
        make_color_light(
            "light-desk-key",
            "dev-desk-key",
            "Monitor Backlight",
            "hue_lightstrip",
            true,
            92.0,
            0x22D3EE,
            None,
            "no_effect",
        ),
        make_color_light(
            "light-desk-left",
            "dev-desk-left",
            "Left Play Bar",
            "hue_play",
            true,
            86.0,
            0x6366F1,
            None,
            "no_effect",
        ),
        make_color_light(
            "light-desk-lamp",
            "dev-desk-lamp",
            "Architect Lamp",
            "table_shade",
            true,
            68.0,
            0xFFF1D6,
            Some(250),
            "no_effect",
        ),
        // Bedroom
        make_color_light(
            "light-bed-left",
            "dev-bed-left",
            "Nightstand Left",
            "table_shade",
            true,
            34.0,
            0xFF9F43,
            Some(440),
            "candle",
        ),
        make_color_light(
            "light-bed-right",
            "dev-bed-right",
            "Nightstand Right",
            "table_shade",
            false,
            34.0,
            0xFF9F43,
            Some(440),
            "no_effect",
        ),
        // Kitchen
        make_color_light(
            "light-kitchen-island",
            "dev-kitchen-island",
            "Island Pendants",
            "pendant_round",
            true,
            95.0,
            0xFFF6E5,
            Some(210),
            "no_effect",
        ),
        make_color_light(
            "light-kitchen-counter",
            "dev-kitchen-counter",
            "Under-Cabinet Strip",
            "hue_lightstrip",
            false,
            60.0,
            0x2EE6A6,
            None,
            "no_effect",
        ),
    ];

    let devices = vec![
        make_device("dev-living-arc", "light-living-arc", "Arc Floor Lamp"),
        make_device("dev-living-tv", "light-living-tv", "TV Play Gradient"),
        make_device("dev-living-shelf", "light-living-shelf", "Bookshelf Strip"),
        make_device("dev-desk-key", "light-desk-key", "Monitor Backlight"),
        make_device("dev-desk-left", "light-desk-left", "Left Play Bar"),
        make_device("dev-desk-lamp", "light-desk-lamp", "Architect Lamp"),
        make_device("dev-bed-left", "light-bed-left", "Nightstand Left"),
        make_device("dev-bed-right", "light-bed-right", "Nightstand Right"),
        make_device("dev-kitchen-island", "light-kitchen-island", "Island Pendants"),
        make_device(
            "dev-kitchen-counter",
            "light-kitchen-counter",
            "Under-Cabinet Strip",
        ),
    ];

    let rooms = vec![
        RoomOrZone {
            id: "room-living".to_string(),
            metadata: ResourceMetadata {
                name: "Living Room".to_string(),
                archetype: Some("living_room".to_string()),
            },
            children: vec![
                ResourceIdentifier { rid: "dev-living-arc".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-living-tv".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-living-shelf".into(), rtype: "device".into() },
            ],
            services: vec![ResourceIdentifier {
                rid: "gl-living".into(),
                rtype: "grouped_light".into(),
            }],
        },
        RoomOrZone {
            id: "room-studio".to_string(),
            metadata: ResourceMetadata {
                name: "Studio Desk".to_string(),
                archetype: Some("office".to_string()),
            },
            children: vec![
                ResourceIdentifier { rid: "dev-desk-key".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-desk-left".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-desk-lamp".into(), rtype: "device".into() },
            ],
            services: vec![ResourceIdentifier {
                rid: "gl-studio".into(),
                rtype: "grouped_light".into(),
            }],
        },
        RoomOrZone {
            id: "room-bedroom".to_string(),
            metadata: ResourceMetadata {
                name: "Bedroom".to_string(),
                archetype: Some("bedroom".to_string()),
            },
            children: vec![
                ResourceIdentifier { rid: "dev-bed-left".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-bed-right".into(), rtype: "device".into() },
            ],
            services: vec![ResourceIdentifier {
                rid: "gl-bedroom".into(),
                rtype: "grouped_light".into(),
            }],
        },
        RoomOrZone {
            id: "room-kitchen".to_string(),
            metadata: ResourceMetadata {
                name: "Kitchen".to_string(),
                archetype: Some("kitchen".to_string()),
            },
            children: vec![
                ResourceIdentifier { rid: "dev-kitchen-island".into(), rtype: "device".into() },
                ResourceIdentifier { rid: "dev-kitchen-counter".into(), rtype: "device".into() },
            ],
            services: vec![ResourceIdentifier {
                rid: "gl-kitchen".into(),
                rtype: "grouped_light".into(),
            }],
        },
    ];

    let zones = vec![RoomOrZone {
        id: "zone-vibe".to_string(),
        metadata: ResourceMetadata {
            name: "Ambient Strips".to_string(),
            archetype: Some("lounge".to_string()),
        },
        children: vec![
            ResourceIdentifier { rid: "light-living-tv".into(), rtype: "light".into() },
            ResourceIdentifier { rid: "light-living-shelf".into(), rtype: "light".into() },
            ResourceIdentifier { rid: "light-desk-key".into(), rtype: "light".into() },
            ResourceIdentifier { rid: "light-kitchen-counter".into(), rtype: "light".into() },
        ],
        services: vec![ResourceIdentifier {
            rid: "gl-zone-vibe".into(),
            rtype: "grouped_light".into(),
        }],
    }];

    let grouped_lights = vec![
        GroupedLight {
            id: "gl-living".into(),
            on: Some(OnState { on: true }),
            dimming: Some(DimmingState { brightness: 72.0, min_dim_level: None }),
        },
        GroupedLight {
            id: "gl-studio".into(),
            on: Some(OnState { on: true }),
            dimming: Some(DimmingState { brightness: 82.0, min_dim_level: None }),
        },
        GroupedLight {
            id: "gl-bedroom".into(),
            on: Some(OnState { on: true }),
            dimming: Some(DimmingState { brightness: 34.0, min_dim_level: None }),
        },
        GroupedLight {
            id: "gl-kitchen".into(),
            on: Some(OnState { on: true }),
            dimming: Some(DimmingState { brightness: 95.0, min_dim_level: None }),
        },
        GroupedLight {
            id: "gl-zone-vibe".into(),
            on: Some(OnState { on: true }),
            dimming: Some(DimmingState { brightness: 75.0, min_dim_level: None }),
        },
    ];

    let make_scene = |id: &str, name: &str, group_id: &str, hexes: &[u32], active: bool| Scene {
        id: id.to_string(),
        metadata: ResourceMetadata {
            name: name.to_string(),
            archetype: None,
        },
        group: ResourceIdentifier {
            rid: group_id.to_string(),
            rtype: "room".to_string(),
        },
        palette: Some(ScenePalette {
            color: hexes
                .iter()
                .map(|&hex| ScenePaletteColor {
                    color: ColorState {
                        xy: rgb_to_xy(Rgb8::from_hex(hex)),
                    },
                    dimming: Some(DimmingState {
                        brightness: 80.0,
                        min_dim_level: None,
                    }),
                })
                .collect(),
            color_temperature: Vec::new(),
        }),
        status: Some(SceneStatus {
            active: Some(if active { "static" } else { "inactive" }.to_string()),
        }),
        speed: Some(0.5),
    };

    let scenes = vec![
        make_scene("sc-savanna", "Savanna Sunset", "room-living", &[0xFF5E3A, 0xFF9F1C, 0xA855F7, 0xFB7185], true),
        make_scene("sc-soho", "Soho", "room-living", &[0xEC4899, 0x7C3AED, 0x3B82F6], false),
        make_scene("sc-relax", "Warm Relax", "room-living", &[0xFFB86C, 0xFF9838, 0xFFE2B8], false),
        make_scene("sc-tokyo", "Tokyo Neon", "room-studio", &[0x22D3EE, 0x6366F1, 0xEC4899], true),
        make_scene("sc-focus", "Deep Focus", "room-studio", &[0xD8ECFF, 0xA8D5FF, 0xFFF4E4], false),
        make_scene("sc-aurora", "Arctic Aurora", "room-studio", &[0x2EE6A6, 0x22D3EE, 0x818CF8], false),
        make_scene("sc-nightlight", "Amber Night", "room-bedroom", &[0xFF7B29, 0xFF5100], true),
        make_scene("sc-sunrise", "Golden Dawn", "room-bedroom", &[0xFFD166, 0xFF8C42, 0xFB7185], false),
        make_scene("sc-bright", "Crisp Morning", "room-kitchen", &[0xFFF8EB, 0xDDF0FF], true),
        make_scene("sc-cyber", "Synthwave", "zone-vibe", &[0xF43F5E, 0xA855F7, 0x06B6D4], false),
    ];

    HueState {
        lights,
        rooms,
        zones,
        devices,
        grouped_lights,
        scenes,
        bridge_home_grouped_light_id: None,
    }
}

/// Apply a recalled scene's palette directly to lights in Demo Mode.
pub fn apply_demo_scene(state: &mut HueState, scene_id: &str, dynamic: bool) {
    let Some(scene) = state.scenes.iter().find(|s| s.id == scene_id).cloned() else {
        return;
    };
    let group_id = scene.group.rid.clone();

    // Mark active status in group
    for s in &mut state.scenes {
        if s.group.rid == group_id {
            s.status = Some(SceneStatus {
                active: Some(if s.id == scene_id {
                    if dynamic {
                        "dynamic_palette".to_string()
                    } else {
                        "static".to_string()
                    }
                } else {
                    "inactive".to_string()
                }),
            });
        }
    }

    let target_group = state
        .rooms
        .iter()
        .chain(state.zones.iter())
        .find(|g| g.id == group_id)
        .cloned();

    let Some(group) = target_group else {
        return;
    };

    let light_ids: Vec<String> = state
        .lights_for_group(&group)
        .into_iter()
        .map(|l| l.id.clone())
        .collect();

    let palette_xys: Vec<(CieXy, f32)> = scene
        .palette
        .as_ref()
        .map(|p| {
            p.color
                .iter()
                .map(|c| {
                    (
                        c.color.xy,
                        c.dimming.map(|d| d.brightness).unwrap_or(80.0),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    for (idx, light_id) in light_ids.iter().enumerate() {
        if let Some(light) = state.light_by_id_mut(light_id) {
            light.on.on = true;
            if !palette_xys.is_empty() {
                let (xy, bri) = palette_xys[idx % palette_xys.len()];
                light.color = Some(ColorState { xy });
                if let Some(ct) = light.color_temperature.as_mut() {
                    ct.mirek_valid = false;
                }
                if let Some(d) = light.dimming.as_mut() {
                    d.brightness = bri;
                }
            }
        }
    }

    if let Some(gl_id) = group.grouped_light_id()
        && let Some(gl) = state.grouped_lights.iter_mut().find(|g| g.id == gl_id)
    {
        gl.on = Some(OnState { on: true });
        gl.dimming = Some(DimmingState {
            brightness: 80.0,
            min_dim_level: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_state_resolves_rooms_and_zones() {
        let state = build_demo_state();
        assert_eq!(state.rooms.len(), 4);
        assert_eq!(state.zones.len(), 1);
        assert_eq!(state.lights.len(), 10);

        let living = state.room_by_id("room-living").expect("living room exists");
        assert_eq!(state.lights_for_group(living).len(), 3);
        assert_eq!(state.scenes_for_group(&living.id).len(), 3);

        let zone = state.zone_by_id("zone-vibe").expect("zone exists");
        assert_eq!(state.lights_for_group(zone).len(), 4);
    }

    #[test]
    fn demo_scene_recall_activates_scene_and_turns_on_room_lights() {
        let mut state = build_demo_state();
        for id in ["light-bed-left", "light-bed-right"] {
            state.light_by_id_mut(id).unwrap().on.on = false;
        }

        apply_demo_scene(&mut state, "sc-sunrise", true);

        assert!(state.light_by_id("light-bed-left").unwrap().on.on);
        assert!(state.light_by_id("light-bed-right").unwrap().on.on);
        let sunrise = state.scenes.iter().find(|s| s.id == "sc-sunrise").unwrap();
        let night = state.scenes.iter().find(|s| s.id == "sc-nightlight").unwrap();
        assert!(sunrise.is_active());
        assert!(sunrise.is_dynamic_active());
        assert!(!night.is_active());
    }
}
