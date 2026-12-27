/// Context menus, popovers, and timing drawer (extracted from app.rs for ARCH-01).

impl OxideGitApp {
    // ========================================================================
    // RENDER: COMMIT CONTEXT MENU
    // ========================================================================

    /// Unified right-click context menu for Files, Branches, and Repositories (matching DESIGN_RULES.md).
    fn render_ctx_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some(menu) = self.ctx_menu.clone() else {
            return div().into_any_element();
        };
        let pos = match &menu {
            CtxMenu::File { pos, .. }
            | CtxMenu::Branch { pos, .. }
            | CtxMenu::Repo { pos, .. }
            | CtxMenu::Pr { pos, .. } => *pos,
        };
        let px_x: f32 = pos.x.into();
        let px_y: f32 = pos.y.into();
        let menu_w = 248.0;
        let win_w = self.config.window_width.max(640.0);
        let win_h = self.config.window_height.max(480.0);
        let left = match &menu {
            CtxMenu::Branch { .. } => (190.0_f32 + 310.0 + 6.0).clamp(8.0, win_w - menu_w - 8.0),
            CtxMenu::Repo { .. } => (44.0_f32 + 360.0 + 6.0).clamp(8.0, win_w - menu_w - 8.0),
            CtxMenu::File { .. } | CtxMenu::Pr { .. } => px_x.clamp(8.0, win_w - menu_w - 8.0),
        };
        let top = px_y.clamp(48.0, (win_h - 320.0).max(48.0));

