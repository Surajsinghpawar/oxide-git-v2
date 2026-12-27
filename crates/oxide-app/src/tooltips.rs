//! Centralized smart tooltip definitions for OxideGit.
//!
//! All user-facing tooltip text lives in this single file for consistency,
//! plain-language clarity, and future localization. Never put raw Git commands
//! in primary tooltip lines — explain *what will happen* in plain English using
//! live state (counts, branch names, remote names, disabled reasons, and risk).

use oxide_core::config::TooltipMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipSpec {
    /// Short one-line plain-language summary (shown in both `Short` and `Detailed`).
    pub title: String,
    /// Optional second line explaining details, disabled reason, or next step.
    pub detail: Option<String>,
    /// Optional keyboard shortcut rendered at the end (e.g. `Ctrl+K`).
    pub shortcut: Option<&'static str>,
    /// If true, renders a red risk banner (destructive action).
    pub destructive: bool,
    /// Explicit Undo availability label for destructive actions.
    pub undo_note: Option<&'static str>,
    /// Optional "Learn more" topic label for complex actions.
    pub learn_more: Option<&'static str>,
}

impl TooltipSpec {
    pub fn short(title: impl Into<String>, shortcut: Option<&'static str>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            shortcut,
            destructive: false,
            undo_note: None,
            learn_more: None,
        }
    }

    pub fn detailed(
        title: impl Into<String>,
        detail: impl Into<String>,
        shortcut: Option<&'static str>,
    ) -> Self {
        Self {
            title: title.into(),
            detail: Some(detail.into()),
            shortcut,
            destructive: false,
            undo_note: None,
            learn_more: None,
        }
    }

    pub fn risky(
        title: impl Into<String>,
        detail: impl Into<String>,
        undo_note: &'static str,
        shortcut: Option<&'static str>,
    ) -> Self {
        Self {
            title: title.into(),
            detail: Some(detail.into()),
            shortcut,
            destructive: true,
            undo_note: Some(undo_note),
            learn_more: None,
        }
    }

    pub fn with_learn_more(mut self, topic: &'static str) -> Self {
        self.learn_more = Some(topic);
        self
    }

    /// Formats a compact plain-text version suitable for command palette / menus.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn format_for_mode(&self, mode: TooltipMode) -> Option<String> {
        match mode {
            TooltipMode::Off => None,
            TooltipMode::Short => {
                if let Some(sc) = self.shortcut {
                    Some(format!("{} ({sc})", self.title))
                } else {
                    Some(self.title.clone())
                }
            }
            TooltipMode::Detailed => {
                let mut s = self.title.clone();
                if let Some(ref d) = self.detail {
                    s.push_str(" — ");
                    s.push_str(d);
                }
                if let Some(u) = self.undo_note {
                    s.push_str(&format!(" [{u}]"));
                }
                if let Some(sc) = self.shortcut {
                    s.push_str(&format!(" ({sc})"));
                }
                Some(s)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipId {
    // Toolbar
    RepoPicker,
    BranchPicker,
    PrimaryAction,
    Refresh,
    ToolsMenu,
    CommandPalette,
    AccountPill,
    ThemeToggle,
    Settings,
    Notifications,
    // Branch picker
    BranchCreate,
    BranchMerge,
    BranchRebase,
    BranchRename,
    BranchDelete,
    // History context menu
    CommitCopyShort,
    CommitCopyFull,
    CommitCopyMessage,
    CommitViewGitHub,
    CommitCheckout,
    CommitCreateBranch,
    CommitCherryPick,
    CommitRevert,
    CommitResetSoft,
    CommitResetHard,
    CommitCreateTag,
    CommitFixup,
    CommitExportPatch,
    CommitExportZip,
    // Changes multi-select
    SelectStageBulk,
    SelectUnstageBulk,
    SelectDiscardBulk,
    SelectStashBulk,
    SelectCopyPaths,
    SelectClear,
}

#[cfg_attr(not(test), allow(dead_code))]
pub const ALL_TOOLTIP_IDS: &[TooltipId] = &[
    TooltipId::RepoPicker,
    TooltipId::BranchPicker,
    TooltipId::PrimaryAction,
    TooltipId::Refresh,
    TooltipId::ToolsMenu,
    TooltipId::CommandPalette,
    TooltipId::AccountPill,
    TooltipId::ThemeToggle,
    TooltipId::Settings,
    TooltipId::Notifications,
    TooltipId::BranchCreate,
    TooltipId::BranchMerge,
    TooltipId::BranchRebase,
    TooltipId::BranchRename,
    TooltipId::BranchDelete,
    TooltipId::CommitCopyShort,
    TooltipId::CommitCopyFull,
    TooltipId::CommitCopyMessage,
    TooltipId::CommitViewGitHub,
    TooltipId::CommitCheckout,
    TooltipId::CommitCreateBranch,
    TooltipId::CommitCherryPick,
    TooltipId::CommitRevert,
    TooltipId::CommitResetSoft,
    TooltipId::CommitResetHard,
    TooltipId::CommitCreateTag,
    TooltipId::CommitFixup,
    TooltipId::CommitExportPatch,
    TooltipId::CommitExportZip,
    TooltipId::SelectStageBulk,
    TooltipId::SelectUnstageBulk,
    TooltipId::SelectDiscardBulk,
    TooltipId::SelectStashBulk,
    TooltipId::SelectCopyPaths,
    TooltipId::SelectClear,
];

#[derive(Debug, Clone)]
pub struct TooltipContext<'a> {
    pub repo_name: &'a str,
    pub branch: &'a str,
    pub remote: &'a str,
    pub ahead: usize,
    pub behind: usize,
    pub staged_count: usize,
    pub conflict_count: usize,
    pub dark_mode: bool,
    pub is_head_commit: bool,
    pub dirty_count: usize,
    pub selected_count: usize,
    pub short_sha: &'a str,
}

/// Builds a live, state-aware plain-language tooltip for any registered action.
pub fn build_tooltip(id: TooltipId, ctx: &TooltipContext<'_>) -> TooltipSpec {
    let rem = if ctx.remote.is_empty() {
        "origin"
    } else {
        ctx.remote
    };
    let br = if ctx.branch.is_empty() {
        "current branch"
    } else {
        ctx.branch
    };

    match id {
        // --- Toolbar ---
        TooltipId::RepoPicker => TooltipSpec::detailed(
            format!("Switch repository ({})", ctx.repo_name),
            "Open another local folder, clone from GitHub, or switch between pinned and recent repositories.",
            Some("Ctrl+O"),
        ),
        TooltipId::BranchPicker => TooltipSpec::detailed(
            format!("Switch branch ({br})"),
            "Move to another local or remote branch, or create, rename, merge, or delete branches.",
            Some("@"),
        ),
        TooltipId::PrimaryAction => {
            if ctx.conflict_count > 0 {
                let w = if ctx.conflict_count == 1 {
                    "conflict"
                } else {
                    "conflicts"
                };
                TooltipSpec::detailed(
                    format!("Resolve {} merge {w}", ctx.conflict_count),
                    "Opens the inline conflict resolver so you can choose which changes to keep.",
                    None,
                )
            } else if ctx.behind > 0 {
                let w = if ctx.behind == 1 { "commit" } else { "commits" };
                TooltipSpec::detailed(
                    format!("Pull {} new {w} from {rem}/{br}", ctx.behind),
                    "Downloads remote updates and merges them into your local branch.",
                    None,
                )
            } else if ctx.ahead > 0 {
                let w = if ctx.ahead == 1 { "commit" } else { "commits" };
                TooltipSpec::detailed(
                    format!("Push: send {} {w} to {rem}/{br}", ctx.ahead),
                    "Uploads your local commits so your team can see them.",
                    None,
                )
            } else if ctx.staged_count > 0 {
                TooltipSpec::detailed(
                    format!("Commit {} staged file(s) to {br}", ctx.staged_count),
                    "Saves your staged changes as a new local snapshot.",
                    Some("Ctrl+Enter"),
                )
            } else {
                TooltipSpec::detailed(
                    format!("Fetch updates from {rem}"),
                    "Checks for new remote commits and branches without changing your files.",
                    None,
                )
            }
        }
        TooltipId::Refresh => TooltipSpec::detailed(
            "Refresh repository status",
            "Re-scans files, branches, and sync counts to pick up external edits.",
            Some("F5"),
        ),
        TooltipId::ToolsMenu => TooltipSpec::detailed(
            "More repository tools",
            "Open Tags, Worktrees, Releases, Issues, Cleanup, Insights, Bisect, Code Search, SSH Signing, and Config.",
            None,
        ),
        TooltipId::CommandPalette => TooltipSpec::detailed(
            "Open Command Palette",
            "Search every action (>), branch (@), commit or PR (#), and file (/).",
            Some("Ctrl+K"),
        ),
        TooltipId::AccountPill => TooltipSpec::detailed(
            "Manage GitHub accounts",
            "Sign in with your browser, switch accounts per host, or verify tokens.",
            None,
        ),
        TooltipId::ThemeToggle => TooltipSpec::short(
            if ctx.dark_mode {
                "Switch to light theme"
            } else {
                "Switch to dark theme"
            },
            None,
        ),
        TooltipId::Settings => TooltipSpec::detailed(
            "Open Settings",
            "Configure theme, tooltips, density, editor, proxy, remotes, and local identity.",
            Some("Ctrl+,"),
        ),
        TooltipId::Notifications => TooltipSpec::detailed(
            "View notifications",
            "Open the notification center with past toasts, fetch results, and actions.",
            Some("Ctrl+Shift+N"),
        ),

        // --- Branch picker ---
        TooltipId::BranchCreate => TooltipSpec::detailed(
            format!("Create a new branch from {br}"),
            "Start isolated work without changing the current branch.",
            None,
        ),
        TooltipId::BranchMerge => TooltipSpec::detailed(
            format!("Merge another branch into {br}"),
            "Combines another branch's commits into your active branch.",
            None,
        )
        .with_learn_more("Merging vs Rebasing"),
        TooltipId::BranchRebase => TooltipSpec::detailed(
            format!("Rebase {br} onto another branch"),
            "Replays your branch commits on top of a newer base for a linear history.",
            None,
        )
        .with_learn_more("Merging vs Rebasing"),
        TooltipId::BranchRename => TooltipSpec::detailed(
            format!("Rename branch {br}"),
            "Updates the local branch name without losing any commits.",
            None,
        ),
        TooltipId::BranchDelete => TooltipSpec::risky(
            "Delete a local branch",
            "Removes the branch pointer after confirmation; unmerged commits trigger an extra warning.",
            "Undo via Reflog Recovery",
            None,
        ),

        // --- History context menu ---
        TooltipId::CommitCopyShort => {
            TooltipSpec::short(format!("Copy short ID ({})", ctx.short_sha), Some("Ctrl+C"))
        }
        TooltipId::CommitCopyFull => {
            TooltipSpec::short("Copy full 40-character commit ID", Some("Ctrl+Shift+C"))
        }
        TooltipId::CommitCopyMessage => TooltipSpec::short("Copy commit message text", None),
        TooltipId::CommitViewGitHub => {
            TooltipSpec::short("Open this commit in your browser on GitHub", None)
        }
        TooltipId::CommitCheckout => {
            if ctx.is_head_commit {
                TooltipSpec::detailed(
                    "Already on this commit",
                    "This commit is your current HEAD. Select an older commit to inspect it.",
                    Some("C"),
                )
            } else {
                TooltipSpec::detailed(
                    format!("Inspect commit {} (detached HEAD)", ctx.short_sha),
                    "Updates your working tree to match this snapshot. Create a branch to save new work.",
                    Some("C"),
                )
            }
        }
        TooltipId::CommitCreateBranch => TooltipSpec::detailed(
            format!("Create a branch starting at {}", ctx.short_sha),
            "Gives this point in history a named branch you can work on.",
            Some("B"),
        ),
        TooltipId::CommitCherryPick => TooltipSpec::detailed(
            format!("Copy commit {} onto {br}", ctx.short_sha),
            "Applies just this commit's changes as a new commit on your active branch.",
            None,
        ),
        TooltipId::CommitRevert => TooltipSpec::detailed(
            format!("Undo commit {} with a new revert commit", ctx.short_sha),
            "Safe for shared branches — preserves history instead of erasing it.",
            None,
        ),
        TooltipId::CommitResetSoft => TooltipSpec::detailed(
            format!("Move {br} back to {} (keep changes)", ctx.short_sha),
            "Keeps all later edits staged so you can edit or recommit them.",
            None,
        ),
        TooltipId::CommitResetHard => TooltipSpec::risky(
            format!("Move {br} back to {} and discard edits", ctx.short_sha),
            if ctx.dirty_count > 0 {
                format!(
                    "Will permanently discard {} uncommitted file(s) after confirmation.",
                    ctx.dirty_count
                )
            } else {
                "Drops later commits from this branch pointer after confirmation.".to_string()
            },
            "Commits recoverable via Reflog; uncommitted edits are lost",
            None,
        ),
        TooltipId::CommitCreateTag => TooltipSpec::detailed(
            format!("Tag commit {}", ctx.short_sha),
            "Creates a named milestone label (such as v1.0.0) at this commit.",
            None,
        ),
        TooltipId::CommitFixup => TooltipSpec::detailed(
            format!("Create a fixup commit for {}", ctx.short_sha),
            "Saves staged edits marked to fold cleanly into this commit during interactive rebase.",
            None,
        ),
        TooltipId::CommitExportPatch => TooltipSpec::detailed(
            format!("Save {} as a .patch file", ctx.short_sha),
            "Exports the commit diff to your Downloads folder to share or apply elsewhere.",
            None,
        ),
        TooltipId::CommitExportZip => TooltipSpec::detailed(
            format!("Export repository snapshot at {} as .zip", ctx.short_sha),
            "Downloads a clean archive of every tracked file at this commit.",
            None,
        ),

        // --- Changes multi-select ---
        TooltipId::SelectStageBulk => TooltipSpec::detailed(
            format!("Stage {} selected file(s)", ctx.selected_count),
            "Includes all selected unstaged files in the next commit using one bulk command.",
            Some("Space"),
        ),
        TooltipId::SelectUnstageBulk => TooltipSpec::detailed(
            format!("Unstage {} selected file(s)", ctx.selected_count),
            "Removes all selected staged files from the next commit without losing edits.",
            Some("Space"),
        ),
        TooltipId::SelectDiscardBulk => TooltipSpec::risky(
            format!("Discard changes in {} selected file(s)", ctx.selected_count),
            "Restores tracked files and deletes untracked files after confirmation.",
            "Undo available via recoverable snapshot",
            None,
        ),
        TooltipId::SelectStashBulk => TooltipSpec::detailed(
            format!("Stash {} selected file(s)", ctx.selected_count),
            "Moves these files off your working tree into a saved stash entry.",
            None,
        ),
        TooltipId::SelectCopyPaths => TooltipSpec::short(
            format!("Copy {} selected file path(s)", ctx.selected_count),
            None,
        ),
        TooltipId::SelectClear => TooltipSpec::short("Clear file selection", Some("Esc")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tooltip_id_has_plain_language_text() {
        let ctx = TooltipContext {
            repo_name: "demo",
            branch: "main",
            remote: "origin",
            ahead: 3,
            behind: 2,
            staged_count: 1,
            conflict_count: 0,
            dark_mode: true,
            is_head_commit: false,
            dirty_count: 2,
            selected_count: 4,
            short_sha: "abc1234",
        };
        for &id in ALL_TOOLTIP_IDS {
            let spec = build_tooltip(id, &ctx);
            assert!(!spec.title.trim().is_empty(), "{id:?} missing title");
            assert!(
                !spec.title.to_ascii_lowercase().starts_with("git "),
                "{id:?} title should use plain language, not a raw Git command: {}",
                spec.title
            );
            assert!(spec.format_for_mode(TooltipMode::Short).is_some());
            assert!(spec.format_for_mode(TooltipMode::Detailed).is_some());
            assert!(spec.format_for_mode(TooltipMode::Off).is_none());
            if spec.destructive {
                assert!(
                    spec.undo_note.is_some(),
                    "{id:?} is destructive and must state whether Undo is available"
                );
            }
        }
    }

    #[test]
    fn primary_action_tooltip_uses_live_counts_and_remote() {
        let ctx = TooltipContext {
            repo_name: "oxide",
            branch: "feat/ui",
            remote: "origin",
            ahead: 3,
            behind: 0,
            staged_count: 0,
            conflict_count: 0,
            dark_mode: true,
            is_head_commit: true,
            dirty_count: 0,
            selected_count: 0,
            short_sha: "deadbee",
        };
        let spec = build_tooltip(TooltipId::PrimaryAction, &ctx);
        assert!(spec.title.contains("3 commits"));
        assert!(spec.title.contains("origin/feat/ui"));

        let mut single_ctx = ctx.clone();
        single_ctx.conflict_count = 1;
        let single_spec = build_tooltip(TooltipId::PrimaryAction, &single_ctx);
        assert!(single_spec.title.contains("1 merge conflict"));
        assert!(!single_spec.title.contains("(s)"));

        let head_co = build_tooltip(TooltipId::CommitCheckout, &ctx);
        assert!(head_co.title.to_ascii_lowercase().contains("already"));
    }
}
