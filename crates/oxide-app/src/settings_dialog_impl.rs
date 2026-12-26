/// Redesigned large Settings dialog built on the shared Dialog system (Phase 12 #15).

impl OxideGitApp {
    pub(crate) fn render_settings_dialog(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.palette;
        self.render_settings_dialog_with(self.settings_category, &p, window, cx)
    }

    pub(crate) fn render_settings_dialog_with(
        &self,
        active_cat: SettingsCategory,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        use crate::dialog::{render_dialog_shell, DialogKind, DialogShellProps, DialogSize, DialogTone};
        use crate::settings_registry::{
            count_matches_in_category, setting_matches_query, validate_optional_file_path,
            validate_proxy_url, validate_tool_command,
        };
        use oxide_core::config::{AfterMergeChoice, DiffHighlightStyle};
        use gpui::AnyElement;
        let vh: f32 = window.bounds().size.height.into();
        let max_h = (vh - 48.0).max(380.0);
        let search_q = self.settings_search_input.read(cx).value().trim().to_string();
        let is_searching = !search_q.is_empty();
        let show_saved = self
            .settings_saved_at
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        let p_copy = *p;

        let reset_link = |id: &'static str, p: &Palette, cb: Box<dyn Fn(&mut Window, &mut gpui::App) + 'static>| -> AnyElement {
            div()
                .id(id)
                .px(px(5.0))
                .py(px(1.0))
                .rounded(px(R_SM))
                .hover(|s| s.bg(rgb(p.bg_hover)))
                .text_size(px(10.0))
                .text_color(rgb(p.accent))
                .cursor_pointer()
                .on_click(move |_, window, cx| cb(window, cx))
                .child("Reset to default")
                .into_any_element()
        };

        // Left category sidebar
        let sidebar = div()
            .w(px(208.0))
            .flex_shrink_0()
            .pr(px(SPACE_3))
            .border_r_1()
            .border_color(rgb(p.border_subtle))
            .flex()
            .flex_col()
            .gap(px(SPACE_2))
            .child(self.settings_search_input.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(SettingsCategory::ALL.iter().enumerate().map(|(ix, &cat)| {
                        let active = !is_searching && active_cat == cat;
                        let matches = if is_searching {
                            count_matches_in_category(cat, &search_q)
                        } else {
                            0
                        };
                        let dimmed = is_searching && matches == 0;
                        div()
                            .id(("scat", ix))
                            .h(px(30.0))
                            .px(px(8.0))
                            .rounded(px(R_MD))
                            .bg(if active {
                                rgb(p.accent_bg)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| if active { s } else { s.bg(rgb(p.bg_hover)) })
                            .when(dimmed, |d| d.opacity(0.45))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_category = cat;
                                this.settings_search_input.update(cx, |i, cx| i.clear(cx));
                                this.settings_confirm_reset_all = false;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .min_w_0()
                                    .child(icon(cat.icon_path(), 13.0, if active { p.accent } else if cat == SettingsCategory::DangerZone { p.del_fg } else { p.text_muted }))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(FONT_XS))
                                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                            .text_color(rgb(if active {
                                                p.accent
                                            } else if cat == SettingsCategory::DangerZone {
                                                p.del_fg
                                            } else {
                                                p.text_pri
                                            }))
                                            .child(cat.label()),
                                    ),
                            )
                            .when(is_searching && matches > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(999.0))
                                        .bg(rgb(p.accent_bg))
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent))
                                        .child(matches.to_string()),
                                )
                            })
                    })),
            );

        // Right content pane
        let mut content = div().flex_1().min_w_0().flex().flex_col().gap(px(6.0));

        if show_saved {
            content = content.child(
                div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(R_SM))
                    .bg(rgb(p.add_bg))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.0))
                    .text_color(rgb(p.add_fg))
                    .child(icon("icons/check-circle.svg", 12.0, p.add_fg))
                    .child("Saved"),
            );
        }

        if is_searching {
            let hits: Vec<_> = SETTINGS_REGISTRY
                .iter()
                .filter(|m| setting_matches_query(m, &search_q))
                .collect();
            content = content.child(settings_section_header(
                format!("Search results ({})", hits.len()),
                p,
            ));
            if hits.is_empty() {
                content = content.child(
                    div()
                        .py(px(24.0))
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(format!("No settings match \"{search_q}\".")),
                );
            } else {
                for (ix, meta) in hits.into_iter().enumerate() {
                    let cat = meta.category;
                    content = content.child(
                        div()
                            .id(("sshit", ix))
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .hover(|s| s.bg(rgb(p.bg_hover)).border_color(rgb(p.accent)))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_category = cat;
                                this.settings_search_input.update(cx, |i, cx| i.clear(cx));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.accent)).child(meta.label))
                                            .child(
                                                div()
                                                    .px(px(5.0))
                                                    .py(px(1.0))
                                                    .rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated))
                                                    .text_size(px(9.5))
                                                    .text_color(rgb(p.text_muted))
                                                    .child(cat.label()),
                                            ),
                                    )
                                    .child(div().text_size(px(11.0)).text_color(rgb(p.text_muted)).child(meta.description)),
                            )
                            .child(icon("icons/chevron-right.svg", 12.0, p.text_muted)),
                    );
                }
            }
        } else {
            content = content.child(
                div()
                    .pb(px(4.0))
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if active_cat == SettingsCategory::DangerZone { p.del_fg } else { p.text_pri }))
                    .child(active_cat.label()),
            );

            match active_cat {
                SettingsCategory::General => {
                    let cur_tm = self.config.theme_mode;
                    let tm_ctrl = segmented_group(p)
                        .children([
                            (ThemeMode::Dark, "Dark"),
                            (ThemeMode::Light, "Light"),
                            (ThemeMode::System, "System"),
                        ].into_iter().enumerate().map(|(ix, (m, lbl))| {
                            segmented_opt(("s_tm", ix), lbl, cur_tm == m, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.set_theme_mode(m, cx);
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            }))
                        }))
                        .into_any_element();
                    content = content.child(settings_row(
                        "Appearance theme",
                        "Choose dark, light, or follow your Windows theme automatically.",
                        false,
                        None,
                        tm_ctrl,
                        None,
                        p,
                    ));

                    let compact = self.config.compact_density;
                    let den_ctrl = segmented_group(p)
                        .child(segmented_opt("s_den_0", "Comfortable", !compact, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.compact_density = false;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .child(segmented_opt("s_den_1", "Compact", compact, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.compact_density = true;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .into_any_element();
                    let den_reset = compact.then(|| {
                        let ent = cx.entity().clone();
                        reset_link("r_den", p, Box::new(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                this.config.compact_density = false;
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            });
                        }))
                    });
                    content = content.child(settings_row(
                        "Interface density",
                        "Use compact spacing to fit more rows on screen or comfortable spacing for readability.",
                        false,
                        None,
                        den_ctrl,
                        den_reset,
                        p,
                    ));

                    let zoom_pct = (self.config.ui_zoom * 100.0).round() as i32;
                    let zoom_ctrl = div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(secondary_btn("s_zm_dn", "−", p).h(px(26.0)).w(px(26.0)).px(px(0.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.config.ui_zoom = (this.config.ui_zoom - 0.05).clamp(0.85, 1.35);
                            this.config.diff_font_size = (12.5 * this.config.ui_zoom).clamp(10.0, 18.0);
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .child(div().w(px(48.0)).text_center().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(format!("{zoom_pct}%")))
                        .child(secondary_btn("s_zm_up", "+", p).h(px(26.0)).w(px(26.0)).px(px(0.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.config.ui_zoom = (this.config.ui_zoom + 0.05).clamp(0.85, 1.35);
                            this.config.diff_font_size = (12.5 * this.config.ui_zoom).clamp(10.0, 18.0);
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .into_any_element();
                    let zoom_reset = ((self.config.ui_zoom - 1.0).abs() > 0.01).then(|| {
                        let ent = cx.entity().clone();
                        reset_link("r_zm", p, Box::new(move |_, cx| {
                            ent.update(cx, |this, cx| {
                                this.config.ui_zoom = 1.0;
                                this.config.diff_font_size = 12.5;
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            });
                        }))
                    });
                    content = content.child(settings_row(
                        "Interface zoom",
                        "Scale all text, buttons, and panels across the entire window.",
                        false,
                        None,
                        zoom_ctrl,
                        zoom_reset,
                        p,
                    ));

                    let cur_mode = self.config.ui_mode;
                    let mode_ctrl = segmented_group(p)
                        .children([
                            (UiMode::Simple, "Simple"),
                            (UiMode::Standard, "Standard"),
                            (UiMode::Advanced, "Advanced"),
                        ].into_iter().enumerate().map(|(ix, (m, lbl))| {
                            segmented_opt(("s_mode", ix), lbl, cur_mode == m, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.config.ui_mode = m;
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            }))
                        }))
                        .into_any_element();
                    content = content.child(settings_row(
                        "Experience mode",
                        "Simple hides advanced Git tools; Standard shows daily workflows; Advanced reveals everything.",
                        false,
                        None,
                        mode_ctrl,
                        None,
                        p,
                    ));

                    content = content.child(settings_row(
                        "Language",
                        "Display language for menus, dialogs, and status messages.",
                        true,
                        None,
                        segmented_group(p).child(segmented_opt("s_lang_en", "English", true, p)).into_any_element(),
                        None,
                        p,
                    ));
                }

                SettingsCategory::Git => {
                    content = content.child(settings_row(
                        "Commit message template",
                        "Multi-line template offered in the commit box for consistent messages.",
                        false,
                        None,
                        div().w(px(260.0)).child(self.settings_template_input.clone()).into_any_element(),
                        None,
                        p,
                    ));

                    let prot_tags = self.config.protected_branches.clone();
                    let prot_ui = div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .w(px(280.0))
                        .child(
                            div().flex().flex_wrap().gap(px(4.0))
                                .children(prot_tags.into_iter().enumerate().map(|(ix, br)| {
                                    let b_rm = br.clone();
                                    div()
                                        .id(("pbt", ix))
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(R_SM))
                                        .bg(rgb(p.accent_bg))
                                        .border_1()
                                        .border_color(rgb(p.accent))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .text_size(px(10.5))
                                        .text_color(rgb(p.accent))
                                        .child(br)
                                        .child(
                                            div()
                                                .id(("pbt_x", ix))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.config.protected_branches.retain(|x| x != &b_rm);
                                                    this.config.save();
                                                    this.settings_saved_at = Some(Instant::now());
                                                    cx.notify();
                                                }))
                                                .child(icon("icons/x.svg", 9.0, p.accent)),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(div().flex_1().child(self.settings_protected_input.clone()))
                                .child(secondary_btn("s_pb_add", "Add", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let val = this.settings_protected_input.read(cx).value().trim().to_string();
                                    if !val.is_empty() && !this.config.protected_branches.contains(&val) {
                                        this.config.protected_branches.push(val);
                                        this.config.save();
                                        this.settings_saved_at = Some(Instant::now());
                                    }
                                    this.settings_protected_input.update(cx, |i, cx| i.clear(cx));
                                    cx.notify();
                                }))),
                        )
                        .into_any_element();
                    content = content.child(settings_row(
                        "Protected branches",
                        "Warn before committing or deleting branches matching these names or patterns.",
                        false,
                        None,
                        prot_ui,
                        None,
                        p,
                    ));

                    let af_on = self.config.auto_fetch_enabled;
                    let af_sec = self.config.auto_fetch_interval_secs;
                    let af_ctrl = div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(af_on, |d| {
                            d.child(
                                segmented_group(p).children([
                                    (60u64, "1 min"),
                                    (180, "3 min"),
                                    (300, "5 min"),
                                    (600, "10 min"),
                                ].into_iter().enumerate().map(|(ix, (sec, lbl))| {
                                    segmented_opt(("s_afi", ix), lbl, af_sec == sec, p).on_click(cx.listener(move |this, _, _, cx| {
                                        this.config.auto_fetch_interval_secs = sec;
                                        this.config.save();
                                        this.settings_saved_at = Some(Instant::now());
                                        cx.notify();
                                    }))
                                })),
                            )
                        })
                        .child(settings_toggle("s_af_tog", af_on, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.auto_fetch_enabled = !this.config.auto_fetch_enabled;
                            this.config.save();
                            this.last_auto_fetch = Instant::now();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .into_any_element();
                    content = content.child(settings_row(
                        "Background auto-fetch",
                        "Periodically check remotes for new commits without interrupting your work.",
                        false,
                        None,
                        af_ctrl,
                        None,
                        p,
                    ));

                    let amc = self.config.after_merge_choice;
                    let am_ctrl = segmented_group(p)
                        .children([
                            (None, "Ask"),
                            (Some(AfterMergeChoice::Keep), "Keep"),
                            (Some(AfterMergeChoice::DeleteLocal), "Delete local"),
                            (Some(AfterMergeChoice::DeleteRemote), "Delete remote"),
                            (Some(AfterMergeChoice::DeleteBoth), "Delete both"),
                        ].into_iter().enumerate().map(|(ix, (opt, lbl))| {
                            segmented_opt(("s_amc", ix), lbl, amc == opt, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.config.after_merge_choice = opt;
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            }))
                        }))
                        .into_any_element();
                    content = content.child(settings_row(
                        "After pull request merge",
                        "Choose whether to ask or automatically keep or delete merged branches.",
                        false,
                        None,
                        am_ctrl,
                        None,
                        p,
                    ));

                    if self.repo_path.is_some() {
                        content = content.child(settings_section_header("Repository remotes", p));
                        content = content.child(
                            div()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(div().w(px(110.0)).child(self.remote_name_input.clone()))
                                        .child(div().flex_1().child(self.remote_url_input.clone()))
                                        .child(primary_btn("s_rem_add", "Save remote", true, p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                            this.do_set_remote(cx);
                                        }))),
                                ),
                        );
                    }
                }

                SettingsCategory::Diff => {
                    let dfs = self.config.diff_font_size;
                    let dfs_ctrl = div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(secondary_btn("s_dfs_dn", "−", p).h(px(26.0)).w(px(26.0)).px(px(0.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.config.diff_font_size = (this.config.diff_font_size - 0.5).clamp(9.5, 20.0);
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .child(div().w(px(48.0)).text_center().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(format!("{dfs:.1}")))
                        .child(secondary_btn("s_dfs_up", "+", p).h(px(26.0)).w(px(26.0)).px(px(0.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.config.diff_font_size = (this.config.diff_font_size + 0.5).clamp(9.5, 20.0);
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })))
                        .into_any_element();
                    content = content.child(settings_row(
                        "Diff font size",
                        "Adjust monospace code size inside Changes, History, Stash, and Pull Request diffs.",
                        false,
                        None,
                        dfs_ctrl,
                        None,
                        p,
                    ));

                    let hs = self.config.diff_highlight_style;
                    let hs_ctrl = segmented_group(p)
                        .children([
                            (DiffHighlightStyle::WordOnly, "Word only"),
                            (DiffHighlightStyle::SubtleLine, "Subtle line"),
                            (DiffHighlightStyle::FullLine, "Full line"),
                        ].into_iter().enumerate().map(|(ix, (st, lbl))| {
                            segmented_opt(("s_dhs", ix), lbl, hs == st, p).on_click(cx.listener(move |this, _, _, cx| {
                                this.config.diff_highlight_style = st;
                                crate::diff_view::set_active_diff_highlight_style(st);
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                cx.notify();
                            }))
                        }))
                        .into_any_element();
                    content = content.child(settings_row(
                        "Highlight style",
                        "Word only highlights changed tokens; Subtle and Full line tint whole rows.",
                        false,
                        None,
                        hs_ctrl,
                        None,
                        p,
                    ));

                    content = content.child(settings_row(
                        "Ignore whitespace changes",
                        "Hide indentation and trailing-space changes when reviewing diffs.",
                        false,
                        None,
                        settings_toggle("s_iws", self.ignore_whitespace, p).on_click(cx.listener(|this, _, _, cx| {
                            this.ignore_whitespace = !this.ignore_whitespace;
                            this.diff_cache.clear();
                            if let Some(f) = this.selected_file.clone() {
                                this.select_file(f, cx);
                            }
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                }

                SettingsCategory::Tools => {
                    let ed_val = self.settings_editor_input.read(cx).value();
                    let ed_err = validate_tool_command(&ed_val);
                    content = content.child(settings_row(
                        "External editor",
                        "Command or executable path used to open files and jump to specific lines.",
                        false,
                        ed_err,
                        div().flex().items_center().gap(px(5.0)).w(px(290.0))
                            .child(div().flex_1().child(self.settings_editor_input.clone()))
                            .child(secondary_btn("s_ed_br", "Browse", p).h(px(28.0)).on_click(cx.listener(|_this, _, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Select editor executable".into()) });
                                cx.spawn(async move |weak, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(fp) = paths.first() {
                                            let s = fp.to_string_lossy().into_owned();
                                            let _ = weak.update(cx, |app, cx| {
                                                app.settings_editor_input.update(cx, |i, cx| i.set_value(s, cx));
                                                cx.notify();
                                            });
                                        }
                                    }
                                }).detach();
                            })))
                            .into_any_element(),
                        None,
                        p,
                    ));

                    let tm_val = self.settings_terminal_input.read(cx).value();
                    let tm_err = validate_tool_command(&tm_val);
                    content = content.child(settings_row(
                        "External terminal",
                        "Command or executable path launched when opening a repository in a terminal.",
                        false,
                        tm_err,
                        div().flex().items_center().gap(px(5.0)).w(px(290.0))
                            .child(div().flex_1().child(self.settings_terminal_input.clone()))
                            .child(secondary_btn("s_tm_br", "Browse", p).h(px(28.0)).on_click(cx.listener(|_this, _, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Select terminal executable".into()) });
                                cx.spawn(async move |weak, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(fp) = paths.first() {
                                            let s = fp.to_string_lossy().into_owned();
                                            let _ = weak.update(cx, |app, cx| {
                                                app.settings_terminal_input.update(cx, |i, cx| i.set_value(s, cx));
                                                cx.notify();
                                            });
                                        }
                                    }
                                }).detach();
                            })))
                            .into_any_element(),
                        None,
                        p,
                    ));

                    content = content.child(settings_section_header("Actions", p));
                    content = content.child(
                        div().flex().flex_col().gap(px(6.0))
                            .child(settings_action_card(
                                "sa_cfg",
                                "icons/folder.svg",
                                "Open config folder",
                                AppConfig::config_path().parent().map(|d| d.display().to_string()).unwrap_or_default(),
                                p,
                            ).on_click(cx.listener(|this, _, _, cx| {
                                if let Some(dir) = AppConfig::config_path().parent() {
                                    git_ops::open_in_explorer(dir);
                                }
                                this.set_toast("Opened config folder", false);
                                cx.notify();
                            })))
                            .when(self.repo_path.is_some(), |d| {
                                d.child(settings_action_card("sa_term", "icons/code.svg", "Open in terminal", "Launch your configured terminal in the current repository", p).on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(ref repo) = this.repo_path {
                                        let _ = git_ops::open_in_terminal(repo, &this.config.terminal);
                                    }
                                    cx.notify();
                                })))
                                .when_some(self.github_remote.clone(), |d2, gh| {
                                    let url = format!("https://{}/{}/{}", gh.host, gh.owner, gh.repo);
                                    d2.child(settings_action_card("sa_gh", "icons/external.svg", "View on GitHub", url.clone(), p).on_click(cx.listener(move |_, _, _, _| {
                                        let _ = git_ops::open_url(&url);
                                    })))
                                })
                            }),
                    );
                }

                SettingsCategory::Network => {
                    let px_val = self.settings_proxy_input.read(cx).value();
                    let px_err = validate_proxy_url(&px_val);
                    content = content.child(settings_row(
                        "HTTP proxy URL",
                        "Optional proxy address for GitHub API and Git HTTPS operations.",
                        false,
                        px_err,
                        div().w(px(290.0)).child(self.settings_proxy_input.clone()).into_any_element(),
                        None,
                        p,
                    ));

                    let ca_val = self.settings_ca_input.read(cx).value();
                    let ca_err = validate_optional_file_path(&ca_val);
                    content = content.child(settings_row(
                        "Custom certificate bundle",
                        "Path to a PEM certificate file for self-signed or corporate TLS inspection.",
                        false,
                        ca_err,
                        div().flex().items_center().gap(px(5.0)).w(px(290.0))
                            .child(div().flex_1().child(self.settings_ca_input.clone()))
                            .child(secondary_btn("s_ca_br", "Browse", p).h(px(28.0)).on_click(cx.listener(|_this, _, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Select PEM CA bundle".into()) });
                                cx.spawn(async move |weak, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(fp) = paths.first() {
                                            let s = fp.to_string_lossy().into_owned();
                                            let _ = weak.update(cx, |app, cx| {
                                                app.settings_ca_input.update(cx, |i, cx| i.set_value(s, cx));
                                                cx.notify();
                                            });
                                        }
                                    }
                                }).detach();
                            })))
                            .into_any_element(),
                        None,
                        p,
                    ));

                    let net_status = self.settings_net_test_msg.clone();
                    content = content.child(
                        div()
                            .pt(px(8.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(secondary_btn("s_net_test", "Test connection", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                let px_v = this.settings_proxy_input.read(cx).value();
                                let ca_v = this.settings_ca_input.read(cx).value();
                                if let Some(err) = validate_proxy_url(&px_v).or_else(|| validate_optional_file_path(&ca_v)) {
                                    this.settings_net_test_msg = Some((false, err.to_string()));
                                } else {
                                    this.config.http_proxy = px_v.trim().to_string();
                                    this.config.ca_bundle_path = ca_v.trim().to_string();
                                    oxide_core::github::set_network_options(&this.config.http_proxy, &this.config.ca_bundle_path);
                                    this.settings_net_test_msg = Some((true, "Network settings validated and applied.".to_string()));
                                }
                                cx.notify();
                            })))
                            .when_some(net_status, |d, (ok, msg)| {
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_size(px(11.0))
                                        .text_color(rgb(if ok { p.add_fg } else { p.del_fg }))
                                        .child(icon(if ok { "icons/check-circle.svg" } else { "icons/alert.svg" }, 12.0, if ok { p.add_fg } else { p.del_fg }))
                                        .child(msg),
                                )
                            }),
                    );
                }

                SettingsCategory::Accounts => {
                    let accs = self.config.accounts.clone();
                    content = content.child(
                        div().flex().flex_col().gap(px(6.0))
                            .when(accs.is_empty(), |d| {
                                d.child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No GitHub accounts connected yet."))
                            })
                            .children(accs.into_iter().enumerate().map(|(ix, acc)| {
                                div().id(("sacc", ix)).px(px(10.0)).py(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().items_center().justify_between()
                                    .child(div().flex().items_center().gap(px(8.0))
                                        .child(icon("icons/user.svg", 13.5, p.accent))
                                        .child(div().flex().flex_col()
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(acc.label))
                                            .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child(acc.host))))
                                    .child(div().text_size(px(10.5)).text_color(rgb(if acc.has_token { p.add_fg } else { p.mod_fg })).child(if acc.has_token { "Authenticated" } else { "No token" }))
                            })),
                    );
                    content = content.child(settings_section_header("Actions", p));
                    content = content.child(
                        settings_action_card("sa_accs", "icons/user.svg", "Manage accounts", "Sign in with browser, add a personal access token, or bind an account to this repository", p)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::Accounts);
                                this.refresh_detected_identity();
                                cx.notify();
                            })),
                    );
                }

                SettingsCategory::Keyboard => {
                    let mut counts: HashMap<String, usize> = HashMap::new();
                    let shortcuts = self.config.custom_shortcuts.clone();
                    for (_, k) in &shortcuts {
                        *counts.entry(k.to_ascii_lowercase()).or_insert(0) += 1;
                    }
                    let conflicts: Vec<String> = counts.into_iter().filter(|(_, n)| *n > 1).map(|(k, _)| k).collect();
                    if !conflicts.is_empty() {
                        content = content.child(
                            div().px(px(10.0)).py(px(6.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                                .text_size(px(11.0)).text_color(rgb(p.mod_fg))
                                .child(format!("Shortcut conflict detected: {}", conflicts.join(", "))),
                        );
                    }
                    content = content.child(settings_action_card(
                        "sa_keys",
                        "icons/command.svg",
                        "Open shortcut editor",
                        format!("{} customized shortcut(s) — view, edit, and check conflicts", shortcuts.len()),
                        p,
                    ).on_click(cx.listener(|this, _, _, cx| {
                        this.modal = Some(Modal::ShortcutCheatSheet);
                        cx.notify();
                    })));
                }

                SettingsCategory::NotificationsHelp => {
                    let tm = self.config.tooltip_mode;
                    content = content.child(settings_row(
                        "Tooltip detail level",
                        "Show full plain-language tooltips, short hints with shortcuts, or turn them off.",
                        false,
                        None,
                        segmented_group(p)
                            .children([
                                (TooltipMode::Detailed, "Detailed"),
                                (TooltipMode::Short, "Short"),
                                (TooltipMode::Off, "Off"),
                            ].into_iter().enumerate().map(|(ix, (m, lbl))| {
                                segmented_opt(("s_ttm", ix), lbl, tm == m, p).on_click(cx.listener(move |this, _, _, cx| {
                                    this.config.tooltip_mode = m;
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                }))
                            }))
                            .into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Reduce motion",
                        "Minimize slide and fade animations. Follows your Windows animation setting by default.",
                        false,
                        None,
                        settings_toggle("s_rm", self.config.reduced_motion, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.reduced_motion = !this.config.reduced_motion;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "High contrast",
                        "Increase border definition and text contrast across dark and light themes.",
                        false,
                        None,
                        settings_toggle("s_hc", self.config.high_contrast, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.high_contrast = !this.config.high_contrast;
                            this.palette = Palette::from_config(this.config.resolve_dark_mode(), this.config.high_contrast);
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Anonymous usage diagnostics",
                        "Off by default. When enabled, sends no repository names, code, paths, or tokens.",
                        false,
                        None,
                        settings_toggle("s_tel", self.config.telemetry_enabled, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.telemetry_enabled = !this.config.telemetry_enabled;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_section_header("Actions", p));
                    content = content.child(
                        settings_action_card("sa_bug", "icons/alert.svg", "Report a problem", "Attach redacted diagnostics and open an issue report", p)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::ReportProblem);
                                cx.notify();
                            })),
                    );
                }

                SettingsCategory::System => {
                    content = content.child(settings_row(
                        "Start with Windows",
                        "Launch OxideGit automatically when you sign in to Windows.",
                        false,
                        None,
                        settings_toggle("s_sww", self.config.start_with_windows, p).on_click(cx.listener(|this, _, _, cx| {
                            let next = !this.config.start_with_windows;
                            match std::env::current_exe()
                                .map_err(|e| e.to_string())
                                .and_then(|exe| git_ops::set_start_with_windows(next, &exe))
                            {
                                Ok(_) => {
                                    this.config.start_with_windows = next;
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                }
                                Err(e) => this.show_error(e),
                            }
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Show system tray icon",
                        "Keep a quick-access icon in the Windows notification area.",
                        true,
                        None,
                        settings_toggle("s_tray", self.config.system_tray_enabled, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.system_tray_enabled = !this.config.system_tray_enabled;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Single window instance",
                        "Open repositories launched from the command line or Explorer inside the running window.",
                        true,
                        None,
                        settings_toggle("s_si", self.config.single_instance, p).on_click(cx.listener(|this, _, _, cx| {
                            this.config.single_instance = !this.config.single_instance;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Windows Explorer menu",
                        "Add 'Open with OxideGit' to folder right-click menus for your Windows user account.",
                        false,
                        None,
                        settings_toggle("s_expl", self.explorer_enabled, p).on_click(cx.listener(|this, _, _, cx| {
                            let next = !this.explorer_enabled;
                            if let Ok(exe) = std::env::current_exe() {
                                let res = if next {
                                    git_ops::install_explorer_integration(&exe)
                                } else {
                                    git_ops::remove_explorer_integration()
                                };
                                if res.is_ok() {
                                    this.explorer_enabled = next;
                                    this.settings_saved_at = Some(Instant::now());
                                }
                            }
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));
                }

                SettingsCategory::DangerZone => {
                    content = content.child(settings_row(
                        "Reset remembered prompts",
                        "Show all 'Don't ask again' confirmations and the post-merge branch dialog again.",
                        false,
                        None,
                        secondary_btn("s_dz_conf", "Reset prompts", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.config.dismissed_confirms.clear();
                            this.config.after_merge_choice = None;
                            this.config.save();
                            this.settings_saved_at = Some(Instant::now());
                            this.set_toast("Reset all remembered prompts", false);
                            cx.notify();
                        })).into_any_element(),
                        None,
                        p,
                    ));

                    let confirm_arm = self.settings_confirm_reset_all;
                    let reset_ctrl: AnyElement = if confirm_arm {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(secondary_btn("s_dz_cancel", "Cancel", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                this.settings_confirm_reset_all = false;
                                cx.notify();
                            })))
                            .child(danger_btn("s_dz_confirm", "Confirm reset", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                let keep_accounts = this.config.accounts.clone();
                                let keep_active = this.config.active_account_id.clone();
                                let keep_recent = this.config.recent_repos.clone();
                                this.config = AppConfig::default();
                                this.config.accounts = keep_accounts;
                                this.config.active_account_id = keep_active;
                                this.config.recent_repos = keep_recent;
                                this.config.save();
                                this.set_theme_mode(this.config.theme_mode, cx);
                                let ed = this.config.editor.clone();
                                let term = this.config.terminal.clone();
                                let tpl = this.config.commit_template.clone();
                                let px_v = this.config.http_proxy.clone();
                                let ca_v = this.config.ca_bundle_path.clone();
                                this.settings_editor_input.update(cx, |i, cx| i.set_value(ed, cx));
                                this.settings_terminal_input.update(cx, |i, cx| i.set_value(term, cx));
                                this.settings_template_input.update(cx, |i, cx| i.set_value(tpl, cx));
                                this.settings_proxy_input.update(cx, |i, cx| i.set_value(px_v, cx));
                                this.settings_ca_input.update(cx, |i, cx| i.set_value(ca_v, cx));
                                this.settings_net_test_msg = None;
                                this.settings_confirm_reset_all = false;
                                this.settings_saved_at = Some(Instant::now());
                                this.set_toast("Settings reset to defaults (accounts & repos kept)", false);
                                cx.notify();
                            })))
                            .into_any_element()
                    } else {
                        danger_btn("s_dz_reset", "Reset all settings", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.settings_confirm_reset_all = true;
                            cx.notify();
                        })).into_any_element()
                    };
                    content = content.child(settings_row(
                        "Reset all settings",
                        "Restore every preference to its default value. Repositories and accounts stay safe.",
                        false,
                        None,
                        reset_ctrl,
                        None,
                        p,
                    ));
                }
            }
        }

        let body_split = div()
            .flex()
            .items_stretch()
            .gap(px(SPACE_3))
            .min_h(px(390.0))
            .child(sidebar)
            .child(content)
            .into_any_element();

        let ent_close = cx.entity().clone();
        let ent_safe = cx.entity().clone();
        let ent_save = cx.entity().clone();
        render_dialog_shell(
            DialogShellProps {
                size: DialogSize::Large,
                kind: DialogKind::Form,
                icon_path: "icons/settings.svg",
                icon_color: p_copy.accent,
                title: "Settings".into(),
                description: None,
                primary_tone: DialogTone::Primary,
                motion_t: 1.0,
                max_height_px: max_h,
                remember_label: None,
                remember_checked: false,
                safe_label: "Close".into(),
                primary_label: Some("Save changes".into()),
                primary_enabled: true,
                extra_footer_left: None,
            },
            vec![body_split],
            &p_copy,
            move |_, cx| {
                let _ = ent_close.update(cx, |this, cx| {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = ent_safe.update(cx, |this, cx| {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = ent_save.update(cx, |this, cx| {
                    this.save_settings(cx);
                });
            },
            None,
        )
    }
}
