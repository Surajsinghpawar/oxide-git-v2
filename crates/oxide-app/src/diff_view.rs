use crate::icons::icon;
use crate::theme::{FONT_SM, FONT_XS, Palette, R_MD, R_SM, SPACE_2, SPACE_3, TRANSPARENT};
use gpui::{AnyElement, HighlightStyle, IntoElement, StyledText, div, prelude::*, px, rgb, rgba};
use oxide_core::config::DiffHighlightStyle;
use oxide_core::highlight::{Lang, TokenKind, tokenize_line, word_diff_ranges};
use oxide_core::models::{DiffLine, DiffLineKind, FileDiff};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub enum DiffDisplayRow {
    HunkHeader {
        hunk_idx: usize,
        collapsed: bool,
        text: String,
    },
    Unified {
        line: DiffLine,
        word_range: Option<(usize, usize)>,
    },
    Split {
        left: Option<(DiffLine, Option<(usize, usize)>)>,
        right: Option<(DiffLine, Option<(usize, usize)>)>,
    },
}

const MAX_WORD_DIFF_LEN: usize = 400;

fn safe_word_diff(
    old_text: &str,
    new_text: &str,
) -> (Option<(usize, usize)>, Option<(usize, usize)>) {
    if old_text.len() > MAX_WORD_DIFF_LEN || new_text.len() > MAX_WORD_DIFF_LEN {
        (None, None)
    } else {
        word_diff_ranges(old_text, new_text)
    }
}

/// Transforms a `FileDiff` into virtualized `DiffDisplayRow` items supporting:
/// - Collapsible hunks
/// - Word-level inline change highlights
/// - Both Unified and Split side-by-side layouts
pub fn build_diff_rows(
    diff: &FileDiff,
    split_diff: bool,
    collapsed_hunks: &HashSet<usize>,
) -> Vec<DiffDisplayRow> {
    let mut rows = Vec::with_capacity(diff.lines.len());
    let mut hunk_idx = 0usize;
    let mut i = 0usize;
    let lines = &diff.lines;
    let mut in_hunk = false;

    while i < lines.len() {
        let line = &lines[i];
        if line.kind == DiffLineKind::Hunk {
            let current_hunk = hunk_idx;
            hunk_idx += 1;
            let collapsed = collapsed_hunks.contains(&current_hunk);
            rows.push(DiffDisplayRow::HunkHeader {
                hunk_idx: current_hunk,
                collapsed,
                text: line.text.clone(),
            });
            in_hunk = collapsed;
            i += 1;
            continue;
        }
        if in_hunk {
            i += 1;
            continue;
        }
        if line.kind == DiffLineKind::Header {
            i += 1;
            continue;
        }

        if line.kind == DiffLineKind::Delete || line.kind == DiffLineKind::Add {
            // Collect a contiguous Delete block, optional trailing `\ No newline` note for old,
            // then contiguous Add block, optional trailing `\ No newline` note for new.
            let del_start = i;
            while i < lines.len() && lines[i].kind == DiffLineKind::Delete {
                i += 1;
            }
            let del_end = i;
            let del_note = if i < lines.len() && lines[i].kind == DiffLineKind::Note {
                let n = lines[i].clone();
                i += 1;
                Some(n)
            } else {
                None
            };
            let add_start = i;
            while i < lines.len() && lines[i].kind == DiffLineKind::Add {
                i += 1;
            }
            let add_end = i;
            let add_note = if i < lines.len() && lines[i].kind == DiffLineKind::Note {
                let n = lines[i].clone();
                i += 1;
                Some(n)
            } else {
                None
            };
            let del_n = del_end - del_start;
            let add_n = add_end - add_start;
            let pairs = del_n.max(add_n);

            if split_diff {
                for k in 0..pairs {
                    let d = (k < del_n).then(|| &lines[del_start + k]);
                    let a = (k < add_n).then(|| &lines[add_start + k]);
                    let (ow, nw) = match (d, a) {
                        (Some(dl), Some(al)) => safe_word_diff(&dl.text, &al.text),
                        _ => (None, None),
                    };
                    rows.push(DiffDisplayRow::Split {
                        left: d.cloned().map(|l| (l, ow)),
                        right: a.cloned().map(|l| (l, nw)),
                    });
                }
                if del_note.is_some() || add_note.is_some() {
                    rows.push(DiffDisplayRow::Split {
                        left: del_note.map(|n| (n, None)),
                        right: add_note.map(|n| (n, None)),
                    });
                }
            } else {
                for k in 0..del_n {
                    let wr = if k < add_n {
                        safe_word_diff(&lines[del_start + k].text, &lines[add_start + k].text).0
                    } else {
                        None
                    };
                    rows.push(DiffDisplayRow::Unified {
                        line: lines[del_start + k].clone(),
                        word_range: wr,
                    });
                }
                if let Some(dn) = del_note {
                    rows.push(DiffDisplayRow::Unified {
                        line: dn,
                        word_range: None,
                    });
                }
                for k in 0..add_n {
                    let wr = if k < del_n {
                        safe_word_diff(&lines[del_start + k].text, &lines[add_start + k].text).1
                    } else {
                        None
                    };
                    rows.push(DiffDisplayRow::Unified {
                        line: lines[add_start + k].clone(),
                        word_range: wr,
                    });
                }
                if let Some(an) = add_note {
                    rows.push(DiffDisplayRow::Unified {
                        line: an,
                        word_range: None,
                    });
                }
            }
        } else {
            if split_diff {
                rows.push(DiffDisplayRow::Split {
                    left: Some((line.clone(), None)),
                    right: Some((line.clone(), None)),
                });
            } else {
                rows.push(DiffDisplayRow::Unified {
                    line: line.clone(),
                    word_range: None,
                });
            }
            i += 1;
        }
    }
    rows
}

const MAX_RENDER_LINE_CHARS: usize = 1_600;

thread_local! {
    static ACTIVE_DIFF_HIGHLIGHT_STYLE: std::cell::Cell<DiffHighlightStyle> =
        const { std::cell::Cell::new(DiffHighlightStyle::WordOnly) };
}

