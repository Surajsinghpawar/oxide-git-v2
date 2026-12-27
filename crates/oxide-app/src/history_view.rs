use crate::theme::{LANE_COLORS_DARK, LANE_COLORS_LIGHT, Palette};
use gpui::{
    Bounds, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, fill, point, px, rgb,
    size,
};
use oxide_core::graph::GraphRow;
use oxide_core::models::{CommitFileStat, RefBadge, RefBadgeKind, author_avatar};
use std::collections::{BTreeMap, HashSet};

pub const MAX_VISIBLE_LANES: usize = 6;
pub const LANE_PAD_LEFT: f32 = 16.0;
pub const LANE_WIDTH: f32 = 14.0;
pub const LANE_PAD_RIGHT: f32 = 8.0;

pub fn lane_color(idx: usize, p: &Palette) -> u32 {
    let arr = if p.dark {
        &LANE_COLORS_DARK
    } else {
        &LANE_COLORS_LIGHT
    };
    arr[idx % arr.len()]
}

pub fn ref_badge_colors(kind: RefBadgeKind, p: &Palette) -> (u32, u32) {
    match kind {
        RefBadgeKind::Head => (p.add_fg, p.add_bg),
        RefBadgeKind::LocalBranch => (p.accent, p.accent_bg),
        RefBadgeKind::RemoteBranch => (p.text_sec, p.bg_elevated),
        RefBadgeKind::Tag => (p.mod_fg, p.mod_bg),
    }
}

pub fn render_ref_badge_label(b: &RefBadge) -> String {
    b.name.clone()
}

pub fn avatar_colors(name: &str, p: &Palette) -> (String, u32) {
    let (initials, idx) = author_avatar(name);
    (initials, lane_color(idx, p))
}

/// Width in pixels required for the graph gutter given a row's lane count.
pub fn gutter_width(graph_row: Option<&GraphRow>, global_lanes: usize) -> f32 {
    let lanes = global_lanes
        .max(graph_row.map(|g| g.max_lanes as usize).unwrap_or(1))
        .clamp(1, MAX_VISIBLE_LANES);
    LANE_PAD_LEFT + ((lanes.saturating_sub(1)) as f32) * LANE_WIDTH + LANE_PAD_RIGHT + 6.0
}

/// Smooth vector commit graph lane painter using GPUI `canvas` + `PathBuilder`.
pub fn render_graph_gutter(
    graph_row: Option<GraphRow>,
    gutter_w: f32,
    p: Palette,
) -> impl IntoElement {
    let p_dark = p.dark;
    let bg_panel = p.bg_panel;
    let fallback_col = p.accent;
    canvas(
        move |_bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut gpui::App| {},
        move |bounds: Bounds<Pixels>, _prepaint, window: &mut Window, _cx: &mut gpui::App| {
            let row_h: f32 = bounds.size.height.into();
            let mid_y = bounds.origin.y + px(row_h * 0.5);
            let top_y = bounds.origin.y;
            let bot_y = bounds.origin.y + bounds.size.height;
            let lane_x = |lane: usize| -> Pixels {
                let clamped = lane.min(MAX_VISIBLE_LANES.saturating_sub(1));
                bounds.origin.x + px(LANE_PAD_LEFT + (clamped as f32) * LANE_WIDTH)
            };

            let colors = if p_dark {
                &LANE_COLORS_DARK
            } else {
                &LANE_COLORS_LIGHT
            };

            let Some(ref g) = graph_row else {
                // Fallback single rail when graph is still computing for huge repos
                let x = lane_x(0);
                let mut pb = PathBuilder::stroke(px(1.6));
                pb.move_to(point(x, top_y));
                pb.line_to(point(x, bot_y));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(fallback_col));
                }
                let r = 3.5;
                window.paint_quad(
                    fill(
                        Bounds::new(
                            point(x - px(r), mid_y - px(r)),
                            size(px(r * 2.0), px(r * 2.0)),
                        ),
                        rgb(fallback_col),
                    )
                    .corner_radii(px(r)),
                );
                return;
            };

            // Paint edges (top half & bottom half with soft S-curves on merges/branches)
            for edge in g.edges.iter() {
                let col = colors[edge.color_idx as usize % colors.len()];
                let fx = lane_x(edge.from_lane as usize);
                let tx = lane_x(edge.to_lane as usize);
                let (sy, ey) = if edge.is_top_half {
                    (top_y, mid_y)
                } else {
                    (mid_y, bot_y)
                };
                let mut pb = PathBuilder::stroke(px(1.6));
                pb.move_to(point(fx, sy));
                if edge.from_lane == edge.to_lane {
                    pb.line_to(point(tx, ey));
                } else {
                    let cy: Pixels = sy + (ey - sy) * 0.55;
                    pb.cubic_bezier_to(point(tx, ey), point(fx, cy), point(tx, cy));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(col));
                }
            }

            // Paint commit node circle (outer color ring + subtle inner dot cutout for root/merge)
            let nx = lane_x(g.lane as usize);
            let node_col = colors[g.color_idx as usize % colors.len()];
            let r_outer = 4.0;
            let outer_origin: Point<Pixels> = point(nx - px(r_outer), mid_y - px(r_outer));
            window.paint_quad(
                fill(
                    Bounds::new(outer_origin, size(px(r_outer * 2.0), px(r_outer * 2.0))),
                    rgb(node_col),
                )
                .corner_radii(px(r_outer)),
            );
            if !g.has_parent {
                let r_in = 1.8;
                window.paint_quad(
                    fill(
                        Bounds::new(
                            point(nx - px(r_in), mid_y - px(r_in)),
                            size(px(r_in * 2.0), px(r_in * 2.0)),
                        ),
                        rgb(bg_panel),
                    )
                    .corner_radii(px(r_in)),
                );
            }
        },
    )
    .w(px(gutter_w))
    .h_full()
    .flex_shrink_0()
}

