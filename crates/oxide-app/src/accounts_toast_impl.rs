/// Accounts card, clone dialog, and toast stack rendering (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    fn render_accounts_card(&self, max_h: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.palette;
        let tabs = [
            (AccountsTab::Browser, "Browser sign-in"),
            (AccountsTab::Saved, "Saved accounts"),
            (AccountsTab::Pat, "Access token"),
        ];
        let body = div()
            .flex()
            .gap(px(16.0))
            .min_h(px(300.0))
            .child(
                div()
                    .w(px(156.0))
                    .flex_shrink_0()
                    .p(px(6.0))
                    .rounded(px(R_MD))
                    .bg(rgb(p.bg_panel))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(tabs.into_iter().enumerate().map(|(ti, (tab, lbl))| {
                        let active = self.accounts_tab == tab;
                        div()
                            .id(("acctab", ti))
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(R_MD))
                            .bg(if active {
                                rgb(p.accent_bg)
                            } else {
                                rgba(TRANSPARENT)
                            })
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .text_size(px(FONT_SM))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if active { p.accent } else { p.text_sec }))
                            .cursor_default()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.accounts_tab = tab;
                                cx.notify();
                            }))
                            .child(lbl)
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(match self.accounts_tab {
                        AccountsTab::Browser => self.render_accounts_browser(cx).into_any_element(),
                        AccountsTab::Saved => self.render_accounts_saved(cx).into_any_element(),
                        AccountsTab::Pat => self.render_accounts_pat(cx).into_any_element(),
                    }),
            )
            .into_any_element();
        let ent_c = cx.entity().clone();
        let ent_s = cx.entity().clone();
        render_dialog_shell_with_focus(
            DialogShellProps {
                size: DialogSize::Large,
                kind: DialogKind::Form,
                icon_path: "icons/users.svg",
                icon_color: p.accent,
                title: "Accounts".into(),
                description: Some("Sign in with GitHub or GitHub Enterprise. Credentials are stored securely in Windows Credential Manager.".into()),
                primary_tone: DialogTone::Neutral,
                motion_t: 1.0,
                max_height_px: max_h,
                remember_label: None,
                remember_checked: false,
                safe_label: "Close".into(),
                primary_label: None,
                primary_enabled: false,
                extra_footer_left: None,
            },
            vec![body],
            &p,
            Some(&self.dlg_safe_focus),
            Some(&self.dlg_primary_focus),
            move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            |_, _| {},
            None,
        )
    }

    fn render_accounts_browser(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let gh_host = self.github_remote.as_ref().map(|r| r.host.clone());
        div().flex().flex_col().gap(px(10.0))
            .child(div().text_size(px(FONT_MD)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Sign in with Browser (No PAT required)"))
            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).child("Automatic OAuth via Git Credential Manager for GitHub.com and Enterprise servers."))
            .child(
                div().p(px(12.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(8.0))
                    .child(div().flex().gap(px(8.0))
                        .child(div().flex_1().child(self.acc_host_input.clone()))
                        .when_some(gh_host, |d, h| d.child(secondary_btn("use_repo_host", "Use Repo Host", &p).on_click(cx.listener(move |this, _, _, cx| {
                            this.acc_host_input.update(cx, |i, cx| i.set_value(h.clone(), cx));
                        })))))
                    .child(primary_btn("gcm_login", "Sign in with Browser", !self.busy, &p).on_click(cx.listener(|this, _, _, cx| {
                        let h = this.acc_host_input.read(cx).value().to_string();
                        this.do_gcm_browser_login(h, this.repo_path.is_some(), false);
                        cx.notify();
                    }))),
            )
            .child(
                div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(6.0))
                    .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child("OAUTH DEVICE FLOW (CUSTOM CLIENT ID)"))
                    .child(
                        div().flex().gap(px(8.0))
                            .child(div().flex_1().child(self.device_client_id_input.clone()))
                            .child(secondary_btn("dev_start", "Start Device Flow", &p).h(px(30.0)).on_click(cx.listener(|this, _, _, cx| {
                                let host = this.acc_host_input.read(cx).value().to_string();
                                let cid = this.device_client_id_input.read(cx).value().to_string();
                                let tx = this.tx.clone();
                                std::thread::spawn(move || {
                                    let res = github::start_device_flow(&host, &cid).map(|d| (host, cid, d.device_code, d.user_code, d.verification_uri, d.interval));
                                    let _ = tx.send(WorkerEvent::DeviceFlowStarted(res));
                                });
                                cx.notify();
                            }))),
                    )
                    .when_some(self.device_pending.as_ref(), |d, (_, code, uri)| {
                        let u = uri.clone();
                        d.child(div().flex().items_center().justify_between().text_size(px(FONT_XS))
                            .child(div().font_family("Cascadia Mono").text_color(rgb(p.accent)).child(format!("Code: {code} (waiting in browser…)")))
                            .child(secondary_btn("dev_open", "Open URL", &p).h(px(22.0)).on_click(cx.listener(move |_, _, _, _| { let _ = git_ops::open_url(&u); }))))
                    }),
            )
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child("DETECTED ON THIS MACHINE"))
                .child(secondary_btn("acc_redetect", "Re-detect", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, _| this.refresh_detected_identity()))))
            .children(self.detected.gcm_accounts.iter().enumerate().map(|(i, (host, login))| {
                let h = host.clone();
                let l = login.clone();
                div().px(px(10.0)).py(px(7.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).flex().items_center().justify_between()
                    .child(div().text_size(px(FONT_SM)).text_color(rgb(p.add_fg)).child(format!("@{login}  ({host})")))
                    .child(secondary_btn(("use_gcm", i), "Use in Repo", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                        this.bind_gcm_account(h.clone(), l.clone(), this.repo_path.is_some());
                        this.set_toast(format!("Bound @{l} ({h})"), false);
                        cx.notify();
                    })))
            }))
    }

    fn render_accounts_saved(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        if self.config.accounts.is_empty() {
            return div()
                .text_size(px(FONT_SM))
                .text_color(rgb(p.text_muted))
                .child("No saved accounts yet.")
                .into_any_element();
        }
        let bound_id = self
            .repo_path
            .as_deref()
            .and_then(|r| self.config.bound_account_for_repo(r))
            .map(|a| a.id.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(self.config.accounts.iter().enumerate().map(|(i, acc)| {
                let is_bound = bound_id.as_deref() == Some(acc.id.as_str());
                let acc_id_bind = acc.id.clone();
                let acc_id_del = acc.id.clone();
                let acc_lbl_del = acc.label.clone();
                let acc_verify = acc.clone();
                div()
                    .p(px(10.0))
                    .rounded(px(R_MD))
                    .bg(rgb(if is_bound { p.bg_selected } else { p.bg_panel }))
                    .border_1()
                    .border_color(rgb(if is_bound { p.accent } else { p.border_subtle }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(FONT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(p.text_pri))
                                    .child(format!("{} ({})", acc.label, acc.host)),
                            )
                            .child(
                                div()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_sec))
                                    .child(format!("{} <{}>", acc.git_name, acc.git_email)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .when(self.repo_path.is_some(), |d| {
                                d.child(
                                    secondary_btn(
                                        ("sa_use", i),
                                        if is_bound { "Bound" } else { "Use in Repo" },
                                        &p,
                                    )
                                    .h(px(24.0))
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if let Some(ref repo) = this.repo_path {
                                                this.config
                                                    .bind_account_to_repo(repo, &acc_id_bind);
                                                this.config.active_account_id =
                                                    Some(acc_id_bind.clone());
                                                this.config.save();
                                                this.set_toast(
                                                    "Bound account to repository",
                                                    false,
                                                );
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(acc.has_token, |d| {
                                d.child(
                                    secondary_btn(("sa_ver", i), "Verify", &p)
                                        .h(px(24.0))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.do_verify_account(acc_verify.clone());
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                danger_btn(("sa_del", i), "Remove", &p)
                                    .h(px(24.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = Some(Modal::ConfirmRemoveAccount {
                                            id: acc_id_del.clone(),
                                            label: acc_lbl_del.clone(),
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
            }))
            .into_any_element()
    }

    fn render_accounts_pat(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(FONT_XS))
                    .text_color(rgb(p.text_sec))
                    .child(
                        "Tokens are saved strictly in Windows Credential Manager (never in JSON).",
                    ),
            )
            .child(self.acc_label_input.clone())
            .child(self.acc_host_input.clone())
            .child(self.acc_name_input.clone())
            .child(self.acc_email_input.clone())
            .child(self.acc_token_input.clone())
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .pt(px(4.0))
                    .child(primary_btn("pat_save", "Save Account", true, &p).on_click(
                        cx.listener(|this, _, _, cx| this.do_save_pat_account(false, cx)),
                    ))
                    .when(self.repo_path.is_some(), |d| {
                        d.child(
                            secondary_btn("pat_save_bind", "Save & Use in Repo", &p).on_click(
                                cx.listener(|this, _, _, cx| this.do_save_pat_account(true, cx)),
                            ),
                        )
                    }),
            )
    }

    fn render_clone_dialog(&self, max_h: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.palette;
        let is_busy = self.busy && !self.busy_label.is_empty();
        let mut body: Vec<gpui::AnyElement> = Vec::new();
        if is_busy {
            body.push(crate::dialog::dialog_progress_section(
                0.45,
                "Cloning repository…",
                self.busy_label.clone(),
                &p,
            ));
        }
        body.push(crate::dialog::dialog_field_row(
            "Repository URL",
            self.clone_url_input.clone().into_any_element(),
            None,
            &p,
        ));
        body.push(crate::dialog::dialog_field_row(
            "Save in folder",
            div()
                .flex()
                .gap(px(8.0))
                .child(div().flex_1().child(self.clone_parent_input.clone()))
                .child(secondary_btn("cl_browse", "Browse…", &p).on_click(
                    cx.listener(|this, _, _, cx| this.pick_folder_for("clone_parent", cx)),
                ))
                .into_any_element(),
            None,
            &p,
        ));
        body.push(crate::dialog::dialog_field_row(
            "Folder name (optional)",
            self.clone_folder_input.clone().into_any_element(),
            None,
            &p,
        ));
        let adv_open = self.clone_show_advanced
            || self.clone_shallow
            || self.clone_partial
            || self.clone_sparse;
        body.push(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .id("cl_adv_toggle")
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .cursor_default()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_sec))
                        .hover(|s| s.text_color(rgb(p.text_pri)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clone_show_advanced = !this.clone_show_advanced;
                            cx.notify();
                        }))
                        .child(icon(
                            if adv_open {
                                "icons/chevron-down.svg"
                            } else {
                                "icons/chevron-right.svg"
                            },
                            11.0,
                            p.text_muted,
                        ))
                        .child("Advanced clone options"),
                )
                .when(adv_open, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .id("cl_shallow")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(if self.clone_shallow {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.clone_shallow {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .text_size(px(11.0))
                                    .text_color(rgb(if self.clone_shallow {
                                        p.accent
                                    } else {
                                        p.text_sec
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clone_shallow = !this.clone_shallow;
                                        cx.notify();
                                    }))
                                    .child(if self.clone_shallow {
                                        "✓ Latest commit only (shallow)"
                                    } else {
                                        "Latest commit only (shallow)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("cl_partial")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(if self.clone_partial {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.clone_partial {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .text_size(px(11.0))
                                    .text_color(rgb(if self.clone_partial {
                                        p.accent
                                    } else {
                                        p.text_sec
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clone_partial = !this.clone_partial;
                                        cx.notify();
                                    }))
                                    .child(if self.clone_partial {
                                        "✓ Skip old file contents (partial)"
                                    } else {
                                        "Skip old file contents (partial)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("cl_sparse")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(if self.clone_sparse {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.clone_sparse {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .text_size(px(11.0))
                                    .text_color(rgb(if self.clone_sparse {
                                        p.accent
                                    } else {
                                        p.text_sec
                                    }))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clone_sparse = !this.clone_sparse;
                                        cx.notify();
                                    }))
                                    .child(if self.clone_sparse {
                                        "✓ Sparse checkout"
                                    } else {
                                        "Sparse checkout"
                                    }),
                            ),
                    )
                })
                .into_any_element(),
        );
        body.push(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_muted))
                        .child("YOUR GITHUB REPOSITORIES"),
                )
                .child(
                    secondary_btn(
                        "cl_load",
                        if self.loading_repos {
                            "Loading…"
                        } else {
                            "Load repositories"
                        },
                        &p,
                    )
                    .h(px(24.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.do_load_github_repos();
                        cx.notify();
                    })),
                )
                .into_any_element(),
        );
        if !self.github_repos.is_empty() {
            body.push(
                div()
                    .rounded(px(R_MD))
                    .border_1()
                    .border_color(rgb(p.border_subtle))
                    .bg(rgb(p.bg_panel))
                    .p(px(4.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(self.github_repos.iter().take(12).enumerate().map(|(i, r)| {
                        let url = r.clone_url.clone();
                        div()
                            .id(("ghr", i))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(R_SM))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.text_pri))
                            .cursor_default()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.clone_url_input
                                    .update(cx, |inp, cx| inp.set_value(url.clone(), cx))
                            }))
                            .child(if r.private {
                                format!("[Private] {}", r.full_name)
                            } else {
                                r.full_name.clone()
                            })
                    }))
                    .into_any_element(),
            );
        }
        let ent_c = cx.entity().clone();
        let ent_s = cx.entity().clone();
        let ent_ok = cx.entity().clone();
        render_dialog_shell_with_focus(
            DialogShellProps {
                size: DialogSize::Medium,
                kind: if is_busy {
                    DialogKind::Progress
                } else {
                    DialogKind::Form
                },
                icon_path: "icons/download.svg",
                icon_color: p.accent,
                title: "Clone repository".into(),
                description: Some(
                    "Downloads a remote repository to a local folder and opens it.".into(),
                ),
                primary_tone: DialogTone::Primary,
                motion_t: 1.0,
                max_height_px: max_h,
                remember_label: None,
                remember_checked: false,
                safe_label: if is_busy {
                    "Cancel clone".into()
                } else {
                    "Cancel".into()
                },
                primary_label: (!is_busy).then(|| "Clone repository".into()),
                primary_enabled: !self.busy,
                extra_footer_left: None,
            },
            body,
            &p,
            Some(&self.dlg_safe_focus),
            Some(&self.dlg_primary_focus),
            move |_, cx| {
                let _ = ent_c.update(cx, |this, cx| {
                    if is_busy {
                        this.clone_cancel.store(true, Ordering::Relaxed);
                        this.busy = false;
                        this.busy_label.clear();
                        this.set_toast("Cancelled clone status wait", false);
                    } else {
                        this.modal = None;
                    }
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = ent_s.update(cx, |this, cx| {
                    if is_busy {
                        this.clone_cancel.store(true, Ordering::Relaxed);
                        this.busy = false;
                        this.busy_label.clear();
                        this.set_toast("Cancelled clone status wait", false);
                    } else {
                        this.modal = None;
                    }
                    cx.notify();
                });
            },
            move |_, cx| {
                let _ = ent_ok.update(cx, |this, cx| this.do_clone(cx));
            },
            None,
        )
    }

    fn render_toast(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        if self.toast_stack.is_empty() {
            return div().into_any_element();
        }
        let reduced = self.effective_reduced_motion();
        let t_anim = self.motion.toast.sample(Instant::now(), reduced);
        let base_bottom = if self.show_timings { 196.0 } else { 38.0 };
        let slide = (1.0 - t_anim) * crate::motion::SLIDE_TOAST_PX;
        let stack = self.toast_stack.clone();
        let hovered_id = self.toast_hovered_id;

        div()
            .absolute()
            .bottom(px(base_bottom - slide))
            .right(px(16.0))
            .opacity(t_anim)
            .flex()
            .flex_col()
            .items_end()
            .gap(px(8.0))
            .children(stack.into_iter().enumerate().map(|(ix, toast)| {
                let tid = toast.id;
                let accent = toast.kind.accent(&p);
                let is_compact = matches!(toast.kind, ToastKind::Success | ToastKind::Info)
                    && toast.detail.is_none()
                    && toast.actions.is_empty();
                let ttl_opt = toast.kind.auto_dismiss_ms(!toast.actions.is_empty());
                let rem_ratio = match ttl_opt {
                    Some(ms) if ms > 0 => {
                        let elapsed = toast.shown_at.elapsed().as_secs_f32() * 1000.0;
                        (1.0 - elapsed / ms as f32).clamp(0.0, 1.0)
                    }
                    _ => 0.0,
                };
                let copy_full = match &toast.detail {
                    Some(d) => format!("{}\n{d}", toast.message),
                    None => toast.message.clone(),
                };
                let is_hov = hovered_id == Some(tid);

                if is_compact {
                    // Compact one-line calm toast for routine success / info
                    div()
                        .id(("tst", ix))
                        .min_w(px(220.0))
                        .max_w(px(400.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_overlay))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                            if *hov {
                                this.toast_hovered_id = Some(tid);
                            } else if this.toast_hovered_id == Some(tid) {
                                this.toast_hovered_id = None;
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .pl(px(0.0))
                                .pr(px(10.0))
                                .py(px(7.0))
                                .child(div().w(px(3.0)).h(px(18.0)).flex_shrink_0().bg(rgb(accent)))
                                .child(icon(toast.kind.icon(), 13.0, accent))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(toast.message))
                                .when(toast.repeat_count > 1, |d| {
                                    d.child(pill_badge(format!("×{}", toast.repeat_count), p.text_sec, p.bg_elevated))
                                })
                                .child(
                                    div()
                                        .id(("tstd", ix))
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toast_stack.retain(|t| t.id != tid);
                                            cx.notify();
                                        }))
                                        .child(icon("icons/x.svg", 11.0, p.text_muted)),
                                ),
                        )
                        .when(ttl_opt.is_some() && !is_hov, |d| {
                            d.child(
                                div().h(px(2.0)).w_full().bg(rgba(TRANSPARENT))
                                    .child(div().h_full().w(gpui::relative(rem_ratio)).bg(rgba((accent << 8) | 0x99))),
                            )
                        })
                        .into_any_element()
                } else {
                    // Expanded calm toast for errors, warnings, and action toasts
                    div()
                        .id(("tst", ix))
                        .w(px(400.0))
                        .max_w(px(440.0))
                        .rounded(px(R_LG))
                        .bg(rgb(p.bg_overlay))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .shadow_lg()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                            if *hov {
                                this.toast_hovered_id = Some(tid);
                            } else if this.toast_hovered_id == Some(tid) {
                                this.toast_hovered_id = None;
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_stretch()
                                .child(div().w(px(3.0)).flex_shrink_0().bg(rgb(accent)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .p(px(10.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(
                                            div().flex().items_center().justify_between().gap(px(8.0))
                                                .child(
                                                    div().flex().items_center().gap(px(6.0))
                                                        .child(icon(toast.kind.icon(), 13.0, accent))
                                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(toast.kind.label()))
                                                        .when(toast.repeat_count > 1, |d| d.child(pill_badge(format!("×{}", toast.repeat_count), p.text_sec, p.bg_elevated))),
                                                )
                                                .child(
                                                    div().id(("tstd", ix)).cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            cx.notify();
                                                        }))
                                                        .child(icon("icons/x.svg", 12.0, p.text_muted)),
                                                ),
                                        )
                                        .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(toast.message))
                                        .when_some(toast.detail, |d, det| {
                                            d.child(div().text_size(px(11.0)).text_color(rgb(p.text_sec)).child(det))
                                        })
                                        .when(!toast.actions.is_empty(), |d| {
                                            d.child(
                                                div().pt(px(2.0)).flex().items_center().gap(px(6.0)).flex_wrap()
                                                    .children(toast.actions.into_iter().enumerate().map(|(ai, act)| match act {
                                                        ToastAction::Undo(u) => secondary_btn(("tsta", ix * 10 + ai), "Undo", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            this.run_undo_action(u.clone());
                                                            cx.notify();
                                                        })).into_any_element(),
                                                        ToastAction::RestoreBranch { repo, branch, sha } => secondary_btn(("tsta", ix * 10 + ai), "Restore branch", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            let r2 = repo.clone();
                                                            let b2 = branch.clone();
                                                            let s2 = sha.clone();
                                                            this.run_write_action(
                                                                WriteAction::CreateBranchAt,
                                                                "Restoring branch…",
                                                                move || {
                                                                    git_ops::restore_branch_at_sha(&r2, &b2, &s2)?;
                                                                    Ok(format!("Restored branch '{b2}'"))
                                                                },
                                                                false,
                                                            );
                                                            cx.notify();
                                                        })).into_any_element(),
                                                        ToastAction::Pull => primary_btn(("tsta", ix * 10 + ai), "Pull", true, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            this.do_pull();
                                                            cx.notify();
                                                        })).into_any_element(),
                                                        ToastAction::ViewChanges => secondary_btn(("tsta", ix * 10 + ai), "View", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            this.active_tab = ActiveTab::History;
                                                            cx.notify();
                                                        })).into_any_element(),
                                                        ToastAction::RetryFetch => secondary_btn(("tsta", ix * 10 + ai), "Retry", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.toast_stack.retain(|t| t.id != tid);
                                                            this.do_fetch();
                                                            cx.notify();
                                                        })).into_any_element(),
                                                        ToastAction::CopyDetails => {
                                                            let cp = copy_full.clone();
                                                            secondary_btn(("tsta", ix * 10 + ai), "Copy details", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(cp.clone()));
                                                                this.push_toast(ToastKind::Info, "Copied error details", None, Vec::new());
                                                                cx.notify();
                                                            })).into_any_element()
                                                        }
                                                    }))
                                                    .when(toast.kind == ToastKind::Error && self.config.ai.is_enabled(), |dd| {
                                                        let err_cp = copy_full.clone();
                                                        dd.child(
                                                            secondary_btn(("tstai", ix), "Explain", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                this.toast_stack.retain(|t| t.id != tid);
                                                                this.do_ai_explain_error(err_cp.clone(), cx);
                                                            })),
                                                        )
                                                    }),
                                            )
                                        }),
                                ),
                        )
                        .when(ttl_opt.is_some() && !is_hov, |d| {
                            d.child(
                                div().h(px(2.0)).w_full().bg(rgba(TRANSPARENT))
                                    .child(div().h_full().w(gpui::relative(rem_ratio)).bg(rgba((accent << 8) | 0x99))),
                            )
                        })
                        .into_any_element()
                }
            }))
            .into_any_element()
    }
}