pub fn set_active_diff_highlight_style(style: DiffHighlightStyle) {
    ACTIVE_DIFF_HIGHLIGHT_STYLE.with(|c| c.set(style));
}

pub fn render_highlighted_text(
    text: &str,
    word_range: Option<(usize, usize)>,
    word_bg: u32,
    default_fg: u32,
    lang: Lang,
    p: &Palette,
) -> impl IntoElement {
    render_highlighted_text_styled(
        text, word_range, word_bg, default_fg, default_fg, false, lang, p,
    )
}

pub fn render_highlighted_text_styled(
    text: &str,
    word_range: Option<(usize, usize)>,
    word_bg: u32,
    default_fg: u32,
    underline_col: u32,
    highlight_whole_text: bool,
    lang: Lang,
    p: &Palette,
) -> impl IntoElement + use<> {
    let (visible, truncated_bytes) = if text.len() > MAX_RENDER_LINE_CHARS {
        let mut cut = MAX_RENDER_LINE_CHARS;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        (&text[..cut], text.len() - cut)
    } else {
        (text, 0)
    };
    let spans = tokenize_line(visible, lang);
    let mut row = div()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .font_family("Cascadia Mono");
    if highlight_whole_text && !visible.is_empty() {
        row = row
            .px(px(2.0))
            .rounded(px(2.0))
            .bg(rgb(word_bg))
            .border_b_1()
            .border_color(rgba((underline_col << 8) | 0x60));
    }
    for sp in spans {
        let color = match sp.kind {
            TokenKind::Keyword => p.syn_kw,
            TokenKind::StringLit => p.syn_str,
            TokenKind::Comment => p.syn_cmt,
            TokenKind::Number => p.syn_num,
            TokenKind::TypeName => p.syn_type,
            TokenKind::Plain => default_fg,
        };
        if let Some((ws, we)) = word_range {
            let s = sp.start;
            let e = sp.end;
            if we > s && ws < e {
                let mid_s = ws.max(s);
                let mid_e = we.min(e);
                if s < mid_s {
                    row = row.child(
                        div()
                            .text_color(rgb(color))
                            .child(visible[s..mid_s].to_string()),
                    );
                }
                row = row.child(
                    div()
                        .rounded(px(2.0))
                        .bg(rgb(word_bg))
                        .border_b_1()
                        .border_color(rgba((underline_col << 8) | 0xaa))
                        .text_color(rgb(color))
                        .child(visible[mid_s..mid_e].to_string()),
                );
                if mid_e < e {
                    row = row.child(
                        div()
                            .text_color(rgb(color))
                            .child(visible[mid_e..e].to_string()),
                    );
                }
                continue;
            }
        }
        row = row.child(
            div()
                .text_color(rgb(color))
                .child(visible[sp.start..sp.end].to_string()),
        );
    }
    if truncated_bytes > 0 {
        row = row.child(
            div()
                .pl(px(8.0))
                .text_color(rgb(p.text_muted))
                .child(format!("… ({truncated_bytes} more bytes truncated)")),
        );
    }
    row
}

pub struct HunkActions {
    pub staged: bool,
    pub on_stage_toggle:
        Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>,
    pub on_discard:
        Option<Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>>,
}

pub fn diff_row_height(font_size: f32) -> f32 {
    (font_size * 1.6).round().max(18.0)
}

#[allow(dead_code)]
pub fn render_diff_row_element(
    id_prefix: &'static str,
    ix: usize,
    row: DiffDisplayRow,
    lang: Lang,
    font_size: f32,
    p: &Palette,
    on_toggle_hunk: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    hunk_actions: Option<HunkActions>,
) -> AnyElement {
    render_diff_row_element_ws(
        id_prefix,
        ix,
        row,
        lang,
        font_size,
        false,
        p,
        on_toggle_hunk,
        hunk_actions,
    )
}

pub fn render_diff_row_element_ws(
    id_prefix: &'static str,
    ix: usize,
    row: DiffDisplayRow,
    lang: Lang,
    font_size: f32,
    show_ws: bool,
    p: &Palette,
    on_toggle_hunk: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    hunk_actions: Option<HunkActions>,
) -> AnyElement {
    render_diff_row_element_opts(
        id_prefix,
        ix,
        row,
        lang,
        font_size,
        show_ws,
        false,
        p,
        on_toggle_hunk,
        hunk_actions,
    )
}

