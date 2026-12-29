// Changes view, sidebar tabs, banners, conflict resolver, diff pane, and dashboard (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    fn render_changes_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let item_count = self.display_file_items.len();
        let staged_n = self.status.staged.len();
        let summary_ok = !self.commit_summary_input.read(cx).value().trim().is_empty();
        let chg_paths: Vec<&str> = self
            .status
            .staged
            .iter()
            .chain(self.status.unstaged.iter())
            .map(|e| e.path.as_str())
            .collect();
        let (chg_art_cnt, chg_art_rules) = oxide_core::service::detect_build_artifacts(&chg_paths);

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                // RESIZABLE SIDEBAR
                div()
                    .w(px(self.sidebar_width))
                    .flex_shrink_0()
                    .bg(rgb(p.bg_panel))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_sidebar_tabs(cx))
                    .when(self.repo_has_lfs || self.repo_submodule_count > 0, |d| {
                        let has_lfs = self.repo_has_lfs;
                        let sub_n = self.repo_submodule_count;
                        d.child(
                            div()
                                .px(px(SPACE_2))
                                .py(px(4.0))
                                .bg(rgb(p.bg_canvas))
                                .border_b_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when(has_lfs, |r| {
                                    r.child(
                                        div()
                                            .id("chg_lfs_pill")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_submodules_lfs_modal();
                                                cx.notify();
                                            }))
                                            .child(pill_badge("Git LFS", p.accent, p.accent_bg)),
                                    )
                                })
                                .when(sub_n > 0, |r| {
                                    r.child(
                                        div()
                                            .id("chg_sub_pill")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_submodules_lfs_modal();
                                                cx.notify();
                                            }))
                                            .child(pill_badge(
                                                format!("Submodules ({sub_n})"),
                                                p.mod_fg,
                                                p.mod_bg,
                                            )),
                                    )
                                }),
                        )
                    })
                    .when(chg_art_cnt > 0 && !self.artifacts_banner_dismissed, |d| {
                        d.child(self.render_artifacts_banner("chg_art", chg_art_cnt, chg_art_rules, cx))
                    })
                    .child(
                        div()
                            .p(px(SPACE_2))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(self.file_filter_input.clone())
                            .when(!self.all_rows.is_empty(), |d| {
                                let cur_f = self.changes_status_filter;
                                d.child(
                                    div().flex().items_center().justify_between().gap(px(4.0))
                                        .child(
                                            div().flex().items_center().gap(px(4.0)).children([
                                                (None, "All", p.accent),
                                                (Some(FileStatusKind::Modified), "M", p.mod_fg),
                                                (Some(FileStatusKind::Added), "A", p.add_fg),
                                                (Some(FileStatusKind::Deleted), "D", p.del_fg),
                                                (Some(FileStatusKind::Untracked), "?", p.add_fg),
                                            ].into_iter().enumerate().map(|(ix, (kind, lbl, col))| {
                                                let active = cur_f == kind;
                                                div().id(("csf", ix)).px(px(7.0)).py(px(2.0)).rounded(px(R_SM))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgb(p.bg_elevated) })
                                                    .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                                    .font_family("Cascadia Mono").text_size(px(10.0))
                                                    .text_color(rgb(if active { col } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.changes_status_filter = kind;
                                                        this.rebuild_file_items();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .id("changes_sort_toggle")
                                                        .px(px(6.0))
                                                        .py(px(2.0))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.bg_elevated))
                                                        .border_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(p.text_sec))
                                                        .cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.config.changes_sort = this.config.changes_sort.next();
                                                            this.config.save();
                                                            this.rebuild_file_items();
                                                            cx.notify();
                                                        }))
                                                        .child(format!("↕ {}", self.config.changes_sort.label())),
                                                )
                                                .child(
                                                    div()
                                                        .id("changes_tree_toggle")
                                                        .px(px(6.0))
                                                        .py(px(2.0))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(if self.changes_tree_view { p.accent_bg } else { p.bg_elevated }))
                                                        .border_1()
                                                        .border_color(rgb(if self.changes_tree_view { p.accent } else { p.border_subtle }))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(if self.changes_tree_view { p.accent } else { p.text_sec }))
                                                        .cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.changes_tree_view = !this.changes_tree_view;
                                                            this.config.changes_tree_view = this.changes_tree_view;
                                                            this.config.save();
                                                            this.rebuild_file_items();
                                                            cx.notify();
                                                        }))
                                                        .child(if self.changes_tree_view { "Tree" } else { "List" }),
                                                )
                                                .child(
                                                    div()
                                                        .id("quick_stash_btn")
                                                        .px(px(7.0))
                                                        .py(px(2.0))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.bg_elevated))
                                                        .border_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(p.text_sec))
                                                        .cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.do_quick_stash();
                                                            cx.notify();
                                                        }))
                                                        .child("Stash"),
                                                ),
                                        ),
                                )
                            }),
                    )
                    .when(!self.selected_file_keys.is_empty(), |d| {
                        let sel_entries = self.selected_file_entries();
                        let sel_n = sel_entries.len();
                        let unstaged_n = sel_entries.iter().filter(|e| !e.staged).count();
                        let staged_n = sel_entries.iter().filter(|e| e.staged).count();
                        let discard_entries: Vec<FileEntry> = sel_entries.into_iter().filter(|e| !e.staged).collect();
                        d.child(
                            div()
                                .px(px(SPACE_2))
                                .py(px(5.0))
                                .bg(rgb(p.accent_bg))
                                .border_b_1()
                                .border_color(rgb(p.accent))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent))
                                        .child(format!("{sel_n} selected")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .flex_wrap()
                                        .when(unstaged_n > 0, |b| {
                                            b.child(
                                                secondary_btn("ms_stg", format!("Stage ({unstaged_n})"), &p).h(px(20.0))
                                                    .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                        this.set_hover_tooltip(TooltipId::SelectStageBulk, String::new(), false, *hov, cx);
                                                    }))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.do_bulk_stage(true);
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .when(staged_n > 0, |b| {
                                            b.child(
                                                secondary_btn("ms_unstg", format!("Unstage ({staged_n})"), &p).h(px(20.0))
                                                    .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                        this.set_hover_tooltip(TooltipId::SelectUnstageBulk, String::new(), false, *hov, cx);
                                                    }))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.do_bulk_stage(false);
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .when(!discard_entries.is_empty(), |b| {
                                            b.child(
                                                secondary_btn("ms_dsc", format!("Discard ({})", discard_entries.len()), &p)
                                                    .h(px(20.0))
                                                    .text_color(rgb(p.del_fg))
                                                    .border_color(rgb(p.del_bg))
                                                    .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                        this.set_hover_tooltip(TooltipId::SelectDiscardBulk, String::new(), false, *hov, cx);
                                                    }))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = Some(Modal::ConfirmDiscardBulk { entries: discard_entries.clone() });
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .child(
                                            secondary_btn("ms_stsh", "Stash", &p).h(px(20.0))
                                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                    this.set_hover_tooltip(TooltipId::SelectStashBulk, String::new(), false, *hov, cx);
                                                }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.do_bulk_stash();
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            secondary_btn("ms_cp", "Copy", &p).h(px(20.0))
                                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                    this.set_hover_tooltip(TooltipId::SelectCopyPaths, String::new(), false, *hov, cx);
                                                }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.do_copy_selected_paths(cx);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("ms_clr")
                                                .px(px(5.0))
                                                .py(px(1.5))
                                                .rounded(px(R_SM))
                                                .text_size(px(10.0))
                                                .text_color(rgb(p.text_muted))
                                                .cursor_default()
                                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                                    this.set_hover_tooltip(TooltipId::SelectClear, String::new(), false, *hov, cx);
                                                }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.selected_file_keys.clear();
                                                    this.file_select_anchor = None;
                                                    cx.notify();
                                                }))
                                                .child("✕"),
                                        ),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .child(if self.all_rows.is_empty() {
                                div()
                                    .size_full()
                                    .p(px(24.0))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(SPACE_2))
                                    .child(icon("icons/check-circle.svg", 24.0, p.add_fg))
                                    .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child("Working tree clean"))
                                    .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Modified and new files will appear here."))
                                    .into_any_element()
                            } else {
                                uniform_list(
                                    "changes_list",
                                    item_count,
                                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        range
                                            .map(|ix| match this.display_file_items[ix].clone() {
                                                FileListItem::ConflictsHeader { count, resolved_count, collapsed } => div()
                                                    .id(("hdr_conflicts", ix))
                                                    .h(px(28.0))
                                                    .w_full()
                                                    .px(px(SPACE_2))
                                                    .bg(rgb(if resolved_count == count { p.add_bg } else { p.del_bg }))
                                                    .border_b_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.conflicts_collapsed = !this.conflicts_collapsed;
                                                        this.rebuild_file_items();
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .child(icon(
                                                                if collapsed { "icons/chevron-right.svg" } else { "icons/chevron-down.svg" },
                                                                12.0,
                                                                if resolved_count == count { p.add_fg } else { p.del_fg },
                                                            ))
                                                            .child(icon(
                                                                if resolved_count == count { "icons/check-circle.svg" } else { "icons/alert.svg" },
                                                                12.0,
                                                                if resolved_count == count { p.add_fg } else { p.del_fg },
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_size(px(FONT_XS))
                                                                    .font_weight(FontWeight::SEMIBOLD)
                                                                    .text_color(rgb(if resolved_count == count { p.add_fg } else { p.del_fg }))
                                                                    .child(format!("Conflicts ({count})")),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(10.0))
                                                            .text_color(rgb(if resolved_count == count { p.add_fg } else { p.del_fg }))
                                                            .child(format!("{resolved_count}/{count} resolved")),
                                                    )
                                                    .into_any_element(),
                                                FileListItem::Header { staged, count, collapsed } => {
                                                    let title = if staged {
                                                        format!("Staged Changes ({count})")
                                                    } else {
                                                        format!("Unstaged Changes ({count})")
                                                    };
                                                    let hdr_id = if staged { "hdr_staged" } else { "hdr_unstaged" };
                                                    let act_id = if staged { "hdr_unstage_all" } else { "hdr_stage_all" };
                                                    let grp_chk_id = if staged { "grp_chk_s" } else { "grp_chk_u" };
                                                    let grp_sel_count = this
                                                        .all_rows
                                                        .iter()
                                                        .filter(|e| e.staged == staged && e.status != FileStatusKind::Conflict && this.selected_file_keys.contains(&Self::sel_file_key(e)))
                                                        .count();
                                                    let all_grp_sel = count > 0 && grp_sel_count == count;
                                                    let part_grp_sel = grp_sel_count > 0 && grp_sel_count < count;
                                                    div()
                                                        .id((hdr_id, ix))
                                                        .h(px(26.0))
                                                        .w_full()
                                                        .px(px(SPACE_2))
                                                        .bg(rgb(p.bg_panel))
                                                        .border_b_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if staged {
                                                                this.staged_collapsed = !this.staged_collapsed;
                                                            } else {
                                                                this.unstaged_collapsed = !this.unstaged_collapsed;
                                                            }
                                                            this.rebuild_file_items();
                                                            cx.notify();
                                                        }))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(5.0))
                                                                .when(count > 0, |d| {
                                                                    d.child(
                                                                        div()
                                                                            .id(grp_chk_id)
                                                                            .w(px(13.0))
                                                                            .h(px(13.0))
                                                                            .rounded(px(3.0))
                                                                            .bg(rgb(if all_grp_sel || part_grp_sel { p.accent } else { p.bg_input }))
                                                                            .border_1()
                                                                            .border_color(rgb(if all_grp_sel || part_grp_sel { p.accent } else { p.border }))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.toggle_select_group(staged);
                                                                                cx.notify();
                                                                            }))
                                                                            .when(all_grp_sel, |c| c.child(icon("icons/check.svg", 9.0, p.text_on_accent)))
                                                                            .when(part_grp_sel, |c| c.child(div().w(px(7.0)).h(px(1.5)).bg(rgb(p.text_on_accent)))),
                                                                    )
                                                                })
                                                                .child(icon(
                                                                    if collapsed { "icons/chevron-right.svg" } else { "icons/chevron-down.svg" },
                                                                    12.0,
                                                                    p.text_muted,
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(FONT_XS))
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(if staged && count > 0 { p.add_fg } else { p.text_sec }))
                                                                        .child(title),
                                                                ),
                                                        )
                                                        .when(count > 0, |d| {
                                                            d.child(
                                                                div()
                                                                    .id(act_id)
                                                                    .px(px(4.0))
                                                                    .py(px(1.0))
                                                                    .rounded(px(R_SM))
                                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(3.0))
                                                                    .text_size(px(10.5))
                                                                    .text_color(rgb(p.text_muted))
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        if staged {
                                                                            this.do_unstage_all();
                                                                        } else {
                                                                            this.do_stage_all();
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .child(icon(
                                                                        if staged { "icons/minus.svg" } else { "icons/plus.svg" },
                                                                        11.0,
                                                                        if staged { p.del_fg } else { p.add_fg },
                                                                    )),
                                                            )
                                                        })
                                                        .into_any_element()
                                                }
                                                FileListItem::FolderHeader { staged, folder, count, collapsed } => {
                                                    let key = format!("{}:{folder}", if staged { "S" } else { "U" });
                                                    let f_chk = folder.clone();
                                                    let f_sel_n = this
                                                        .all_rows
                                                        .iter()
                                                        .filter(|e| e.staged == staged && split_display_path(&e.path).0 == folder && this.selected_file_keys.contains(&Self::sel_file_key(e)))
                                                        .count();
                                                    let all_f = count > 0 && f_sel_n == count;
                                                    let part_f = f_sel_n > 0 && f_sel_n < count;
                                                    div()
                                                        .id(("chg_fdir", ix))
                                                        .h(px(24.0))
                                                        .w_full()
                                                        .pl(px(12.0))
                                                        .pr(px(SPACE_2))
                                                        .bg(rgb(p.bg_panel))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if !this.changes_collapsed_dirs.remove(&key) {
                                                                this.changes_collapsed_dirs.insert(key.clone());
                                                            }
                                                            this.rebuild_file_items();
                                                            cx.notify();
                                                        }))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(4.0))
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .child(
                                                                    div()
                                                                        .id(("fdchk", ix))
                                                                        .w(px(12.0))
                                                                        .h(px(12.0))
                                                                        .rounded(px(3.0))
                                                                        .flex_shrink_0()
                                                                        .bg(rgb(if all_f || part_f { p.accent } else { p.bg_input }))
                                                                        .border_1()
                                                                        .border_color(rgb(if all_f || part_f { p.accent } else { p.border }))
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.toggle_select_folder(staged, &f_chk);
                                                                            cx.notify();
                                                                        }))
                                                                        .when(all_f, |c| c.child(icon("icons/check.svg", 8.5, p.text_on_accent)))
                                                                        .when(part_f, |c| c.child(div().w(px(6.0)).h(px(1.5)).bg(rgb(p.text_on_accent)))),
                                                                )
                                                                .child(icon(
                                                                    if collapsed { "icons/chevron-right.svg" } else { "icons/chevron-down.svg" },
                                                                    10.5,
                                                                    p.text_muted,
                                                                ))
                                                                .child(icon("icons/folder.svg", 11.5, p.text_muted))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(11.0))
                                                                        .text_color(rgb(p.text_sec))
                                                                        .truncate()
                                                                        .child(folder),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.text_muted))
                                                                .child(format!("{count}")),
                                                        )
                                                        .into_any_element()
                                                }
                                                FileListItem::Row(entry) => {
                                                    let row_key = format!("{}:{}", if entry.staged { "S" } else { "U" }, entry.path);
                                                    let is_sel = this
                                                        .selected_file
                                                        .as_ref()
                                                        .is_some_and(|s| s.path == entry.path && s.staged == entry.staged)
                                                        || this.selected_file_keys.contains(&row_key);
                                                    let is_hovered = this.hovered_file_key.as_deref() == Some(row_key.as_str());
                                                    let (dir, name) = split_display_path(&entry.path);
                                                    let dir_str = if dir.is_empty() { String::new() } else { format!("{dir}/") };
                                                    let name_str = name.to_string();
                                                    let sc = match entry.status {
                                                        FileStatusKind::Added => p.add_fg,
                                                        FileStatusKind::Deleted | FileStatusKind::Conflict => p.del_fg,
                                                        FileStatusKind::Renamed => p.accent,
                                                        FileStatusKind::Untracked => p.add_fg,
                                                        FileStatusKind::Modified => p.mod_fg,
                                                    };
                                                    let e_sel = entry.clone();
                                                    let e_stg = entry.clone();
                                                    let e_dsc = entry.clone();
                                                    let e_ctx = entry.clone();
                                                    let e_stash_path = entry.path.clone();
                                                    let rk_hov = row_key.clone();
                                                    div()
                                                        .id(("frow", ix))
                                                        .h(px(if this.config.compact_density { 22.0 } else { 28.0 }))
                                                        .w_full()
                                                        .px(px(SPACE_2))
                                                        .bg(rgb(if is_sel {
                                                            p.bg_selected
                                                        } else if is_hovered {
                                                            p.bg_hover
                                                        } else {
                                                            p.bg_panel
                                                        }))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(6.0))
                                                        .cursor_default()
                                                        .on_hover(cx.listener(move |this, hovering: &bool, _, cx| {
                                                            if *hovering {
                                                                this.hovered_file_key = Some(rk_hov.clone());
                                                            } else if this.hovered_file_key.as_deref() == Some(rk_hov.as_str()) {
                                                                this.hovered_file_key = None;
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                                            if ev.click_count() >= 2 {
                                                                if let Some(ref repo) = this.repo_path {
                                                                    let _ = git_ops::open_in_editor(&repo.join(&e_sel.path), &this.config.editor);
                                                                    this.set_toast(format!("Opened {}", e_sel.path), false);
                                                                }
                                                            } else {
                                                                let ctrl = ev.modifiers().control || ev.modifiers().platform;
                                                                let shift = ev.modifiers().shift;
                                                                this.handle_file_row_click(ix, e_sel.clone(), ctrl, shift, cx);
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                            if this.popover != ActivePopover::None || this.modal.is_some() || this.ctx_menu.is_some() {
                                                                return;
                                                            }
                                                            cx.stop_propagation();
                                                            let k = Self::sel_file_key(&e_ctx);
                                                            if !this.selected_file_keys.contains(&k) {
                                                                this.selected_file_keys.clear();
                                                                this.selected_file_keys.insert(k);
                                                                this.file_select_anchor = Some(ix);
                                                            }
                                                            this.commit_ctx_menu = None;
                                                            this.ctx_menu = Some(CtxMenu::File {
                                                                entry: e_ctx.clone(),
                                                                pos: ev.position,
                                                            });
                                                            cx.notify();
                                                        }))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .min_w_0()
                                                                .flex_1()
                                                                .overflow_hidden()
                                                                // Crisp status badge letter (or green check mark when conflict resolved!)
                                                                .child(if entry.status == FileStatusKind::Conflict && this.is_conflict_file_locally_resolved(&entry.path) {
                                                                    div()
                                                                        .w(px(14.0))
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(icon("icons/check.svg", 12.0, p.add_fg))
                                                                        .into_any_element()
                                                                } else if entry.staged && this.conflict_resolved_files.contains(&entry.path) {
                                                                    div()
                                                                        .w(px(14.0))
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .child(icon("icons/check-circle.svg", 12.0, p.add_fg))
                                                                        .into_any_element()
                                                                } else {
                                                                    div()
                                                                        .w(px(14.0))
                                                                        .flex_shrink_0()
                                                                        .text_size(px(10.5))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .text_color(rgb(sc))
                                                                        .child(entry.status.code())
                                                                        .into_any_element()
                                                                })
                                                                // File name normal + folder path dim
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .min_w_0()
                                                                        .overflow_hidden()
                                                                        .whitespace_nowrap()
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(FONT_SM))
                                                                                .text_color(rgb(p.text_pri))
                                                                                .child(name_str),
                                                                        )
                                                                        .when(!dir_str.is_empty(), |d| {
                                                                            d.child(
                                                                                div()
                                                                                    .ml(px(5.0))
                                                                                    .text_size(px(FONT_XS))
                                                                                    .text_color(rgb(p.text_muted))
                                                                                    .child(dir_str),
                                                                            )
                                                                        }),
                                                                ),
                                                        )
                                                        // Keep row actions always reachable (quiet at rest, full emphasis on hover)
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(2.0))
                                                                .flex_shrink_0()
                                                                .opacity(if is_hovered { 1.0 } else { 0.42 })
                                                                .when(!entry.staged, |a| {
                                                                    a.child(
                                                                        div()
                                                                            .id(("hstash", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.bg_elevated)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.do_stash_single_file(e_stash_path.clone());
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/archive.svg", 11.0, p.text_sec)),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .id(("hdsc", ix))
                                                                            .w(px(20.0))
                                                                            .h(px(20.0))
                                                                            .rounded(px(R_SM))
                                                                            .hover(|s| s.bg(rgb(p.del_bg)))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                cx.stop_propagation();
                                                                                this.modal = Some(Modal::ConfirmDiscard(e_dsc.clone()));
                                                                                cx.notify();
                                                                            }))
                                                                            .child(icon("icons/trash.svg", 12.0, p.del_fg)),
                                                                    )
                                                                })
                                                                .child(
                                                                    div()
                                                                        .id(("hstg", ix))
                                                                        .w(px(20.0))
                                                                        .h(px(20.0))
                                                                        .rounded(px(R_SM))
                                                                        .hover(|s| s.bg(rgb(p.bg_elevated)))
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.do_stage_toggle(e_stg.clone());
                                                                            cx.notify();
                                                                        }))
                                                                        .child(icon(
                                                                            if entry.staged { "icons/minus.svg" } else { "icons/plus.svg" },
                                                                            12.0,
                                                                            if entry.staged { p.del_fg } else { p.add_fg },
                                                                        )),
                                                                ),
                                                        )
                                                        .into_any_element()
                                                }
                                            })
                                            .collect()
                                    }),
                                )
                                .track_scroll(&self.files_scroll)
                                .size_full()
                                .into_any_element()
                            }),
                    )
                    // CALM COMMIT BOX: Staged count pill + Amend + Template + Co-author + Typo check + Undo/Redo
                    .when_some(
                        self.hovered_file_key
                            .as_deref()
                            .map(|k| {
                                k.strip_prefix("S:")
                                    .or_else(|| k.strip_prefix("U:"))
                                    .or_else(|| k.strip_prefix("s:"))
                                    .or_else(|| k.strip_prefix("u:"))
                                    .unwrap_or(k)
                                    .to_string()
                            })
                            .filter(|p| p.contains('/')),
                        |d, hf| {
                            d.child(
                                div()
                                    .px(px(SPACE_3))
                                    .py(px(3.0))
                                    .bg(rgb(p.bg_canvas))
                                    .border_t_1()
                                    .border_color(rgb(p.border_subtle))
                                    .font_family("Cascadia Mono")
                                    .text_size(px(10.0))
                                    .text_color(rgb(p.text_muted))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(hf),
                            )
                        },
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .p(px(SPACE_2))
                            .border_t_1()
                            .border_color(rgb(p.border_subtle))
                            .bg(rgb(p.bg_panel))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(pill_badge(
                                                format!("{staged_n} staged"),
                                                if staged_n > 0 { p.add_fg } else { p.text_muted },
                                                if staged_n > 0 { p.add_bg } else { p.bg_elevated },
                                            ))
                                            .child({
                                                let len = self.commit_summary_input.read(cx).value().chars().count();
                                                if len > 0 {
                                                    let (col, hint) = if len <= 50 {
                                                        (p.add_fg, format!("{len}/50"))
                                                    } else if len <= 72 {
                                                        (p.mod_fg, format!("{len}/72"))
                                                    } else {
                                                        (p.del_fg, format!("{len}/72!"))
                                                    };
                                                    div().font_family("Cascadia Mono").text_size(px(10.0)).flex_shrink_0()
                                                        .text_color(rgb(col))
                                                        .child(hint)
                                                        .into_any_element()
                                                } else if self.amend_mode {
                                                    div().text_size(px(10.0)).flex_shrink_0().text_color(rgb(p.accent)).child("HEAD").into_any_element()
                                                } else {
                                                    div().font_family("Cascadia Mono").text_size(px(9.5)).flex_shrink_0().text_color(rgb(p.text_muted)).child("50/72").into_any_element()
                                                }
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .flex_wrap()
                                            .gap(px(5.0))
                                            .child(
                                                div()
                                                    .id("btn_amend_toggle")
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.amend_mode { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.amend_mode { p.accent } else { p.border_subtle }))
                                                    .hover(|s| s.bg(rgb(if self.amend_mode { p.accent_bg } else { p.bg_hover })))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .text_size(px(10.5))
                                                    .font_weight(if self.amend_mode { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                                    .text_color(rgb(if self.amend_mode { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| this.do_toggle_amend(cx)))
                                                    .when(self.amend_mode, |d| d.child(icon("icons/check.svg", 10.0, p.accent)))
                                                    .child("Amend"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn_template_toggle")
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.show_templates_strip { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.show_templates_strip { p.accent } else { p.border_subtle }))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(if self.show_templates_strip { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.show_templates_strip = !this.show_templates_strip;
                                                        if this.show_templates_strip {
                                                            this.show_coauthors_strip = false;
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("Template"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn_coauthor_toggle")
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.show_coauthors_strip { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.show_coauthors_strip { p.accent } else { p.border_subtle }))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(if self.show_coauthors_strip { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.show_coauthors_strip = !this.show_coauthors_strip;
                                                        if this.show_coauthors_strip {
                                                            this.show_templates_strip = false;
                                                            this.show_recent_msgs_strip = false;
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("Co-author"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn_recent_msgs")
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.show_recent_msgs_strip { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1()
                                                    .border_color(rgb(if self.show_recent_msgs_strip { p.accent } else { p.border_subtle }))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(if self.show_recent_msgs_strip { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.show_recent_msgs_strip = !this.show_recent_msgs_strip;
                                                        if this.show_recent_msgs_strip {
                                                            this.show_templates_strip = false;
                                                            this.show_coauthors_strip = false;
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("Recent"),
                                            )
                                            .child(
                                                div()
                                                    .id("btn_suggest_msg")
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(if self.show_commit_ai_menu { p.accent } else { p.accent_bg }))
                                                    .border_1()
                                                    .border_color(rgb(p.accent))
                                                    .hover(|s| s.opacity(0.9))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(if self.show_commit_ai_menu { p.text_on_accent } else { p.accent }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if this.config.ai.is_enabled() {
                                                            this.show_commit_ai_menu = !this.show_commit_ai_menu;
                                                        } else {
                                                            let st_paths: Vec<String> = this.status.staged.iter().map(|e| e.path.clone()).collect();
                                                            this.do_ai_suggest_commit(st_paths, cx);
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .child(icon("icons/sparkles.svg", 10.0, if self.show_commit_ai_menu { p.text_on_accent } else { p.accent }))
                                                    .child(if self.ai_busy {
                                                        "Drafting…"
                                                    } else if self.config.ai.is_enabled() {
                                                        "AI ▾"
                                                    } else {
                                                        "Suggest"
                                                    }),
                                            ),
                                    ),
                            )
                            .when(self.show_commit_ai_menu && self.config.ai.is_enabled(), |d| {
                                let can_review = staged_n > 0;
                                let can_split = self.status.staged.len() + self.status.unstaged.len() >= 2;
                                let has_undo_split = self.last_split_prev_staged.is_some();
                                d.child(
                                    div()
                                        .p(px(5.0))
                                        .rounded(px(R_MD))
                                        .bg(rgb(p.bg_overlay))
                                        .border_1()
                                        .border_color(rgb(p.border))
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(
                                            secondary_btn("c_ai_gen", "Generate Commit Message", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                this.show_commit_ai_menu = false;
                                                let st_paths: Vec<String> = this.status.staged.iter().map(|e| e.path.clone()).collect();
                                                this.do_ai_suggest_commit(st_paths, cx);
                                                cx.notify();
                                            })),
                                        )
                                        .when(can_review, |dd| {
                                            dd.child(
                                                secondary_btn("c_ai_rev", "Review Staged", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_commit_ai_menu = false;
                                                    this.do_ai_review_staged(cx);
                                                    cx.notify();
                                                })),
                                            )
                                        })
                                        .when(can_split, |dd| {
                                            dd.child(
                                                secondary_btn("c_ai_spl", "Split into Commits", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_commit_ai_menu = false;
                                                    this.do_ai_split_commits(cx);
                                                    cx.notify();
                                                })),
                                            )
                                        })
                                        .when(has_undo_split, |dd| {
                                            dd.child(
                                                secondary_btn("c_ai_undo_spl", "Undo Last Split", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                    this.show_commit_ai_menu = false;
                                                    this.undo_last_split_commit();
                                                    cx.notify();
                                                })),
                                            )
                                        })
                                        .child(
                                            secondary_btn("c_ai_prev", "Preview Prompt", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                this.show_commit_ai_menu = false;
                                                let st_paths: Vec<String> = this.status.staged.iter().map(|e| e.path.clone()).collect();
                                                let diff = this.repo_path.as_ref().and_then(|r| {
                                                    let args = if st_paths.is_empty() {
                                                        vec!["diff", "--no-color"]
                                                    } else {
                                                        vec!["diff", "--cached", "--no-color"]
                                                    };
                                                    git_ops::run_git(r, &args).ok()
                                                }).unwrap_or_default();
                                                let (sys, user) = oxide_core::ai::build_commit_message_prompt(&st_paths, &diff, &[], &this.status.branch);
                                                this.record_ai_prompt_preview(&sys, &user, false);
                                                this.ai_result_show_prompt = true;
                                                let preview = this.ai_last_prompt_preview.clone();
                                                this.modal = Some(Modal::AiResult {
                                                    title: "Commit Prompt Preview".to_string(),
                                                    subtitle: "Exact redacted payload that would be sent (nothing sent yet)".to_string(),
                                                    content: preview,
                                                    pr_number: None,
                                                    error_actions: Vec::new(),
                                                    is_review: false,
                                                });
                                                cx.notify();
                                            })),
                                        ),
                                )
                            })
                            .when(self.show_templates_strip, |d| {
                                let mut tpls: Vec<(&str, String)> = vec![
                                    ("feat:", "feat: ".to_string()),
                                    ("fix:", "fix: ".to_string()),
                                    ("refactor:", "refactor: ".to_string()),
                                    ("chore:", "chore: ".to_string()),
                                    ("docs:", "docs: ".to_string()),
                                    ("test:", "test: ".to_string()),
                                    ("perf:", "perf: ".to_string()),
                                ];
                                if !self.config.commit_template.trim().is_empty() {
                                    tpls.push(("custom", self.config.commit_template.clone()));
                                }
                                let branch_prefill = prefill_summary_from_branch(&self.status.branch);
                                d.child(
                                    div().flex().flex_wrap().gap(px(4.0))
                                        .when_some(branch_prefill, |row, pf| {
                                            row.child(
                                                div().id("tpl_from_br").px(px(6.0)).py(px(2.0)).rounded(px(R_SM))
                                                    .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                    .font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.accent))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| this.apply_commit_template(&pf, cx)))
                                                    .child("from branch"),
                                            )
                                        })
                                        .children(tpls.into_iter().enumerate().map(|(ix, (lbl, val))| {
                                            div().id(("tplc", ix)).px(px(6.0)).py(px(2.0)).rounded(px(R_SM))
                                                .bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.accent))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| this.apply_commit_template(&val, cx)))
                                                .child(lbl)
                                        })),
                                )
                            })
                            .when(self.show_recent_msgs_strip, |d| {
                                let msgs = self.config.recent_commit_messages.clone();
                                d.child(
                                    div().p(px(5.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                                        .flex().flex_col().gap(px(2.0))
                                        .when(msgs.is_empty(), |col| {
                                            col.child(div().px(px(4.0)).py(px(2.0)).text_size(px(10.0)).text_color(rgb(p.text_muted)).child("No recent commit messages yet."))
                                        })
                                        .children(msgs.into_iter().take(6).enumerate().map(|(ix, m)| {
                                            let mv = m.clone();
                                            div().id(("rmsg", ix)).px(px(6.0)).py(px(3.0)).rounded(px(R_SM))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .text_size(px(10.5)).text_color(rgb(p.text_pri))
                                                .overflow_hidden().whitespace_nowrap().text_ellipsis()
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.commit_summary_input.update(cx, |i, cx| i.set_value(mv.clone(), cx));
                                                    this.show_recent_msgs_strip = false;
                                                    this.save_current_draft(cx);
                                                    cx.notify();
                                                }))
                                                .child(m)
                                        })),
                                )
                            })
                            .when(self.show_coauthors_strip, |d| {
                                let saved = self.config.saved_coauthors.clone();
                                d.child(
                                    div().p(px(6.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                                        .flex().flex_col().gap(px(4.0))
                                        .when(!saved.is_empty(), |col| {
                                            col.child(div().flex().flex_wrap().gap(px(4.0)).children(saved.into_iter().enumerate().map(|(ix, ca)| {
                                                let nm = ca.name.clone();
                                                let em = ca.email.clone();
                                                div().id(("cac", ix)).px(px(6.0)).py(px(2.0)).rounded(px(R_SM))
                                                    .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                    .text_size(px(10.0)).text_color(rgb(p.accent)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| this.append_coauthor(&nm, &em, cx)))
                                                    .child(format!("+ {}", ca.name))
                                            })))
                                        })
                                        .child(
                                            div().flex().items_center().gap(px(4.0))
                                                .child(div().flex_1().child(self.coauthor_name_input.clone()))
                                                .child(div().flex_1().child(self.coauthor_email_input.clone()))
                                                .child(secondary_btn("ca_add", "Add", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| this.add_saved_coauthor(cx)))),
                                        ),
                                )
                            })
                            .child(self.commit_summary_input.clone())
                            .when_some({
                                let s = self.commit_summary_input.read(cx).value().to_string();
                                let hits = check_commit_typos(&s);
                                if hits.is_empty() { None } else { Some(hits) }
                            }, |d, hits| {
                                d.child(
                                    div().flex().flex_wrap().items_center().gap(px(4.0))
                                        .child(div().text_size(px(10.0)).text_color(rgb(p.mod_fg)).child("Typo:"))
                                        .children(hits.into_iter().enumerate().map(|(ix, (bad, good))| {
                                            div().id(("typo", ix)).px(px(5.0)).py(px(1.0)).rounded(px(R_SM))
                                                .bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                                                .text_size(px(10.0)).text_color(rgb(p.mod_fg)).cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| this.fix_summary_typo(bad, good, cx)))
                                                .child(format!("{bad} → {good}"))
                                        })),
                                )
                            })
                            .child(self.commit_desc_input.clone())
                            .when_some({
                                let is_prot = self.config.protected_branches.iter().any(|pb| pb == &self.status.branch);
                                let staged_paths: Vec<String> = self.status.staged.iter().map(|e| e.path.clone()).collect();
                                let secret_files = detect_likely_secret_paths(&staged_paths);
                                let secret_diff_labels = if let Some(ref df) = self.current_diff {
                                    if self.selected_file.as_ref().is_some_and(|sf| sf.staged) {
                                        let added_txt: String = df.lines.iter().filter(|l| l.kind == oxide_core::models::DiffLineKind::Add).map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                                        detect_likely_secret_labels(&added_txt)
                                    } else {
                                        Vec::new()
                                    }
                                } else {
                                    Vec::new()
                                };
                                let large_files = self.repo_path.as_ref().map(|r| detect_large_staged_files(r, &staged_paths, 5 * 1024 * 1024)).unwrap_or_default();
                                let mut warnings: Vec<(bool, String)> = Vec::new();
                                if !secret_files.is_empty() {
                                    warnings.push((true, format!("Possible secret file staged: {}", secret_files.join(", "))));
                                }
                                if !secret_diff_labels.is_empty() {
                                    warnings.push((true, format!("Possible secret detected: {}", secret_diff_labels.join(", "))));
                                }
                                if !large_files.is_empty() {
                                    let desc = large_files.iter().take(2).map(|(p, mb)| format!("{p} ({mb:.1} MB)")).collect::<Vec<_>>().join(", ");
                                    warnings.push((false, format!("Large file staged: {desc}")));
                                }
                                if staged_n > 0 && is_prot {
                                    warnings.push((false, format!("Protected branch '{}' — consider a feature branch", self.status.branch)));
                                }
                                if warnings.is_empty() { None } else { Some(warnings) }
                            }, |d, warnings| {
                                d.child(
                                    div().flex().flex_col().gap(px(3.0)).children(warnings.into_iter().map(|(danger, msg)| {
                                        let fg = if danger { p.del_fg } else { p.mod_fg };
                                        let bg = if danger { p.del_bg } else { p.mod_bg };
                                        div().px(px(7.0)).py(px(3.0)).rounded(px(R_SM)).bg(rgb(bg)).border_1().border_color(rgb(fg))
                                            .flex().items_center().gap(px(5.0)).text_size(px(10.0)).text_color(rgb(fg))
                                            .child(icon("icons/alert.svg", 10.5, fg))
                                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(msg))
                                    })),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_2))
                                    .min_w_0()
                                    .child(
                                        primary_btn(
                                            "btn_commit",
                                            if self.amend_mode {
                                                "Amend commit".to_string()
                                            } else {
                                                format!("Commit to {}", self.status.branch)
                                            },
                                            !self.busy && summary_ok && (staged_n > 0 || self.amend_mode),
                                            &p,
                                        )
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if !this.busy {
                                                this.do_commit(cx);
                                            }
                                        })),
                                    )
                                    .when(!self.remotes.is_empty(), |d| {
                                        d.child(
                                            secondary_btn("btn_commit_push", "Push", &p)
                                                .h(px(30.0))
                                                .flex_shrink_0()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if !this.busy {
                                                        this.do_commit_opts(true, cx);
                                                    }
                                                })),
                                        )
                                    })
                                    .when(!self.redo_commit_stack.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .id("btn_redo_commit")
                                                .h(px(30.0))
                                                .px(px(8.0))
                                                .flex_shrink_0()
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.accent_bg))
                                                .border_1()
                                                .border_color(rgb(p.accent))
                                                .hover(|s| s.opacity(0.9))
                                                .flex()
                                                .items_center()
                                                .text_size(px(FONT_XS))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(p.accent))
                                                .cursor_default()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if !this.busy {
                                                        this.do_redo_last_commit();
                                                        cx.notify();
                                                    }
                                                }))
                                                .child("Redo"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("btn_undo_commit")
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .flex_shrink_0()
                                            .rounded(px(R_MD))
                                            .bg(rgb(p.bg_elevated))
                                            .border_1()
                                            .border_color(rgb(p.border))
                                            .hover(|s| s.bg(rgb(p.bg_hover)))
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .text_size(px(FONT_XS))
                                            .text_color(rgb(p.text_sec))
                                            .cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.modal = Some(Modal::ConfirmUndoCommit);
                                                cx.notify();
                                            }))
                                            .child(icon("icons/undo.svg", 12.0, p.text_sec))
                                            .child("Undo"),
                                    ),
                            ),
                    ),
            )
            // RESIZABLE 5px SPLITTER HANDLE
            .child(
                div()
                    .id("sidebar_splitter")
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
            // DIFF PANE
            .child(self.render_diff_pane(cx))
    }

    fn render_sidebar_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let open_pr_n = self.open_pr_count;
        let tabs = [
            (
                ActiveTab::Changes,
                format!("Changes ({})", self.status.total_changes()),
                None,
            ),
            (ActiveTab::History, "History".to_string(), None),
            (ActiveTab::Stashes, "Branches".to_string(), None),
            (
                ActiveTab::Prs,
                "PRs".to_string(),
                (open_pr_n > 0).then_some(open_pr_n),
            ),
        ];
        div()
            .h(px(34.0))
            .flex()
            .border_b_1()
            .border_color(rgb(p.border_subtle))
            .children(tabs.into_iter().map(|(tab, label, badge_opt)| {
                let active = self.active_tab == tab;
                div()
                    .id(match tab {
                        ActiveTab::Changes => "side_tab_changes",
                        ActiveTab::History => "side_tab_history",
                        ActiveTab::Stashes => "side_tab_stashes",
                        ActiveTab::Prs => "side_tab_prs",
                    })
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(5.0))
                    .text_size(px(FONT_XS))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if active { p.text_pri } else { p.text_muted }))
                    .border_b_2()
                    .border_color(rgb(if active { p.accent } else { p.bg_panel }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_tab = tab;
                        if tab == ActiveTab::Stashes && this.selected_stash_ref.is_none() {
                            if let Some(first) = this.stashes.first().map(|s| s.reference.clone()) {
                                this.select_stash(first);
                            }
                        } else if tab == ActiveTab::Prs && this.prs.is_empty() && !this.prs_loading
                        {
                            this.load_prs(this.pr_state_filter);
                        }
                        cx.notify();
                    }))
                    .child(label)
                    .when_some(badge_opt, |d, n| {
                        d.child(pill_badge(
                            if n > 99 {
                                "99+".to_string()
                            } else {
                                n.to_string()
                            },
                            p.accent,
                            p.accent_bg,
                        ))
                    })
            }))
    }

    fn render_active_op_banner(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let op = self.status.active_op;
        let conflicts = self
            .status
            .unstaged
            .iter()
            .filter(|e| e.status == FileStatusKind::Conflict)
            .count();
        let staged_files: Vec<String> = self.status.staged.iter().map(|e| e.path.clone()).collect();
        let op_label = if op != ActiveGitOp::None {
            op.label().to_string()
        } else {
            "Merge conflicts detected".to_string()
        };
        let can_continue = op != ActiveGitOp::None && conflicts == 0 && !self.busy;

        div()
            .h(px(36.0))
            .w_full()
            .px(px(SPACE_3))
            .bg(rgb(if conflicts > 0 { p.del_bg } else { p.add_bg }))
            .border_b_1()
            .border_color(rgb(if conflicts > 0 { p.del_fg } else { p.add_fg }))
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_2))
                    .child(icon(
                        if conflicts > 0 {
                            "icons/alert.svg"
                        } else {
                            "icons/check-circle.svg"
                        },
                        14.0,
                        if conflicts > 0 { p.del_fg } else { p.add_fg },
                    ))
                    .child(
                        div()
                            .text_size(px(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if conflicts > 0 { p.del_fg } else { p.add_fg }))
                            .child(op_label),
                    )
                    .when(conflicts > 0, |d| {
                        d.child(pill_badge(
                            if conflicts == 1 {
                                "1 conflicted file remaining".to_string()
                            } else {
                                format!("{conflicts} conflicted files remaining")
                            },
                            p.del_fg,
                            p.bg_canvas,
                        ))
                    })
                    .when(conflicts == 0 && op != ActiveGitOp::None, |d| {
                        let summary = if staged_files.is_empty() {
                            "All conflicts resolved — ready to continue".to_string()
                        } else if staged_files.len() == 1 {
                            format!("Ready to continue (1 file staged: {})", staged_files[0])
                        } else {
                            format!("Ready to continue ({} files staged)", staged_files.len())
                        };
                        d.child(pill_badge(summary, p.add_fg, p.bg_canvas))
                    }),
            )
            .when(op != ActiveGitOp::None, |d| {
                let sf = staged_files.clone();
                let is_cp = op == ActiveGitOp::CherryPick;
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_2))
                        .when(is_cp, |d2| {
                            d2.child(pill_badge("Cherry-pick resume", p.mod_fg, p.mod_bg))
                                .child(
                                    secondary_btn("op_cp_skip", "Skip", &p)
                                        .h(px(24.0))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(repo) = this.repo_path.clone() {
                                                this.run_write_action(
                                                    WriteAction::ContinueOp,
                                                    "Skipping cherry-pick commit…",
                                                    move || {
                                                        git_ops::cherry_pick_skip(&repo)?;
                                                        Ok("Skipped conflicting cherry-pick commit"
                                                            .to_string())
                                                    },
                                                    false,
                                                );
                                            }
                                            cx.notify();
                                        })),
                                )
                        })
                        .child(
                            primary_btn("op_continue", "Continue…", can_continue, &p)
                                .h(px(24.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if can_continue {
                                        this.modal = Some(Modal::ConfirmContinueOp {
                                            op,
                                            files: sf.clone(),
                                        });
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(danger_btn("op_abort", "Abort…", &p).h(px(24.0)).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.modal = Some(Modal::ConfirmAbortOp(op));
                                cx.notify();
                            }),
                        )),
                )
            })
    }

    fn render_conflict_resolver(
        &self,
        entry: &FileEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let (dir, name) = split_display_path(&entry.path);
        let dir_str = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let path_ours = entry.path.clone();
        let path_theirs = entry.path.clone();
        let path_open = entry.path.clone();
        let lang = Lang::from_path(&entry.path);
        let total = self
            .current_conflict
            .as_ref()
            .map(|c| c.blocks.len())
            .unwrap_or(0);
        let resolved_n = self
            .conflict_choices
            .iter()
            .filter(|c| **c != ConflictBlockChoice::Unresolved)
            .count();
        let all_resolved = total > 0 && resolved_n == total;
        let can_undo = !self.conflict_undo_stack.is_empty();
        let show_base = self.conflict_show_base;

        // Compact neutral button helper — selected highlight ONLY after explicitly clicked;
        // subtle dashed/amber border when recommended while still unresolved.
        let choice_btn = |id: &'static str,
                          label: &'static str,
                          shortcut: &'static str,
                          selected: bool,
                          recommended: bool,
                          tint_fg: u32,
                          tint_bg: u32,
                          cb: Box<
            dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
        >| {
            let border_col = if selected {
                tint_fg
            } else if recommended {
                p.mod_fg
            } else {
                p.border
            };
            let bg_col = if selected {
                tint_bg
            } else if recommended {
                p.mod_bg
            } else {
                p.bg_elevated
            };
            div()
                .id(id)
                .h(px(26.0))
                .px(px(9.0))
                .rounded(px(R_MD))
                .bg(rgb(bg_col))
                .border_1()
                .border_color(rgb(border_col))
                .hover(|s| {
                    s.bg(rgb(if selected {
                        tint_bg
                    } else if recommended {
                        p.mod_bg
                    } else {
                        p.bg_hover
                    }))
                })
                .flex()
                .items_center()
                .gap(px(5.0))
                .cursor_default()
                .on_click(move |e, w, cx| cb(e, w, cx))
                .when(selected, |d| {
                    d.child(icon("icons/check.svg", 11.0, tint_fg))
                })
                .when(!selected && recommended, |d| {
                    d.child(icon("icons/sparkles.svg", 10.5, p.mod_fg))
                })
                .child(
                    div()
                        .text_size(px(FONT_XS))
                        .font_weight(if selected || recommended {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(rgb(if selected {
                            tint_fg
                        } else if recommended {
                            p.mod_fg
                        } else {
                            p.text_pri
                        }))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_family("Cascadia Mono")
                        .text_color(rgb(p.text_muted))
                        .child(shortcut),
                )
        };

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            // 1. TOP TOOLBAR: File path, resolved count, Base toggle, Undo, Accept All (confirm), Mark Resolved (disabled until ALL chosen)
            .child(
                div()
                    .h(px(42.0))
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
                            .min_w_0()
                            .overflow_hidden()
                            .child(icon(if all_resolved { "icons/check-circle.svg" } else { "icons/alert.svg" }, 13.0, if all_resolved { p.add_fg } else { p.del_fg }))
                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(dir_str))
                            .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(name.to_string()))
                            .when(self.current_conflict.is_some() && total > 0, |d| {
                                d.child(pill_badge(
                                    format!("{resolved_n}/{total} resolved"),
                                    if all_resolved { p.add_fg } else { p.mod_fg },
                                    if all_resolved { p.add_bg } else { p.mod_bg },
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .flex_shrink_0()
                            // Base toggle button
                            .child(
                                div()
                                    .id("cf_toggle_base")
                                    .h(px(26.0))
                                    .px(px(8.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if show_base { p.accent_bg } else { p.bg_elevated }))
                                    .border_1()
                                    .border_color(rgb(if show_base { p.accent } else { p.border }))
                                    .hover(|s| s.bg(rgb(if show_base { p.accent_bg } else { p.bg_hover })))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(if show_base { p.accent } else { p.text_sec }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.conflict_show_base = !this.conflict_show_base;
                                        cx.notify();
                                    }))
                                    .child("Base"),
                            )
                            // Undo last choice button
                            .child(
                                div()
                                    .id("cf_undo")
                                    .h(px(26.0))
                                    .px(px(8.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_elevated))
                                    .border_1()
                                    .border_color(rgb(if can_undo { p.border } else { p.border_subtle }))
                                    .when(can_undo, |d| d.hover(|s| s.bg(rgb(p.bg_hover))).cursor_default())
                                    .when(!can_undo, |d| d.opacity(0.45))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(if can_undo { p.text_pri } else { p.text_muted }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_conflict_choice(cx);
                                    }))
                                    .child(icon("icons/undo.svg", 11.5, if can_undo { p.text_sec } else { p.text_muted }))
                                    .child("Undo"),
                            )
                            .child(
                                secondary_btn("cf_all_ours", "All Yours…", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = Some(Modal::ConfirmAcceptAllConflicts {
                                            path: path_ours.clone(),
                                            mode: "ours",
                                            count: total,
                                        });
                                        cx.notify();
                                    })),
                            )
                            .child(
                                secondary_btn("cf_all_theirs", "All Incoming…", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = Some(Modal::ConfirmAcceptAllConflicts {
                                            path: path_theirs.clone(),
                                            mode: "theirs",
                                            count: total,
                                        });
                                        cx.notify();
                                    })),
                            )
                            .child(
                                primary_btn("cf_mark_res", "Mark Resolved", all_resolved && !self.busy, &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if all_resolved && !this.busy {
                                            this.do_mark_conflict_resolved_all();
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child({
                                let p_mt = path_open.clone();
                                secondary_btn("cf_mergetool", "Mergetool", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(ref repo) = this.repo_path {
                                            if let Err(e) = git_ops::open_external_mergetool(repo, &p_mt) {
                                                this.show_error(e);
                                            }
                                        }
                                        cx.notify();
                                    }))
                            })
                            .child(
                                icon_btn("cf_open_ed", false, &p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_commit_file_in_editor(&path_open);
                                        cx.notify();
                                    }))
                                    .child(icon("icons/external.svg", 13.0, p.text_sec)),
                            ),
                    ),
            )
            // 2. BODY
            .child(if self.conflict_loading {
                render_diff_empty_state("icons/clock.svg", "Parsing conflicts…", "", p.accent, &p)
            } else if let Some(ref err) = self.conflict_error {
                render_diff_empty_state("icons/alert.svg", "Could not read conflicted file", err.clone(), p.del_fg, &p)
            } else if let Some(cf) = self.current_conflict.as_ref() {
                if cf.blocks.is_empty() {
                    let path_stage = cf.path.clone();
                    div()
                        .flex_1().flex().flex_col().items_center().justify_center().gap(px(SPACE_3)).p(px(24.0))
                        .child(icon("icons/check-circle.svg", 28.0, p.add_fg))
                        .child(div().text_size(px(FONT_MD)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("All conflict markers resolved"))
                        .child(primary_btn("cf_stage_done", "Mark Resolved & Stage", true, &p).on_click(cx.listener(move |this, _, _, cx| {
                            this.do_resolve_conflict_file(path_stage.clone(), "mark");
                            cx.notify();
                        })))
                        .into_any_element()
                } else {
                    let active_idx = self.conflict_active_idx.min(cf.blocks.len() - 1);
                    let blk = &cf.blocks[active_idx];
                    let active_choice = self.conflict_choices.get(active_idx).copied().unwrap_or(ConflictBlockChoice::Unresolved);
                    let can_prev = active_idx > 0;
                    let can_next = active_idx + 1 < total;
                    let next_unresolved_idx = self
                        .conflict_choices
                        .iter()
                        .enumerate()
                        .find(|(i, c)| *i != active_idx && **c == ConflictBlockChoice::Unresolved)
                        .map(|(i, _)| i);

                    let diag = git_ops::diagnose_conflict_block(blk);
                    let rec_both = active_choice == ConflictBlockChoice::Unresolved
                        && diag.recommendation == oxide_core::ConflictRecommendation::Both;
                    let rec_yours = active_choice == ConflictBlockChoice::Unresolved
                        && diag.recommendation == oxide_core::ConflictRecommendation::Yours;

                    let ours_lbl = git_ops::short_conflict_label(&blk.ours_label);
                    let theirs_lbl = git_ops::short_conflict_label(&blk.theirs_label);
                    let base_lbl = git_ops::short_conflict_label(&blk.base_label);

                    let ours_set: std::collections::HashSet<&str> = blk
                        .ours
                        .lines()
                        .map(|l| l.trim())
                        .filter(|l| !l.is_empty())
                        .collect();
                    let theirs_set: std::collections::HashSet<&str> = blk
                        .theirs
                        .lines()
                        .map(|l| l.trim())
                        .filter(|l| !l.is_empty())
                        .collect();

                    // 3 lines of unchanged context BEFORE and AFTER the conflict
                    let ctx_start = blk.start_line.saturating_sub(3);
                    let ctx_before: Vec<(usize, String)> = (ctx_start..blk.start_line)
                        .filter_map(|li| cf.lines.get(li).map(|s| (li + 1, s.clone())))
                        .collect();
                    let ctx_end = (blk.end_line + 4).min(cf.lines.len());
                    let ctx_after: Vec<(usize, String)> = ((blk.end_line + 1)..ctx_end)
                        .filter_map(|li| cf.lines.get(li).map(|s| (li + 1, s.clone())))
                        .collect();

                    // Dedent visually so deeply indented code has NO wasted left padding (saved text stays untouched!)
                    let all_disp_lines: Vec<&str> = blk
                        .ours
                        .lines()
                        .chain(blk.theirs.lines())
                        .chain(blk.base.lines())
                        .chain(ctx_before.iter().map(|(_, s)| s.as_str()))
                        .chain(ctx_after.iter().map(|(_, s)| s.as_str()))
                        .collect();
                    let indent = Self::common_indent_len(&all_disp_lines);

                    const MAX_CONFLICT_LINES: usize = 500;
                    let render_code_lines = |raw_lines: Vec<(usize, &str)>, bg_col: u32, default_fg: u32, diff_against: Option<&std::collections::HashSet<&str>>, accent_col: u32, diff_tint: u32| {
                        let total_lines = raw_lines.len();
                        let hidden_lines = total_lines.saturating_sub(MAX_CONFLICT_LINES);
                        div()
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .bg(rgb(bg_col))
                            .font_family("Cascadia Mono")
                            .text_size(px(FONT_XS + 0.5))
                            .flex()
                            .flex_col()
                            .children(raw_lines.into_iter().take(MAX_CONFLICT_LINES).map(|(ln_no, txt)| {
                                let trimmed_key = txt.trim();
                                let is_diff = diff_against
                                    .map(|other| !trimmed_key.is_empty() && !other.contains(trimmed_key))
                                    .unwrap_or(false);
                                let row_bg = if is_diff { diff_tint } else { bg_col };
                                let row_fg = if is_diff { default_fg } else if diff_against.is_some() { p.text_sec } else { default_fg };
                                let dedented = Self::dedent_line(txt, indent);
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .h(px(20.0))
                                    .bg(rgb(row_bg))
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    // 3 px left diff bar for lines unique to this side
                                    .child(
                                        div()
                                            .w(px(3.0))
                                            .h_full()
                                            .flex_shrink_0()
                                            .when(is_diff, |d| d.bg(rgb(accent_col))),
                                    )
                                    .child(
                                        div()
                                            .w(px(36.0))
                                            .pr(px(6.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .justify_end()
                                            .text_size(px(10.5))
                                            .text_color(rgb(if is_diff { accent_col } else { p.text_muted }))
                                            .child(format!("{ln_no}")),
                                    )
                                    // Fixed-clip text wrapper so long lines NEVER bleed across the divider
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .pr(px(8.0))
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .child(crate::diff_view::render_highlighted_text(dedented, None, row_bg, row_fg, lang, &p)),
                                    )
                            }))
                            .when(hidden_lines > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .bg(rgb(p.bg_panel))
                                        .border_t_1()
                                        .border_color(rgb(p.border_subtle))
                                        .text_size(px(10.5))
                                        .text_color(rgb(p.text_muted))
                                        .child(format!("… {hidden_lines} more lines hidden — open in editor or Mergetool to view all")),
                                )
                            })
                    };

                    let ours_raw: Vec<(usize, &str)> = blk
                        .ours
                        .lines()
                        .enumerate()
                        .map(|(i, s)| (blk.start_line + 2 + i, s))
                        .collect();
                    let theirs_base_ln = blk
                        .end_line
                        .saturating_sub(blk.theirs.lines().count())
                        + 1;
                    let theirs_raw: Vec<(usize, &str)> = blk
                        .theirs
                        .lines()
                        .enumerate()
                        .map(|(i, s)| (theirs_base_ln + i, s))
                        .collect();
                    let base_raw: Vec<(usize, &str)> = blk
                        .base
                        .lines()
                        .enumerate()
                        .map(|(i, s)| (i + 1, s))
                        .collect();
                    let ctx_b_refs: Vec<(usize, &str)> = ctx_before.iter().map(|(n, s)| (*n, s.as_str())).collect();
                    let ctx_a_refs: Vec<(usize, &str)> = ctx_after.iter().map(|(n, s)| (*n, s.as_str())).collect();

                    let ours_line_badge = if diag.ours_lines == 1 {
                        "1 line".to_string()
                    } else {
                        format!("{} lines", diag.ours_lines)
                    };
                    let theirs_line_badge = if diag.theirs_lines == 1 {
                        "1 line".to_string()
                    } else {
                        format!("{} lines", diag.theirs_lines)
                    };
                    let base_line_badge = if base_raw.len() == 1 {
                        "1 line".to_string()
                    } else {
                        format!("{} lines", base_raw.len())
                    };

                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        // Navigation & per-block neutral choice strip (pinned above scrollable body)
                        .child(
                            div()
                                .h(px(40.0))
                                .px(px(SPACE_3))
                                .bg(rgb(p.bg_canvas))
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
                                        .child(
                                            div()
                                                .id("cf_prev")
                                                .h(px(24.0)).px(px(7.0)).rounded(px(R_SM))
                                                .bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                .when(can_prev, |d| d.hover(|s| s.bg(rgb(p.bg_hover))).cursor_default())
                                                .when(!can_prev, |d| d.opacity(0.4))
                                                .flex().items_center().gap(px(3.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_pri))
                                                .on_click(cx.listener(|this, _, _, cx| this.conflict_nav(-1, cx)))
                                                .child(icon("icons/chevron-up.svg", 11.0, p.text_sec))
                                                .child("Prev"),
                                        )
                                        .child(
                                            pill_badge(
                                                format!("Conflict {} of {total}", active_idx + 1),
                                                if active_choice == ConflictBlockChoice::Unresolved { p.del_fg } else { p.add_fg },
                                                if active_choice == ConflictBlockChoice::Unresolved { p.del_bg } else { p.add_bg },
                                            ),
                                        )
                                        .child(
                                            div()
                                                .id("cf_next")
                                                .h(px(24.0)).px(px(7.0)).rounded(px(R_SM))
                                                .bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                .when(can_next, |d| d.hover(|s| s.bg(rgb(p.bg_hover))).cursor_default())
                                                .when(!can_next, |d| d.opacity(0.4))
                                                .flex().items_center().gap(px(3.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_pri))
                                                .on_click(cx.listener(|this, _, _, cx| this.conflict_nav(1, cx)))
                                                .child("Next")
                                                .child(icon("icons/chevron-down.svg", 11.0, p.text_sec)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(FONT_XS))
                                                .text_color(rgb(p.text_muted))
                                                .child(format!("lines {}–{}  ·  [ / ]", blk.start_line + 1, blk.end_line + 1)),
                                        ),
                                )
                                // Action buttons — labels match pane headers ("Yours" / "Incoming" / "Both")
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(choice_btn("cb_ours", "Accept Yours", "⇧^O", active_choice == ConflictBlockChoice::Ours, rec_yours, p.add_fg, p.add_bg, Box::new(cx.listener(|this, _, _, cx| this.apply_conflict_choice(ConflictBlockChoice::Ours, cx)))))
                                        .child(choice_btn("cb_theirs", "Accept Incoming", "⇧^T", active_choice == ConflictBlockChoice::Theirs, false, p.accent, p.accent_bg, Box::new(cx.listener(|this, _, _, cx| this.apply_conflict_choice(ConflictBlockChoice::Theirs, cx)))))
                                        .child(choice_btn("cb_both", "Accept Both", "⇧^B", active_choice == ConflictBlockChoice::Both, rec_both, p.mod_fg, p.mod_bg, Box::new(cx.listener(|this, _, _, cx| this.apply_conflict_choice(ConflictBlockChoice::Both, cx))))),
                                ),
                        )
                        // Main SCROLLABLE content: Diagnosis -> Context Before -> Yours | (Base) | Incoming -> Editable Result -> Context After
                        .child(
                            div()
                                .id("cf_body_scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(12.0))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                // Plain-English conflict diagnosis banner
                                .child(if active_choice == ConflictBlockChoice::Unresolved {
                                    let (bar_col, bg_col, ic_path) = match diag.kind {
                                        oxide_core::ConflictKind::BothAddedDifferent
                                        | oxide_core::ConflictKind::YoursDeletedIncomingChanged
                                        | oxide_core::ConflictKind::IncomingDeletedYoursChanged => (p.mod_fg, p.mod_bg, "icons/info.svg"),
                                        oxide_core::ConflictKind::Identical => (p.add_fg, p.add_bg, "icons/check-circle.svg"),
                                        oxide_core::ConflictKind::BothModified => (p.accent, p.accent_bg, "icons/info.svg"),
                                    };
                                    div()
                                        .id("cf_diagnosis_banner")
                                        .w_full()
                                        .flex_shrink_0()
                                        .rounded(px(R_MD))
                                        .bg(rgb(bg_col))
                                        .border_1()
                                        .border_color(rgb(p.border_subtle))
                                        .overflow_hidden()
                                        .flex()
                                        .items_stretch()
                                        .child(div().w(px(3.0)).flex_shrink_0().bg(rgb(bar_col)))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .px(px(10.0))
                                                .py(px(8.0))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .child(icon(ic_path, 13.0, bar_col))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(FONT_XS + 0.5))
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(p.text_pri))
                                                                        .child(diag.headline.clone()),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_sec))
                                                                .whitespace_normal()
                                                                .child(diag.detail.clone()),
                                                        )
                                                        .when_some(self.conflict_ai_explanation.clone(), |dd, ai_exp| {
                                                            dd.child(
                                                                div()
                                                                    .mt(px(4.0))
                                                                    .px(px(8.0))
                                                                    .py(px(5.0))
                                                                    .rounded(px(R_SM))
                                                                    .bg(rgb(p.bg_panel))
                                                                    .border_1()
                                                                    .border_color(rgb(p.border_subtle))
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(4.0))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap(px(6.0))
                                                                            .child(pill_badge("AI", p.accent, p.accent_bg))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap(px(6.0))
                                                                                    .child(
                                                                                        div()
                                                                                            .id("cf_ai_not_helpful")
                                                                                            .text_size(px(10.0))
                                                                                            .text_color(rgb(p.text_muted))
                                                                                            .cursor_default()
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.ai_not_helpful_count += 1;
                                                                                                this.conflict_ai_explanation = None;
                                                                                                this.set_toast("Dismissed — noted locally (nothing sent).", false);
                                                                                                cx.notify();
                                                                                            }))
                                                                                            .child("Not helpful"),
                                                                                    )
                                                                                    .child(
                                                                                        div()
                                                                                            .id("cf_ai_dismiss")
                                                                                            .text_size(px(10.0))
                                                                                            .text_color(rgb(p.text_muted))
                                                                                            .cursor_default()
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.conflict_ai_explanation = None;
                                                                                                cx.notify();
                                                                                            }))
                                                                                            .child("Dismiss"),
                                                                                    ),
                                                                            ),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .text_size(px(FONT_XS))
                                                                            .text_color(rgb(p.text_pri))
                                                                            .whitespace_normal()
                                                                            .child(strip_inline_md(&ai_exp)),
                                                                    ),
                                                            )
                                                        })
                                                        .when_some(self.conflict_pending_ai_draft.clone(), |dd, (blk_ix, draft_txt)| {
                                                            let apply_txt = draft_txt.clone();
                                                            dd.child(
                                                                div()
                                                                    .mt(px(4.0))
                                                                    .p(px(8.0))
                                                                    .rounded(px(R_SM))
                                                                    .bg(rgb(p.bg_panel))
                                                                    .border_1()
                                                                    .border_color(rgb(p.accent))
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(5.0))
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
                                                                                    .child(pill_badge("AI DRAFT PREVIEW", p.accent, p.accent_bg))
                                                                                    .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("Block #{}", blk_ix + 1))),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap(px(5.0))
                                                                                    .child(secondary_btn("cf_draft_discard", "Discard", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                                                                        this.conflict_pending_ai_draft = None;
                                                                                        cx.notify();
                                                                                    })))
                                                                                    .child(primary_btn("cf_draft_apply", "Apply draft", true, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                        if blk_ix < this.conflict_choices.len() {
                                                                                            if this.conflict_undo_stack.len() >= 64 {
                                                                                                this.conflict_undo_stack.remove(0);
                                                                                            }
                                                                                            this.conflict_undo_stack.push((
                                                                                                blk_ix,
                                                                                                this.conflict_choices[blk_ix],
                                                                                                this.conflict_results[blk_ix].clone(),
                                                                                            ));
                                                                                            this.conflict_active_idx = blk_ix;
                                                                                            this.conflict_choices[blk_ix] = ConflictBlockChoice::Manual;
                                                                                            this.conflict_results[blk_ix] = apply_txt.clone();
                                                                                            if let (Some(repo), Some(cf)) = (this.repo_path.as_ref(), this.current_conflict.as_ref()) {
                                                                                                git_ops::save_conflict_draft(repo, &cf.path, &this.conflict_results.join("\n<<<OXIDE_BLK>>>\n"));
                                                                                            }
                                                                                            this.sync_result_input_from_active(cx);
                                                                                            this.rebuild_file_items();
                                                                                            this.set_toast("Applied AI merge draft — click Undo to revert.", false);
                                                                                        }
                                                                                        this.conflict_pending_ai_draft = None;
                                                                                        cx.notify();
                                                                                    }))),
                                                                            ),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .max_h(px(120.0))
                                                                            .overflow_hidden()
                                                                            .font_family("Cascadia Mono")
                                                                            .text_size(px(10.5))
                                                                            .text_color(rgb(p.text_pri))
                                                                            .whitespace_normal()
                                                                            .child(draft_txt),
                                                                    ),
                                                            )
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .when(rec_both, |d| {
                                                            d.child(
                                                                div()
                                                                    .id("cf_diag_accept_both")
                                                                    .flex_shrink_0()
                                                                    .h(px(26.0))
                                                                    .px(px(10.0))
                                                                    .rounded(px(R_MD))
                                                                    .bg(rgb(p.bg_elevated))
                                                                    .border_1()
                                                                    .border_color(rgb(p.mod_fg))
                                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(5.0))
                                                                    .cursor_default()
                                                                    .text_size(px(FONT_XS))
                                                                    .font_weight(FontWeight::SEMIBOLD)
                                                                    .text_color(rgb(p.mod_fg))
                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                        this.apply_conflict_choice(ConflictBlockChoice::Both, cx);
                                                                    }))
                                                                    .child(icon("icons/sparkles.svg", 11.0, p.mod_fg))
                                                                    .child("Accept Both"),
                                                            )
                                                        })
                                                        .when(self.config.ai.is_enabled(), |d| {
                                                            d.child(
                                                                div()
                                                                    .id("cf_ai_explain")
                                                                    .h(px(26.0))
                                                                    .px(px(8.0))
                                                                    .rounded(px(R_MD))
                                                                    .bg(rgb(p.bg_elevated))
                                                                    .border_1()
                                                                    .border_color(rgb(p.border))
                                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(4.0))
                                                                    .cursor_default()
                                                                    .text_size(px(FONT_XS))
                                                                    .text_color(rgb(p.text_pri))
                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                        this.do_ai_conflict_action(true, cx);
                                                                    }))
                                                                    .child(icon("icons/info.svg", 11.0, p.accent))
                                                                    .child("Explain"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("cf_ai_merge")
                                                                    .h(px(26.0))
                                                                    .px(px(8.0))
                                                                    .rounded(px(R_MD))
                                                                    .bg(rgb(p.accent_bg))
                                                                    .border_1()
                                                                    .border_color(rgb(p.accent))
                                                                    .hover(|s| s.opacity(0.9))
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(4.0))
                                                                    .cursor_default()
                                                                    .text_size(px(FONT_XS))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(rgb(p.accent))
                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                        this.do_ai_conflict_action(false, cx);
                                                                    }))
                                                                    .child(icon("icons/sparkles.svg", 11.0, p.accent))
                                                                    .child(if self.ai_busy { "Drafting…" } else { "Draft merge" }),
                                                            )
                                                        }),
                                                ),
                                        )
                                        .into_any_element()
                                } else {
                                    let chosen_txt = match active_choice {
                                        ConflictBlockChoice::Ours => "Resolved using Yours — check the Result preview below.",
                                        ConflictBlockChoice::Theirs => "Resolved using Incoming — check the Result preview below.",
                                        ConflictBlockChoice::Both => "Resolved by keeping Both sides — check the Result preview below.",
                                        ConflictBlockChoice::Manual => "Resolved with a custom edit — check the Result preview below.",
                                        ConflictBlockChoice::Unresolved => "",
                                    };
                                    div()
                                        .id("cf_diagnosis_banner")
                                        .w_full()
                                        .flex_shrink_0()
                                        .rounded(px(R_MD))
                                        .bg(rgb(p.add_bg))
                                        .border_1()
                                        .border_color(rgb(p.border_subtle))
                                        .overflow_hidden()
                                        .flex()
                                        .items_stretch()
                                        .child(div().w(px(3.0)).flex_shrink_0().bg(rgb(p.add_fg)))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .px(px(10.0))
                                                .py(px(7.0))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .child(icon("icons/check-circle.svg", 13.0, p.add_fg))
                                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(chosen_txt)),
                                                )
                                                .when_some(next_unresolved_idx, |d, next_i| {
                                                    d.child(
                                                        div()
                                                            .id("cf_jump_next_unres")
                                                            .flex_shrink_0()
                                                            .h(px(24.0))
                                                            .px(px(8.0))
                                                            .rounded(px(R_SM))
                                                            .bg(rgb(p.bg_elevated))
                                                            .border_1()
                                                            .border_color(rgb(p.add_fg))
                                                            .hover(|s| s.bg(rgb(p.bg_hover)))
                                                            .flex()
                                                            .items_center()
                                                            .cursor_default()
                                                            .text_size(px(FONT_XS))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(p.add_fg))
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.conflict_active_idx = next_i;
                                                                this.sync_result_input_from_active(cx);
                                                                cx.notify();
                                                            }))
                                                            .child(format!("Next unresolved ({}/{total})", next_i + 1)),
                                                    )
                                                }),
                                        )
                                        .into_any_element()
                                })
                                // Context BEFORE (3 unchanged lines)
                                .when(!ctx_b_refs.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .rounded(px(R_MD))
                                            .border_1()
                                            .border_color(rgb(p.border_subtle))
                                            .overflow_hidden()
                                            .child(render_code_lines(ctx_b_refs, p.bg_panel, p.text_muted, None, p.text_muted, p.bg_panel)),
                                    )
                                })
                                // Side-by-side YOURS | (BASE) | INCOMING
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .rounded(px(R_MD))
                                        .border_1()
                                        .border_color(rgb(p.border))
                                        .overflow_hidden()
                                        .flex()
                                        .child(
                                            div().flex_1().min_w_0().overflow_hidden().flex().flex_col()
                                                .child(
                                                    div()
                                                        .px(px(8.0)).py(px(5.0))
                                                        .bg(rgb(if active_choice == ConflictBlockChoice::Ours { p.add_bg } else { p.bg_panel }))
                                                        .border_b_1().border_color(rgb(p.border_subtle))
                                                        .flex().items_center().justify_between().gap(px(6.0))
                                                        .overflow_hidden()
                                                        .child(
                                                            div().min_w_0().truncate().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.add_fg))
                                                                .child(format!("Yours ({ours_lbl})")),
                                                        )
                                                        .child(
                                                            div().flex_shrink_0().flex().items_center().gap(px(4.0))
                                                                .when(diag.unique_ours_lines > 0 && diag.shared_lines > 0, |dd| {
                                                                    dd.child(pill_badge(format!("{} differ", diag.unique_ours_lines), p.add_fg, p.add_bg))
                                                                })
                                                                .child(pill_badge(ours_line_badge, p.text_muted, p.bg_elevated)),
                                                        ),
                                                )
                                                .child(if ours_raw.is_empty() {
                                                    div().p(px(10.0)).bg(rgb(p.bg_canvas)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("(Removed on your branch)").into_any_element()
                                                } else {
                                                    render_code_lines(ours_raw, p.bg_canvas, p.text_pri, Some(&theirs_set), p.add_fg, p.add_bg).into_any_element()
                                                }),
                                        )
                                        .when(show_base, |d| {
                                            d.child(div().w(px(1.0)).flex_shrink_0().bg(rgb(p.border_subtle)))
                                                .child(
                                                    div().flex_1().min_w_0().overflow_hidden().flex().flex_col()
                                                        .child(
                                                            div()
                                                                .px(px(8.0)).py(px(5.0))
                                                                .bg(rgb(p.bg_panel))
                                                                .border_b_1().border_color(rgb(p.border_subtle))
                                                                .flex().items_center().justify_between().gap(px(6.0))
                                                                .overflow_hidden()
                                                                .child(
                                                                    div().min_w_0().truncate().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.mod_fg))
                                                                        .child(if base_lbl.is_empty() { "Base (no ancestor)".to_string() } else { format!("Base ({base_lbl})") }),
                                                                )
                                                                .when(!base_raw.is_empty(), |dd| dd.child(pill_badge(base_line_badge, p.text_muted, p.bg_elevated))),
                                                        )
                                                        .child(if base_raw.is_empty() {
                                                            div().p(px(10.0)).bg(rgb(p.bg_canvas)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No common ancestor lines recorded for this conflict.").into_any_element()
                                                        } else {
                                                            render_code_lines(base_raw, p.bg_canvas, p.text_sec, None, p.mod_fg, p.mod_bg).into_any_element()
                                                        }),
                                                )
                                        })
                                        .child(div().w(px(1.0)).flex_shrink_0().bg(rgb(p.border_subtle)))
                                        .child(
                                            div().flex_1().min_w_0().overflow_hidden().flex().flex_col()
                                                .child(
                                                    div()
                                                        .px(px(8.0)).py(px(5.0))
                                                        .bg(rgb(if active_choice == ConflictBlockChoice::Theirs { p.accent_bg } else { p.bg_panel }))
                                                        .border_b_1().border_color(rgb(p.border_subtle))
                                                        .flex().items_center().justify_between().gap(px(6.0))
                                                        .overflow_hidden()
                                                        .child(
                                                            div().min_w_0().truncate().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.accent))
                                                                .child(format!("Incoming ({theirs_lbl})")),
                                                        )
                                                        .child(
                                                            div().flex_shrink_0().flex().items_center().gap(px(4.0))
                                                                .when(diag.unique_theirs_lines > 0 && diag.shared_lines > 0, |dd| {
                                                                    dd.child(pill_badge(format!("{} differ", diag.unique_theirs_lines), p.accent, p.accent_bg))
                                                                })
                                                                .child(pill_badge(theirs_line_badge, p.text_muted, p.bg_elevated)),
                                                        ),
                                                )
                                                .child(if theirs_raw.is_empty() {
                                                    div().p(px(10.0)).bg(rgb(p.bg_canvas)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("(Removed in incoming changes)").into_any_element()
                                                } else {
                                                    render_code_lines(theirs_raw, p.bg_canvas, p.text_pri, Some(&ours_set), p.accent, p.accent_bg).into_any_element()
                                                }),
                                        ),
                                )
                                // EDITABLE RESULT PANE directly below Yours & Incoming
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .rounded(px(R_MD))
                                        .border_1()
                                        .border_color(rgb(if active_choice == ConflictBlockChoice::Unresolved { p.border } else { p.accent }))
                                        .bg(rgb(p.bg_panel))
                                        .overflow_hidden()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .px(px(8.0)).py(px(5.0))
                                                .border_b_1().border_color(rgb(p.border_subtle))
                                                .flex().items_center().justify_between()
                                                .child(
                                                    div().flex().items_center().gap(px(6.0))
                                                        .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("RESULT (editable)"))
                                                        .child(pill_badge(
                                                            match active_choice {
                                                                ConflictBlockChoice::Unresolved => "Unresolved",
                                                                ConflictBlockChoice::Ours => "Yours",
                                                                ConflictBlockChoice::Theirs => "Incoming",
                                                                ConflictBlockChoice::Both => "Both",
                                                                ConflictBlockChoice::Manual => "Edited manually",
                                                            },
                                                            if active_choice == ConflictBlockChoice::Unresolved { p.text_muted } else { p.add_fg },
                                                            if active_choice == ConflictBlockChoice::Unresolved { p.bg_elevated } else { p.add_bg },
                                                        )),
                                                )
                                                .child(
                                                    div().flex().items_center().gap(px(8.0))
                                                        .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child("Saved only when you click Mark Resolved"))
                                                        .when(self.config.ui_mode == UiMode::Advanced, |d| {
                                                            d.child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("· {:.1} ms", self.conflict_parse_ms)))
                                                        }),
                                                ),
                                        )
                                        .child(div().p(px(6.0)).child(self.conflict_result_input.clone())),
                                )
                                // Context AFTER (3 unchanged lines)
                                .when(!ctx_a_refs.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .rounded(px(R_MD))
                                            .border_1()
                                            .border_color(rgb(p.border_subtle))
                                            .overflow_hidden()
                                            .child(render_code_lines(ctx_a_refs, p.bg_panel, p.text_muted, None, p.text_muted, p.bg_panel)),
                                    )
                                }),
                        )
                        .into_any_element()
                }
            } else {
                render_diff_empty_state("icons/file-diff.svg", "Select a conflict file", "", p.text_muted, &p)
            })
    }

    fn render_diff_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(ref entry) = self.selected_file else {
            return self.render_dashboard(cx).into_any_element();
        };
        if entry.status == FileStatusKind::Conflict {
            return self.render_conflict_resolver(entry, cx).into_any_element();
        }
        let (dir, name) = split_display_path(&entry.path);
        let dir_str = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let name_str = name.to_string();
        let e_stage = entry.clone();
        let e_disc = entry.clone();

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            .child(
                // Clean diff header (no noisy backend labels!)
                div()
                    .h(px(40.0))
                    .px(px(SPACE_3))
                    .bg(rgb(p.bg_panel))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_2))
                    .overflow_hidden()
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
                                            .text_size(px(FONT_SM))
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
                            .when_some(self.current_diff.as_ref(), |d, diff| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .font_family("Cascadia Mono")
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.add_fg))
                                        .child(format!("+{}", diff.additions)),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .font_family("Cascadia Mono")
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.del_fg))
                                        .child(format!("-{}", diff.deletions)),
                                )
                            })
                            .when_some(self.diff_line_ending, |d, eol| {
                                d.child(pill_badge(
                                    eol,
                                    if eol == "Mixed" {
                                        p.mod_fg
                                    } else {
                                        p.text_muted
                                    },
                                    if eol == "Mixed" {
                                        p.mod_bg
                                    } else {
                                        p.bg_elevated
                                    },
                                ))
                            })
                            .when_some(self.diff_encoding, |d, enc| {
                                d.child(pill_badge(enc, p.mod_fg, p.mod_bg))
                            })
                            .when_some(self.preview_doc_badge.clone(), |d, (rp, summary, txt)| {
                                d.child(
                                    div()
                                        .id("diff_preview_btn")
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(R_SM))
                                        .bg(rgb(p.accent_bg))
                                        .border_1()
                                        .border_color(rgb(p.accent))
                                        .text_size(px(10.0))
                                        .text_color(rgb(p.accent))
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.modal = Some(Modal::FilePreview {
                                                rel_path: rp.clone(),
                                                content: txt.clone(),
                                            });
                                            cx.notify();
                                        }))
                                        .child(format!("Preview · {summary}")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_2))
                            .flex_shrink_0()
                            // Ignore whitespace (-w) toggle
                            .when_some(self.current_diff.as_ref(), |d, diff| {
                                let mut txt = String::new();
                                for l in &diff.lines {
                                    txt.push_str(&l.text);
                                    txt.push('\n');
                                }
                                d.child(
                                    icon_btn("diff_copy_btn", false, &p)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                                txt.clone(),
                                            ));
                                            this.set_toast("Copied diff to clipboard", false);
                                            cx.notify();
                                        }))
                                        .child(icon("icons/copy.svg", 12.0, p.text_sec)),
                                )
                                .when(
                                    self.config.ai.is_enabled(),
                                    |dd| {
                                        dd.child(
                                            div()
                                                .id("diff_ai_explain_btn")
                                                .h(px(26.0))
                                                .px(px(7.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.accent_bg))
                                                .border_1()
                                                .border_color(rgb(p.accent))
                                                .hover(|s| s.opacity(0.9))
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .text_size(px(10.5))
                                                .text_color(rgb(p.accent))
                                                .cursor_default()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.do_ai_explain_selected_diff(cx);
                                                }))
                                                .child(icon("icons/sparkles.svg", 11.0, p.accent))
                                                .child("Explain"),
                                        )
                                        .child(
                                            div()
                                                .id("diff_ai_ask_btn")
                                                .h(px(26.0))
                                                .px(px(7.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_elevated))
                                                .border_1()
                                                .border_color(rgb(p.border))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .text_size(px(10.5))
                                                .text_color(rgb(p.text_pri))
                                                .cursor_default()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.open_ai_ask_modal(cx);
                                                }))
                                                .child(icon("icons/sparkles.svg", 11.0, p.accent))
                                                .child("Ask"),
                                        )
                                    },
                                )
                            })
                            .child(
                                div()
                                    .id("diff_ws_btn")
                                    .h(px(26.0))
                                    .px(px(7.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if self.ignore_whitespace {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.ignore_whitespace {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .hover(|s| {
                                        s.bg(rgb(if self.ignore_whitespace {
                                            p.accent_bg
                                        } else {
                                            p.bg_hover
                                        }))
                                    })
                                    .flex()
                                    .items_center()
                                    .font_family("Cascadia Mono")
                                    .text_size(px(10.5))
                                    .text_color(rgb(if self.ignore_whitespace {
                                        p.accent
                                    } else {
                                        p.text_muted
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ignore_whitespace = !this.ignore_whitespace;
                                        if let Some(sel) = this.selected_file.clone() {
                                            this.select_file(sel, cx);
                                        }
                                        cx.notify();
                                    }))
                                    .child("-w"),
                            )
                            // Show whitespace (· / →) toggle
                            .child(
                                div()
                                    .id("diff_show_ws_btn")
                                    .h(px(26.0))
                                    .px(px(6.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if self.show_whitespace {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.show_whitespace {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .flex()
                                    .items_center()
                                    .font_family("Cascadia Mono")
                                    .text_size(px(11.0))
                                    .text_color(rgb(if self.show_whitespace {
                                        p.accent
                                    } else {
                                        p.text_muted
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_whitespace = !this.show_whitespace;
                                        this.config.diff_show_whitespace = this.show_whitespace;
                                        this.config.save();
                                        cx.notify();
                                    }))
                                    .child("·→"),
                            )
                            // Word wrap toggle
                            .child(
                                div()
                                    .id("diff_wrap_btn")
                                    .h(px(26.0))
                                    .px(px(6.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if self.diff_word_wrap {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.diff_word_wrap {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.5))
                                    .text_color(rgb(if self.diff_word_wrap {
                                        p.accent
                                    } else {
                                        p.text_muted
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.diff_word_wrap = !this.diff_word_wrap;
                                        this.config.diff_word_wrap = this.diff_word_wrap;
                                        this.config.save();
                                        cx.notify();
                                    }))
                                    .child("Wrap"),
                            )
                            // Context lines toggle (U3 / U10 / All)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .p(px(2.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(p.bg_elevated))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .children(
                                        [(3u32, "3"), (10, "10"), (9999, "All")].into_iter().map(
                                            |(c, lbl)| {
                                                let active = self.diff_context_lines == c;
                                                div()
                                                    .id(("dctx", c as usize))
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(3.0))
                                                    .bg(if active {
                                                        rgb(p.accent_bg)
                                                    } else {
                                                        rgba(TRANSPARENT)
                                                    })
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(10.0))
                                                    .text_color(rgb(if active {
                                                        p.accent
                                                    } else {
                                                        p.text_muted
                                                    }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.diff_context_lines = c;
                                                        if let Some(sel) =
                                                            this.selected_file.clone()
                                                        {
                                                            this.select_file(sel, cx);
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            },
                                        ),
                                    ),
                            )
                            // Ctrl+F Find in Diff toggle
                            .child(
                                icon_btn("diff_find_btn", self.diff_search_open, &p)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.diff_search_open = !this.diff_search_open;
                                        if this.diff_search_open {
                                            let fh = this
                                                .diff_search_input
                                                .read(cx)
                                                .focus_handle
                                                .clone();
                                            fh.focus(window, cx);
                                        }
                                        cx.notify();
                                    }))
                                    .child(icon(
                                        "icons/search.svg",
                                        12.5,
                                        if self.diff_search_open {
                                            p.accent
                                        } else {
                                            p.text_sec
                                        },
                                    )),
                            )
                            .when(self.current_diff.is_some(), |d| {
                                let rel_gh = entry.path.clone();
                                d.child(
                                    icon_btn("diff_copy_patch", false, &p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(ref df) = this.current_diff {
                                                let patch = Self::format_diff_patch(df);
                                                cx.write_to_clipboard(
                                                    gpui::ClipboardItem::new_string(patch),
                                                );
                                                this.set_toast("Copied diff patch", false);
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon("icons/copy.svg", 12.5, p.text_sec)),
                                )
                                .when(
                                    self.github_remote.is_some(),
                                    |d2| {
                                        d2.child(
                                            icon_btn("diff_open_gh", false, &p)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_github_file(&rel_gh);
                                                    cx.notify();
                                                }))
                                                .child(icon(
                                                    "icons/external.svg",
                                                    12.5,
                                                    p.text_sec,
                                                )),
                                        )
                                    },
                                )
                            })
                            // Unified | Split segmented icon toggle (shared with History tab)
                            .child(render_diff_mode_toggle(
                                "chg_dmode",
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
                            .when(!entry.staged, |d| {
                                d.child(
                                    icon_btn("diff_discard", false, &p)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.modal =
                                                Some(Modal::ConfirmDiscard(e_disc.clone()));
                                            cx.notify();
                                        }))
                                        .child(icon("icons/trash.svg", 13.0, p.del_fg)),
                                )
                            })
                            .child(
                                secondary_btn(
                                    "diff_stage_toggle",
                                    if entry.staged { "Unstage" } else { "Stage" },
                                    &p,
                                )
                                .h(px(26.0))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.do_stage_toggle(e_stage.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .when(self.diff_search_open, |d| {
                let q = self.diff_search_input.read(cx).value().to_string();
                let hits = self.diff_search_matches(&q);
                let hit_lbl = if q.trim().is_empty() {
                    String::new()
                } else if hits.is_empty() {
                    "0 matches".to_string()
                } else {
                    format!(
                        "{} of {}",
                        (self.diff_search_idx % hits.len()) + 1,
                        hits.len()
                    )
                };
                let q_prev = q.clone();
                let q_next = q;
                d.child(
                    div()
                        .h(px(36.0))
                        .px(px(SPACE_3))
                        .bg(rgb(p.bg_panel))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(260.0))
                                .flex_shrink_0()
                                .child(self.diff_search_input.clone()),
                        )
                        .child(
                            div()
                                .font_family("Cascadia Mono")
                                .text_size(px(11.0))
                                .text_color(rgb(p.text_muted))
                                .child(hit_lbl),
                        )
                        .child(
                            secondary_btn("ds_prev", "↑", &p)
                                .h(px(24.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.jump_diff_search(&q_prev, true);
                                    cx.notify();
                                })),
                        )
                        .child(
                            secondary_btn("ds_next", "↓", &p)
                                .h(px(24.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.jump_diff_search(&q_next, false);
                                    cx.notify();
                                })),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(rgb(p.text_muted))
                                .child("F7 next change"),
                        )
                        .child(
                            icon_btn("ds_close", false, &p)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.diff_search_open = false;
                                    cx.notify();
                                }))
                                .child(icon("icons/x.svg", 12.0, p.text_muted)),
                        ),
                )
            })
            .child(match self.current_diff.as_ref() {
                None => render_diff_empty_state(
                    "icons/clock.svg",
                    "Loading diff…",
                    "Computing syntax-highlighted changes",
                    p.text_muted,
                    &p,
                ),
                Some(diff) if diff.is_binary && git_ops::is_image_path(&diff.path) => {
                    let rel = diff.path.clone();
                    let ext = rel.rsplit('.').next().unwrap_or("IMG").to_ascii_uppercase();
                    let img_key = self
                        .repo_path
                        .as_ref()
                        .map(|r| format!("{}::{}", r.display(), rel))
                        .unwrap_or_default();
                    let (before_path, after_path, before_b, after_b) = self
                        .image_diff_cache
                        .get(&img_key)
                        .cloned()
                        .unwrap_or((None, None, None, None));
                    let fmt_sz = |o: Option<u64>| match o {
                        Some(b) if b >= 1024 * 1024 => {
                            format!("{:.2} MB", b as f64 / (1024.0 * 1024.0))
                        }
                        Some(b) => format!("{:.1} KB", b as f64 / 1024.0),
                        None => "—".to_string(),
                    };
                    let delta = match (before_b, after_b) {
                        (Some(a), Some(b)) => {
                            let d = b as i64 - a as i64;
                            format!(
                                "{}{:.1} KB",
                                if d >= 0 { "+" } else { "" },
                                d as f64 / 1024.0
                            )
                        }
                        (None, Some(_)) => "New image".to_string(),
                        (Some(_), None) => "Deleted image".to_string(),
                        _ => "Loading preview…".to_string(),
                    };
                    let img_full = self.repo_path.as_ref().map(|r| r.join(&rel));
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(24.0))
                        .child(
                            div()
                                .w(px(680.0))
                                .max_w_full()
                                .p(px(16.0))
                                .rounded(px(R_LG))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(pill_badge(ext, p.accent, p.accent_bg))
                                                .child(
                                                    div()
                                                        .text_size(px(FONT_SM))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.text_pri))
                                                        .child("Image diff"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .font_family("Cascadia Mono")
                                                .text_size(px(FONT_XS))
                                                .text_color(rgb(p.text_muted))
                                                .child(delta),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_stretch()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .p(px(10.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_canvas))
                                                .border_1()
                                                .border_color(rgb(p.del_bg))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(p.del_fg))
                                                                .child("BEFORE (HEAD)"),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family("Cascadia Mono")
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_sec))
                                                                .child(fmt_sz(before_b)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .h(px(240.0))
                                                        .w_full()
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.bg_elevated))
                                                        .overflow_hidden()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(match before_path {
                                                            Some(bp) => img(bp)
                                                                .max_w_full()
                                                                .max_h(px(232.0))
                                                                .object_fit(ObjectFit::Contain)
                                                                .into_any_element(),
                                                            None => div()
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_muted))
                                                                .child(if before_b.is_some() {
                                                                    "Loading…"
                                                                } else {
                                                                    "Not in HEAD"
                                                                })
                                                                .into_any_element(),
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .p(px(10.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_canvas))
                                                .border_1()
                                                .border_color(rgb(p.add_bg))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(p.add_fg))
                                                                .child("AFTER (WORKING)"),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family("Cascadia Mono")
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_sec))
                                                                .child(fmt_sz(after_b)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .h(px(240.0))
                                                        .w_full()
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.bg_elevated))
                                                        .overflow_hidden()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(match after_path {
                                                            Some(ap) => img(ap)
                                                                .max_w_full()
                                                                .max_h(px(232.0))
                                                                .object_fit(ObjectFit::Contain)
                                                                .into_any_element(),
                                                            None => div()
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_muted))
                                                                .child(if after_b.is_some() {
                                                                    "Loading…"
                                                                } else {
                                                                    "Deleted"
                                                                })
                                                                .into_any_element(),
                                                        }),
                                                ),
                                        ),
                                )
                                .when_some(img_full, |d, full| {
                                    d.child(
                                        div().flex().justify_end().child(
                                            secondary_btn("img_open_exp", "Open in Explorer", &p)
                                                .h(px(26.0))
                                                .on_click(cx.listener(move |_, _, _, _| {
                                                    git_ops::open_in_explorer(&full)
                                                })),
                                        ),
                                    )
                                }),
                        )
                        .into_any_element()
                }
                Some(diff) if diff.is_binary => render_diff_empty_state(
                    "icons/file-diff.svg",
                    "Binary file changed",
                    "Preview is not available for binary content.",
                    p.text_muted,
                    &p,
                ),
                Some(_) if self.diff_rows.is_empty() => render_diff_empty_state(
                    "icons/check-circle.svg",
                    "No textual differences",
                    "File mode or metadata changed with no line edits.",
                    p.text_muted,
                    &p,
                ),
                Some(_) => {
                    let use_wrap = self.diff_word_wrap && self.diff_rows.len() <= 2_500;
                    let active_radar: Vec<_> = self
                        .radar_hits_for_diff
                        .iter()
                        .filter(|h| !self.radar_dismissed.contains(&(h.path.clone(), h.pr_number)))
                        .cloned()
                        .collect();
                    let active_radar_for_rows = active_radar.clone();
                    let scroll_markers = render_diff_scroll_markers(
                        &self.diff_rows,
                        &p,
                        cx.listener(|this, target_ix: &usize, _, cx| {
                            this.diff_scroll
                                .scroll_to_item(*target_ix, ScrollStrategy::Center);
                            cx.notify();
                        }),
                    );
                    let list_el = if use_wrap {
                        let lang = self.diff_lang;
                        let dfs = self.config.diff_font_size;
                        let show_ws = self.show_whitespace;
                        let rows_snap: Vec<DiffDisplayRow> =
                            self.diff_rows.iter().take(2500).cloned().collect();
                        div()
                            .id("diff_wrapped_scroll")
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .children(rows_snap.into_iter().enumerate().map(|(ix, row)| {
                                let hunk_idx_opt = match &row {
                                    DiffDisplayRow::HunkHeader { hunk_idx, .. } => Some(*hunk_idx),
                                    _ => None,
                                };
                                render_wrapped_diff_row(
                                    "chg_wr",
                                    ix,
                                    row,
                                    lang,
                                    dfs,
                                    show_ws,
                                    &p,
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(hunk_idx) = hunk_idx_opt {
                                            if !this.collapsed_hunks.remove(&hunk_idx) {
                                                this.collapsed_hunks.insert(hunk_idx);
                                            }
                                            this.rebuild_diff_rows();
                                            cx.notify();
                                        }
                                    }),
                                    None,
                                )
                            }))
                            .into_any_element()
                    } else {
                        uniform_list(
                            "diff_lines_list",
                            self.diff_rows.len(),
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                let p = this.palette;
                                let lang = this.diff_lang;
                                let dfs = this.config.diff_font_size;
                                let show_ws = this.show_whitespace;
                                let row_h = diff_row_height(dfs);
                                range
                                    .map(|ix| {
                                        let row = this.diff_rows[ix].clone();
                                        let hunk_idx_opt = match &row {
                                            DiffDisplayRow::HunkHeader { hunk_idx, .. } => {
                                                Some(*hunk_idx)
                                            }
                                            _ => None,
                                        };
                                        let hunk_actions = hunk_idx_opt.and_then(|hi| {
                                            let sel = this.selected_file.as_ref()?;
                                            if sel.status == FileStatusKind::Untracked
                                                || sel.status == FileStatusKind::Added
                                                || sel.status == FileStatusKind::Deleted
                                            {
                                                return None;
                                            }
                                            let diff = this.current_diff.as_ref()?;
                                            let patch = git_ops::build_hunk_patch(diff, hi)?;
                                            let is_staged = sel.staged;
                                            let patch_stg = patch.clone();
                                            let patch_dsc = patch;
                                            let fpath = sel.path.clone();
                                            let on_discard = (!is_staged).then(|| {
                                                Box::new(cx.listener(move |this, _, _, cx| {
                                                    this.modal = Some(Modal::ConfirmDiscardHunk {
                                                        path: fpath.clone(),
                                                        hunk_idx: hi,
                                                        patch: patch_dsc.clone(),
                                                    });
                                                    cx.notify();
                                                }))
                                                    as Box<
                                                        dyn Fn(
                                                                &gpui::ClickEvent,
                                                                &mut Window,
                                                                &mut gpui::App,
                                                            ) + 'static,
                                                    >
                                            });
                                            Some(HunkActions {
                                                staged: is_staged,
                                                on_stage_toggle: Box::new(cx.listener(
                                                    move |this, _, _, cx| {
                                                        this.do_stage_hunk(
                                                            patch_stg.clone(),
                                                            is_staged,
                                                        );
                                                        cx.notify();
                                                    },
                                                )),
                                                on_discard,
                                            })
                                        });
                                        let single_line_btn = match &row {
                                            DiffDisplayRow::Unified { line, .. }
                                                if matches!(
                                                    line.kind,
                                                    oxide_core::models::DiffLineKind::Add
                                                        | oxide_core::models::DiffLineKind::Delete
                                                ) =>
                                            {
                                                let sel = this.selected_file.as_ref();
                                                let eligible = sel.is_some_and(|s| {
                                                    !matches!(
                                                        s.status,
                                                        FileStatusKind::Untracked
                                                            | FileStatusKind::Added
                                                            | FileStatusKind::Deleted
                                                    )
                                                });
                                                let is_staged = sel.is_some_and(|s| s.staged);
                                                if eligible {
                                                    this.current_diff.as_ref().and_then(|df| {
                                                        df.lines
                                                            .iter()
                                                            .position(|dl| {
                                                                dl.kind == line.kind
                                                                    && dl.old_line == line.old_line
                                                                    && dl.new_line == line.new_line
                                                                    && dl.text == line.text
                                                            })
                                                            .map(|li| (li, is_staged))
                                                    })
                                                } else {
                                                    None
                                                }
                                            }
                                            _ => None,
                                        };
                                        let radar_hit_line = match &row {
                                            DiffDisplayRow::Unified { line, .. } => {
                                                let lno = if line.old_line > 0 {
                                                    line.old_line
                                                } else {
                                                    line.new_line
                                                };
                                                oxide_core::conflict_radar::line_in_overlap(
                                                    lno,
                                                    &active_radar_for_rows,
                                                )
                                            }
                                            DiffDisplayRow::Split { left, right } => {
                                                let l_hit = left.as_ref().is_some_and(|(l, _)| {
                                                    oxide_core::conflict_radar::line_in_overlap(
                                                        l.old_line,
                                                        &active_radar_for_rows,
                                                    )
                                                });
                                                let r_hit = right.as_ref().is_some_and(|(r, _)| {
                                                    oxide_core::conflict_radar::line_in_overlap(
                                                        r.old_line,
                                                        &active_radar_for_rows,
                                                    )
                                                });
                                                l_hit || r_hit
                                            }
                                            DiffDisplayRow::HunkHeader { .. } => false,
                                        };
                                        let rendered_row = render_diff_row_element_hscroll(
                                            "chg_dr",
                                            ix,
                                            row,
                                            lang,
                                            dfs,
                                            show_ws,
                                            false,
                                            this.diff_hscroll,
                                            &p,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(hunk_idx) = hunk_idx_opt {
                                                    if !this.collapsed_hunks.remove(&hunk_idx) {
                                                        this.collapsed_hunks.insert(hunk_idx);
                                                    }
                                                    this.rebuild_diff_rows();
                                                    cx.notify();
                                                }
                                            }),
                                            hunk_actions,
                                        );
                                        let wrapped_row = if let Some((li, is_staged)) =
                                            single_line_btn
                                        {
                                            div()
                                                .w_full()
                                                .flex()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .id(("sgl", ix))
                                                        .w(px(20.0))
                                                        .h(px(row_h))
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(rgb(p.bg_canvas))
                                                        .border_r_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .hover(|s| {
                                                            s.bg(rgb(if is_staged {
                                                                p.mod_bg
                                                            } else {
                                                                p.accent_bg
                                                            }))
                                                        })
                                                        .text_size(px(10.0))
                                                        .font_family("Cascadia Mono")
                                                        .text_color(rgb(if is_staged {
                                                            p.mod_fg
                                                        } else {
                                                            p.text_muted
                                                        }))
                                                        .cursor_default()
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.do_stage_single_line(
                                                                    li, is_staged,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(if is_staged {
                                                            "✓"
                                                        } else {
                                                            "·"
                                                        }),
                                                )
                                                .child(div().flex_1().min_w_0().child(rendered_row))
                                                .into_any_element()
                                        } else {
                                            rendered_row
                                        };
                                        if radar_hit_line {
                                            div()
                                                .w_full()
                                                .flex()
                                                .items_stretch()
                                                .child(
                                                    div()
                                                        .w(px(3.0))
                                                        .flex_shrink_0()
                                                        .bg(rgb(p.mod_fg)),
                                                )
                                                .child(div().flex_1().min_w_0().child(wrapped_row))
                                                .into_any_element()
                                        } else {
                                            wrapped_row
                                        }
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.diff_scroll)
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .into_any_element()
                    };
                    let is_split = self.split_diff;
                    let hs = self.diff_hscroll;
                    let ww = self.diff_word_wrap;
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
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
                        .when(!active_radar.is_empty(), |d| {
                            // Option B (Stitch design): compact dismissible amber banner directly below diff header.
                            let top = active_radar[0].clone();
                            let extra_cnt = active_radar.len().saturating_sub(1);
                            let pr_num = top.pr_number;
                            let base_r = top.base_ref.clone();
                            let head_r = top.head_ref.clone();
                            let dis_path = top.path.clone();
                            let range_lbl = oxide_core::conflict_radar::format_line_range(
                                top.pr_start,
                                top.pr_end,
                            );
                            let summary = format!(
                                "Overlaps PR #{pr_num} ({}) · {range_lbl}",
                                top.pr_author
                            );
                            d.child(
                                div()
                                    .id("radar_banner")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .flex_shrink_0()
                                    .bg(rgb(p.mod_bg))
                                    .border_b_1()
                                    .border_color(rgba((p.mod_fg << 8) | 0x55))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .min_w_0()
                                            .child(icon("icons/alert.svg", 13.0, p.mod_fg))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(FONT_XS))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(p.mod_fg))
                                                    .child(summary),
                                            )
                                            .when(extra_cnt > 0, |r| {
                                                r.child(pill_badge(
                                                    format!("+{extra_cnt} more"),
                                                    p.mod_fg,
                                                    p.bg_elevated,
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .flex_shrink_0()
                                            .child(
                                                secondary_btn(
                                                    "radar_view_pr",
                                                    format!("View PR #{pr_num}"),
                                                    &p,
                                                )
                                                .h(px(22.0))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.active_tab = ActiveTab::Prs;
                                                    this.select_pr(pr_num);
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                secondary_btn("radar_cmp", "Compare", &p)
                                                    .h(px(22.0))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.open_branch_diff_modal(
                                                            base_r.clone(),
                                                            head_r.clone(),
                                                        );
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("radar_dismiss")
                                                    .px(px(6.0))
                                                    .py(px(2.0))
                                                    .rounded(px(R_SM))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(p.text_sec))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.radar_dismissed
                                                            .insert((dis_path.clone(), pr_num));
                                                        cx.notify();
                                                    }))
                                                    .child("Dismiss"),
                                            ),
                                    ),
                            )
                        })
                        .when(is_split, |d| {
                            d.child(render_split_column_header(
                                "OLD (Before)",
                                "NEW (After)",
                                &p,
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .w_full()
                                .child(list_el)
                                .when(!use_wrap, |d| d.child(scroll_markers)),
                        )
                        .child(render_diff_hscroll_bar(
                            "chg_hs",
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
                }
            })
            .into_any_element()
    }

    fn render_dashboard(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(ref repo_path) = self.repo_path else {
            return div()
                .id("dashboard_welcome")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(24.0))
                .bg(rgb(p.bg_canvas))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(SPACE_3))
                .child(
                    div()
                        .w(px(44.0))
                        .h(px(44.0))
                        .rounded(px(R_LG))
                        .bg(rgb(p.accent_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("icons/branch.svg", 22.0, p.accent)),
                )
                .child(div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Welcome to OxideGit"))
                .child(div().text_size(px(FONT_SM)).text_color(rgb(p.text_muted)).child("Fast native Git client — open a folder, clone from GitHub, or start a new repository."))
                .child(
                    div()
                        .flex()
                        .gap(px(SPACE_2))
                        .pt(px(SPACE_1))
                        .child(
                            primary_btn("dash_open", "Open local repository", true, &p)
                                .on_click(cx.listener(|this, _, _, cx| this.pick_folder_for("open", cx))),
                        )
                        .child(
                            secondary_btn("dash_clone", "Clone repository", &p).on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::Clone);
                                cx.notify();
                            })),
                        )
                        .child(
                            secondary_btn("dash_new_repo", "New repository", &p).on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::NewRepo);
                                cx.notify();
                            })),
                        ),
                )
                .child({
                    let (acc_handle, _, acc_ok) = self.active_account_summary();
                    div()
                        .pt(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(if acc_ok {
                            div()
                                .id("dash_signed_in")
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .bg(rgb(p.add_bg))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.add_fg))
                                .cursor_default()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = Some(Modal::Accounts);
                                    cx.notify();
                                }))
                                .child(icon("icons/check-circle.svg", 12.0, p.add_fg))
                                .child(format!("GitHub: {acc_handle}"))
                                .into_any_element()
                        } else {
                            secondary_btn("dash_signin", "Sign in to GitHub…", &p)
                                .h(px(26.0))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = Some(Modal::Accounts);
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                })
                .when(self.config.recent_repos.is_empty(), |d| {
                    d.child(
                        div()
                            .pt(px(SPACE_2))
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.text_muted))
                            .child("Recent repositories will appear here after you open one."),
                    )
                })
                .when(!self.config.recent_repos.is_empty(), |d| {
                    let recents: Vec<String> = self.config.recent_repos.iter().take(6).cloned().collect();
                    d.child(
                        div()
                            .w(px(420.0))
                            .pt(px(SPACE_2))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(div().text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_muted)).child("Recent repositories"))
                            .children(recents.into_iter().enumerate().map(|(ri, rp)| {
                                let name = self.config.repo_display_name(std::path::Path::new(&rp));
                                let pinned = self.config.pinned_repos.contains(&rp);
                                let rp_open = rp.clone();
                                div()
                                    .id(("wrec", ri))
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_panel))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_repo(PathBuf::from(&rp_open), cx);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .flex_shrink_0()
                                            .child(icon("icons/folder.svg", 12.0, if pinned { p.mod_fg } else { p.text_muted }))
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(name)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_right()
                                            .text_size(px(10.0))
                                            .text_color(rgb(p.text_muted))
                                            .truncate()
                                            .child(rp),
                                    )
                            })),
                    )
                })
                .child(
                    div()
                        .pt(px(SPACE_1))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(10.5))
                        .text_color(rgb(p.text_muted))
                        .child("Ctrl+O Open · Ctrl+K Command Palette · Ctrl+/ Shortcuts"),
                )
                .into_any_element();
        };

        let name = self.config.repo_display_name(repo_path);
        let is_clone = repo_has_remote(repo_path);
        let total = self.status.total_changes();
        let path_open = repo_path.clone();

        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(28.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(520.0))
                    .p(px(24.0))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_panel))
                    .border_1()
                    .border_color(rgb(p.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_3))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(
                                div()
                                    .text_size(px(FONT_LG + 3.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_pri))
                                    .child(name),
                            )
                            .child(pill_badge(
                                if is_clone { "REMOTE" } else { "LOCAL" },
                                if is_clone { p.accent } else { p.text_muted },
                                if is_clone { p.accent_bg } else { p.bg_elevated },
                            ))
                            .child(pill_badge(
                                if total == 0 {
                                    "Clean".to_string()
                                } else {
                                    format!("{total} changed")
                                },
                                if total == 0 { p.add_fg } else { p.mod_fg },
                                if total == 0 { p.add_bg } else { p.mod_bg },
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.text_muted))
                            .child(repo_path.display().to_string()),
                    )
                    .when_some(self.commits.first(), |d, c| {
                        d.child(
                            div()
                                .p(px(SPACE_2))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_sec))
                                .child(format!(
                                    "{}  ·  {}  ·  {}",
                                    c.short_hash, c.subject, c.relative_time
                                )),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(SPACE_2))
                            .child(
                                secondary_btn("dash_explorer", "Show in Explorer", &p).on_click(
                                    cx.listener(move |_, _, _, _| {
                                        git_ops::open_in_explorer(&path_open)
                                    }),
                                ),
                            )
                            .child(
                                secondary_btn("dash_history", "Browse History", &p).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.active_tab = ActiveTab::History;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(secondary_btn("dash_cmd", "Command Palette", &p).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.open_command_palette(window, cx);
                                }),
                            )),
                    ),
            )
            .into_any_element()
    }

    // ========================================================================
    // RENDER: STASHES VIEW (Full parity: create options, preview diff,
    // Apply/Pop/Rename/Branch/Drop/Clear All, single-file Restore)
    // ========================================================================

    fn render_index_lock_banner(&self, age_secs: u64, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let age_txt = if age_secs < 60 {
            format!("{age_secs}s old")
        } else if age_secs < 3600 {
            format!("{}m old", age_secs / 60)
        } else {
            format!("{}h old", age_secs / 3600)
        };
        div()
            .min_h(px(36.0))
            .w_full()
            .px(px(SPACE_3))
            .py(px(6.0))
            .bg(rgb(p.mod_bg))
            .border_b_1()
            .border_color(rgb(p.mod_fg))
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
                    .flex_1()
                    .child(icon("icons/alert.svg", 14.0, p.mod_fg))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.mod_fg))
                            .child(format!(
                                "Repository is locked (.git/index.lock, {age_txt}). Stage and commit will fail until the lock is removed."
                            )),
                    ),
            )
            .child(
                secondary_btn("btn_unlock_idx", "Check / Unlock…", &p)
                    .h(px(24.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.do_check_index_lock();
                        cx.notify();
                    })),
            )
    }

}

