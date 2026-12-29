// Branches sub-view, stashes view, and stash preview pane (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    fn render_branches_sub_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let locals: Vec<BranchInfo> = self
            .branches
            .iter()
            .filter(|b| !b.is_remote)
            .cloned()
            .collect();
        let remotes: Vec<BranchInfo> = self
            .branches
            .iter()
            .filter(|b| b.is_remote)
            .cloned()
            .collect();
        let sel_name = self
            .selected_branch_name
            .clone()
            .filter(|n| self.branches.iter().any(|b| &b.name == n))
            .or_else(|| {
                self.branches
                    .iter()
                    .find(|b| b.is_current)
                    .map(|b| b.name.clone())
            })
            .or_else(|| self.branches.first().map(|b| b.name.clone()));
        let sel_info = sel_name
            .as_ref()
            .and_then(|n| self.branches.iter().find(|b| &b.name == n).cloned());

        let strip = div()
            .px(px(6.0))
            .py(px(5.0))
            .border_b_1()
            .border_color(rgb(p.border_subtle))
            .flex()
            .items_center()
            .gap(px(3.0))
            .overflow_hidden()
            .child(
                div()
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(R_SM))
                    .bg(rgb(p.accent_bg))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent))
                    .flex_shrink_0()
                    .child("Branches"),
            )
            .child(
                secondary_btn("bst_stashes_sw", "Stashes", &p)
                    .h(px(20.0))
                    .px(px(5.0))
                    .text_size(px(10.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.branches_subtab = BranchesSubTab::Stashes;
                        if this.selected_stash_ref.is_none() {
                            if let Some(first) = this.stashes.first().map(|s| s.reference.clone()) {
                                this.select_stash(first);
                            }
                        }
                        cx.notify();
                    })),
            )
            .child(
                secondary_btn("bst_tags_b", "Tags", &p)
                    .h(px(20.0))
                    .px(px(5.0))
                    .text_size(px(10.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_tags_modal();
                        cx.notify();
                    })),
            )
            .child(
                secondary_btn("bst_wt_b", "Worktrees", &p)
                    .h(px(20.0))
                    .px(px(5.0))
                    .text_size(px(10.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_worktrees_modal();
                        cx.notify();
                    })),
            )
            .child(
                secondary_btn("bst_cln_b", "Clean", &p)
                    .h(px(20.0))
                    .px(px(5.0))
                    .text_size(px(10.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_branch_cleanup_modal();
                        cx.notify();
                    })),
            )
            .child(
                secondary_btn("bst_cp_b", "Cherry", &p)
                    .h(px(20.0))
                    .px(px(5.0))
                    .text_size(px(10.0))
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_cherry_pick_view();
                        cx.notify();
                    })),
            );

        let left_list = div()
            .id("branches_tab_list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(SPACE_3))
                    .pt(px(8.0))
                    .pb(px(4.0))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text_muted))
                    .child(format!("LOCAL ({})", locals.len())),
            )
            .children(locals.into_iter().enumerate().map(|(ix, b)| {
                let is_sel = sel_name.as_deref() == Some(b.name.as_str());
                let is_def = b.name == "main" || b.name == "master";
                let b_click = b.name.clone();
                div()
                    .id(("bt_loc", ix))
                    .h(px(30.0))
                    .px(px(SPACE_3))
                    .bg(if is_sel {
                        rgb(p.bg_selected)
                    } else {
                        rgba(TRANSPARENT)
                    })
                    .hover(|s| if is_sel { s } else { s.bg(rgb(p.bg_hover)) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .cursor_default()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_branch_name = Some(b_click.clone());
                        this.request_preflight(b_click.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(icon(
                                if b.is_current {
                                    "icons/check.svg"
                                } else {
                                    "icons/branch.svg"
                                },
                                12.0,
                                if b.is_current { p.accent } else { p.text_muted },
                            ))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(FONT_XS))
                                    .font_weight(if b.is_current || is_sel {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(rgb(if b.is_current {
                                        p.accent
                                    } else {
                                        p.text_pri
                                    }))
                                    .child(b.name),
                            ),
                    )
                    .when(is_def, |d| {
                        d.child(pill_badge("DEFAULT", p.add_fg, p.add_bg))
                    })
                    .when(b.is_current && !is_def, |d| {
                        d.child(pill_badge("CURRENT", p.accent, p.accent_bg))
                    })
            }))
            .when(!remotes.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(SPACE_3))
                        .pt(px(12.0))
                        .pb(px(4.0))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_muted))
                        .child(format!("REMOTE ({})", remotes.len())),
                )
                .children(remotes.into_iter().enumerate().map(|(ix, b)| {
                    let is_sel = sel_name.as_deref() == Some(b.name.as_str());
                    let b_click = b.name.clone();
                    div()
                        .id(("bt_rem", ix))
                        .h(px(28.0))
                        .px(px(SPACE_3))
                        .bg(if is_sel {
                            rgb(p.bg_selected)
                        } else {
                            rgba(TRANSPARENT)
                        })
                        .hover(|s| if is_sel { s } else { s.bg(rgb(p.bg_hover)) })
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_default()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_branch_name = Some(b_click.clone());
                            cx.notify();
                        }))
                        .child(icon("icons/branch.svg", 11.5, p.text_muted))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_sec))
                                .child(b.name),
                        )
                }))
            });

        let right_pane = if let Some(b) = sel_info {
            let b_sw = b.name.clone();
            let b_ren = b.name.clone();
            let b_del = b.name.clone();
            let b_cmp = b.name.clone();
            let is_cur = b.is_current;
            let is_rem = b.is_remote;
            let cur_branch = self.status.branch.clone();
            div()
                .flex_1()
                .min_w_0()
                .bg(rgb(p.bg_canvas))
                .p(px(24.0))
                .flex()
                .flex_col()
                .gap(px(SPACE_3))
                .child(
                    div()
                        .max_w(px(640.0))
                        .p(px(20.0))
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
                                .gap(px(8.0))
                                .flex_wrap()
                                .child(icon("icons/branch.svg", 16.0, if is_cur { p.accent } else { p.text_sec }))
                                .child(div().text_size(px(FONT_LG)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(b.name.clone()))
                                .when(is_cur, |d| d.child(pill_badge("CURRENT", p.accent, p.accent_bg)))
                                .when(is_rem, |d| d.child(pill_badge("REMOTE", p.text_sec, p.bg_elevated))),
                        )
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_sec))
                                .child(if is_cur {
                                    "You are currently checked out on this branch.".to_string()
                                } else if is_rem {
                                    "Remote tracking branch. Switch to create or check out a local copy.".to_string()
                                } else {
                                    format!("Local branch. Current branch is '{cur_branch}'.")
                                }),
                        )
                        .when(!is_cur, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .flex_wrap()
                                    .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("Merge pre-flight:"))
                                    .child(self.render_preflight_badge(&b.name, &p)),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .flex_wrap()
                                .when(!is_cur, |d| {
                                    d.child(primary_btn("bt_act_sw", "Switch to branch", true, &p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_checkout_branch(b_sw.clone(), is_rem);
                                        cx.notify();
                                    })))
                                })
                                .when(!is_rem, |d| {
                                    d.child(secondary_btn("bt_act_ren", "Rename…", &p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.rename_branch_input.update(cx, |i, cx| i.set_value(b_ren.clone(), cx));
                                        this.modal = Some(Modal::RenameBranch { current: b_ren.clone() });
                                        cx.notify();
                                    })))
                                })
                                .when(!is_cur, |d| {
                                    d.child(secondary_btn("bt_act_mrg", "Merge into current…", &p).on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::MergeBranch { no_ff: false, squash: false });
                                        this.request_preflight_for_branches();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("bt_act_rbs", "Rebase current onto…", &p).on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::RebaseBranch);
                                        this.request_preflight_for_branches();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("bt_act_cmp", "Compare with current", &p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_compare_branches(cur_branch.clone(), b_cmp.clone());
                                        cx.notify();
                                    })))
                                })
                                .when(!is_cur && !is_rem, |d| {
                                    d.child(danger_btn("bt_act_del", "Delete branch…", &p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_delete_branch_dialog(&b_del, false, cx);
                                    })))
                                }),
                        ),
                )
        } else {
            div()
                .flex_1()
                .bg(rgb(p.bg_canvas))
                .flex()
                .child(render_diff_empty_state(
                    "icons/branch.svg",
                    "No branches yet",
                    "Create your first branch to start working on changes separately.",
                    p.text_muted,
                    &p,
                ))
        };

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .w(px(self.sidebar_width))
                    .flex_shrink_0()
                    .bg(rgb(p.bg_panel))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(self.render_sidebar_tabs(cx))
                    .child(strip)
                    .child(
                        div()
                            .p(px(SPACE_2))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .child(
                                primary_btn("btn_bt_new", "New branch…", true, &p)
                                    .w_full()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::NewBranch);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(left_list),
            )
            .child(div().w(px(1.0)).bg(rgb(p.border_subtle)))
            .child(right_pane)
    }

    fn render_stashes_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.branches_subtab == BranchesSubTab::Branches {
            return self.render_branches_sub_view(cx).into_any_element();
        }
        let p = self.palette;
        let has_changes = self.status.total_changes() > 0;
        let stash_count = self.stashes.len();

        let toggle_pill = |id: &'static str,
                           label: &'static str,
                           active: bool,
                           cb: Box<
            dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
        >| {
            div()
                .id(id)
                .h(px(22.0))
                .px(px(7.0))
                .rounded(px(R_SM))
                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                .border_1()
                .border_color(rgb(if active { p.accent } else { p.border_subtle }))
                .text_size(px(10.5))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(if active { p.accent } else { p.text_sec }))
                .flex()
                .items_center()
                .cursor_default()
                .on_click(move |e, w, cx| cb(e, w, cx))
                .child(label)
        };

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                // LEFT: Resizable Stash sidebar
                div()
                    .w(px(self.sidebar_width))
                    .flex_shrink_0()
                    .bg(rgb(p.bg_panel))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(self.render_sidebar_tabs(cx))
                    // Quick sub-tab strip for Branches / Stashes / Tags / Worktrees / Cleanup / Cherry-pick (single row)
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(5.0))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .overflow_hidden()
                            .child(
                                secondary_btn("bst_branches_sw", "Branches", &p)
                                    .h(px(20.0))
                                    .px(px(5.0))
                                    .text_size(px(10.0))
                                    .flex_shrink_0()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.branches_subtab = BranchesSubTab::Branches;
                                        cx.notify();
                                    })),
                            )
                            .child(div().px(px(5.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.accent_bg)).text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.accent)).flex_shrink_0().child("Stashes"))
                            .child(secondary_btn("bst_tags", "Tags", &p).h(px(20.0)).px(px(5.0)).text_size(px(10.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                this.open_tags_modal();
                                cx.notify();
                            })))
                            .child(secondary_btn("bst_wt", "Worktrees", &p).h(px(20.0)).px(px(5.0)).text_size(px(10.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                this.open_worktrees_modal();
                                cx.notify();
                            })))
                            .child(secondary_btn("bst_cln", "Clean", &p).h(px(20.0)).px(px(5.0)).text_size(px(10.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                this.open_branch_cleanup_modal();
                                cx.notify();
                            })))
                            .child(secondary_btn("bst_cp", "Cherry", &p).h(px(20.0)).px(px(5.0)).text_size(px(10.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                this.open_cherry_pick_view();
                                cx.notify();
                            }))),
                    )
                    // Create stash box
                    .child(
                        div()
                            .p(px(SPACE_2))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .gap(px(SPACE_2))
                            .child(self.stash_message_input.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .flex_wrap()
                                    .child(toggle_pill("st_opt_u", "Untracked", self.stash_include_untracked && !self.stash_staged_only, Box::new(cx.listener(|this, _, _, cx| {
                                        this.stash_staged_only = false;
                                        this.stash_include_untracked = !this.stash_include_untracked;
                                        cx.notify();
                                    }))))
                                    .child(toggle_pill("st_opt_ki", "Keep index", self.stash_keep_index && !self.stash_staged_only, Box::new(cx.listener(|this, _, _, cx| {
                                        this.stash_staged_only = false;
                                        this.stash_keep_index = !this.stash_keep_index;
                                        cx.notify();
                                    }))))
                                    .child(toggle_pill("st_opt_st", "Staged only", self.stash_staged_only, Box::new(cx.listener(|this, _, _, cx| {
                                        this.stash_staged_only = !this.stash_staged_only;
                                        cx.notify();
                                    })))),
                            )
                            .child(
                                primary_btn("btn_stash_push", "Stash changes", has_changes && !self.busy, &p)
                                    .w_full()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.busy && this.status.total_changes() > 0 {
                                            this.do_stash_push(cx);
                                        }
                                    })),
                            ),
                    )
                    // List count + Clear all
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(SPACE_3))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(FONT_XS))
                                            .text_color(rgb(p.text_muted))
                                            .child(if stash_count == 1 {
                                                "1 stash".to_string()
                                            } else {
                                                format!("{stash_count} stashes")
                                            }),
                                    )
                                    .when(!self.selected_stash_refs.is_empty(), |d| {
                                        let sc = self.selected_stash_refs.len();
                                        let joined = self.selected_stash_refs.iter().cloned().collect::<Vec<_>>().join("\n");
                                        d.child(pill_badge(format!("{sc} sel"), p.accent, p.accent_bg))
                                            .child(
                                                div().id("st_sel_cp").text_size(px(10.0)).text_color(rgb(p.accent)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(joined.clone()));
                                                        this.set_toast(format!("Copied {sc} stash ref(s)"), false);
                                                        cx.notify();
                                                    }))
                                                    .child("Copy"),
                                            )
                                            .child({
                                                let refs_drop: Vec<String> = self.selected_stash_refs.iter().cloned().collect();
                                                div().id("st_sel_drp").text_size(px(10.0)).text_color(rgb(p.del_fg)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if !refs_drop.is_empty() {
                                                            let n = refs_drop.len();
                                                            this.modal = Some(Modal::ConfirmBulkAction {
                                                                title: format!("Drop {n} selected stash{}?", if n == 1 { "" } else { "es" }),
                                                                description: "Dropped stashes cannot be easily recovered. Verify you no longer need these changes.".to_string(),
                                                                confirm_label: format!("Drop {n} stash{}", if n == 1 { "" } else { "es" }),
                                                                action: BulkConfirmAction::DropStashes { refs: refs_drop.clone() },
                                                            });
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("Drop")
                                            })
                                            .child(
                                                div().id("st_sel_clr").text_size(px(10.0)).text_color(rgb(p.text_muted)).cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| { this.selected_stash_refs.clear(); cx.notify(); }))
                                                    .child("×"),
                                            )
                                    }),
                            )
                            .when(stash_count > 0, |d| {
                                d.child(
                                    div()
                                        .id("btn_stash_clear_all")
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.del_fg))
                                        .cursor_default()
                                        .hover(|s| s.opacity(0.8))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modal = Some(Modal::ConfirmStashClearAll);
                                            cx.notify();
                                        }))
                                        .child("Clear all…"),
                                )
                            }),
                    )
                    // Virtualized stash list
                    .child(div().flex_1().min_h_0().child(if stash_count == 0 {
                        render_diff_empty_state(
                            "icons/archive.svg",
                            "No stashes saved",
                            "Save work-in-progress changes here without committing.",
                            p.text_muted,
                            &p,
                        )
                    } else {
                        uniform_list(
                            "stashes_list",
                            stash_count,
                            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                                let p = this.palette;
                                range.map(|ix| {
                                    let st = this.stashes[ix].clone();
                                    let is_sel = this.selected_stash_ref.as_deref() == Some(st.reference.as_str());
                                    let is_hov = this.hovered_stash_ref.as_deref() == Some(st.reference.as_str());
                                    let r_hov = st.reference.clone();
                                    let r_sel = st.reference.clone();
                                    let r_app = st.reference.clone();
                                    let r_pop = st.reference.clone();
                                    let r_drp = st.reference.clone();
                                    let m_drp = st.message.clone();
                                    div()
                                        .id(("strow", ix))
                                        .h(px(54.0))
                                        .w_full()
                                        .px(px(SPACE_3))
                                        .bg(rgb(if is_sel {
                                            p.bg_selected
                                        } else if is_hov {
                                            p.bg_hover
                                        } else {
                                            p.bg_panel
                                        }))
                                        .border_b_1()
                                        .border_color(rgb(p.border_subtle))
                                        .flex()
                                        .flex_col()
                                        .justify_center()
                                        .gap(px(4.0))
                                        .overflow_hidden()
                                        .cursor_default()
                                        .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                                            if *hov {
                                                this.hovered_stash_ref = Some(r_hov.clone());
                                            } else if this.hovered_stash_ref.as_deref() == Some(r_hov.as_str()) {
                                                this.hovered_stash_ref = None;
                                            }
                                            cx.notify();
                                        }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_stash(r_sel.clone());
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .min_w_0()
                                                .overflow_hidden()
                                                .child({
                                                    let st_chk_ref = st.reference.clone();
                                                    let st_checked = this.selected_stash_refs.contains(&st.reference);
                                                    div().id(("stchk", ix)).w(px(12.0)).h(px(12.0)).rounded(px(3.0)).flex_shrink_0().cursor_default()
                                                        .bg(rgb(if st_checked { p.accent } else { p.bg_input }))
                                                        .border_1().border_color(rgb(if st_checked { p.accent } else { p.border }))
                                                        .flex().items_center().justify_center()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            if !this.selected_stash_refs.remove(&st_chk_ref) {
                                                                this.selected_stash_refs.insert(st_chk_ref.clone());
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .when(st_checked, |d| d.child(icon("icons/check.svg", 8.0, p.text_on_accent)))
                                                })
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px(px(5.0))
                                                        .py(px(1.0))
                                                        .rounded(px(R_SM))
                                                        .bg(rgb(p.accent_bg))
                                                        .font_family("Cascadia Mono")
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.accent))
                                                        .child(st.reference.clone()),
                                                )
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
                                                        .child(st.message.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.text_muted))
                                                        .child(st.relative_date),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .opacity(if is_hov { 1.0 } else { 0.45 })
                                                        .child(
                                                            div()
                                                                .id(("st_qa", ix))
                                                                .px(px(5.0))
                                                                .py(px(1.0))
                                                                .rounded(px(R_SM))
                                                                .bg(rgb(p.bg_elevated))
                                                                .hover(|s| s.bg(rgb(p.accent_bg)))
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.accent))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.do_stash_apply(r_app.clone(), false);
                                                                    cx.notify();
                                                                }))
                                                                .child("Apply"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("st_qp", ix))
                                                                .px(px(5.0))
                                                                .py(px(1.0))
                                                                .rounded(px(R_SM))
                                                                .bg(rgb(p.bg_elevated))
                                                                .hover(|s| s.bg(rgb(p.add_bg)))
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.add_fg))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.do_stash_apply(r_pop.clone(), true);
                                                                    cx.notify();
                                                                }))
                                                                .child("Pop"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("st_qd", ix))
                                                                .p(px(2.0))
                                                                .rounded(px(R_SM))
                                                                .hover(|s| s.bg(rgb(p.del_bg)))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.modal = Some(Modal::ConfirmStashDrop {
                                                                        reference: r_drp.clone(),
                                                                        message: m_drp.clone(),
                                                                    });
                                                                    cx.notify();
                                                                }))
                                                                .child(icon("icons/trash.svg", 11.0, p.del_fg)),
                                                        ),
                                                ),
                                        )
                                }).collect()
                            }),
                        )
                        .track_scroll(&self.stashes_scroll)
                        .size_full()
                        .into_any_element()
                    })),
            )
            // Resizable 5px vertical splitter
            .child(
                div()
                    .id("stash_sidebar_splitter")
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
            // RIGHT: Stash Preview Pane
            .child(self.render_stash_preview_pane(cx))
            .into_any_element()
    }

    fn render_stash_preview_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(ref sel_ref) = self.selected_stash_ref else {
            return div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .bg(rgb(p.bg_canvas))
                .flex()
                .child(render_diff_empty_state(
                    "icons/archive.svg",
                    "Select a stash",
                    "Inspect stashed files, preview syntax-highlighted diffs, apply, pop, or create a branch.",
                    p.text_muted,
                    &p,
                ));
        };
        let entry = self
            .stashes
            .iter()
            .find(|s| &s.reference == sel_ref)
            .cloned()
            .unwrap_or(StashEntry {
                reference: sel_ref.clone(),
                relative_date: String::new(),
                message: sel_ref.clone(),
            });
        let r_apply = entry.reference.clone();
        let r_pop = entry.reference.clone();
        let r_ren = entry.reference.clone();
        let m_ren = entry.message.clone();
        let r_br = entry.reference.clone();
        let m_br = entry.message.clone();
        let r_drop = entry.reference.clone();
        let m_drop = entry.message.clone();
        let r_files = entry.reference.clone();
        let file_count = self.stash_files.len();

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            // Header
            .child(
                div()
                    .px(px(16.0))
                    .py(px(12.0))
                    .bg(rgb(p.bg_panel))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_2))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(SPACE_2))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_2))
                                    .min_w_0()
                                    .child(pill_badge(
                                        entry.reference.clone(),
                                        p.accent,
                                        p.accent_bg,
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(FONT_LG))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text_pri))
                                            .child(entry.message.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .flex_shrink_0()
                                    .child(entry.relative_date.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(
                                primary_btn("st_btn_pop", "Pop", !self.busy, &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.busy {
                                            this.do_stash_apply(r_pop.clone(), true);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                secondary_btn("st_btn_apply", "Apply stash", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.busy {
                                            this.do_stash_apply(r_apply.clone(), false);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                secondary_btn("st_btn_rename", "Rename…", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.stash_rename_input
                                            .update(cx, |i, cx| i.set_value(m_ren.clone(), cx));
                                        this.modal = Some(Modal::StashRename {
                                            reference: r_ren.clone(),
                                        });
                                        let fh =
                                            this.stash_rename_input.read(cx).focus_handle.clone();
                                        fh.focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                secondary_btn("st_btn_branch", "Branch…", &p)
                                    .h(px(26.0))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.stash_branch_input.update(cx, |i, cx| i.clear(cx));
                                        this.modal = Some(Modal::StashBranch {
                                            reference: r_br.clone(),
                                            message: m_br.clone(),
                                        });
                                        let fh =
                                            this.stash_branch_input.read(cx).focus_handle.clone();
                                        fh.focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(danger_btn("st_btn_drop", "Drop…", &p).h(px(26.0)).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.modal = Some(Modal::ConfirmStashDrop {
                                        reference: r_drop.clone(),
                                        message: m_drop.clone(),
                                    });
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            // Changed files panel
            .child(
                div()
                    .h(px(140.0))
                    .flex_shrink_0()
                    .bg(rgb(p.bg_panel))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(SPACE_3))
                            .border_b_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .items_center()
                            .text_size(px(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_sec))
                            .child(if file_count == 1 {
                                "1 stashed file".to_string()
                            } else {
                                format!("{file_count} stashed files")
                            }),
                    )
                    .child(div().flex_1().min_h_0().child(if self.stash_files_loading {
                        render_diff_empty_state(
                            "icons/clock.svg",
                            "Loading stash files…",
                            "",
                            p.accent,
                            &p,
                        )
                    } else if file_count == 0 {
                        render_diff_empty_state(
                            "icons/archive.svg",
                            "No files in this stash",
                            "",
                            p.text_muted,
                            &p,
                        )
                    } else {
                        uniform_list(
                            "stash_files_list",
                            file_count,
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                let p = this.palette;
                                range
                                    .map(|ix| {
                                        let f = this.stash_files[ix].clone();
                                        let is_sel = this.selected_stash_file.as_deref()
                                            == Some(f.path.as_str());
                                        let is_hov = this.hovered_stash_file.as_deref()
                                            == Some(f.path.as_str());
                                        let (dir, name) = split_display_path(&f.path);
                                        let dir_str = if dir.is_empty() {
                                            String::new()
                                        } else {
                                            format!("{dir}/")
                                        };
                                        let sc =
                                            match f.status {
                                                FileStatusKind::Added
                                                | FileStatusKind::Untracked => p.add_fg,
                                                FileStatusKind::Deleted
                                                | FileStatusKind::Conflict => p.del_fg,
                                                FileStatusKind::Renamed => p.accent,
                                                FileStatusKind::Modified => p.mod_fg,
                                            };
                                        let p_hov = f.path.clone();
                                        let p_sel = f.path.clone();
                                        let p_rst = f.path.clone();
                                        let r_sel = r_files.clone();
                                        let r_rst = r_files.clone();
                                        div()
                                            .id(("stfrow", ix))
                                            .h(px(26.0))
                                            .w_full()
                                            .px(px(SPACE_3))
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
                                            .on_hover(cx.listener(
                                                move |this, hov: &bool, _, cx| {
                                                    if *hov {
                                                        this.hovered_stash_file =
                                                            Some(p_hov.clone());
                                                    } else if this.hovered_stash_file.as_deref()
                                                        == Some(p_hov.as_str())
                                                    {
                                                        this.hovered_stash_file = None;
                                                    }
                                                    cx.notify();
                                                },
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.select_stash_file(
                                                    r_sel.clone(),
                                                    p_sel.clone(),
                                                );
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
                                                    .whitespace_nowrap()
                                                    .child(
                                                        div()
                                                            .w(px(14.0))
                                                            .flex_shrink_0()
                                                            .text_size(px(10.5))
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(sc))
                                                            .child(f.status.code()),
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
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .flex_shrink_0()
                                                    .child(
                                                        div()
                                                            .id(("st_rst", ix))
                                                            .px(px(6.0))
                                                            .py(px(1.5))
                                                            .rounded(px(R_SM))
                                                            .bg(rgb(p.bg_elevated))
                                                            .border_1()
                                                            .border_color(rgb(p.border))
                                                            .opacity(if is_hov {
                                                                1.0
                                                            } else {
                                                                0.45
                                                            })
                                                            .hover(|s| {
                                                                s.bg(rgb(p.accent_bg))
                                                                    .border_color(rgb(p.accent))
                                                                    .opacity(1.0)
                                                            })
                                                            .text_size(px(10.0))
                                                            .text_color(rgb(p.accent))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.do_restore_stash_file(
                                                                        r_rst.clone(),
                                                                        p_rst.clone(),
                                                                    );
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child("Restore file"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .font_family("Cascadia Mono")
                                                            .text_size(px(10.5))
                                                            .when(f.additions > 0, |d| {
                                                                d.child(
                                                                    div()
                                                                        .text_color(rgb(p.add_fg))
                                                                        .child(format!(
                                                                            "+{}",
                                                                            f.additions
                                                                        )),
                                                                )
                                                            })
                                                            .when(f.deletions > 0, |d| {
                                                                d.child(
                                                                    div()
                                                                        .text_color(rgb(p.del_fg))
                                                                        .child(format!(
                                                                            "-{}",
                                                                            f.deletions
                                                                        )),
                                                                )
                                                            }),
                                                    ),
                                            )
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.stash_files_scroll)
                        .size_full()
                        .into_any_element()
                    })),
            )
            // Shared diff preview
            .child(match self.selected_stash_file.as_ref() {
                None => render_diff_empty_state(
                    "icons/file-diff.svg",
                    "No file selected",
                    "Select a stashed file above to preview its diff.",
                    p.text_muted,
                    &p,
                ),
                Some(fp) => {
                    let (dir, name) = split_display_path(fp);
                    let dir_str = if dir.is_empty() {
                        String::new()
                    } else {
                        format!("{dir}/")
                    };
                    div()
                        .flex_1()
                        .min_h_0()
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
                                                        .child(name.to_string()),
                                                ),
                                        )
                                        .when_some(self.selected_stash_diff.as_ref(), |d, diff| {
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
                                    div().flex_shrink_0().child(render_diff_mode_toggle(
                                        "st_dmode",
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
                                    )),
                                ),
                        )
                        .child(if self.stash_diff_loading {
                            render_diff_empty_state(
                                "icons/clock.svg",
                                "Loading diff…",
                                "",
                                p.accent,
                                &p,
                            )
                        } else if let Some(ref err) = self.stash_diff_error {
                            render_diff_empty_state(
                                "icons/alert.svg",
                                "Failed to load diff",
                                err.clone(),
                                p.del_fg,
                                &p,
                            )
                        } else if self
                            .selected_stash_diff
                            .as_ref()
                            .is_some_and(|d| d.is_binary)
                        {
                            render_diff_empty_state(
                                "icons/file-diff.svg",
                                "Binary file changed",
                                "Preview not available.",
                                p.text_muted,
                                &p,
                            )
                        } else if self.stash_diff_rows.is_empty() {
                            render_diff_empty_state(
                                "icons/check-circle.svg",
                                "No textual differences",
                                "",
                                p.text_muted,
                                &p,
                            )
                        } else {
                            let is_split = self.split_diff;
                            let hs = self.diff_hscroll;
                            let ww = self.diff_word_wrap;
                            let use_wrap = ww && self.stash_diff_rows.len() <= 2500;
                            let st_paths: Vec<&str> =
                                self.stash_files.iter().map(|f| f.path.as_str()).collect();
                            let (st_art_cnt, st_art_rules) =
                                oxide_core::service::detect_build_artifacts(&st_paths);
                            let scroll_markers = render_diff_scroll_markers(
                                &self.stash_diff_rows,
                                &p,
                                cx.listener(|this, target_ix: &usize, _, cx| {
                                    this.stash_diff_scroll
                                        .scroll_to_item(*target_ix, ScrollStrategy::Center);
                                    cx.notify();
                                }),
                            );
                            let list_el = if use_wrap {
                                let lang = self.stash_diff_lang;
                                let dfs = self.config.diff_font_size;
                                let show_ws = self.show_whitespace;
                                let rows_snap = self.stash_diff_rows.clone();
                                div()
                                    .id("stash_diff_wrapped_scroll")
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
                                            "st_wr",
                                            ix,
                                            row,
                                            lang,
                                            dfs,
                                            show_ws,
                                            &p,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Some(hi) = hunk_idx_opt {
                                                    if !this.stash_collapsed_hunks.remove(&hi) {
                                                        this.stash_collapsed_hunks.insert(hi);
                                                    }
                                                    this.rebuild_stash_diff_rows();
                                                    cx.notify();
                                                }
                                            }),
                                            None,
                                        )
                                    }))
                                    .into_any_element()
                            } else {
                                uniform_list(
                                    "stash_diff_lines_list",
                                    self.stash_diff_rows.len(),
                                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        let lang = this.stash_diff_lang;
                                        let dfs = this.config.diff_font_size;
                                        range
                                            .map(|ix| {
                                                let row = this.stash_diff_rows[ix].clone();
                                                let hunk_idx_opt = match &row {
                                                    DiffDisplayRow::HunkHeader {
                                                        hunk_idx, ..
                                                    } => Some(*hunk_idx),
                                                    _ => None,
                                                };
                                                render_diff_row_element_hscroll(
                                                    "st_dr",
                                                    ix,
                                                    row,
                                                    lang,
                                                    dfs,
                                                    this.show_whitespace,
                                                    false,
                                                    this.diff_hscroll,
                                                    &p,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Some(hi) = hunk_idx_opt {
                                                            if !this
                                                                .stash_collapsed_hunks
                                                                .remove(&hi)
                                                            {
                                                                this.stash_collapsed_hunks
                                                                    .insert(hi);
                                                            }
                                                            this.rebuild_stash_diff_rows();
                                                            cx.notify();
                                                        }
                                                    }),
                                                    None,
                                                )
                                            })
                                            .collect()
                                    }),
                                )
                                .track_scroll(&self.stash_diff_scroll)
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
                                .flex_col()
                                .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
                                    if this.diff_word_wrap {
                                        return;
                                    }
                                    let delta = ev.delta.pixel_delta(px(20.0));
                                    let dx: f32 =
                                        if ev.modifiers.shift && f32::from(delta.x).abs() < 0.5 {
                                            -f32::from(delta.y)
                                        } else {
                                            -f32::from(delta.x)
                                        };
                                    if dx.abs() > 0.5 {
                                        this.diff_hscroll =
                                            (this.diff_hscroll + dx).clamp(0.0, 2400.0);
                                        cx.notify();
                                    }
                                }))
                                .when(st_art_cnt > 0 && !self.artifacts_banner_dismissed, |d| {
                                    d.child(self.render_artifacts_banner(
                                        "st_art",
                                        st_art_cnt,
                                        st_art_rules,
                                        cx,
                                    ))
                                })
                                .when(is_split, |d| {
                                    d.child(render_split_column_header(
                                        "OLD (Base)",
                                        "NEW (Stash)",
                                        &p,
                                    ))
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .min_w_0()
                                        .flex()
                                        .child(list_el)
                                        .child(scroll_markers),
                                )
                                .child(render_diff_hscroll_bar(
                                    "st_hs",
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
                        })
                        .into_any_element()
                }
            })
    }
    // full metadata header, collapsible body, list/tree files, shared diff)
    // ========================================================================
}

