# Changelog — OxideGit (GPUI 0.3.0 + `oxide-core`)

All notable changes to OxideGit are documented here.

## `v1.0.0` (2026-12-26)

### Released
- Bumped workspace version from `0.5.0` → **`1.0.0`** across `Cargo.toml`, `OxideGit.iss`, `package_portable.ps1`, and UI/diagnostics strings.
- **Phase 12 UX & Reliability Polish (items #1–#12):**
  - Shared virtualized scrollable popup list across pickers, Tools menu & `Ctrl+K` palette.
  - Word/character-level diff highlighting (`Word only` / `Subtle line` / `Full line`) and split diff view pairing fix (`OLD`/`NEW` headers, fixed gutters, wrap toggle, proportional horizontal scrollbar).
  - Side-by-side cherry-pick searchable branch selectors on both panes.
  - Single `action_registry.rs` generating palette & grouped Tools submenus with consistent icons across every action.
  - Redesigned Pull Request screen (collapsible PR list rail, path-sorted file list w/ `Viewed` tooltip, merged checks badge, inline hover `+` comment threads, `Review changes (N)` popup, build-artifacts warning banner w/ `Add to .gitignore`).
  - Unified custom frameless title bar (`WindowControlArea`, snap layouts, `Alt+Space`, responsive collapse).
  - Motion tokens & interruptible animations (`motion.rs`, Win32 Reduce Motion respect, zero idle redraw).
  - Redesigned calm toast notifications (`ToastKind`/`ToastAction`, max 3 stacked, repeat merge, hover/unfocused pause, remaining-time bar) + titlebar bell unread badge & Notification Center.
  - Central invalidation-based auto-refresh system (`refresh.rs`: `RefreshScope` bitflags, exhaustive `WriteAction` enum covering all 105 write sites, optimistic PR updates w/ rollback, stale generation guards, rate-limit-aware background GitHub polling paused when unfocused, `.git/` ref & cross-tab ping watcher).
- **Bug Fix — PR Review HTTP 422:**
  - `parse_github_error_body()` surfaces GitHub `errors[]` details instead of generic `"Unprocessable Entity"`.
  - Atomic `submit_pr_review_with_comments()` sends pending inline comments with the review; preserves draft comment & pending comments until accepted.
  - Detects self-authored PRs (`is_own_pr()`) and disables `Approve` / `Request changes` with a clear explanation (GitHub only permits `Comment` on your own PR).
- Verified `66+` unit tests + `repo_suite` integration suite, **0 errors / 0 warnings**, and warm `bench_v1 --check` (`ALL BUDGETS PASS`).
- Checklist reconciled to **`281` done · `0` in progress · `0` not started**.
- Finished all 23 remaining `in progress` items:
  - **PRs:** `State:` / `Mergeable` breakdown + opt-in `Confirm admin bypass` checkbox in `Modal::MergePr`, background GitHub notification polling inside `auto_fetch`.
  - **Cherry-Pick:** `author:`/`date:`/`#ticket` per-pane filters, `applied → <target_sha>` link badge, `Shift`-click range selection, existing clean worktree reuse (`git worktree list --porcelain`), persistent `cherry-pick-history.log` (`History: N` badge), & conflict auto-routing to Conflict Resolver.
  - **Lists, Inputs & Platform:** `Ctrl+,` / `Ctrl+Shift+A` shortcuts, Commit Details file multi-select checkboxes, `Clone` `Cancel` button (`clone_cancel`), `pending-op.txt` persistence helpers, 45-word commit typo dictionary, GitLab/Bitbucket/Azure DevOps web URL builder (`other_host_web_url`), `normalize_shortcut_key()`, and `accessibility_action_label()`.

## `v1.0.0-rc1` (2026-12-25)

### Added
- **Reliability (Phase 10):**
  - `.git/index.lock` detection, confirmed safe removal (`Modal::ConfirmRemoveIndexLock`), and automatic recovery prompt on failed Git ops.
  - `Branch Cleanup` modal (`Tools ▾` & `Ctrl+K`) listing merged, `[gone]` upstream, and 30+ day stale local branches with confirmed bulk safe delete (`git branch -d`).
  - `HTTP Proxy` and `Custom CA Bundle` settings in `Settings → General` with `15s`/`60s` `curl` timeouts and clear offline/DNS/TLS/proxy guidance.
  - `Optimize Speed (fsmonitor)` action enabling `core.fsmonitor`, `core.untrackedCache`, and `commit-graph write --reachable`.
  - Long-line shaping guard (`MAX_RENDER_LINE_CHARS = 1,600` UTF-8-safe truncation) in `diff_view.rs`.
  - `CRLF` / `LF` / `Mixed` and `Non-UTF-8` badges in the Changes diff header.
  - Crash-safe conflict result drafts persisted under `%APPDATA%\OxideGit\conflict-drafts\`.
  - Environment warnings (bare repo, WSL/network UNC path, Windows `core.longpaths`).
  - Automated integration test repository suite (`crates/oxide-core/tests/repo_suite.rs`).
- **Usability, Accessibility & Tabs (Phases 7–11):**
  - Multi-repo tab strip (`open_repo_tabs`) & persisted window bounds (`window_x`, `window_y`, `window_width`, `window_height`).
  - Smart tooltips (`tooltips.rs`) with `Detailed | Short | Off` mode, 500 ms hover delay, and 0 compiler warnings.
  - Offline status banner with `Queue Push`, `Retry Fetch`, and automatic flush on reconnect.
  - Signed commit badges (`Verified` / `Bad Sig` / `Signed`), `Copy msg`, `SHA+msg`, `Copy path`, and History `7d/30d/90d`, `Mine`, and `Path` filters.
  - `High Contrast` dark/light palette, `Reduced Motion` toggle, and opt-in telemetry toggle (off by default).
  - `.gitattributes` preset chips, LFS `Track`/`Untrack`, Submodule `Add`/`Remove`, Partial clone (`--filter=blob:none`), external `difftool` & `mergetool`.
  - `First-Run Tour`, `What's New`, `Undo Timeline & Recovery` (with live `index.lock` status), `USER_GUIDE.md`, `CONTRIBUTING.md`, `PRIVACY.md`, and `THIRD_PARTY_LICENSES.md`.
  - Automated benchmark budget checks (`bench_v1 --check`).
- **PR Workflow, Keyboard Navigation & Core Expansion (50-item sweep):**
  - `Up`/`Down`/`j`/`k` keyboard navigation across Changes, History, Stashes, and PRs, plus `Space` to stage/unstage in Changes.
  - `Copy diff` in Changes diff header, `Copy branch/tag name` in History context menu, `Copy title` in PR Details.
  - GitHub API helpers for PR labels, reviewers, assignees, inline & multi-line review comments, replies, comment edit/delete, thread resolve/unresolve, auto-merge, Dependabot security alerts, and user notifications.
  - `Auto-Merge` button in `Modal::MergePr`, `Add Current` button in `Modal::Workspaces`, `Check GitHub` in Notification Center, and `Start w/ Win` / `Tray Icon` / `Single Inst` settings toggles.
  - Cherry-pick continue/skip/abort/in-progress helpers, ref compare helpers, RTL text detection, ticket ID extractor, type-to-find matcher, image paste detector, and `@`/`#` mention autocomplete.
- **Preview, Compare & Core Polish (30-item sweep):**
  - `Modal::BranchDiff` (`Swap`, `Copy`, `Cherry-pick →`), `Modal::FilePreview` (Markdown outline TOC & CSV column preview), clickable status-bar branch picker, `Verify Sig` on signed commits, `Load Checks` in PR Details, `Copy Report` in Insights, `Copy Summary` in Security Alerts, updated `Ctrl+/` cheat sheet.
  - `export_branch_zip`, `fetch_file_at_ref`, `list_tags_with_messages`, `verify_commit_signature_detail`, `list_merged_branches`, `fetch_repo_git_dir_size_mb`, `stash_push_path`, `list_pr_labels`, `list_pr_checks`, `get_repo_default_branch`, `is_protected_branch_glob`, `format_duration_ms`, `format_error_with_next_step`.
- **CLI, Diagnostics & Core Expansion (50-item milestone sweep):**
  - Added `oxide.cmd` CLI launcher & relative-path canonicalization (`oxide .` support) in `main.rs`.
  - Added `Copy All` in `Keyboard Shortcuts` cheat sheet, `Config Folder` button in `Settings → General`, and extended redacted `Report a Problem` diagnostics.
  - Added `rebase_continue`/`skip`/`abort`, `merge_continue`/`abort`, `has_rebase_in_progress`, `list_conflicted_files`, `count_repo_commits`, `is_binary_diff_bytes`, `list_submodule_status_lines`, `fetch_branch_tracking_info`, `detect_other_git_host` (GitLab/Bitbucket/Azure), `list_pr_reviewers`/`assignees`, `format_conflict_progress`, `detect_preview_kind`, `sanitize_branch_name`, `is_valid_git_remote_url`, `format_bytes_human`.
  - Reconciled stale checklist statuses in `feature_parity_checklist.md` against verified code (`InteractiveRebase`, multi-select files, `Pending review`, `ShortcutCheatSheet`, tooltips shortcuts, Explorer menu).
- **Packaging, Phase 6b PR Review UI, Cherry-pick Preview & Interaction Polish (Tracks 1–4):**
  - **Track 1 — Packaging, Windows Startup Hook, Log Viewer & Cherry-pick Tests:**
    - Added `set_start_with_windows` / `is_start_with_windows_enabled` (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\OxideGit`) and wired `Settings → General` `Start w/ Win` toggle.
    - Added portable packager `scripts/package_portable.ps1` (verified `dist/OxideGit-v1.0.0-rc1-win64.zip`, `11.12 MB`) and Inno Setup script `scripts/OxideGit.iss`.
    - Added `Alerts` / `Log` tabs inside `Modal::Notifications` showing live `TimingLog` entries (backend, op, items, cache hit, ms), active task cancel trigger, `Copy Log`, and `Clear`. Clickable status-bar activity badge opens the Log tab directly.
    - Added `cherry_pick_renames_binary_and_empty_commits` integration test in `repo_suite.rs` — caught and fixed a real bug where `git cherry-pick --empty=drop` exited non-zero (`"now empty"`) on originally `--allow-empty` commits (now skipped cleanly via `git cherry-pick --skip`).
  - **Track 2 — Phase 6b PR Review & Metadata UI:**
    - Auto-loads PR labels, reviewers, assignees, and inline review comments on `select_pr`.
    - Renders labels, reviewer (`rev:@user`), and assignee chips in PR Details header.
    - `PrDetailTab::Files` displays per-file inline review comments plus a compact inline composer (`Line #` + `Post Inline`).
    - `PrDetailTab::Conversation` renders loaded inline comments with `Reply`, `Edit`, `Del`, `Suggest` (`format_suggested_change`), and `Refresh Inline`.
  - **Track 3 — Side-by-side Cherry-Pick Preview & Actions:**
    - Added Preview strip showing apply order count, `Range N of M`, and merge-commit (`-m 1`) warning badge.
    - Added inline `new-target-branch` input + `New Target` button to branch directly from the target branch.
    - Added `Push Now` and `Backport PR…` shortcut buttons beside `Undo Last` after applying.
  - **Track 4 — PDF Preview, History Multi-select, Activity & Shortcuts:**
    - Enabled `Preview` pill for `.pdf` files (`detect_preview_kind`) and added a PDF Preview card with `Open Externally` in `Modal::FilePreview`.
    - Added History row multi-select checkboxes with live `N sel` + `Copy` + `×` chip bar (`format_commit_range_summary`).
    - Added `Shortcuts (N)` button in `Settings → General` displaying `custom_shortcuts` count and opening `ShortcutCheatSheet`.
- **Follow-up Sweep (Tracks 1–5):**
  - Reconciled 17 checklist items against implemented code and verified `bench_v1 --check` (`examples/bench_v1.rs`).
  - Added `Cmp` (`BranchDiff`) and `Squash` (`SquashLastN`) actions to the History multi-select bar; added multi-select checkboxes + `Copy` bar and `filter_type_to_find` ranking to `Modal::Tags`.
  - Added per-commit inline `Diff` preview (`fetch_single_commit_diff_preview`), `Fill range` selector, and explicit `Cherry-pick resume` badge in `ActiveOpBanner`.
  - Added `Resolve` thread button (`resolve_pr_review_thread`), multi-line `start-end` comment composer (`post_pr_multiline_comment`), `@`/`#` mention autocomplete chips, and automatic `.github/PULL_REQUEST_TEMPLATE.md` loading (`fetch_pr_template`).
  - Added native Windows toast notifications on auto-fetch (`send_windows_toast`), pure-Rust localhost TCP single-instance IPC (`instance.port` in `main.rs`), custom shortcut override display + `Reset Overrides` in `Modal::ShortcutCheatSheet`, and active accent styling on `Alerts` / `Log` tabs.
- **Cherry-Pick Options, Live IPC, Multi-Select Stashes & Shortcut Editor:**
  - Added `cherry_pick_to_target_opts` (`-S` re-sign & `Skip hooks` toggles in `Modal::CherryPickSideBySide`), multi-branch persistent basket with `Clear basket`, and `origin` quick-compare target button.
  - Wired live single-instance IPC receiver (`main.rs` → `OxideGitApp::drain_events`) so `oxide <repo>` opens directly in the running window.
  - Added multi-select checkboxes + `N sel` **`Copy` / `×`** bar to Stashes (`render_stashes_view`).
  - Added `Ready` quick filter chip in PRs and inline custom shortcut override inputs (`Save`) in `Modal::ShortcutCheatSheet`.
- **Final Zero-Backlog Polish (`0 not started`):**
  - Added drag-and-drop (`on_drop::<ExternalPaths>`) to open dropped Git folders or append dropped intra-repo files to `.gitignore`.
  - Added smooth `Ctrl+Wheel` / pinch zoom (`on_scroll` / `ScrollEvent`, `0.75x–1.50x`).
  - Upgraded `cherry_pick_to_target_opts` with lightweight sparse temp worktree support (`--no-checkout` + `sparse-checkout init --cone` with automatic fallback).
  - Added batch `Del` for multi-selected Tags (`delete_tags_batch`), batch `Drop` for multi-selected Stashes, `Update` fast-forward target button in Cherry-Pick, `Linked` (`#issue`) PR filter chip, crash-safe redacted error log (`%APPDATA%\OxideGit\logs\oxide-errors.log`), and `Logs` button in `Modal::About`.
  - Smoke-tested extracted portable zip launch (`OxideGit-v1.0.0-rc1-win64.zip`).
- **Release Prep, Deep Gaps & Visual Audit:**
  - Added `github::check_latest_release` / `parse_latest_release_tag` + unit test and **`Check Updates`** button in `Modal::About`.
  - Upgraded `Modal::CodeSearch` scope cycling across `Working` → `HEAD` → all local branches (`code_search_ref`).
  - Added **`Stacked` / `Side-by-side`** layout toggle to `Modal::CherryPickSideBySide` and **`+ upstream`** quick-fill in `Settings → Repo & Remotes`.
  - Added `RELEASE_CHECKLIST.md` and reconciled 9 additional checklist rows (`244 done`, `25 in progress`, `0 not started`).
  - Ran visual audit across Light theme, High Contrast, Compact density, and narrow (`920×650`) window sizes.
- **Interactive Rebase & Fixup (Phase 3):**
  - `Modal::InteractiveRebase` (`History → Rebase`, commit context menu, `Tools ▾`, `Ctrl+K`) with oldest-first execution order, `↑`/`↓` reordering, `Pick`/`Fixup`/`Squash`/`Drop` cycling pills, `5/10/20` range picker, and confirmed `Modal::ConfirmInteractiveRebase` running `git rebase -i` non-interactively via `GIT_SEQUENCE_EDITOR`.
  - One-click `Fixup staged here` (`git commit --fixup=<sha>`) in History commit context menu.
- **Diff, Settings & Onboarding:**
  - Single-line Stage / Unstage (`+`/`−` gutter buttons) with accurate hunk anchor calculation.
  - Rendered side-by-side PNG/JPEG Image Diff (`BEFORE (HEAD)` vs `AFTER (WORKING)`) using GPUI native `img(PathBuf)`.
  - Tabbed `Settings` modal (`General | Repo & Remotes`): Editor, Terminal, Custom Commit Template, Auto-Fetch, UI Mode, live Diff Font Size (`Ctrl+=`/`-`/`0`), System Theme (`Dark | Light | System`), Windows Explorer right-click integration, Remotes Add/Update + confirmed Remove, Repo-local Git Identity, Saved Co-authors CRUD, `.gitignore` launcher.
  - New Repository `.gitignore` template chips (`None | Rust | Node | Python | Go | C/C++`) and `Create README.md` toggle.
  - GitHub token `Verify` button in `Accounts → Saved` and OAuth Device Flow (custom Client ID).

## `v0.5.0`
- **Information Architecture (Phase 9):** context-aware primary toolbar action button, 4 top tabs (`Changes | History | Branches | PRs`), `Tools ▾` menu, prefixed `Ctrl+K` palette (`>`, `@`, `#`, `/`), `Fix a mistake`, `Shortcut Cheat Sheet` (`Ctrl+/`), `Report a Problem` (redacted diagnostics), `Simple / Standard / Advanced` modes, and `DESIGN_RULES.md`.
- **Usability (Phase 7 Groups 1–3):** Copy/GitHub/`.gitignore` quick actions, unified context menus (Files, Local & Remote Branches, Commits, Repos), `Commit & Push`, per-repo/branch commit drafts, branch-name summary prefill, recent messages picker, protected/large/secret warnings, recoverable Discard snapshots, Undo toasts, and next-step error hints.
- **Full Feature Parity Core (Phases 1–6):** Virtualized Changes/History/Stashes/PRs, Bezier commit graph, inline 3-way conflict resolver, Tags, Blame, File History, Worktrees, Workspaces, Reflog, GitHub Actions, Submodules & LFS, multi-account GCM browser OAuth & WinCred PAT storage.