// ============================================================================
// COMMIT CHANGED FILES: List OR Collapsible Folder Tree
// ============================================================================

#[derive(Debug, Clone)]
pub enum CommitFileDisplayItem {
    Folder {
        full_path: String,
        name: String,
        depth: usize,
        collapsed: bool,
        file_count: usize,
    },
    File {
        stat: CommitFileStat,
        depth: usize,
        show_dir: bool,
    },
}

/// Builds a flat virtualized list for either List view or collapsible Tree view.
/// Returns `(display_items, matched_file_count)` so the header always shows exact `"N of M files"`.
pub fn build_commit_file_items(
    files: &[CommitFileStat],
    filter: &str,
    tree_mode: bool,
    collapsed_dirs: &HashSet<String>,
) -> (Vec<CommitFileDisplayItem>, usize) {
    let q = filter.trim().to_ascii_lowercase();
    let matched: Vec<&CommitFileStat> = files
        .iter()
        .filter(|f| q.is_empty() || f.path.to_ascii_lowercase().contains(&q))
        .collect();
    let matched_count = matched.len();

    if !tree_mode {
        let items = matched
            .into_iter()
            .map(|f| CommitFileDisplayItem::File {
                stat: f.clone(),
                depth: 0,
                show_dir: true,
            })
            .collect();
        return (items, matched_count);
    }

    // Group into sorted recursive folder tree using BTreeMap
    #[derive(Default)]
    struct Node {
        dirs: BTreeMap<String, Node>,
        files: Vec<CommitFileStat>,
    }

    impl Node {
        fn count_files(&self) -> usize {
            self.files.len() + self.dirs.values().map(|d| d.count_files()).sum::<usize>()
        }
        fn flatten(
            &self,
            prefix: &str,
            depth: usize,
            collapsed: &HashSet<String>,
            out: &mut Vec<CommitFileDisplayItem>,
        ) {
            for (name, child) in &self.dirs {
                let full = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}/{name}")
                };
                let is_col = collapsed.contains(&full);
                out.push(CommitFileDisplayItem::Folder {
                    full_path: full.clone(),
                    name: name.clone(),
                    depth,
                    collapsed: is_col,
                    file_count: child.count_files(),
                });
                if !is_col {
                    child.flatten(&full, depth + 1, collapsed, out);
                }
            }
            for f in &self.files {
                out.push(CommitFileDisplayItem::File {
                    stat: f.clone(),
                    depth,
                    show_dir: false,
                });
            }
        }
    }

    let mut root = Node::default();
    for f in matched {
        let parts: Vec<&str> = f.path.split('/').collect();
        let mut cur = &mut root;
        for dir in &parts[..parts.len().saturating_sub(1)] {
            cur = cur.dirs.entry((*dir).to_string()).or_default();
        }
        cur.files.push(f.clone());
    }

    let mut out = Vec::new();
    root.flatten("", 0, collapsed_dirs, &mut out);
    (out, matched_count)
}
