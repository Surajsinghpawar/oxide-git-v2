//! Reusable Dialog system for OxideGit (Phase 12 #14).
//!
//! Every dialog and modal in the app shares this single frame:
//! - **Fixed header:** small icon, short title, close button.
//! - **Scrollable body:** one plain sentence about what will happen, then options/details.
//! - **Fixed footer:** optional `"Don't ask again"` checkbox on the left, safe action then
//!   one colored main action on the right (action verbs like `"Delete branch"`, never `"OK"`/`"Yes"`).
//!
//! Four semantic types govern behavior:
//! - [`DialogKind::Confirm`]: states exact impact & affected items; destructive defaults focus to safe action.
//! - [`DialogKind::Form`]: labeled fields, inline errors, Enter submits, Esc cancels, backdrop click blocked.
//! - [`DialogKind::Picker`]: search box, scrollable virtualized list, keyboard selection.
//! - [`DialogKind::Progress`]: progress bar, current step, Cancel; backdrop click blocked; auto-closes when done.

use crate::icons::icon;
use crate::theme::{
    FONT_LG, FONT_SM, FONT_XS, Palette, R_LG, R_MD, R_SM, SPACE_2, SPACE_3, SPACE_4, SPACE_5,
    TRANSPARENT, r,
};
use crate::ui_kit::{danger_btn, primary_btn, secondary_btn};
use gpui::{
    AnyElement, App, FocusHandle, FontWeight, MouseButton, SharedString, Window, div, prelude::*,
    px, rgb, rgba,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum DialogSize {
    /// Confirmations (`440 px` fixed).
    Small,
    /// Forms and pickers (`560 px` fixed).
    Medium,
    /// Lists, previews, and Settings (`840 px` fixed).
    Large,
}

impl DialogSize {
    #[inline]
    pub const fn width_px(self) -> f32 {
        match self {
            Self::Small => 440.0,
            Self::Medium => 560.0,
            Self::Large => 840.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Confirm,
    Form,
    Picker,
    Progress,
}

impl DialogKind {
    /// Simple Confirm/Picker dialogs close on backdrop click; Forms with input and
    /// active Progress dialogs block accidental backdrop dismissal.
    #[inline]
    pub const fn closes_on_backdrop_click(self) -> bool {
        matches!(self, Self::Confirm | Self::Picker)
    }

    #[inline]
    pub const fn aria_role(self, destructive: bool) -> &'static str {
        match self {
            Self::Confirm if destructive => "alertdialog",
            _ => "dialog",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogTone {
    Neutral,
    Primary,
    Destructive,
}

/// Validates button labels so dialogs use clear action verbs instead of `"OK"` or `"Yes"`.
#[allow(dead_code)]
pub fn is_valid_action_label(label: &str) -> bool {
    let l = label.trim().to_ascii_lowercase();
    !l.is_empty() && l != "ok" && l != "yes" && l != "submit"
}

/// Destructive confirmations always start keyboard focus on the safe button.
#[allow(dead_code)]
#[inline]
pub const fn initial_focus_is_safe(kind: DialogKind, primary_tone: DialogTone) -> bool {
    matches!(kind, DialogKind::Confirm) && matches!(primary_tone, DialogTone::Destructive)
}

pub struct DialogShellProps {
    pub size: DialogSize,
    pub kind: DialogKind,
    pub icon_path: &'static str,
    pub icon_color: u32,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub primary_tone: DialogTone,
    pub motion_t: f32,
    pub max_height_px: f32,
    pub remember_label: Option<SharedString>,
    pub remember_checked: bool,
    pub safe_label: SharedString,
    pub primary_label: Option<SharedString>,
    pub primary_enabled: bool,
    pub extra_footer_left: Option<AnyElement>,
}

/// Shared modal backdrop scrim obeying `DialogKind` click-outside rules and motion.
pub fn dialog_scrim(
    id: impl Into<gpui::ElementId>,
    kind: DialogKind,
    motion_t: f32,
    p: &Palette,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    child: AnyElement,
) -> AnyElement {
    let slide_px = (1.0 - motion_t.clamp(0.0, 1.0)) * crate::motion::SLIDE_SMALL_PX;
    let closes_on_backdrop = kind.closes_on_backdrop_click();
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(rgba(p.scrim_modal))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .pt(px(24.0 + slide_px))
        .opacity(motion_t.clamp(0.0, 1.0))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if closes_on_backdrop {
                on_close(window, cx);
            }
        })
        .child(child)
        .into_any_element()
}

/// Top-anchored backdrop scrim for the Ctrl+K command palette.
pub fn palette_scrim(
    id: impl Into<gpui::ElementId>,
    p: &Palette,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    child: AnyElement,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(rgba(p.scrim_palette))
        .flex()
        .justify_center()
        .pt(px(72.0))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| on_close(window, cx))
        .child(child)
        .into_any_element()
}

/// Fixed-width dialog card for migrated modals that still render custom inner layouts.
#[allow(dead_code)]
pub fn dialog_card(size: DialogSize, max_height_px: f32, p: &Palette) -> gpui::Div {
    dialog_card_w(size.width_px(), max_height_px, p)
}

/// Clamped dialog card allowing wide read-only diff/blame viewers while preserving dialog tokens.
#[allow(dead_code)]
pub fn dialog_card_w(width_px: f32, max_height_px: f32, p: &Palette) -> gpui::Div {
    div()
        .w(px(width_px))
        .max_w_full()
        .max_h(px(max_height_px.clamp(280.0, 760.0)))
        .rounded(px(R_LG))
        .bg(rgb(p.bg_overlay))
        .border_1()
        .border_color(rgb(p.border))
        .p(px(SPACE_5))
        .flex()
        .flex_col()
        .gap(px(SPACE_3))
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Maps legacy pixel widths to the nearest semantic [`DialogSize`].
#[allow(dead_code)]
#[inline]
pub const fn size_for_width(width_px: f32) -> DialogSize {
    if width_px <= 480.0 {
        DialogSize::Small
    } else if width_px <= 600.0 {
        DialogSize::Medium
    } else {
        DialogSize::Large
    }
}

/// Renders the shared Dialog frame (scrim, fixed header, scrollable body, fixed footer).
#[allow(dead_code, clippy::too_many_arguments)]
pub fn render_dialog_shell(
    props: DialogShellProps,
    body_children: Vec<AnyElement>,
    p: &Palette,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    on_safe: impl Fn(&mut Window, &mut App) + 'static,
    on_primary: impl Fn(&mut Window, &mut App) + 'static,
    on_toggle_remember: Option<Box<dyn Fn(&mut Window, &mut App) + 'static>>,
) -> AnyElement {
    render_dialog_shell_with_focus(
        props,
        body_children,
        p,
        None,
        None,
        on_close,
        on_safe,
        on_primary,
        on_toggle_remember,
    )
}

/// Renders the shared Dialog frame with explicit focus handles for keyboard focus rings &
/// safe-initial-focus on destructive confirmations.
#[allow(clippy::too_many_arguments)]
pub fn render_dialog_shell_with_focus(
    props: DialogShellProps,
    body_children: Vec<AnyElement>,
    p: &Palette,
    safe_focus: Option<&FocusHandle>,
    primary_focus: Option<&FocusHandle>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    on_safe: impl Fn(&mut Window, &mut App) + 'static,
    on_primary: impl Fn(&mut Window, &mut App) + 'static,
    on_toggle_remember: Option<Box<dyn Fn(&mut Window, &mut App) + 'static>>,
) -> AnyElement {
    let width_px = props.size.width_px();
    render_dialog_shell_w(
        props,
        width_px,
        body_children,
        p,
        safe_focus,
        primary_focus,
        on_close,
        on_safe,
        on_primary,
        on_toggle_remember,
    )
}

/// Renders the shared Dialog frame at a custom clamped width (for wide read-only diff/blame/compare views).
#[allow(clippy::too_many_arguments)]
pub fn render_dialog_shell_w(
    props: DialogShellProps,
    width_px: f32,
    body_children: Vec<AnyElement>,
    p: &Palette,
    safe_focus: Option<&FocusHandle>,
    primary_focus: Option<&FocusHandle>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    on_safe: impl Fn(&mut Window, &mut App) + 'static,
    on_primary: impl Fn(&mut Window, &mut App) + 'static,
    on_toggle_remember: Option<Box<dyn Fn(&mut Window, &mut App) + 'static>>,
) -> AnyElement {
    let is_destructive = props.primary_tone == DialogTone::Destructive;
    let slide_px = (1.0 - props.motion_t.clamp(0.0, 1.0)) * crate::motion::SLIDE_SMALL_PX;
    let closes_on_backdrop = props.kind.closes_on_backdrop_click();
    let max_h = props.max_height_px.clamp(280.0, 760.0);
    let _aria = props.kind.aria_role(is_destructive);

    let on_close_hdr = std::rc::Rc::new(on_close);
    let on_close_bg = on_close_hdr.clone();

    let header = div()
        .flex_shrink_0()
        .px(r(SPACE_5))
        .pt(r(SPACE_4))
        .pb(r(SPACE_3))
        .border_b_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(r(SPACE_3))
        .child(
            div()
                .flex()
                .items_center()
                .gap(r(SPACE_2))
                .min_w_0()
                .child(icon(props.icon_path, 15.0, props.icon_color))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(r(FONT_LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_pri))
                        .child(props.title),
                ),
        )
        .child(
            div()
                .id("dlg_close_x")
                .w(r(26.0))
                .h(r(26.0))
                .rounded(r(R_SM))
                .border_1()
                .border_color(rgba(TRANSPARENT))
                .flex_shrink_0()
                .hover(|s| s.bg(rgb(p.bg_hover)))
                .focus_visible(|s| s.border_color(rgb(p.accent)))
                .active(|s| s.opacity(0.8))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_click(move |_, window, cx| (on_close_hdr)(window, cx))
                .child(icon("icons/x.svg", 13.0, p.text_muted)),
        );

    // Explicit body max_h ensures GPUI/taffy constrains height inside a max_h card
    // and activates vertical scrolling on tall dialogs (e.g. Settings -> AI assistant).
    let body_max_h = (max_h - 136.0).max(160.0);
    let mut body_col = div()
        .id("dlg_scroll_body")
        .flex_1()
        .min_h_0()
        .max_h(px(body_max_h))
        .overflow_y_scroll()
        .px(r(SPACE_5))
        .py(r(SPACE_4))
        .flex()
        .flex_col()
        .gap(r(SPACE_3));
    if let Some(desc) = props.description {
        body_col = body_col.child(
            div()
                .text_size(r(FONT_SM))
                .text_color(rgb(p.text_sec))
                .child(desc),
        );
    }
    for ch in body_children {
        body_col = body_col.child(ch);
    }

    let safe_btn = secondary_btn("dlg_safe_btn", props.safe_label, p)
        .h(r(30.0))
        .px(r(SPACE_4))
        .when_some(safe_focus, |d, fh| d.track_focus(fh).tab_stop(true))
        .on_click(move |_, window, cx| (on_safe)(window, cx));

    let primary_el: Option<AnyElement> = props.primary_label.map(|lbl| {
        if !props.primary_enabled {
            primary_btn("dlg_primary_disabled", lbl, false, p)
                .h(r(30.0))
                .px(r(SPACE_4))
                .into_any_element()
        } else {
            match props.primary_tone {
                DialogTone::Destructive => danger_btn("dlg_primary_btn", lbl, p)
                    .h(r(30.0))
                    .px(r(SPACE_4))
                    .when_some(primary_focus, |d, fh| d.track_focus(fh).tab_stop(true))
                    .on_click(move |_, window, cx| (on_primary)(window, cx))
                    .into_any_element(),
                DialogTone::Primary => primary_btn("dlg_primary_btn", lbl, true, p)
                    .h(r(30.0))
                    .px(r(SPACE_4))
                    .when_some(primary_focus, |d, fh| d.track_focus(fh).tab_stop(true))
                    .on_click(move |_, window, cx| (on_primary)(window, cx))
                    .into_any_element(),
                DialogTone::Neutral => secondary_btn("dlg_primary_btn", lbl, p)
                    .h(r(30.0))
                    .px(r(SPACE_4))
                    .when_some(primary_focus, |d, fh| d.track_focus(fh).tab_stop(true))
                    .on_click(move |_, window, cx| (on_primary)(window, cx))
                    .into_any_element(),
            }
        }
    });

    let remember_row: Option<AnyElement> = props.remember_label.map(|rem_lbl| {
        let checked = props.remember_checked;
        let mut row = div()
            .id("dlg_remember_chk")
            .flex()
            .items_center()
            .gap(r(7.0))
            .cursor_pointer()
            .child(
                div()
                    .w(r(14.0))
                    .h(r(14.0))
                    .rounded(r(R_SM))
                    .flex_shrink_0()
                    .bg(rgb(if checked { p.accent } else { p.bg_canvas }))
                    .border_1()
                    .border_color(rgb(if checked { p.accent } else { p.border }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |d| {
                        d.child(icon("icons/check.svg", 9.0, p.text_on_accent))
                    }),
            )
            .child(
                div()
                    .text_size(r(FONT_XS))
                    .text_color(rgb(p.text_sec))
                    .child(rem_lbl),
            );
        if let Some(cb) = on_toggle_remember {
            row = row.on_click(move |_, window, cx| cb(window, cx));
        }
        row.into_any_element()
    });

    let footer = div()
        .flex_shrink_0()
        .px(r(SPACE_5))
        .py(r(SPACE_3))
        .border_t_1()
        .border_color(rgb(p.border_subtle))
        .bg(rgb(p.bg_panel))
        .flex()
        .flex_col()
        .gap(r(SPACE_2))
        .when_some(remember_row, |d, row| d.child(row))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(r(SPACE_2))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(r(SPACE_2))
                        .when_some(props.extra_footer_left, |d, el| d.child(el)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(r(SPACE_2))
                        .child(safe_btn)
                        .when_some(primary_el, |d, el| d.child(el)),
                ),
        );

    let card = div()
        .w(px(width_px))
        .max_w_full()
        .max_h(px(max_h))
        .rounded(px(R_LG))
        .bg(rgb(p.bg_overlay))
        .border_1()
        .border_color(rgb(p.border))
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(body_col)
        .child(footer);

    div()
        .id("dlg_scrim")
        .absolute()
        .inset_0()
        .bg(rgba(p.scrim_modal))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .pt(px(24.0 + slide_px))
        .opacity(props.motion_t.clamp(0.0, 1.0))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if closes_on_backdrop {
                (on_close_bg)(window, cx);
            }
        })
        .child(card)
        .into_any_element()
}

