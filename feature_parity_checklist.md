# Feature Parity & Hardening Checklist

> Note: Created at repo root because no prior `feature_parity_checklist.md` existed in `F:\Project\Desktop\oxide-git-v2`.

## Phase 14: AI hardening (status: completed — PRs #27–#29)

### 1. Prompt injection
- [x] **1.1 Delimit untrusted data in every prompt builder** (`crates/oxide-core/src/ai.rs`): Wrap diffs, commit messages, PR titles/bodies, CI logs, error text, and conflict files in explicit untrusted-data boundaries (`<untrusted_*>`) with closing-tag neutralization and `UNTRUSTED_GUARD_INSTRUCTION`.
- [x] **1.2 Harden `custom_style_prompt` separation** (`ai.rs`): Isolated in `<user_style_preferences>` inside the system instruction.
- [x] **1.3 Lock down CLI Bridge execution** (`ai.rs`): `cli_bridge_command_spec()` runs `claude -p --tools ""`, `codex exec --sandbox read-only -`, `gemini -s -p ...` in an empty temp working directory (`TempDirGuard`), and disables `gh copilot explain` CLI arg injection.
- [x] **1.4 Fixed-list action enforcement & confirmation gates**: `AiNlActionMatched` and `SafeErrorAction` strictly select from registered IDs — never execute shell commands.
- [x] **1.5 Preview + click gate + 1-step Undo for mutating AI actions**:
  - `Post as PR comment`: Opens `Modal::AiConfirmPostPrComment` preview/confirm dialog before posting.
  - `Split commits`: Validates `is_safe_repo_relative_path`, previews groups, records previous staged state, and offers **1-step Undo** (`undo_last_split_commit`).
  - `Draft merge`: Shows inline `AI DRAFT PREVIEW` (`Apply draft` / `Discard`) before overwriting `conflict_results[block_idx]`.

### 2. Data protection
- [x] **2.1 Whole-file exclusion policy** (`is_excluded_diff_path`): Excludes `.env*`, private keys/certs, credential files, lockfiles, binaries, and build dirs (`target/`, `node_modules/`, `dist/`, `bin/`, `obj/`).
- [x] **2.2 Redact error text, CI logs, and toast details**: Unified `service::redact_secrets` → `ai::redact_secrets`; applied across `show_error()`, CI logs, CLI/curl stderr, and prompts.
- [x] **2.3 Truncation disclosure & hierarchical diff helper**: `CompressedDiff` reports **`"N of M files used"`** when excluded/truncated, plus `split_diff_by_file()`.
- [x] **2.4 `"Preview prompt"` in `Modal::AiResult`**: Added prompt preview toggle (`record_ai_prompt_preview`) alongside existing `Modal::AiAsk` preview.
- [x] **2.5 Zero-prompt logging guarantee**: Confirmed zero prompt logging; wrapped temp request JSON files in RAII `TempFileGuard`.

### 3. Consent and policy
- [x] **3.1 First-use cloud consent notice**: Added `cloud_consent_accepted`, `needs_cloud_consent()`, and the Settings **Cloud Data Notice** banner stating what is sent, where, and redaction status.
- [x] **3.2 Organization policy overrides**: Added `OrgAiPolicy` (`%PROGRAMDATA%\OxideGit\policy.json` / `OXIDE_AI_POLICY_PATH`) supporting `disable_ai`, `forced_provider`, and `forced_endpoint` (enforced in `check_repo_allowed()` and shown read-only in Settings).
- [x] **3.3 Provider terms-of-use disclosure**: Added `provider_tos_summary()` and prominent amber warning banner on `CliBridge`.

### 4. Trust & cost controls
- [x] **4.1 Clear `"AI"` badge on generated text**: Added consistent `AI` pill badge on `Modal::AiResult`, `Modal::AiConfirmPostPrComment`, `Modal::AiSplitCommits`, and Conflict AI explanation/draft preview.
- [x] **4.2 `"Dismiss"` and `"Not helpful"` controls**: Added on `Modal::AiResult` and Conflict AI explanations (stored locally, zero telemetry).
- [x] **4.3 Monthly cost limit**: Added `monthly_budget_usd`, `spent_month_key`, `spent_month_usd`, and Settings budget selector (`Off`, `$1`, `$5`, `$10`, `$25`).