pub fn render_diff_row_element_opts(
    id_prefix: &'static str,
    ix: usize,
    row: DiffDisplayRow,
    lang: Lang,
    font_size: f32,
    show_ws: bool,
    word_wrap: bool,
    p: &Palette,
    on_toggle_hunk: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    hunk_actions: Option<HunkActions>,
) -> AnyElement {
    render_diff_row_element_hscroll(
        id_prefix,
        ix,
        row,
        lang,
        font_size,
        show_ws,
        word_wrap,
        0.0,
        p,
        on_toggle_hunk,
        hunk_actions,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_diff_row_element_hscroll(
    id_prefix: &'static str,
    ix: usize,
    row: DiffDisplayRow,
    lang: Lang,
    font_size: f32,
    show_ws: bool,
    word_wrap: bool,
    hscroll_px: f32,
    p: &Palette,
    on_toggle_hunk: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    hunk_actions: Option<HunkActions>,
) -> AnyElement {
    let row_h = diff_row_height(font_size);
    let vis_ws = |s: &str| -> String {
        if show_ws {
            s.replace(' ', "·").replace('\t', "→ ")
        } else {
            s.to_string()
        }
    };
    let _ = word_wrap;
    let style = ACTIVE_DIFF_HIGHLIGHT_STYLE.with(|c| c.get());
    match row {
        DiffDisplayRow::HunkHeader {
            hunk_idx: _,
            collapsed,
            text,
        } => {
            let mut row_el = div()
                .id((id_prefix, ix))
                .h(px(26.0))
                .w_full()
                .px(px(SPACE_3))
                .bg(rgb(p.hunk_bg))
                .border_y_1()
                .border_color(rgb(p.border_subtle))
                .hover(|s| s.opacity(0.95))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .cursor_default()
                .on_click(on_toggle_hunk)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .overflow_hidden()
                        .child(icon(
                            if collapsed {
                                "icons/chevron-right.svg"
                            } else {
                                "icons/chevron-down.svg"
                            },
                            12.0,
                            p.accent,
                        ))
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.accent))
                                .whitespace_nowrap()
                                .child(if collapsed {
                                    format!("{text}  (collapsed)")
                                } else {
                                    text
                                }),
                        ),
                );
            if let Some(acts) = hunk_actions {
                let mut btns = div().flex().items_center().gap(px(4.0)).flex_shrink_0();
                if let Some(disc_cb) = acts.on_discard {
                    btns = btns.child(
                        div()
                            .id(("hk_dsc", ix))
                            .h(px(18.0))
                            .px(px(6.0))
                            .rounded(px(R_SM))
                            .bg(rgb(p.bg_elevated))
                            .border_1()
                            .border_color(rgb(p.border))
                            .hover(|s| s.bg(rgb(p.del_bg)).border_color(rgb(p.del_fg)))
                            .flex()
                            .items_center()
                            .text_size(px(10.0))
                            .text_color(rgb(p.del_fg))
                            .cursor_default()
                            .on_click(move |e, w, cx| {
                                cx.stop_propagation();
                                disc_cb(e, w, cx);
                            })
                            .child("Discard hunk"),
                    );
                }
                let st_cb = acts.on_stage_toggle;
                let st_label = if acts.staged {
                    "Unstage hunk"
                } else {
                    "Stage hunk"
                };
                let st_fg = if acts.staged { p.mod_fg } else { p.add_fg };
                let st_hov = if acts.staged { p.mod_bg } else { p.add_bg };
                btns = btns.child(
                    div()
                        .id(("hk_stg", ix))
                        .h(px(18.0))
                        .px(px(6.0))
                        .rounded(px(R_SM))
                        .bg(rgb(p.bg_elevated))
                        .border_1()
                        .border_color(rgb(p.border))
                        .hover(move |s| s.bg(rgb(st_hov)).border_color(rgb(st_fg)))
                        .flex()
                        .items_center()
                        .text_size(px(10.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(st_fg))
                        .cursor_default()
                        .on_click(move |e, w, cx| {
                            cx.stop_propagation();
                            st_cb(e, w, cx);
                        })
                        .child(st_label),
                );
                row_el = row_el.child(btns);
            }
            row_el.into_any_element()
        }
        DiffDisplayRow::Unified { line, word_range } => {
            let is_chg = matches!(line.kind, DiffLineKind::Add | DiffLineKind::Delete);
            let is_note = line.kind == DiffLineKind::Note;
            let (full_bg, word_bg, fg, pfx_col) = match line.kind {
                DiffLineKind::Add => (p.add_bg, p.add_word_bg, p.text_pri, p.add_fg),
                DiffLineKind::Delete => (p.del_bg, p.del_word_bg, p.text_pri, p.del_fg),
                DiffLineKind::Note => (p.bg_canvas, p.bg_canvas, p.text_muted, p.text_muted),
                _ => (p.bg_canvas, p.bg_canvas, p.text_sec, p.text_muted),
            };
            let line_fs = if is_note { 10.0 } else { font_size };
            let row_bg = if !is_chg {
                rgba((full_bg << 8) | 0xff)
            } else {
                match style {
                    DiffHighlightStyle::WordOnly => rgba((p.bg_canvas << 8) | 0xff),
                    DiffHighlightStyle::SubtleLine => rgba((full_bg << 8) | 0x60),
                    DiffHighlightStyle::FullLine => rgba((full_bg << 8) | 0xff),
                }
            };
            let hl_whole_text =
                is_chg && style == DiffHighlightStyle::WordOnly && word_range.is_none();
            let bar_col = if is_chg {
                rgba((pfx_col << 8) | 0xff)
            } else {
                rgba(TRANSPARENT)
            };
            div()
                .id((id_prefix, ix))
                .h(px(row_h))
                .w_full()
                .pr(px(SPACE_2))
                .bg(row_bg)
                .font_family("Cascadia Mono")
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(line_fs))
                .overflow_hidden()
                .child(div().w(px(3.0)).h_full().flex_shrink_0().bg(bar_col))
                .child(
                    div()
                        .w(px(36.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(if line.old_line > 0 {
                            format!("{}", line.old_line)
                        } else {
                            String::new()
                        }),
                )
                .child(
                    div()
                        .w(px(36.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(if line.new_line > 0 {
                            format!("{}", line.new_line)
                        } else {
                            String::new()
                        }),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .flex_shrink_0()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(pfx_col))
                        .child(line.kind.prefix()),
                )
                .child(render_highlighted_text_styled(
                    &vis_ws(&line.text),
                    if show_ws { None } else { word_range },
                    word_bg,
                    fg,
                    pfx_col,
                    hl_whole_text,
                    lang,
                    p,
                ))
                .into_any_element()
        }
        DiffDisplayRow::Split { left, right } => {
            let filler_bg = rgba(p.diff_filler_bg);
            let render_half = |cell: Option<(DiffLine, Option<(usize, usize)>)>, is_right: bool| {
                match cell {
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .bg(rgb(p.bg_panel))
                        .child(div().size_full().bg(filler_bg))
                        .into_any_element(),
                    Some((line, wr)) => {
                        let is_chg = matches!(line.kind, DiffLineKind::Add | DiffLineKind::Delete);
                        let is_note = line.kind == DiffLineKind::Note;
                        let (full_bg, word_bg, fg, bar_c) = match line.kind {
                            DiffLineKind::Add => (p.add_bg, p.add_word_bg, p.text_pri, p.add_fg),
                            DiffLineKind::Delete => (p.del_bg, p.del_word_bg, p.text_pri, p.del_fg),
                            DiffLineKind::Note => {
                                (p.bg_canvas, p.bg_canvas, p.text_muted, p.text_muted)
                            }
                            _ => (p.bg_canvas, p.bg_canvas, p.text_sec, p.text_muted),
                        };
                        let row_bg = if !is_chg {
                            rgba((full_bg << 8) | 0xff)
                        } else {
                            match style {
                                DiffHighlightStyle::WordOnly => rgba((p.bg_canvas << 8) | 0xff),
                                DiffHighlightStyle::SubtleLine => rgba((full_bg << 8) | 0x60),
                                DiffHighlightStyle::FullLine => rgba((full_bg << 8) | 0xff),
                            }
                        };
                        let hl_whole_text =
                            is_chg && style == DiffHighlightStyle::WordOnly && wr.is_none();
                        let lno = if is_note {
                            0
                        } else if is_right {
                            line.new_line
                        } else {
                            line.old_line
                        };
                        let marker = if is_chg {
                            line.kind.prefix()
                        } else if is_note {
                            "\\"
                        } else {
                            " "
                        };
                        let code_el = render_highlighted_text_styled(
                            &vis_ws(&line.text),
                            if show_ws || is_note { None } else { wr },
                            word_bg,
                            fg,
                            bar_c,
                            hl_whole_text,
                            if is_note { Lang::Plain } else { lang },
                            p,
                        );
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .pr(px(6.0))
                            .bg(row_bg)
                            .font_family("Cascadia Mono")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .overflow_hidden()
                            .text_size(px(if is_note { 10.0 } else { font_size }))
                            // Fixed gutter: thin bar + line number + marker (never scrolls horizontally)
                            .child(div().w(px(3.0)).h_full().flex_shrink_0().bg(if is_chg {
                                rgba((bar_c << 8) | 0xff)
                            } else {
                                rgba(TRANSPARENT)
                            }))
                            .child(
                                div()
                                    .w(px(34.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child(if lno > 0 {
                                        format!("{lno}")
                                    } else {
                                        String::new()
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(12.0))
                                    .flex_shrink_0()
                                    .font_weight(if is_chg {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(rgb(bar_c))
                                    .child(marker),
                            )
                            // Clipped code viewport shifted by shared horizontal scroll offset
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .child(
                                        div()
                                            .when(hscroll_px > 0.0, |d| d.ml(px(-hscroll_px)))
                                            .child(code_el),
                                    ),
                            )
                            .into_any_element()
                    }
                }
            };
            div()
                .id((id_prefix, ix))
                .h(px(row_h))
                .w_full()
                .flex()
                .items_stretch()
                .child(render_half(left, false))
                .child(
                    div()
                        .w(px(1.0))
                        .h_full()
                        .flex_shrink_0()
                        .bg(rgb(p.border_subtle)),
                )
                .child(render_half(right, true))
                .into_any_element()
        }
    }
}

pub fn render_diff_mode_toggle(
    id_prefix: &'static str,
    split_diff: bool,
    p: &Palette,
    on_unified: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_split: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .h(px(26.0))
        .p(px(2.0))
        .rounded(px(R_MD))
        .bg(rgb(p.bg_input))
        .border_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .items_center()
        .gap(px(2.0))
        .flex_shrink_0()
        .child(
            div()
                .id((id_prefix, 0usize))
                .h_full()
                .px(px(7.0))
                .rounded(px(R_SM))
                .bg(if !split_diff {
                    rgb(p.bg_elevated)
                } else {
                    rgba(TRANSPARENT)
                })
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(11.0))
                .text_color(rgb(if !split_diff {
                    p.text_pri
                } else {
                    p.text_muted
                }))
                .cursor_default()
                .on_click(on_unified)
                .child(icon(
                    "icons/unified.svg",
                    11.0,
                    if !split_diff {
                        p.text_pri
                    } else {
                        p.text_muted
                    },
                ))
                .child("Unified"),
        )
        .child(
            div()
                .id((id_prefix, 1usize))
                .h_full()
                .px(px(7.0))
                .rounded(px(R_SM))
                .bg(if split_diff {
                    rgb(p.bg_elevated)
                } else {
                    rgba(TRANSPARENT)
                })
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(11.0))
                .text_color(rgb(if split_diff { p.text_pri } else { p.text_muted }))
                .cursor_default()
                .on_click(on_split)
                .child(icon(
                    "icons/split.svg",
                    11.0,
                    if split_diff { p.text_pri } else { p.text_muted },
                ))
                .child("Split"),
        )
}

pub fn render_diff_empty_state(
    icon_path: &'static str,
    title: impl Into<gpui::SharedString>,
    subtitle: impl Into<gpui::SharedString>,
    color: u32,
    p: &Palette,
) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .w_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(SPACE_2))
        .p(px(24.0))
        .child(icon(icon_path, 22.0, color))
        .child(
            div()
                .w_full()
                .min_w_0()
                .max_w(px(360.0))
                .whitespace_normal()
                .text_center()
                .text_size(px(FONT_SM))
                .text_color(rgb(p.text_sec))
                .child(title.into()),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .max_w(px(360.0))
                .whitespace_normal()
                .text_center()
                .text_size(px(FONT_XS))
                .text_color(rgb(p.text_muted))
                .child(subtitle.into()),
        )
        .into_any_element()
}

pub fn render_split_column_header(left_label: &str, right_label: &str, p: &Palette) -> AnyElement {
    div()
        .h(px(22.0))
        .w_full()
        .flex_shrink_0()
        .bg(rgb(p.bg_panel))
        .border_b_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .items_center()
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(p.text_muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(55.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(999.0))
                        .bg(rgb(p.del_fg)),
                )
                .child(left_label.to_string()),
        )
        .child(
            div()
                .w(px(1.0))
                .h_full()
                .flex_shrink_0()
                .bg(rgb(p.border_subtle)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(55.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(999.0))
                        .bg(rgb(p.add_fg)),
                )
                .child(right_label.to_string()),
        )
        .into_any_element()
}

