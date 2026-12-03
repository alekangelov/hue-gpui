use gpui::{
    App, BoxShadow, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, SharedString, Window, div, point, prelude::*, px, rgba,
};

use crate::ui::theme::Theme;

/// Emitted when the user presses Enter inside a `TextInput`.
pub struct TextInputSubmit;

/// Native GPUI single-line text field supporting typing, cursor movement, select-all, copy, and paste.
pub struct TextInput {
    id: SharedString,
    value: String,
    cursor: usize, // char index
    all_selected: bool,
    placeholder: String,
    masked: bool,
    focus_handle: FocusHandle,
}

impl EventEmitter<TextInputSubmit> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        id: impl Into<SharedString>,
        initial: impl Into<String>,
        placeholder: impl Into<String>,
        masked: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = initial.into();
        let cursor = value.chars().count();
        Self {
            id: id.into(),
            value,
            cursor,
            all_selected: false,
            placeholder: placeholder.into(),
            masked,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
        self.all_selected = false;
        cx.notify();
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(self.value.len())
    }

    fn insert_text(&mut self, text: &str) {
        if self.all_selected {
            self.value.clear();
            self.cursor = 0;
            self.all_selected = false;
        }
        let byte_pos = self.byte_index(self.cursor);
        self.value.insert_str(byte_pos, text);
        self.cursor += text.chars().count();
    }

    fn on_mouse_down(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        self.all_selected = false;
        self.cursor = self.value.chars().count();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let cmd_or_ctrl = ks.modifiers.platform || ks.modifiers.control;

        if cmd_or_ctrl && ks.key.eq_ignore_ascii_case("a") {
            self.all_selected = !self.value.is_empty();
            cx.notify();
            return;
        }

        if cmd_or_ctrl && ks.key.eq_ignore_ascii_case("c") {
            if !self.value.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
            }
            return;
        }

        if cmd_or_ctrl && ks.key.eq_ignore_ascii_case("v") {
            if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                let cleaned: String = text.chars().filter(|c| !c.is_control()).collect();
                if !cleaned.is_empty() {
                    self.insert_text(&cleaned);
                    cx.notify();
                }
            }
            return;
        }

        if cmd_or_ctrl && (ks.key.eq_ignore_ascii_case("u") || ks.key == "backspace") {
            self.value.clear();
            self.cursor = 0;
            self.all_selected = false;
            cx.notify();
            return;
        }

        let len = self.value.chars().count();
        match ks.key.as_str() {
            "backspace" => {
                if self.all_selected {
                    self.value.clear();
                    self.cursor = 0;
                    self.all_selected = false;
                    cx.notify();
                } else if self.cursor > 0 {
                    let start = self.byte_index(self.cursor - 1);
                    let end = self.byte_index(self.cursor);
                    self.value.replace_range(start..end, "");
                    self.cursor -= 1;
                    cx.notify();
                }
            }
            "delete" => {
                if self.all_selected {
                    self.value.clear();
                    self.cursor = 0;
                    self.all_selected = false;
                    cx.notify();
                } else if self.cursor < len {
                    let start = self.byte_index(self.cursor);
                    let end = self.byte_index(self.cursor + 1);
                    self.value.replace_range(start..end, "");
                    cx.notify();
                }
            }
            "left" => {
                self.all_selected = false;
                self.cursor = self.cursor.saturating_sub(1);
                cx.notify();
            }
            "right" => {
                self.all_selected = false;
                self.cursor = (self.cursor + 1).min(len);
                cx.notify();
            }
            "home" => {
                self.all_selected = false;
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                self.all_selected = false;
                self.cursor = len;
                cx.notify();
            }
            "enter" => {
                cx.emit(TextInputSubmit);
            }
            _ => {
                if !cmd_or_ctrl
                    && !ks.modifiers.alt
                    && let Some(key_char) = &ks.key_char
                {
                    let cleaned: String = key_char.chars().filter(|c| !c.is_control()).collect();
                    if !cleaned.is_empty() {
                        self.insert_text(&cleaned);
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let is_empty = self.value.is_empty();

        let rendered_text = if is_empty {
            if focused {
                "▏".to_string()
            } else {
                self.placeholder.clone()
            }
        } else if self.masked && !focused {
            let len = self.value.chars().count();
            if len <= 6 {
                "•".repeat(len)
            } else {
                let tail: String = self.value.chars().skip(len - 4).collect();
                format!("{}{}", "•".repeat((len - 4).min(18)), tail)
            }
        } else if focused && !self.all_selected {
            let split = self.byte_index(self.cursor);
            format!("{}▏{}", &self.value[..split], &self.value[split..])
        } else {
            self.value.clone()
        };

        div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .w_full()
            .h(px(42.0))
            .px(px(14.0))
            .rounded(px(10.0))
            .bg(rgba(0x09090BCC))
            .border_1()
            .border_color(if focused {
                Theme::accent().into()
            } else {
                Theme::border_medium()
            })
            .when(focused, |el| {
                el.shadow(vec![BoxShadow {
                    color: Theme::rgb8_to_hsla(
                        crate::hue::color::Rgb8::from_hex(0xF59E0B),
                        0.22,
                    ),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(12.0),
                    spread_radius: px(0.0),
                }])
            })
            .flex()
            .items_center()
            .cursor_text()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                div()
                    .px(if focused && self.all_selected {
                        px(4.0)
                    } else {
                        px(0.0)
                    })
                    .rounded(px(4.0))
                    .when(focused && self.all_selected, |el| {
                        el.bg(rgba(0xF59E0B38))
                    })
                    .text_sm()
                    .text_color(if is_empty && !focused {
                        Theme::text_muted()
                    } else {
                        Theme::text_primary()
                    })
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(rendered_text),
            )
    }
}
