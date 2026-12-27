use crate::theme::{FONT_XS, Palette, R_MD, R_SM, SPACE_2, SPACE_3, TRANSPARENT, r};
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, rgb, rgba};

pub fn pill_badge(label: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .px(r(6.0))
        .py(r(1.5))
        .rounded(r(R_SM))
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(r(FONT_XS))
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
        .h(r(28.0))
        .px(r(SPACE_2 + 2.0))
        .rounded(r(R_MD))
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.border }))
        .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .focus_visible(|s| s.border_color(rgb(p.accent)))
        .active(|s| s.opacity(0.84))
        .flex()
        .items_center()
        .gap(r(6.0))
        .text_size(r(12.0))
        .text_color(rgb(if active { p.accent } else { p.text_pri }))
        .cursor_default()
        .child(label.into())
}

pub fn icon_btn(id: impl Into<gpui::ElementId>, active: bool, p: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .w(r(28.0))
        .h(r(28.0))
        .rounded(r(R_MD))
        .bg(if active {
            rgb(p.accent_bg)
        } else {
            rgba(TRANSPARENT)
        })
        .border_1()
        .border_color(if active {
            rgb(p.accent)
        } else {
            rgba(TRANSPARENT)
        })
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .focus_visible(|s| s.border_color(rgb(p.accent)))
        .active(|s| s.opacity(0.82))
        .flex()
        .items_center()
        .justify_center()
        .cursor_default()
}

pub fn primary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(r(30.0))
        .px(r(SPACE_3 + 2.0))
        .rounded(r(R_MD))
        .bg(rgb(if enabled { p.accent } else { p.bg_elevated }))
        .border_1()
        .border_color(rgb(if enabled { p.accent } else { p.border_subtle }))
        .when(enabled, |d| {
            d.hover(|s| s.bg(rgb(p.accent_hover)))
                .focus_visible(|s| s.border_color(rgb(p.text_pri)))
                .active(|s| s.opacity(0.86))
                .cursor_default()
        })
        .flex()
        .items_center()
        .justify_center()
        .gap(r(6.0))
        .overflow_hidden()
        .text_size(r(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if enabled {
            p.text_on_accent
        } else {
            p.text_muted
        }))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label.into()),
        )
}

pub fn danger_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(r(30.0))
        .px(r(SPACE_3 + 2.0))
        .rounded(r(R_MD))
        .bg(rgb(p.del_fg))
        .border_1()
        .border_color(rgb(p.del_fg))
        .hover(|s| s.opacity(0.9))
        .focus_visible(|s| s.border_color(rgb(p.text_pri)))
        .active(|s| s.opacity(0.8))
        .flex()
        .items_center()
        .justify_center()
        .text_size(r(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.text_on_accent))
        .cursor_default()
        .child(label.into())
}

pub fn secondary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(r(28.0))
        .px(r(SPACE_3))
        .rounded(r(R_MD))
        .bg(rgb(p.bg_elevated))
        .border_1()
        .border_color(rgb(p.border))
        .hover(|s| s.bg(rgb(p.bg_hover)))
        .focus_visible(|s| s.border_color(rgb(p.accent)))
        .active(|s| s.opacity(0.84))
        .flex()
        .items_center()
        .justify_center()
        .gap(r(6.0))
        .text_size(r(12.0))
        .text_color(rgb(p.text_pri))
        .cursor_default()
        .child(label.into())
}