### 5. Simplicity & dedicated AI menu
- [x] **5.1 Single sparkle menu in Commit toolbar**: Replaced separate `AI commit` / `Review` / `Split` buttons with one compact sparkle menu (`AI ▾`) including `Undo Last Split`.
- [x] **5.2 Consistent icon & label**: Unified `icons/sparkles.svg` and `"AI Assistant"` category across `Ctrl+K`, `Tools`, and `AI`.
- [x] **5.3 Dedicated top-level `AI ▾` menu (conditional visibility)**: Added next to `Tools ▾` in the title bar (`ActivePopover::Ai`, `is_ai_menu_visible()`), shown **only when AI is configured and authenticated/ready**.

### 6. Tests
- [x] **6.1 Prompt-injection test suite** (`prompt_injection_delimiters_and_action_isolation`).
- [x] **6.2 Redaction corpus test** (`redaction_corpus_covers_major_secret_formats` — 16+ secret formats).
- [x] **6.3 Fake-provider zero-side-effect test** (`fake_provider_zero_side_effects_on_temp_repo`).
- [x] **6.4 Commit message quality regression suite** (`commit_message_quality_regression_suite` — 5 diffs).
- [x] **6.5 Policy, consent, budget & ToS test** (`org_policy_budget_consent_and_tos_flags`).
- [x] **6.6 CLI Bridge lockdown & path traversal tests** (`cli_bridge_is_locked_down_and_blocks_gh_arg_injection`, `excludes_sensitive_binary_and_build_paths_and_blocks_traversal`).

---

## Phase 14: Code review findings (status: not started)

> Full read-only code review of `oxide-core` and `oxide-app` (awaiting approval before code changes). Note: shares the "Phase 14" label with "AI hardening" above as requested.

### Critical (5 — all fixed ✅)
- [x] **SEC-01** (`cf00bc0`) `crates/oxide-core/src/git_ops.rs` — Replaced `cmd.exe /C start` in `open_url` with `validate_external_url` + direct `ShellExecuteW`, plus `open_local_file` for PDF/HTML local opens.
- [x] **SEC-02** (`a710bd1`) `crates/oxide-core/src/git_ops.rs` — Removed `cmd.exe` & PowerShell path interpolation in `open_in_terminal`; spawns `powershell.exe` with `Set-Location -LiteralPath $env:OXIDE_REPO_DIR` (`terminal_launch_spec`).
- [x] **SEC-03** (`ba46b8a`) `crates/oxide-core/src/git_ops.rs` — Removed `cmd.exe /C` in `open_in_editor` / `open_in_editor_at_line`; resolves `.exe` first and rejects `cmd.exe` metacharacters on `.cmd`/`.bat` shims.
- [x] **SEC-04** (`5b7d4d2`) `crates/oxide-core/src/git_ops.rs` — Added `validate_git_remote_url` (rejects leading `-` and `ext::`), `-c protocol.ext.allow=never`, and `--` before URLs/paths in `clone_repo_opts_full` and `submodule_add`.
- [x] **PERF-01** (`d3c7467`) `crates/oxide-app/src/app.rs` — Moved `Modal::BranchDiff` Git calls off the UI thread into `open_branch_diff_modal` + `WorkerEvent::BranchDiffLoaded` with stale-gen guard and regression test.

