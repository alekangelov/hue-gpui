use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    App, Bounds, Corners, DispatchPhase, Edges, ElementId, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgb, rgba, size,
};

use crate::hue::color::{Rgb8, hsv_to_rgb, mirek_to_rgb};
use crate::ui::theme::Theme;

thread_local! {
    /// Tracks whichever slider owns the active left-button pointer drag across the entire window.
    static ACTIVE_SLIDER: RefCell<Option<ElementId>> = const { RefCell::new(None) };
}

/// Visual rendering mode for the slider track.
#[derive(Clone)]
pub enum SliderTrack {
    /// Apple Control Center / Hue style luminous pill dimmer bar.
    BrightnessPill {
        accent: Rgb8,
        enabled: bool,
        height: f32,
    },
    /// Full 0°..360° rainbow hue spectrum track.
    HueSpectrum,
    /// Warm (500 mirek / 2000K) to cool (153 mirek / 6500K) Kelvin track.
    ColorTemp { min_mirek: u16, max_mirek: u16 },
    /// Saturation track from white to the chosen hue.
    Saturation { hue_deg: f32 },
}

/// Interactive GPU-painted horizontal slider with full window-level drag capture.
///
/// Moving the cursor outside the slider bar while dragging continues tracking smoothly,
/// and releasing anywhere in the window always delivers the final `commit = true` callback.
pub fn render_slider(
    id: impl Into<ElementId>,
    value: f32,
    track: SliderTrack,
    on_change: impl Fn(f32, bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let slider_id: ElementId = id.into();
    let clamped = value.clamp(0.0, 1.0);
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let on_change = Rc::new(on_change);

    let (container_h, horizontal_pad) = match &track {
        SliderTrack::BrightnessPill { height, .. } => (*height, 0.0),
        _ => (28.0, 10.0),
    };

    let thumb_color = match &track {
        SliderTrack::BrightnessPill { accent, enabled, .. } => {
            if *enabled {
                Theme::rgb8_to_hsla(*accent, 1.0)
            } else {
                Hsla::from(Theme::text_muted())
            }
        }
        SliderTrack::HueSpectrum => Theme::rgb8_to_hsla(hsv_to_rgb(clamped * 360.0, 1.0, 1.0), 1.0),
        SliderTrack::ColorTemp {
            min_mirek,
            max_mirek,
        } => {
            let mirek = (*max_mirek as f32) - clamped * ((*max_mirek - *min_mirek) as f32);
            Theme::rgb8_to_hsla(mirek_to_rgb(mirek.round() as u16), 1.0)
        }
        SliderTrack::Saturation { hue_deg } => {
            Theme::rgb8_to_hsla(hsv_to_rgb(*hue_deg, clamped, 1.0), 1.0)
        }
    };

    let id_down = slider_id.clone();
    let id_paint = slider_id.clone();
    let bounds_down = bounds_cell.clone();
    let bounds_canvas = bounds_cell;
    let cb_down = on_change.clone();
    let cb_paint = on_change;
    let track_for_paint = track;

    div()
        .id(slider_id)
        .w_full()
        .h(px(container_h))
        .cursor_pointer()
        .flex()
        .items_center()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                ACTIVE_SLIDER.with(|slot| {
                    *slot.borrow_mut() = Some(id_down.clone());
                });
                let b = bounds_down.get();
                if let Some(t) = ratio_from_x(event.position.x, b, horizontal_pad) {
                    cb_down(t, false, window, cx);
                }
            },
        )
        .child(
            canvas(
                move |bounds, _, _| {
                    bounds_canvas.set(bounds);
                    bounds
                },
                move |bounds, _, window, _| {
                    // Register window-wide move & release listeners while this slider owns the drag.
                    let id_move = id_paint.clone();
                    let cb_move = cb_paint.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let is_active = ACTIVE_SLIDER.with(|slot| slot.borrow().as_ref() == Some(&id_move));
                        if !is_active {
                            return;
                        }
                        if event.pressed_button == Some(MouseButton::Left) {
                            if let Some(t) = ratio_from_x(event.position.x, bounds, horizontal_pad) {
                                cb_move(t, false, window, cx);
                            }
                        } else {
                            ACTIVE_SLIDER.with(|slot| {
                                *slot.borrow_mut() = None;
                            });
                        }
                    });

                    let id_up = id_paint.clone();
                    let cb_up = cb_paint.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                            return;
                        }
                        let was_active = ACTIVE_SLIDER.with(|slot| {
                            if slot.borrow().as_ref() == Some(&id_up) {
                                *slot.borrow_mut() = None;
                                true
                            } else {
                                false
                            }
                        });
                        if was_active {
                            cx.stop_propagation();
                            if let Some(t) = ratio_from_x(event.position.x, bounds, horizontal_pad) {
                                cb_up(t, true, window, cx);
                            }
                        }
                    });

                    match &track_for_paint {
                        SliderTrack::BrightnessPill { accent, enabled, .. } => {
                            paint_brightness_pill(window, bounds, clamped, *accent, *enabled);
                        }
                        SliderTrack::HueSpectrum => {
                            paint_spectrum_track(
                                window,
                                bounds,
                                horizontal_pad,
                                clamped,
                                thumb_color,
                                64,
                                |t| Theme::rgb8_to_hsla(hsv_to_rgb(t * 360.0, 0.96, 1.0), 1.0),
                            );
                        }
                        SliderTrack::ColorTemp {
                            min_mirek,
                            max_mirek,
                        } => {
                            let min_m = *min_mirek as f32;
                            let max_m = *max_mirek as f32;
                            paint_spectrum_track(
                                window,
                                bounds,
                                horizontal_pad,
                                clamped,
                                thumb_color,
                                48,
                                |t| {
                                    let m = max_m - t * (max_m - min_m);
                                    Theme::rgb8_to_hsla(mirek_to_rgb(m.round() as u16), 1.0)
                                },
                            );
                        }
                        SliderTrack::Saturation { hue_deg } => {
                            let h = *hue_deg;
                            paint_spectrum_track(
                                window,
                                bounds,
                                horizontal_pad,
                                clamped,
                                thumb_color,
                                48,
                                |t| Theme::rgb8_to_hsla(hsv_to_rgb(h, t, 1.0), 1.0),
                            );
                        }
                    }
                },
            )
            .size_full(),
        )
}

