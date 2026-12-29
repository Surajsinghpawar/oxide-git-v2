# Changelog — OxideGit (GPUI 0.3.0 + `oxide-core`)

All notable changes to OxideGit are documented here.

## `v1.4.1` (2026-12-29) — Stable Patch Release

Diff engine & viewer consistency across **Changes**, **History**, **Stashes**, and **PRs**.

### Fixed
- **CRLF vs LF Whole-File Diff Bug (`git_ops.rs`):** `fetch_working_diff` now falls back to `git diff` whenever index and working-tree line endings differ (`has_crlf(old) != has_crlf(new)`), honoring `core.autocrlf`, `core.eol`, and `.gitattributes` instead of showing every unchanged line as deleted/re-added.
- **Partially Staged (`MM`) Diff Parity (`git_ops.rs`):** `fetch_working_diff` now compares the working tree against the **index blob** (`r.index_or_empty()`) instead of `HEAD`, matching `git diff` without mixing staged edits into unstaged diffs.
- **Unified Git Diff Flags & Parser (`git_ops.rs`, `github.rs`):** Aligned `-M` and `--no-textconv` across Changes, History, and Stashes; matched untracked stash (`^3`) fallback to binary detection and a `50,000`-line cap; classified `rename`/`copy`/`similarity`/`mode` lines as `Header` and `Binary files`/`GIT binary patch` as `Note`; delegated `parse_pr_patch_to_diff` directly to `parse_unified_diff`.
- **Diff Viewer Parity & Header Overlaps (`diff_view.rs`, `changes_view_impl.rs`, `history_pane_impl.rs`, `branches_stashes_impl.rs`, `prs_view_impl.rs`):** Wrapped Unified rows now respect `WordOnly` / `SubtleLine` / `FullLine`, word-diff highlights, left accent bars, and `Note` formatting; fixed `+N -M` overlapping **`Explain`** in Changes; standardized truncating `dir_str` + non-shrinking `name` / `+N -M` across all 4 viewers; added missing `rebuild_pr_diff_rows()` in Stashes Unified/Split toggle; added PR diff header `+N -M` stats and horizontal scroll parity.

## `v1.4.0` (2026-12-28) — Stable Release

Predictive Conflict Radar (Option B), critical Windows external-diff & infinite-refresh fix, and veteran Git roadmap review.

### Added
- **Predictive Conflict Radar (Option B — Diff Header Banner + Gutter Highlight):** New pure-Rust `oxide_core::conflict_radar` module scans open PR patches in the background (top 12 open PRs, stale-repo guarded), shows a dismissible amber banner directly below the diff header (`Overlaps PR #N (author) · lines X–Y`, `+N more` pill, **`View PR #N`**, **`Compare`**, **`Dismiss`**), and highlights overlapping diff lines with a `3px` amber left gutter bar.
- **Veteran CLI Roadmap (`feature_parity_checklist.md`):** Documented the ranked **Later (v1.1+)** backlog and explicit out-of-scope items from the 20+ year Git developer review.

### Fixed
- **Windows External Diff Crash (`git_ops.rs`):** Replaced broken `-c diff.external=` (which caused Git for Windows to spawn `""` and fail diffs with `error: cannot spawn : No such file or directory`) with `.env_remove("GIT_EXTERNAL_DIFF")` and `args_with_no_ext_diff()` injecting `--no-ext-diff` across `diff`, `diff-tree`, `diff-files`, `diff-index`, `show`, `stash show`, and `log -p` (including patch-id helpers). Strengthened `sec_06_git_cmd_neutralizes_untrusted_fsmonitor_and_ext_diff` to verify diffs succeed while poisoned config stays blocked.
- **Infinite Refresh Loop on `"conflict"` Filenames (`app.rs`):** Added `is_merge_conflict_error()` matching real Git conflict messages instead of raw `.contains("conflict")` (which false-triggered on filenames like `conflict_radar.rs` after AI Split into Commits → **Stage & prefill**), and removed auto-`refresh_repo()` from read/non-merge error paths (`Snapshot`, `DiffLoaded`, Device Flow, Pickaxe `-S`, `GitHubRepos`, account load, `open_in_editor_at_line`).
- **Calmer Split-Commit Staging (`modals_impl.rs`, `app.rs`):** Switched `Stage & prefill` and `undo_last_split_commit()` from full `refresh_repo()` to silent `apply_refresh(RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR), true)`.

