use crate::theme::{Palette, FONT_XS, R_LG, R_MD, R_SM, SPACE_2, SPACE_3, SPACE_5};
use gpui::{div, prelude::*, px, rgb, rgba, Div, FontWeight, SharedString, Stateful};

pub fn pill_badge(label: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(R_SM))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(FONT_XS))
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

#[allow(dead_code)]
pub fn toolbar_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(SPACE_2 + 2.0))
        .rounded(px(R_MD))
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.border }))
        .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .active(|s| s.opacity(0.84))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(rgb(if active { p.accent } else { p.text_pri }))
        .cursor_pointer()
        .child(label.into())
}

pub fn icon_btn(
    id: impl Into<gpui::ElementId>,
    active: bool,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .rounded(px(R_MD))
        .bg(rgb(if active { p.accent_bg } else { 0x000000 }))
        .when(!active, |d| d.bg(rgba(0x00000000)))
        .border_1()
        .border_color(rgb(if active { p.accent } else { 0x000000 }))
        .when(!active, |d| d.border_color(rgba(0x00000000)))
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .active(|s| s.opacity(0.82))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
}

pub fn primary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.0))
        .px(px(SPACE_3 + 2.0))
        .rounded(px(R_MD))
        .bg(rgb(if enabled { p.accent } else { p.bg_elevated }))
        .border_1()
        .border_color(rgb(if enabled { p.accent } else { p.border_subtle }))
        .when(enabled, |d| d.hover(|s| s.bg(rgb(p.accent_hover))).active(|s| s.opacity(0.86)).cursor_pointer())
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .overflow_hidden()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if enabled { 0xffffff } else { p.text_muted }))
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label.into()))
}

pub fn danger_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.0))
        .px(px(SPACE_3 + 2.0))
        .rounded(px(R_MD))
        .bg(rgb(p.del_fg))
        .hover(|s| s.opacity(0.9))
        .active(|s| s.opacity(0.8))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .child(label.into())
}

pub fn secondary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(SPACE_3))
        .rounded(px(R_MD))
        .bg(rgb(p.bg_elevated))
        .border_1()
        .border_color(rgb(p.border))
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .active(|s| s.opacity(0.84))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(rgb(p.text_pri))
        .cursor_pointer()
        .child(label.into())
}

pub fn modal_scrim(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(rgba(0x090b0eb0))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
}

pub fn modal_card(width: f32, p: &Palette) -> Div {
    div()
        .w(px(width))
        .max_w_full()
        .max_h(px(640.0))
        .rounded(px(R_LG))
        .bg(rgb(p.bg_overlay))
        .border_1()
        .border_color(rgb(p.border))
        .p(px(SPACE_5))
        .flex()
        .flex_col()
        .gap(px(SPACE_3))
        .overflow_hidden()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
}
