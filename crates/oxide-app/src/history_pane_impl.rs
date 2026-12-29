// History view, commit details pane, and commit diff pane (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    fn render_history_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let count = self.filtered_commit_indices.len();
        let total = self.commits.len();
        let has_filter = !self.last_history_filter.trim().is_empty();
        let list_status = if self.history_loading {
            format!("Loading commits… ({total})")
        } else if has_filter {
            format!(
                "{count} of {total} {}",
                if total == 1 { "commit" } else { "commits" }
            )
        } else {
            format!("{total} {}", if total == 1 { "commit" } else { "commits" })
        };

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                // LEFT: Resizable commit list
                div()
                    .w(px(self.sidebar_width))
                    .flex_shrink_0()
                    .bg(rgb(p.bg_panel))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(self.render_sidebar_tabs(cx))
                    .child(
                        div()
                            .p(px(SPACE_2))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .gap(px(SPACE_1))
                            .child(self.history_filter_input.clone())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .px(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(FONT_XS))
                                                            .text_color(rgb(if self.history_loading { p.accent } else { p.text_muted }))
                                                            .child(list_status),
                                                    )
                                                    .when(self.history_loading, |d| {
                                                        d.child(
                                                            div()
                                                                .id("hist_cancel_btn")
                                                                .px(px(5.0))
                                                                .py(px(1.0))
                                                                .rounded(px(R_SM))
                                                                .bg(rgb(p.del_bg))
                                                                .border_1()
                                                                .border_color(rgb(p.del_fg))
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.del_fg))
                                                                .cursor_default()
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.history_cancel.store(true, Ordering::Relaxed);
                                                                    this.history_loading = false;
                                                                    cx.notify();
                                                                }))
                                                                .child("Cancel"),
                                                        )
                                                    }),
                                            )
                                            .when(self.config.ai.is_enabled(), |d| {
                                                d.child(
                                                    div()
                                                        .id("hist_ai_filter")
                                                        .px(px(6.0))
                                                        .py(px(1.5))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.accent_bg))
                                                        .border_1()
                                                        .border_color(rgb(p.accent))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(3.0))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(p.accent))
                                                        .cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.do_ai_history_filter(cx);
                                                        }))
                                                        .child(icon("icons/sparkles.svg", 9.5, p.accent))
                                                        .child(if self.ai_busy { "…" } else { "Ask AI" }),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .flex_wrap()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .id("hist_all_toggle")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.history_all_branches { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.history_all_branches { p.accent } else { p.border_subtle }))
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(if self.history_all_branches { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.toggle_history_all_branches();
                                                        cx.notify();
                                                    }))
                                                    .child(if self.history_all_branches { "All branches" } else { "Current" }),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_cmp_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .border_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(p.text_sec))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_default_compare();
                                                        cx.notify();
                                                    }))
                                                    .child("Compare"),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_reb_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .border_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(p.text_sec))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.open_interactive_rebase_modal(5);
                                                        cx.notify();
                                                    }))
                                                    .child("Rebase"),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_head_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .border_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(p.text_sec))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let head = this.status.head_oid.clone();
                                                        if !head.is_empty() {
                                                            this.jump_to_commit(&head, cx);
                                                        } else {
                                                            this.history_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("HEAD"),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_pickaxe_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .border_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.accent_bg)).border_color(rgb(p.accent)))
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(p.accent))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run_history_pickaxe();
                                                        cx.notify();
                                                    }))
                                                    .child("-S"),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_age_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.history_max_age_days.is_some() { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.history_max_age_days.is_some() { p.accent } else { p.border_subtle }))
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(if self.history_max_age_days.is_some() { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.history_max_age_days = match this.history_max_age_days {
                                                            None => Some(7),
                                                            Some(7) => Some(30),
                                                            Some(30) => Some(90),
                                                            _ => None,
                                                        };
                                                        this.apply_history_filter();
                                                        cx.notify();
                                                    }))
                                                    .child(match self.history_max_age_days {
                                                        Some(7) => "7d",
                                                        Some(30) => "30d",
                                                        Some(90) => "90d",
                                                        _ => "All",
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_mine_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.history_mine_only { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.history_mine_only { p.accent } else { p.border_subtle }))
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(if self.history_mine_only { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.history_mine_only = !this.history_mine_only;
                                                        this.apply_history_filter();
                                                        cx.notify();
                                                    }))
                                                    .child("Mine"),
                                            )
                                            .child(
                                                div()
                                                    .id("hist_path_btn")
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .border_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(p.text_sec))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run_history_path_filter();
                                                        cx.notify();
                                                    }))
                                                    .child("Path"),
                                            )
                                            .when(!self.selected_history_shas.is_empty(), |d| {
                                                // PERF-07: defer commit scan from every frame to click handlers only.
                                                let sel_cnt = self.selected_history_shas.len();
                                                d.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .child(pill_badge(format!("{sel_cnt} sel"), p.accent, p.accent_bg))
                                                        .child(
                                                            div()
                                                                .id("hist_sel_copy")
                                                                .px(px(5.0))
                                                                .py(px(1.0))
                                                                .rounded(px(R_SM))
                                                                .bg(rgb(p.bg_elevated))
                                                                .border_1()
                                                                .border_color(rgb(p.border_subtle))
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.text_sec))
                                                                .cursor_default()
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    let sel_ordered: Vec<(String, String)> = this.commits.iter()
                                                                        .filter(|c| this.selected_history_shas.contains(&c.hash))
                                                                        .map(|c| (c.short_hash.clone(), c.subject.clone()))
                                                                        .collect();
                                                                    let txt = oxide_core::service::format_commit_range_summary(&sel_ordered);
                                                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(txt));
                                                                    this.set_toast(format!("Copied {sel_cnt} selected commit(s)"), false);
                                                                    cx.notify();
                                                                }))
                                                                .child("Copy"),
                                                        )
                                                        .when(sel_cnt >= 2, |d2| {
                                                            d2.child(
                                                                div()
                                                                    .id("hist_sel_cmp")
                                                                    .px(px(5.0))
                                                                    .py(px(1.0))
                                                                    .rounded(px(R_SM))
                                                                    .bg(rgb(p.bg_elevated))
                                                                    .border_1()
                                                                    .border_color(rgb(p.border_subtle))
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(p.accent))
                                                                    .cursor_default()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        let sel_ordered: Vec<String> = this.commits.iter()
                                                                            .filter(|c| this.selected_history_shas.contains(&c.hash))
                                                                            .map(|c| c.short_hash.clone())
                                                                            .collect();
                                                                        if sel_ordered.len() >= 2 {
                                                                            let base = sel_ordered.last().unwrap().clone();
                                                                            let head = sel_ordered.first().unwrap().clone();
                                                                            this.open_branch_diff_modal(base, head);
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .child("Cmp"),
                                                            )
                                                        })
                                                        .when(sel_cnt >= 2, |d2| {
                                                            let n_sq = sel_cnt.clamp(2, 50);
                                                            d2.child(
                                                                div()
                                                                    .id("hist_sel_sq")
                                                                    .px(px(5.0))
                                                                    .py(px(1.0))
                                                                    .rounded(px(R_SM))
                                                                    .bg(rgb(p.bg_elevated))
                                                                    .border_1()
                                                                    .border_color(rgb(p.border_subtle))
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(p.mod_fg))
                                                                    .cursor_default()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.modal = Some(Modal::SquashLastN { n: n_sq });
                                                                        cx.notify();
                                                                    }))
                                                                    .child("Squash"),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .id("hist_sel_clr")
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.text_muted))
                                                                .cursor_default()
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.selected_history_shas.clear();
                                                                    cx.notify();
                                                                }))
                                                                .child("×"),
                                                        ),
                                                )
                                            })
                                            .when(!self.filtered_commit_indices.is_empty(), |d| {
                                                let top5: Vec<(String, String)> = self.filtered_commit_indices.iter().take(5)
                                                    .map(|&ci| (self.commits[ci].short_hash.clone(), self.commits[ci].subject.clone()))
                                                    .collect();
                                                d.child(
                                                    div()
                                                        .id("hist_copy_range_btn")
                                                        .px(px(5.0))
                                                        .py(px(1.0))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.bg_elevated))
                                                        .border_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(p.text_sec))
                                                        .cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            let txt = oxide_core::service::format_commit_range_summary(&top5);
                                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(txt));
                                                            this.set_toast("Copied commit range summary", false);
                                                            cx.notify();
                                                        }))
                                                        .child("Range"),
                                                )
                                            })
                                            .when(has_filter || self.history_mine_only || self.history_max_age_days.is_some(), |d| {
                                                d.child(
                                                    div()
                                                        .id("hist_clear_filter")
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.accent))
                                                        .cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.last_history_filter.clear();
                                                            this.history_mine_only = false;
                                                            this.history_max_age_days = None;
                                                            this.history_filter_input.update(cx, |i, cx| i.clear(cx));
                                                            this.apply_history_filter();
                                                            cx.notify();
                                                        }))
                                                        .child("Clear"),
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .child(div().flex_1().min_h_0().child(if let Some(ref err) = self.history_error {
                        render_diff_empty_state(
                            "icons/alert.svg",
                            "Failed to load history",
                            err.clone(),
                            p.del_fg,
                            &p,
                        )
                    } else if self.history_loading && total == 0 {
                        render_diff_empty_state(
                            "icons/clock.svg",
                            "Loading commit history…",
                            "Streaming commits via gix rev_walk",
                            p.accent,
                            &p,
                        )
                    } else if count == 0 {
                        render_diff_empty_state(
                            "icons/history.svg",
                            if has_filter { "No matching commits" } else { "No commits yet" },
                            if has_filter {
                                "Try searching by message, author, branch, or hash."
                            } else {
                                "Create your first commit from the Changes tab."
                            },
                            p.text_muted,
                            &p,
                        )
                    } else {
                        uniform_list(
                            "history_list",
                            count,
                            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                                let p = this.palette;
                                let filtering = !this.last_history_filter.trim().is_empty();
                                let global_lanes = if filtering { 1 } else { this.graph_max_lanes };
                                range
                                    .map(|ix| {
                                        let ci = this.filtered_commit_indices[ix];
                                        let c = this.commits[ci].clone();
                                        let grow = if filtering {
                                            None
                                        } else {
                                            this.graph_rows.get(ci).cloned()
                                        };
                                        let gw = gutter_width(grow.as_ref(), global_lanes);
                                        let is_sel = this.selected_commit_hash.as_deref() == Some(c.hash.as_str());
                                        let is_multi = this.selected_history_shas.contains(&c.hash);
                                        let sha_tog = c.hash.clone();
                                        let (av_init, av_bg) = avatar_colors(&c.author, &p);
                                        let c_sel = c.clone();
                                        let c_ctx = c.clone();
                                        let shown_badges: Vec<_> = c.refs_list.iter().take(2).cloned().collect();
                                        let extra_badges = c.refs_list.len().saturating_sub(2);
                                        div()
                                            .id(("hrow", ix))
                                            .h(px(54.0))
                                            .w_full()
                                            .overflow_hidden()
                                            .pr(px(SPACE_2))
                                            .bg(rgb(if is_sel { p.bg_selected } else { p.bg_panel }))
                                            .hover(|s| s.bg(rgb(if is_sel { p.bg_selected } else { p.bg_hover })))
                                            .border_b_1()
                                            .border_color(rgb(p.border_subtle))
                                            .flex()
                                            .items_center()
                                            .cursor_default()
                                            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                                this.commit_ctx_menu = None;
                                                if ev.click_count() >= 2 {
                                                    this.commit_pane_max = CommitPaneMax::None;
                                                }
                                                this.select_commit(c_sel.clone());
                                                cx.notify();
                                            }))
                                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                if this.popover != ActivePopover::None || this.modal.is_some() || this.ctx_menu.is_some() {
                                                    return;
                                                }
                                                cx.stop_propagation();
                                                this.selected_commit_hash = Some(c_ctx.hash.clone());
                                                this.commit_ctx_menu = Some((c_ctx.clone(), ev.position, true));
                                                cx.notify();
                                            }))
                                            // MULTI-SELECT CHECKBOX
                                            .child(
                                                div()
                                                    .id(("hchk", ix))
                                                    .pl(px(6.0))
                                                    .pr(px(2.0))
                                                    .h_full()
                                                    .flex()
                                                    .items_center()
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        if !this.selected_history_shas.remove(&sha_tog) {
                                                            this.selected_history_shas.insert(sha_tog.clone());
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .w(px(12.0))
                                                            .h(px(12.0))
                                                            .rounded(px(3.0))
                                                            .bg(rgb(if is_multi { p.accent } else { p.bg_canvas }))
                                                            .border_1()
                                                            .border_color(rgb(if is_multi { p.accent } else { p.border }))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .when(is_multi, |d| d.child(icon("icons/check.svg", 8.0, p.text_on_accent))),
                                                    ),
                                            )
                                            // GRAPH LANE GUTTER (smooth vector canvas)
                                            .child(render_graph_gutter(grow, gw, p))
                                            // TWO-LINE COMMIT CONTENT (strict fixed height even with badges)
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .h_full()
                                                    .pl(px(4.0))
                                                    .overflow_hidden()
                                                    .flex()
                                                    .flex_col()
                                                    .justify_center()
                                                    .gap(px(4.0))
                                                    // LINE 1: Fixed-height ref badges + Title (ellipsis truncated)
                                                    .child(
                                                        div()
                                                            .h(px(18.0))
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .min_w_0()
                                                            .overflow_hidden()
                                                            .children(shown_badges.into_iter().map(|b| {
                                                                let (fg, bg) = ref_badge_colors(b.kind, &p);
                                                                let is_tag = b.kind == RefBadgeKind::Tag;
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .h(px(16.0))
                                                                    .max_w(px(108.0))
                                                                    .overflow_hidden()
                                                                    .px(px(5.0))
                                                                    .rounded(px(R_SM))
                                                                    .bg(rgb(bg))
                                                                    .border_1()
                                                                    .border_color(rgba((fg << 8) | 0x45))
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(3.0))
                                                                    .text_size(px(9.5))
                                                                    .font_weight(FontWeight::SEMIBOLD)
                                                                    .text_color(rgb(fg))
                                                                    .whitespace_nowrap()
                                                                    .when(is_tag, |d| d.child(icon("icons/tag.svg", 9.0, fg)))
                                                                    .child(
                                                                        div()
                                                                            .overflow_hidden()
                                                                            .whitespace_nowrap()
                                                                            .text_ellipsis()
                                                                            .child(render_ref_badge_label(&b)),
                                                                    )
                                                            }))
                                                            .when(extra_badges > 0, |d| {
                                                                d.child(
                                                                    div()
                                                                        .flex_shrink_0()
                                                                        .text_size(px(9.5))
                                                                        .text_color(rgb(p.text_muted))
                                                                        .child(format!("+{extra_badges}")),
                                                                )
                                                            })
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .overflow_hidden()
                                                                    .whitespace_nowrap()
                                                                    .text_ellipsis()
                                                                    .text_size(px(FONT_SM))
                                                                    .font_weight(if is_sel { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                                    .text_color(rgb(p.text_pri))
                                                                    .child(c.subject),
                                                            ),
                                                    )
                                                    // LINE 2: Avatar + Author (truncates) | FIXED relative date | FIXED short hash
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .min_w_0()
                                                            .text_size(px(FONT_XS))
                                                            .child(
                                                                div()
                                                                    .w(px(16.0))
                                                                    .h(px(16.0))
                                                                    .rounded(px(999.0))
                                                                    .bg(rgb(av_bg))
                                                                    .flex_shrink_0()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_size(px(8.5))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(p.text_on_accent))
                                                                    .child(av_init),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .overflow_hidden()
                                                                    .whitespace_nowrap()
                                                                    .text_ellipsis()
                                                                    .text_color(rgb(p.text_sec))
                                                                    .child(c.author),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(56.0))
                                                                    .flex_shrink_0()
                                                                    .flex()
                                                                    .justify_end()
                                                                    .whitespace_nowrap()
                                                                    .text_color(rgb(p.text_muted))
                                                                    .child(c.relative_time),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(56.0))
                                                                    .flex_shrink_0()
                                                                    .flex()
                                                                    .justify_end()
                                                                    .whitespace_nowrap()
                                                                    .font_family("Cascadia Mono")
                                                                    .text_color(rgb(p.accent))
                                                                    .child(c.short_hash),
                                                            ),
                                                    ),
                                            )
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.history_scroll)
                        .size_full()
                        .into_any_element()
                    })),
            )
            // RESIZABLE 5px VERTICAL SPLITTER (matches Changes tab!)
            .child(
                div()
                    .id("history_sidebar_splitter")
                    .w(px(5.0))
                    .flex_shrink_0()
                    .bg(rgb(if self.resizing_sidebar { p.accent } else { p.border_subtle }))
                    .hover(|s| s.bg(rgb(p.accent)))
                    .cursor_col_resize()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.resizing_sidebar = true;
                        cx.notify();
                    })),
            )
            // RIGHT: Commit Details Pane
            .child(self.render_commit_details_pane(cx))
    }

    fn render_commit_details_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;

        let body = if self.commit_detail_loading {
            render_diff_empty_state(
                "icons/clock.svg",
                "Loading commit details…",
                "Reading metadata and changed files",
                p.accent,
                &p,
            )
        } else if let Some(ref err) = self.commit_detail_error {
            render_diff_empty_state(
                "icons/alert.svg",
                "Could not load commit",
                err.clone(),
                p.del_fg,
                &p,
            )
        } else if let Some(det) = self.selected_commit_detail.as_ref() {
            let (av_init, av_bg) = avatar_colors(&det.author, &p);
            let full_hash_copy = det.hash.clone();
            let short_copy = det.short_hash.clone();
            let body_lines: Vec<&str> = if det.body.is_empty() {
                Vec::new()
            } else {
                det.body.lines().collect()
            };
            let is_long_body = body_lines.len() > 4 || det.body.len() > 300;
            let displayed_body = if is_long_body && !self.commit_body_expanded {
                body_lines
                    .iter()
                    .take(4)
                    .copied()
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                det.body.clone()
            };
            let extra_lines = body_lines.len().saturating_sub(4);
            let parents = det.parents.clone();
            let file_count = det.files.len();
            let file_items_count = self.commit_file_items.len();
            let commit_hash_for_actions = det.hash.clone();
            let commit_short_for_actions = det.short_hash.clone();
            let commit_subj_for_actions = det.subject.clone();

            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                // 1. HEADER: Title, Author w/ avatar, Full date (relative on hover), Copy hash, Parents
                .child(
                    div()
                        .px(px(16.0))
                        .py(px(10.0))
                        .bg(rgb(p.bg_panel))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        // Title + Copy hash button + More menu shortcut
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(px(SPACE_3))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(FONT_LG))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_pri))
                                        .child(det.subject.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .id("cdet_copy_hash")
                                                .h(px(24.0))
                                                .px(px(8.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_elevated))
                                                .border_1()
                                                .border_color(rgb(p.border))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(full_hash_copy.clone()));
                                                    this.set_toast(format!("Copied {short_copy}"), false);
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .font_family("Cascadia Mono")
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.accent))
                                                        .child(det.short_hash.clone()),
                                                )
                                                .child(icon("icons/copy.svg", 11.0, p.text_muted)),
                                        )
                                        .when(matches!(det.sig_status.as_str(), "G" | "U" | "X" | "Y" | "B"), |d| {
                                            let (lbl, fg, bg) = if det.sig_status == "G" {
                                                ("Verified", p.add_fg, p.add_bg)
                                            } else if det.sig_status == "B" {
                                                ("Bad Sig", p.del_fg, p.del_bg)
                                            } else {
                                                ("Signed", p.mod_fg, p.mod_bg)
                                            };
                                            let vh = det.hash.clone();
                                            d.child(
                                                div().id("cd_verify_sig").cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(repo) = this.repo_path.clone() {
                                                            let h = vh.clone();
                                                            this.run_write_action(WriteAction::OptimizeSpeed, "Verifying signature…", move || {
                                                                let out = git_ops::verify_commit_signature_detail(&repo, &h)?;
                                                                let first = out.lines().next().unwrap_or("Verified").trim().to_string();
                                                                Ok(format!("Signature: {first}"))
                                                            }, false);
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(pill_badge(lbl, fg, bg)),
                                            )
                                        })
                                        .when_some(oxide_core::service::parse_cherry_pick_origin(&det.body), |d, origin_sha| {
                                            let short_o: String = origin_sha.chars().take(7).collect();
                                            let jump_o = origin_sha.clone();
                                            d.child(
                                                div().id("cd_cp_origin").px(px(6.0)).py(px(2.0)).rounded(px(R_SM))
                                                    .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                    .font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.accent))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.jump_to_commit(&jump_o, cx);
                                                    }))
                                                    .child(format!("cp from {short_o}")),
                                            )
                                        })
                                        .child({
                                            let msg_copy = if det.body.is_empty() {
                                                det.subject.clone()
                                            } else {
                                                format!("{}\n\n{}", det.subject, det.body)
                                            };
                                            let ref_msg_copy = format!("{} {}", det.short_hash, det.subject);
                                            div().flex().items_center().gap(px(4.0))
                                                .child(secondary_btn("cd_copy_msg", "Copy msg", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(msg_copy.clone()));
                                                    this.set_toast("Copied commit message", false);
                                                    cx.notify();
                                                })))
                                                .child(secondary_btn("cd_copy_ref_msg", "SHA+msg", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(ref_msg_copy.clone()));
                                                    this.set_toast("Copied short hash + subject", false);
                                                    cx.notify();
                                                })))
                                                .child(secondary_btn("cd_export_html", "Export HTML", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                    this.do_export_selected_commit_html(cx);
                                                })))
                                                .when(self.config.ai.is_enabled(), |d| {
                                                    d.child(
                                                        div()
                                                            .id("cd_ai_explain")
                                                            .h(px(24.0)).px(px(8.0)).rounded(px(R_MD))
                                                            .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                            .flex().items_center().gap(px(4.0))
                                                            .text_size(px(10.5)).text_color(rgb(p.accent)).cursor_default()
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.do_ai_explain_selected_commit(cx);
                                                            }))
                                                            .child(icon("icons/sparkles.svg", 10.5, p.accent))
                                                            .child("Explain"),
                                                    )
                                                })
                                        })
                                        .child(
                                            div()
                                                .id("cdet_actions_btn")
                                                .w(px(24.0))
                                                .h(px(24.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_elevated))
                                                .border_1()
                                                .border_color(rgb(p.border))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_default()
                                                .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                    let dummy = CommitRow {
                                                        hash: commit_hash_for_actions.clone(),
                                                        short_hash: commit_short_for_actions.clone(),
                                                        author: String::new(),
                                                        email: String::new(),
                                                        timestamp: 0,
                                                        relative_time: String::new(),
                                                        subject: commit_subj_for_actions.clone(),
                                                        refs: String::new(),
                                                        refs_list: Vec::new(),
                                                        parents: Vec::new(),
                                                        parent_count: 0,
                                                    };
                                                    this.commit_ctx_menu = Some((dummy, ev.position, false));
                                                    cx.notify();
                                                }))
                                                .child(icon("icons/more.svg", 13.0, p.text_sec)),
                                        ),
                                ),
                        )
                        // Author w/ avatar + email + full date (relative on hover!)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(SPACE_3))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(SPACE_2))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .rounded(px(999.0))
                                                .bg(rgb(av_bg))
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(p.text_on_accent))
                                                .child(av_init),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(FONT_SM))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(p.text_pri))
                                                .child(det.author.clone()),
                                        )
                                        .when(!det.email.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_size(px(FONT_XS))
                                                    .text_color(rgb(p.text_muted))
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .child(format!("<{}>", det.email)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .id("cdet_date")
                                                .flex()
                                                .items_center()
                                                .gap(px(5.0))
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(R_SM))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .text_size(px(FONT_XS))
                                                .text_color(rgb(p.text_sec))
                                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                    this.hovered_commit_date = *hov;
                                                    cx.notify();
                                                }))
                                                .child(icon("icons/clock.svg", 11.0, p.text_muted))
                                                .child(format!("{}  ·  {}", det.relative_time, det.local_date)),
                                        )
                                        .when(self.hovered_commit_date, |d| {
                                            d.child(
                                                div()
                                                    .absolute()
                                                    .right(px(0.0))
                                                    .top(px(24.0))
                                                    .w(px(236.0))
                                                    .p(px(8.0))
                                                    .rounded(px(R_MD))
                                                    .bg(rgb(p.bg_overlay))
                                                    .border_1()
                                                    .border_color(rgb(p.border))
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.0))
                                                    .text_size(px(FONT_XS))
                                                    .child(div().text_color(rgb(p.text_pri)).font_weight(FontWeight::MEDIUM).child(format!("Local:  {}", det.local_date)))
                                                    .child(div().text_color(rgb(p.text_sec)).child(format!("UTC:    {}", det.full_date)))
                                                    .child(div().text_color(rgb(p.text_muted)).child(format!("Age:    {}", det.relative_time))),
                                            )
                                        }),
                                ),
                        )
                        // Parents row (clickable links!)
                        .when(!parents.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(FONT_XS))
                                    .child(
                                        div()
                                            .text_color(rgb(p.text_muted))
                                            .child(if parents.len() > 1 { "Parents:" } else { "Parent:" }),
                                    )
                                    .children(parents.into_iter().enumerate().map(|(pi, ph)| {
                                        let short_p = ph[..ph.len().min(7)].to_string();
                                        let jump_h = ph.clone();
                                        div()
                                            .id(("cpar", pi))
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded(px(R_SM))
                                            .bg(rgb(p.bg_elevated))
                                            .border_1()
                                            .border_color(rgb(p.border_subtle))
                                            .hover(|s| s.bg(rgb(p.accent_bg)).border_color(rgb(p.accent)))
                                            .font_family("Cascadia Mono")
                                            .text_color(rgb(p.accent))
                                            .cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.jump_to_commit(&jump_h, cx);
                                            }))
                                            .child(short_p)
                                    })),
                            )
                        })
                        // Message body with normal line spacing & collapse for long messages
                        .when(!det.body.is_empty(), |d| {
                            d.child(
                                div()
                                    .mt(px(2.0))
                                    .px(px(10.0))
                                    .py(px(8.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(FONT_SM))
                                            .line_height(px(19.0))
                                            .text_color(rgb(p.text_sec))
                                            .child(displayed_body),
                                    )
                                    .when(is_long_body, |bd| {
                                        bd.child(
                                            div()
                                                .id("cdet_toggle_body")
                                                .text_size(px(FONT_XS))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(p.accent))
                                                .cursor_default()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.commit_body_expanded = !this.commit_body_expanded;
                                                    cx.notify();
                                                }))
                                                .child(if self.commit_body_expanded {
                                                    "Show less".to_string()
                                                } else if extra_lines == 1 {
                                                    "Show more (1 more line)".to_string()
                                                } else if extra_lines > 1 {
                                                    format!("Show more ({extra_lines} more lines)")
                                                } else {
                                                    "Show more".to_string()
                                                }),
                                        )
                                    }),
                            )
                        }),
                )
                // 1b. BUILD ARTIFACTS WARNING BANNER (PR, Commit, Changes parity)
                .when(!self.artifacts_banner_dismissed, |d| {
                    let c_paths: Vec<&str> = det.files.iter().map(|f| f.path.as_str()).collect();
                    let (acnt, arules) = oxide_core::service::detect_build_artifacts(&c_paths);
                    if acnt > 0 {
                        d.child(self.render_artifacts_banner("cmt_art", acnt, arules, cx))
                    } else {
                        d
                    }
                })
                // 2. LARGE COMMIT NOTICE (shown when >= 100 files or >= 10,000 changed lines)
                .when(
                    file_count >= LARGE_COMMIT_FILES_THRESHOLD
                        || det.total_additions.saturating_add(det.total_deletions) >= LARGE_COMMIT_LINES_THRESHOLD,
                    |d| {
                        d.child(
                            div()
                                .px(px(14.0))
                                .py(px(6.0))
                                .bg(rgb(p.mod_bg))
                                .border_b_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(SPACE_2))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(FONT_XS))
                                        .child(icon("icons/alert.svg", 12.0, p.mod_fg))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.mod_fg))
                                                .child("Large commit:"),
                                        )
                                        .child(
                                            div()
                                                .text_color(rgb(p.text_pri))
                                                .child(format!("{} files", format_count(file_count))),
                                        )
                                        .child(
                                            div()
                                                .font_family("Cascadia Mono")
                                                .text_color(rgb(p.add_fg))
                                                .child(format!("+{}", format_count(det.total_additions))),
                                        )
                                        .child(
                                            div()
                                                .font_family("Cascadia Mono")
                                                .text_color(rgb(p.del_fg))
                                                .child(format!("-{}", format_count(det.total_deletions))),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.text_muted))
                                        .child("Diffs load on demand when you select a file."),
                                ),
                        )
                    },
                )
                // 3. FILES + DIFF CONTAINER (Stacked OR Side-by-side, resizable, maximize either)
                .child({
                    let sbs = self.commit_files_side_by_side;
                    let show_files = self.commit_pane_max != CommitPaneMax::Diff;
                    let show_diff = self.commit_pane_max != CommitPaneMax::Files;
                    let show_splitter = show_files && show_diff;
                    let has_file_filter = !self.last_commit_file_filter.trim().is_empty();
                    let files_count_label = if has_file_filter {
                        format!("{} of {} files", format_count(self.commit_files_matched_count), format_count(file_count))
                    } else if file_count == 1 {
                        "1 file".to_string()
                    } else {
                        format!("{} files", format_count(file_count))
                    };
                    let files_pane = div()
                        .when(show_diff && !sbs, |d| d.h(px(self.commit_files_height)).w_full().flex_shrink_0())
                        .when(show_diff && sbs, |d| d.w(px(self.commit_files_width)).h_full().flex_shrink_0())
                        .when(!show_diff, |d| d.flex_1().size_full())
                        .bg(rgb(p.bg_panel))
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .min_h_0()
                        // Changed files header strip (1-row in Stacked, 2-row in Side-by-side so nothing ever overlaps!)
                        .child({
                            let list_tree_toggle = div()
                                .h(px(24.0))
                                .p(px(1.5))
                                .rounded(px(R_SM))
                                .bg(rgb(p.bg_input))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .items_center()
                                .gap(px(1.0))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .id("cf_mode_list")
                                        .h_full()
                                        .px(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(if !self.commit_files_tree_mode { rgb(p.bg_elevated) } else { rgba(TRANSPARENT) })
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .text_size(px(10.5))
                                        .text_color(rgb(if !self.commit_files_tree_mode { p.text_pri } else { p.text_muted }))
                                        .cursor_default()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.commit_files_tree_mode {
                                                this.commit_files_tree_mode = false;
                                                this.rebuild_commit_file_items();
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon("icons/list.svg", 10.5, if !self.commit_files_tree_mode { p.text_pri } else { p.text_muted }))
                                        .child("List"),
                                )
                                .child(
                                    div()
                                        .id("cf_mode_tree")
                                        .h_full()
                                        .px(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(if self.commit_files_tree_mode { rgb(p.bg_elevated) } else { rgba(TRANSPARENT) })
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .text_size(px(10.5))
                                        .text_color(rgb(if self.commit_files_tree_mode { p.text_pri } else { p.text_muted }))
                                        .cursor_default()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.commit_files_tree_mode {
                                                this.commit_files_tree_mode = true;
                                                this.rebuild_commit_file_items();
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon("icons/tree.svg", 10.5, if self.commit_files_tree_mode { p.text_pri } else { p.text_muted }))
                                        .child("Tree"),
                                );

                            let layout_btns = div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .flex_shrink_0()
                                .child(
                                    icon_btn("cf_layout_toggle", sbs, &p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.commit_files_side_by_side = !this.commit_files_side_by_side;
                                            this.config.commit_files_side_by_side = this.commit_files_side_by_side;
                                            this.config.save();
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            if sbs { "icons/rows.svg" } else { "icons/columns.svg" },
                                            12.5,
                                            if sbs { p.accent } else { p.text_sec },
                                        )),
                                )
                                .child(
                                    icon_btn("cf_max_btn", self.commit_pane_max == CommitPaneMax::Files, &p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.commit_pane_max = if this.commit_pane_max == CommitPaneMax::Files {
                                                CommitPaneMax::None
                                            } else {
                                                CommitPaneMax::Files
                                            };
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            if self.commit_pane_max == CommitPaneMax::Files {
                                                "icons/minimize.svg"
                                            } else {
                                                "icons/maximize.svg"
                                            },
                                            12.0,
                                            if self.commit_pane_max == CommitPaneMax::Files { p.accent } else { p.text_sec },
                                        )),
                                );

                            let count_el = div()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_sec))
                                .whitespace_nowrap()
                                .child(files_count_label);

                            if sbs {
                                div()
                                    .px(px(SPACE_2))
                                    .py(px(SPACE_2))
                                    .border_b_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .flex_shrink_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(SPACE_2))
                                        .child(count_el)
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .when(!self.selected_commit_files.is_empty() || self.selected_commit_file.is_some(), |d| {
                                                    let checked_n = self.selected_commit_files.len();
                                                    let rm_paths: Vec<String> = if checked_n > 0 {
                                                        self.selected_commit_files.iter().cloned().collect()
                                                    } else {
                                                        self.selected_commit_file.clone().into_iter().collect()
                                                    };
                                                    let rm_hash = det.hash.clone();
                                                    let rm_short = det.short_hash.clone();
                                                    let is_head = !det.hash.is_empty()
                                                        && !self.status.head_oid.is_empty()
                                                        && (det.hash == self.status.head_oid
                                                            || det.hash.starts_with(&self.status.head_oid)
                                                            || self.status.head_oid.starts_with(&det.hash));
                                                    let rm_lbl = if checked_n > 0 {
                                                        format!("Remove ({checked_n})")
                                                    } else {
                                                        "Remove file…".to_string()
                                                    };
                                                    d.child(
                                                        secondary_btn("cf_rm_sbs", &rm_lbl, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.modal = Some(Modal::RemoveFilesFromCommit {
                                                                commit_hash: rm_hash.clone(),
                                                                commit_short: rm_short.clone(),
                                                                paths: rm_paths.clone(),
                                                                is_head,
                                                                amend_head: is_head,
                                                                keep_in_worktree: true,
                                                                source_label: format!("commit {rm_short}"),
                                                            });
                                                            cx.notify();
                                                        })),
                                                    )
                                                })
                                                .child(layout_btns),
                                        ),
                                )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .min_w_0()
                                            .child(list_tree_toggle)
                                            .child(div().flex_1().min_w_0().child(self.commit_file_filter_input.clone())),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .h(px(44.0))
                                    .px(px(SPACE_3))
                                    .border_b_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(SPACE_2))
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(SPACE_2))
                                            .min_w_0()
                                            .child(count_el)
                                            .child(list_tree_toggle),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .flex_shrink_0()
                                            .when(!self.selected_commit_files.is_empty() || self.selected_commit_file.is_some(), |d| {
                                                let checked_n = self.selected_commit_files.len();
                                                let rm_paths: Vec<String> = if checked_n > 0 {
                                                    self.selected_commit_files.iter().cloned().collect()
                                                } else {
                                                    self.selected_commit_file.clone().into_iter().collect()
                                                };
                                                let rm_hash = det.hash.clone();
                                                let rm_short = det.short_hash.clone();
                                                let is_head = !det.hash.is_empty()
                                                    && !self.status.head_oid.is_empty()
                                                    && (det.hash == self.status.head_oid
                                                        || det.hash.starts_with(&self.status.head_oid)
                                                        || self.status.head_oid.starts_with(&det.hash));
                                                let rm_lbl = if checked_n > 0 {
                                                    format!("Remove ({checked_n})")
                                                } else {
                                                    "Remove file…".to_string()
                                                };
                                                d.child(
                                                    secondary_btn("cf_rm_bar", &rm_lbl, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = Some(Modal::RemoveFilesFromCommit {
                                                            commit_hash: rm_hash.clone(),
                                                            commit_short: rm_short.clone(),
                                                            paths: rm_paths.clone(),
                                                            is_head,
                                                            amend_head: is_head,
                                                            keep_in_worktree: true,
                                                            source_label: format!("commit {rm_short}"),
                                                        });
                                                        cx.notify();
                                                    })),
                                                )
                                            })
                                            .child(div().w(px(200.0)).child(self.commit_file_filter_input.clone()))
                                            .child(layout_btns),
                                    )
                                    .into_any_element()
                            }
                        })
                        // Virtualized changed files list / folder tree
                        .child(div().flex_1().min_h_0().child(if file_items_count == 0 {
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_muted))
                                .child(if file_count == 0 {
                                    "No changed files in this commit."
                                } else {
                                    "No files match the filter."
                                })
                                .into_any_element()
                        } else {
                            let commit_hash_for_files = det.hash.clone();
                            uniform_list(
                                "commit_files_list",
                                file_items_count,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    let p = this.palette;
                                    range
                                        .map(|ix| match this.commit_file_items[ix].clone() {
                                            CommitFileDisplayItem::Folder {
                                                full_path,
                                                name,
                                                depth,
                                                collapsed,
                                                file_count: fc,
                                            } => {
                                                let fp_toggle = full_path.clone();
                                                div()
                                                    .id(("cfdir", ix))
                                                    .h(px(26.0))
                                                    .w_full()
                                                    .pl(px(12.0 + (depth as f32) * 14.0))
                                                    .pr(px(SPACE_3))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if !this.commit_collapsed_dirs.remove(&fp_toggle) {
                                                            this.commit_collapsed_dirs.insert(fp_toggle.clone());
                                                        }
                                                        this.rebuild_commit_file_items();
                                                        cx.notify();
                                                    }))
                                                    .child(icon(
                                                        if collapsed { "icons/chevron-right.svg" } else { "icons/chevron-down.svg" },
                                                        11.0,
                                                        p.text_muted,
                                                    ))
                                                    .child(icon("icons/folder.svg", 12.0, p.accent))
                                                    .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_sec)).child(name))
                                                    .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("({fc})")))
                                                    .into_any_element()
                                            }
                                            CommitFileDisplayItem::File { stat, depth, show_dir } => {
                                                let is_sel = this.selected_commit_file.as_deref() == Some(stat.path.as_str());
                                                let is_hov = this.hovered_commit_file.as_deref() == Some(stat.path.as_str());
                                                let is_multi_cf = this.selected_commit_files.contains(&stat.path);
                                                let cf_chk_p = stat.path.clone();
                                                let (dir, name) = split_display_path(&stat.path);
                                                let dir_str = if show_dir && !dir.is_empty() {
                                                    format!("{dir}/")
                                                } else {
                                                    String::new()
                                                };
                                                let sc = match stat.status {
                                                    FileStatusKind::Added | FileStatusKind::Untracked => p.add_fg,
                                                    FileStatusKind::Deleted | FileStatusKind::Conflict => p.del_fg,
                                                    FileStatusKind::Renamed => p.accent,
                                                    FileStatusKind::Modified => p.mod_fg,
                                                };
                                                let stat_add = stat.additions;
                                                let stat_del = stat.deletions;
                                                let p_hov = stat.path.clone();
                                                let p_sel = stat.path.clone();
                                                let h_sel = commit_hash_for_files.clone();
                                                let p_hist = stat.path.clone();
                                                let p_blame = stat.path.clone();
                                                let p_open = stat.path.clone();
                                                let p_rst = stat.path.clone();
                                                let h_rst = commit_hash_for_files.clone();
                                                div()
                                                    .id(("cfrow", ix))
                                                    .h(px(26.0))
                                                    .w_full()
                                                    .pl(px(12.0 + (depth as f32) * 14.0))
                                                    .pr(px(SPACE_3))
                                                    .bg(rgb(if is_sel {
                                                        p.bg_selected
                                                    } else if is_hov {
                                                        p.bg_hover
                                                    } else {
                                                        p.bg_panel
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(8.0))
                                                    .cursor_default()
                                                    .on_hover(cx.listener(move |this, hovering: &bool, _, cx| {
                                                        if *hovering {
                                                            this.hovered_commit_file = Some(p_hov.clone());
                                                        } else if this.hovered_commit_file.as_deref() == Some(p_hov.as_str()) {
                                                            this.hovered_commit_file = None;
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.request_commit_file_diff(h_sel.clone(), p_sel.clone(), stat_add, stat_del, false);
                                                        cx.notify();
                                                    }))
                                                    // Left: status badge + filename + dim dir
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .min_w_0()
                                                            .flex_1()
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(
                                                                div().id(("cfchk", ix)).w(px(11.0)).h(px(11.0)).rounded(px(2.5)).flex_shrink_0().cursor_default()
                                                                    .bg(rgb(if is_multi_cf { p.accent } else { p.bg_input }))
                                                                    .border_1().border_color(rgb(if is_multi_cf { p.accent } else { p.border }))
                                                                    .flex().items_center().justify_center()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        if !this.selected_commit_files.remove(&cf_chk_p) {
                                                                            this.selected_commit_files.insert(cf_chk_p.clone());
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .when(is_multi_cf, |d| d.child(icon("icons/check.svg", 7.5, p.text_on_accent))),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(14.0))
                                                                    .flex_shrink_0()
                                                                    .text_size(px(10.5))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(sc))
                                                                    .child(stat.status.code()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(FONT_SM))
                                                                    .text_color(rgb(p.text_pri))
                                                                    .child(name.to_string()),
                                                            )
                                                            .when(!dir_str.is_empty(), |d| {
                                                                d.child(
                                                                    div()
                                                                        .text_size(px(FONT_XS))
                                                                        .text_color(rgb(p.text_muted))
                                                                        .overflow_hidden()
                                                                        .text_ellipsis()
                                                                        .child(dir_str),
                                                                )
                                                            }),
                                                    )
                                                    // Right: hover actions + +/- counts
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(8.0))
                                                            .flex_shrink_0()
                                                            // Right: always-reachable actions (quiet at rest, full emphasis on hover) + +/- counts
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(2.0))
                                                                    .opacity(if is_hov { 1.0 } else { 0.42 })
                                                                    .child(
                                                                        div()
                                                                            .id(("cf_hist", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.bg_elevated)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.open_file_history(p_hist.clone());
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/history.svg", 11.5, p.text_sec)),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .id(("cf_blame", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.bg_elevated)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.open_blame(p_blame.clone());
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/code.svg", 11.5, p.text_sec)),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .id(("cf_open", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.bg_elevated)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.open_commit_file_in_editor(&p_open);
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/external.svg", 11.5, p.text_sec)),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .id(("cf_rst", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.accent_bg)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.modal = Some(Modal::ConfirmRestoreFile {
                                                                                    hash: h_rst.clone(),
                                                                                    path: p_rst.clone(),
                                                                                });
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/undo.svg", 11.0, p.accent)),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(5.0))
                                                                    .font_family("Cascadia Mono")
                                                                    .text_size(px(10.5))
                                                                    .when(stat.additions > 0, |d| {
                                                                        d.child(div().text_color(rgb(p.add_fg)).child(format!("+{}", stat.additions)))
                                                                    })
                                                                    .when(stat.deletions > 0, |d| {
                                                                        d.child(div().text_color(rgb(p.del_fg)).child(format!("-{}", stat.deletions)))
                                                                    }),
                                                            ),
                                                    )
                                                    .into_any_element()
                                            }
                                        })
                                        .collect()
                                }),
                            )
                            .track_scroll(&self.commit_files_scroll)
                            .size_full()
                            .into_any_element()
                        }))
                    ;
                    let splitter = div()
                        .id("commit_files_splitter")
                        .when(!sbs, |d| d.h(px(5.0)).w_full().cursor_row_resize())
                        .when(sbs, |d| d.w(px(5.0)).h_full().cursor_col_resize())
                        .flex_shrink_0()
                        .bg(rgb(if self.commit_split_drag_start.is_some() { p.accent } else { p.border_subtle }))
                        .hover(|s| s.bg(rgb(p.accent)))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            if ev.click_count >= 2 {
                                // Double-click resets divider to default & saves
                                if sbs {
                                    this.commit_files_width = DEFAULT_COMMIT_FILES_WIDTH;
                                    this.config.commit_files_width = DEFAULT_COMMIT_FILES_WIDTH;
                                } else {
                                    this.commit_files_height = DEFAULT_COMMIT_FILES_HEIGHT;
                                    this.config.commit_files_height = DEFAULT_COMMIT_FILES_HEIGHT;
                                }
                                this.commit_split_drag_start = None;
                                this.config.save();
                                this.set_toast("Reset split size to default", false);
                            } else if sbs {
                                let x: f32 = ev.position.x.into();
                                this.commit_split_drag_start = Some((x, this.commit_files_width, true));
                            } else {
                                let y: f32 = ev.position.y.into();
                                this.commit_split_drag_start = Some((y, this.commit_files_height, false));
                            }
                            cx.notify();
                        }));

                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .when(!sbs, |d| d.flex_col())
                        .when(show_files, |d| d.child(files_pane))
                        .when(show_splitter, |d| d.child(splitter))
                        .when(show_diff, |d| d.child(self.render_commit_diff_pane(cx)))
                })
                .into_any_element()
        } else {
            render_diff_empty_state(
                "icons/history.svg",
                "Select a commit",
                "Inspect metadata, changed files, and syntax-highlighted diffs.",
                p.text_muted,
                &p,
            )
        };

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            .child(body)
    }

    fn render_commit_diff_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(ref file_path) = self.selected_commit_file else {
            return render_diff_empty_state(
                "icons/file-diff.svg",
                "No file selected",
                "Choose a changed file above to view its diff.",
                p.text_muted,
                &p,
            );
        };
        let (dir, name) = split_display_path(file_path);
        let dir_str = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let name_str = name.to_string();
        let fp_hist = file_path.clone();
        let fp_blame = file_path.clone();
        let fp_open = file_path.clone();
        let fp_copy = file_path.clone();

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(36.0))
                    .px(px(SPACE_3))
                    .bg(rgb(p.bg_panel))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_2))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_2))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(icon("icons/file-diff.svg", 13.0, p.text_muted))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(FONT_XS))
                                            .text_color(rgb(p.text_muted))
                                            .child(dir_str),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .whitespace_nowrap()
                                            .text_size(px(FONT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.text_pri))
                                            .child(name_str),
                                    ),
                            )
                            .when_some(self.selected_commit_diff.as_ref(), |d, diff| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_size(px(FONT_XS))
                                        .font_family("Cascadia Mono")
                                        .text_color(rgb(p.add_fg))
                                        .child(format!("+{}", diff.additions)),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_size(px(FONT_XS))
                                        .font_family("Cascadia Mono")
                                        .text_color(rgb(p.del_fg))
                                        .child(format!("-{}", diff.deletions)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .child(render_diff_mode_toggle(
                                "hist_dmode",
                                self.split_diff,
                                &p,
                                cx.listener(|this, _, _, cx| {
                                    if this.split_diff {
                                        this.split_diff = false;
                                        this.rebuild_diff_rows();
                                        this.rebuild_commit_diff_rows();
                                        this.rebuild_stash_diff_rows();
                                        this.rebuild_pr_diff_rows();
                                        cx.notify();
                                    }
                                }),
                                cx.listener(|this, _, _, cx| {
                                    if !this.split_diff {
                                        this.split_diff = true;
                                        this.rebuild_diff_rows();
                                        this.rebuild_commit_diff_rows();
                                        this.rebuild_stash_diff_rows();
                                        this.rebuild_pr_diff_rows();
                                        cx.notify();
                                    }
                                }),
                            ))
                            .child(
                                icon_btn("cdiff_hist", false, &p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_file_history(fp_hist.clone());
                                        cx.notify();
                                    }))
                                    .child(icon("icons/history.svg", 13.0, p.text_sec)),
                            )
                            .child(
                                icon_btn("cdiff_blame", false, &p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_blame(fp_blame.clone());
                                        cx.notify();
                                    }))
                                    .child(icon("icons/code.svg", 13.0, p.text_sec)),
                            )
                            .child(
                                icon_btn("cdiff_copy_path", false, &p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            fp_copy.clone(),
                                        ));
                                        this.set_toast(format!("Copied {fp_copy}"), false);
                                        cx.notify();
                                    }))
                                    .child(icon("icons/copy.svg", 13.0, p.text_sec)),
                            )
                            .child(
                                icon_btn("cdiff_open", false, &p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_commit_file_in_editor(&fp_open);
                                        cx.notify();
                                    }))
                                    .child(icon("icons/external.svg", 13.0, p.text_sec)),
                            )
                            .child(
                                icon_btn(
                                    "cdiff_max",
                                    self.commit_pane_max == CommitPaneMax::Diff,
                                    &p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.commit_pane_max =
                                        if this.commit_pane_max == CommitPaneMax::Diff {
                                            CommitPaneMax::None
                                        } else {
                                            CommitPaneMax::Diff
                                        };
                                    cx.notify();
                                }))
                                .child(icon(
                                    if self.commit_pane_max == CommitPaneMax::Diff {
                                        "icons/minimize.svg"
                                    } else {
                                        "icons/maximize.svg"
                                    },
                                    12.0,
                                    if self.commit_pane_max == CommitPaneMax::Diff {
                                        p.accent
                                    } else {
                                        p.text_sec
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                if let Some((lh, lp, la, ld)) = self.pending_large_diff.clone() {
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(SPACE_2))
                        .p(px(24.0))
                        .child(icon("icons/alert.svg", 22.0, p.mod_fg))
                        .child(
                            div()
                                .text_size(px(FONT_SM))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child("Large file diff skipped automatically"),
                        )
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_muted))
                                .child(format!(
                                    "+{} / -{} lines changed",
                                    format_count(la),
                                    format_count(ld)
                                )),
                        )
                        .child(
                            primary_btn("btn_load_large_diff", "Load diff", true, &p).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.request_commit_file_diff(
                                        lh.clone(),
                                        lp.clone(),
                                        la,
                                        ld,
                                        true,
                                    );
                                    cx.notify();
                                }),
                            ),
                        )
                        .into_any_element()
                } else if self.commit_diff_loading {
                    render_diff_empty_state(
                        "icons/clock.svg",
                        "Loading diff…",
                        "Highlighting lines and word-level changes",
                        p.accent,
                        &p,
                    )
                } else if let Some(ref err) = self.commit_diff_error {
                    render_diff_empty_state(
                        "icons/alert.svg",
                        "Failed to load diff",
                        err.clone(),
                        p.del_fg,
                        &p,
                    )
                } else if self
                    .selected_commit_diff
                    .as_ref()
                    .is_some_and(|d| d.is_binary)
                {
                    render_diff_empty_state(
                        "icons/file-diff.svg",
                        "Binary file changed",
                        "Preview is not available for binary content.",
                        p.text_muted,
                        &p,
                    )
                } else if self.commit_diff_rows.is_empty() {
                    render_diff_empty_state(
                        "icons/check-circle.svg",
                        "No textual differences",
                        "File mode or metadata changed with no line edits.",
                        p.text_muted,
                        &p,
                    )
                } else {
                    let is_split = self.split_diff;
                    let hs = self.diff_hscroll;
                    let ww = self.diff_word_wrap;
                    div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
                            if this.diff_word_wrap {
                                return;
                            }
                            let delta = ev.delta.pixel_delta(px(20.0));
                            let dx: f32 = if ev.modifiers.shift && f32::from(delta.x).abs() < 0.5 {
                                -f32::from(delta.y)
                            } else {
                                -f32::from(delta.x)
                            };
                            if dx.abs() > 0.5 {
                                this.diff_hscroll = (this.diff_hscroll + dx).clamp(0.0, 2400.0);
                                cx.notify();
                            }
                        }))
                        .when(is_split, |d| {
                            d.child(render_split_column_header(
                                "OLD (Parent)",
                                "NEW (Commit)",
                                &p,
                            ))
                        })
                        .child({
                            let use_wrap = ww && self.commit_diff_rows.len() <= 2500;
                            let scroll_markers = render_diff_scroll_markers(
                                &self.commit_diff_rows,
                                &p,
                                cx.listener(|this, target_ix: &usize, _, cx| {
                                    this.commit_diff_scroll
                                        .scroll_to_item(*target_ix, ScrollStrategy::Center);
                                    cx.notify();
                                }),
                            );
                            let list_el = if use_wrap {
                                let lang = self.commit_diff_lang;
                                let dfs = self.config.diff_font_size;
                                let show_ws = self.show_whitespace;
                                let rows_snap = self.commit_diff_rows.clone();
                                div()
                                    .id("commit_diff_wrapped_scroll")
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .children(rows_snap.into_iter().enumerate().map(|(ix, row)| {
                                        let hunk_idx_opt = match &row {
                                            DiffDisplayRow::HunkHeader { hunk_idx, .. } => {
                                                Some(*hunk_idx)
                                            }
                                            _ => None,
                                        };
                                        render_wrapped_diff_row(
                                            "hist_wr",
                                            ix,
                                            row,
                                            lang,
                                            dfs,
                                            show_ws,
                                            &p,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(hunk_idx) = hunk_idx_opt {
                                                    if !this
                                                        .commit_collapsed_hunks
                                                        .remove(&hunk_idx)
                                                    {
                                                        this.commit_collapsed_hunks
                                                            .insert(hunk_idx);
                                                    }
                                                    this.rebuild_commit_diff_rows();
                                                    cx.notify();
                                                }
                                            }),
                                            None,
                                        )
                                    }))
                                    .into_any_element()
                            } else {
                                uniform_list(
                                    "commit_diff_lines_list",
                                    self.commit_diff_rows.len(),
                                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        let lang = this.commit_diff_lang;
                                        let dfs = this.config.diff_font_size;
                                        range
                                            .map(|ix| {
                                                let row = this.commit_diff_rows[ix].clone();
                                                let hunk_idx_opt = match &row {
                                                    DiffDisplayRow::HunkHeader {
                                                        hunk_idx, ..
                                                    } => Some(*hunk_idx),
                                                    _ => None,
                                                };
                                                render_diff_row_element_hscroll(
                                                    "hist_dr",
                                                    ix,
                                                    row,
                                                    lang,
                                                    dfs,
                                                    this.show_whitespace,
                                                    false,
                                                    this.diff_hscroll,
                                                    &p,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Some(hunk_idx) = hunk_idx_opt {
                                                            if !this
                                                                .commit_collapsed_hunks
                                                                .remove(&hunk_idx)
                                                            {
                                                                this.commit_collapsed_hunks
                                                                    .insert(hunk_idx);
                                                            }
                                                            this.rebuild_commit_diff_rows();
                                                            cx.notify();
                                                        }
                                                    }),
                                                    None,
                                                )
                                            })
                                            .collect()
                                    }),
                                )
                                .track_scroll(&self.commit_diff_scroll)
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .into_any_element()
                            };
                            div()
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .flex()
                                .child(list_el)
                                .child(scroll_markers)
                        })
                        .child(render_diff_hscroll_bar(
                            "hist_hs",
                            hs,
                            ww,
                            &p,
                            cx.listener(|this, _, _, cx| {
                                this.diff_hscroll = (this.diff_hscroll - 120.0).max(0.0);
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.diff_hscroll = (this.diff_hscroll + 120.0).min(2400.0);
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.diff_hscroll = 0.0;
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.diff_word_wrap = !this.diff_word_wrap;
                                this.config.diff_word_wrap = this.diff_word_wrap;
                                this.config.save();
                                cx.notify();
                            }),
                        ))
                        .into_any_element()
                },
            )
            .into_any_element()
    }

}

