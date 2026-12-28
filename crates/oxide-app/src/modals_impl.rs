// Modal dialog kind classification and render_modal (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    /// Exhaustive DialogKind classification for every `Modal` variant (Phase 12 #14).
    /// Forms and active Progress dialogs block outside scrim clicks.
    fn modal_dialog_kind(&self, modal: &Modal) -> DialogKind {
        match modal {
            Modal::Clone if self.busy => DialogKind::Progress,
            Modal::Clone
            | Modal::NewRepo
            | Modal::NewBranch
            | Modal::RenameBranch { .. }
            | Modal::CreateTag { .. }
            | Modal::CreateBranchAt { .. }
            | Modal::StashRename { .. }
            | Modal::StashBranch { .. }
            | Modal::SquashLastN { .. }
            | Modal::ReportProblem
            | Modal::MergePr { .. }
            | Modal::CreatePr { .. }
            | Modal::ReviewPr { .. }
            | Modal::EditPr { .. }
            | Modal::Backport
            | Modal::FinishFeature
            | Modal::InteractiveRebase { .. }
            | Modal::Bisect { .. }
            | Modal::GitConfig { .. }
            | Modal::SshSigning { .. }
            | Modal::Settings
            | Modal::Accounts => DialogKind::Form,

            Modal::ConfirmDiscard(_)
            | Modal::ConfirmDiscardBulk { .. }
            | Modal::ConfirmDiscardHunk { .. }
            | Modal::ConfirmForcePush
            | Modal::DeleteBranchOptions { .. }
            | Modal::ConfirmRemoveAccount { .. }
            | Modal::ConfirmUndoCommit
            | Modal::ConfirmSwitchDirty { .. }
            | Modal::ConfirmCheckoutCommit { .. }
            | Modal::ConfirmCherryPick { .. }
            | Modal::ConfirmRevert { .. }
            | Modal::ConfirmReset { .. }
            | Modal::ConfirmStashDrop { .. }
            | Modal::ConfirmStashClearAll
            | Modal::ConfirmDeleteTag { .. }
            | Modal::ConfirmRemoveWorktree { .. }
            | Modal::ConfirmAbortOp(_)
            | Modal::ConfirmAcceptAllConflicts { .. }
            | Modal::ConfirmContinueOp { .. }
            | Modal::ConfirmRemoveIndexLock { .. }
            | Modal::ConfirmRemoveRemote { .. }
            | Modal::ConfirmBulkAction { .. }
            | Modal::ConfirmBranchCleanup { .. }
            | Modal::ConfirmInteractiveRebase { .. }
            | Modal::ConfirmClosePr { .. }
            | Modal::ConfirmRestoreFile { .. }
            | Modal::AfterMergeCleanup { .. }
            | Modal::AuthError { .. }
            | Modal::CommitHookFailed { .. } => DialogKind::Confirm,

            Modal::CommandPalette
            | Modal::MergeBranch { .. }
            | Modal::RebaseBranch
            | Modal::Blame { .. }
            | Modal::FileHistory { .. }
            | Modal::Tags { .. }
            | Modal::Worktrees { .. }
            | Modal::Reflog { .. }
            | Modal::CompareBranches { .. }
            | Modal::Workspaces
            | Modal::FixMistake
            | Modal::ShortcutCheatSheet
            | Modal::BranchCleanup { .. }
            | Modal::CleanFiles { .. }
            | Modal::Insights { .. }
            | Modal::CodeSearch { .. }
            | Modal::Releases { .. }
            | Modal::Issues { .. }
            | Modal::Notifications
            | Modal::About
            | Modal::WhatsNew
            | Modal::FirstRunTour { .. }
            | Modal::UndoTimeline
            | Modal::TimeMachine
            | Modal::MissionControl
            | Modal::BranchDiff { .. }
            | Modal::FilePreview { .. }
            | Modal::AiResult { .. }
            | Modal::AiConfirmPostPrComment { .. }
            | Modal::AiSplitCommits { .. }
            | Modal::AiAsk { .. }
            | Modal::AiSetupRequired { .. }
            | Modal::RemoveFilesFromCommit { .. }
            | Modal::SecurityAlerts { .. }
            | Modal::Actions { .. }
            | Modal::SubmodulesLfs { .. }
            | Modal::CherryPickSideBySide => DialogKind::Picker,
        }
    }

    fn render_modal(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(modal) = self.modal.clone() else {
            return div().into_any_element();
        };
        let vh: f32 = window.bounds().size.height.into();
        let max_h = (vh - 48.0).clamp(280.0, 760.0);
        let dlg_kind = self.modal_dialog_kind(&modal);

        if matches!(modal, Modal::CommandPalette) {
            let items = self.build_palette_items(cx);
            let ent_pal = cx.entity().clone();
            let pal_card = div()
                .w(px(540.0))
                .max_h(px(crate::popup_list::max_popup_height(
                    self.config.window_height,
                    140.0,
                    500.0,
                )))
                .rounded(px(R_LG))
                .bg(rgb(p.bg_overlay))
                .border_1()
                .border_color(rgb(p.border))
                .p(px(SPACE_3))
                .flex()
                .flex_col()
                .gap(px(SPACE_2))
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_2))
                        .child(icon("icons/search.svg", 14.0, p.text_muted))
                        .child(div().flex_1().child(self.palette_input.clone()))
                        .when(self.config.ai.is_enabled(), |d| {
                            d.child(
                                div()
                                    .id("pal_ai_find")
                                    .h(px(24.0))
                                    .px(px(8.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(p.accent_bg))
                                    .border_1()
                                    .border_color(rgb(p.accent))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.accent))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.do_ai_find_palette_action(cx);
                                    }))
                                    .child(icon("icons/sparkles.svg", 10.0, p.accent))
                                    .child(if self.ai_busy { "…" } else { "Ask AI" }),
                            )
                        }),
                )
                .child(div().h(px(1.0)).bg(rgb(p.border_subtle)))
                .child({
                    let total = items.len();
                    let raw_list_h = crate::popup_list::max_popup_height(
                        self.config.window_height,
                        260.0,
                        340.0,
                    );
                    let row_h = 32.0_f32;
                    let vis_rows = ((raw_list_h / row_h).floor() as usize).max(1);
                    let list_h = (vis_rows as f32) * row_h;
                    let sel_ix = self.palette_selected_ix.min(total.saturating_sub(1));
                    let sb = crate::popup_list::render_popup_scrollbar_live(
                        &self.palette_scroll,
                        total,
                        vis_rows,
                        list_h,
                        &p,
                    );
                    div()
                        .flex()
                        .items_stretch()
                        .gap(px(4.0))
                        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                        .child(
                            uniform_list(
                                "palette_items_list",
                                total,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    let p = this.palette;
                                    range
                                        .map(|i| {
                                            let (lbl, tag, act) = items[i].clone();
                                            let rec_lbl = lbl.clone();
                                            let ic_path =
                                                crate::action_registry::icon_for_palette_label(
                                                    &lbl, tag,
                                                );
                                            let is_sel = i == sel_ix;
                                            div()
                                                .id(("pcmd", i))
                                                .h(px(row_h))
                                                .w_full()
                                                .px(px(10.0))
                                                .rounded(px(R_MD))
                                                .bg(if is_sel {
                                                    rgb(p.bg_selected)
                                                } else {
                                                    rgba(TRANSPARENT)
                                                })
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.record_recent_palette(&rec_lbl);
                                                    this.modal = None;
                                                    this.run_palette_action(act.clone(), cx);
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(icon(
                                                            ic_path,
                                                            13.0,
                                                            if is_sel {
                                                                p.accent
                                                            } else {
                                                                p.text_muted
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .text_size(px(FONT_SM))
                                                                .text_color(rgb(p.text_pri))
                                                                .child(lbl),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .ml(px(8.0))
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.text_muted))
                                                        .child(tag),
                                                )
                                        })
                                        .collect()
                                }),
                            )
                            .track_scroll(&self.palette_scroll)
                            .h(px(list_h))
                            .flex_1(),
                        )
                        .when_some(sb, |d, bar| d.child(bar))
                })
                .child(div().h(px(1.0)).bg(rgb(p.border_subtle)))
                .child(
                    div()
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.0))
                        .text_color(rgb(p.text_muted))
                        .child("Prefixes:  > actions   @ branches   # commits & PRs   / files")
                        .child("Esc to close"),
                )
                .into_any_element();
            return palette_scrim(
                "palette_scrim",
                &p,
                move |_, cx| {
                    let _ = ent_pal.update(cx, |this, cx| {
                        this.modal = None;
                        this.pending_root_focus = true;
                        cx.notify();
                    });
                },
                pal_card,
            );
        }

        let card = match modal {
            Modal::CommandPalette => div().into_any_element(),
            Modal::TimeMachine => return self.render_time_machine_dialog(max_h, cx),
            Modal::MissionControl => return self.render_mission_control_dialog(max_h, cx),
            Modal::Accounts => return self.render_accounts_card(max_h, cx),
            Modal::Clone => return self.render_clone_dialog(max_h, cx),
            Modal::NewRepo => {
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                let body = vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child("Folder path"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(div().flex_1().child(self.new_repo_dir_input.clone()))
                                .child(secondary_btn("init_browse", "Browse…", &p).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.pick_folder_for("new_repo", cx)
                                    }),
                                )),
                        )
                        .into_any_element(),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child(".gitignore template"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_wrap()
                                .children(
                                    [
                                        (None, "None"),
                                        (Some("Rust"), "Rust"),
                                        (Some("Node"), "Node"),
                                        (Some("Python"), "Python"),
                                        (Some("Go"), "Go"),
                                        (Some("C/C++"), "C/C++"),
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(ix, (val, lbl))| {
                                        let active = self.new_repo_gitignore == val;
                                        div()
                                            .id(("nrgi", ix))
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(R_SM))
                                            .bg(if active {
                                                rgb(p.accent_bg)
                                            } else {
                                                rgb(p.bg_panel)
                                            })
                                            .border_1()
                                            .border_color(rgb(if active {
                                                p.accent
                                            } else {
                                                p.border_subtle
                                            }))
                                            .text_size(px(FONT_XS))
                                            .text_color(rgb(if active {
                                                p.accent
                                            } else {
                                                p.text_sec
                                            }))
                                            .cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.new_repo_gitignore = val;
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    }),
                                ),
                        )
                        .into_any_element(),
                    div()
                        .id("nr_readme")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_default()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.new_repo_readme = !this.new_repo_readme;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded(px(R_SM))
                                .bg(rgb(if self.new_repo_readme {
                                    p.accent
                                } else {
                                    p.bg_input
                                }))
                                .border_1()
                                .border_color(rgb(if self.new_repo_readme {
                                    p.accent
                                } else {
                                    p.border
                                }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(self.new_repo_readme, |d| {
                                    d.child(icon("icons/check.svg", 11.0, p.text_on_accent))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_pri))
                                .child("Create README.md"),
                        )
                        .into_any_element(),
                ];
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/folder.svg",
                        icon_color: p.accent,
                        title: "Create new repository".into(),
                        description: Some(
                            "Initializes a new local Git repository in the selected folder.".into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create repository".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| this.do_init_repo(cx));
                    },
                    None,
                );
            }
            Modal::NewBranch => {
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                let base_name = self.status.branch.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Create branch".into(),
                        description: Some(
                            format!(
                                "Creates a new local branch off '{base_name}' and switches to it."
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create & switch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.new_branch_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| this.do_create_branch(cx));
                    },
                    None,
                );
            }
            Modal::AuthError {
                raw_error,
                host,
                remote_url,
                auth_used,
            } => {
                let h_login = host.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                let open_acc = secondary_btn("ae_accs", "Open Accounts", &p)
                    .h(px(30.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.modal = Some(Modal::Accounts);
                        cx.notify();
                    }))
                    .into_any_element();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: "Authentication required".into(),
                        description: Some(raw_error.into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Sign in & retry".into()),
                        primary_enabled: true,
                        extra_footer_left: Some(open_acc),
                    },
                    vec![
                        div()
                            .p(px(10.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .text_size(px(FONT_XS))
                            .child(
                                div()
                                    .text_color(rgb(p.text_sec))
                                    .child(format!("Host: {host}")),
                            )
                            .child(
                                div()
                                    .text_color(rgb(p.text_sec))
                                    .child(format!("Remote: {remote_url}")),
                            )
                            .child(
                                div()
                                    .text_color(rgb(p.mod_fg))
                                    .child(format!("Auth used: {auth_used}")),
                            )
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let h = h_login.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_gcm_browser_login(h, true, true);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmDiscard(entry) => {
                let is_untracked = entry.status == FileStatusKind::Untracked;
                let msg = if is_untracked {
                    "Permanently delete this untracked file? A recoverable snapshot is saved first."
                } else {
                    "Discard all unstaged changes in this file? A recoverable snapshot is saved first."
                };
                let e_ok = entry.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: if is_untracked {
                            "Delete untracked file?".into()
                        } else {
                            "Discard changes?".into()
                        },
                        description: Some(msg.into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep changes".into(),
                        primary_label: Some(if is_untracked {
                            "Delete file".into()
                        } else {
                            "Discard changes".into()
                        }),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&[entry.path], &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let e = e_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_discard_confirmed(e);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmDiscardBulk { entries } => {
                let count = entries.len();
                let item_labels: Vec<String> = entries
                    .iter()
                    .map(|e| format!("{}  {}", e.status.code(), e.path))
                    .collect();
                let e_ok = entries;
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Discard {count} selected files?").into(),
                        description: Some("Tracked files are restored to HEAD and untracked files are deleted. Recoverable snapshots are saved before discarding.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep changes".into(),
                        primary_label: Some(format!("Discard {count} files").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&item_labels, &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let e = e_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_bulk_discard_confirmed(e);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmForcePush => {
                let protected = self.config.is_protected_branch(&self.status.branch);
                let msg = if protected {
                    format!(
                        "WARNING: '{}' is a protected branch! Force pushing (--force-with-lease) rewrites remote history.",
                        self.status.branch
                    )
                } else {
                    format!(
                        "Force push '{}' using --force-with-lease? Remote commits that you do not have locally are protected.",
                        self.status.branch
                    )
                };
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: "Force push branch?".into(),
                        description: Some(msg.into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Force push".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_push(true);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::DeleteBranchOptions {
                name,
                local_exists,
                remote_exists,
                is_current,
                is_default,
                is_protected,
                unmerged_commits,
                del_local,
                del_remote,
            } => {
                let n_ok = name.clone();
                let n_local = name.clone();
                let n_rem = name.clone();
                let local_allowed = local_exists && !is_current && !is_default;
                let remote_allowed = remote_exists && !is_default && !is_protected;
                let eff_local = del_local && local_allowed;
                let eff_remote = del_remote && remote_allowed;
                let action_lbl = match (eff_local, eff_remote) {
                    (true, true) => "Delete both",
                    (true, false) => "Delete local",
                    (false, true) => "Delete remote",
                    (false, false) => "Delete",
                };
                let can_submit = eff_local || eff_remote;
                let force_local = unmerged_commits > 0;
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let mut body: Vec<gpui::AnyElement> = Vec::new();
                if eff_local && unmerged_commits > 0 {
                    let cw = if unmerged_commits == 1 {
                        "commit"
                    } else {
                        "commits"
                    };
                    body.push(
                        div().px(px(10.0)).py(px(7.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                            .text_size(px(FONT_XS)).text_color(rgb(p.mod_fg))
                            .child(format!("Warning: {unmerged_commits} local {cw} not found on any other branch. Deleting will force-remove the pointer (Undo available in toast)."))
                            .into_any_element(),
                    );
                }
                body.push(
                    div()
                        .id("dbo_local_row")
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(R_MD))
                        .bg(rgb(if eff_local { p.bg_elevated } else { p.bg_panel }))
                        .border_1()
                        .border_color(rgb(if eff_local { p.accent } else { p.border_subtle }))
                        .when(local_allowed, |d| d.cursor_default())
                        .when(!local_allowed, |d| d.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if local_allowed {
                                if let Some(Modal::DeleteBranchOptions { del_local: dl, .. }) =
                                    this.modal.as_mut()
                                {
                                    *dl = !*dl;
                                }
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(15.0))
                                        .h(px(15.0))
                                        .rounded(px(3.0))
                                        .bg(rgb(if eff_local { p.accent } else { p.bg_input }))
                                        .border_1()
                                        .border_color(rgb(if eff_local {
                                            p.accent
                                        } else {
                                            p.border
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(eff_local, |d| {
                                            d.child(icon("icons/check.svg", 10.0, p.text_on_accent))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(FONT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_pri))
                                        .child(format!("Delete local branch ({n_local})")),
                                ),
                        )
                        .when(!local_allowed, |d| {
                            let why = if is_default {
                                "default branch"
                            } else if is_current {
                                "currently checked out"
                            } else {
                                "not found locally"
                            };
                            d.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.text_muted))
                                    .child(why),
                            )
                        })
                        .into_any_element(),
                );
                body.push(
                    div()
                        .id("dbo_remote_row")
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(R_MD))
                        .bg(rgb(if eff_remote {
                            p.bg_elevated
                        } else {
                            p.bg_panel
                        }))
                        .border_1()
                        .border_color(rgb(if eff_remote {
                            p.accent
                        } else {
                            p.border_subtle
                        }))
                        .when(remote_allowed, |d| d.cursor_default())
                        .when(!remote_allowed, |d| d.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if remote_allowed {
                                if let Some(Modal::DeleteBranchOptions { del_remote: dr, .. }) =
                                    this.modal.as_mut()
                                {
                                    *dr = !*dr;
                                }
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(15.0))
                                        .h(px(15.0))
                                        .rounded(px(3.0))
                                        .bg(rgb(if eff_remote { p.accent } else { p.bg_input }))
                                        .border_1()
                                        .border_color(rgb(if eff_remote {
                                            p.accent
                                        } else {
                                            p.border
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(eff_remote, |d| {
                                            d.child(icon("icons/check.svg", 10.0, p.text_on_accent))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(FONT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_pri))
                                        .child(format!("Delete remote branch (origin/{n_rem})")),
                                ),
                        )
                        .when(!remote_allowed, |d| {
                            let why = if is_default {
                                "default branch"
                            } else if is_protected {
                                "protected branch"
                            } else {
                                "no remote branch"
                            };
                            d.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.text_muted))
                                    .child(why),
                            )
                        })
                        .into_any_element(),
                );
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: format!("Delete branch '{name}'?").into(),
                        description: Some("Choose where to delete this branch. Deleted local branches can be restored from the toast.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep branch".into(),
                        primary_label: Some(action_lbl.into()),
                        primary_enabled: can_submit,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_delete_branch_with_options(n_ok.clone(), eff_local, eff_remote, force_local); cx.notify(); }); },
                    None,
                );
            }
            Modal::RenameBranch { current } => {
                let cur_ok = current.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Rename branch".into(),
                        description: Some(format!("Enter a new name for '{current}'.").into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Rename branch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.rename_branch_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let cur = cur_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| this.do_rename_branch(cur, cx));
                    },
                    None,
                );
            }
            Modal::MergeBranch { no_ff, squash } => {
                let targets: Vec<BranchInfo> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_current)
                    .cloned()
                    .collect();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let body = vec![
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("mrg_noff")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(R_SM))
                                .bg(rgb(if no_ff { p.accent_bg } else { p.bg_elevated }))
                                .border_1()
                                .border_color(rgb(if no_ff { p.accent } else { p.border_subtle }))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(if no_ff { p.accent } else { p.text_sec }))
                                .cursor_default()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = Some(Modal::MergeBranch {
                                        no_ff: !no_ff,
                                        squash: false,
                                    });
                                    cx.notify();
                                }))
                                .child("Create merge commit (--no-ff)"),
                        )
                        .child(
                            div()
                                .id("mrg_sq")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(R_SM))
                                .bg(rgb(if squash { p.accent_bg } else { p.bg_elevated }))
                                .border_1()
                                .border_color(rgb(if squash { p.accent } else { p.border_subtle }))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(if squash { p.accent } else { p.text_sec }))
                                .cursor_default()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = Some(Modal::MergeBranch {
                                        no_ff: false,
                                        squash: !squash,
                                    });
                                    cx.notify();
                                }))
                                .child("Squash commits (--squash)"),
                        )
                        .into_any_element(),
                    div()
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_canvas))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(if targets.is_empty() {
                            render_diff_empty_state(
                                "icons/branch.svg",
                                "No other branches to merge",
                                "",
                                p.text_muted,
                                &p,
                            )
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .children(targets.into_iter().enumerate().map(|(ix, b)| {
                                    let bn = b.name.clone();
                                    div()
                                        .id(("mrgr", ix))
                                        .h(px(34.0))
                                        .px(px(12.0))
                                        .border_b_1()
                                        .border_color(rgb(p.border_subtle))
                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.do_merge_branch(bn.clone(), no_ff, squash);
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(icon(
                                                    "icons/branch.svg",
                                                    12.0,
                                                    if b.is_remote {
                                                        p.accent
                                                    } else {
                                                        p.text_muted
                                                    },
                                                ))
                                                .child(
                                                    div()
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(p.text_pri))
                                                        .child(b.name.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(self.render_preflight_badge(&b.name, &p))
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(rgb(p.accent))
                                                        .child("Merge"),
                                                ),
                                        )
                                }))
                                .into_any_element()
                        })
                        .into_any_element(),
                ];
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: format!("Merge into '{}'", self.status.branch).into(),
                        description: Some(
                            "Select a branch to merge into your current branch.".into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::RebaseBranch => {
                let targets: Vec<BranchInfo> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_current)
                    .cloned()
                    .collect();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let list_el = div()
                    .rounded(px(R_MD))
                    .bg(rgb(p.bg_canvas))
                    .border_1()
                    .border_color(rgb(p.border_subtle))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(if targets.is_empty() {
                        render_diff_empty_state(
                            "icons/branch.svg",
                            "No other branches to rebase onto",
                            "",
                            p.text_muted,
                            &p,
                        )
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .children(targets.into_iter().enumerate().map(|(ix, b)| {
                                let bn = b.name.clone();
                                div()
                                    .id(("rbsr", ix))
                                    .h(px(34.0))
                                    .px(px(12.0))
                                    .border_b_1()
                                    .border_color(rgb(p.border_subtle))
                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.do_rebase_branch(bn.clone());
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(icon(
                                                "icons/branch.svg",
                                                12.0,
                                                if b.is_remote { p.accent } else { p.text_muted },
                                            ))
                                            .child(
                                                div()
                                                    .text_size(px(FONT_XS))
                                                    .text_color(rgb(p.text_pri))
                                                    .child(b.name.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(self.render_preflight_badge(&b.name, &p))
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .text_color(rgb(p.accent))
                                                    .child("Rebase"),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    })
                    .into_any_element();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.mod_fg,
                        title: format!("Rebase '{}' onto…", self.status.branch).into(),
                        description: Some("Rewrites commits on the current branch onto the chosen target. Conflicts can be resolved inline in Changes.".into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: None,
                    },
                    vec![list_el],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::ConfirmRemoveAccount { id, label } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let id_ok = id.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: format!("Remove account '{label}'?").into(),
                        description: Some(
                            "Its stored credential will be deleted from this machine.".into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Remove account".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_remove_account(&id_ok);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmUndoCommit => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/undo.svg",
                        icon_color: p.mod_fg,
                        title: "Undo last commit?".into(),
                        description: Some(
                            "Soft-reset HEAD~1. All changes remain safely staged.".into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Undo commit".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_undo_last_commit();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmSwitchDirty { target_branch } => {
                let b_stash = target_branch.clone();
                let b_bring = target_branch.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/branch.svg",
                        icon_color: p.mod_fg,
                        title: "Uncommitted changes".into(),
                        description: Some(
                            format!(
                                "You have {} uncommitted change(s) on '{}'.",
                                self.status.total_changes(),
                                self.status.branch
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Stash & switch to '{target_branch}'").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        secondary_btn(
                            "sw_bring",
                            format!("Bring my changes to '{target_branch}'"),
                            &p,
                        )
                        .w_full()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            if let Some(repo) = this.repo_path.clone() {
                                let target = b_bring.clone();
                                this.run_write_action(
                                    WriteAction::CheckoutBranch,
                                    "Switching…",
                                    move || {
                                        git_ops::checkout_branch(&repo, &target)
                                            .map(|_| format!("Switched to '{target}'"))
                                    },
                                    false,
                                );
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            if let Some(repo) = this.repo_path.clone() {
                                let target = b_stash.clone();
                                this.run_write_action(
                                    WriteAction::CheckoutBranch,
                                    "Stashing & switching…",
                                    move || {
                                        git_ops::stash_all_and_switch(&repo, &target)
                                            .map(|_| format!("Stashed & switched to '{target}'"))
                                    },
                                    false,
                                );
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::CreateTag { target_short, .. } => {
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/tag.svg",
                        icon_color: p.mod_fg,
                        title: "Create tag".into(),
                        description: Some(
                            format!("Creates a lightweight tag at commit {target_short}.").into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create tag".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.tag_name_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| this.do_create_tag(cx));
                    },
                    None,
                );
            }
            Modal::CreateBranchAt { target_short, .. } => {
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Create branch at commit".into(),
                        description: Some(format!("Creates a new branch starting from {target_short} and switches to it.").into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create & switch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.branch_at_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| this.do_create_branch_at(cx)); },
                    None,
                );
            }
            Modal::ConfirmCheckoutCommit {
                hash,
                short_hash,
                subject,
            } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let h = hash.clone();
                let s = short_hash.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/commit.svg",
                        icon_color: p.mod_fg,
                        title: format!("Checkout commit {short_hash}?").into(),
                        description: Some(
                            format!(
                                "Checking out {short_hash} will detach HEAD from '{}'.",
                                self.status.branch
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Checkout commit".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(
                        &[format!("{short_hash}  ·  {subject}")],
                        &p,
                    )],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_checkout_commit(h.clone(), s.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmCherryPick {
                hash,
                short_hash,
                subject,
            } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let h = hash.clone();
                let s = short_hash.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/cherry.svg",
                        icon_color: p.accent,
                        title: format!("Cherry-pick commit {short_hash}?").into(),
                        description: Some(
                            format!("Apply commit {short_hash} onto '{}'.", self.status.branch)
                                .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Cherry-pick commit".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(
                        &[format!("{short_hash}  ·  {subject}")],
                        &p,
                    )],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_cherry_pick(h.clone(), s.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmRevert {
                hash,
                short_hash,
                subject,
            } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let h = hash.clone();
                let s = short_hash.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/rotate-ccw.svg",
                        icon_color: p.mod_fg,
                        title: format!("Revert commit {short_hash}?").into(),
                        description: Some(
                            format!(
                                "Create a new commit that reverses {short_hash} on '{}'.",
                                self.status.branch
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Revert commit".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(
                        &[format!("{short_hash}  ·  {subject}")],
                        &p,
                    )],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_revert_commit(h.clone(), s.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmReset {
                hash,
                short_hash,
                subject,
                hard,
            } => {
                let h = hash.clone();
                let s = short_hash.clone();
                let msg = if hard {
                    format!(
                        "Hard reset moves '{}' back to {short_hash} and permanently discards all uncommitted changes listed below.",
                        self.status.branch
                    )
                } else {
                    format!(
                        "Soft reset moves '{}' back to {short_hash}. Commits after {short_hash} are undone and changes stay staged.",
                        self.status.branch
                    )
                };
                let dirty_items: Vec<String> = self
                    .all_rows
                    .iter()
                    .map(|fe| {
                        if fe.staged {
                            format!("{}  {} (staged)", fe.status.code(), fe.path)
                        } else {
                            format!("{}  {}", fe.status.code(), fe.path)
                        }
                    })
                    .collect();
                let mut body = vec![
                    div()
                        .p(px(8.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_panel))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .font_family("Cascadia Mono")
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_pri))
                        .child(format!("{short_hash}  ·  {subject}"))
                        .into_any_element(),
                ];
                if hard {
                    if dirty_items.is_empty() {
                        body.push(
                            div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted))
                                .child("Working tree is clean — only commits after this point will be dropped.")
                                .into_any_element(),
                        );
                    } else {
                        body.push(dialog_affected_items_box(&dirty_items, &p));
                    }
                }
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: if hard {
                            DialogSize::Medium
                        } else {
                            DialogSize::Small
                        },
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: if hard { p.del_fg } else { p.mod_fg },
                        title: if hard {
                            "Hard reset branch?".into()
                        } else {
                            "Soft reset branch?".into()
                        },
                        description: Some(msg.into()),
                        primary_tone: if hard {
                            DialogTone::Destructive
                        } else {
                            DialogTone::Primary
                        },
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep current changes".into(),
                        primary_label: Some(if hard {
                            "Reset hard".into()
                        } else {
                            "Reset soft".into()
                        }),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let hh = h.clone();
                        let ss = s.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.do_reset_to_commit(hh, ss, hard);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Blame {
                path,
                lines,
                loading,
                error,
            } => {
                let lang = Lang::from_path(&path);
                let line_count = lines.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_w(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/code.svg",
                        icon_color: p.accent,
                        title: format!("Blame: {path}").into(),
                        description: None,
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
                    920.0,
                    vec![
                        div()
                            .h(px(460.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Loading blame…",
                                    "Running git blame --line-porcelain",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Could not load blame",
                                    err,
                                    p.del_fg,
                                    &p,
                                )
                            } else if line_count == 0 {
                                render_diff_empty_state(
                                    "icons/code.svg",
                                    "No blame lines",
                                    "File may be empty or untracked.",
                                    p.text_muted,
                                    &p,
                                )
                            } else {
                                let lines_owned = lines.clone();
                                uniform_list(
                                    "blame_list",
                                    line_count,
                                    cx.processor(
                                        move |this, range: std::ops::Range<usize>, _, cx| {
                                            let p = this.palette;
                                            range
                                                .map(|ix| {
                                                    let bl = &lines_owned[ix];
                                                    let h_jump = bl.hash.clone();
                                                    let short_h = bl.short_hash.clone();
                                                    let spans = tokenize_line(&bl.content, lang);
                                                    let mut code_div = div()
                                                        .flex()
                                                        .items_center()
                                                        .whitespace_nowrap()
                                                        .font_family("Cascadia Mono");
                                                    for sp in spans {
                                                        let col = match sp.kind {
                                                            TokenKind::Keyword => p.syn_kw,
                                                            TokenKind::StringLit => p.syn_str,
                                                            TokenKind::Comment => p.syn_cmt,
                                                            TokenKind::Number => p.syn_num,
                                                            TokenKind::TypeName => p.syn_type,
                                                            TokenKind::Plain => p.text_pri,
                                                        };
                                                        code_div = code_div.child(
                                                            div().text_color(rgb(col)).child(
                                                                bl.content[sp.start..sp.end]
                                                                    .to_string(),
                                                            ),
                                                        );
                                                    }
                                                    div()
                                                        .id(("blrow", ix))
                                                        .h(px(20.0))
                                                        .w_full()
                                                        .px(px(8.0))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .text_size(px(FONT_XS))
                                                        .overflow_hidden()
                                                        .child(
                                                            div()
                                                                .id(("blh", ix))
                                                                .w(px(56.0))
                                                                .flex_shrink_0()
                                                                .font_family("Cascadia Mono")
                                                                .text_color(rgb(p.accent))
                                                                .cursor_default()
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.jump_to_commit(
                                                                            &h_jump, cx,
                                                                        );
                                                                    },
                                                                ))
                                                                .child(short_h),
                                                        )
                                                        .child(
                                                            div()
                                                                .w(px(110.0))
                                                                .flex_shrink_0()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .text_color(rgb(p.text_sec))
                                                                .child(bl.author.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .w(px(52.0))
                                                                .flex_shrink_0()
                                                                .text_color(rgb(p.text_muted))
                                                                .child(bl.date.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .w(px(36.0))
                                                                .flex_shrink_0()
                                                                .flex()
                                                                .justify_end()
                                                                .font_family("Cascadia Mono")
                                                                .text_color(rgb(p.text_muted))
                                                                .child(format!("{}", bl.line_no)),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .child(code_div),
                                                        )
                                                })
                                                .collect()
                                        },
                                    ),
                                )
                                .track_scroll(&self.blame_scroll)
                                .size_full()
                                .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::FileHistory {
                path,
                commits,
                loading,
                error,
            } => {
                let c_count = commits.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/history.svg",
                        icon_color: p.accent,
                        title: format!("File history: {path}").into(),
                        description: None,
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
                    vec![
                        div()
                            .h(px(400.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Loading file history…",
                                    "Reading commits touching this file",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Could not load file history",
                                    err,
                                    p.del_fg,
                                    &p,
                                )
                            } else if c_count == 0 {
                                render_diff_empty_state(
                                    "icons/history.svg",
                                    "No commits found",
                                    "This file has no recorded commit history.",
                                    p.text_muted,
                                    &p,
                                )
                            } else {
                                let commits_owned = commits.clone();
                                uniform_list(
                                    "file_history_list",
                                    c_count,
                                    cx.processor(
                                        move |this, range: std::ops::Range<usize>, _, cx| {
                                            let p = this.palette;
                                            range
                                                .map(|ix| {
                                                    let c = &commits_owned[ix];
                                                    let h_jump = c.hash.clone();
                                                    let (av_init, av_bg) =
                                                        avatar_colors(&c.author, &p);
                                                    div()
                                                        .id(("fhrow", ix))
                                                        .h(px(44.0))
                                                        .w_full()
                                                        .px(px(12.0))
                                                        .border_b_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex()
                                                        .flex_col()
                                                        .justify_center()
                                                        .gap(px(2.0))
                                                        .cursor_default()
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.jump_to_commit(&h_jump, cx);
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_size(px(FONT_SM))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rgb(p.text_pri))
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .child(c.subject.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(6.0))
                                                                .text_size(px(FONT_XS))
                                                                .child(
                                                                    div()
                                                                        .w(px(14.0))
                                                                        .h(px(14.0))
                                                                        .rounded(px(999.0))
                                                                        .bg(rgb(av_bg))
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .text_size(px(8.0))
                                                                        .font_weight(
                                                                            FontWeight::BOLD,
                                                                        )
                                                                        .text_color(rgb(
                                                                            p.text_on_accent
                                                                        ))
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
                                                                        .child(c.author.clone()),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .w(px(56.0))
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .justify_end()
                                                                        .text_color(rgb(
                                                                            p.text_muted
                                                                        ))
                                                                        .child(
                                                                            c.relative_time.clone(),
                                                                        ),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .w(px(56.0))
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .justify_end()
                                                                        .font_family(
                                                                            "Cascadia Mono",
                                                                        )
                                                                        .text_color(rgb(p.accent))
                                                                        .child(
                                                                            c.short_hash.clone(),
                                                                        ),
                                                                ),
                                                        )
                                                })
                                                .collect()
                                        },
                                    ),
                                )
                                .track_scroll(&self.file_history_scroll)
                                .size_full()
                                .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::ConfirmStashDrop { reference, message } => {
                let r_ok = reference.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: "Drop stash?".into(),
                        description: Some(
                            format!("Permanently drop {reference}? This cannot be undone.").into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep stash".into(),
                        primary_label: Some("Drop stash".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&[message], &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let r = r_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_stash_drop(r);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmStashClearAll => {
                let n = self.stashes.len();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: "Clear all stashes?".into(),
                        description: Some(format!("Permanently delete all {n} saved stash entries? This cannot be undone.").into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep stashes".into(),
                        primary_label: Some("Clear all stashes".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_stash_clear();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::StashRename { reference } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/archive.svg",
                        icon_color: p.accent,
                        title: format!("Rename {reference}").into(),
                        description: Some(
                            "Updates the stash message without changing any files.".into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Rename stash".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.stash_rename_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| this.do_stash_rename(cx));
                    },
                    None,
                );
            }
            Modal::StashBranch { reference, message } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: format!("Create branch from {reference}").into(),
                        description: Some(format!("Creates a new branch at the commit where '{message}' was saved and applies it.").into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create branch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![self.stash_branch_input.clone().into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| this.do_stash_branch(cx)); },
                    None,
                );
            }
            Modal::Tags {
                tags,
                loading,
                error,
            } => {
                let q = self.tags_filter_input.read(cx).value();
                let filtered: Vec<TagInfo> = {
                    let names: Vec<String> = tags
                        .iter()
                        .map(|t| format!("{} {} {}", t.name, t.short_oid, t.message))
                        .collect();
                    oxide_core::service::filter_type_to_find(&names, &q)
                        .into_iter()
                        .filter_map(|i| tags.get(i).cloned())
                        .collect()
                };
                let count = filtered.len();
                let has_remote = !self.remotes.is_empty();
                let sel_tag_cnt = self.selected_tag_names.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let sel_toolbar = if sel_tag_cnt > 0 {
                    let joined = self
                        .selected_tag_names
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n");
                    let del_list: Vec<String> = self.selected_tag_names.iter().cloned().collect();
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(pill_badge(
                                format!("{sel_tag_cnt} sel"),
                                p.accent,
                                p.accent_bg,
                            ))
                            .child(
                                secondary_btn("tg_sel_copy", "Copy", &p)
                                    .h(px(22.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            joined.clone(),
                                        ));
                                        this.set_toast(
                                            format!("Copied {sel_tag_cnt} tag name(s)"),
                                            false,
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                danger_btn("tg_sel_del", "Delete selected", &p)
                                    .h(px(22.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !del_list.is_empty() {
                                            let n = del_list.len();
                                            this.modal = Some(Modal::ConfirmBulkAction {
                                            title: format!(
                                                "Delete {n} selected tag{}?",
                                                if n == 1 { "" } else { "s" }
                                            ),
                                            description:
                                                "Selected local tags will be deleted immediately."
                                                    .to_string(),
                                            confirm_label: format!(
                                                "Delete {n} tag{}",
                                                if n == 1 { "" } else { "s" }
                                            ),
                                            action: BulkConfirmAction::DeleteTags {
                                                tags: del_list.clone(),
                                            },
                                        });
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                secondary_btn("tg_sel_clr", "Clear", &p)
                                    .h(px(22.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.selected_tag_names.clear();
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                    )
                } else {
                    None
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/tag.svg",
                        icon_color: p.mod_fg,
                        title: format!("Tags ({count})").into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: (has_remote && count > 0).then(|| "Push all tags".into()),
                        primary_enabled: has_remote && count > 0,
                        extra_footer_left: sel_toolbar,
                    },
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(
                                div().flex().flex_col().gap(px(6.0))
                                    .child(div().flex().gap(px(8.0))
                                        .child(div().flex_1().child(self.new_tag_head_input.clone()))
                                        .child(primary_btn("tg_create_head", "Create at HEAD", !self.busy, &p).on_click(cx.listener(|this, _, _, cx| this.do_create_tag_at_head(cx))))
                                        .child(div().w(px(200.0)).child(self.tags_filter_input.clone())))
                                    .child(self.new_tag_msg_input.clone()),
                            )
                            .child(
                                div().h(px(360.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).overflow_hidden().child(
                            if loading {
                                render_diff_empty_state("icons/clock.svg", "Loading tags…", "", p.accent, &p)
                            } else if let Some(err) = error {
                                render_diff_empty_state("icons/alert.svg", "Failed to load tags", err, p.del_fg, &p)
                            } else if count == 0 {
                                render_diff_empty_state("icons/tag.svg", "No tags found", "Create a lightweight tag above or right-click any commit in History.", p.text_muted, &p)
                            } else {
                                uniform_list(
                                    "tags_modal_list",
                                    count,
                                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        let has_rem = !this.remotes.is_empty();
                                        range.map(|ix| {
                                            let t = &filtered[ix];
                                            let oid_jump = t.oid.clone();
                                            let oid_zip = t.oid.clone();
                                            let name_push = t.name.clone();
                                            let name_del = t.name.clone();
                                            let name_chk = t.name.clone();
                                            let tag_checked = this.selected_tag_names.contains(&t.name);
                                            div().id(("tgrow", ix)).h(px(48.0)).w_full().px(px(12.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                .bg(rgb(if tag_checked { p.bg_selected } else { p.bg_canvas }))
                                                .hover(|s| s.bg(rgb(p.bg_hover))).flex().items_center().justify_between().gap(px(10.0))
                                                .child(
                                                    div().id(("tgchk", ix)).w(px(13.0)).h(px(13.0)).rounded(px(3.0)).flex_shrink_0().cursor_default()
                                                        .bg(rgb(if tag_checked { p.accent } else { p.bg_input }))
                                                        .border_1().border_color(rgb(if tag_checked { p.accent } else { p.border }))
                                                        .flex().items_center().justify_center()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if !this.selected_tag_names.remove(&name_chk) {
                                                                this.selected_tag_names.insert(name_chk.clone());
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .when(tag_checked, |d| d.child(icon("icons/check.svg", 8.0, p.text_on_accent))),
                                                )
                                                .child(
                                                    div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                                                        .child(div().flex().items_center().gap(px(6.0))
                                                            .child(pill_badge(t.name.clone(), p.mod_fg, p.mod_bg))
                                                            .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(if t.is_annotated { "annotated" } else { "lightweight" }))
                                                            .child(div().id(("tgj", ix)).font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.accent)).cursor_default()
                                                                .on_click(cx.listener(move |this, _, _, cx| this.jump_to_commit(&oid_jump, cx)))
                                                                .child(t.short_oid.clone()))
                                                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(t.date.clone())))
                                                        .when(!t.message.is_empty(), |d| d.child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(t.message.clone()))),
                                                )
                                                .child(div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                                    .child(secondary_btn(("tgz", ix), "Zip", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| { this.do_export_commit_zip(oid_zip.clone()); cx.notify(); })))
                                                    .when(has_rem, |d| d.child(secondary_btn(("tgp", ix), "Push", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| { this.do_push_tag(Some(name_push.clone())); cx.notify(); }))))
                                                    .child(danger_btn(("tgd", ix), "Delete", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| { this.modal = Some(Modal::ConfirmDeleteTag { name: name_del.clone() }); cx.notify(); }))))
                                        }).collect()
                                    }),
                                )
                                .track_scroll(&self.tags_scroll)
                                .size_full()
                                .into_any_element()
                            },
                        )).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_push_tag(None); cx.notify(); }); },
                    None,
                );
            }
            Modal::ConfirmDeleteTag { name } => {
                let n_ok = name.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/tag.svg",
                        icon_color: p.del_fg,
                        title: format!("Delete tag '{name}'?").into(),
                        description: Some("Remote tags are not affected.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep tag".into(),
                        primary_label: Some("Delete tag".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.open_tags_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.open_tags_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let n = n_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_delete_tag(n);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Worktrees {
                list,
                loading,
                error,
            } => {
                let count = list.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/folder.svg",
                        icon_color: p.accent,
                        title: format!("Worktrees ({count})").into(),
                        description: None,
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
                    vec![
                        div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(8.0))
                            .child(div().flex().gap(px(8.0))
                                .child(div().flex_1().child(self.wt_path_input.clone()))
                                .child(secondary_btn("wt_browse", "Browse…", &p).on_click(cx.listener(|this, _, _, cx| this.pick_folder_for("worktree", cx)))))
                            .child(div().flex().items_center().gap(px(8.0))
                                .child(div().flex_1().child(self.wt_branch_input.clone()))
                                .child(
                                    div().id("wt_new_br").h(px(28.0)).px(px(8.0)).rounded(px(R_MD))
                                        .bg(rgb(if self.wt_new_branch { p.accent_bg } else { p.bg_elevated }))
                                        .border_1().border_color(rgb(if self.wt_new_branch { p.accent } else { p.border }))
                                        .flex().items_center().text_size(px(FONT_XS)).text_color(rgb(if self.wt_new_branch { p.accent } else { p.text_sec }))
                                        .cursor_default().on_click(cx.listener(|this, _, _, cx| { this.wt_new_branch = !this.wt_new_branch; cx.notify(); }))
                                        .child("New branch (-b)"),
                                )
                                .child(primary_btn("wt_add", "Add worktree", !self.busy, &p).on_click(cx.listener(|this, _, _, cx| this.do_add_worktree(cx)))))
                            .into_any_element(),
                        div().id("wt_list_scroll").max_h(px(280.0)).overflow_y_scroll().flex().flex_col().gap(px(6.0)).child(
                            if loading {
                                render_diff_empty_state("icons/clock.svg", "Loading worktrees…", "", p.accent, &p)
                            } else if let Some(err) = error {
                                render_diff_empty_state("icons/alert.svg", "Failed to load worktrees", err, p.del_fg, &p)
                            } else {
                                div().flex().flex_col().gap(px(6.0)).children(list.into_iter().enumerate().map(|(wi, wt)| {
                                    let p_open = PathBuf::from(&wt.path);
                                    let p_exp = PathBuf::from(&wt.path);
                                    let p_rm = wt.path.clone();
                                    let b_rm = wt.branch.clone();
                                    div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                                        .flex().items_center().justify_between().gap(px(10.0))
                                        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(3.0))
                                            .child(div().flex().items_center().gap(px(6.0))
                                                .when(wt.is_main, |d| d.child(pill_badge("MAIN", p.add_fg, p.add_bg)))
                                                .child(pill_badge(wt.branch.clone(), p.accent, p.accent_bg))
                                                .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(wt.head)))
                                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(wt.path.clone())))
                                        .child(div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                            .child(secondary_btn(("wto", wi), "Open", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| { this.modal = None; this.open_repo(p_open.clone(), cx); })))
                                            .child({
                                                let p_tab = PathBuf::from(&wt.path);
                                                secondary_btn(("wtt", wi), "Tab", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                    let s = p_tab.to_string_lossy().into_owned();
                                                    let norm = s.replace('\\', "/").to_lowercase();
                                                    if !this.config.open_repo_tabs.iter().any(|t| t.replace('\\', "/").to_lowercase() == norm) {
                                                        this.config.open_repo_tabs.push(s);
                                                    }
                                                    promote_active_repo_tab(&mut this.config.open_repo_tabs, &norm, 3);
                                                    this.config.save();
                                                    this.modal = None;
                                                    this.open_repo(p_tab.clone(), cx);
                                                }))
                                            })
                                            .child(secondary_btn(("wte", wi), "Explorer", &p).h(px(24.0)).on_click(cx.listener(move |_, _, _, _| git_ops::open_in_explorer(&p_exp))))
                                            .when(!wt.is_main, |d| d.child(danger_btn(("wtr", wi), "Remove", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                this.modal = Some(Modal::ConfirmRemoveWorktree { path: p_rm.clone(), branch: b_rm.clone() });
                                                cx.notify();
                                            })))))
                                })).into_any_element()
                            },
                        ).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::ConfirmRemoveWorktree { path, branch } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let p_ok = path.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: format!("Remove worktree '{branch}'?").into(),
                        description: Some(
                            "This unlinks the worktree directory from the repository.".into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Remove worktree".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&[path], &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.open_worktrees_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.open_worktrees_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_remove_worktree(p_ok.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Reflog {
                entries,
                loading,
                error,
            } => {
                let count = entries.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/history.svg",
                        icon_color: p.accent,
                        title: format!("Reflog recovery ({count})").into(),
                        description: Some("Recover resets, detached commits, or deleted branches.".into()),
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
                    vec![
                        div().h(px(420.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).overflow_hidden().child(
                            if loading {
                                render_diff_empty_state("icons/clock.svg", "Loading reflog…", "", p.accent, &p)
                            } else if let Some(err) = error {
                                render_diff_empty_state("icons/alert.svg", "Failed to load reflog", err, p.del_fg, &p)
                            } else if count == 0 {
                                render_diff_empty_state("icons/history.svg", "No reflog entries", "", p.text_muted, &p)
                            } else {
                                uniform_list(
                                    "reflog_modal_list",
                                    count,
                                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        range.map(|ix| {
                                            let r = &entries[ix];
                                            let h_jump = r.hash.clone();
                                            let h_br = r.hash.clone();
                                            let s_br = r.short_hash.clone();
                                            let h_co = r.hash.clone();
                                            let s_co = r.short_hash.clone();
                                            let m_co = r.subject.clone();
                                            let h_rh = r.hash.clone();
                                            let s_rh = r.short_hash.clone();
                                            let m_rh = r.subject.clone();
                                            div().id(("rlrow", ix)).h(px(42.0)).w_full().px(px(12.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover))).flex().items_center().justify_between().gap(px(10.0))
                                                .child(div().flex_1().min_w_0().flex().items_center().gap(px(8.0))
                                                    .child(pill_badge(r.selector.clone(), p.text_sec, p.bg_elevated))
                                                    .child(div().id(("rlj", ix)).font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.accent)).cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| this.jump_to_commit(&h_jump, cx)))
                                                        .child(r.short_hash.clone()))
                                                    .child(div().flex_1().min_w_0().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(r.subject.clone()))
                                                    .child(div().flex_shrink_0().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child(r.date.clone())))
                                                .child(div().flex().items_center().gap(px(5.0)).flex_shrink_0()
                                                    .child(secondary_btn(("rlb", ix), "Branch…", &p).h(px(22.0)).on_click(cx.listener(move |this, _, window, cx| {
                                                        this.branch_at_input.update(cx, |i, cx| i.clear(cx));
                                                        this.modal = Some(Modal::CreateBranchAt { target_hash: h_br.clone(), target_short: s_br.clone() });
                                                        let fh = this.branch_at_input.read(cx).focus_handle.clone();
                                                        fh.focus(window, cx);
                                                        cx.notify();
                                                    })))
                                                    .child(secondary_btn(("rlc", ix), "Checkout…", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = Some(Modal::ConfirmCheckoutCommit { hash: h_co.clone(), short_hash: s_co.clone(), subject: m_co.clone() });
                                                        cx.notify();
                                                    })))
                                                    .child(danger_btn(("rlr", ix), "Reset…", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = Some(Modal::ConfirmReset { hash: h_rh.clone(), short_hash: s_rh.clone(), subject: m_rh.clone(), hard: true });
                                                        cx.notify();
                                                    }))))
                                        }).collect()
                                    }),
                                )
                                .track_scroll(&self.reflog_scroll)
                                .size_full()
                                .into_any_element()
                            },
                        ).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::ConfirmAbortOp(op) => {
                let op_label = op.label();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Abort {op_label}?").into(),
                        description: Some("Stops the active Git operation and discards any conflict resolution progress.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep resolving".into(),
                        primary_label: Some(format!("Abort {op_label}").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_abort_op(op);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmAcceptAllConflicts { path, mode, count } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let p_ok = path.clone();
                let side_lbl = if mode == "ours" { "yours" } else { "incoming" };
                let conflict_word = if count == 1 { "conflict" } else { "conflicts" };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.mod_fg,
                        title: format!("Accept all {side_lbl}?").into(),
                        description: Some(format!("Overwrite all {count} {conflict_word} in '{path}' with {side_lbl} and stage it.").into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Accept all {side_lbl}").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; this.do_resolve_conflict_file(p_ok.clone(), mode); cx.notify(); }); },
                    None,
                );
            }
            Modal::ConfirmContinueOp { op, files } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let op_lower = op.label().to_ascii_lowercase();
                let body = if files.is_empty() {
                    Vec::new()
                } else {
                    vec![dialog_affected_items_box(&files, &p)]
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/check-circle.svg",
                        icon_color: p.add_fg,
                        title: format!("Continue {op_lower}?").into(),
                        description: Some(
                            format!(
                                "All conflicts are resolved. Proceed with {} staged file(s).",
                                files.len()
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Continue {op_lower}").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_continue_op();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::SquashLastN { n } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Form,
                        icon_path: "icons/commit.svg",
                        icon_color: p.mod_fg,
                        title: "Squash last N commits".into(),
                        description: Some("Combines the latest N commits on the current branch into a single commit via soft reset.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Squash {n} commits").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div().flex().items_center().gap(px(6.0))
                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).child("Commits:"))
                            .children([2usize, 3, 4, 5, 8, 10].into_iter().map(|k| {
                                let active = n == k;
                                div().id(("sqn", k)).px(px(8.0)).py(px(3.0)).rounded(px(R_SM))
                                    .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                    .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                    .text_size(px(FONT_XS)).text_color(rgb(if active { p.accent } else { p.text_sec }))
                                    .cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = Some(Modal::SquashLastN { n: k });
                                        cx.notify();
                                    }))
                                    .child(format!("{k}"))
                            }))
                            .into_any_element(),
                        self.squash_msg_input.clone().into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| this.do_squash_last_n(n, cx)); },
                    None,
                );
            }
            Modal::CompareBranches {
                base,
                compare,
                commits,
                files,
                loading,
                error,
            } => {
                let cc = commits.len();
                let fc = files.len();
                let branch_names: Vec<String> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_remote)
                    .map(|b| b.name.clone())
                    .collect();
                let cmp_for_base = compare.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: format!("Compare: {base}..{compare}").into(),
                        description: None,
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
                    vec![
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child("Base:"),
                            )
                            .children(branch_names.into_iter().take(6).enumerate().map(
                                |(ix, bn)| {
                                    let active = bn == base;
                                    let cmp_c = cmp_for_base.clone();
                                    let bn_lbl = bn.clone();
                                    div()
                                        .id(("cmpb", ix))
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
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_compare_branches(bn.clone(), cmp_c.clone());
                                            cx.notify();
                                        }))
                                        .child(bn_lbl)
                                },
                            ))
                            .into_any_element(),
                        div()
                            .h(px(360.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Comparing branches…",
                                    "",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Comparison failed",
                                    err,
                                    p.del_fg,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .flex()
                                    .min_h_0()
                                    .child(
                                        div()
                                            .flex_1()
                                            .border_r_1()
                                            .border_color(rgb(p.border_subtle))
                                            .flex()
                                            .flex_col()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .border_b_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .text_size(px(FONT_XS))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(p.text_sec))
                                                    .child(format!("Commits ({cc})")),
                                            )
                                            .children(
                                                commits.into_iter().take(12).enumerate().map(
                                                    |(ix, c)| {
                                                        let hj = c.hash.clone();
                                                        div()
                                                            .id(("cmpc", ix))
                                                            .px(px(10.0))
                                                            .py(px(5.0))
                                                            .border_b_1()
                                                            .border_color(rgb(p.border_subtle))
                                                            .hover(|s| s.bg(rgb(p.bg_hover)))
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .cursor_default()
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.jump_to_commit(&hj, cx)
                                                                },
                                                            ))
                                                            .child(
                                                                div()
                                                                    .font_family("Cascadia Mono")
                                                                    .text_size(px(10.5))
                                                                    .text_color(rgb(p.accent))
                                                                    .child(c.short_hash),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .text_size(px(FONT_XS))
                                                                    .text_color(rgb(p.text_pri))
                                                                    .overflow_hidden()
                                                                    .whitespace_nowrap()
                                                                    .text_ellipsis()
                                                                    .child(c.subject),
                                                            )
                                                    },
                                                ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .px(px(10.0))
                                                    .py(px(6.0))
                                                    .border_b_1()
                                                    .border_color(rgb(p.border_subtle))
                                                    .text_size(px(FONT_XS))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(p.text_sec))
                                                    .child(format!("Changed files ({fc})")),
                                            )
                                            .children(files.into_iter().take(14).enumerate().map(
                                                |(ix, f)| {
                                                    div()
                                                        .id(("cmpf", ix))
                                                        .px(px(10.0))
                                                        .py(px(4.0))
                                                        .border_b_1()
                                                        .border_color(rgb(p.border_subtle))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(8.0))
                                                        .text_size(px(FONT_XS))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_color(rgb(p.text_pri))
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .child(f.path),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .gap(px(6.0))
                                                                .font_family("Cascadia Mono")
                                                                .flex_shrink_0()
                                                                .child(
                                                                    div()
                                                                        .text_color(rgb(p.add_fg))
                                                                        .child(format!(
                                                                            "+{}",
                                                                            f.additions
                                                                        )),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_color(rgb(p.del_fg))
                                                                        .child(format!(
                                                                            "-{}",
                                                                            f.deletions
                                                                        )),
                                                                ),
                                                        )
                                                },
                                            )),
                                    )
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::FixMistake => {
                let can_redo = !self.redo_commit_stack.is_empty();
                let op = self.status.active_op;
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/undo.svg",
                        icon_color: p.accent,
                        title: "Fix a mistake".into(),
                        description: Some("Choose a safe recovery action. Uncommitted files are kept whenever possible.".into()),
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
                    vec![div().flex().flex_col().gap(px(6.0))
                        .child(secondary_btn("fm_undo", "Undo last commit (keep changes staged)", &p).w_full().on_click(cx.listener(|this, _, _, cx| {
                            this.modal = Some(Modal::ConfirmUndoCommit);
                            cx.notify();
                        })))
                        .when(can_redo, |d| {
                            d.child(secondary_btn("fm_redo", "Redo last undone commit", &p).w_full().on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                this.pending_root_focus = true;
                                this.do_redo_last_commit();
                                cx.notify();
                            })))
                        })
                        .child(secondary_btn("fm_reflog", "Open Reflog recovery (deleted branches / hard resets)…", &p).w_full().on_click(cx.listener(|this, _, _, cx| {
                            this.open_reflog_modal();
                            cx.notify();
                        })))
                        .child(secondary_btn("fm_stash", "Inspect saved stashes…", &p).w_full().on_click(cx.listener(|this, _, _, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.active_tab = ActiveTab::Stashes;
                            this.branches_subtab = BranchesSubTab::Stashes;
                            cx.notify();
                        })))
                        .when(op != ActiveGitOp::None, |d| {
                            d.child(danger_btn("fm_abort", &format!("Abort active {}…", op.label()), &p).w_full().on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = Some(Modal::ConfirmAbortOp(op));
                                cx.notify();
                            })))
                        })
                        .into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::ShortcutCheatSheet => {
                let rows = [
                    ("Ctrl+K / Ctrl+P", "Command palette (> @ # / prefixes)"),
                    ("Ctrl+1 / 2 / 3 / 4", "Changes / History / Branches / PRs"),
                    ("Ctrl+Enter", "Commit or amend staged changes"),
                    ("Ctrl+O", "Open local repository"),
                    (
                        "Up / Down (j / k)",
                        "Navigate Changes, History, Stashes & PRs",
                    ),
                    ("Space", "Stage / unstage selected file in Changes"),
                    (
                        "Ctrl+= / Ctrl+- / Ctrl+0",
                        "Zoom UI in / out / reset (100%)",
                    ),
                    ("F5 / Ctrl+R", "Refresh repository"),
                    ("Ctrl+/", "Keyboard shortcut cheat sheet"),
                    ("[ / ] or Alt+↑/↓", "Previous / next conflict block"),
                    (
                        "Ctrl+Shift+O / T / B",
                        "Accept Yours / Incoming / Both conflict",
                    ),
                    ("Ctrl+Shift+Z", "Undo last conflict choice"),
                    ("Esc", "Close dialog / popover / menu"),
                ];
                let copy_txt = rows
                    .iter()
                    .map(|(k, d)| format!("{k}: {d}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut body: Vec<gpui::AnyElement> = vec![
                    div()
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_canvas))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .flex()
                        .flex_col()
                        .children(rows.into_iter().enumerate().map(|(ix, (k, d))| {
                            let shown_k = self
                                .config
                                .custom_shortcuts
                                .get(d)
                                .cloned()
                                .unwrap_or_else(|| k.to_string());
                            div()
                                .id(("scr", ix))
                                .px(px(12.0))
                                .py(px(7.0))
                                .border_b_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .text_size(px(FONT_XS))
                                .child(div().text_color(rgb(p.text_sec)).child(d))
                                .child(pill_badge(shown_k, p.accent, p.bg_elevated))
                        }))
                        .into_any_element(),
                ];
                if !self.config.custom_shortcuts.is_empty() {
                    body.push(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .child(div().text_color(rgb(p.text_muted)).child(format!(
                                "{} custom override(s) in config.json",
                                self.config.custom_shortcuts.len()
                            )))
                            .child(
                                secondary_btn("sc_reset", "Reset overrides", &p)
                                    .h(px(22.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.config.custom_shortcuts.clear();
                                        this.config.save();
                                        this.set_toast("Reset custom shortcut overrides", false);
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                    );
                }
                body.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(self.sc_action_input.clone()))
                        .child(div().w(px(150.0)).child(self.sc_key_input.clone()))
                        .child(
                            primary_btn("sc_save_ov", "Save", true, &p)
                                .h(px(26.0))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let act =
                                        this.sc_action_input.read(cx).value().trim().to_string();
                                    let key = this.sc_key_input.read(cx).value().trim().to_string();
                                    if act.is_empty() || key.is_empty() {
                                        this.show_error(
                                            "Enter both an action label and a shortcut key."
                                                .to_string(),
                                        );
                                    } else {
                                        this.config
                                            .custom_shortcuts
                                            .insert(act.clone(), key.clone());
                                        this.config.save();
                                        this.sc_action_input.update(cx, |i, cx| i.clear(cx));
                                        this.sc_key_input.update(cx, |i, cx| i.clear(cx));
                                        this.set_toast(
                                            format!("Saved shortcut '{key}' for {act}"),
                                            false,
                                        );
                                    }
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                );
                let copy_btn = secondary_btn("sc_copy", "Copy all", &p)
                    .h(px(30.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_txt.clone()));
                        this.set_toast("Copied keyboard shortcuts", false);
                        cx.notify();
                    }))
                    .into_any_element();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/command.svg",
                        icon_color: p.accent,
                        title: "Keyboard shortcuts".into(),
                        description: Some(
                            "Quick keys across OxideGit. Add custom overrides below.".into(),
                        ),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(copy_btn),
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::ReportProblem => {
                let raw_diag = format!(
                    "OxideGit Diagnostic Report (secrets redacted)\nVersion: {}\nOS: windows\nUI Mode: {:?}\nRAM: {:.1} MB\nOpen tabs: {}\nZoom: {}% | HC: {} | RM: {} | Tooltips: {:?}\nRepo open: {}\nBranch: {}\nChanges: {} staged / {} unstaged\nCommits loaded: {}\nRemotes count: {}\nAuto-fetch: {} ({}s)",
                    env!("CARGO_PKG_VERSION"),
                    self.config.ui_mode,
                    self.ram_mb,
                    self.config.open_repo_tabs.len(),
                    (self.config.ui_zoom * 100.0).round() as i32,
                    self.config.high_contrast,
                    self.config.reduced_motion,
                    self.config.tooltip_mode,
                    self.repo_path.is_some(),
                    self.status.branch,
                    self.status.staged.len(),
                    self.status.unstaged.len(),
                    self.commits.len(),
                    self.remotes.len(),
                    self.config.auto_fetch_enabled,
                    self.config.auto_fetch_interval_secs,
                );
                let diag = oxide_core::service::redact_secrets(&raw_diag);
                let diag_cp = diag.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/alert.svg",
                        icon_color: p.accent,
                        title: "Report a problem".into(),
                        description: Some("All tokens, credentials, and local repository paths are excluded from this snapshot.".into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Copy diagnostics".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.text_pri)).child(diag).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(diag_cp.clone()));
                            this.set_toast("Copied redacted diagnostics to clipboard", false);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Workspaces => {
                let workspaces = self.config.workspaces.clone();
                let open_tabs_n = self.config.open_repo_tabs.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/folder.svg",
                        icon_color: p.accent,
                        title: format!("Workspaces ({})", workspaces.len()).into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            pill_badge(
                                if open_tabs_n == 1 { "1 open tab".to_string() } else { format!("{open_tabs_n} open tabs") },
                                p.accent,
                                p.accent_bg,
                            ).into_any_element(),
                        ),
                    },
                    vec![
                        div().flex().items_center().gap(px(8.0))
                            .child(div().flex_1().child(self.workspace_name_input.clone()))
                            .when_some(self.repo_path.clone(), |d, cur_rp| {
                                d.child(secondary_btn("ws_add_cur", "Add Current", &p).h(px(30.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    let p_str = cur_rp.to_string_lossy().replace('\\', "/");
                                    if this.config.workspaces.is_empty() {
                                        this.config.workspaces.push(oxide_core::config::Workspace {
                                            id: "default".to_string(),
                                            name: "Default".to_string(),
                                            repos: vec![p_str],
                                        });
                                    } else if !this.config.workspaces[0].repos.contains(&p_str) {
                                        this.config.workspaces[0].repos.push(p_str);
                                    }
                                    this.config.save();
                                    this.set_toast("Added current repository to workspace", false);
                                    cx.notify();
                                })))
                            })
                            .child(primary_btn("ws_scan", "Scan Folder…", true, &p).h(px(30.0)).on_click(cx.listener(|this, _, _, cx| {
                                this.pick_folder_for("scan_ws", cx);
                            }))).into_any_element(),
                        div().id("ws_list_scroll").max_h(px(340.0)).overflow_y_scroll().rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().child(
                            if workspaces.is_empty() {
                                render_diff_empty_state("icons/folder.svg", "No workspaces yet", "Enter a name and click 'Scan Folder…' to auto-discover Git repositories.", p.text_muted, &p)
                            } else {
                                div().flex().flex_col().children(workspaces.into_iter().take(6).enumerate().map(|(wi, ws)| {
                                    let wid = ws.id.clone();
                                    div().id(("wsc", wi)).p(px(10.0)).border_b_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(6.0))
                                        .child(
                                            div().flex().items_center().justify_between()
                                                .child(div().flex().items_center().gap(px(8.0))
                                                    .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(ws.name))
                                                    .child(pill_badge(format!("{} repos", ws.repos.len()), p.text_sec, p.bg_elevated)))
                                                .child(div().id(("wsdel", wi)).text_size(px(FONT_XS)).text_color(rgb(p.del_fg)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.workspaces.retain(|w| w.id != wid);
                                                        this.config.save();
                                                        cx.notify();
                                                    }))
                                                    .child("Remove")),
                                        )
                                        .child(
                                            div().flex().flex_wrap().gap(px(4.0)).children(ws.repos.into_iter().take(12).enumerate().map(|(ri, rp)| {
                                                let lbl = std::path::Path::new(&rp).file_name().and_then(|n| n.to_str()).unwrap_or(&rp).to_string();
                                                div().id(("wsr", wi * 100 + ri)).px(px(7.0)).py(px(2.0)).rounded(px(R_SM))
                                                    .bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .text_size(px(FONT_XS)).text_color(rgb(p.accent)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = None;
                                                        this.open_repo(PathBuf::from(&rp), cx);
                                                    }))
                                                    .child(lbl)
                                            })),
                                        )
                                })).into_any_element()
                            },
                        ).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::ConfirmRemoveIndexLock { age_secs } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: "Remove .git/index.lock?".into(),
                        description: Some(format!("Lock file age: {age_secs}s. Only remove this if no other Git command is currently running.").into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Remove lock".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_remove_index_lock(); cx.notify(); }); },
                    None,
                );
            }
            Modal::ConfirmBulkAction {
                title,
                description,
                confirm_label,
                action,
            } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: title.into(),
                        description: Some(description.into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(confirm_label.into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            if let Some(repo) = this.repo_path.clone() {
                                match action.clone() {
                                    BulkConfirmAction::DropStashes { mut refs } => {
                                        refs.sort_by(|a, b| {
                                            let idx = |s: &str| {
                                                s.split('{')
                                                    .nth(1)
                                                    .and_then(|x| {
                                                        x.trim_end_matches('}')
                                                            .parse::<usize>()
                                                            .ok()
                                                    })
                                                    .unwrap_or(0)
                                            };
                                            idx(b).cmp(&idx(a))
                                        });
                                        this.selected_stash_refs.clear();
                                        this.run_write_action(
                                            WriteAction::StashDrop,
                                            "Dropping selected stashes…",
                                            move || {
                                                let n = refs.len();
                                                for r in &refs {
                                                    git_ops::run_git(&repo, &["stash", "drop", r])?;
                                                }
                                                Ok(format!("Dropped {n} stash(es)"))
                                            },
                                            false,
                                        );
                                    }
                                    BulkConfirmAction::DeleteTags { tags } => {
                                        this.selected_tag_names.clear();
                                        this.run_write_action(
                                            WriteAction::DeleteTag,
                                            "Deleting selected tags…",
                                            move || {
                                                let n = git_ops::delete_tags_batch(&repo, &tags)?;
                                                Ok(format!("Deleted {n} tag(s)"))
                                            },
                                            false,
                                        );
                                    }
                                    BulkConfirmAction::ForceUpdateBranch {
                                        target,
                                        source,
                                        orig_ref,
                                    } => {
                                        let (h, tok) = this.active_auth();
                                        let t = target.clone();
                                        let o = orig_ref.clone();
                                        this.run_write_action(
                                            WriteAction::ResetBranch,
                                            "Updating target branch…",
                                            move || {
                                                git_ops::fetch_remote(
                                                    &repo,
                                                    h.as_deref(),
                                                    tok.as_deref(),
                                                    false,
                                                )?;
                                                let t_safe = git_ops::validate_git_arg_not_flag(
                                                    "branch name",
                                                    &t,
                                                )?;
                                                let o_safe = git_ops::validate_git_arg_not_flag(
                                                    "remote ref",
                                                    &o,
                                                )?;
                                                git_ops::run_git(
                                                    &repo,
                                                    &["branch", "-f", "--", t_safe, o_safe],
                                                )?;
                                                Ok(format!(
                                                    "Updated '{t_safe}' to match '{o_safe}'"
                                                ))
                                            },
                                            false,
                                        );
                                        this.load_cherry_pick_compare(
                                            source,
                                            target,
                                            HashSet::new(),
                                        );
                                    }
                                }
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmRemoveRemote { name } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let n_ok = name.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Remove remote '{name}'?").into(),
                        description: Some("Local commits and branches are not deleted.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Remove remote".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = Some(Modal::Settings);
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = Some(Modal::Settings);
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = Some(Modal::Settings);
                            this.do_remove_remote(n_ok.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::BranchCleanup {
                items,
                selected,
                loading,
                error,
            } => {
                let sel_count = selected.len();
                let merged_names: Vec<String> = items
                    .iter()
                    .filter(|b| b.merged)
                    .map(|b| b.name.clone())
                    .collect();
                let sel_vec: Vec<String> = selected.iter().cloned().collect();
                let list_clone = items.clone();
                let sel_clone = selected.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: format!("Branch cleanup ({})", items.len()).into(),
                        description: Some("Merged, [gone] upstream, or 30+ day old local branches. Current and protected branches are never shown. Deletion uses safe git branch -d.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: (sel_count > 0).then(|| format!("Delete selected ({sel_count})…").into()),
                        primary_enabled: sel_count > 0,
                        extra_footer_left: Some(
                            secondary_btn("bc_sel_m", "Select merged", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::BranchCleanup { selected, .. }) = this.modal.as_mut() {
                                    *selected = merged_names.iter().cloned().collect();
                                }
                                cx.notify();
                            })).into_any_element(),
                        ),
                    },
                    vec![if loading {
                        div().py(px(24.0)).text_size(px(FONT_SM)).text_color(rgb(p.text_muted)).child("Scanning branches…").into_any_element()
                    } else if let Some(err) = error {
                        div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.del_bg)).text_size(px(FONT_XS)).text_color(rgb(p.del_fg)).child(err).into_any_element()
                    } else if list_clone.is_empty() {
                        div().py(px(24.0)).text_size(px(FONT_SM)).text_color(rgb(p.add_fg)).child("No merged or stale branches to clean up.").into_any_element()
                    } else {
                        div().flex().flex_col().gap(px(4.0))
                            .children(list_clone.into_iter().take(12).enumerate().map(|(ix, b)| {
                                let checked = sel_clone.contains(&b.name);
                                let bname = b.name.clone();
                                div().id(("bcr", ix)).px(px(10.0)).py(px(7.0)).rounded(px(R_MD))
                                    .bg(rgb(if checked { p.bg_selected } else { p.bg_panel }))
                                    .border_1().border_color(rgb(if checked { p.accent } else { p.border_subtle }))
                                    .flex().items_center().justify_between().gap(px(8.0)).cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Modal::BranchCleanup { selected, .. }) = this.modal.as_mut() {
                                            if !selected.remove(&bname) {
                                                selected.insert(bname.clone());
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div().flex().items_center().gap(px(8.0)).min_w_0().flex_1()
                                            .child(div().w(px(14.0)).h(px(14.0)).rounded(px(3.0))
                                                .bg(rgb(if checked { p.accent } else { p.bg_input }))
                                                .border_1().border_color(rgb(if checked { p.accent } else { p.border }))
                                                .flex().items_center().justify_center()
                                                .when(checked, |d| d.child(icon("icons/check.svg", 10.0, p.text_on_accent))))
                                            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(b.name)),
                                    )
                                    .child(
                                        div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                            .when(b.merged, |d| d.child(pill_badge("Merged", p.add_fg, p.add_bg)))
                                            .when(b.upstream_gone, |d| d.child(pill_badge("Gone", p.mod_fg, p.mod_bg)))
                                            .when(!b.merged && !b.upstream_gone && b.age_days >= 30, |d| d.child(pill_badge(format!("{}d", b.age_days), p.text_muted, p.bg_elevated)))
                                            .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(b.last_commit_rel)),
                                    )
                            }))
                            .into_any_element()
                    }],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.modal = Some(Modal::ConfirmBranchCleanup { branches: sel_vec.clone() }); cx.notify(); }); },
                    None,
                );
            }
            Modal::ConfirmBranchCleanup { branches } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let b_ok = branches.clone();
                let count = branches.len();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Delete {count} merged branch(es)?").into(),
                        description: Some(
                            "Uses git branch -d, so unmerged commits will never be discarded."
                                .into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Delete {count} branch(es)").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&branches, &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.open_branch_cleanup_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.open_branch_cleanup_modal();
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_delete_cleanup_branches(b_ok.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::CleanFiles {
                include_ignored,
                files,
                loading,
                error,
            } => {
                let count = files.len();
                let preview_list = files.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let body_el = if loading {
                    div()
                        .py(px(20.0))
                        .text_size(px(FONT_SM))
                        .text_color(rgb(p.text_muted))
                        .child("Scanning working tree…")
                        .into_any_element()
                } else if let Some(err) = error {
                    div()
                        .p(px(10.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.del_bg))
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.del_fg))
                        .child(err)
                        .into_any_element()
                } else if preview_list.is_empty() {
                    div()
                        .py(px(20.0))
                        .text_size(px(FONT_SM))
                        .text_color(rgb(p.add_fg))
                        .child("Nothing to clean — working tree has no matching untracked files.")
                        .into_any_element()
                } else {
                    dialog_affected_items_box(&preview_list, &p)
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: format!("Clean untracked files ({count})").into(),
                        description: Some("Preview from git clean -nd. Removed files are permanently deleted and cannot be recovered.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: (count > 0 && !loading).then(|| format!("Clean {count} item(s)").into()),
                        primary_enabled: count > 0 && !loading,
                        extra_footer_left: Some(
                            div().id("cf_inc_ign").px(px(8.0)).py(px(3.0)).rounded(px(R_SM))
                                .bg(rgb(if include_ignored { p.del_bg } else { p.bg_elevated }))
                                .border_1().border_color(rgb(if include_ignored { p.del_fg } else { p.border_subtle }))
                                .text_size(px(11.0)).text_color(rgb(if include_ignored { p.del_fg } else { p.text_sec }))
                                .cursor_default()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_clean_files_modal(!include_ignored);
                                    cx.notify();
                                }))
                                .child(if include_ignored { "✓ Include ignored (-x)" } else { "Include ignored (-x)" })
                                .into_any_element(),
                        ),
                    },
                    vec![body_el],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_clean_files(include_ignored); cx.notify(); }); },
                    None,
                );
            }
            Modal::ConfirmRestoreFile { hash, path } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let short: String = hash.chars().take(7).collect();
                let h_ok = hash.clone();
                let p_ok = path.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/undo.svg",
                        icon_color: p.accent,
                        title: "Restore file from commit?".into(),
                        description: Some("Runs git checkout <hash> -- <path>. Any uncommitted changes to this file will be overwritten.".into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Restore file".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![dialog_affected_items_box(&[format!("{path}  ←  {short}")], &p)],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_restore_file_from_commit(h_ok.clone(), p_ok.clone()); cx.notify(); }); },
                    None,
                );
            }
            Modal::CommitHookFailed {
                summary,
                desc,
                amend,
                push_after,
                output,
            } => {
                let out_copy = output.clone();
                let s_nv = summary.clone();
                let d_nv = desc.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: "Commit failed (hook or check error)".into(),
                        description: Some("Fix the issue reported below, or explicitly bypass Git hooks with --no-verify.".into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Commit without hooks".into()),
                        primary_enabled: true,
                        extra_footer_left: Some(
                            secondary_btn("hf_copy", "Copy output", &p).on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(out_copy.clone()));
                                this.set_toast("Copied hook output", false);
                                cx.notify();
                            })).into_any_element(),
                        ),
                    },
                    vec![div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.del_bg))
                        .font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.text_pri))
                        .child(output.chars().take(1200).collect::<String>())
                        .into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            if let Some(repo) = this.repo_path.clone() {
                                this.modal = None;
                                this.pending_root_focus = true;
                                this.do_commit_exec(repo, s_nv.clone(), d_nv.clone(), amend, push_after, true);
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Insights {
                data,
                loading,
                error,
            } => {
                let mut body: Vec<gpui::AnyElement> = Vec::new();
                if loading {
                    body.push(render_diff_empty_state(
                        "icons/clock.svg",
                        "Analyzing repository…",
                        "Scanning commits, contributors, file churn hotspots, and bus factor.",
                        p.accent,
                        &p,
                    ));
                } else if let Some(err) = error {
                    body.push(
                        div()
                            .p(px(10.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.del_bg))
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.del_fg))
                            .child(err)
                            .into_any_element(),
                    );
                } else if let Some(ref info) = data {
                    let max_c = info
                        .contributors
                        .iter()
                        .map(|c| c.commits)
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    let max_hs = info
                        .hotspots
                        .iter()
                        .map(|h| h.commits)
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    let risky_n = info.hotspots.iter().filter(|h| h.bus_factor_risk).count();
                    body.push(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .children(
                                [
                                    ("COMMITS", format!("{}", info.total_commits)),
                                    (
                                        "LOOSE OBJECTS",
                                        format!("{} ({})", info.loose_objects, info.object_size),
                                    ),
                                    ("PACKS", format!("{} ({})", info.pack_count, info.pack_size)),
                                    ("BUS-FACTOR RISKS", format!("{risky_n}")),
                                ]
                                .into_iter()
                                .map(|(k, v)| {
                                    div()
                                        .flex_1()
                                        .p(px(10.0))
                                        .rounded(px(R_MD))
                                        .bg(rgb(p.bg_panel))
                                        .border_1()
                                        .border_color(rgb(p.border_subtle))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(rgb(p.text_muted))
                                                .child(k),
                                        )
                                        .child(
                                            div()
                                                .font_family("Cascadia Mono")
                                                .text_size(px(FONT_SM))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(
                                                    if k == "BUS-FACTOR RISKS" && risky_n > 0 {
                                                        p.mod_fg
                                                    } else {
                                                        p.text_pri
                                                    },
                                                ))
                                                .child(v),
                                        )
                                }),
                            )
                            .into_any_element(),
                    );
                    if !info.hotspots.is_empty() {
                        body.push(
                            div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                .flex().flex_col().gap(px(6.0))
                                .child(
                                    div().flex().items_center().justify_between()
                                        .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child("FILE HOTSPOTS & BUS FACTOR (RECENT 400 COMMITS)"))
                                        .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child("Click History to inspect file")),
                                )
                                .children(info.hotspots.iter().take(10).enumerate().map(|(ix, h)| {
                                    let ratio = (h.commits as f32 / max_hs as f32).clamp(0.06, 1.0);
                                    let bar_col = if ratio >= 0.75 { p.del_fg } else if ratio >= 0.45 { p.mod_fg } else { p.accent };
                                    let hp = h.path.clone();
                                    div().id(("hs_row", ix)).py(px(3.0)).flex().items_center().gap(px(8.0))
                                        .child(div().w(px(200.0)).font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.text_pri)).truncate().child(h.path.clone()))
                                        .child(div().w(px(100.0)).h(px(6.0)).rounded(px(3.0)).bg(rgb(p.bg_elevated)).flex_shrink_0()
                                            .child(div().h_full().w(gpui::relative(ratio)).rounded(px(3.0)).bg(rgb(bar_col))))
                                        .child(div().w(px(64.0)).font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("{}x (+{}/-{})", h.commits, h.adds, h.dels)))
                                        .child(div().flex_1().min_w_0().truncate().text_size(px(10.0)).text_color(rgb(p.text_sec)).child(format!("{} ({}%)", h.primary_owner, h.owner_share_pct)))
                                        .child(if h.bus_factor_risk {
                                            pill_badge("Bus factor: 1", p.mod_fg, p.mod_bg)
                                        } else {
                                            let aw = if h.unique_authors == 1 { "author" } else { "authors" };
                                            pill_badge(format!("{} {aw}", h.unique_authors), p.add_fg, p.add_bg)
                                        })
                                        .child(secondary_btn(("hs_hist", ix), "History", &p).h(px(20.0)).px(px(6.0)).on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_file_history(hp.clone());
                                            cx.notify();
                                        })))
                                }))
                                .into_any_element(),
                        );
                    }
                    body.push(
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
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_muted))
                                    .child("TOP CONTRIBUTORS"),
                            )
                            .children(info.contributors.iter().take(6).map(|c| {
                                let pct =
                                    ((c.commits as f32 / max_c as f32) * 100.0).clamp(4.0, 100.0);
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .w(px(150.0))
                                            .text_size(px(FONT_XS))
                                            .text_color(rgb(p.text_pri))
                                            .truncate()
                                            .child(c.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .h(px(6.0))
                                            .rounded(px(3.0))
                                            .bg(rgb(p.bg_elevated))
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(pct / 100.0))
                                                    .rounded(px(3.0))
                                                    .bg(rgb(p.accent)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(46.0))
                                            .text_right()
                                            .font_family("Cascadia Mono")
                                            .text_size(px(10.5))
                                            .text_color(rgb(p.text_muted))
                                            .child(format!("{}", c.commits)),
                                    )
                            }))
                            .into_any_element(),
                    );
                }
                let extra_left = div().flex().items_center().gap(px(6.0))
                    .when_some(data.as_ref(), |d, info| {
                        let rep = format!(
                            "OxideGit Insights\nCommits: {}\nLoose objects: {} ({})\nPacks: {} ({})\nTop hotspots: {}\nTop contributors: {}",
                            info.total_commits,
                            info.loose_objects,
                            info.object_size,
                            info.pack_count,
                            info.pack_size,
                            info.hotspots.iter().take(5).map(|h| format!("{} ({}x, {} {}%)", h.path, h.commits, h.primary_owner, h.owner_share_pct)).collect::<Vec<_>>().join(", "),
                            info.contributors.iter().take(5).map(|c| format!("{} ({})", c.name, c.commits)).collect::<Vec<_>>().join(", "),
                        );
                        d.child(secondary_btn("ins_copy", "Copy report", &p).h(px(30.0)).on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(rep.clone()));
                            this.set_toast("Copied insights report", false);
                            cx.notify();
                        })))
                    })
                    .child(secondary_btn("ins_gc", "Run git gc", &p).h(px(30.0)).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(repo) = this.repo_path.clone() {
                            this.run_write_action(WriteAction::OptimizeSpeed, "Running git gc…", move || {
                                git_ops::run_repo_gc(&repo)?;
                                Ok("Ran git gc --auto".to_string())
                            }, false);
                        }
                        cx.notify();
                    })))
                    .child(secondary_btn("ins_prune", "Prune", &p).h(px(30.0)).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(repo) = this.repo_path.clone() {
                            this.run_write_action(WriteAction::OptimizeSpeed, "Pruning objects…", move || {
                                git_ops::run_repo_prune(&repo)?;
                                Ok("Pruned unreachable objects".to_string())
                            }, false);
                        }
                        cx.notify();
                    })))
                    .into_any_element();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Repository insights & hotspots".into(),
                        description: Some("File churn hotspots, bus-factor ownership risks, contributor activity, and maintenance tools.".into()),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(extra_left),
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::Bisect {
                status,
                good_ref,
                last_output,
            } => {
                let good_start = good_ref.clone();
                let choices = ["HEAD~2", "HEAD~5", "HEAD~10", "HEAD~25"];
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let is_active = status.active;
                let gs_btn = good_start.clone();
                let body_el = if !is_active {
                    div().flex().flex_col().gap(px(10.0))
                        .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Binary-search commits between a known good commit and HEAD (bad). Choose a good starting ref below:"))
                        .child(div().flex().items_center().gap(px(6.0))
                            .children(choices.into_iter().enumerate().map(|(ix, rf)| {
                                let active = good_ref == rf;
                                let rf_s = rf.to_string();
                                div().id(("bgood", ix)).px(px(9.0)).py(px(4.0)).rounded(px(R_SM))
                                    .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                    .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                    .font_family("Cascadia Mono").text_size(px(11.0))
                                    .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                    .cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Modal::Bisect { good_ref, .. }) = this.modal.as_mut() {
                                            *good_ref = rf_s.clone();
                                        }
                                        cx.notify();
                                    }))
                                    .child(rf)
                            }))
                            .when(!good_ref.is_empty() && !choices.contains(&good_ref.as_str()), |d| {
                                d.child(pill_badge(good_ref.clone(), p.accent, p.accent_bg))
                            }))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(rgb(p.text_muted))
                                        .child("Current commit to test"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(pill_badge(
                                            status.current_sha,
                                            p.accent,
                                            p.accent_bg,
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(FONT_SM))
                                                .text_color(rgb(p.text_pri))
                                                .truncate()
                                                .child(status.current_subject),
                                        ),
                                ),
                        )
                        .when_some(last_output, |d, txt| {
                            d.child(
                                div()
                                    .p(px(8.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .font_family("Cascadia Mono")
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.text_sec))
                                    .child(txt.chars().take(420).collect::<String>()),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.0))
                                        .child(primary_btn("bs_good", "Good", true, &p).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.do_bisect_op("good", String::new());
                                                cx.notify();
                                            }),
                                        ))
                                        .child(danger_btn("bs_bad", "Bad", &p).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.do_bisect_op("bad", String::new());
                                                cx.notify();
                                            }),
                                        ))
                                        .child(secondary_btn("bs_skip", "Skip", &p).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.do_bisect_op("skip", String::new());
                                                cx.notify();
                                            }),
                                        )),
                                )
                                .child(secondary_btn("bs_reset", "Reset / Exit", &p).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.do_bisect_op("reset", String::new());
                                        cx.notify();
                                    }),
                                )),
                        )
                        .into_any_element()
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/search.svg",
                        icon_color: p.accent,
                        title: if is_active {
                            "Git bisect (active)".into()
                        } else {
                            "Git bisect".into()
                        },
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: (!is_active)
                            .then(|| format!("Start bisect (good={gs_btn})").into()),
                        primary_enabled: !is_active,
                        extra_footer_left: None,
                    },
                    vec![body_el],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_bisect_op("start", good_start.clone());
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::InteractiveRebase {
                base_ref,
                entries,
                count,
                loading,
                error,
            } => {
                let n_total = entries.len();
                let list_clone = entries.clone();
                let br_ok = base_ref.clone();
                let ent_ok = entries.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_start = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Form,
                        icon_path: "icons/history.svg",
                        icon_color: p.accent,
                        title: format!("Interactive rebase ({n_total})").into(),
                        description: None,
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: (!loading && n_total >= 2).then(|| "Start rebase…".into()),
                        primary_enabled: !loading && n_total >= 2,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(4.0))
                                .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Last:"))
                                .children([5usize, 10, 20].into_iter().map(|k| {
                                        let active = count == k;
                                        div().id(("irn", k)).px(px(7.0)).py(px(2.0)).rounded(px(R_SM))
                                            .bg(if active { rgb(p.accent_bg) } else { rgb(p.bg_elevated) })
                                            .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                            .text_size(px(11.0)).text_color(rgb(if active { p.accent } else { p.text_sec }))
                                            .cursor_default()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_interactive_rebase_modal(k);
                                                cx.notify();
                                            }))
                                            .child(format!("{k}"))
                                    })).into_any_element(),
                        ),
                    },
                    vec![
                        div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Oldest commit (applied first) at top. Reorder with ↑/↓ or click an action pill. Uncommitted changes must be clean first.").into_any_element(),
                        if loading {
                        div().py(px(24.0)).text_size(px(FONT_SM)).text_color(rgb(p.text_muted)).child("Loading commits…").into_any_element()
                    } else if let Some(err) = error {
                        div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.del_bg)).text_size(px(FONT_XS)).text_color(rgb(p.del_fg)).child(err).into_any_element()
                    } else {
                        div().flex().flex_col().gap(px(4.0))
                            .children(list_clone.into_iter().take(12).enumerate().map(|(ix, e)| {
                                let is_drop = e.action == git_ops::RebaseAction::Drop;
                                let (afg, abg) = match e.action {
                                    git_ops::RebaseAction::Pick => (p.text_sec, p.bg_elevated),
                                    git_ops::RebaseAction::Fixup => (p.add_fg, p.add_bg),
                                    git_ops::RebaseAction::Squash => (p.accent, p.accent_bg),
                                    git_ops::RebaseAction::Drop => (p.del_fg, p.del_bg),
                                };
                                div().id(("irr", ix)).px(px(8.0)).py(px(6.0)).rounded(px(R_MD))
                                    .bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().items_center().justify_between().gap(px(8.0))
                                    .child(
                                        div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                            .child(
                                                div().id(("irup", ix)).w(px(20.0)).h(px(20.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated))
                                                    .flex().items_center().justify_center().text_size(px(11.0))
                                                    .text_color(rgb(if ix > 0 { p.text_sec } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if ix > 0 {
                                                            if let Some(Modal::InteractiveRebase { entries, .. }) = this.modal.as_mut() {
                                                                entries.swap(ix, ix - 1);
                                                            }
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("↑"),
                                            )
                                            .child(
                                                div().id(("irdn", ix)).w(px(20.0)).h(px(20.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated))
                                                    .flex().items_center().justify_center().text_size(px(11.0))
                                                    .text_color(rgb(if ix + 1 < n_total { p.text_sec } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(Modal::InteractiveRebase { entries, .. }) = this.modal.as_mut() {
                                                            if ix + 1 < entries.len() {
                                                                entries.swap(ix, ix + 1);
                                                            }
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child("↓"),
                                            )
                                            .child(
                                                div().id(("iract", ix)).w(px(62.0)).h(px(22.0)).rounded(px(R_SM))
                                                    .bg(rgb(abg)).border_1().border_color(rgb(p.border_subtle))
                                                    .flex().items_center().justify_center().text_size(px(10.0))
                                                    .font_weight(FontWeight::SEMIBOLD).text_color(rgb(afg))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(Modal::InteractiveRebase { entries, .. }) = this.modal.as_mut() {
                                                            if let Some(item) = entries.get_mut(ix) {
                                                                item.action = item.action.next();
                                                            }
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .child(e.action.label()),
                                            ),
                                    )
                                    .child(
                                        div().flex().items_center().gap(px(8.0)).flex_1().min_w_0()
                                            .child(div().font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.accent)).child(e.short_hash))
                                            .child(
                                                div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis()
                                                    .text_size(px(FONT_XS))
                                                    .text_color(rgb(if is_drop { p.text_muted } else { p.text_pri }))
                                                    .child(if is_drop { format!("[DROP] {}", e.subject) } else { e.subject }),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    }],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_start.update(cx, |this, cx| {
                            this.modal = Some(Modal::ConfirmInteractiveRebase {
                                base_ref: br_ok.clone(),
                                entries: ent_ok.clone(),
                            });
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmInteractiveRebase { base_ref, entries } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let picks = entries
                    .iter()
                    .filter(|e| e.action == git_ops::RebaseAction::Pick)
                    .count();
                let fixups = entries
                    .iter()
                    .filter(|e| e.action == git_ops::RebaseAction::Fixup)
                    .count();
                let squashes = entries
                    .iter()
                    .filter(|e| e.action == git_ops::RebaseAction::Squash)
                    .count();
                let drops = entries
                    .iter()
                    .filter(|e| e.action == git_ops::RebaseAction::Drop)
                    .count();
                let br_ok = base_ref.clone();
                let ent_items = entries.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: "Run interactive rebase?".into(),
                        description: Some(format!("Plan: {picks} pick, {fixups} fixup, {squashes} squash, {drops} drop. This rewrites local branch history.").into()),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Rewrite history".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_run_interactive_rebase(br_ok.clone(), ent_items.clone()); cx.notify(); }); },
                    None,
                );
            }
            Modal::MergePr {
                pr_number,
                title,
                head_ref,
                base_ref,
                method,
                merge_state,
            } => {
                let mut allowed = Vec::new();
                if self.pr_merge_settings.allow_squash_merge {
                    allowed.push(MergeMethod::Squash);
                }
                if self.pr_merge_settings.allow_merge_commit {
                    allowed.push(MergeMethod::Merge);
                }
                if self.pr_merge_settings.allow_rebase_merge {
                    allowed.push(MergeMethod::Rebase);
                }
                if allowed.is_empty() {
                    allowed.push(MergeMethod::Squash);
                }
                let ms_str = merge_state.as_deref().unwrap_or("");
                let is_dirty = ms_str == "dirty";
                let is_blocked = ms_str == "blocked";
                let is_unstable = ms_str == "unstable";
                let is_behind = ms_str == "behind";
                let can_confirm =
                    !self.busy && !is_dirty && (!is_blocked || self.merge_admin_bypass);
                let h_ok = head_ref.clone();
                let b_ok = base_ref.clone();
                let b_upd = base_ref.clone();
                let mut body: Vec<gpui::AnyElement> = Vec::new();
                if let Some(ms) = merge_state {
                    let (badge_txt, col, bg) = if ms == "clean" {
                        ("Ready to merge", p.add_fg, p.add_bg)
                    } else if is_unstable {
                        ("Checks pending or optional failed", p.mod_fg, p.mod_bg)
                    } else if is_behind {
                        ("Branch out of date", p.mod_fg, p.mod_bg)
                    } else if is_dirty {
                        ("Merge conflicts", p.del_fg, p.del_bg)
                    } else if is_blocked {
                        ("Checks/Rules blocking", p.del_fg, p.del_bg)
                    } else {
                        ("Checking mergeability…", p.text_sec, p.bg_elevated)
                    };
                    body.push(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_wrap()
                            .child(pill_badge(format!("State: {ms}"), col, bg))
                            .child(pill_badge(badge_txt, col, p.bg_elevated))
                            .into_any_element(),
                    );
                    if is_unstable {
                        body.push(
                            div().px(px(9.0)).py(px(6.0)).rounded(px(R_SM)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                                .flex().items_start().gap(px(7.0)).text_size(px(11.0)).text_color(rgb(p.mod_fg))
                                .child(div().pt(px(1.0)).flex_shrink_0().child(icon("icons/alert.svg", 12.5, p.mod_fg)))
                                .child(div().flex_1().min_w_0().child("No conflicts — CI checks are still running or a non-required check failed. You can wait or merge now."))
                                .into_any_element(),
                        );
                    }
                    if is_behind {
                        body.push(
                            div()
                                .px(px(9.0))
                                .py(px(6.0))
                                .rounded(px(R_SM))
                                .bg(rgb(p.mod_bg))
                                .border_1()
                                .border_color(rgb(p.mod_fg))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .text_size(px(11.0))
                                .text_color(rgb(p.mod_fg))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(format!("This branch is behind '{b_upd}'.")),
                                )
                                .child(
                                    secondary_btn("mp_upd_br", "Update branch", &p)
                                        .h(px(22.0))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.do_update_pr_branch(pr_number);
                                            cx.notify();
                                        })),
                                )
                                .into_any_element(),
                        );
                    }
                    if is_dirty {
                        body.push(
                            div().px(px(9.0)).py(px(6.0)).rounded(px(R_SM)).bg(rgb(p.del_bg)).border_1().border_color(rgb(p.del_fg))
                                .flex().items_start().gap(px(7.0)).text_size(px(11.0)).text_color(rgb(p.del_fg))
                                .child(div().pt(px(1.0)).flex_shrink_0().child(icon("icons/alert.svg", 12.5, p.del_fg)))
                                .child(div().flex_1().min_w_0().child("This PR has merge conflicts. Resolve them locally before merging."))
                                .into_any_element(),
                        );
                    }
                    if is_blocked {
                        body.push(
                            div().px(px(8.0)).py(px(5.0)).rounded(px(R_SM)).bg(rgb(p.del_bg)).border_1().border_color(rgb(p.del_fg))
                                .flex().flex_col().gap(px(4.0))
                                .child(div().text_size(px(11.0)).text_color(rgb(p.del_fg)).child("Warning: required checks or branch protections are blocking this merge. Proceeding requires admin bypass privileges."))
                                .child(
                                    div().id("mp_admin_bypass").flex().items_center().gap(px(6.0)).cursor_default()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.merge_admin_bypass = !this.merge_admin_bypass;
                                            cx.notify();
                                        }))
                                        .child(div().w(px(13.0)).h(px(13.0)).rounded(px(3.0))
                                            .bg(rgb(if self.merge_admin_bypass { p.del_fg } else { p.bg_input }))
                                            .border_1().border_color(rgb(p.del_fg))
                                            .flex().items_center().justify_center()
                                            .when(self.merge_admin_bypass, |cb| cb.child(icon("icons/check.svg", 9.0, p.text_on_accent))))
                                        .child(div().text_size(px(10.5)).text_color(rgb(p.del_fg)).child("Confirm admin bypass (only if repository permits)")),
                                )
                                .into_any_element(),
                        );
                    }
                }
                body.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children(allowed.into_iter().enumerate().map(|(ix, m)| {
                            let active = method == m;
                            div()
                                .id(("mpm", ix))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(R_SM))
                                .bg(rgb(if active { p.accent_bg } else { p.bg_panel }))
                                .border_1()
                                .border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                .cursor_default()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Modal::MergePr { method: mm, .. }) =
                                        this.modal.as_mut()
                                    {
                                        *mm = m;
                                    }
                                    cx.notify();
                                }))
                                .child(m.label())
                        }))
                        .into_any_element(),
                );
                body.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child("Commit title"),
                        )
                        .child(self.pr_merge_title_input.clone())
                        .into_any_element(),
                );
                body.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_pri))
                                .child("Commit message (optional)"),
                        )
                        .child(self.pr_merge_body_input.clone())
                        .into_any_element(),
                );
                let automerge_btn = self
                    .github_remote
                    .clone()
                    .zip(
                        self.pr_detail
                            .as_ref()
                            .map(|d| d.node_id.clone())
                            .filter(|s| !s.is_empty()),
                    )
                    .map(|(gh, node_id)| {
                        secondary_btn("mp_automerge", "Enable auto-merge", &p)
                            .h(px(30.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let (_, tok_opt) = this.active_auth();
                                if let Some(tok) = tok_opt {
                                    let gh2 = gh.clone();
                                    let nid = node_id.clone();
                                    this.modal = None;
                                    this.run_write_action(
                                        WriteAction::EnablePrAutoMerge,
                                        "Enabling auto-merge…",
                                        move || {
                                            github::enable_pr_auto_merge(&gh2, &tok, &nid, method)?;
                                            Ok(format!("Enabled auto-merge ({})", method.label()))
                                        },
                                        false,
                                    );
                                } else {
                                    this.show_error(
                                        "Sign in to GitHub first to enable auto-merge.".to_string(),
                                    );
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                    });
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: format!("Merge PR #{pr_number}").into(),
                        description: Some(format!("{title}  ({head_ref} → {base_ref})").into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(method.label().into()),
                        primary_enabled: can_confirm,
                        extra_footer_left: automerge_btn,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.merge_admin_bypass = false;
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.merge_admin_bypass = false;
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        if !can_confirm {
                            return;
                        }
                        let hh = h_ok.clone();
                        let bb = b_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_merge_pr(pr_number, hh, bb, method, cx)
                        });
                    },
                    None,
                );
            }
            Modal::AfterMergeCleanup {
                pr_number,
                head_ref,
                base_ref,
                is_default,
                is_protected,
                is_fork,
                is_checked_out,
                local_exists,
                remote_exists,
                unmerged_commits,
            } => {
                let can_del_local = !is_default && !is_protected && local_exists;
                let show_remote_row = !is_default && remote_exists;
                let remote_disabled = is_fork || is_protected;
                let can_del_remote = show_remote_row && !remote_disabled;
                let del_loc = self.after_merge_del_local && can_del_local;
                let del_rem = self.after_merge_del_remote && can_del_remote;
                let remember = self.after_merge_remember;
                let any_del = del_loc || del_rem;
                let del_label = match (del_loc, del_rem) {
                    (true, true) => "Delete both",
                    (true, false) => "Delete local",
                    (false, true) => "Delete remote",
                    (false, false) => "Delete",
                };
                let h_ok = head_ref.clone();
                let b_ok = base_ref.clone();
                let checkbox_row = |id: &'static str,
                                    checked: bool,
                                    enabled: bool,
                                    title: String,
                                    subtitle: Option<String>,
                                    p: &Palette| {
                    div()
                        .id(id)
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_panel))
                        .border_1()
                        .border_color(rgb(if checked && enabled {
                            p.accent
                        } else {
                            p.border_subtle
                        }))
                        .when(enabled, |d| {
                            d.hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                        })
                        .when(!enabled, |d| d.opacity(0.6))
                        .flex()
                        .items_start()
                        .gap(px(9.0))
                        .child(
                            div()
                                .mt(px(1.0))
                                .w(px(15.0))
                                .h(px(15.0))
                                .rounded(px(R_SM))
                                .flex_shrink_0()
                                .bg(rgb(if checked && enabled {
                                    p.accent
                                } else {
                                    p.bg_canvas
                                }))
                                .border_1()
                                .border_color(rgb(if checked && enabled {
                                    p.accent
                                } else {
                                    p.border
                                }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(checked && enabled, |d| {
                                    d.child(icon("icons/check.svg", 10.0, p.text_on_accent))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(FONT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if enabled {
                                            p.text_pri
                                        } else {
                                            p.text_muted
                                        }))
                                        .child(title),
                                )
                                .when_some(subtitle, |d, sub| {
                                    d.child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(p.text_muted))
                                            .child(sub),
                                    )
                                }),
                        )
                };
                let mut body: Vec<gpui::AnyElement> = Vec::new();
                if !is_default && is_checked_out && local_exists {
                    body.push(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.accent_bg))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(11.0))
                            .text_color(rgb(p.text_pri))
                            .child(icon("icons/branch.svg", 12.0, p.accent))
                            .child(format!(
                                "Switches to '{base_ref}' first before deleting the local branch."
                            ))
                            .into_any_element(),
                    );
                }
                if !is_default && unmerged_commits > 0 && local_exists {
                    let cword = if unmerged_commits == 1 {
                        "commit"
                    } else {
                        "commits"
                    };
                    body.push(
                        div().px(px(10.0)).py(px(7.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                            .flex().items_start().gap(px(7.0)).text_size(px(11.0)).text_color(rgb(p.mod_fg))
                            .child(div().pt(px(2.0)).flex_shrink_0().child(icon("icons/alert.svg", 13.0, p.mod_fg)))
                            .child(
                                div().flex_1().min_w_0()
                                    .child(format!("{unmerged_commits} local {cword} not found on any other branch (e.g. after a squash merge). Deleting removes the branch pointer — Undo is available in the toast.")),
                            )
                            .into_any_element(),
                    );
                }
                if !is_default && (local_exists || show_remote_row) {
                    body.push(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .when(local_exists, |c| {
                                let sub = if is_protected {
                                    Some("Protected branch — local deletion disabled".to_string())
                                } else {
                                    None
                                };
                                c.child(
                                    checkbox_row(
                                        "am_chk_loc",
                                        del_loc,
                                        can_del_local,
                                        format!("Delete local branch ({head_ref})"),
                                        sub,
                                        &p,
                                    )
                                    .when(
                                        can_del_local,
                                        |el| {
                                            el.on_click(cx.listener(|this, _, _, cx| {
                                                this.after_merge_del_local =
                                                    !this.after_merge_del_local;
                                                cx.notify();
                                            }))
                                        },
                                    ),
                                )
                            })
                            .when(show_remote_row, |c| {
                                let sub = if is_fork {
                                    Some(
                                        "Fork PR — remote branch lives in contributor's fork"
                                            .to_string(),
                                    )
                                } else if is_protected {
                                    Some("Protected branch — remote deletion disabled".to_string())
                                } else {
                                    None
                                };
                                c.child(
                                    checkbox_row(
                                        "am_chk_rem",
                                        del_rem,
                                        can_del_remote,
                                        format!("Delete remote branch (origin/{head_ref})"),
                                        sub,
                                        &p,
                                    )
                                    .when(
                                        can_del_remote,
                                        |el| {
                                            el.on_click(cx.listener(|this, _, _, cx| {
                                                this.after_merge_del_remote =
                                                    !this.after_merge_del_remote;
                                                cx.notify();
                                            }))
                                        },
                                    ),
                                )
                            })
                            .into_any_element(),
                    );
                }
                if !is_default && !remote_exists && !is_fork {
                    body.push(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(p.text_muted))
                            .child("Remote branch is already deleted.")
                            .into_any_element(),
                    );
                }
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                let ent_rem = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/check-circle.svg",
                        icon_color: p.add_fg,
                        title: format!("PR #{pr_number} merged").into(),
                        description: Some(if is_default {
                            format!("'{head_ref}' is the default branch and cannot be deleted.")
                                .into()
                        } else {
                            format!("Choose whether to clean up '{head_ref}'. You can restore deleted branches anytime.").into()
                        }),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: (!is_default)
                            .then(|| "Remember my choice (change anytime in Settings)".into()),
                        remember_checked: remember,
                        safe_label: "Keep branch".into(),
                        primary_label: (!is_default).then(|| del_label.into()),
                        primary_enabled: any_del,
                        extra_footer_left: None,
                    },
                    body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            if !is_default && remember {
                                this.config.after_merge_choice = Some(AfterMergeChoice::Keep);
                                this.config.save();
                                this.set_toast("Saved: always keep branch after merge", false);
                            }
                            this.modal = None;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let hh = h_ok.clone();
                        let bb = b_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            if remember {
                                this.config.after_merge_choice =
                                    Some(AfterMergeChoice::from_flags(del_loc, del_rem));
                                this.config.save();
                            }
                            this.do_after_merge_delete(
                                hh,
                                bb,
                                del_loc,
                                del_rem,
                                unmerged_commits > 0,
                            );
                            cx.notify();
                        });
                    },
                    (!is_default).then(|| {
                        Box::new(move |_: &mut gpui::Window, cx: &mut gpui::App| {
                            let _ = ent_rem.update(cx, |this, cx| {
                                this.after_merge_remember = !this.after_merge_remember;
                                cx.notify();
                            });
                        })
                            as Box<dyn Fn(&mut Window, &mut gpui::App) + 'static>
                    }),
                );
            }
            Modal::CreatePr { head_ref, draft } => {
                let h_ok = head_ref.clone();
                let h_ai = head_ref.clone();
                let default_branch = self.default_base_branch_name(&head_ref);
                let cur_base = self.pr_create_base_selected.trim().to_string();
                let picker_open = self.pr_create_base_picker_open;
                let base_q = self
                    .pr_create_base_search_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_ascii_lowercase();
                let mut base_branches: Vec<String> = Vec::new();
                for b in &self.branches {
                    let clean = if b.is_remote {
                        b.name.split_once('/').map(|(_, r)| r).unwrap_or(&b.name)
                    } else {
                        b.name.as_str()
                    };
                    if clean.eq_ignore_ascii_case("HEAD") || clean == head_ref {
                        continue;
                    }
                    if !base_branches.iter().any(|x| x == clean) {
                        base_branches.push(clean.to_string());
                    }
                }
                if !default_branch.is_empty()
                    && default_branch != head_ref
                    && !base_branches.iter().any(|x| x == &default_branch)
                {
                    base_branches.push(default_branch.clone());
                }
                base_branches.sort_by_key(|b| {
                    let rank = if b == &default_branch {
                        0
                    } else {
                        match b.as_str() {
                            "main" => 1,
                            "master" => 2,
                            "develop" => 3,
                            _ => 4,
                        }
                    };
                    (rank, b.to_ascii_lowercase())
                });
                let filtered_bases: Vec<String> = base_branches
                    .into_iter()
                    .filter(|b| base_q.is_empty() || b.to_ascii_lowercase().contains(&base_q))
                    .take(100)
                    .collect();
                let is_default_selected = !cur_base.is_empty() && cur_base == default_branch;
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Create pull request".into(),
                        description: Some(format!("From branch: {head_ref}").into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(if draft { "Create draft PR".into() } else { "Create PR".into() }),
                        primary_enabled: !cur_base.is_empty(),
                        extra_footer_left: Some(
                            div().id("cpr_ai_draft")
                                .h(px(24.0)).px(px(8.0)).rounded(px(R_SM))
                                .bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                .flex().items_center().gap(px(4.0)).cursor_pointer()
                                .text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.accent))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let base = this.pr_create_base_selected.clone();
                                    this.do_ai_draft_pr(h_ai.clone(), base, cx);
                                }))
                                .child(icon("icons/sparkles.svg", 10.5, p.accent))
                                .child(if self.ai_busy { "Drafting…" } else { "Draft with AI" })
                                .into_any_element(),
                        ),
                    },
                    vec![
                        crate::dialog::dialog_field_row(
                            "Base branch",
                            div().flex().flex_col().gap(px(5.0))
                                .child(
                                    div()
                                        .id("cpr_base_trigger")
                                        .h(px(32.0))
                                        .px(px(10.0))
                                        .rounded(px(R_MD))
                                        .bg(rgb(p.bg_input))
                                        .border_1()
                                        .border_color(rgb(if picker_open { p.accent } else { p.border }))
                                        .hover(|s| s.border_color(rgb(p.accent)))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.pr_create_base_picker_open = !this.pr_create_base_picker_open;
                                            if this.pr_create_base_picker_open {
                                                this.pr_create_base_search_input.update(cx, |i, cx| {
                                                    i.set_value("", cx);
                                                    i.focus_handle.focus(window, cx);
                                                });
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div().flex().items_center().gap(px(6.0)).min_w_0()
                                                .child(icon("icons/branch.svg", 12.0, p.accent))
                                                .child(
                                                    div()
                                                        .font_family("Cascadia Mono")
                                                        .text_size(px(FONT_XS))
                                                        .text_color(rgb(if cur_base.is_empty() { p.text_muted } else { p.text_pri }))
                                                        .truncate()
                                                        .child(if cur_base.is_empty() { "Select base branch…".to_string() } else { cur_base.clone() }),
                                                )
                                                .when(is_default_selected, |d| {
                                                    d.child(pill_badge("default", p.accent, p.accent_bg))
                                                }),
                                        )
                                        .child(icon(
                                            if picker_open { "icons/chevron-up.svg" } else { "icons/chevron-down.svg" },
                                            12.0,
                                            p.text_muted,
                                        )),
                                )
                                .when(picker_open, |d| {
                                    d.child(
                                        div()
                                            .rounded(px(R_MD))
                                            .bg(rgb(p.bg_canvas))
                                            .border_1()
                                            .border_color(rgb(p.accent))
                                            .p(px(5.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .child(self.pr_create_base_search_input.clone())
                                            .child(
                                                div()
                                                    .id("cpr_base_list")
                                                    .max_h(px(156.0))
                                                    .overflow_y_scroll()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(1.0))
                                                    .when(filtered_bases.is_empty(), |l| {
                                                        l.child(
                                                            div()
                                                                .px(px(8.0))
                                                                .py(px(10.0))
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_muted))
                                                                .child("No matching branches"),
                                                        )
                                                    })
                                                    .children(filtered_bases.into_iter().enumerate().map(|(ix, bname)| {
                                                        let active = bname == cur_base;
                                                        let is_def = bname == default_branch;
                                                        let b_set = bname.clone();
                                                        div()
                                                            .id(("cpr_bopt", ix))
                                                            .h(px(26.0))
                                                            .px(px(8.0))
                                                            .rounded(px(R_SM))
                                                            .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                                            .hover(|s| s.bg(rgb(p.bg_hover)))
                                                            .flex()
                                                            .items_center()
                                                            .justify_between()
                                                            .gap(px(6.0))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                let val = b_set.clone();
                                                                this.pr_create_base_selected = val.clone();
                                                                this.pr_create_base_input.update(cx, |i, cx| i.set_value(val, cx));
                                                                this.pr_create_base_search_input.update(cx, |i, cx| i.set_value("", cx));
                                                                this.pr_create_base_picker_open = false;
                                                                cx.notify();
                                                            }))
                                                            .child(
                                                                div().flex().items_center().gap(px(6.0)).min_w_0()
                                                                    .child(icon("icons/branch.svg", 11.0, if active { p.accent } else { p.text_muted }))
                                                                    .child(div().font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(if active { p.accent } else { p.text_pri })).truncate().child(bname))
                                                                    .when(is_def, |d2| d2.child(pill_badge("default", p.text_muted, p.bg_elevated))),
                                                            )
                                                            .when(active, |d2| d2.child(icon("icons/check.svg", 10.5, p.accent)))
                                                    })),
                                            ),
                                    )
                                })
                                .into_any_element(),
                            None,
                            &p,
                        ),
                        crate::dialog::dialog_field_row("Title", self.pr_create_title_input.clone().into_any_element(), None, &p),
                        crate::dialog::dialog_field_row("Description", self.pr_create_body_input.clone().into_any_element(), None, &p),
                        div().id("cpr_draft").flex().items_center().gap(px(8.0)).cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::CreatePr { draft: d, .. }) = this.modal.as_mut() { *d = !*d; }
                                cx.notify();
                            }))
                            .child(div().w(px(15.0)).h(px(15.0)).rounded(px(3.0))
                                .bg(rgb(if draft { p.accent } else { p.bg_input }))
                                .border_1().border_color(rgb(if draft { p.accent } else { p.border }))
                                .flex().items_center().justify_center()
                                .when(draft, |d| d.child(icon("icons/check.svg", 10.0, p.text_on_accent))))
                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child("Open as draft PR"))
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.pr_create_base_picker_open = false; this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.pr_create_base_picker_open = false; this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_create_pr(h_ok.clone(), draft, cx); }); },
                    None,
                );
            }
            Modal::AiSetupRequired { feature } => {
                let has_gh = self.active_auth().1.is_some();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let gh_btn = (!has_gh).then(|| {
                    let ent_gh = ent_c.clone();
                    secondary_btn("aisu_gh_login", "Sign in with Browser", &p)
                        .h(px(30.0))
                        .on_click(move |_, _, cx| {
                            let _ = ent_gh.update(cx, |this, cx| {
                                this.config.ai.provider =
                                    oxide_core::ai::AiProviderKind::GitHubModels;
                                this.config.ai.base_url.clear();
                                this.config.save();
                                this.do_gcm_browser_login(
                                    "github.com".to_string(),
                                    this.repo_path.is_some(),
                                    false,
                                );
                                this.modal = None;
                                this.pending_root_focus = true;
                                this.set_toast(
                                    "Opening GitHub browser sign-in for GitHub Models…",
                                    false,
                                );
                                cx.notify();
                            });
                        })
                        .into_any_element()
                });
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/sparkles.svg",
                        icon_color: p.accent,
                        title: "Connect an AI Provider".into(),
                        description: Some(
                            format!(
                                "To use \"{feature}\", connect an AI provider first. You can sign in with GitHub in your browser (no API key needed), use a local Ollama/LM Studio server, or add an API key."
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Open AI Settings".into()),
                        primary_enabled: true,
                        extra_footer_left: gh_btn,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.settings_category = SettingsCategory::Ai;
                            this.open_settings_modal(cx);
                        });
                    },
                    None,
                );
            }
            Modal::ConfirmClosePr { pr_number, title } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Close PR #{pr_number}?").into(),
                        description: Some(
                            format!("Close '{title}' without merging? You can reopen it later.")
                                .into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Close PR #{pr_number}").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.do_set_pr_state(pr_number, "closed");
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::ReviewPr { pr_number } => {
                let pending_n = self.pr_pending_review.len();
                let own_pr = self.is_own_pr(pr_number);
                let ev_sel = if own_pr && self.pr_review_event != "COMMENT" {
                    "COMMENT"
                } else {
                    self.pr_review_event
                };
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let mut rev_body: Vec<gpui::AnyElement> = Vec::new();
                if own_pr {
                    rev_body.push(
                        div().px(px(10.0)).py(px(6.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.border_subtle))
                            .text_size(px(10.5)).text_color(rgb(p.mod_fg))
                            .child("You authored this PR — GitHub only allows Comment reviews on your own pull request.")
                            .into_any_element(),
                    );
                }
                if pending_n > 0 {
                    rev_body.push(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .text_size(px(10.5))
                            .text_color(rgb(p.text_sec))
                            .children(self.pr_pending_review.iter().take(4).map(
                                |(fp, ln, end_o, b)| {
                                    let rng = match end_o {
                                        Some(e) => format!("L{ln}-{e}"),
                                        None => format!("L{ln}"),
                                    };
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .font_family("Cascadia Mono")
                                                .text_color(rgb(p.accent))
                                                .child(format!("{fp}:{rng}")),
                                        )
                                        .child(div().flex_1().min_w_0().truncate().child(b.clone()))
                                },
                            ))
                            .into_any_element(),
                    );
                }
                rev_body.push(self.pr_review_input.clone().into_any_element());
                rev_body.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children(
                            [
                                ("COMMENT", "Comment"),
                                ("APPROVE", "Approve"),
                                ("REQUEST_CHANGES", "Request changes"),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(ix, (ev, lbl))| {
                                let disabled = own_pr && ev != "COMMENT";
                                let active = ev_sel == ev;
                                let (fg, bg) = match ev {
                                    "APPROVE" => (p.add_fg, p.add_bg),
                                    "REQUEST_CHANGES" => (p.del_fg, p.del_bg),
                                    _ => (p.accent, p.accent_bg),
                                };
                                div()
                                    .id(("rev_ev", ix))
                                    .flex_1()
                                    .h(px(28.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if active { bg } else { p.bg_elevated }))
                                    .border_1()
                                    .border_color(rgb(if active { fg } else { p.border_subtle }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(FONT_XS))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(rgb(if disabled {
                                        p.text_muted
                                    } else if active {
                                        fg
                                    } else {
                                        p.text_sec
                                    }))
                                    .when(disabled, |d| d.opacity(0.45))
                                    .when(!disabled, |d| {
                                        d.cursor_default().on_click(cx.listener(
                                            move |this, _, _, cx| {
                                                this.pr_review_event = ev;
                                                cx.notify();
                                            },
                                        ))
                                    })
                                    .child(lbl)
                            }),
                        )
                        .into_any_element(),
                );
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/check-circle.svg",
                        icon_color: p.accent,
                        title: format!("Review changes — PR #{pr_number}").into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(if pending_n > 0 {
                            format!("Submit review ({pending_n})").into()
                        } else {
                            "Submit review".into()
                        }),
                        primary_enabled: !self.busy,
                        extra_footer_left: (pending_n > 0).then(|| {
                            pill_badge(format!("{pending_n} pending"), p.accent, p.accent_bg)
                                .into_any_element()
                        }),
                    },
                    rev_body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.submit_pr_review(ev_sel, cx);
                        });
                    },
                    None,
                );
            }
            Modal::EditPr { pr_number } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/edit.svg",
                        icon_color: p.accent,
                        title: format!("Edit PR #{pr_number}").into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Save changes".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        crate::dialog::dialog_field_row(
                            "Title",
                            self.pr_edit_title_input.clone().into_any_element(),
                            None,
                            &p,
                        ),
                        crate::dialog::dialog_field_row(
                            "Description",
                            self.pr_edit_body_input.clone().into_any_element(),
                            None,
                            &p,
                        ),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| this.do_save_pr_edit(pr_number, cx));
                    },
                    None,
                );
            }
            Modal::CherryPickSideBySide => {
                let data_opt = self.cp_compare_data.clone();
                let local_branches: Vec<String> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_remote)
                    .map(|b| b.name.clone())
                    .collect();
                let src_q = self
                    .cp_src_filter_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_ascii_lowercase();
                let tgt_q = self
                    .cp_tgt_filter_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_ascii_lowercase();
                let missing_only = self.cp_missing_only;
                let sel_count = self.cp_selected.len();
                let add_x = self.cp_add_x;
                let skip_empty = self.cp_skip_empty;
                let has_undo = self.cp_last_undo.is_some();

                let (src_name, tgt_name, ahead, behind, elapsed_ms) = data_opt
                    .as_ref()
                    .map(|d| {
                        (
                            d.source_branch.clone(),
                            d.target_branch.clone(),
                            d.ahead,
                            d.behind,
                            d.elapsed_ms,
                        )
                    })
                    .unwrap_or_else(|| {
                        (
                            self.status.branch.clone(),
                            self.status.branch.clone(),
                            0,
                            0,
                            0.0,
                        )
                    });

                let match_cp_filter = |c: &git_ops::CherryPickCommit, q: &str| -> bool {
                    if q.is_empty() {
                        return true;
                    }
                    if let Some(a) = q.strip_prefix("author:") {
                        c.author.to_ascii_lowercase().contains(a.trim())
                    } else if let Some(d) = q.strip_prefix("date:") {
                        c.relative_time.to_ascii_lowercase().contains(d.trim())
                    } else {
                        c.subject.to_ascii_lowercase().contains(q)
                            || c.author.to_ascii_lowercase().contains(q)
                            || c.short_hash.contains(q)
                            || oxide_core::service::extract_ticket_id(&c.subject)
                                .is_some_and(|t| t.to_ascii_lowercase().contains(q))
                    }
                };
                let src_filtered: Vec<git_ops::CherryPickCommit> = data_opt
                    .as_ref()
                    .map(|d| {
                        d.source_commits
                            .iter()
                            .filter(|c| {
                                (!missing_only || !c.already_applied) && match_cp_filter(c, &src_q)
                            })
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();

                let tgt_filtered: Vec<git_ops::CherryPickCommit> = data_opt
                    .as_ref()
                    .map(|d| {
                        d.target_commits
                            .iter()
                            .filter(|c| match_cp_filter(c, &tgt_q))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();

                let missing_hashes: Vec<String> = src_filtered
                    .iter()
                    .filter(|c| !c.already_applied)
                    .map(|c| c.hash.clone())
                    .collect();
                let src_swap = src_name.clone();
                let tgt_swap = tgt_name.clone();
                let s_for_t = src_name.clone();
                let t_for_s = tgt_name.clone();
                let _ = (&local_branches, &s_for_t, &t_for_s);
                let picker_side = self.cp_branch_picker_side;
                let cp_br_q = self
                    .cp_br_search_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_ascii_lowercase();
                let rec_cp_branches: Vec<String> = self
                    .repo_path
                    .as_ref()
                    .and_then(|rp| {
                        self.config
                            .recent_branches
                            .get(&rp.to_string_lossy().replace('\\', "/"))
                    })
                    .cloned()
                    .unwrap_or_default();
                let mut cp_local_all: Vec<BranchInfo> = self
                    .branches
                    .iter()
                    .filter(|b| {
                        !b.is_remote
                            && (cp_br_q.is_empty()
                                || b.name.to_ascii_lowercase().contains(&cp_br_q))
                    })
                    .cloned()
                    .collect();
                cp_local_all.sort_by_key(|b| {
                    let (grp, name) = branch_sort_key(&b.name);
                    let rr = if grp == 0 {
                        0
                    } else {
                        rec_cp_branches
                            .iter()
                            .position(|r| r == &b.name)
                            .map(|i| 1 + i)
                            .unwrap_or(100)
                    };
                    (grp, rr, name)
                });
                let mut cp_remote_all: Vec<BranchInfo> = self
                    .branches
                    .iter()
                    .filter(|b| {
                        b.is_remote
                            && !matches!(b.name.as_str(), "origin" | "upstream")
                            && !b.name.ends_with("/HEAD")
                            && (cp_br_q.is_empty()
                                || b.name.to_ascii_lowercase().contains(&cp_br_q))
                    })
                    .cloned()
                    .collect();
                cp_remote_all.sort_by_key(|b| branch_sort_key(&b.name));

                let cp_hist_n = git_ops::count_cherry_pick_history();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_w(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/cherry.svg",
                        icon_color: p.accent,
                        title: "Side-by-side cherry-pick".into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some(format!("Cherry-pick → ({sel_count})").into()),
                        primary_enabled: sel_count > 0 && !self.busy,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(6.0))
                                .child(pill_badge(format!("+{ahead} / -{behind}"), p.accent, p.accent_bg))
                                .when(cp_hist_n > 0, |d| d.child(pill_badge(format!("History: {cp_hist_n}"), p.text_sec, p.bg_elevated)))
                                .when(elapsed_ms > 0.0, |d| d.child(div().font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("{elapsed_ms:.0}ms"))))
                                .child(secondary_btn("cp_layout", if self.cp_stacked { "Side-by-side" } else { "Stacked" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.cp_stacked = !this.cp_stacked;
                                    cx.notify();
                                })))
                                .child(secondary_btn("cp_swap", "⇄ Swap", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    this.cp_selected.clear();
                                    this.load_cherry_pick_compare(tgt_swap.clone(), src_swap.clone(), HashSet::new());
                                    cx.notify();
                                })))
                                .into_any_element(),
                        ),
                    },
                    1020.0,
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(if self.cp_loading {
                        div().h(px(380.0)).flex().items_center().justify_center().text_size(px(FONT_SM)).text_color(rgb(p.text_muted)).child("Comparing branches & computing patch IDs…").into_any_element()
                    } else if let Some(ref err) = self.cp_error {
                        div().p(px(12.0)).rounded(px(R_MD)).bg(rgb(p.del_bg)).text_size(px(FONT_XS)).text_color(rgb(p.del_fg)).child(err.clone()).into_any_element()
                    } else {
                        let s_len = src_filtered.len();
                        let t_len = tgt_filtered.len();
                        div().h(px(400.0)).flex().when(self.cp_stacked, |d| d.flex_col()).gap(px(12.0))
                            // LEFT PANE: SOURCE
                            .child(
                                div().flex_1().min_w_0().h_full().rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().overflow_hidden()
                                    .child(
                                        div().px(px(10.0)).py(px(8.0)).bg(rgb(p.bg_panel)).border_b_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(6.0))
                                            .child(
                                                div().flex().items_center().justify_between().gap(px(6.0))
                                                    .child(
                                                        div().flex().items_center().gap(px(6.0))
                                                            .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child("SOURCE"))
                                                            .child(
                                                                div().id("cp_src_cycle").px(px(7.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.accent_bg)).border_1().border_color(rgb(p.accent))
                                                                    .font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.accent)).cursor_default()
                                                                    .flex().items_center().gap(px(4.0))
                                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                                        this.cp_branch_picker_side = if this.cp_branch_picker_side == Some(false) { None } else { Some(false) };
                                                                        if this.cp_branch_picker_side.is_some() {
                                                                            this.cp_br_search_input.update(cx, |i, cx| i.clear(cx));
                                                                            let fh = this.cp_br_search_input.read(cx).focus_handle.clone();
                                                                            fh.focus(window, cx);
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .child(src_name.clone())
                                                                    .child(icon("icons/chevron-down.svg", 10.0, p.accent)),
                                                            ),
                                                    )
                                                    .child(
                                                        div().flex().items_center().gap(px(4.0))
                                                            .child(
                                                                div().id("cp_miss_tog").px(px(6.0)).py(px(2.0)).rounded(px(R_SM))
                                                                    .bg(rgb(if missing_only { p.accent_bg } else { p.bg_elevated }))
                                                                    .border_1().border_color(rgb(if missing_only { p.accent } else { p.border_subtle }))
                                                                    .text_size(px(10.0)).text_color(rgb(if missing_only { p.accent } else { p.text_sec })).cursor_default()
                                                                    .on_click(cx.listener(|this, _, _, cx| { this.cp_missing_only = !this.cp_missing_only; cx.notify(); }))
                                                                    .child("Missing only"),
                                                            )
                                                            .child(
                                                                div().id("cp_sel_miss").px(px(6.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                                    .text_size(px(10.0)).text_color(rgb(p.text_sec)).cursor_default()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.cp_selected = missing_hashes.iter().cloned().collect();
                                                                        cx.notify();
                                                                    }))
                                                                    .child("Select missing"),
                                                            )
                                                            .child({
                                                                let range_list: Vec<String> = src_filtered.iter().map(|c| c.hash.clone()).collect();
                                                                div().id("cp_sel_rng").px(px(6.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                                    .text_size(px(10.0)).text_color(rgb(p.text_sec)).cursor_default()
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        let idxs: Vec<usize> = range_list.iter().enumerate().filter(|(_, h)| this.cp_selected.contains(*h)).map(|(i, _)| i).collect();
                                                                        if let (Some(&lo), Some(&hi)) = (idxs.first(), idxs.last()) {
                                                                            for h in &range_list[lo..=hi] { this.cp_selected.insert(h.clone()); }
                                                                            this.set_toast(format!("Selected range of {} commit(s)", hi - lo + 1), false);
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .child("Fill range")
                                                            }),
                                                    ),
                                            )
                                            .child(self.cp_src_filter_input.clone()),
                                    )
                                    .child(
                                        uniform_list(
                                            "cp_src_list",
                                            s_len,
                                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                                let p = this.palette;
                                                let all_src = &src_filtered;
                                                range.map(|ix| {
                                                    let c = &all_src[ix];
                                                    let checked = this.cp_selected.contains(&c.hash);
                                                    let sha = c.hash.clone();
                                                    let range_shas: Vec<String> = all_src.iter().map(|x| x.hash.clone()).collect();
                                                    let linked_tgt = if c.already_applied {
                                                        this.cp_compare_data.as_ref().and_then(|d| {
                                                            d.target_commits.iter().find(|t| t.subject == c.subject).map(|t| t.short_hash.clone())
                                                        })
                                                    } else {
                                                        None
                                                    };
                                                    div().id(("cpsrc", ix)).h(px(36.0)).w_full().px(px(10.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                        .bg(rgb(if checked { p.bg_selected } else { p.bg_canvas }))
                                                        .hover(|s| s.bg(rgb(if checked { p.bg_selected } else { p.bg_hover })))
                                                        .flex().items_center().justify_between().gap(px(8.0)).cursor_default()
                                                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                                            if ev.modifiers().shift {
                                                                if let Some(prev) = this.cp_last_clicked_ix {
                                                                    let lo = prev.min(ix);
                                                                    let hi = prev.max(ix).min(range_shas.len().saturating_sub(1));
                                                                    for h in &range_shas[lo..=hi] { this.cp_selected.insert(h.clone()); }
                                                                }
                                                            } else if !this.cp_selected.remove(&sha) {
                                                                this.cp_selected.insert(sha.clone());
                                                            }
                                                            this.cp_last_clicked_ix = Some(ix);
                                                            cx.notify();
                                                        }))
                                                        .child(
                                                            div().flex().items_center().gap(px(8.0)).flex_1().min_w_0()
                                                                .child(div().w(px(14.0)).h(px(14.0)).rounded(px(3.0)).flex_shrink_0()
                                                                    .bg(rgb(if checked { p.accent } else { p.bg_input }))
                                                                    .border_1().border_color(rgb(if checked { p.accent } else { p.border }))
                                                                    .flex().items_center().justify_center()
                                                                    .when(checked, |d| d.child(icon("icons/check.svg", 10.0, p.text_on_accent))))
                                                                .child(div().font_family("Cascadia Mono").text_size(px(10.5)).text_color(rgb(if c.already_applied { p.text_muted } else { p.accent })).child(c.short_hash.clone()))
                                                                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(FONT_XS)).text_color(rgb(if c.already_applied { p.text_muted } else { p.text_pri })).child(c.subject.clone())),
                                                        )
                                                        .child(
                                                            div().flex().items_center().gap(px(4.0)).flex_shrink_0()
                                                                .child({
                                                                    let sha_pv = c.hash.clone();
                                                                    let short_pv = c.short_hash.clone();
                                                                    div().id(("cppv", ix)).px(px(5.0)).py(px(1.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated))
                                                                        .text_size(px(9.5)).text_color(rgb(p.text_sec)).cursor_default()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            if let Some(ref repo) = this.repo_path {
                                                                                match git_ops::fetch_single_commit_diff_preview(repo, &sha_pv) {
                                                                                    Ok(txt) => this.cp_diff_preview = Some((short_pv.clone(), txt)),
                                                                                    Err(e) => this.show_error(e),
                                                                                }
                                                                            }
                                                                            cx.notify();
                                                                        }))
                                                                        .child("Diff")
                                                                })
                                                                .when(c.is_merge, |d| d.child(pill_badge("merge", p.mod_fg, p.mod_bg)))
                                                                .when(c.already_applied, |d| {
                                                                    let lbl = match linked_tgt {
                                                                        Some(tsh) => format!("applied → {tsh}"),
                                                                        None => "applied".to_string(),
                                                                    };
                                                                    d.child(pill_badge(lbl, p.add_fg, p.add_bg))
                                                                }),
                                                        )
                                                }).collect()
                                            }),
                                        )
                                        .track_scroll(&self.cp_src_scroll)
                                        .flex_1()
                                        .min_h_0(),
                                    ),
                            )
                            // RIGHT PANE: TARGET
                            .child(
                                div().flex_1().min_w_0().h_full().rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col().overflow_hidden()
                                    .child(
                                        div().px(px(10.0)).py(px(8.0)).bg(rgb(p.bg_panel)).border_b_1().border_color(rgb(p.border_subtle)).flex().flex_col().gap(px(6.0))
                                            .child(
                                                div().flex().items_center().justify_between().gap(px(6.0))
                                                    .child(
                                                        div().flex().items_center().gap(px(6.0))
                                                            .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child("TARGET"))
                                                            .child(
                                                                div().id("cp_tgt_cycle").px(px(7.0)).py(px(2.0)).rounded(px(R_SM)).bg(rgb(p.add_bg)).border_1().border_color(rgb(p.add_fg))
                                                                    .font_family("Cascadia Mono").text_size(px(11.0)).text_color(rgb(p.add_fg)).cursor_default()
                                                                    .flex().items_center().gap(px(4.0))
                                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                                        this.cp_branch_picker_side = if this.cp_branch_picker_side == Some(true) { None } else { Some(true) };
                                                                        if this.cp_branch_picker_side.is_some() {
                                                                            this.cp_br_search_input.update(cx, |i, cx| i.clear(cx));
                                                                            let fh = this.cp_br_search_input.read(cx).focus_handle.clone();
                                                                            fh.focus(window, cx);
                                                                        }
                                                                        cx.notify();
                                                                    }))
                                                                    .child(tgt_name.clone())
                                                                    .child(icon("icons/chevron-down.svg", 10.0, p.add_fg)),
                                                            ),
                                                    )
                                                    .child({
                                                        let origin_ref = format!("origin/{tgt_name}");
                                                        let has_origin = self.branches.iter().any(|b| b.name == origin_ref);
                                                        let src_cmp = src_name.clone();
                                                        div().flex().items_center().gap(px(6.0))
                                                            .when(has_origin, |d| {
                                                                let orig_b = origin_ref.clone();
                                                                let tgt_upd = tgt_name.clone();
                                                                let src_upd = src_cmp.clone();
                                                                d.child(secondary_btn("cp_cmp_orig", "origin", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.load_cherry_pick_compare(src_cmp.clone(), orig_b.clone(), HashSet::new());
                                                                    cx.notify();
                                                                })))
                                                                .child(secondary_btn("cp_upd_tgt", "Update", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                                    let t = tgt_upd.clone();
                                                                    let o = format!("origin/{t}");
                                                                    let s = src_upd.clone();
                                                                    this.modal = Some(Modal::ConfirmBulkAction {
                                                                        title: format!("Force-update '{t}'?"),
                                                                        description: format!("Fetch origin and move local branch '{t}' to match '{o}'. Any unpushed local commits on '{t}' will be detached."),
                                                                        confirm_label: format!("Update '{t}'"),
                                                                        action: BulkConfirmAction::ForceUpdateBranch {
                                                                            target: t,
                                                                            source: s,
                                                                            orig_ref: o,
                                                                        },
                                                                    });
                                                                    cx.notify();
                                                                })))
                                                            })
                                                            .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format!("{t_len} commits")))
                                                    }),
                                            )
                                            .child(self.cp_tgt_filter_input.clone()),
                                    )
                                    .child(
                                        uniform_list(
                                            "cp_tgt_list",
                                            t_len,
                                            cx.processor(move |this, range: std::ops::Range<usize>, _, _| {
                                                let p = this.palette;
                                                range.map(|ix| {
                                                    let c = &tgt_filtered[ix];
                                                    div().id(("cptgt", ix)).h(px(36.0)).w_full().px(px(10.0)).border_b_1().border_color(rgb(p.border_subtle))
                                                        .bg(rgb(if c.is_new { p.add_bg } else { p.bg_canvas }))
                                                        .flex().items_center().justify_between().gap(px(8.0))
                                                        .child(
                                                            div().flex().items_center().gap(px(8.0)).flex_1().min_w_0()
                                                                .child(div().font_family("Cascadia Mono").text_size(px(10.5)).text_color(rgb(p.accent)).child(c.short_hash.clone()))
                                                                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(c.subject.clone())),
                                                        )
                                                        .child(
                                                            div().flex().items_center().gap(px(6.0)).flex_shrink_0()
                                                                .when(c.is_new, |d| d.child(pill_badge("new", p.add_fg, p.bg_panel)))
                                                                .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(c.relative_time.clone())),
                                                        )
                                                }).collect()
                                            }),
                                        )
                                        .track_scroll(&self.cp_tgt_scroll)
                                        .flex_1()
                                        .min_h_0(),
                                    ),
                            )
                            .into_any_element()
                    })
                    .when_some(picker_side, |d, is_target| {
                        let mut rows: Vec<(bool, Option<String>, String)> = Vec::new();
                        if !cp_local_all.is_empty() {
                            rows.push((false, None, format!("LOCAL — recent first ({})", cp_local_all.len())));
                            for b in cp_local_all { rows.push((false, Some(b.name), String::new())); }
                        }
                        if !cp_remote_all.is_empty() {
                            rows.push((true, None, format!("REMOTE ({})", cp_remote_all.len())));
                            for b in cp_remote_all { rows.push((true, Some(b.name), String::new())); }
                        }
                        let total = rows.len();
                        let list_h = crate::popup_list::max_popup_height(self.config.window_height, 420.0, 210.0);
                        let row_h = 26.0_f32;
                        let vis_rows = ((list_h / row_h).floor() as usize).max(1);
                        let sb = crate::popup_list::render_popup_scrollbar_live(&self.cp_br_pop_scroll, total, vis_rows, list_h, &p);
                        let cur_src = src_name.clone();
                        let cur_tgt = tgt_name.clone();
                        d.child(
                            div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_overlay)).border_1().border_color(rgb(p.accent))
                                .flex().flex_col().gap(px(6.0))
                                .child(
                                    div().flex().items_center().justify_between().gap(px(8.0))
                                        .child(pill_badge(if is_target { "Pick TARGET branch" } else { "Pick SOURCE branch" }, if is_target { p.add_fg } else { p.accent }, if is_target { p.add_bg } else { p.accent_bg }))
                                        .when(is_target, |d2| {
                                            d2.child(secondary_btn("cp_bp_new", "+ New branch…", &p).h(px(22.0)).on_click(cx.listener(|this, _, window, cx| {
                                                this.cp_branch_picker_side = None;
                                                let fh = this.cp_new_branch_input.read(cx).focus_handle.clone();
                                                fh.focus(window, cx);
                                                this.set_toast("Type a new target branch name below and click New Target", false);
                                                cx.notify();
                                            })))
                                        })
                                        .child(div().id("cp_bp_x").text_size(px(11.0)).text_color(rgb(p.text_muted)).cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| { this.cp_branch_picker_side = None; cx.notify(); }))
                                            .child("Close")),
                                )
                                .child(self.cp_br_search_input.clone())
                                .child(
                                    div().flex().items_stretch().gap(px(4.0))
                                        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                                        .child(
                                            uniform_list(
                                                "cp_br_pop_list",
                                                total,
                                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                                    let p = this.palette;
                                                    range.map(|ix| {
                                                        let (is_rem, name_opt, hdr) = &rows[ix];
                                                        if let Some(bname) = name_opt.clone() {
                                                            let is_sel = if is_target { bname == cur_tgt } else { bname == cur_src };
                                                            let s_arg = if is_target { cur_src.clone() } else { bname.clone() };
                                                            let t_arg = if is_target { bname.clone() } else { cur_tgt.clone() };
                                                            let is_r = *is_rem;
                                                            div().id(("cpbp", ix)).h(px(row_h)).w_full().px(px(8.0)).rounded(px(R_SM))
                                                                .bg(if is_sel { rgb(p.bg_selected) } else { rgba(TRANSPARENT) })
                                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                                .flex().items_center().gap(px(6.0)).cursor_default()
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.cp_branch_picker_side = None;
                                                                    this.load_cherry_pick_compare(s_arg.clone(), t_arg.clone(), HashSet::new());
                                                                    cx.notify();
                                                                }))
                                                                .child(icon(if is_sel { "icons/check.svg" } else { "icons/branch.svg" }, 11.0, if is_r { p.accent } else { p.text_muted }))
                                                                .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(if is_r { p.accent } else { p.text_pri })).truncate().child(bname))
                                                        } else {
                                                            div().id(("cpbph", ix)).h(px(row_h)).w_full().px(px(6.0)).flex().items_center()
                                                                .text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted))
                                                                .child(hdr.clone())
                                                        }
                                                    }).collect()
                                                }),
                                            )
                                            .track_scroll(&self.cp_br_pop_scroll)
                                            .h(px(list_h))
                                            .flex_1(),
                                        )
                                        .when_some(sb, |d2, bar| d2.child(bar)),
                                ),
                        )
                    })
                    .when_some(self.cp_diff_preview.clone(), |d, (sh, body)| {
                        d.child(
                            div().id("cp_diff_preview_scroll").max_h(px(140.0)).overflow_y_scroll().p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                                .flex().flex_col().gap(px(3.0))
                                .child(div().flex().items_center().justify_between().text_size(px(10.0))
                                    .child(pill_badge(format!("Diff preview: {sh}"), p.accent, p.accent_bg))
                                    .child(div().id("cp_pv_x").px(px(4.0)).rounded(px(R_SM)).hover(|s| s.bg(rgb(p.bg_hover))).text_color(rgb(p.text_muted)).cursor_pointer().on_click(cx.listener(|this, _, _, cx| { this.cp_diff_preview = None; cx.notify(); })).child("×")))
                                .child(div().font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.text_sec)).child(body.lines().take(24).collect::<Vec<_>>().join("\n"))),
                        )
                    })
                    .child({
                        let merge_cnt = data_opt.as_ref().map(|d| d.source_commits.iter().filter(|c| self.cp_selected.contains(&c.hash) && c.is_merge).count()).unwrap_or(0);
                        let prog = if sel_count > 0 { oxide_core::service::format_conflict_progress(sel_count, data_opt.as_ref().map(|d| d.source_commits.len()).unwrap_or(sel_count)) } else { "0 of 0".to_string() };
                        let src_base = src_name.clone();
                        div().px(px(10.0)).py(px(6.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().items_center().justify_between().gap(px(8.0)).flex_wrap()
                            .child(
                                div().flex().items_center().gap(px(6.0)).text_size(px(10.5))
                                    .child(pill_badge(format!("Preview: {sel_count} commit(s)"), p.accent, p.accent_bg))
                                    .child(div().text_color(rgb(p.text_muted)).child(format!("Range {prog} · oldest → newest")))
                                    .when(merge_cnt > 0, |d| d.child(pill_badge(format!("{merge_cnt} merge (-m 1)"), p.mod_fg, p.mod_bg))),
                            )
                            .child(
                                div().flex().items_center().gap(px(6.0))
                                    .child(div().w(px(160.0)).child(self.cp_new_branch_input.clone()))
                                    .child(secondary_btn("cp_new_br", "New Target", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                        let nb = oxide_core::service::sanitize_branch_name(this.cp_new_branch_input.read(cx).value().trim());
                                        if nb.is_empty() {
                                            this.show_error("Enter a name for the new target branch.".to_string());
                                        } else if let Some(ref repo) = this.repo_path.clone() {
                                            let r2 = repo.clone();
                                            let nb2 = nb.clone();
                                            let base = this.cp_compare_data.as_ref().map(|d| d.target_branch.clone()).unwrap_or_else(|| src_base.clone());
                                            let src_re = src_base.clone();
                                            this.cp_new_branch_input.update(cx, |i, cx| i.clear(cx));
                                            this.run_write_action(WriteAction::CreateBranch, "Creating target branch…", move || {
                                                git_ops::run_git(&r2, &["branch", &nb2, &base])?;
                                                Ok(format!("Created target branch '{nb2}' from '{base}'"))
                                            }, false);
                                            this.load_cherry_pick_compare(src_re, nb, HashSet::new());
                                        }
                                        cx.notify();
                                    }))),
                            )
                    })
                    .child(
                        div().flex().items_center().justify_between().gap(px(10.0)).flex_wrap()
                            .child(
                                div().flex().items_center().gap(px(6.0))
                                    .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_sec)).child(format!("{sel_count} selected")))
                                    .child(
                                        div().id("cp_opt_x").px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                            .bg(rgb(if add_x { p.accent_bg } else { p.bg_panel }))
                                            .border_1().border_color(rgb(if add_x { p.accent } else { p.border_subtle }))
                                            .text_size(px(10.5)).text_color(rgb(if add_x { p.accent } else { p.text_sec })).cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| { this.cp_add_x = !this.cp_add_x; cx.notify(); }))
                                            .child("Add -x"),
                                    )
                                    .child(
                                        div().id("cp_opt_emp").px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                            .bg(rgb(if skip_empty { p.accent_bg } else { p.bg_panel }))
                                            .border_1().border_color(rgb(if skip_empty { p.accent } else { p.border_subtle }))
                                            .text_size(px(10.5)).text_color(rgb(if skip_empty { p.accent } else { p.text_sec })).cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| { this.cp_skip_empty = !this.cp_skip_empty; cx.notify(); }))
                                            .child("Skip empty"),
                                    )
                                    .child(
                                        div().id("cp_opt_sign").px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                            .bg(rgb(if self.cp_sign_commits { p.accent_bg } else { p.bg_panel }))
                                            .border_1().border_color(rgb(if self.cp_sign_commits { p.accent } else { p.border_subtle }))
                                            .text_size(px(10.5)).text_color(rgb(if self.cp_sign_commits { p.accent } else { p.text_sec })).cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| { this.cp_sign_commits = !this.cp_sign_commits; cx.notify(); }))
                                            .child("-S Sign"),
                                    )
                                    .child(
                                        div().id("cp_opt_nh").px(px(7.0)).py(px(3.0)).rounded(px(R_SM))
                                            .bg(rgb(if self.cp_no_verify { p.mod_bg } else { p.bg_panel }))
                                            .border_1().border_color(rgb(if self.cp_no_verify { p.mod_fg } else { p.border_subtle }))
                                            .text_size(px(10.5)).text_color(rgb(if self.cp_no_verify { p.mod_fg } else { p.text_sec })).cursor_default()
                                            .on_click(cx.listener(|this, _, _, cx| { this.cp_no_verify = !this.cp_no_verify; cx.notify(); }))
                                            .child("Skip hooks"),
                                    )
                                    .when(sel_count > 0, |d| {
                                        d.child(secondary_btn("cp_clr_bsk", "Clear basket", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                            this.cp_selected.clear();
                                            cx.notify();
                                        })))
                                    })
                                    .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child("Uses temporary worktree — current branch untouched")),
                            )
                            .child(
                                div().flex().items_center().gap(px(6.0))
                                    .when(has_undo, |d| {
                                        d.child(secondary_btn("cp_push_now", "Push now", &p).on_click(cx.listener(|this, _, _, cx| {
                                            this.do_push(false);
                                            cx.notify();
                                        })))
                                        .child(secondary_btn("cp_mk_pr", "Backport PR…", &p).on_click(cx.listener(|this, _, _, cx| {
                                            this.modal = Some(Modal::Backport);
                                            cx.notify();
                                        })))
                                        .child(secondary_btn("cp_undo", "Undo last", &p).on_click(cx.listener(|this, _, _, cx| {
                                            this.do_undo_last_cherry_pick();
                                            cx.notify();
                                        })))
                                    }),
                            ))
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_cherry_pick_basket(); cx.notify(); }); },
                    None,
                );
            }
            Modal::CodeSearch {
                query,
                hits,
                loading,
                error,
            } => {
                let count = hits.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/search.svg",
                        icon_color: p.accent,
                        title: format!("Search code ({count})").into(),
                        description: None,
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
                    vec![
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().child(self.code_search_input.clone()))
                            .child(
                                secondary_btn(
                                    "cs_scope",
                                    if self.code_search_ref.is_empty() {
                                        "Scope: Working".to_string()
                                    } else {
                                        format!("Scope: {}", self.code_search_ref)
                                    },
                                    &p,
                                )
                                .h(px(28.0))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut opts = vec![String::new(), "HEAD".to_string()];
                                        for b in &this.branches {
                                            if !b.is_remote
                                                && b.name != "HEAD"
                                                && !opts.contains(&b.name)
                                            {
                                                opts.push(b.name.clone());
                                            }
                                        }
                                        let idx = opts
                                            .iter()
                                            .position(|o| o == &this.code_search_ref)
                                            .unwrap_or(0);
                                        let next = opts[(idx + 1) % opts.len()].clone();
                                        this.code_search_at_head = next == "HEAD";
                                        this.code_search_ref = next;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                primary_btn("cs_go", "Search", true, &p).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.run_code_search(cx);
                                        cx.notify();
                                    },
                                )),
                            )
                            .into_any_element(),
                        div()
                            .h(px(340.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Searching repository…",
                                    "",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Search error",
                                    err,
                                    p.del_fg,
                                    &p,
                                )
                            } else if query.is_empty() {
                                render_diff_empty_state(
                                    "icons/search.svg",
                                    "Search code across tracked files",
                                    "Type a symbol or string and press Enter (git grep -n -I -F).",
                                    p.text_muted,
                                    &p,
                                )
                            } else if hits.is_empty() {
                                render_diff_empty_state(
                                    "icons/search.svg",
                                    "No matches found",
                                    &format!("No matches for \"{query}\"."),
                                    p.text_muted,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .children(hits.into_iter().take(12).enumerate().map(
                                        |(ix, hit)| {
                                            let p_open = hit.path.clone();
                                            let ln = hit.line;
                                            div()
                                                .id(("cshit", ix))
                                                .h(px(28.0))
                                                .w_full()
                                                .px(px(10.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .cursor_default()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(ref repo) = this.repo_path {
                                                        let full = repo.join(&p_open);
                                                        match git_ops::open_in_editor_at_line(
                                                            &full,
                                                            &this.config.editor,
                                                            ln,
                                                        ) {
                                                            Ok(()) => this.set_toast(
                                                                format!("Opened {p_open}:{ln}"),
                                                                false,
                                                            ),
                                                            Err(e) => this.show_error(e),
                                                        }
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .w(px(210.0))
                                                        .flex_shrink_0()
                                                        .font_family("Cascadia Mono")
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(p.accent))
                                                        .truncate()
                                                        .child(format!("{}:{ln}", hit.path)),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .font_family("Cascadia Mono")
                                                        .text_size(px(11.0))
                                                        .text_color(rgb(p.text_sec))
                                                        .truncate()
                                                        .child(hit.snippet),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::SshSigning { status } => {
                let first_key = status.ssh_keys.first().cloned();
                let signing_on = status.signing_enabled;
                let key_for_sign = first_key
                    .as_ref()
                    .map(|(n, _)| format!("~/.ssh/{n}"))
                    .unwrap_or_default();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Form,
                        icon_path: "icons/code.svg",
                        icon_color: p.accent,
                        title: "SSH keys & commit signing".into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(8.0))
                                .child(pill_badge(
                                    if status.agent_detected { "ssh-agent running" } else { "ssh-agent not running" },
                                    if status.agent_detected { p.add_fg } else { p.mod_fg },
                                    if status.agent_detected { p.add_bg } else { p.mod_bg },
                                ))
                                .child(secondary_btn("ssh_gen", "Generate ed25519 key", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let email = if this.local_email.is_empty() { "oxidegit@local".to_string() } else { this.local_email.clone() };
                                    this.run_write_action(WriteAction::AddSshKey, "Generating SSH key…", move || {
                                        let p = git_ops::generate_ssh_ed25519(&email)?;
                                        Ok(format!("SSH key ready: {}", p.display()))
                                    }, false);
                                    this.open_ssh_signing_modal();
                                    cx.notify();
                                })))
                                .into_any_element(),
                        ),
                    },
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(
                                div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().flex_col().gap(px(6.0))
                            .child(div().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child(format!("DETECTED SSH KEYS ({})", status.ssh_keys.len())))
                            .child(if status.ssh_keys.is_empty() {
                                div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No .pub keys found in ~/.ssh. Click Generate ed25519 Key below.").into_any_element()
                            } else {
                                div().flex().flex_col().gap(px(4.0)).children(status.ssh_keys.into_iter().take(5).enumerate().map(|(ix, (name, pubkey))| {
                                    let pk_copy = pubkey.clone();
                                    let pk_gh = pubkey;
                                    let title_gh = format!("OxideGit-{name}");
                                    div().flex().items_center().justify_between().gap(px(8.0))
                                        .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(name))
                                        .child(div().flex().gap(px(6.0))
                                            .child(secondary_btn(("sshcp", ix), "Copy", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(pk_copy.clone()));
                                                this.set_toast("Copied public SSH key", false);
                                                cx.notify();
                                            })))
                                            .child(secondary_btn(("sshgh", ix), "Add to GitHub", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                let (host_opt, tok_opt) = this.active_auth();
                                                if let Some(tok) = tok_opt {
                                                    let host = host_opt.unwrap_or_else(|| "github.com".to_string());
                                                    let t = title_gh.clone();
                                                    let pk = pk_gh.clone();
                                                    this.run_write_action(WriteAction::AddSshKey, "Adding SSH key to GitHub…", move || {
                                                        github::add_ssh_key(&host, &tok, &t, &pk)?;
                                                        Ok("Added SSH key to GitHub account".to_string())
                                                    }, false);
                                                } else {
                                                    this.show_error("Sign in to GitHub first.".to_string());
                                                }
                                                cx.notify();
                                            }))))
                                })).into_any_element()
                            }),
                    )
                    .child(
                        div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().items_center().justify_between().gap(px(8.0))
                            .child(
                                div().flex().flex_col().gap(px(2.0))
                                    .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(if signing_on { "Commit signing: Enabled" } else { "Commit signing: Disabled" }))
                                    .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child(format!("Format: {} · Key: {}", status.signing_format, if status.signing_key.is_empty() { "unset" } else { &status.signing_key }))),
                            )
                            .child(secondary_btn("sign_tog", if signing_on { "Disable Signing" } else { "Enable SSH Signing" }, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(repo) = this.repo_path.clone() {
                                    let k = key_for_sign.clone();
                                    let next = !signing_on;
                                    this.run_write_action(WriteAction::SaveRepoIdentity, "Updating signing config…", move || {
                                        git_ops::set_commit_signing(&repo, next, "ssh", &k)?;
                                        Ok(if next { "Enabled SSH commit signing" } else { "Disabled commit signing" }.to_string())
                                    }, false);
                                    this.open_ssh_signing_modal();
                                }
                                cx.notify();
                            }))))
                            .into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::GitConfig { entries, aliases } => {
                let alias_count = aliases.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Form,
                        icon_path: "icons/settings.svg",
                        icon_color: p.accent,
                        title: "Git config & aliases".into(),
                        description: None,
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
                    vec![
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(SPACE_3))
                            .child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_panel))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text_muted))
                                            .child(format!("ALIASES ({alias_count})")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .w(px(140.0))
                                                    .child(self.alias_name_input.clone()),
                                            )
                                            .child(
                                                div().flex_1().child(self.alias_cmd_input.clone()),
                                            )
                                            .child(
                                                primary_btn("al_add", "Save Alias", true, &p)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        if let Some(ref repo) = this.repo_path {
                                                            let n = this
                                                                .alias_name_input
                                                                .read(cx)
                                                                .value()
                                                                .trim()
                                                                .to_string();
                                                            let c = this
                                                                .alias_cmd_input
                                                                .read(cx)
                                                                .value()
                                                                .trim()
                                                                .to_string();
                                                            match git_ops::set_git_alias(
                                                                repo, &n, &c,
                                                            ) {
                                                                Ok(()) => {
                                                                    this.alias_name_input
                                                                        .update(cx, |i, cx| {
                                                                            i.clear(cx)
                                                                        });
                                                                    this.alias_cmd_input
                                                                        .update(cx, |i, cx| {
                                                                            i.clear(cx)
                                                                        });
                                                                    this.set_toast(
                                                                        format!(
                                                                            "Saved alias '{n}'"
                                                                        ),
                                                                        false,
                                                                    );
                                                                    this.open_git_config_modal();
                                                                }
                                                                Err(e) => this.show_error(e),
                                                            }
                                                        }
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .children(aliases.into_iter().take(6).enumerate().map(
                                        |(ix, (k, v))| {
                                            let k_del = k.clone();
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(pill_badge(k, p.accent, p.accent_bg))
                                                        .child(
                                                            div()
                                                                .font_family("Cascadia Mono")
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_sec))
                                                                .truncate()
                                                                .child(v),
                                                        ),
                                                )
                                                .child(
                                                    secondary_btn(("aldel", ix), "Remove", &p)
                                                        .h(px(22.0))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                if let Some(ref repo) =
                                                                    this.repo_path
                                                                {
                                                                    let _ =
                                                                        git_ops::remove_git_alias(
                                                                            repo, &k_del,
                                                                        );
                                                                    this.open_git_config_modal();
                                                                }
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_canvas))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text_muted))
                                            .child(format!(
                                                "LOCAL REPO CONFIG ({})",
                                                entries.len()
                                            )),
                                    )
                                    .children(entries.into_iter().take(10).map(|(k, v)| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.0))
                                            .child(
                                                div()
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(p.text_sec))
                                                    .child(k),
                                            )
                                            .child(
                                                div()
                                                    .font_family("Cascadia Mono")
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(p.text_pri))
                                                    .truncate()
                                                    .child(v),
                                            )
                                    })),
                            )
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::Releases {
                items,
                loading,
                error,
            } => {
                let count = items.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/tag.svg",
                        icon_color: p.accent,
                        title: format!("GitHub releases ({count})").into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Refresh".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div()
                            .h(px(340.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Loading releases…",
                                    "",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Cannot load releases",
                                    err,
                                    p.mod_fg,
                                    &p,
                                )
                            } else if count == 0 {
                                render_diff_empty_state(
                                    "icons/tag.svg",
                                    "No releases found",
                                    "Publish a release on GitHub to see it here.",
                                    p.text_muted,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .children(items.into_iter().take(12).enumerate().map(
                                        |(i, rel)| {
                                            let url = rel.html_url.clone();
                                            let title = rel
                                                .name
                                                .filter(|s| !s.is_empty())
                                                .unwrap_or_else(|| rel.tag_name.clone());
                                            let date = rel
                                                .published_at
                                                .unwrap_or_default()
                                                .chars()
                                                .take(10)
                                                .collect::<String>();
                                            div()
                                                .id(("relr", i))
                                                .h(px(44.0))
                                                .w_full()
                                                .px(px(12.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(pill_badge(
                                                            rel.tag_name,
                                                            p.accent,
                                                            p.accent_bg,
                                                        ))
                                                        .when(rel.draft, |d| {
                                                            d.child(pill_badge(
                                                                "Draft",
                                                                p.text_muted,
                                                                p.bg_elevated,
                                                            ))
                                                        })
                                                        .when(rel.prerelease, |d| {
                                                            d.child(pill_badge(
                                                                "Pre", p.mod_fg, p.mod_bg,
                                                            ))
                                                        })
                                                        .child(
                                                            div()
                                                                .text_size(px(FONT_XS))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rgb(p.text_pri))
                                                                .truncate()
                                                                .child(title),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family("Cascadia Mono")
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(p.text_muted))
                                                                .child(date),
                                                        ),
                                                )
                                                .child(
                                                    secondary_btn(("relo", i), "Open", &p)
                                                        .h(px(22.0))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, _| {
                                                                if let Err(e) =
                                                                    git_ops::open_url(&url)
                                                                {
                                                                    this.show_error(e);
                                                                }
                                                            },
                                                        )),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.open_releases_modal();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::BranchDiff { base, head } => {
                let local_brs: Vec<String> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_remote)
                    .map(|b| b.name.clone())
                    .take(8)
                    .collect();
                let commits = self.branch_diff_commits.clone();
                let paths = self.branch_diff_paths.clone();
                let loading = self.branch_diff_loading;
                let title =
                    oxide_core::service::format_branch_compare_title(&base, &head, commits.len());
                let b_swap = base.clone();
                let h_swap = head.clone();
                let b_cp = base.clone();
                let h_cp = head.clone();
                let mut report = format!("{title}\n");
                for (s, m) in &commits {
                    report.push_str(&format!("- {s} {m}\n"));
                }
                if !paths.is_empty() {
                    report.push_str(&format!("\nChanged files ({}):\n", paths.len()));
                    for fp in paths.iter().take(30) {
                        report.push_str(&format!("  {fp}\n"));
                    }
                }
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let commits_n = commits.len();
                let paths_n = paths.len();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/file-diff.svg",
                        icon_color: p.accent,
                        title: title.into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(secondary_btn("cmp_swap", "Swap", &p).h(px(26.0)).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_branch_diff_modal(h_swap.clone(), b_swap.clone());
                                        cx.notify();
                                    }),
                                ))
                                .child(secondary_btn("cmp_copy", "Copy", &p).h(px(26.0)).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            report.clone(),
                                        ));
                                        this.set_toast("Copied branch diff summary", false);
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    secondary_btn("cmp_cp", "Cherry-pick →", &p)
                                        .h(px(26.0))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.modal = None;
                                            this.load_cherry_pick_compare(
                                                h_cp.clone(),
                                                b_cp.clone(),
                                                HashSet::new(),
                                            );
                                            cx.notify();
                                        })),
                                )
                                .into_any_element(),
                        ),
                    },
                    vec![
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.text_muted))
                                    .child("Base:"),
                            )
                            .children(local_brs.iter().enumerate().map(|(ix, bn)| {
                                let active = *bn == base;
                                let nb = bn.clone();
                                let hd = head.clone();
                                div()
                                    .id(("cmpb", ix))
                                    .px(px(6.0))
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
                                        this.open_branch_diff_modal(nb.clone(), hd.clone());
                                        cx.notify();
                                    }))
                                    .child(bn.clone())
                            }))
                            .into_any_element(),
                        div()
                            .text_size(px(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_sec))
                            .child(format!("Commits ({commits_n})"))
                            .into_any_element(),
                        div()
                            .id("bd_commits_scroll")
                            .max_h(px(150.0))
                            .overflow_y_scroll()
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .child(if loading {
                                div()
                                    .p(px(10.0))
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child("Loading branch diff…")
                                    .into_any_element()
                            } else if commits.is_empty() {
                                div()
                                    .p(px(10.0))
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child("No unique commits in this range.")
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .children(commits.into_iter().take(8).enumerate().map(
                                        |(i, (sha, subj))| {
                                            div()
                                                .id(("cmpc", i))
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .text_size(px(11.0))
                                                .child(
                                                    div()
                                                        .font_family("Cascadia Mono")
                                                        .text_color(rgb(p.accent))
                                                        .child(sha),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(rgb(p.text_pri))
                                                        .truncate()
                                                        .child(subj),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element(),
                        div()
                            .text_size(px(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_sec))
                            .child(format!("Changed files ({paths_n})"))
                            .into_any_element(),
                        div()
                            .id("bd_paths_scroll")
                            .max_h(px(140.0))
                            .overflow_y_scroll()
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .children(paths.into_iter().take(10).enumerate().map(|(i, fp)| {
                                div()
                                    .id(("cmpf", i))
                                    .px(px(10.0))
                                    .py(px(3.0))
                                    .border_b_1()
                                    .border_color(rgb(p.border_subtle))
                                    .font_family("Cascadia Mono")
                                    .text_size(px(10.5))
                                    .text_color(rgb(p.text_sec))
                                    .truncate()
                                    .child(fp)
                            }))
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::AiAsk {
                context_label,
                context_text,
                show_prompt_preview,
            } => {
                let lbl_ok = context_label.clone();
                let txt_ok = context_text.clone();
                let lbl_tog = context_label.clone();
                let txt_tog = context_text.clone();
                let preview_text = if show_prompt_preview {
                    let (redacted, n) =
                        oxide_core::ai::redact_secrets(&oxide_core::ai::compress_diff_for_prompt(
                            &context_text,
                            oxide_core::ai::MAX_DIFF_PROMPT_CHARS,
                        ));
                    Some(format!(
                        "({n} secret(s) redacted before sending)\n\n{redacted}"
                    ))
                } else {
                    None
                };
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let mut ask_body: Vec<gpui::AnyElement> =
                    vec![self.ai_ask_input.clone().into_any_element()];
                if let Some(prev) = preview_text {
                    ask_body.push(
                        div()
                            .id("aia_prev_scroll")
                            .max_h(px(180.0))
                            .overflow_y_scroll()
                            .p(px(8.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .font_family("Cascadia Mono")
                            .text_size(px(10.5))
                            .text_color(rgb(p.text_sec))
                            .whitespace_normal()
                            .child(prev)
                            .into_any_element(),
                    );
                }
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Form,
                        icon_path: "icons/sparkles.svg",
                        icon_color: p.accent,
                        title: format!("Ask AI — {context_label}").into(),
                        description: Some(format!(
                            "Ask about risks, edge cases, intent, or how to test this change.  ·  {}",
                            oxide_core::ai::format_token_cost_badge(
                                self.config.ai.provider,
                                &self.config.ai.effective_model(false),
                                &context_text,
                            )
                        ).into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Ask AI".into()),
                        primary_enabled: !self.ai_busy,
                        extra_footer_left: Some(
                            secondary_btn("aia_prev", if show_prompt_preview { "Hide prompt" } else { "Preview exact prompt" }, &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = Some(Modal::AiAsk {
                                    context_label: lbl_tog.clone(),
                                    context_text: txt_tog.clone(),
                                    show_prompt_preview: !show_prompt_preview,
                                });
                                cx.notify();
                            })).into_any_element(),
                        ),
                    },
                    ask_body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.do_ai_ask_submit(lbl_ok.clone(), txt_ok.clone(), cx); }); },
                    None,
                );
            }
            Modal::AiConfirmPostPrComment { pr_number, body } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let post_body = body.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/sparkles.svg",
                        icon_color: p.accent,
                        title: format!("Post AI comment to PR #{pr_number}?").into(),
                        description: Some("Review the exact comment text before posting to GitHub. Nothing has been posted yet.".into()),
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Post comment".into()),
                        primary_enabled: true,
                        extra_footer_left: Some(pill_badge("AI", p.accent, p.accent_bg).into_any_element()),
                    },
                    vec![div()
                        .id("aipr_prev_scroll")
                        .p(px(10.0))
                        .rounded(px(R_MD))
                        .bg(rgb(p.bg_panel))
                        .border_1()
                        .border_color(rgb(p.border_subtle))
                        .font_family("Cascadia Mono")
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_pri))
                        .whitespace_normal()
                        .child(body)
                        .into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            if let (Some(gh), (_, Some(tok))) = (this.github_remote.clone(), this.active_auth()) {
                                let b = post_body.clone();
                                this.run_write_action(
                                    WriteAction::PostPrComment,
                                    "Posting AI review comment…",
                                    move || {
                                        github::post_pr_comment(&gh, &tok, pr_number, &b)?;
                                        Ok(format!("Posted AI review comment to PR #{pr_number}"))
                                    },
                                    false,
                                );
                                this.modal = None;
                                this.pending_root_focus = true;
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::AiSplitCommits { groups } => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let has_undo = self.last_split_prev_staged.is_some();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/sparkles.svg",
                        icon_color: p.accent,
                        title: "AI commit splitter".into(),
                        description: Some("Preview each proposed group below. Clicking Stage & prefill only updates staging (1-step Undo available) and never commits.".into()),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(6.0))
                                .child(pill_badge("AI", p.accent, p.accent_bg))
                                .when(has_undo, |d| {
                                    d.child(secondary_btn("aisp_undo", "Undo last split", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_last_split_commit();
                                        cx.notify();
                                    })))
                                })
                                .into_any_element(),
                        ),
                    },
                    vec![
                        div().id("aisp_scroll").max_h(px((max_h - 150.0).max(200.0))).overflow_y_scroll().flex().flex_col().gap(px(8.0))
                            .children(groups.into_iter().enumerate().map(|(ix, g)| {
                                let msg_ok = g.message.clone();
                                let files_ok: Vec<String> = g
                                    .files
                                    .iter()
                                    .filter(|f| {
                                        oxide_core::ai::is_safe_repo_relative_path(f)
                                            && !oxide_core::ai::is_excluded_diff_path(f)
                                    })
                                    .cloned()
                                    .collect();
                                div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().flex_col().gap(px(6.0))
                                    .child(
                                        div().flex().items_center().justify_between().gap(px(8.0))
                                            .child(div().text_size(px(FONT_XS + 0.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(g.message))
                                            .child(primary_btn(("aisp_go", ix), "Stage & prefill", !files_ok.is_empty(), &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(repo) = this.repo_path.clone() {
                                                    let prev_staged: Vec<String> = this.status.staged.iter().map(|e| e.path.clone()).collect();
                                                    let f_stage = files_ok.clone();
                                                    // CORR-04: surface unstage/stage failures instead of showing a false success toast.
                                                    if !prev_staged.is_empty() {
                                                        if let Err(e) = git_ops::unstage_files_bulk(&repo, &prev_staged) {
                                                            this.show_error(format!("Failed unstaging current files: {e}"));
                                                            cx.notify();
                                                            return;
                                                        }
                                                    }
                                                    if let Err(e) = git_ops::stage_files_bulk(&repo, &f_stage) {
                                                        if !prev_staged.is_empty() {
                                                            let _ = git_ops::stage_files_bulk(&repo, &prev_staged);
                                                        }
                                                        this.show_error(format!("Failed staging split group: {e}"));
                                                        cx.notify();
                                                        return;
                                                    }
                                                    this.last_split_prev_staged = Some(prev_staged);
                                                    this.commit_summary_input.update(cx, |i, cx| i.set_value(msg_ok.clone(), cx));
                                                    this.save_current_draft(cx);
                                                    this.modal = None;
                                                    this.active_tab = ActiveTab::Changes;
                                                    this.apply_refresh(
                                                        RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR),
                                                        true,
                                                    );
                                                    this.set_toast(format!("Staged {} file(s) and prefilled commit message (Undo available in AI menu)", f_stage.len()), false);
                                                }
                                                cx.notify();
                                            }))),
                                    )
                                    .child(
                                        div().flex().flex_col().gap(px(2.0)).font_family("Cascadia Mono").text_size(px(10.5)).text_color(rgb(p.text_sec))
                                            .children(g.files.into_iter().map(|f| div().child(format!("• {f}")))),
                                    )
                            })).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::RemoveFilesFromCommit {
                commit_hash,
                commit_short,
                paths,
                is_head,
                amend_head,
                keep_in_worktree,
                source_label,
            } => {
                let n = paths.len();
                let word = if n == 1 { "file" } else { "files" };
                let ch_ok = commit_hash.clone();
                let paths_ok = paths.clone();
                let ch_m1 = commit_hash.clone();
                let cs_m1 = commit_short.clone();
                let p_m1 = paths.clone();
                let sl_m1 = source_label.clone();
                let ch_m2 = commit_hash.clone();
                let cs_m2 = commit_short.clone();
                let p_m2 = paths.clone();
                let sl_m2 = source_label.clone();
                let ch_k = commit_hash.clone();
                let cs_k = commit_short.clone();
                let p_k = paths.clone();
                let sl_k = source_label.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: format!("Remove {n} {word} from {source_label}").into(),
                        description: Some(
                            if amend_head {
                                "Amends HEAD in place. If already pushed, you will need Force Push (--force-with-lease)."
                            } else {
                                "Creates a new commit that restores modified files from the parent commit and removes newly added ones — safe for pushed PRs with no force-push."
                            }.into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some(format!("Remove {n} {word}").into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(div().flex().flex_wrap().gap(px(6.0))
                                    .child(
                                        secondary_btn("rmfc_mode_new", if !amend_head { "● New commit (PR-safe)" } else { "New commit (PR-safe)" }, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = Some(Modal::RemoveFilesFromCommit {
                                        commit_hash: ch_m1.clone(),
                                        commit_short: cs_m1.clone(),
                                        paths: p_m1.clone(),
                                        is_head,
                                        amend_head: false,
                                        keep_in_worktree,
                                        source_label: sl_m1.clone(),
                                    });
                                    cx.notify();
                                })),
                            )
                            .when(is_head, |d| {
                                d.child(
                                    secondary_btn("rmfc_mode_amend", if amend_head { "● Amend HEAD commit" } else { "Amend HEAD commit" }, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = Some(Modal::RemoveFilesFromCommit {
                                            commit_hash: ch_m2.clone(),
                                            commit_short: cs_m2.clone(),
                                            paths: p_m2.clone(),
                                            is_head,
                                            amend_head: true,
                                            keep_in_worktree,
                                            source_label: sl_m2.clone(),
                                        });
                                        cx.notify();
                                    })),
                                )
                            }),
                    )
                    .child(
                        div().id("rmfc_keep").flex().items_center().gap(px(7.0)).cursor_default()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = Some(Modal::RemoveFilesFromCommit {
                                    commit_hash: ch_k.clone(),
                                    commit_short: cs_k.clone(),
                                    paths: p_k.clone(),
                                    is_head,
                                    amend_head,
                                    keep_in_worktree: !keep_in_worktree,
                                    source_label: sl_k.clone(),
                                });
                                cx.notify();
                            }))
                            .child(
                                div().w(px(14.0)).h(px(14.0)).rounded(px(3.0))
                                    .bg(rgb(if keep_in_worktree { p.accent } else { p.bg_input }))
                                    .border_1().border_color(rgb(if keep_in_worktree { p.accent } else { p.border }))
                                    .flex().items_center().justify_center()
                                    .when(keep_in_worktree, |d| d.child(icon("icons/check.svg", 9.0, p.text_on_accent))),
                            )
                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child("Keep local file copies in working tree (recommended)")),
                    )
                    .child(
                        div().id("rmfc_files").max_h(px(160.0)).overflow_y_scroll().p(px(8.0)).rounded(px(R_MD))
                            .bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().flex_col().gap(px(3.0)).font_family("Cascadia Mono").text_size(px(10.5)).text_color(rgb(p.text_pri))
                            .children(paths.into_iter().map(|fp| div().child(format!("• {fp}")))),
                    )
                    .into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            if let Some(repo) = this.repo_path.clone() {
                                let h = ch_ok.clone();
                                let ps = paths_ok.clone();
                                this.modal = None;
                                this.pending_root_focus = true;
                                this.run_write_action(
                                    WriteAction::RemoveFilesFromCommit,
                                    "Removing files from commit…",
                                    move || git_ops::remove_files_from_commit(&repo, &h, &ps, amend_head, keep_in_worktree),
                                    false,
                                );
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::AiResult {
                title,
                subtitle,
                content,
                pr_number,
                error_actions,
                is_review,
            } => {
                let is_loading = Self::is_ai_loading_placeholder(&content);
                let loading_msg = content
                    .strip_prefix("__AI_LOADING__:")
                    .unwrap_or("Waiting for AI response…")
                    .to_string();
                let elapsed_s = self
                    .ai_started_at
                    .map(|t| t.elapsed().as_secs())
                    .unwrap_or(self.ai_last_elapsed_sec);
                let cp_txt = content.clone();
                let pr_post_txt = content.clone();
                let findings = if is_review && !is_loading {
                    oxide_core::ai::parse_review_findings(&content)
                } else {
                    Vec::new()
                };
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/sparkles.svg",
                        icon_color: p.accent,
                        title: title.into(),
                        description: Some(subtitle.into()),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: if is_loading { "Hide".into() } else { "Close".into() },
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(pill_badge("AI", p.accent, p.accent_bg).into_any_element()),
                    },
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(
                                div().flex().flex_wrap().items_center().justify_end().gap(px(6.0))
                                    .when(self.ai_busy, |d| {
                                        d.child(danger_btn("air_cancel", "Cancel", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_ai_request(cx);
                                })))
                            })
                            .when_some(pr_number.filter(|_| !is_loading), |d, pr_n| {
                                d.child(primary_btn("air_post_pr", "Post as PR comment", !self.ai_busy, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    let body = format!("### Automated AI Review\n\n{pr_post_txt}");
                                    this.modal = Some(Modal::AiConfirmPostPrComment { pr_number: pr_n, body });
                                    cx.notify();
                                })))
                            })
                            .when(!self.ai_last_prompt_preview.is_empty(), |d| {
                                d.child(secondary_btn("air_prev_prompt", if self.ai_result_show_prompt { "Hide prompt" } else { "Preview prompt" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.ai_result_show_prompt = !this.ai_result_show_prompt;
                                    cx.notify();
                                })))
                            })
                            .when(!is_loading, |d| {
                                d.child(secondary_btn("air_not_helpful", "Not helpful", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.ai_not_helpful_count += 1;
                                    this.modal = None;
                                    this.set_toast("Marked not helpful (stored locally, nothing sent).", false);
                                    cx.notify();
                                })))
                            })
                            .when_some(if is_loading { None } else { oxide_core::ai::extract_first_code_block(&content) }, |d, fix_code| {
                                d.child(secondary_btn("air_copy_fix", "Copy fix", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(fix_code.clone()));
                                    this.set_toast("Copied suggested code fix to clipboard", false);
                                    cx.notify();
                                })))
                            })
                            .when(!is_loading, |d| {
                                d.child(secondary_btn("air_copy", "Copy", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(cp_txt.clone()));
                                    this.set_toast("Copied AI result to clipboard", false);
                                    cx.notify();
                                })))
                                .child(secondary_btn("air_close", "Dismiss", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })))
                            }))
                    .when(self.ai_result_show_prompt && !self.ai_last_prompt_preview.is_empty(), |d| {
                        let prev = self.ai_last_prompt_preview.clone();
                        d.child(
                            div()
                                .id("air_prompt_prev")
                                .max_h(px(140.0))
                                .overflow_y_scroll()
                                .p(px(8.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.accent))
                                .font_family("Cascadia Mono")
                                .text_size(px(10.0))
                                .text_color(rgb(p.text_sec))
                                .whitespace_normal()
                                .child(prev),
                        )
                    })
                    .when(!error_actions.is_empty(), |d| {
                        d.child(
                            div().flex().flex_wrap().items_center().gap(px(6.0))
                                .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("Quick fixes:"))
                                .children(error_actions.into_iter().enumerate().map(|(ix, act)| {
                                    secondary_btn(("air_fix", ix), act.label(), &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = None;
                                        match act {
                                            oxide_core::ai::SafeErrorAction::CheckIndexLock => {
                                                if let Some(ref r) = this.repo_path {
                                                    if let Some((_, age_secs)) = git_ops::detect_index_lock(r) {
                                                        this.modal = Some(Modal::ConfirmRemoveIndexLock { age_secs });
                                                    } else {
                                                        this.set_toast("No .git/index.lock found", false);
                                                    }
                                                }
                                            }
                                            oxide_core::ai::SafeErrorAction::PullWithRebase => {
                                                this.do_pull_rebase();
                                            }
                                            oxide_core::ai::SafeErrorAction::ManageAccounts => {
                                                this.modal = Some(Modal::Accounts);
                                                this.refresh_detected_identity();
                                            }
                                            oxide_core::ai::SafeErrorAction::OpenAiSettings => {
                                                this.settings_category = SettingsCategory::Ai;
                                                this.open_settings_modal(cx);
                                            }
                                            oxide_core::ai::SafeErrorAction::ViewChanges => {
                                                this.active_tab = ActiveTab::Changes;
                                            }
                                        }
                                        cx.notify();
                                    }))
                                })),
                        )
                    })
                    .child(if is_loading && content.starts_with("__AI_LOADING__:") {
                        let bar_pos = self.motion.busy_bar_progress(Instant::now(), self.effective_reduced_motion());
                        div()
                            .py(px(36.0))
                            .px(px(20.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(12.0))
                            .child(icon("icons/sparkles.svg", 22.0, p.accent))
                            .child(
                                div()
                                    .text_size(px(FONT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_pri))
                                    .child(loading_msg),
                            )
                            .child(
                                div()
                                    .w(px(240.0))
                                    .h(px(3.0))
                                    .rounded(px(2.0))
                                    .bg(rgb(p.bg_elevated))
                                    .overflow_hidden()
                                    .relative()
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left(px(bar_pos * 180.0))
                                            .w(px(72.0))
                                            .h(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(rgb(p.accent)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.text_muted))
                                    .child(format!(
                                        "Elapsed: {}s — results will appear here automatically. Click Cancel to stop.",
                                        elapsed_s
                                    )),
                            )
                            .into_any_element()
                    } else if !findings.is_empty() {
                        div()
                            .id("air_findings_scroll")
                            .max_h(px((max_h - 170.0).max(200.0)))
                            .overflow_y_scroll()
                            .flex().flex_col().gap(px(6.0))
                            .children(findings.into_iter().map(|f| {
                                let (fg, bg) = match f.severity.as_str() {
                                    "Bug" | "Security" => (p.del_fg, p.del_bg),
                                    "Risk" => (p.mod_fg, p.mod_bg),
                                    "Style" => (p.accent, p.accent_bg),
                                    _ => (p.text_sec, p.bg_elevated),
                                };
                                div().p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().items_start().gap(px(8.0))
                                    .child(pill_badge(f.severity, fg, bg))
                                    .child(div().flex_1().min_w_0().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).whitespace_normal().child(f.text))
                            }))
                            .into_any_element()
                    } else {
                        div()
                            .id("air_body_scroll")
                            .max_h(px((max_h - 170.0).max(200.0)))
                            .overflow_y_scroll()
                            .p(px(12.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .text_size(px(FONT_XS + 0.5))
                            .font_family("Cascadia Mono")
                            .text_color(rgb(p.text_pri))
                            .whitespace_normal()
                            .child(content)
                            .into_any_element()
                    }).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::FilePreview { rel_path, content } => {
                let kind = oxide_core::service::detect_preview_kind(&rel_path);
                let is_csv = matches!(kind, Some(oxide_core::service::PreviewKind::Csv));
                let is_pdf = matches!(kind, Some(oxide_core::service::PreviewKind::Pdf));
                let full_pdf_path = self
                    .repo_path
                    .as_ref()
                    .map(|r| r.join(&rel_path).to_string_lossy().into_owned())
                    .unwrap_or_default();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let body_el = if is_pdf {
                    let size_lbl = self
                        .repo_path
                        .as_ref()
                        .and_then(|r| std::fs::metadata(r.join(&rel_path)).ok())
                        .map(|m| oxide_core::service::format_bytes_human(m.len()))
                        .unwrap_or_else(|| "Unknown size".to_string());
                    div().p(px(24.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                        .flex().flex_col().items_center().gap(px(10.0))
                        .child(icon("icons/file-diff.svg", 32.0, p.accent))
                        .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("PDF document · {size_lbl}")))
                        .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Binary PDF files open in your default Windows PDF viewer for crisp rendering."))
                        .child(primary_btn("fpv_pdf_open", "Open externally", !full_pdf_path.is_empty(), &p).on_click(cx.listener(move |this, _, _, cx| {
                            if let Err(e) = git_ops::open_local_file(std::path::Path::new(&full_pdf_path)) {
                                this.show_error(e);
                            } else {
                                this.set_toast("Opened PDF in external viewer", false);
                            }
                            cx.notify();
                        })))
                        .into_any_element()
                } else if is_csv {
                    let (rows, cols) = oxide_core::service::count_csv_columns_and_rows(&content);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_wrap()
                                .child(pill_badge(format!("{rows} rows"), p.accent, p.accent_bg))
                                .children(
                                    cols.into_iter()
                                        .take(10)
                                        .map(|c| pill_badge(c, p.text_sec, p.bg_elevated)),
                                ),
                        )
                        .child(
                            div()
                                .id("fpv_csv_scroll")
                                .max_h(px(280.0))
                                .overflow_y_scroll()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .font_family("Cascadia Mono")
                                .text_size(px(11.0))
                                .text_color(rgb(p.text_sec))
                                .child(content.lines().take(200).collect::<Vec<_>>().join("\n")),
                        )
                        .into_any_element()
                } else {
                    let toc = oxide_core::service::extract_markdown_toc(&content);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .when(!toc.is_empty(), |d| {
                            d.child(
                                div()
                                    .p(px(8.0))
                                    .rounded(px(R_MD))
                                    .bg(rgb(p.bg_panel))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.text_muted))
                                            .child("Outline"),
                                    )
                                    .children(toc.into_iter().take(8).map(|(lvl, title)| {
                                        div()
                                            .pl(px(((lvl - 1) * 10) as f32))
                                            .text_size(px(11.0))
                                            .text_color(rgb(p.accent))
                                            .child(title)
                                    })),
                            )
                        })
                        .child(
                            div()
                                .id("fpv_txt_scroll")
                                .max_h(px(260.0))
                                .overflow_y_scroll()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .font_family("Cascadia Mono")
                                .text_size(px(11.0))
                                .text_color(rgb(p.text_sec))
                                .child(content.lines().take(200).collect::<Vec<_>>().join("\n")),
                        )
                        .into_any_element()
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/code.svg",
                        icon_color: p.accent,
                        title: format!("Preview: {rel_path}").into(),
                        description: None,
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
                    vec![body_el],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::SecurityAlerts {
                items,
                loading,
                error,
            } => {
                let count = items.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                let copy_btn = if !items.is_empty() {
                    let txt = items
                        .iter()
                        .map(|a| format!("[{}] {} — {}", a.severity, a.package, a.summary))
                        .collect::<Vec<_>>()
                        .join("\n");
                    Some(
                        secondary_btn("sec_copy", "Copy summary", &p)
                            .h(px(26.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(txt.clone()));
                                this.set_toast("Copied security alerts summary", false);
                                cx.notify();
                            }))
                            .into_any_element(),
                    )
                } else {
                    None
                };
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/alert.svg",
                        icon_color: p.del_fg,
                        title: format!("Security alerts ({count})").into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Refresh".into()),
                        primary_enabled: true,
                        extra_footer_left: copy_btn,
                    },
                    vec![
                        div()
                            .h(px(340.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Loading Dependabot alerts…",
                                    "",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Cannot load security alerts",
                                    err,
                                    p.mod_fg,
                                    &p,
                                )
                            } else if count == 0 {
                                render_diff_empty_state(
                                    "icons/check-circle.svg",
                                    "No open security alerts",
                                    "Dependabot reports zero open vulnerabilities!",
                                    p.add_fg,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .children(items.into_iter().take(12).enumerate().map(
                                        |(i, al)| {
                                            let url = al.html_url.clone();
                                            let (fg, bg) = if al.severity == "critical"
                                                || al.severity == "high"
                                            {
                                                (p.del_fg, p.del_bg)
                                            } else {
                                                (p.mod_fg, p.mod_bg)
                                            };
                                            div()
                                                .id(("secr", i))
                                                .h(px(44.0))
                                                .w_full()
                                                .px(px(12.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(pill_badge(al.severity, fg, bg))
                                                        .child(
                                                            div()
                                                                .font_family("Cascadia Mono")
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.accent))
                                                                .child(al.package),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(FONT_XS))
                                                                .text_color(rgb(p.text_pri))
                                                                .truncate()
                                                                .child(al.summary),
                                                        ),
                                                )
                                                .child(
                                                    secondary_btn(("seco", i), "Open", &p)
                                                        .h(px(22.0))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, _| {
                                                                if let Err(e) =
                                                                    git_ops::open_url(&url)
                                                                {
                                                                    this.show_error(e);
                                                                }
                                                            },
                                                        )),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.open_security_alerts_modal();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::Issues {
                items,
                loading,
                error,
            } => {
                let count = items.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/alert.svg",
                        icon_color: p.accent,
                        title: format!("GitHub issues ({count})").into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Refresh".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div()
                            .h(px(340.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(if loading {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "Loading open issues…",
                                    "",
                                    p.accent,
                                    &p,
                                )
                            } else if let Some(err) = error {
                                render_diff_empty_state(
                                    "icons/alert.svg",
                                    "Cannot load issues",
                                    err,
                                    p.mod_fg,
                                    &p,
                                )
                            } else if count == 0 {
                                render_diff_empty_state(
                                    "icons/check-circle.svg",
                                    "No open issues",
                                    "Everything is clear on GitHub!",
                                    p.add_fg,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .children(items.into_iter().take(12).enumerate().map(
                                        |(i, iss)| {
                                            let url = iss.html_url.clone();
                                            div()
                                                .id(("issr", i))
                                                .h(px(44.0))
                                                .w_full()
                                                .px(px(12.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(pill_badge(
                                                            format!("#{}", iss.number),
                                                            p.accent,
                                                            p.accent_bg,
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_size(px(FONT_XS))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rgb(p.text_pri))
                                                                .truncate()
                                                                .child(iss.title),
                                                        )
                                                        .children(
                                                            iss.labels.into_iter().take(2).map(
                                                                |lb| {
                                                                    pill_badge(
                                                                        lb.name,
                                                                        p.text_sec,
                                                                        p.bg_elevated,
                                                                    )
                                                                },
                                                            ),
                                                        ),
                                                )
                                                .child(
                                                    secondary_btn(("isso", i), "Open", &p)
                                                        .h(px(22.0))
                                                        .on_click(cx.listener(
                                                            move |this, _, _, _| {
                                                                if let Err(e) =
                                                                    git_ops::open_url(&url)
                                                                {
                                                                    this.show_error(e);
                                                                }
                                                            },
                                                        )),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.open_issues_modal();
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::FinishFeature => {
                let br = self.status.branch.clone();
                let dirty = self.status.total_changes();
                let ahead = self.status.ahead;
                let has_rem = !self.remotes.is_empty();
                let is_main = matches!(br.as_str(), "main" | "master");
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let mut ff_body: Vec<gpui::AnyElement> = Vec::new();
                if is_main {
                    ff_body.push(div().p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).text_size(px(FONT_XS)).text_color(rgb(p.mod_fg)).child("You are on the default branch. Switch to a feature branch to open a PR or clean up.").into_any_element());
                }
                ff_body.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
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
                                                .text_size(px(FONT_XS))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_pri))
                                                .child("1. Push branch to remote"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(p.text_muted))
                                                .child(if !has_rem {
                                                    "No remote configured"
                                                } else if ahead == 0 {
                                                    "Already up to date with remote"
                                                } else {
                                                    "Upload your committed changes"
                                                }),
                                        ),
                                )
                                .child(
                                    secondary_btn(
                                        "ff_push",
                                        if ahead > 0 { "Push now" } else { "Push" },
                                        &p,
                                    )
                                    .h(px(26.0))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.modal = None;
                                            this.pending_root_focus = true;
                                            this.do_push(false);
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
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
                                                .text_size(px(FONT_XS))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_pri))
                                                .child("2. Open pull request"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(p.text_muted))
                                                .child("Pre-fills PR title from your branch name"),
                                        ),
                                )
                                .child(
                                    primary_btn("ff_pr", "Create PR…", !is_main, &p)
                                        .h(px(26.0))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_create_pr_modal(cx);
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .p(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_panel))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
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
                                                .text_size(px(FONT_XS))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_pri))
                                                .child("3. Clean up merged branches"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgb(p.text_muted))
                                                .child("Safely removes merged local branches (-d)"),
                                        ),
                                )
                                .child(
                                    secondary_btn("ff_cln", "Branch cleanup…", &p)
                                        .h(px(26.0))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_branch_cleanup_modal();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .into_any_element(),
                );
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/check-circle.svg",
                        icon_color: p.add_fg,
                        title: "Finish a feature".into(),
                        description: Some(format!("Current branch: {br} · {dirty} uncommitted file(s) · {ahead} unpushed commit(s).").into()),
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
                    ff_body,
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::Notifications => {
                let count = self.notifications.len();
                let list = self.notifications.clone();
                let show_log = self.notifications_show_log;
                let logs = if show_log {
                    self.timing.recent(24)
                } else {
                    Vec::new()
                };
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/bell.svg",
                        icon_color: p.accent,
                        title: if show_log {
                            "Activity & timing log".into()
                        } else {
                            format!("Notification center ({count})").into()
                        },
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("nt_tab_nt")
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(R_SM))
                                        .cursor_default()
                                        .bg(rgb(if !show_log {
                                            p.accent_bg
                                        } else {
                                            p.bg_elevated
                                        }))
                                        .border_1()
                                        .border_color(rgb(if !show_log {
                                            p.accent
                                        } else {
                                            p.border_subtle
                                        }))
                                        .text_size(px(11.0))
                                        .font_weight(if !show_log {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(if !show_log {
                                            p.accent
                                        } else {
                                            p.text_sec
                                        }))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.notifications_show_log = false;
                                            cx.notify();
                                        }))
                                        .child("Alerts"),
                                )
                                .child(
                                    div()
                                        .id("nt_tab_log")
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(R_SM))
                                        .cursor_default()
                                        .bg(rgb(if show_log { p.accent_bg } else { p.bg_elevated }))
                                        .border_1()
                                        .border_color(rgb(if show_log {
                                            p.accent
                                        } else {
                                            p.border_subtle
                                        }))
                                        .text_size(px(11.0))
                                        .font_weight(if show_log {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(if show_log {
                                            p.accent
                                        } else {
                                            p.text_sec
                                        }))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.notifications_show_log = true;
                                            cx.notify();
                                        }))
                                        .child("Log"),
                                )
                                .when(show_log && !logs.is_empty(), |d| {
                                    let dump = logs
                                        .iter()
                                        .map(|e| {
                                            format!(
                                                "{:.1}ms [{}] {} ({} items{})",
                                                e.duration_ms,
                                                e.backend,
                                                e.op,
                                                e.items,
                                                if e.cache_hit { ", cache" } else { "" }
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    d.child(
                                        secondary_btn("nt_log_copy", "Copy log", &p)
                                            .h(px(26.0))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(
                                                    gpui::ClipboardItem::new_string(dump.clone()),
                                                );
                                                this.set_toast("Copied timing log", false);
                                                cx.notify();
                                            })),
                                    )
                                })
                                .when(!show_log && self.github_remote.is_some(), |d| {
                                    d.child(
                                        secondary_btn("nt_gh", "Check GitHub", &p)
                                            .h(px(26.0))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let (host, tok_opt) = this.active_auth();
                                                if let Some(tok) = tok_opt {
                                                    let h = host.unwrap_or_else(|| {
                                                        "github.com".to_string()
                                                    });
                                                    this.run_write_action(
                                                        WriteAction::OptimizeSpeed,
                                                        "Checking GitHub notifications…",
                                                        move || {
                                                            let items =
                                                                github::list_user_notifications(
                                                                    &h, &tok,
                                                                )?;
                                                            Ok(format!(
                                                                "{} unread GitHub notification(s)",
                                                                items.len()
                                                            ))
                                                        },
                                                        false,
                                                    );
                                                } else {
                                                    this.show_error(
                                                        "Sign in to GitHub first.".to_string(),
                                                    );
                                                }
                                                cx.notify();
                                            })),
                                    )
                                })
                                .when(show_log || count > 0, |d| {
                                    d.child(
                                        secondary_btn("nt_clear", "Clear all", &p)
                                            .h(px(26.0))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if show_log {
                                                    this.timing.clear();
                                                } else {
                                                    this.notifications.clear();
                                                    this.unread_notif_count = 0;
                                                }
                                                cx.notify();
                                            })),
                                    )
                                })
                                .into_any_element(),
                        ),
                    },
                    vec![if show_log {
                        div()
                            .h(px(320.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_canvas))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(if logs.is_empty() {
                                render_diff_empty_state(
                                    "icons/clock.svg",
                                    "No timing entries yet",
                                    "Git and UI background operations appear here automatically.",
                                    p.text_muted,
                                    &p,
                                )
                            } else {
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .when(self.busy && !self.busy_label.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .px(px(12.0))
                                                .py(px(6.0))
                                                .bg(rgb(p.accent_bg))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_size(px(FONT_XS))
                                                .child(
                                                    div().text_color(rgb(p.accent)).child(format!(
                                                        "Running: {}",
                                                        self.busy_label
                                                    )),
                                                )
                                                .when(self.history_loading, |d2| {
                                                    d2.child(
                                                        danger_btn(
                                                            "nt_cancel_hist",
                                                            "Cancel History",
                                                            &p,
                                                        )
                                                        .h(px(20.0))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.history_cancel
                                                                .store(true, Ordering::Relaxed);
                                                            this.history_loading = false;
                                                            cx.notify();
                                                        })),
                                                    )
                                                }),
                                        )
                                    })
                                    .children(logs.into_iter().take(12).enumerate().map(
                                        |(ix, e)| {
                                            div()
                                                .id(("tlog", ix))
                                                .px(px(12.0))
                                                .py(px(5.0))
                                                .border_b_1()
                                                .border_color(rgb(p.border_subtle))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .font_family("Cascadia Mono")
                                                .text_size(px(10.5))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(pill_badge(
                                                            e.backend,
                                                            p.text_sec,
                                                            p.bg_elevated,
                                                        ))
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_color(rgb(p.text_pri))
                                                                .child(e.op),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .flex_shrink_0()
                                                        .when(e.cache_hit, |d| {
                                                            d.child(pill_badge(
                                                                "cache", p.add_fg, p.add_bg,
                                                            ))
                                                        })
                                                        .child(
                                                            div()
                                                                .text_color(rgb(p.text_muted))
                                                                .child(format!(
                                                                    "{} items",
                                                                    e.items
                                                                )),
                                                        )
                                                        .child(
                                                            div().text_color(rgb(p.accent)).child(
                                                                format!("{:.1}ms", e.duration_ms),
                                                            ),
                                                        ),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .into_any_element()
                    } else {
                        div().h(px(320.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).overflow_hidden().flex().flex_col().child(
                            if list.is_empty() {
                                render_diff_empty_state("icons/check-circle.svg", "No notifications yet", "Past toasts, background fetches, and errors will appear here.", p.text_muted, &p)
                            } else {
                                div().flex_1().overflow_hidden().flex().flex_col().children(list.into_iter().take(12).enumerate().map(|(ix, entry)| {
                                    let cp = match &entry.detail {
                                        Some(d) => format!("{}\n{d}", entry.message),
                                        None => entry.message.clone(),
                                    };
                                    let accent = entry.kind.accent(&p);
                                    let acts = entry.actions.clone();
                                    div().id(("ntrow", ix)).px(px(12.0)).py(px(8.0)).border_b_1().border_color(rgb(p.border_subtle))
                                        .flex().items_start().justify_between().gap(px(10.0))
                                        .child(
                                            div().flex().items_start().gap(px(8.0)).flex_1().min_w_0()
                                                .child(div().pt(px(2.0)).child(icon(entry.kind.icon(), 13.0, accent)))
                                                .child(
                                                    div().flex().flex_col().gap(px(2.0)).flex_1().min_w_0()
                                                        .child(div().flex().items_center().gap(px(6.0))
                                                            .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(accent)).child(entry.kind.label()))
                                                            .when(entry.repeat_count > 1, |d| d.child(pill_badge(format!("×{}", entry.repeat_count), p.text_sec, p.bg_elevated)))
                                                            .child(div().text_size(px(10.0)).text_color(rgb(p.text_muted)).child(format_relative_time(entry.ts))))
                                                        .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).truncate().child(entry.message))
                                                        .when_some(entry.detail, |d, h| d.child(div().text_size(px(10.0)).text_color(rgb(p.text_sec)).truncate().child(h))),
                                                ),
                                        )
                                        .child(
                                            div().flex().items_center().gap(px(4.0)).flex_shrink_0()
                                                .children(acts.into_iter().take(2).enumerate().map(|(ai, act)| match act {
                                                    ToastAction::Undo(u) => secondary_btn(("ntact", ix * 10 + ai), "Undo", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = None;
                                                        this.run_undo_action(u.clone());
                                                        cx.notify();
                                                    })).into_any_element(),
                                                    ToastAction::RestoreBranch { repo, branch, sha } => secondary_btn(("ntact", ix * 10 + ai), "Restore branch", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = None;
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
                                                    ToastAction::RetryFetch => secondary_btn(("ntact", ix * 10 + ai), "Retry", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.modal = None;
                                                        this.do_fetch();
                                                        cx.notify();
                                                    })).into_any_element(),
                                                    ToastAction::Pull => secondary_btn(("ntact", ix * 10 + ai), "Pull", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.modal = None;
                                                        this.do_pull();
                                                        cx.notify();
                                                    })).into_any_element(),
                                                    ToastAction::ViewChanges => secondary_btn(("ntact", ix * 10 + ai), "View", &p).h(px(22.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.modal = None;
                                                        this.active_tab = ActiveTab::History;
                                                        cx.notify();
                                                    })).into_any_element(),
                                                    ToastAction::CopyDetails => {
                                                        let cp2 = cp.clone();
                                                        secondary_btn(("ntact", ix * 10 + ai), "Copy details", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(cp2.clone()));
                                                            this.push_toast(ToastKind::Info, "Copied details to clipboard", None, Vec::new());
                                                            cx.notify();
                                                        })).into_any_element()
                                                    }
                                                }))
                                                .when(entry.kind == ToastKind::Error && self.config.ai.is_enabled(), |dd| {
                                                    let err_cp = cp.clone();
                                                    dd.child(
                                                        secondary_btn(("ntai", ix), "Explain", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                            this.modal = None;
                                                            this.do_ai_explain_error(err_cp.clone(), cx);
                                                        })),
                                                    )
                                                }),
                                        )
                                })).into_any_element()
                            },
                        ).into_any_element()
                    }],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    |_, _| {},
                    None,
                );
            }
            Modal::About => {
                let cfg_path = AppConfig::config_path()
                    .to_string_lossy()
                    .replace('\\', "/");
                let cfg_copy = cfg_path.clone();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "OxideGit".into(),
                        description: Some(format!("v{} · Windows Native", env!("CARGO_PKG_VERSION")).into()),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(6.0))
                                .child(secondary_btn("ab_keys", "Keyboard shortcuts", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = Some(Modal::ShortcutCheatSheet);
                                    cx.notify();
                                })))
                                .child(secondary_btn("ab_whats_new", "What's new", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = Some(Modal::WhatsNew);
                                    cx.notify();
                                })))
                                .into_any_element(),
                        ),
                    },
                    vec![div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                        .flex().flex_col().gap(px(4.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_sec))
                        .child("UI: GPUI 0.3.0 (120 FPS hardware-accelerated)")
                        .child("Core: oxide-core (pure Rust, zero UI / zero C deps)")
                        .child("Git: gix 0.91.0 (read paths) + git CLI (write safety)")
                        .child("License: MIT / Apache-2.0 compatible crates")
                        .child(
                            div().pt(px(2.0)).flex().items_center().justify_between().gap(px(6.0))
                                .child(div().flex_1().min_w_0().font_family("Cascadia Mono").text_size(px(10.0)).text_color(rgb(p.text_muted)).truncate().child(format!("Config: {cfg_path}")))
                                .child(secondary_btn("ab_copy_cfg", "Copy", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(cfg_copy.clone()));
                                    this.set_toast("Copied config path", false);
                                    cx.notify();
                                })))
                                .child(secondary_btn("ab_open_logs", "Logs", &p).h(px(20.0)).on_click(cx.listener(|this, _, _, cx| {
                                    let lp = git_ops::error_log_path();
                                    if let Some(dir) = lp.parent() {
                                        let _ = std::fs::create_dir_all(dir);
                                        git_ops::open_in_explorer(dir);
                                    }
                                    this.set_toast("Opened OxideGit logs folder", false);
                                    cx.notify();
                                })))
                                .child(secondary_btn("ab_chk_upd", "Check & update", &p).h(px(20.0)).on_click(cx.listener(|this, _, _, cx| {
                                    this.run_write_action(WriteAction::OptimizeSpeed, "Checking OxideGit releases…", move || {
                                        let cur_ver = concat!("v", env!("CARGO_PKG_VERSION"));
                                        match github::check_oxide_update("Surajsinghpawar/oxide-git-v2", cur_ver, false)? {
                                            Some((tag, url, is_pre)) => {
                                                let ch = if is_pre { "beta" } else { "stable" };
                                                // If a verified win64 zip + .sha256 exists, offer 1-click staging when invoked via updater.
                                                if let Ok(raw) = github::fetch_releases_json("Surajsinghpawar/oxide-git-v2")
                                                    && let Ok(Some(asset)) = oxide_core::updater::select_update_asset(&raw, cur_ver, false)
                                                    && let Ok(cur_exe) = std::env::current_exe()
                                                {
                                                    let _ = oxide_core::updater::download_verify_and_stage_update(&asset, &cur_exe)
                                                        .map_err(|e| format!("Verified update staging failed: {e}"))?;
                                                    return Ok(format!("Verified {tag} ({ch}) staged — close OxideGit to finish updating."));
                                                }
                                                Ok(format!("New {ch} release available: {tag} — {url}"))
                                            }
                                            None => Ok(format!("OxideGit {cur_ver} is up to date!")),
                                        }
                                    }, false);
                                    cx.notify();
                                }))),
                        ).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::WhatsNew => {
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/check-circle.svg",
                        icon_color: p.accent,
                        title: format!("What's new in OxideGit v{}", env!("CARGO_PKG_VERSION")).into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Got it".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(8.0))
                                .child(pill_badge(concat!("v", env!("CARGO_PKG_VERSION")), p.accent, p.accent_bg))
                                .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("Tip: press Ctrl+K anytime for commands, @ branches, # commits, / files."))
                                .into_any_element(),
                        ),
                    },
                    vec![
                        div().flex().flex_col().gap(px(6.0)).p(px(12.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .text_size(px(FONT_XS)).text_color(rgb(p.text_sec))
                            .child("• Customizable theme accent colors: Blue, Violet, Emerald, Teal, Amber, and Rose.")
                            .child("• Smooth, non-blocking Settings -> AI assistant with independent scroll panes.")
                            .child("• Sleek two-pulse indeterminate progress rail beneath the toolbar.")
                            .child("• Phase 14 security, data-safety, AI, and supply-chain hardening across core & app.")
                            .child("• Major speedups: 100k status ~251 ms, 200k History first page ~34 ms (26 MB RAM).")
                            .child("• Clickable PR base branch picker, AI setup guard, and open PR tab count badge.")
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::FirstRunTour { step } => {
                let steps: [(&str, &str); 4] = [
                    (
                        "1. Welcome & Multi-Repo Tabs",
                        "Open or clone repositories from the top-left picker. Keep multiple repos open in the tab strip below the toolbar, and switch instantly.",
                    ),
                    (
                        "2. Stage, Diff & Safe Commits",
                        "Use Checkboxes, Ctrl/Shift-click, or Ctrl+A for bulk staging. Discard always creates a recoverable backup you can Undo anytime.",
                    ),
                    (
                        "3. History, Cherry-pick & Conflicts",
                        "Browse 200k+ commits smoothly with Mine / 7d / -S pickaxe filters, signed commit badges, side-by-side cherry-pick, and 3-way conflict resolution.",
                    ),
                    (
                        "4. Command Palette & Smart Tooltips",
                        "Press Ctrl+K for instant fuzzy actions (> actions, @ branches, # commits, / files). Hover any button for plain-language tooltips with live counts.",
                    ),
                ];
                let idx = (step as usize).min(steps.len() - 1);
                let (title, body) = steps[idx];
                let is_last = idx + 1 == steps.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/info.svg",
                        icon_color: p.accent,
                        title: title.into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Skip tour".into(),
                        primary_label: Some(if is_last {
                            "Finish".into()
                        } else {
                            "Next".into()
                        }),
                        primary_enabled: true,
                        extra_footer_left: Some(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(pill_badge(
                                    format!("Step {} of {}", idx + 1, steps.len()),
                                    p.accent,
                                    p.accent_bg,
                                ))
                                .when(idx > 0, |d| {
                                    d.child(
                                        secondary_btn("ft_back", "Back", &p).h(px(26.0)).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.modal = Some(Modal::FirstRunTour {
                                                    step: (idx - 1) as u8,
                                                });
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                                .when(is_last, |d| {
                                    d.child(
                                        secondary_btn("ft_keys", "Shortcuts (Ctrl+/)", &p)
                                            .h(px(26.0))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.config.tour_completed = true;
                                                this.config.save();
                                                this.modal = Some(Modal::ShortcutCheatSheet);
                                                cx.notify();
                                            })),
                                    )
                                })
                                .into_any_element(),
                        ),
                    },
                    vec![
                        div()
                            .p(px(14.0))
                            .rounded(px(R_MD))
                            .bg(rgb(p.bg_panel))
                            .border_1()
                            .border_color(rgb(p.border_subtle))
                            .text_size(px(FONT_SM))
                            .line_height(px(20.0))
                            .text_color(rgb(p.text_sec))
                            .child(body)
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.config.tour_completed = true;
                            this.config.save();
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.config.tour_completed = true;
                            this.config.save();
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_ok.update(cx, |this, cx| {
                            if is_last {
                                this.config.tour_completed = true;
                                this.config.save();
                                this.modal = None;
                                this.pending_root_focus = true;
                            } else {
                                this.modal = Some(Modal::FirstRunTour {
                                    step: (idx + 1) as u8,
                                });
                            }
                            cx.notify();
                        });
                    },
                    None,
                );
            }
            Modal::UndoTimeline => {
                let backups: Vec<_> = self
                    .discard_backup_stack
                    .iter()
                    .rev()
                    .take(8)
                    .cloned()
                    .collect();
                let notes: Vec<_> = self.notifications.iter().take(10).cloned().collect();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/undo.svg",
                        icon_color: p.accent,
                        title: "Undo timeline & recovery".into(),
                        description: None,
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: Some(
                            secondary_btn("ut_reflog", "Open reflog…", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                this.open_reflog_modal();
                                cx.notify();
                            })).into_any_element(),
                        ),
                    },
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child({
                                let lock_age = self.index_lock_age_secs;
                        div().px(px(10.0)).py(px(6.0)).rounded(px(R_MD)).bg(rgb(if lock_age.is_some() { p.mod_bg } else { p.bg_panel })).border_1().border_color(rgb(if lock_age.is_some() { p.mod_fg } else { p.border_subtle }))
                            .flex().items_center().justify_between().gap(px(8.0))
                            .child(div().text_size(px(11.0)).text_color(rgb(if lock_age.is_some() { p.mod_fg } else { p.text_muted })).child(match lock_age {
                                Some(age) => format!("index.lock present ({age}s old) — remove only if no Git process is running."),
                                None => "No stale index.lock detected.".to_string(),
                            }))
                            .when_some(lock_age, |d, age_secs| {
                                d.child(secondary_btn("ut_rm_lock", "Remove lock…", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = Some(Modal::ConfirmRemoveIndexLock { age_secs });
                                    cx.notify();
                                })))
                            })
                    })
                    .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child(format!("Recoverable Discard Snapshots ({})", backups.len())))
                    .child(
                        div().id("ut_backups_scroll").max_h(px(180.0)).overflow_y_scroll().rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle))
                            .flex().flex_col()
                            .child(if backups.is_empty() {
                                div().p(px(12.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No discarded file snapshots yet. Discarding uncommitted files automatically saves a backup here.").into_any_element()
                            } else {
                                div().flex().flex_col().children(backups.into_iter().enumerate().map(|(i, (repo, rel_path, backup))| {
                                    let r2 = repo.clone();
                                    let rp2 = rel_path.clone();
                                    let b2 = backup.clone();
                                    div().id(("utb", i)).px(px(10.0)).py(px(6.0)).border_b_1().border_color(rgb(p.border_subtle))
                                        .flex().items_center().justify_between().gap(px(8.0))
                                        .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(rel_path))
                                        .child(secondary_btn(("utr", i), "Restore", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                            this.run_undo_action(UndoAction::RestoreDiscard { repo: r2.clone(), rel_path: rp2.clone(), backup: b2.clone() });
                                            this.modal = None;
                                            cx.notify();
                                        })))
                                })).into_any_element()
                            }),
                    )
                    .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("Recent Actions"))
                    .when(!self.deleted_branches_stack.is_empty(), |d| {
                        let dels: Vec<_> = self.deleted_branches_stack.iter().rev().take(4).cloned().collect();
                        d.child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child(format!("Deleted Branches ({})", dels.len())))
                            .child(div().rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).flex().flex_col()
                                .children(dels.into_iter().enumerate().map(|(i, (repo, br, sha))| {
                                    let short_s: String = sha.chars().take(7).collect();
                                    let br_c = br.clone();
                                    div().id(("utbr", i)).px(px(10.0)).py(px(5.0)).border_b_1().border_color(rgb(p.border_subtle))
                                        .flex().items_center().justify_between().gap(px(8.0))
                                        .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(format!("{br} ({short_s})")))
                                        .child(secondary_btn(("utbrr", i), "Restore", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                            let r2 = repo.clone();
                                            let b2 = br_c.clone();
                                            let s2 = sha.clone();
                                            this.deleted_branches_stack.retain(|(_, nb, _)| nb != &b2);
                                            this.run_write_action(WriteAction::CreateBranchAt, "Restoring branch…", move || {
                                                git_ops::restore_branch_at_sha(&r2, &b2, &s2)?;
                                                Ok(format!("Restored branch '{b2}'"))
                                            }, false);
                                            this.modal = None;
                                            cx.notify();
                                        })))
                                })))
                    })
                    .child(
                        div().id("ut_notes_scroll").max_h(px(160.0)).overflow_y_scroll().rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().flex_col()
                            .children(notes.into_iter().enumerate().map(|(i, n)| {
                                div().id(("utn", i)).px(px(10.0)).py(px(4.0)).border_b_1().border_color(rgb(p.border_subtle))
                                    .text_size(px(11.0))
                                    .text_color(rgb(if n.kind == ToastKind::Error { p.del_fg } else { p.text_sec }))
                                    .truncate()
                                    .child(n.message)
                            })))
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::Backport => {
                let release_branches: Vec<String> = self
                    .branches
                    .iter()
                    .filter(|b| !b.is_remote)
                    .map(|b| b.name.clone())
                    .take(10)
                    .collect();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Medium,
                        kind: DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: p.accent,
                        title: "Backport to release branch".into(),
                        description: Some("Opens the safe side-by-side cherry-pick view (temporary worktree) targeting your chosen release branch so uncommitted changes stay untouched.".into()),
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
                    vec![
                        div().flex().items_center().gap(px(6.0)).flex_wrap()
                            .children(release_branches.into_iter().enumerate().map(|(ix, br)| {
                                let b2 = br.clone();
                                secondary_btn(("bpbr", ix), br, &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    this.modal = None;
                                    let src = this.status.branch.clone();
                                    this.load_cherry_pick_compare(src, b2.clone(), HashSet::new());
                                    cx.notify();
                                }))
                            }))
                            .into_any_element(),
                    ],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::Actions {
                runs,
                loading,
                error,
            } => {
                let count = runs.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Picker,
                        icon_path: "icons/play.svg",
                        icon_color: p.accent,
                        title: format!("GitHub Actions ({count})").into(),
                        description: Some("Recent workflow runs.".into()),
                        primary_tone: DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Close".into(),
                        primary_label: Some("Refresh".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div().h(px(380.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).overflow_hidden().flex().flex_col().child(
                            if loading {
                                render_diff_empty_state("icons/clock.svg", "Loading workflow runs…", "", p.accent, &p)
                            } else if let Some(err) = error {
                                render_diff_empty_state("icons/alert.svg", "Cannot load Actions runs", err, p.mod_fg, &p)
                            } else if count == 0 {
                                render_diff_empty_state("icons/play.svg", "No workflow runs", "No GitHub Actions runs found for this repository.", p.text_muted, &p)
                            } else {
                                div().flex_1().overflow_hidden().flex().flex_col().children(runs.into_iter().take(12).enumerate().map(|(i, run)| {
                                    let conc = run.conclusion.clone().unwrap_or_else(|| run.status.clone());
                                    let (fg, bg) = match conc.as_str() {
                                        "success" => (p.add_fg, p.add_bg),
                                        "failure" | "cancelled" | "timed_out" => (p.del_fg, p.del_bg),
                                        _ => (p.mod_fg, p.mod_bg),
                                    };
                                    let title = if run.display_title.is_empty() { run.name.clone() } else { run.display_title.clone() };
                                    let url = run.html_url.clone();
                                    let can_rerun = matches!(conc.as_str(), "failure" | "cancelled" | "timed_out");
                                    let run_id = run.id;
                                    div().id(("actr", i)).h(px(46.0)).w_full().px(px(12.0)).border_b_1().border_color(rgb(p.border_subtle))
                                        .hover(|s| s.bg(rgb(p.bg_hover))).flex().items_center().justify_between().gap(px(10.0))
                                        .child(
                                            div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                                                .child(
                                                    div().flex().items_center().gap(px(6.0)).min_w_0()
                                                        .child(pill_badge(conc, fg, bg))
                                                        .child(div().flex_1().min_w_0().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(title.clone())),
                                                )
                                                .child(
                                                    div().flex().items_center().gap(px(8.0)).text_size(px(FONT_XS)).text_color(rgb(p.text_muted))
                                                        .child(run.name)
                                                        .child(div().font_family("Cascadia Mono").child(run.head_branch))
                                                        .child(run.created_at),
                                                ),
                                        )
                                        .child(
                                            div().flex().items_center().gap(px(4.0))
                                                .child({
                                                    let t_log = title.clone();
                                                    secondary_btn(("actlog", i), "Logs", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.do_open_actions_logs(run_id, t_log.clone(), false, cx);
                                                    }))
                                                })
                                                .when(can_rerun && self.config.ai.is_enabled(), |d| {
                                                    let t_ai = title.clone();
                                                    d.child(secondary_btn(("actai", i), "Explain", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.do_open_actions_logs(run_id, t_ai.clone(), true, cx);
                                                    })))
                                                })
                                                .when(can_rerun, |d| {
                                                    d.child(secondary_btn(("actrr", i), "Re-run Failed", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                        this.do_rerun_failed_actions(run_id);
                                                        cx.notify();
                                                    })))
                                                })
                                                .child(secondary_btn(("acto", i), "Open", &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, _| {
                                                    if let Err(e) = git_ops::open_url(&url) {
                                                        this.show_error(e);
                                                    }
                                                }))),
                                        )
                                })).into_any_element()
                            },
                        ).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| { this.open_actions_modal(); cx.notify(); }); },
                    None,
                );
            }
            Modal::SubmodulesLfs {
                submodules,
                has_lfs,
                loading,
                error,
            } => {
                let sub_count = submodules.len();
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Form,
                        icon_path: "icons/archive.svg",
                        icon_color: p.accent,
                        title: "Submodules & Git LFS".into(),
                        description: None,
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
                    vec![
                        div().flex().flex_col().gap(px(SPACE_3))
                            .child(
                                div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().flex_col().gap(px(8.0))
                                    .child(
                                        div().flex().items_center().justify_between()
                                            .child(div().flex().items_center().gap(px(8.0))
                                                .child(div().text_size(px(FONT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Git LFS"))
                                        .child(pill_badge(
                                            if has_lfs { "Detected" } else { "Not detected" },
                                            if has_lfs { p.add_fg } else { p.text_muted },
                                            if has_lfs { p.add_bg } else { p.bg_elevated },
                                        )))
                                    .child(primary_btn("lfs_pull_btn", "LFS Pull", has_lfs && !self.busy, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.do_lfs_pull();
                                        cx.notify();
                                    }))),
                            )
                            .child(
                                div().flex().items_center().gap(px(6.0)).flex_wrap()
                                    .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("Track:"))
                                    .children(["*.bin", "*.zip", "*.psd", "*.mp4"].into_iter().enumerate().map(|(ix, pat)| {
                                        let pat_s = pat.to_string();
                                        secondary_btn(("lfst", ix), pat, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(repo) = this.repo_path.clone() {
                                                let pt = pat_s.clone();
                                                this.run_write_action(WriteAction::LfsPull, "Tracking LFS pattern…", move || {
                                                    git_ops::lfs_track(&repo, &pt)?;
                                                    Ok(format!("Tracking {pt} with Git LFS"))
                                                }, false);
                                            }
                                            cx.notify();
                                        }))
                                    }))
                                    .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).ml(px(6.0)).child("Untrack:"))
                                    .children(["*.bin", "*.zip"].into_iter().enumerate().map(|(ix, pat)| {
                                        let pat_s = pat.to_string();
                                        secondary_btn(("lfsu", ix), pat, &p).h(px(22.0)).on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(repo) = this.repo_path.clone() {
                                                let pt = pat_s.clone();
                                                this.run_write_action(WriteAction::LfsPull, "Untracking LFS pattern…", move || {
                                                    git_ops::lfs_untrack(&repo, &pt)?;
                                                    Ok(format!("Untracked {pt} from Git LFS"))
                                                }, false);
                                            }
                                            cx.notify();
                                        }))
                                    })),
                            ),
                    )
                    .child(
                        div().flex().items_center().gap(px(6.0))
                            .child(div().flex_1().min_w_0().child(self.sub_url_input.clone()))
                            .child(div().w(px(160.0)).child(self.sub_path_input.clone()))
                            .child(primary_btn("sub_add_btn", "Add", !self.busy, &p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                let url = this.sub_url_input.read(cx).value().trim().to_string();
                                let path = this.sub_path_input.read(cx).value().trim().to_string();
                                if let Some(repo) = this.repo_path.clone() {
                                    this.run_write_action(WriteAction::UpdateSubmodules, "Adding submodule…", move || {
                                        git_ops::submodule_add(&repo, &url, &path)?;
                                        Ok("Added submodule".to_string())
                                    }, false);
                                }
                                cx.notify();
                            }))),
                    )
                    .child(
                        div().flex().items_center().justify_between()
                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child(format!("Submodules ({sub_count})")))
                            .child(secondary_btn("sub_upd_btn", "Update All", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                this.do_update_submodules();
                                cx.notify();
                            }))),
                    )
                    .child({
                        let ga_rules = self.repo_path.as_ref().map(|r| git_ops::read_gitattributes(r)).unwrap_or_default();
                        let ga_count = ga_rules.lines().filter(|l| !l.trim().is_empty()).count();
                        div().p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                            .flex().flex_col().gap(px(5.0))
                            .child(div().flex().items_center().justify_between()
                                .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child(if ga_count == 1 { ".gitattributes (1 rule)".to_string() } else { format!(".gitattributes ({ga_count} rules)") }))
                                .child(div().flex().items_center().gap(px(4.0)).flex_wrap().children(["* text=auto", "*.png binary", "*.sh text eol=lf", "*.bat text eol=crlf"].into_iter().enumerate().map(|(ix, rule)| {
                                    let rs = rule.to_string();
                                    secondary_btn(("gap", ix), rule, &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(repo) = this.repo_path.clone() {
                                            let r2 = rs.clone();
                                            this.run_write_action(WriteAction::UpdateGitignore, "Updating .gitattributes…", move || {
                                                git_ops::append_gitattributes_rule(&repo, &r2)?;
                                                Ok(format!("Added '{r2}' to .gitattributes"))
                                            }, false);
                                        }
                                        cx.notify();
                                    }))
                                }))))
                    })
                    .child(
                        div().h(px(156.0)).rounded(px(R_MD)).bg(rgb(p.bg_canvas)).border_1().border_color(rgb(p.border_subtle)).overflow_hidden().flex().flex_col().child(
                            if loading {
                                render_diff_empty_state("icons/clock.svg", "Scanning repository…", "", p.accent, &p)
                            } else if let Some(err) = error {
                                render_diff_empty_state("icons/alert.svg", "Failed to load submodules", err, p.del_fg, &p)
                            } else if sub_count == 0 {
                                render_diff_empty_state("icons/archive.svg", "No submodules configured", "This repository has no git submodules.", p.text_muted, &p)
                            } else {
                                div().flex_1().overflow_hidden().flex().flex_col().children(submodules.into_iter().take(12).enumerate().map(|(i, s)| {
                                    let short_sha: String = s.sha.chars().take(8).collect();
                                    let sub_path_rm = s.name.clone();
                                    div().id(("subr", i)).h(px(36.0)).w_full().px(px(12.0)).border_b_1().border_color(rgb(p.border_subtle))
                                        .flex().items_center().justify_between().gap(px(10.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(s.name))
                                        .child(div().flex().items_center().gap(px(8.0))
                                            .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.accent)).child(short_sha))
                                            .child(pill_badge(s.state, p.text_sec, p.bg_elevated))
                                            .child(secondary_btn(("subrm", i), "Remove", &p).h(px(20.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(repo) = this.repo_path.clone() {
                                                    let sp = sub_path_rm.clone();
                                                    this.run_write_action(WriteAction::UpdateSubmodules, "Removing submodule…", move || {
                                                        git_ops::submodule_remove(&repo, &sp)?;
                                                        Ok(format!("Removed submodule '{sp}'"))
                                                    }, false);
                                                }
                                                cx.notify();
                                            }))))
                                })).into_any_element()
                            },
                        )).into_any_element()],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    |_, _| {},
                    None,
                );
            }
            Modal::Settings => {
                let af_on = self.config.auto_fetch_enabled;
                let af_sec = self.config.auto_fetch_interval_secs;
                let prot = self.config.protected_branches.join(", ");
                let tab = self.settings_tab;
                let ent_c = cx.entity().clone();
                let ent_s = ent_c.clone();
                let ent_ok = ent_c.clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Large,
                        kind: DialogKind::Form,
                        icon_path: "icons/settings.svg",
                        icon_color: p.accent,
                        title: "Settings".into(),
                        description: None,
                        primary_tone: DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Save settings".into()),
                        primary_enabled: true,
                        extra_footer_left: Some(
                            div().flex().items_center().gap(px(4.0)).p(px(2.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                .children([
                                    (SettingsTab::General, "General"),
                                    (SettingsTab::Repo, "Repo & Remotes"),
                                ].into_iter().enumerate().map(|(ix, (t, lbl))| {
                                    let active = tab == t;
                                    div().id(("sttab", ix)).px(px(10.0)).py(px(3.0)).rounded(px(R_SM))
                                        .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                        .text_size(px(FONT_XS)).font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                        .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                        .cursor_default()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.settings_tab = t;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }))
                                .into_any_element(),
                        ),
                    },
                    vec![match tab {
                        SettingsTab::General => div().flex().flex_col().gap(px(10.0))
                            .child(
                                div().flex().gap(px(10.0))
                                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("External Editor"))
                                        .child(self.settings_editor_input.clone()))
                                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("Terminal"))
                                        .child(self.settings_terminal_input.clone())),
                            )
                            .child(div().flex().flex_col().gap(px(4.0))
                                .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("Custom Commit Template"))
                                .child(self.settings_template_input.clone()))
                            .child(
                                div().flex().gap(px(10.0))
                                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("HTTP Proxy (optional)"))
                                        .child(self.settings_proxy_input.clone()))
                                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(4.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_sec)).child("Custom CA Bundle (optional)"))
                                        .child(self.settings_ca_input.clone())),
                            )
                            .child(
                                div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                    .flex().items_center().justify_between().gap(px(10.0))
                                    .child(
                                        div().flex().items_center().gap(px(8.0))
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Auto-Fetch"))
                                            .child(
                                                div().id("st_af_toggle").px(px(10.0)).py(px(3.0)).rounded(px(999.0))
                                                    .bg(rgb(if af_on { p.add_bg } else { p.bg_elevated }))
                                                    .border_1().border_color(rgb(if af_on { p.add_fg } else { p.border }))
                                                    .text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(if af_on { p.add_fg } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.config.auto_fetch_enabled = !this.config.auto_fetch_enabled;
                                                        this.last_auto_fetch = Instant::now();
                                                        cx.notify();
                                                    }))
                                                    .child(if af_on { "Enabled" } else { "Off" }),
                                            ),
                                    )
                                    .child(
                                        div().flex().items_center().gap(px(6.0))
                                            .child(div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("Interval:"))
                                            .children([(60u64, "60s"), (180, "3m"), (300, "5m"), (600, "10m")].into_iter().map(|(sec, lbl)| {
                                                let active = af_sec == sec;
                                                div().id(("afi", sec as usize)).px(px(8.0)).py(px(3.0)).rounded(px(R_SM))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgb(p.bg_elevated) })
                                                    .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                                    .text_size(px(FONT_XS)).text_color(rgb(if active { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.auto_fetch_interval_secs = sec;
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    ),
                            )
                            .child(
                                div().flex().gap(px(10.0))
                                    .child(
                                        div().flex_1().min_w_0().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .flex().items_center().justify_between().gap(px(6.0))
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Mode"))
                                            .child(
                                                div().flex().items_center().gap(px(4.0)).children([
                                                    (UiMode::Simple, "Simple"),
                                                    (UiMode::Standard, "Std"),
                                                    (UiMode::Advanced, "Adv"),
                                                ].into_iter().enumerate().map(|(ix, (m, lbl))| {
                                                    let active = self.config.ui_mode == m;
                                                    div().id(("uim", ix)).px(px(8.0)).py(px(3.0)).rounded(px(R_SM))
                                                        .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                                        .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                                        .text_size(px(FONT_XS)).text_color(rgb(if active { p.accent } else { p.text_sec }))
                                                        .cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.config.ui_mode = m;
                                                            this.config.save();
                                                            cx.notify();
                                                        }))
                                                        .child(lbl)
                                                })),
                                            ),
                                    )
                                    .child(
                                        div().flex_1().min_w_0().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .flex().items_center().justify_between().gap(px(6.0))
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Diff Font"))
                                            .child(
                                                div().flex().items_center().gap(px(6.0))
                                                    .child(secondary_btn("dfs_dec", "−", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.config.diff_font_size = (this.config.diff_font_size - 0.5).clamp(10.0, 18.0);
                                                        this.config.save();
                                                        cx.notify();
                                                    })))
                                                    .child(div().font_family("Cascadia Mono").text_size(px(FONT_XS)).text_color(rgb(p.text_pri)).child(format!("{:.1}", self.config.diff_font_size)))
                                                    .child(secondary_btn("dfs_inc", "+", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.config.diff_font_size = (this.config.diff_font_size + 0.5).clamp(10.0, 18.0);
                                                        this.config.save();
                                                        cx.notify();
                                                    })))
                                                    .child(secondary_btn("dfs_rst", "Reset", &p).h(px(24.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.config.diff_font_size = 12.5;
                                                        this.config.save();
                                                        cx.notify();
                                                    }))),
                                            ),
                                    ),
                            )
                            .child(div().flex().items_center().justify_between().text_size(px(FONT_XS))
                                .child(div().text_color(rgb(p.text_muted)).child("Protected branches"))
                                .child(div().font_family("Cascadia Mono").text_color(rgb(p.text_pri)).child(prot)))
                            .child(
                                div().flex().items_center().gap(px(6.0)).flex_wrap()
                                    .child(secondary_btn("st_term", "Open in Terminal", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| { this.do_open_in_terminal(); cx.notify(); })))
                                    .child(secondary_btn("st_gh", "View on GitHub", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| { this.do_view_on_github(); cx.notify(); })))
                                    .child(secondary_btn("st_theme", if p.dark { "Light Theme" } else { "Dark Theme" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))))
                                    .child(
                                        div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .children([
                                                (ThemeMode::Dark, "Dark"),
                                                (ThemeMode::Light, "Light"),
                                                (ThemeMode::System, "System"),
                                            ].into_iter().enumerate().map(|(ix, (tm, lbl))| {
                                                let active = self.config.theme_mode == tm;
                                                div().id(("thmode", ix)).px(px(7.0)).py(px(2.0)).rounded(px(3.0))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(if active { p.accent } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| this.set_theme_mode(tm, cx)))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(secondary_btn("st_expl", if self.explorer_enabled { "Remove Explorer Menu" } else { "Add Explorer Menu" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        let res = if this.explorer_enabled {
                                            git_ops::remove_explorer_integration()
                                        } else {
                                            std::env::current_exe()
                                                .map_err(|e| e.to_string())
                                                .and_then(|exe| git_ops::install_explorer_integration(&exe))
                                        };
                                        match res {
                                            Ok(msg) => {
                                                this.explorer_enabled = git_ops::is_explorer_integration_enabled();
                                                this.set_toast(msg, false);
                                            }
                                            Err(e) => this.show_error(e),
                                        }
                                        cx.notify();
                                    })))
                                    .child(
                                        div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .children([(false, "Normal"), (true, "Compact")].into_iter().enumerate().map(|(ix, (cmp, lbl))| {
                                                let active = self.config.compact_density == cmp;
                                                div().id(("dens", ix)).px(px(7.0)).py(px(2.0)).rounded(px(3.0))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(if active { p.accent } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.compact_density = cmp;
                                                        this.config.save();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(
                                        div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .children([
                                                (TooltipMode::Detailed, "Detailed"),
                                                (TooltipMode::Short, "Short"),
                                                (TooltipMode::Off, "Off"),
                                            ].into_iter().enumerate().map(|(ix, (tm, lbl))| {
                                                let active = self.config.tooltip_mode == tm;
                                                div().id(("ttm", ix)).px(px(6.0)).py(px(2.0)).rounded(px(3.0))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(if active { p.accent } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.tooltip_mode = tm;
                                                        this.tooltip_active = None;
                                                        this.config.save();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(secondary_btn("st_hc", if self.config.high_contrast { "✓ High Contrast" } else { "High Contrast" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.high_contrast = !this.config.high_contrast;
                                        this.set_theme_mode(this.config.theme_mode, cx);
                                    })))
                                    .child(
                                        div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(R_SM)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .children([
                                                (oxide_core::config::DiffHighlightStyle::WordOnly, "Word"),
                                                (oxide_core::config::DiffHighlightStyle::SubtleLine, "Subtle"),
                                                (oxide_core::config::DiffHighlightStyle::FullLine, "Full"),
                                            ].into_iter().enumerate().map(|(ix, (hs, lbl))| {
                                                let active = self.config.diff_highlight_style == hs;
                                                div().id(("dhs", ix)).px(px(6.0)).py(px(2.0)).rounded(px(3.0))
                                                    .bg(if active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(if active { p.accent } else { p.text_muted }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.diff_highlight_style = hs;
                                                        this.config.save();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(secondary_btn(
                                        "st_rm",
                                        if self.config.reduced_motion {
                                            "✓ Reduce Motion: On"
                                        } else if crate::motion::windows_prefers_reduced_motion() {
                                            "✓ Reduce Motion: Windows"
                                        } else {
                                            "Reduce Motion: Auto"
                                        },
                                        &p,
                                    ).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.reduced_motion = !this.config.reduced_motion;
                                        this.config.save();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_tel", if self.config.telemetry_enabled { "Telemetry: Opt-in" } else { "Telemetry: Off" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.telemetry_enabled = !this.config.telemetry_enabled;
                                        this.config.save();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_startup", if self.config.start_with_windows { "✓ Start w/ Win" } else { "Start w/ Win" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        let next = !this.config.start_with_windows;
                                        match std::env::current_exe()
                                            .map_err(|e| e.to_string())
                                            .and_then(|exe| git_ops::set_start_with_windows(next, &exe))
                                        {
                                            Ok(msg) => {
                                                this.config.start_with_windows = next;
                                                this.config.save();
                                                this.set_toast(msg, false);
                                            }
                                            Err(e) => this.show_error(e),
                                        }
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_keys", format!("Shortcuts ({})", self.config.custom_shortcuts.len()), &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::ShortcutCheatSheet);
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_tray", if self.config.system_tray_enabled { "✓ Tray Icon" } else { "Tray Icon" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.system_tray_enabled = !this.config.system_tray_enabled;
                                        this.config.save();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_single", if self.config.single_instance { "✓ Single Inst" } else { "Single Inst" }, &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.single_instance = !this.config.single_instance;
                                        this.config.save();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_cfgdir", "Config Folder", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        let cfg_p = AppConfig::config_path();
                                        if let Some(dir) = cfg_p.parent() {
                                            git_ops::open_in_explorer(dir);
                                        }
                                        this.set_toast("Opened config folder", false);
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_acc", "Manage Accounts…", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::Accounts);
                                        this.refresh_detected_identity();
                                        cx.notify();
                                    })))
                                    .child(secondary_btn("st_reset_conf", "Reset Confirmations", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.config.dismissed_confirms.clear();
                                        this.config.after_merge_choice = None;
                                        this.config.save();
                                        this.set_toast("Reset all \"Don't ask again\" confirmations", false);
                                        cx.notify();
                                    })))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .child(div().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("After PR merge:"))
                                            .children([
                                                (None, "Ask"),
                                                (Some(AfterMergeChoice::Keep), "Keep"),
                                                (Some(AfterMergeChoice::DeleteLocal), "Local"),
                                                (Some(AfterMergeChoice::DeleteRemote), "Remote"),
                                                (Some(AfterMergeChoice::DeleteBoth), "Both"),
                                            ].into_iter().enumerate().map(|(ix, (opt, lbl))| {
                                                let active = self.config.after_merge_choice == opt;
                                                div().id(("st_amc", ix)).px(px(6.0)).py(px(3.0)).rounded(px(R_SM))
                                                    .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                                                    .border_1().border_color(rgb(if active { p.accent } else { p.border_subtle }))
                                                    .text_size(px(10.5)).text_color(rgb(if active { p.accent } else { p.text_sec }))
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.config.after_merge_choice = opt;
                                                        this.config.save();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(secondary_btn("st_bug", "Report a Problem…", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = Some(Modal::ReportProblem);
                                        cx.notify();
                                    }))),
                            )
                            .into_any_element(),
                        SettingsTab::Repo => {
                            let rems = self.remotes.clone();
                            let coauthors = self.config.saved_coauthors.clone();
                            div().flex().flex_col().gap(px(10.0))
                                .child(
                                    div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                        .flex().flex_col().gap(px(6.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("Remotes ({})", rems.len())))
                                        .children(rems.into_iter().take(5).enumerate().map(|(ix, r)| {
                                            let rname = r.name.clone();
                                            div().id(("strem", ix)).flex().items_center().justify_between().gap(px(8.0)).text_size(px(11.0))
                                                .child(div().flex().items_center().gap(px(6.0)).min_w_0().flex_1()
                                                    .child(div().font_family("Cascadia Mono").text_color(rgb(p.accent)).child(r.name))
                                                    .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_color(rgb(p.text_muted)).child(r.url)))
                                                .child(div().id(("strem_rm", ix)).text_size(px(10.0)).text_color(rgb(p.del_fg)).cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.modal = Some(Modal::ConfirmRemoveRemote { name: rname.clone() });
                                                        cx.notify();
                                                    }))
                                                    .child("Remove…"))
                                        }))
                                        .when(self.repo_path.is_some(), |d| {
                                            d.child(
                                                div().flex().items_center().gap(px(6.0)).pt(px(4.0))
                                                    .child(div().w(px(120.0)).flex_shrink_0().child(self.remote_name_input.clone()))
                                                    .child(div().flex_1().min_w_0().child(self.remote_url_input.clone()))
                                                    .child(secondary_btn("strem_up", "+ upstream", &p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.remote_name_input.update(cx, |i, cx| i.set_value("upstream", cx));
                                                        this.set_toast("Prefilled 'upstream' — paste URL and click Save Remote", false);
                                                        cx.notify();
                                                    })))
                                                    .child(secondary_btn("strem_add", "Save Remote", &p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.do_set_remote(cx);
                                                        cx.notify();
                                                    }))),
                                            )
                                        }),
                                )
                                .when(self.repo_path.is_some(), |d| {
                                    d.child(
                                        div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                            .flex().flex_col().gap(px(6.0))
                                            .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child("Repository-Local Git Identity"))
                                            .child(
                                                div().flex().items_center().gap(px(6.0))
                                                    .child(div().flex_1().min_w_0().child(self.repo_id_name_input.clone()))
                                                    .child(div().flex_1().min_w_0().child(self.repo_id_email_input.clone()))
                                                    .child(secondary_btn("st_id_save", "Save", &p).h(px(28.0)).on_click(cx.listener(|this, _, _, cx| {
                                                        this.do_save_repo_identity(cx);
                                                        cx.notify();
                                                    }))),
                                            ),
                                    )
                                })
                                .child(
                                    div().p(px(10.0)).rounded(px(R_MD)).bg(rgb(p.bg_panel)).border_1().border_color(rgb(p.border_subtle))
                                        .flex().flex_col().gap(px(6.0))
                                        .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(format!("Saved Co-authors ({})", coauthors.len())))
                                        .child(if coauthors.is_empty() {
                                            div().text_size(px(FONT_XS)).text_color(rgb(p.text_muted)).child("No saved co-authors yet. Add them from the Commit box Co-author strip.").into_any_element()
                                        } else {
                                            div().flex().items_center().gap(px(6.0)).flex_wrap()
                                                .children(coauthors.into_iter().enumerate().map(|(ix, ca)| {
                                                    div().px(px(8.0)).py(px(3.0)).rounded(px(R_SM)).bg(rgb(p.bg_elevated)).border_1().border_color(rgb(p.border_subtle))
                                                        .flex().items_center().gap(px(6.0)).text_size(px(11.0))
                                                        .child(div().text_color(rgb(p.text_sec)).child(format!("{} <{}>", ca.name, ca.email)))
                                                        .child(div().id(("cadel", ix)).text_color(rgb(p.del_fg)).cursor_default()
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if ix < this.config.saved_coauthors.len() {
                                                                    this.config.saved_coauthors.remove(ix);
                                                                    this.config.save();
                                                                }
                                                                cx.notify();
                                                            }))
                                                            .child("×"))
                                                }))
                                                .into_any_element()
                                        }),
                                )
                                .when(!self.repo_warnings.is_empty(), |d| {
                                    let ws = self.repo_warnings.clone();
                                    d.child(
                                        div().p(px(8.0)).rounded(px(R_MD)).bg(rgb(p.mod_bg)).border_1().border_color(rgb(p.mod_fg))
                                            .flex().flex_col().gap(px(2.0)).text_size(px(10.0)).text_color(rgb(p.mod_fg))
                                            .children(ws.into_iter().map(|w| div().child(format!("⚠ {w}")))),
                                    )
                                })
                                .when(self.repo_path.is_some(), |d| {
                                    d.child(
                                        div().flex().items_center().gap(px(6.0))
                                            .child(secondary_btn("st_gi", "Edit .gitignore", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(ref repo) = this.repo_path {
                                                    let gi = repo.join(".gitignore");
                                                    if !gi.exists() {
                                                        let _ = std::fs::write(&gi, "");
                                                    }
                                                    let _ = git_ops::open_in_editor(&gi, &this.config.editor);
                                                }
                                                cx.notify();
                                            })))
                                            .child(secondary_btn("st_lock", "Check .git/index.lock", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                                this.do_check_index_lock();
                                                cx.notify();
                                            })))
                                            .child(secondary_btn("st_opt", "Optimize Speed (fsmonitor)", &p).h(px(26.0)).on_click(cx.listener(|this, _, _, cx| {
                                                this.do_optimize_repo_speed();
                                                cx.notify();
                                            })))
                                            .when(self.remotes.iter().any(|r| r.name == "upstream"), |d2| {
                                                let cur_b = self.status.branch.clone();
                                                d2.child(secondary_btn("st_sync_fork", "Sync Fork (upstream)", &p).h(px(26.0)).on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(repo) = this.repo_path.clone() {
                                                        let b = cur_b.clone();
                                                        this.run_write_action(WriteAction::Pull, "Syncing fork from upstream…", move || {
                                                            git_ops::sync_fork_from_upstream(&repo, &b)?;
                                                            Ok(format!("Synced '{b}' from upstream/{b}"))
                                                        }, false);
                                                    }
                                                    cx.notify();
                                                })))
                                            }),
                                    )
                                })
                                .into_any_element()
                        }
                    }],
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
                    move |_, cx| { let _ = ent_ok.update(cx, |this, cx| this.save_settings(cx)); },
                    None,
                );
            }
            Modal::ConfirmDiscardHunk {
                path,
                hunk_idx,
                patch,
            } => {
                let p_ok = patch.clone();
                let ent_c = cx.entity().clone();
                let ent_s = cx.entity().clone();
                let ent_ok = cx.entity().clone();
                return render_dialog_shell_with_focus(
                    DialogShellProps {
                        size: DialogSize::Small,
                        kind: DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: p.del_fg,
                        title: "Discard hunk?".into(),
                        description: Some(
                            format!(
                                "Discard hunk #{} in '{path}'? This cannot be undone.",
                                hunk_idx + 1
                            )
                            .into(),
                        ),
                        primary_tone: DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Keep hunk".into(),
                        primary_label: Some("Discard hunk".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    Vec::new(),
                    &p,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    move |_, cx| {
                        let _ = ent_c.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let _ = ent_s.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            cx.notify();
                        });
                    },
                    move |_, cx| {
                        let pp = p_ok.clone();
                        let _ = ent_ok.update(cx, |this, cx| {
                            this.modal = None;
                            this.pending_root_focus = true;
                            this.do_discard_hunk(pp);
                            cx.notify();
                        });
                    },
                    None,
                );
            }
        };

        let ent_scrim = cx.entity().clone();
        dialog_scrim(
            "modal_bd",
            dlg_kind,
            1.0,
            &p,
            move |_, cx| {
                let _ = ent_scrim.update(cx, |this, cx| {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                });
            },
            card,
        )
    }

}

