# OxideGit

A fast, native **Windows Git & GitHub desktop client** built with **Rust**, **GPUI 0.3.0**, and a UI-free core crate (**`oxide-core`**).

> **Beta channel:** Download the latest pre-release build from [Releases (`v1.0.0-beta.1`)](https://github.com/Surajsinghpawar/oxide-git-v2/releases/tag/v1.0.0-beta.1) and report any real-world bugs via [Issues](https://github.com/Surajsinghpawar/oxide-git-v2/issues) before `v1.0.0` stable ships.

## Screenshots

| Changes & Title Bar | History & Text-Only Diff |
|---|---|
| ![OxideGit Changes View](docs/changes-dark.png) | ![OxideGit History View](docs/history-dark.png) |

---

## Highlights

- **Built for huge repositories:** Virtualized lists, streamed `gix` history walks, incremental file-watcher refreshes, and non-blocking background workers.
- **Changes & Staging:** Staged/Unstaged groups, List or Folder tree view, status filters, multi-select bulk actions, hunk & single-line staging, word-level diff highlighting (`Word only` / `Subtle line` / `Full line`), paired Split & Unified diffs, visual PNG/JPEG image diffs, and a 3-way conflict resolver with crash-safe drafts.
- **Commit Safety:** Recoverable discard snapshots with Undo toasts, commit templates, `from branch` summary prefill, typo suggestions, co-authors, drafts per repo/branch, protected-branch/large-file/secret warnings, and build-artifact detection with one-click `.gitignore`.
- **History & Branches:** Bezier commit graph lanes, commit search & filters, blame, file history, interactive rebase (`pick`/`fixup`/`squash`/`drop`/reorder), stashes, tags, worktrees, reflog recovery, submodules & Git LFS, and side-by-side branch cherry-pick with patch-ID duplicate detection.
- **Pull Requests & GitHub:** Multi-account auth (GCM browser sign-in, `gh` CLI detection, PAT via WinCred, Device Flow), collapsible PR list rail, path-sorted file list with `Viewed` checkboxes, auto-loaded checks badge, inline diff comments & threads, `Review changes (N)` modal with atomic review submission, merge & post-merge cleanup, and rate-limit-aware background polling.
- **Usability & Polish:** Unified custom frameless title bar, single `action_registry.rs` powering both grouped `Tools` menus and `Ctrl+K` Command Palette, smart state-aware tooltips, calm toast notifications with unread bell center, multi-repo tabs, Dark/Light/High Contrast themes, motion tokens with Reduce Motion support, and central invalidation-based auto-refresh.

## Verified Performance (`bench_v1 --check`)

Measured on Windows x64 release build:

| Benchmark | Result | Budget |
|---|---|---|
| Changes 100k full status | `261.4 ms` | ≤ `300 ms` |
| Changes 100k incremental (1 path) | cold `30.1 ms` / warm `0.43 ms` | ≤ `70 ms` |
| Diff 50k parse (50,003 lines) | `3.9 ms` (200-line highlight `0.05 ms`) | ≤ `60 ms` |
| History 200k first page (500) | `30.6 ms` | ≤ `150 ms` |
| History 200k full stream | `1,881.6 ms` (`26.1 MB` RAM) | ≤ `2,000 ms` / `250 MB` |
| Cherry-pick 50k first page (`gix`) | `12.5 ms` | ≤ `200 ms` |
| Cherry-pick 50k full + patch-id | `385.9 ms` (`27.2 MB` RAM) | ≤ `320 MB` |

## Architecture

```text
oxide-git-v2/
├── crates/
│   ├── oxide-core/   # Pure-Rust, UI-free Git, GitHub, graph, diff, watcher, accounts & config
│   └── oxide-app/    # GPUI 0.3.0 desktop UI, action registry, tooltips, motion & auto-refresh
├── scripts/          # Portable zip packager & Inno Setup installer script
├── USER_GUIDE.md
├── DESIGN_RULES.md
├── CHANGELOG.md
├── CONTRIBUTING.md
├── PRIVACY.md
└── THIRD_PARTY_LICENSES.md
```

## Quick Start (Portable Windows x64)

1. Download **`OxideGit-v1.0.0-beta.1-win64.zip`** from [Releases](https://github.com/Surajsinghpawar/oxide-git-v2/releases/tag/v1.0.0-beta.1).
2. *(Optional)* Verify SHA-256 against `OxideGit-v1.0.0-beta.1-win64.zip.sha256`.
3. Extract anywhere and launch `OxideGit.v1.exe` (or run `oxide.cmd .` from a repository folder).

## Key Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+1` – `Ctrl+4` | Switch between Changes, History, Branches, PRs |
| `Ctrl+K` | Command Palette (`>` actions, `@` branches, `#` commits/PRs, `/` files) |
| `Ctrl+P` | Go to file |
| `Ctrl+O` | Open local repository |
| `Ctrl+Enter` | Commit staged changes |
| `Ctrl+F` / `F7` | Find in diff / jump to next hunk |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Zoom UI in / out / reset |
| `Ctrl+/` | Shortcut cheat sheet |
| `F5` / `Ctrl+R` | Refresh repository |
| `Space` | Stage / unstage selected file in Changes |

See [USER_GUIDE.md](USER_GUIDE.md) for more details.

## Building & Testing

**Requirements:** Rust toolchain (Edition 2024), Git for Windows, `curl.exe` (built into Windows 10/11).

```powershell
# Run unit tests (oxide-core + oxide-app)
cargo test -p oxide-core --lib
cargo test -p oxide-app

# Run automated integration repository test suite
cargo test -p oxide-core --test repo_suite

# Build release executable
cargo build --release -p oxide-app

# Package portable Windows zip + SHA-256 (after staging OxideGit.v1.exe)
Copy-Item target\release\oxide-app.exe .\OxideGit.v1.exe -Force
.\scripts\package_portable.ps1 -Version v1.0.0-beta.1
```

## Documentation

- [User Guide](USER_GUIDE.md)
- [Changelog](CHANGELOG.md)
- [Design Rules](DESIGN_RULES.md)
- [Contributing](CONTRIBUTING.md)
- [Privacy Statement](PRIVACY.md)
- [Third-Party Licenses](THIRD_PARTY_LICENSES.md)

## License

Licensed under the [MIT License](LICENSE).