/// Helper: labeled field row with optional inline validation error (for `DialogKind::Form`).
pub fn dialog_field_row(
    label: impl Into<SharedString>,
    control: AnyElement,
    error: Option<&str>,
    p: &Palette,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(r(5.0))
        .child(
            div()
                .text_size(r(FONT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.text_pri))
                .child(label.into()),
        )
        .child(control)
        .when_some(error.filter(|s| !s.is_empty()), |d, err| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(r(5.0))
                    .text_size(r(11.0))
                    .text_color(rgb(p.del_fg))
                    .child(icon("icons/alert.svg", 11.5, p.del_fg))
                    .child(err.to_string()),
            )
        })
        .into_any_element()
}

/// Helper: compact affected-items list box (for `DialogKind::Confirm`).
pub fn dialog_affected_items_box(items: &[String], p: &Palette) -> AnyElement {
    div()
        .id("dlg_affected_items")
        .max_h(px(160.0))
        .overflow_y_scroll()
        .rounded(r(R_MD))
        .bg(rgb(p.bg_panel))
        .border_1()
        .border_color(rgb(p.border_subtle))
        .p(r(SPACE_2))
        .flex()
        .flex_col()
        .gap(r(3.0))
        .children(items.iter().map(|item| {
            div()
                .font_family("Cascadia Mono")
                .text_size(r(11.0))
                .text_color(rgb(p.text_sec))
                .truncate()
                .child(item.clone())
        }))
        .into_any_element()
}