fn paint_brightness_pill(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    clamped: f32,
    accent: Rgb8,
    enabled: bool,
) {
    let radius = bounds.size.height * 0.5;

    // Recessed obsidian glass well
    window.paint_quad(PaintQuad {
        bounds,
        corner_radii: Corners::all(radius),
        background: Hsla::from(rgba(0xFFFFFF0D)).into(),
        border_widths: Edges::all(px(1.0)),
        border_color: Hsla::from(rgba(0xFFFFFF14)),
        border_style: gpui::BorderStyle::Solid,
    });

    // Filled luminous pill bar
    let inset = px(2.0);
    let inner_h = (bounds.size.height - inset * 2.0).max(px(4.0));
    let max_w = (bounds.size.width - inset * 2.0).max(px(4.0));
    let min_pill_w = inner_h; // Keep a clean round pill even at low percentages
    let fill_w = if clamped <= 0.001 && !enabled {
        px(0.0)
    } else {
        (min_pill_w + (max_w - min_pill_w) * clamped).min(max_w)
    };

    if fill_w > px(0.0) {
        let fill_bounds = Bounds::new(
            point(bounds.origin.x + inset, bounds.origin.y + inset),
            size(fill_w, inner_h),
        );
        let fill_bg = if enabled {
            let left = Theme::darken(accent, 0.16);
            let right = Theme::lighten(accent, 0.12);
            linear_gradient(
                90.0,
                linear_color_stop(Theme::rgb8_to_hsla(left, 0.92), 0.0),
                linear_color_stop(Theme::rgb8_to_hsla(right, 0.98), 1.0),
            )
        } else {
            linear_gradient(
                90.0,
                linear_color_stop(rgba(0xFFFFFF18), 0.0),
                linear_color_stop(rgba(0xFFFFFF26), 1.0),
            )
        };

        window.paint_quad(PaintQuad {
            bounds: fill_bounds,
            corner_radii: Corners::all(inner_h * 0.5),
            background: fill_bg,
            border_widths: Edges::all(px(0.0)),
            border_color: Hsla::transparent_black(),
            border_style: gpui::BorderStyle::Solid,
        });

        // Subtle tactile grip notch near the right cap of the pill
        let notch_w = px(3.0);
        let notch_h = (inner_h * 0.44).max(px(8.0));
        let notch_x = fill_bounds.origin.x + fill_w - px(9.0);
        let notch_y = fill_bounds.origin.y + (inner_h - notch_h) * 0.5;
        let notch_color = if enabled {
            // Pick dark or light notch based on luminance of the fill color
            let lum = 0.299 * (accent.r as f32) + 0.587 * (accent.g as f32) + 0.114 * (accent.b as f32);
            if lum > 155.0 {
                Hsla::from(rgba(0x00000055))
            } else {
                Hsla::from(rgba(0xFFFFFFAA))
            }
        } else {
            Hsla::from(rgba(0xFFFFFF44))
        };

        window.paint_quad(PaintQuad {
            bounds: Bounds::new(point(notch_x, notch_y), size(notch_w, notch_h)),
            corner_radii: Corners::all(px(2.0)),
            background: notch_color.into(),
            border_widths: Edges::all(px(0.0)),
            border_color: Hsla::transparent_black(),
            border_style: gpui::BorderStyle::Solid,
        });
    }
}