        let item = |id: &'static str, icon_path: &'static str, label: String, danger: bool, cb: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static>| {
            let fg = if danger { p.del_fg } else { p.text_pri };
            let ic = if danger { p.del_fg } else { p.text_sec };
            div()
                .id(id)
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(R_MD))
                .hover(|s| s.bg(rgb(if danger { p.del_bg } else { p.bg_hover })))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_default()
                .on_click(move |e, w, cx| cb(e, w, cx))
                .child(icon(icon_path, 12.5, ic))
                .child(div().text_size(px(FONT_XS)).text_color(rgb(fg)).child(label))
        };

        let mut card = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(menu_w))
            .rounded(px(R_LG))
            .bg(rgb(p.bg_overlay))
            .border_1()
            .border_color(rgb(p.border))
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(1.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        match menu {
            CtxMenu::File { entry, .. } => {
                let rel = entry.path.clone();
                let full = self.full_path_for(&entry.path);
                let name = entry
                    .path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.path)
                    .to_string();
                let e_stg = entry.clone();
                let e_dsc = entry.clone();
                let p_stash = entry.path.clone();
                let p_addn = entry.path.clone();
                let is_untracked = entry.status == FileStatusKind::Untracked;
                let p_ed = entry.path.clone();
                let p_extdiff = entry.path.clone();
                let p_exp = entry.path.clone();
                let p_hist = entry.path.clone();
                let p_blm = entry.path.clone();
                let p_gh = entry.path.clone();
                let p_ig = entry.path.clone();
                let ext_rule = git_ops::gitignore_ext_rule(&entry.path);
                let dir_rule = git_ops::gitignore_folder_rule(&entry.path);
                let rel_cp = rel.clone();

                let multi_n = self.selected_file_keys.len();
                if multi_n > 1 {
                    let sel_entries = self.selected_file_entries();
                    let unstaged_n = sel_entries.iter().filter(|e| !e.staged).count();
                    let staged_n = sel_entries.iter().filter(|e| e.staged).count();
                    let dsc_entries: Vec<FileEntry> =
                        sel_entries.into_iter().filter(|e| !e.staged).collect();
                    card = card
                        .when(unstaged_n > 0, |d| {
                            d.child(item(
                                "fm_m_stg",
                                "icons/plus.svg",
                                format!("Stage {unstaged_n} selected file(s)"),
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.do_bulk_stage(true);
                                    cx.notify();
                                })),
                            ))
                        })
                        .when(staged_n > 0, |d| {
                            d.child(item(
                                "fm_m_unstg",
                                "icons/minus.svg",
                                format!("Unstage {staged_n} selected file(s)"),
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.do_bulk_stage(false);
                                    cx.notify();
                                })),
                            ))
                        })
                        .when(!dsc_entries.is_empty(), |d| {
                            d.child(item(
                                "fm_m_dsc",
                                "icons/trash.svg",
                                format!("Discard {} selected file(s)…", dsc_entries.len()),
                                true,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.modal = Some(Modal::ConfirmDiscardBulk {
                                        entries: dsc_entries.clone(),
                                    });
                                    cx.notify();
                                })),
                            ))
                        })
                        .child(item(
                            "fm_m_stash",
                            "icons/archive.svg",
                            format!("Stash {multi_n} selected file(s)"),
                            false,
                            Box::new(cx.listener(|this, _, _, cx| {
                                this.ctx_menu = None;
                                this.do_bulk_stash();
                                cx.notify();
                            })),
                        ))
                        .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                        .child(item(
                            "fm_m_cp",
                            "icons/copy.svg",
                            format!("Copy {multi_n} file paths"),
                            false,
                            Box::new(cx.listener(|this, _, _, cx| {
                                this.ctx_menu = None;
                                this.do_copy_selected_paths(cx);
                                cx.notify();
                            })),
                        ));
                } else {
                    card = card
                        .child(item(
                            "fm_stg",
                            if entry.staged {
                                "icons/minus.svg"
                            } else {
                                "icons/plus.svg"
                            },
                            if entry.staged {
                                "Unstage".to_string()
                            } else {
                                "Stage".to_string()
                            },
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.do_stage_toggle(e_stg.clone());
                                cx.notify();
                            })),
                        ))
                        .when(!entry.staged, |d| {
                            d.child(item(
                                "fm_dsc",
                                "icons/trash.svg",
                                "Discard…".to_string(),
                                true,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.modal = Some(Modal::ConfirmDiscard(e_dsc.clone()));
                                    cx.notify();
                                })),
                            ))
                            .child(item(
                                "fm_stash",
                                "icons/archive.svg",
                                "Stash file".to_string(),
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.do_stash_single_file(p_stash.clone());
                                    cx.notify();
                                })),
                            ))
                            .when(is_untracked, |d2| {
                                d2.child(item(
                                    "fm_addn",
                                    "icons/plus.svg",
                                    "Mark intent-to-add (add -N)".to_string(),
                                    false,
                                    Box::new(cx.listener(move |this, _, _, cx| {
                                        this.ctx_menu = None;
                                        this.do_intent_to_add(p_addn.clone());
                                        cx.notify();
                                    })),
                                ))
                            })
                        })
                        .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                        .child(item(
                            "fm_ed",
                            "icons/code.svg",
                            "Open in editor".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                if let Some(ref repo) = this.repo_path {
                                    let _ = git_ops::open_in_editor(
                                        &repo.join(&p_ed),
                                        &this.config.editor,
                                    );
                                }
                                cx.notify();
                            })),
                        ))
                        .child(item(
                            "fm_extdiff",
                            "icons/file-diff.svg",
                            "Open in external diff".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                if let Some(ref repo) = this.repo_path {
                                    if let Err(e) = git_ops::open_external_diff(repo, &p_extdiff) {
                                        this.show_error(e);
                                    }
                                }
                                cx.notify();
                            })),
                        ))
                        .child(item(
                            "fm_exp",
                            "icons/folder.svg",
                            "Show in Explorer".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                if let Some(ref repo) = this.repo_path {
                                    git_ops::open_in_explorer(&repo.join(&p_exp));
                                }
                                cx.notify();
                            })),
                        ))
                        .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                        .child(item(
                            "fm_cp_rel",
                            "icons/copy.svg",
                            "Copy relative path".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    rel_cp.clone(),
                                ));
                                this.set_toast("Copied relative path", false);
                                cx.notify();
                            })),
                        ))
                        .child(item(
                            "fm_cp_full",
                            "icons/copy.svg",
                            "Copy full path".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    full.clone(),
                                ));
                                this.set_toast("Copied full path", false);
                                cx.notify();
                            })),
                        ))
                        .child(item(
                            "fm_cp_name",
                            "icons/copy.svg",
                            "Copy file name".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    name.clone(),
                                ));
                                this.set_toast("Copied file name", false);
                                cx.notify();
                            })),
                        ))
                        .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                        .child(item(
                            "fm_ig_file",
                            "icons/x.svg",
                            "Ignore file".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.do_ignore_rule(p_ig.clone());
                                cx.notify();
                            })),
                        ))
                        .when_some(ext_rule, |d, rule| {
                            let lbl = format!("Ignore {rule}");
                            d.child(item(
                                "fm_ig_ext",
                                "icons/x.svg",
                                lbl,
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.do_ignore_rule(rule.clone());
                                    cx.notify();
                                })),
                            ))
                        })
                        .when_some(dir_rule, |d, rule| {
                            let lbl = format!("Ignore {rule}");
                            d.child(item(
                                "fm_ig_dir",
                                "icons/x.svg",
                                lbl,
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.do_ignore_rule(rule.clone());
                                    cx.notify();
                                })),
                            ))
                        })
                        .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                        .when(self.github_remote.is_some(), |d| {
                            d.child(item(
                                "fm_gh",
                                "icons/external.svg",
                                "Open on GitHub".to_string(),
                                false,
                                Box::new(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    this.open_github_file(&p_gh);
                                    cx.notify();
                                })),
                            ))
                        })
                        .child(item(
                            "fm_hist",
                            "icons/history.svg",
                            "File history".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.open_file_history(p_hist.clone());
                                cx.notify();
                            })),
                        ))
                        .child(item(
                            "fm_blm",
                            "icons/code.svg",
                            "Blame".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.open_blame(p_blm.clone());
                                cx.notify();
                            })),
                        ));
                }
            }
            CtxMenu::Branch { branch, .. } => {
                let bn = branch.name.clone();
                let bn_co = bn.clone();
                let bn_cp = bn.clone();
                let bn_gh = bn.clone();
                let bn_cmp = bn.clone();
                let bn_del = bn.clone();
                let is_cur = branch.is_current;
                card = card
                    .when(!is_cur, |d| {
                        d.child(item(
                            "bm_co",
                            "icons/branch.svg",
                            "Checkout".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.popover = ActivePopover::None;
                                this.request_checkout_branch(bn_co.clone(), branch.is_remote);
                                cx.notify();
                            })),
                        ))
                    })
                    .when(!branch.is_remote, |d| {
                        d.child(item(
                            "bm_ren",
                            "icons/edit.svg",
                            "Rename…".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.popover = ActivePopover::None;
                                this.open_rename_branch_modal(cx);
                            })),
                        ))
                    })
                    .child(item(
                        "bm_mrg",
                        "icons/branch.svg",
                        "Merge into current…".to_string(),
                        false,
                        Box::new(cx.listener(|this, _, _, cx| {
                            this.ctx_menu = None;
                            this.popover = ActivePopover::None;
                            this.modal = Some(Modal::MergeBranch {
                                no_ff: false,
                                squash: false,
                            });
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "bm_rbs",
                        "icons/branch.svg",
                        "Rebase current onto…".to_string(),
                        false,
                        Box::new(cx.listener(|this, _, _, cx| {
                            this.ctx_menu = None;
                            this.popover = ActivePopover::None;
                            this.modal = Some(Modal::RebaseBranch);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "bm_cmp",
                        "icons/file-diff.svg",
                        "Compare with current…".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            this.popover = ActivePopover::None;
                            let cur = this.status.branch.clone();
                            this.open_compare_branches(bn_cmp.clone(), cur);
                            cx.notify();
                        })),
                    ))
                    .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                    .child(item(
                        "bm_cp",
                        "icons/copy.svg",
                        "Copy branch name".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(bn_cp.clone()));
                            this.set_toast(format!("Copied branch '{bn_cp}'"), false);
                            cx.notify();
                        })),
                    ))
                    .when(self.github_remote.is_some(), |d| {
                        d.child(item(
                            "bm_gh",
                            "icons/external.svg",
                            "Open on GitHub".to_string(),
                            false,
                            Box::new(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.popover = ActivePopover::None;
                                this.open_github_branch(&bn_gh);
                                cx.notify();
                            })),
                        ))
                    })
                    .when(
                        !matches!(
                            bn_del.as_str(),
                            "main" | "master" | "origin/main" | "origin/master"
                        ),
                        |d| {
                            let is_rem = branch.is_remote;
                            d.child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                                .child(item(
                                    "bm_del",
                                    "icons/trash.svg",
                                    "Delete branch…".to_string(),
                                    true,
                                    Box::new(cx.listener(move |this, _, _, cx| {
                                        this.ctx_menu = None;
                                        this.popover = ActivePopover::None;
                                        this.open_delete_branch_dialog(&bn_del, is_rem, cx);
                                    })),
                                ))
                        },
                    );
            }
            CtxMenu::Repo { path, .. } => {
                let rp = PathBuf::from(&path);
                let rp_open = rp.clone();
                let rp_exp = rp.clone();
                let rp_term = rp.clone();
                let p_cp = path.clone();
                let p_rm = path.clone();
                card = card
                    .child(item(
                        "rm_open",
                        "icons/folder.svg",
                        "Open repository".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            this.open_repo(rp_open.clone(), cx);
                        })),
                    ))
                    .child(item(
                        "rm_exp",
                        "icons/folder.svg",
                        "Show in Explorer".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            git_ops::open_in_explorer(&rp_exp);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "rm_term",
                        "icons/code.svg",
                        "Open in Terminal".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            let _ = git_ops::open_in_terminal(&rp_term, &this.config.terminal);
                            cx.notify();
                        })),
                    ))
                    .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                    .child(item(
                        "rm_cp",
                        "icons/copy.svg",
                        "Copy full path".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(p_cp.clone()));
                            this.set_toast("Copied repository path", false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "rm_rm",
                        "icons/trash.svg",
                        "Remove from list".to_string(),
                        true,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            this.config.remove_repo(&p_rm);
                            cx.notify();
                        })),
                    ));
            }
            CtxMenu::Pr { pr, .. } => {
                let url_open = pr.html_url.clone();
                let url_cp = pr.html_url.clone();
                let diff_cp = format!("{}.diff", pr.html_url.trim_end_matches('/'));
                let num_cp = format!("#{}", pr.number);
                let title_cp = pr.title.clone();
                let br_cp = format!("{} -> {}", pr.head.branch_ref, pr.base.branch_ref);
                let gh_cmd = format!("gh pr checkout {}", pr.number);
                let pr_num = pr.number;
                card = card
                    .child(item(
                        "prm_open",
                        "icons/external.svg",
                        "Open PR in browser".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            let _ = git_ops::open_url(&url_open);
                            cx.notify();
                        })),
                    ))
                    .child(div().h(px(1.0)).my(px(3.0)).bg(rgb(p.border_subtle)))
                    .child(item(
                        "prm_link",
                        "icons/copy.svg",
                        "Copy PR link".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(url_cp.clone()));
                            this.set_toast("Copied PR link", false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "prm_diff",
                        "icons/file-diff.svg",
                        "Copy PR diff URL".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(diff_cp.clone()));
                            this.set_toast("Copied PR diff URL", false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "prm_num",
                        "icons/copy.svg",
                        format!("Copy {num_cp}"),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(num_cp.clone()));
                            this.set_toast(format!("Copied #{pr_num}"), false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "prm_title",
                        "icons/copy.svg",
                        "Copy PR title".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                title_cp.clone(),
                            ));
                            this.set_toast("Copied PR title", false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "prm_br",
                        "icons/branch.svg",
                        "Copy branch names".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(br_cp.clone()));
                            this.set_toast("Copied PR branches", false);
                            cx.notify();
                        })),
                    ))
                    .child(item(
                        "prm_gh",
                        "icons/code.svg",
                        "Copy gh pr checkout cmd".to_string(),
                        false,
                        Box::new(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(gh_cmd.clone()));
                            this.set_toast("Copied gh pr checkout command", false);
                            cx.notify();
                        })),
                    ));
            }
        }

        div()
            .id("ctx_menu_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.ctx_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.ctx_menu = None;
                    cx.notify();
                }),
            )
            .child(card)
            .into_any_element()
    }

    fn render_commit_context_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let Some((commit, pos, from_sidebar)) = self.commit_ctx_menu.clone() else {
            return div().into_any_element();
        };
        let px_x: f32 = pos.x.into();
        let px_y: f32 = pos.y.into();
        let menu_w = 264.0;
        let menu_h = 310.0;
        // Never hide the commit row it belongs to:
        // - From sidebar row: open cleanly to the RIGHT of the sidebar pane.
        // - From header `...` button: open right-aligned BELOW the button.
        let left = if from_sidebar {
            (self.sidebar_width + 6.0).clamp(8.0, 1200.0 - menu_w - 8.0)
        } else {
            (px_x - menu_w + 14.0).clamp(8.0, 1200.0 - menu_w - 8.0)
        };
        let top = if from_sidebar {
            (px_y - 10.0).clamp(50.0, 720.0 - menu_h - 34.0)
        } else {
            (px_y + 18.0).clamp(50.0, 720.0 - menu_h - 34.0)
        };

        let is_head = !self.status.head_oid.is_empty()
            && (commit.hash == self.status.head_oid
                || commit.hash.starts_with(&self.status.head_oid));
        let is_detached_here = is_head && self.status.branch.starts_with("HEAD");

        let menu_row = |id: &'static str,
                        icon_path: &'static str,
                        label: &'static str,
                        shortcut: &'static str,
                        disabled: bool,
                        danger: bool,
                        on_click: Option<
            Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static>,
        >| {
            let fg = if disabled {
                p.text_muted
            } else if danger {
                p.del_fg
            } else {
                p.text_pri
            };
            let ic_col = if disabled {
                p.text_muted
            } else if danger {
                p.del_fg
            } else {
                p.text_sec
            };
            div()
                .id(id)
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(R_MD))
                .when(!disabled, |d| {
                    d.hover(|s| s.bg(rgb(if danger { p.del_bg } else { p.bg_hover })))
                        .cursor_default()
                })
                .when(disabled, |d| d.opacity(0.48))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .when_some(on_click.filter(|_| !disabled), |d, cb| {
                    d.on_click(move |e, w, cx| cb(e, w, cx))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon(icon_path, 13.0, ic_col))
                        .child(
                            div()
                                .text_size(px(FONT_SM))
                                .text_color(rgb(fg))
                                .child(label),
                        ),
                )
                .when(!shortcut.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family("Cascadia Mono")
                            .text_size(px(10.0))
                            .text_color(rgb(p.text_muted))
                            .child(shortcut),
                    )
                })
        };

        let h_short = commit.short_hash.clone();
        let h_full = commit.hash.clone();
        let h_co = commit.hash.clone();
        let s_co = commit.short_hash.clone();
        let m_co = commit.subject.clone();
        let h_br = commit.hash.clone();
        let s_br = commit.short_hash.clone();
        let h_tg = commit.hash.clone();
        let s_tg = commit.short_hash.clone();
        let h_cp = commit.hash.clone();
        let s_cp = commit.short_hash.clone();
        let m_cp = commit.subject.clone();
        let h_rv = commit.hash.clone();
        let s_rv = commit.short_hash.clone();
        let m_rv = commit.subject.clone();
        let h_rs = commit.hash.clone();
        let s_rs = commit.short_hash.clone();
        let m_rs = commit.subject.clone();
        let h_rh = commit.hash.clone();
        let s_rh = commit.short_hash.clone();
        let m_rh = commit.subject.clone();
        let sc_cp = commit.short_hash.clone();
        let sc_fl = commit.short_hash.clone();
        let msg_cp = commit.subject.clone();
        let h_patch = commit.hash.clone();
        let h_zip = commit.hash.clone();
        let gh_commit_url = self
            .github_remote
            .as_ref()
            .map(|gh| format!("{}/commit/{}", gh.web_url(), commit.hash));

        div()
            .id("commit_ctx_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.commit_ctx_menu = None;
                    this.tooltip_active = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.commit_ctx_menu = None;
                    this.tooltip_active = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(menu_w))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        menu_row(
                            "cm_copy_short",
                            "icons/copy.svg",
                            "Copy short hash",
                            "Ctrl+C",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    h_short.clone(),
                                ));
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.set_toast(format!("Copied {sc_cp}"), false);
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCopyShort,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_copy_full",
                            "icons/copy.svg",
                            "Copy full hash",
                            "Ctrl+Shift+C",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    h_full.clone(),
                                ));
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.set_toast(format!("Copied full hash ({sc_fl})"), false);
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCopyFull,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_copy_msg",
                            "icons/copy.svg",
                            "Copy commit message",
                            "",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    msg_cp.clone(),
                                ));
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.set_toast("Copied commit message", false);
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCopyMessage,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .when_some(
                        commit.refs_list.first().map(|rb| rb.name.clone()),
                        |d, br_name| {
                            d.child(menu_row(
                                "cm_copy_br",
                                "icons/branch.svg",
                                "Copy branch/tag name",
                                "",
                                false,
                                false,
                                Some(Box::new(cx.listener(move |this, _, _, cx| {
                                    this.commit_ctx_menu = None;
                                    this.tooltip_active = None;
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        br_name.clone(),
                                    ));
                                    this.set_toast(format!("Copied {br_name}"), false);
                                    cx.notify();
                                }))),
                            ))
                        },
                    )
                    .child(
                        menu_row(
                            "cm_exp_patch",
                            "icons/download.svg",
                            "Export as .patch",
                            "",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.do_export_commit_patch(h_patch.clone());
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitExportPatch,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_exp_zip",
                            "icons/archive.svg",
                            "Export as .zip",
                            "",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.do_export_commit_zip(h_zip.clone());
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitExportZip,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .when_some(gh_commit_url, |d, url| {
                        d.child(
                            menu_row(
                                "cm_view_gh",
                                "icons/external.svg",
                                "View on GitHub",
                                "",
                                false,
                                false,
                                Some(Box::new(cx.listener(move |this, _, _, cx| {
                                    this.commit_ctx_menu = None;
                                    this.tooltip_active = None;
                                    if let Err(e) = git_ops::open_url(&url) {
                                        this.show_error(e);
                                    }
                                    cx.notify();
                                }))),
                            )
                            .on_hover(cx.listener({
                                let sha = commit.short_hash.clone();
                                move |this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::CommitViewGitHub,
                                        sha.clone(),
                                        is_head,
                                        *hov,
                                        cx,
                                    );
                                }
                            })),
                        )
                    })
                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                    .child(
                        menu_row(
                            "cm_checkout",
                            "icons/commit.svg",
                            if is_detached_here {
                                "Checkout commit (HEAD)"
                            } else {
                                "Checkout commit…"
                            },
                            "C",
                            is_head,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.modal = Some(Modal::ConfirmCheckoutCommit {
                                    hash: h_co.clone(),
                                    short_hash: s_co.clone(),
                                    subject: m_co.clone(),
                                });
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCheckout,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_branch",
                            "icons/branch.svg",
                            "Create branch here…",
                            "B",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, window, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.branch_at_input.update(cx, |i, cx| i.clear(cx));
                                this.modal = Some(Modal::CreateBranchAt {
                                    target_hash: h_br.clone(),
                                    target_short: s_br.clone(),
                                });
                                let fh = this.branch_at_input.read(cx).focus_handle.clone();
                                fh.focus(window, cx);
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCreateBranch,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_tag",
                            "icons/tag.svg",
                            "Create tag here…",
                            "T",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, window, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.tag_name_input.update(cx, |i, cx| i.clear(cx));
                                this.modal = Some(Modal::CreateTag {
                                    target_hash: h_tg.clone(),
                                    target_short: s_tg.clone(),
                                });
                                let fh = this.tag_name_input.read(cx).focus_handle.clone();
                                fh.focus(window, cx);
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCreateTag,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                    .child(
                        menu_row(
                            "cm_cherry",
                            "icons/cherry.svg",
                            if is_head {
                                "Cherry-pick (at HEAD)"
                            } else {
                                "Cherry-pick…"
                            },
                            "P",
                            is_head,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.modal = Some(Modal::ConfirmCherryPick {
                                    hash: h_cp.clone(),
                                    short_hash: s_cp.clone(),
                                    subject: m_cp.clone(),
                                });
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitCherryPick,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_revert",
                            "icons/rotate-ccw.svg",
                            "Revert commit…",
                            "R",
                            false,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.modal = Some(Modal::ConfirmRevert {
                                    hash: h_rv.clone(),
                                    short_hash: s_rv.clone(),
                                    subject: m_rv.clone(),
                                });
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitRevert,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        div()
                            .id("cm_fixup_tt")
                            .on_hover(cx.listener({
                                let sha = commit.short_hash.clone();
                                let dis = self.status.staged.is_empty();
                                move |this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::CommitFixup,
                                        sha.clone(),
                                        dis,
                                        *hov,
                                        cx,
                                    );
                                }
                            }))
                            .child(menu_row(
                                "cm_fixup",
                                "icons/check.svg",
                                "Fixup staged here",
                                "F",
                                self.status.staged.is_empty(),
                                false,
                                Some(Box::new(cx.listener({
                                    let hf = commit.hash.clone();
                                    let sf = commit.short_hash.clone();
                                    move |this, _, _, cx| {
                                        this.commit_ctx_menu = None;
                                        this.tooltip_active = None;
                                        this.do_fixup_commit(hf.clone(), sf.clone());
                                        cx.notify();
                                    }
                                }))),
                            )),
                    )
                    .child(menu_row(
                        "cm_ireb",
                        "icons/history.svg",
                        "Interactive rebase…",
                        "",
                        false,
                        false,
                        Some(Box::new(cx.listener(|this, _, _, cx| {
                            this.commit_ctx_menu = None;
                            this.open_interactive_rebase_modal(8);
                            cx.notify();
                        }))),
                    ))
                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                    .child(
                        menu_row(
                            "cm_reset_soft",
                            "icons/undo.svg",
                            if is_head {
                                "Reset here (at HEAD)"
                            } else {
                                "Reset here (soft)…"
                            },
                            "",
                            is_head,
                            false,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.modal = Some(Modal::ConfirmReset {
                                    hash: h_rs.clone(),
                                    short_hash: s_rs.clone(),
                                    subject: m_rs.clone(),
                                    hard: false,
                                });
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitResetSoft,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    )
                    .child(
                        menu_row(
                            "cm_reset_hard",
                            "icons/alert.svg",
                            if is_head {
                                "Reset hard (at HEAD)"
                            } else {
                                "Reset here (hard)…"
                            },
                            "",
                            is_head,
                            true,
                            Some(Box::new(cx.listener(move |this, _, _, cx| {
                                this.commit_ctx_menu = None;
                                this.tooltip_active = None;
                                this.modal = Some(Modal::ConfirmReset {
                                    hash: h_rh.clone(),
                                    short_hash: s_rh.clone(),
                                    subject: m_rh.clone(),
                                    hard: true,
                                });
                                cx.notify();
                            }))),
                        )
                        .on_hover(cx.listener({
                            let sha = commit.short_hash.clone();
                            move |this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::CommitResetHard,
                                    sha.clone(),
                                    is_head,
                                    *hov,
                                    cx,
                                );
                            }
                        })),
                    ),
            )
            .into_any_element()
    }

    // ========================================================================
    // RENDER: POPOVERS (Repo · Branch · Sync overflow menu with Force push)
    // ========================================================================

    fn render_repo_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let mut recent = self.config.recent_repos.clone();
        recent.sort_by_key(|r| !self.config.is_repo_pinned(r));
        div()
            .id("repo_pop_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.popover = ActivePopover::None;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.popover = ActivePopover::None;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(42.0))
                    .left(px(44.0))
                    .w(px(360.0))
                    .max_h(px(460.0))
                    .overflow_hidden()
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(SPACE_2))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .child(self.popover_item("act_open_repo", "icons/folder.svg", "Open local repository…", "Ctrl+O", cx.listener(|this, _, _, cx| {
                        this.popover = ActivePopover::None;
                        this.pick_folder_for("open", cx);
                    })))
                    .child(self.popover_item("act_clone_repo", "icons/cloud.svg", "Clone repository…", "", cx.listener(|this, _, _, cx| {
                        this.popover = ActivePopover::None;
                        this.modal = Some(Modal::Clone);
                        cx.notify();
                    })))
                    .child(self.popover_item("act_new_repo", "icons/plus.svg", "New repository…", "", cx.listener(|this, _, _, cx| {
                        this.popover = ActivePopover::None;
                        this.modal = Some(Modal::NewRepo);
                        cx.notify();
                    })))
                    .child(self.popover_item("act_new_win", "icons/external.svg", "Open in new window", "", cx.listener(|this, _, _, cx| {
                        this.popover = ActivePopover::None;
                        this.do_open_in_new_window();
                        cx.notify();
                    })))
                    .when_some(self.repo_path.clone(), |d, cur_rp| {
                        d.child(self.popover_item("act_open_editor", "icons/code.svg", "Open in code editor", "", cx.listener(move |this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            if let Err(e) = git_ops::open_in_editor(&cur_rp, &this.config.editor) {
                                this.show_error(e);
                            }
                            cx.notify();
                        })))
                    })
                    .child(self.popover_item("act_mission_ctrl", "icons/history.svg", "Mission Control dashboard…", "", cx.listener(|this, _, _, cx| {
                        this.popover = ActivePopover::None;
                        this.open_mission_control(cx);
                    })))
                    .when(!recent.is_empty(), |d| {
                        let rec_h = crate::popup_list::max_popup_height(self.config.window_height, 260.0, 320.0);
                        let row_h = 34.0_f32;
                        let rec_len = recent.len();
                        let vis_rows = ((rec_h / row_h).floor() as usize).max(1);
                        let sb = crate::popup_list::render_popup_scrollbar_live(&self.repo_pop_scroll, rec_len, vis_rows, rec_h, &p);
                        d.child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                            .child(div().px(px(8.0)).py(px(2.0)).text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted)).child(format!("ADDED REPOSITORIES ({rec_len})")))
                            .child(
                                div().flex().items_stretch().gap(px(4.0))
                                    .child(
                                        uniform_list(
                                            "repo_pop_list",
                                            rec_len,
                                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                                let p = this.palette;
                                                range.map(|idx| {
                                                    let r = recent[idx].clone();
                                                    let rp = PathBuf::from(&r);
                                                    let name = this.config.repo_display_name(&rp);
                                                    let is_cur = this.repo_path.as_ref().is_some_and(|cur| cur.to_string_lossy().replace('\\', "/") == r);
                                                    let is_clone = repo_has_remote(&rp);
                                                    let is_pinned = this.config.is_repo_pinned(&r);
                                                    let r_open = rp.clone();
                                                    let r_pin = r.clone();
                                                    let r_del = r.clone();
                                                    let r_ctx = r.clone();
                                                    div()
                                                        .id(("rec_repo", idx))
                                                        .h(px(row_h))
                                                        .w_full()
                                                        .px(px(8.0))
                                                        .rounded(px(R_MD))
                                                        .bg(if is_cur { rgb(p.bg_selected) } else { rgba(TRANSPARENT) })
                                                        .hover(|s| s.bg(rgb(p.bg_hover)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .cursor_default()
                                                        .on_click(cx.listener(move |this, _, _, cx| this.open_repo(r_open.clone(), cx)))
                                                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                            cx.stop_propagation();
                                                            this.ctx_menu = Some(CtxMenu::Repo {
                                                                path: r_ctx.clone(),
                                                                pos: ev.position,
                                                            });
                                                            cx.notify();
                                                        }))
                                                        .child(
                                                            div().flex().items_center().gap(px(8.0)).min_w_0().flex_1()
                                                                .child(div().truncate().text_size(px(FONT_SM)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(name))
                                                                .child(pill_badge(
                                                                    if is_clone { "REMOTE" } else { "LOCAL" },
                                                                    if is_clone { p.accent } else { p.text_muted },
                                                                    if is_clone { p.accent_bg } else { p.bg_elevated },
                                                                )),
                                                        )
                                                        .child(
                                                            div().flex().items_center().gap(px(4.0)).flex_shrink_0()
                                                                .child({
                                                                    let rp_ed = rp.clone();
                                                                    div().id(("ed_repo", idx)).p(px(3.0)).rounded(px(R_SM))
                                                                        .hover(|s| s.bg(rgb(p.accent_bg)))
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.popover = ActivePopover::None;
                                                                            if let Err(e) = git_ops::open_in_editor(&rp_ed, &this.config.editor) {
                                                                                this.show_error(e);
                                                                            }
                                                                            cx.notify();
                                                                        }))
                                                                        .child(icon("icons/code.svg", 12.0, p.text_muted))
                                                                })
                                                                .child(
                                                                    div().id(("pin_repo", idx)).px(px(4.0)).py(px(1.0)).rounded(px(R_SM))
                                                                        .hover(|s| s.bg(rgb(p.accent_bg))).text_size(px(12.0))
                                                                        .text_color(rgb(if is_pinned { p.mod_fg } else { p.text_muted })).cursor_pointer()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            let pinned = this.config.toggle_pin_repo(&r_pin);
                                                                            this.set_toast(if pinned { "Pinned repository" } else { "Unpinned repository" }, false);
                                                                            cx.notify();
                                                                        }))
                                                                        .child(if is_pinned { "★" } else { "☆" }),
                                                                )
                                                                .child(
                                                                    div().id(("rem_repo", idx)).p(px(2.0)).rounded(px(R_SM))
                                                                        .hover(|s| s.bg(rgb(p.del_bg)))
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.config.remove_repo(&r_del);
                                                                            cx.notify();
                                                                        }))
                                                                        .child(icon("icons/x.svg", 12.0, p.text_muted)),
                                                                ),
                                                        )
                                                }).collect()
                                            }),
                                        )
                                        .track_scroll(&self.repo_pop_scroll)
                                        .h(px(rec_h))
                                        .flex_1(),
                                    )
                                    .when_some(sb, |d2, bar| d2.child(bar)),
                            )
                    }),
            )
    }

    fn popover_item(
        &self,
        id: &'static str,
        icon_path: &'static str,
        label: &'static str,
        shortcut: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let p = self.palette;
        div()
            .id(id)
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(R_MD))
            .hover(|s| s.bg(rgb(p.bg_hover)))
            .flex()
            .items_center()
            .justify_between()
            .cursor_default()
            .on_click(on_click)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(icon(icon_path, 13.0, p.text_sec))
                    .child(
                        div()
                            .text_size(px(FONT_SM))
                            .text_color(rgb(p.text_pri))
                            .child(label),
                    ),
            )
            .when(!shortcut.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_muted))
                        .child(shortcut),
                )
            })
    }

    fn render_branch_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let bf = self
            .branch_filter_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let mut local: Vec<BranchInfo> = self
            .branches
            .iter()
            .filter(|b| {
                !b.is_remote && (bf.is_empty() || b.name.to_ascii_lowercase().contains(&bf))
            })
            .cloned()
            .collect();
        let rec_branches: Vec<String> = self
            .repo_path
            .as_ref()
            .and_then(|rp| {
                self.config
                    .recent_branches
                    .get(&rp.to_string_lossy().replace('\\', "/"))
            })
            .cloned()
            .unwrap_or_default();
        local.sort_by_key(|b| {
            let (grp, name) = branch_sort_key(&b.name);
            let rec_rank = if grp == 0 {
                0
            } else {
                rec_branches
                    .iter()
                    .position(|r| r == &b.name)
                    .map(|i| 1 + i)
                    .unwrap_or(100)
            };
            (grp, rec_rank, name)
        });
        let mut remote: Vec<BranchInfo> = self
            .branches
            .iter()
            .filter(|b| {
                b.is_remote
                    && !matches!(b.name.as_str(), "origin" | "upstream")
                    && !b.name.ends_with("/HEAD")
                    && (bf.is_empty() || b.name.to_ascii_lowercase().contains(&bf))
            })
            .cloned()
            .collect();
        remote.sort_by_key(|b| branch_sort_key(&b.name));

        div()
            .id("branch_pop_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.popover = ActivePopover::None;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.popover = ActivePopover::None;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(42.0))
                    .left(px(190.0))
                    .w(px(310.0))
                    .max_h(px(460.0))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(SPACE_2))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_2))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .child(self.branch_filter_input.clone())
                    .child(self.popover_item("act_new_branch", "icons/plus.svg", "New branch…", "", cx.listener(|this, _, window, cx| {
                        this.popover = ActivePopover::None;
                        this.tooltip_active = None;
                        this.modal = Some(Modal::NewBranch);
                        let fh = this.new_branch_input.read(cx).focus_handle.clone();
                        fh.focus(window, cx);
                        cx.notify();
                    })).on_hover(cx.listener(|this, hov: &bool, _, cx| {
                        this.set_hover_tooltip(TooltipId::BranchCreate, String::new(), false, *hov, cx);
                    })))
                    .child(
                        div().flex().items_center().gap(px(4.0))
                            .child(secondary_btn("br_ren", "Rename…", &p).flex_1().h(px(24.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(TooltipId::BranchRename, String::new(), false, *hov, cx);
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.popover = ActivePopover::None;
                                    this.open_rename_branch_modal(cx);
                                })))
                            .child(secondary_btn("br_mrg", "Merge…", &p).flex_1().h(px(24.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(TooltipId::BranchMerge, String::new(), false, *hov, cx);
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.popover = ActivePopover::None;
                                    this.modal = Some(Modal::MergeBranch { no_ff: false, squash: false });
                                    cx.notify();
                                })))
                            .child(secondary_btn("br_rbs", "Rebase…", &p).flex_1().h(px(24.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(TooltipId::BranchRebase, String::new(), false, *hov, cx);
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.popover = ActivePopover::None;
                                    this.modal = Some(Modal::RebaseBranch);
                                    cx.notify();
                                }))),
                    )
                    .child({
                        let mut rows: Vec<(bool, Option<BranchInfo>, String)> = Vec::new();
                        if !local.is_empty() {
                            rows.push((false, None, format!("LOCAL ({})", local.len())));
                            for b in local { rows.push((false, Some(b), String::new())); }
                        }
                        if !remote.is_empty() {
                            rows.push((true, None, format!("REMOTE ({})", remote.len())));
                            for b in remote { rows.push((true, Some(b), String::new())); }
                        }
                        let total = rows.len();
                        let list_h = crate::popup_list::max_popup_height(self.config.window_height, 260.0, 340.0);
                        let row_h = 28.0_f32;
                        let vis_rows = ((list_h / row_h).floor() as usize).max(1);
                        let sb = crate::popup_list::render_popup_scrollbar_live(&self.branch_pop_scroll, total, vis_rows, list_h, &p);
                        div()
                            .flex()
                            .items_stretch()
                            .gap(px(4.0))
                            .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                            .child(
                                uniform_list(
                                    "branch_pop_list",
                                    total,
                                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                        let p = this.palette;
                                        range.map(|idx| {
                                            let (is_rem, b_opt, hdr) = &rows[idx];
                                            if let Some(b) = b_opt.clone() {
                                                let is_pri = !*is_rem && (b.name == "main" || b.name == "master");
                                                let is_sel = this.branch_pop_selected_ix == idx || b.is_current;
                                                let bname = b.name.clone();
                                                let bdel = b.name.clone();
                                                let b_ctx = b.clone();
                                                let is_remote = *is_rem;
                                                div()
                                                    .id(("bpopr", idx))
                                                    .h(px(row_h))
                                                    .w_full()
                                                    .px(px(8.0))
                                                    .rounded(px(R_MD))
                                                    .bg(if is_sel { rgb(p.bg_selected) } else { rgba(TRANSPARENT) })
                                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .cursor_default()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if !b.is_current {
                                                            this.request_checkout_branch(bname.clone(), is_remote);
                                                        }
                                                        cx.notify();
                                                    }))
                                                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                        cx.stop_propagation();
                                                        this.ctx_menu = Some(CtxMenu::Branch {
                                                            branch: b_ctx.clone(),
                                                            pos: ev.position,
                                                        });
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div().flex().items_center().gap(px(6.0)).min_w_0().flex_1()
                                                            .child(icon(if b.is_current { "icons/check.svg" } else { "icons/branch.svg" }, 11.5, if is_remote || b.is_current { p.accent } else { p.text_muted }))
                                                            .child(div().truncate().text_size(px(FONT_SM)).font_weight(if is_pri || b.is_current { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).text_color(rgb(if is_remote || b.is_current { p.accent } else { p.text_pri })).child(b.name.clone()))
                                                            .when(is_pri, |d| d.child(pill_badge("DEFAULT", p.add_fg, p.add_bg))),
                                                    )
                                                    .when(!is_remote && !b.is_current, |d| {
                                                        let bdel_tt = b.name.clone();
                                                        d.child(
                                                            div().id(("del_b", idx)).p(px(2.0)).rounded(px(R_SM)).hover(|s| s.bg(rgb(p.del_bg)))
                                                                .on_hover(cx.listener(move |this, hov: &bool, _, cx| {
                                                                    this.set_hover_tooltip(TooltipId::BranchDelete, bdel_tt.clone(), false, *hov, cx);
                                                                }))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.tooltip_active = None;
                                                                    this.popover = ActivePopover::None;
                                                                    this.open_delete_branch_dialog(&bdel, false, cx);
                                                                }))
                                                                .child(icon("icons/trash.svg", 11.0, p.text_muted)),
                                                        )
                                                    })
                                            } else {
                                                div().id(("bpoph", idx)).h(px(row_h)).w_full().px(px(6.0)).flex().items_center()
                                                    .text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted))
                                                    .child(hdr.clone())
                                            }
                                        }).collect()
                                    }),
                                )
                                .track_scroll(&self.branch_pop_scroll)
                                .h(px(list_h))
                                .flex_1(),
                            )
                            .when_some(sb, |d, bar| d.child(bar))
                    }),
            )
    }

    fn render_sync_menu_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .id("sync_pop_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.popover = ActivePopover::None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.popover = ActivePopover::None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(42.0))
                    .right(px(180.0))
                    .w(px(230.0))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.popover_item(
                        "sm_fetch",
                        "icons/refresh.svg",
                        "Fetch origin",
                        "",
                        cx.listener(|this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            this.do_fetch();
                            cx.notify();
                        }),
                    ))
                    .child(self.popover_item(
                        "sm_pull",
                        "icons/download.svg",
                        "Pull",
                        "",
                        cx.listener(|this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            this.do_pull();
                            cx.notify();
                        }),
                    ))
                    .child(self.popover_item(
                        "sm_pull_rb",
                        "icons/download.svg",
                        "Pull (--rebase)",
                        "",
                        cx.listener(|this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            this.do_pull_rebase();
                            cx.notify();
                        }),
                    ))
                    .child(self.popover_item(
                        "sm_push",
                        "icons/upload.svg",
                        "Push",
                        "",
                        cx.listener(|this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            this.do_push(false);
                            cx.notify();
                        }),
                    ))
                    .child(self.popover_item(
                        "sm_push_tags",
                        "icons/tag.svg",
                        "Push all tags",
                        "",
                        cx.listener(|this, _, _, cx| {
                            this.popover = ActivePopover::None;
                            this.do_push_tags_all();
                            cx.notify();
                        }),
                    ))
                    .child(div().h(px(1.0)).my(px(4.0)).bg(rgb(p.border_subtle)))
                    .child(
                        div()
                            .id("sm_force_push")
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(R_MD))
                            .hover(|s| s.bg(rgb(p.del_bg)))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.popover = ActivePopover::None;
                                this.modal = Some(Modal::ConfirmForcePush);
                                cx.notify();
                            }))
                            .child(icon("icons/alert.svg", 13.0, p.del_fg))
                            .child(
                                div()
                                    .text_size(px(FONT_SM))
                                    .text_color(rgb(p.del_fg))
                                    .child("Force push (--force-with-lease)"),
                            ),
                    ),
            )
    }

    // ========================================================================
    // RENDER: TIMING LOG DRAWER (debug panel opened from status bar)
    // ========================================================================

    fn render_timing_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let rows = self.timing.recent(8);
        div()
            .h(px(156.0))
            .bg(rgb(p.bg_panel))
            .border_t_1()
            .border_color(rgb(p.border))
            .p(px(SPACE_2))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_sec))
                            .child("TIMING LOG (oxide-core)"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("clear_timings")
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(p.accent))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.timing.clear();
                                        cx.notify();
                                    }))
                                    .child("Clear"),
                            )
                            .child(
                                div()
                                    .id("close_timings")
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_timings = false;
                                        cx.notify();
                                    }))
                                    .child(icon("icons/x.svg", 12.0, p.text_muted)),
                            ),
                    ),
            )
            .children(rows.into_iter().map(|r| {
                let mut flags = Vec::new();
                if r.parallel {
                    flags.push("rayon");
                }
                if r.cache_hit {
                    flags.push("cache");
                }
                let flag_str = if flags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", flags.join(","))
                };
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(FONT_XS))
                    .child(div().text_color(rgb(p.text_pri)).child(format!(
                        "{} ({}){}  ·  {} items",
                        r.op, r.backend, flag_str, r.items
                    )))
                    .child(
                        div()
                            .text_color(rgb(p.add_fg))
                            .child(format!("{:.2} ms", r.duration_ms)),
                    )
            }))
    }

}

