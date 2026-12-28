//! Central Settings Registry & Validation Helpers (Phase 12 #15).
//!
//! Every setting shown in the Settings dialog and searchable from the Command Palette
//! is registered here with full words, a plain explanation, category, keywords, and
//! optional restart note. Tests fail if any category is empty, IDs duplicate, or core
//! `AppConfig` fields are omitted.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsCategory {
    General,
    Git,
    Diff,
    Tools,
    Network,
    Ai,
    Accounts,
    Keyboard,
    NotificationsHelp,
    System,
    DangerZone,
}

impl SettingsCategory {
    pub const ALL: &'static [SettingsCategory] = &[
        Self::General,
        Self::Git,
        Self::Diff,
        Self::Tools,
        Self::Network,
        Self::Ai,
        Self::Accounts,
        Self::Keyboard,
        Self::NotificationsHelp,
        Self::System,
        Self::DangerZone,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Git => "Git",
            Self::Diff => "Diff",
            Self::Tools => "Tools",
            Self::Network => "Network",
            Self::Ai => "AI assistant",
            Self::Accounts => "Accounts",
            Self::Keyboard => "Keyboard",
            Self::NotificationsHelp => "Notifications & help",
            Self::System => "System",
            Self::DangerZone => "Danger zone",
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::General => "icons/settings.svg",
            Self::Git => "icons/branch.svg",
            Self::Diff => "icons/file-diff.svg",
            Self::Tools => "icons/code.svg",
            Self::Network => "icons/cloud.svg",
            Self::Ai => "icons/sparkles.svg",
            Self::Accounts => "icons/user.svg",
            Self::Keyboard => "icons/command.svg",
            Self::NotificationsHelp => "icons/bell.svg",
            Self::System => "icons/folder.svg",
            Self::DangerZone => "icons/alert.svg",
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct SettingMeta {
    pub id: &'static str,
    pub category: SettingsCategory,
    pub label: &'static str,
    pub description: &'static str,
    pub keywords: &'static [&'static str],
    pub config_key: Option<&'static str>,
    pub restart_required: bool,
}

