use crate::theme::{Palette, r};
use gpui::{
    ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Render, Window,
    div, prelude::*, px, rgb,
};

#[derive(Debug, Clone)]
pub enum TextInputEvent {
    Changed(String),
    Submit,
    Escape,
}

/// Clean, reusable GPUI editable text input with generous padding, crisp focus ring,
/// clipboard copy/paste, caret navigation, password masking, and multiline support.
pub struct TextInput {
    pub focus_handle: FocusHandle,
    value: String,
    cursor: usize, // byte index on UTF-8 char boundary
    select_all: bool,
    placeholder: String,
    password: bool,
    multiline: bool,
    mono: bool,
    disabled: bool,
    error: bool,
    min_height_override: Option<f32>,
    palette: Palette,
    undo_stack: Vec<(String, usize)>,
    redo_stack: Vec<(String, usize)>,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>, placeholder: impl Into<String>, palette: Palette) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            cursor: 0,
            select_all: false,
            placeholder: placeholder.into(),
            password: false,
            multiline: false,
            mono: false,
            disabled: false,
            error: false,
            min_height_override: None,
            palette,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn with_password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub fn with_multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn with_mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    pub fn with_min_height(mut self, min_h: f32) -> Self {
        self.min_height_override = Some(min_h);
        self
    }

    #[allow(dead_code)]
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[allow(dead_code)]
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn with_error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    #[allow(dead_code)]
    pub fn set_error(&mut self, error: bool, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    pub fn set_palette(&mut self, palette: Palette) {
        self.palette = palette;
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, val: impl Into<String>, cx: &mut Context<Self>) {
        self.value = val.into();
        self.cursor = self.value.len();
        self.select_all = false;
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<String>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.value.clear();
        self.cursor = 0;
        self.select_all = false;
        cx.emit(TextInputEvent::Changed(String::new()));
        cx.notify();
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut p = idx - 1;
        while p > 0 && !self.value.is_char_boundary(p) {
            p -= 1;
        }
        p
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        if idx >= self.value.len() {
            return self.value.len();
        }
        let mut n = idx + 1;
        while n < self.value.len() && !self.value.is_char_boundary(n) {
            n += 1;
        }
        n
    }

    fn prev_word_boundary(&self, idx: usize) -> usize {
        let mut p = self.prev_char_boundary(idx);
        while p > 0
            && self.value[p..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace())
        {
            p = self.prev_char_boundary(p);
        }
        while p > 0
            && !self.value[..p]
                .chars()
                .last()
                .is_some_and(|c| c.is_whitespace())
        {
            p = self.prev_char_boundary(p);
        }
        p
    }

    fn next_word_boundary(&self, idx: usize) -> usize {
        let len = self.value.len();
        let mut n = idx;
        while n < len
            && !self.value[n..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace())
        {
            n = self.next_char_boundary(n);
        }
        while n < len
            && self.value[n..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace())
        {
            n = self.next_char_boundary(n);
        }
        n
    }

    fn push_undo(&mut self) {
        if self
            .undo_stack
            .last()
            .is_some_and(|(v, _)| v == &self.value)
        {
            return;
        }
        self.undo_stack.push((self.value.clone(), self.cursor));
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn replace_selection_or_insert(&mut self, text: &str) {
        self.push_undo();
        if self.select_all {
            self.value.clear();
            self.cursor = 0;
            self.select_all = false;
        }
        self.value.insert_str(self.cursor, text);
        self.cursor += text.len();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            if ev.keystroke.key.as_str() == "escape" {
                cx.emit(TextInputEvent::Escape);
            }
            return;
        }
        let ks = &ev.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        let mut changed = false;

        match ks.key.as_str() {
            "escape" => {
                self.select_all = false;
                cx.emit(TextInputEvent::Escape);
                cx.notify();
                return;
            }
            "enter" => {
                if self.multiline && !ctrl {
                    self.replace_selection_or_insert("\n");
                    changed = true;
                } else {
                    cx.emit(TextInputEvent::Submit);
                    return;
                }
            }
            "backspace" => {
                self.push_undo();
                if self.select_all {
                    self.value.clear();
                    self.cursor = 0;
                    self.select_all = false;
                    changed = true;
                } else if ctrl && self.cursor > 0 {
                    let start = self.prev_word_boundary(self.cursor);
                    self.value.replace_range(start..self.cursor, "");
                    self.cursor = start;
                    changed = true;
                } else if self.cursor > 0 {
                    let prev = self.prev_char_boundary(self.cursor);
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    changed = true;
                }
            }
            "delete" => {
                self.push_undo();
                if self.select_all {
                    self.value.clear();
                    self.cursor = 0;
                    self.select_all = false;
                    changed = true;
                } else if ctrl && self.cursor < self.value.len() {
                    let end = self.next_word_boundary(self.cursor);
                    self.value.replace_range(self.cursor..end, "");
                    changed = true;
                } else if self.cursor < self.value.len() {
                    let next = self.next_char_boundary(self.cursor);
                    self.value.replace_range(self.cursor..next, "");
                    changed = true;
                }
            }
            "left" => {
                self.select_all = false;
                self.cursor = if ctrl {
                    self.prev_word_boundary(self.cursor)
                } else {
                    self.prev_char_boundary(self.cursor)
                };
            }
            "right" => {
                self.select_all = false;
                self.cursor = if ctrl {
                    self.next_word_boundary(self.cursor)
                } else {
                    self.next_char_boundary(self.cursor)
                };
            }
            "z" if ctrl && ks.modifiers.shift => {
                if let Some((v, c)) = self.redo_stack.pop() {
                    self.undo_stack.push((self.value.clone(), self.cursor));
                    self.value = v;
                    self.cursor = c.min(self.value.len());
                    self.select_all = false;
                    changed = true;
                }
            }
            "z" if ctrl => {
                if let Some((v, c)) = self.undo_stack.pop() {
                    self.redo_stack.push((self.value.clone(), self.cursor));
                    self.value = v;
                    self.cursor = c.min(self.value.len());
                    self.select_all = false;
                    changed = true;
                }
            }
            "y" if ctrl => {
                if let Some((v, c)) = self.redo_stack.pop() {
                    self.undo_stack.push((self.value.clone(), self.cursor));
                    self.value = v;
                    self.cursor = c.min(self.value.len());
                    self.select_all = false;
                    changed = true;
                }
            }
            "home" => {
                self.select_all = false;
                self.cursor = 0;
            }
            "end" => {
                self.select_all = false;
                self.cursor = self.value.len();
            }
            "a" if ctrl => {
                self.select_all = !self.value.is_empty();
            }
            "c" if ctrl => {
                if !self.password && !self.value.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                }
            }
            "x" if ctrl => {
                if !self.password && self.select_all {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    self.value.clear();
                    self.cursor = 0;
                    self.select_all = false;
                    changed = true;
                }
            }
            "v" if ctrl => {
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(text) = item.text() {
                        let clean = if self.multiline {
                            text.replace('\r', "")
                        } else {
                            text.replace(['\r', '\n'], " ")
                        };
                        if !clean.is_empty() {
                            self.replace_selection_or_insert(&clean);
                            changed = true;
                        }
                    }
                }
            }
            _ => {
                if !ctrl && !ks.modifiers.alt {
                    if let Some(ref kc) = ks.key_char {
                        if !kc.is_empty() && !kc.chars().all(|c| c.is_control()) {
                            self.replace_selection_or_insert(kc);
                            changed = true;
                        }
                    } else if ks.key.chars().count() == 1 {
                        let ch = if ks.modifiers.shift {
                            ks.key.to_uppercase()
                        } else {
                            ks.key.clone()
                        };
                        self.replace_selection_or_insert(&ch);
                        changed = true;
                    } else if ks.key == "space" {
                        self.replace_selection_or_insert(" ");
                        changed = true;
                    }
                }
            }
        }

        if changed {
            cx.emit(TextInputEvent::Changed(self.value.clone()));
        }
        cx.notify();
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let focused = !self.disabled && self.focus_handle.is_focused(window);
        let is_empty = self.value.is_empty();
        let display_text = if is_empty {
            self.placeholder.clone()
        } else if self.password {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.clone()
        };

        let (before, after) = if !is_empty && focused && !self.select_all {
            if self.password {
                let n = self.value[..self.cursor].chars().count();
                let all: Vec<char> = display_text.chars().collect();
                (
                    all[..n].iter().collect::<String>(),
                    all[n..].iter().collect::<String>(),
                )
            } else {
                (
                    self.value[..self.cursor].to_string(),
                    self.value[self.cursor..].to_string(),
                )
            }
        } else {
            (display_text, String::new())
        };

        let min_h = r(self
            .min_height_override
            .unwrap_or(if self.multiline { 64.0 } else { 32.0 }));

        div()
            .id(&self.focus_handle)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.disabled {
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    if this.disabled {
                        return;
                    }
                    this.focus_handle.focus(window, cx);
                    if this.value.is_empty() {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            let clean = if this.multiline {
                                text.replace('\r', "")
                            } else {
                                text.replace(['\r', '\n'], " ")
                            };
                            if !clean.is_empty() {
                                this.replace_selection_or_insert(&clean);
                                cx.emit(TextInputEvent::Changed(this.value.clone()));
                            }
                        }
                    } else if !this.password {
                        this.select_all = true;
                        cx.write_to_clipboard(ClipboardItem::new_string(this.value.clone()));
                    }
                    cx.notify();
                }),
            )
            .w_full()
            .min_h(min_h)
            .px(r(if self.mono { 8.0 } else { 10.0 }))
            .py(r(6.0))
            .rounded(r(6.0))
            .bg(rgb(if self.disabled {
                p.bg_panel
            } else {
                p.bg_input
            }))
            .border_1()
            .border_color(rgb(if self.error {
                p.del_fg
            } else if focused {
                p.accent
            } else if self.disabled {
                p.border_subtle
            } else {
                p.border
            }))
            .when(self.disabled, |d| d.opacity(0.65))
            .when(self.mono, |d| d.font_family("Cascadia Mono"))
            .flex()
            .items_start()
            .overflow_hidden()
            .when(!self.disabled, |d| d.cursor_text())
            .text_xs()
            .child(if is_empty {
                div()
                    .flex()
                    .items_center()
                    .text_color(rgb(p.text_muted))
                    .child(if focused {
                        div()
                            .flex()
                            .items_center()
                            .child(div().w(px(1.5)).h(px(14.0)).mr(px(1.0)).bg(rgb(p.accent)))
                            .child(before)
                    } else {
                        div().child(before)
                    })
                    .into_any_element()
            } else if self.select_all && focused {
                div()
                    .px(px(2.0))
                    .bg(rgb(p.accent_bg))
                    .text_color(rgb(p.text_pri))
                    .child(before)
                    .into_any_element()
            } else if focused {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .text_color(rgb(p.text_pri))
                    .child(before)
                    .child(div().w(px(1.5)).h(px(14.0)).bg(rgb(p.accent)))
                    .child(after)
                    .into_any_element()
            } else {
                div()
                    .text_color(rgb(p.text_pri))
                    .child(before)
                    .into_any_element()
            })
    }
}
