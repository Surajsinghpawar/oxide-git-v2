use crate::accounts::GitAccount;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_RECENT_REPOS: usize = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentColor {
    #[default]
    Blue,
    Violet,
    Emerald,
    Teal,
    Amber,
    Rose,
}

impl AccentColor {
    pub const ALL: &'static [AccentColor] = &[
        Self::Blue,
        Self::Violet,
        Self::Emerald,
        Self::Teal,
        Self::Amber,
        Self::Rose,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Violet => "Violet",
            Self::Emerald => "Emerald",
            Self::Teal => "Teal",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiMode {
    Simple,
    #[default]
    Standard,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TooltipMode {
    #[default]
    Detailed,
    Short,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DiffHighlightStyle {
    #[default]
    WordOnly,
    SubtleLine,
    FullLine,
}

impl DiffHighlightStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::WordOnly => "Word only",
            Self::SubtleLine => "Subtle line",
            Self::FullLine => "Full line",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChangesSort {
    #[default]
    Path,
    Name,
    Status,
    Size,
}

impl ChangesSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Path => "Path",
            Self::Name => "Name",
            Self::Status => "Status",
            Self::Size => "Size",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Path => Self::Name,
            Self::Name => Self::Status,
            Self::Status => Self::Size,
            Self::Size => Self::Path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoUiState {
    pub active_tab: u8,
    pub sidebar_width: f32,
    pub changes_sort: ChangesSort,
    pub changes_tree_view: bool,
    pub branch_filter: String,
}

impl Default for RepoUiState {
    fn default() -> Self {
        Self {
            active_tab: 0,
            sidebar_width: 316.0,
            changes_sort: ChangesSort::Path,
            changes_tree_view: false,
            branch_filter: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoAuthor {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub repos: Vec<String>,
}

/// Remembered preference for the "PR merged: delete branch" dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterMergeChoice {
    Keep,
    DeleteLocal,
    DeleteRemote,
    DeleteBoth,
}

impl AfterMergeChoice {
    pub fn from_flags(del_local: bool, del_remote: bool) -> Self {
        match (del_local, del_remote) {
            (true, true) => Self::DeleteBoth,
            (true, false) => Self::DeleteLocal,
            (false, true) => Self::DeleteRemote,
            (false, false) => Self::Keep,
        }
    }

    pub fn flags(self) -> (bool, bool) {
        match self {
            Self::Keep => (false, false),
            Self::DeleteLocal => (true, false),
            Self::DeleteRemote => (false, true),
            Self::DeleteBoth => (true, true),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => "Keep",
            Self::DeleteLocal => "Local",
            Self::DeleteRemote => "Remote",
            Self::DeleteBoth => "Both",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomCommand {
    pub name: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub recent_repos: Vec<String>,
    pub pinned_repos: Vec<String>,
    pub recent_branches: HashMap<String, Vec<String>>,
    pub last_repo: Option<String>,
    pub dark_mode: bool,
    pub theme_mode: ThemeMode,
    pub accent_color: AccentColor,
    pub repo_aliases: HashMap<String, String>,
    pub repo_accents: HashMap<String, AccentColor>,
    pub repo_accounts: HashMap<String, String>,
    pub custom_commands: Vec<CustomCommand>,
    pub accounts: Vec<GitAccount>,
    pub active_account_id: Option<String>,
    pub protected_branches: Vec<String>,
    pub editor: String,
    pub terminal: String,
    pub auto_fetch_enabled: bool,
    pub auto_fetch_interval_secs: u64,
    pub commit_template: String,
    pub saved_coauthors: Vec<CoAuthor>,
    pub recent_commit_messages: Vec<String>,
    pub commit_drafts: HashMap<String, (String, String)>,
    pub workspaces: Vec<Workspace>,
    pub ui_mode: UiMode,
    pub diff_font_size: f32,
    pub recent_palette_actions: Vec<String>,
    pub dismissed_confirms: Vec<String>,
    pub after_merge_choice: Option<AfterMergeChoice>,
    pub commit_files_height: f32,
    pub commit_files_width: f32,
    pub commit_files_side_by_side: bool,
    pub http_proxy: String,
    pub ca_bundle_path: String,
    pub compact_density: bool,
    pub sidebar_width: f32,
    pub diff_split: bool,
    pub diff_word_wrap: bool,
    pub diff_show_whitespace: bool,
    pub diff_highlight_style: DiffHighlightStyle,
    pub pr_list_collapsed: bool,
    pub changes_tree_view: bool,
    pub changes_sort: ChangesSort,
    pub tooltip_mode: TooltipMode,
    pub ui_zoom: f32,
    pub window_width: f32,
    pub window_height: f32,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub tour_completed: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub telemetry_enabled: bool,
    pub start_with_windows: bool,
    pub system_tray_enabled: bool,
    pub single_instance: bool,
    pub custom_shortcuts: HashMap<String, String>,
    pub open_repo_tabs: Vec<String>,
    pub repo_ui_states: HashMap<String, RepoUiState>,
    pub ai: crate::ai::AiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            recent_repos: Vec::new(),
            pinned_repos: Vec::new(),
            recent_branches: HashMap::new(),
            last_repo: None,
            dark_mode: true,
            theme_mode: ThemeMode::Dark,
            accent_color: AccentColor::Blue,
            repo_aliases: HashMap::new(),
            repo_accents: HashMap::new(),
            repo_accounts: HashMap::new(),
            custom_commands: Vec::new(),
            accounts: Vec::new(),
            active_account_id: None,
            protected_branches: vec!["main".to_string(), "master".to_string()],
            editor: "code".to_string(),
            terminal: "powershell".to_string(),
            auto_fetch_enabled: false,
            auto_fetch_interval_secs: 300,
            commit_template: String::new(),
            saved_coauthors: Vec::new(),
            recent_commit_messages: Vec::new(),
            commit_drafts: HashMap::new(),
            workspaces: Vec::new(),
            ui_mode: UiMode::Standard,
            diff_font_size: 12.5,
            recent_palette_actions: Vec::new(),
            dismissed_confirms: Vec::new(),
            after_merge_choice: None,
            commit_files_height: 140.0,
            commit_files_width: 300.0,
            commit_files_side_by_side: false,
            http_proxy: String::new(),
            ca_bundle_path: String::new(),
            compact_density: false,
            sidebar_width: 316.0,
            diff_split: false,
            diff_word_wrap: false,
            diff_show_whitespace: false,
            diff_highlight_style: DiffHighlightStyle::WordOnly,
            pr_list_collapsed: false,
            changes_tree_view: false,
            changes_sort: ChangesSort::Path,
            tooltip_mode: TooltipMode::Detailed,
            ui_zoom: 1.0,
            window_width: 1200.0,
            window_height: 720.0,
            window_x: None,
            window_y: None,
            tour_completed: false,
            high_contrast: false,
            reduced_motion: false,
            telemetry_enabled: false,
            start_with_windows: false,
            system_tray_enabled: false,
            single_instance: true,
            custom_shortcuts: HashMap::new(),
            open_repo_tabs: Vec::new(),
            repo_ui_states: HashMap::new(),
            ai: crate::ai::AiConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                return PathBuf::from(appdata).join("OxideGit").join("config.json");
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join(".config")
                    .join("oxide-git")
                    .join("config.json");
            }
        }
        PathBuf::from("oxide-git-config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(s) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&s) {
                return cfg;
            }
        }
        // DATA-04: fall back to .bak if config.json was interrupted mid-write on crash.
        let bak = path.with_extension("json.bak");
        std::fs::read_to_string(&bak)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Typed `OxideResult` variant of [`AppConfig::save`] (ARCH-04 migration).
    pub fn save_typed(&self) -> crate::error::OxideResult<()> {
        let p = Self::config_path();
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| {
            crate::error::OxideError::Config(format!("Failed serializing config: {e}"))
        })?;
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, &body)?;
        if p.exists() {
            let bak = p.with_extension("json.bak");
            let _ = std::fs::copy(&p, &bak);
        }
        std::fs::rename(&tmp, &p)?;
        Ok(())
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_string_pretty(self) else {
            return;
        };
        let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
        if std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(json.as_bytes())?;
                f.sync_all()
            })
            .is_err()
        {
            let _ = std::fs::remove_file(&tmp);
            return;
        }
        if path.is_file() {
            let _ = std::fs::copy(&path, path.with_extension("json.bak"));
        }
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    /// Resolves effective dark/light theme from `theme_mode` (supports Windows System theme).
    pub fn resolve_dark_mode(&self) -> bool {
        match self.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => detect_system_dark_mode(),
        }
    }

    pub fn record_repo(&mut self, path: &Path) {
        let s = path.to_string_lossy().replace('\\', "/");
        self.recent_repos.retain(|p| p != &s);
        self.recent_repos.insert(0, s.clone());
        self.recent_repos.truncate(MAX_RECENT_REPOS);
        self.last_repo = Some(s);
        self.save();
    }

    /// Resolves the effective accent color for `repo`, falling back to global `accent_color`.
    pub fn effective_accent_for_repo(&self, repo: Option<&Path>) -> AccentColor {
        if let Some(p) = repo {
            let key = p.to_string_lossy().replace('\\', "/");
            if let Some(&ov) = self.repo_accents.get(&key) {
                return ov;
            }
        }
        self.accent_color
    }

    pub fn set_repo_accent(&mut self, repo: &Path, accent: Option<AccentColor>) {
        let key = repo.to_string_lossy().replace('\\', "/");
        match accent {
            Some(ac) => {
                self.repo_accents.insert(key, ac);
            }
            None => {
                self.repo_accents.remove(&key);
            }
        }
        self.save();
    }

    pub fn remove_repo(&mut self, path: &str) {
        self.recent_repos.retain(|p| p != path);
        self.repo_aliases.remove(path);
        self.repo_accents.remove(path);
        self.repo_accounts.remove(path);
        if self.last_repo.as_deref() == Some(path) {
            self.last_repo = self.recent_repos.first().cloned();
        }
        self.save();
    }

    pub fn repo_display_name(&self, path: &Path) -> String {
        let key = path.to_string_lossy().replace('\\', "/");
        if let Some(alias) = self.repo_aliases.get(&key) {
            if !alias.trim().is_empty() {
                return alias.clone();
            }
        }
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(key)
    }

    pub fn active_account(&self) -> Option<&GitAccount> {
        self.active_account_id
            .as_deref()
            .and_then(|id| self.accounts.iter().find(|a| a.id == id))
            .or_else(|| self.accounts.first())
    }

    pub fn account_for_host(&self, host: &str) -> Option<&GitAccount> {
        let target = crate::github::normalize_host(host);
        if let Some(active) = self.active_account() {
            if active.normalized_host() == target {
                return Some(active);
            }
        }
        self.accounts.iter().find(|a| a.normalized_host() == target)
    }

    pub fn bind_account_to_repo(&mut self, repo_path: &Path, account_id: &str) {
        let key = repo_path.to_string_lossy().replace('\\', "/");
        self.repo_accounts.insert(key, account_id.to_string());
        self.save();
    }

    pub fn bound_account_for_repo(&self, repo_path: &Path) -> Option<&GitAccount> {
        let key = repo_path.to_string_lossy().replace('\\', "/");
        let id = self.repo_accounts.get(&key)?;
        self.accounts.iter().find(|a| &a.id == id)
    }

    pub fn account_for_repo(&self, repo_path: Option<&Path>, host: &str) -> Option<&GitAccount> {
        if let Some(repo) = repo_path {
            if let Some(acc) = self.bound_account_for_repo(repo) {
                return Some(acc);
            }
        }
        self.account_for_host(host)
    }

    pub fn is_protected_branch(&self, branch: &str) -> bool {
        self.protected_branches.iter().any(|b| b == branch)
    }

    pub fn is_repo_pinned(&self, path: &str) -> bool {
        let norm = path.replace('\\', "/");
        self.pinned_repos.iter().any(|p| p == &norm)
    }

    pub fn toggle_pin_repo(&mut self, path: &str) -> bool {
        let norm = path.replace('\\', "/");
        if let Some(pos) = self.pinned_repos.iter().position(|p| p == &norm) {
            self.pinned_repos.remove(pos);
            self.save();
            false
        } else {
            self.pinned_repos.insert(0, norm);
            self.save();
            true
        }
    }

    pub fn record_branch(&mut self, repo_path: &Path, branch: &str) {
        if branch.is_empty() || branch == "HEAD" {
            return;
        }
        let key = repo_path.to_string_lossy().replace('\\', "/");
        let list = self.recent_branches.entry(key).or_default();
        list.retain(|b| b != branch);
        list.insert(0, branch.to_string());
        list.truncate(8);
        self.save();
    }
}

/// Queries Windows personalization setting `AppsUseLightTheme` (defaults to dark mode on failure).
pub fn detect_system_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(o) = out {
            let s = String::from_utf8_lossy(&o.stdout);
            if s.contains("0x1") {
                return false;
            }
            if s.contains("0x0") {
                return true;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{AfterMergeChoice, AppConfig, TooltipMode};

    #[test]
    fn config_roundtrip_preserves_new_fields() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.telemetry_enabled);
        cfg.window_width = 1440.0;
        cfg.window_height = 900.0;
        cfg.window_x = Some(120.0);
        cfg.window_y = Some(80.0);
        cfg.tour_completed = true;
        cfg.high_contrast = true;
        cfg.reduced_motion = true;
        cfg.open_repo_tabs = vec!["C:/repo/a".to_string(), "C:/repo/b".to_string()];
        cfg.tooltip_mode = TooltipMode::Short;
        cfg.after_merge_choice = Some(AfterMergeChoice::Keep);

        let json = serde_json::to_string(&cfg).expect("serialize");
        let back: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.window_width, 1440.0);
        assert_eq!(back.window_height, 900.0);
        assert_eq!(back.window_x, Some(120.0));
        assert_eq!(back.window_y, Some(80.0));
        assert!(back.tour_completed);
        assert!(back.high_contrast);
        assert!(back.reduced_motion);
        assert!(!back.telemetry_enabled);
        assert_eq!(back.open_repo_tabs.len(), 2);
        assert_eq!(back.tooltip_mode, TooltipMode::Short);
        assert_eq!(back.after_merge_choice, Some(AfterMergeChoice::Keep));
        assert_eq!(
            AfterMergeChoice::from_flags(false, false),
            AfterMergeChoice::Keep
        );
        assert_eq!(
            AfterMergeChoice::from_flags(true, false),
            AfterMergeChoice::DeleteLocal
        );
        assert_eq!(
            AfterMergeChoice::from_flags(false, true),
            AfterMergeChoice::DeleteRemote
        );
        assert_eq!(
            AfterMergeChoice::from_flags(true, true),
            AfterMergeChoice::DeleteBoth
        );
    }
}
