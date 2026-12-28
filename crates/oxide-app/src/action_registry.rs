/// Single source of truth for OxideGit's Tools menu categories & Command Palette actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolCategory {
    Repository,
    BranchesAndTags,
    History,
    Ai,
    StashAndWorktrees,
    SyncAndRemotes,
    Integrations,
    Maintenance,
    App,
}

impl ToolCategory {
    pub const ALL: [ToolCategory; 9] = [
        ToolCategory::Repository,
        ToolCategory::BranchesAndTags,
        ToolCategory::History,
        ToolCategory::Ai,
        ToolCategory::StashAndWorktrees,
        ToolCategory::SyncAndRemotes,
        ToolCategory::Integrations,
        ToolCategory::Maintenance,
        ToolCategory::App,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Repository => "Repository",
            Self::BranchesAndTags => "Branches and Tags",
            Self::History => "History",
            Self::Ai => "AI Assistant",
            Self::StashAndWorktrees => "Stash and Worktrees",
            Self::SyncAndRemotes => "Sync and Remotes",
            Self::Integrations => "Integrations",
            Self::Maintenance => "Maintenance",
            Self::App => "App",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Repository => "icons/folder.svg",
            Self::BranchesAndTags => "icons/branch.svg",
            Self::History => "icons/history.svg",
            Self::Ai => "icons/sparkles.svg",
            Self::StashAndWorktrees => "icons/archive.svg",
            Self::SyncAndRemotes => "icons/refresh.svg",
            Self::Integrations => "icons/cloud.svg",
            Self::Maintenance => "icons/trash.svg",
            Self::App => "icons/settings.svg",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ActionSpec {
    pub id: &'static str,
    pub category: ToolCategory,
    pub label: &'static str,
    pub shortcut: &'static str,
    pub icon: &'static str,
    pub needs_repo: bool,
    pub needs_remote: bool,
}

/// Complete registry of Tools menu & Command Palette actions.
/// Adding an action here ensures it appears in both the grouped Tools menu and Command Palette.
pub const ACTION_REGISTRY: &[ActionSpec] = &[
    // 1. Repository
    ActionSpec {
        id: "repo_open",
        category: ToolCategory::Repository,
        label: "Open Local Repository…",
        shortcut: "Ctrl+O",
        icon: "icons/folder.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_clone",
        category: ToolCategory::Repository,
        label: "Clone Repository…",
        shortcut: "",
        icon: "icons/cloud.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_new",
        category: ToolCategory::Repository,
        label: "New Repository…",
        shortcut: "",
        icon: "icons/plus.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_new_win",
        category: ToolCategory::Repository,
        label: "Open in New Window",
        shortcut: "",
        icon: "icons/external.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_ws",
        category: ToolCategory::Repository,
        label: "Workspaces & Folder Scan…",
        shortcut: "",
        icon: "icons/folder.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_mission",
        category: ToolCategory::Repository,
        label: "Mission Control Dashboard…",
        shortcut: "",
        icon: "icons/folder.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_term",
        category: ToolCategory::Repository,
        label: "Open in Terminal",
        shortcut: "",
        icon: "icons/code.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_explorer",
        category: ToolCategory::Repository,
        label: "Show in Explorer",
        shortcut: "",
        icon: "icons/folder.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_github",
        category: ToolCategory::Repository,
        label: "View on GitHub",
        shortcut: "",
        icon: "icons/external.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "repo_cfg",
        category: ToolCategory::Repository,
        label: "Git Config & Aliases…",
        shortcut: "",
        icon: "icons/settings.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "repo_ssh",
        category: ToolCategory::Repository,
        label: "SSH Keys & Signing…",
        shortcut: "",
        icon: "icons/code.svg",
        needs_repo: false,
        needs_remote: false,
    },
    // 2. Branches and Tags
    ActionSpec {
        id: "br_new",
        category: ToolCategory::BranchesAndTags,
        label: "New Branch…",
        shortcut: "",
        icon: "icons/plus.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_rename",
        category: ToolCategory::BranchesAndTags,
        label: "Rename Current Branch…",
        shortcut: "",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_merge",
        category: ToolCategory::BranchesAndTags,
        label: "Merge Branch…",
        shortcut: "",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_rebase",
        category: ToolCategory::BranchesAndTags,
        label: "Rebase Branch…",
        shortcut: "",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_tags",
        category: ToolCategory::BranchesAndTags,
        label: "Tags…",
        shortcut: "",
        icon: "icons/tag.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_cmp",
        category: ToolCategory::BranchesAndTags,
        label: "Compare Two Branches…",
        shortcut: "",
        icon: "icons/file-diff.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_cp",
        category: ToolCategory::BranchesAndTags,
        label: "Cherry-pick (Side-by-Side)…",
        shortcut: "",
        icon: "icons/cherry.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_clean",
        category: ToolCategory::BranchesAndTags,
        label: "Branch Cleanup…",
        shortcut: "",
        icon: "icons/trash.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "br_backport",
        category: ToolCategory::BranchesAndTags,
        label: "Backport to Release…",
        shortcut: "",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 3. History
    ActionSpec {
        id: "hist_view",
        category: ToolCategory::History,
        label: "View: History",
        shortcut: "Ctrl+2",
        icon: "icons/history.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_search",
        category: ToolCategory::History,
        label: "Search Code…",
        shortcut: "grep",
        icon: "icons/search.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_ireb",
        category: ToolCategory::History,
        label: "Interactive Rebase…",
        shortcut: "",
        icon: "icons/history.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_squash",
        category: ToolCategory::History,
        label: "Squash Last N Commits…",
        shortcut: "",
        icon: "icons/commit.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_reflog",
        category: ToolCategory::History,
        label: "Reflog Recovery…",
        shortcut: "",
        icon: "icons/history.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_bisect",
        category: ToolCategory::History,
        label: "Git Bisect…",
        shortcut: "",
        icon: "icons/search.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_undo_tl",
        category: ToolCategory::History,
        label: "Undo Timeline…",
        shortcut: "",
        icon: "icons/undo.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_time_machine",
        category: ToolCategory::History,
        label: "Git Time Machine (Rescue)…",
        shortcut: "",
        icon: "icons/history.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_export_html",
        category: ToolCategory::History,
        label: "Export Commit as HTML Diff…",
        shortcut: "",
        icon: "icons/download.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "hist_fix",
        category: ToolCategory::History,
        label: "Fix a Mistake…",
        shortcut: "",
        icon: "icons/undo.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 4. AI Assistant
    ActionSpec {
        id: "ai_suggest_commit",
        category: ToolCategory::Ai,
        label: "Generate Commit Message",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_review_staged",
        category: ToolCategory::Ai,
        label: "Review Staged Changes…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_explain_diff",
        category: ToolCategory::Ai,
        label: "Explain Selected Diff…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_explain_commit",
        category: ToolCategory::Ai,
        label: "Explain Selected Commit…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_ask_diff",
        category: ToolCategory::Ai,
        label: "Ask About Selected Diff…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_changelog",
        category: ToolCategory::Ai,
        label: "Generate Release Notes…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_split_commits",
        category: ToolCategory::Ai,
        label: "Split Changes into Commits…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "ai_bisect_rebase",
        category: ToolCategory::Ai,
        label: "Rebase / Bisect Assistant…",
        shortcut: "",
        icon: "icons/sparkles.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 4. Stash and Worktrees
    ActionSpec {
        id: "st_view",
        category: ToolCategory::StashAndWorktrees,
        label: "View: Stashes",
        shortcut: "Ctrl+3",
        icon: "icons/archive.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "st_quick",
        category: ToolCategory::StashAndWorktrees,
        label: "Quick Stash All Changes",
        shortcut: "",
        icon: "icons/archive.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "st_wt",
        category: ToolCategory::StashAndWorktrees,
        label: "Worktrees…",
        shortcut: "",
        icon: "icons/folder.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 5. Sync and Remotes
    ActionSpec {
        id: "sync_fetch",
        category: ToolCategory::SyncAndRemotes,
        label: "Fetch",
        shortcut: "",
        icon: "icons/refresh.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "sync_pull",
        category: ToolCategory::SyncAndRemotes,
        label: "Pull",
        shortcut: "",
        icon: "icons/download.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "sync_pull_rb",
        category: ToolCategory::SyncAndRemotes,
        label: "Pull with Rebase",
        shortcut: "",
        icon: "icons/download.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "sync_push",
        category: ToolCategory::SyncAndRemotes,
        label: "Push",
        shortcut: "",
        icon: "icons/upload.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "sync_force",
        category: ToolCategory::SyncAndRemotes,
        label: "Force Push (--force-with-lease)…",
        shortcut: "",
        icon: "icons/alert.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "sync_finish",
        category: ToolCategory::SyncAndRemotes,
        label: "Finish a Feature…",
        shortcut: "",
        icon: "icons/check-circle.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 6. Integrations
    ActionSpec {
        id: "int_prs",
        category: ToolCategory::Integrations,
        label: "Pull Requests",
        shortcut: "Ctrl+4",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "int_actions",
        category: ToolCategory::Integrations,
        label: "GitHub Actions…",
        shortcut: "",
        icon: "icons/play.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "int_rel",
        category: ToolCategory::Integrations,
        label: "GitHub Releases…",
        shortcut: "",
        icon: "icons/tag.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "int_iss",
        category: ToolCategory::Integrations,
        label: "GitHub Issues…",
        shortcut: "",
        icon: "icons/alert.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "int_sec",
        category: ToolCategory::Integrations,
        label: "Security Alerts…",
        shortcut: "",
        icon: "icons/alert.svg",
        needs_repo: true,
        needs_remote: true,
    },
    ActionSpec {
        id: "int_acc",
        category: ToolCategory::Integrations,
        label: "Manage Accounts…",
        shortcut: "",
        icon: "icons/user.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "int_sub",
        category: ToolCategory::Integrations,
        label: "Submodules & LFS…",
        shortcut: "",
        icon: "icons/archive.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 7. Maintenance
    ActionSpec {
        id: "mnt_clean",
        category: ToolCategory::Maintenance,
        label: "Clean Untracked Files…",
        shortcut: "",
        icon: "icons/trash.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "mnt_ins",
        category: ToolCategory::Maintenance,
        label: "Insights & Maintenance (gc / prune)…",
        shortcut: "",
        icon: "icons/branch.svg",
        needs_repo: true,
        needs_remote: false,
    },
    ActionSpec {
        id: "mnt_lock",
        category: ToolCategory::Maintenance,
        label: "Check Stale index.lock…",
        shortcut: "",
        icon: "icons/alert.svg",
        needs_repo: true,
        needs_remote: false,
    },
    // 8. App
    ActionSpec {
        id: "app_settings",
        category: ToolCategory::App,
        label: "Settings…",
        shortcut: "Ctrl+,",
        icon: "icons/settings.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_theme",
        category: ToolCategory::App,
        label: "Toggle Dark / Light Theme",
        shortcut: "",
        icon: "icons/sun.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_zoom_rst",
        category: ToolCategory::App,
        label: "Reset Zoom (100%)",
        shortcut: "Ctrl+0",
        icon: "icons/search.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_keys",
        category: ToolCategory::App,
        label: "Keyboard Shortcuts",
        shortcut: "Ctrl+/",
        icon: "icons/command.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_timings",
        category: ToolCategory::App,
        label: "Toggle Timing Log Drawer",
        shortcut: "",
        icon: "icons/clock.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_log",
        category: ToolCategory::App,
        label: "Activity & Timing Log…",
        shortcut: "",
        icon: "icons/clock.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_bug",
        category: ToolCategory::App,
        label: "Report a Problem…",
        shortcut: "",
        icon: "icons/alert.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_whats_new",
        category: ToolCategory::App,
        label: "What's New…",
        shortcut: "",
        icon: "icons/check-circle.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_tour",
        category: ToolCategory::App,
        label: "First-Run Tour",
        shortcut: "",
        icon: "icons/play.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_about",
        category: ToolCategory::App,
        label: "About OxideGit",
        shortcut: concat!("v", env!("CARGO_PKG_VERSION")),
        icon: "icons/branch.svg",
        needs_repo: false,
        needs_remote: false,
    },
    ActionSpec {
        id: "app_notifs",
        category: ToolCategory::App,
        label: "View Notifications",
        shortcut: "Ctrl+Shift+N",
        icon: "icons/bell.svg",
        needs_repo: false,
        needs_remote: false,
    },
];

/// Returns a plain-language reason if an action cannot currently run.
pub fn disabled_reason(
    spec: &ActionSpec,
    has_repo: bool,
    has_remote: bool,
) -> Option<&'static str> {
    if spec.needs_repo && !has_repo {
        Some("Open a repository first")
    } else if spec.needs_remote && !has_remote {
        Some("No remote configured")
    } else {
        None
    }
}

/// Returns all actions in a given Tools menu category.
pub fn actions_in_category(cat: ToolCategory) -> Vec<&'static ActionSpec> {
    ACTION_REGISTRY
        .iter()
        .filter(|a| a.category == cat)
        .collect()
}

/// Resolves the canonical icon path for any command palette item so toolbar,
/// menus, and palette always share one icon per action.
pub fn icon_for_palette_label(label: &str, tag: &str) -> &'static str {
    let low = label.to_ascii_lowercase();
    if let Some(spec) = ACTION_REGISTRY.iter().find(|s| {
        let full = format!("{}: {}", s.category.label(), s.label).to_ascii_lowercase();
        full == low || s.label.to_ascii_lowercase() == low
    }) {
        return spec.icon;
    }
    if low.contains("notification") {
        "icons/bell.svg"
    } else if low.starts_with("view: changes") || low.starts_with("diff:") {
        "icons/file-diff.svg"
    } else if low.starts_with("view: history") || low.starts_with("history:") {
        "icons/history.svg"
    } else if low.starts_with("view: branches")
        || low.starts_with("branch:")
        || low.starts_with("checkout branch:")
    {
        "icons/branch.svg"
    } else if low.starts_with("view: stashes") || low.starts_with("stash:") {
        "icons/archive.svg"
    } else if low.starts_with("pr:") || low.starts_with("pull request") || low.contains("pr #") {
        "icons/branch.svg"
    } else if low.starts_with("commit:") {
        "icons/commit.svg"
    } else if low.starts_with("copy:") {
        "icons/copy.svg"
    } else if low.starts_with("ignore:") {
        "icons/x.svg"
    } else if low.starts_with("setting:") {
        "icons/settings.svg"
    } else if low.starts_with("export:") {
        "icons/download.svg"
    } else if low.starts_with("safety:") || low.contains("undo") {
        "icons/undo.svg"
    } else if low.starts_with("repo:")
        || low.starts_with("open repo:")
        || tag == "Staged"
        || tag == "Changed"
    {
        "icons/folder.svg"
    } else if low.starts_with("git: fetch") || low.starts_with("git: refresh") {
        "icons/refresh.svg"
    } else if low.starts_with("git: pull") {
        "icons/download.svg"
    } else if low.starts_with("git: push") {
        "icons/upload.svg"
    } else if low.starts_with("git: force push")
        || low.contains("discard")
        || low.contains("delete")
    {
        "icons/alert.svg"
    } else if low.starts_with("accounts:") {
        "icons/user.svg"
    } else if low.starts_with("help:") {
        "icons/command.svg"
    } else if low.starts_with("debug:") {
        "icons/clock.svg"
    } else if tag == "Commit" {
        "icons/commit.svg"
    } else if tag == "Branch" {
        "icons/branch.svg"
    } else {
        "icons/command.svg"
    }
}

/// Lists old Tools-menu action IDs and verifies every single one is present in `ACTION_REGISTRY`.
#[cfg(test)]
pub const REQUIRED_OLD_TOOLS_IDS: &[&str] = &[
    "br_tags",
    "st_wt",
    "repo_ws",
    "int_actions",
    "int_rel",
    "int_iss",
    "int_sub",
    "br_clean",
    "mnt_clean",
    "mnt_ins",
    "hist_bisect",
    "hist_search",
    "repo_ssh",
    "repo_cfg",
    "hist_ireb",
    "br_cp",
    "hist_reflog",
    "hist_fix",
    "sync_finish",
    "app_keys",
    "app_bug",
    "app_about",
    "app_whats_new",
    "app_tour",
    "hist_undo_tl",
    "br_backport",
    "br_cmp",
    "int_sec",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_category_has_actions() {
        for cat in ToolCategory::ALL {
            assert!(
                !actions_in_category(cat).is_empty(),
                "empty category: {cat:?}"
            );
        }
    }

    #[test]
    fn all_action_ids_are_unique() {
        let mut seen = HashSet::new();
        for spec in ACTION_REGISTRY {
            assert!(seen.insert(spec.id), "duplicate action id: {}", spec.id);
        }
    }

    #[test]
    fn every_tools_action_is_registered() {
        let ids: HashSet<&str> = ACTION_REGISTRY.iter().map(|s| s.id).collect();
        for req in REQUIRED_OLD_TOOLS_IDS {
            assert!(
                ids.contains(req),
                "missing required action id in registry: {req}"
            );
        }
    }

    #[test]
    fn disabled_reasons_explain_missing_state() {
        let push = ACTION_REGISTRY
            .iter()
            .find(|s| s.id == "sync_push")
            .unwrap();
        assert_eq!(
            disabled_reason(push, false, false),
            Some("Open a repository first")
        );
        assert_eq!(
            disabled_reason(push, true, false),
            Some("No remote configured")
        );
        assert_eq!(disabled_reason(push, true, true), None);
    }

    #[test]
    fn every_registered_action_has_an_icon() {
        use crate::icons::OxideIcons;
        use gpui::AssetSource;
        let icons = OxideIcons;
        for spec in ACTION_REGISTRY {
            assert!(
                !spec.icon.trim().is_empty(),
                "action '{}' has no icon",
                spec.id
            );
            let loaded = icons.load(spec.icon).expect("icon load error");
            assert!(
                loaded.is_some(),
                "action '{}' references missing icon '{}'",
                spec.id,
                spec.icon
            );
        }
        let notifs = ACTION_REGISTRY
            .iter()
            .find(|s| s.id == "app_notifs")
            .expect("app_notifs missing");
        assert_eq!(notifs.icon, "icons/bell.svg");
        assert_eq!(notifs.shortcut, "Ctrl+Shift+N");
    }

    #[test]
    fn single_toast_system_has_no_legacy_toast_assignments() {
        let src = include_str!("app.rs");
        assert!(
            !src.contains("self.toast = Some("),
            "All toast messages must go through push_toast() (single toast component)"
        );
        assert!(
            src.contains("fn push_toast("),
            "push_toast() unified entry point must exist"
        );
    }
}
