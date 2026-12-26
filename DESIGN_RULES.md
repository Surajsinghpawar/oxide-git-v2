# OxideGit Design Rules

Single source of truth for UI consistency across OxideGit (`GPUI 0.3.0 + oxide-core`).

## 1. Button Placement & Hierarchy
- **Toolbar:** Brand, Repo picker, and Branch picker on the left. One **context-aware primary action button** (with trailing `▾` menu) on the right, followed by Refresh, `Tools ▾`, `⌘K`, Account pill, Theme toggle, and Settings gear.
- **Modals:** Cancel / neutral secondary button on the left; primary / destructive confirm button on the far right.
- **Lists:** Row-level actions appear **only on hover** (except checked/selected state indicators).

## 2. Destructive Actions
- Always styled in the semantic danger tint (`del_fg` / `del_bg`) — never blue/green.
- Always require an explicit confirmation dialog naming the exact target (e.g., uncommitted files lost on hard reset, branch name on delete).
- Rare/risky actions (`force push`, `reset --hard`, `clean`, `reflog`) live under `Tools ▾` or `Ctrl+K` (or **Advanced** mode) and are hidden when they do not apply.

## 3. Consistent Wording & Icons
One icon and one label per concept everywhere:
| Action | Label | Icon |
|---|---|---|
| Stage / Unstage | `Stage` / `Unstage` | `plus.svg` / `minus.svg` |
| Discard | `Discard…` | `trash.svg` |
| Commit | `Commit` / `Amend` | `commit.svg` |
| Fetch / Pull / Push | `Fetch` / `Pull` / `Push` | `refresh.svg` / `download.svg` / `upload.svg` |
| Branches / Stashes / Tags | `Branches` / `Stashes` / `Tags` | `branch.svg` / `archive.svg` / `tag.svg` |
| Recovery | `Reflog` / `Fix a mistake` | `history.svg` / `undo.svg` |
| External links | `Open on GitHub` / `Open in Explorer` | `external.svg` / `folder.svg` |

## 4. Feedback & Toasts
- Single toast style anchored bottom-right above the status bar.
- Success toasts auto-dismiss after 4 s; error toasts stay until dismissed and always include a **Copy** button (and next-step guidance where applicable).
- Undoable operations include an **Undo** action inside the toast.

## 5. Tooltips & Shortcuts
- Interactive buttons and menu rows display their keyboard shortcut right-aligned (or in the tooltip).
- Every user action is reachable from the `Ctrl+K` command palette using prefixes: `>` actions & settings · `@` branches · `#` commits & PRs · `/` files.

## 6. Per-Screen Performance Budgets
| Screen / Operation | Time Budget | RAM Budget | Frame Budget |
|---|---|---|---|
| App startup (first screen) | ≤ 400 ms | ≤ 80 MB | ≤ 8.3 ms (120 FPS) |
| Changes (100k-file repo) | ≤ 300 ms full / ≤ 70 ms incremental | ≤ 140 MB | ≤ 8.3 ms |
| Diff view (50k-line file) | ≤ 60 ms (`gix` diff) | ≤ 100 MB | ≤ 8.3 ms |
| History (200k-commit repo) | First page ≤ 150 ms; full stream ≤ 2.0 s | ≤ 250 MB | ≤ 8.3 ms |
| Cherry-pick / Compare (50k × 50k) | First page ≤ 200 ms | ≤ 320 MB | ≤ 8.3 ms |
| Command Palette (`Ctrl+K`) | Open & filter ≤ 16 ms | — | Instant |