pub const SETTINGS_REGISTRY: &[SettingMeta] = &[
    // General
    SettingMeta {
        id: "theme_mode",
        category: SettingsCategory::General,
        label: "Appearance theme",
        description: "Choose dark, light, or follow your Windows theme automatically.",
        keywords: &["theme", "dark", "light", "system", "appearance", "color"],
        config_key: Some("theme_mode"),
        restart_required: false,
    },
    SettingMeta {
        id: "accent_color",
        category: SettingsCategory::General,
        label: "Accent color",
        description: "Highlight buttons, tabs, focus rings, and progress bars without altering diff colors.",
        keywords: &[
            "accent", "color", "theme", "blue", "violet", "emerald", "teal", "amber", "rose",
        ],
        config_key: Some("accent_color"),
        restart_required: false,
    },
    SettingMeta {
        id: "repo_accents",
        category: SettingsCategory::General,
        label: "Repository accent color",
        description: "Optionally override the accent color for the currently open repository.",
        keywords: &[
            "repo",
            "repository",
            "accent",
            "color",
            "override",
            "per-repo",
        ],
        config_key: Some("repo_accents"),
        restart_required: false,
    },
    SettingMeta {
        id: "compact_density",
        category: SettingsCategory::General,
        label: "Interface density",
        description: "Use compact spacing to fit more rows on screen or comfortable spacing for readability.",
        keywords: &["density", "compact", "comfortable", "spacing", "rows"],
        config_key: Some("compact_density"),
        restart_required: false,
    },
    SettingMeta {
        id: "ui_zoom",
        category: SettingsCategory::General,
        label: "Interface zoom",
        description: "Scale all text, buttons, and panels across the entire window.",
        keywords: &["zoom", "scale", "dpi", "size", "font"],
        config_key: Some("ui_zoom"),
        restart_required: false,
    },
    SettingMeta {
        id: "ui_mode",
        category: SettingsCategory::General,
        label: "Experience mode",
        description: "Simple hides advanced Git tools; Standard shows daily workflows; Advanced reveals everything.",
        keywords: &["mode", "simple", "standard", "advanced", "beginner"],
        config_key: Some("ui_mode"),
        restart_required: false,
    },
    SettingMeta {
        id: "language",
        category: SettingsCategory::General,
        label: "Language",
        description: "Display language for menus, dialogs, and status messages.",
        keywords: &["language", "locale", "english", "translation"],
        config_key: None,
        restart_required: true,
    },
    // Git
    SettingMeta {
        id: "commit_template",
        category: SettingsCategory::Git,
        label: "Commit message template",
        description: "Multi-line template offered in the commit box for consistent messages.",
        keywords: &["commit", "template", "message", "conventional"],
        config_key: Some("commit_template"),
        restart_required: false,
    },
    SettingMeta {
        id: "protected_branches",
        category: SettingsCategory::Git,
        label: "Protected branches",
        description: "Warn before committing or deleting branches matching these names or patterns.",
        keywords: &["protected", "branch", "main", "master", "warning", "guard"],
        config_key: Some("protected_branches"),
        restart_required: false,
    },
    SettingMeta {
        id: "auto_fetch_enabled",
        category: SettingsCategory::Git,
        label: "Background auto-fetch",
        description: "Periodically check remotes for new commits without interrupting your work.",
        keywords: &["fetch", "auto", "background", "sync", "remote", "interval"],
        config_key: Some("auto_fetch_enabled"),
        restart_required: false,
    },
    SettingMeta {
        id: "after_merge_choice",
        category: SettingsCategory::Git,
        label: "After pull request merge",
        description: "Choose whether to ask or automatically keep or delete merged branches.",
        keywords: &["merge", "pr", "pull request", "delete", "branch", "cleanup"],
        config_key: Some("after_merge_choice"),
        restart_required: false,
    },
    // Diff
    SettingMeta {
        id: "diff_font_size",
        category: SettingsCategory::Diff,
        label: "Diff font size",
        description: "Adjust monospace code size inside Changes, History, Stash, and Pull Request diffs.",
        keywords: &["diff", "font", "size", "code", "monospace"],
        config_key: Some("diff_font_size"),
        restart_required: false,
    },
    SettingMeta {
        id: "diff_highlight_style",
        category: SettingsCategory::Diff,
        label: "Highlight style",
        description: "Word only highlights changed tokens; Subtle and Full line tint whole rows.",
        keywords: &["diff", "highlight", "word", "subtle", "full", "color"],
        config_key: Some("diff_highlight_style"),
        restart_required: false,
    },
    SettingMeta {
        id: "diff_ignore_whitespace",
        category: SettingsCategory::Diff,
        label: "Ignore whitespace changes",
        description: "Hide indentation and trailing-space changes when reviewing diffs.",
        keywords: &["whitespace", "spaces", "tabs", "diff", "-w"],
        config_key: None,
        restart_required: false,
    },
    // Tools
    SettingMeta {
        id: "editor",
        category: SettingsCategory::Tools,
        label: "External editor",
        description: "Command or executable path used to open files and jump to specific lines.",
        keywords: &["editor", "vscode", "zed", "cursor", "notepad", "open"],
        config_key: Some("editor"),
        restart_required: false,
    },
    SettingMeta {
        id: "terminal",
        category: SettingsCategory::Tools,
        label: "External terminal",
        description: "Command or executable path launched when opening a repository in a terminal.",
        keywords: &["terminal", "powershell", "cmd", "wt", "shell"],
        config_key: Some("terminal"),
        restart_required: false,
    },
    // Network
    SettingMeta {
        id: "http_proxy",
        category: SettingsCategory::Network,
        label: "HTTP proxy URL",
        description: "Optional proxy address for GitHub API and Git HTTPS operations.",
        keywords: &["proxy", "http", "https", "network", "corporate", "firewall"],
        config_key: Some("http_proxy"),
        restart_required: false,
    },
    SettingMeta {
        id: "ca_bundle_path",
        category: SettingsCategory::Network,
        label: "Custom certificate bundle",
        description: "Path to a PEM certificate file for self-signed or corporate TLS inspection.",
        keywords: &["certificate", "ca", "bundle", "ssl", "tls", "pem"],
        config_key: Some("ca_bundle_path"),
        restart_required: false,
    },
    // AI assistant
    SettingMeta {
        id: "ai_provider",
        category: SettingsCategory::Ai,
        label: "AI provider",
        description: "Choose GitHub Models (uses your GitHub sign-in), OpenAI, Gemini, Claude, local Ollama/LM Studio, or a custom endpoint.",
        keywords: &[
            "ai",
            "copilot",
            "chatgpt",
            "openai",
            "gemini",
            "claude",
            "ollama",
            "lm studio",
            "llm",
            "model",
        ],
        config_key: Some("ai"),
        restart_required: false,
    },
    SettingMeta {
        id: "ai_api_key",
        category: SettingsCategory::Ai,
        label: "AI API key",
        description: "Stored securely in Windows Credential Manager — never written to config files.",
        keywords: &[
            "ai",
            "api key",
            "token",
            "secret",
            "credential",
            "openai",
            "gemini",
            "claude",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_base_url",
        category: SettingsCategory::Ai,
        label: "AI endpoint override",
        description: "Optional custom OpenAI-compatible URL (e.g. OpenRouter, Groq, Azure, or corporate gateway).",
        keywords: &[
            "ai",
            "endpoint",
            "base url",
            "openrouter",
            "groq",
            "azure",
            "gateway",
            "vllm",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_fast_model",
        category: SettingsCategory::Ai,
        label: "Fast model",
        description: "Used for quick commit messages, PR drafts, and conflict explanations.",
        keywords: &["ai", "model", "fast", "mini", "flash", "haiku", "commit"],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_smart_model",
        category: SettingsCategory::Ai,
        label: "Smart model",
        description: "Used for drafting merge conflict resolutions.",
        keywords: &[
            "ai", "model", "smart", "pro", "sonnet", "gpt-4o", "conflict",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_custom_style_prompt",
        category: SettingsCategory::Ai,
        label: "Team style instructions",
        description: "Optional rules appended to Commit and PR drafts (e.g. Jira ticket prefix or tone).",
        keywords: &[
            "ai", "style", "prompt", "jira", "template", "commit", "tone",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_auto_fetch_models",
        category: SettingsCategory::Ai,
        label: "Auto-fetch available options",
        description: "Automatically detect local servers, CLIs, and fetch available models when opening AI settings, switching providers, or saving a key.",
        keywords: &[
            "ai",
            "auto",
            "fetch",
            "models",
            "detect",
            "ollama",
            "lm studio",
            "cli",
            "refresh",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_redact_secrets",
        category: SettingsCategory::Ai,
        label: "Redact secrets before sending",
        description: "Automatically strips API keys, tokens, private keys, and .env secrets before sending diffs to cloud AI.",
        keywords: &[
            "ai", "privacy", "redact", "secret", "security", "env", "token",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_local_only_repo",
        category: SettingsCategory::Ai,
        label: "Block cloud AI for this repository",
        description: "Prevents sending diffs from the currently open repository to cloud providers; local Ollama/LM Studio remain allowed.",
        keywords: &[
            "ai",
            "privacy",
            "repo",
            "local",
            "block",
            "cloud",
            "enterprise",
        ],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_monthly_budget_usd",
        category: SettingsCategory::Ai,
        label: "Monthly AI cost limit (USD)",
        description: "Optional local spend cap for paid cloud providers. Warns and blocks requests once reached.",
        keywords: &["ai", "cost", "budget", "limit", "spend", "usd", "billing"],
        config_key: None,
        restart_required: false,
    },
    SettingMeta {
        id: "ai_cloud_consent",
        category: SettingsCategory::Ai,
        label: "Cloud AI data consent",
        description: "Shows what is sent and where before your first cloud AI request, with reset option.",
        keywords: &[
            "ai", "consent", "privacy", "notice", "terms", "tos", "policy",
        ],
        config_key: None,
        restart_required: false,
    },
    // Accounts
    SettingMeta {
        id: "accounts_overview",
        category: SettingsCategory::Accounts,
        label: "Connected GitHub accounts",
        description: "Manage browser sign-in, personal access tokens, and per-repository account binding.",
        keywords: &["account", "github", "login", "token", "oauth", "auth"],
        config_key: Some("active_account_id"),
        restart_required: false,
    },
    // Keyboard
    SettingMeta {
        id: "custom_shortcuts",
        category: SettingsCategory::Keyboard,
        label: "Keyboard shortcuts",
        description: "Search bindings, detect conflicts, and reset any customized shortcuts.",
        keywords: &["keyboard", "shortcut", "keybinding", "hotkey", "conflict"],
        config_key: Some("custom_shortcuts"),
        restart_required: false,
    },
    // Notifications & help
    SettingMeta {
        id: "tooltip_mode",
        category: SettingsCategory::NotificationsHelp,
        label: "Tooltip detail level",
        description: "Show full plain-language tooltips, short hints with shortcuts, or turn them off.",
        keywords: &["tooltip", "hint", "hover", "detailed", "short", "off"],
        config_key: Some("tooltip_mode"),
        restart_required: false,
    },
    SettingMeta {
        id: "reduced_motion",
        category: SettingsCategory::NotificationsHelp,
        label: "Reduce motion",
        description: "Minimize slide and fade animations. Follows your Windows animation setting by default.",
        keywords: &["motion", "animation", "reduce", "accessibility"],
        config_key: Some("reduced_motion"),
        restart_required: false,
    },
    SettingMeta {
        id: "high_contrast",
        category: SettingsCategory::NotificationsHelp,
        label: "High contrast",
        description: "Increase border definition and text contrast across dark and light themes.",
        keywords: &["contrast", "accessibility", "borders", "vision"],
        config_key: Some("high_contrast"),
        restart_required: false,
    },
    SettingMeta {
        id: "telemetry_enabled",
        category: SettingsCategory::NotificationsHelp,
        label: "Anonymous usage diagnostics",
        description: "Off by default. When enabled, sends no repository names, code, paths, or tokens.",
        keywords: &["telemetry", "privacy", "analytics", "diagnostics"],
        config_key: Some("telemetry_enabled"),
        restart_required: false,
    },
    // System
    SettingMeta {
        id: "start_with_windows",
        category: SettingsCategory::System,
        label: "Start with Windows",
        description: "Launch OxideGit automatically when you sign in to Windows.",
        keywords: &["startup", "boot", "windows", "login", "autostart"],
        config_key: Some("start_with_windows"),
        restart_required: false,
    },
    SettingMeta {
        id: "system_tray_enabled",
        category: SettingsCategory::System,
        label: "Show system tray icon",
        description: "Keep a quick-access icon in the Windows notification area.",
        keywords: &["tray", "notification area", "background", "icon"],
        config_key: Some("system_tray_enabled"),
        restart_required: true,
    },
    SettingMeta {
        id: "single_instance",
        category: SettingsCategory::System,
        label: "Single window instance",
        description: "Open repositories launched from the command line or Explorer inside the running window.",
        keywords: &["single", "instance", "window", "cli", "explorer"],
        config_key: Some("single_instance"),
        restart_required: true,
    },
    SettingMeta {
        id: "explorer_context_menu",
        category: SettingsCategory::System,
        label: "Windows Explorer menu",
        description: "Add 'Open with OxideGit' to folder right-click menus for your Windows user account.",
        keywords: &["explorer", "context menu", "right-click", "shell"],
        config_key: None,
        restart_required: false,
    },
    // Danger zone
    SettingMeta {
        id: "reset_confirmations",
        category: SettingsCategory::DangerZone,
        label: "Reset remembered prompts",
        description: "Show all 'Don't ask again' confirmations and the post-merge branch dialog again.",
        keywords: &["reset", "confirmations", "prompts", "dont ask"],
        config_key: Some("dismissed_confirms"),
        restart_required: false,
    },
    SettingMeta {
        id: "reset_all_settings",
        category: SettingsCategory::DangerZone,
        label: "Reset all settings",
        description: "Restore every preference to its default value. Repositories and accounts stay safe.",
        keywords: &["reset", "default", "factory", "clear", "danger"],
        config_key: None,
        restart_required: false,
    },
];

pub fn setting_matches_query(meta: &SettingMeta, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    meta.label.to_ascii_lowercase().contains(&q)
        || meta.description.to_ascii_lowercase().contains(&q)
        || meta.category.label().to_ascii_lowercase().contains(&q)
        || meta
            .keywords
            .iter()
            .any(|k| k.to_ascii_lowercase().contains(&q))
}

pub fn count_matches_in_category(cat: SettingsCategory, query: &str) -> usize {
    SETTINGS_REGISTRY
        .iter()
        .filter(|s| s.category == cat && setting_matches_query(s, query))
        .count()
}

/// Validates an optional HTTP/HTTPS/SOCKS proxy URL. Empty is valid (no proxy).
pub fn validate_proxy_url(raw: &str) -> Option<&'static str> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let ok = s.starts_with("http://")
        || s.starts_with("https://")
        || s.starts_with("socks5://")
        || s.starts_with("socks5h://");
    if !ok {
        return Some("Proxy URL must start with http://, https://, or socks5://");
    }
    if s.contains(' ') {
        return Some("Proxy URL cannot contain spaces");
    }
    None
}

/// Validates an optional local file path (e.g. CA bundle). Empty is valid.
pub fn validate_optional_file_path(raw: &str) -> Option<&'static str> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if !std::path::Path::new(s).exists() {
        return Some("File not found on disk — check the path or browse for it");
    }
    None
}

/// Validates an external tool command (allows bare names like `code`, `wt`, or full paths).
pub fn validate_tool_command(raw: &str) -> Option<&'static str> {
    let s = raw.trim();
    if s.is_empty() {
        return Some("Command cannot be empty");
    }
    let looks_like_path = s.contains('\\') || s.contains('/') || s.contains(':');
    if looks_like_path && !std::path::Path::new(s).exists() {
        return Some("Executable path does not exist on disk");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_setting_id_is_unique_and_every_category_populated() {
        let mut seen = HashSet::new();
        for s in SETTINGS_REGISTRY {
            assert!(seen.insert(s.id), "Duplicate setting id: {}", s.id);
            assert!(!s.label.trim().is_empty());
            assert!(!s.description.trim().is_empty());
        }
        for &cat in SettingsCategory::ALL {
            assert!(
                SETTINGS_REGISTRY.iter().any(|s| s.category == cat),
                "Category {:?} has no registered settings",
                cat
            );
        }
    }

    #[test]
    fn every_key_app_config_setting_is_registered() {
        let required_keys = [
            "theme_mode",
            "accent_color",
            "repo_accents",
            "compact_density",
            "ui_zoom",
            "ui_mode",
            "commit_template",
            "protected_branches",
            "auto_fetch_enabled",
            "after_merge_choice",
            "diff_font_size",
            "diff_highlight_style",
            "editor",
            "terminal",
            "http_proxy",
            "ca_bundle_path",
            "ai",
            "active_account_id",
            "custom_shortcuts",
            "tooltip_mode",
            "reduced_motion",
            "high_contrast",
            "telemetry_enabled",
            "start_with_windows",
            "system_tray_enabled",
            "single_instance",
            "dismissed_confirms",
        ];
        let registered: HashSet<&str> = SETTINGS_REGISTRY
            .iter()
            .filter_map(|s| s.config_key)
            .collect();
        for key in required_keys {
            assert!(
                registered.contains(key),
                "AppConfig setting '{key}' is missing from SETTINGS_REGISTRY!"
            );
        }
    }

    #[test]
    fn validators_catch_bad_urls_and_paths() {
        assert!(validate_proxy_url("").is_none());
        assert!(validate_proxy_url("http://127.0.0.1:8080").is_none());
        assert!(validate_proxy_url("socks5://localhost:1080").is_none());
        assert!(validate_proxy_url("proxy.corp:8080").is_some());
        assert!(validate_proxy_url("http://bad url:8080").is_some());

        assert!(validate_tool_command("code").is_none());
        assert!(validate_tool_command("").is_some());
        assert!(validate_tool_command("C:/definitely-missing-oxide-tool.exe").is_some());
        assert!(validate_optional_file_path("").is_none());
        assert!(validate_optional_file_path("C:/definitely-missing-oxide-ca.pem").is_some());
    }

    #[test]
    fn search_filters_across_label_description_and_keywords() {
        assert!(count_matches_in_category(SettingsCategory::Network, "proxy") >= 1);
        assert!(count_matches_in_category(SettingsCategory::General, "proxy") == 0);
        assert!(count_matches_in_category(SettingsCategory::NotificationsHelp, "privacy") >= 1);
    }
}
