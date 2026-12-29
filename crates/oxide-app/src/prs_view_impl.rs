// Pull requests view (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    // ========================================================================
    // RENDER: MODALS & COMMAND PALETTE
    // ========================================================================

    fn render_prs_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let pr_q = self
            .pr_filter_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let pr_qf = self.pr_quick_filter;
        let my_login = self
            .config
            .accounts
            .iter()
            .filter_map(|a| a.github_login.as_deref())
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let prs: Vec<PullRequest> = self
            .prs
            .iter()
            .filter(|pr| {
                let text_ok = pr_q.is_empty()
                    || pr.title.to_ascii_lowercase().contains(&pr_q)
                    || pr.user.login.to_ascii_lowercase().contains(&pr_q)
                    || pr.head.branch_ref.to_ascii_lowercase().contains(&pr_q)
                    || pr.base.branch_ref.to_ascii_lowercase().contains(&pr_q)
                    || format!("#{}", pr.number).contains(&pr_q);
                let chip_ok = match pr_qf {
                    1 => !my_login.is_empty() && pr.user.login.to_ascii_lowercase() == my_login,
                    2 => pr.draft,
                    3 => !pr.draft,
                    4 => pr.body.as_deref().is_some_and(|b| b.contains('#')),
                    _ => true,
                };
                text_ok && chip_ok
            })
            .cloned()
            .collect();
        let pr_count = prs.len();
        let sel_num = self.selected_pr;
        let filter_state = self.pr_state_filter;
        let selected_pr_obj =
            sel_num.and_then(|n| self.prs.iter().find(|pr| pr.number == n).cloned());

        let pr_collapsed = self.config.pr_list_collapsed && selected_pr_obj.is_some();
        let left = if pr_collapsed {
            div()
                .w(px(36.0))
                .h_full()
                .flex_shrink_0()
                .bg(rgb(p.bg_panel))
                .border_r_1()
                .border_color(rgb(p.border_subtle))
                .flex()
                .flex_col()
                .items_center()
                .pt(px(8.0))
                .gap(px(8.0))
                .child(
                    div()
                        .id("pr_list_expand")
                        .w(px(26.0))
                        .h(px(26.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_elevated))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .hover(|s| s.bg(rgb(p.bg_hover)).border_color(rgb(p.accent)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_default()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.pr_list_collapsed = false;
                            this.config.save();
                            cx.notify();
                        }))
                        .child(icon("icons/chevron-right.svg", 13.0, p.text_pri)),
                )
                .when_some(sel_num, |d, n| {
                    d.child(
                        div()
                            .text_size(px(9.5))
                            .font_family("Cascadia Mono")
                            .text_color(rgb(p.accent))
                            .child(format!("#{n}")),
                    )
                })
                .child(
                    div()
                        .id("pr_rail_cnt")
                        .text_size(px(9.0))
                        .text_color(rgb(p.text_muted))
                        .child(format!("{pr_count}")),
                )
                .into_any_element()
        } else {
            div()
                .w(px(320.0))
                .h_full()
                .flex_shrink_0()
                .bg(rgb(p.bg_panel))
                .border_r_1()
                .border_color(rgb(p.border_subtle))
                .flex()
                .flex_col()
                .child(self.render_sidebar_tabs(cx))
                .child(
                    div()
                        .h(px(40.0))
                        .px(px(SPACE_2))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .p(px(2.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .children(
                                    [("open", "Open"), ("closed", "Closed"), ("all", "All")]
                                        .into_iter()
                                        .enumerate()
                                        .map(|(ix, (st, lbl))| {
                                            let active = filter_state == st;
                                            div()
                                                .id(("prf", ix))
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .rounded(px(R_SM))
                                                .bg(if active {
                                                    rgb(p.accent_bg)
                                                } else {
                                                    rgba(TRANSPARENT)
                                                })
                                                .text_size(px(FONT_XS))
                                                .font_weight(if active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(rgb(if active {
                                                    p.accent
                                                } else {
                                                    p.text_sec
                                                }))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.load_prs(st);
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    icon_btn("pr_new_btn", false, &p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_create_pr_modal(cx);
                                        }))
                                        .child(icon("icons/plus.svg", 13.0, p.accent)),
                                )
                                .child(
                                    icon_btn("pr_actions_btn", false, &p)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_actions_modal();
                                            cx.notify();
                                        }))
                                        .child(icon("icons/play.svg", 13.0, p.text_sec)),
                                )
                                .child(
                                    icon_btn("pr_refresh_btn", false, &p)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.load_prs(filter_state);
                                            cx.notify();
                                        }))
                                        .child(icon("icons/refresh.svg", 13.0, p.text_sec)),
                                )
                                .when(selected_pr_obj.is_some(), |d| {
                                    d.child(
                                        icon_btn("pr_collapse_btn", false, &p)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.config.pr_list_collapsed = true;
                                                this.config.save();
                                                cx.notify();
                                            }))
                                            .child(icon(
                                                "icons/chevron-right.svg",
                                                13.0,
                                                p.text_muted,
                                            )),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .px(px(SPACE_2))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(self.pr_filter_input.clone())
                        .child(
                            div().flex().items_center().gap(px(4.0)).children(
                                [
                                    (0u8, "All"),
                                    (1u8, "Mine"),
                                    (2u8, "Drafts"),
                                    (3u8, "Ready"),
                                    (4u8, "Linked"),
                                ]
                                .into_iter()
                                .map(|(mode, lbl)| {
                                    let active = pr_qf == mode;
                                    div()
                                        .id(("prqf", mode as usize))
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(R_SM))
                                        .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                        .border_1()
                                        .border_color(rgb(if active {
                                            p.accent
                                        } else {
                                            p.border_subtle
                                        }))
                                        .text_size(px(10.5))
                                        .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pr_quick_filter = mode;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .child(if self.prs_loading {
                            render_diff_empty_state(
                                "icons/clock.svg",
                                "Loading pull requests…",
                                "",
                                p.accent,
                                &p,
                            )
                        } else if self.github_remote.is_none() {
                            render_diff_empty_state(
                                "icons/branch.svg",
                                "Connect a remote",
                                "GitHub or Enterprise remote required.",
                                p.text_muted,
                                &p,
                            )
                        } else if let Some(ref err) = self.prs_error {
                            render_diff_empty_state(
                                "icons/alert.svg",
                                "Cannot load pull requests",
                                err,
                                p.mod_fg,
                                &p,
                            )
                        } else if pr_count == 0 {
                            render_diff_empty_state(
                                "icons/check-circle.svg",
                                "No pull requests",
                                &format!("No {filter_state} pull requests found."),
                                p.text_muted,
                                &p,
                            )
                        } else {
                            uniform_list(
                                "prs_list",
                                pr_count,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    let p = this.palette;
                                    range
                                        .map(|ix| {
                                            let pr = &prs[ix];
                                            let pr_ctx = pr.clone();
                                            let num = pr.number;
                                            let is_sel = sel_num == Some(num);
                                            let pr_conflicted = is_sel
                                                && this
                                                    .pr_detail
                                                    .as_ref()
                                                    .is_some_and(|dt| dt.mergeable == Some(false));
                                            let ci_col = if pr_conflicted {
                                                p.del_fg
                                            } else {
                                                match pr.ci_status {
                                                    CheckStatus::Passing => p.add_fg,
                                                    CheckStatus::Failing => p.del_fg,
                                                    CheckStatus::Pending => p.mod_fg,
                                                    CheckStatus::Unknown => p.text_muted,
                                                }
                                            };
                                            div()
                                                .id(("prrow", ix))
                                                .h(px(54.0))
                                                .w_full()
                                                .px(px(12.0))
                                                .py(px(7.0))
                                                .bg(if is_sel {
                                                    rgb(p.bg_selected)
                                                } else {
                                                    rgba(TRANSPARENT)
                                                })
                                                .hover(|s| {
                                                    if is_sel { s } else { s.bg(rgb(p.bg_hover)) }
                                                })
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .flex()
                                                .flex_col()
                                                .justify_center()
                                                .gap(px(3.0))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.select_pr(num);
                                                    cx.notify();
                                                }))
                                                .on_mouse_down(
                                                    MouseButton::Right,
                                                    cx.listener(
                                                        move |this, ev: &MouseDownEvent, _, cx| {
                                                            cx.stop_propagation();
                                                            this.ctx_menu = Some(CtxMenu::Pr {
                                                                pr: pr_ctx.clone(),
                                                                pos: ev.position,
                                                            });
                                                            cx.notify();
                                                        },
                                                    ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .w(px(7.0))
                                                                .h(px(7.0))
                                                                .rounded(px(999.0))
                                                                .bg(rgb(ci_col))
                                                                .flex_shrink_0(),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_shrink_0()
                                                                .text_size(px(FONT_XS))
                                                                .font_family("Cascadia Mono")
                                                                .text_color(rgb(p.text_muted))
                                                                .child(format!("#{num}")),
                                                        )
                                                        .when(pr_conflicted, |d| {
                                                            d.child(pill_badge(
                                                                "Conflict", p.del_fg, p.del_bg,
                                                            ))
                                                        })
                                                        .when(pr.draft, |d| {
                                                            d.child(pill_badge(
                                                                "Draft",
                                                                p.text_muted,
                                                                p.bg_elevated,
                                                            ))
                                                        })
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_size(px(FONT_SM))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rgb(p.text_pri))
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .child(pr.title.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(6.0))
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.text_muted))
                                                        .min_w_0()
                                                        .child(
                                                            div().flex_shrink_0().child(format!(
                                                                "@{}",
                                                                pr.user.login
                                                            )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .font_family("Cascadia Mono")
                                                                .child(format!(
                                                                    "{} → {}",
                                                                    pr.head.branch_ref,
                                                                    pr.base.branch_ref
                                                                )),
                                                        ),
                                                )
                                        })
                                        .collect()
                                }),
                            )
                            .track_scroll(&self.prs_scroll)
                            .size_full()
                            .into_any_element()
                        }),
                )
                .into_any_element()
        };

        let right = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(rgb(p.bg_canvas))
            .flex()
            .flex_col()
            .child(match selected_pr_obj {
                None => div().flex_1().flex().flex_col().items_center().justify_center().gap(px(SPACE_2)).child(
                    if self.github_remote.is_none() {
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(SPACE_3))
                            .max_w(px(420.0))
                            .px(px(24.0))
                            .child(icon("icons/branch.svg", 24.0, p.text_muted))
                            .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("No GitHub remote configured"))
                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).whitespace_normal().text_center().child("Add a GitHub or GitHub Enterprise remote to view Pull Requests, Actions, and submit reviews."))
                            .child(primary_btn("pr_add_remote_cta", "Add GitHub remote…", true, &p).on_click(cx.listener(|this, _, _, cx| {
                                this.settings_category = SettingsCategory::Git;
                                this.open_settings_modal(cx);
                            })))
                            .into_any_element()
                    } else {
                        render_diff_empty_state(
                            "icons/branch.svg",
                            "Select a pull request",
                            "Choose a PR from the list to inspect changed files or submit a review.",
                            p.text_muted,
                            &p,
                        )
                    },
                ).into_any_element(),
                Some(pr) => {
                    let url = pr.html_url.clone();
                    let pr_num = pr.number;
                    let pr_title = pr.title.clone();
                    let pr_head = pr.head.branch_ref.clone();
                    let pr_base = pr.base.branch_ref.clone();
                    let pr_open = pr.state == "open";
                    let pr_for_merge = pr.clone();
                    let url_copy = url.clone();
                    let title_copy = pr_title.clone();
                    let br_copy = format!("{pr_head} → {pr_base}");
                    let ms_opt = self.pr_detail.as_ref().and_then(|d| d.mergeable_state.clone());
                    let is_behind = ms_opt.as_deref() == Some("behind");
                    let ms_badge = ms_opt.as_deref().map(|s| match s {
                        "clean" => ("Ready to merge", p.add_fg, p.add_bg),
                        "dirty" => ("Conflicts", p.del_fg, p.del_bg),
                        "behind" => ("Out of date", p.mod_fg, p.mod_bg),
                        "blocked" => ("Blocked", p.mod_fg, p.mod_bg),
                        "unstable" => ("Checks failing", p.del_fg, p.del_bg),
                        _ => (s, p.text_muted, p.bg_elevated),
                    });
                    let pr_files = self.pr_files.clone();
                    let files_len = pr_files.len();
                    let (ci_lbl, ci_fg, ci_bg) = match pr.ci_status {
                        CheckStatus::Passing => ("CI Passing", p.add_fg, p.add_bg),
                        CheckStatus::Failing => ("CI Failing", p.del_fg, p.del_bg),
                        CheckStatus::Pending => ("CI Pending", p.mod_fg, p.mod_bg),
                        CheckStatus::Unknown => ("No CI", p.text_muted, p.bg_elevated),
                    };
                    let body_txt = pr.body.clone().unwrap_or_default();
                    let body_preview: String = body_txt.lines().take(4).collect::<Vec<_>>().join("\n");
                    let pending_n = self.pr_pending_review.len();
                    let checks_runs = self.pr_checks_runs.clone();
                    let checks_n = checks_runs.len();
                    let checks_failed = checks_runs.iter().filter(|c| c.conclusion == "failure" || c.conclusion == "timed_out" || c.conclusion == "cancelled").count();
                    let checks_passed = checks_runs.iter().filter(|c| c.conclusion == "success").count();
                    let (auto_ci_lbl, auto_ci_fg, auto_ci_bg) = if self.pr_checks_loading {
                        ("Checks…".to_string(), p.mod_fg, p.mod_bg)
                    } else if checks_failed > 0 {
                        (format!("✕ {checks_failed}/{checks_n} checks"), p.del_fg, p.del_bg)
                    } else if checks_n > 0 && checks_passed == checks_n {
                        (format!("✓ {checks_passed}/{checks_n} passed"), p.add_fg, p.add_bg)
                    } else if checks_n > 0 {
                        (format!("● {checks_passed}/{checks_n} checks"), p.mod_fg, p.mod_bg)
                    } else {
                        (ci_lbl.to_string(), ci_fg, ci_bg)
                    };
                    let header_collapsed = self.pr_header_collapsed;
                    let menu_open = self.pr_menu_open;
                    let pr_ed = pr.clone();
                    let pr_node_info = self.pr_detail.as_ref().map(|dt| (dt.node_id.clone(), dt.draft));
                    let pr_is_draft = pr_node_info.as_ref().map(|(_, dr)| *dr).unwrap_or(pr.draft);
                    let pr_node_id = pr_node_info.map(|(id, _)| id).unwrap_or_default();
                    let pr_title_close = pr_title.clone();
                    let url_menu = url.clone();
                    let url_copy_m = url_copy.clone();
                    let title_copy_m = title_copy.clone();
                    let br_copy_m = br_copy.clone();
                    let files_filter_q = self.pr_files_filter_input.read(cx).value().trim().to_ascii_lowercase();
                    let mut filtered_files: Vec<(usize, PrChangedFile)> = pr_files
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| files_filter_q.is_empty() || f.filename.to_ascii_lowercase().contains(&files_filter_q))
                        .map(|(i, f)| (i, f.clone()))
                        .collect();
                    filtered_files.sort_by(|a, b| a.1.filename.cmp(&b.1.filename));
                    let pr_paths: Vec<&str> = pr_files.iter().map(|f| f.filename.as_str()).collect();
                    let (pr_art_cnt, pr_art_rules) = oxide_core::service::detect_build_artifacts(&pr_paths);
                    let viewed_cnt = pr_files.iter().filter(|f| self.pr_viewed_files.contains(&f.filename)).count();
                    let files_w = self.pr_files_width.clamp(190.0, 460.0);
                    let pr_tree = self.pr_files_tree_view;

                    div().relative().flex_1().min_h_0().flex().flex_col()
                        // Compact / collapsible PR Header
                        .child(
                            div().px(px(14.0)).py(px(8.0)).bg(rgb(p.bg_panel)).border_b_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(6.0))
                                .child(
                                    div().flex().items_center().justify_between().gap(px(10.0))
                                        .child(
                                            div().flex_1().min_w_0().flex().items_center().gap(px(7.0))
                                                .child(
                                                    div().id("pr_hdr_tog").w(px(20.0)).h(px(20.0)).rounded(px(R_SM)).hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex().items_center().justify_center().cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pr_header_collapsed = !this.pr_header_collapsed;
                                                            cx.notify();
                                                        }))
                                                        .child(icon(if header_collapsed { "icons/chevron-right.svg" } else { "icons/chevron-down.svg" }, 12.0, p.text_muted)),
                                                )
                                                .child(div().text_size(px(FONT_MD)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(pr.title.clone()))
                                                .child(div().flex_shrink_0().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(format!("#{}", pr.number)))
                                                .child(pill_badge(pr.state.clone(), if pr_open { p.add_fg } else { p.text_sec }, if pr_open { p.add_bg } else { p.bg_elevated }))
                                                .when(pr.draft, |d| d.child(pill_badge("Draft", p.text_muted, p.bg_elevated)))
                                                // Single auto-loaded checks badge -> opens Checks tab
                                                .child(
                                                    div().id("pr_checks_badge").cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pr_detail_tab = PrDetailTab::Checks;
                                                            cx.notify();
                                                        }))
                                                        .child(pill_badge(auto_ci_lbl, auto_ci_fg, auto_ci_bg)),
                                                )
                                                .when_some(ms_badge, |d, (lbl, fg, bg)| d.child(pill_badge(lbl, fg, bg))),
                                        )
                                        .child(
                                            div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                                .when(pr_open && is_behind, |d| {
                                                    d.child(secondary_btn("pr_upd_br", "Update branch", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.do_update_pr_branch(pr_num);
                                                        cx.notify();
                                                    })))
                                                })
                                                .when(self.pr_detail.as_ref().is_some_and(|dt| dt.mergeable == Some(false)), |d| {
                                                    let b_res = pr_base.clone();
                                                    d.child(danger_btn("pr_resolve_btn", "Resolve Conflicts", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.do_resolve_pr_conflicts(pr_num, b_res.clone());
                                                        this.active_tab = ActiveTab::Changes;
                                                        cx.notify();
                                                    })))
                                                })
                                                .child(
                                                    secondary_btn(
                                                        "pr_review_popup_btn",
                                                        if pending_n > 0 { format!("Review changes ({pending_n})") } else { "Review changes".to_string() },
                                                        &p,
                                                    ).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.pr_menu_open = false;
                                                        let own_pr = this.is_own_pr(pr_num);
                                                        if own_pr && this.pr_review_event != "COMMENT" {
                                                            this.pr_review_event = "COMMENT";
                                                        }
                                                        let ph = if own_pr {
                                                            "Write a review comment for your pull request…"
                                                        } else {
                                                            "Write a review comment (optional for Approve)…"
                                                        };
                                                        this.pr_review_input.update(cx, |i, cx| i.set_placeholder(ph, cx));
                                                        this.modal = Some(Modal::ReviewPr { pr_number: pr_num });
                                                        cx.notify();
                                                    })),
                                                )
                                                .when(pr_open && !pr.draft, |d| {
                                                    d.child(primary_btn("pr_merge_btn", "Merge…", !self.busy, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.pr_menu_open = false;
                                                        this.open_merge_pr_modal(&pr_for_merge, cx);
                                                    })))
                                                })
                                                // Single "…" overflow menu button (replaces duplicate Copy row & clutter)
                                                .child(
                                                    div().id("pr_more_btn").h(px(26.0)).w(px(28.0)).rounded(px(R_MD))
                                                        .bg(rgb(if menu_open { p.accent_bg } else { p.bg_elevated }))
                                                        .border_1().border_color(rgb(if menu_open { p.accent } else { p.border_subtle }))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex().items_center().justify_center().cursor_default()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pr_menu_open = !this.pr_menu_open;
                                                            cx.notify();
                                                        }))
                                                        .child(icon("icons/more.svg", 14.0, if menu_open { p.accent } else { p.text_sec })),
                                                ),
                                        ),
                                )
                                .when(!header_collapsed, |d| {
                                    d.child(
                                        div().flex().items_center().justify_between().gap(px(8.0)).flex_wrap().pl(px(27.0))
                                            .child(
                                                div().flex().items_center().gap(px(8.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_sec))
                                                    .child(format!("@{}", pr.user.login))
                                                    .child(div().font_family("Cascadia Mono").text_color(rgb(p.accent)).child(format!("{pr_head} → {pr_base}"))),
                                            )
                                            .when(!self.pr_labels.is_empty() || !self.pr_reviewers.is_empty() || !self.pr_assignees.is_empty(), |d2| {
                                                d2.child(
                                                    div().flex().items_center().gap(px(5.0)).flex_wrap().text_size(px(10.0))
                                                        .children(self.pr_labels.iter().take(6).cloned().map(|lb| pill_badge(lb, p.accent, p.accent_bg)))
                                                        .children(self.pr_reviewers.iter().take(4).cloned().map(|rv| pill_badge(format!("rev:@{rv}"), p.mod_fg, p.mod_bg)))
                                                        .children(self.pr_assignees.iter().take(4).cloned().map(|asg| pill_badge(format!("@{asg}"), p.add_fg, p.add_bg))),
                                                )
                                            }),
                                    )
                                    .when(!body_preview.trim().is_empty(), |d2| {
                                        let linked = oxide_core::service::parse_pr_linked_issues(&body_preview);
                                        let issue_base = pr.html_url.split("/pull/").next().unwrap_or("").to_string();
                                        d2.child(
                                            div()
                                                .ml(px(27.0))
                                                .p(px(8.0))
                                                .rounded(px(R_MD))
                                                .bg(rgb(p.bg_canvas))
                                                .border_1()
                                                .border_color(rgb(p.border_subtle))
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.5))
                                                .children(render_simple_markdown_preview(&body_preview, &p)),
                                        )
                                            .when(!linked.is_empty() && !issue_base.is_empty(), |d3| {
                                                d3.child(div().pl(px(27.0)).flex().items_center().gap(px(5.0)).flex_wrap()
                                                    .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child("Linked:"))
                                                    .children(linked.into_iter().enumerate().map(|(ix, num)| {
                                                        let iurl = format!("{issue_base}/issues/{num}");
                                                        div().id(("priss", ix)).px(px(6.0)).py(px(1.0)).rounded(px(R_SM))
                                                            .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                            .font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.accent))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(move |this, _, _, _| {
                                                                if let Err(e) = git_ops::open_url(&iurl) {
                                                                    this.show_error(e);
                                                                }
                                                            }))
                                                            .child(div().underline().child(format!("#{num}")))
                                                    })))
                                            })
                                    })
                                }),
                        )
                        // Detail tabs (Checks merged into header status badge — single element!)
                        .child(
                            div().px(px(14.0)).py(px(5.0)).border_b_1().border_color(rgb(p.border_subtle)).bg(rgb(p.bg_panel))
                                .flex().items_center().justify_between().gap(px(8.0))
                                .child(
                                    div().flex().items_center().gap(px(4.0)).children([
                                        (PrDetailTab::Files, format!("Files ({files_len})")),
                                        (PrDetailTab::Conversation, format!("Conversation ({})", self.pr_timeline.len())),
                                        (PrDetailTab::Commits, format!("Commits ({})", self.pr_commits.len())),
                                    ].into_iter().enumerate().map(|(ix, (tab, lbl))| {
                                        let active = self.pr_detail_tab == tab;
                                        div().id(("prdtab", ix)).px(px(10.0)).py(px(4.0)).rounded(px(R_SM))
                                            .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                            .text_size(px(FONT_XS)).font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                            .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                            .cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pr_detail_tab = tab;
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    })),
                                )
                                .when(self.pr_detail_tab == PrDetailTab::Files && files_len > 0, |d| {
                                    d.child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("{viewed_cnt}/{files_len} viewed")))
                                }),
                        )
                        .when(pr_art_cnt > 0 && !self.artifacts_banner_dismissed, |d| {
                            d.child(self.render_artifacts_banner("pr_art", pr_art_cnt, pr_art_rules, cx))
                        })
                        .child(
                            div().flex_1().min_h_0().overflow_hidden().flex().flex_col().child(match self.pr_detail_tab {
                                PrDetailTab::Files => {
                                    if self.pr_files_loading {
                                        render_diff_empty_state("icons/clock.svg", "Loading changed files…", "", p.accent, &p)
                                    } else if files_len == 0 {
                                        render_diff_empty_state("icons/file-diff.svg", "No changed files", "", p.text_muted, &p)
                                    } else {
                                        // History-like side-by-side resizable file list/tree (left) + shared diff with inline comments (right)
                                        let files_pane = div().w(px(files_w)).h_full().flex_shrink_0().bg(rgb(p.bg_panel)).border_r_1().border_color(rgb(p.border_subtle))
                                            .flex().flex_col()
                                            .child(
                                                div().p(px(6.0)).border_b_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(5.0))
                                                    .child(self.pr_files_filter_input.clone())
                                                    .child(
                                                        div().flex().items_center().justify_between().text_size(px(10.0)).text_color(rgb(p.text_muted))
                                                            .child(format!("{} of {files_len} files", filtered_files.len()))
                                                            .child(
                                                                div().flex().items_center().gap(px(2.0))
                                                                    .child(div().id("prf_list").px(px(6.0)).py(px(1.0)).rounded(px(R_SM))
                                                                        .bg(rgb(if !pr_tree { p.accent_bg } else { p.bg_elevated }))
                                                                        .text_color(rgb(if !pr_tree { p.accent } else { p.text_muted }))
                                                                        .cursor_default()
                                                                        .on_click(cx.listener(|this, _, _, cx| { this.pr_files_tree_view = false; cx.notify(); }))
                                                                        .child("List"))
                                                                    .child(div().id("prf_tree").px(px(6.0)).py(px(1.0)).rounded(px(R_SM))
                                                                        .bg(rgb(if pr_tree { p.accent_bg } else { p.bg_elevated }))
                                                                        .text_color(rgb(if pr_tree { p.accent } else { p.text_muted }))
                                                                        .cursor_default()
                                                                        .on_click(cx.listener(|this, _, _, cx| { this.pr_files_tree_view = true; cx.notify(); }))
                                                                        .child("Tree"))
                                                                    .when(self.config.ai.is_enabled(), |d| {
                                                                        d.child(
                                                                            div().id("prf_ai_rev").px(px(6.0)).py(px(1.0)).rounded(px(R_SM))
                                                                                .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                                                .text_color(rgb(p.accent)).cursor_default()
                                                                                .flex().items_center().gap(px(3.0))
                                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                                    this.do_ai_review_pr(pr_num, cx);
                                                                                }))
                                                                                .child(icon("icons/sparkles.svg", 9.5, p.accent))
                                                                                .child("Review"),
                                                                        )
                                                                    }),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div().flex_1().min_h_0().overflow_hidden().child(
                                                    uniform_list(
                                                        "pr_files_list",
                                                        filtered_files.len(),
                                                        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                                            let p = this.palette;
                                                            range.map(|row_i| {
                                                                let (orig_ix, f) = &filtered_files[row_i];
                                                                let orig_ix = *orig_ix;
                                                                let is_sel = this.selected_pr_file_ix == Some(orig_ix);
                                                                let viewed = this.pr_viewed_files.contains(&f.filename);
                                                                let cmt_cnt = this.pr_inline_comments.iter().filter(|c| c.path == f.filename).count();
                                                                let (dir, name) = split_display_path(&f.filename);
                                                                let depth = if pr_tree && !dir.is_empty() { dir.split('/').count().min(4) } else { 0 };
                                                                let fname_tog = f.filename.clone();
                                                                let st_col = match f.status.as_str() {
                                                                    "added" => p.add_fg,
                                                                    "removed" => p.del_fg,
                                                                    _ => p.mod_fg,
                                                                };
                                                                let vw_hov = this.pr_viewed_hover_ix == Some(orig_ix);
                                                                div().id(("prfrow", orig_ix)).h(px(30.0)).w_full().pl(px(8.0 + (depth as f32) * 10.0)).pr(px(8.0))
                                                                    .bg(if is_sel { rgb(p.bg_selected) } else { rgba(TRANSPARENT) })
                                                                    .hover(|s| if is_sel { s } else { s.bg(rgb(p.bg_hover)) })
                                                                    .border_b_1().border_color(rgb(p.border_subtle))
                                                                    .flex().items_center().justify_between().gap(px(6.0)).cursor_default()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.pr_inline_draft_line = None;
                                                                        this.pr_inline_draft_end = None;
                                                                        this.select_pr_file(orig_ix);
                                                                        cx.notify();
                                                                    }))
                                                                    .child(
                                                                        div().flex().items_center().gap(px(5.0)).flex_1().min_w_0()
                                                                            .child(
                                                                                div().relative().flex().items_center()
                                                                                    .child(
                                                                                        div().id(("pr_vw", orig_ix)).w(px(13.0)).h(px(13.0)).flex_shrink_0().rounded(px(3.0))
                                                                                            .border_1().border_color(rgb(if viewed { p.add_fg } else { p.border }))
                                                                                            .bg(if viewed { rgb(p.add_fg) } else { rgba(TRANSPARENT) })
                                                                                            .flex().items_center().justify_center()
                                                                                            .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                                                                                                if *hov {
                                                                                                    this.pr_viewed_hover_ix = Some(orig_ix);
                                                                                                } else if this.pr_viewed_hover_ix == Some(orig_ix) {
                                                                                                    this.pr_viewed_hover_ix = None;
                                                                                                }
                                                                                                cx.notify();
                                                                                            }))
                                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                                cx.stop_propagation();
                                                                                                if !this.pr_viewed_files.remove(&fname_tog) {
                                                                                                    this.pr_viewed_files.insert(fname_tog.clone());
                                                                                                }
                                                                                                cx.notify();
                                                                                            }))
                                                                                            .when(viewed, |d| d.child(icon("icons/check.svg", 9.0, p.text_on_accent))),
                                                                                    )
                                                                                    .when(vw_hov, |d| {
                                                                                        d.child(
                                                                                            div().absolute().left(px(17.0)).px(px(5.0)).py(px(1.0)).rounded(px(R_SM))
                                                                                                .bg(rgb(p.bg_overlay)).border_1().border_color(rgb(p.border))
                                                                                                .text_size(px(9.5)).text_color(rgb(p.text_pri)).whitespace_nowrap()
                                                                                                .child(if viewed { "Viewed (click to unmark)" } else { "Mark Viewed" }),
                                                                                        )
                                                                                    }),
                                                                            )
                                                                            .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(st_col)).flex_shrink_0().child(f.status.chars().next().unwrap_or('M').to_ascii_uppercase().to_string()))
                                                                            .child(div().text_size(px(FONT_XS)).text_color(rgb(if viewed { p.text_muted } else { p.text_pri })).flex_shrink_0().child(name.to_string()))
                                                                            .when(!dir.is_empty(), |d| {
                                                                                d.child(div().flex_1().min_w_0().truncate().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(dir.to_string()))
                                                                            }),
                                                                    )
                                                                    .child(
                                                                        div().flex().items_center().gap(px(4.0)).flex_shrink_0().font_family("Cascadia Mono").text_size(px(10.0))
                                                                            .when(cmt_cnt > 0, |d| d.child(pill_badge(format!("💬{cmt_cnt}"), p.accent, p.accent_bg)))
                                                                            .child(div().text_color(rgb(p.add_fg)).child(format!("+{}", f.additions)))
                                                                            .child(div().text_color(rgb(p.del_fg)).child(format!("-{}", f.deletions))),
                                                                    )
                                                            }).collect()
                                                        }),
                                                    )
                                                    .track_scroll(&self.pr_files_scroll)
                                                    .size_full(),
                                                ),
                                            );

                                        let diff_pane = if let Some(fix) = self.selected_pr_file_ix {
                                            let fname = pr_files.get(fix).map(|f| f.filename.clone()).unwrap_or_default();
                                            let file_cmts: Vec<_> = self.pr_inline_comments.iter().filter(|c| c.path == fname).cloned().collect();
                                            let mut cmts_by_line: HashMap<u32, Vec<_>> = HashMap::new();
                                            for c in &file_cmts {
                                                cmts_by_line.entry(c.line).or_default().push(c.clone());
                                            }
                                            let head_sha_cmt = pr.head.sha.clone();
                                            let draft_line = self.pr_inline_draft_line;
                                            let draft_end = self.pr_inline_draft_end;
                                            let resolved_ids = self.pr_resolved_comment_ids.clone();
                                            let is_split = self.split_diff;
                                            let dfs = self.config.diff_font_size;
                                            let row_h = diff_row_height(dfs);
                                            let hs = self.diff_hscroll;
                                            let ww = self.diff_word_wrap;
                                            let show_ws = self.show_whitespace;
                                            let lang = self.pr_diff_lang;
                                            let fname_hdr = fname.clone();
                                            let (pr_dir_str, pr_name_str) = match fname_hdr.rsplit_once('/') {
                                                Some((d, n)) => (format!("{d}/"), n.to_string()),
                                                None => (String::new(), fname_hdr.clone()),
                                            };
                                            let pr_stats = pr_files.get(fix).map(|f| (f.additions, f.deletions));
                                            let rows_snap = self.pr_diff_rows.clone();
                                            if rows_snap.is_empty() {
                                                render_diff_empty_state("icons/file-diff.svg", "No inline patch available", &fname, p.text_muted, &p)
                                            } else {
                                                div().flex_1().min_w_0().min_h_0().flex().flex_col()
                                                    .child(
                                                        div().h(px(32.0)).px(px(12.0)).bg(rgb(p.bg_panel)).border_b_1().border_color(rgb(p.border_subtle))
                                                            .flex().items_center().justify_between().gap(px(8.0)).overflow_hidden()
                                                            .child(
                                                                div().flex().items_center().gap(px(SPACE_2)).flex_1().min_w_0().overflow_hidden()
                                                                    .child(icon("icons/file-diff.svg", 13.0, p.text_muted))
                                                                    .child(
                                                                        div().flex().items_center().min_w_0().overflow_hidden().whitespace_nowrap()
                                                                            .child(div().min_w_0().truncate().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(pr_dir_str))
                                                                            .child(div().flex_shrink_0().whitespace_nowrap().text_size(px(FONT_SM)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(pr_name_str)),
                                                                    )
                                                                    .when_some(pr_stats, |d, (adds, dels)| {
                                                                        d.child(div().flex_shrink_0().whitespace_nowrap().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.add_fg)).child(format!("+{adds}")))
                                                                            .child(div().flex_shrink_0().whitespace_nowrap().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.del_fg)).child(format!("-{dels}")))
                                                                    }),
                                                            )
                                                            .child(
                                                                div().flex().items_center().gap(px(8.0)).flex_shrink_0()
                                                                    .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(match file_cmts.len() {
                                                                        0 => "No comments".to_string(),
                                                                        1 => "1 comment".to_string(),
                                                                        n => format!("{n} comments"),
                                                                    }))
                                                                    .child({
                                                                        let rm_file = fname.clone();
                                                                        let pr_head_ref = pr.head.branch_ref.clone();
                                                                        let pr_head_sha = pr.head.sha.clone();
                                                                        let pr_num_rm = pr.number;
                                                                        secondary_btn("pr_rm_file", "Remove…", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            let on_pr_branch = this.status.branch == pr_head_ref
                                                                                || this.status.branch == format!("pr-{pr_num_rm}")
                                                                                || (!pr_head_sha.is_empty() && this.status.head_oid.starts_with(&pr_head_sha[..pr_head_sha.len().min(7)]));
                                                                            if !on_pr_branch {
                                                                                this.set_toast(format!("Checkout PR #{pr_num_rm} ({pr_head_ref}) first to remove files from it."), false);
                                                                                cx.notify();
                                                                                return;
                                                                            }
                                                                            let head_oid = this.status.head_oid.clone();
                                                                            let short: String = head_oid.chars().take(7).collect();
                                                                            this.modal = Some(Modal::RemoveFilesFromCommit {
                                                                                commit_hash: head_oid,
                                                                                commit_short: short,
                                                                                paths: vec![rm_file.clone()],
                                                                                is_head: true,
                                                                                amend_head: false,
                                                                                keep_in_worktree: true,
                                                                                source_label: format!("PR #{pr_num_rm}"),
                                                                            });
                                                                            cx.notify();
                                                                        }))
                                                                    })
                                                                    .child(render_diff_mode_toggle(
                                                                        "pr_dmode",
                                                                        is_split,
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
                                                    .when(is_split, |d| d.child(render_split_column_header("OLD (Base)", "NEW (PR)", &p)))
                                                    .child({
                                                        let use_wrap = ww && rows_snap.len() <= 2500;
                                                        let scroll_markers = render_diff_scroll_markers(
                                                            &rows_snap,
                                                            &p,
                                                            cx.listener(|this, _target_ix: &usize, _, cx| {
                                                                this.diff_hscroll = 0.0;
                                                                cx.notify();
                                                            }),
                                                        );
                                                        let body_el = div().id("pr_diff_scroll_body").flex_1().min_w_0().min_h_0().overflow_y_scroll()
                                                            .flex().flex_col()
                                                            .children(rows_snap.into_iter().enumerate().map(|(ix, row)| {
                                                                let hunk_idx_opt = match &row {
                                                                    DiffDisplayRow::HunkHeader { hunk_idx, .. } => Some(*hunk_idx),
                                                                    _ => None,
                                                                };
                                                                let line_no_opt = match &row {
                                                                    DiffDisplayRow::Unified { line, .. } if line.new_line > 0 => Some(line.new_line),
                                                                    DiffDisplayRow::Unified { line, .. } if line.old_line > 0 => Some(line.old_line),
                                                                    DiffDisplayRow::Split { right: Some((line, _)), .. } if line.new_line > 0 => Some(line.new_line),
                                                                    DiffDisplayRow::Split { left: Some((line, _)), .. } if line.old_line > 0 => Some(line.old_line),
                                                                    _ => None,
                                                                };
                                                                let is_hovered = self.pr_hover_row == Some(ix);
                                                                let on_hunk = cx.listener(move |this, _, _, cx| {
                                                                    if let Some(hi) = hunk_idx_opt {
                                                                        if !this.pr_collapsed_hunks.remove(&hi) {
                                                                            this.pr_collapsed_hunks.insert(hi);
                                                                        }
                                                                        this.rebuild_pr_diff_rows();
                                                                        cx.notify();
                                                                    }
                                                                });
                                                                let row_el = if use_wrap {
                                                                    render_wrapped_diff_row("pr_wr", ix, row, lang, dfs, show_ws, &p, on_hunk, None)
                                                                } else {
                                                                    render_diff_row_element_hscroll("pr_dr", ix, row, lang, dfs, show_ws, false, hs, &p, on_hunk, None)
                                                                };
                                                                let mut line_cmts: Vec<_> = line_no_opt
                                                                    .and_then(|ln| cmts_by_line.get(&ln))
                                                                    .cloned()
                                                                    .unwrap_or_default();
                                                                let show_composer = line_no_opt.is_some() && draft_line == line_no_opt;
                                                                let ln_val = line_no_opt.unwrap_or(0);
                                                                let fname_post = fname.clone();
                                                                let sha_post = head_sha_cmt.clone();
                                                                let fname_pend = fname.clone();
                                                                let has_below = !line_cmts.is_empty() || show_composer;
                                                                let code_row = div()
                                                                    .id(("pr_drow_hov", ix))
                                                                    .relative()
                                                                    .flex()
                                                                    .items_center()
                                                                    .w_full()
                                                                    .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                                                                        if *hov {
                                                                            if this.pr_hover_row != Some(ix) {
                                                                                this.pr_hover_row = Some(ix);
                                                                                cx.notify();
                                                                            }
                                                                        } else if this.pr_hover_row == Some(ix) {
                                                                            this.pr_hover_row = None;
                                                                            cx.notify();
                                                                        }
                                                                    }))
                                                                    .child(
                                                                        div().id(("pr_gplus", ix)).w(px(22.0)).h(px(row_h)).flex_shrink_0()
                                                                            .flex().items_center().justify_center()
                                                                            .bg(rgb(p.bg_panel))
                                                                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                                                                if line_no_opt.is_some() && !ev.modifiers.shift {
                                                                                    this.pr_list_drag_start_line = Some(ln_val);
                                                                                }
                                                                            }))
                                                                            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                                                                if let Some(start) = this.pr_list_drag_start_line.take() {
                                                                                    if line_no_opt.is_some() && start != ln_val {
                                                                                        let (a, b) = if start < ln_val { (start, ln_val) } else { (ln_val, start) };
                                                                                        this.pr_inline_draft_line = Some(a);
                                                                                        this.pr_inline_draft_end = Some(b);
                                                                                        cx.notify();
                                                                                    }
                                                                                }
                                                                            }))
                                                                            .when(line_no_opt.is_some(), |d| {
                                                                                d.child(
                                                                                    div().id(("pr_gplus_b", ix)).w(px(16.0)).h(px(16.0)).rounded(px(R_SM))
                                                                                        .bg(rgb(p.accent)).opacity(if is_hovered { 1.0 } else { 0.25 }).hover(|s| s.opacity(1.0))
                                                                                        .flex().items_center().justify_center()
                                                                                        .text_size(px(11.0)).font_weight(FontWeight::BOLD).text_color(rgb(p.text_on_accent))
                                                                                        .cursor_default()
                                                                                        .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                                                                                            if *hov {
                                                                                                this.pr_hover_row = Some(ix);
                                                                                                cx.notify();
                                                                                            }
                                                                                        }))
                                                                                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                                                                            if ev.modifiers().shift {
                                                                                                if let Some(s) = this.pr_inline_draft_line {
                                                                                                    if ln_val >= s {
                                                                                                        this.pr_inline_draft_end = Some(ln_val);
                                                                                                    } else {
                                                                                                        this.pr_inline_draft_end = Some(s);
                                                                                                        this.pr_inline_draft_line = Some(ln_val);
                                                                                                    }
                                                                                                } else {
                                                                                                    this.pr_inline_draft_line = Some(ln_val);
                                                                                                    this.pr_inline_draft_end = None;
                                                                                                }
                                                                                            } else {
                                                                                                this.pr_inline_draft_line = Some(ln_val);
                                                                                                this.pr_inline_draft_end = None;
                                                                                            }
                                                                                            cx.notify();
                                                                                        }))
                                                                                        .child("+"),
                                                                                )
                                                                            }),
                                                                    )
                                                                    .child(div().flex_1().min_w_0().child(row_el));
                                                                if !has_below {
                                                                    code_row.into_any_element()
                                                                } else {
                                                                    div().flex().flex_col().w_full()
                                                                        .child(code_row)
                                                                        .children(line_cmts.drain(..).enumerate().map(|(ci, ic)| {
                                                                            let cid = ic.id;
                                                                            let is_res = resolved_ids.contains(&cid);
                                                                            let b_edit = ic.body.clone();
                                                                            div().ml(px(56.0)).mr(px(16.0)).max_w(px(700.0)).my(px(4.0)).p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(if is_res { p.add_fg } else { p.border }))
                                                                                .flex().flex_col().gap(px(4.0)).text_size(px(FONT_XS))
                                                                                .child(
                                                                                    div().flex().items_center().justify_between().gap(px(8.0))
                                                                                        .child(div().flex().items_center().gap(px(6.0))
                                                                                            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("@{}", ic.author)))
                                                                                            .child(pill_badge(format!("L{}", ic.line), p.accent, p.accent_bg))
                                                                                            .when(is_res, |d| d.child(pill_badge("Resolved", p.add_fg, p.add_bg))))
                                                                                        .child(
                                                                                            div().flex().items_center().gap(px(4.0))
                                                                                                .child(secondary_btn(("pr_ir_rep", ix * 100 + ci), "Reply", &p).h(px(18.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                                    this.pr_inline_reply_to = Some(cid);
                                                                                                    this.pr_detail_tab = PrDetailTab::Conversation;
                                                                                                    cx.notify();
                                                                                                })))
                                                                                                .child(secondary_btn(("pr_ir_res", ix * 100 + ci), if is_res { "Unresolve" } else { "Resolve" }, &p).h(px(18.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                                    let was_resolved = this.pr_resolved_comment_ids.contains(&cid);
                                                                                                    let next = !was_resolved;
                                                                                                    if next { this.pr_resolved_comment_ids.insert(cid); } else { this.pr_resolved_comment_ids.remove(&cid); }
                                                                                                    if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                                                        let tid = format!("PRRT_{cid}");
                                                                                                        this.run_write_action_optimistic(
                                                                                                            WriteAction::ResolvePrThread,
                                                                                                            "Updating thread…",
                                                                                                            Some(OptimisticPrRollback::RestoreThreadResolved { comment_id: cid, was_resolved }),
                                                                                                            move || {
                                                                                                                github::resolve_pr_review_thread(&gh, &tok, &tid, next)?;
                                                                                                                Ok(if next { "Thread resolved" } else { "Thread unresolved" }.to_string())
                                                                                                            },
                                                                                                            false,
                                                                                                        );
                                                                                                    }
                                                                                                    cx.notify();
                                                                                                })))
                                                                                                .child(secondary_btn(("pr_ir_ed", ix * 100 + ci), "Edit", &p).h(px(18.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                                    this.pr_inline_draft_line = Some(ln_val);
                                                                                                    this.pr_inline_draft_input.update(cx, |i, cx| i.set_value(b_edit.clone(), cx));
                                                                                                    cx.notify();
                                                                                                }))),
                                                                                        ),
                                                                                )
                                                                                .child(div().text_color(rgb(p.text_sec)).child(ic.body))
                                                                        }))
                                                                        .when(show_composer, |d| {
                                                                            let rng_lbl = match draft_end {
                                                                                Some(e) => format!("Lines {ln_val}–{e} (Shift+click gutter for range)"),
                                                                                None => format!("Line {ln_val} (Shift+click gutter for range)"),
                                                                            };
                                                                            d.child(
                                                                                div().ml(px(56.0)).mr(px(16.0)).max_w(px(700.0)).my(px(4.0)).p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.accent))
                                                                                    .flex().flex_col().gap(px(6.0))
                                                                                    .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.accent)).child(rng_lbl))
                                                                                    .child(self.pr_inline_draft_input.clone())
                                                                                    .child(
                                                                                        div().flex().items_center().justify_end().gap(px(6.0))
                                                                                            .child(secondary_btn("pr_inl_cancel", "Cancel", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.pr_inline_draft_line = None;
                                                                                                this.pr_inline_draft_end = None;
                                                                                                this.pr_inline_draft_input.update(cx, |i, cx| i.clear(cx));
                                                                                                cx.notify();
                                                                                            })))
                                                                                            .child(secondary_btn("pr_inl_start", "Start a review", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                                let txt = this.pr_inline_draft_input.read(cx).value().trim().to_string();
                                                                                                if !txt.is_empty() {
                                                                                                    this.pr_pending_review.push((fname_pend.clone(), ln_val, draft_end, txt));
                                                                                                    this.pr_inline_draft_input.update(cx, |i, cx| i.clear(cx));
                                                                                                    this.pr_inline_draft_line = None;
                                                                                                    this.pr_inline_draft_end = None;
                                                                                                    this.set_toast("Added to pending review — click Review changes to submit", false);
                                                                                                }
                                                                                                cx.notify();
                                                                                            })))
                                                                                            .child(primary_btn("pr_inl_add", "Add review comment", !self.busy, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                                                let txt = this.pr_inline_draft_input.read(cx).value().trim().to_string();
                                                                                                if txt.is_empty() {
                                                                                                    this.show_error("Enter a comment first.".to_string());
                                                                                                } else if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                                                    let req_gen = this.pr_files_req_gen.load(Ordering::Relaxed);
                                                                                                    let tx = this.tx.clone();
                                                                                                    let path_c = fname_post.clone();
                                                                                                    let sha_c = sha_post.clone();
                                                                                                    this.pr_inline_draft_input.update(cx, |i, cx| i.clear(cx));
                                                                                                    this.pr_inline_draft_line = None;
                                                                                                    this.pr_inline_draft_end = None;
                                                                                                    this.run_write_action(WriteAction::PostPrInlineComment, "Posting review comment…", move || {
                                                                                                        if let Some(e) = draft_end {
                                                                                                            github::post_pr_multiline_comment(&gh, &tok, pr_num, &sha_c, &path_c, ln_val, e, &txt)?;
                                                                                                        } else {
                                                                                                            github::post_pr_inline_comment(&gh, &tok, pr_num, &sha_c, &path_c, ln_val, &txt)?;
                                                                                                        }
                                                                                                        if let Ok(list) = github::list_pr_review_comments(&gh, Some(&tok), pr_num) {
                                                                                                            let _ = tx.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, Ok(list)));
                                                                                                        }
                                                                                                        Ok("Posted inline review comment".to_string())
                                                                                                    }, false);
                                                                                                } else {
                                                                                                    this.show_error("Sign in to GitHub first.".to_string());
                                                                                                }
                                                                                                cx.notify();
                                                                                            }))),
                                                                                    ),
                                                                            )
                                                                        })
                                                                        .into_any_element()
                                                                }
                                                            }));
                                                        div()
                                                            .flex_1()
                                                            .min_h_0()
                                                            .min_w_0()
                                                            .flex()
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
                                                            .child(body_el)
                                                            .child(scroll_markers)
                                                    })
                                                    .child(render_diff_hscroll_bar(
                                                        "pr_hs",
                                                        hs,
                                                        ww,
                                                        &p,
                                                        cx.listener(|this, _, _, cx| { this.diff_hscroll = (this.diff_hscroll - 120.0).max(0.0); cx.notify(); }),
                                                        cx.listener(|this, _, _, cx| { this.diff_hscroll = (this.diff_hscroll + 120.0).min(2400.0); cx.notify(); }),
                                                        cx.listener(|this, _, _, cx| { this.diff_hscroll = 0.0; cx.notify(); }),
                                                        cx.listener(|this, _, _, cx| { this.diff_word_wrap = !this.diff_word_wrap; this.config.diff_word_wrap = this.diff_word_wrap; this.config.save(); cx.notify(); }),
                                                    ))
                                                    .into_any_element()
                                            }
                                        } else {
                                            render_diff_empty_state("icons/file-diff.svg", "Select a changed file", "Choose a file on the left to lazy-load its diff and comment inline.", p.text_muted, &p)
                                        };

                                        div().flex_1().min_h_0().flex()
                                            .child(files_pane)
                                            .child(
                                                div().id("pr_files_div").w(px(4.0)).h_full().flex_shrink_0()
                                                    .bg(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.accent)))
                                                    .cursor_col_resize()
                                                    .on_click(cx.listener(|this, ev: &gpui::ClickEvent, _, cx| {
                                                        if ev.click_count() >= 2 {
                                                            this.pr_files_width = 264.0;
                                                        } else {
                                                            this.pr_files_width = if this.pr_files_width < 320.0 { 360.0 } else { 220.0 };
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(diff_pane)
                                            .into_any_element()
                                    }
                                }
                                PrDetailTab::Conversation => {
                                    let tl = self.pr_timeline.clone();
                                    let inline_cmts = self.pr_inline_comments.clone();
                                    let reply_to = self.pr_inline_reply_to;
                                    div().flex_1().min_h_0().flex().flex_col().gap(px(8.0)).p(px(14.0))
                                        .child(
                                            div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                                .flex().flex_col().gap(px(6.0))
                                                .when_some(reply_to, |d, cid| {
                                                    d.child(div().flex().items_center().justify_between().text_size(px(10.0))
                                                        .child(pill_badge(format!("Replying to inline #{cid}"), p.accent, p.accent_bg))
                                                        .child(div().id("pr_cancel_rep").text_color(rgb(p.text_muted)).cursor_default()
                                                            .on_click(cx.listener(|this, _, _, cx| { this.pr_inline_reply_to = None; cx.notify(); }))
                                                            .child("Cancel")))
                                                })
                                                .child(self.pr_comment_input.clone())
                                                .child(
                                                    div().flex().items_center().justify_between().gap(px(6.0))
                                                        .child(
                                                            div().flex().items_center().gap(px(6.0)).flex_wrap()
                                                                .child(secondary_btn("pr_rev_cmts", format!("Refresh Inline ({})", inline_cmts.len()), &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                    if let (Some(gh), (_, tok)) = (this.github_remote.clone(), this.active_auth()) {
                                                                        let req_gen = this.pr_files_req_gen.load(Ordering::Relaxed);
                                                                        let tx = this.tx.clone();
                                                                        this.run_write_action(WriteAction::OptimizeSpeed, "Loading inline review comments…", move || {
                                                                            let list = github::list_pr_review_comments(&gh, tok.as_deref(), pr_num)?;
                                                                            let n = list.len();
                                                                            let _ = tx.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, Ok(list)));
                                                                            Ok(format!("Loaded {n} inline review comment(s) on PR #{pr_num}"))
                                                                        }, false);
                                                                    }
                                                                    cx.notify();
                                                                })))
                                                                .child(secondary_btn("pr_sug_btn", "Suggest", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                                    let cur = this.pr_comment_input.read(cx).value();
                                                                    let snippet = oxide_core::service::format_suggested_change(if cur.trim().is_empty() { "// suggested change" } else { cur.trim() });
                                                                    this.pr_comment_input.update(cx, |i, cx| i.set_value(snippet, cx));
                                                                    cx.notify();
                                                                })))
                                                                .children({
                                                                    let cur_val = self.pr_comment_input.read(cx).value();
                                                                    let last_tok = cur_val.split_whitespace().last().unwrap_or("").to_string();
                                                                    if last_tok.starts_with('@') || last_tok.starts_with('#') {
                                                                        let mut cands: Vec<String> = self.pr_reviewers.iter().map(|r| format!("@{r}")).collect();
                                                                        for a in &self.pr_assignees { cands.push(format!("@{a}")); }
                                                                        cands.push(format!("#{pr_num}"));
                                                                        oxide_core::service::autocomplete_mentions(&cands, &last_tok)
                                                                    } else {
                                                                        Vec::new()
                                                                    }
                                                                }.into_iter().take(4).enumerate().map(|(mi, sug)| {
                                                                    let s_ins = sug.clone();
                                                                    div().id(("pr_ment", mi)).px(px(5.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.accent_bg))
                                                                        .text_size(px(10.0)).text_color(rgb(p.accent)).cursor_default()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            let prev = this.pr_comment_input.read(cx).value();
                                                                            let next = format!("{prev} {s_ins}");
                                                                            this.pr_comment_input.update(cx, |i, cx| i.set_value(next, cx));
                                                                            cx.notify();
                                                                        }))
                                                                        .child(sug)
                                                                }))
                                                                .child(secondary_btn("pr_lbl_rev", "+ needs-review", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                    if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                        this.run_write_action(WriteAction::AddPrLabels, "Adding label…", move || {
                                                                            github::add_pr_labels(&gh, &tok, pr_num, &["needs-review".to_string()])?;
                                                                            Ok(format!("Added 'needs-review' label to PR #{pr_num}"))
                                                                        }, false);
                                                                    } else {
                                                                        this.show_error("Sign in to GitHub first.".to_string());
                                                                    }
                                                                    cx.notify();
                                                                }))),
                                                        )
                                                        .child(primary_btn("pr_post_cmt", if reply_to.is_some() { "Post Reply" } else { "Post Comment" }, !self.busy, &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some(cid) = this.pr_inline_reply_to {
                                                                let body = this.pr_comment_input.read(cx).value().trim().to_string();
                                                                if !body.is_empty() {
                                                                    if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                        let req_gen = this.pr_files_req_gen.load(Ordering::Relaxed);
                                                                        let tx = this.tx.clone();
                                                                        this.pr_inline_reply_to = None;
                                                                        this.pr_comment_input.update(cx, |i, cx| i.clear(cx));
                                                                        this.run_write_action(WriteAction::ReplyPrComment, "Posting reply…", move || {
                                                                            github::reply_to_pr_review_comment(&gh, &tok, pr_num, cid, &body)?;
                                                                            if let Ok(list) = github::list_pr_review_comments(&gh, Some(&tok), pr_num) {
                                                                                let _ = tx.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, Ok(list)));
                                                                            }
                                                                            Ok(format!("Replied to review comment #{cid}"))
                                                                        }, false);
                                                                    }
                                                                }
                                                            } else {
                                                                this.do_post_pr_comment(cx);
                                                            }
                                                            cx.notify();
                                                        }))),
                                                ),
                                        )
                                        .when(!inline_cmts.is_empty(), |d| {
                                            d.child(
                                                div().flex().flex_col().gap(px(5.0))
                                                    .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child(format!("INLINE REVIEW COMMENTS ({})", inline_cmts.len())))
                                                    .children(inline_cmts.into_iter().take(6).enumerate().map(|(ix, ic)| {
                                                        let cid = ic.id;
                                                        let body_edit = ic.body.clone();
                                                        div().id(("pric", ix)).p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                                            .flex().flex_col().gap(px(4.0))
                                                            .child(
                                                                div().flex().items_center().justify_between().gap(px(6.0)).text_size(px(10.5))
                                                                    .child(div().flex().items_center().gap(px(6.0))
                                                                        .child(pill_badge(format!("{}:{}", ic.path, ic.line), p.accent, p.accent_bg))
                                                                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("@{}", ic.author))))
                                                                    .child(div().flex().items_center().gap(px(4.0))
                                                                        .child(secondary_btn(("pr_ic_rep", ix), "Reply", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.pr_inline_reply_to = Some(cid);
                                                                            cx.notify();
                                                                        })))
                                                                        .child(secondary_btn(("pr_ic_res", ix), "Resolve", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                                let tid = format!("PRRT_{cid}");
                                                                                this.run_write_action(WriteAction::ResolvePrThread, "Resolving thread…", move || {
                                                                                    github::resolve_pr_review_thread(&gh, &tok, &tid, true)?;
                                                                                    Ok(format!("Resolved review thread {tid}"))
                                                                                }, false);
                                                                            }
                                                                            cx.notify();
                                                                        })))
                                                                        .child(secondary_btn(("pr_ic_ed", ix), "Edit", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            let new_body = this.pr_comment_input.read(cx).value().trim().to_string();
                                                                            if new_body.is_empty() {
                                                                                this.pr_comment_input.update(cx, |i, cx| i.set_value(body_edit.clone(), cx));
                                                                                this.set_toast("Edit text loaded into comment box — click Edit again to save", false);
                                                                            } else if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                                this.run_write_action(WriteAction::EditPrComment, "Editing comment…", move || {
                                                                                    github::edit_pr_comment(&gh, &tok, cid, &new_body)?;
                                                                                    Ok(format!("Updated comment #{cid}"))
                                                                                }, false);
                                                                            }
                                                                            cx.notify();
                                                                        })))
                                                                        .child(danger_btn(("pr_ic_del", ix), "Del", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                                                                let rollback = this.pr_inline_comments.iter().position(|c| c.id == cid).map(|idx| {
                                                                                    let removed = this.pr_inline_comments.remove(idx);
                                                                                    OptimisticPrRollback::RestoreInlineComment { index: idx, comment: removed }
                                                                                });
                                                                                this.run_write_action_optimistic(
                                                                                    WriteAction::DeletePrComment,
                                                                                    "Deleting comment…",
                                                                                    rollback,
                                                                                    move || {
                                                                                        github::delete_pr_comment(&gh, &tok, cid)?;
                                                                                        Ok(format!("Deleted comment #{cid}"))
                                                                                    },
                                                                                    false,
                                                                                );
                                                                            }
                                                                            cx.notify();
                                                                        })))),
                                                            )
                                                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).truncate().child(ic.body))
                                                    })),
                                            )
                                        })
                                        .child(if tl.is_empty() {
                                            div().py(px(16.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No comments or reviews yet.").into_any_element()
                                        } else {
                                            div().flex().flex_col().gap(px(6.0))
                                                .children(tl.into_iter().take(12).map(|item| {
                                                    let st_badge = item.state.clone();
                                                    div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                                        .flex().flex_col().gap(px(4.0))
                                                        .child(
                                                            div().flex().items_center().justify_between().gap(px(8.0)).text_size(px(11.0))
                                                                .child(div().flex().items_center().gap(px(6.0))
                                                                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("@{}", item.author)))
                                                                    .when_some(st_badge, |d, st| {
                                                                        let (fg, bg) = match st.as_str() {
                                                                            "APPROVED" => (p.add_fg, p.add_bg),
                                                                            "CHANGES_REQUESTED" => (p.del_fg, p.del_bg),
                                                                            _ => (p.text_sec, p.bg_elevated),
                                                                        };
                                                                        d.child(pill_badge(st, fg, bg))
                                                                    }))
                                                                .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(item.created_at)),
                                                        )
                                                        .when(!item.body.trim().is_empty(), |d| {
                                                            d.child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).child(item.body))
                                                        })
                                                }))
                                                .into_any_element()
                                        })
                                        .into_any_element()
                                }
                                PrDetailTab::Commits => {
                                    let cm = self.pr_commits.clone();
                                    if cm.is_empty() {
                                        render_diff_empty_state("icons/commit.svg", "No commits loaded", "", p.text_muted, &p)
                                    } else {
                                        div().flex_1().min_h_0().flex().flex_col()
                                            .children(cm.into_iter().take(20).enumerate().map(|(ix, c)| {
                                                div().id(("prcm", ix)).h(px(34.0)).px(px(16.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                    .flex().items_center().justify_between().gap(px(10.0))
                                                    .child(
                                                        div().flex().items_center().gap(px(8.0)).flex_1().min_w_0()
                                                            .child(div().font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.accent)).child(c.short_sha))
                                                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(c.subject)),
                                                    )
                                                    .child(div().flex_shrink_0().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("@{}", c.author)))
                                            }))
                                            .into_any_element()
                                    }
                                }
                                PrDetailTab::Checks => {
                                    let runs = self.pr_checks_runs.clone();
                                    let back_bar = div().px(px(14.0)).py(px(6.0)).bg(rgb(p.bg_panel)).border_b_1().border_color(rgb(p.border_subtle))
                                        .flex().items_center().justify_between()
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("Checks ({})", runs.len())))
                                        .child(secondary_btn("pr_chk_back", "← Back to Files", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                            this.pr_detail_tab = PrDetailTab::Files;
                                            cx.notify();
                                        })));
                                    div().flex_1().min_h_0().flex().flex_col()
                                        .child(back_bar)
                                        .child(if self.pr_checks_loading {
                                            render_diff_empty_state("icons/clock.svg", "Loading check runs…", "", p.accent, &p)
                                        } else if runs.is_empty() {
                                            render_diff_empty_state("icons/check-circle.svg", "No check runs reported", "GitHub Actions checks load automatically when a PR is selected.", p.text_muted, &p)
                                        } else {
                                            div().flex_1().min_h_0().flex().flex_col()
                                                .children(runs.into_iter().enumerate().map(|(ix, cr)| {
                                                    let (fg, bg, lbl) = match cr.conclusion.as_str() {
                                                        "success" => (p.add_fg, p.add_bg, "Passed"),
                                                        "failure" | "timed_out" | "cancelled" => (p.del_fg, p.del_bg, "Failed"),
                                                        _ => (p.mod_fg, p.mod_bg, "Running"),
                                                    };
                                                    let url_log = cr.html_url.clone();
                                                    let run_id_opt = url_log
                                                        .split("/actions/runs/")
                                                        .nth(1)
                                                        .and_then(|s| s.split('/').next())
                                                        .and_then(|s| s.parse::<u64>().ok());
                                                    let is_failed = matches!(
                                                        cr.conclusion.as_str(),
                                                        "failure" | "timed_out" | "cancelled"
                                                    );
                                                    let chk_name = cr.name.clone();
                                                    let chk_name_ai = cr.name.clone();
                                                    div().id(("pr_ckr", ix)).h(px(36.0)).px(px(16.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                        .flex().items_center().justify_between().gap(px(10.0))
                                                        .child(div().flex().items_center().gap(px(8.0)).min_w_0()
                                                            .child(pill_badge(lbl, fg, bg))
                                                            .child(div().truncate().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(cr.name)))
                                                        .child(
                                                            div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                                                .when_some(run_id_opt, |d, rid| {
                                                                    let nm = chk_name.clone();
                                                                    let nm_ai = chk_name_ai.clone();
                                                                    d.child(secondary_btn(("pr_ck_inapp", ix), "Logs", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.do_open_actions_logs(rid, nm.clone(), false, cx);
                                                                        cx.notify();
                                                                    })))
                                                                    .when(is_failed, |d2| {
                                                                        d2.child(secondary_btn(("pr_ck_ai", ix), "Explain CI", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.do_open_actions_logs(rid, nm_ai.clone(), true, cx);
                                                                            cx.notify();
                                                                        })))
                                                                    })
                                                                })
                                                                .when(!url_log.is_empty(), |d| {
                                                                    d.child(secondary_btn(("pr_ck_log", ix), "Open", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, _| {
                                                                        if let Err(e) = git_ops::open_url(&url_log) {
                                                                            this.show_error(e);
                                                                        }
                                                                    })))
                                                                }),
                                                        )
                                                }))
                                                .into_any_element()
                                        })
                                        .into_any_element()
                                }
                            }),
                        )
                        // Floating "…" PR overflow menu (rendered LAST so it always stays above tabs & diff)
                        .when(menu_open, |d| {
                            d.child(
                                div().id("pr_overflow_menu").absolute().top(px(42.0)).right(px(14.0)).w(px(220.0)).py(px(4.0))
                                    .rounded(px(R_LG)).bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border)).shadow_lg()
                                    .flex().flex_col().text_size(px(FONT_XS)).text_color(rgb(p.text_pri))
                                    .child(div().id("prm_open").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; if let Err(e) = git_ops::open_url(&url_menu) { this.show_error(e); } cx.notify(); }))
                                        .child("Open on GitHub"))
                                    .child(div().id("prm_co").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; this.do_checkout_pr(pr_num); cx.notify(); }))
                                        .child("Checkout PR locally"))
                                    .child(div().id("prm_edit").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; this.open_edit_pr_modal(&pr_ed, cx); }))
                                        .child("Edit title & description…"))
                                    .when(pr_open, |dm| dm.child(div().id("prm_draft").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; this.do_set_pr_draft(pr_node_id.clone(), !pr_is_draft); cx.notify(); }))
                                        .child(if pr_is_draft { "Mark Ready for Review" } else { "Convert to Draft" })))
                                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                                    .child(div().id("prm_cp_link").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; cx.write_to_clipboard(gpui::ClipboardItem::new_string(url_copy_m.clone())); this.set_toast("Copied PR link", false); cx.notify(); }))
                                        .child("Copy link"))
                                    .child(div().id("prm_cp_title").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; cx.write_to_clipboard(gpui::ClipboardItem::new_string(title_copy_m.clone())); this.set_toast("Copied PR title", false); cx.notify(); }))
                                        .child("Copy title"))
                                    .child(div().id("prm_cp_num").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("#{pr_num}"))); this.set_toast(format!("Copied #{pr_num}"), false); cx.notify(); }))
                                        .child(format!("Copy #{pr_num}")))
                                    .child(div().id("prm_cp_br").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; cx.write_to_clipboard(gpui::ClipboardItem::new_string(br_copy_m.clone())); this.set_toast("Copied PR branches", false); cx.notify(); }))
                                        .child("Copy branches"))
                                    .child(div().id("prm_cp_gh").px(px(12.0)).py(px(6.0)).hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("gh pr checkout {pr_num}"))); this.set_toast(format!("Copied: gh pr checkout {pr_num}"), false); cx.notify(); }))
                                        .child("Copy gh pr checkout cmd"))
                                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                                    .child(if pr_open {
                                        div().id("prm_close").px(px(12.0)).py(px(6.0)).text_color(rgb(p.del_fg)).hover(|s| s.bg(rgb(p.del_bg))).cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; this.modal = Some(Modal::ConfirmClosePr { pr_number: pr_num, title: pr_title_close.clone() }); cx.notify(); }))
                                            .child("Close PR…")
                                    } else {
                                        div().id("prm_reopen").px(px(12.0)).py(px(6.0)).text_color(rgb(p.add_fg)).hover(|s| s.bg(rgb(p.add_bg))).cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| { this.pr_menu_open = false; this.do_set_pr_state(pr_num, "open"); cx.notify(); }))
                                            .child("Reopen PR")
                                    }),
                            )
                        })
                        .into_any_element()
                }
            });

        div().flex_1().min_h_0().flex().child(left).child(right)
    }

}

