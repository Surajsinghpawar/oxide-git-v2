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