### High (21)
- [x] **DATA-01** (`c28c3ec`) `crates/oxide-core/src/git_ops.rs` — `remove_files_from_commit` now refuses active ops & dirty unstaged target edits (`!keep_in_worktree`), runs index-only mutations first, checks empty-commit guard for both normal and root commits, and syncs worktree only after commit succeeds.
- [x] **DATA-02** (`60c3802`) `crates/oxide-core/src/git_ops.rs` — `stash_rename` now rewrites only the stash reflog message field via temp file + atomic rename (never drops `refs/stash` first).
- [x] **DATA-03** `crates/oxide-app/src/app.rs` — Routed bulk stash drop, bulk tag delete, and `branch -f` force-update through `Modal::ConfirmBulkAction` (destructive Confirm + `dlg_safe_focus`); surfaced fetch errors on `cp_upd_tgt`.
- [x] **SEC-05** (`390e372`) `crates/oxide-core/src/github.rs` — Parameterized GraphQL mutations with JSON `variables` and fixed `*.ghe.com` GraphQL URL via `graphql_url_for_host`.
- [x] **SEC-06** (`4aea8ce`) `crates/oxide-core/src/git_ops.rs` — `git_cmd` now disables `core.fsmonitor=false`, `diff.external=`, and `core.pager=cat`; `fetch_commit_file_diff` adds `--no-ext-diff --no-textconv`.
- [x] **SEC-07** (`f188a4d`) `crates/oxide-core/src/git_ops.rs` — `send_windows_toast` uses a constant PS script reading `$env:OXIDE_TOAST_TITLE` / `$env:OXIDE_TOAST_BODY` (zero string interpolation).
- [x] **SEC-08** (`b39641d`) `crates/oxide-core/src/ai.rs`, `service.rs` — `is_safe_repo_relative_path` now blocks case-insensitive `.GIT`, Windows reserved names, trailing dots/spaces, and control chars; `restore_discard_backup` enforces path & canonical parent bounds.
- [x] **SEC-09** (`dfb481b`) `crates/oxide-core/src/git_ops.rs`, `accounts.rs` — Added `validate_git_arg_not_flag` and `--` separators across ref/branch/tag/stash/patch ops and `gh auth token`.
- [x] **SEC-10** (`6c7c7db`) `crates/oxide-core/src/accounts.rs`, `github.rs` — `format_credential_fill_query` rejects control/newline chars in `host`/`username`; `normalize_host` strips `\r`/`\n`/`\0`.
- [x] **SEC-11** (`696b7d6`) `crates/oxide-app/src/main.rs` — Single-instance TCP IPC now requires random auth token, caps reads at 4096 bytes, rejects UNC paths, validates `.is_dir() && .git`, and removes `.unwrap()`.
- [x] **RACE-01** (`5d496ed`) `crates/oxide-app/src/app.rs` — Added per-repo `write_lock: Arc<Mutex<()>>` and `in_flight_writes` counter serializing `run_write_action_optimistic` and background `auto_fetch`.
- [x] **RACE-02** (`bcbfe7a`) `crates/oxide-app/src/app.rs` — Guarded `WorkerEvent::Snapshot` with `same_repo_path` so stale snapshots from an older repo can never revert `self.repo_path`.
- [x] **RACE-03** (`15b37cc`) `crates/oxide-core/src/watcher.rs` — Added `max_wait` cap against debounce starvation, error-triggered `StructuralChange` rescan, 256-path `pending` cap, and `normalize_watch_rel_path` (verbatim `\\?\` + case-insensitive).
- [x] **PERF-02** (`35abd77`) `crates/oxide-app/src/app.rs` — Moved preview doc reads/metadata (2 MB cap) to background `PreviewDocBadgeLoaded` worker, replaced `has_cherry_pick_in_progress` with cached `op == ActiveGitOp::CherryPick`, and reused cached `self.index_lock_age_secs` in `UndoTimeline`.
- [x] **PERF-03** (`add1166`) `crates/oxide-app/src/app.rs` — Debounced `config.save()` 500 ms off the render thread during window resize/move.
- [x] **PERF-04** `crates/oxide-app/src/app.rs` — Indexed PR inline comments by line in `cmts_by_line: HashMap` (`O(rows + comments)`) and capped wrapped diff clone at 2,500 rows *(full `uniform_list` PR diff virtualization tracked as follow-up with `ARCH-01`)*.
- [x] **ARCH-01** `crates/oxide-app/src/app.rs` — Split 17,311 lines (~45% of `app.rs`) into 5 focused modules (`history_pane_impl.rs`, `menus_popovers_impl.rs`, `prs_view_impl.rs`, `modals_impl.rs`, `accounts_toast_impl.rs`) alongside existing `settings_dialog_impl.rs` & `superpowers_impl.rs`. `app.rs` reduced from 38,227 → ~20,900 lines.
- [x] **AI-01** (`aadc1d6`) `crates/oxide-core/src/ai.rs` — Trims quotes on JSON/YAML keys, redacts all `Bearer ` tokens per line, adds `TOKEN`, and resets truncated PEM skipping at 100 lines / `diff --git `.
- [x] **AI-02** (`82e0f36`) `crates/oxide-core/src/ai.rs` — Case-insensitive & cross-tag XML delimiter neutralization (`neutralize_delimiter_tags`), wrapped all untrusted repo fields in prompt builders, hardened `build_nl_history_prompt`.
- [x] **AI-03** (`35d6642`) `crates/oxide-core/src/ai.rs` — `validate_ai_endpoint_url` blocks `file://`, cloud metadata SSRF, and plaintext HTTP on non-local endpoints; `curl` calls enforce `proto = "=https"`/`"=http"` and `max-redirs = 0`.
- [x] **AI-04** (`e83bd06`) `crates/oxide-app/src/app.rs` — `ensure_ai_ready_or_prompt` now enforces `needs_cloud_consent()` and routes to `Settings → AI assistant` before any cloud AI call.

### Medium (25)
- [x] **SEC-12** `crates/oxide-core/src/git_ops.rs` — Escaped single quotes for POSIX `sh`, added `pid` + RAII `TodoGuard` in `run_interactive_rebase`.
- [x] **SEC-13** `crates/oxide-core/src/github.rs` — Enforced `proto = "=https"`/`proto-redir = "=https"`, `max-redirs = 5`, `pid`, quote escaping, and RAII `GhTempFileGuard` in `curl_json`.
- [x] **SEC-14** `crates/oxide-core/src/github.rs` — Percent-encoded `owner`/`repo`/`branch`/`label` path segments with `encode_url_path_segment`.
- [x] **SEC-15** `crates/oxide-core/src/git_ops.rs` — Sanitized `short` hash filename and HTML-escaped `{short}` in `export_commit_html_diff`.
- [x] **DATA-04** `crates/oxide-core/src/config.rs` — Atomic `AppConfig::save()` (write → `sync_all` → `.bak` copy → rename) with `.bak` fallback in `load()`.
- [x] **DATA-05** `crates/oxide-core/src/git_ops.rs` — Aborted cherry-pick & removed temp worktree on error in `cherry_pick_to_target_opts`.
- [x] **DATA-06** `crates/oxide-core/src/git_ops.rs` — `discard_files_bulk` validates `is_safe_repo_relative_path` and reports failed deletions instead of `let _ =`.
- [x] **PARSE-01** `crates/oxide-core/src/git_ops.rs` — Forced `LC_ALL=C` and `-c core.quotepath=false` in `git_cmd`.
- [x] **PARSE-02** `crates/oxide-core/src/git_ops.rs` — Replaced hardcoded `.git/` paths (including bisect status & repo size) with `resolve_git_dir(repo)` for linked worktrees and submodules.
- [x] **CORR-02** `crates/oxide-core/src/git_ops.rs` — Bounded `detect_line_endings` file read to `65_536` bytes via `Read::take`.
- [x] **CORR-03** `crates/oxide-core/src/models.rs` — Replaced unchecked `* 10_000_000` with `checked_add`/`checked_mul` fallback in `format_local_date`.
- [x] **RACE-04** `crates/oxide-app/src/app.rs` — Removed all 10 premature `start_history_stream` calls running in parallel with mutating write actions (`ContinueOp`, `AbortOp`, `CreateTag`, `CreateBranchAt`, `CheckoutCommit`, `CherryPickCommit`, `RevertCommit`, `ResetBranch`, `CreateTagAtHead`, `DeleteTag`).
- [x] **CORR-04** `crates/oxide-app/src/app.rs` — `AiSplitCommits` checks `unstage`/`stage` errors, rolls back on failure, filters excluded secret files, and never shows a false success toast.
- [x] **CORR-05** `crates/oxide-app/src/diff_view.rs` — Wrapped split word-diff now highlights only the `[ws..we]` slice instead of tinting the whole line.
- [x] **CORR-06** `crates/oxide-app/src/app.rs` — Replaced hardcoded `"v1.0.0-beta.3"` with `env!("CARGO_PKG_VERSION")` and removed auto-open URL from worker thread.
- [x] **PERF-05** `crates/oxide-app/src/app.rs` — Throttled unfocused idle poll loop (`24ms → 120ms`), sampled RAM only while focused every 5s with `>= 0.5 MB` redraw threshold, and stopped motion ticks when unfocused & not busy.
- [x] **PERF-06** `crates/oxide-app/src/app.rs` — Precomputes file sizes once (`HashMap`) before `sort_by` in `ChangesSort::Size` (`O(N)` stats instead of `O(N log N)`).
- [x] **PERF-07** `crates/oxide-app/src/app.rs` — Deferred multi-select `self.commits.iter()` scan out of per-frame render into `Copy` / `Cmp` click handlers only.
- [x] **PERF-08** `crates/oxide-app/src/diff_view.rs` — Stride-sampled `render_diff_scroll_markers` to at most 1,000 rows on diffs > 2,000 rows (avoiding 50k-row rescans per frame).
- [x] **PERF-09** `crates/oxide-app/src/app.rs` — Capped `preflight_cache` at 64 entries before inserting.
- [x] **AI-05** `crates/oxide-core/src/ai.rs` — Exclusive `create_new` temp prompt files and escaped `data-binary` path in `curl_post_json`.
- [x] **AI-06** `crates/oxide-core/src/ai.rs` — `invoke_cli_bridge` writes stdin on a helper thread (no deadlock) and enforces a 60 s deadline with `child.kill()`.
- [x] **AI-07** `crates/oxide-core/src/ai.rs` — Capped streamed AI response buffer at 512 KB.
- [x] **AI-08** `crates/oxide-core/src/ai.rs` — `parse_split_commit_groups` rejects unsafe and `is_excluded_diff_path` secret files (`.env`, keys, `..`).
- [x] **ARCH-02** `crates/oxide-app/src/refresh.rs` — Added `WriteAction::RemoveFilesFromCommit` to `ALL_WRITE_ACTIONS`.

### Low & Tooling (14)
- [x] **PARSE-03** `crates/oxide-core/src/git_ops.rs` — Preserved original CRLF/LF line endings and trailing newline in `apply_all_conflict_resolutions` and `apply_conflict_resolution`.
- [x] **PARSE-04** `crates/oxide-core/src/git_ops.rs` — `parse_conflict_file` now populates `:1:` ancestor fallback only when uniquely aligned via matching prefix/suffix context lines.
- [x] **WIN-01** (`15b37cc`) `crates/oxide-core/src/watcher.rs` — Strips `\\?\` extended-length prefix and performs case-insensitive comparisons on Windows.
- [x] **PERF-10** `crates/oxide-core/src/git_ops.rs` — Incremental status check now compares `u64` file size without truncation and both `mtime.secs` and `mtime.nsecs`.
- [x] **CORR-07** `crates/oxide-core/src/git_ops.rs` — Replaced `line[1..]` with char-boundary slice in `fetch_submodules` and replaced `join().unwrap()` panics with `unwrap_or_else`.
- [x] **SEC-16** `crates/oxide-core/src/git_ops.rs` — Uses `NUL` (Windows) / `/dev/null` (Unix) instead of `__oxide_no_hooks__`.
- [x] **SEC-17** `crates/oxide-core/src/accounts.rs` — `CredWriteW` failures now include `std::io::Error::last_os_error()` (in-memory zeroization deferred with `ARCH-04`).
- [x] **SEC-18** `scripts/OxideGit.iss` — Added conditional `#ifdef SIGN_TOOL` Authenticode signing for installer and uninstaller (local unsigned builds still work unchanged).
- [x] **PERF-11** `crates/oxide-core/src/graph.rs` — Replaced O(L²) edge deduplication scan with O(L) `connected_to` boolean vector.
- [x] **PERF-12** `crates/oxide-core/src/highlight.rs` — Added 4,096-byte `MAX_TOKENIZE_LINE_BYTES` guard in `tokenize_line`.
- [x] **ARCH-03** `crates/oxide-app/src/refresh.rs` — Atomic temp-file + rename `write_cross_tab_ping` using `resolve_git_dir(repo)` (note: channel-send `let _ = tx.send(...)` in `app.rs` are intentional best-effort UI notifications).
- [x] **ARCH-04** `crates/oxide-app/Cargo.toml`, `crates/oxide-core/Cargo.toml`, `crates/oxide-core/src/error.rs` — Pinned pre-1.0 `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"`, `gix = "=0.91.0"` and introduced typed `OxideError` / `OxideResult<T>` in `oxide-core`.
- [x] **AI-09** `crates/oxide-app/src/app.rs` — `record_ai_prompt_preview` now accepts `use_smart: bool` so PR Review previews show the smart model.
- [x] **CI-01** `.github/workflows/ci.yml`, repo-wide — Formatted workspace with `cargo fmt`, updated `bench_v1.rs` to skip absent local 100k/200k fixtures cleanly (supporting `OXIDE_BENCH_DATA_DIR`), and removed `continue-on-error: true` from CI `Benchmark check`.

### Supply-Chain, Audit & Benchmark Gap Findings (added after installing tools)
- [x] **AUDIT-01** (`645eee3`) `Cargo.lock` (`zbus 6.8.0` → `6.9.0`, `RUSTSEC-2026-0724`, medium 5.5) — Linux-only transitive dep (`gpui_platform_linux → ashpd/notify-rust/oo7 → zbus`); upgraded to `6.9.0`. `cargo audit` now reports **0 vulnerabilities**.
- [x] **AUDIT-02** (documented in `deny.toml`, review date `2027-06-30`) `Cargo.lock` (`ttf-parser 0.25.1`, `RUSTSEC-2026-0192`, unmaintained) — Pulled in by `gpui 0.3.0`, `fontdb 0.23.0`, `gpui_renderer_wgpu 0.3.0` (used on Windows for font parsing). No fixed upgrade exists; track upstream GPUI migration.
- [x] **AUDIT-03** (documented in `deny.toml`, review date `2027-06-30`) `Cargo.lock` (`paste 1.0.15`, `RUSTSEC-2024-0436`, unmaintained) — Pulled in by `rav1e 0.8.1` (not in Windows normal runtime graph). No fixed upgrade exists.
- [x] **BENCH-01** (`bench_v1 --check`: **ALL BUDGETS PASS**, exit 0) — Eliminated redundant `git rev-parse --git-dir` (~92 ms) in `detect_active_op()` via pure-Rust `resolve_git_dir()`, added 4 MiB `object_cache_size_if_unset` in `stream_log_gix_opts`, and replaced `Vec<u8>` heap alloc in `oid_to_hex_string()` with a stack `[u8; 64]` buffer. `Changes 100k`: `320.3 → 223.0 ms`; `History 200k`: first page `859.6 → 39.7 ms`, full stream `2929.6 → 1626.0 ms` (RAM `26.3 MB`). *(Reclassified `CORR-01`: verified by real test + source inspection of `highlight.rs:148-165` that `tokenize_line` does NOT panic on escaped multi-byte UTF-8.)*

---

## Later (v1.1+)

> Veteran CLI-developer evaluation (20+ yrs Git). Strictly **out of v1.0 scope** — ranked by `frequency × pain`, status: **proposed (awaiting approval before implementation)**.

### Top 10 recommended for the next release
- [ ] **1. Live Git Command Log / Transcript drawer** *(daily · costly · effort: small–medium)* — Capture every `git` invocation (args, cwd, exit code, duration, redacted stderr) with a `Copy as CLI command` button so users can verify, audit, and reproduce exact behavior.
- [ ] **2. Complete Fixup + Autosquash workflow** *(daily · costly · effort: small)* — Pair existing `git commit --fixup=<sha>` with a 1-click `Autosquash onto base` (`git rebase -i --autosquash --autostash <base>`) and fix `reword` message editing (currently `GIT_EDITOR=true` silently drops edits in `run_interactive_rebase`).
- [ ] **3. Real `git rebase --onto` + `--update-refs` (stacked branches)** *(weekly · costly · effort: medium)* — Add a 3-field `rebase --onto <newbase> <upstream> <branch>` dialog (currently `git_ops::rebase_onto` only runs `git rebase <target>`) and an `--update-refs` toggle for stacked branch chains.
- [ ] **4. Conflict `zdiff3` + `rerere` integration** *(daily/weekly · costly · effort: small)* — One-click toggles for `merge.conflictStyle = zdiff3` and `rerere.enabled = true`, plus a clear badge showing `"Auto-resolved by rerere"` during rebase/merge and `rerere forget` per file.
- [ ] **5. `git range-diff` for rebased PRs & backports** *(weekly · costly · effort: medium)* — Visual comparison of two commit ranges (`git range-diff base..v1 base..v2`) or before/after rebase via reflog, showing dropped, altered, and unchanged commits.
- [ ] **6. Blame power options (`-w`, `-M`, `-C`, ignore-revs toggle)** *(daily · annoying · effort: small)* — Toolbar toggles in the Blame modal for ignore whitespace (`-w`), detect moved lines (`-M`), detect copied lines (`-C`), and on/off toggle for `.git-blame-ignore-revs` (auto-detection already exists).
- [ ] **7. Editable Git Config (local/global/system with origin)** *(weekly · annoying · effort: small–medium)* — Upgrade `Modal::GitConfig` from read-only local listing + aliases to scoped editing (`--local` / `--global` / `--show-origin`) with common presets (`pull.rebase`, `rebase.autoStash`, `fetch.prune`, `push.autoSetupRemote`, `core.autocrlf`).
- [ ] **8. Hooks inspector & per-repo status** *(weekly · costly · effort: small–medium)* — List active hooks (respecting `core.hooksPath` for Husky/lefthook/pre-commit), preview/open in editor, flag executable-bit issues, and clearly show when `--no-verify` was used (plus optional confirmation banner before bypassing).
- [ ] **9. Signed tags (`git tag -s` / `-v`) & GPG parity** *(monthly/weekly · costly · effort: small)* — Add a `Sign tag` checkbox (`tag -s`) in `Modal::Tags`, `git tag -v` verification badge, and a GPG vs SSH selector in `Modal::SshSigning` so release workflows match CLI guarantees.
- [ ] **10. Custom Git binary path & repo-level diagnostics** *(monthly · costly/dangerous · effort: small)* — Setting to override `git` executable path (portable Git / scoop / versioned Git) with version check, capability warnings (`--pathspec-from-file`, `zdiff3`, `--update-refs`), and `which git` display in System/Settings.

### Additional Later (v1.1+) backlog
- [ ] **Multiple remotes manager** *(monthly · annoying · effort: small)* — Add, rename, edit fetch/push URLs, `fetch <remote>` individually, set upstream tracking, and 1-click fork `upstream → origin` sync (note: `fetch --all --prune --tags` already exists).
- [ ] **Sparse-checkout manager (monorepos)** *(weekly for monorepo users · costly · effort: medium)* — UI for `git sparse-checkout list/add/set/disable` in cone mode (currently only used internally in temp cherry-pick worktrees).
- [ ] **Partial clone filter choices & promisor awareness** *(monthly · annoying · effort: small)* — Expose `--filter=blob:none` vs `--filter=tree:0` + `--single-branch` in Clone dialog and warn before commands that trigger mass lazy blob fetches.
- [ ] **Submodules depth (`sync`, `update --remote`, pin diff)** *(monthly · costly · effort: medium)* — Add `submodule sync`, `update --init --recursive --remote`, dirty-submodule indicator, and clickable SHA-pin diff from parent repo.
- [ ] **Repository maintenance & repack (`git maintenance`)** *(monthly · annoying · effort: small)* — Schedule/run `git maintenance run --task=commit-graph/loose-objects/incremental-repack` and `git fsck --no-progress` beyond current `gc` / `prune`.
- [ ] **Multi-commit patch series (`format-patch` / `git am`)** *(rarely/monthly · annoying · effort: medium)* — Export a commit range as numbered `.patch` files (`format-patch base..HEAD`) and apply mbox series via `git am --3way` with continue/abort (single-commit export and `git apply` already exist).
- [ ] **Lost-work recovery upgrade (`fsck --unreachable` + reflog search)** *(rarely · dangerous · effort: medium)* — Optional dangling-commit scan (`git fsck --lost-found` / `--unreachable --no-reflogs`) inside Time Machine for recovering orphaned commits after aggressive resets or deleted branches whose reflogs expired.
- [ ] **Run interactive rebase through `git_cmd()` + safe `exec` / `reword`** *(weekly · costly · effort: small)* — Route `run_interactive_rebase` through `git_cmd()` (consistent `LC_ALL=C`, `core.fsmonitor=false`, `CREATE_NO_WINDOW`) and support supplying the new commit message directly for `reword`/`squash`.

### Explicitly out of scope (avoid in GUI)
- `git send-email` / SMTP mailing-list negotiation (use CLI/b4/patchwork).
- `git filter-repo` / history purging of secrets or large binaries (high blast radius, specialized CLI tool).
- `git subtree` (fragile split/rejoin history edge cases; prefer submodules or monorepo tooling).
- `git-svn` / `p4` / foreign-VCS bridges.
- Arbitrary `git reflog expire --expire=now --all && git gc --prune=now` as a 1-click button (destroys safety net).
- Full interactive `git add -p` `s`/`e` manual hunk-header editing inside a GUI modal (single-line & hunk stage already cover 95% safely).
- Embedded shell/PTY pretending to replace PowerShell/bash.