pub fn render_diff_hscroll_bar(
    id_prefix: &'static str,
    hscroll_px: f32,
    word_wrap: bool,
    p: &Palette,
    on_left: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_right: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_reset: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_wrap: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let ratio = (hscroll_px / 1200.0).clamp(0.0, 1.0);
    let left_pct = ratio * 0.80;
    let right_pct = ((1.0 - ratio) * 0.80).max(0.0);
    div()
        .h(px(18.0))
        .w_full()
        .flex_shrink_0()
        .px(px(SPACE_2))
        .bg(rgb(p.bg_panel))
        .border_t_1()
        .border_color(rgb(p.border_subtle))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .text_size(px(10.0))
        .text_color(rgb(p.text_muted))
        .child(if word_wrap {
            div().flex_1().min_w_0().into_any_element()
        } else {
            // Normal thin clickable horizontal scrollbar track + proportional thumb
            div()
                .flex_1()
                .min_w_0()
                .h(px(8.0))
                .rounded(px(999.0))
                .bg(rgb(p.bg_canvas))
                .border_1()
                .border_color(rgb(p.border_subtle))
                .flex()
                .items_center()
                .overflow_hidden()
                .child(
                    div()
                        .id((id_prefix, 0usize))
                        .h_full()
                        .w(gpui::relative(left_pct))
                        .cursor_default()
                        .on_click(on_left),
                )
                .child(
                    div()
                        .id((id_prefix, 2usize))
                        .h(px(6.0))
                        .w(gpui::relative(0.20))
                        .rounded(px(999.0))
                        .bg(rgb(if hscroll_px > 0.0 { p.accent } else { p.border }))
                        .hover(|s| s.bg(rgb(p.accent)))
                        .cursor_default()
                        .on_click(on_reset),
                )
                .child(
                    div()
                        .id((id_prefix, 1usize))
                        .h_full()
                        .w(gpui::relative(right_pct))
                        .cursor_default()
                        .on_click(on_right),
                )
                .into_any_element()
        })
        .child(
            div()
                .id((id_prefix, 3usize))
                .h(px(14.0))
                .px(px(6.0))
                .rounded(px(R_SM))
                .bg(rgb(if word_wrap {
                    p.accent_bg
                } else {
                    p.bg_elevated
                }))
                .border_1()
                .border_color(rgb(if word_wrap { p.accent } else { p.border_subtle }))
                .text_color(rgb(if word_wrap { p.accent } else { p.text_sec }))
                .flex()
                .items_center()
                .flex_shrink_0()
                .cursor_default()
                .on_click(on_wrap)
                .child(if word_wrap { "Wrap: On" } else { "Wrap" }),
        )
        .into_any_element()
}

