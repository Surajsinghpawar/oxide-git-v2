// Redesigned large Settings dialog built on the shared Dialog system (Phase 12 #15).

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
        use crate::dialog::{DialogKind, DialogShellProps, DialogSize, DialogTone};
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

        // Left category sidebar (fixed height with independent scroll so categories stay visible)
        let sidebar = div()
            .id("settings_sidebar_scroll")
            .w(px(208.0))
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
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
                    .pb(px(8.0))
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
                                rgba(TRANSPARENT)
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
                                if cat == SettingsCategory::Ai {
                                    this.refresh_ai_settings_cache();
                                    this.trigger_ai_auto_fetch(true, cx);
                                }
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

        // Right content pane (independently scrollable so long categories like AI assistant never clip)
        let mut content = div()
            .id("settings_content_scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .pr(px(8.0))
            .pb(px(18.0))
            .flex()
            .flex_col()
            .gap(px(6.0));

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
                                if cat == SettingsCategory::Ai {
                                    this.refresh_ai_settings_cache();
                                    this.trigger_ai_auto_fetch(true, cx);
                                }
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

                    let cur_accent = self.config.accent_color;
                    let is_dark = p.dark;
                    let acc_ctrl = div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap(px(6.0))
                        .children(AccentColor::ALL.iter().enumerate().map(|(ix, &ac)| {
                            let active = cur_accent == ac;
                            let swatch = Palette::accent_swatch(ac, is_dark);
                            div()
                                .id(("s_acc", ix))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .px(px(8.0))
                                .h(px(26.0))
                                .rounded(px(R_SM))
                                .border_1()
                                .border_color(rgb(if active { swatch } else { p.border }))
                                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                .cursor_pointer()
                                .text_size(px(FONT_XS))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if active { p.text_pri } else { p.text_sec }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_accent_color(ac, cx);
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(px(10.0))
                                        .h(px(10.0))
                                        .rounded(px(99.0))
                                        .bg(rgb(swatch)),
                                )
                                .child(ac.label())
                        }))
                        .into_any_element();
                    let acc_reset = (cur_accent != AccentColor::Blue).then(|| {
                        let ent = cx.entity().clone();
                        reset_link(
                            "r_acc",
                            p,
                            Box::new(move |_, cx| {
                                ent.update(cx, |this, cx| {
                                    this.set_accent_color(AccentColor::Blue, cx);
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                });
                            }),
                        )
                    });
                    content = content.child(settings_row(
                        "Accent color",
                        "Highlight buttons, tabs, focus rings, and progress bars without altering diff colors.",
                        false,
                        None,
                        acc_ctrl,
                        acc_reset,
                        p,
                    ));

                    if let Some(ref cur_repo_path) = self.repo_path {
                        let repo_key = cur_repo_path.to_string_lossy().replace('\\', "/");
                        let repo_ov = self.config.repo_accents.get(&repo_key).copied();
                        let repo_name = self.config.repo_display_name(cur_repo_path);
                        let ra_ctrl = div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_end()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("s_racc_global")
                                    .px(px(8.0))
                                    .h(px(26.0))
                                    .rounded(px(R_SM))
                                    .border_1()
                                    .border_color(rgb(if repo_ov.is_none() { p.accent } else { p.border }))
                                    .bg(rgb(if repo_ov.is_none() { p.accent_bg } else { p.bg_elevated }))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(if repo_ov.is_none() { p.text_pri } else { p.text_sec }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_repo_accent_color(None, cx);
                                        this.settings_saved_at = Some(Instant::now());
                                        cx.notify();
                                    }))
                                    .child("Use global"),
                            )
                            .children(AccentColor::ALL.iter().enumerate().map(|(ix, &ac)| {
                                let active = repo_ov == Some(ac);
                                let swatch = Palette::accent_swatch(ac, is_dark);
                                div()
                                    .id(("s_racc", ix))
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(99.0))
                                    .border_1()
                                    .border_color(rgb(if active { p.text_pri } else { p.border }))
                                    .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_repo_accent_color(Some(ac), cx);
                                        this.settings_saved_at = Some(Instant::now());
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .rounded(px(99.0))
                                            .bg(rgb(swatch)),
                                    )
                            }))
                            .into_any_element();
                        content = content.child(settings_row(
                            "Repository accent color",
                            &format!("Override the accent color only for '{repo_name}'."),
                            false,
                            None,
                            ra_ctrl,
                            None,
                            p,
                        ));
                    }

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

                SettingsCategory::Ai => {
                    use oxide_core::ai::{self, AiProviderKind};
                    let prov = self.config.ai.provider;
                    // Read from cached fields refreshed on open/switch/save — zero CredReadW or disk I/O per frame.
                    let has_key = self
                        .ai_cached_has_key
                        .filter(|(k, _)| *k == prov)
                        .map(|(_, v)| v)
                        .unwrap_or(false);
                    let has_gh = self.ai_cached_has_gh;
                    let (tos_msg, tos_flagged) = ai::provider_tos_summary(prov);
                    let org_policy = self.ai_cached_org_policy.as_ref();

                    if let Some(pol) = org_policy {
                        let pol_txt = if pol.disable_ai {
                            "Organization policy has disabled AI features on this machine.".to_string()
                        } else if let Some(fp) = pol.forced_provider {
                            format!("Organization policy pins AI provider to {}.", fp.label())
                        } else {
                            "Organization policy applies to AI configuration on this machine.".to_string()
                        };
                        content = content.child(
                            div().px(px(10.0)).py(px(7.0)).rounded(px(R_MD)).bg(rgb(p.del_bg)).border_1().border_color(rgb(p.del_fg))
                                .flex().items_center().gap(px(6.0)).text_size(px(11.0)).text_color(rgb(p.del_fg))
                                .child(icon("icons/alert.svg", 13.0, p.del_fg))
                                .child(pol_txt),
                        );
                    }

                    let show_adv = self.settings_ai_show_advanced
                        || !matches!(
                            prov,
                            AiProviderKind::Off
                                | AiProviderKind::GitHubModels
                                | AiProviderKind::Ollama
                                | AiProviderKind::LmStudio
                        );
                    let visible_providers: Vec<AiProviderKind> = if show_adv {
                        AiProviderKind::ALL.to_vec()
                    } else {
                        vec![
                            AiProviderKind::Off,
                            AiProviderKind::GitHubModels,
                            AiProviderKind::Ollama,
                            AiProviderKind::LmStudio,
                        ]
                    };
                    let mut prov_row = div().flex().flex_wrap().gap(px(5.0)).max_w(px(360.0)).justify_end();
                    for (ix, kind) in visible_providers.into_iter().enumerate() {
                        let active = prov == kind;
                        prov_row = prov_row.child(
                            div()
                                .id(("s_ai_prov", ix))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(R_SM))
                                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                .border_1()
                                .border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                .hover(|s| s.bg(rgb(if active { p.accent_bg } else { p.bg_hover })))
                                .text_size(px(10.5))
                                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.config.ai.provider = kind;
                                    this.config.ai.base_url.clear();
                                    this.config.ai.fast_model.clear();
                                    this.config.ai.smart_model.clear();
                                    this.settings_ai_base_url_input.update(cx, |i, cx| i.set_value("", cx));
                                    this.settings_ai_fast_model_input.update(cx, |i, cx| i.set_value("", cx));
                                    this.settings_ai_smart_model_input.update(cx, |i, cx| i.set_value("", cx));
                                    this.settings_ai_key_input.update(cx, |i, cx| i.set_value("", cx));
                                    this.settings_ai_status_msg = None;
                                    this.ai_available_models.clear();
                                    this.ai_show_all_models = false;
                                    this.ai_fetch_gen = this.ai_fetch_gen.wrapping_add(1);
                                    this.config.save();
                                    this.refresh_ai_settings_cache();
                                    this.settings_saved_at = Some(Instant::now());
                                    this.trigger_ai_auto_fetch(false, cx);
                                    cx.notify();
                                }))
                                .child(kind.short_label()),
                        );
                    }
                    prov_row = prov_row.child(
                        div()
                            .id("s_ai_adv_toggle")
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(R_SM))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .text_size(px(10.5))
                            .text_color(rgb(p.accent))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_ai_show_advanced = !this.settings_ai_show_advanced;
                                cx.notify();
                            }))
                            .child(if show_adv { "Fewer ▴" } else { "More providers ▾" }),
                    );
                    content = content.child(settings_row(
                        "AI provider",
                        "Recommended: GitHub Models (browser sign-in, no key) or local Ollama/LM Studio. Click More providers for OpenAI, Gemini, Claude, or custom gateways.",
                        false,
                        None,
                        prov_row.into_any_element(),
                        None,
                        p,
                    ));

                    // Contextual note about authentication & privacy
                    let info_txt = match prov {
                        AiProviderKind::Off => "AI is off — zero network calls and zero overhead. Pick a provider above to enable commit, PR, and conflict drafting.".to_string(),
                        AiProviderKind::GitHubModels if has_gh => "Ready with your GitHub browser sign-in — no API key needed (models.github.ai).".to_string(),
                        AiProviderKind::GitHubModels => "Sign in with your GitHub browser account (no API key needed) to use GitHub Models.".to_string(),
                        AiProviderKind::Ollama | AiProviderKind::LmStudio => "Runs 100% locally on your machine — no API key needed and code never leaves your computer.".to_string(),
                        AiProviderKind::CliBridge => "Uses an installed AI CLI (claude, codex, gemini, or gh) with your browser subscription login — no API key needed.".to_string(),
                        _ if has_key => format!("API key saved in Windows Credential Manager for {}. Tip: use GitHub Models or CLI Bridge for browser sign-in without an API key.", prov.label()),
                        _ => format!("Enter an API key for {} below (providers don't offer third-party OAuth). For browser sign-in with no API key, pick GitHub or CLI Bridge.", prov.label()),
                    };
                    content = content.child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(R_MD))
                            .bg(rgb(if prov.is_local() || (prov == AiProviderKind::GitHubModels && has_gh) || has_key {
                                p.add_bg
                            } else {
                                p.bg_panel
                            }))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.0))
                                    .text_color(rgb(p.text_sec))
                                    .child(icon("icons/info.svg", 12.5, if prov == AiProviderKind::Off { p.text_muted } else { p.accent }))
                                    .child(div().flex_1().min_w_0().whitespace_normal().child(info_txt)),
                            )
                            .when(!has_gh && (prov == AiProviderKind::Off || prov == AiProviderKind::GitHubModels || (prov.needs_api_key() && !has_key)), |d| {
                                d.child(secondary_btn("s_ai_gh_browser_login", "Sign in with Browser", p).h(px(26.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.provider = AiProviderKind::GitHubModels;
                                    this.config.ai.base_url.clear();
                                    this.config.save();
                                    this.do_gcm_browser_login("github.com".to_string(), this.repo_path.is_some(), false);
                                    this.settings_ai_status_msg = Some((true, "Opening GitHub browser sign-in — no API key needed.".to_string()));
                                    cx.notify();
                                })))
                            })
                            .when(prov == AiProviderKind::CliBridge, |d| {
                                let cli_choice = self.config.ai.cli_tool.clone();
                                d.child(secondary_btn("s_ai_cli_login", "Sign in via CLI", p).h(px(26.0)).flex_shrink_0().on_click(cx.listener(move |this, _, _, cx| {
                                    let tool = if cli_choice.trim().is_empty() {
                                        this.ai_detected_clis.first().cloned().unwrap_or_else(|| "gh".to_string())
                                    } else {
                                        cli_choice.clone()
                                    };
                                    let cmd_line = if tool == "gh" { "gh auth login" } else { tool.as_str() };
                                    #[cfg(target_os = "windows")]
                                    let res = std::process::Command::new("cmd")
                                        .args(["/C", "start", "OxideGit AI Login", "cmd", "/K", cmd_line])
                                        .spawn();
                                    #[cfg(not(target_os = "windows"))]
                                    let res = std::process::Command::new("sh").args(["-c", cmd_line]).spawn();
                                    this.settings_ai_status_msg = match res {
                                        Ok(_) => Some((true, format!("Launched `{cmd_line}` in terminal for browser sign-in."))),
                                        Err(e) => Some((false, format!("Could not launch `{cmd_line}`: {e}"))),
                                    };
                                    cx.notify();
                                })))
                            }),
                    );

                    // Terms of Service warning (prominent for CLI Bridge subscription wrappers)
                    if tos_flagged {
                        content = content.child(
                            div()
                                .px(px(10.0)).py(px(7.0)).rounded(px(R_MD))
                                .bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                                .flex().items_center().gap(px(6.0))
                                .text_size(px(10.5)).text_color(rgb(p.mod_fg))
                                .child(icon("icons/alert.svg", 12.5, p.mod_fg))
                                .child(div().flex_1().min_w_0().whitespace_normal().child(tos_msg)),
                        );
                    }

                    // First-use cloud consent banner (states what is sent and where)
                    if self.config.ai.needs_cloud_consent() {
                        let ep_host = self.config.ai.effective_endpoint();
                        let red_lbl = if self.config.ai.redact_secrets { "Secret redaction ON" } else { "Secret redaction OFF" };
                        content = content.child(
                            div()
                                .px(px(10.0)).py(px(8.0)).rounded(px(R_MD))
                                .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                .flex().items_center().justify_between().gap(px(8.0))
                                .child(
                                    div().flex().flex_col().gap(px(2.0)).flex_1().min_w_0()
                                        .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("Cloud Data Notice — {}", prov.label())))
                                        .child(div().text_size(px(10.5)).text_color(rgb(p.text_sec)).whitespace_normal().child(format!("Diffs, commit messages, or selected context are sent to {ep_host}. Sensitive files (.env, keys, binaries) are excluded. {red_lbl}."))),
                                )
                                .child(primary_btn("s_ai_accept_consent", "Allow & Save", true, p).h(px(26.0)).flex_shrink_0().on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.accept_cloud_consent();
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                }))),
                        );
                    }

                    if prov != AiProviderKind::Off {
                        if prov == AiProviderKind::CliBridge {
                            let cur_cli = self.config.ai.cli_tool.clone();
                            let mut cli_row = div().flex().items_center().gap(px(5.0)).flex_wrap().justify_end();
                            for (ix, (val, lbl)) in [("", "Auto"), ("claude", "claude"), ("codex", "codex"), ("gemini", "gemini"), ("gh", "gh")].into_iter().enumerate() {
                                let active = cur_cli == val;
                                let v_own = val.to_string();
                                cli_row = cli_row.child(
                                    div()
                                        .id(("s_ai_cli", ix))
                                        .px(px(8.0)).py(px(4.0)).rounded(px(R_SM))
                                        .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                        .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                        .text_size(px(10.5))
                                        .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.config.ai.cli_tool = v_own.clone();
                                            this.config.save();
                                            this.settings_saved_at = Some(Instant::now());
                                            cx.notify();
                                        }))
                                        .child(lbl),
                                );
                            }
                            content = content.child(settings_row(
                                "CLI tool",
                                "Auto picks the first installed CLI found on PATH (claude, codex, gemini, or gh).",
                                false,
                                None,
                                cli_row.into_any_element(),
                                None,
                                p,
                            ));
                        } else if !prov.is_local() {
                            let key_badge = if has_key { "Saved" } else if prov.uses_github_token() && has_gh { "Using GitHub" } else { "Not set" };
                            let key_url = prov.api_key_url();
                            let key_link_lbl = prov.api_key_link_label();
                            content = content.child(settings_row(
                                "API key",
                                &format!("Stored in Windows Credential Manager ({key_badge}) — never written to config.json."),
                                false,
                                None,
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .gap(px(4.0))
                                    .w(px(330.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .w_full()
                                            .child(div().flex_1().min_w_0().child(self.settings_ai_key_input.clone()))
                                            .child(secondary_btn("s_ai_save_key", "Save", p).h(px(28.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                let v = this.settings_ai_key_input.read(cx).value().to_string();
                                                match ai::save_provider_key(prov, &v) {
                                                    Ok(()) => {
                                                        this.settings_ai_key_input.update(cx, |i, cx| i.set_value("", cx));
                                                        this.refresh_ai_settings_cache();
                                                        let msg = if v.trim().is_empty() {
                                                            "Removed saved API key.".to_string()
                                                        } else {
                                                            format!("Saved {} API key in Windows Credential Manager.", prov.label())
                                                        };
                                                        this.settings_ai_status_msg = Some((true, msg));
                                                        this.settings_saved_at = Some(Instant::now());
                                                        if !v.trim().is_empty() {
                                                            this.trigger_ai_auto_fetch(false, cx);
                                                        } else {
                                                            this.ai_available_models.clear();
                                                        }
                                                    }
                                                    Err(e) => this.settings_ai_status_msg = Some((false, e)),
                                                }
                                                cx.notify();
                                            })))
                                            .when(has_key, |d| {
                                                d.child(secondary_btn("s_ai_clr_key", "Clear", p).h(px(28.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                    let _ = ai::delete_provider_key(prov);
                                                    this.refresh_ai_settings_cache();
                                                    this.settings_ai_status_msg = Some((true, "Removed saved API key.".to_string()));
                                                    cx.notify();
                                                })))
                                            }),
                                    )
                                    .when_some(key_url, |d, url| {
                                        d.child(
                                            div()
                                                .id("s_ai_get_key_link")
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .text_size(px(11.0))
                                                .text_color(rgb(p.accent))
                                                .cursor_pointer()
                                                .hover(|s| s.opacity(0.8))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Err(e) = oxide_core::git_ops::open_url(url) {
                                                        this.settings_ai_status_msg = Some((false, e));
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(icon("icons/external.svg", 10.5, p.accent))
                                                .child(div().underline().child(key_link_lbl)),
                                        )
                                    })
                                    .into_any_element(),
                                None,
                                p,
                            ));
                        }

                        if prov != AiProviderKind::CliBridge {
                        content = content.child(settings_row(
                            "Endpoint URL override",
                            &format!("Leave blank for default: {}", if prov.default_endpoint().is_empty() { "required for custom" } else { prov.default_endpoint() }),
                            false,
                            None,
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .w(px(330.0))
                                .child(div().flex_1().child(self.settings_ai_base_url_input.clone()))
                                .child(secondary_btn("s_ai_save_url", "Apply", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.base_url = this.settings_ai_base_url_input.read(cx).value().trim().to_string();
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    this.settings_ai_status_msg = Some((true, "Saved endpoint override.".to_string()));
                                    this.ai_available_models.clear();
                                    this.trigger_ai_auto_fetch(false, cx);
                                    cx.notify();
                                })))
                                .into_any_element(),
                            None,
                            p,
                        ));

                        let auto_fast = self.config.ai.is_auto_model(false);
                        let auto_smart = self.config.ai.is_auto_model(true);
                        content = content.child(settings_row(
                            "Fast model",
                            &if auto_fast {
                                format!("Auto (best available) — currently {}", prov.default_fast_model())
                            } else {
                                format!("Commit messages, PR drafts & explanations (default: {}).", prov.default_fast_model())
                            },
                            false,
                            None,
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .w(px(330.0))
                                .child(
                                    div()
                                        .id("s_ai_fast_auto_btn")
                                        .h(px(28.0))
                                        .px(px(8.0))
                                        .rounded(px(R_SM))
                                        .bg(rgb(if auto_fast { p.accent } else { p.bg_elevated }))
                                        .border_1()
                                        .border_color(rgb(if auto_fast { p.accent } else { p.border_subtle }))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if auto_fast { p.text_on_accent } else { p.text_sec }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.config.ai.fast_model.clear();
                                            this.settings_ai_fast_model_input.update(cx, |i, cx| i.set_value("", cx));
                                            this.config.save();
                                            this.settings_saved_at = Some(Instant::now());
                                            cx.notify();
                                        }))
                                        .child("Auto"),
                                )
                                .child(div().flex_1().min_w_0().child(self.settings_ai_fast_model_input.clone()))
                                .child(secondary_btn("s_ai_save_fast", "Apply", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.fast_model = this.settings_ai_fast_model_input.read(cx).value().trim().to_string();
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                })))
                                .into_any_element(),
                            None,
                            p,
                        ));

                        content = content.child(settings_row(
                            "Smart model",
                            &if auto_smart {
                                format!("Auto (best available) — currently {}", prov.default_smart_model())
                            } else {
                                format!("Merge conflict drafting (default: {}).", prov.default_smart_model())
                            },
                            false,
                            None,
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .w(px(330.0))
                                .child(
                                    div()
                                        .id("s_ai_smart_auto_btn")
                                        .h(px(28.0))
                                        .px(px(8.0))
                                        .rounded(px(R_SM))
                                        .bg(rgb(if auto_smart { p.mod_fg } else { p.bg_elevated }))
                                        .border_1()
                                        .border_color(rgb(if auto_smart { p.mod_fg } else { p.border_subtle }))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if auto_smart { p.text_on_warn } else { p.text_sec }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.config.ai.smart_model.clear();
                                            this.settings_ai_smart_model_input.update(cx, |i, cx| i.set_value("", cx));
                                            this.config.save();
                                            this.settings_saved_at = Some(Instant::now());
                                            cx.notify();
                                        }))
                                        .child("Auto"),
                                )
                                .child(div().flex_1().min_w_0().child(self.settings_ai_smart_model_input.clone()))
                                .child(secondary_btn("s_ai_save_smart", "Apply", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.smart_model = this.settings_ai_smart_model_input.read(cx).value().trim().to_string();
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                })))
                                .into_any_element(),
                            None,
                            p,
                        ));
                        }

                        let redact = self.config.ai.redact_secrets;
                        content = content.child(settings_row(
                            "Team style instructions",
                            "Optional rules appended to Commit and PR drafts (e.g. Jira prefix or no emojis).",
                            false,
                            None,
                            div()
                                .flex().items_center().gap(px(5.0)).w(px(330.0))
                                .child(div().flex_1().min_w_0().child(self.settings_ai_style_input.clone()))
                                .child(secondary_btn("s_ai_save_style", "Apply", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.custom_style_prompt = this.settings_ai_style_input.read(cx).value().trim().to_string();
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                })))
                                .into_any_element(),
                            None,
                            p,
                        ));
                        content = content.child(settings_row(
                            "Redact secrets before sending",
                            "Strips API keys, GitHub tokens, private keys, and .env secrets before calling cloud AI.",
                            false,
                            None,
                            settings_toggle("s_ai_redact", redact, p)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ai.redact_secrets = !this.config.ai.redact_secrets;
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                }))
                                .into_any_element(),
                            None,
                            p,
                        ));

                        if let Some(repo_key) = self.repo_path.as_ref().map(|rp| rp.to_string_lossy().into_owned()) {
                            let blocked = self.config.ai.is_repo_cloud_blocked(&repo_key);
                            let rk_click = repo_key.clone();
                            content = content.child(settings_row(
                                "Block cloud AI on this repository",
                                "Keeps diffs from the open repo strictly local (Ollama/LM Studio remain allowed).",
                                false,
                                None,
                                settings_toggle("s_ai_block_repo", blocked, p)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let norm = rk_click.to_ascii_lowercase().replace('\\', "/");
                                        if let Some(pos) = this.config.ai.local_only_repos.iter().position(|r| r.to_ascii_lowercase().replace('\\', "/") == norm) {
                                            this.config.ai.local_only_repos.remove(pos);
                                        } else {
                                            this.config.ai.local_only_repos.push(rk_click.clone());
                                        }
                                        this.config.save();
                                        this.settings_saved_at = Some(Instant::now());
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                None,
                                p,
                            ));
                        }
                    }

                    let auto_fetch = self.config.ai.auto_fetch_models;
                    let budget = self.config.ai.monthly_budget_usd;
                    let spent = self.config.ai.spent_month_usd;
                    let mut budget_row = div().flex().items_center().gap(px(5.0)).flex_wrap().justify_end();
                    for (ix, (amt, lbl)) in [(0.0_f64, "Off"), (1.0, "$1"), (5.0, "$5"), (10.0, "$10"), (25.0, "$25")].into_iter().enumerate() {
                        let active = (budget - amt).abs() < 0.01;
                        budget_row = budget_row.child(
                            div()
                                .id(("s_ai_bud", ix))
                                .px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                .text_size(px(10.5))
                                .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.config.ai.monthly_budget_usd = amt;
                                    this.config.save();
                                    this.settings_saved_at = Some(Instant::now());
                                    cx.notify();
                                }))
                                .child(lbl),
                        );
                    }
                    content = content.child(settings_row(
                        "Monthly cost limit (USD)",
                        &format!("Estimated spend this month: ${spent:.3} (paid cloud providers only; local/CLI are free)."),
                        false,
                        None,
                        budget_row.into_any_element(),
                        None,
                        p,
                    ));
                    content = content.child(settings_row(
                        "Auto-fetch available options",
                        "Automatically detect local servers, CLIs, and fetch available models when opening AI settings, switching providers, or saving a key.",
                        false,
                        None,
                        settings_toggle("s_ai_auto_fetch", auto_fetch, p)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.config.ai.auto_fetch_models = !this.config.ai.auto_fetch_models;
                                this.config.save();
                                this.settings_saved_at = Some(Instant::now());
                                if this.config.ai.auto_fetch_models {
                                    this.trigger_ai_auto_fetch(true, cx);
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                        None,
                        p,
                    ));

                    // Action row: Detect local AI + Test connection
                    let ai_status = self.settings_ai_status_msg.clone();
                    let local_probes = self.ai_local_probes.clone();
                    content = content.child(
                        div()
                            .pt(px(8.0))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .child(secondary_btn("s_ai_detect", "Detect local AI", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                let tx = this.tx.clone();
                                this.settings_ai_status_msg = Some((true, "Checking localhost for Ollama and LM Studio…".to_string()));
                                std::thread::spawn(move || {
                                    let probes = ai::detect_local_providers();
                                    let _ = tx.send(WorkerEvent::AiLocalDetected { probes, manual: true });
                                });
                                cx.notify();
                            })))
                            .when(prov != AiProviderKind::Off, |d| {
                                d.child(secondary_btn("s_ai_scan_cli", "Scan CLIs", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let tx = this.tx.clone();
                                    std::thread::spawn(move || {
                                        let clis = ai::detect_cli_tools();
                                        let _ = tx.send(WorkerEvent::AiClisScanned { clis, manual: true });
                                    });
                                    cx.notify();
                                })))
                                .child(secondary_btn("s_ai_fetch_models", "Fetch models", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let mut cfg = this.config.ai.clone();
                                    let bu = this.settings_ai_base_url_input.read(cx).value().trim().to_string();
                                    if !bu.is_empty() { cfg.base_url = bu; }
                                    let tok = this.active_ai_auth_token();
                                    this.ai_fetch_gen = this.ai_fetch_gen.wrapping_add(1);
                                    let generation = this.ai_fetch_gen;
                                    let tx = this.tx.clone();
                                    this.settings_ai_status_msg = Some((true, format!("Fetching models from {}…", cfg.provider.label())));
                                    std::thread::spawn(move || {
                                        let result = ai::fetch_available_models(&cfg, tok.as_deref());
                                        let _ = tx.send(WorkerEvent::AiModelsFetched { generation, result });
                                    });
                                    cx.notify();
                                })))
                                .child(secondary_btn("s_ai_test", "Test connection", p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let mut cfg = this.config.ai.clone();
                                    let bu = this.settings_ai_base_url_input.read(cx).value().trim().to_string();
                                    let fm = this.settings_ai_fast_model_input.read(cx).value().trim().to_string();
                                    let sm = this.settings_ai_smart_model_input.read(cx).value().trim().to_string();
                                    if !bu.is_empty() { cfg.base_url = bu; }
                                    if !fm.is_empty() { cfg.fast_model = fm; }
                                    if !sm.is_empty() { cfg.smart_model = sm; }
                                    let tok = this.active_ai_auth_token();
                                    let tx = this.tx.clone();
                                    this.settings_ai_status_msg = Some((true, format!("Testing {}…", cfg.provider.label())));
                                    std::thread::spawn(move || {
                                        let res = ai::test_connection(&cfg, tok.as_deref());
                                        let _ = tx.send(WorkerEvent::AiSettingsTestDone(res));
                                    });
                                    cx.notify();
                                })))
                            }),
                    );
                    if let Some((ok, msg)) = ai_status {
                        content = content.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_size(px(11.0))
                                .text_color(rgb(if ok { p.add_fg } else { p.del_fg }))
                                .child(icon(if ok { "icons/check-circle.svg" } else { "icons/alert.svg" }, 12.0, if ok { p.add_fg } else { p.del_fg }))
                                .child(msg),
                        );
                    }
                    if !self.ai_detected_clis.is_empty() {
                        content = content.child(settings_section_header("CLI availability", p));
                        content = content.child(
                            div().flex().flex_wrap().gap(px(6.0))
                                .children(["claude", "codex", "gemini", "gh"].into_iter().map(|tool| {
                                    let ok = self.ai_detected_clis.iter().any(|t| t == tool);
                                    pill_badge(
                                        if ok { format!("{tool}: Found") } else { format!("{tool}: Not found") },
                                        if ok { p.add_fg } else { p.text_muted },
                                        if ok { p.add_bg } else { p.bg_elevated },
                                    )
                                })),
                        );
                    }
                    if prov != AiProviderKind::Off && prov != AiProviderKind::CliBridge {
                        let auto_fast = self.config.ai.is_auto_model(false);
                        let auto_smart = self.config.ai.is_auto_model(true);
                        let active_fast = self.config.ai.effective_model(false);
                        let active_smart = self.config.ai.effective_model(true);
                        let models_empty = self.ai_available_models.is_empty();
                        content = content.child(settings_section_header(
                            &if models_empty {
                                "Available models — Auto ready (click Fetch models to load all)".to_string()
                            } else {
                                format!("Available models ({}) — click Auto, Fast, or Smart", self.ai_available_models.len())
                            },
                            p,
                        ));
                        content = content.child(
                            div()
                                .id("s_ai_models_scroll")
                                .max_h(px(176.0))
                                .overflow_y_scroll()
                                .pr(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(5.0))
                                .child(
                                    div()
                                        .id("s_ai_mdl_auto")
                                        .px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                        .bg(rgb(if auto_fast || auto_smart { p.bg_elevated } else { p.bg_panel }))
                                        .border_1()
                                        .border_color(rgb(if auto_fast || auto_smart { p.accent } else { p.border_subtle }))
                                        .flex().items_center().gap(px(5.0))
                                        .text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.accent))
                                        .child("Auto (best available)")
                                        .child(
                                            div().id("s_ai_auto_f").px(px(4.0)).rounded(px(2.0))
                                                .bg(rgb(if auto_fast { p.accent } else { p.accent_bg }))
                                                .text_size(px(9.5))
                                                .text_color(rgb(if auto_fast { p.text_on_accent } else { p.accent }))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.config.ai.fast_model.clear();
                                                    this.settings_ai_fast_model_input.update(cx, |i, cx| i.set_value("", cx));
                                                    this.config.save();
                                                    this.settings_saved_at = Some(Instant::now());
                                                    cx.notify();
                                                }))
                                                .child("Fast"),
                                        )
                                        .child(
                                            div().id("s_ai_auto_s").px(px(4.0)).rounded(px(2.0))
                                                .bg(rgb(if auto_smart { p.mod_fg } else { p.mod_bg }))
                                                .text_size(px(9.5))
                                                .text_color(rgb(if auto_smart { p.text_on_warn } else { p.mod_fg }))
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.config.ai.smart_model.clear();
                                                    this.settings_ai_smart_model_input.update(cx, |i, cx| i.set_value("", cx));
                                                    this.config.save();
                                                    this.settings_saved_at = Some(Instant::now());
                                                    cx.notify();
                                                }))
                                                .child("Smart"),
                                        ),
                                )
                                .when(models_empty, |d| {
                                    d.child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(3.0))
                                            .text_size(px(10.5))
                                            .text_color(rgb(p.text_muted))
                                            .child("No model list loaded yet — click Fetch models above to browse all available models."),
                                    )
                                })
                                .children({
                                    let total_models = self.ai_available_models.len();
                                    let limit = if self.ai_show_all_models { total_models } else { total_models.min(60) };
                                    self.ai_available_models[..limit].iter().cloned().enumerate().map(|(ix, m)| {
                                    let m_fast = m.clone();
                                    let m_smart = m.clone();
                                    let is_fast = !auto_fast && m == active_fast;
                                    let is_smart = !auto_smart && m == active_smart;
                                    div().id(("s_ai_mdl", ix)).px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                        .bg(rgb(if is_fast || is_smart { p.bg_elevated } else { p.bg_panel }))
                                        .border_1()
                                        .border_color(rgb(if is_fast { p.accent } else if is_smart { p.mod_fg } else { p.border_subtle }))
                                        .flex().items_center().gap(px(5.0))
                                        .text_size(px(10.5)).font_family("Cascadia Mono").text_color(rgb(p.text_pri))
                                        .child(m)
                                        .child(div().id(("s_ai_mf", ix)).px(px(4.0)).rounded(px(2.0))
                                            .bg(rgb(if is_fast { p.accent } else { p.accent_bg }))
                                            .text_size(px(9.5))
                                            .text_color(rgb(if is_fast { p.text_on_accent } else { p.accent }))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let v = m_fast.clone();
                                                this.config.ai.fast_model = v.clone();
                                                this.settings_ai_fast_model_input.update(cx, |i, cx| i.set_value(v, cx));
                                                this.config.save();
                                                this.settings_saved_at = Some(Instant::now());
                                                cx.notify();
                                            }))
                                            .child("Fast"))
                                        .child(div().id(("s_ai_ms", ix)).px(px(4.0)).rounded(px(2.0))
                                            .bg(rgb(if is_smart { p.mod_fg } else { p.mod_bg }))
                                            .text_size(px(9.5))
                                            .text_color(rgb(if is_smart { p.text_on_warn } else { p.mod_fg }))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let v = m_smart.clone();
                                                this.config.ai.smart_model = v.clone();
                                                this.settings_ai_smart_model_input.update(cx, |i, cx| i.set_value(v, cx));
                                                this.config.save();
                                                this.settings_saved_at = Some(Instant::now());
                                                cx.notify();
                                            }))
                                            .child("Smart"))
                                })})
                                .when(self.ai_available_models.len() > 60, |d| {
                                    let total = self.ai_available_models.len();
                                    let expanded = self.ai_show_all_models;
                                    d.child(
                                        div()
                                            .id("s_ai_mdl_toggle_all")
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(R_SM))
                                            .bg(rgb(p.accent_bg))
                                            .border_1()
                                            .border_color(rgb(p.accent))
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.accent))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.ai_show_all_models = !this.ai_show_all_models;
                                                cx.notify();
                                            }))
                                            .child(if expanded {
                                                "Show fewer".to_string()
                                            } else {
                                                format!("Show all {total} models")
                                            }),
                                    )
                                }),
                                ),
                        );
                    }
                    if !local_probes.is_empty() {
                        content = content.child(settings_section_header("Detected local servers", p));
                        for (ix, probe) in local_probes.into_iter().enumerate() {
                            let pk = probe.kind;
                            let first_model = probe.models.first().cloned().unwrap_or_default();
                            let sub = if probe.models.is_empty() {
                                probe.endpoint.clone()
                            } else {
                                format!("{} · {} model(s): {}", probe.endpoint, probe.models.len(), probe.models.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
                            };
                            content = content.child(
                                div()
                                    .id(("s_ai_loc", ix))
                                    .px(px(10.0)).py(px(7.0)).rounded(px(R_MD))
                                    .bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().items_center().justify_between().gap(px(8.0))
                                    .child(div().flex().flex_col().min_w_0()
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(pk.label()))
                                        .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).truncate().child(sub)))
                                    .child(secondary_btn(("s_ai_use_loc", ix), "Use", p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                        this.config.ai.provider = pk;
                                        this.config.ai.base_url.clear();
                                        if !first_model.is_empty() {
                                            this.config.ai.fast_model = first_model.clone();
                                            this.config.ai.smart_model = first_model.clone();
                                            let fm = first_model.clone();
                                            let sm = first_model.clone();
                                            this.settings_ai_fast_model_input.update(cx, |i, cx| i.set_value(fm, cx));
                                            this.settings_ai_smart_model_input.update(cx, |i, cx| i.set_value(sm, cx));
                                        }
                                        this.config.save();
                                        this.settings_saved_at = Some(Instant::now());
                                        this.settings_ai_status_msg = Some((true, format!("Switched to {}.", pk.label())));
                                        cx.notify();
                                    }))),
                            );
                        }
                    }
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
                            this.config.save();
                            this.apply_palette(cx);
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

        let split_h = (max_h - 148.0).clamp(300.0, 580.0);
        let body_split = div()
            .flex()
            .items_stretch()
            .gap(px(SPACE_3))
            .h(px(split_h))
            .min_h_0()
            .overflow_hidden()
            .child(sidebar)
            .child(content)
            .into_any_element();

        let ent_close = cx.entity().clone();
        let ent_safe = cx.entity().clone();
        let ent_save = cx.entity().clone();
        render_dialog_shell_with_focus(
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
            Some(&self.dlg_safe_focus),
            Some(&self.dlg_primary_focus),
            move |_, cx| {
                let _ = ent_close.update(cx, |this, cx| {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = ent_safe.update(cx, |this, cx| {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    this.pending_root_focus = true;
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
