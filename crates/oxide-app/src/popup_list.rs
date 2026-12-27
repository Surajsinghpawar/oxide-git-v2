use crate::theme::{Palette, R_SM};
use gpui::{Div, ScrollStrategy, UniformListScrollHandle, div, prelude::*, px, rgb};

/// Computes a safe max pixel height for any dropdown/popover/menu relative to the window height.
pub fn max_popup_height(window_height: f32, reserved_px: f32, cap_px: f32) -> f32 {
    (window_height - reserved_px).clamp(160.0, cap_px)
}

/// Handles standard vertical list keyboard navigation (`Up`, `Down`, `PageUp`, `PageDown`, `Home`, `End`).
/// Returns `Some(new_index)` when the key was a navigation key.
pub fn handle_popup_nav_key(
    key: &str,
    current: usize,
    total: usize,
    page_size: usize,
) -> Option<usize> {
    if total == 0 {
        return None;
    }
    let last = total - 1;
    let step = page_size.max(1);
    let next = match key {
        "down" | "arrowdown" => (current + 1).min(last),
        "up" | "arrowup" => current.saturating_sub(1),
        "pagedown" => (current + step).min(last),
        "pageup" => current.saturating_sub(step),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    Some(next)
}

/// Keeps a `UniformListScrollHandle` scrolled so `index` is visible.
pub fn reveal_index(handle: &UniformListScrollHandle, index: usize) {
    handle.scroll_to_item(index, ScrollStrategy::Nearest);
}

/// Renders a crisp slim scrollbar track + proportional thumb for virtualized popup lists
/// driven directly by the live `UniformListScrollHandle` top index so mouse-wheel scrolling
/// moves the thumb immediately.
pub fn render_popup_scrollbar_live(
    handle: &UniformListScrollHandle,
    total_items: usize,
    visible_items: usize,
    track_height_px: f32,
    p: &Palette,
) -> Option<Div> {
    let (cur_y, max_y): (f32, f32) = {
        let state = handle.0.borrow();
        let off: f32 = (-state.base_handle.offset().y).into();
        let mx: f32 = state.base_handle.max_offset().y.into();
        (off, mx)
    };
    let frac = if max_y > 0.5 {
        (cur_y / max_y).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if total_items <= visible_items || visible_items == 0 || track_height_px <= 24.0 {
        return None;
    }
    let ratio = (visible_items as f32 / total_items as f32).clamp(0.10, 0.90);
    let thumb_h = (track_height_px * ratio).max(22.0);
    let travel = (track_height_px - thumb_h).max(0.0);
    let thumb_top = travel * frac;

    Some(
        div()
            .w(px(6.0))
            .h(px(track_height_px))
            .flex_shrink_0()
            .rounded(px(R_SM))
            .bg(rgb(p.bg_canvas))
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(1.0))
                    .top(px(thumb_top))
                    .w(px(4.0))
                    .h(px(thumb_h))
                    .rounded(px(R_SM))
                    .bg(rgb(p.text_muted)),
            ),
    )
}

/// Renders a crisp slim scrollbar track + proportional thumb for virtualized popup lists.
/// Returns `None` when every item already fits within the viewport.
#[allow(dead_code)]
pub fn render_popup_scrollbar(
    total_items: usize,
    visible_items: usize,
    active_index: usize,
    track_height_px: f32,
    p: &Palette,
) -> Option<Div> {
    if total_items <= visible_items || visible_items == 0 || track_height_px <= 24.0 {
        return None;
    }
    let ratio = (visible_items as f32 / total_items as f32).clamp(0.10, 0.90);
    let thumb_h = (track_height_px * ratio).max(22.0);
    let travel = (track_height_px - thumb_h).max(0.0);
    let frac =
        (active_index as f32 / (total_items.saturating_sub(1).max(1)) as f32).clamp(0.0, 1.0);
    let thumb_top = travel * frac;

    Some(
        div()
            .w(px(5.0))
            .h(px(track_height_px))
            .flex_shrink_0()
            .rounded(px(R_SM))
            .bg(rgb(p.bg_canvas))
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(0.5))
                    .top(px(thumb_top))
                    .w(px(4.0))
                    .h(px(thumb_h))
                    .rounded(px(R_SM))
                    .bg(rgb(p.border)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_keys_clamp_within_bounds() {
        assert_eq!(handle_popup_nav_key("down", 0, 5, 3), Some(1));
        assert_eq!(handle_popup_nav_key("down", 4, 5, 3), Some(4));
        assert_eq!(handle_popup_nav_key("up", 0, 5, 3), Some(0));
        assert_eq!(handle_popup_nav_key("pagedown", 0, 10, 4), Some(4));
        assert_eq!(handle_popup_nav_key("pageup", 2, 10, 4), Some(0));
        assert_eq!(handle_popup_nav_key("home", 7, 10, 4), Some(0));
        assert_eq!(handle_popup_nav_key("end", 2, 10, 4), Some(9));
        assert_eq!(handle_popup_nav_key("x", 2, 10, 4), None);
        assert_eq!(handle_popup_nav_key("down", 0, 0, 4), None);
    }

    #[test]
    fn popup_height_respects_window_size() {
        assert_eq!(max_popup_height(760.0, 180.0, 460.0), 460.0);
        assert_eq!(max_popup_height(480.0, 180.0, 460.0), 300.0);
        assert_eq!(max_popup_height(200.0, 180.0, 460.0), 160.0);
    }
}