### CI
- **Security Audit Permissions (`.github/workflows/ci.yml`):** Added `permissions: checks: write` + `contents: read` to the `audit` job so `rustsec/audit-check@v2` can post check annotations on `main` pushes without `Resource not accessible by integration`.

## `v1.3.0` (2026-12-28) — Stable Release

Custom `Ctrl+K` commands, inline LFS/submodule status badges, distribution docs, typed `OxideResult` adoption, and **zero Clippy warnings** in `oxide-core` (PRs #47–#49).

### Added
- **Custom User Commands in `Ctrl+K` (PR #48):** `CustomCommand { name, program, args }` + safe array-only `service::run_custom_command` returning typed `OxideResult<String>` (blocks shell wrappers & control chars, redacts stdout/stderr via `ai::redact_secrets`).
- **Inline `Git LFS` & `Submodules (N)` Badges in Changes (PR #48):** Loaded asynchronously on `open_repo` with zero blocking I/O per frame; clicking opens `Modal::SubmodulesLfs`.
- **Typed `OxideResult<T>` Adoption (PR #48):** Added `AppConfig::save_typed(&self) -> OxideResult<()>`.
- **Distribution & Code-Signing Guide (PR #48):** Added `docs/distribution.md` covering automated releases, Authenticode signing secrets, Scoop, WinGet, and manual security checks.

### Quality & CI
- **Zero Clippy Warnings in `oxide-core` (PR #49):** Fixed all **72** warnings in `oxide-core --lib` and enabled strict **`-D warnings`** enforcement in `.github/workflows/ci.yml`.
- **Scoop & WinGet Manifests (PR #47):** Updated manifests for automated release checksums.
- **Cleanup:** Replaced stale `"Help: What's New in v1.0"` palette entry with `"Help: What's New"`.

## `v1.2.0` (2026-12-28) — Stable Release

Distribution automation, verified self-updater, per-repo accent colors, in-app PR CI log viewer, secret zeroization, and further modularization (PR #45).

### Added
- **Automated Tag-Driven Release CI (`.github/workflows/release.yml`):** Pushing any `v*` tag builds Windows x64 `--release`, packages portable zip + `.sha256`, verifies checksum, optionally builds/signs Inno Setup installer, and publishes the GitHub Release.
- **Scoop & WinGet Manifests:** Added `packaging/oxidegit.json` and `packaging/winget/SurajSinghPawar.OxideGit.yaml`.
- **Verified 1-Click Self-Updater (`oxide-core::updater`):** Pure-Rust FIPS 180-4 SHA-256 verification (zero extra deps), HTTPS-only `curl.exe` downloads, env-var-only atomic swap script, typed `OxideResult<T>` errors, wired into **About → Check & update**.
- **Per-Repo Accent Colors:** Added `AppConfig.repo_accents` with automatic switching on repo change and **Repository accent color** controls in **Settings → General** (including **Use global**).
- **In-App PR CI Log Viewer & AI Diagnosis:** **PR → Checks** now provides **`Logs`** (in-app redacted log viewer) and **`Explain CI`** (on failed checks) alongside **`Open`**.
- **Keyboard Hunk Navigation:** Added `[` / `]` bindings in Changes view to jump previous/next diff change when no text input is focused.

### Hardening & Hygiene
- **In-memory secret zeroization (`SEC-17`):** Added pure-Rust volatile `zeroize_bytes` / `zeroize_string` in `accounts.rs` and wiped temporary credential byte copies after `CredWriteW`.
- **Further `app.rs` modularization (`ARCH-01`):** Extracted `changes_view_impl.rs` & `branches_stashes_impl.rs` (`app.rs` down **−59%** from `38,227 → ~15,600 lines`).
- **Tests & Clippy:** Un-ignored `CORR-01` proof test (**169 passed, 0 failed, 0 ignored**) and resolved doc-comment, octal escape, collapsible `if`, and acronym Clippy warnings.

## `v1.1.0` (2026-12-28) — Stable Release

Major hardening, performance, customization, and UX polish release following `v1.0.0` (PRs #34–#43).

### New Features & Customization
- **Customizable Theme Accent Colors (PR #41):** Added 6 curated accent presets (**Blue** [default], **Violet**, **Emerald**, **Teal**, **Amber**, **Rose**) in **Settings → General**, with hand-tuned dark/light contrast tokens while keeping semantic Git diff colors untouched.
- **Sleek Below-Toolbar Progress Bar (PR #40):** Replaced the fixed teleporting bar with a smooth 3 px two-pulse indeterminate rail anchored directly beneath the toolbar for Git, AI, and History operations (with Reduce Motion support).
- **PR & AI Setup Polish (PRs #35–#37):** Clickable searchable PR base branch dropdown (defaulting to repo default branch), `Modal::AiSetupRequired` guard across all 15 AI entry points, **`Open in code editor`** in repo switcher, PR tab open-count badge, immediate AI loading modal with timer/Cancel, and raised AI Fetch Models cap (`40 → 200`) with **Auto (best available)** buttons.
- **Faster Startup (PR #37):** Removed duplicate `AppConfig::load()`, deferred Windows registry & repo discovery off the startup frame, and added a loading screen.

### Security, Data Safety & Supply-Chain Hardening (Phase 14 — PRs #38–#39)
- **Command & Injection Hardening (`SEC-01..16`):** Safe URL/file opening via Win32 `ShellExecuteW`, direct `powershell.exe` spawn with `-LiteralPath`, removed `cmd.exe /C` editor shim injection, `validate_git_remote_url` + `protocol.ext.allow=never`, parameterized GraphQL mutations + `*.ghe.com` support, `core.fsmonitor=false`/`diff.external=`/`core.pager=cat`, Windows reserved-name/traversal guards, leading-dash flag protection, token-authenticated local IPC, env-var toast script, newline-safe `credential fill`, hardened `curl_json`/URL encoding/HTML escaping/rebase scripts, and `NUL` hooks path.
- **Data Safety (`DATA-01..06`):** Guarded `remove_files_from_commit` against active ops & dirty worktrees, atomic `stash_rename` reflog rewrite, bulk destructive confirmation modal (`Modal::ConfirmBulkAction`), atomic `AppConfig::save()` with `.bak` fallback, temp worktree cleanup, and safe `discard_files_bulk`.
- **AI Hardening (`AI-01..09`):** Expanded secret redaction, case-insensitive XML delimiter neutralization, SSRF/plaintext endpoint validation, cloud consent gate, exclusive temp files, CLI bridge stdin helper thread + 60 s timeout, 512 KB response cap, excluded-secret filtering in split commits, and smart-model preview display.
- **Supply Chain & Tooling (`AUDIT-01..03`, `deny.toml`, `fuzz/`):** Upgraded `zbus 6.8.0 → 6.9.0` (`RUSTSEC-2026-0724`), documented GPUI/rav1e unmaintained ignores, added `hostile_names_and_props.rs`, `fuzz/`, WSL fuzz script, Windows Sandbox hostile-launch script/docs, and strict 6-job CI (`fmt`, `clippy`, `test`, `audit`, `deny`, `bench`).

### Performance, Scrolling, Accessibility & Architecture (PRs #39–#43)
- **Smooth AI Settings (PR #43):** Eliminated per-frame blocking `CredReadW` and `policy.json` disk reads via cached state (`refresh_ai_settings_cache`), and capped default visible model chips at 60 with a **`Show all N models`** toggle.
- **Settings & Dialog Scroll/A11y Fixes (PR #42):** Fixed **Settings → AI assistant** bottom clipping with independent bounded scroll panes (`settings_sidebar_scroll` + `settings_content_scroll`), explicit `max_h` on `dlg_scroll_body` across all dialogs, scrollable **Recoverable Discard Snapshots** & Cherry-pick diff preview, `cursor_pointer()` sweep, and `focus_visible` rings.
- **Core Performance (`BENCH-01`, `PERF-01..12`, `RACE-01..04`):** Pure-Rust `resolve_git_dir`, off-UI-thread `BranchDiff` & preview doc reads, debounced resize config save, PR inline comment line index, `O(L)` graph dedup, 4 KB syntax highlight cap, `u64` + `nsecs` incremental stat check, CRLF-preserving conflict resolution & exact context ancestor alignment, throttled unfocused idle polling (`24 ms → 120 ms`), RAM redraw gating, deferred multi-select commit scan, and stride-sampled diff minimap.
- **Modularization (`ARCH-01`, `ARCH-04`):** Split `app.rs` by 45% (`38,227 → ~20,945 lines`) into 5 focused modules (`history_pane_impl.rs`, `menus_popovers_impl.rs`, `prs_view_impl.rs`, `modals_impl.rs`, `accounts_toast_impl.rs`), pinned pre-1.0 `gpui`/`gix`, and introduced typed `OxideError` / `OxideResult<T>` in `oxide-core`.
- **Update Channel:** `Check updates` now checks the **stable** channel (`v1.1.0`) and dynamically reports the running version (`env!("CARGO_PKG_VERSION")`).
- **Installer Signing Ready (`SEC-18`):** Added conditional `#ifdef SIGN_TOOL` Authenticode signing support to `scripts/OxideGit.iss`.

## `v1.0.0` (2026-12-26) — Stable Release

First stable release of **OxideGit** (native Windows desktop Git & GitHub client built with GPUI 0.3.0 + pure-Rust `oxide-core`).

### Highlights (PRs #1–#33)
- **Windows GUI polish & final beta fixes (PRs #31–#33):**
  - Eliminated startup command prompt flash (`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`, PE subsystem `2` / `WINDOWS_GUI`).
  - Fixed AI Explain modal (`Modal::AiResult`) Close button overflow with a fixed top-right **`×`** button and wrapping action toolbar.
  - Added **Remove one or multiple files from a commit or PR** (`git_ops::remove_files_from_commit`): supports added & modified files, PR-safe **New commit** vs **Amend HEAD**, optional **Keep local copies in working tree**, dirty-index refusal & rollback, accurate `Remove (N)` / `Remove file…` button state, and automatic active commit refresh.
  - Fixed 4th+ repository tab promotion into the visible title bar strip with a clickable **`+N`** overflow pill (`promote_active_repo_tab`).
- **AI Assistant & Phase 14 Security Hardening (PRs #17–#30):**
  - Dedicated conditional top-level **`AI ▾`** menu (shown only when configured & authenticated), single Commit toolbar sparkle menu (`AI ▾` with `Preview Prompt`), and dedicated **`AI Assistant`** category in `Ctrl+K` and `Tools`.
  - CLI Bridge sandbox/no-tools lockdown, XML `<untrusted_*>` prompt-injection delimiters, whole-file secret/binary/build exclusions, `"N of M files used"` stats, unified 16+ format secret redaction, preview/confirm gates (`Post as PR comment`, `Draft merge`), safe-path + 1-step **Undo Last Split**, **Cloud Data Notice**, `OrgAiPolicy` org lock, ToS warnings, monthly spend cap, `AI` badges, and `Dismiss` / `Not helpful`.
  - Updated Gemini 3.x defaults (`gemini-3.1-flash-lite` / `gemini-3.5-flash`), 20 s/25 s timeouts with automatic sibling-model fallback on timeout/503/504/429, auto-fetch toggle, and GitHub Models `models.github.ai` browser sign-in.
- **Core Git, PRs & UX Foundation (PRs #1–#16):**
  - Unified word/char diff highlighting & split diff pairing, virtualized scrollable pickers/palette, single `action_registry.rs` & `settings_registry.rs`, reusable Dialog system, custom frameless Windows title bar, motion tokens, calm stacked toasts + Notification Center, central invalidation auto-refresh, Conflict Resolver v2, PR review & inline comment threads, HTTP 422 error parsing, PR-merged branch deletion dialog, and File Hotspots / HTML Diff Export.
- **Verified:** **124/124 tests passing** (60 core unit + 22 real-Git integration + 42 app), **0 compiler errors, 0 warnings**, green GitHub CI across all 33 PRs.
- **Known baseline note:** `bench_v1 --check` passes incremental status (`0.42 ms` warm), 50k diff (`7.8 ms`), and 50k cherry-pick (`24 ms` / `612 ms`, RAM `26–27 MB`); cold full-repo `Changes 100k` and `History 200k` optimization is tracked for `v1.0.1`.

## `v1.0.0-beta.4` (2026-12-26)

### Added & Hardened (PRs #23–#30)
- **AI Hardening (Phase 14 — complete):**
  - Locked down CLI Bridge execution (empty temp sandbox directory, `claude -p --tools ""`, `codex exec --sandbox read-only -`, `gemini -s`, disabled `gh copilot explain` CLI argument injection).
  - Prompt-injection XML delimiters (`<untrusted_*>`) with closing-tag neutralization across every prompt builder, plus `<user_style_preferences>` separation.
  - Expanded whole-file exclusions (`.env*`, private keys/certs, credential files, lockfiles, binaries, `target/`/`node_modules/`/`dist/`/`bin/`/`obj/`) and `"N of M files used"` truncation reporting.
  - Unified secret redaction (`ai::redact_secrets` shared with `service::redact_secrets`) covering 16+ secret formats (GitHub/OpenAI/Anthropic/Google/AWS/Slack/Stripe, JWTs, Bearer headers, basic-auth URLs, OpenSSH keys, `DATABASE_URL`) applied to errors, CI logs, and stderr.
  - Preview/confirm gate for `Post as PR comment`, safe-path validation + 1-step **Undo Last Split** for `Split commits`, and inline **AI Draft Preview** (`Apply draft` / `Discard`) for `Draft merge`.
  - First-use **Cloud Data Notice**, `OrgAiPolicy` org lock (`%PROGRAMDATA%\OxideGit\policy.json`), `CLI Bridge` Terms of Service warning, monthly cloud cost limit (`Off` / `$1` / `$5` / `$10` / `$25`), `AI` pill badges, `Dismiss` / `Not helpful`, and `Preview prompt`.
- **Dedicated `AI ▾` Menu & UX:**
  - Conditional top-level **`AI ▾`** menu next to `Tools ▾` (shown only when AI is configured and authenticated/ready).
  - Single Commit toolbar sparkle menu (`AI ▾`) with **Generate Commit Message**, **Review Staged**, **Split into Commits**, **Undo Last Split**, and **Preview Prompt** (always visible with working-tree/merge fallback).
  - Dedicated **`AI Assistant`** category in `Ctrl+K` and `Tools`.
  - Auto-fetch toggle for available models, local servers, and CLIs (`ai_fetch_gen` stale-response guard).
  - Streamlined **Recommended** providers (`Off`, `GitHub Models`, `Ollama`, `LM Studio`) with collapsible **`More providers ▾`**.
- **Provider Reliability Fixes:**
  - Updated Gemini defaults from retired `gemini-2.5-*` to `gemini-3.1-flash-lite` / `gemini-3.5-flash` and normalized `models/` prefixes.
  - Lowered per-attempt timeouts (20s stream / 25s non-stream), parsed Gemini JSON error arrays, and added automatic fallback across healthy sibling models on timeout/503/504/429.
  - Updated GitHub Models from dead Azure host to `https://models.github.ai/inference/chat/completions` (`openai/gpt-4o-mini` / `openai/gpt-4o`) with one-click **`Sign in with Browser`**.
  - Stripped raw `**bold**` markdown inside Conflict Resolver AI explanations.
- **Cleanup:** Removed unused `do_delete_branch` / `do_delete_branch_opts` methods for a zero-warning release build.
- **Tests:** 59 `oxide-core` unit + 22 integration + 41 `oxide-app` tests passing (including prompt-injection, redaction corpus, CLI lockdown, policy/budget/consent/ToS, fake-provider zero-side-effect, and commit-quality suites).

## `v1.0.0-beta.1` (2026-12-26)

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
