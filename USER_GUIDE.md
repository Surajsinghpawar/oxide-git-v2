# OxideGit User Guide

OxideGit is a native Windows Git & GitHub desktop client built with **GPUI 0.3.0** and **`oxide-core`**.

## Quick Start
- Open or clone a repository from the top-left picker (`Ctrl+O`).
- Keep multiple repositories open in the tab strip below the toolbar (`×` closes a tab, `+` opens a folder).
- Launch the interactive 4-step walkthrough anytime from `Tools ▾ → First-Run Tour` or `Ctrl+K`.

## Keyboard Shortcuts
- `Ctrl+1..4`: Switch between **Changes**, **History**, **Branches**, and **PRs**
- `Ctrl+K`: Command Palette (`>` actions, `@` branches, `#` commits/PRs, `/` files)
- `Ctrl+P`: Go to file
- `Ctrl+Enter`: Commit staged changes
- `Ctrl+=` / `Ctrl+-` / `Ctrl+0`: Zoom UI in / out / reset (100%)
- `Ctrl+/`: Shortcut cheat sheet
- `Up` / `Down` (`j` / `k`): Navigate files in Changes, commits in History, stashes, and PRs
- `Space`: Stage or unstage the selected file in Changes
- `F5` / `Ctrl+R`: Refresh repository

## Safety & Offline Work
- **Discard** always saves a recoverable snapshot — undo from the toast or `Tools ▾ → Undo Timeline…`.
- **Offline Banner**: When a remote is unreachable, local commits continue working; use **Queue Push** to automatically push on reconnect via **Retry Fetch**.
- **Destructive Actions** (`Reset --hard`, `Force Push`, `Clean`, `Delete Branch`) always show a confirmation dialog first.

## Accessibility
- Open **Settings → General** to toggle **High Contrast**, **Reduced Motion**, **Density**, and **Tooltip Mode** (`Detailed | Short | Off`).