/// Renders a single diff display row with soft word-wrap enabled (used for diffs ≤ 2,500 rows
/// so huge 50k-line diffs keep fixed-height 120 FPS virtualization).
pub fn render_wrapped_diff_row(
    id_prefix: &'static str,
    ix: usize,
    row: DiffDisplayRow,
    lang: Lang,
    font_size: f32,
    show_ws: bool,
    p: &Palette,
    on_toggle_hunk: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    hunk_actions: Option<HunkActions>,
) -> AnyElement {
    let vis_ws = |s: &str| -> String {
        if show_ws {
            s.replace(' ', "·").replace('\t', "→ ")
        } else {
            s.to_string()
        }
    };
    match row {
        DiffDisplayRow::Unified { line, word_range } => {
            let style = ACTIVE_DIFF_HIGHLIGHT_STYLE.with(|c| c.get());
            let is_chg = matches!(line.kind, DiffLineKind::Add | DiffLineKind::Delete);
            let is_note = line.kind == DiffLineKind::Note;
            let (full_bg, word_bg, fg, pfx_col) = match line.kind {
                DiffLineKind::Add => (p.add_bg, p.add_word_bg, p.text_pri, p.add_fg),
                DiffLineKind::Delete => (p.del_bg, p.del_word_bg, p.text_pri, p.del_fg),
                DiffLineKind::Note => (p.bg_canvas, p.bg_canvas, p.text_muted, p.text_muted),
                _ => (p.bg_canvas, p.bg_canvas, p.text_sec, p.text_muted),
            };
            let line_fs = if is_note { 10.0 } else { font_size };
            let row_bg = if !is_chg {
                rgba((full_bg << 8) | 0xff)
            } else {
                match style {
                    DiffHighlightStyle::WordOnly => rgba((p.bg_canvas << 8) | 0xff),
                    DiffHighlightStyle::SubtleLine => rgba((full_bg << 8) | 0x60),
                    DiffHighlightStyle::FullLine => rgba((full_bg << 8) | 0xff),
                }
            };
            let _ = lang;
            let _ = on_toggle_hunk;
            let _ = hunk_actions;
            let text_vis = vis_ws(&line.text);
            let (visible, truncated) = if text_vis.len() > MAX_RENDER_LINE_CHARS {
                let mut cut = MAX_RENDER_LINE_CHARS;
                while cut > 0 && !text_vis.is_char_boundary(cut) {
                    cut -= 1;
                }
                (&text_vis[..cut], text_vis.len() - cut)
            } else {
                (text_vis.as_str(), 0)
            };
            let text_el = if is_chg && style == DiffHighlightStyle::WordOnly {
                if let Some((ws, we)) =
                    word_range.filter(|_| !show_ws && !is_note && truncated == 0)
                {
                    let ws = ws.min(visible.len());
                    let we = we.min(visible.len()).max(ws);
                    let mut s_idx = ws;
                    while s_idx > 0 && !visible.is_char_boundary(s_idx) {
                        s_idx -= 1;
                    }
                    let mut e_idx = we;
                    while e_idx < visible.len() && !visible.is_char_boundary(e_idx) {
                        e_idx += 1;
                    }
                    let hl = if s_idx < e_idx {
                        vec![(
                            s_idx..e_idx,
                            HighlightStyle {
                                background_color: Some(rgb(word_bg).into()),
                                ..Default::default()
                            },
                        )]
                    } else {
                        Vec::new()
                    };
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(fg))
                        .child(StyledText::new(visible.to_string()).with_highlights(hl))
                        .into_any_element()
                } else {
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(fg))
                        .bg(rgb(word_bg))
                        .rounded(px(2.0))
                        .child(if truncated > 0 {
                            format!("{visible} … ({truncated} more bytes)")
                        } else {
                            visible.to_string()
                        })
                        .into_any_element()
                }
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(rgb(fg))
                    .child(if truncated > 0 {
                        format!("{visible} … ({truncated} more bytes)")
                    } else {
                        visible.to_string()
                    })
                    .into_any_element()
            };
            div()
                .id((id_prefix, ix))
                .w_full()
                .pr(px(SPACE_2))
                .py(px(2.0))
                .bg(row_bg)
                .font_family("Cascadia Mono")
                .flex()
                .items_start()
                .gap(px(8.0))
                .text_size(px(line_fs))
                .child(
                    div()
                        .w(px(3.0))
                        .h_full()
                        .min_h(px(diff_row_height(font_size)))
                        .flex_shrink_0()
                        .bg(if is_chg {
                            rgba((pfx_col << 8) | 0xff)
                        } else {
                            rgba(TRANSPARENT)
                        }),
                )
                .child(
                    div()
                        .w(px(38.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(if !is_note && line.old_line > 0 {
                            format!("{}", line.old_line)
                        } else {
                            String::new()
                        }),
                )
                .child(
                    div()
                        .w(px(38.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_end()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(if !is_note && line.new_line > 0 {
                            format!("{}", line.new_line)
                        } else {
                            String::new()
                        }),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .flex_shrink_0()
                        .text_color(rgb(pfx_col))
                        .child(line.kind.prefix()),
                )
                .child(text_el)
                .into_any_element()
        }
        DiffDisplayRow::Split { left, right } => {
            let _ = on_toggle_hunk;
            let _ = hunk_actions;
            let style = ACTIVE_DIFF_HIGHLIGHT_STYLE.with(|c| c.get());
            let filler_bg = rgba(p.diff_filler_bg);
            let render_half = |cell: Option<(DiffLine, Option<(usize, usize)>)>,
                               is_right: bool|
             -> AnyElement {
                match cell {
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .bg(rgb(p.bg_panel))
                        .child(div().size_full().bg(filler_bg))
                        .into_any_element(),
                    Some((line, wr)) => {
                        let is_chg = matches!(line.kind, DiffLineKind::Add | DiffLineKind::Delete);
                        let is_note = line.kind == DiffLineKind::Note;
                        let (full_bg, word_bg, fg, bar_c) = match line.kind {
                            DiffLineKind::Add => (p.add_bg, p.add_word_bg, p.text_pri, p.add_fg),
                            DiffLineKind::Delete => (p.del_bg, p.del_word_bg, p.text_pri, p.del_fg),
                            DiffLineKind::Note => {
                                (p.bg_canvas, p.bg_canvas, p.text_muted, p.text_muted)
                            }
                            _ => (p.bg_canvas, p.bg_canvas, p.text_sec, p.text_muted),
                        };
                        let row_bg = if !is_chg {
                            rgba((full_bg << 8) | 0xff)
                        } else {
                            match style {
                                DiffHighlightStyle::WordOnly => rgba((p.bg_canvas << 8) | 0xff),
                                DiffHighlightStyle::SubtleLine => rgba((full_bg << 8) | 0x60),
                                DiffHighlightStyle::FullLine => rgba((full_bg << 8) | 0xff),
                            }
                        };
                        let lno = if is_note {
                            0
                        } else if is_right {
                            line.new_line
                        } else {
                            line.old_line
                        };
                        let marker = if is_chg {
                            line.kind.prefix()
                        } else if is_note {
                            "\\"
                        } else {
                            " "
                        };
                        let text_vis = vis_ws(&line.text);
                        let (visible, truncated) = if text_vis.len() > MAX_RENDER_LINE_CHARS {
                            let mut cut = MAX_RENDER_LINE_CHARS;
                            while cut > 0 && !text_vis.is_char_boundary(cut) {
                                cut -= 1;
                            }
                            (&text_vis[..cut], text_vis.len() - cut)
                        } else {
                            (text_vis.as_str(), 0)
                        };
                        let text_el = if is_chg && style == DiffHighlightStyle::WordOnly {
                            if let Some((ws, we)) =
                                wr.filter(|_| !show_ws && !is_note && truncated == 0)
                            {
                                let ws = ws.min(visible.len());
                                let we = we.min(visible.len()).max(ws);
                                let mut s_idx = ws;
                                while s_idx > 0 && !visible.is_char_boundary(s_idx) {
                                    s_idx -= 1;
                                }
                                let mut e_idx = we;
                                while e_idx < visible.len() && !visible.is_char_boundary(e_idx) {
                                    e_idx += 1;
                                }
                                let hl = if s_idx < e_idx {
                                    vec![(
                                        s_idx..e_idx,
                                        HighlightStyle {
                                            background_color: Some(rgb(word_bg).into()),
                                            ..Default::default()
                                        },
                                    )]
                                } else {
                                    Vec::new()
                                };
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(rgb(fg))
                                    .child(StyledText::new(visible.to_string()).with_highlights(hl))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(rgb(fg))
                                    .child(if truncated > 0 {
                                        format!("{visible} … ({truncated} more bytes)")
                                    } else {
                                        visible.to_string()
                                    })
                                    .bg(rgb(word_bg))
                                    .rounded(px(2.0))
                                    .into_any_element()
                            }
                        } else {
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(rgb(fg))
                                .child(if truncated > 0 {
                                    format!("{visible} … ({truncated} more bytes)")
                                } else {
                                    visible.to_string()
                                })
                                .into_any_element()
                        };
                        div()
                            .flex_1()
                            .min_w_0()
                            .pr(px(6.0))
                            .py(px(2.0))
                            .bg(row_bg)
                            .font_family("Cascadia Mono")
                            .flex()
                            .items_start()
                            .gap(px(6.0))
                            .text_size(px(font_size))
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h_full()
                                    .min_h(px(diff_row_height(font_size)))
                                    .flex_shrink_0()
                                    .bg(if is_chg {
                                        rgba((bar_c << 8) | 0xff)
                                    } else {
                                        rgba(TRANSPARENT)
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(34.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child(if lno > 0 {
                                        format!("{lno}")
                                    } else {
                                        String::new()
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(12.0))
                                    .flex_shrink_0()
                                    .text_color(rgb(bar_c))
                                    .child(marker),
                            )
                            .child(text_el)
                            .into_any_element()
                    }
                }
            };
            let _ = lang;
            div()
                .id((id_prefix, ix))
                .w_full()
                .flex()
                .items_stretch()
                .child(render_half(left, false))
                .child(div().w(px(1.0)).flex_shrink_0().bg(rgb(p.border_subtle)))
                .child(render_half(right, true))
                .into_any_element()
        }
        other => render_diff_row_element_ws(
            id_prefix,
            ix,
            other,
            lang,
            font_size,
            show_ws,
            p,
            on_toggle_hunk,
            hunk_actions,
        ),
    }
}

/// Compact right-edge diff minimap rail painting green (add), red (delete), and blue (hunk) ticks.
/// Samples down to at most 160 ticks so even 50k-line diffs paint in < 0.1 ms.
pub fn render_diff_scroll_markers(
    rows: &[DiffDisplayRow],
    p: &Palette,
    on_jump: impl Fn(&usize, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let total = rows.len();
    if total == 0 {
        return div().w(px(0.0)).into_any_element();
    }
    let slots = total.min(120);
    let mut flags = vec![0u8; slots];
    // PERF-08: stride-sample huge diffs (> 2,000 rows) to avoid scanning 50k rows per frame.
    let step = if total > 2_000 {
        (total / 1_000).max(1)
    } else {
        1
    };
    let mut i = 0;
    while i < total {
        let bucket = (i * slots) / total;
        match &rows[i] {
            DiffDisplayRow::HunkHeader { .. } => flags[bucket] |= 4,
            DiffDisplayRow::Unified { line, .. } => match line.kind {
                DiffLineKind::Add => flags[bucket] |= 1,
                DiffLineKind::Delete => flags[bucket] |= 2,
                _ => {}
            },
            DiffDisplayRow::Split { left, right } => {
                if left
                    .as_ref()
                    .is_some_and(|(l, _)| l.kind == DiffLineKind::Delete)
                {
                    flags[bucket] |= 2;
                }
                if right
                    .as_ref()
                    .is_some_and(|(r, _)| r.kind == DiffLineKind::Add)
                {
                    flags[bucket] |= 1;
                }
            }
        }
        i += step;
    }
    let add_col = p.add_fg;
    let del_col = p.del_fg;
    let hunk_col = p.accent;
    let border_col = p.border_subtle;
    let bg_col = p.bg_panel;
    let on_jump = std::rc::Rc::new(on_jump);

    div()
        .w(px(10.0))
        .h_full()
        .flex_shrink_0()
        .bg(rgb(bg_col))
        .border_l_1()
        .border_color(rgb(border_col))
        .flex()
        .flex_col()
        .children(flags.into_iter().enumerate().map(move |(bi, f)| {
            let target_ix = (bi * total) / slots;
            let on_jump = std::rc::Rc::clone(&on_jump);
            let color = if f & 3 == 3 {
                Some(hunk_col)
            } else if f & 1 != 0 {
                Some(add_col)
            } else if f & 2 != 0 {
                Some(del_col)
            } else if f & 4 != 0 {
                Some(border_col)
            } else {
                None
            };
            div()
                .id(("dsm", bi))
                .flex_1()
                .w_full()
                .min_h(px(1.0))
                .when_some(color, |d, c| d.bg(rgb(c)))
                .cursor_default()
                .on_click(move |_, w, cx| on_jump(&target_ix, w, cx))
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxide_core::git_ops::parse_unified_diff;

    fn split_rows_from_git_diff(raw: &str) -> Vec<DiffDisplayRow> {
        let diff = parse_unified_diff("sample.rs", raw, "git-cli", 0.1);
        build_diff_rows(&diff, true, &HashSet::new())
    }

    fn only_split_pairs(
        rows: &[DiffDisplayRow],
    ) -> Vec<(
        &Option<(DiffLine, Option<(usize, usize)>)>,
        &Option<(DiffLine, Option<(usize, usize)>)>,
    )> {
        rows.iter()
            .filter_map(|r| match r {
                DiffDisplayRow::Split { left, right } => Some((left, right)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn split_only_additions_leave_left_empty() {
        let raw = "\
diff --git a/sample.rs b/sample.rs
@@ -1,2 +1,4 @@
 fn main() {
+    let a = 1;
+    let b = 2;
 }";
        let rows = split_rows_from_git_diff(raw);
        let pairs = only_split_pairs(&rows);
        assert_eq!(pairs.len(), 4);
        // Context lines appear on both sides with matching line numbers.
        assert_eq!(pairs[0].0.as_ref().unwrap().0.kind, DiffLineKind::Context);
        assert_eq!(pairs[0].1.as_ref().unwrap().0.kind, DiffLineKind::Context);
        // Added lines must ONLY appear on the right with None filler on the left!
        for idx in [1, 2] {
            assert!(
                pairs[idx].0.is_none(),
                "left must be empty filler for added row {idx}"
            );
            let (rl, wr) = pairs[idx].1.as_ref().unwrap();
            assert_eq!(rl.kind, DiffLineKind::Add);
            assert!(wr.is_none());
            assert_eq!(rl.new_line, (idx + 1) as u32);
        }
        assert_eq!(pairs[3].0.as_ref().unwrap().0.kind, DiffLineKind::Context);
    }

    #[test]
    fn split_only_deletions_leave_right_empty() {
        let raw = "\
diff --git a/sample.rs b/sample.rs
@@ -1,4 +1,2 @@
 fn main() {
-    let a = 1;
-    let b = 2;
 }";
        let rows = split_rows_from_git_diff(raw);
        let pairs = only_split_pairs(&rows);
        assert_eq!(pairs.len(), 4);
        for idx in [1, 2] {
            let (ll, wr) = pairs[idx].0.as_ref().unwrap();
            assert_eq!(ll.kind, DiffLineKind::Delete);
            assert!(wr.is_none());
            assert_eq!(ll.old_line, (idx + 1) as u32);
            assert!(
                pairs[idx].1.is_none(),
                "right must be empty filler for deleted row {idx}"
            );
        }
    }

    #[test]
    fn split_modified_lines_pair_with_word_highlight() {
        let raw = "\
diff --git a/sample.rs b/sample.rs
@@ -1,1 +1,1 @@
-let answer = 41;
+let answer = 42;";
        let rows = split_rows_from_git_diff(raw);
        let pairs = only_split_pairs(&rows);
        assert_eq!(pairs.len(), 1);
        let (ll, lw) = pairs[0].0.as_ref().unwrap();
        let (rl, rw) = pairs[0].1.as_ref().unwrap();
        assert_eq!(ll.kind, DiffLineKind::Delete);
        assert_eq!(rl.kind, DiffLineKind::Add);
        let (ls, le) = lw.expect("left word diff range expected");
        let (rs, re) = rw.expect("right word diff range expected");
        assert_eq!(&ll.text[ls..le], "1");
        assert_eq!(&rl.text[rs..re], "2");
        assert_eq!(ll.text, "let answer = 41;");
        assert_eq!(rl.text, "let answer = 42;");
    }

    #[test]
    fn split_unequal_blocks_pair_then_fill_shorter_side() {
        // 3 deletes, 1 add
        let raw_del = "\
diff --git a/sample.rs b/sample.rs
@@ -1,3 +1,1 @@
-let old_val = 10;
-let removed_b = 2;
-let removed_c = 3;
+let old_val = 99;";
        let rows_del = split_rows_from_git_diff(raw_del);
        let pairs_del = only_split_pairs(&rows_del);
        assert_eq!(pairs_del.len(), 3);
        assert!(pairs_del[0].0.is_some() && pairs_del[0].1.is_some());
        assert!(pairs_del[0].0.as_ref().unwrap().1.is_some());
        assert!(pairs_del[1].0.is_some() && pairs_del[1].1.is_none());
        assert!(pairs_del[2].0.is_some() && pairs_del[2].1.is_none());

        // 1 delete, 3 adds
        let raw_add = "\
diff --git a/sample.rs b/sample.rs
@@ -1,1 +1,3 @@
-let x = 1;
+let x = 2;
+let y = 3;
+let z = 4;";
        let rows_add = split_rows_from_git_diff(raw_add);
        let pairs_add = only_split_pairs(&rows_add);
        assert_eq!(pairs_add.len(), 3);
        assert!(pairs_add[0].0.is_some() && pairs_add[0].1.is_some());
        assert!(pairs_add[1].0.is_none() && pairs_add[1].1.is_some());
        assert!(pairs_add[2].0.is_none() && pairs_add[2].1.is_some());
    }

    #[test]
    fn split_no_trailing_newline_stays_on_matching_side() {
        // Case A: old line had no newline, new line added newline
        let raw_old = "\
diff --git a/sample.rs b/sample.rs
@@ -1,1 +1,1 @@
-hello world
\\ No newline at end of file
+hello oxide";
        let rows_old = split_rows_from_git_diff(raw_old);
        let pairs_old = only_split_pairs(&rows_old);
        assert_eq!(pairs_old.len(), 2);
        // Line 0 pairs delete & add side by side with word diff
        assert!(pairs_old[0].0.is_some() && pairs_old[0].1.is_some());
        // Line 1 puts the no-newline note ONLY on the left!
        assert_eq!(pairs_old[1].0.as_ref().unwrap().0.kind, DiffLineKind::Note);
        assert!(pairs_old[1].1.is_none());

        // Case B: only an added line without trailing newline -> note ONLY on right!
        let raw_new = "\
diff --git a/sample.rs b/sample.rs
@@ -1,1 +1,2 @@
 a
+b
\\ No newline at end of file";
        let rows_new = split_rows_from_git_diff(raw_new);
        let pairs_new = only_split_pairs(&rows_new);
        assert_eq!(pairs_new.len(), 3);
        assert!(pairs_new[1].0.is_none());
        assert_eq!(pairs_new[1].1.as_ref().unwrap().0.kind, DiffLineKind::Add);
        assert!(pairs_new[2].0.is_none());
        assert_eq!(pairs_new[2].1.as_ref().unwrap().0.kind, DiffLineKind::Note);
    }

    #[test]
    fn split_and_unified_preserve_exact_add_del_counts() {
        let raw = "\
diff --git a/sample.rs b/sample.rs
@@ -1,5 +1,6 @@
 ctx1
-old1
-old2
+new1
 ctx2
+only_add1
+only_add2
 ctx3";
        let diff = parse_unified_diff("sample.rs", raw, "git-cli", 0.1);
        let unified = build_diff_rows(&diff, false, &HashSet::new());
        let split = build_diff_rows(&diff, true, &HashSet::new());
        let u_add = unified.iter().filter(|r| matches!(r, DiffDisplayRow::Unified { line, .. } if line.kind == DiffLineKind::Add)).count();
        let u_del = unified.iter().filter(|r| matches!(r, DiffDisplayRow::Unified { line, .. } if line.kind == DiffLineKind::Delete)).count();
        let s_add = split.iter().filter(|r| matches!(r, DiffDisplayRow::Split { right: Some((l, _)), .. } if l.kind == DiffLineKind::Add)).count();
        let s_del = split.iter().filter(|r| matches!(r, DiffDisplayRow::Split { left: Some((l, _)), .. } if l.kind == DiffLineKind::Delete)).count();
        assert_eq!(u_add, 3);
        assert_eq!(s_add, 3);
        assert_eq!(u_del, 2);
        assert_eq!(s_del, 2);
    }
}
