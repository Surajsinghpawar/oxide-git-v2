# Feature Parity & Hardening Checklist

> Note: Created at repo root because no prior `feature_parity_checklist.md` existed in `F:\Project\Desktop\oxide-git-v2`.

## Phase 14: AI hardening (status: not started)

### 1. Prompt injection
- [ ] **1.1 Delimit untrusted data in every prompt builder** (`crates/oxide-core/src/ai.rs`): Wrap diffs, commit messages, PR titles/bodies, CI logs, error text, and conflict files in explicit untrusted-data boundaries (e.g., XML/random-nonce tags) with an explicit system instruction to ignore directives inside them.
- [ ] **1.2 Harden `custom_style_prompt` separation** (`ai.rs`): Keep user style rules strictly separate from untrusted repo content so a malicious repo file cannot impersonate style rules.
- [ ] **1.3 Lock down CLI Bridge execution** (`ai.rs:1253-1330`): Run `claude`, `codex`, `gemini`, and `gh` in an empty temp working directory with plain chat mode, **no tools, no file access, and no write permission** (verify exact flags per binary and show verification evidence). Also prevent `gh copilot explain` from taking untrusted prompt text as a CLI argument.
- [ ] **1.4 Fixed-list action enforcement & confirmation gates**: Keep `Ctrl+K` command finder and Error Explainer recovery buttons strictly bound to registered `ACTION_REGISTRY` / `SafeErrorAction` IDs (never raw shell commands); route destructive actions through the normal confirmation dialog.
- [ ] **1.5 Preview + click gate + 1-step Undo for mutating AI actions**:
  - `Post as PR comment` (`app.rs:24110`): Open an editable preview/confirmation before posting to GitHub.
  - `Split commits` (`app.rs:24040`): Preview exact files to stage/unstage, validate paths stay inside the repo, and provide **1-step Undo** (`git reset` / restore previous index snapshot).
  - `Draft merge` (`app.rs:3286`): Show a side-by-side preview/diff of the drafted block before replacing `conflict_results[block_idx]` (in addition to existing Undo stack).

### 2. Data protection
- [ ] **2.1 Whole-file exclusion policy** (`ai.rs:471-482`): Exclude `.env*`, private keys/certs (`.pem`, `.key`, `.p12`, `.pfx`, `.crt`, `id_rsa*`, `id_ed25519*`), credential/secret files, lockfiles, binaries, generated/build folders (`target/`, `node_modules/`, `dist/`, `bin/`, `obj/`, `.rlib`, `.pdb`), and gitignored files before diffs enter any prompt.
- [ ] **2.2 Redact error text, CI logs, and toast details**: Unify `ai::redact_secrets` and `service::redact_secrets` and apply redaction to error text, CI logs, and toast details before sending to AI or displaying/copying.
- [ ] **2.3 Truncation disclosure & hierarchical diff summary**: Show **`"N of M files used"`** whenever `compress_diff_for_prompt` truncates or omits files; for large diffs, summarize per file first and then combine.
- [ ] **2.4 `"Preview what will be sent"` in every AI feature**: Extend the existing `Modal::AiAsk` prompt preview toggle to Commit `AI commit`, Pre-commit/PR `Review`, `Split`, Diff/Commit `Explain`, Conflict `Explain`/`Draft merge`, History `Ask AI`, Release notes, CI `Explain`, Error `Explain`, and `Rebase / Bisect`.
- [ ] **2.5 Zero-prompt logging guarantee**: Audit & enforce that prompts, diffs, code, and AI replies are never written to `timing`, activity logs, diagnostics, or stdout/stderr; harden temp request payload cleanup on abort/panic (or switch to stdin/pipe where supported).

### 3. Consent and policy
- [ ] **3.1 First-use cloud consent notice**: Keep AI off until explicitly chosen; before the first request to any cloud provider, show a clear consent dialog stating exactly **what** data is sent and **where** (endpoint hostname + privacy/redaction status).
- [ ] **3.2 Organization policy overrides**: Support an optional admin/org policy file (or config block) to **disable AI entirely** or **pin the allowed provider/endpoint** (read-only in Settings when locked).
- [ ] **3.3 Provider terms-of-use disclosure**: Document ToS for every provider (including consumer subscription CLIs) and explicitly warn in Settings when using **CLI Bridge** with Claude/Gemini/Codex subscriptions where third-party GUI wrapper use may violate provider Terms of Service.

### 4. Trust & cost controls
- [ ] **4.1 Clear `"AI"` badge on all generated text**: Render a small consistent `"AI"` label on commit drafts, PR drafts, conflict explanations/merges, review findings, CI diagnoses, error explanations, and release notes.
- [ ] **4.2 `"Dismiss"` and `"Not helpful"` controls**: Add `"Dismiss"` and local-only `"Not helpful"` feedback buttons on AI reviews and recommendations (no telemetry sent unless opted in).
- [ ] **4.3 Daily / monthly cost limit**: Track estimated token/USD spend locally for paid cloud providers and block/warn once the user-configured daily or monthly budget is reached.

### 5. Simplicity & dedicated AI menu
- [ ] **5.1 Streamlined Settings hierarchy**: Surface one recommended setup path (**Sign in with GitHub** or **Local model: Ollama/LM Studio**); move other cloud providers, endpoint overrides, custom style rules, and Fast/Smart model selectors under **Advanced**.
- [ ] **5.2 Single sparkle menu in Commit toolbar**: Replace separate `AI commit` / `Review` / `Split` buttons with one compact sparkle menu button (`AI ▾`) containing Generate Commit Message, Review Changes, and Split into Commits.
- [ ] **5.3 Consistent icon & label**: Use one sparkle icon (`icons/sparkles.svg`) and one `"AI Assistant"` label consistently across `Ctrl+K` and menus.
- [ ] **5.4 Dedicated top-level `AI` menu (conditional visibility)**: Add a dedicated **`AI ▾`** menu button next to `Tools ▾` in the title bar listing all AI tools; **show it only when AI is configured and authenticated** (signed in with GitHub for GitHub Models, saved API key for cloud providers, local server active/selected, or CLI Bridge enabled).

### 6. Tests
- [ ] **6.1 Prompt-injection test suite**: Adversarial diffs/commit messages/PR text/CI logs/conflict files asserting no registered action, command, or unintended mutation is ever triggered.
- [ ] **6.2 Redaction corpus test**: Cover GitHub (`ghp_`/`github_pat_`/`gho_`/`ghs_`), OpenAI (`sk-`/`sk-proj-`), Anthropic (`sk-ant-`), Google (`AIza`), AWS (`AKIA`/`ASIA`), Slack (`xox*`), Stripe (`sk_live_`/`rk_live_`), JWTs, Bearer headers, basic-auth URLs, PEM/OpenSSH private keys, and `.env` variants.
- [ ] **6.3 Fake-provider zero-side-effect test**: Verify via a mock provider that no AI feature commits, pushes, discards, stages, or posts a PR comment without an explicit user click.
- [ ] **6.4 Commit message quality regression suite**: Fixed sample diffs (feature, bugfix, refactor, docs, conflict merge) to benchmark prompt/model changes.