fn paint_spectrum_track(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    horizontal_pad: f32,
    clamped: f32,
    thumb_color: Hsla,
    segments: usize,
    color_at: impl Fn(f32) -> Hsla,
) {
    let track_h = px(14.0);
    let track_y = bounds.origin.y + (bounds.size.height - track_h) * 0.5;
    let pad = px(horizontal_pad);
    let inner_x = bounds.origin.x + pad;
    let inner_w = (bounds.size.width - pad * 2.0).max(px(1.0));
    let track_bounds = Bounds::new(point(inner_x, track_y), size(inner_w, track_h));

    paint_segmented_gradient(window, track_bounds, segments, color_at);

    // Subtle glass rim around the gradient bar
    window.paint_quad(PaintQuad {
        bounds: track_bounds,
        corner_radii: Corners::all(track_h * 0.5),
        background: Hsla::transparent_black().into(),
        border_widths: Edges::all(px(1.0)),
        border_color: Hsla::from(rgba(0xFFFFFF22)),
        border_style: gpui::BorderStyle::Solid,
    });

    // Crisp elevated thumb knob
    let thumb_d = px(20.0);
    let thumb_x = inner_x + inner_w * clamped - thumb_d * 0.5;
    let thumb_y = bounds.origin.y + (bounds.size.height - thumb_d) * 0.5;

    // Soft drop halo behind thumb
    window.paint_quad(PaintQuad {
        bounds: Bounds::new(
            point(thumb_x - px(1.5), thumb_y + px(1.0)),
            size(thumb_d + px(3.0), thumb_d + px(3.0)),
        ),
        corner_radii: Corners::all((thumb_d + px(3.0)) * 0.5),
        background: Hsla::from(rgba(0x00000066)).into(),
        border_widths: Edges::all(px(0.0)),
        border_color: Hsla::transparent_black(),
        border_style: gpui::BorderStyle::Solid,
    });

    window.paint_quad(PaintQuad {
        bounds: Bounds::new(point(thumb_x, thumb_y), size(thumb_d, thumb_d)),
        corner_radii: Corners::all(thumb_d * 0.5),
        background: thumb_color.into(),
        border_widths: Edges::all(px(2.5)),
        border_color: Hsla::from(rgb(0xFFFFFF)),
        border_style: gpui::BorderStyle::Solid,
    });
}

fn ratio_from_x(x: Pixels, bounds: Bounds<Pixels>, horizontal_pad: f32) -> Option<f32> {
    let pad = px(horizontal_pad);
    let inner_x = bounds.origin.x + pad;
    let inner_w = bounds.size.width - pad * 2.0;
    if inner_w <= px(1.0) {
        return None;
    }
    let ratio = (x - inner_x) / inner_w;
    Some(ratio.clamp(0.0, 1.0))
}

fn paint_segmented_gradient(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    segments: usize,
    color_at: impl Fn(f32) -> Hsla,
) {
    let seg_w = bounds.size.width / segments as f32;
    let radius = bounds.size.height * 0.5;
    for i in 0..segments {
        let t = (i as f32 + 0.5) / segments as f32;
        let x = bounds.origin.x + seg_w * i as f32;
        let w = if i + 1 == segments {
            (bounds.origin.x + bounds.size.width - x).max(px(1.0))
        } else {
            seg_w + px(0.9)
        };
        let seg_bounds = Bounds::new(point(x, bounds.origin.y), size(w, bounds.size.height));
        let radii = if i == 0 {
            Corners {
                top_left: radius,
                bottom_left: radius,
                top_right: px(0.0),
                bottom_right: px(0.0),
            }
        } else if i + 1 == segments {
            Corners {
                top_left: px(0.0),
                bottom_left: px(0.0),
                top_right: radius,
                bottom_right: radius,
            }
        } else {
            Corners::all(px(0.0))
        };

        window.paint_quad(fill(seg_bounds, color_at(t)).corner_radii(radii));
    }
}
