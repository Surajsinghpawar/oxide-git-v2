//! Reusable UI primitives for the redesigned Settings dialog (Phase 12 #15).
//!
//! All controls use full plain words, clear visual separation between settings
//! and actions, toggle switches for booleans, segmented selectors for discrete
//! options, number steppers for sizes, inline validation, and `"Reset to default"`.

use crate::icons::icon;
use crate::theme::{FONT_SM, FONT_XS, Palette, R_MD, R_SM, SPACE_2, SPACE_3, TRANSPARENT, r};
use gpui::{AnyElement, FontWeight, SharedString, div, prelude::*, rgb, rgba};

/// Pill toggle switch (no text like `"Telemetry: Off"` inside buttons).
pub fn settings_toggle(
    id: impl Into<gpui::ElementId>,
    on: bool,
    p: &Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(r(36.0))
        .h(r(20.0))
        .rounded(r(999.0))
        .p(r(2.0))
        .bg(rgb(if on { p.accent } else { p.bg_elevated }))
        .border_1()
        .border_color(rgb(if on { p.accent } else { p.border }))
        .focus_visible(|s| s.border_color(rgb(p.text_pri)))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .when(!on, |d| d.justify_start())
        .cursor_pointer()
        .child(div().w(r(14.0)).h(r(14.0)).rounded(r(999.0)).bg(rgb(if on {
            p.text_on_accent
        } else {
            p.text_muted
        })))
}

/// Standard Settings row: label + optional badges on the left, one dim explanation
/// line underneath, and the interactive control on the right.
pub fn settings_row(
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    restart_required: bool,
    validation_error: Option<&str>,
    control: AnyElement,
    reset_el: Option<AnyElement>,
    p: &Palette,
) -> AnyElement {
    div()
        .py(r(10.0))
        .border_b_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .flex_col()
        .gap(r(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(r(16.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(r(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(r(6.0))
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_size(r(FONT_SM))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_pri))
                                        .child(label.into()),
                                )
                                .when(restart_required, |d| {
                                    d.child(
                                        div()
                                            .px(r(5.0))
                                            .py(r(1.0))
                                            .rounded(r(R_SM))
                                            .bg(rgb(p.mod_bg))
                                            .text_size(r(9.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.mod_fg))
                                            .child("Restart required"),
                                    )
                                })
                                .when_some(reset_el, |d, el| d.child(el)),
                        )
                        .child(
                            div()
                                .text_size(r(11.0))
                                .text_color(rgb(p.text_muted))
                                .child(description.into()),
                        ),
                )
                .child(div().flex_shrink_0().child(control)),
        )
        .when_some(validation_error.filter(|s| !s.is_empty()), |d, err| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(r(5.0))
                    .text_size(r(10.5))
                    .text_color(rgb(p.del_fg))
                    .child(icon("icons/alert.svg", 11.0, p.del_fg))
                    .child(err.to_string()),
            )
        })
        .into_any_element()
}

/// Separate visual style for Settings actions (`Open config folder`, `Manage accounts`,
/// `Report a problem`, `Open in terminal`, `View on GitHub`) so they never look like prefs.
pub fn settings_action_card(
    id: impl Into<gpui::ElementId>,
    icon_path: &'static str,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(r(SPACE_3))
        .py(r(SPACE_2))
        .rounded(r(R_MD))
        .bg(rgb(p.bg_panel))
        .border_1()
        .border_color(rgb(p.border_subtle))
        .hover(|s| s.bg(rgb(p.bg_hover)).border_color(rgb(p.border)))
        .focus_visible(|s| s.border_color(rgb(p.accent)))
        .flex()
        .items_center()
        .justify_between()
        .gap(r(10.0))
        .cursor_pointer()
        .child(
            div()
                .flex()
                .items_center()
                .gap(r(8.0))
                .min_w_0()
                .child(icon(icon_path, 13.5, p.accent))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(r(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child(title.into()),
                        )
                        .child(
                            div()
                                .text_size(r(10.5))
                                .text_color(rgb(p.text_muted))
                                .truncate()
                                .child(subtitle.into()),
                        ),
                ),
        )
        .child(icon("icons/chevron-right.svg", 12.0, p.text_muted))
}

/// Section heading inside Settings content pane.
pub fn settings_section_header(title: impl Into<SharedString>, p: &Palette) -> AnyElement {
    div()
        .pt(r(6.0))
        .pb(r(4.0))
        .text_size(r(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.text_muted))
        .child(title.into())
        .into_any_element()
}

/// Compact segmented control container.
pub fn segmented_group(p: &Palette) -> gpui::Div {
    div()
        .p(r(2.0))
        .rounded(r(R_MD))
        .bg(rgb(p.bg_panel))
        .border_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .items_center()
        .gap(r(2.0))
}

/// Segmented control option pill.
pub fn segmented_opt(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(r(24.0))
        .px(r(9.0))
        .rounded(r(R_SM))
        .bg(if active {
            rgb(p.accent_bg)
        } else {
            rgba(TRANSPARENT)
        })
        .border_1()
        .border_color(rgba(TRANSPARENT))
        .hover(|s| if active { s } else { s.bg(rgb(p.bg_hover)) })
        .focus_visible(|s| s.border_color(rgb(p.accent)))
        .flex()
        .items_center()
        .justify_center()
        .text_size(r(11.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if active { p.accent } else { p.text_sec }))
        .cursor_pointer()
        .child(label.into())
}