/// Helper: progress bar with current step & detail line (for `DialogKind::Progress`).
pub fn dialog_progress_section(
    fraction: f32,
    step_label: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    p: &Palette,
) -> AnyElement {
    let pct = fraction.clamp(0.0, 1.0);
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(FONT_XS))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.text_pri))
                        .child(step_label.into()),
                )
                .child(
                    div()
                        .font_family("Cascadia Mono")
                        .text_color(rgb(p.text_muted))
                        .child(format!("{}%", (pct * 100.0).round() as u32)),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded(px(999.0))
                .bg(rgb(p.bg_elevated))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(pct))
                        .rounded(px(999.0))
                        .bg(rgb(p.accent)),
                ),
        )
        .child(
            div()
                .font_family("Cascadia Mono")
                .text_size(px(10.5))
                .text_color(rgb(p.text_muted))
                .truncate()
                .child(detail.into()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_fixed_and_ordered() {
        assert!(DialogSize::Small.width_px() < DialogSize::Medium.width_px());
        assert!(DialogSize::Medium.width_px() < DialogSize::Large.width_px());
        assert_eq!(DialogSize::Small.width_px(), 440.0);
        assert_eq!(DialogSize::Medium.width_px(), 560.0);
        assert_eq!(DialogSize::Large.width_px(), 840.0);
    }

    #[test]
    fn backdrop_click_blocks_forms_and_progress() {
        assert!(DialogKind::Confirm.closes_on_backdrop_click());
        assert!(DialogKind::Picker.closes_on_backdrop_click());
        assert!(!DialogKind::Form.closes_on_backdrop_click());
        assert!(!DialogKind::Progress.closes_on_backdrop_click());
    }

    #[test]
    fn destructive_confirm_focuses_safe_button() {
        assert!(initial_focus_is_safe(
            DialogKind::Confirm,
            DialogTone::Destructive
        ));
        assert!(!initial_focus_is_safe(
            DialogKind::Confirm,
            DialogTone::Primary
        ));
        assert!(!initial_focus_is_safe(
            DialogKind::Form,
            DialogTone::Destructive
        ));
    }

    #[test]
    fn footer_rejects_generic_ok_or_yes_labels() {
        assert!(!is_valid_action_label("OK"));
        assert!(!is_valid_action_label("ok"));
        assert!(!is_valid_action_label("Yes"));
        assert!(!is_valid_action_label("Submit"));
        assert!(!is_valid_action_label("  "));
        assert!(is_valid_action_label("Delete branch"));
        assert!(is_valid_action_label("Create branch"));
        assert!(is_valid_action_label("Cancel clone"));
    }

    #[test]
    fn aria_roles_match_dialog_kind() {
        assert_eq!(DialogKind::Confirm.aria_role(true), "alertdialog");
        assert_eq!(DialogKind::Confirm.aria_role(false), "dialog");
        assert_eq!(DialogKind::Form.aria_role(false), "dialog");
        assert_eq!(DialogKind::Picker.aria_role(false), "dialog");
        assert_eq!(DialogKind::Progress.aria_role(false), "dialog");
    }

    #[test]
    fn no_legacy_modal_card_or_scrim_outside_dialog_module() {
        let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let entries = std::fs::read_dir(&src_dir).expect("read src dir");
        let mut violations = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname == "dialog.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read source file");
            for (idx, line) in text.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    continue;
                }
                if trimmed.contains("modal_card(")
                    || trimmed.contains("modal_scrim(")
                    || trimmed.contains("fn modal_card")
                    || trimmed.contains("fn modal_scrim")
                {
                    violations.push(format!("{fname}:{} -> {trimmed}", idx + 1));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "Found dialogs bypassing crates/oxide-app/src/dialog.rs:\n{}",
            violations.join("\n")
        );
    }

    #[test]
    fn size_for_width_maps_to_fixed_tiers() {
        assert_eq!(size_for_width(420.0), DialogSize::Small);
        assert_eq!(size_for_width(480.0), DialogSize::Small);
        assert_eq!(size_for_width(540.0), DialogSize::Medium);
        assert_eq!(size_for_width(560.0), DialogSize::Medium);
        assert_eq!(size_for_width(680.0), DialogSize::Large);
        assert_eq!(size_for_width(840.0), DialogSize::Large);
    }

    #[test]
    fn dialog_body_and_settings_panes_have_bounded_scroll() {
        let dlg_src = include_str!("dialog.rs");
        assert!(
            dlg_src.contains(".id(\"dlg_scroll_body\")")
                && dlg_src.contains(".max_h(px(body_max_h))"),
            "dlg_scroll_body must set explicit max_h so GPUI activates scrolling inside max_h cards"
        );
        let settings_src = include_str!("settings_dialog_impl.rs");
        assert!(
            settings_src.contains(".id(\"settings_content_scroll\")")
                && settings_src.contains(".id(\"settings_sidebar_scroll\")")
                && settings_src.contains(".overflow_y_scroll()"),
            "Settings dialog must provide independent bounded scroll panes for sidebar and content"
        );
        assert!(
            !settings_src.contains("cursor_default()"),
            "Clickable controls in Settings dialog should use cursor_pointer()"
        );
        assert!(
            !settings_src.contains("has_provider_key(")
                && !settings_src.contains("OrgAiPolicy::load_default()")
                && !settings_src.contains("self.active_auth()"),
            "Settings render must use cached AI key/auth/policy fields instead of blocking OS/disk calls per frame"
        );
    }
}
