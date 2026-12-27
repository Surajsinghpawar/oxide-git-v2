/// Superpowers: Live Merge/Rebase Conflict Pre-Flight, Git Time Machine,
/// and Multi-Repo Mission Control Dashboard.

impl OxideGitApp {
    fn request_preflight(&mut self, target: String) {
        let Some(repo) = self.repo_path.clone() else { return };
        if target.is_empty()
            || target == self.status.branch
            || self.preflight_inflight.contains(&target)
            || self.preflight_cache.contains_key(&target)
        {
            return;
        }
        self.preflight_inflight.insert(target.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::preflight_merge(&repo, &target);
            let _ = tx.send(WorkerEvent::PreflightLoaded(target, res));
        });
    }

    fn request_preflight_for_branches(&mut self) {
        let targets: Vec<String> = self
            .branches
            .iter()
            .filter(|b| !b.is_current)
            .take(16)
            .map(|b| b.name.clone())
            .collect();
        for t in targets {
            self.request_preflight(t);
        }
    }

    fn render_preflight_badge(&self, target: &str, p: &Palette) -> gpui::AnyElement {
        match self.preflight_cache.get(target) {
            Some(Ok(pf)) if pf.clean => div()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(R_SM))
                .bg(rgb(p.add_bg))
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.add_fg))
                .child(icon("icons/check.svg", 10.5, p.add_fg))
                .child(format!("Clean merge ({:.0} ms)", pf.ms))
                .into_any_element(),
            Some(Ok(pf)) => {
                let n = pf.conflicting_files.len();
                let w = if n == 1 { "conflict" } else { "conflicts" };
                let preview = if n == 0 {
                    String::new()
                } else {
                    let head: Vec<&str> = pf.conflicting_files.iter().take(2).map(|s| s.as_str()).collect();
                    let extra = if n > 2 { format!(" +{}", n - 2) } else { String::new() };
                    format!(": {}{extra}", head.join(", "))
                };
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded(px(R_SM))
                    .bg(rgb(p.del_bg))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .max_w(px(340.0))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.del_fg))
                    .child(icon("icons/alert.svg", 10.5, p.del_fg))
                    .child(div().truncate().child(format!("{n} {w}{preview}")))
                    .into_any_element()
            }
            Some(Err(_)) => div()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(R_SM))
                .bg(rgb(p.bg_elevated))
                .text_size(px(10.5))
                .text_color(rgb(p.text_muted))
                .child("Pre-flight unavailable")
                .into_any_element(),
            None => div()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(R_SM))
                .bg(rgb(p.bg_elevated))
                .text_size(px(10.5))
                .text_color(rgb(p.text_muted))
                .child(if self.preflight_inflight.contains(target) {
                    "Checking merge…"
                } else {
                    "Merge check pending"
                })
                .into_any_element(),
        }
    }

    // ------------------------------------------------------------------------
    // GIT TIME MACHINE — UNIFIED RESCUE PANEL
    // ------------------------------------------------------------------------

    fn open_time_machine(&mut self, cx: &mut Context<Self>) {
        self.tm_filter = 0; // 0=All, 1=Deleted branches, 2=Reflog, 3=Discard backups
        self.tm_loading = true;
        self.modal = Some(Modal::TimeMachine);
        if let Some(repo) = self.repo_path.clone() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let items = git_ops::load_time_machine(&repo, 60);
                let _ = tx.send(WorkerEvent::TimeMachineLoaded(items));
            });
        } else {
            self.tm_loading = false;
            self.tm_items.clear();
        }
        cx.notify();
    }

    fn render_time_machine_dialog(&self, max_h: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.palette;
        let filter = self.tm_filter;
        let deleted_mem = self.deleted_branches_stack.clone();
        let discard_mem = self.discard_backup_stack.clone();

        let del_count = self
            .tm_items
            .iter()
            .filter(|i| i.kind == git_ops::TimeMachineKind::DeletedBranch)
            .count()
            + deleted_mem.len();
        let reflog_count = self
            .tm_items
            .iter()
            .filter(|i| i.kind == git_ops::TimeMachineKind::Reflog)
            .count();
        let bak_count = self
            .tm_items
            .iter()
            .filter(|i| i.kind == git_ops::TimeMachineKind::DiscardBackup)
            .count()
            + discard_mem.len();
        let all_count = del_count + reflog_count + bak_count;

        let chip = |ix: u8, label: String, active: bool| {
            div()
                .id(("tm_flt", ix as usize))
                .h(px(24.0))
                .px(px(9.0))
                .rounded(px(R_SM))
                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                .border_1()
                .border_color(rgb(if active { p.accent } else { p.border_subtle }))
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(rgb(if active { p.accent } else { p.text_sec }))
                .cursor_default()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tm_filter = ix;
                    cx.notify();
                }))
                .child(label)
        };

        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        let mut r_ix = 0usize;

        // Session deleted branches (instant restore)
        if filter == 0 || filter == 1 {
            for (repo, br, sha) in deleted_mem.iter().rev() {
                let short_s: String = sha.chars().take(7).collect();
                let r2 = repo.clone();
                let b2 = br.clone();
                let s2 = sha.clone();
                let idx = r_ix;
                r_ix += 1;
                rows.push(
                    div()
                        .id(("tm_row", idx))
                        .px(px(12.0))
                        .py(px(8.0))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div().flex().items_center().gap(px(8.0)).min_w_0().flex_1()
                                .child(icon("icons/branch.svg", 13.0, p.del_fg))
                                .child(
                                    div().flex().flex_col().gap(px(1.0)).min_w_0()
                                        .child(div().truncate().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(format!("Deleted branch '{br}'")))
                                        .child(div().truncate().text_size(px(10.5)).text_color(rgb(p.text_muted)).child(format!("Session snapshot · {short_s}"))),
                                ),
                        )
                        .child(secondary_btn(("tm_act", idx), "Restore branch", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                            let b_del = b2.clone();
                            let b_run = b2.clone();
                            let r_run = r2.clone();
                            let s_run = s2.clone();
                            this.deleted_branches_stack.retain(|(_, nb, _)| nb != &b_del);
                            this.run_write_action(WriteAction::CreateBranchAt, "Restoring branch…", move || {
                                git_ops::restore_branch_at_sha(&r_run, &b_run, &s_run)?;
                                Ok(format!("Restored branch '{b_run}'"))
                            }, false);
                            this.modal = None;
                            cx.notify();
                        })))
                        .into_any_element(),
                );
            }
        }

        // Session discard backups (instant restore)
        if filter == 0 || filter == 3 {
            for (repo, rel_path, backup) in discard_mem.iter().rev() {
                let r2 = repo.clone();
                let rp2 = rel_path.clone();
                let b2 = backup.clone();
                let idx = r_ix;
                r_ix += 1;
                rows.push(
                    div()
                        .id(("tm_row", idx))
                        .px(px(12.0))
                        .py(px(8.0))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div().flex().items_center().gap(px(8.0)).min_w_0().flex_1()
                                .child(icon("icons/undo.svg", 13.0, p.mod_fg))
                                .child(
                                    div().flex().flex_col().gap(px(1.0)).min_w_0()
                                        .child(div().truncate().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(format!("Discarded: {rel_path}")))
                                        .child(div().truncate().text_size(px(10.5)).text_color(rgb(p.text_muted)).child("Recoverable working-tree snapshot")),
                                ),
                        )
                        .child(secondary_btn(("tm_act", idx), "Restore file", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                            this.run_undo_action(UndoAction::RestoreDiscard { repo: r2.clone(), rel_path: rp2.clone(), backup: b2.clone() });
                            this.modal = None;
                            cx.notify();
                        })))
                        .into_any_element(),
                );
            }
        }

        // Core scanned items (reflog + deleted branches found in reflog + disk discard backups)
        for item in &self.tm_items {
            let matches = match (filter, item.kind) {
                (0, _) => true,
                (1, git_ops::TimeMachineKind::DeletedBranch) => true,
                (2, git_ops::TimeMachineKind::Reflog) => true,
                (3, git_ops::TimeMachineKind::DiscardBackup) => true,
                _ => false,
            };
            if !matches {
                continue;
            }
            let idx = r_ix;
            r_ix += 1;
            let (ic, col) = match item.kind {
                git_ops::TimeMachineKind::DeletedBranch => ("icons/branch.svg", p.del_fg),
                git_ops::TimeMachineKind::Reflog => ("icons/history.svg", p.accent),
                git_ops::TimeMachineKind::DiscardBackup => ("icons/undo.svg", p.mod_fg),
            };
            let action_btn: Option<gpui::AnyElement> = match item.kind {
                git_ops::TimeMachineKind::DeletedBranch => {
                    if let (Some(br), Some(sha)) = (item.branch_name.clone(), item.sha.clone()) {
                        Some(
                            secondary_btn(("tm_act", idx), "Restore branch", &p)
                                .h(px(24.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(repo) = this.repo_path.clone() {
                                        let b_run = br.clone();
                                        let s_run = sha.clone();
                                        this.run_write_action(WriteAction::CreateBranchAt, "Restoring branch…", move || {
                                            git_ops::restore_branch_at_sha(&repo, &b_run, &s_run)?;
                                            Ok(format!("Restored branch '{b_run}'"))
                                        }, false);
                                        this.modal = None;
                                    }
                                    cx.notify();
                                }))
                                .into_any_element(),
                        )
                    } else {
                        None
                    }
                }
                git_ops::TimeMachineKind::Reflog => item.sha.clone().map(|sha| {
                    let short: String = sha.chars().take(7).collect();
                    secondary_btn(("tm_act", idx), "Branch here…", &p)
                        .h(px(24.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.branch_at_input.update(cx, |i, cx| i.set_value(format!("rescue/{short}"), cx));
                            this.modal = Some(Modal::CreateBranchAt { target_hash: sha.clone(), target_short: short.clone() });
                            cx.notify();
                        }))
                        .into_any_element()
                }),
                git_ops::TimeMachineKind::DiscardBackup => item.backup_path.clone().map(|bp| {
                    secondary_btn(("tm_act", idx), "Reveal backup", &p)
                        .h(px(24.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(parent) = bp.parent() {
                                git_ops::open_in_explorer(parent);
                                this.set_toast("Opened discard backups folder", false);
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                }),
            };

            rows.push(
                div()
                    .id(("tm_row", idx))
                    .px(px(12.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div().flex().items_center().gap(px(8.0)).min_w_0().flex_1()
                            .child(icon(ic, 13.0, col))
                            .child(
                                div().flex().flex_col().gap(px(1.0)).min_w_0()
                                    .child(div().truncate().text_size(px(FONT_XS)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.text_pri)).child(item.title.clone()))
                                    .child(div().truncate().text_size(px(10.5)).text_color(rgb(p.text_muted)).child(format!("{} · {}", item.detail, item.date))),
                            ),
                    )
                    .when_some(action_btn, |d, b| d.child(b))
                    .into_any_element(),
            );
        }

        let body: Vec<gpui::AnyElement> = vec![
            div().flex().items_center().gap(px(6.0)).flex_wrap()
                .child(chip(0, format!("All ({all_count})"), filter == 0))
                .child(chip(1, format!("Deleted branches ({del_count})"), filter == 1))
                .child(chip(2, format!("Reflog ({reflog_count})"), filter == 2))
                .child(chip(3, format!("Discard backups ({bak_count})"), filter == 3))
                .into_any_element(),
            div()
                .rounded(px(R_MD))
                .bg(rgb(p.bg_canvas))
                .border_1()
                .border_color(rgb(p.border_subtle))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(if self.tm_loading {
                    render_diff_empty_state("icons/clock.svg", "Scanning rescue history…", "Reading reflog, deleted branches, and discard snapshots.", p.accent, &p)
                } else if rows.is_empty() {
                    render_diff_empty_state("icons/check-circle.svg", "Nothing to recover here", "Deleted branches, discarded files, and reflog entries appear automatically in this timeline.", p.text_muted, &p)
                } else {
                    div().flex().flex_col().children(rows).into_any_element()
                })
                .into_any_element(),
        ];

        let open_reflog_btn = secondary_btn("tm_reflog_btn", "Open full reflog…", &p)
            .h(px(30.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_reflog_modal();
                cx.notify();
            }))
            .into_any_element();
        let ent_c = cx.entity().clone();
        let ent_s = cx.entity().clone();
        render_dialog_shell_with_focus(
            DialogShellProps {
                size: DialogSize::Large,
                kind: DialogKind::Picker,
                icon_path: "icons/history.svg",
                icon_color: p.accent,
                title: "Git Time Machine".into(),
                description: Some("Recover deleted branches, discarded files, or past commit states from one unified timeline.".into()),
                primary_tone: DialogTone::Neutral,
                motion_t: 1.0,
                max_height_px: max_h,
                remember_label: None,
                remember_checked: false,
                safe_label: "Close".into(),
                primary_label: None,
                primary_enabled: false,
                extra_footer_left: Some(open_reflog_btn),
            },
            body,
            &p,
            Some(&self.dlg_safe_focus),
            Some(&self.dlg_primary_focus),
            move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            |_, _| {},
            None,
        )
    }

    // ------------------------------------------------------------------------
    // MULTI-REPO MISSION CONTROL DASHBOARD
    // ------------------------------------------------------------------------

    fn open_mission_control(&mut self, cx: &mut Context<Self>) {
        self.mc_filter = 0; // 0=All, 1=Dirty, 2=Behind, 3=Attention
        self.mc_loading = true;
        self.modal = Some(Modal::MissionControl);
        let mut seen = HashSet::new();
        let mut paths = Vec::new();
        for s in self.config.open_repo_tabs.iter().chain(self.config.recent_repos.iter()) {
            let key = s.replace('\\', "/").to_lowercase();
            if seen.insert(key) {
                paths.push(PathBuf::from(s));
            }
        }
        if let Some(ref cur) = self.repo_path {
            let key = cur.to_string_lossy().replace('\\', "/").to_lowercase();
            if seen.insert(key) {
                paths.insert(0, cur.clone());
            }
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let over = git_ops::scan_repo_overview(&paths);
            let _ = tx.send(WorkerEvent::MissionControlLoaded(over));
        });
        cx.notify();
    }

    fn do_mission_control_fetch_all(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<PathBuf> = self
            .mc_repos
            .iter()
            .filter(|r| r.has_remote && r.error.is_none() && r.lock_age_secs.is_none())
            .map(|r| r.path.clone())
            .collect();
        if targets.is_empty() {
            self.set_toast("No remote-enabled unlocked repositories to fetch", false);
            return;
        }
        let count = targets.len();
        self.mc_loading = true;
        self.set_toast(format!("Fetching {count} repositories in parallel…"), false);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            std::thread::scope(|s| {
                for repo in &targets {
                    s.spawn(move || {
                        let _ = git_ops::run_git(repo, &["fetch", "--all", "--prune"]);
                    });
                }
            });
            let over = git_ops::scan_repo_overview(&targets);
            let _ = tx.send(WorkerEvent::MissionControlLoaded(over));
        });
        cx.notify();
    }

    fn render_mission_control_dialog(&self, max_h: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.palette;
        let filter = self.mc_filter;
        let total = self.mc_repos.len();
        let dirty_n = self.mc_repos.iter().filter(|r| r.dirty_count > 0).count();
        let behind_n = self.mc_repos.iter().filter(|r| r.behind > 0).count();
        let attn_n = self
            .mc_repos
            .iter()
            .filter(|r| r.has_conflicts || r.lock_age_secs.is_some() || r.error.is_some())
            .count();

        let chip = |ix: u8, label: String, active: bool, col: u32| {
            div()
                .id(("mc_flt", ix as usize))
                .h(px(24.0))
                .px(px(9.0))
                .rounded(px(R_SM))
                .bg(rgb(if active { p.accent_bg } else { p.bg_elevated }))
                .border_1()
                .border_color(rgb(if active { p.accent } else { p.border_subtle }))
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(rgb(if active { p.accent } else { col }))
                .cursor_default()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.mc_filter = ix;
                    cx.notify();
                }))
                .child(label)
        };

        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (ix, r) in self.mc_repos.iter().enumerate() {
            let show = match filter {
                1 => r.dirty_count > 0,
                2 => r.behind > 0,
                3 => r.has_conflicts || r.lock_age_secs.is_some() || r.error.is_some(),
                _ => true,
            };
            if !show {
                continue;
            }
            let r_open = r.path.clone();
            let r_fetch = r.path.clone();
            let is_active = self.repo_path.as_ref() == Some(&r.path);
            let mut badges: Vec<gpui::AnyElement> = Vec::new();
            if r.error.is_some() {
                badges.push(pill_badge("Error", p.del_fg, p.del_bg).into_any_element());
            } else {
                if r.has_conflicts {
                    badges.push(pill_badge("Conflicts", p.del_fg, p.del_bg).into_any_element());
                }
                if let Some(age) = r.lock_age_secs {
                    badges.push(pill_badge(format!("Locked {age}s"), p.mod_fg, p.mod_bg).into_any_element());
                }
                if r.dirty_count > 0 {
                    badges.push(pill_badge(format!("{} changed", r.dirty_count), p.mod_fg, p.mod_bg).into_any_element());
                }
                if r.behind > 0 {
                    badges.push(pill_badge(format!("↓{}", r.behind), p.accent, p.accent_bg).into_any_element());
                }
                if r.ahead > 0 {
                    badges.push(pill_badge(format!("↑{}", r.ahead), p.add_fg, p.add_bg).into_any_element());
                }
                if r.dirty_count == 0 && r.behind == 0 && r.ahead == 0 && !r.has_conflicts && r.lock_age_secs.is_none() {
                    badges.push(pill_badge("Clean", p.add_fg, p.add_bg).into_any_element());
                }
            }
            let sub = if let Some(ref err) = r.error {
                err.clone()
            } else if !r.last_subject.is_empty() {
                format!("{} · {}", r.last_subject, r.last_date)
            } else {
                r.path.display().to_string()
            };

            rows.push(
                div()
                    .id(("mc_row", ix))
                    .px(px(12.0))
                    .py(px(9.0))
                    .border_b_1()
                    .border_color(rgb(p.border_subtle))
                    .bg(if is_active { rgb(p.accent_bg) } else { rgba(TRANSPARENT) })
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div().flex().flex_col().gap(px(3.0)).min_w_0().flex_1()
                            .child(
                                div().flex().items_center().gap(px(6.0)).flex_wrap()
                                    .child(icon("icons/folder.svg", 13.0, if is_active { p.accent } else { p.text_muted }))
                                    .child(div().text_size(px(FONT_XS)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_pri)).child(r.name.clone()))
                                    .when(!r.branch.is_empty(), |d| d.child(pill_badge(r.branch.clone(), p.text_sec, p.bg_elevated)))
                                    .children(badges),
                            )
                            .child(div().truncate().text_size(px(10.5)).text_color(rgb(p.text_muted)).child(sub)),
                    )
                    .child(
                        div().flex().items_center().gap(px(5.0)).flex_shrink_0()
                            .when(r.has_remote && r.error.is_none(), |d| {
                                d.child(secondary_btn(("mc_f", ix), "Fetch", &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                    let rf = r_fetch.clone();
                                    let tx = this.tx.clone();
                                    this.set_toast(format!("Fetching '{}'…", rf.file_name().and_then(|n| n.to_str()).unwrap_or("repo")), false);
                                    std::thread::spawn(move || {
                                        let _ = git_ops::run_git(&rf, &["fetch", "--all", "--prune"]);
                                        let over = git_ops::scan_repo_overview(&[rf]);
                                        if let Some(one) = over.into_iter().next() {
                                            let _ = tx.send(WorkerEvent::MissionControlRepoUpdated(one));
                                        }
                                    });
                                    cx.notify();
                                })))
                            })
                            .child(primary_btn(("mc_o", ix), "Open", true, &p).h(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                                this.open_repo(r_open.clone(), cx);
                                this.modal = None;
                                cx.notify();
                            }))),
                    )
                    .into_any_element(),
            );
        }

        let body: Vec<gpui::AnyElement> = vec![
            div().flex().items_center().gap(px(6.0)).flex_wrap()
                .child(chip(0, format!("All ({total})"), filter == 0, p.text_sec))
                .child(chip(1, format!("Dirty ({dirty_n})"), filter == 1, if dirty_n > 0 { p.mod_fg } else { p.text_sec }))
                .child(chip(2, format!("Behind ({behind_n})"), filter == 2, if behind_n > 0 { p.accent } else { p.text_sec }))
                .child(chip(3, format!("Attention ({attn_n})"), filter == 3, if attn_n > 0 { p.del_fg } else { p.text_sec }))
                .into_any_element(),
            div()
                .rounded(px(R_MD))
                .bg(rgb(p.bg_canvas))
                .border_1()
                .border_color(rgb(p.border_subtle))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(if self.mc_loading {
                    render_diff_empty_state("icons/clock.svg", "Scanning repositories…", "Reading branch, sync, conflict, and lock status across all repositories.", p.accent, &p)
                } else if rows.is_empty() {
                    render_diff_empty_state("icons/folder.svg", "No matching repositories", "Open repositories or adjust the filter above to see them here.", p.text_muted, &p)
                } else {
                    div().flex().flex_col().children(rows).into_any_element()
                })
                .into_any_element(),
        ];

        let refresh_btn = secondary_btn("mc_refresh", "Refresh", &p)
            .h(px(30.0))
            .on_click(cx.listener(|this, _, _, cx| this.open_mission_control(cx)))
            .into_any_element();
        let ent_c = cx.entity().clone();
        let ent_s = cx.entity().clone();
        let ent_all = cx.entity().clone();
        render_dialog_shell_with_focus(
            DialogShellProps {
                size: DialogSize::Large,
                kind: DialogKind::Picker,
                icon_path: "icons/folder.svg",
                icon_color: p.accent,
                title: "Mission Control".into(),
                description: Some("All known repositories at a glance: dirty counts, ahead/behind, conflicts, and stale locks.".into()),
                primary_tone: DialogTone::Primary,
                motion_t: 1.0,
                max_height_px: max_h,
                remember_label: None,
                remember_checked: false,
                safe_label: "Close".into(),
                primary_label: Some("Fetch all".into()),
                primary_enabled: !self.mc_loading && total > 0,
                extra_footer_left: Some(refresh_btn),
            },
            body,
            &p,
            Some(&self.dlg_safe_focus),
            Some(&self.dlg_primary_focus),
            move |_, cx| { let _ = ent_c.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            move |_, cx| { let _ = ent_s.update(cx, |this, cx| { this.modal = None; this.pending_root_focus = true; cx.notify(); }); },
            move |_, cx| { let _ = ent_all.update(cx, |this, cx| this.do_mission_control_fetch_all(cx)); },
            None,
        )
    }
}

impl OxideGitApp {
    fn do_export_selected_commit_html(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            self.show_error("Open a repository first.".to_string());
            return;
        };
        let (hash, title, author, date) = if let Some(det) = self.selected_commit_detail.as_ref() {
            (det.hash.clone(), det.subject.clone(), det.author.clone(), det.local_date.clone())
        } else if let Some(c) = self.commits.first() {
            (c.hash.clone(), c.subject.clone(), c.author.clone(), c.relative_time.clone())
        } else {
            self.show_error("Select a commit in History first.".to_string());
            return;
        };
        match git_ops::export_commit_html_diff(&repo, &hash, &title, &author, &date) {
            Ok(out_path) => {
                let p_str = out_path.to_string_lossy().to_string();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(p_str.clone()));
                let _ = git_ops::open_local_file(&out_path);
                self.set_toast(format!("Exported offline HTML diff (copied path): {}", out_path.file_name().and_then(|n| n.to_str()).unwrap_or("diff.html")), false);
            }
            Err(e) => self.show_error(e),
        }
        cx.notify();
    }
}
