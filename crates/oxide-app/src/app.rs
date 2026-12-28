use crate::dialog::{
    DialogKind, DialogShellProps, DialogSize, DialogTone, dialog_affected_items_box, dialog_scrim,
    initial_focus_is_safe, palette_scrim, render_dialog_shell_w, render_dialog_shell_with_focus,
};
use crate::diff_view::{
    DiffDisplayRow, HunkActions, build_diff_rows, diff_row_height, render_diff_empty_state,
    render_diff_hscroll_bar, render_diff_mode_toggle, render_diff_row_element_hscroll,
    render_diff_scroll_markers, render_split_column_header, render_wrapped_diff_row,
};
use crate::history_view::{
    CommitFileDisplayItem, avatar_colors, build_commit_file_items, gutter_width, ref_badge_colors,
    render_graph_gutter, render_ref_badge_label,
};
use crate::icons::icon;
use crate::refresh::{
    self, OptimisticPrRollback, RateLimitState, RefreshScope, WriteAction, invalidation_for,
    is_fresh_generation,
};
use crate::settings_registry::{SETTINGS_REGISTRY, SettingsCategory};
use crate::settings_view::{
    segmented_group, segmented_opt, settings_action_card, settings_row, settings_section_header,
    settings_toggle,
};
use crate::text_input::{TextInput, TextInputEvent};
use crate::theme::{
    FONT_LG, FONT_MD, FONT_SM, FONT_XS, Palette, R_LG, R_MD, R_SM, SPACE_1, SPACE_2, SPACE_3,
    TRANSPARENT,
};
use crate::tooltips::{self, TooltipContext, TooltipId};
use crate::ui_kit::{danger_btn, icon_btn, pill_badge, primary_btn, secondary_btn};
use gpui::{
    Context, Entity, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    ObjectFit, PathPromptOptions, Pixels, Point, Render, ScrollStrategy, UniformListScrollHandle,
    Window, div, img, prelude::*, px, rgb, rgba, uniform_list,
};
use oxide_core::accounts::{self, DetectedIdentity, GitAccount};
use oxide_core::config::{
    AccentColor, AfterMergeChoice, AppConfig, ChangesSort, CoAuthor, RepoUiState, ThemeMode,
    TooltipMode, UiMode, Workspace,
};
use oxide_core::git_ops;
use oxide_core::github::{
    self, CheckStatus, GitHubRemote, GitHubRepo, MergeMethod, PrChangedFile, PrCommitItem,
    PrMergeDetail, PrTimelineItem, PullRequest, RepoMergeSettings, WorkflowRun,
};
use oxide_core::graph::{GraphBuilder, GraphRow, compute_graph};
use oxide_core::highlight::{Lang, TokenKind, split_display_path, tokenize_line};
use oxide_core::mem::process_memory_mb;
use oxide_core::models::{
    ActiveGitOp, BlameLine, BranchInfo, CommitDetail, CommitFileStat, CommitRow, ConflictFile,
    FileDiff, FileEntry, FileStatusKind, RefBadgeKind, ReflogEntry, RemoteInfo, RepoSnapshot,
    RepoStatus, StashEntry, SubmoduleInfo, TagInfo, UndoneCommit, WorktreeInfo, branch_sort_key,
    format_count, format_relative_time, repo_has_remote,
};
use oxide_core::service::{
    check_commit_typos, detect_large_staged_files, detect_likely_secret_labels,
    detect_likely_secret_paths, explain_git_error, filter_files_smart, is_auth_or_not_found_error,
    prefill_summary_from_branch, restore_discard_backup, save_discard_backup,
};
use oxide_core::timing::TimingLog;
use oxide_core::watcher::{RepoWatcher, WatchUpdate, start_repo_watcher};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Changes,
    History,
    Stashes,
    Prs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePopover {
    None,
    Repo,
    Branch,
    SyncMenu,
    Tools,
    Ai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchesSubTab {
    Branches,
    Stashes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitPaneMax {
    None,
    Files,
    Diff,
}

const LARGE_COMMIT_FILES_THRESHOLD: usize = 100;
const LARGE_COMMIT_LINES_THRESHOLD: usize = 10_000;
const LARGE_FILE_DIFF_THRESHOLD: usize = 2_000;
const DEFAULT_COMMIT_FILES_HEIGHT: f32 = 140.0;
const DEFAULT_COMMIT_FILES_WIDTH: f32 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountsTab {
    Browser,
    Saved,
    Pat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrDetailTab {
    Files,
    Conversation,
    Commits,
    Checks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Repo,
}

#[derive(Debug, Clone)]
pub enum BulkConfirmAction {
    DropStashes {
        refs: Vec<String>,
    },
    DeleteTags {
        tags: Vec<String>,
    },
    ForceUpdateBranch {
        target: String,
        source: String,
        orig_ref: String,
    },
}

#[derive(Debug, Clone)]
pub enum Modal {
    CommandPalette,
    Accounts,
    Clone,
    NewRepo,
    NewBranch,
    AuthError {
        raw_error: String,
        host: String,
        remote_url: String,
        auth_used: String,
    },
    ConfirmDiscard(FileEntry),
    ConfirmDiscardBulk {
        entries: Vec<FileEntry>,
    },
    ConfirmForcePush,
    DeleteBranchOptions {
        name: String,
        local_exists: bool,
        remote_exists: bool,
        is_current: bool,
        is_default: bool,
        is_protected: bool,
        unmerged_commits: usize,
        del_local: bool,
        del_remote: bool,
    },
    ConfirmRemoveAccount {
        id: String,
        label: String,
    },
    ConfirmUndoCommit,
    ConfirmSwitchDirty {
        target_branch: String,
    },
    CreateTag {
        target_hash: String,
        target_short: String,
    },
    CreateBranchAt {
        target_hash: String,
        target_short: String,
    },
    ConfirmCheckoutCommit {
        hash: String,
        short_hash: String,
        subject: String,
    },
    ConfirmCherryPick {
        hash: String,
        short_hash: String,
        subject: String,
    },
    ConfirmRevert {
        hash: String,
        short_hash: String,
        subject: String,
    },
    ConfirmReset {
        hash: String,
        short_hash: String,
        subject: String,
        hard: bool,
    },
    Blame {
        path: String,
        lines: Vec<BlameLine>,
        loading: bool,
        error: Option<String>,
    },
    FileHistory {
        path: String,
        commits: Vec<CommitRow>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmStashDrop {
        reference: String,
        message: String,
    },
    ConfirmStashClearAll,
    StashRename {
        reference: String,
    },
    StashBranch {
        reference: String,
        message: String,
    },
    Tags {
        tags: Vec<TagInfo>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmDeleteTag {
        name: String,
    },
    Worktrees {
        list: Vec<WorktreeInfo>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmRemoveWorktree {
        path: String,
        branch: String,
    },
    Reflog {
        entries: Vec<ReflogEntry>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmAbortOp(ActiveGitOp),
    ConfirmAcceptAllConflicts {
        path: String,
        mode: &'static str,
        count: usize,
    },
    ConfirmContinueOp {
        op: ActiveGitOp,
        files: Vec<String>,
    },
    ConfirmDiscardHunk {
        path: String,
        hunk_idx: usize,
        patch: String,
    },
    RenameBranch {
        current: String,
    },
    MergeBranch {
        no_ff: bool,
        squash: bool,
    },
    RebaseBranch,
    SquashLastN {
        n: usize,
    },
    CompareBranches {
        base: String,
        compare: String,
        commits: Vec<CommitRow>,
        files: Vec<CommitFileStat>,
        loading: bool,
        error: Option<String>,
    },
    Workspaces,
    FixMistake,
    ShortcutCheatSheet,
    ReportProblem,
    ConfirmRemoveIndexLock {
        age_secs: u64,
    },
    ConfirmRemoveRemote {
        name: String,
    },
    ConfirmBulkAction {
        title: String,
        description: String,
        confirm_label: String,
        action: BulkConfirmAction,
    },
    BranchCleanup {
        items: Vec<git_ops::CleanupBranch>,
        selected: HashSet<String>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmBranchCleanup {
        branches: Vec<String>,
    },
    InteractiveRebase {
        base_ref: String,
        entries: Vec<git_ops::RebaseTodoEntry>,
        count: usize,
        loading: bool,
        error: Option<String>,
    },
    ConfirmInteractiveRebase {
        base_ref: String,
        entries: Vec<git_ops::RebaseTodoEntry>,
    },
    MergePr {
        pr_number: u64,
        title: String,
        head_ref: String,
        base_ref: String,
        method: MergeMethod,
        merge_state: Option<String>,
    },
    AfterMergeCleanup {
        pr_number: u64,
        head_ref: String,
        base_ref: String,
        is_default: bool,
        is_protected: bool,
        is_fork: bool,
        is_checked_out: bool,
        local_exists: bool,
        remote_exists: bool,
        unmerged_commits: usize,
    },
    CreatePr {
        head_ref: String,
        draft: bool,
    },
    ConfirmClosePr {
        pr_number: u64,
        title: String,
    },
    ReviewPr {
        pr_number: u64,
    },
    EditPr {
        pr_number: u64,
    },
    CherryPickSideBySide,
    CleanFiles {
        include_ignored: bool,
        files: Vec<String>,
        loading: bool,
        error: Option<String>,
    },
    ConfirmRestoreFile {
        hash: String,
        path: String,
    },
    CommitHookFailed {
        summary: String,
        desc: String,
        amend: bool,
        push_after: bool,
        output: String,
    },
    Insights {
        data: Option<git_ops::RepoInsights>,
        loading: bool,
        error: Option<String>,
    },
    Bisect {
        status: git_ops::BisectStatus,
        good_ref: String,
        last_output: Option<String>,
    },
    CodeSearch {
        query: String,
        hits: Vec<git_ops::CodeSearchHit>,
        loading: bool,
        error: Option<String>,
    },
    SshSigning {
        status: git_ops::SshSigningStatus,
    },
    GitConfig {
        entries: Vec<(String, String)>,
        aliases: Vec<(String, String)>,
    },
    Releases {
        items: Vec<github::GitHubRelease>,
        loading: bool,
        error: Option<String>,
    },
    Issues {
        items: Vec<github::GitHubIssue>,
        loading: bool,
        error: Option<String>,
    },
    FinishFeature,
    Notifications,
    About,
    WhatsNew,
    FirstRunTour {
        step: u8,
    },
    UndoTimeline,
    Backport,
    BranchDiff {
        base: String,
        head: String,
    },
    FilePreview {
        rel_path: String,
        content: String,
    },
    AiResult {
        title: String,
        subtitle: String,
        content: String,
        pr_number: Option<u64>,
        error_actions: Vec<oxide_core::ai::SafeErrorAction>,
        is_review: bool,
    },
    AiConfirmPostPrComment {
        pr_number: u64,
        body: String,
    },
    AiSplitCommits {
        groups: Vec<oxide_core::ai::CommitGroup>,
    },
    AiAsk {
        context_label: String,
        context_text: String,
        show_prompt_preview: bool,
    },
    AiSetupRequired {
        feature: String,
    },
    RemoveFilesFromCommit {
        commit_hash: String,
        commit_short: String,
        paths: Vec<String>,
        is_head: bool,
        amend_head: bool,
        keep_in_worktree: bool,
        source_label: String,
    },
    SecurityAlerts {
        items: Vec<github::SecurityAlert>,
        loading: bool,
        error: Option<String>,
    },
    Actions {
        runs: Vec<WorkflowRun>,
        loading: bool,
        error: Option<String>,
    },
    SubmodulesLfs {
        submodules: Vec<SubmoduleInfo>,
        has_lfs: bool,
        loading: bool,
        error: Option<String>,
    },
    TimeMachine,
    MissionControl,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConflictBlockChoice {
    Unresolved,
    Ours,
    Theirs,
    Both,
    Manual,
}

#[derive(Debug, Clone)]
enum CtxMenu {
    File {
        entry: FileEntry,
        pos: Point<Pixels>,
    },
    Branch {
        branch: BranchInfo,
        pos: Point<Pixels>,
    },
    Repo {
        path: String,
        pos: Point<Pixels>,
    },
    Pr {
        pr: PullRequest,
        pos: Point<Pixels>,
    },
}

#[derive(Debug, Clone)]
enum FileListItem {
    ConflictsHeader {
        count: usize,
        resolved_count: usize,
        collapsed: bool,
    },
    Header {
        staged: bool,
        count: usize,
        collapsed: bool,
    },
    FolderHeader {
        staged: bool,
        folder: String,
        count: usize,
        collapsed: bool,
    },
    Row(FileEntry),
}

enum WorkerEvent {
    Snapshot(PathBuf, Result<RepoSnapshot, String>, f64),
    IncrementalStatus {
        paths: Vec<String>,
        staged: Vec<FileEntry>,
        unstaged: Vec<FileEntry>,
        elapsed_ms: f64,
    },
    DiffLoaded(
        u64,
        String,
        Result<FileDiff, String>,
        Option<&'static str>,
        Option<&'static str>,
    ),
    BranchCleanupLoaded(Result<Vec<git_ops::CleanupBranch>, String>),
    CleanPreviewLoaded(bool, Result<Vec<String>, String>),
    CommitFailed {
        summary: String,
        desc: String,
        amend: bool,
        push_after: bool,
        error: String,
    },
    PickaxeLoaded(String, Result<Vec<String>, String>),
    InsightsLoaded(Result<git_ops::RepoInsights, String>),
    BisectUpdated(git_ops::BisectStatus, Option<Result<String, String>>),
    CodeSearchLoaded(String, Result<Vec<git_ops::CodeSearchHit>, String>),
    ReleasesLoaded(Result<Vec<github::GitHubRelease>, String>),
    IssuesLoaded(Result<Vec<github::GitHubIssue>, String>),
    SecurityAlertsLoaded(Result<Vec<github::SecurityAlert>, String>),
    RebaseCommitsLoaded(Result<(String, Vec<git_ops::RebaseTodoEntry>), String>),
    DeviceFlowStarted(Result<(String, String, String, String, String, u64), String>),
    DeviceFlowDone(Result<(String, String, String), String>),
    RepoWarningsLoaded(Vec<String>),
    RepoExtrasLoaded(bool, usize),
    ConflictRadarLoaded(PathBuf, Vec<oxide_core::conflict_radar::PrPatchRange>),
    PreviewDocBadgeLoaded {
        path: String,
        badge: Option<(String, String, String)>,
    },
    ExplorerStatusLoaded(bool),
    StartupRepoRootDiscovered(PathBuf),
    BranchDiffLoaded {
        req_gen: u64,
        commits: Vec<(String, String)>,
        paths: Vec<String>,
    },
    ImageDiffPairLoaded {
        key: String,
        before_path: Option<PathBuf>,
        after_path: Option<PathBuf>,
        before_bytes: Option<u64>,
        after_bytes: Option<u64>,
    },
    HistoryReset(u64),
    HistoryPage(u64, Vec<CommitRow>),
    HistoryDone(u64, usize, f64),
    HistoryError(u64, String),
    GraphComputed(u64, Vec<GraphRow>, usize),
    CommitDetailLoaded(u64, Result<CommitDetail, String>, f64),
    CommitDiffLoaded(u64, Result<FileDiff, String>),
    BlameLoaded(String, Result<Vec<BlameLine>, String>),
    FileHistoryLoaded(String, Result<Vec<CommitRow>, String>),
    StashFilesLoaded(u64, String, Vec<CommitFileStat>),
    StashDiffLoaded(u64, Result<FileDiff, String>),
    TagsLoaded(Result<Vec<TagInfo>, String>),
    WorktreesLoaded(Result<Vec<WorktreeInfo>, String>),
    ReflogLoaded(Result<Vec<ReflogEntry>, String>),
    PrsLoaded(u64, Result<Vec<PullRequest>, String>),
    PrFilesLoaded(u64, Result<Vec<PrChangedFile>, String>),
    PrDetailLoaded(u64, Result<(PrMergeDetail, RepoMergeSettings), String>),
    PrConversationLoaded(u64, Result<Vec<PrTimelineItem>, String>),
    PrCommitsLoaded(u64, Result<Vec<PrCommitItem>, String>),
    PrInlineCommentsLoaded(u64, Result<Vec<github::PrReviewComment>, String>),
    AiCommitSuggested(Result<(String, String, oxide_core::AiReply), String>),
    AiPrDrafted(Result<(String, String, oxide_core::AiReply), String>),
    AiConflictDrafted {
        block_idx: usize,
        explain_only: bool,
        result: Result<oxide_core::AiReply, String>,
    },
    AiSettingsTestDone(Result<String, String>),
    AiLocalDetected {
        probes: Vec<oxide_core::LocalAiProbe>,
        manual: bool,
    },
    AiClisScanned {
        clis: Vec<String>,
        manual: bool,
    },
    AiModelsFetched {
        generation: u64,
        result: Result<Vec<String>, String>,
    },
    AiStreamChunk {
        title: String,
        chunk: String,
    },
    AiSplitCommitsLoaded(Result<Vec<oxide_core::ai::CommitGroup>, String>),
    AiNlActionMatched(Result<Option<String>, String>),
    AiTextResult {
        title: String,
        subtitle: String,
        pr_number: Option<u64>,
        error_actions: Vec<oxide_core::ai::SafeErrorAction>,
        is_review: bool,
        result: Result<oxide_core::AiReply, String>,
    },
    AiHistoryFilter(Result<(String, oxide_core::AiReply), String>),
    PrMetaLoaded {
        req_gen: u64,
        labels: Vec<String>,
        reviewers: Vec<String>,
        assignees: Vec<String>,
    },
    PrChecksLoaded {
        req_gen: u64,
        runs: Vec<github::PrCheckRun>,
    },
    PrReviewAccepted,
    CherryPickCompareLoaded(u64, Result<git_ops::CherryPickCompareData, String>),
    CherryPickMetaLoaded {
        req_id: u64,
        ahead: usize,
        behind: usize,
        matched_shas: HashSet<String>,
    },
    CherryPickBatchDone {
        target_branch: String,
        orig_sha: String,
        applied: Vec<String>,
        res: Result<(), String>,
    },
    PrMerged {
        pr_number: u64,
        head_ref: String,
        base_ref: String,
        res: Result<(), String>,
    },
    ActionsLoaded(Result<Vec<WorkflowRun>, String>),
    PreflightLoaded(String, Result<git_ops::MergePreflight, String>),
    TimeMachineLoaded(Vec<git_ops::TimeMachineItem>),
    MissionControlLoaded(Vec<git_ops::RepoOverview>),
    MissionControlRepoUpdated(git_ops::RepoOverview),
    SubmodulesLfsLoaded(Vec<SubmoduleInfo>, bool),
    BranchCompareLoaded {
        base: String,
        compare: String,
        res: Result<(Vec<CommitRow>, Vec<CommitFileStat>), String>,
    },
    ConflictLoaded(String, Result<ConflictFile, String>, f64),
    CommitUndone(Result<UndoneCommit, String>),
    HeadMessageLoaded(Result<(String, String), String>),
    DetectedId(DetectedIdentity),
    GitHubRepos(Result<Vec<GitHubRepo>, String>),
    GcmLoginDone {
        host: String,
        before: Vec<String>,
        result: Result<Vec<String>, String>,
        bind_repo: bool,
        retry_fetch: bool,
    },
    ActionDone {
        message: String,
        refresh: RefreshScope,
        optimistic_id: Option<u64>,
        clear_commit: bool,
        open_path: Option<PathBuf>,
    },
    BranchDeletedToast {
        message: String,
        repo: PathBuf,
        branch: String,
        sha: String,
    },
    ActionError {
        error: String,
        optimistic_id: Option<u64>,
    },
    DiscardBackupReady {
        repo: PathBuf,
        rel_path: String,
        backup: PathBuf,
    },
    Error(String),
    WatchEvent(WatchUpdate),
}

#[derive(Debug, Clone)]
enum UndoAction {
    RestoreDiscard {
        repo: PathBuf,
        rel_path: String,
        backup: PathBuf,
    },
    ToggleStage {
        entry: FileEntry,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

impl ToastKind {
    fn icon(self) -> &'static str {
        match self {
            ToastKind::Success => "icons/check-circle.svg",
            ToastKind::Info => "icons/bell.svg",
            ToastKind::Warning => "icons/alert.svg",
            ToastKind::Error => "icons/alert.svg",
        }
    }

    fn label(self) -> &'static str {
        match self {
            ToastKind::Success => "Done",
            ToastKind::Info => "Info",
            ToastKind::Warning => "Warning",
            ToastKind::Error => "Error",
        }
    }

    fn accent(self, p: &Palette) -> u32 {
        match self {
            ToastKind::Success => p.add_fg,
            ToastKind::Info => p.accent,
            ToastKind::Warning => p.mod_fg,
            ToastKind::Error => p.del_fg,
        }
    }

    fn auto_dismiss_ms(self, has_actions: bool) -> Option<u64> {
        match self {
            ToastKind::Error => None,
            ToastKind::Warning => Some(6000),
            ToastKind::Success => Some(if has_actions { 6500 } else { 3500 }),
            ToastKind::Info => Some(if has_actions { 6500 } else { 4000 }),
        }
    }
}

#[derive(Debug, Clone)]
enum ToastAction {
    Undo(UndoAction),
    RestoreBranch {
        repo: PathBuf,
        branch: String,
        sha: String,
    },
    Pull,
    ViewChanges,
    RetryFetch,
    CopyDetails,
}

#[derive(Debug, Clone)]
struct Toast {
    id: u64,
    kind: ToastKind,
    message: String,
    detail: Option<String>,
    repeat_count: u32,
    actions: Vec<ToastAction>,
    shown_at: Instant,
}

#[derive(Debug, Clone)]
struct NotifEntry {
    ts: i64,
    kind: ToastKind,
    message: String,
    detail: Option<String>,
    repeat_count: u32,
    actions: Vec<ToastAction>,
}

#[derive(Clone)]
enum PaletteAction {
    SwitchTab(ActiveTab),
    OpenRepo,
    CloneRepo,
    NewRepo,
    NewBranch,
    RenameBranch,
    MergeBranch,
    RebaseBranch,
    Fetch,
    Pull,
    PullRebase,
    Push,
    PushTags,
    ForcePush,
    Refresh,
    ToggleSplit,
    ToggleTheme,
    CopyBranchName,
    CopyRemoteUrl,
    CopyCurrentFileRel,
    CopyCurrentFileFull,
    CopyCurrentFileName,
    CopyCurrentDiffPatch,
    OpenCurrentBranchGitHub,
    OpenCurrentFileGitHub,
    IgnoreCurrentFile,
    IgnoreCurrentExt,
    IgnoreCurrentFolder,
    CommitAndPush,
    PrefillFromBranch,
    RestoreLastDiscard,
    CheckIndexLock,
    OpenBranchCleanup,
    OpenInteractiveRebase,
    OpenCreatePr,
    CopyPrLink,
    CopyPrCheckoutCmd,
    QuickStash,
    OpenCherryPickView,
    ToggleDiffWordWrap,
    ToggleChangesTreeView,
    OpenFileAtLine,
    OpenCleanFiles,
    HistoryGoToHead,
    OpenInsights,
    OpenBisect,
    ExportHeadPatch,
    ExportHeadZip,
    OpenCodeSearch,
    OpenSshSigning,
    OpenGitConfig,
    OpenReleases,
    OpenIssues,
    OpenFinishFeature,
    OpenInNewWindow,
    ZoomReset,
    SelectAllVisibleFiles,
    ClearFileSelection,
    StageSelectedFiles,
    UnstageSelectedFiles,
    DiscardSelectedFiles,
    StashSelectedFiles,
    CopySelectedPaths,
    OpenAbout,
    OpenWhatsNew,
    OpenFirstRunTour,
    OpenUndoTimeline,
    OpenBackport,
    OpenBranchDiff,
    OpenSecurityAlerts,
    ToggleTimings,
    OpenAccounts,
    OpenTags,
    OpenWorktrees,
    OpenReflog,
    OpenActions,
    OpenSubmodulesLfs,
    OpenWorkspaces,
    OpenSquash,
    OpenCompareBranches,
    ToggleHistoryAllBranches,
    OpenSettings,
    OpenFixMistake,
    OpenShortcutSheet,
    OpenReportProblem,
    OpenBranchesSubTab(BranchesSubTab),
    JumpToCommitHash(String),
    SelectPrNumber(u64),
    OpenFilePath(String),
    SetUiMode(UiMode),
    ResetDismissedConfirms,
    OpenInTerminal,
    ViewOnGitHub,
    Checkout(String),
    SwitchRecent(String),
    RunCustomCommand(usize),
    Registered(&'static str),
}

pub struct OxideGitApp {
    config: AppConfig,
    palette: Palette,
    timing: TimingLog,

    // Repo & Git state
    repo_path: Option<PathBuf>,
    status: RepoStatus,
    branches: Vec<BranchInfo>,
    remotes: Vec<RemoteInfo>,
    stashes: Vec<StashEntry>,
    stash_include_untracked: bool,
    stash_keep_index: bool,
    stash_staged_only: bool,
    selected_stash_ref: Option<String>,
    stash_files: Vec<CommitFileStat>,
    stash_files_loading: bool,
    selected_stash_file: Option<String>,
    selected_stash_diff: Option<FileDiff>,
    stash_diff_rows: Vec<DiffDisplayRow>,
    stash_diff_lang: Lang,
    stash_collapsed_hunks: HashSet<usize>,
    pr_collapsed_hunks: HashSet<usize>,
    stash_diff_loading: bool,
    stash_diff_error: Option<String>,
    hovered_stash_ref: Option<String>,
    hovered_stash_file: Option<String>,
    stash_files_req_gen: Arc<AtomicU64>,
    stash_diff_req_gen: Arc<AtomicU64>,
    local_name: String,
    local_email: String,
    github_remote: Option<GitHubRemote>,
    last_refresh_at: Option<i64>,
    _watcher: Option<RepoWatcher>,

    // Changes list state (grouped Staged + Unstaged, collapsible, hover actions, resizable)
    sidebar_width: f32,
    resizing_sidebar: bool,
    staged_collapsed: bool,
    unstaged_collapsed: bool,
    conflicts_collapsed: bool,
    hovered_file_key: Option<String>,
    selected_file_keys: HashSet<String>,
    file_select_anchor: Option<usize>,
    tooltip_active: Option<(TooltipId, String, Instant, bool)>,
    tooltip_pos: Point<Pixels>,
    notifications: Vec<NotifEntry>,
    unread_notif_count: usize,
    next_toast_id: u64,
    toast_hovered_id: Option<u64>,
    win_focused: bool,
    toast_stack: Vec<Toast>,
    deleted_branches_stack: Vec<(PathBuf, String, String)>,
    code_search_at_head: bool,
    code_search_ref: String,
    cp_stacked: bool,
    is_offline: bool,
    queued_push: bool,
    history_max_age_days: Option<u64>,
    history_mine_only: bool,
    pr_quick_filter: u8,
    all_rows: Vec<FileEntry>,
    display_file_items: Vec<FileListItem>,
    last_file_filter: String,
    selected_file: Option<FileEntry>,

    // Diff view state (syntax highlighted, word-diff, unified/split, collapsible hunks)
    current_diff: Option<FileDiff>,
    diff_rows: Vec<DiffDisplayRow>,
    diff_lang: Lang,
    split_diff: bool,
    ignore_whitespace: bool,
    show_whitespace: bool,
    diff_word_wrap: bool,
    diff_hscroll: f32,
    changes_tree_view: bool,
    changes_collapsed_dirs: HashSet<String>,
    diff_context_lines: u32,
    diff_search_open: bool,
    diff_search_input: Entity<TextInput>,
    code_search_input: Entity<TextInput>,
    cp_src_filter_input: Entity<TextInput>,
    cp_tgt_filter_input: Entity<TextInput>,
    cp_new_branch_input: Entity<TextInput>,
    cp_br_search_input: Entity<TextInput>,
    cp_branch_picker_side: Option<bool>,
    cp_br_pop_scroll: UniformListScrollHandle,
    cp_diff_preview: Option<(String, String)>,
    cp_compare_data: Option<git_ops::CherryPickCompareData>,
    cp_req_gen: Arc<AtomicU64>,
    cp_loading: bool,
    cp_error: Option<String>,
    cp_selected: HashSet<String>,
    cp_missing_only: bool,
    cp_add_x: bool,
    cp_skip_empty: bool,
    cp_sign_commits: bool,
    cp_no_verify: bool,
    cp_last_clicked_ix: Option<usize>,
    selected_commit_files: HashSet<String>,
    clone_cancel: Arc<AtomicBool>,
    merge_admin_bypass: bool,
    cp_last_undo: Option<(String, String)>,
    cp_src_scroll: UniformListScrollHandle,
    cp_tgt_scroll: UniformListScrollHandle,
    diff_search_idx: usize,
    collapsed_hunks: HashSet<usize>,
    amend_mode: bool,
    show_templates_strip: bool,
    show_coauthors_strip: bool,
    changes_status_filter: Option<FileStatusKind>,
    show_recent_msgs_strip: bool,
    last_draft_key: String,
    redo_commit_stack: Vec<UndoneCommit>,
    discard_backup_stack: Vec<(PathBuf, String, PathBuf)>,
    diff_cache: HashMap<String, FileDiff>,
    diff_req_gen: Arc<AtomicU64>,
    current_conflict: Option<ConflictFile>,
    conflict_loading: bool,
    conflict_error: Option<String>,
    conflict_active_idx: usize,
    conflict_show_base: bool,
    conflict_choices: Vec<ConflictBlockChoice>,
    conflict_results: Vec<String>,
    conflict_undo_stack: Vec<(usize, ConflictBlockChoice, String)>,
    conflict_resolved_files: HashSet<String>,
    conflict_parse_ms: f64,
    conflict_suppress_sync: bool,

    // History state (virtualized, graph lanes, avatars, ref badges, shared diff)
    commits: Vec<CommitRow>,
    graph_rows: Vec<GraphRow>,
    graph_max_lanes: usize,
    filtered_commit_indices: Vec<usize>,
    last_history_filter: String,
    history_error: Option<String>,
    selected_commit_hash: Option<String>,
    selected_history_shas: HashSet<String>,
    selected_tag_names: HashSet<String>,
    selected_stash_refs: HashSet<String>,
    sc_action_input: Entity<TextInput>,
    sc_key_input: Entity<TextInput>,
    selected_commit_detail: Option<CommitDetail>,
    commit_detail_loading: bool,
    commit_detail_error: Option<String>,
    commit_body_expanded: bool,
    hovered_commit_date: bool,
    selected_commit_file: Option<String>,
    selected_commit_diff: Option<FileDiff>,
    commit_diff_rows: Vec<DiffDisplayRow>,
    commit_diff_lang: Lang,
    commit_collapsed_hunks: HashSet<usize>,
    commit_diff_loading: bool,
    commit_diff_error: Option<String>,
    commit_detail_req_gen: Arc<AtomicU64>,
    commit_diff_req_gen: Arc<AtomicU64>,
    commit_files_height: f32,
    commit_files_width: f32,
    commit_files_side_by_side: bool,
    commit_pane_max: CommitPaneMax,
    commit_split_drag_start: Option<(f32, f32, bool)>,
    commit_files_tree_mode: bool,
    commit_collapsed_dirs: HashSet<String>,
    commit_file_items: Vec<CommitFileDisplayItem>,
    commit_files_matched_count: usize,
    last_commit_file_filter: String,
    hovered_commit_file: Option<String>,
    pending_large_diff: Option<(String, String, usize, usize)>,
    /// `(commit, click_pos, opened_from_sidebar_row)`
    commit_ctx_menu: Option<(CommitRow, Point<Pixels>, bool)>,
    ctx_menu: Option<CtxMenu>,
    history_req_gen: Arc<AtomicU64>,
    history_cancel: Arc<AtomicBool>,
    history_loading: bool,
    history_all_branches: bool,

    // Accounts & GitHub clone
    detected: DetectedIdentity,
    accounts_tab: AccountsTab,
    github_repos: Vec<GitHubRepo>,
    loading_repos: bool,

    // Pull Requests & Auto-fetch
    prs: Vec<PullRequest>,
    pr_state_filter: &'static str,
    prs_loading: bool,
    prs_error: Option<String>,
    selected_pr: Option<u64>,
    pr_files: Vec<PrChangedFile>,
    pr_files_loading: bool,
    pr_files_req_gen: Arc<AtomicU64>,
    pr_list_req_gen: Arc<AtomicU64>,
    gh_rate_limit: RateLimitState,
    last_win_focused: bool,
    last_any_refresh: Instant,
    self_tab_id: u64,
    optimistic_pr_gen: u64,
    optimistic_rollbacks: HashMap<u64, OptimisticPrRollback>,
    silent_history_refresh: bool,
    after_merge_del_local: bool,
    after_merge_del_remote: bool,
    after_merge_remember: bool,
    pr_merge_settings: RepoMergeSettings,
    pr_detail: Option<PrMergeDetail>,
    pr_detail_tab: PrDetailTab,
    pr_timeline: Vec<PrTimelineItem>,
    pr_commits: Vec<PrCommitItem>,
    pr_inline_comments: Vec<github::PrReviewComment>,
    pr_labels: Vec<String>,
    pr_reviewers: Vec<String>,
    pr_assignees: Vec<String>,
    pr_inline_reply_to: Option<u64>,
    notifications_show_log: bool,
    selected_pr_file_ix: Option<usize>,
    open_pr_count: usize,
    pr_initial_count_fetched: bool,
    pr_diff_source: Option<FileDiff>,
    pr_diff_rows: Vec<DiffDisplayRow>,
    pr_header_collapsed: bool,
    pr_menu_open: bool,
    pr_files_width: f32,
    pr_files_tree_view: bool,
    pr_files_filter_input: Entity<TextInput>,
    pr_viewed_files: HashSet<String>,
    pr_checks_runs: Vec<github::PrCheckRun>,
    pr_checks_loading: bool,
    pr_inline_draft_line: Option<u32>,
    pr_inline_draft_end: Option<u32>,
    pr_hover_row: Option<usize>,
    pr_viewed_hover_ix: Option<usize>,
    artifacts_banner_dismissed: bool,
    pr_list_drag_start_line: Option<u32>,
    motion: crate::motion::MotionState,
    last_popover: ActivePopover,
    last_modal_open: bool,
    last_toast_at: Option<Instant>,
    last_active_tab: ActiveTab,
    pr_inline_draft_input: Entity<TextInput>,
    pr_pending_review: Vec<(String, u32, Option<u32>, String)>,
    pr_resolved_comment_ids: HashSet<u64>,
    pr_review_event: &'static str,
    pr_diff_lang: Lang,
    pr_diff_scroll: UniformListScrollHandle,
    last_auto_fetch: Instant,

    // UI state
    active_tab: ActiveTab,
    branches_subtab: BranchesSubTab,
    popover: ActivePopover,
    modal: Option<Modal>,
    show_timings: bool,
    busy: bool,
    busy_label: String,
    write_lock: Arc<std::sync::Mutex<()>>,
    in_flight_writes: usize,
    // toast_stack replaces legacy single toast field
    ram_mb: f64,
    last_ram_check: Instant,
    root_focus: gpui::FocusHandle,
    dlg_safe_focus: gpui::FocusHandle,
    dlg_primary_focus: gpui::FocusHandle,
    restore_focus: Option<gpui::FocusHandle>,
    pending_root_focus: bool,
    index_lock_age_secs: Option<u64>,
    selected_branch_name: Option<String>,
    preflight_cache: HashMap<String, Result<git_ops::MergePreflight, String>>,
    preflight_inflight: HashSet<String>,
    tm_items: Vec<git_ops::TimeMachineItem>,
    tm_loading: bool,
    tm_filter: u8,
    mc_repos: Vec<git_ops::RepoOverview>,
    mc_loading: bool,
    mc_filter: u8,

    // Editable GPUI text inputs (generous padding, crisp focus border)
    file_filter_input: Entity<TextInput>,
    branch_filter_input: Entity<TextInput>,
    history_filter_input: Entity<TextInput>,
    commit_file_filter_input: Entity<TextInput>,
    tag_name_input: Entity<TextInput>,
    branch_at_input: Entity<TextInput>,
    stash_message_input: Entity<TextInput>,
    stash_rename_input: Entity<TextInput>,
    stash_branch_input: Entity<TextInput>,
    tags_filter_input: Entity<TextInput>,
    new_tag_head_input: Entity<TextInput>,
    new_tag_msg_input: Entity<TextInput>,
    alias_name_input: Entity<TextInput>,
    alias_cmd_input: Entity<TextInput>,
    wt_path_input: Entity<TextInput>,
    wt_branch_input: Entity<TextInput>,
    wt_new_branch: bool,
    conflict_result_input: Entity<TextInput>,
    palette_input: Entity<TextInput>,
    commit_summary_input: Entity<TextInput>,
    commit_desc_input: Entity<TextInput>,
    clone_url_input: Entity<TextInput>,
    clone_parent_input: Entity<TextInput>,
    clone_folder_input: Entity<TextInput>,
    new_repo_dir_input: Entity<TextInput>,
    new_branch_input: Entity<TextInput>,
    acc_host_input: Entity<TextInput>,
    acc_label_input: Entity<TextInput>,
    acc_name_input: Entity<TextInput>,
    acc_email_input: Entity<TextInput>,
    acc_token_input: Entity<TextInput>,
    pr_review_input: Entity<TextInput>,
    pr_merge_title_input: Entity<TextInput>,
    pr_merge_body_input: Entity<TextInput>,
    pr_create_title_input: Entity<TextInput>,
    pr_create_body_input: Entity<TextInput>,
    pr_create_base_input: Entity<TextInput>,
    pr_create_base_search_input: Entity<TextInput>,
    pr_create_base_selected: String,
    pr_create_base_picker_open: bool,
    pr_filter_input: Entity<TextInput>,
    pr_comment_input: Entity<TextInput>,
    pr_edit_title_input: Entity<TextInput>,
    pr_edit_body_input: Entity<TextInput>,
    settings_editor_input: Entity<TextInput>,
    settings_terminal_input: Entity<TextInput>,
    settings_template_input: Entity<TextInput>,
    settings_proxy_input: Entity<TextInput>,
    settings_ca_input: Entity<TextInput>,
    settings_ai_base_url_input: Entity<TextInput>,
    settings_ai_fast_model_input: Entity<TextInput>,
    settings_ai_smart_model_input: Entity<TextInput>,
    settings_ai_key_input: Entity<TextInput>,
    settings_ai_style_input: Entity<TextInput>,
    ai_ask_input: Entity<TextInput>,
    settings_ai_status_msg: Option<(bool, String)>,
    ai_busy: bool,
    ai_started_at: Option<Instant>,
    ai_last_elapsed_sec: u64,
    ai_cancel: Arc<AtomicBool>,
    initial_loading: bool,
    initial_loading_repo: Option<String>,
    config_dirty_since: Option<Instant>,
    branch_diff_gen: u64,
    branch_diff_loading: bool,
    branch_diff_commits: Vec<(String, String)>,
    branch_diff_paths: Vec<String>,
    ai_local_probes: Vec<oxide_core::LocalAiProbe>,
    ai_detected_clis: Vec<String>,
    ai_available_models: Vec<String>,
    ai_show_all_models: bool,
    ai_fetch_gen: u64,
    ai_cached_has_key: Option<(oxide_core::ai::AiProviderKind, bool)>,
    ai_cached_has_gh: bool,
    ai_cached_org_policy: Option<oxide_core::ai::OrgAiPolicy>,
    ai_cached_policy_loaded: bool,
    conflict_ai_explanation: Option<String>,
    conflict_pending_ai_draft: Option<(usize, String)>,
    last_split_prev_staged: Option<Vec<String>>,
    show_commit_ai_menu: bool,
    ai_result_show_prompt: bool,
    ai_last_prompt_preview: String,
    ai_not_helpful_count: usize,
    settings_ai_show_advanced: bool,
    settings_search_input: Entity<TextInput>,
    settings_protected_input: Entity<TextInput>,
    settings_category: SettingsCategory,
    settings_confirm_reset_all: bool,
    settings_saved_at: Option<Instant>,
    settings_net_test_msg: Option<(bool, String)>,
    device_client_id_input: Entity<TextInput>,
    diff_line_ending: Option<&'static str>,
    diff_encoding: Option<&'static str>,
    preview_doc_badge: Option<(String, String, String)>,
    repo_warnings: Vec<String>,
    repo_has_lfs: bool,
    repo_submodule_count: usize,
    radar_pr_ranges: Vec<oxide_core::conflict_radar::PrPatchRange>,
    radar_hits_for_diff: Vec<oxide_core::conflict_radar::ConflictRadarHit>,
    radar_dismissed: HashSet<(String, u64)>,
    radar_loading: bool,
    explorer_enabled: bool,
    device_pending: Option<(String, String, String)>,
    settings_tab: SettingsTab,
    remote_name_input: Entity<TextInput>,
    remote_url_input: Entity<TextInput>,
    repo_id_name_input: Entity<TextInput>,
    repo_id_email_input: Entity<TextInput>,
    new_repo_gitignore: Option<&'static str>,
    new_repo_readme: bool,
    clone_shallow: bool,
    clone_partial: bool,
    clone_sparse: bool,
    clone_show_advanced: bool,
    has_fetched_repo: bool,
    sub_url_input: Entity<TextInput>,
    sub_path_input: Entity<TextInput>,
    image_diff_cache: HashMap<String, (Option<PathBuf>, Option<PathBuf>, Option<u64>, Option<u64>)>,
    rename_branch_input: Entity<TextInput>,
    coauthor_name_input: Entity<TextInput>,
    coauthor_email_input: Entity<TextInput>,
    squash_msg_input: Entity<TextInput>,
    workspace_name_input: Entity<TextInput>,

    // Virtualized scroll handles
    files_scroll: UniformListScrollHandle,
    diff_scroll: UniformListScrollHandle,
    history_scroll: UniformListScrollHandle,
    commit_files_scroll: UniformListScrollHandle,
    commit_diff_scroll: UniformListScrollHandle,
    blame_scroll: UniformListScrollHandle,
    file_history_scroll: UniformListScrollHandle,
    stashes_scroll: UniformListScrollHandle,
    stash_files_scroll: UniformListScrollHandle,
    stash_diff_scroll: UniformListScrollHandle,
    tags_scroll: UniformListScrollHandle,
    reflog_scroll: UniformListScrollHandle,
    prs_scroll: UniformListScrollHandle,
    pr_files_scroll: UniformListScrollHandle,
    palette_scroll: UniformListScrollHandle,
    palette_selected_ix: usize,
    branch_pop_scroll: UniformListScrollHandle,
    branch_pop_selected_ix: usize,
    repo_pop_scroll: UniformListScrollHandle,
    tools_pop_scroll: UniformListScrollHandle,
    tools_pop_selected_ix: usize,
    tools_active_cat: Option<crate::action_registry::ToolCategory>,

    // Background channel
    tx: Sender<WorkerEvent>,
    rx: Arc<std::sync::Mutex<Receiver<WorkerEvent>>>,
    ipc_rx: Option<Arc<std::sync::Mutex<Receiver<PathBuf>>>>,
}

impl OxideGitApp {
    pub fn new(
        config: AppConfig,
        initial_repo: Option<PathBuf>,
        ipc_rx: Option<Arc<std::sync::Mutex<Receiver<PathBuf>>>>,
        cx: &mut Context<Self>,
    ) -> Self {
        github::set_network_options(&config.http_proxy, &config.ca_bundle_path);
        let palette = Palette::from_config_accent(
            config.resolve_dark_mode(),
            config.high_contrast,
            config.accent_color,
        );
        let explorer_enabled = false;
        let timing = TimingLog::new();
        let (tx, rx) = channel();
        let rx = Arc::new(std::sync::Mutex::new(rx));
        let root_focus = cx.focus_handle();
        let dlg_safe_focus = cx.focus_handle();
        let dlg_primary_focus = cx.focus_handle();

        let file_filter_input = cx.new(|cx| TextInput::new(cx, "Filter changed files…", palette));
        let branch_filter_input = cx.new(|cx| TextInput::new(cx, "Filter branches…", palette));
        let history_filter_input =
            cx.new(|cx| TextInput::new(cx, "Search commits, authors, hashes…", palette));
        let commit_file_filter_input = cx.new(|cx| TextInput::new(cx, "Filter files…", palette));
        let tag_name_input = cx.new(|cx| TextInput::new(cx, "v1.0.0", palette));
        let branch_at_input = cx.new(|cx| TextInput::new(cx, "branch-name", palette));
        let stash_message_input =
            cx.new(|cx| TextInput::new(cx, "Stash message (optional)", palette));
        let stash_rename_input = cx.new(|cx| TextInput::new(cx, "New stash name", palette));
        let stash_branch_input = cx.new(|cx| TextInput::new(cx, "feat/from-stash", palette));
        let tags_filter_input = cx.new(|cx| TextInput::new(cx, "Filter tags…", palette));
        let new_tag_head_input =
            cx.new(|cx| TextInput::new(cx, "New tag name (e.g. v1.2.0)", palette));
        let new_tag_msg_input =
            cx.new(|cx| TextInput::new(cx, "Annotation message (optional)…", palette));
        let alias_name_input = cx.new(|cx| TextInput::new(cx, "Alias (e.g. st)", palette));
        let alias_cmd_input = cx.new(|cx| TextInput::new(cx, "Command (e.g. status -sb)", palette));
        let wt_path_input = cx.new(|cx| TextInput::new(cx, "Worktree folder path", palette));
        let wt_branch_input = cx.new(|cx| TextInput::new(cx, "Branch name", palette));
        let conflict_result_input = cx.new(|cx| {
            TextInput::new(cx, "Pick Accept Yours, Accept Incoming, or Accept Both above — or type your own result…", palette)
                .with_multiline(true)
                .with_mono(true)
                .with_min_height(64.0)
        });
        let palette_input =
            cx.new(|cx| TextInput::new(cx, "Type a command, branch, or repo…", palette));
        let commit_summary_input = cx.new(|cx| TextInput::new(cx, "Summary (required)", palette));
        let commit_desc_input =
            cx.new(|cx| TextInput::new(cx, "Description (optional)", palette).with_multiline(true));
        let clone_url_input =
            cx.new(|cx| TextInput::new(cx, "https://github.com/org/repo.git", palette));
        let clone_parent_input = cx.new(|cx| TextInput::new(cx, "Parent directory", palette));
        let clone_folder_input = cx.new(|cx| TextInput::new(cx, "Optional folder name", palette));
        let sub_url_input = cx.new(|cx| TextInput::new(cx, "Submodule repository URL", palette));
        let sub_path_input =
            cx.new(|cx| TextInput::new(cx, "Optional path (e.g. libs/foo)", palette));
        let new_repo_dir_input =
            cx.new(|cx| TextInput::new(cx, "Directory path for new repository", palette));
        let new_branch_input = cx.new(|cx| TextInput::new(cx, "feat/my-branch", palette));
        let acc_host_input =
            cx.new(|cx| TextInput::new(cx, "github.com or company.ghe.com", palette));
        let acc_label_input = cx.new(|cx| TextInput::new(cx, "e.g. Work Enterprise", palette));
        let acc_name_input = cx.new(|cx| TextInput::new(cx, "Your Name", palette));
        let acc_email_input = cx.new(|cx| TextInput::new(cx, "you@company.com", palette));
        let acc_token_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "ghp_... (stored in Windows Credential Manager)",
                palette,
            )
            .with_password(true)
        });
        let pr_review_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "Write a review comment (optional for Approve)…",
                palette,
            )
            .with_multiline(true)
            .with_min_height(64.0)
        });
        let pr_files_filter_input =
            cx.new(|cx| TextInput::new(cx, "Filter changed files…", palette));
        let pr_inline_draft_input = cx.new(|cx| {
            TextInput::new(cx, "Leave an inline review comment…", palette)
                .with_multiline(true)
                .with_min_height(52.0)
        });
        let pr_merge_title_input = cx.new(|cx| TextInput::new(cx, "Merge commit title", palette));
        let pr_merge_body_input = cx.new(|cx| {
            TextInput::new(cx, "Merge commit message (optional)", palette)
                .with_multiline(true)
                .with_min_height(56.0)
        });
        let pr_create_title_input = cx.new(|cx| TextInput::new(cx, "Pull request title", palette));
        let pr_create_body_input = cx.new(|cx| {
            TextInput::new(cx, "Describe your changes…", palette)
                .with_multiline(true)
                .with_min_height(72.0)
        });
        let pr_create_base_input =
            cx.new(|cx| TextInput::new(cx, "Base branch (e.g. main)", palette));
        let pr_create_base_search_input =
            cx.new(|cx| TextInput::new(cx, "Search branches…", palette));
        let pr_filter_input =
            cx.new(|cx| TextInput::new(cx, "Filter PRs (#, title, @author)…", palette));
        let pr_comment_input = cx.new(|cx| {
            TextInput::new(cx, "Write a comment on this pull request…", palette)
                .with_multiline(true)
                .with_min_height(52.0)
        });
        let pr_edit_title_input = cx.new(|cx| TextInput::new(cx, "Pull request title", palette));
        let pr_edit_body_input = cx.new(|cx| {
            TextInput::new(cx, "Pull request description", palette)
                .with_multiline(true)
                .with_min_height(80.0)
        });
        let diff_search_input = cx.new(|cx| TextInput::new(cx, "Find in diff…", palette));
        let code_search_input =
            cx.new(|cx| TextInput::new(cx, "Search code across repository (Enter)…", palette));
        let cp_src_filter_input =
            cx.new(|cx| TextInput::new(cx, "Filter source commits…", palette));
        let cp_tgt_filter_input =
            cx.new(|cx| TextInput::new(cx, "Filter target commits…", palette));
        let cp_new_branch_input = cx.new(|cx| TextInput::new(cx, "new-target-branch", palette));
        let cp_br_search_input =
            cx.new(|cx| TextInput::new(cx, "Search local & remote branches…", palette));
        let sc_action_input =
            cx.new(|cx| TextInput::new(cx, "Action label (e.g. Refresh repository)", palette));
        let sc_key_input = cx.new(|cx| TextInput::new(cx, "Key (e.g. Ctrl+Shift+R)", palette));
        let settings_editor_input = cx.new(|cx| TextInput::new(cx, "code, cursor, zed…", palette));
        let settings_terminal_input =
            cx.new(|cx| TextInput::new(cx, "powershell, wt, cmd…", palette));
        let settings_template_input = cx.new(|cx| {
            TextInput::new(cx, "e.g. feat(ui): ", palette)
                .with_multiline(true)
                .with_min_height(56.0)
        });
        let settings_proxy_input =
            cx.new(|cx| TextInput::new(cx, "http://proxy.corp:8080 (optional)", palette));
        let settings_ca_input =
            cx.new(|cx| TextInput::new(cx, "C:\\certs\\corp-ca.pem (optional)", palette));
        let settings_ai_base_url_input =
            cx.new(|cx| TextInput::new(cx, "Optional override URL", palette));
        let settings_ai_fast_model_input =
            cx.new(|cx| TextInput::new(cx, "Default fast model", palette));
        let settings_ai_smart_model_input =
            cx.new(|cx| TextInput::new(cx, "Default smart model", palette));
        let settings_ai_key_input =
            cx.new(|cx| TextInput::new(cx, "Paste API key…", palette).with_password(true));
        let settings_ai_style_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "e.g. Prefix subjects with PROJ-123: and omit emojis",
                palette,
            )
        });
        let ai_ask_input =
            cx.new(|cx| TextInput::new(cx, "Ask a question about this diff…", palette));
        let settings_search_input = cx.new(|cx| TextInput::new(cx, "Search settings…", palette));
        let settings_protected_input =
            cx.new(|cx| TextInput::new(cx, "Add branch pattern (e.g. release/*)", palette));
        let device_client_id_input =
            cx.new(|cx| TextInput::new(cx, "OAuth App Client ID (optional)", palette));
        let remote_name_input = cx.new(|cx| TextInput::new(cx, "origin / upstream", palette));
        let remote_url_input =
            cx.new(|cx| TextInput::new(cx, "https://github.com/owner/repo.git", palette));
        let repo_id_name_input = cx.new(|cx| TextInput::new(cx, "Repo-local user.name", palette));
        let repo_id_email_input = cx.new(|cx| TextInput::new(cx, "Repo-local user.email", palette));
        let rename_branch_input = cx.new(|cx| TextInput::new(cx, "new-branch-name", palette));
        let coauthor_name_input = cx.new(|cx| TextInput::new(cx, "Co-author name", palette));
        let coauthor_email_input = cx.new(|cx| TextInput::new(cx, "email@example.com", palette));
        let squash_msg_input = cx.new(|cx| TextInput::new(cx, "Squashed commit message…", palette));
        let workspace_name_input =
            cx.new(|cx| TextInput::new(cx, "Workspace name (e.g. Work, OSS)", palette));

        acc_host_input.update(cx, |i, cx| i.set_value("github.com", cx));

        cx.subscribe(
            &pr_create_base_search_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => cx.notify(),
                TextInputEvent::Escape => {
                    let empty = this
                        .pr_create_base_search_input
                        .read(cx)
                        .value()
                        .trim()
                        .is_empty();
                    if empty {
                        this.pr_create_base_picker_open = false;
                    } else {
                        this.pr_create_base_search_input
                            .update(cx, |i, cx| i.clear(cx));
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &settings_search_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => cx.notify(),
                TextInputEvent::Escape => {
                    let empty = this
                        .settings_search_input
                        .read(cx)
                        .value()
                        .trim()
                        .is_empty();
                    if empty {
                        this.settings_confirm_reset_all = false;
                        this.modal = None;
                        this.pending_root_focus = true;
                    } else {
                        this.settings_search_input.update(cx, |i, cx| i.clear(cx));
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &settings_protected_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => {
                    let val = this
                        .settings_protected_input
                        .read(cx)
                        .value()
                        .trim()
                        .to_string();
                    if !val.is_empty() && !this.config.protected_branches.contains(&val) {
                        this.config.protected_branches.push(val);
                        this.config.save();
                        this.settings_saved_at = Some(Instant::now());
                    }
                    this.settings_protected_input
                        .update(cx, |i, cx| i.clear(cx));
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        for inp in [
            &settings_editor_input,
            &settings_terminal_input,
            &settings_proxy_input,
            &settings_ca_input,
            &settings_ai_base_url_input,
            &settings_ai_fast_model_input,
            &settings_ai_smart_model_input,
            &settings_ai_key_input,
            &settings_ai_style_input,
        ] {
            cx.subscribe(inp, |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => cx.notify(),
                TextInputEvent::Escape => {
                    this.settings_confirm_reset_all = false;
                    this.modal = None;
                    cx.notify();
                }
                _ => {}
            })
            .detach();
        }

        cx.subscribe(
            &rename_branch_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => {
                    if let Some(Modal::RenameBranch { current }) = this.modal.clone() {
                        this.do_rename_branch(current, cx);
                    }
                }
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(&file_filter_input, |this, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(q) = ev {
                this.last_file_filter = q.clone();
                this.rebuild_file_items();
                this.files_scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(
            &branch_filter_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => {
                    this.branch_pop_selected_ix = 0;
                    crate::popup_list::reveal_index(&this.branch_pop_scroll, 0);
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.popover = ActivePopover::None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &cp_br_search_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => {
                    crate::popup_list::reveal_index(&this.cp_br_pop_scroll, 0);
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.cp_branch_picker_side = None;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(&history_filter_input, |this, _, ev: &TextInputEvent, cx| {
            if let TextInputEvent::Changed(q) = ev {
                this.last_history_filter = q.clone();
                this.apply_history_filter();
                this.history_scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(
            &commit_file_filter_input,
            |this, _, ev: &TextInputEvent, cx| {
                if let TextInputEvent::Changed(q) = ev {
                    this.last_commit_file_filter = q.clone();
                    this.rebuild_commit_file_items();
                    this.commit_files_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &tag_name_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_create_tag(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &branch_at_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_create_branch_at(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &stash_rename_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_stash_rename(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &stash_branch_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_stash_branch(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(&tags_filter_input, |_, _, ev: &TextInputEvent, cx| {
            if matches!(ev, TextInputEvent::Changed(_)) {
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(
            &new_tag_head_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_create_tag_at_head(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &conflict_result_input,
            |this, _, ev: &TextInputEvent, cx| {
                if let TextInputEvent::Changed(txt) = ev {
                    if !this.conflict_suppress_sync {
                        let idx = this.conflict_active_idx;
                        if idx < this.conflict_results.len() {
                            let prev_c = this.conflict_choices[idx];
                            let prev_t = this.conflict_results[idx].clone();
                            if prev_t != *txt {
                                if this.conflict_undo_stack.len() >= 64 {
                                    this.conflict_undo_stack.remove(0);
                                }
                                this.conflict_undo_stack.push((idx, prev_c, prev_t));
                                this.conflict_results[idx] = txt.clone();
                                this.conflict_choices[idx] = ConflictBlockChoice::Manual;
                                if let (Some(repo), Some(cf)) =
                                    (this.repo_path.as_ref(), this.current_conflict.as_ref())
                                {
                                    git_ops::save_conflict_draft(
                                        repo,
                                        &cf.path,
                                        &this.conflict_results.join("\n<<<OXIDE_BLK>>>\n"),
                                    );
                                }
                                this.rebuild_file_items();
                                cx.notify();
                            }
                        }
                    }
                }
            },
        )
        .detach();

        cx.subscribe(
            &palette_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Changed(_) => {
                    this.palette_selected_ix = 0;
                    crate::popup_list::reveal_index(&this.palette_scroll, 0);
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                TextInputEvent::Submit => {
                    let items = this.build_palette_items(cx);
                    let pick = this.palette_selected_ix.min(items.len().saturating_sub(1));
                    if let Some((_, _, act)) = items.into_iter().nth(pick) {
                        this.modal = None;
                        this.pending_root_focus = true;
                        this.run_palette_action(act, cx);
                    }
                }
            },
        )
        .detach();

        cx.subscribe(
            &commit_summary_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_commit(cx),
                TextInputEvent::Changed(_) => {
                    this.save_current_draft(cx);
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &code_search_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => {
                    this.run_code_search(cx);
                    cx.notify();
                }
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        cx.subscribe(
            &new_branch_input,
            |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit => this.do_create_branch(cx),
                TextInputEvent::Escape => {
                    this.modal = None;
                    this.pending_root_focus = true;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();

        let init_cf_h = config.commit_files_height.clamp(96.0, 440.0);
        let init_cf_w = config.commit_files_width.clamp(220.0, 560.0);
        let init_cf_sbs = config.commit_files_side_by_side;
        let init_sb_w = config.sidebar_width.clamp(260.0, 560.0);
        let init_diff_split = config.diff_split;
        let init_diff_wrap = config.diff_word_wrap;
        let init_diff_ws = config.diff_show_whitespace;
        let init_tree_view = config.changes_tree_view;
        let mut app = Self {
            config,
            palette,
            timing,
            repo_path: None,
            status: RepoStatus::default(),
            branches: Vec::new(),
            remotes: Vec::new(),
            stashes: Vec::new(),
            stash_include_untracked: true,
            stash_keep_index: false,
            stash_staged_only: false,
            selected_stash_ref: None,
            stash_files: Vec::new(),
            stash_files_loading: false,
            selected_stash_file: None,
            selected_stash_diff: None,
            stash_diff_rows: Vec::new(),
            stash_diff_lang: Lang::Plain,
            stash_collapsed_hunks: HashSet::new(),
            pr_collapsed_hunks: HashSet::new(),
            stash_diff_loading: false,
            stash_diff_error: None,
            hovered_stash_ref: None,
            hovered_stash_file: None,
            stash_files_req_gen: Arc::new(AtomicU64::new(0)),
            stash_diff_req_gen: Arc::new(AtomicU64::new(0)),
            local_name: String::new(),
            local_email: String::new(),
            github_remote: None,
            last_refresh_at: None,
            _watcher: None,
            sidebar_width: init_sb_w,
            resizing_sidebar: false,
            staged_collapsed: false,
            unstaged_collapsed: false,
            conflicts_collapsed: false,
            hovered_file_key: None,
            selected_file_keys: HashSet::new(),
            file_select_anchor: None,
            tooltip_active: None,
            tooltip_pos: gpui::point(px(0.0), px(0.0)),
            notifications: Vec::new(),
            unread_notif_count: 0,
            next_toast_id: 1,
            toast_hovered_id: None,
            win_focused: true,
            toast_stack: Vec::new(),
            deleted_branches_stack: Vec::new(),
            code_search_at_head: false,
            code_search_ref: String::new(),
            cp_stacked: false,
            is_offline: false,
            queued_push: false,
            history_max_age_days: None,
            history_mine_only: false,
            pr_quick_filter: 0,
            all_rows: Vec::new(),
            display_file_items: Vec::new(),
            last_file_filter: String::new(),
            selected_file: None,
            current_diff: None,
            diff_rows: Vec::new(),
            diff_lang: Lang::Plain,
            split_diff: init_diff_split,
            ignore_whitespace: false,
            show_whitespace: init_diff_ws,
            diff_word_wrap: init_diff_wrap,
            diff_hscroll: 0.0,
            changes_tree_view: init_tree_view,
            changes_collapsed_dirs: HashSet::new(),
            diff_context_lines: 3,
            diff_search_open: false,
            diff_search_input,
            code_search_input,
            cp_src_filter_input,
            cp_tgt_filter_input,
            cp_new_branch_input,
            cp_br_search_input,
            cp_branch_picker_side: None,
            cp_br_pop_scroll: UniformListScrollHandle::new(),
            cp_diff_preview: None,
            cp_compare_data: None,
            cp_req_gen: Arc::new(AtomicU64::new(0)),
            cp_loading: false,
            cp_error: None,
            cp_selected: HashSet::new(),
            cp_missing_only: false,
            cp_add_x: true,
            cp_skip_empty: true,
            cp_sign_commits: false,
            cp_no_verify: false,
            cp_last_clicked_ix: None,
            selected_commit_files: HashSet::new(),
            clone_cancel: Arc::new(AtomicBool::new(false)),
            merge_admin_bypass: false,
            cp_last_undo: None,
            cp_src_scroll: UniformListScrollHandle::new(),
            cp_tgt_scroll: UniformListScrollHandle::new(),
            diff_search_idx: 0,
            collapsed_hunks: HashSet::new(),
            amend_mode: false,
            show_templates_strip: false,
            show_coauthors_strip: false,
            changes_status_filter: None,
            show_recent_msgs_strip: false,
            last_draft_key: String::new(),
            redo_commit_stack: Vec::new(),
            discard_backup_stack: Vec::new(),
            diff_cache: HashMap::new(),
            diff_req_gen: Arc::new(AtomicU64::new(0)),
            current_conflict: None,
            conflict_loading: false,
            conflict_error: None,
            conflict_active_idx: 0,
            conflict_show_base: false,
            conflict_choices: Vec::new(),
            conflict_results: Vec::new(),
            conflict_undo_stack: Vec::new(),
            conflict_resolved_files: HashSet::new(),
            conflict_parse_ms: 0.0,
            conflict_suppress_sync: false,
            commits: Vec::new(),
            graph_rows: Vec::new(),
            graph_max_lanes: 1,
            filtered_commit_indices: Vec::new(),
            last_history_filter: String::new(),
            history_error: None,
            selected_commit_hash: None,
            selected_history_shas: HashSet::new(),
            selected_tag_names: HashSet::new(),
            selected_stash_refs: HashSet::new(),
            sc_action_input,
            sc_key_input,
            selected_commit_detail: None,
            commit_detail_loading: false,
            commit_detail_error: None,
            commit_body_expanded: false,
            hovered_commit_date: false,
            selected_commit_file: None,
            selected_commit_diff: None,
            commit_diff_rows: Vec::new(),
            commit_diff_lang: Lang::Plain,
            commit_collapsed_hunks: HashSet::new(),
            commit_diff_loading: false,
            commit_diff_error: None,
            commit_detail_req_gen: Arc::new(AtomicU64::new(0)),
            commit_diff_req_gen: Arc::new(AtomicU64::new(0)),
            commit_files_height: init_cf_h,
            commit_files_width: init_cf_w,
            commit_files_side_by_side: init_cf_sbs,
            commit_pane_max: CommitPaneMax::None,
            commit_split_drag_start: None,
            commit_files_tree_mode: false,
            commit_collapsed_dirs: HashSet::new(),
            commit_file_items: Vec::new(),
            commit_files_matched_count: 0,
            last_commit_file_filter: String::new(),
            hovered_commit_file: None,
            pending_large_diff: None,
            commit_ctx_menu: None,
            ctx_menu: None,
            history_req_gen: Arc::new(AtomicU64::new(0)),
            history_cancel: Arc::new(AtomicBool::new(false)),
            history_loading: false,
            history_all_branches: false,
            detected: DetectedIdentity::default(),
            accounts_tab: AccountsTab::Browser,
            github_repos: Vec::new(),
            loading_repos: false,
            prs: Vec::new(),
            pr_state_filter: "open",
            prs_loading: false,
            prs_error: None,
            selected_pr: None,
            pr_files: Vec::new(),
            pr_files_loading: false,
            pr_files_req_gen: Arc::new(AtomicU64::new(0)),
            pr_list_req_gen: Arc::new(AtomicU64::new(0)),
            gh_rate_limit: RateLimitState::default(),
            last_win_focused: true,
            last_any_refresh: Instant::now(),
            self_tab_id: (std::process::id() as u64)
                .wrapping_mul(1_000_003)
                .wrapping_add(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.subsec_nanos() as u64)
                        .unwrap_or(0),
                ),
            optimistic_pr_gen: 0,
            optimistic_rollbacks: HashMap::new(),
            silent_history_refresh: false,
            after_merge_del_local: true,
            after_merge_del_remote: true,
            after_merge_remember: false,
            pr_merge_settings: RepoMergeSettings::default(),
            pr_detail: None,
            pr_detail_tab: PrDetailTab::Files,
            pr_timeline: Vec::new(),
            pr_commits: Vec::new(),
            pr_inline_comments: Vec::new(),
            pr_labels: Vec::new(),
            pr_reviewers: Vec::new(),
            pr_assignees: Vec::new(),
            pr_inline_reply_to: None,
            notifications_show_log: false,
            selected_pr_file_ix: None,
            open_pr_count: 0,
            pr_initial_count_fetched: false,
            pr_diff_source: None,
            pr_diff_rows: Vec::new(),
            pr_header_collapsed: false,
            pr_menu_open: false,
            pr_files_width: 264.0,
            pr_files_tree_view: false,
            pr_files_filter_input,
            pr_viewed_files: HashSet::new(),
            pr_checks_runs: Vec::new(),
            pr_checks_loading: false,
            pr_inline_draft_line: None,
            pr_inline_draft_end: None,
            pr_hover_row: None,
            pr_viewed_hover_ix: None,
            artifacts_banner_dismissed: false,
            pr_list_drag_start_line: None,
            motion: crate::motion::MotionState::default(),
            last_popover: ActivePopover::None,
            last_modal_open: false,
            last_toast_at: None,
            last_active_tab: ActiveTab::Changes,
            pr_inline_draft_input,
            pr_pending_review: Vec::new(),
            pr_resolved_comment_ids: HashSet::new(),
            pr_review_event: "COMMENT",
            pr_diff_lang: Lang::Plain,
            pr_diff_scroll: UniformListScrollHandle::new(),
            last_auto_fetch: Instant::now(),
            active_tab: ActiveTab::Changes,
            branches_subtab: BranchesSubTab::Branches,
            popover: ActivePopover::None,
            modal: None,
            show_timings: false,
            busy: false,
            busy_label: String::new(),
            write_lock: Arc::new(std::sync::Mutex::new(())),
            in_flight_writes: 0,
            // toast_stack initialized above
            ram_mb: process_memory_mb(),
            last_ram_check: Instant::now(),
            root_focus,
            dlg_safe_focus,
            dlg_primary_focus,
            restore_focus: None,
            pending_root_focus: true,
            index_lock_age_secs: None,
            selected_branch_name: None,
            preflight_cache: HashMap::new(),
            preflight_inflight: HashSet::new(),
            tm_items: Vec::new(),
            tm_loading: false,
            tm_filter: 0,
            mc_repos: Vec::new(),
            mc_loading: false,
            mc_filter: 0,
            file_filter_input,
            branch_filter_input,
            palette_scroll: UniformListScrollHandle::new(),
            palette_selected_ix: 0,
            branch_pop_scroll: UniformListScrollHandle::new(),
            branch_pop_selected_ix: 0,
            repo_pop_scroll: UniformListScrollHandle::new(),
            tools_pop_scroll: UniformListScrollHandle::new(),
            tools_pop_selected_ix: 0,
            tools_active_cat: None,
            history_filter_input,
            commit_file_filter_input,
            tag_name_input,
            branch_at_input,
            stash_message_input,
            stash_rename_input,
            stash_branch_input,
            tags_filter_input,
            new_tag_head_input,
            new_tag_msg_input,
            alias_name_input,
            alias_cmd_input,
            wt_path_input,
            wt_branch_input,
            wt_new_branch: true,
            conflict_result_input,
            palette_input,
            commit_summary_input,
            commit_desc_input,
            clone_url_input,
            clone_parent_input,
            clone_folder_input,
            new_repo_dir_input,
            new_branch_input,
            acc_host_input,
            acc_label_input,
            acc_name_input,
            acc_email_input,
            acc_token_input,
            pr_review_input,
            pr_merge_title_input,
            pr_merge_body_input,
            pr_create_title_input,
            pr_create_body_input,
            pr_create_base_input,
            pr_create_base_search_input,
            pr_create_base_selected: "main".to_string(),
            pr_create_base_picker_open: false,
            pr_filter_input,
            pr_comment_input,
            pr_edit_title_input,
            pr_edit_body_input,
            settings_editor_input,
            settings_terminal_input,
            settings_template_input,
            settings_proxy_input,
            settings_ca_input,
            settings_ai_base_url_input,
            settings_ai_fast_model_input,
            settings_ai_smart_model_input,
            settings_ai_key_input,
            settings_ai_style_input,
            ai_ask_input,
            settings_ai_status_msg: None,
            ai_busy: false,
            ai_started_at: None,
            ai_last_elapsed_sec: 0,
            ai_cancel: Arc::new(AtomicBool::new(false)),
            initial_loading: false,
            initial_loading_repo: None,
            config_dirty_since: None,
            branch_diff_gen: 0,
            branch_diff_loading: false,
            branch_diff_commits: Vec::new(),
            branch_diff_paths: Vec::new(),
            ai_local_probes: Vec::new(),
            ai_detected_clis: Vec::new(),
            ai_available_models: Vec::new(),
            ai_show_all_models: false,
            ai_fetch_gen: 0,
            ai_cached_has_key: None,
            ai_cached_has_gh: false,
            ai_cached_org_policy: None,
            ai_cached_policy_loaded: false,
            conflict_ai_explanation: None,
            conflict_pending_ai_draft: None,
            last_split_prev_staged: None,
            show_commit_ai_menu: false,
            ai_result_show_prompt: false,
            ai_last_prompt_preview: String::new(),
            ai_not_helpful_count: 0,
            settings_ai_show_advanced: false,
            settings_search_input,
            settings_protected_input,
            settings_category: SettingsCategory::General,
            settings_confirm_reset_all: false,
            settings_saved_at: None,
            settings_net_test_msg: None,
            device_client_id_input,
            diff_line_ending: None,
            diff_encoding: None,
            preview_doc_badge: None,
            repo_warnings: Vec::new(),
            repo_has_lfs: false,
            repo_submodule_count: 0,
            radar_pr_ranges: Vec::new(),
            radar_hits_for_diff: Vec::new(),
            radar_dismissed: HashSet::new(),
            radar_loading: false,
            explorer_enabled,
            device_pending: None,
            settings_tab: SettingsTab::General,
            remote_name_input,
            remote_url_input,
            repo_id_name_input,
            repo_id_email_input,
            new_repo_gitignore: Some("Rust"),
            new_repo_readme: true,
            clone_shallow: false,
            clone_partial: false,
            clone_sparse: false,
            clone_show_advanced: false,
            has_fetched_repo: false,
            sub_url_input,
            sub_path_input,
            image_diff_cache: HashMap::new(),
            rename_branch_input,
            coauthor_name_input,
            coauthor_email_input,
            squash_msg_input,
            workspace_name_input,
            files_scroll: UniformListScrollHandle::new(),
            diff_scroll: UniformListScrollHandle::new(),
            history_scroll: UniformListScrollHandle::new(),
            commit_files_scroll: UniformListScrollHandle::new(),
            commit_diff_scroll: UniformListScrollHandle::new(),
            blame_scroll: UniformListScrollHandle::new(),
            file_history_scroll: UniformListScrollHandle::new(),
            stashes_scroll: UniformListScrollHandle::new(),
            stash_files_scroll: UniformListScrollHandle::new(),
            stash_diff_scroll: UniformListScrollHandle::new(),
            tags_scroll: UniformListScrollHandle::new(),
            reflog_scroll: UniformListScrollHandle::new(),
            prs_scroll: UniformListScrollHandle::new(),
            pr_files_scroll: UniformListScrollHandle::new(),
            tx,
            rx,
            ipc_rx,
        };

        cx.spawn(async move |this, cx| {
            loop {
                // PERF-05: throttle background polling when unfocused & idle to cut wakeups 5x.
                let delay = this
                    .read_with(cx, |app, _| {
                        if app.win_focused || app.busy || !app.toast_stack.is_empty() {
                            Duration::from_millis(24)
                        } else {
                            Duration::from_millis(120)
                        }
                    })
                    .unwrap_or(Duration::from_millis(120));
                cx.background_executor().timer(delay).await;
                if this.update(cx, |app, cx| app.drain_events(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        // Defer Windows registry query off the startup UI thread so Frame 1 renders immediately.
        let exp_tx = app.tx.clone();
        std::thread::spawn(move || {
            let enabled = git_ops::is_explorer_integration_enabled();
            let _ = exp_tx.send(WorkerEvent::ExplorerStatusLoaded(enabled));
        });

        app.refresh_detected_identity();

        let startup_repo = initial_repo.or_else(|| {
            app.config
                .last_repo
                .clone()
                .map(PathBuf::from)
                .filter(|p| p.exists())
        });
        if let Some(p) = startup_repo {
            app.initial_loading = true;
            app.initial_loading_repo = Some(
                p.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("repository")
                    .to_string(),
            );
            let disc_tx = app.tx.clone();
            std::thread::spawn(move || {
                let root = git_ops::discover_repo_root(&p).unwrap_or(p);
                let _ = disc_tx.send(WorkerEvent::StartupRepoRootDiscovered(root));
            });
        }

        #[cfg(debug_assertions)]
        if matches!(std::env::var("OXIDE_PREVIEW_THEME").as_deref(), Ok("light")) {
            app.set_theme_mode(ThemeMode::Light, cx);
        }

        #[cfg(debug_assertions)]
        if let Ok(mode) = std::env::var("OXIDE_PREVIEW_AFTER_MERGE") {
            match mode.as_str() {
                "both" => {
                    app.after_merge_del_local = true;
                    app.after_merge_del_remote = true;
                    app.modal = Some(Modal::AfterMergeCleanup {
                        pr_number: 42,
                        head_ref: "feat/add-dark-mode".to_string(),
                        base_ref: "main".to_string(),
                        is_default: false,
                        is_protected: false,
                        is_fork: false,
                        is_checked_out: false,
                        local_exists: true,
                        remote_exists: true,
                        unmerged_commits: 0,
                    });
                }
                "fork" => {
                    app.after_merge_del_local = true;
                    app.after_merge_del_remote = false;
                    app.modal = Some(Modal::AfterMergeCleanup {
                        pr_number: 108,
                        head_ref: "contributor:fix-docs".to_string(),
                        base_ref: "main".to_string(),
                        is_default: false,
                        is_protected: false,
                        is_fork: true,
                        is_checked_out: false,
                        local_exists: true,
                        remote_exists: true,
                        unmerged_commits: 0,
                    });
                }
                "checkedout" => {
                    app.after_merge_del_local = true;
                    app.after_merge_del_remote = true;
                    app.modal = Some(Modal::AfterMergeCleanup {
                        pr_number: 57,
                        head_ref: "fix/header-spacing".to_string(),
                        base_ref: "main".to_string(),
                        is_default: false,
                        is_protected: false,
                        is_fork: false,
                        is_checked_out: true,
                        local_exists: true,
                        remote_exists: true,
                        unmerged_commits: 0,
                    });
                }
                "unmerged" => {
                    app.after_merge_del_local = true;
                    app.after_merge_del_remote = true;
                    app.modal = Some(Modal::AfterMergeCleanup {
                        pr_number: 63,
                        head_ref: "feat/squash-merged-ui".to_string(),
                        base_ref: "main".to_string(),
                        is_default: false,
                        is_protected: false,
                        is_fork: false,
                        is_checked_out: true,
                        local_exists: true,
                        remote_exists: true,
                        unmerged_commits: 3,
                    });
                }
                "none" => {
                    app.after_merge_del_local = false;
                    app.after_merge_del_remote = false;
                    app.modal = Some(Modal::AfterMergeCleanup {
                        pr_number: 42,
                        head_ref: "feat/add-dark-mode".to_string(),
                        base_ref: "main".to_string(),
                        is_default: false,
                        is_protected: false,
                        is_fork: false,
                        is_checked_out: false,
                        local_exists: true,
                        remote_exists: true,
                        unmerged_commits: 0,
                    });
                }
                _ => {}
            }
        }

        app
    }

    fn now_epoch() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn handle_global_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        if matches!(self.modal, Some(Modal::CommandPalette)) {
            let total = self.build_palette_items(cx).len();
            if let Some(next) = crate::popup_list::handle_popup_nav_key(
                ks.key.as_str(),
                self.palette_selected_ix,
                total,
                8,
            ) {
                self.palette_selected_ix = next;
                crate::popup_list::reveal_index(&self.palette_scroll, next);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        } else if self.popover == ActivePopover::Branch {
            let bf = self
                .branch_filter_input
                .read(cx)
                .value()
                .trim()
                .to_ascii_lowercase();
            let lc = self
                .branches
                .iter()
                .filter(|b| {
                    !b.is_remote && (bf.is_empty() || b.name.to_ascii_lowercase().contains(&bf))
                })
                .count();
            let rc = self
                .branches
                .iter()
                .filter(|b| {
                    b.is_remote
                        && !matches!(b.name.as_str(), "origin" | "upstream")
                        && !b.name.ends_with("/HEAD")
                        && (bf.is_empty() || b.name.to_ascii_lowercase().contains(&bf))
                })
                .count();
            let total = (if lc > 0 { 1 + lc } else { 0 }) + (if rc > 0 { 1 + rc } else { 0 });
            if let Some(next) = crate::popup_list::handle_popup_nav_key(
                ks.key.as_str(),
                self.branch_pop_selected_ix,
                total,
                8,
            ) {
                self.branch_pop_selected_ix = next;
                crate::popup_list::reveal_index(&self.branch_pop_scroll, next);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        } else if self.popover == ActivePopover::Tools {
            let cnt = match self.tools_active_cat {
                Some(cat) => crate::action_registry::actions_in_category(cat).len(),
                None => crate::action_registry::ToolCategory::ALL.len(),
            };
            if let Some(next) = crate::popup_list::handle_popup_nav_key(
                ks.key.as_str(),
                self.tools_pop_selected_ix,
                cnt,
                8,
            ) {
                self.tools_pop_selected_ix = next;
                crate::popup_list::reveal_index(&self.tools_pop_scroll, next);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }
        match ks.key.as_str() {
            "enter" if ctrl && self.modal.is_none() && self.active_tab == ActiveTab::Changes => {
                self.do_commit(cx);
                cx.stop_propagation();
            }
            "k" if ctrl => {
                self.open_command_palette(window, cx);
                cx.stop_propagation();
            }
            "p" if ctrl => {
                self.open_command_palette(window, cx);
                self.palette_input.update(cx, |i, cx| i.set_value("/", cx));
                cx.stop_propagation();
            }
            "f" if ctrl && self.modal.is_none() && self.active_tab == ActiveTab::Changes => {
                self.diff_search_open = true;
                let fh = self.diff_search_input.read(cx).focus_handle.clone();
                fh.focus(window, cx);
                cx.notify();
                cx.stop_propagation();
            }
            "f7" => {
                self.jump_diff_change(ev.keystroke.modifiers.shift);
                cx.notify();
                cx.stop_propagation();
            }
            "o" if ctrl => {
                self.pick_folder_for("open", cx);
                cx.stop_propagation();
            }
            " " if ks.modifiers.alt => {
                window.show_window_menu(gpui::point(px(12.0), px(40.0)));
                cx.stop_propagation();
            }
            "n" if ctrl && ks.modifiers.shift => {
                self.open_notifications(false);
                cx.notify();
                cx.stop_propagation();
            }
            "f5" => {
                self.refresh_repo();
                cx.notify();
            }
            "r" if ctrl => {
                self.refresh_repo();
                cx.notify();
            }
            "1" if ctrl => {
                self.active_tab = ActiveTab::Changes;
                cx.notify();
            }
            "[" if self.modal.is_none()
                && self.active_tab == ActiveTab::Changes
                && !self.any_text_input_focused(window, cx) =>
            {
                self.jump_diff_change(true);
                cx.notify();
            }
            "]" if self.modal.is_none()
                && self.active_tab == ActiveTab::Changes
                && !self.any_text_input_focused(window, cx) =>
            {
                self.jump_diff_change(false);
                cx.notify();
            }
            "2" if ctrl => {
                self.active_tab = ActiveTab::History;
                cx.notify();
            }
            "3" if ctrl => {
                self.active_tab = ActiveTab::Stashes;
                self.branches_subtab = BranchesSubTab::Branches;
                cx.notify();
            }
            "/" if ctrl => {
                self.modal = Some(Modal::ShortcutCheatSheet);
                cx.notify();
            }
            "=" | "+" if ctrl => {
                self.config.ui_zoom = (self.config.ui_zoom + 0.05).clamp(0.85, 1.35);
                self.config.diff_font_size = (12.5 * self.config.ui_zoom).clamp(10.0, 18.0);
                self.config.save();
                cx.notify();
            }
            "-" if ctrl => {
                self.config.ui_zoom = (self.config.ui_zoom - 0.05).clamp(0.85, 1.35);
                self.config.diff_font_size = (12.5 * self.config.ui_zoom).clamp(10.0, 18.0);
                self.config.save();
                cx.notify();
            }
            "0" if ctrl => {
                self.config.ui_zoom = 1.0;
                self.config.diff_font_size = 12.5;
                self.config.save();
                cx.notify();
            }
            "4" if ctrl => {
                self.active_tab = ActiveTab::Prs;
                if self.prs.is_empty() && !self.prs_loading {
                    self.load_prs(self.pr_state_filter);
                }
                cx.notify();
            }
            "," if ctrl => {
                self.open_settings_modal(cx);
                cx.stop_propagation();
            }
            "a" | "A" if ctrl && ks.modifiers.shift && self.modal.is_none() => {
                self.do_stage_all();
                cx.notify();
                cx.stop_propagation();
            }
            "down" | "j"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::History
                    && !self.any_text_input_focused(window, cx) =>
            {
                if !self.filtered_commit_indices.is_empty() {
                    let cur = self
                        .selected_commit_hash
                        .as_deref()
                        .and_then(|h| {
                            self.filtered_commit_indices
                                .iter()
                                .position(|&ci| self.commits[ci].hash == h)
                        })
                        .unwrap_or(0);
                    let next = (cur + 1).min(self.filtered_commit_indices.len() - 1);
                    let row = self.commits[self.filtered_commit_indices[next]].clone();
                    self.select_commit(row);
                    cx.notify();
                }
            }
            "up" | "k"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::History
                    && !self.any_text_input_focused(window, cx) =>
            {
                if !self.filtered_commit_indices.is_empty() {
                    let cur = self
                        .selected_commit_hash
                        .as_deref()
                        .and_then(|h| {
                            self.filtered_commit_indices
                                .iter()
                                .position(|&ci| self.commits[ci].hash == h)
                        })
                        .unwrap_or(0);
                    let prev = cur.saturating_sub(1);
                    let row = self.commits[self.filtered_commit_indices[prev]].clone();
                    self.select_commit(row);
                    cx.notify();
                }
            }
            "down" | "j"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::Changes
                    && !self.any_text_input_focused(window, cx) =>
            {
                let rows: Vec<FileEntry> = self
                    .display_file_items
                    .iter()
                    .filter_map(|it| match it {
                        FileListItem::Row(e) => Some(e.clone()),
                        _ => None,
                    })
                    .collect();
                if !rows.is_empty() {
                    let cur = self
                        .selected_file
                        .as_ref()
                        .and_then(|s| {
                            rows.iter()
                                .position(|r| r.path == s.path && r.staged == s.staged)
                        })
                        .map(|i| (i + 1).min(rows.len() - 1))
                        .unwrap_or(0);
                    self.select_file(rows[cur].clone(), cx);
                    cx.notify();
                }
            }
            "up" | "k"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::Changes
                    && !self.any_text_input_focused(window, cx) =>
            {
                let rows: Vec<FileEntry> = self
                    .display_file_items
                    .iter()
                    .filter_map(|it| match it {
                        FileListItem::Row(e) => Some(e.clone()),
                        _ => None,
                    })
                    .collect();
                if !rows.is_empty() {
                    let cur = self
                        .selected_file
                        .as_ref()
                        .and_then(|s| {
                            rows.iter()
                                .position(|r| r.path == s.path && r.staged == s.staged)
                        })
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(0);
                    self.select_file(rows[cur].clone(), cx);
                    cx.notify();
                }
            }
            "space"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::Changes
                    && !self.any_text_input_focused(window, cx) =>
            {
                if let Some(sel) = self.selected_file.clone() {
                    self.do_stage_toggle(sel);
                    cx.notify();
                }
            }
            "down"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::Stashes
                    && !self.any_text_input_focused(window, cx) =>
            {
                if !self.stashes.is_empty() {
                    let cur = self
                        .selected_stash_ref
                        .as_deref()
                        .and_then(|r| self.stashes.iter().position(|s| s.reference == r))
                        .map(|i| (i + 1).min(self.stashes.len() - 1))
                        .unwrap_or(0);
                    let sref = self.stashes[cur].reference.clone();
                    self.select_stash(sref);
                    cx.notify();
                }
            }
            "up" if self.modal.is_none()
                && self.active_tab == ActiveTab::Stashes
                && !self.any_text_input_focused(window, cx) =>
            {
                if !self.stashes.is_empty() {
                    let cur = self
                        .selected_stash_ref
                        .as_deref()
                        .and_then(|r| self.stashes.iter().position(|s| s.reference == r))
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(0);
                    let sref = self.stashes[cur].reference.clone();
                    self.select_stash(sref);
                    cx.notify();
                }
            }
            "down"
                if self.modal.is_none()
                    && self.active_tab == ActiveTab::Prs
                    && !self.any_text_input_focused(window, cx) =>
            {
                if !self.prs.is_empty() {
                    let cur = self
                        .selected_pr
                        .and_then(|n| self.prs.iter().position(|pr| pr.number == n))
                        .map(|i| (i + 1).min(self.prs.len() - 1))
                        .unwrap_or(0);
                    let num = self.prs[cur].number;
                    self.select_pr(num);
                    cx.notify();
                }
            }
            "up" if self.modal.is_none()
                && self.active_tab == ActiveTab::Prs
                && !self.any_text_input_focused(window, cx) =>
            {
                if !self.prs.is_empty() {
                    let cur = self
                        .selected_pr
                        .and_then(|n| self.prs.iter().position(|pr| pr.number == n))
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(0);
                    let num = self.prs[cur].number;
                    self.select_pr(num);
                    cx.notify();
                }
            }
            "escape" => {
                if self.ctx_menu.is_some() {
                    self.ctx_menu = None;
                    cx.notify();
                } else if self.commit_ctx_menu.is_some() {
                    self.commit_ctx_menu = None;
                    cx.notify();
                } else if self.modal.is_some() {
                    self.settings_confirm_reset_all = false;
                    self.modal = None;
                    self.pending_root_focus = true;
                    cx.notify();
                } else if self.popover != ActivePopover::None {
                    self.popover = ActivePopover::None;
                    self.pending_root_focus = true;
                    cx.notify();
                } else if !self.selected_file_keys.is_empty() {
                    self.selected_file_keys.clear();
                    self.file_select_anchor = None;
                    cx.notify();
                } else if !self.toast_stack.is_empty() {
                    self.toast_stack.pop();
                    cx.notify();
                }
            }
            "tab" if self.modal.is_some() => {
                if ks.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }
            "a" if ctrl && self.modal.is_none() && self.active_tab == ActiveTab::Changes => {
                let any_input_focused = self.any_text_input_focused(window, cx);
                if !any_input_focused {
                    self.select_all_visible_files();
                    cx.notify();
                    cx.stop_propagation();
                }
            }
            "[" if self.modal.is_none() && self.is_viewing_conflict() => {
                self.conflict_nav(-1, cx);
                cx.stop_propagation();
            }
            "]" if self.modal.is_none() && self.is_viewing_conflict() => {
                self.conflict_nav(1, cx);
                cx.stop_propagation();
            }
            "up" if ks.modifiers.alt && self.modal.is_none() && self.is_viewing_conflict() => {
                self.conflict_nav(-1, cx);
                cx.stop_propagation();
            }
            "down" if ks.modifiers.alt && self.modal.is_none() && self.is_viewing_conflict() => {
                self.conflict_nav(1, cx);
                cx.stop_propagation();
            }
            "o" if ctrl
                && ks.modifiers.shift
                && self.modal.is_none()
                && self.is_viewing_conflict() =>
            {
                self.apply_conflict_choice(ConflictBlockChoice::Ours, cx);
                cx.stop_propagation();
            }
            "t" if ctrl
                && ks.modifiers.shift
                && self.modal.is_none()
                && self.is_viewing_conflict() =>
            {
                self.apply_conflict_choice(ConflictBlockChoice::Theirs, cx);
                cx.stop_propagation();
            }
            "b" if ctrl
                && ks.modifiers.shift
                && self.modal.is_none()
                && self.is_viewing_conflict() =>
            {
                self.apply_conflict_choice(ConflictBlockChoice::Both, cx);
                cx.stop_propagation();
            }
            "z" if ctrl
                && ks.modifiers.shift
                && self.modal.is_none()
                && self.is_viewing_conflict() =>
            {
                self.undo_conflict_choice(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_focus = window.focused(cx);
        self.popover = ActivePopover::None;
        self.palette_selected_ix = 0;
        crate::popup_list::reveal_index(&self.palette_scroll, 0);
        self.palette_input.update(cx, |i, cx| i.clear(cx));
        self.modal = Some(Modal::CommandPalette);
        let fh = self.palette_input.read(cx).focus_handle.clone();
        fh.focus(window, cx);
        cx.notify();
    }

    fn drain_events(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let ipc_paths: Vec<PathBuf> = self
            .ipc_rx
            .as_ref()
            .and_then(|r| r.lock().ok())
            .map(|r| r.try_iter().collect())
            .unwrap_or_default();
        for p in ipc_paths {
            changed = true;
            self.open_repo(p, cx);
            self.set_toast("Opened repository in existing window", false);
        }
        let drained: Vec<WorkerEvent> = self
            .rx
            .lock()
            .map(|r| r.try_iter().collect())
            .unwrap_or_default();

        if self
            .config_dirty_since
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(500))
        {
            self.config_dirty_since = None;
            let cfg = self.config.clone();
            std::thread::spawn(move || cfg.save());
        }

        if self.ai_busy {
            if let Some(started) = self.ai_started_at {
                let secs = started.elapsed().as_secs();
                if secs != self.ai_last_elapsed_sec {
                    self.ai_last_elapsed_sec = secs;
                    changed = true;
                }
            }
        }

        for ev in drained {
            changed = true;
            match ev {
                WorkerEvent::Snapshot(path, res, ms) => {
                    // RACE-02: Drop stale snapshots from a previously open repository so fast repo switching
                    // can never revert self.repo_path back to an older tab.
                    if let Some(ref cur) = self.repo_path {
                        if !same_repo_path(cur, &path) {
                            continue;
                        }
                    }
                    self.busy = self.in_flight_writes > 0;
                    if !self.busy {
                        self.busy_label.clear();
                    }
                    self.initial_loading = false;
                    self.initial_loading_repo = None;
                    match res {
                        Ok(snap) => {
                            let prev_sel = self.selected_file.clone();
                            self.repo_path = Some(path.clone());
                            self.index_lock_age_secs =
                                git_ops::detect_index_lock(&path).map(|(_, age)| age);
                            self.status = snap.status;
                            self.branches = snap.branches;
                            self.remotes = snap.remotes;
                            self.stashes = snap.stashes;
                            let dk = format!(
                                "{}::{}",
                                path.to_string_lossy().replace('\\', "/"),
                                self.status.branch
                            );
                            if dk != self.last_draft_key {
                                self.last_draft_key = dk;
                                self.restore_draft_for_current(cx);
                            }
                            self.local_name = snap.local_name;
                            self.local_email = snap.local_email;
                            self.last_refresh_at = Some(Self::now_epoch());
                            self.github_remote = self
                                .remotes
                                .iter()
                                .find(|r| r.name == "origin")
                                .or_else(|| self.remotes.first())
                                .and_then(|r| github::parse_github_remote(&r.url));
                            if self.github_remote.is_some()
                                && !self.pr_initial_count_fetched
                                && !self.prs_loading
                            {
                                self.pr_initial_count_fetched = true;
                                self.load_prs_silent("open", true);
                            }
                            self.diff_cache.clear();
                            self.preflight_cache.clear();
                            self.preflight_inflight.clear();
                            self.rebuild_all_rows();
                            self.rebuild_file_items();
                            self.timing.record(
                                "status_full",
                                "git-cli",
                                ms,
                                self.all_rows.len(),
                                false,
                                false,
                                path.display().to_string(),
                            );
                            if let Some(sel) = prev_sel {
                                if let Some(found) = self
                                    .all_rows
                                    .iter()
                                    .find(|e| e.path == sel.path && e.staged == sel.staged)
                                    .cloned()
                                {
                                    self.select_file(found, cx);
                                } else {
                                    self.selected_file = None;
                                    self.current_diff = None;
                                    self.diff_rows.clear();
                                }
                            } else if let Some(first) = self
                                .all_rows
                                .iter()
                                .find(|e| e.status == FileStatusKind::Conflict)
                                .or_else(|| self.all_rows.first())
                                .cloned()
                            {
                                self.select_file(first, cx);
                            }
                        }
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::IncrementalStatus {
                    paths,
                    staged,
                    unstaged,
                    elapsed_ms,
                } => {
                    self.status
                        .staged
                        .retain(|e| !paths.iter().any(|p| p == &e.path));
                    self.status
                        .unstaged
                        .retain(|e| !paths.iter().any(|p| p == &e.path));
                    self.status.staged.extend(staged);
                    self.status.unstaged.extend(unstaged);
                    self.last_refresh_at = Some(Self::now_epoch());
                    for p in &paths {
                        self.diff_cache.remove(p);
                    }
                    self.rebuild_all_rows();
                    self.rebuild_file_items();
                    self.timing.record(
                        "status_incremental",
                        "gix",
                        elapsed_ms,
                        paths.len(),
                        false,
                        false,
                        format!("{} paths", paths.len()),
                    );
                }
                WorkerEvent::DiffLoaded(req_id, key, res, line_ending, encoding) => {
                    if req_id != self.diff_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.diff_line_ending = line_ending;
                    self.diff_encoding = encoding;
                    match res {
                        Ok(diff) => {
                            self.timing.record(
                                "file_diff",
                                diff.backend,
                                diff.elapsed_ms,
                                diff.lines.len(),
                                false,
                                false,
                                diff.path.clone(),
                            );
                            if self.diff_cache.len() >= 24 {
                                self.diff_cache.clear();
                            }
                            self.diff_cache.insert(key, diff.clone());
                            self.set_current_diff(diff);
                        }
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::RepoWarningsLoaded(ws) => {
                    self.repo_warnings = ws;
                }
                WorkerEvent::RepoExtrasLoaded(has_lfs, sub_cnt) => {
                    self.repo_has_lfs = has_lfs;
                    self.repo_submodule_count = sub_cnt;
                }
                WorkerEvent::ConflictRadarLoaded(repo, ranges) => {
                    self.radar_loading = false;
                    if self
                        .repo_path
                        .as_deref()
                        .is_some_and(|cur| same_repo_path(cur, &repo))
                    {
                        self.radar_pr_ranges = ranges;
                        self.recompute_conflict_radar_hits();
                    }
                }
                WorkerEvent::PreviewDocBadgeLoaded { path, badge } => {
                    if self.selected_file.as_ref().is_some_and(|e| e.path == path) {
                        self.preview_doc_badge = badge;
                    }
                }
                WorkerEvent::ExplorerStatusLoaded(enabled) => {
                    self.explorer_enabled = enabled;
                }
                WorkerEvent::StartupRepoRootDiscovered(root) => {
                    self.open_repo(root, cx);
                }
                WorkerEvent::BranchDiffLoaded {
                    req_gen,
                    commits,
                    paths,
                } => {
                    if req_gen == self.branch_diff_gen {
                        self.branch_diff_commits = commits;
                        self.branch_diff_paths = paths;
                        self.branch_diff_loading = false;
                    }
                }
                WorkerEvent::DeviceFlowStarted(res) => match res {
                    Ok((host, client_id, device_code, user_code, verification_uri, interval)) => {
                        let _ = git_ops::open_url(&verification_uri);
                        self.device_pending =
                            Some((host.clone(), user_code.clone(), verification_uri.clone()));
                        self.set_toast(
                            format!("Enter code {user_code} in browser — waiting for approval…"),
                            false,
                        );
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let step = Duration::from_secs(interval.max(5));
                            for _ in 0..60 {
                                std::thread::sleep(step);
                                match github::poll_device_flow(&host, &client_id, &device_code) {
                                    Ok(github::DeviceFlowPoll::Pending) => continue,
                                    Ok(github::DeviceFlowPoll::AccessToken(tok)) => {
                                        let temp_acc = GitAccount {
                                            id: String::new(),
                                            label: host.clone(),
                                            host: host.clone(),
                                            git_name: String::new(),
                                            git_email: String::new(),
                                            github_login: None,
                                            has_token: true,
                                            is_gcm: false,
                                            is_gh_cli: false,
                                        };
                                        let login = github::verify_user(&temp_acc, &tok)
                                            .map(|u| u.login)
                                            .unwrap_or_else(|_| "github-user".to_string());
                                        let _ = tx.send(WorkerEvent::DeviceFlowDone(Ok((
                                            host, login, tok,
                                        ))));
                                        return;
                                    }
                                    Ok(github::DeviceFlowPoll::Expired) => {
                                        let _ = tx.send(WorkerEvent::DeviceFlowDone(Err(
                                            "Device code expired — try again.".to_string(),
                                        )));
                                        return;
                                    }
                                    Ok(github::DeviceFlowPoll::Denied) => {
                                        let _ = tx.send(WorkerEvent::DeviceFlowDone(Err(
                                            "Authorization denied in browser.".to_string(),
                                        )));
                                        return;
                                    }
                                    Err(e) => {
                                        let _ = tx.send(WorkerEvent::DeviceFlowDone(Err(e)));
                                        return;
                                    }
                                }
                            }
                            let _ = tx.send(WorkerEvent::DeviceFlowDone(Err(
                                "Device Flow timed out.".to_string(),
                            )));
                        });
                    }
                    Err(e) => self.show_error(e),
                },
                WorkerEvent::DeviceFlowDone(res) => {
                    self.device_pending = None;
                    match res {
                        Ok((host, login, tok)) => {
                            let id = format!("dev-{}-{}", host.replace('.', "_"), login);
                            let _ = accounts::store_token(&id, &tok);
                            self.config.accounts.retain(|a| a.id != id);
                            self.config.accounts.push(GitAccount {
                                id: id.clone(),
                                label: format!("@{login}"),
                                host: host.clone(),
                                git_name: login.clone(),
                                git_email: format!("{login}@users.noreply.{host}"),
                                github_login: Some(login.clone()),
                                has_token: true,
                                is_gcm: false,
                                is_gh_cli: false,
                            });
                            self.config.active_account_id = Some(id.clone());
                            if let Some(ref repo) = self.repo_path {
                                self.config.bind_account_to_repo(repo, &id);
                            }
                            self.config.save();
                            self.set_toast(
                                format!("Signed in @{login} ({host}) via Device Flow"),
                                false,
                            );
                        }
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::BranchCleanupLoaded(res) => {
                    if let Some(Modal::BranchCleanup {
                        items,
                        selected,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(list) => {
                                *selected = list
                                    .iter()
                                    .filter(|b| b.merged)
                                    .map(|b| b.name.clone())
                                    .collect();
                                *items = list;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::CleanPreviewLoaded(inc_ign, res) => {
                    if let Some(Modal::CleanFiles {
                        include_ignored,
                        files,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        if *include_ignored == inc_ign {
                            *loading = false;
                            match res {
                                Ok(list) => {
                                    *files = list;
                                    *error = None;
                                }
                                Err(e) => *error = Some(e),
                            }
                        }
                    }
                }
                WorkerEvent::CommitFailed {
                    summary,
                    desc,
                    amend,
                    push_after,
                    error,
                } => {
                    self.busy = false;
                    self.busy_label.clear();
                    self.modal = Some(Modal::CommitHookFailed {
                        summary,
                        desc,
                        amend,
                        push_after,
                        output: error,
                    });
                }
                WorkerEvent::PickaxeLoaded(query, res) => match res {
                    Ok(shas) => {
                        let set: HashSet<String> = shas.into_iter().collect();
                        self.filtered_commit_indices = self
                            .commits
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| set.contains(&c.hash))
                            .map(|(i, _)| i)
                            .collect();
                        let n = self.filtered_commit_indices.len();
                        self.set_toast(format!("Pickaxe -S \"{query}\": {n} commit(s)"), false);
                    }
                    Err(e) => {
                        self.show_error(e);
                    }
                },
                WorkerEvent::InsightsLoaded(res) => {
                    if let Some(Modal::Insights {
                        data,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(info) => {
                                *data = Some(info);
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::BisectUpdated(st, msg_opt) => {
                    let msg_txt = msg_opt.as_ref().and_then(|r| r.as_ref().ok()).cloned();
                    let err_txt = msg_opt.as_ref().and_then(|r| r.as_ref().err()).cloned();
                    if let Some(Modal::Bisect {
                        status,
                        last_output,
                        ..
                    }) = self.modal.as_mut()
                    {
                        *status = st;
                        if let Some(t) = msg_txt.or(err_txt.clone()) {
                            *last_output = Some(t);
                        }
                    }
                    if let Some(e) = err_txt {
                        self.show_error(e);
                    } else {
                        self.refresh_repo();
                    }
                }
                WorkerEvent::CodeSearchLoaded(q, res) => {
                    if let Some(Modal::CodeSearch {
                        query,
                        hits,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        if *query == q {
                            *loading = false;
                            match res {
                                Ok(list) => {
                                    *hits = list;
                                    *error = None;
                                }
                                Err(e) => *error = Some(e),
                            }
                        }
                    }
                }
                WorkerEvent::ReleasesLoaded(res) => {
                    if let Some(Modal::Releases {
                        items,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(list) => {
                                *items = list;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::IssuesLoaded(res) => {
                    if let Some(Modal::Issues {
                        items,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(list) => {
                                *items = list;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::SecurityAlertsLoaded(res) => {
                    if let Some(Modal::SecurityAlerts {
                        items,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(list) => {
                                *items = list;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::RebaseCommitsLoaded(res) => {
                    if let Some(Modal::InteractiveRebase {
                        base_ref,
                        entries,
                        loading,
                        error,
                        ..
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok((br, list)) => {
                                *base_ref = br;
                                *entries = list;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::ImageDiffPairLoaded {
                    key,
                    before_path,
                    after_path,
                    before_bytes,
                    after_bytes,
                } => {
                    if self.image_diff_cache.len() >= 16 {
                        self.image_diff_cache.clear();
                    }
                    self.image_diff_cache
                        .insert(key, (before_path, after_path, before_bytes, after_bytes));
                }
                WorkerEvent::HistoryReset(req_id) => {
                    if is_fresh_generation(req_id, self.history_req_gen.load(Ordering::Relaxed)) {
                        self.history_error = None;
                        if !self.silent_history_refresh {
                            self.commits.clear();
                            self.graph_rows.clear();
                            self.graph_max_lanes = 1;
                            self.filtered_commit_indices.clear();
                            self.history_loading = true;
                        }
                    }
                }
                WorkerEvent::HistoryPage(req_id, page) => {
                    if is_fresh_generation(req_id, self.history_req_gen.load(Ordering::Relaxed)) {
                        if self.silent_history_refresh {
                            self.commits.clear();
                            self.graph_rows.clear();
                            self.graph_max_lanes = 1;
                            self.filtered_commit_indices.clear();
                            self.silent_history_refresh = false;
                        }
                        let start = self.commits.len();
                        let q = self.last_history_filter.trim().to_ascii_lowercase();
                        for (i, c) in page.iter().enumerate() {
                            if Self::commit_matches_query(c, &q) {
                                self.filtered_commit_indices.push(start + i);
                            }
                        }
                        self.commits.extend(page);
                        // Compute graph incrementally on the first page so lanes show right away.
                        if start == 0 {
                            let g = compute_graph(&self.commits);
                            let ml = g.iter().map(|r| r.max_lanes as usize).max().unwrap_or(1);
                            self.graph_rows = g;
                            self.graph_max_lanes = ml;
                        }
                    }
                }
                WorkerEvent::HistoryDone(req_id, total, ms) => {
                    if req_id == self.history_req_gen.load(Ordering::Relaxed) {
                        self.history_loading = false;
                        self.timing.record(
                            "history_stream",
                            "gix",
                            ms,
                            total,
                            false,
                            false,
                            "paged rev_walk",
                        );
                        // Auto-select the first commit if none selected, OR if the previously
                        // selected commit disappeared (e.g., HEAD was amended / rewritten).
                        let sel_missing = self
                            .selected_commit_hash
                            .as_ref()
                            .is_none_or(|sh| !self.commits.iter().any(|c| c.hash == *sh));
                        if sel_missing {
                            if let Some(first) = self.commits.first().cloned() {
                                self.select_commit(first);
                            } else {
                                self.selected_commit_hash = None;
                                self.selected_commit_detail = None;
                                self.selected_commit_file = None;
                                self.selected_commit_files.clear();
                                self.commit_file_items.clear();
                                self.commit_diff_rows.clear();
                            }
                        } else if self.selected_commit_detail.is_none() {
                            if let Some(sel_c) = self
                                .selected_commit_hash
                                .as_ref()
                                .and_then(|sh| self.commits.iter().find(|c| c.hash == *sh).cloned())
                            {
                                self.select_commit(sel_c);
                            }
                        }
                    }
                }
                WorkerEvent::HistoryError(req_id, err) => {
                    if req_id == self.history_req_gen.load(Ordering::Relaxed) {
                        self.history_loading = false;
                        self.history_error = Some(err);
                    }
                }
                WorkerEvent::GraphComputed(req_id, g, ml) => {
                    if req_id == self.history_req_gen.load(Ordering::Relaxed) {
                        self.graph_rows = g;
                        self.graph_max_lanes = ml;
                    }
                }
                WorkerEvent::CommitDetailLoaded(req_id, res, ms) => {
                    if req_id != self.commit_detail_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.commit_detail_loading = false;
                    match res {
                        Ok(det) => {
                            self.timing.record(
                                "commit_detail",
                                "git-cli",
                                ms,
                                det.files.len(),
                                false,
                                false,
                                det.short_hash.clone(),
                            );
                            self.commit_detail_error = None;
                            self.pending_large_diff = None;
                            let file_set: HashSet<String> =
                                det.files.iter().map(|f| f.path.clone()).collect();
                            self.selected_commit_files.retain(|p| file_set.contains(p));
                            let is_large = det.files.len() >= LARGE_COMMIT_FILES_THRESHOLD
                                || det.total_additions.saturating_add(det.total_deletions)
                                    >= LARGE_COMMIT_LINES_THRESHOLD;
                            let first_file =
                                (!is_large).then(|| det.files.first().cloned()).flatten();
                            let hash = det.hash.clone();
                            self.selected_commit_detail = Some(det);
                            self.commit_body_expanded = false;
                            self.commit_collapsed_dirs.clear();
                            self.last_commit_file_filter.clear();
                            self.commit_pane_max = CommitPaneMax::None;
                            self.rebuild_commit_file_items();
                            if let Some(ff) = first_file {
                                self.request_commit_file_diff(
                                    hash,
                                    ff.path,
                                    ff.additions,
                                    ff.deletions,
                                    false,
                                );
                            } else {
                                self.selected_commit_file = None;
                                self.selected_commit_diff = None;
                                self.commit_diff_rows.clear();
                                self.commit_diff_loading = false;
                                self.commit_diff_error = None;
                            }
                        }
                        Err(e) => {
                            self.commit_detail_error = Some(e);
                            self.commit_file_items.clear();
                            self.commit_files_matched_count = 0;
                        }
                    }
                }
                WorkerEvent::CommitDiffLoaded(req_id, res) => {
                    if req_id != self.commit_diff_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.commit_diff_loading = false;
                    match res {
                        Ok(d) => {
                            self.commit_diff_error = None;
                            self.commit_diff_lang = Lang::from_path(&d.path);
                            self.commit_collapsed_hunks.clear();
                            self.selected_commit_diff = Some(d);
                            self.rebuild_commit_diff_rows();
                            self.commit_diff_scroll
                                .scroll_to_item(0, ScrollStrategy::Top);
                        }
                        Err(e) => {
                            self.commit_diff_error = Some(e);
                            self.commit_diff_rows.clear();
                        }
                    }
                }
                WorkerEvent::BlameLoaded(path, res) => {
                    if let Some(Modal::Blame {
                        path: mp,
                        lines,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        if mp == &path {
                            *loading = false;
                            match res {
                                Ok(ls) => {
                                    *lines = ls;
                                    *error = None;
                                }
                                Err(e) => *error = Some(e),
                            }
                        }
                    }
                }
                WorkerEvent::FileHistoryLoaded(path, res) => {
                    if let Some(Modal::FileHistory {
                        path: mp,
                        commits,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        if mp == &path {
                            *loading = false;
                            match res {
                                Ok(cs) => {
                                    *commits = cs;
                                    *error = None;
                                }
                                Err(e) => *error = Some(e),
                            }
                        }
                    }
                }
                WorkerEvent::StashFilesLoaded(req_id, reference, files) => {
                    if req_id != self.stash_files_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.stash_files_loading = false;
                    let first = files.first().map(|f| f.path.clone());
                    self.stash_files = files;
                    if let Some(fp) = first {
                        self.select_stash_file(reference, fp);
                    } else {
                        self.selected_stash_file = None;
                        self.selected_stash_diff = None;
                        self.stash_diff_rows.clear();
                        self.stash_diff_loading = false;
                        self.stash_diff_error = None;
                    }
                }
                WorkerEvent::StashDiffLoaded(req_id, res) => {
                    if req_id != self.stash_diff_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.stash_diff_loading = false;
                    match res {
                        Ok(d) => {
                            self.stash_diff_error = None;
                            self.stash_diff_lang = Lang::from_path(&d.path);
                            self.stash_collapsed_hunks.clear();
                            self.selected_stash_diff = Some(d);
                            self.rebuild_stash_diff_rows();
                            self.stash_diff_scroll
                                .scroll_to_item(0, ScrollStrategy::Top);
                        }
                        Err(e) => {
                            self.stash_diff_error = Some(e);
                            self.stash_diff_rows.clear();
                        }
                    }
                }
                WorkerEvent::TagsLoaded(res) => {
                    if let Some(Modal::Tags {
                        tags,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(t) => {
                                *tags = t;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::WorktreesLoaded(res) => {
                    if let Some(Modal::Worktrees {
                        list,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(w) => {
                                *list = w;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::ReflogLoaded(res) => {
                    if let Some(Modal::Reflog {
                        entries,
                        loading,
                        error,
                    }) = self.modal.as_mut()
                    {
                        *loading = false;
                        match res {
                            Ok(r) => {
                                *entries = r;
                                *error = None;
                            }
                            Err(e) => *error = Some(e),
                        }
                    }
                }
                WorkerEvent::PreflightLoaded(target, res) => {
                    self.preflight_inflight.remove(&target);
                    if self.preflight_cache.len() >= 64 {
                        self.preflight_cache.clear();
                    }
                    self.preflight_cache.insert(target, res);
                }
                WorkerEvent::TimeMachineLoaded(items) => {
                    self.tm_loading = false;
                    self.tm_items = items;
                }
                WorkerEvent::MissionControlLoaded(over) => {
                    self.mc_loading = false;
                    self.mc_repos = over;
                }
                WorkerEvent::MissionControlRepoUpdated(one) => {
                    if let Some(slot) = self.mc_repos.iter_mut().find(|r| r.path == one.path) {
                        *slot = one;
                    }
                }
                WorkerEvent::ConflictLoaded(path, res, ms) => {
                    if self.selected_file.as_ref().is_some_and(|e| e.path == path) {
                        self.conflict_loading = false;
                        self.conflict_parse_ms = ms;
                        match res {
                            Ok(cf) => {
                                let n = cf.blocks.len();
                                self.timing.record(
                                    "conflict_parse",
                                    "fs",
                                    ms,
                                    n,
                                    false,
                                    false,
                                    cf.path.clone(),
                                );
                                self.conflict_error = None;
                                self.conflict_active_idx = 0;
                                self.conflict_ai_explanation = None;
                                self.conflict_choices = vec![ConflictBlockChoice::Unresolved; n];
                                self.conflict_results = vec![String::new(); n];
                                self.conflict_undo_stack.clear();
                                if let Some(ref repo) = self.repo_path {
                                    if let Some(draft) =
                                        git_ops::load_conflict_draft(repo, &cf.path)
                                    {
                                        let parts: Vec<&str> =
                                            draft.split("\n<<<OXIDE_BLK>>>\n").collect();
                                        if parts.len() == n {
                                            for (i, part) in parts.into_iter().enumerate() {
                                                if !part.is_empty() {
                                                    self.conflict_results[i] = part.to_string();
                                                    self.conflict_choices[i] =
                                                        ConflictBlockChoice::Manual;
                                                }
                                            }
                                            self.set_toast(
                                                "Restored saved conflict draft after reload/crash",
                                                false,
                                            );
                                        }
                                    }
                                }
                                self.current_conflict = Some(cf);
                                self.sync_result_input_from_active(cx);
                                self.rebuild_file_items();
                            }
                            Err(e) => {
                                self.conflict_error = Some(e);
                                self.current_conflict = None;
                            }
                        }
                    }
                }
                WorkerEvent::CommitUndone(res) => {
                    self.busy = false;
                    self.busy_label.clear();
                    match res {
                        Ok(u) => {
                            let s = u.summary.clone();
                            let d = u.description.clone();
                            self.redo_commit_stack.push(u);
                            self.commit_summary_input
                                .update(cx, |i, cx| i.set_value(s, cx));
                            self.commit_desc_input
                                .update(cx, |i, cx| i.set_value(d, cx));
                            self.set_toast(
                                "Undid last commit (changes kept staged — Redo available)",
                                false,
                            );
                            self.refresh_repo();
                        }
                        Err(e) => {
                            if is_merge_conflict_error(&e) {
                                self.modal = None;
                                self.active_tab = ActiveTab::Changes;
                                self.refresh_repo();
                            }
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::HeadMessageLoaded(res) => {
                    if let Ok((s, d)) = res {
                        if self.amend_mode {
                            self.commit_summary_input
                                .update(cx, |i, cx| i.set_value(s, cx));
                            self.commit_desc_input
                                .update(cx, |i, cx| i.set_value(d, cx));
                        }
                    }
                }
                WorkerEvent::DetectedId(det) => self.detected = det,
                WorkerEvent::PrsLoaded(req_gen, res) => {
                    if !is_fresh_generation(req_gen, self.pr_list_req_gen.load(Ordering::Relaxed)) {
                        continue;
                    }
                    self.prs_loading = false;
                    let now = Instant::now();
                    match res {
                        Ok(list) => {
                            self.gh_rate_limit.on_success();
                            let keep = self
                                .selected_pr
                                .filter(|num| list.iter().any(|p| p.number == *num));
                            self.prs = list;
                            if self.pr_state_filter == "open" {
                                self.open_pr_count = self.prs.len();
                            } else if self.pr_state_filter == "all" {
                                self.open_pr_count = self
                                    .prs
                                    .iter()
                                    .filter(|p| p.state.eq_ignore_ascii_case("open"))
                                    .count();
                            }
                            self.prs_error = None;
                            if let Some(num) = keep {
                                self.selected_pr = Some(num);
                            } else if let Some(first) = self.prs.first().map(|p| p.number) {
                                self.select_pr(first);
                            } else {
                                self.selected_pr = None;
                                self.pr_files.clear();
                            }
                            self.spawn_conflict_radar_scan();
                        }
                        Err(e) => {
                            self.gh_rate_limit.on_error(&e, now);
                            if self.prs.is_empty() {
                                self.selected_pr = None;
                                self.pr_files.clear();
                            }
                            self.prs_error = Some(e);
                        }
                    }
                }
                WorkerEvent::PrFilesLoaded(req_gen, res) => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        self.pr_files_loading = false;
                        match res {
                            Ok(files) => {
                                self.pr_files = files;
                                self.pr_files_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                if !self.pr_files.is_empty()
                                    && self
                                        .selected_pr_file_ix
                                        .is_none_or(|i| i >= self.pr_files.len())
                                {
                                    self.select_pr_file(0);
                                }
                            }
                            Err(e) => {
                                self.pr_files.clear();
                                self.show_error(e);
                            }
                        }
                    }
                }
                WorkerEvent::PrDetailLoaded(req_gen, res) => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        if let Ok((detail, settings)) = res {
                            if let Some(Modal::MergePr { merge_state, .. }) = self.modal.as_mut() {
                                *merge_state = detail.mergeable_state.clone();
                            }
                            self.pr_detail = Some(detail);
                            self.pr_merge_settings = settings;
                        }
                    }
                }
                WorkerEvent::PrConversationLoaded(req_gen, res) => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        if let Ok(items) = res {
                            self.pr_timeline = items;
                        }
                    }
                }
                WorkerEvent::PrCommitsLoaded(req_gen, res) => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        if let Ok(items) = res {
                            self.pr_commits = items;
                        }
                    }
                }
                WorkerEvent::PrInlineCommentsLoaded(req_gen, res) => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        if let Ok(items) = res {
                            self.pr_inline_comments = items;
                        }
                    }
                }
                WorkerEvent::AiCommitSuggested(res) => {
                    self.ai_busy = false;
                    match res {
                        Ok((summary, body, reply)) => {
                            if !summary.is_empty() {
                                self.commit_summary_input
                                    .update(cx, |i, cx| i.set_value(summary, cx));
                            }
                            if !body.is_empty() {
                                self.commit_desc_input
                                    .update(cx, |i, cx| i.set_value(body, cx));
                            }
                            self.save_current_draft(cx);
                            let red = if reply.redacted_count > 0 {
                                format!(" · {} secret(s) redacted", reply.redacted_count)
                            } else {
                                String::new()
                            };
                            self.set_toast(
                                format!(
                                    "Commit drafted by {} ({} ms){red}",
                                    reply.model, reply.elapsed_ms
                                ),
                                false,
                            );
                        }
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::AiPrDrafted(res) => {
                    self.ai_busy = false;
                    match res {
                        Ok((title, body, reply)) => {
                            if !title.is_empty() {
                                self.pr_create_title_input
                                    .update(cx, |i, cx| i.set_value(title, cx));
                            }
                            if !body.is_empty() {
                                self.pr_create_body_input
                                    .update(cx, |i, cx| i.set_value(body, cx));
                            }
                            let red = if reply.redacted_count > 0 {
                                format!(" · {} secret(s) redacted", reply.redacted_count)
                            } else {
                                String::new()
                            };
                            self.set_toast(
                                format!(
                                    "PR drafted by {} ({} ms){red}",
                                    reply.model, reply.elapsed_ms
                                ),
                                false,
                            );
                        }
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::AiConflictDrafted {
                    block_idx,
                    explain_only,
                    result,
                } => {
                    self.ai_busy = false;
                    match result {
                        Ok(reply) => {
                            if explain_only {
                                self.conflict_ai_explanation = Some(reply.text.trim().to_string());
                                self.set_toast(
                                    format!(
                                        "Explained conflict via {} ({} ms)",
                                        reply.model, reply.elapsed_ms
                                    ),
                                    false,
                                );
                            } else if block_idx < self.conflict_choices.len() {
                                let merged = oxide_core::ai::strip_code_fences(&reply.text);
                                self.conflict_pending_ai_draft = Some((block_idx, merged));
                                self.set_toast(
                                    format!(
                                        "AI draft ready ({} ms) — preview and click Apply draft",
                                        reply.elapsed_ms
                                    ),
                                    false,
                                );
                            }
                        }
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::AiSettingsTestDone(res) => {
                    self.settings_ai_status_msg = match res {
                        Ok(msg) => Some((true, msg)),
                        Err(e) => Some((false, e)),
                    };
                }
                WorkerEvent::AiLocalDetected { probes, manual } => {
                    let n = probes.len();
                    self.ai_local_probes = probes;
                    if manual {
                        self.settings_ai_status_msg = if n == 0 {
                            Some((
                                false,
                                "No local Ollama (11434) or LM Studio (1234) server detected."
                                    .to_string(),
                            ))
                        } else {
                            let w = if n == 1 { "server" } else { "servers" };
                            Some((
                                true,
                                format!("Detected {n} local AI {w} — click Use below."),
                            ))
                        };
                    }
                }
                WorkerEvent::AiClisScanned { clis, manual } => {
                    let n = clis.len();
                    self.ai_detected_clis = clis;
                    if manual {
                        self.settings_ai_status_msg = if n == 0 {
                            Some((
                                false,
                                "No AI CLIs found on PATH (claude, codex, gemini, gh).".to_string(),
                            ))
                        } else {
                            let w = if n == 1 { "CLI" } else { "CLIs" };
                            Some((true, format!("Found {n} AI {w} on PATH.")))
                        };
                    }
                }
                WorkerEvent::AiModelsFetched { generation, result } => {
                    if generation != self.ai_fetch_gen {
                        // Ignore stale responses from an earlier provider switch.
                    } else {
                        match result {
                            Ok(models) => {
                                let n = models.len();
                                self.ai_available_models = models;
                                self.settings_ai_status_msg = Some((
                                    true,
                                    format!(
                                        "Loaded {n} models — click Fast or Smart on any chip below."
                                    ),
                                ));
                            }
                            Err(e) => {
                                self.settings_ai_status_msg = Some((false, e));
                            }
                        }
                    }
                }
                WorkerEvent::AiStreamChunk { title, chunk } => {
                    if let Some(Modal::AiResult {
                        title: cur_t,
                        content,
                        ..
                    }) = self.modal.as_mut()
                    {
                        if *cur_t == title {
                            if content == "Streaming response…" {
                                content.clear();
                            }
                            content.push_str(&chunk);
                        }
                    }
                }
                WorkerEvent::AiSplitCommitsLoaded(res) => {
                    self.ai_busy = false;
                    match res {
                        Ok(groups) if !groups.is_empty() => {
                            self.modal = Some(Modal::AiSplitCommits { groups });
                        }
                        Ok(_) => self.set_toast(
                            "AI did not return distinct commit groups — try staging more files.",
                            false,
                        ),
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::AiNlActionMatched(res) => {
                    self.ai_busy = false;
                    match res {
                        Ok(Some(id)) => {
                            if let Some(spec) = crate::action_registry::ACTION_REGISTRY
                                .iter()
                                .find(|a| a.id == id)
                            {
                                self.palette_input
                                    .update(cx, |i, cx| i.set_value(spec.label, cx));
                                self.set_toast(format!("AI matched action: {}", spec.label), false);
                            } else {
                                self.set_toast("No matching command found.", false);
                            }
                        }
                        Ok(None) => {
                            self.set_toast("AI could not match a command — try rephrasing.", false)
                        }
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::AiTextResult {
                    title,
                    subtitle,
                    pr_number,
                    error_actions,
                    is_review,
                    result,
                } => {
                    let was_cancelled = self.ai_cancel.load(Ordering::Relaxed);
                    self.ai_busy = false;
                    self.ai_started_at = None;
                    if was_cancelled {
                        continue;
                    }
                    match result {
                        Ok(reply) => {
                            let toks = oxide_core::ai::estimate_tokens(&reply.text);
                            if let Some(usd) = oxide_core::ai::estimate_input_cost_usd(
                                self.config.ai.provider,
                                &reply.model,
                                toks,
                            ) {
                                let mk = oxide_core::ai::current_month_key();
                                self.config.ai.record_spend(&mk, usd);
                                self.config.save();
                            }
                            let red = if reply.redacted_count > 0 {
                                format!(" · {} secret(s) redacted", reply.redacted_count)
                            } else {
                                String::new()
                            };
                            let tok_badge = oxide_core::ai::format_token_cost_badge(
                                self.config.ai.provider,
                                &reply.model,
                                &reply.text,
                            );
                            let full_sub = format!(
                                "{subtitle} · {} ({} ms) · {tok_badge}{red}",
                                reply.model, reply.elapsed_ms
                            );
                            self.modal = Some(Modal::AiResult {
                                title,
                                subtitle: full_sub,
                                content: reply.text.trim().to_string(),
                                pr_number,
                                error_actions,
                                is_review,
                            });
                        }
                        Err(e) => {
                            if matches!(self.modal, Some(Modal::AiResult { content: ref c, .. }) if Self::is_ai_loading_placeholder(c))
                            {
                                self.modal = None;
                            }
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::AiHistoryFilter(res) => {
                    self.ai_busy = false;
                    match res {
                        Ok((term, reply)) => {
                            if term.is_empty() {
                                self.set_toast(
                                    "AI could not derive a filter keyword — try rephrasing.",
                                    false,
                                );
                            } else {
                                self.history_filter_input
                                    .update(cx, |i, cx| i.set_value(term.clone(), cx));
                                self.last_history_filter = term.clone();
                                self.apply_history_filter();
                                self.history_scroll.scroll_to_item(0, ScrollStrategy::Top);
                                self.set_toast(
                                    format!("AI filter: \"{term}\" ({} ms)", reply.elapsed_ms),
                                    false,
                                );
                            }
                        }
                        Err(e) => self.show_error(e),
                    }
                }
                WorkerEvent::PrMetaLoaded {
                    req_gen,
                    labels,
                    reviewers,
                    assignees,
                } => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        self.pr_labels = labels;
                        self.pr_reviewers = reviewers;
                        self.pr_assignees = assignees;
                    }
                }
                WorkerEvent::PrChecksLoaded { req_gen, runs } => {
                    if req_gen == self.pr_files_req_gen.load(Ordering::Relaxed) {
                        self.pr_checks_runs = runs;
                        self.pr_checks_loading = false;
                    }
                }
                WorkerEvent::PrReviewAccepted => {
                    self.pr_pending_review.clear();
                    self.pr_review_input.update(cx, |i, cx| i.clear(cx));
                    self.modal = None;
                }
                WorkerEvent::CherryPickCompareLoaded(req_id, res) => {
                    if req_id != self.cp_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    self.cp_loading = false;
                    match res {
                        Ok(data) => {
                            self.cp_error = None;
                            self.cp_compare_data = Some(data);
                        }
                        Err(e) => self.cp_error = Some(e),
                    }
                }
                WorkerEvent::CherryPickMetaLoaded {
                    req_id,
                    ahead,
                    behind,
                    matched_shas,
                } => {
                    if req_id != self.cp_req_gen.load(Ordering::Relaxed) {
                        continue;
                    }
                    if let Some(ref mut d) = self.cp_compare_data {
                        d.ahead = ahead;
                        d.behind = behind;
                        if !matched_shas.is_empty() {
                            for c in &mut d.source_commits {
                                if matched_shas.contains(&c.hash) {
                                    c.already_applied = true;
                                }
                            }
                        }
                    }
                }
                WorkerEvent::CherryPickBatchDone {
                    target_branch,
                    orig_sha,
                    applied,
                    res,
                } => {
                    self.busy = false;
                    self.busy_label.clear();
                    match res {
                        Ok(()) => {
                            let n = applied.len();
                            let applied_set: HashSet<String> = applied.into_iter().collect();
                            self.cp_last_undo = Some((target_branch.clone(), orig_sha));
                            self.cp_selected.clear();
                            if let Some(ref d) = self.cp_compare_data {
                                let s = d.source_branch.clone();
                                let t = d.target_branch.clone();
                                self.load_cherry_pick_compare(s, t, applied_set);
                            }
                            self.set_toast(format!("Cherry-picked {n} commit(s) onto '{target_branch}' (temp worktree clean)"), false);
                            self.refresh_repo();
                        }
                        Err(e) => {
                            if is_merge_conflict_error(&e) {
                                self.modal = None;
                                self.active_tab = ActiveTab::Changes;
                                self.refresh_repo();
                            }
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::PrMerged {
                    pr_number,
                    head_ref,
                    base_ref,
                    res,
                } => {
                    self.busy = false;
                    self.busy_label.clear();
                    match res {
                        Ok(()) => {
                            let is_default = self.pr_merge_settings.default_branch.as_deref()
                                == Some(head_ref.as_str());
                            let is_protected =
                                is_default || self.config.is_protected_branch(&head_ref);
                            let is_fork = head_ref.contains(':');
                            let is_checked_out = self.status.branch == head_ref;
                            let (local_exists, remote_exists, unmerged_commits) =
                                if let Some(ref repo) = self.repo_path {
                                    let loc =
                                        git_ops::rev_parse_branch_sha(repo, &head_ref).is_some();
                                    let rem = !is_fork
                                        && git_ops::remote_branch_exists(repo, "origin", &head_ref);
                                    let unm = if loc && !is_default {
                                        git_ops::count_unique_local_commits(repo, &head_ref)
                                    } else {
                                        0
                                    };
                                    (loc, rem, unm)
                                } else {
                                    (false, !is_fork, 0)
                                };
                            self.set_toast(format!("Merged PR #{pr_number}"), false);
                            self.apply_refresh(invalidation_for(WriteAction::MergePr), true);
                            if let Some(ref repo) = self.repo_path {
                                refresh::write_cross_tab_ping(
                                    repo,
                                    self.self_tab_id,
                                    invalidation_for(WriteAction::MergePr),
                                );
                                // Silently fetch so the new remote merge/squash commit and Pull count appear automatically
                                let fetch_repo = repo.clone();
                                let (h, tok) = self.active_auth();
                                let fetch_tx = self.tx.clone();
                                std::thread::spawn(move || {
                                    if git_ops::fetch_remote(
                                        &fetch_repo,
                                        h.as_deref(),
                                        tok.as_deref(),
                                        false,
                                    )
                                    .is_ok()
                                    {
                                        let _ = fetch_tx
                                            .send(WorkerEvent::WatchEvent(WatchUpdate::RefsChange));
                                    }
                                });
                            }
                            if let Some(pref) =
                                self.config.after_merge_choice.filter(|_| !is_default)
                            {
                                let (want_loc, want_rem) = pref.flags();
                                let do_loc = want_loc && local_exists && !is_protected;
                                let do_rem = want_rem && remote_exists && !is_fork && !is_protected;
                                if do_loc || do_rem {
                                    self.do_after_merge_delete(
                                        head_ref,
                                        base_ref,
                                        do_loc,
                                        do_rem,
                                        unmerged_commits > 0,
                                    );
                                }
                            } else {
                                self.after_merge_del_local =
                                    local_exists && !is_default && !is_protected;
                                self.after_merge_del_remote =
                                    remote_exists && !is_default && !is_protected && !is_fork;
                                self.after_merge_remember = false;
                                self.modal = Some(Modal::AfterMergeCleanup {
                                    pr_number,
                                    head_ref,
                                    base_ref,
                                    is_default,
                                    is_protected,
                                    is_fork,
                                    is_checked_out,
                                    local_exists,
                                    remote_exists,
                                    unmerged_commits,
                                });
                            }
                        }
                        Err(e) => {
                            if is_merge_conflict_error(&e) {
                                self.modal = None;
                                self.active_tab = ActiveTab::Changes;
                                self.apply_refresh(
                                    RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR),
                                    true,
                                );
                            }
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::ActionsLoaded(res) => {
                    self.modal = Some(match res {
                        Ok(runs) => Modal::Actions {
                            runs,
                            loading: false,
                            error: None,
                        },
                        Err(e) => Modal::Actions {
                            runs: Vec::new(),
                            loading: false,
                            error: Some(e),
                        },
                    });
                }
                WorkerEvent::SubmodulesLfsLoaded(submodules, has_lfs) => {
                    self.modal = Some(Modal::SubmodulesLfs {
                        submodules,
                        has_lfs,
                        loading: false,
                        error: None,
                    });
                }
                WorkerEvent::BranchCompareLoaded { base, compare, res } => {
                    self.modal = Some(match res {
                        Ok((commits, files)) => Modal::CompareBranches {
                            base,
                            compare,
                            commits,
                            files,
                            loading: false,
                            error: None,
                        },
                        Err(e) => Modal::CompareBranches {
                            base,
                            compare,
                            commits: Vec::new(),
                            files: Vec::new(),
                            loading: false,
                            error: Some(e),
                        },
                    });
                }
                WorkerEvent::GitHubRepos(res) => {
                    self.loading_repos = false;
                    match res {
                        Ok(list) => self.github_repos = list,
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::GcmLoginDone {
                    host,
                    before,
                    result,
                    bind_repo,
                    retry_fetch,
                } => {
                    self.busy = false;
                    self.busy_label.clear();
                    match result {
                        Ok(after) => {
                            let picked = after
                                .iter()
                                .find(|a| !before.iter().any(|b| b.eq_ignore_ascii_case(a)))
                                .or_else(|| after.first())
                                .cloned();
                            if let Some(login) = picked {
                                self.bind_gcm_account(host.clone(), login.clone(), bind_repo);
                                self.set_toast(
                                    format!("Signed in via browser as @{login} ({host})"),
                                    false,
                                );
                                if retry_fetch {
                                    self.modal = None;
                                    self.do_fetch();
                                }
                            } else {
                                self.set_toast(
                                    "Browser sign-in completed. Click Re-detect.",
                                    false,
                                );
                            }
                            self.refresh_detected_identity();
                        }
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                }
                WorkerEvent::ActionDone {
                    message,
                    refresh,
                    optimistic_id,
                    clear_commit,
                    open_path,
                } => {
                    self.in_flight_writes = self.in_flight_writes.saturating_sub(1);
                    self.busy = self.in_flight_writes > 0;
                    if !self.busy {
                        self.busy_label.clear();
                    }
                    self.is_offline = false;
                    if let Some(oid) = optimistic_id {
                        self.optimistic_rollbacks.remove(&oid);
                    }
                    let is_rm_files = message.starts_with("Amended HEAD — removed ")
                        || message.starts_with("Created commit removing ");
                    let flush_queued_push =
                        self.queued_push && message.to_ascii_lowercase().contains("fetch");
                    if flush_queued_push {
                        self.queued_push = false;
                    }
                    let keep_undo = self.toast_stack.iter().any(|t| {
                        t.actions.iter().any(|a| matches!(a, ToastAction::Undo(_)))
                            && t.shown_at.elapsed() < Duration::from_secs(2)
                    });
                    if !keep_undo {
                        let lower_m = message.to_ascii_lowercase();
                        if lower_m.starts_with("fetched ") || lower_m.contains("up to date") {
                            self.has_fetched_repo = true;
                        }
                        if lower_m.starts_with("fetched ") && lower_m.contains("new commit") {
                            self.push_toast(
                                ToastKind::Info,
                                message,
                                None,
                                vec![ToastAction::Pull, ToastAction::ViewChanges],
                            );
                        } else if lower_m.contains("up to date") {
                            self.push_toast(ToastKind::Info, message, None, Vec::new());
                        } else {
                            self.push_toast(ToastKind::Success, message, None, Vec::new());
                        }
                    }
                    if clear_commit {
                        self.motion.on_commit_success();
                        self.commit_summary_input.update(cx, |i, cx| i.clear(cx));
                        self.commit_desc_input.update(cx, |i, cx| i.clear(cx));
                    }
                    if !refresh.is_empty() {
                        let reduced =
                            crate::motion::effective_reduced_motion(self.config.reduced_motion);
                        self.motion.on_refresh_changed(reduced);
                    }
                    if is_rm_files {
                        self.selected_commit_hash = None;
                        self.selected_commit_detail = None;
                        self.selected_commit_file = None;
                        self.selected_commit_files.clear();
                        self.selected_commit_diff = None;
                        self.commit_diff_rows.clear();
                    }
                    if flush_queued_push {
                        self.do_push(false);
                    } else if let Some(p) = open_path {
                        self.open_repo(p, cx);
                    } else if !refresh.is_empty() {
                        self.apply_refresh(refresh, true);
                        if let Some(ref repo) = self.repo_path {
                            refresh::write_cross_tab_ping(repo, self.self_tab_id, refresh);
                        }
                    }
                }
                WorkerEvent::BranchDeletedToast {
                    message,
                    repo,
                    branch,
                    sha,
                } => {
                    self.push_toast(
                        ToastKind::Success,
                        message,
                        None,
                        vec![ToastAction::RestoreBranch { repo, branch, sha }],
                    );
                }
                WorkerEvent::ActionError {
                    error,
                    optimistic_id,
                } => {
                    self.in_flight_writes = self.in_flight_writes.saturating_sub(1);
                    self.busy = self.in_flight_writes > 0;
                    if !self.busy {
                        self.busy_label.clear();
                    }
                    self.gh_rate_limit.on_error(&error, Instant::now());
                    if let Some(oid) = optimistic_id {
                        if let Some(rb) = self.optimistic_rollbacks.remove(&oid) {
                            refresh::apply_optimistic_rollback(
                                rb,
                                &mut self.prs,
                                &mut self.pr_inline_comments,
                                &mut self.pr_resolved_comment_ids,
                            );
                        }
                    }
                    self.handle_git_error(error);
                }
                WorkerEvent::DiscardBackupReady {
                    repo,
                    rel_path,
                    backup,
                } => {
                    self.discard_backup_stack.push((
                        repo.clone(),
                        rel_path.clone(),
                        backup.clone(),
                    ));
                    if self.discard_backup_stack.len() > 20 {
                        self.discard_backup_stack.remove(0);
                    }
                    self.set_toast_with_undo(
                        format!("Discarded {rel_path}"),
                        UndoAction::RestoreDiscard {
                            repo,
                            rel_path,
                            backup,
                        },
                    );
                }
                WorkerEvent::Error(e) => {
                    self.busy = false;
                    self.busy_label.clear();
                    self.gh_rate_limit.on_error(&e, Instant::now());
                    self.handle_git_error(e);
                }
                WorkerEvent::WatchEvent(ev) => match ev {
                    WatchUpdate::CrossTabPing => {
                        if let Some(ref repo) = self.repo_path {
                            if let Some(scope) =
                                refresh::read_cross_tab_ping(repo, self.self_tab_id)
                            {
                                self.apply_refresh(scope, true);
                            }
                        }
                    }
                    WatchUpdate::RefsChange => {
                        self.apply_refresh(
                            RefreshScope::CHANGES
                                .union(RefreshScope::BRANCHES)
                                .union(RefreshScope::TAGS)
                                .union(RefreshScope::STASHES)
                                .union(RefreshScope::HISTORY)
                                .union(RefreshScope::STATUS_BAR),
                            true,
                        );
                    }
                    WatchUpdate::StructuralChange => {
                        self.apply_refresh(
                            RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR),
                            true,
                        );
                    }
                    WatchUpdate::IncrementalPaths(paths) => {
                        if let Some(repo) = self.repo_path.clone() {
                            let tx = self.tx.clone();
                            std::thread::spawn(move || {
                                let t0 = Instant::now();
                                if let Ok((staged, unstaged)) =
                                    git_ops::fetch_status_incremental_gix(&repo, &paths)
                                {
                                    let _ = tx.send(WorkerEvent::IncrementalStatus {
                                        paths,
                                        staged,
                                        unstaged,
                                        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                                    });
                                }
                            });
                        }
                    }
                },
            }
        }

        if self.config.auto_fetch_enabled
            && !self.busy
            && self.repo_path.is_some()
            && !self.remotes.is_empty()
            && self.last_auto_fetch.elapsed()
                >= Duration::from_secs(self.config.auto_fetch_interval_secs.max(60))
        {
            self.last_auto_fetch = Instant::now();
            if let Some(repo) = self.repo_path.clone() {
                let (host, tok) = self.active_auth();
                let gh_bg = self.github_remote.clone();
                let prev_behind = self.status.behind;
                let lock = self.write_lock.clone();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if let (Some(_gh), Some(tk)) = (gh_bg, &tok) {
                        let h = host.as_deref().unwrap_or("github.com");
                        if let Ok(items) = github::list_user_notifications(h, tk) {
                            if !items.is_empty() {
                                let msg = format!("GitHub: {} unread notification(s)", items.len());
                                git_ops::send_windows_toast("OxideGit — GitHub", &msg);
                            }
                        }
                    }
                    if git_ops::fetch_remote(&repo, host.as_deref(), tok.as_deref(), false).is_ok()
                    {
                        let new_behind = git_ops::fetch_snapshot(&repo)
                            .map(|s| s.status.behind)
                            .unwrap_or(prev_behind);
                        let msg = if new_behind > prev_behind {
                            let delta = new_behind - prev_behind;
                            format!(
                                "Auto-fetch: {delta} new commit{} to pull",
                                if delta == 1 { "" } else { "s" }
                            )
                        } else {
                            "Auto-fetch: up to date".to_string()
                        };
                        if new_behind > prev_behind {
                            git_ops::send_windows_toast("OxideGit — New Commits", &msg);
                            let _ = tx.send(WorkerEvent::ActionDone {
                                message: msg,
                                refresh: invalidation_for(WriteAction::Fetch),
                                optimistic_id: None,
                                clear_commit: false,
                                open_path: None,
                            });
                        }
                    }
                });
            }
        }

        // Window focus & long-idle silent refresh (Phase 12 #12)
        let now = Instant::now();
        let prev_focused = self.last_win_focused;
        let now_focused = self.win_focused;
        self.last_win_focused = now_focused;
        if self.repo_path.is_some()
            && !self.busy
            && refresh::should_refresh_on_focus(
                prev_focused,
                now_focused,
                self.last_any_refresh,
                now,
                Duration::from_secs(120),
            )
        {
            let mut scope = RefreshScope::ALL_LOCAL;
            if self.github_remote.is_some() && !self.gh_rate_limit.is_backed_off(now) {
                scope.insert(RefreshScope::PRS.union(RefreshScope::CHECKS));
                self.gh_rate_limit.mark_polled(now);
            }
            self.apply_refresh(scope, true);
        }

        // Rate-limit-aware background GitHub polling timer (pauses when unfocused)
        if self
            .gh_rate_limit
            .should_poll(now, now_focused, self.github_remote.is_some(), self.busy)
        {
            self.gh_rate_limit.mark_polled(now);
            let scope = if self.selected_pr.is_some() {
                RefreshScope::ALL_GITHUB
            } else {
                RefreshScope::PRS
            };
            self.apply_refresh(scope, true);
        }

        let win_focused = self.win_focused;
        let hovered_id = self.toast_hovered_id;
        let before_len = self.toast_stack.len();
        if win_focused {
            self.toast_stack.retain(|t| {
                if hovered_id == Some(t.id) {
                    return true;
                }
                match t.kind.auto_dismiss_ms(!t.actions.is_empty()) {
                    None => true,
                    Some(ms) => t.shown_at.elapsed() < Duration::from_millis(ms),
                }
            });
        }
        if self.toast_stack.len() != before_len || (win_focused && !self.toast_stack.is_empty()) {
            changed = true;
        }

        // PERF-05: sample RAM only while focused, at most every 5s, and redraw only on >= 0.5 MB change.
        if win_focused && self.last_ram_check.elapsed() >= Duration::from_secs(5) {
            self.last_ram_check = Instant::now();
            let new_mb = process_memory_mb();
            if (new_mb - self.ram_mb).abs() >= 0.5 {
                self.ram_mb = new_mb;
                changed = true;
            }
        }

        if changed {
            cx.notify();
        }
    }

    fn set_current_diff(&mut self, diff: FileDiff) {
        self.diff_lang = Lang::from_path(&diff.path);
        self.collapsed_hunks.clear();
        self.current_diff = Some(diff);
        self.rebuild_diff_rows();
        self.recompute_conflict_radar_hits();
        self.diff_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Transforms `current_diff` into virtualized `DiffDisplayRow` items via shared `diff_view`.
    fn rebuild_diff_rows(&mut self) {
        self.diff_rows = match self.current_diff.as_ref() {
            Some(diff) => build_diff_rows(diff, self.split_diff, &self.collapsed_hunks),
            None => Vec::new(),
        };
    }

    fn rebuild_commit_diff_rows(&mut self) {
        self.commit_diff_rows = match self.selected_commit_diff.as_ref() {
            Some(diff) => build_diff_rows(diff, self.split_diff, &self.commit_collapsed_hunks),
            None => Vec::new(),
        };
    }

    fn rebuild_stash_diff_rows(&mut self) {
        self.stash_diff_rows = match self.selected_stash_diff.as_ref() {
            Some(diff) => build_diff_rows(diff, self.split_diff, &self.stash_collapsed_hunks),
            None => Vec::new(),
        };
    }

    fn rebuild_pr_diff_rows(&mut self) {
        self.pr_diff_rows = match self.pr_diff_source.as_ref() {
            Some(diff) => build_diff_rows(diff, self.split_diff, &self.pr_collapsed_hunks),
            None => Vec::new(),
        };
    }

    fn rebuild_commit_file_items(&mut self) {
        let mut scope = self.timing.scope("commit_files_build", "seq");
        match self.selected_commit_detail.as_ref() {
            Some(det) => {
                let (items, matched) = build_commit_file_items(
                    &det.files,
                    &self.last_commit_file_filter,
                    self.commit_files_tree_mode,
                    &self.commit_collapsed_dirs,
                );
                self.commit_file_items = items;
                self.commit_files_matched_count = matched;
                scope.set_items(matched);
            }
            None => {
                self.commit_file_items.clear();
                self.commit_files_matched_count = 0;
            }
        }
        scope.finish();
    }

    fn commit_matches_query(c: &CommitRow, q: &str) -> bool {
        if q.is_empty() {
            return true;
        }
        c.subject.to_ascii_lowercase().contains(q)
            || c.author.to_ascii_lowercase().contains(q)
            || c.email.to_ascii_lowercase().contains(q)
            || c.short_hash.to_ascii_lowercase().contains(q)
            || c.hash.to_ascii_lowercase().contains(q)
            || c.refs.to_ascii_lowercase().contains(q)
    }

    fn rebuild_all_rows(&mut self) {
        self.all_rows.clear();
        self.all_rows
            .reserve(self.status.staged.len() + self.status.unstaged.len());
        self.all_rows.extend(self.status.staged.iter().cloned());
        self.all_rows.extend(self.status.unstaged.iter().cloned());
    }

    fn rebuild_file_items(&mut self) {
        let idxs = filter_files_smart(&self.all_rows, &self.last_file_filter, &self.timing);
        let mut conflicts = Vec::new();
        let mut staged = Vec::new();
        let mut unstaged = Vec::new();
        for ix in idxs {
            let e = &self.all_rows[ix];
            if let Some(sf) = self.changes_status_filter {
                if e.status != sf {
                    continue;
                }
            }
            if e.status == FileStatusKind::Conflict {
                conflicts.push(e.clone());
            } else if e.staged {
                staged.push(e.clone());
            } else {
                unstaged.push(e.clone());
            }
        }
        self.display_file_items.clear();
        // Pin Conflicts group at the very top whenever any conflicted file exists!
        if !conflicts.is_empty() {
            let resolved_count = conflicts
                .iter()
                .filter(|c| self.is_conflict_file_locally_resolved(&c.path))
                .count();
            self.display_file_items.push(FileListItem::ConflictsHeader {
                count: conflicts.len(),
                resolved_count,
                collapsed: self.conflicts_collapsed,
            });
            if !self.conflicts_collapsed {
                for e in conflicts {
                    self.display_file_items.push(FileListItem::Row(e));
                }
            }
        }
        self.display_file_items.push(FileListItem::Header {
            staged: true,
            count: staged.len(),
            collapsed: self.staged_collapsed,
        });
        if !self.staged_collapsed {
            self.sort_file_entries(&mut staged);
            self.push_grouped_file_rows(true, staged);
        }
        self.display_file_items.push(FileListItem::Header {
            staged: false,
            count: unstaged.len(),
            collapsed: self.unstaged_collapsed,
        });
        if !self.unstaged_collapsed {
            self.sort_file_entries(&mut unstaged);
            self.push_grouped_file_rows(false, unstaged);
        }
    }

    fn sort_file_entries(&self, entries: &mut [FileEntry]) {
        match self.config.changes_sort {
            ChangesSort::Path => entries.sort_by(|a, b| a.path.cmp(&b.path)),
            ChangesSort::Name => entries.sort_by(|a, b| {
                split_display_path(&a.path)
                    .1
                    .cmp(split_display_path(&b.path).1)
                    .then(a.path.cmp(&b.path))
            }),
            ChangesSort::Status => entries.sort_by(|a, b| {
                a.status
                    .code()
                    .cmp(b.status.code())
                    .then(a.path.cmp(&b.path))
            }),
            ChangesSort::Size => {
                if let Some(ref repo) = self.repo_path {
                    // PERF-06: precompute file sizes once (O(N) stats) instead of O(N log N) inside comparator.
                    let sizes: HashMap<String, u64> = entries
                        .iter()
                        .map(|e| {
                            let sz = std::fs::metadata(repo.join(&e.path))
                                .map(|m| m.len())
                                .unwrap_or(0);
                            (e.path.clone(), sz)
                        })
                        .collect();
                    entries.sort_by(|a, b| {
                        let sa = sizes.get(&a.path).copied().unwrap_or(0);
                        let sb = sizes.get(&b.path).copied().unwrap_or(0);
                        sb.cmp(&sa).then(a.path.cmp(&b.path))
                    });
                }
            }
        }
    }

    fn push_grouped_file_rows(&mut self, staged: bool, entries: Vec<FileEntry>) {
        if !self.changes_tree_view {
            for e in entries {
                self.display_file_items.push(FileListItem::Row(e));
            }
            return;
        }
        let mut by_dir: std::collections::BTreeMap<String, Vec<FileEntry>> =
            std::collections::BTreeMap::new();
        for e in entries {
            let (dir, _) = split_display_path(&e.path);
            by_dir.entry(dir.to_string()).or_default().push(e);
        }
        let prefix = if staged { "S:" } else { "U:" };
        for (dir, files) in by_dir {
            if dir.is_empty() {
                for e in files {
                    self.display_file_items.push(FileListItem::Row(e));
                }
                continue;
            }
            let key = format!("{prefix}{dir}");
            let collapsed = self.changes_collapsed_dirs.contains(&key);
            self.display_file_items.push(FileListItem::FolderHeader {
                staged,
                folder: dir,
                count: files.len(),
                collapsed,
            });
            if !collapsed {
                for e in files {
                    self.display_file_items.push(FileListItem::Row(e));
                }
            }
        }
    }

    fn is_viewing_conflict(&self) -> bool {
        self.active_tab == ActiveTab::Changes
            && self.current_conflict.is_some()
            && self
                .selected_file
                .as_ref()
                .is_some_and(|e| e.status == FileStatusKind::Conflict)
    }

    fn is_conflict_file_locally_resolved(&self, path: &str) -> bool {
        if self.conflict_resolved_files.contains(path) {
            return true;
        }
        if let Some(ref cf) = self.current_conflict {
            if cf.path == path && !self.conflict_choices.is_empty() {
                return self
                    .conflict_choices
                    .iter()
                    .all(|c| *c != ConflictBlockChoice::Unresolved);
            }
        }
        false
    }

    fn sync_result_input_from_active(&mut self, cx: &mut Context<Self>) {
        let txt = self
            .conflict_results
            .get(self.conflict_active_idx)
            .cloned()
            .unwrap_or_default();
        self.conflict_suppress_sync = true;
        self.conflict_result_input
            .update(cx, |i, cx| i.set_value(txt, cx));
        self.conflict_suppress_sync = false;
    }

    fn conflict_nav(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(ref cf) = self.current_conflict else {
            return;
        };
        if cf.blocks.is_empty() {
            return;
        }
        let max_i = (cf.blocks.len() - 1) as isize;
        let next = (self.conflict_active_idx as isize + delta).clamp(0, max_i) as usize;
        if next != self.conflict_active_idx {
            self.conflict_active_idx = next;
            self.conflict_ai_explanation = None;
            self.sync_result_input_from_active(cx);
            cx.notify();
        }
    }

    fn apply_conflict_choice(&mut self, choice: ConflictBlockChoice, cx: &mut Context<Self>) {
        let Some(ref cf) = self.current_conflict else {
            return;
        };
        let idx = self.conflict_active_idx;
        let Some(blk) = cf.blocks.get(idx) else {
            return;
        };
        let text = match choice {
            ConflictBlockChoice::Ours => blk.ours.clone(),
            ConflictBlockChoice::Theirs => blk.theirs.clone(),
            ConflictBlockChoice::Both => {
                if blk.ours.is_empty() {
                    blk.theirs.clone()
                } else if blk.theirs.is_empty() {
                    blk.ours.clone()
                } else {
                    format!("{}\n{}", blk.ours, blk.theirs)
                }
            }
            _ => return,
        };
        if self.conflict_undo_stack.len() >= 64 {
            self.conflict_undo_stack.remove(0);
        }
        self.conflict_undo_stack.push((
            idx,
            self.conflict_choices[idx],
            self.conflict_results[idx].clone(),
        ));
        self.conflict_choices[idx] = choice;
        self.conflict_results[idx] = text;
        if let (Some(repo), Some(cf)) = (self.repo_path.as_ref(), self.current_conflict.as_ref()) {
            git_ops::save_conflict_draft(
                repo,
                &cf.path,
                &self.conflict_results.join("\n<<<OXIDE_BLK>>>\n"),
            );
        }
        self.sync_result_input_from_active(cx);
        self.rebuild_file_items();
        cx.notify();
    }

    fn undo_conflict_choice(&mut self, cx: &mut Context<Self>) {
        let Some((idx, prev_choice, prev_text)) = self.conflict_undo_stack.pop() else {
            return;
        };
        if idx < self.conflict_choices.len() {
            self.conflict_choices[idx] = prev_choice;
            self.conflict_results[idx] = prev_text;
            self.conflict_active_idx = idx;
            self.sync_result_input_from_active(cx);
            self.rebuild_file_items();
            cx.notify();
        }
    }

    fn common_indent_len(lines: &[&str]) -> usize {
        lines
            .iter()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.len() - l.trim_start_matches([' ', '\t']).len())
            .min()
            .unwrap_or(0)
    }

    fn dedent_line(line: &str, indent: usize) -> &str {
        if indent == 0 || line.len() <= indent {
            line.trim_start_matches([' ', '\t'])
        } else {
            &line[indent..]
        }
    }

    fn apply_history_filter(&mut self) {
        let q = self.last_history_filter.trim().to_ascii_lowercase();
        let cutoff = self.history_max_age_days.map(|days| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            now - (days as i64) * 86_400
        });
        let me_name = if !self.local_name.is_empty() {
            self.local_name.to_ascii_lowercase()
        } else {
            self.detected.global_name.to_ascii_lowercase()
        };
        let me_email = if !self.local_email.is_empty() {
            self.local_email.to_ascii_lowercase()
        } else {
            self.detected.global_email.to_ascii_lowercase()
        };
        let mine_only = self.history_mine_only && (!me_name.is_empty() || !me_email.is_empty());
        let mut scope = self.timing.scope("filter_history", "seq");
        self.filtered_commit_indices = if q.is_empty() && cutoff.is_none() && !mine_only {
            (0..self.commits.len()).collect()
        } else {
            self.commits
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    (q.is_empty() || Self::commit_matches_query(c, &q))
                        && cutoff.is_none_or(|min_ts| c.timestamp >= min_ts)
                        && (!mine_only
                            || (!me_email.is_empty() && c.email.to_ascii_lowercase() == me_email)
                            || (!me_name.is_empty() && c.author.to_ascii_lowercase() == me_name))
                })
                .map(|(i, _)| i)
                .collect()
        };
        scope.set_items(self.filtered_commit_indices.len());
        scope.finish();
    }

    fn open_notifications(&mut self, show_log: bool) {
        self.notifications_show_log = show_log;
        if !show_log {
            self.unread_notif_count = 0;
        }
        self.modal = Some(Modal::Notifications);
    }

    fn record_notification(
        &mut self,
        kind: ToastKind,
        message: String,
        detail: Option<String>,
        actions: Vec<ToastAction>,
    ) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        if let Some(existing) = self.notifications.first_mut() {
            if existing.kind == kind && existing.message == message {
                existing.repeat_count = existing.repeat_count.saturating_add(1);
                existing.ts = now;
                self.unread_notif_count = self.unread_notif_count.saturating_add(1);
                return;
            }
        }
        self.notifications.insert(
            0,
            NotifEntry {
                ts: now,
                kind,
                message,
                detail,
                repeat_count: 1,
                actions,
            },
        );
        self.notifications.truncate(40);
        self.unread_notif_count = self.unread_notif_count.saturating_add(1);
    }

    /// Single unified toast entry point used everywhere in OxideGit.
    /// Merges repeated messages, caps visible stack to 3, and records every toast
    /// in the Notification Center.
    fn push_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        detail: Option<String>,
        actions: Vec<ToastAction>,
    ) {
        let msg = message.into();
        self.record_notification(kind, msg.clone(), detail.clone(), actions.clone());
        let reduced = self.effective_reduced_motion();
        self.motion.on_toast_show(reduced);
        if let Some(existing) = self
            .toast_stack
            .iter_mut()
            .find(|t| t.kind == kind && t.message == msg)
        {
            existing.repeat_count = existing.repeat_count.saturating_add(1);
            existing.shown_at = Instant::now();
            if detail.is_some() {
                existing.detail = detail;
            }
            if !actions.is_empty() {
                existing.actions = actions;
            }
            return;
        }
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.saturating_add(1);
        self.toast_stack.push(Toast {
            id,
            kind,
            message: msg,
            detail,
            repeat_count: 1,
            actions,
            shown_at: Instant::now(),
        });
        while self.toast_stack.len() > 3 {
            self.toast_stack.remove(0);
        }
    }

    fn set_toast(&mut self, message: impl Into<String>, is_error: bool) {
        let kind = if is_error {
            ToastKind::Error
        } else {
            ToastKind::Success
        };
        let acts = if is_error {
            vec![ToastAction::CopyDetails]
        } else {
            Vec::new()
        };
        self.push_toast(kind, message, None, acts);
    }

    fn set_toast_with_undo(&mut self, message: impl Into<String>, undo: UndoAction) {
        self.push_toast(
            ToastKind::Success,
            message,
            None,
            vec![ToastAction::Undo(undo)],
        );
    }

    fn show_error(&mut self, err: String) {
        let err = oxide_core::ai::redact_secrets(&err).0;
        let auto_lock = err.to_ascii_lowercase().contains("index.lock")
            && self.modal.is_none()
            && self
                .repo_path
                .as_ref()
                .and_then(|r| git_ops::detect_index_lock(r))
                .map(|(_, age_secs)| {
                    self.modal = Some(Modal::ConfirmRemoveIndexLock { age_secs });
                })
                .is_some();
        let hint = if auto_lock {
            Some(
                "A stale .git/index.lock was detected — confirm removal in the dialog.".to_string(),
            )
        } else {
            explain_git_error(&err).map(|s| s.to_string())
        };
        let lower_err = err.to_ascii_lowercase();
        if is_merge_conflict_error(&lower_err) && self.repo_path.is_some() {
            self.active_tab = ActiveTab::Changes;
            self.refresh_repo();
        }
        let is_net = lower_err.contains("could not resolve host")
            || lower_err.contains("unable to access")
            || lower_err.contains("timed out")
            || lower_err.contains("network is unreachable")
            || lower_err.contains("failed to connect");
        if is_net {
            self.is_offline = true;
        }
        git_ops::append_error_log(&err);
        let mut acts = vec![ToastAction::CopyDetails];
        if is_net || lower_err.contains("fetch") {
            acts.insert(0, ToastAction::RetryFetch);
        }
        self.push_toast(ToastKind::Error, err, hint, acts);
    }

    fn run_undo_action(&mut self, act: UndoAction) {
        self.toast_stack
            .retain(|t| !t.actions.iter().any(|a| matches!(a, ToastAction::Undo(_))));
        match act {
            UndoAction::RestoreDiscard {
                repo,
                rel_path,
                backup,
            } => {
                let p_lbl = rel_path.clone();
                self.discard_backup_stack.retain(|(_, _, b)| b != &backup);
                self.run_write_action(
                    WriteAction::RestoreDiscardBackup,
                    "Restoring discarded file…",
                    move || {
                        restore_discard_backup(&repo, &rel_path, &backup)
                            .map(|_| format!("Restored {p_lbl}"))
                    },
                    false,
                );
            }
            UndoAction::ToggleStage { mut entry } => {
                entry.staged = !entry.staged;
                self.do_stage_toggle(entry);
            }
        }
    }

    fn restore_last_discard(&mut self) {
        if let Some((repo, rel_path, backup)) = self.discard_backup_stack.pop() {
            let p_lbl = rel_path.clone();
            self.run_write_action(
                WriteAction::RestoreDiscardBackup,
                "Restoring discarded file…",
                move || {
                    restore_discard_backup(&repo, &rel_path, &backup)
                        .map(|_| format!("Restored {p_lbl}"))
                },
                false,
            );
        } else {
            self.show_error("No discarded file backups available to restore.".to_string());
        }
    }

    fn handle_git_error(&mut self, err: String) {
        if is_auth_or_not_found_error(&err) {
            let remote_url = self
                .remotes
                .iter()
                .find(|r| r.name == "origin")
                .or_else(|| self.remotes.first())
                .map(|r| r.url.clone())
                .unwrap_or_default();
            let host = self
                .github_remote
                .as_ref()
                .map(|r| r.host.clone())
                .or_else(|| github::parse_github_remote(&remote_url).map(|r| r.host))
                .unwrap_or_else(|| "github.com".to_string());
            let auth_used = match self
                .config
                .account_for_repo(self.repo_path.as_deref(), &host)
            {
                Some(acc) => format!("OxideGit account '{}' ({})", acc.label, acc.host),
                None => "Windows Credential Manager (no bound account)".to_string(),
            };
            self.modal = Some(Modal::AuthError {
                raw_error: err,
                host,
                remote_url,
                auth_used,
            });
        } else {
            self.show_error(err);
        }
    }

    fn active_auth(&self) -> (Option<String>, Option<String>) {
        if let Some(ref repo) = self.repo_path {
            if let Some(acc) = self.config.bound_account_for_repo(repo) {
                if let Some(tok) = accounts::get_token_for_account(acc) {
                    let host = self
                        .github_remote
                        .as_ref()
                        .map(|r| r.host.clone())
                        .unwrap_or_else(|| acc.normalized_host());
                    return (Some(host), Some(tok));
                }
                return (None, None);
            }
        }
        if let Some(ref gh) = self.github_remote {
            if let Some(acc) = self.config.account_for_host(&gh.host) {
                if let Some(tok) = accounts::get_token_for_account(acc) {
                    return (Some(gh.host.clone()), Some(tok));
                }
            }
        }
        (None, None)
    }

    fn active_account_summary(&self) -> (String, String, bool) {
        if let Some(ref repo) = self.repo_path {
            if let Some(acc) = self.config.bound_account_for_repo(repo) {
                return (acc.display_handle(), acc.initials(), acc.has_token);
            }
        }
        if let Some(ref gh) = self.github_remote {
            if let Some(acc) = self.config.account_for_host(&gh.host) {
                return (acc.display_handle(), acc.initials(), acc.has_token);
            }
        }
        if let Some(acc) = self.config.active_account() {
            return (acc.display_handle(), acc.initials(), acc.has_token);
        }
        if let Some((_, login)) = self
            .detected
            .gcm_accounts
            .first()
            .or_else(|| self.detected.gh_accounts.first())
        {
            let mut init = String::new();
            for c in login.chars().filter(|c| c.is_alphanumeric()).take(2) {
                init.push(c.to_ascii_uppercase());
            }
            if init.is_empty() {
                init = "GH".to_string();
            }
            return (format!("@{login}"), init, true);
        }
        ("Sign in".to_string(), "?".to_string(), false)
    }

    fn save_current_repo_ui_state(&mut self, cx: &Context<Self>) {
        let Some(ref cur) = self.repo_path else {
            return;
        };
        let key = cur.to_string_lossy().replace('\\', "/");
        let tab_idx = match self.active_tab {
            ActiveTab::Changes => 0,
            ActiveTab::History => 1,
            ActiveTab::Stashes => 2,
            ActiveTab::Prs => 3,
        };
        self.config.repo_ui_states.insert(
            key,
            RepoUiState {
                active_tab: tab_idx,
                sidebar_width: self.sidebar_width,
                changes_sort: self.config.changes_sort,
                changes_tree_view: self.changes_tree_view,
                branch_filter: self.branch_filter_input.read(cx).value().to_string(),
            },
        );
    }

    fn do_open_in_new_window(&mut self) {
        let Ok(exe) = std::env::current_exe() else {
            self.show_error("Cannot locate OxideGit executable.".to_string());
            return;
        };
        let mut cmd = std::process::Command::new(exe);
        if let Some(ref repo) = self.repo_path {
            cmd.arg(repo);
        }
        match cmd.spawn() {
            Ok(_) => self.set_toast("Opened new OxideGit window", false),
            Err(e) => self.show_error(format!("Failed launching new window: {e}")),
        }
    }

    fn open_repo(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.save_current_repo_ui_state(cx);
        let root = git_ops::discover_repo_root(&path).unwrap_or(path);
        let root_key = root.to_string_lossy().replace('\\', "/");
        if let Some(st) = self.config.repo_ui_states.get(&root_key).cloned() {
            self.active_tab = match st.active_tab {
                1 => ActiveTab::History,
                2 => ActiveTab::Stashes,
                3 => ActiveTab::Prs,
                _ => ActiveTab::Changes,
            };
            self.sidebar_width = st.sidebar_width.clamp(260.0, 560.0);
            self.config.changes_sort = st.changes_sort;
            self.changes_tree_view = st.changes_tree_view;
            self.branch_filter_input
                .update(cx, |i, cx| i.set_value(st.branch_filter, cx));
        }
        self.config.record_repo(&root);
        let root_norm = root_key.replace('\\', "/").to_lowercase();
        let mut deduped = false;
        self.config.open_repo_tabs.retain(|t| {
            let norm = t.replace('\\', "/").to_lowercase();
            if norm == root_norm {
                if deduped {
                    return false;
                }
                deduped = true;
            }
            true
        });
        if !deduped {
            self.config.open_repo_tabs.push(root_key.clone());
        }
        promote_active_repo_tab(&mut self.config.open_repo_tabs, &root_norm, 3);
        if self.config.open_repo_tabs.len() > 8 {
            self.config.open_repo_tabs.truncate(8);
        }
        self.config.save();
        self.repo_path = Some(root.clone());
        self.write_lock = Arc::new(std::sync::Mutex::new(()));
        self.in_flight_writes = 0;
        self.pending_root_focus = true;
        self.has_fetched_repo = false;
        self.preflight_cache.clear();
        self.preflight_inflight.clear();
        self.index_lock_age_secs = git_ops::detect_index_lock(&root).map(|(_, age)| age);
        self.selected_file = None;
        self.current_diff = None;
        self.diff_rows.clear();
        self.diff_cache.clear();
        self.image_diff_cache.clear();
        self.diff_line_ending = None;
        self.diff_encoding = None;
        self.preview_doc_badge = None;
        self.repo_warnings.clear();
        self.repo_has_lfs = false;
        self.repo_submodule_count = 0;
        self.radar_pr_ranges.clear();
        self.radar_hits_for_diff.clear();
        self.radar_dismissed.clear();
        self.radar_loading = false;
        let rw_repo = root.clone();
        let rw_tx = self.tx.clone();
        std::thread::spawn(move || {
            let ws = git_ops::detect_repo_warnings(&rw_repo);
            let _ = rw_tx.send(WorkerEvent::RepoWarningsLoaded(ws));
            let has_lfs = git_ops::detect_lfs(&rw_repo);
            let sub_cnt = git_ops::fetch_submodules(&rw_repo).len();
            let _ = rw_tx.send(WorkerEvent::RepoExtrasLoaded(has_lfs, sub_cnt));
        });
        self.selected_commit_hash = None;
        self.selected_commit_detail = None;
        self.selected_commit_file = None;
        self.selected_commit_files.clear();
        self.selected_commit_diff = None;
        self.commit_diff_rows.clear();
        self.commit_file_items.clear();
        self.commit_ctx_menu = None;
        self.ctx_menu = None;
        self.popover = ActivePopover::None;
        self.prs.clear();
        self.open_pr_count = 0;
        self.pr_initial_count_fetched = false;
        self.prs_error = None;
        self.prs_loading = false;
        self.selected_pr = None;
        self.pr_files.clear();
        self.pr_files_loading = false;
        self.last_auto_fetch = Instant::now();

        let watch_tx = self.tx.clone();
        self._watcher = start_repo_watcher(root.clone(), 100, move |ev| {
            let _ = watch_tx.send(WorkerEvent::WatchEvent(ev));
        })
        .ok();

        self.spawn_snapshot(root.clone(), true);
        self.start_history_stream(root);
        self.refresh_detected_identity();
        self.apply_palette(cx);
        cx.notify();
    }

    fn spawn_snapshot(&mut self, repo: PathBuf, show_busy: bool) {
        if show_busy {
            self.busy = true;
            self.busy_label = "Refreshing…".to_string();
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let res = git_ops::fetch_snapshot(&repo);
            let _ = tx.send(WorkerEvent::Snapshot(
                repo,
                res,
                t0.elapsed().as_secs_f64() * 1000.0,
            ));
        });
    }

    fn refresh_repo(&mut self) {
        self.last_any_refresh = Instant::now();
        if let Some(repo) = self.repo_path.clone() {
            self.spawn_snapshot(repo.clone(), true);
            self.start_history_stream(repo);
        }
        if self.github_remote.is_some() && self.active_tab == ActiveTab::Prs {
            self.load_prs_silent(self.pr_state_filter, true);
        }
    }

    /// Central invalidation dispatcher (Phase 12 #12).
    /// Reloads only the declared `RefreshScope` slices silently in the background,
    /// without flashing loading states or resetting scroll/selection/drafts.
    fn apply_refresh(&mut self, scopes: RefreshScope, silent: bool) {
        if scopes.is_empty() {
            return;
        }
        self.last_any_refresh = Instant::now();
        if let Some(repo) = self.repo_path.clone() {
            if scopes.intersects(RefreshScope::LOCAL_SNAPSHOT) {
                self.spawn_snapshot(repo.clone(), !silent);
            }
            if scopes.contains(RefreshScope::HISTORY) {
                self.start_history_stream_opts(repo.clone(), silent);
            }
            if scopes.contains(RefreshScope::TAGS) && matches!(self.modal, Some(Modal::Tags { .. }))
            {
                let tx = self.tx.clone();
                let r2 = repo.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(WorkerEvent::TagsLoaded(git_ops::fetch_tags(&r2)));
                });
            }
            if scopes.contains(RefreshScope::WORKTREES)
                && matches!(self.modal, Some(Modal::Worktrees { .. }))
            {
                let tx = self.tx.clone();
                let r2 = repo.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(WorkerEvent::WorktreesLoaded(git_ops::fetch_worktrees(&r2)));
                });
            }
        }
        if scopes.contains(RefreshScope::ACCOUNTS) {
            self.refresh_detected_identity();
        }
        if self.github_remote.is_some() {
            if scopes.contains(RefreshScope::PRS) {
                self.load_prs_silent(self.pr_state_filter, silent);
            }
            if scopes.contains(RefreshScope::PR_DETAIL) {
                if let Some(num) = self.selected_pr {
                    self.refresh_pr_detail_silent(num);
                }
            } else if scopes.contains(RefreshScope::CHECKS) {
                if let Some(num) = self.selected_pr {
                    self.refresh_pr_checks_silent(num);
                }
            }
        }
    }

    fn start_history_stream(&mut self, repo: PathBuf) {
        self.start_history_stream_opts(repo, false);
    }

    fn start_history_stream_opts(&mut self, repo: PathBuf, silent: bool) {
        self.history_cancel.store(true, Ordering::Relaxed);
        let req_id = self.history_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.history_cancel = cancel.clone();
        self.silent_history_refresh = silent && !self.commits.is_empty();
        if !self.silent_history_refresh {
            self.history_loading = true;
        }
        let tx = self.tx.clone();
        let all_branches = self.history_all_branches;
        let _ = tx.send(WorkerEvent::HistoryReset(req_id));
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let (ptx, prx) = channel::<Vec<CommitRow>>();
            let tx_fwd = tx.clone();
            let fwd = std::thread::spawn(move || {
                let mut builder = GraphBuilder::new();
                let mut all_graph = Vec::new();
                while let Ok(page) = prx.recv() {
                    builder.push_batch(&page, &mut all_graph);
                    if tx_fwd.send(WorkerEvent::HistoryPage(req_id, page)).is_err() {
                        break;
                    }
                }
                (all_graph, builder.max_lanes)
            });
            match git_ops::stream_log_gix_opts(&repo, 500, 200_000, all_branches, &ptx, &cancel) {
                Ok(count) => {
                    drop(ptx);
                    let (g, ml) = fwd.join().unwrap_or_else(|_| (Vec::new(), 1));
                    let _ = tx.send(WorkerEvent::GraphComputed(req_id, g, ml));
                    let _ = tx.send(WorkerEvent::HistoryDone(
                        req_id,
                        count,
                        t0.elapsed().as_secs_f64() * 1000.0,
                    ));
                }
                Err(err) => {
                    drop(ptx);
                    let _ = fwd.join();
                    let _ = tx.send(WorkerEvent::HistoryError(req_id, err));
                }
            }
        });
    }

    fn select_file(&mut self, entry: FileEntry, _cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        if entry.status == FileStatusKind::Conflict {
            let p = entry.path.clone();
            self.selected_file = Some(entry);
            self.current_diff = None;
            self.diff_rows.clear();
            self.current_conflict = None;
            self.conflict_loading = true;
            self.conflict_error = None;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let t0 = Instant::now();
                let res = git_ops::parse_conflict_file(&repo, &p);
                let _ = tx.send(WorkerEvent::ConflictLoaded(
                    p,
                    res,
                    t0.elapsed().as_secs_f64() * 1000.0,
                ));
            });
            return;
        }
        self.current_conflict = None;
        self.conflict_loading = false;
        self.conflict_error = None;
        let key = format!(
            "{}:{}:{}:{}",
            if entry.staged { "S" } else { "U" },
            if self.ignore_whitespace { "W" } else { "N" },
            self.diff_context_lines,
            entry.path
        );
        self.selected_file = Some(entry.clone());
        self.preview_doc_badge = None;
        if let Some(kind) = oxide_core::service::detect_preview_kind(&entry.path) {
            let p_badge = entry.path.clone();
            let repo_badge = repo.clone();
            let tx_badge = self.tx.clone();
            std::thread::spawn(move || {
                let full = repo_badge.join(&p_badge);
                let badge = match kind {
                    oxide_core::service::PreviewKind::Pdf => {
                        let bytes = std::fs::metadata(&full).ok().map(|m| m.len()).unwrap_or(0);
                        Some((
                            p_badge.clone(),
                            oxide_core::service::format_bytes_human(bytes),
                            String::new(),
                        ))
                    }
                    oxide_core::service::PreviewKind::Markdown
                    | oxide_core::service::PreviewKind::Csv => {
                        // Cap preview read at 2 MB so huge CSV/MD files never stall or spike RAM.
                        let len = std::fs::metadata(&full)
                            .ok()
                            .map(|m| m.len())
                            .unwrap_or(u64::MAX);
                        if len <= 2 * 1024 * 1024 {
                            std::fs::read_to_string(&full).ok().and_then(|txt| {
                                oxide_core::service::summarize_preview_doc(&p_badge, &txt)
                                    .map(|sum| (p_badge.clone(), sum, txt))
                            })
                        } else {
                            Some((
                                p_badge.clone(),
                                oxide_core::service::format_bytes_human(len),
                                String::new(),
                            ))
                        }
                    }
                    _ => None,
                };
                let _ = tx_badge.send(WorkerEvent::PreviewDocBadgeLoaded {
                    path: p_badge,
                    badge,
                });
            });
        }
        if let Some(cached) = self.diff_cache.get(&key).cloned() {
            self.timing.record(
                "file_diff",
                cached.backend,
                0.01,
                cached.lines.len(),
                false,
                true,
                entry.path,
            );
            self.set_current_diff(cached);
            return;
        }
        self.current_diff = None;
        self.diff_rows.clear();
        let req_id = self.diff_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.tx.clone();
        let ignore_ws = self.ignore_whitespace;
        let ctx_lines = self.diff_context_lines;
        let is_img = git_ops::is_image_path(&entry.path);
        let img_key = format!("{}::{}", repo.display(), entry.path);
        let need_img = is_img && !self.image_diff_cache.contains_key(&img_key);
        let repo_img = repo.clone();
        let rel_img = entry.path.clone();
        let tx_img = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_working_diff_ctx(&repo, &entry, ignore_ws, ctx_lines);
            let eol = git_ops::detect_line_endings(&repo, &entry.path);
            let enc = git_ops::detect_text_encoding(&repo, &entry.path);
            let _ = tx.send(WorkerEvent::DiffLoaded(req_id, key, res, eol, enc));
            if need_img {
                let before_path = git_ops::extract_head_image_file(&repo_img, &rel_img);
                let after_full = repo_img.join(&rel_img);
                let after_path = after_full.is_file().then_some(after_full);
                let (before_bytes, after_bytes) = git_ops::file_size_compare(&repo_img, &rel_img);
                let _ = tx_img.send(WorkerEvent::ImageDiffPairLoaded {
                    key: img_key,
                    before_path,
                    after_path,
                    before_bytes,
                    after_bytes,
                });
            }
        });
    }

    fn do_mark_conflict_resolved_all(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(cf) = self.current_conflict.clone() else {
            return;
        };
        let path = cf.path.clone();
        let results = self.conflict_results.clone();
        self.conflict_resolved_files.insert(path.clone());
        let lbl = format!("Resolved & staged '{path}'");
        git_ops::clear_conflict_draft(&repo, &path);
        self.run_write_action(
            WriteAction::ResolveConflictSave,
            "Saving & staging resolution…",
            move || {
                git_ops::apply_all_conflict_resolutions(&repo, &cf, &results)?;
                git_ops::resolve_conflict(&repo, &path, "mark").map(|_| lbl)
            },
            false,
        );
    }

    fn do_resolve_conflict_file(&mut self, path: String, mode: &'static str) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.conflict_resolved_files.insert(path.clone());
        let msg = match mode {
            "ours" => format!("Resolved '{path}' (Accepted Ours)"),
            "theirs" => format!("Resolved '{path}' (Accepted Theirs)"),
            _ => format!("Marked '{path}' as resolved"),
        };
        if let Some(ref repo) = self.repo_path {
            git_ops::clear_conflict_draft(repo, &path);
        }
        self.run_write_action(
            WriteAction::ResolveConflictMode,
            "Resolving conflict…",
            move || git_ops::resolve_conflict(&repo, &path, mode).map(|_| msg),
            false,
        );
    }

    fn do_continue_op(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let op = self.status.active_op;
        self.run_write_action(
            WriteAction::ContinueOp,
            "Continuing operation…",
            move || git_ops::continue_op(&repo, op).map(|_| "Continued Git operation".to_string()),
            false,
        );
    }

    fn do_abort_op(&mut self, op: ActiveGitOp) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::AbortOp,
            "Aborting operation…",
            move || git_ops::abort_op(&repo, op).map(|_| "Aborted Git operation".to_string()),
            false,
        );
    }

    fn select_commit(&mut self, commit: CommitRow) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let req_id = self.commit_detail_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        // Cancel any in-flight diff for previous commit
        self.commit_diff_req_gen.fetch_add(1, Ordering::SeqCst);
        self.selected_commit_hash = Some(commit.hash.clone());
        self.selected_commit_detail = None;
        self.commit_detail_loading = true;
        self.commit_detail_error = None;
        self.selected_commit_file = None;
        self.selected_commit_files.clear();
        self.selected_commit_diff = None;
        self.pending_large_diff = None;
        self.commit_diff_rows.clear();
        self.commit_diff_loading = false;
        self.commit_diff_error = None;
        self.commit_file_items.clear();
        self.commit_files_matched_count = 0;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let res = git_ops::fetch_commit_detail(&repo, &commit.hash);
            let _ = tx.send(WorkerEvent::CommitDetailLoaded(
                req_id,
                res,
                t0.elapsed().as_secs_f64() * 1000.0,
            ));
        });
    }

    fn request_commit_file_diff(
        &mut self,
        hash: String,
        path: String,
        additions: usize,
        deletions: usize,
        force_load: bool,
    ) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.selected_commit_file = Some(path.clone());
        if !force_load && additions.saturating_add(deletions) >= LARGE_FILE_DIFF_THRESHOLD {
            self.commit_diff_req_gen.fetch_add(1, Ordering::SeqCst);
            self.selected_commit_diff = None;
            self.commit_diff_rows.clear();
            self.commit_diff_loading = false;
            self.commit_diff_error = None;
            self.pending_large_diff = Some((hash, path, additions, deletions));
            return;
        }
        self.pending_large_diff = None;
        let req_id = self.commit_diff_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.selected_commit_diff = None;
        self.commit_diff_rows.clear();
        self.commit_diff_loading = true;
        self.commit_diff_error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_commit_file_diff(&repo, &hash, &path);
            let _ = tx.send(WorkerEvent::CommitDiffLoaded(req_id, res));
        });
    }

    fn jump_to_commit(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.active_tab = ActiveTab::History;
        self.modal = None;
        self.commit_ctx_menu = None;
        let found_idx = self
            .commits
            .iter()
            .position(|c| c.hash == hash || c.hash.starts_with(hash));
        if let Some(ci) = found_idx {
            let c = self.commits[ci].clone();
            let pos_in_filtered = self
                .filtered_commit_indices
                .iter()
                .position(|&idx| idx == ci);
            let row_pos = if let Some(p) = pos_in_filtered {
                p
            } else {
                self.last_history_filter.clear();
                self.history_filter_input.update(cx, |i, cx| i.clear(cx));
                self.apply_history_filter();
                ci
            };
            self.select_commit(c);
            self.history_scroll
                .scroll_to_item(row_pos, ScrollStrategy::Center);
        } else {
            let dummy = CommitRow {
                hash: hash.to_string(),
                short_hash: hash[..hash.len().min(7)].to_string(),
                author: String::new(),
                email: String::new(),
                timestamp: 0,
                relative_time: String::new(),
                subject: String::new(),
                refs: String::new(),
                refs_list: Vec::new(),
                parents: Vec::new(),
                parent_count: 0,
            };
            self.select_commit(dummy);
        }
        cx.notify();
    }

    fn open_blame(&mut self, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::Blame {
            path: path.clone(),
            lines: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_blame(&repo, &path);
            let _ = tx.send(WorkerEvent::BlameLoaded(path, res));
        });
    }

    fn open_file_history(&mut self, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::FileHistory {
            path: path.clone(),
            commits: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_file_log(&repo, &path, 200);
            let _ = tx.send(WorkerEvent::FileHistoryLoaded(path, res));
        });
    }

    fn open_commit_file_in_editor(&mut self, path: &str) {
        let Some(ref repo) = self.repo_path else {
            return;
        };
        let full = repo.join(path);
        match git_ops::open_in_editor(&full, &self.config.editor) {
            Ok(()) => self.set_toast(format!("Opened {path}"), false),
            Err(e) => self.show_error(e),
        }
    }

    fn do_create_tag(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(Modal::CreateTag { target_hash, .. }) = self.modal.clone() else {
            return;
        };
        let name = self.tag_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.show_error("Please enter a tag name.".to_string());
            return;
        }
        self.modal = None;
        self.tag_name_input.update(cx, |i, cx| i.clear(cx));
        let tag_label = name.clone();
        self.run_write_action(
            WriteAction::CreateTag,
            "Creating tag…",
            move || {
                git_ops::create_tag(&repo, &name, &target_hash)
                    .map(|_| format!("Created tag '{tag_label}'"))
            },
            false,
        );
    }

    fn do_create_branch_at(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(Modal::CreateBranchAt { target_hash, .. }) = self.modal.clone() else {
            return;
        };
        let name = self.branch_at_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.show_error("Please enter a branch name.".to_string());
            return;
        }
        self.modal = None;
        self.branch_at_input.update(cx, |i, cx| i.clear(cx));
        let bl = name.clone();
        self.run_write_action(
            WriteAction::CreateBranchAt,
            "Creating branch…",
            move || {
                git_ops::create_branch_at(&repo, &name, &target_hash)
                    .map(|_| format!("Created & switched to '{bl}'"))
            },
            false,
        );
    }

    fn do_checkout_commit(&mut self, hash: String, short_hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::CheckoutCommit,
            "Checking out commit…",
            move || {
                git_ops::checkout_commit(&repo, &hash)
                    .map(|_| format!("Detached HEAD at {short_hash}"))
            },
            false,
        );
    }

    fn do_cherry_pick(&mut self, hash: String, short_hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::CherryPickCommit,
            "Cherry-picking…",
            move || {
                git_ops::cherry_pick(&repo, &hash).map(|_| format!("Cherry-picked {short_hash}"))
            },
            false,
        );
    }

    fn do_revert_commit(&mut self, hash: String, short_hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::RevertCommit,
            "Reverting commit…",
            move || git_ops::revert_commit(&repo, &hash).map(|_| format!("Reverted {short_hash}")),
            false,
        );
    }

    fn do_reset_to_commit(&mut self, hash: String, short_hash: String, hard: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let mode_lbl = if hard { "hard" } else { "soft" };
        self.run_write_action(
            WriteAction::ResetBranch,
            "Resetting branch…",
            move || {
                git_ops::reset_to_commit(&repo, &hash, hard)
                    .map(|_| format!("Reset ({mode_lbl}) to {short_hash}"))
            },
            false,
        );
    }

    // ---- STASH ACTIONS ----

    fn select_stash(&mut self, reference: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let req_id = self.stash_files_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.stash_diff_req_gen.fetch_add(1, Ordering::SeqCst);
        self.selected_stash_ref = Some(reference.clone());
        self.stash_files.clear();
        self.stash_files_loading = true;
        self.selected_stash_file = None;
        self.selected_stash_diff = None;
        self.stash_diff_rows.clear();
        self.stash_diff_loading = false;
        self.stash_diff_error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let files = git_ops::fetch_stash_files(&repo, &reference);
            let _ = tx.send(WorkerEvent::StashFilesLoaded(req_id, reference, files));
        });
    }

    fn select_stash_file(&mut self, reference: String, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let req_id = self.stash_diff_req_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.selected_stash_file = Some(path.clone());
        self.selected_stash_diff = None;
        self.stash_diff_rows.clear();
        self.stash_diff_loading = true;
        self.stash_diff_error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_stash_file_diff(&repo, &reference, &path);
            let _ = tx.send(WorkerEvent::StashDiffLoaded(req_id, res));
        });
    }

    fn do_stash_push(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let msg = self.stash_message_input.read(cx).value().trim().to_string();
        let inc_u = self.stash_include_untracked;
        let keep_idx = self.stash_keep_index;
        let staged = self.stash_staged_only;
        self.stash_message_input.update(cx, |i, cx| i.clear(cx));
        self.selected_stash_ref = None;
        self.run_write_action(
            WriteAction::StashPush,
            "Stashing changes…",
            move || {
                git_ops::stash_push_opts(&repo, &msg, inc_u, keep_idx, staged)
                    .map(|_| "Created stash entry".to_string())
            },
            false,
        );
    }

    fn do_stash_apply(&mut self, reference: String, pop: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let lbl = if pop {
            format!("Popped {reference}")
        } else {
            format!("Applied {reference}")
        };
        if pop {
            self.selected_stash_ref = None;
            self.stash_files.clear();
            self.selected_stash_file = None;
            self.selected_stash_diff = None;
            self.stash_diff_rows.clear();
        }
        self.run_write_action(
            WriteAction::StashApplyOrPop,
            if pop {
                "Popping stash…"
            } else {
                "Applying stash…"
            },
            move || git_ops::stash_apply(&repo, &reference, pop).map(|_| lbl),
            false,
        );
    }

    fn do_stash_drop(&mut self, reference: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.selected_stash_ref = None;
        self.stash_files.clear();
        self.selected_stash_file = None;
        self.selected_stash_diff = None;
        self.stash_diff_rows.clear();
        let msg = format!("Dropped {reference}");
        self.run_write_action(
            WriteAction::StashDrop,
            "Dropping stash…",
            move || git_ops::stash_drop(&repo, &reference).map(|_| msg),
            false,
        );
    }

    fn do_stash_clear(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.selected_stash_ref = None;
        self.stash_files.clear();
        self.selected_stash_file = None;
        self.selected_stash_diff = None;
        self.stash_diff_rows.clear();
        self.run_write_action(
            WriteAction::StashClear,
            "Clearing stashes…",
            move || git_ops::stash_clear(&repo).map(|_| "Cleared all stashes".to_string()),
            false,
        );
    }

    fn do_stash_rename(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(Modal::StashRename { reference, .. }) = self.modal.clone() else {
            return;
        };
        let name = self.stash_rename_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.show_error("Stash name cannot be empty.".to_string());
            return;
        }
        self.modal = None;
        self.stash_rename_input.update(cx, |i, cx| i.clear(cx));
        let lbl = format!("Renamed {reference} to '{name}'");
        self.run_write_action(
            WriteAction::StashRename,
            "Renaming stash…",
            move || git_ops::stash_rename(&repo, &reference, &name).map(|_| lbl),
            false,
        );
    }

    fn do_stash_branch(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(Modal::StashBranch { reference, .. }) = self.modal.clone() else {
            return;
        };
        let name = self.stash_branch_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.show_error("Branch name cannot be empty.".to_string());
            return;
        }
        self.modal = None;
        self.stash_branch_input.update(cx, |i, cx| i.clear(cx));
        self.selected_stash_ref = None;
        let lbl = format!("Created branch '{name}' from {reference}");
        self.run_write_action(
            WriteAction::StashBranch,
            "Creating branch from stash…",
            move || git_ops::stash_branch(&repo, &name, &reference).map(|_| lbl),
            false,
        );
    }

    fn do_restore_stash_file(&mut self, reference: String, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let lbl = format!("Restored '{path}' from {reference}");
        self.run_write_action(
            WriteAction::RestoreFileFromStash,
            "Restoring file…",
            move || git_ops::restore_file_from_stash(&repo, &reference, &path).map(|_| lbl),
            false,
        );
    }

    // ---- TAGS, WORKTREES & REFLOG ACTIONS ----

    fn open_tags_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::Tags {
            tags: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkerEvent::TagsLoaded(git_ops::fetch_tags(&repo)));
        });
    }

    fn do_create_tag_at_head(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let name = self.new_tag_head_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.show_error("Enter a tag name.".to_string());
            return;
        }
        let msg = self.new_tag_msg_input.read(cx).value().trim().to_string();
        self.new_tag_head_input.update(cx, |i, cx| i.clear(cx));
        self.new_tag_msg_input.update(cx, |i, cx| i.clear(cx));
        let lbl = if msg.is_empty() {
            format!("Created lightweight tag '{name}'")
        } else {
            format!("Created annotated tag '{name}'")
        };
        let r2 = repo.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.busy_label = "Creating tag…".to_string();
        std::thread::spawn(move || {
            match git_ops::create_annotated_tag(&repo, &name, "HEAD", &msg) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: lbl,
                        refresh: invalidation_for(WriteAction::CreateTagAtHead),
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: None,
                    });
                    let _ = tx.send(WorkerEvent::TagsLoaded(git_ops::fetch_tags(&r2)));
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn do_delete_tag(&mut self, name: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let r2 = repo.clone();
        let tx = self.tx.clone();
        self.modal = Some(Modal::Tags {
            tags: Vec::new(),
            loading: true,
            error: None,
        });
        self.busy = true;
        self.busy_label = "Deleting tag…".to_string();
        std::thread::spawn(move || match git_ops::delete_tag(&repo, &name) {
            Ok(_) => {
                let _ = tx.send(WorkerEvent::ActionDone {
                    message: format!("Deleted tag '{name}'"),
                    refresh: invalidation_for(WriteAction::DeleteTag),
                    optimistic_id: None,
                    clear_commit: false,
                    open_path: None,
                });
                let _ = tx.send(WorkerEvent::TagsLoaded(git_ops::fetch_tags(&r2)));
            }
            Err(e) => {
                let _ = tx.send(WorkerEvent::Error(e));
            }
        });
    }

    fn do_push_tag(&mut self, name: Option<String>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        match name {
            Some(t) => {
                let msg = format!("Pushed tag '{t}'");
                self.run_write_action(
                    WriteAction::PushTag,
                    "Pushing tag…",
                    move || {
                        git_ops::push_tag(&repo, &t, h.as_deref(), tok.as_deref(), false)
                            .map(|_| msg)
                    },
                    false,
                );
            }
            None => {
                self.run_write_action(
                    WriteAction::PushAllTags,
                    "Pushing all tags…",
                    move || {
                        git_ops::push_tags(&repo, h.as_deref(), tok.as_deref(), false)
                            .map(|_| "Pushed all tags".to_string())
                    },
                    false,
                );
            }
        }
    }

    fn open_worktrees_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::Worktrees {
            list: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkerEvent::WorktreesLoaded(git_ops::fetch_worktrees(
                &repo,
            )));
        });
    }

    fn do_add_worktree(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let dir = self.wt_path_input.read(cx).value().trim().to_string();
        let branch = self.wt_branch_input.read(cx).value().trim().to_string();
        if dir.is_empty() || branch.is_empty() {
            self.show_error("Provide both a folder path and a branch name.".to_string());
            return;
        }
        let is_new = self.wt_new_branch;
        self.wt_path_input.update(cx, |i, cx| i.clear(cx));
        self.wt_branch_input.update(cx, |i, cx| i.clear(cx));
        let r2 = repo.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.busy_label = "Adding worktree…".to_string();
        std::thread::spawn(move || {
            match git_ops::add_worktree(&repo, std::path::Path::new(&dir), &branch, is_new) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: format!("Added worktree for '{branch}'"),
                        refresh: invalidation_for(WriteAction::AddWorktree),
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: None,
                    });
                    let _ = tx.send(WorkerEvent::WorktreesLoaded(git_ops::fetch_worktrees(&r2)));
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn do_remove_worktree(&mut self, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let r2 = repo.clone();
        let tx = self.tx.clone();
        self.modal = Some(Modal::Worktrees {
            list: Vec::new(),
            loading: true,
            error: None,
        });
        self.busy = true;
        self.busy_label = "Removing worktree…".to_string();
        std::thread::spawn(
            move || match git_ops::remove_worktree(&repo, &path, false) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: "Removed worktree".to_string(),
                        refresh: invalidation_for(WriteAction::RemoveWorktree),
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: None,
                    });
                    let _ = tx.send(WorkerEvent::WorktreesLoaded(git_ops::fetch_worktrees(&r2)));
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            },
        );
    }

    fn open_reflog_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::Reflog {
            entries: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkerEvent::ReflogLoaded(git_ops::fetch_reflog(&repo, 200)));
        });
    }

    fn load_prs(&mut self, state: &'static str) {
        self.load_prs_silent(state, false);
    }

    fn load_prs_silent(&mut self, state: &'static str, silent: bool) {
        self.pr_state_filter = state;
        self.prs_error = None;
        let Some(gh) = self.github_remote.clone() else {
            self.prs.clear();
            self.selected_pr = None;
            self.pr_files.clear();
            self.prs_loading = false;
            self.prs_error = Some("No GitHub remote detected on this repository.".to_string());
            return;
        };
        let (_, tok) = self.active_auth();
        let req_gen = self.pr_list_req_gen.fetch_add(1, Ordering::Relaxed) + 1;
        if !silent || self.prs.is_empty() {
            self.prs_loading = true;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_pull_requests(&gh, tok.as_deref(), state);
            let _ = tx.send(WorkerEvent::PrsLoaded(req_gen, res));
        });
    }

    fn refresh_pr_detail_silent(&mut self, number: u64) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, tok) = self.active_auth();
        let head_sha = self
            .prs
            .iter()
            .find(|p| p.number == number)
            .map(|p| p.head.sha.clone())
            .unwrap_or_default();
        let req_gen = self.pr_files_req_gen.load(Ordering::Relaxed);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Ok(det) = github::get_pr_detail(&gh, tok.as_deref(), number) {
                let settings =
                    github::get_repo_merge_settings(&gh, tok.as_deref()).unwrap_or_default();
                let _ = tx.send(WorkerEvent::PrDetailLoaded(req_gen, Ok((det, settings))));
            }
            if !head_sha.is_empty() {
                let runs =
                    github::list_pr_checks(&gh, tok.as_deref(), &head_sha).unwrap_or_default();
                let _ = tx.send(WorkerEvent::PrChecksLoaded { req_gen, runs });
            }
            if let Ok(conv) = github::list_pr_conversation(&gh, tok.as_deref(), number) {
                let _ = tx.send(WorkerEvent::PrConversationLoaded(req_gen, Ok(conv)));
            }
            if let Ok(inline) = github::list_pr_review_comments(&gh, tok.as_deref(), number) {
                let _ = tx.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, Ok(inline)));
            }
            let labels = github::list_pr_labels(&gh, tok.as_deref(), number).unwrap_or_default();
            let reviewers =
                github::list_pr_reviewers(&gh, tok.as_deref(), number).unwrap_or_default();
            let assignees =
                github::list_pr_assignees(&gh, tok.as_deref(), number).unwrap_or_default();
            let _ = tx.send(WorkerEvent::PrMetaLoaded {
                req_gen,
                labels,
                reviewers,
                assignees,
            });
        });
    }

    fn refresh_pr_checks_silent(&mut self, number: u64) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, tok) = self.active_auth();
        let head_sha = self
            .prs
            .iter()
            .find(|p| p.number == number)
            .map(|p| p.head.sha.clone())
            .unwrap_or_default();
        if head_sha.is_empty() {
            return;
        }
        let req_gen = self.pr_files_req_gen.load(Ordering::Relaxed);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let runs = github::list_pr_checks(&gh, tok.as_deref(), &head_sha).unwrap_or_default();
            let _ = tx.send(WorkerEvent::PrChecksLoaded { req_gen, runs });
        });
    }

    fn recompute_conflict_radar_hits(&mut self) {
        self.radar_hits_for_diff = match self.current_diff.as_ref() {
            Some(diff) if !self.radar_pr_ranges.is_empty() => {
                oxide_core::conflict_radar::detect_overlapping_conflicts(
                    &diff.path,
                    &diff.lines,
                    &self.radar_pr_ranges,
                )
            }
            _ => Vec::new(),
        };
    }

    fn spawn_conflict_radar_scan(&mut self) {
        if self.radar_loading {
            return;
        }
        let (Some(repo), Some(gh)) = (self.repo_path.clone(), self.github_remote.clone()) else {
            return;
        };
        let open_prs: Vec<_> = self
            .prs
            .iter()
            .filter(|p| p.state.eq_ignore_ascii_case("open"))
            .take(12)
            .cloned()
            .collect();
        if open_prs.is_empty() {
            self.radar_pr_ranges.clear();
            self.radar_hits_for_diff.clear();
            return;
        }
        let (_, tok) = self.active_auth();
        let tx = self.tx.clone();
        self.radar_loading = true;
        std::thread::spawn(move || {
            let mut ranges = Vec::new();
            for pr in open_prs {
                if let Ok(files) = github::list_pr_files(&gh, tok.as_deref(), pr.number) {
                    for f in files {
                        if let Some(ref patch) = f.patch {
                            for (os, oe, ns, ne) in
                                oxide_core::conflict_radar::parse_hunk_ranges(patch)
                            {
                                ranges.push(oxide_core::conflict_radar::PrPatchRange {
                                    pr_number: pr.number,
                                    pr_title: pr.title.clone(),
                                    pr_author: pr.user.login.clone(),
                                    head_ref: pr.head.branch_ref.clone(),
                                    base_ref: pr.base.branch_ref.clone(),
                                    path: f.filename.clone(),
                                    old_start: os,
                                    old_end: oe,
                                    new_start: ns,
                                    new_end: ne,
                                });
                            }
                        }
                    }
                }
            }
            let _ = tx.send(WorkerEvent::ConflictRadarLoaded(repo, ranges));
        });
    }

    fn select_pr(&mut self, number: u64) {
        self.selected_pr = Some(number);
        self.pr_files.clear();
        self.pr_detail = None;
        self.pr_timeline.clear();
        self.pr_commits.clear();
        self.pr_inline_comments.clear();
        self.pr_labels.clear();
        self.pr_reviewers.clear();
        self.pr_assignees.clear();
        self.pr_inline_reply_to = None;
        self.pr_menu_open = false;
        self.pr_viewed_files.clear();
        self.pr_checks_runs.clear();
        self.pr_checks_loading = true;
        self.pr_inline_draft_line = None;
        self.pr_inline_draft_end = None;
        self.selected_pr_file_ix = None;
        self.pr_diff_source = None;
        self.pr_diff_rows.clear();
        self.pr_collapsed_hunks.clear();
        let head_sha = self
            .prs
            .iter()
            .find(|p| p.number == number)
            .map(|p| p.head.sha.clone())
            .unwrap_or_default();
        let Some(gh) = self.github_remote.clone() else {
            self.pr_checks_loading = false;
            return;
        };
        let (_, tok) = self.active_auth();
        let req_gen = self.pr_files_req_gen.fetch_add(1, Ordering::Relaxed) + 1;
        self.pr_files_loading = true;
        let tx = self.tx.clone();
        let gh2 = gh.clone();
        let tok2 = tok.clone();
        let tx2 = tx.clone();
        let gh3 = gh.clone();
        let tok3 = tok.clone();
        let tx3 = tx.clone();
        std::thread::spawn(move || {
            let res = github::list_pr_files(&gh, tok.as_deref(), number);
            let _ = tx.send(WorkerEvent::PrFilesLoaded(req_gen, res));
        });
        std::thread::spawn(move || {
            let det = github::get_pr_detail(&gh2, tok2.as_deref(), number);
            let settings =
                github::get_repo_merge_settings(&gh2, tok2.as_deref()).unwrap_or_default();
            let _ = tx2.send(WorkerEvent::PrDetailLoaded(
                req_gen,
                det.map(|d| (d, settings)),
            ));
        });
        std::thread::spawn(move || {
            if !head_sha.is_empty() {
                let runs =
                    github::list_pr_checks(&gh3, tok3.as_deref(), &head_sha).unwrap_or_default();
                let _ = tx3.send(WorkerEvent::PrChecksLoaded { req_gen, runs });
            } else {
                let _ = tx3.send(WorkerEvent::PrChecksLoaded {
                    req_gen,
                    runs: Vec::new(),
                });
            }
            let conv = github::list_pr_conversation(&gh3, tok3.as_deref(), number);
            let _ = tx3.send(WorkerEvent::PrConversationLoaded(req_gen, conv));
            let commits = github::list_pr_commits(&gh3, tok3.as_deref(), number);
            let _ = tx3.send(WorkerEvent::PrCommitsLoaded(req_gen, commits));
            let inline = github::list_pr_review_comments(&gh3, tok3.as_deref(), number);
            let _ = tx3.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, inline));
            let labels = github::list_pr_labels(&gh3, tok3.as_deref(), number).unwrap_or_default();
            let reviewers =
                github::list_pr_reviewers(&gh3, tok3.as_deref(), number).unwrap_or_default();
            let assignees =
                github::list_pr_assignees(&gh3, tok3.as_deref(), number).unwrap_or_default();
            let _ = tx3.send(WorkerEvent::PrMetaLoaded {
                req_gen,
                labels,
                reviewers,
                assignees,
            });
        });
    }

    fn select_pr_file(&mut self, ix: usize) {
        let Some(f) = self.pr_files.get(ix) else {
            return;
        };
        self.selected_pr_file_ix = Some(ix);
        self.pr_collapsed_hunks.clear();
        self.pr_diff_lang = Lang::from_path(&f.filename);
        if let Some(ref patch) = f.patch {
            let diff = github::parse_pr_patch_to_diff(&f.filename, patch);
            self.pr_diff_rows = build_diff_rows(&diff, self.split_diff, &self.pr_collapsed_hunks);
            self.pr_diff_source = Some(diff);
        } else {
            self.pr_diff_source = None;
            self.pr_diff_rows.clear();
        }
        self.pr_diff_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    fn do_post_pr_comment(&mut self, cx: &mut Context<Self>) {
        let Some(pr_num) = self.selected_pr else {
            return;
        };
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error("Sign in with a GitHub token in Accounts to comment.".to_string());
            return;
        };
        let body = self.pr_comment_input.read(cx).value().trim().to_string();
        if body.is_empty() {
            return;
        }
        self.pr_comment_input.update(cx, |i, cx| i.clear(cx));
        let tx = self.tx.clone();
        let req_gen = self.pr_files_req_gen.load(Ordering::Relaxed);
        let gh2 = gh.clone();
        let tok2 = tok.clone();
        self.run_write_action(
            WriteAction::PostPrComment,
            "Posting comment…",
            move || {
                github::post_pr_comment(&gh, &tok, pr_num, &body)?;
                if let Ok(conv) = github::list_pr_conversation(&gh2, Some(&tok2), pr_num) {
                    let _ = tx.send(WorkerEvent::PrConversationLoaded(req_gen, Ok(conv)));
                }
                Ok(format!("Posted comment on PR #{pr_num}"))
            },
            false,
        );
    }

    fn open_edit_pr_modal(&mut self, pr: &PullRequest, cx: &mut Context<Self>) {
        let t = pr.title.clone();
        let b = pr.body.clone().unwrap_or_default();
        self.pr_edit_title_input
            .update(cx, |i, cx| i.set_value(t, cx));
        self.pr_edit_body_input
            .update(cx, |i, cx| i.set_value(b, cx));
        self.modal = Some(Modal::EditPr {
            pr_number: pr.number,
        });
        cx.notify();
    }

    fn do_save_pr_edit(&mut self, pr_number: u64, cx: &mut Context<Self>) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error("Sign in with a GitHub token in Accounts to edit PRs.".to_string());
            return;
        };
        let title = self.pr_edit_title_input.read(cx).value().trim().to_string();
        let body = self.pr_edit_body_input.read(cx).value().to_string();
        if title.is_empty() {
            self.show_error("PR title cannot be empty.".to_string());
            return;
        }
        self.modal = None;
        let rollback = self.prs.iter().find(|p| p.number == pr_number).map(|p| {
            OptimisticPrRollback::RestorePrMeta {
                pr_number,
                title: p.title.clone(),
                body: p.body.clone(),
            }
        });
        if let Some(p) = self.prs.iter_mut().find(|p| p.number == pr_number) {
            p.title = title.clone();
            p.body = Some(body.clone());
        }
        self.run_write_action_optimistic(
            WriteAction::EditPr,
            "Updating PR…",
            rollback,
            move || {
                github::update_pull_request(&gh, &tok, pr_number, &title, &body)
                    .map(|_| format!("Updated PR #{pr_number}"))
            },
            false,
        );
    }

    fn open_merge_pr_modal(&mut self, pr: &PullRequest, cx: &mut Context<Self>) {
        let default_method = if self.pr_merge_settings.allow_squash_merge {
            MergeMethod::Squash
        } else if self.pr_merge_settings.allow_merge_commit {
            MergeMethod::Merge
        } else {
            MergeMethod::Rebase
        };
        let t = format!("{} (#{})", pr.title, pr.number);
        self.pr_merge_title_input
            .update(cx, |i, cx| i.set_value(t, cx));
        self.pr_merge_body_input.update(cx, |i, cx| i.clear(cx));
        let ms = self
            .pr_detail
            .as_ref()
            .and_then(|d| d.mergeable_state.clone());
        let pr_num = pr.number;
        self.merge_admin_bypass = false;
        self.modal = Some(Modal::MergePr {
            pr_number: pr_num,
            title: pr.title.clone(),
            head_ref: pr.head.branch_ref.clone(),
            base_ref: pr.base.branch_ref.clone(),
            method: default_method,
            merge_state: ms,
        });
        // Refresh live PR merge state so stale cached "unstable" flips automatically once CI finishes
        self.refresh_pr_detail_silent(pr_num);
        cx.notify();
    }

    fn do_merge_pr(
        &mut self,
        pr_number: u64,
        head_ref: String,
        base_ref: String,
        method: MergeMethod,
        cx: &mut Context<Self>,
    ) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error(
                "Sign in with a GitHub token in Accounts to merge pull requests.".to_string(),
            );
            return;
        };
        let title = self.pr_merge_title_input.read(cx).value().to_string();
        let body = self.pr_merge_body_input.read(cx).value().to_string();
        self.modal = None;
        self.busy = true;
        self.busy_label = format!("Merging PR #{pr_number}…");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::merge_pull_request(&gh, &tok, pr_number, method, &title, &body);
            let _ = tx.send(WorkerEvent::PrMerged {
                pr_number,
                head_ref,
                base_ref,
                res,
            });
        });
    }

    fn do_update_pr_branch(&mut self, pr_number: u64) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error(
                "Sign in with a GitHub token in Accounts to update branch.".to_string(),
            );
            return;
        };
        self.run_write_action(
            WriteAction::UpdatePrBranch,
            "Updating PR branch…",
            move || {
                github::update_pr_branch(&gh, &tok, pr_number)
                    .map(|_| format!("Updated PR #{pr_number} branch"))
            },
            false,
        );
    }

    fn do_checkout_pr(&mut self, pr_number: u64) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::CheckoutPr,
            "Checking out PR locally…",
            move || git_ops::checkout_pr_branch(&repo, pr_number),
            false,
        );
    }

    fn do_resolve_pr_conflicts(&mut self, pr_number: u64, base_ref: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::CheckoutPr,
            "Checking out PR & merging base branch…",
            move || git_ops::checkout_pr_and_merge_base(&repo, pr_number, &base_ref),
            false,
        );
    }

    fn do_set_pr_state(&mut self, pr_number: u64, state: &'static str) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error(
                "Sign in with a GitHub token in Accounts to change PR state.".to_string(),
            );
            return;
        };
        self.modal = None;
        let rollback = self
            .prs
            .iter()
            .position(|p| p.number == pr_number)
            .map(|idx| {
                let prev = self.prs[idx].clone();
                OptimisticPrRollback::RestorePrState {
                    pr_number,
                    prev_state: prev.state.clone(),
                    removed_index: Some(idx),
                    removed_pr: Some(prev),
                }
            });
        if self.pr_state_filter != "all" && self.pr_state_filter != state {
            self.prs.retain(|p| p.number != pr_number);
        } else if let Some(p) = self.prs.iter_mut().find(|p| p.number == pr_number) {
            p.state = state.to_string();
        }
        let lbl = format!(
            "{} PR #{pr_number}",
            if state == "closed" {
                "Closed"
            } else {
                "Reopened"
            }
        );
        self.run_write_action_optimistic(
            WriteAction::SetPrState,
            if state == "closed" {
                "Closing PR…"
            } else {
                "Reopening PR…"
            },
            rollback,
            move || github::set_pr_state(&gh, &tok, pr_number, state).map(|_| lbl),
            false,
        );
    }

    fn open_branch_diff_modal(&mut self, base: String, head: String) {
        self.branch_diff_gen = self.branch_diff_gen.wrapping_add(1);
        let req_gen = self.branch_diff_gen;
        self.branch_diff_commits.clear();
        self.branch_diff_paths.clear();
        self.branch_diff_loading = self.repo_path.is_some();
        self.modal = Some(Modal::BranchDiff {
            base: base.clone(),
            head: head.clone(),
        });
        if let Some(repo) = self.repo_path.clone() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let commits = git_ops::fetch_commit_subjects_between(&repo, &base, &head, 12)
                    .unwrap_or_default();
                let paths =
                    git_ops::list_changed_paths_between(&repo, &base, &head).unwrap_or_default();
                let _ = tx.send(WorkerEvent::BranchDiffLoaded {
                    req_gen,
                    commits,
                    paths,
                });
            });
        }
    }

    fn default_base_branch_name(&self, head_ref: &str) -> String {
        if let Some(ref db) = self.pr_merge_settings.default_branch {
            let trimmed = db.trim();
            if !trimmed.is_empty() && trimmed != head_ref {
                return trimmed.to_string();
            }
        }
        for preferred in ["main", "master", "develop"] {
            if preferred != head_ref
                && self.branches.iter().any(|b| {
                    let clean = if b.is_remote {
                        b.name.split_once('/').map(|(_, r)| r).unwrap_or(&b.name)
                    } else {
                        b.name.as_str()
                    };
                    clean == preferred
                })
            {
                return preferred.to_string();
            }
        }
        self.branches
            .iter()
            .map(|b| {
                if b.is_remote {
                    b.name.split_once('/').map(|(_, r)| r).unwrap_or(&b.name)
                } else {
                    b.name.as_str()
                }
            })
            .find(|c| !c.eq_ignore_ascii_case("HEAD") && *c != head_ref)
            .unwrap_or("main")
            .to_string()
    }

    fn open_create_pr_modal(&mut self, cx: &mut Context<Self>) {
        let head = self.status.branch.clone();
        let base = self.default_base_branch_name(&head);
        let tpl = self
            .repo_path
            .as_ref()
            .and_then(|r| git_ops::fetch_pr_template(r))
            .unwrap_or_default();
        self.pr_create_title_input.update(cx, |i, cx| {
            i.set_value(prefill_summary_from_branch(&head).unwrap_or_default(), cx)
        });
        self.pr_create_body_input
            .update(cx, |i, cx| i.set_value(tpl, cx));
        self.pr_create_base_input
            .update(cx, |i, cx| i.set_value(base.clone(), cx));
        self.pr_create_base_search_input
            .update(cx, |i, cx| i.set_value("", cx));
        self.pr_create_base_selected = base;
        self.pr_create_base_picker_open = false;
        self.modal = Some(Modal::CreatePr {
            head_ref: head,
            draft: false,
        });
        cx.notify();
    }

    fn do_create_pr(&mut self, head_ref: String, draft: bool, cx: &mut Context<Self>) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error("Sign in with a GitHub token in Accounts to create a PR.".to_string());
            return;
        };
        let title = self
            .pr_create_title_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let body = self.pr_create_body_input.read(cx).value().to_string();
        let base = self.pr_create_base_selected.trim().to_string();
        if title.is_empty() || base.is_empty() {
            self.show_error("PR title and base branch are required.".to_string());
            return;
        }
        self.pr_create_base_picker_open = false;
        self.modal = None;
        let temp_number = u64::MAX - self.optimistic_pr_gen;
        let rollback = if self.pr_state_filter == "open" || self.pr_state_filter == "all" {
            self.prs.insert(
                0,
                PullRequest {
                    number: temp_number,
                    title: title.clone(),
                    state: "open".to_string(),
                    draft,
                    html_url: String::new(),
                    user: oxide_core::github::PrUser {
                        login: self
                            .config
                            .active_account()
                            .and_then(|a| a.github_login.clone())
                            .unwrap_or_else(|| "you".to_string()),
                    },
                    head: oxide_core::github::PrBranchRef {
                        branch_ref: head_ref.clone(),
                        sha: String::new(),
                    },
                    base: oxide_core::github::PrBranchRef {
                        branch_ref: base.clone(),
                        sha: String::new(),
                    },
                    body: Some(body.clone()),
                    ci_status: CheckStatus::Pending,
                },
            );
            Some(OptimisticPrRollback::RemoveInsertedPr { temp_number })
        } else {
            None
        };
        self.run_write_action_optimistic(
            WriteAction::CreatePr,
            "Creating pull request…",
            rollback,
            move || {
                github::create_pull_request(&gh, &tok, &title, &body, &head_ref, &base, draft)
                    .map(|n| format!("Created PR #{n}"))
            },
            false,
        );
    }

    fn do_after_merge_delete(
        &mut self,
        head_ref: String,
        base_ref: String,
        del_local: bool,
        del_remote: bool,
        force_local: bool,
    ) {
        let repo = self.repo_path.clone();
        let gh = self.github_remote.clone();
        let (_, tok) = self.active_auth();
        let cur_branch = self.status.branch.clone();
        let tx = self.tx.clone();
        self.modal = None;
        self.run_write_action(
            WriteAction::AfterMergeCleanup,
            "Cleaning up merged branch…",
            move || {
                let mut msgs = Vec::new();
                let mut backup_sha: Option<(PathBuf, String)> = None;
                if del_local {
                    if let Some(ref r) = repo {
                        backup_sha =
                            git_ops::rev_parse_branch_sha(r, &head_ref).map(|sha| (r.clone(), sha));
                        if cur_branch == head_ref {
                            let _ = git_ops::checkout_branch(r, &base_ref);
                        }
                        match git_ops::delete_branch(r, &head_ref, force_local) {
                            Ok(_) => msgs.push("deleted local"),
                            Err(e) => return Err(format!("Local branch delete failed: {e}")),
                        }
                    }
                }
                if del_remote {
                    if let (Some(g), Some(t)) = (gh.as_ref(), tok.as_deref()) {
                        github::delete_remote_branch(g, t, &head_ref)?;
                        msgs.push("deleted remote");
                    } else {
                        return Err("GitHub token required to delete remote branch.".to_string());
                    }
                }
                let summary = format!("Branch '{head_ref}': {}", msgs.join(", "));
                if let Some((r_bak, sha)) = backup_sha {
                    let _ = tx.send(WorkerEvent::BranchDeletedToast {
                        message: summary.clone(),
                        repo: r_bak,
                        branch: head_ref,
                        sha,
                    });
                }
                Ok(summary)
            },
            false,
        );
    }

    fn is_own_pr(&self, pr_number: u64) -> bool {
        let Some(pr) = self.prs.iter().find(|p| p.number == pr_number) else {
            return false;
        };
        let host = self
            .github_remote
            .as_ref()
            .map(|r| r.host.clone())
            .unwrap_or_else(|| "github.com".to_string());
        let my_login = self
            .config
            .account_for_repo(self.repo_path.as_deref(), &host)
            .and_then(|a| a.github_login.as_deref())
            .or_else(|| {
                self.config
                    .active_account()
                    .and_then(|a| a.github_login.as_deref())
            });
        my_login.is_some_and(|login| login.eq_ignore_ascii_case(&pr.user.login))
    }

    fn submit_pr_review(&mut self, event: &'static str, cx: &mut Context<Self>) {
        let Some(pr_num) = self.selected_pr else {
            return;
        };
        let Some(gh) = self.github_remote.clone() else {
            self.show_error("No GitHub remote detected.".to_string());
            return;
        };
        let (_, Some(tok)) = self.active_auth() else {
            self.show_error(
                "Sign in with a GitHub token in Accounts to submit PR reviews.".to_string(),
            );
            return;
        };
        if event != "COMMENT" && self.is_own_pr(pr_num) {
            self.show_error("GitHub doesn't allow approving or requesting changes on your own pull request. Select \"Comment\" instead.".to_string());
            return;
        }
        let body = self.pr_review_input.read(cx).value().trim().to_string();
        let pending = self.pr_pending_review.clone();
        if event != "APPROVE" && body.is_empty() && pending.is_empty() {
            self.show_error("Please enter a review comment first.".to_string());
            return;
        }
        let head_sha = self
            .prs
            .iter()
            .find(|p| p.number == pr_num)
            .map(|p| p.head.sha.clone())
            .unwrap_or_default();
        let lbl = match event {
            "APPROVE" => format!("Approved PR #{pr_num}"),
            "REQUEST_CHANGES" => format!("Requested changes on PR #{pr_num}"),
            _ => format!("Commented on PR #{pr_num}"),
        };
        let req_gen = self.pr_files_req_gen.load(Ordering::Relaxed);
        let tx = self.tx.clone();
        self.run_write_action(
            WriteAction::SubmitPrReview,
            "Submitting review…",
            move || {
                github::submit_pr_review_with_comments(
                    &gh, &tok, pr_num, event, &body, &head_sha, &pending,
                )?;
                let _ = tx.send(WorkerEvent::PrReviewAccepted);
                if let Ok(list) = github::list_pr_review_comments(&gh, Some(&tok), pr_num) {
                    let _ = tx.send(WorkerEvent::PrInlineCommentsLoaded(req_gen, Ok(list)));
                }
                Ok(lbl)
            },
            false,
        );
    }

    fn open_actions_modal(&mut self) {
        let Some(gh) = self.github_remote.clone() else {
            self.modal = Some(Modal::Actions {
                runs: Vec::new(),
                loading: false,
                error: Some("No GitHub remote detected on this repository.".to_string()),
            });
            return;
        };
        let (_, tok) = self.active_auth();
        self.modal = Some(Modal::Actions {
            runs: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_workflow_runs(&gh, tok.as_deref());
            let _ = tx.send(WorkerEvent::ActionsLoaded(res));
        });
    }

    fn open_submodules_lfs_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::SubmodulesLfs {
            submodules: Vec::new(),
            has_lfs: false,
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let subs = git_ops::fetch_submodules(&repo);
            let lfs = git_ops::detect_lfs(&repo);
            let _ = tx.send(WorkerEvent::SubmodulesLfsLoaded(subs, lfs));
        });
    }

    fn do_update_submodules(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let r2 = repo.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.busy_label = "Updating submodules…".to_string();
        std::thread::spawn(move || match git_ops::update_submodules(&repo) {
            Ok(msg) => {
                let _ = tx.send(WorkerEvent::ActionDone {
                    message: if msg.is_empty() {
                        "Submodules updated".to_string()
                    } else {
                        msg
                    },
                    refresh: invalidation_for(WriteAction::UpdateSubmodules),
                    optimistic_id: None,
                    clear_commit: false,
                    open_path: None,
                });
                let _ = tx.send(WorkerEvent::SubmodulesLfsLoaded(
                    git_ops::fetch_submodules(&r2),
                    git_ops::detect_lfs(&r2),
                ));
            }
            Err(e) => {
                let _ = tx.send(WorkerEvent::Error(e));
            }
        });
    }

    fn do_lfs_pull(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::LfsPull,
            "Running git lfs pull…",
            move || {
                git_ops::lfs_pull(&repo).map(|m| {
                    if m.is_empty() {
                        "LFS pull complete".to_string()
                    } else {
                        m
                    }
                })
            },
            false,
        );
    }

    fn open_settings_modal(&mut self, cx: &mut Context<Self>) {
        let ed = self.config.editor.clone();
        let term = self.config.terminal.clone();
        let tpl = self.config.commit_template.clone();
        self.settings_editor_input
            .update(cx, |i, cx| i.set_value(ed, cx));
        self.settings_terminal_input
            .update(cx, |i, cx| i.set_value(term, cx));
        self.settings_template_input
            .update(cx, |i, cx| i.set_value(tpl, cx));
        let px_val = self.config.http_proxy.clone();
        let ca_val = self.config.ca_bundle_path.clone();
        self.settings_proxy_input
            .update(cx, |i, cx| i.set_value(px_val, cx));
        self.settings_ca_input
            .update(cx, |i, cx| i.set_value(ca_val, cx));
        let ai_bu = self.config.ai.base_url.clone();
        let ai_fm = self.config.ai.fast_model.clone();
        let ai_sm = self.config.ai.smart_model.clone();
        self.settings_ai_base_url_input
            .update(cx, |i, cx| i.set_value(ai_bu, cx));
        self.settings_ai_fast_model_input
            .update(cx, |i, cx| i.set_value(ai_fm, cx));
        self.settings_ai_smart_model_input
            .update(cx, |i, cx| i.set_value(ai_sm, cx));
        self.settings_ai_key_input
            .update(cx, |i, cx| i.set_value("", cx));
        let ai_st = self.config.ai.custom_style_prompt.clone();
        self.settings_ai_style_input
            .update(cx, |i, cx| i.set_value(ai_st, cx));
        self.settings_ai_status_msg = None;
        if let Some(ref repo) = self.repo_path {
            let (ln, le) = git_ops::get_local_identity(repo);
            self.repo_id_name_input
                .update(cx, |i, cx| i.set_value(ln, cx));
            self.repo_id_email_input
                .update(cx, |i, cx| i.set_value(le, cx));
        } else {
            self.repo_id_name_input
                .update(cx, |i, cx| i.set_value("", cx));
            self.repo_id_email_input
                .update(cx, |i, cx| i.set_value("", cx));
        }
        self.remote_name_input
            .update(cx, |i, cx| i.set_value("", cx));
        self.remote_url_input
            .update(cx, |i, cx| i.set_value("", cx));
        self.settings_confirm_reset_all = false;
        self.settings_net_test_msg = None;
        self.ai_show_all_models = false;
        self.refresh_ai_settings_cache();
        self.modal = Some(Modal::Settings);
        if self.settings_category == SettingsCategory::Ai {
            self.trigger_ai_auto_fetch(true, cx);
        }
        cx.notify();
    }

    /// Refreshes cached Credential Manager & org-policy state used by Settings -> AI assistant
    /// so rendering never executes blocking `CredReadW` or disk reads per frame.
    fn refresh_ai_settings_cache(&mut self) {
        let prov = self.config.ai.provider;
        self.ai_cached_has_key = Some((prov, oxide_core::ai::has_provider_key(prov)));
        self.ai_cached_has_gh = self.active_auth().1.is_some();
        if !self.ai_cached_policy_loaded {
            self.ai_cached_org_policy = oxide_core::ai::OrgAiPolicy::load_default();
            self.ai_cached_policy_loaded = true;
        }
    }

    fn trigger_ai_auto_fetch(&mut self, scan_env: bool, cx: &mut Context<Self>) {
        if !self.config.ai.auto_fetch_models {
            return;
        }
        use oxide_core::ai::{self, AiProviderKind};
        if scan_env {
            let tx_loc = self.tx.clone();
            std::thread::spawn(move || {
                let probes = ai::detect_local_providers();
                let _ = tx_loc.send(WorkerEvent::AiLocalDetected {
                    probes,
                    manual: false,
                });
            });
            let tx_cli = self.tx.clone();
            std::thread::spawn(move || {
                let clis = ai::detect_cli_tools();
                let _ = tx_cli.send(WorkerEvent::AiClisScanned {
                    clis,
                    manual: false,
                });
            });
        }
        let cfg = self.config.ai.clone();
        if cfg.provider == AiProviderKind::Off {
            return;
        }
        let tok = self.active_ai_auth_token();
        let ready = match cfg.provider {
            AiProviderKind::Off => false,
            AiProviderKind::Ollama
            | AiProviderKind::LmStudio
            | AiProviderKind::CliBridge
            | AiProviderKind::Claude => true,
            AiProviderKind::GitHubModels | AiProviderKind::OpenAi | AiProviderKind::Gemini => {
                tok.is_some()
            }
            AiProviderKind::CustomOpenAi => !cfg.base_url.trim().is_empty(),
        };
        if !ready {
            return;
        }
        self.ai_fetch_gen = self.ai_fetch_gen.wrapping_add(1);
        let generation = self.ai_fetch_gen;
        let tx = self.tx.clone();
        self.settings_ai_status_msg = Some((
            true,
            format!("Fetching available models from {}…", cfg.provider.label()),
        ));
        std::thread::spawn(move || {
            let result = ai::fetch_available_models(&cfg, tok.as_deref());
            let _ = tx.send(WorkerEvent::AiModelsFetched { generation, result });
        });
        cx.notify();
    }

    fn active_ai_auth_token(&self) -> Option<String> {
        let gh_tok = self.active_auth().1;
        oxide_core::ai::resolve_auth_token(self.config.ai.provider, gh_tok.as_deref())
    }

    /// Guards every AI feature so unconfigured / unauthenticated users always get a clear
    /// prompt to connect an AI provider (with one-click Open AI Settings & Browser Sign-In).
    fn ensure_ai_ready_or_prompt(&mut self, feature: &str, cx: &mut Context<Self>) -> bool {
        if !self.is_ai_menu_visible() {
            self.modal = Some(Modal::AiSetupRequired {
                feature: feature.to_string(),
            });
            cx.notify();
            return false;
        }
        if self.config.ai.needs_cloud_consent() {
            self.settings_category = SettingsCategory::Ai;
            self.open_settings_modal(cx);
            self.set_toast(
                format!(
                    "Review and accept the Cloud Data Notice in Settings → AI assistant before using {feature}."
                ),
                false,
            );
            cx.notify();
            return false;
        }
        true
    }

    /// Returns `true` only when AI is configured and authenticated/ready — controls the top-level `AI ▾` menu.
    fn is_ai_menu_visible(&self) -> bool {
        use oxide_core::ai::{self, AiProviderKind};
        match self.config.ai.provider {
            AiProviderKind::Off => false,
            AiProviderKind::GitHubModels => self.active_ai_auth_token().is_some(),
            AiProviderKind::OpenAi | AiProviderKind::Gemini | AiProviderKind::Claude => {
                ai::has_provider_key(self.config.ai.provider)
            }
            AiProviderKind::CustomOpenAi => !self.config.ai.base_url.trim().is_empty(),
            AiProviderKind::Ollama | AiProviderKind::LmStudio | AiProviderKind::CliBridge => true,
        }
    }

    fn record_ai_prompt_preview(&mut self, sys: &str, user: &str, use_smart: bool) {
        let (safe_user, n) = if self.config.ai.redact_secrets && !self.config.ai.provider.is_local()
        {
            oxide_core::ai::redact_secrets(user)
        } else {
            (user.to_string(), 0)
        };
        let red_note = if n > 0 {
            format!(" · {n} secret(s) redacted")
        } else {
            String::new()
        };
        self.ai_last_prompt_preview = format!(
            "Endpoint: {}\nModel: {}{red_note}\n\n[SYSTEM]\n{sys}\n\n[USER]\n{safe_user}",
            self.config.ai.effective_endpoint(),
            self.config.ai.effective_model(use_smart),
        );
        self.ai_result_show_prompt = false;
    }

    fn undo_last_split_commit(&mut self) {
        let Some(prev_staged) = self.last_split_prev_staged.take() else {
            self.set_toast("No split-commit staging change to undo.", false);
            return;
        };
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cur_staged: Vec<String> = self.status.staged.iter().map(|e| e.path.clone()).collect();
        if !cur_staged.is_empty() {
            let _ = git_ops::unstage_files_bulk(&repo, &cur_staged);
        }
        if !prev_staged.is_empty() {
            let _ = git_ops::stage_files_bulk(&repo, &prev_staged);
        }
        self.apply_refresh(RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR), true);
        self.set_toast(
            format!(
                "Undid split staging — restored {} previously staged file(s).",
                prev_staged.len()
            ),
            false,
        );
    }

    fn do_ai_suggest_commit(&mut self, staged_paths: Vec<String>, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("Generate Commit Message", cx) {
            return;
        }
        let has_staged = !staged_paths.is_empty();
        let unstaged_paths: Vec<String> = self
            .status
            .unstaged
            .iter()
            .map(|e| e.path.clone())
            .collect();
        let active_op_name = (self.status.active_op != ActiveGitOp::None)
            .then(|| self.status.active_op.label().to_string());
        let (effective_paths, use_cached) = if has_staged {
            (staged_paths, true)
        } else if self.status.has_conflicts || active_op_name.is_some() {
            (unstaged_paths, false)
        } else if !unstaged_paths.is_empty() {
            (unstaged_paths, false)
        } else {
            self.set_toast(
                "Modify or stage a file first so AI has changes to summarize.",
                false,
            );
            cx.notify();
            return;
        };
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let branch = self.status.branch.clone();
        let tx = self.tx.clone();
        self.ai_busy = true;
        self.set_toast(
            format!(
                "Drafting commit message with {}…",
                cfg.provider.short_label()
            ),
            false,
        );
        std::thread::spawn(move || {
            let mut diff = if use_cached {
                git_ops::run_git(&repo, &["diff", "--cached", "--no-color"]).unwrap_or_default()
            } else {
                let mut d = git_ops::run_git(&repo, &["diff", "--no-color"]).unwrap_or_default();
                if d.trim().is_empty() {
                    d = git_ops::run_git(&repo, &["diff", "--cached", "--no-color"])
                        .unwrap_or_default();
                }
                if let Some(op) = active_op_name.as_deref() {
                    let merge_msg =
                        std::fs::read_to_string(repo.join(".git/MERGE_MSG")).unwrap_or_default();
                    if !merge_msg.trim().is_empty() {
                        d = format!("Active operation: {op}\nMERGE_MSG:\n{merge_msg}\n\n{d}");
                    }
                }
                d
            };
            if diff.trim().is_empty() && !effective_paths.is_empty() {
                diff = format!("Changed files:\n{}", effective_paths.join("\n"));
            }
            let recent: Vec<String> = git_ops::run_git(&repo, &["log", "-n", "8", "--format=%s"])
                .unwrap_or_default()
                .lines()
                .map(|l| l.to_string())
                .collect();
            let (sys, user) = oxide_core::ai::build_commit_message_prompt(
                &effective_paths,
                &diff,
                &recent,
                &branch,
            );
            let res = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                false,
                &sys,
                &user,
            )
            .map(|reply| {
                let (summary, body) = oxide_core::ai::parse_commit_suggestion(&reply.text);
                (summary, body, reply)
            });
            let _ = tx.send(WorkerEvent::AiCommitSuggested(res));
        });
        cx.notify();
    }

    fn do_ai_draft_pr(&mut self, head_ref: String, base_ref: String, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("Draft PR with AI", cx) {
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_busy = true;
        self.set_toast(
            format!(
                "Drafting PR description with {}…",
                cfg.provider.short_label()
            ),
            false,
        );
        std::thread::spawn(move || {
            let base = if base_ref.trim().is_empty() {
                "main"
            } else {
                base_ref.trim()
            };
            let range = format!("{base}..{head_ref}");
            let three_dot = format!("{base}...{head_ref}");
            let commits: Vec<String> = git_ops::run_git(&repo, &["log", &range, "--format=%s"])
                .unwrap_or_default()
                .lines()
                .map(|l| l.to_string())
                .collect();
            let files: Vec<String> = git_ops::run_git(&repo, &["diff", "--name-only", &three_dot])
                .unwrap_or_default()
                .lines()
                .map(|l| l.to_string())
                .collect();
            let diff =
                git_ops::run_git(&repo, &["diff", "--no-color", &three_dot]).unwrap_or_default();
            let (sys, user) =
                oxide_core::ai::build_pr_draft_prompt(&head_ref, base, &commits, &files, &diff);
            let res = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                false,
                &sys,
                &user,
            )
            .map(|reply| {
                let (title, body) = oxide_core::ai::parse_pr_draft(&reply.text);
                (title, body, reply)
            });
            let _ = tx.send(WorkerEvent::AiPrDrafted(res));
        });
        cx.notify();
    }

    fn do_ai_conflict_action(&mut self, explain_only: bool, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt(
            if explain_only {
                "Explain Conflict"
            } else {
                "Draft Merge Resolution"
            },
            cx,
        ) {
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let Some(ref cf) = self.current_conflict else {
            return;
        };
        let idx = self
            .conflict_active_idx
            .min(cf.blocks.len().saturating_sub(1));
        let Some(blk) = cf.blocks.get(idx) else {
            return;
        };
        let (sys, user) = if explain_only {
            oxide_core::ai::build_conflict_explain_prompt(
                &cf.path,
                &git_ops::short_conflict_label(&blk.ours_label),
                &git_ops::short_conflict_label(&blk.theirs_label),
                &blk.ours,
                &blk.base,
                &blk.theirs,
            )
        } else {
            oxide_core::ai::build_conflict_merge_prompt(
                &cf.path,
                &git_ops::short_conflict_label(&blk.ours_label),
                &git_ops::short_conflict_label(&blk.theirs_label),
                &blk.ours,
                &blk.base,
                &blk.theirs,
            )
        };
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_busy = true;
        self.set_toast(
            if explain_only {
                format!("Explaining conflict with {}…", cfg.provider.short_label())
            } else {
                format!("Drafting merge with {}…", cfg.provider.short_label())
            },
            false,
        );
        std::thread::spawn(move || {
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                !explain_only,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiConflictDrafted {
                block_idx: idx,
                explain_only,
                result,
            });
        });
        cx.notify();
    }

    #[inline]
    fn is_ai_loading_placeholder(content: &str) -> bool {
        content == "Streaming response…" || content.starts_with("__AI_LOADING__:")
    }

    fn open_ai_loading_modal(
        &mut self,
        title: String,
        subtitle: String,
        status_msg: String,
        pr_number: Option<u64>,
        is_review: bool,
    ) {
        self.ai_cancel.store(false, Ordering::Relaxed);
        self.ai_busy = true;
        self.ai_started_at = Some(Instant::now());
        self.ai_last_elapsed_sec = 0;
        self.modal = Some(Modal::AiResult {
            title,
            subtitle,
            content: format!("__AI_LOADING__:{status_msg}"),
            pr_number,
            error_actions: Vec::new(),
            is_review,
        });
    }

    fn cancel_ai_request(&mut self, cx: &mut Context<Self>) {
        self.ai_cancel.store(true, Ordering::Relaxed);
        self.ai_busy = false;
        self.ai_started_at = None;
        if matches!(self.modal, Some(Modal::AiResult { content: ref c, .. }) if Self::is_ai_loading_placeholder(c))
        {
            self.modal = None;
        }
        self.set_toast("Cancelled AI request", false);
        cx.notify();
    }

    fn open_delete_branch_dialog(
        &mut self,
        raw_name: &str,
        is_remote: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(ref repo) = self.repo_path else {
            return;
        };
        let clean = raw_name
            .trim()
            .strip_prefix("origin/")
            .unwrap_or(raw_name.trim())
            .to_string();
        if clean.is_empty() {
            return;
        }
        let local_exists = git_ops::local_branch_exists(repo, &clean);
        let remote_exists = git_ops::remote_branch_exists(repo, "origin", &clean) || is_remote;
        let is_current = self.status.branch == clean;
        let is_default = matches!(clean.as_str(), "main" | "master");
        let is_protected = self.config.protected_branches.iter().any(|p| p == &clean);
        let unmerged_commits = if local_exists {
            git_ops::count_unique_local_commits(repo, &clean)
        } else {
            0
        };
        let del_local = local_exists && !is_current && !is_default && !is_remote;
        let del_remote = remote_exists && !is_default && !is_protected && is_remote;
        self.modal = Some(Modal::DeleteBranchOptions {
            name: clean,
            local_exists,
            remote_exists,
            is_current,
            is_default,
            is_protected,
            unmerged_commits,
            del_local,
            del_remote,
        });
        cx.notify();
    }

    fn do_open_actions_logs(
        &mut self,
        run_id: u64,
        title: String,
        explain_with_ai: bool,
        cx: &mut Context<Self>,
    ) {
        if explain_with_ai && !self.ensure_ai_ready_or_prompt("CI Log Diagnosis", cx) {
            return;
        }
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, tok) = self.active_auth();
        let tx = self.tx.clone();
        let ai_cfg = self.config.ai.clone();
        let ai_tok = self.active_ai_auth_token();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        let branch = self.status.branch.clone();
        self.set_toast(
            if explain_with_ai {
                "Fetching CI logs & explaining failure…"
            } else {
                "Fetching GitHub Actions job logs…"
            },
            false,
        );
        std::thread::spawn(move || {
            match github::fetch_workflow_run_jobs_summary(&gh, tok.as_deref(), run_id) {
                Ok((summary, _)) => {
                    let safe_summary = oxide_core::ai::redact_secrets(&summary).0;
                    if explain_with_ai && ai_cfg.is_enabled() {
                        let (sys, user) = oxide_core::ai::build_error_explain_prompt(
                            &safe_summary,
                            &branch,
                            "GitHub Actions CI",
                        );
                        let res = oxide_core::ai::invoke_ai_chat(
                            &ai_cfg,
                            ai_tok.as_deref(),
                            repo_key.as_deref(),
                            false,
                            &sys,
                            &user,
                        );
                        let _ = tx.send(WorkerEvent::AiTextResult {
                            title: format!("AI CI Diagnosis — {title}"),
                            subtitle: format!("Run #{run_id}"),
                            pr_number: None,
                            error_actions: oxide_core::ai::suggest_safe_error_actions(
                                &safe_summary,
                            ),
                            is_review: false,
                            result: res,
                        });
                    } else {
                        let _ = tx.send(WorkerEvent::AiTextResult {
                            title: format!("CI Jobs & Steps — {title}"),
                            subtitle: format!("Run #{run_id}"),
                            pr_number: None,
                            error_actions: Vec::new(),
                            is_review: false,
                            result: Ok(oxide_core::AiReply {
                                text: safe_summary,
                                model: "github-actions".to_string(),
                                elapsed_ms: 0,
                                redacted_count: 0,
                            }),
                        });
                    }
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::AiTextResult {
                        title: format!("CI Logs — {title}"),
                        subtitle: format!("Run #{run_id}"),
                        pr_number: None,
                        error_actions: Vec::new(),
                        is_review: false,
                        result: Err(e),
                    });
                }
            }
        });
        cx.notify();
    }

    fn do_delete_branch_with_options(
        &mut self,
        name: String,
        del_local: bool,
        del_remote: bool,
        force_local: bool,
    ) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let gh = self.github_remote.clone();
        let (_, tok) = self.active_auth();
        let tx = self.tx.clone();
        self.modal = None;
        self.run_write_action(
            WriteAction::DeleteBranch,
            "Deleting branch…",
            move || {
                let mut done = Vec::new();
                let mut backup_sha: Option<String> = None;
                if del_local {
                    backup_sha = git_ops::rev_parse_branch_sha(&repo, &name);
                    git_ops::delete_branch(&repo, &name, force_local)?;
                    done.push("local");
                }
                if del_remote {
                    if let (Some(g), Some(t)) = (gh.as_ref(), tok.as_deref()) {
                        if github::delete_remote_branch(g, t, &name).is_err() {
                            git_ops::delete_remote_branch_git(&repo, "origin", &name)?;
                        }
                    } else {
                        git_ops::delete_remote_branch_git(&repo, "origin", &name)?;
                    }
                    done.push("remote");
                }
                let summary = format!("Deleted branch '{name}' ({})", done.join(" & "));
                if let Some(sha) = backup_sha {
                    let _ = tx.send(WorkerEvent::BranchDeletedToast {
                        message: summary.clone(),
                        repo: repo.clone(),
                        branch: name,
                        sha,
                    });
                }
                Ok(summary)
            },
            false,
        );
    }

    fn do_ai_split_commits(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("Split Changes into Commits", cx) {
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let mut files: Vec<String> = self.status.staged.iter().map(|f| f.path.clone()).collect();
        for f in &self.status.unstaged {
            if !files.contains(&f.path) {
                files.push(f.path.clone());
            }
        }
        files.retain(|f| oxide_core::ai::is_safe_repo_relative_path(f));
        if files.len() < 2 {
            self.show_error("Need at least 2 changed files to split into commits.".to_string());
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_cancel.store(false, Ordering::Relaxed);
        let cancel = self.ai_cancel.clone();
        self.ai_busy = true;
        self.set_toast("Grouping changes into atomic commits…", false);
        std::thread::spawn(move || {
            let diff = git_ops::run_git(&repo, &["diff", "HEAD", "--no-color"]).unwrap_or_default();
            let (sys, user) = oxide_core::ai::build_split_commits_prompt(&files, &diff);
            let res = oxide_core::ai::invoke_ai_chat_streaming(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                true,
                &sys,
                &user,
                Some(&cancel),
                None,
            )
            .map(|r| oxide_core::ai::parse_split_commit_groups(&r.text));
            let _ = tx.send(WorkerEvent::AiSplitCommitsLoaded(res));
        });
        cx.notify();
    }

    fn do_ai_bisect_rebase(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("Rebase / Bisect Assistant", cx) {
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let op = format!("{:?}", self.status.active_op);
        let branch = self.status.branch.clone();
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_cancel.store(false, Ordering::Relaxed);
        let cancel = self.ai_cancel.clone();
        let title = "AI Rebase / Bisect Assistant".to_string();
        self.ai_busy = true;
        self.modal = Some(Modal::AiResult {
            title: title.clone(),
            subtitle: format!("Analyzing {op} on {branch}…"),
            content: "Streaming response…".to_string(),
            pr_number: None,
            error_actions: Vec::new(),
            is_review: false,
        });
        let title_bg = title.clone();
        std::thread::spawn(move || {
            let conflicts = git_ops::list_conflicted_files(&repo).unwrap_or_default();
            let log_txt =
                git_ops::run_git(&repo, &["log", "-n", "12", "--oneline"]).unwrap_or_default();
            let (sys, user) =
                oxide_core::ai::build_bisect_rebase_prompt(&op, &branch, &log_txt, &conflicts);
            let mut cb = |chunk: &str| {
                let _ = tx.send(WorkerEvent::AiStreamChunk {
                    title: title_bg.clone(),
                    chunk: chunk.to_string(),
                });
            };
            let result = oxide_core::ai::invoke_ai_chat_streaming(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                false,
                &sys,
                &user,
                Some(&cancel),
                Some(&mut cb),
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title,
                subtitle: format!("{op} guidance"),
                pr_number: None,
                error_actions: Vec::new(),
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_find_palette_action(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Command Finder", cx) {
            return;
        }
        let query = self.palette_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            self.set_toast(
                "Type what you want to do first (e.g. 'undo my last commit').",
                false,
            );
            cx.notify();
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let catalog: Vec<(&'static str, &'static str)> = crate::action_registry::ACTION_REGISTRY
            .iter()
            .map(|a| (a.id, a.label))
            .collect();
        let valid_ids: Vec<&'static str> = catalog.iter().map(|(id, _)| *id).collect();
        let (sys, user) = oxide_core::ai::build_nl_action_prompt(&query, &catalog);
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_cancel.store(false, Ordering::Relaxed);
        let cancel = self.ai_cancel.clone();
        self.ai_busy = true;
        std::thread::spawn(move || {
            let res = oxide_core::ai::invoke_ai_chat_streaming(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                false,
                &sys,
                &user,
                Some(&cancel),
                None,
            )
            .map(|r| oxide_core::ai::parse_nl_action_id(&r.text, &valid_ids));
            let _ = tx.send(WorkerEvent::AiNlActionMatched(res));
        });
        cx.notify();
    }

    fn do_ai_explain_error(&mut self, error_text: String, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Error Explanation", cx) {
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let branch = self.status.branch.clone();
        let op = format!("{:?}", self.status.active_op);
        let error_actions = oxide_core::ai::suggest_safe_error_actions(&error_text);
        let (sys, user) = oxide_core::ai::build_error_explain_prompt(&error_text, &branch, &op);
        self.record_ai_prompt_preview(&sys, &user, false);
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_cancel.store(false, Ordering::Relaxed);
        let cancel = self.ai_cancel.clone();
        let title = "AI Error Explanation".to_string();
        let title_bg = title.clone();
        self.ai_busy = true;
        self.modal = Some(Modal::AiResult {
            title: title.clone(),
            subtitle: "Streaming explanation…".to_string(),
            content: "Streaming response…".to_string(),
            pr_number: None,
            error_actions: error_actions.clone(),
            is_review: false,
        });
        std::thread::spawn(move || {
            let mut cb = |chunk: &str| {
                let _ = tx.send(WorkerEvent::AiStreamChunk {
                    title: title_bg.clone(),
                    chunk: chunk.to_string(),
                });
            };
            let result = oxide_core::ai::invoke_ai_chat_streaming(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                false,
                &sys,
                &user,
                Some(&cancel),
                Some(&mut cb),
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title,
                subtitle: "Suggested cause and safe next steps".to_string(),
                pr_number: None,
                error_actions,
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_review_staged(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Pre-Commit Review", cx) {
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            "AI Pre-Commit Review".to_string(),
            format!("Staged changes · {}", cfg.provider.short_label()),
            format!(
                "Reviewing staged changes with {}…",
                cfg.provider.short_label()
            ),
            None,
            true,
        );
        std::thread::spawn(move || {
            let diff =
                git_ops::run_git(&repo, &["diff", "--cached", "--no-color"]).unwrap_or_default();
            if diff.trim().is_empty() {
                let _ = tx.send(WorkerEvent::AiTextResult {
                    title: "AI Pre-Commit Review".to_string(),
                    subtitle: "Staged changes".to_string(),
                    pr_number: None,
                    error_actions: Vec::new(),
                    is_review: false,
                    result: Err("Stage at least one file before running AI review.".to_string()),
                });
                return;
            }
            let (sys, user) = oxide_core::ai::build_code_review_prompt("Staged changes", &diff);
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                true,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: "AI Pre-Commit Review".to_string(),
                subtitle: "Staged changes".to_string(),
                pr_number: None,
                error_actions: Vec::new(),
                is_review: true,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_review_pr(&mut self, pr_num: u64, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI PR Review", cx) {
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let mut combined = String::new();
        for f in self.pr_files.iter().take(40) {
            if let Some(ref patch) = f.patch {
                combined.push_str(&format!("diff --git a/{0} b/{0}\n{patch}\n", f.filename));
            }
        }
        if combined.trim().is_empty() {
            self.show_error(
                "No PR diff patches loaded yet — wait for PR files to load and retry.".to_string(),
            );
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let (p_sys, p_user) =
            oxide_core::ai::build_code_review_prompt(&format!("Pull request #{pr_num}"), &combined);
        self.record_ai_prompt_preview(&p_sys, &p_user, true);
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            format!("AI Review — PR #{pr_num}"),
            format!(
                "Automated findings from PR diff · {}",
                cfg.provider.short_label()
            ),
            format!(
                "Reviewing PR #{pr_num} with {}…",
                cfg.provider.short_label()
            ),
            Some(pr_num),
            true,
        );
        std::thread::spawn(move || {
            let scope = format!("Pull request #{pr_num}");
            let (sys, user) = oxide_core::ai::build_code_review_prompt(&scope, &combined);
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                true,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: format!("AI Review — PR #{pr_num}"),
                subtitle: "Automated findings from PR diff".to_string(),
                pr_number: Some(pr_num),
                error_actions: Vec::new(),
                is_review: true,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_explain_selected_diff(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Diff Explanation", cx) {
            return;
        }
        let Some(diff) = self.current_diff.as_ref() else {
            self.show_error("Select a changed file first so AI can explain its diff.".to_string());
            cx.notify();
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let path = diff.path.clone();
        let mut raw = format!("diff --git a/{path} b/{path}\n");
        for l in &diff.lines {
            raw.push_str(&l.text);
            raw.push('\n');
        }
        let tok = self.active_ai_auth_token();
        let (p_sys, p_user) = oxide_core::ai::build_diff_explain_prompt(&path, &raw);
        self.record_ai_prompt_preview(&p_sys, &p_user, false);
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            format!("AI Diff Summary — {path}"),
            format!(
                "Plain-English summary of changes · {}",
                cfg.provider.short_label()
            ),
            format!("Explaining {path} with {}…", cfg.provider.short_label()),
            None,
            false,
        );
        std::thread::spawn(move || {
            let (sys, user) = oxide_core::ai::build_diff_explain_prompt(&path, &raw);
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                false,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: format!("AI Diff Summary — {path}"),
                subtitle: "Plain-English summary of changes".to_string(),
                pr_number: None,
                error_actions: Vec::new(),
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn open_ai_ask_modal(&mut self, cx: &mut Context<Self>) {
        if !self.ensure_ai_ready_or_prompt("Ask AI About Diff", cx) {
            return;
        }
        let Some(diff) = self.current_diff.as_ref() else {
            self.show_error("Select a changed file first to ask AI about its diff.".to_string());
            cx.notify();
            return;
        };
        let path = diff.path.clone();
        let mut raw = format!("diff --git a/{path} b/{path}\n");
        for l in &diff.lines {
            raw.push_str(&l.text);
            raw.push('\n');
        }
        self.ai_ask_input.update(cx, |i, cx| i.set_value("", cx));
        self.modal = Some(Modal::AiAsk {
            context_label: path,
            context_text: raw,
            show_prompt_preview: false,
        });
        cx.notify();
    }

    fn do_ai_ask_submit(
        &mut self,
        context_label: String,
        context_text: String,
        cx: &mut Context<Self>,
    ) {
        if self.ai_busy {
            return;
        }
        let question = self.ai_ask_input.read(cx).value().trim().to_string();
        if question.is_empty() {
            self.set_toast("Type a question first.", false);
            cx.notify();
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let (sys, user) =
            oxide_core::ai::build_ask_prompt(&context_label, &context_text, &question);
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            format!("AI Answer — {context_label}"),
            question.clone(),
            format!(
                "Asking {} about {context_label}…",
                cfg.provider.short_label()
            ),
            None,
            false,
        );
        std::thread::spawn(move || {
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                false,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: format!("AI Answer — {context_label}"),
                subtitle: question,
                pr_number: None,
                error_actions: Vec::new(),
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_explain_selected_commit(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Commit Summary", cx) {
            return;
        }
        let Some(det) = self.selected_commit_detail.as_ref() else {
            self.show_error("Select a commit in History first.".to_string());
            cx.notify();
            return;
        };
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let hash = det.hash.clone();
        let short_hash = det.short_hash.clone();
        let subject = det.subject.clone();
        let body = det.body.clone();
        let files: Vec<String> = det.files.iter().map(|f| f.path.clone()).collect();
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            format!("AI Commit Summary — {short_hash}"),
            subject.clone(),
            format!(
                "Explaining commit {short_hash} with {}…",
                cfg.provider.short_label()
            ),
            None,
            false,
        );
        std::thread::spawn(move || {
            let diff = git_ops::run_git(&repo, &["show", "--no-color", "--format=", &hash])
                .unwrap_or_default();
            let (sys, user) = oxide_core::ai::build_commit_explain_prompt(
                &short_hash,
                &subject,
                &body,
                &files,
                &diff,
            );
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                false,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: format!("AI Commit Summary — {short_hash}"),
                subtitle: subject,
                pr_number: None,
                error_actions: Vec::new(),
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_generate_changelog(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("AI Release Notes", cx) {
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let cfg = self.config.ai.clone();
        let repo_key = repo.to_string_lossy().into_owned();
        if let Err(e) = cfg.check_repo_allowed(Some(&repo_key)) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.open_ai_loading_modal(
            "AI Release Notes (Markdown)".to_string(),
            format!("Generating with {}…", cfg.provider.short_label()),
            format!(
                "Generating release notes with {}…",
                cfg.provider.short_label()
            ),
            None,
            false,
        );
        std::thread::spawn(move || {
            let last_tag = git_ops::run_git(&repo, &["describe", "--tags", "--abbrev=0"])
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let (range_label, log_out) = if let Some(tag) = last_tag {
                let r = format!("{tag}..HEAD");
                let out = git_ops::run_git(&repo, &["log", &r, "--format=%s"]).unwrap_or_default();
                (r, out)
            } else {
                let out = git_ops::run_git(&repo, &["log", "-n", "30", "--format=%s"])
                    .unwrap_or_default();
                ("Latest 30 commits".to_string(), out)
            };
            let subjects: Vec<String> = log_out.lines().map(|l| l.to_string()).collect();
            if subjects.is_empty() {
                let _ = tx.send(WorkerEvent::AiTextResult {
                    title: "AI Release Notes".to_string(),
                    subtitle: range_label,
                    pr_number: None,
                    error_actions: Vec::new(),
                    is_review: false,
                    result: Err("No commits found in range for release notes.".to_string()),
                });
                return;
            }
            let (sys, user) = oxide_core::ai::build_changelog_prompt(&range_label, &subjects);
            let result = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                Some(&repo_key),
                false,
                &sys,
                &user,
            );
            let _ = tx.send(WorkerEvent::AiTextResult {
                title: "AI Release Notes (Markdown)".to_string(),
                subtitle: range_label,
                pr_number: None,
                error_actions: Vec::new(),
                is_review: false,
                result,
            });
        });
        cx.notify();
    }

    fn do_ai_history_filter(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        if !self.ensure_ai_ready_or_prompt("History AI Search", cx) {
            return;
        }
        let query = self
            .history_filter_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if query.is_empty() {
            self.set_toast("Type a plain-English question in the History search box first (e.g. 'conflict fixes').", false);
            cx.notify();
            return;
        }
        let cfg = self.config.ai.clone();
        let repo_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().into_owned());
        if let Err(e) = cfg.check_repo_allowed(repo_key.as_deref()) {
            self.show_error(e);
            cx.notify();
            return;
        }
        let tok = self.active_ai_auth_token();
        let tx = self.tx.clone();
        self.ai_busy = true;
        self.set_toast(
            format!("Translating search with {}…", cfg.provider.short_label()),
            false,
        );
        std::thread::spawn(move || {
            let (sys, user) = oxide_core::ai::build_nl_history_prompt(&query);
            let res = oxide_core::ai::invoke_ai_chat(
                &cfg,
                tok.as_deref(),
                repo_key.as_deref(),
                false,
                &sys,
                &user,
            )
            .map(|reply| (oxide_core::ai::parse_nl_history_filter(&reply.text), reply));
            let _ = tx.send(WorkerEvent::AiHistoryFilter(res));
        });
        cx.notify();
    }

    fn do_set_remote(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let name = self.remote_name_input.read(cx).value().trim().to_string();
        let url = self.remote_url_input.read(cx).value().trim().to_string();
        if name.is_empty() || url.is_empty() {
            self.show_error("Remote name and URL are required.".to_string());
            return;
        }
        let n_lbl = name.clone();
        self.remote_name_input
            .update(cx, |i, cx| i.set_value("", cx));
        self.remote_url_input
            .update(cx, |i, cx| i.set_value("", cx));
        self.run_write_action(
            WriteAction::SetRemote,
            "Saving remote…",
            move || {
                git_ops::set_remote(&repo, &name, &url).map(|_| format!("Saved remote '{n_lbl}'"))
            },
            false,
        );
    }

    fn do_save_repo_identity(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let name = self.repo_id_name_input.read(cx).value().trim().to_string();
        let email = self.repo_id_email_input.read(cx).value().trim().to_string();
        if name.is_empty() && email.is_empty() {
            self.show_error("Enter a local user.name or user.email to save.".to_string());
            return;
        }
        self.run_write_action(
            WriteAction::SaveRepoIdentity,
            "Saving repo identity…",
            move || {
                git_ops::set_local_identity(&repo, &name, &email)
                    .map(|_| "Saved repo-local Git identity".to_string())
            },
            false,
        );
    }

    fn open_branch_cleanup_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let prot = self.config.protected_branches.clone();
        self.modal = Some(Modal::BranchCleanup {
            items: Vec::new(),
            selected: HashSet::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::list_cleanup_branches(&repo, &prot);
            let _ = tx.send(WorkerEvent::BranchCleanupLoaded(res));
        });
    }

    fn do_delete_cleanup_branches(&mut self, branches: Vec<String>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        self.run_write_action(
            WriteAction::DeleteBranchesBulk,
            "Deleting branches safely…",
            move || {
                let (deleted, errors) = git_ops::delete_branches_safe(&repo, &branches);
                if errors.is_empty() {
                    Ok(format!("Deleted {} branch(es)", deleted.len()))
                } else {
                    Err(format!(
                        "Deleted {}, {} skipped/failed: {}",
                        deleted.len(),
                        errors.len(),
                        errors.join("; ")
                    ))
                }
            },
            false,
        );
    }

    fn do_optimize_repo_speed(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::OptimizeSpeed,
            "Optimizing repository…",
            move || git_ops::enable_repo_speedups(&repo),
            false,
        );
    }

    fn open_interactive_rebase_modal(&mut self, count: usize) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::InteractiveRebase {
            base_ref: String::new(),
            entries: Vec::new(),
            count,
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::list_rebase_commits(&repo, count);
            let _ = tx.send(WorkerEvent::RebaseCommitsLoaded(res));
        });
    }

    fn do_run_interactive_rebase(
        &mut self,
        base_ref: String,
        entries: Vec<git_ops::RebaseTodoEntry>,
    ) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        self.run_write_action(
            WriteAction::InteractiveRebase,
            "Running interactive rebase…",
            move || git_ops::run_interactive_rebase(&repo, &base_ref, &entries),
            false,
        );
    }

    fn do_fixup_commit(&mut self, hash: String, short_hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::CreateFixup,
            "Creating fixup commit…",
            move || {
                git_ops::create_fixup_commit(&repo, &hash)
                    .map(|_| format!("Created fixup! commit for {short_hash}"))
            },
            true,
        );
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        use crate::settings_registry::{
            validate_optional_file_path, validate_proxy_url, validate_tool_command,
        };
        let ed = self
            .settings_editor_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let term = self
            .settings_terminal_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let tpl = self.settings_template_input.read(cx).value().to_string();
        let proxy = self
            .settings_proxy_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let ca = self.settings_ca_input.read(cx).value().trim().to_string();
        if let Some(err) = validate_tool_command(&ed).or_else(|| validate_tool_command(&term)) {
            self.settings_category = SettingsCategory::Tools;
            self.show_error(format!("Invalid Tools setting: {err}"));
            cx.notify();
            return;
        }
        if let Some(err) = validate_proxy_url(&proxy).or_else(|| validate_optional_file_path(&ca)) {
            self.settings_category = SettingsCategory::Network;
            self.settings_net_test_msg = Some((false, err.to_string()));
            self.show_error(format!("Invalid Network setting: {err}"));
            cx.notify();
            return;
        }
        self.config.editor = if ed.is_empty() {
            "code".to_string()
        } else {
            ed
        };
        self.config.terminal = if term.is_empty() {
            "powershell".to_string()
        } else {
            term
        };
        self.config.commit_template = tpl;
        self.config.http_proxy = proxy;
        self.config.ca_bundle_path = ca;
        github::set_network_options(&self.config.http_proxy, &self.config.ca_bundle_path);
        self.config.save();
        self.settings_confirm_reset_all = false;
        self.settings_saved_at = Some(Instant::now());
        self.modal = None;
        self.set_toast("Saved settings", false);
        cx.notify();
    }

    fn do_verify_account(&mut self, acc: GitAccount) {
        let Some(tok) = accounts::get_token_for_account(&acc) else {
            self.show_error(format!(
                "No stored token found for '{}'. Sign in via Browser or PAT first.",
                acc.label
            ));
            return;
        };
        let label = acc.label.clone();
        self.run_write_action(
            WriteAction::VerifyAccount,
            "Verifying account token…",
            move || {
                github::verify_user(&acc, &tok).map(|u| format!("Verified @{} ({label})", u.login))
            },
            false,
        );
    }

    fn do_check_index_lock(&mut self) {
        let Some(ref repo) = self.repo_path else {
            return;
        };
        if let Some((_, age_secs)) = git_ops::detect_index_lock(repo) {
            self.modal = Some(Modal::ConfirmRemoveIndexLock { age_secs });
        } else {
            self.set_toast("No .git/index.lock found — repository is unlocked.", false);
        }
    }

    fn do_remove_index_lock(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        self.index_lock_age_secs = None;
        self.run_write_action(
            WriteAction::RemoveIndexLock,
            "Removing index.lock…",
            move || {
                git_ops::remove_index_lock(&repo)
                    .map(|_| "Removed stale .git/index.lock".to_string())
            },
            false,
        );
    }

    fn do_remove_remote(&mut self, name: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let n_lbl = name.clone();
        self.run_write_action(
            WriteAction::RemoveRemote,
            "Removing remote…",
            move || {
                git_ops::remove_remote(&repo, &name).map(|_| format!("Removed remote '{n_lbl}'"))
            },
            false,
        );
    }

    fn do_stage_single_line(&mut self, line_idx: usize, reverse: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(ref diff) = self.current_diff else {
            return;
        };
        let Some(patch) = git_ops::build_single_line_patch(diff, line_idx) else {
            return;
        };
        self.run_write_action(
            WriteAction::StageLine,
            if reverse {
                "Unstaging line…"
            } else {
                "Staging line…"
            },
            move || {
                git_ops::stage_hunk_patch(&repo, &patch, reverse).map(|_| {
                    if reverse {
                        "Unstaged line".to_string()
                    } else {
                        "Staged line".to_string()
                    }
                })
            },
            false,
        );
    }

    fn do_open_in_terminal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        match git_ops::open_in_terminal(&repo, &self.config.terminal) {
            Ok(()) => self.set_toast(format!("Opened terminal ({})", self.config.terminal), false),
            Err(e) => self.show_error(e),
        }
    }

    fn do_view_on_github(&mut self) {
        if let Some(ref gh) = self.github_remote {
            if let Err(e) = git_ops::open_url(&gh.web_url()) {
                self.show_error(e);
            }
        } else {
            self.show_error("No GitHub remote detected on this repository.".to_string());
        }
    }

    fn format_diff_patch(diff: &FileDiff) -> String {
        let mut out = String::new();
        for ln in &diff.lines {
            let pfx = ln.kind.prefix();
            if pfx.is_empty() {
                out.push_str(&ln.text);
            } else if ln.kind == oxide_core::models::DiffLineKind::Hunk {
                out.push_str(&ln.text);
            } else {
                out.push_str(pfx);
                out.push_str(&ln.text);
            }
            out.push('\n');
        }
        out
    }

    fn full_path_for(&self, rel: &str) -> String {
        match self.repo_path {
            Some(ref r) => r.join(rel).to_string_lossy().replace('\\', "/"),
            None => rel.to_string(),
        }
    }

    fn do_ignore_rule(&mut self, rule: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let r_msg = rule.clone();
        self.run_write_action(
            WriteAction::UpdateGitignore,
            "Updating .gitignore…",
            move || {
                git_ops::append_gitignore_rule(&repo, &rule).map(|added| {
                    if added {
                        format!("Added '{r_msg}' to .gitignore")
                    } else {
                        format!("'{r_msg}' is already in .gitignore")
                    }
                })
            },
            false,
        );
    }

    fn open_github_branch(&mut self, branch: &str) {
        if let Some(ref gh) = self.github_remote {
            let clean = branch
                .strip_prefix("origin/")
                .or_else(|| branch.strip_prefix("upstream/"))
                .unwrap_or(branch);
            let url = format!("{}/tree/{clean}", gh.web_url());
            if let Err(e) = git_ops::open_url(&url) {
                self.show_error(e);
            }
        } else {
            self.show_error("No GitHub remote detected on this repository.".to_string());
        }
    }

    fn open_github_file(&mut self, rel: &str) {
        if let Some(ref gh) = self.github_remote {
            let br = if self.status.branch.is_empty() {
                "HEAD"
            } else {
                self.status.branch.as_str()
            };
            let url = format!("{}/blob/{br}/{rel}", gh.web_url());
            if let Err(e) = git_ops::open_url(&url) {
                self.show_error(e);
            }
        } else {
            self.show_error("No GitHub remote detected on this repository.".to_string());
        }
    }

    fn toggle_history_all_branches(&mut self) {
        self.history_all_branches = !self.history_all_branches;
        if let Some(repo) = self.repo_path.clone() {
            self.start_history_stream(repo);
        }
    }

    fn do_squash_last_n(&mut self, n: usize, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let msg = self.squash_msg_input.read(cx).value().trim().to_string();
        if msg.is_empty() {
            self.show_error("Enter a commit message for the squashed commit.".to_string());
            return;
        }
        self.modal = None;
        self.squash_msg_input.update(cx, |i, cx| i.clear(cx));
        self.run_write_action(
            WriteAction::SquashCommits,
            "Squashing commits…",
            move || {
                git_ops::squash_last_n(&repo, n, &msg).map(|_| format!("Squashed last {n} commits"))
            },
            false,
        );
    }

    fn open_compare_branches(&mut self, base: String, compare: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::CompareBranches {
            base: base.clone(),
            compare: compare.clone(),
            commits: Vec::new(),
            files: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::compare_branches(&repo, &base, &compare);
            let _ = tx.send(WorkerEvent::BranchCompareLoaded { base, compare, res });
        });
    }

    fn open_default_compare(&mut self) {
        self.open_cherry_pick_view();
    }

    fn open_cherry_pick_view(&mut self) {
        let cur = self.status.branch.clone();
        let target = self
            .branches
            .iter()
            .find(|b| !b.is_remote && (b.name == "main" || b.name == "master") && b.name != cur)
            .or_else(|| self.branches.iter().find(|b| !b.is_remote && b.name != cur))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| cur.clone());
        self.cp_selected.clear();
        self.cp_last_undo = None;
        self.cp_diff_preview = None;
        self.modal = Some(Modal::CherryPickSideBySide);
        self.load_cherry_pick_compare(cur, target, HashSet::new());
    }

    fn load_cherry_pick_compare(
        &mut self,
        source: String,
        target: String,
        mark_new: HashSet<String>,
    ) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let req_id = self.cp_req_gen.fetch_add(1, Ordering::Relaxed) + 1;
        self.cp_loading = true;
        self.cp_error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::load_cherry_pick_compare_fast(&repo, &source, &target, 400).map(
                |mut d| {
                    if !mark_new.is_empty() {
                        for c in &mut d.target_commits {
                            if mark_new.contains(&c.hash) {
                                c.is_new = true;
                            }
                        }
                    }
                    d
                },
            );
            let ok = res.is_ok();
            let _ = tx.send(WorkerEvent::CherryPickCompareLoaded(req_id, res));
            if ok {
                let (ahead, behind, matched_shas) =
                    git_ops::compute_cherry_pick_meta(&repo, &source, &target, 400);
                let _ = tx.send(WorkerEvent::CherryPickMetaLoaded {
                    req_id,
                    ahead,
                    behind,
                    matched_shas,
                });
            }
        });
    }

    fn do_cherry_pick_basket(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(ref data) = self.cp_compare_data else {
            return;
        };
        let hashes: Vec<String> = data
            .source_commits
            .iter()
            .rev()
            .filter(|c| self.cp_selected.contains(&c.hash))
            .map(|c| c.hash.clone())
            .collect();
        if hashes.is_empty() {
            self.show_error("Select at least one commit from the source pane.".to_string());
            return;
        }
        let target = data.target_branch.clone();
        let add_x = self.cp_add_x;
        let skip_empty = self.cp_skip_empty;
        let sign_commits = self.cp_sign_commits;
        let no_verify = self.cp_no_verify;
        self.busy = true;
        self.busy_label = format!("Cherry-picking {} commit(s) onto '{target}'…", hashes.len());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            match git_ops::cherry_pick_to_target_opts(
                &repo,
                &target,
                &hashes,
                add_x,
                skip_empty,
                sign_commits,
                no_verify,
            ) {
                Ok((applied, orig_sha)) => {
                    let _ = tx.send(WorkerEvent::CherryPickBatchDone {
                        target_branch: target,
                        orig_sha,
                        applied,
                        res: Ok(()),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::CherryPickBatchDone {
                        target_branch: target,
                        orig_sha: String::new(),
                        applied: Vec::new(),
                        res: Err(e),
                    });
                }
            }
        });
    }

    fn do_undo_last_cherry_pick(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some((target, orig_sha)) = self.cp_last_undo.take() else {
            return;
        };
        let target_reload = target.clone();
        let cur = self.status.branch.clone();
        let t_lbl = target.clone();
        let s = self
            .cp_compare_data
            .as_ref()
            .map(|d| d.source_branch.clone())
            .unwrap_or_default();
        self.run_write_action(
            WriteAction::UndoCherryPickBatch,
            "Undoing cherry-pick batch…",
            move || {
                if cur == target {
                    git_ops::run_git(&repo, &["reset", "--hard", &orig_sha])?;
                } else {
                    git_ops::run_git(&repo, &["branch", "-f", &target, &orig_sha])?;
                }
                Ok(format!("Reset '{t_lbl}' back to pre-cherry-pick commit"))
            },
            false,
        );
        if !s.is_empty() {
            self.load_cherry_pick_compare(s, target_reload, HashSet::new());
        }
    }

    fn create_workspace_from_scan(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let repos = git_ops::scan_repos_in_folder(&folder, 3);
        if repos.is_empty() {
            self.show_error("No Git repositories found in that folder.".to_string());
            return;
        }
        let typed = self
            .workspace_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let name = if typed.is_empty() {
            folder
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Workspace")
                .to_string()
        } else {
            typed
        };
        let id = format!(
            "ws-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        let paths: Vec<String> = repos
            .into_iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        let count = paths.len();
        self.config.workspaces.push(Workspace {
            id,
            name: name.clone(),
            repos: paths,
        });
        self.config.save();
        self.workspace_name_input.update(cx, |i, cx| i.clear(cx));
        self.set_toast(format!("Created workspace '{name}' ({count} repos)"), false);
        cx.notify();
    }

    fn run_write_action(
        &mut self,
        action: WriteAction,
        label: &str,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
        clear_commit: bool,
    ) {
        self.run_write_action_optimistic(action, label, None, f, clear_commit);
    }

    fn run_write_action_optimistic(
        &mut self,
        action: WriteAction,
        label: &str,
        rollback: Option<OptimisticPrRollback>,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
        clear_commit: bool,
    ) {
        let refresh = invalidation_for(action);
        let optimistic_id = rollback.map(|rb| {
            self.optimistic_pr_gen = self.optimistic_pr_gen.wrapping_add(1);
            let id = self.optimistic_pr_gen;
            self.optimistic_rollbacks.insert(id, rb);
            id
        });
        self.in_flight_writes += 1;
        self.busy = true;
        self.busy_label = label.to_string();
        let lock = self.write_lock.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            match f() {
                Ok(msg) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: msg,
                        refresh,
                        optimistic_id,
                        clear_commit,
                        open_path: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::ActionError {
                        error: e,
                        optimistic_id,
                    });
                }
            }
        });
    }

    fn do_stage_toggle(&mut self, entry: FileEntry) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let p = entry.path.clone();
        let undo_entry = entry.clone();
        if entry.staged {
            let reduced = crate::motion::effective_reduced_motion(self.config.reduced_motion);
            self.motion.on_file_stage_move(p.clone(), false, reduced);
            self.set_toast_with_undo(
                format!("Unstaged {p}"),
                UndoAction::ToggleStage { entry: undo_entry },
            );
            self.run_write_action(
                WriteAction::UnstageFile,
                "Unstaging…",
                move || git_ops::unstage_file(&repo, &p).map(|_| format!("Unstaged {p}")),
                false,
            );
        } else {
            let reduced = crate::motion::effective_reduced_motion(self.config.reduced_motion);
            self.motion.on_file_stage_move(p.clone(), true, reduced);
            self.set_toast_with_undo(
                format!("Staged {p}"),
                UndoAction::ToggleStage { entry: undo_entry },
            );
            self.run_write_action(
                WriteAction::StageFile,
                "Staging…",
                move || git_ops::stage_file(&repo, &p).map(|_| format!("Staged {p}")),
                false,
            );
        }
    }

    fn do_stage_all(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::StageAll,
            "Staging all…",
            move || git_ops::stage_all(&repo).map(|_| "Staged all changes".to_string()),
            false,
        );
    }

    fn do_unstage_all(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::UnstageAll,
            "Unstaging all…",
            move || git_ops::unstage_all(&repo).map(|_| "Unstaged all changes".to_string()),
            false,
        );
    }

    fn do_discard_confirmed(&mut self, entry: FileEntry) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let p = entry.path.clone();
        let tx = self.tx.clone();
        self.busy = true;
        self.busy_label = "Discarding…".to_string();
        std::thread::spawn(move || {
            let backup = save_discard_backup(&repo, &p);
            match git_ops::discard_file(&repo, &entry) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: format!("Discarded {p}"),
                        refresh: invalidation_for(WriteAction::DiscardFile),
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: None,
                    });
                    if let Some(bp) = backup {
                        let _ = tx.send(WorkerEvent::DiscardBackupReady {
                            repo,
                            rel_path: p,
                            backup: bp,
                        });
                    }
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn draft_key_for_current(&self) -> Option<String> {
        let repo = self.repo_path.as_ref()?;
        let br = self.status.branch.trim();
        if br.is_empty() {
            return None;
        }
        Some(format!(
            "{}::{br}",
            repo.to_string_lossy().replace('\\', "/")
        ))
    }

    fn save_current_draft(&mut self, cx: &Context<Self>) {
        let Some(key) = self.draft_key_for_current() else {
            return;
        };
        let s = self.commit_summary_input.read(cx).value().to_string();
        let d = self.commit_desc_input.read(cx).value().to_string();
        if s.trim().is_empty() && d.trim().is_empty() {
            self.config.commit_drafts.remove(&key);
        } else {
            self.config.commit_drafts.insert(key, (s, d));
        }
        self.config.save();
    }

    fn restore_draft_for_current(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.draft_key_for_current() else {
            return;
        };
        if let Some((s, d)) = self.config.commit_drafts.get(&key).cloned() {
            self.commit_summary_input
                .update(cx, |i, cx| i.set_value(s, cx));
            self.commit_desc_input
                .update(cx, |i, cx| i.set_value(d, cx));
        }
    }

    fn do_prefill_from_branch(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = prefill_summary_from_branch(&self.status.branch) {
            self.commit_summary_input
                .update(cx, |i, cx| i.set_value(s, cx));
            self.save_current_draft(cx);
            self.show_templates_strip = false;
            cx.notify();
        } else {
            self.show_error("Current branch name does not suggest a commit prefix.".to_string());
        }
    }

    fn do_commit(&mut self, cx: &mut Context<Self>) {
        self.do_commit_opts(false, cx);
    }

    fn do_commit_opts(&mut self, push_after: bool, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let summary = self
            .commit_summary_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if summary.is_empty() {
            self.show_error("Please enter a commit summary.".to_string());
            return;
        }
        let amend = self.amend_mode;
        if !amend && self.status.staged.is_empty() {
            self.show_error("Stage at least one file before committing.".to_string());
            return;
        }
        let desc = self.commit_desc_input.read(cx).value().to_string();
        self.do_commit_exec(repo, summary, desc, amend, push_after, false);
    }

    fn do_commit_exec(
        &mut self,
        repo: PathBuf,
        summary: String,
        desc: String,
        amend: bool,
        push_after: bool,
        no_verify: bool,
    ) {
        self.config.recent_commit_messages.retain(|m| m != &summary);
        self.config
            .recent_commit_messages
            .insert(0, summary.clone());
        self.config.recent_commit_messages.truncate(10);
        if let Some(key) = self.draft_key_for_current() {
            self.config.commit_drafts.remove(&key);
        }
        self.config.save();

        let (auth_h, auth_t) = self.active_auth();
        let lbl = if push_after {
            format!("Committed & pushed: {summary}")
        } else if amend {
            format!("Amended commit: {summary}")
        } else if no_verify {
            format!("Committed (no hooks): {summary}")
        } else {
            format!("Committed: {summary}")
        };
        self.amend_mode = false;
        self.redo_commit_stack.clear();
        self.busy = true;
        self.busy_label = if push_after {
            "Committing & pushing…"
        } else if amend {
            "Amending commit…"
        } else {
            "Committing…"
        }
        .to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            match git_ops::commit_with_options(&repo, &summary, &desc, amend, no_verify) {
                Ok(()) => {
                    if push_after {
                        if let Err(pe) =
                            git_ops::push(&repo, false, auth_h.as_deref(), auth_t.as_deref(), false)
                        {
                            let _ = tx.send(WorkerEvent::Error(pe));
                            return;
                        }
                    }
                    let refresh = if push_after {
                        invalidation_for(WriteAction::Commit)
                            .union(invalidation_for(WriteAction::Push))
                    } else {
                        invalidation_for(WriteAction::Commit)
                    };
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: lbl,
                        refresh,
                        optimistic_id: None,
                        clear_commit: true,
                        open_path: None,
                    });
                }
                Err(e) => {
                    if !no_verify {
                        let _ = tx.send(WorkerEvent::CommitFailed {
                            summary,
                            desc,
                            amend,
                            push_after,
                            error: e,
                        });
                    } else {
                        let _ = tx.send(WorkerEvent::Error(e));
                    }
                }
            }
        });
    }

    fn open_clean_files_modal(&mut self, include_ignored: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::CleanFiles {
            include_ignored,
            files: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::preview_clean_files(&repo, include_ignored);
            let _ = tx.send(WorkerEvent::CleanPreviewLoaded(include_ignored, res));
        });
    }

    fn do_clean_files(&mut self, include_ignored: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        self.run_write_action(
            WriteAction::CleanUntracked,
            "Cleaning files…",
            move || {
                let _ = git_ops::clean_untracked_files(&repo, include_ignored)?;
                Ok(if include_ignored {
                    "Cleaned untracked and ignored files".to_string()
                } else {
                    "Cleaned untracked files".to_string()
                })
            },
            false,
        );
    }

    fn do_restore_file_from_commit(&mut self, hash: String, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let short: String = hash.chars().take(7).collect();
        self.modal = None;
        let lbl = format!("Restored {path} from {short}");
        self.run_write_action(
            WriteAction::RestoreFileFromCommit,
            "Restoring file…",
            move || {
                git_ops::restore_file_from_commit(&repo, &hash, &path)?;
                Ok(lbl)
            },
            false,
        );
    }

    fn run_history_pickaxe(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let q = self.last_history_filter.trim().to_string();
        if q.is_empty() {
            self.push_toast(
                ToastKind::Info,
                "Type a symbol or string in the History filter box first, then click -S.",
                None,
                Vec::new(),
            );
            return;
        }
        let tx = self.tx.clone();
        self.set_toast(format!("Searching diffs for \"{q}\"…"), false);
        std::thread::spawn(move || {
            let res = git_ops::search_history_pickaxe(&repo, &q, 1_500);
            let _ = tx.send(WorkerEvent::PickaxeLoaded(q, res));
        });
    }

    fn run_history_path_filter(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let q = self.last_history_filter.trim().to_string();
        if q.is_empty() {
            self.show_error(
                "Type a file or folder path in the History filter box first, then click Path."
                    .to_string(),
            );
            return;
        }
        let tx = self.tx.clone();
        self.set_toast(format!("Filtering commits touching \"{q}\"…"), false);
        std::thread::spawn(move || {
            let res = git_ops::search_history_by_path(&repo, &q, 1_500);
            let _ = tx.send(WorkerEvent::PickaxeLoaded(format!("path:{q}"), res));
        });
    }

    fn open_insights_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = Some(Modal::Insights {
            data: None,
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::fetch_repo_insights(&repo);
            let _ = tx.send(WorkerEvent::InsightsLoaded(res));
        });
    }

    fn open_bisect_modal(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let st = git_ops::fetch_bisect_status(&repo);
        let default_good = self
            .commits
            .last()
            .map(|c| c.short_hash.clone())
            .unwrap_or_else(|| "HEAD~5".to_string());
        self.modal = Some(Modal::Bisect {
            status: st,
            good_ref: default_good,
            last_output: None,
        });
    }

    fn do_bisect_op(&mut self, op: &'static str, good_ref: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = match op {
                "start" => git_ops::bisect_start(&repo, "HEAD", &good_ref),
                "good" | "bad" | "skip" => git_ops::bisect_mark(&repo, op),
                "reset" => git_ops::bisect_reset(&repo),
                _ => Err("Unknown bisect op".to_string()),
            };
            let st = git_ops::fetch_bisect_status(&repo);
            let _ = tx.send(WorkerEvent::BisectUpdated(st, Some(res)));
        });
    }

    fn do_export_commit_patch(&mut self, hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let out_dir = git_ops::default_export_dir();
        self.run_write_action(
            WriteAction::ExportArtifact,
            "Exporting .patch…",
            move || {
                let p = git_ops::export_commit_patch(&repo, &hash, &out_dir)?;
                git_ops::open_in_explorer(&p);
                Ok(format!("Exported patch: {}", p.display()))
            },
            false,
        );
    }

    fn do_export_commit_zip(&mut self, hash: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let out_dir = git_ops::default_export_dir();
        self.run_write_action(
            WriteAction::ExportArtifact,
            "Exporting .zip…",
            move || {
                let p = git_ops::export_commit_zip(&repo, &hash, &out_dir)?;
                git_ops::open_in_explorer(&p);
                Ok(format!("Exported zip: {}", p.display()))
            },
            false,
        );
    }

    fn open_code_search_modal(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.modal = Some(Modal::CodeSearch {
            query: self.code_search_input.read(cx).value().to_string(),
            hits: Vec::new(),
            loading: false,
            error: None,
        });
        if let Some(w) = window {
            let fh = self.code_search_input.read(cx).focus_handle.clone();
            fh.focus(w, cx);
        }
    }

    fn run_code_search(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let q = self.code_search_input.read(cx).value().trim().to_string();
        if q.is_empty() {
            return;
        }
        let ref_arg = if !self.code_search_ref.is_empty() {
            self.code_search_ref.clone()
        } else if self.code_search_at_head {
            "HEAD".to_string()
        } else {
            String::new()
        };
        self.modal = Some(Modal::CodeSearch {
            query: q.clone(),
            hits: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = git_ops::search_code_in_ref(&repo, &ref_arg, &q, 150);
            let _ = tx.send(WorkerEvent::CodeSearchLoaded(q, res));
        });
    }

    fn open_ssh_signing_modal(&mut self) {
        let status = git_ops::fetch_ssh_signing_status(self.repo_path.as_deref());
        self.modal = Some(Modal::SshSigning { status });
    }

    fn open_git_config_modal(&mut self) {
        let (entries, aliases) = if let Some(ref repo) = self.repo_path {
            (
                git_ops::list_local_git_config(repo),
                git_ops::list_git_aliases(repo),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        self.modal = Some(Modal::GitConfig { entries, aliases });
    }

    fn any_text_input_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        [
            &self.file_filter_input,
            &self.history_filter_input,
            &self.commit_summary_input,
            &self.commit_desc_input,
            &self.branch_filter_input,
            &self.palette_input,
            &self.diff_search_input,
            &self.code_search_input,
        ]
        .iter()
        .any(|inp| inp.read(cx).focus_handle.is_focused(window))
    }

    fn tooltip_ctx<'a>(&'a self, short_sha: &'a str, is_head_commit: bool) -> TooltipContext<'a> {
        let repo_name = self
            .repo_path
            .as_ref()
            .map(|rp| self.config.repo_display_name(rp))
            .unwrap_or_else(|| "Repository".to_string());
        // Leak-free: compute owned string only in build helper
        let _ = repo_name;
        TooltipContext {
            repo_name: self
                .repo_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("repository"),
            branch: if self.status.branch.is_empty() {
                "current branch"
            } else {
                self.status.branch.as_str()
            },
            remote: self
                .remotes
                .first()
                .map(|r| r.name.as_str())
                .unwrap_or("origin"),
            ahead: self.status.ahead,
            behind: self.status.behind,
            staged_count: self.status.staged.len(),
            conflict_count: self
                .status
                .unstaged
                .iter()
                .filter(|e| e.status == FileStatusKind::Conflict)
                .count(),
            dark_mode: self.palette.dark,
            is_head_commit,
            dirty_count: self.status.total_changes(),
            selected_count: self.selected_file_keys.len(),
            short_sha,
        }
    }

    fn effective_reduced_motion(&self) -> bool {
        crate::motion::effective_reduced_motion(self.config.reduced_motion)
    }

    /// Starts a single self-stopping 60fps tick loop strictly while at least one
    /// animation or busy indicator is active. Zero timers/redraws run when idle.
    fn schedule_motion_tick(&mut self, cx: &mut Context<Self>) {
        if self.motion.tick_running {
            return;
        }
        let now = Instant::now();
        let reduced = self.effective_reduced_motion();
        let is_busy_any = self.busy || self.ai_busy || self.history_loading;
        if !self.motion.any_active(now, is_busy_any, reduced) {
            return;
        }
        self.motion.tick_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        let red = app.effective_reduced_motion();
                        let busy_now = app.busy || app.ai_busy || app.history_loading;
                        let active = app.motion.any_active(Instant::now(), busy_now, red);
                        if !active || (!app.win_focused && !busy_now) {
                            app.motion.tick_running = false;
                            if app.win_focused {
                                cx.notify();
                            }
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_hover_tooltip(
        &mut self,
        id: TooltipId,
        sha: String,
        is_head: bool,
        hovering: bool,
        cx: &mut Context<Self>,
    ) {
        if hovering {
            if self.config.tooltip_mode == TooltipMode::Off {
                return;
            }
            let already = self
                .tooltip_active
                .as_ref()
                .is_some_and(|(cur, cs, _, _)| *cur == id && cs == &sha);
            if !already {
                let started = Instant::now();
                self.tooltip_active = Some((id, sha, started, is_head));
                if self.config.reduced_motion {
                    cx.notify();
                } else {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(520))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            if let Some((cur, _, t0, _)) = app.tooltip_active.as_ref() {
                                if *cur == id && *t0 == started {
                                    cx.notify();
                                }
                            }
                        });
                    })
                    .detach();
                }
            }
        } else if self
            .tooltip_active
            .as_ref()
            .is_some_and(|(cur, _, _, _)| *cur == id)
        {
            self.tooltip_active = None;
            cx.notify();
        }
    }

    fn render_smart_tooltip(&self) -> impl IntoElement {
        if self.config.tooltip_mode == TooltipMode::Off {
            return div().into_any_element();
        }
        let Some((id, ref sha, started, is_head)) = self.tooltip_active else {
            return div().into_any_element();
        };
        if !self.config.reduced_motion && started.elapsed() < Duration::from_millis(480) {
            return div().into_any_element();
        }
        let p = self.palette;
        let spec = tooltips::build_tooltip(id, &self.tooltip_ctx(sha, is_head));
        let mx: f32 = self.tooltip_pos.x.into();
        let my: f32 = self.tooltip_pos.y.into();
        let left = (mx + 12.0).clamp(8.0, 1460.0);
        let top = (my + 16.0).clamp(8.0, 860.0);
        let detailed = self.config.tooltip_mode == TooltipMode::Detailed;
        let reduced = self.effective_reduced_motion();
        let tip_t = if reduced {
            1.0
        } else {
            let ms = started.elapsed().as_secs_f32() * 1000.0 - 480.0;
            crate::motion::ease_out((ms / crate::motion::DURATION_FAST_MS as f32).clamp(0.0, 1.0))
        };

        div()
            .absolute()
            .left(px(left))
            .top(px(top + (1.0 - tip_t) * 4.0))
            .opacity(tip_t)
            .max_w(px(340.0))
            .p(px(10.0))
            .rounded(px(R_MD))
            .bg(rgb(p.bg_overlay))
            .border_1()
            .border_color(rgb(if spec.destructive { p.del_fg } else { p.border }))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(FONT_XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if spec.destructive {
                                p.del_fg
                            } else {
                                p.text_pri
                            }))
                            .child(spec.title),
                    )
                    .when_some(spec.shortcut, |d, sc| {
                        d.child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .bg(rgb(p.bg_elevated))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .font_family("Cascadia Mono")
                                .text_size(px(9.5))
                                .text_color(rgb(p.text_muted))
                                .child(sc),
                        )
                    }),
            )
            .when(detailed, |d| {
                d.when_some(spec.detail, |d2, dt| {
                    d2.child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(p.text_sec))
                            .child(dt),
                    )
                })
            })
            .when_some(spec.undo_note, |d, un| {
                d.child(
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(R_SM))
                        .bg(rgb(p.del_bg))
                        .text_size(px(10.0))
                        .text_color(rgb(p.del_fg))
                        .child(un),
                )
            })
            .when(detailed, |d| {
                d.when_some(spec.learn_more, |d2, lm| {
                    d2.child(
                        div()
                            .text_size(px(10.0))
                            .text_color(rgb(p.accent))
                            .child(format!("Learn more: {lm}")),
                    )
                })
            })
            .into_any_element()
    }

    fn sel_file_key(entry: &FileEntry) -> String {
        format!("{}:{}", if entry.staged { "S" } else { "U" }, entry.path)
    }

    fn selected_file_entries(&self) -> Vec<FileEntry> {
        if self.selected_file_keys.is_empty() {
            return Vec::new();
        }
        self.all_rows
            .iter()
            .filter(|e| self.selected_file_keys.contains(&Self::sel_file_key(e)))
            .cloned()
            .collect()
    }

    fn select_all_visible_files(&mut self) {
        self.selected_file_keys.clear();
        for item in &self.display_file_items {
            if let FileListItem::Row(e) = item {
                self.selected_file_keys.insert(Self::sel_file_key(e));
            }
        }
    }

    fn toggle_select_group(&mut self, staged: bool) {
        let keys: Vec<String> = self
            .all_rows
            .iter()
            .filter(|e| e.staged == staged && e.status != FileStatusKind::Conflict)
            .map(Self::sel_file_key)
            .collect();
        if keys.is_empty() {
            return;
        }
        let all_selected = keys.iter().all(|k| self.selected_file_keys.contains(k));
        if all_selected {
            for k in &keys {
                self.selected_file_keys.remove(k);
            }
        } else {
            for k in keys {
                self.selected_file_keys.insert(k);
            }
        }
    }

    fn toggle_select_folder(&mut self, staged: bool, folder: &str) {
        let keys: Vec<String> = self
            .all_rows
            .iter()
            .filter(|e| e.staged == staged && split_display_path(&e.path).0 == folder)
            .map(Self::sel_file_key)
            .collect();
        if keys.is_empty() {
            return;
        }
        let all_selected = keys.iter().all(|k| self.selected_file_keys.contains(k));
        if all_selected {
            for k in &keys {
                self.selected_file_keys.remove(k);
            }
        } else {
            for k in keys {
                self.selected_file_keys.insert(k);
            }
        }
    }

    fn handle_file_row_click(
        &mut self,
        ix: usize,
        entry: FileEntry,
        ctrl: bool,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        let key = Self::sel_file_key(&entry);
        if shift {
            if let Some(anchor) = self.file_select_anchor {
                let (lo, hi) = if anchor <= ix {
                    (anchor, ix)
                } else {
                    (ix, anchor)
                };
                if !ctrl {
                    self.selected_file_keys.clear();
                }
                for item in self.display_file_items.iter().skip(lo).take(hi - lo + 1) {
                    if let FileListItem::Row(e) = item {
                        self.selected_file_keys.insert(Self::sel_file_key(e));
                    }
                }
                return;
            }
        }
        if ctrl {
            if !self.selected_file_keys.remove(&key) {
                self.selected_file_keys.insert(key);
            }
            self.file_select_anchor = Some(ix);
            return;
        }
        self.selected_file_keys.clear();
        self.file_select_anchor = Some(ix);
        self.select_file(entry, cx);
    }

    fn do_bulk_stage(&mut self, stage: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let total_in_group = self
            .all_rows
            .iter()
            .filter(|e| e.staged != stage && e.status != FileStatusKind::Conflict)
            .count();
        let paths: Vec<String> = self
            .selected_file_entries()
            .into_iter()
            .filter(|e| e.staged != stage)
            .map(|e| e.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        let n = paths.len();
        // Fast path: O(N) git add -A / reset HEAD when all files in the group are selected
        // (avoids Git's superlinear explicit-pathspec matcher on 50,000+ file repos).
        let use_all_fast_path = total_in_group > 0 && n == total_in_group;
        self.selected_file_keys.clear();
        self.run_write_action(
            if stage {
                WriteAction::StageBulk
            } else {
                WriteAction::UnstageBulk
            },
            if stage {
                "Staging selected files…"
            } else {
                "Unstaging selected files…"
            },
            move || {
                if stage {
                    if use_all_fast_path {
                        git_ops::stage_all(&repo)?;
                    } else {
                        git_ops::stage_files_bulk(&repo, &paths)?;
                    }
                    Ok(format!("Staged {n} file(s)"))
                } else {
                    if use_all_fast_path {
                        git_ops::unstage_all(&repo)?;
                    } else {
                        git_ops::unstage_files_bulk(&repo, &paths)?;
                    }
                    Ok(format!("Unstaged {n} file(s)"))
                }
            },
            false,
        );
    }

    fn do_bulk_discard_confirmed(&mut self, entries: Vec<FileEntry>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        if entries.is_empty() {
            return;
        }
        let n = entries.len();
        self.selected_file_keys.clear();
        let tx = self.tx.clone();
        self.busy = true;
        self.busy_label = format!("Discarding {n} file(s)…");
        std::thread::spawn(move || {
            for e in entries.iter().take(20) {
                if let Some(bak) = oxide_core::service::save_discard_backup(&repo, &e.path) {
                    if entries.len() == 1 {
                        let _ = tx.send(WorkerEvent::DiscardBackupReady {
                            repo: repo.clone(),
                            rel_path: e.path.clone(),
                            backup: bak,
                        });
                    }
                }
            }
            match git_ops::discard_files_bulk(&repo, &entries) {
                Ok(()) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: format!("Discarded {n} file(s) (recoverable snapshot saved)"),
                        refresh: invalidation_for(WriteAction::DiscardFile),
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn do_bulk_stash(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let paths: Vec<String> = self
            .selected_file_entries()
            .into_iter()
            .map(|e| e.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        let n = paths.len();
        self.selected_file_keys.clear();
        self.run_write_action(
            WriteAction::StashBulk,
            "Stashing selected files…",
            move || {
                git_ops::stash_files_bulk(&repo, &paths, &format!("Selected {n} file(s)"))?;
                Ok(format!("Stashed {n} file(s)"))
            },
            false,
        );
    }

    fn do_copy_selected_paths(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<String> = self
            .selected_file_entries()
            .into_iter()
            .map(|e| e.path)
            .collect();
        if paths.is_empty() {
            return;
        }
        let n = paths.len();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(paths.join("\n")));
        self.set_toast(format!("Copied {n} path(s)"), false);
    }

    fn open_releases_modal(&mut self) {
        let Some(gh) = self.github_remote.clone() else {
            self.modal = Some(Modal::Releases {
                items: Vec::new(),
                loading: false,
                error: Some("No GitHub remote configured for this repository.".to_string()),
            });
            return;
        };
        let (_, tok) = self.active_auth();
        self.modal = Some(Modal::Releases {
            items: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_releases(&gh, tok.as_deref());
            let _ = tx.send(WorkerEvent::ReleasesLoaded(res));
        });
    }

    fn open_security_alerts_modal(&mut self) {
        let Some(gh) = self.github_remote.clone() else {
            self.modal = Some(Modal::SecurityAlerts {
                items: Vec::new(),
                loading: false,
                error: Some("No GitHub remote configured for this repository.".to_string()),
            });
            return;
        };
        let (_, tok) = self.active_auth();
        self.modal = Some(Modal::SecurityAlerts {
            items: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_dependabot_alerts(&gh, tok.as_deref());
            let _ = tx.send(WorkerEvent::SecurityAlertsLoaded(res));
        });
    }

    fn open_issues_modal(&mut self) {
        let Some(gh) = self.github_remote.clone() else {
            self.modal = Some(Modal::Issues {
                items: Vec::new(),
                loading: false,
                error: Some("No GitHub remote configured for this repository.".to_string()),
            });
            return;
        };
        let (_, tok) = self.active_auth();
        self.modal = Some(Modal::Issues {
            items: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_issues(&gh, tok.as_deref());
            let _ = tx.send(WorkerEvent::IssuesLoaded(res));
        });
    }

    fn do_intent_to_add(&mut self, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let lbl = format!("Marked {path} intent-to-add (git add -N)");
        self.run_write_action(
            WriteAction::IntentToAdd,
            "Marking intent-to-add…",
            move || {
                git_ops::stage_intent_to_add(&repo, &path)?;
                Ok(lbl)
            },
            false,
        );
    }

    fn do_set_pr_draft(&mut self, node_id: String, to_draft: bool) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, tok) = self.active_auth();
        let Some(token) = tok else {
            self.show_error("Sign in to GitHub first to toggle PR draft state.".to_string());
            return;
        };
        let msg = if to_draft {
            "Converted PR to draft"
        } else {
            "Marked PR ready for review"
        };
        let rollback = self.selected_pr.and_then(|pr_num| {
            self.prs.iter().find(|p| p.number == pr_num).map(|p| {
                OptimisticPrRollback::RestorePrDraft {
                    pr_number: pr_num,
                    prev_draft: p.draft,
                }
            })
        });
        if let Some(pr_num) = self.selected_pr {
            if let Some(p) = self.prs.iter_mut().find(|p| p.number == pr_num) {
                p.draft = to_draft;
            }
        }
        self.run_write_action_optimistic(
            WriteAction::SetPrDraft,
            if to_draft {
                "Converting to draft…"
            } else {
                "Marking ready…"
            },
            rollback,
            move || {
                github::set_pr_draft(&gh, &token, &node_id, to_draft)?;
                Ok(msg.to_string())
            },
            false,
        );
    }

    fn do_rerun_failed_actions(&mut self, run_id: u64) {
        let Some(gh) = self.github_remote.clone() else {
            return;
        };
        let (_, tok) = self.active_auth();
        let Some(token) = tok else {
            self.show_error("Sign in to GitHub first to re-run failed Actions jobs.".to_string());
            return;
        };
        self.run_write_action(
            WriteAction::RerunFailedActions,
            "Re-running failed jobs…",
            move || {
                github::rerun_failed_actions_jobs(&gh, &token, run_id)?;
                Ok("Triggered re-run of failed jobs".to_string())
            },
            false,
        );
    }

    fn do_toggle_amend(&mut self, cx: &mut Context<Self>) {
        self.amend_mode = !self.amend_mode;
        if self.amend_mode && self.commit_summary_input.read(cx).value().trim().is_empty() {
            if let Some(repo) = self.repo_path.clone() {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(WorkerEvent::HeadMessageLoaded(
                        git_ops::fetch_head_commit_message(&repo),
                    ));
                });
            }
        }
        cx.notify();
    }

    fn do_undo_last_commit(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.busy = true;
        self.busy_label = "Undoing commit…".to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkerEvent::CommitUndone(git_ops::undo_last_commit_record(
                &repo,
            )));
        });
    }

    fn do_redo_last_commit(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let Some(undone) = self.redo_commit_stack.pop() else {
            return;
        };
        let lbl = format!("Restored commit: {}", undone.summary);
        self.run_write_action(
            WriteAction::RedoCommit,
            "Redoing commit…",
            move || git_ops::redo_undone_commit(&repo, &undone).map(|_| lbl),
            true,
        );
    }

    fn do_stage_hunk(&mut self, patch: String, reverse: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let lbl = if reverse {
            "Unstaged hunk"
        } else {
            "Staged hunk"
        };
        self.run_write_action(
            if reverse {
                WriteAction::UnstageHunk
            } else {
                WriteAction::StageHunk
            },
            if reverse {
                "Unstaging hunk…"
            } else {
                "Staging hunk…"
            },
            move || git_ops::stage_hunk_patch(&repo, &patch, reverse).map(|_| lbl.to_string()),
            false,
        );
    }

    fn do_discard_hunk(&mut self, patch: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.run_write_action(
            WriteAction::DiscardHunk,
            "Discarding hunk…",
            move || {
                git_ops::discard_hunk_patch(&repo, &patch).map(|_| "Discarded hunk".to_string())
            },
            false,
        );
    }

    fn request_checkout_branch(&mut self, branch: String, is_remote: bool) {
        self.popover = ActivePopover::None;
        if self.status.total_changes() > 0 && !is_remote {
            self.modal = Some(Modal::ConfirmSwitchDirty {
                target_branch: branch,
            });
            return;
        }
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        if is_remote {
            self.run_write_action(
                WriteAction::CheckoutBranch,
                "Switching branch…",
                move || {
                    git_ops::checkout_remote_branch(&repo, &branch)
                        .map(|l| format!("Switched to '{l}'"))
                },
                false,
            );
        } else {
            self.config.record_branch(&repo, &branch);
            self.run_write_action(
                WriteAction::CheckoutBranch,
                "Switching branch…",
                move || {
                    git_ops::checkout_branch(&repo, &branch)
                        .map(|_| format!("Switched to '{branch}'"))
                },
                false,
            );
        }
    }

    fn do_create_branch(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let name = self.new_branch_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        self.modal = None;
        self.new_branch_input.update(cx, |i, cx| i.clear(cx));
        self.run_write_action(
            WriteAction::CreateBranch,
            "Creating branch…",
            move || {
                git_ops::create_branch(&repo, &name)
                    .map(|_| format!("Created & switched to '{name}'"))
            },
            false,
        );
    }

    fn open_rename_branch_modal(&mut self, cx: &mut Context<Self>) {
        let cur = self.status.branch.clone();
        if cur.is_empty() || cur == "HEAD" {
            self.show_error("Cannot rename a detached HEAD.".to_string());
            return;
        }
        self.rename_branch_input
            .update(cx, |i, cx| i.set_value(cur.clone(), cx));
        self.modal = Some(Modal::RenameBranch { current: cur });
        cx.notify();
    }

    fn do_rename_branch(&mut self, old_name: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let new_name = self.rename_branch_input.read(cx).value().trim().to_string();
        if new_name.is_empty() || new_name == old_name {
            self.modal = None;
            cx.notify();
            return;
        }
        self.modal = None;
        self.run_write_action(
            WriteAction::RenameBranch,
            "Renaming branch…",
            move || {
                git_ops::rename_branch(&repo, &old_name, &new_name)
                    .map(|_| format!("Renamed '{old_name}' → '{new_name}'"))
            },
            false,
        );
    }

    fn do_merge_branch(&mut self, target: String, no_ff: bool, squash: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        let lbl = if squash {
            format!("Squash-merged '{target}'")
        } else if no_ff {
            format!("Merged '{target}' (--no-ff)")
        } else {
            format!("Merged '{target}'")
        };
        self.run_write_action(
            WriteAction::MergeBranch,
            "Merging branch…",
            move || git_ops::merge_branch(&repo, &target, no_ff, squash).map(|_| lbl),
            false,
        );
    }

    fn do_rebase_branch(&mut self, target: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        self.modal = None;
        self.run_write_action(
            WriteAction::RebaseBranch,
            "Rebasing branch…",
            move || {
                git_ops::rebase_onto(&repo, &target).map(|_| format!("Rebased onto '{target}'"))
            },
            false,
        );
    }

    fn do_stash_single_file(&mut self, path: String) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let msg = format!("Stash {path}");
        self.run_write_action(
            WriteAction::StashSingleFile,
            "Stashing file…",
            move || {
                git_ops::stash_single_file(&repo, &path, &msg).map(|_| format!("Stashed {path}"))
            },
            false,
        );
    }

    fn do_pull_rebase(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        self.run_write_action(
            WriteAction::Pull,
            "Pulling (--rebase)…",
            move || {
                git_ops::pull(&repo, true, h.as_deref(), tok.as_deref(), false)
                    .map(|_| "Pull (rebase) complete".to_string())
            },
            false,
        );
    }

    fn do_push_tags_all(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        self.run_write_action(
            WriteAction::PushAllTags,
            "Pushing tags…",
            move || {
                git_ops::push_tags(&repo, h.as_deref(), tok.as_deref(), false)
                    .map(|_| "Pushed all tags".to_string())
            },
            false,
        );
    }

    fn apply_commit_template(&mut self, prefix: &str, cx: &mut Context<Self>) {
        self.commit_summary_input
            .update(cx, |i, cx| i.set_value(prefix.to_string(), cx));
        self.show_templates_strip = false;
        cx.notify();
    }

    fn append_coauthor(&mut self, name: &str, email: &str, cx: &mut Context<Self>) {
        let line = format!("Co-authored-by: {name} <{email}>");
        let cur = self.commit_desc_input.read(cx).value().to_string();
        if !cur.contains(&line) {
            let next = if cur.trim().is_empty() {
                line
            } else {
                format!("{}\n\n{line}", cur.trim_end())
            };
            self.commit_desc_input
                .update(cx, |i, cx| i.set_value(next, cx));
        }
        self.show_coauthors_strip = false;
        cx.notify();
    }

    fn add_saved_coauthor(&mut self, cx: &mut Context<Self>) {
        let name = self.coauthor_name_input.read(cx).value().trim().to_string();
        let email = self
            .coauthor_email_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if name.is_empty() || email.is_empty() {
            return;
        }
        if !self
            .config
            .saved_coauthors
            .iter()
            .any(|c| c.email.eq_ignore_ascii_case(&email))
        {
            self.config.saved_coauthors.push(CoAuthor {
                name: name.clone(),
                email: email.clone(),
            });
            self.config.save();
        }
        self.coauthor_name_input.update(cx, |i, cx| i.clear(cx));
        self.coauthor_email_input.update(cx, |i, cx| i.clear(cx));
        self.append_coauthor(&name, &email, cx);
    }

    fn fix_summary_typo(&mut self, bad: &'static str, good: &'static str, cx: &mut Context<Self>) {
        let cur = self.commit_summary_input.read(cx).value().to_string();
        let fixed = cur.replace(bad, good);
        let fixed = if fixed == cur {
            let cap_bad = format!(
                "{}{}",
                bad.chars().next().unwrap_or_default().to_ascii_uppercase(),
                &bad[1..]
            );
            let cap_good = format!(
                "{}{}",
                good.chars().next().unwrap_or_default().to_ascii_uppercase(),
                &good[1..]
            );
            cur.replace(&cap_bad, &cap_good)
        } else {
            fixed
        };
        self.commit_summary_input
            .update(cx, |i, cx| i.set_value(fixed, cx));
        cx.notify();
    }

    fn do_fetch(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        let remote_name = self
            .remotes
            .first()
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "origin".to_string());
        let branch_name = self.status.branch.clone();
        let prev_behind = self.status.behind;
        self.run_write_action(
            WriteAction::Fetch,
            "Fetching…",
            move || {
                git_ops::fetch_remote(&repo, h.as_deref(), tok.as_deref(), false)?;
                let new_behind = git_ops::fetch_snapshot(&repo)
                    .map(|s| s.status.behind)
                    .unwrap_or(prev_behind);
                let delta = new_behind.saturating_sub(prev_behind);
                let target = if branch_name.is_empty() {
                    remote_name
                } else {
                    format!("{remote_name}/{branch_name}")
                };
                if delta > 0 {
                    let word = if delta == 1 { "commit" } else { "commits" };
                    Ok(format!("Fetched {delta} new {word} on {target}"))
                } else if new_behind > 0 {
                    let word = if new_behind == 1 { "commit" } else { "commits" };
                    Ok(format!(
                        "Fetched {target} ({new_behind} {word} ready to pull)"
                    ))
                } else {
                    Ok(format!("Already up to date on {target}"))
                }
            },
            false,
        );
    }

    fn do_pull(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        self.run_write_action(
            WriteAction::Pull,
            "Pulling…",
            move || {
                git_ops::pull(&repo, false, h.as_deref(), tok.as_deref(), false)
                    .map(|_| "Pull complete".to_string())
            },
            false,
        );
    }

    fn do_push(&mut self, force: bool) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let (h, tok) = self.active_auth();
        self.run_write_action(
            WriteAction::Push,
            if force {
                "Force pushing…"
            } else {
                "Pushing…"
            },
            move || {
                git_ops::push(&repo, force, h.as_deref(), tok.as_deref(), false).map(|_| {
                    if force {
                        "Force push complete".to_string()
                    } else {
                        "Push complete".to_string()
                    }
                })
            },
            false,
        );
    }

    fn do_publish(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let branch = self.status.branch.clone();
        let (h, tok) = self.active_auth();
        self.run_write_action(
            WriteAction::PublishBranch,
            "Publishing…",
            move || {
                git_ops::publish_branch(&repo, &branch, h.as_deref(), tok.as_deref(), false)
                    .map(|_| format!("Published '{branch}'"))
            },
            false,
        );
    }

    fn do_clone(&mut self, cx: &mut Context<Self>) {
        let url = self.clone_url_input.read(cx).value().trim().to_string();
        let parent = self.clone_parent_input.read(cx).value().trim().to_string();
        let folder = self.clone_folder_input.read(cx).value().trim().to_string();
        if url.is_empty() || parent.is_empty() {
            self.show_error("Provide both Repository URL and Parent folder.".to_string());
            return;
        }
        let host = github::parse_github_remote(&url).map(|r| r.host);
        let tok = host
            .as_deref()
            .and_then(|h| self.config.account_for_host(h))
            .and_then(accounts::get_token_for_account);
        let depth = self.clone_shallow.then_some(1u32);
        let partial = self.clone_partial;
        let sparse = self.clone_sparse;
        self.modal = None;
        self.busy = true;
        self.busy_label = if depth.is_some() {
            "Shallow cloning…".to_string()
        } else if sparse {
            "Sparse cloning…".to_string()
        } else if partial {
            "Partial cloning…".to_string()
        } else {
            "Cloning…".to_string()
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            match git_ops::clone_repo_opts_full(
                &url,
                std::path::Path::new(&parent),
                &folder,
                depth,
                partial,
                sparse,
                host.as_deref(),
                tok.as_deref(),
            ) {
                Ok(dest) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: format!("Cloned into {}", dest.display()),
                        refresh: RefreshScope::NONE,
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: Some(dest),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn do_init_repo(&mut self, cx: &mut Context<Self>) {
        let dir = self.new_repo_dir_input.read(cx).value().trim().to_string();
        if dir.is_empty() {
            self.show_error("Choose a directory path.".to_string());
            return;
        }
        let gi = self.new_repo_gitignore;
        let readme = self.new_repo_readme;
        self.modal = None;
        self.busy = true;
        self.busy_label = "Initializing…".to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            match git_ops::init_repo_with_options(std::path::Path::new(&dir), gi, readme) {
                Ok(p) => {
                    let _ = tx.send(WorkerEvent::ActionDone {
                        message: format!("Initialized {}", p.display()),
                        refresh: RefreshScope::NONE,
                        optimistic_id: None,
                        clear_commit: false,
                        open_path: Some(p),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e));
                }
            }
        });
    }

    fn refresh_detected_identity(&self) {
        let repo = self.repo_path.clone();
        let extra = self.github_remote.as_ref().map(|r| r.host.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let det = accounts::detect_system_identities(repo.as_deref(), extra.as_deref());
            let _ = tx.send(WorkerEvent::DetectedId(det));
        });
    }

    fn do_gcm_browser_login(&mut self, host: String, bind_repo: bool, retry_fetch: bool) {
        self.busy = true;
        self.busy_label = format!("Signing in to {host}…");
        let tx = self.tx.clone();
        let clean = github::normalize_host(&host);
        let h = if clean.is_empty() {
            "github.com".to_string()
        } else {
            clean
        };
        std::thread::spawn(move || {
            let before = accounts::list_gcm_accounts(&h);
            let result = accounts::gcm_browser_login(&h);
            let _ = tx.send(WorkerEvent::GcmLoginDone {
                host: h,
                before,
                result,
                bind_repo,
                retry_fetch,
            });
        });
    }

    fn bind_gcm_account(&mut self, host: String, login: String, bind_repo: bool) {
        let norm = github::normalize_host(&host);
        let id = format!("gcm-{norm}-{login}");
        let acc = GitAccount {
            id: id.clone(),
            label: format!("GitHub ({login})"),
            host: norm,
            git_name: if !self.detected.global_name.is_empty() {
                self.detected.global_name.clone()
            } else {
                login.clone()
            },
            git_email: self.detected.global_email.clone(),
            github_login: Some(login),
            has_token: true,
            is_gh_cli: false,
            is_gcm: true,
        };
        if let Some(pos) = self.config.accounts.iter().position(|a| a.id == id) {
            self.config.accounts[pos] = acc;
        } else {
            self.config.accounts.push(acc);
        }
        self.config.active_account_id = Some(id.clone());
        if bind_repo {
            if let Some(ref repo) = self.repo_path {
                self.config.bind_account_to_repo(repo, &id);
            }
        }
        self.config.save();
    }

    fn do_save_pat_account(&mut self, bind_repo: bool, cx: &mut Context<Self>) {
        let label = self.acc_label_input.read(cx).value().trim().to_string();
        let host = self.acc_host_input.read(cx).value().trim().to_string();
        let name = self.acc_name_input.read(cx).value().trim().to_string();
        let email = self.acc_email_input.read(cx).value().trim().to_string();
        let tok = self.acc_token_input.read(cx).value().trim().to_string();
        if label.is_empty() || name.is_empty() {
            self.show_error("Label and Git name are required.".to_string());
            return;
        }
        let id = format!("pat-{}", Self::now_epoch());
        if !tok.is_empty() {
            if let Err(e) = accounts::store_token(&id, &tok) {
                self.show_error(e);
                return;
            }
        }
        let acc = GitAccount {
            id: id.clone(),
            label: label.clone(),
            host: if host.is_empty() {
                "github.com".to_string()
            } else {
                host
            },
            git_name: name,
            git_email: email,
            github_login: None,
            has_token: !tok.is_empty(),
            is_gh_cli: false,
            is_gcm: false,
        };
        self.config.accounts.push(acc);
        self.config.active_account_id = Some(id.clone());
        if bind_repo {
            if let Some(ref repo) = self.repo_path {
                self.config.bind_account_to_repo(repo, &id);
            }
        }
        self.config.save();
        self.acc_label_input.update(cx, |i, cx| i.clear(cx));
        self.acc_token_input.update(cx, |i, cx| i.clear(cx));
        self.set_toast(format!("Saved account '{label}'"), false);
        self.apply_refresh(invalidation_for(WriteAction::SaveAccount), true);
        cx.notify();
    }

    fn do_remove_account(&mut self, id: &str) {
        accounts::delete_token(id);
        self.config.accounts.retain(|a| a.id != id);
        self.config.repo_accounts.retain(|_, v| v != id);
        if self.config.active_account_id.as_deref() == Some(id) {
            self.config.active_account_id = self.config.accounts.first().map(|a| a.id.clone());
        }
        self.config.save();
        self.apply_refresh(invalidation_for(WriteAction::RemoveAccount), true);
        self.set_toast("Removed account", false);
    }

    fn do_load_github_repos(&mut self) {
        let Some(acc) = self.config.active_account().cloned() else {
            self.show_error("Sign in with an account first.".to_string());
            return;
        };
        let Some(tok) = accounts::get_token_for_account(&acc) else {
            self.show_error("No token found for active account.".to_string());
            return;
        };
        self.loading_repos = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = github::list_repos(&acc, &tok);
            let _ = tx.send(WorkerEvent::GitHubRepos(res));
        });
    }

    fn jump_diff_change(&mut self, backwards: bool) {
        if self.diff_rows.is_empty() {
            return;
        }
        let change_idxs: Vec<usize> = self
            .diff_rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| match r {
                DiffDisplayRow::HunkHeader { .. } => Some(i),
                _ => None,
            })
            .collect();
        if change_idxs.is_empty() {
            return;
        }
        if backwards {
            self.diff_search_idx = self
                .diff_search_idx
                .checked_sub(1)
                .unwrap_or(change_idxs.len() - 1);
        } else {
            self.diff_search_idx = (self.diff_search_idx + 1) % change_idxs.len();
        }
        let target = change_idxs[self.diff_search_idx];
        self.diff_scroll.scroll_to_item(target, ScrollStrategy::Top);
    }

    fn diff_search_matches(&self, q: &str) -> Vec<usize> {
        let ql = q.trim().to_ascii_lowercase();
        if ql.is_empty() {
            return Vec::new();
        }
        self.diff_rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| match r {
                DiffDisplayRow::Unified { line, .. }
                    if line.text.to_ascii_lowercase().contains(&ql) =>
                {
                    Some(i)
                }
                DiffDisplayRow::Split { left, right } => {
                    let hit_l = left
                        .as_ref()
                        .is_some_and(|(l, _)| l.text.to_ascii_lowercase().contains(&ql));
                    let hit_r = right
                        .as_ref()
                        .is_some_and(|(l, _)| l.text.to_ascii_lowercase().contains(&ql));
                    (hit_l || hit_r).then_some(i)
                }
                _ => None,
            })
            .collect()
    }

    fn jump_diff_search(&mut self, q: &str, backwards: bool) {
        let hits = self.diff_search_matches(q);
        if hits.is_empty() {
            return;
        }
        if backwards {
            self.diff_search_idx = self
                .diff_search_idx
                .checked_sub(1)
                .unwrap_or(hits.len() - 1);
        } else {
            self.diff_search_idx = (self.diff_search_idx + 1) % hits.len();
        }
        self.diff_scroll
            .scroll_to_item(hits[self.diff_search_idx], ScrollStrategy::Center);
    }

    fn do_quick_stash(&mut self) {
        let Some(repo) = self.repo_path.clone() else {
            return;
        };
        let msg = format!("WIP on {}", self.status.branch);
        self.run_write_action(
            WriteAction::StashPush,
            "Stashing changes…",
            move || {
                git_ops::stash_push_opts(&repo, &msg, true, false, false)
                    .map(|_| "Stashed working changes".to_string())
            },
            false,
        );
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = if self.config.resolve_dark_mode() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        self.set_theme_mode(next, cx);
    }

    fn set_accent_color(&mut self, accent: AccentColor, cx: &mut Context<Self>) {
        self.config.accent_color = accent;
        self.config.save();
        self.apply_palette(cx);
    }

    fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.config.theme_mode = mode;
        self.config.dark_mode = self.config.resolve_dark_mode();
        self.config.save();
        self.apply_palette(cx);
    }

    fn set_repo_accent_color(&mut self, accent: Option<AccentColor>, cx: &mut Context<Self>) {
        if let Some(ref repo) = self.repo_path {
            self.config.set_repo_accent(repo, accent);
            self.apply_palette(cx);
        }
    }

    fn apply_palette(&mut self, cx: &mut Context<Self>) {
        let eff_accent = self
            .config
            .effective_accent_for_repo(self.repo_path.as_deref());
        let p = Palette::from_config_accent(
            self.config.resolve_dark_mode(),
            self.config.high_contrast,
            eff_accent,
        );
        self.palette = p;
        for inp in [
            &self.file_filter_input,
            &self.branch_filter_input,
            &self.history_filter_input,
            &self.commit_file_filter_input,
            &self.tag_name_input,
            &self.branch_at_input,
            &self.stash_message_input,
            &self.stash_rename_input,
            &self.stash_branch_input,
            &self.tags_filter_input,
            &self.new_tag_head_input,
            &self.new_tag_msg_input,
            &self.alias_name_input,
            &self.alias_cmd_input,
            &self.wt_path_input,
            &self.wt_branch_input,
            &self.conflict_result_input,
            &self.palette_input,
            &self.commit_summary_input,
            &self.commit_desc_input,
            &self.clone_url_input,
            &self.clone_parent_input,
            &self.clone_folder_input,
            &self.new_repo_dir_input,
            &self.new_branch_input,
            &self.settings_search_input,
            &self.settings_protected_input,
            &self.settings_template_input,
            &self.settings_editor_input,
            &self.settings_terminal_input,
            &self.settings_proxy_input,
            &self.settings_ca_input,
            &self.settings_ai_base_url_input,
            &self.settings_ai_fast_model_input,
            &self.settings_ai_smart_model_input,
            &self.settings_ai_key_input,
            &self.settings_ai_style_input,
            &self.ai_ask_input,
            &self.remote_name_input,
            &self.remote_url_input,
            &self.acc_host_input,
            &self.acc_label_input,
            &self.acc_name_input,
            &self.acc_email_input,
            &self.acc_token_input,
            &self.pr_review_input,
            &self.pr_files_filter_input,
            &self.pr_inline_draft_input,
            &self.pr_merge_title_input,
            &self.pr_merge_body_input,
            &self.pr_create_title_input,
            &self.pr_create_body_input,
            &self.pr_create_base_input,
            &self.pr_create_base_search_input,
            &self.pr_filter_input,
            &self.pr_comment_input,
            &self.pr_edit_title_input,
            &self.pr_edit_body_input,
            &self.diff_search_input,
            &self.code_search_input,
            &self.cp_src_filter_input,
            &self.cp_tgt_filter_input,
            &self.settings_editor_input,
            &self.settings_terminal_input,
            &self.settings_template_input,
            &self.settings_proxy_input,
            &self.settings_ca_input,
            &self.device_client_id_input,
            &self.remote_name_input,
            &self.remote_url_input,
            &self.repo_id_name_input,
            &self.repo_id_email_input,
            &self.rename_branch_input,
            &self.coauthor_name_input,
            &self.coauthor_email_input,
            &self.squash_msg_input,
            &self.workspace_name_input,
            &self.sub_url_input,
            &self.sub_path_input,
        ] {
            inp.update(cx, |i, cx| {
                i.set_palette(p);
                cx.notify();
            });
        }
        cx.notify();
    }

    fn pick_folder_for(&mut self, target: &'static str, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select folder".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update(cx, |app, cx| {
                        let s = dir.to_string_lossy().into_owned();
                        match target {
                            "open" => app.open_repo(dir, cx),
                            "clone_parent" => app
                                .clone_parent_input
                                .update(cx, |i, cx| i.set_value(s, cx)),
                            "new_repo" => app
                                .new_repo_dir_input
                                .update(cx, |i, cx| i.set_value(s, cx)),
                            "worktree" => app.wt_path_input.update(cx, |i, cx| i.set_value(s, cx)),
                            "scan_ws" => app.create_workspace_from_scan(dir, cx),
                            _ => {}
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn build_palette_items(
        &self,
        cx: &Context<Self>,
    ) -> Vec<(String, &'static str, PaletteAction)> {
        let raw = self.palette_input.read(cx).value().trim().to_string();
        let mut items: Vec<(String, &'static str, PaletteAction)> = Vec::new();

        // Prefix: @ branches
        if let Some(rest) = raw.strip_prefix('@') {
            let q = rest.trim().to_ascii_lowercase();
            for b in &self.branches {
                if q.is_empty() || b.name.to_ascii_lowercase().contains(&q) {
                    let tag = if b.is_current {
                        "Current"
                    } else if b.is_remote {
                        "Remote"
                    } else {
                        "Branch"
                    };
                    items.push((b.name.clone(), tag, PaletteAction::Checkout(b.name.clone())));
                }
            }
            return items;
        }

        // Prefix: # commits & PRs
        if let Some(rest) = raw.strip_prefix('#') {
            let q = rest.trim().to_ascii_lowercase();
            for pr in self.prs.iter().take(20) {
                let lbl = format!("PR #{}: {}", pr.number, pr.title);
                if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                    items.push((lbl, "PR", PaletteAction::SelectPrNumber(pr.number)));
                }
            }
            for c in self.commits.iter().take(60) {
                let lbl = format!("{}  {}", c.short_hash, c.subject);
                if q.is_empty()
                    || c.short_hash.to_ascii_lowercase().contains(&q)
                    || c.subject.to_ascii_lowercase().contains(&q)
                    || c.author.to_ascii_lowercase().contains(&q)
                {
                    items.push((
                        lbl,
                        "Commit",
                        PaletteAction::JumpToCommitHash(c.hash.clone()),
                    ));
                    if items.len() >= 18 {
                        break;
                    }
                }
            }
            return items;
        }

        // Prefix: / files (changed files)
        if let Some(rest) = raw.strip_prefix('/') {
            let q = rest.trim().to_ascii_lowercase();
            for e in self.status.staged.iter().chain(self.status.unstaged.iter()) {
                if q.is_empty() || e.path.to_ascii_lowercase().contains(&q) {
                    let tag = if e.staged { "Staged" } else { "Changed" };
                    items.push((
                        e.path.clone(),
                        tag,
                        PaletteAction::OpenFilePath(e.path.clone()),
                    ));
                    if items.len() >= 20 {
                        break;
                    }
                }
            }
            return items;
        }

        // Default or > prefix: actions & searchable Settings
        let q = raw
            .strip_prefix('>')
            .unwrap_or(&raw)
            .trim()
            .to_ascii_lowercase();
        let builtins = [
            (
                "View: Changes",
                "Ctrl+1",
                PaletteAction::SwitchTab(ActiveTab::Changes),
            ),
            (
                "View: History",
                "Ctrl+2",
                PaletteAction::SwitchTab(ActiveTab::History),
            ),
            (
                "View: Branches",
                "Ctrl+3",
                PaletteAction::OpenBranchesSubTab(BranchesSubTab::Branches),
            ),
            (
                "View: Stashes",
                "Branches",
                PaletteAction::OpenBranchesSubTab(BranchesSubTab::Stashes),
            ),
            (
                "View: Pull Requests",
                "Ctrl+4",
                PaletteAction::SwitchTab(ActiveTab::Prs),
            ),
            ("Git: Fetch", "Sync", PaletteAction::Fetch),
            ("Git: Pull", "Sync", PaletteAction::Pull),
            ("Git: Pull with Rebase", "Sync", PaletteAction::PullRebase),
            ("Git: Push", "Sync", PaletteAction::Push),
            ("Git: Push All Tags", "Tags", PaletteAction::PushTags),
            (
                "Git: Force Push (--force-with-lease)…",
                "Confirm",
                PaletteAction::ForcePush,
            ),
            ("Git: Refresh Repository", "F5", PaletteAction::Refresh),
            (
                "Commit: Commit and Push",
                "Ctrl+Enter",
                PaletteAction::CommitAndPush,
            ),
            (
                "Commit: Prefill Summary from Branch Name",
                "Commit",
                PaletteAction::PrefillFromBranch,
            ),
            (
                "Diff: Toggle Unified / Split View",
                "View",
                PaletteAction::ToggleSplit,
            ),
            (
                "Branch: Create New Branch…",
                "Branch",
                PaletteAction::NewBranch,
            ),
            (
                "Branch: Rename Current Branch…",
                "Branch",
                PaletteAction::RenameBranch,
            ),
            (
                "Branch: Merge Branch into Current…",
                "Branch",
                PaletteAction::MergeBranch,
            ),
            (
                "Branch: Rebase Current Branch…",
                "Branch",
                PaletteAction::RebaseBranch,
            ),
            (
                "Repo: Open Local Repository…",
                "Ctrl+O",
                PaletteAction::OpenRepo,
            ),
            (
                "Repo: Clone Repository…",
                "GitHub",
                PaletteAction::CloneRepo,
            ),
            ("Repo: New Repository…", "Init", PaletteAction::NewRepo),
            (
                "Accounts: Manage Accounts & Sign-In",
                "Auth",
                PaletteAction::OpenAccounts,
            ),
            ("Tools: Manage Tags…", "Tags", PaletteAction::OpenTags),
            (
                "Tools: Manage Worktrees…",
                "Worktrees",
                PaletteAction::OpenWorktrees,
            ),
            (
                "Tools: Reflog Recovery…",
                "Recovery",
                PaletteAction::OpenReflog,
            ),
            (
                "Tools: GitHub Actions Workflow Runs…",
                "CI",
                PaletteAction::OpenActions,
            ),
            (
                "Tools: Submodules & LFS…",
                "Repo",
                PaletteAction::OpenSubmodulesLfs,
            ),
            (
                "Tools: Workspaces & Folder Scan…",
                "Groups",
                PaletteAction::OpenWorkspaces,
            ),
            (
                "History: Toggle Current / All Branches",
                "Graph",
                PaletteAction::ToggleHistoryAllBranches,
            ),
            (
                "History: Squash Last N Commits…",
                "Rebase",
                PaletteAction::OpenSquash,
            ),
            (
                "History: Interactive Rebase Editor…",
                "Rebase",
                PaletteAction::OpenInteractiveRebase,
            ),
            (
                "PR: Create New Pull Request…",
                "PR",
                PaletteAction::OpenCreatePr,
            ),
            (
                "PR: Copy Selected PR Link",
                "Copy",
                PaletteAction::CopyPrLink,
            ),
            (
                "PR: Copy gh pr checkout Command",
                "Copy",
                PaletteAction::CopyPrCheckoutCmd,
            ),
            (
                "Stash: Quick Stash All Changes",
                "Stash",
                PaletteAction::QuickStash,
            ),
            (
                "History: Compare Branches…",
                "Diff",
                PaletteAction::OpenCompareBranches,
            ),
            (
                "History: Side-by-Side Cherry-pick…",
                "Cherry",
                PaletteAction::OpenCherryPickView,
            ),
            (
                "Diff: Toggle Word Wrap",
                "Wrap",
                PaletteAction::ToggleDiffWordWrap,
            ),
            (
                "Changes: Toggle Folder Tree View",
                "Tree",
                PaletteAction::ToggleChangesTreeView,
            ),
            (
                "Diff: Open File at First Change in Editor",
                "Editor",
                PaletteAction::OpenFileAtLine,
            ),
            (
                "Tools: Clean Untracked & Ignored Files…",
                "Preview",
                PaletteAction::OpenCleanFiles,
            ),
            (
                "History: Go to HEAD",
                "Jump",
                PaletteAction::HistoryGoToHead,
            ),
            (
                "Tools: Insights & Maintenance (gc / prune)…",
                "Stats",
                PaletteAction::OpenInsights,
            ),
            (
                "Tools: Git Bisect Wizard…",
                "Debug",
                PaletteAction::OpenBisect,
            ),
            (
                "Export: Current HEAD as .patch",
                "Patch",
                PaletteAction::ExportHeadPatch,
            ),
            (
                "Export: Current HEAD as .zip",
                "Zip",
                PaletteAction::ExportHeadZip,
            ),
            (
                "Tools: Search Code Across Repository…",
                "grep",
                PaletteAction::OpenCodeSearch,
            ),
            (
                "Tools: SSH Keys & Commit Signing…",
                "SSH",
                PaletteAction::OpenSshSigning,
            ),
            (
                "Tools: Git Config & Aliases…",
                "Config",
                PaletteAction::OpenGitConfig,
            ),
            (
                "GitHub: View Releases…",
                "Tags",
                PaletteAction::OpenReleases,
            ),
            (
                "GitHub: View Open Issues…",
                "Issues",
                PaletteAction::OpenIssues,
            ),
            (
                "Workflow: Finish a Feature…",
                "Guided",
                PaletteAction::OpenFinishFeature,
            ),
            (
                "Repo: Open in New Window",
                "Window",
                PaletteAction::OpenInNewWindow,
            ),
            (
                "View: Reset Zoom (100%)",
                "Ctrl+0",
                PaletteAction::ZoomReset,
            ),
            (
                "Selection: Select All Visible Files",
                "Ctrl+A",
                PaletteAction::SelectAllVisibleFiles,
            ),
            (
                "Selection: Clear Selection",
                "Esc",
                PaletteAction::ClearFileSelection,
            ),
            (
                "Selection: Stage Selected Files",
                "Space",
                PaletteAction::StageSelectedFiles,
            ),
            (
                "Selection: Unstage Selected Files",
                "Space",
                PaletteAction::UnstageSelectedFiles,
            ),
            (
                "Selection: Discard Selected Files…",
                "Undo",
                PaletteAction::DiscardSelectedFiles,
            ),
            (
                "Selection: Stash Selected Files",
                "Stash",
                PaletteAction::StashSelectedFiles,
            ),
            (
                "Selection: Copy Selected File Paths",
                "Copy",
                PaletteAction::CopySelectedPaths,
            ),
            (
                "Help: About OxideGit",
                concat!("v", env!("CARGO_PKG_VERSION")),
                PaletteAction::OpenAbout,
            ),
            (
                "Help: What's New",
                "Release highlights",
                PaletteAction::OpenWhatsNew,
            ),
            (
                "Help: First-Run Tour (4 steps)",
                "Onboarding",
                PaletteAction::OpenFirstRunTour,
            ),
            (
                "Safety: Undo Timeline & Recovery",
                "History",
                PaletteAction::OpenUndoTimeline,
            ),
            (
                "Workflow: Backport Commit to Release…",
                "Guided",
                PaletteAction::OpenBackport,
            ),
            (
                "Compare: Two Branches (Diff & Commits)…",
                "Branches",
                PaletteAction::OpenBranchDiff,
            ),
            (
                "GitHub: Security Alerts (Dependabot)…",
                "Security",
                PaletteAction::OpenSecurityAlerts,
            ),
            (
                "Workflow: Fix a Mistake (Undo / Recovery)…",
                "Guided",
                PaletteAction::OpenFixMistake,
            ),
            (
                "Safety: Restore Last Discarded File",
                "Undo",
                PaletteAction::RestoreLastDiscard,
            ),
            (
                "Safety: Check / Remove Stale index.lock…",
                "Lock",
                PaletteAction::CheckIndexLock,
            ),
            (
                "Branch: Cleanup Merged & Stale Branches…",
                "Clean",
                PaletteAction::OpenBranchCleanup,
            ),
            (
                "Help: Keyboard Shortcut Cheat Sheet",
                "Ctrl+/",
                PaletteAction::OpenShortcutSheet,
            ),
            (
                "Help: Report a Problem (Redacted Logs)…",
                "Support",
                PaletteAction::OpenReportProblem,
            ),
            (
                "Repo: Open in Terminal",
                "Shell",
                PaletteAction::OpenInTerminal,
            ),
            ("Repo: View on GitHub", "Web", PaletteAction::ViewOnGitHub),
            ("Copy: Branch Name", "Copy", PaletteAction::CopyBranchName),
            ("Copy: Remote URL", "Copy", PaletteAction::CopyRemoteUrl),
            (
                "Copy: Current File Relative Path",
                "Copy",
                PaletteAction::CopyCurrentFileRel,
            ),
            (
                "Copy: Current File Full Path",
                "Copy",
                PaletteAction::CopyCurrentFileFull,
            ),
            (
                "Copy: Current File Name",
                "Copy",
                PaletteAction::CopyCurrentFileName,
            ),
            (
                "Copy: Current Diff Patch",
                "Copy",
                PaletteAction::CopyCurrentDiffPatch,
            ),
            (
                "GitHub: Open Current Branch on GitHub",
                "Web",
                PaletteAction::OpenCurrentBranchGitHub,
            ),
            (
                "GitHub: Open Current File on GitHub",
                "Web",
                PaletteAction::OpenCurrentFileGitHub,
            ),
            (
                "Ignore: Add Current File to .gitignore",
                ".gitignore",
                PaletteAction::IgnoreCurrentFile,
            ),
            (
                "Ignore: Add Current Extension to .gitignore",
                ".gitignore",
                PaletteAction::IgnoreCurrentExt,
            ),
            (
                "Ignore: Add Current Folder to .gitignore",
                ".gitignore",
                PaletteAction::IgnoreCurrentFolder,
            ),
            (
                "Setting: Open Settings…",
                "Prefs",
                PaletteAction::OpenSettings,
            ),
            (
                "Setting: Toggle Dark / Light Mode",
                "Theme",
                PaletteAction::ToggleTheme,
            ),
            (
                "Setting: UI Mode — Simple",
                "Mode",
                PaletteAction::SetUiMode(UiMode::Simple),
            ),
            (
                "Setting: UI Mode — Standard",
                "Mode",
                PaletteAction::SetUiMode(UiMode::Standard),
            ),
            (
                "Setting: UI Mode — Advanced",
                "Mode",
                PaletteAction::SetUiMode(UiMode::Advanced),
            ),
            (
                "Setting: Reset \"Don't ask again\" Dialogs",
                "Safety",
                PaletteAction::ResetDismissedConfirms,
            ),
            (
                "Debug: Toggle Timing Log Drawer",
                "Perf",
                PaletteAction::ToggleTimings,
            ),
        ];

        // Auto-generate all registered Tools & Palette actions directly from ACTION_REGISTRY
        let has_repo = self.repo_path.is_some();
        let has_remote = !self.remotes.is_empty();
        if q.is_empty() {
            for rlbl in &self.config.recent_palette_actions {
                if let Some(spec) = crate::action_registry::ACTION_REGISTRY
                    .iter()
                    .find(|s| format!("{}: {}", s.category.label(), s.label) == *rlbl)
                {
                    let tag = crate::action_registry::disabled_reason(spec, has_repo, has_remote)
                        .unwrap_or("Recent");
                    items.push((rlbl.clone(), tag, PaletteAction::Registered(spec.id)));
                }
            }
        }
        for spec in crate::action_registry::ACTION_REGISTRY {
            let full_lbl = format!("{}: {}", spec.category.label(), spec.label);
            let cat_low = spec.category.label().to_ascii_lowercase();
            if (q.is_empty()
                || full_lbl.to_ascii_lowercase().contains(&q)
                || cat_low.contains(&q)
                || spec.shortcut.to_ascii_lowercase().contains(&q))
                && !items.iter().any(|(l, _, _)| l == &full_lbl)
            {
                let tag = crate::action_registry::disabled_reason(spec, has_repo, has_remote)
                    .unwrap_or(if spec.shortcut.is_empty() {
                        spec.category.label()
                    } else {
                        spec.shortcut
                    });
                items.push((full_lbl, tag, PaletteAction::Registered(spec.id)));
            }
        }
        // User-defined custom commands (array-only, no shell execution)
        for (ix, cmd) in self.config.custom_commands.iter().enumerate() {
            let lbl = format!("Custom: {}", cmd.name);
            if q.is_empty()
                || lbl.to_ascii_lowercase().contains(&q)
                || cmd.program.to_ascii_lowercase().contains(&q)
            {
                items.push((lbl, "Custom", PaletteAction::RunCustomCommand(ix)));
            }
        }
        // Build normalized action names from ACTION_REGISTRY so legacy builtins never duplicate them.
        let mut reg_keys: HashSet<String> = HashSet::new();
        for spec in crate::action_registry::ACTION_REGISTRY {
            let norm = spec
                .label
                .trim()
                .trim_end_matches('…')
                .trim_end_matches('.')
                .to_ascii_lowercase();
            reg_keys.insert(norm);
        }
        // Recent actions first when query is empty (builtins below kept strictly for non-registry extras)
        if q.is_empty() {
            for rlbl in &self.config.recent_palette_actions {
                if let Some((lbl, _, act)) = builtins.iter().find(|(l, _, _)| l == rlbl) {
                    if !items.iter().any(|(l, _, _)| l == lbl) {
                        items.push(((*lbl).to_string(), "Recent", act.clone()));
                    }
                }
            }
        }
        for (lbl, tag, act) in builtins {
            let suffix = lbl.split_once(": ").map(|(_, s)| s).unwrap_or(lbl);
            let norm = suffix
                .trim()
                .trim_end_matches('…')
                .trim_end_matches('.')
                .to_ascii_lowercase();
            if reg_keys.contains(&norm) {
                continue;
            }
            if (q.is_empty()
                || lbl.to_ascii_lowercase().contains(&q)
                || tag.to_ascii_lowercase().contains(&q))
                && !items.iter().any(|(l, _, _)| l == lbl)
            {
                items.push((lbl.to_string(), tag, act));
            }
        }
        for b in self
            .branches
            .iter()
            .filter(|b| !b.is_remote && !b.is_current)
        {
            let lbl = format!("Checkout branch: {}", b.name);
            if !q.is_empty() && lbl.to_ascii_lowercase().contains(&q) {
                items.push((lbl, "Branch", PaletteAction::Checkout(b.name.clone())));
            }
        }
        for r in &self.config.recent_repos {
            let name = self.config.repo_display_name(std::path::Path::new(r));
            let lbl = format!("Open repo: {name}");
            if !q.is_empty() && lbl.to_ascii_lowercase().contains(&q) {
                items.push((lbl, "Recent", PaletteAction::SwitchRecent(r.clone())));
            }
        }
        items
    }

    fn record_recent_palette(&mut self, label: &str) {
        self.config.recent_palette_actions.retain(|x| x != label);
        self.config
            .recent_palette_actions
            .insert(0, label.to_string());
        self.config.recent_palette_actions.truncate(8);
        self.config.save();
    }

    fn run_palette_action(&mut self, act: PaletteAction, cx: &mut Context<Self>) {
        match act {
            PaletteAction::Registered(id) => self.run_registered_action(id, None, cx),
            PaletteAction::SwitchTab(t) => {
                self.active_tab = t;
                if t == ActiveTab::Prs && self.prs.is_empty() && !self.prs_loading {
                    self.load_prs(self.pr_state_filter);
                }
            }
            PaletteAction::OpenRepo => self.pick_folder_for("open", cx),
            PaletteAction::CloneRepo => self.modal = Some(Modal::Clone),
            PaletteAction::NewRepo => self.modal = Some(Modal::NewRepo),
            PaletteAction::NewBranch => self.modal = Some(Modal::NewBranch),
            PaletteAction::RenameBranch => self.open_rename_branch_modal(cx),
            PaletteAction::MergeBranch => {
                self.modal = Some(Modal::MergeBranch {
                    no_ff: false,
                    squash: false,
                })
            }
            PaletteAction::RebaseBranch => self.modal = Some(Modal::RebaseBranch),
            PaletteAction::Fetch => self.do_fetch(),
            PaletteAction::Pull => self.do_pull(),
            PaletteAction::PullRebase => self.do_pull_rebase(),
            PaletteAction::Push => self.do_push(false),
            PaletteAction::PushTags => self.do_push_tags_all(),
            PaletteAction::ForcePush => self.modal = Some(Modal::ConfirmForcePush),
            PaletteAction::Refresh => self.refresh_repo(),
            PaletteAction::CommitAndPush => self.do_commit_opts(true, cx),
            PaletteAction::PrefillFromBranch => self.do_prefill_from_branch(cx),
            PaletteAction::ToggleSplit => {
                self.split_diff = !self.split_diff;
                self.config.diff_split = self.split_diff;
                self.config.save();
                self.rebuild_diff_rows();
                self.rebuild_commit_diff_rows();
                self.rebuild_stash_diff_rows();
            }
            PaletteAction::ToggleDiffWordWrap => {
                self.diff_word_wrap = !self.diff_word_wrap;
                self.config.diff_word_wrap = self.diff_word_wrap;
                self.config.save();
                self.set_toast(
                    if self.diff_word_wrap {
                        "Diff word wrap ON"
                    } else {
                        "Diff word wrap OFF"
                    },
                    false,
                );
            }
            PaletteAction::ToggleChangesTreeView => {
                self.changes_tree_view = !self.changes_tree_view;
                self.config.changes_tree_view = self.changes_tree_view;
                self.config.save();
                self.rebuild_file_items();
            }
            PaletteAction::OpenFileAtLine => {
                if let (Some(repo), Some(sel)) =
                    (self.repo_path.as_ref(), self.selected_file.as_ref())
                {
                    let line = self
                        .current_diff
                        .as_ref()
                        .and_then(|d| {
                            d.lines.iter().find_map(|l| {
                                matches!(
                                    l.kind,
                                    oxide_core::models::DiffLineKind::Add
                                        | oxide_core::models::DiffLineKind::Delete
                                )
                                .then_some(l.new_line.max(l.old_line).max(1))
                            })
                        })
                        .unwrap_or(1);
                    let full = repo.join(&sel.path);
                    match git_ops::open_in_editor_at_line(&full, &self.config.editor, line) {
                        Ok(()) => self.set_toast(format!("Opened {}:{line}", sel.path), false),
                        Err(e) => {
                            self.show_error(e);
                        }
                    }
                } else {
                    self.show_error("Select a changed file first.".to_string());
                }
            }
            PaletteAction::OpenCleanFiles => self.open_clean_files_modal(false),
            PaletteAction::HistoryGoToHead => {
                self.active_tab = ActiveTab::History;
                let head = self.status.head_oid.clone();
                if !head.is_empty() {
                    self.jump_to_commit(&head, cx);
                } else {
                    self.history_scroll.scroll_to_item(0, ScrollStrategy::Top);
                }
            }
            PaletteAction::OpenInsights => self.open_insights_modal(),
            PaletteAction::OpenBisect => self.open_bisect_modal(),
            PaletteAction::ExportHeadPatch => {
                let h = self
                    .selected_commit_hash
                    .clone()
                    .unwrap_or_else(|| self.status.head_oid.clone());
                if !h.is_empty() {
                    self.do_export_commit_patch(h);
                }
            }
            PaletteAction::ExportHeadZip => {
                let h = self
                    .selected_commit_hash
                    .clone()
                    .unwrap_or_else(|| self.status.head_oid.clone());
                if !h.is_empty() {
                    self.do_export_commit_zip(h);
                }
            }
            PaletteAction::OpenCodeSearch => self.open_code_search_modal(None, cx),
            PaletteAction::OpenSshSigning => self.open_ssh_signing_modal(),
            PaletteAction::OpenGitConfig => self.open_git_config_modal(),
            PaletteAction::OpenReleases => self.open_releases_modal(),
            PaletteAction::OpenIssues => self.open_issues_modal(),
            PaletteAction::OpenFinishFeature => self.modal = Some(Modal::FinishFeature),
            PaletteAction::OpenInNewWindow => self.do_open_in_new_window(),
            PaletteAction::ZoomReset => {
                self.config.ui_zoom = 1.0;
                self.config.diff_font_size = 12.5;
                self.config.save();
                self.set_toast("Zoom reset to 100%", false);
            }
            PaletteAction::SelectAllVisibleFiles => self.select_all_visible_files(),
            PaletteAction::ClearFileSelection => {
                self.selected_file_keys.clear();
                self.file_select_anchor = None;
            }
            PaletteAction::StageSelectedFiles => self.do_bulk_stage(true),
            PaletteAction::UnstageSelectedFiles => self.do_bulk_stage(false),
            PaletteAction::DiscardSelectedFiles => {
                let entries: Vec<FileEntry> = self
                    .selected_file_entries()
                    .into_iter()
                    .filter(|e| !e.staged)
                    .collect();
                if !entries.is_empty() {
                    self.modal = Some(Modal::ConfirmDiscardBulk { entries });
                } else {
                    self.show_error("Select one or more unstaged files to discard.".to_string());
                }
            }
            PaletteAction::StashSelectedFiles => self.do_bulk_stash(),
            PaletteAction::CopySelectedPaths => self.do_copy_selected_paths(cx),
            PaletteAction::OpenAbout => self.modal = Some(Modal::About),
            PaletteAction::OpenWhatsNew => self.modal = Some(Modal::WhatsNew),
            PaletteAction::OpenFirstRunTour => self.modal = Some(Modal::FirstRunTour { step: 0 }),
            PaletteAction::OpenUndoTimeline => self.modal = Some(Modal::UndoTimeline),
            PaletteAction::OpenBackport => self.modal = Some(Modal::Backport),
            PaletteAction::OpenBranchDiff => {
                let head = self.status.branch.clone();
                let base = self
                    .branches
                    .iter()
                    .find(|b| {
                        !b.is_remote && b.name != head && (b.name == "main" || b.name == "master")
                    })
                    .or_else(|| {
                        self.branches
                            .iter()
                            .find(|b| !b.is_remote && b.name != head)
                    })
                    .map(|b| b.name.clone())
                    .unwrap_or_else(|| "main".to_string());
                self.open_branch_diff_modal(base, head);
            }
            PaletteAction::OpenSecurityAlerts => self.open_security_alerts_modal(),
            PaletteAction::ToggleTheme => self.toggle_theme(cx),
            PaletteAction::ToggleTimings => self.show_timings = !self.show_timings,
            PaletteAction::OpenAccounts => {
                self.modal = Some(Modal::Accounts);
                self.refresh_detected_identity();
            }
            PaletteAction::OpenTags => self.open_tags_modal(),
            PaletteAction::OpenWorktrees => self.open_worktrees_modal(),
            PaletteAction::OpenReflog => self.open_reflog_modal(),
            PaletteAction::OpenActions => self.open_actions_modal(),
            PaletteAction::OpenSubmodulesLfs => self.open_submodules_lfs_modal(),
            PaletteAction::OpenWorkspaces => self.modal = Some(Modal::Workspaces),
            PaletteAction::OpenSquash => {
                self.squash_msg_input.update(cx, |i, cx| i.clear(cx));
                self.modal = Some(Modal::SquashLastN { n: 2 });
            }
            PaletteAction::OpenCompareBranches => self.open_default_compare(),
            PaletteAction::ToggleHistoryAllBranches => {
                self.active_tab = ActiveTab::History;
                self.toggle_history_all_branches();
            }
            PaletteAction::OpenSettings => self.open_settings_modal(cx),
            PaletteAction::OpenFixMistake => self.modal = Some(Modal::FixMistake),
            PaletteAction::RestoreLastDiscard => self.restore_last_discard(),
            PaletteAction::CheckIndexLock => self.do_check_index_lock(),
            PaletteAction::OpenBranchCleanup => self.open_branch_cleanup_modal(),
            PaletteAction::OpenInteractiveRebase => self.open_interactive_rebase_modal(5),
            PaletteAction::OpenCreatePr => self.open_create_pr_modal(cx),
            PaletteAction::CopyPrLink => {
                if let Some(pr) = self
                    .selected_pr
                    .and_then(|n| self.prs.iter().find(|p| p.number == n))
                {
                    let u = pr.html_url.clone();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(u));
                    self.set_toast(format!("Copied link for PR #{}", pr.number), false);
                }
            }
            PaletteAction::CopyPrCheckoutCmd => {
                if let Some(n) = self.selected_pr {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!(
                        "gh pr checkout {n}"
                    )));
                    self.set_toast(format!("Copied: gh pr checkout {n}"), false);
                }
            }
            PaletteAction::QuickStash => self.do_quick_stash(),
            PaletteAction::OpenCherryPickView => self.open_cherry_pick_view(),
            PaletteAction::OpenShortcutSheet => self.modal = Some(Modal::ShortcutCheatSheet),
            PaletteAction::OpenReportProblem => self.modal = Some(Modal::ReportProblem),
            PaletteAction::OpenBranchesSubTab(sub) => {
                self.active_tab = ActiveTab::Stashes;
                self.branches_subtab = sub;
                if sub == BranchesSubTab::Stashes && self.selected_stash_ref.is_none() {
                    if let Some(first) = self.stashes.first().map(|s| s.reference.clone()) {
                        self.select_stash(first);
                    }
                }
            }
            PaletteAction::JumpToCommitHash(h) => self.jump_to_commit(&h, cx),
            PaletteAction::SelectPrNumber(num) => {
                self.active_tab = ActiveTab::Prs;
                self.select_pr(num);
            }
            PaletteAction::OpenFilePath(path) => {
                self.active_tab = ActiveTab::Changes;
                if let Some(entry) = self
                    .status
                    .staged
                    .iter()
                    .chain(self.status.unstaged.iter())
                    .find(|e| e.path == path)
                    .cloned()
                {
                    self.select_file(entry, cx);
                }
            }
            PaletteAction::SetUiMode(mode) => {
                self.config.ui_mode = mode;
                self.config.save();
                self.set_toast(format!("UI mode set to {mode:?}"), false);
            }
            PaletteAction::ResetDismissedConfirms => {
                self.config.dismissed_confirms.clear();
                self.config.save();
                self.set_toast("Reset all \"Don't ask again\" confirmations", false);
            }
            PaletteAction::OpenInTerminal => self.do_open_in_terminal(),
            PaletteAction::ViewOnGitHub => self.do_view_on_github(),
            PaletteAction::CopyBranchName => {
                let br = self.status.branch.clone();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(br.clone()));
                self.set_toast(format!("Copied branch '{br}'"), false);
            }
            PaletteAction::CopyRemoteUrl => {
                if let Some(r) = self.remotes.first() {
                    let u = r.url.clone();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(u));
                    self.set_toast(format!("Copied {} URL", r.name), false);
                } else {
                    self.show_error("No remote configured.".to_string());
                }
            }
            PaletteAction::CopyCurrentFileRel => {
                if let Some(ref f) = self.selected_file {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(f.path.clone()));
                    self.set_toast("Copied relative path", false);
                } else {
                    self.show_error("Select a file first.".to_string());
                }
            }
            PaletteAction::CopyCurrentFileFull => {
                if let Some(ref f) = self.selected_file {
                    let full = self.full_path_for(&f.path);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(full));
                    self.set_toast("Copied full path", false);
                } else {
                    self.show_error("Select a file first.".to_string());
                }
            }
            PaletteAction::CopyCurrentFileName => {
                if let Some(ref f) = self.selected_file {
                    let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(name));
                    self.set_toast("Copied file name", false);
                } else {
                    self.show_error("Select a file first.".to_string());
                }
            }
            PaletteAction::CopyCurrentDiffPatch => {
                if let Some(ref d) = self.current_diff {
                    let patch = Self::format_diff_patch(d);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(patch));
                    self.set_toast("Copied diff patch", false);
                } else {
                    self.show_error("Open a file diff first.".to_string());
                }
            }
            PaletteAction::OpenCurrentBranchGitHub => {
                let br = self.status.branch.clone();
                self.open_github_branch(&br);
            }
            PaletteAction::OpenCurrentFileGitHub => {
                if let Some(f) = self.selected_file.clone() {
                    self.open_github_file(&f.path);
                } else {
                    self.show_error("Select a file first.".to_string());
                }
            }
            PaletteAction::IgnoreCurrentFile => {
                if let Some(f) = self.selected_file.clone() {
                    self.do_ignore_rule(f.path);
                }
            }
            PaletteAction::IgnoreCurrentExt => {
                if let Some(ref f) = self.selected_file {
                    if let Some(rule) = git_ops::gitignore_ext_rule(&f.path) {
                        self.do_ignore_rule(rule);
                    } else {
                        self.show_error("Selected file has no extension.".to_string());
                    }
                }
            }
            PaletteAction::IgnoreCurrentFolder => {
                if let Some(ref f) = self.selected_file {
                    if let Some(rule) = git_ops::gitignore_folder_rule(&f.path) {
                        self.do_ignore_rule(rule);
                    } else {
                        self.show_error("Selected file is in the repository root.".to_string());
                    }
                }
            }
            PaletteAction::Checkout(b) => self.request_checkout_branch(b, false),
            PaletteAction::SwitchRecent(r) => self.open_repo(PathBuf::from(r), cx),
            PaletteAction::RunCustomCommand(ix) => {
                if let (Some(repo), Some(cmd)) = (
                    self.repo_path.clone(),
                    self.config.custom_commands.get(ix).cloned(),
                ) {
                    let name = cmd.name.clone();
                    self.run_write_action(
                        WriteAction::OptimizeSpeed,
                        "Running custom command…",
                        move || {
                            oxide_core::service::run_custom_command(&cmd, &repo)
                                .map(|out| format!("{name}: {out}"))
                                .map_err(|e| e.to_string())
                        },
                        false,
                    );
                }
            }
        }
        cx.notify();
    }

    // ========================================================================
    // RENDER: TOOLBAR (Calm Zed/rustyfiles design)
    // ========================================================================

    fn render_repo_tabs_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let tabs = self.config.open_repo_tabs.clone();
        if tabs.len() < 2 {
            return div().into_any_element();
        }
        let cur_key = self
            .repo_path
            .as_ref()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        div()
            .h(px(28.0))
            .w_full()
            .px(px(SPACE_2))
            .bg(rgb(p.bg_canvas))
            .border_b_1()
            .border_color(rgb(p.border_subtle))
            .flex()
            .items_center()
            .gap(px(2.0))
            .overflow_hidden()
            .children(tabs.into_iter().enumerate().map(|(ix, path_s)| {
                let is_active = path_s == cur_key;
                let name = self.config.repo_display_name(std::path::Path::new(&path_s));
                let p_open = PathBuf::from(&path_s);
                let p_close = path_s.clone();
                div()
                    .id(("rtab", ix))
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(R_SM))
                    .bg(rgb(if is_active { p.bg_panel } else { p.bg_canvas }))
                    .border_1()
                    .border_color(rgb(if is_active { p.border } else { p.bg_canvas }))
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_default()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_repo(p_open.clone(), cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(if is_active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if is_active { p.text_pri } else { p.text_muted }))
                            .child(name),
                    )
                    .child(
                        div()
                            .id(("rtabx", ix))
                            .text_size(px(10.0))
                            .text_color(rgb(p.text_muted))
                            .hover(|s| s.text_color(rgb(p.del_fg)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.config.open_repo_tabs.retain(|t| t != &p_close);
                                this.config.save();
                                cx.notify();
                            }))
                            .child("×"),
                    )
            }))
            .child(
                div()
                    .id("rtab_add")
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(R_SM))
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_default()
                    .on_click(cx.listener(|this, _, _, cx| this.pick_folder_for("open", cx)))
                    .child(icon("icons/plus.svg", 11.0, p.text_muted)),
            )
            .into_any_element()
    }

    fn render_offline_banner(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_offline && !self.queued_push {
            return div().into_any_element();
        }
        let p = self.palette;
        let can_queue = self.status.ahead > 0 && !self.queued_push;
        let ahead = self.status.ahead;
        div()
            .h(px(30.0))
            .w_full()
            .px(px(SPACE_3))
            .bg(rgb(p.mod_bg))
            .border_b_1()
            .border_color(rgb(p.mod_fg))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(FONT_XS))
            .child(
                div().flex().items_center().gap(px(6.0))
                    .child(icon("icons/alert.svg", 12.0, p.mod_fg))
                    .child(div().text_color(rgb(p.mod_fg)).child(if self.queued_push {
                        format!("Offline — push queued ({ahead} ahead). Will push when Retry Fetch reconnects.")
                    } else {
                        "Offline or remote unreachable — local commits keep working normally.".to_string()
                    })),
            )
            .child(
                div().flex().items_center().gap(px(6.0))
                    .when(can_queue, |d| {
                        d.child(secondary_btn("off_qpush", "Queue Push", &p).h(px(20.0)).on_click(cx.listener(|this, _, _, cx| {
                            this.queued_push = true;
                            this.set_toast("Push queued — will send on reconnect", false);
                            cx.notify();
                        })))
                    })
                    .child(secondary_btn("off_retry", "Retry Fetch", &p).h(px(20.0)).on_click(cx.listener(|this, _, _, cx| {
                        this.is_offline = false;
                        this.do_fetch();
                        cx.notify();
                    })))
                    .child(secondary_btn("off_dis", "Dismiss", &p).h(px(20.0)).on_click(cx.listener(|this, _, _, cx| {
                        this.is_offline = false;
                        this.queued_push = false;
                        cx.notify();
                    }))),
            )
            .into_any_element()
    }

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let vw: f32 = window.bounds().size.width.into();
        let is_max = window.is_maximized();
        let show_search = vw >= 980.0;
        let show_inline_tabs = vw >= 1280.0 && self.config.open_repo_tabs.len() > 1;
        let show_full_right = vw >= 1040.0;
        let show_settings_icon = vw >= 960.0;
        let show_acc_name = vw >= 1580.0;

        let repo_label = self
            .repo_path
            .as_ref()
            .map(|rp| self.config.repo_display_name(rp))
            .unwrap_or_else(|| "Open repository".to_string());
        let branch_label = if self.status.branch.is_empty() {
            "branch".to_string()
        } else {
            self.status.branch.clone()
        };
        let has_remotes = !self.remotes.is_empty();
        let has_upstream = self.status.upstream.is_some();
        let (acc_handle, acc_initials, acc_ok) = self.active_account_summary();
        let active_op_label = if self.busy && !self.busy_label.is_empty() {
            Some(self.busy_label.clone())
        } else if self.status.active_op != ActiveGitOp::None {
            Some(self.status.active_op.label().to_string())
        } else {
            None
        };

        let unread_cnt = self.unread_notif_count;

        div()
            .id("custom_titlebar")
            .relative()
            .h(px(40.0))
            .w_full()
            .overflow_hidden()
            .pl(px(SPACE_2))
            .bg(rgb(p.bg_panel))
            .border_b_1()
            .border_color(rgb(p.border_subtle))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |ev: &MouseDownEvent, window, _| {
                if ev.click_count >= 2 {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            })
            // LEFT: App icon · Repo picker · Branch picker · Inline tabs (if wide) · Active op pill
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .min_w_0()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(R_SM))
                            .bg(rgb(p.accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("icons/branch.svg", 12.0, p.text_on_accent)),
                    )
                    // Repo picker
                    .child(
                        div()
                            .id("btn_repo_sel")
                            .h(px(26.0))
                            .px(px(7.0))
                            .rounded(px(R_MD))
                            .border_1()
                            .border_color(rgb(if self.popover == ActivePopover::Repo {
                                p.accent
                            } else {
                                p.border_subtle
                            }))
                            .bg(rgb(if self.popover == ActivePopover::Repo {
                                p.accent_bg
                            } else {
                                p.bg_elevated
                            }))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_default()
                            .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::RepoPicker,
                                    String::new(),
                                    false,
                                    *hov,
                                    cx,
                                );
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.popover = if this.popover == ActivePopover::Repo {
                                    ActivePopover::None
                                } else {
                                    ActivePopover::Repo
                                };
                                cx.notify();
                            }))
                            .child(icon("icons/folder.svg", 12.0, p.text_sec))
                            .child(
                                div()
                                    .max_w(px(140.0))
                                    .truncate()
                                    .text_size(px(FONT_XS))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(p.text_pri))
                                    .child(repo_label),
                            )
                            .child(icon("icons/chevron-down.svg", 11.0, p.text_muted)),
                    )
                    // Branch picker
                    .when(self.repo_path.is_some(), |d| {
                        d.child(
                            div()
                                .id("btn_branch_sel")
                                .h(px(26.0))
                                .px(px(7.0))
                                .rounded(px(R_MD))
                                .border_1()
                                .border_color(rgb(if self.popover == ActivePopover::Branch {
                                    p.accent
                                } else {
                                    p.border_subtle
                                }))
                                .bg(rgb(if self.popover == ActivePopover::Branch {
                                    p.accent_bg
                                } else {
                                    p.bg_elevated
                                }))
                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_default()
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::BranchPicker,
                                        String::new(),
                                        false,
                                        *hov,
                                        cx,
                                    );
                                }))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.popover = if this.popover == ActivePopover::Branch {
                                        ActivePopover::None
                                    } else {
                                        ActivePopover::Branch
                                    };
                                    if this.popover == ActivePopover::Branch {
                                        let fh =
                                            this.branch_filter_input.read(cx).focus_handle.clone();
                                        fh.focus(window, cx);
                                    }
                                    cx.notify();
                                }))
                                .child(icon("icons/branch.svg", 12.0, p.text_sec))
                                .child(
                                    div()
                                        .max_w(px(120.0))
                                        .truncate()
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.text_pri))
                                        .child(branch_label),
                                )
                                .child(icon("icons/chevron-down.svg", 11.0, p.text_muted)),
                        )
                    })
                    // Inline repository tabs (when window is wide enough)
                    .when(show_inline_tabs, |d| {
                        let cur_key = self
                            .repo_path
                            .as_ref()
                            .map(|r| r.to_string_lossy().replace('\\', "/").to_lowercase())
                            .unwrap_or_default();
                        let overflow = self.config.open_repo_tabs.len().saturating_sub(3);
                        d.children(self.config.open_repo_tabs.iter().take(3).enumerate().map(
                            |(ix, r)| {
                                let rp = PathBuf::from(r);
                                let name = self.config.repo_display_name(&rp);
                                let active = r.replace('\\', "/").to_lowercase() == cur_key;
                                div()
                                    .id(("tbtab", ix))
                                    .h(px(24.0))
                                    .px(px(7.0))
                                    .rounded(px(R_SM))
                                    .min_w_0()
                                    .flex_shrink(1.0)
                                    .bg(rgb(if active { p.accent_bg } else { p.bg_canvas }))
                                    .border_1()
                                    .border_color(rgb(if active {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .text_size(px(10.5))
                                    .text_color(rgb(if active { p.accent } else { p.text_sec }))
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .cursor_default()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_repo(rp.clone(), cx);
                                        cx.notify();
                                    }))
                                    .child(div().max_w(px(96.0)).truncate().child(name))
                            },
                        ))
                        .when(overflow > 0, |d2| {
                            d2.child(
                                div()
                                    .id("tbtab_more")
                                    .h(px(24.0))
                                    .px(px(6.0))
                                    .rounded(px(R_SM))
                                    .bg(rgb(p.bg_elevated))
                                    .border_1()
                                    .border_color(rgb(p.border_subtle))
                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                    .flex()
                                    .items_center()
                                    .flex_shrink_0()
                                    .text_size(px(10.0))
                                    .text_color(rgb(p.text_muted))
                                    .cursor_default()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.popover = if this.popover == ActivePopover::Repo {
                                            ActivePopover::None
                                        } else {
                                            ActivePopover::Repo
                                        };
                                        cx.notify();
                                    }))
                                    .child(format!("+{overflow}")),
                            )
                        })
                    })
                    .when_some(active_op_label, |d, op_lbl| {
                        d.child(pill_badge(op_lbl, p.mod_fg, p.mod_bg))
                    }),
            )
            // CENTER: Draggable empty space + Ctrl+K Search Pill (collapses cleanly when narrow)
            .child(
                div()
                    .flex_1()
                    .min_w(px(36.0))
                    .h_full()
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .window_control_area(gpui::WindowControlArea::Drag)
                    .when(show_search, |d| {
                        d.child(
                            div()
                                .id("tb_search_pill")
                                .w_full()
                                .max_w(px(260.0))
                                .min_w(px(110.0))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(R_MD))
                                .bg(rgb(p.bg_canvas))
                                .border_1()
                                .border_color(rgb(p.border_subtle))
                                .hover(|s| s.border_color(rgb(p.border)))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .cursor_default()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_command_palette(window, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .min_w_0()
                                        .child(icon("icons/search.svg", 11.5, p.text_muted))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(rgb(p.text_muted))
                                                .child("Search commands, branches…"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(rgb(p.text_muted))
                                        .child("Ctrl+K"),
                                ),
                        )
                    }),
            )
            // RIGHT: Sync action · Tools/... · Notifications · Account · Theme · Settings · Native Min/Max/Close
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .gap(px(4.0))
                    .flex_shrink_0()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(self.repo_path.is_some(), |d| {
                        d.child(self.render_context_primary_action(has_remotes, has_upstream, cx))
                    })
                    .when(show_full_right && self.repo_path.is_some(), |d| {
                        d.child(
                            icon_btn("btn_refresh", false, &p)
                                .h(px(26.0))
                                .w(px(26.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::Refresh,
                                        String::new(),
                                        false,
                                        *hov,
                                        cx,
                                    );
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_repo();
                                    cx.notify();
                                }))
                                .child(icon(
                                    "icons/refresh.svg",
                                    13.0,
                                    if self.busy { p.accent } else { p.text_sec },
                                )),
                        )
                    })
                    .when(self.repo_path.is_some() && self.is_ai_menu_visible(), |d| {
                        d.child(
                            div()
                                .id("btn_ai_menu")
                                .h(px(26.0))
                                .px(px(if show_full_right { 8.0 } else { 6.0 }))
                                .rounded(px(R_MD))
                                .bg(rgb(if self.popover == ActivePopover::Ai {
                                    p.accent_bg
                                } else {
                                    p.bg_elevated
                                }))
                                .border_1()
                                .border_color(rgb(if self.popover == ActivePopover::Ai {
                                    p.accent
                                } else {
                                    p.border_subtle
                                }))
                                .hover(|s| s.bg(rgb(p.bg_hover)))
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_size(px(FONT_XS))
                                .text_color(rgb(if self.popover == ActivePopover::Ai {
                                    p.accent
                                } else {
                                    p.text_sec
                                }))
                                .cursor_default()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.popover = if this.popover == ActivePopover::Ai {
                                        ActivePopover::None
                                    } else {
                                        ActivePopover::Ai
                                    };
                                    cx.notify();
                                }))
                                .child(icon("icons/sparkles.svg", 12.0, p.accent))
                                .when(show_full_right, |d2| {
                                    d2.child("AI").child(icon(
                                        "icons/chevron-down.svg",
                                        10.0,
                                        p.text_muted,
                                    ))
                                }),
                        )
                    })
                    .when(
                        self.repo_path.is_some() && self.config.ui_mode != UiMode::Simple,
                        |d| {
                            d.child(
                                div()
                                    .id("btn_tools_menu")
                                    .h(px(26.0))
                                    .px(px(if show_full_right { 8.0 } else { 6.0 }))
                                    .rounded(px(R_MD))
                                    .bg(rgb(if self.popover == ActivePopover::Tools {
                                        p.accent_bg
                                    } else {
                                        p.bg_elevated
                                    }))
                                    .border_1()
                                    .border_color(rgb(if self.popover == ActivePopover::Tools {
                                        p.accent
                                    } else {
                                        p.border_subtle
                                    }))
                                    .hover(|s| s.bg(rgb(p.bg_hover)))
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .text_size(px(FONT_XS))
                                    .text_color(rgb(if self.popover == ActivePopover::Tools {
                                        p.accent
                                    } else {
                                        p.text_sec
                                    }))
                                    .cursor_default()
                                    .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                        this.set_hover_tooltip(
                                            TooltipId::ToolsMenu,
                                            String::new(),
                                            false,
                                            *hov,
                                            cx,
                                        );
                                    }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.popover = if this.popover == ActivePopover::Tools {
                                            ActivePopover::None
                                        } else {
                                            ActivePopover::Tools
                                        };
                                        this.tools_active_cat = None;
                                        cx.notify();
                                    }))
                                    .child(if show_full_right { "Tools" } else { "…" })
                                    .when(show_full_right, |d2| {
                                        d2.child(icon("icons/chevron-down.svg", 10.0, p.text_muted))
                                    }),
                            )
                        },
                    )
                    .when(show_full_right, |d| {
                        let badge_txt = if unread_cnt > 9 {
                            "9+".to_string()
                        } else {
                            unread_cnt.to_string()
                        };
                        d.child(
                            div()
                                .relative()
                                .child(
                                    icon_btn("btn_notif", false, &p)
                                        .h(px(26.0))
                                        .w(px(26.0))
                                        .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                            this.set_hover_tooltip(
                                                TooltipId::Notifications,
                                                String::new(),
                                                false,
                                                *hov,
                                                cx,
                                            );
                                        }))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_notifications(false);
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            "icons/bell.svg",
                                            13.0,
                                            if unread_cnt > 0 { p.accent } else { p.text_sec },
                                        )),
                                )
                                .when(unread_cnt > 0, |d2| {
                                    d2.child(
                                        div()
                                            .absolute()
                                            .top(px(1.0))
                                            .right(px(0.0))
                                            .min_w(px(14.0))
                                            .h(px(14.0))
                                            .px(px(3.0))
                                            .rounded(px(999.0))
                                            .bg(rgb(p.del_fg))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(8.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.text_on_accent))
                                            .child(badge_txt),
                                    )
                                }),
                        )
                    })
                    // Account pill
                    .child(
                        div()
                            .id("btn_account_pill")
                            .h(px(26.0))
                            .px(px(if show_acc_name { 7.0 } else { 4.0 }))
                            .rounded(px(999.0))
                            .bg(rgb(p.bg_elevated))
                            .border_1()
                            .border_color(rgb(if acc_ok { p.border } else { p.border_subtle }))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_default()
                            .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                this.set_hover_tooltip(
                                    TooltipId::AccountPill,
                                    String::new(),
                                    false,
                                    *hov,
                                    cx,
                                );
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::Accounts);
                                this.refresh_detected_identity();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .rounded(px(999.0))
                                    .bg(rgb(if acc_ok { p.add_fg } else { p.accent }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.text_on_accent))
                                    .child(acc_initials),
                            )
                            .when(show_acc_name, |d| {
                                d.child(
                                    div()
                                        .text_size(px(FONT_XS))
                                        .text_color(rgb(p.text_pri))
                                        .child(acc_handle),
                                )
                            }),
                    )
                    .when(show_full_right, |d| {
                        d.child(
                            icon_btn("btn_theme", false, &p)
                                .h(px(26.0))
                                .w(px(26.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::ThemeToggle,
                                        String::new(),
                                        false,
                                        *hov,
                                        cx,
                                    );
                                }))
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx)))
                                .child(icon(
                                    if p.dark {
                                        "icons/sun.svg"
                                    } else {
                                        "icons/moon.svg"
                                    },
                                    13.0,
                                    p.text_sec,
                                )),
                        )
                    })
                    .when(show_settings_icon, |d| {
                        d.child(
                            icon_btn("btn_settings", false, &p)
                                .h(px(26.0))
                                .w(px(26.0))
                                .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                                    this.set_hover_tooltip(
                                        TooltipId::Settings,
                                        String::new(),
                                        false,
                                        *hov,
                                        cx,
                                    );
                                }))
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_settings_modal(cx)),
                                )
                                .child(icon("icons/settings.svg", 13.0, p.text_sec)),
                        )
                    })
                    // Subtle divider + Native Windows Min / Max / Close controls
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(18.0))
                            .mx(px(4.0))
                            .bg(rgb(p.border_subtle)),
                    )
                    .child(
                        div()
                            .id("win_min")
                            .w(px(40.0))
                            .h_full()
                            .window_control_area(gpui::WindowControlArea::Min)
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .active(|s| s.bg(rgb(p.bg_selected)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_default()
                            .on_click(|_, window, _| window.minimize_window())
                            .child(div().w(px(10.0)).h(px(1.2)).bg(rgb(p.text_sec))),
                    )
                    .child(
                        div()
                            .id("win_max")
                            .w(px(40.0))
                            .h_full()
                            .window_control_area(gpui::WindowControlArea::Max)
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .active(|s| s.bg(rgb(p.bg_selected)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_default()
                            .on_click(|_, window, _| window.zoom_window())
                            .child(if is_max {
                                icon("icons/restore.svg", 12.0, p.text_sec).into_any_element()
                            } else {
                                div()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .border_1()
                                    .border_color(rgb(p.text_sec))
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .id("win_close")
                            .w(px(44.0))
                            .h_full()
                            .window_control_area(gpui::WindowControlArea::Close)
                            .hover(|s| s.bg(rgb(p.win_close_hover)))
                            .active(|s| s.bg(rgb(p.win_close_active)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_default()
                            .on_click(|_, window, _| window.remove_window())
                            .child(icon("icons/x.svg", 12.0, p.text_sec)),
                    ),
            )
    }

    /// Phase 9 context-aware single primary toolbar action button + trailing `▾` menu.
    fn render_context_primary_action(
        &self,
        has_remotes: bool,
        has_upstream: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let conflicts = self
            .status
            .unstaged
            .iter()
            .filter(|e| e.status == FileStatusKind::Conflict)
            .count();
        let staged_n = self.status.staged.len();
        let op = self.status.active_op;
        let ahead = self.status.ahead;
        let behind = self.status.behind;

        let (label, icon_path, bg, fg, border_c, act_kind): (
            String,
            &'static str,
            u32,
            u32,
            u32,
            u8,
        ) = if conflicts > 0 {
            (
                format!("Resolve ({conflicts})"),
                "icons/alert.svg",
                p.mod_bg,
                p.mod_fg,
                p.mod_fg,
                1,
            )
        } else if op != ActiveGitOp::None {
            (
                format!("Continue {}", op.label()),
                "icons/check.svg",
                p.accent_bg,
                p.accent,
                p.accent,
                2,
            )
        } else if staged_n > 0 {
            (
                format!("Commit ({staged_n})"),
                "icons/commit.svg",
                p.accent_bg,
                p.accent,
                p.accent,
                3,
            )
        } else if has_remotes && !has_upstream {
            (
                "Publish branch".to_string(),
                "icons/cloud.svg",
                p.accent_bg,
                p.accent,
                p.accent,
                4,
            )
        } else if has_remotes && ahead > 0 {
            (
                format!("Push {ahead}"),
                "icons/upload.svg",
                p.accent_bg,
                p.accent,
                p.accent,
                5,
            )
        } else if has_remotes && behind > 0 {
            (
                format!("Pull {behind}"),
                "icons/download.svg",
                p.accent_bg,
                p.accent,
                p.accent,
                6,
            )
        } else if !has_remotes {
            (
                "Add remote…".to_string(),
                "icons/plus.svg",
                p.bg_elevated,
                p.text_pri,
                p.border,
                8,
            )
        } else {
            (
                "Fetch".to_string(),
                "icons/refresh.svg",
                p.bg_elevated,
                p.text_pri,
                p.border,
                7,
            )
        };

        div()
            .h(px(28.0))
            .rounded(px(R_MD))
            .bg(rgb(bg))
            .border_1()
            .border_color(rgb(border_c))
            .flex()
            .items_center()
            .overflow_hidden()
            .child(
                div()
                    .id("tb_primary_action")
                    .h_full()
                    .px(px(10.0))
                    .hover(|s| s.opacity(0.9))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(FONT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(fg))
                    .cursor_default()
                    .on_hover(cx.listener(|this, hov: &bool, _, cx| {
                        this.set_hover_tooltip(
                            TooltipId::PrimaryAction,
                            String::new(),
                            false,
                            *hov,
                            cx,
                        );
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match act_kind {
                            1 => {
                                this.active_tab = ActiveTab::Changes;
                                if let Some(first) = this
                                    .status
                                    .unstaged
                                    .iter()
                                    .find(|e| e.status == FileStatusKind::Conflict)
                                    .cloned()
                                {
                                    this.select_file(first, cx);
                                }
                            }
                            2 => {
                                let files: Vec<String> =
                                    this.status.staged.iter().map(|e| e.path.clone()).collect();
                                this.modal = Some(Modal::ConfirmContinueOp {
                                    op: this.status.active_op,
                                    files,
                                });
                            }
                            3 => {
                                if !this.commit_summary_input.read(cx).value().trim().is_empty() {
                                    this.do_commit(cx);
                                } else {
                                    this.active_tab = ActiveTab::Changes;
                                    this.set_toast(
                                        "Enter a commit summary in the commit box",
                                        false,
                                    );
                                }
                            }
                            4 => this.do_publish(),
                            5 => this.do_push(false),
                            6 => this.do_pull(),
                            8 => {
                                this.settings_category = SettingsCategory::Git;
                                this.open_settings_modal(cx);
                            }
                            _ => this.do_fetch(),
                        }
                        cx.notify();
                    }))
                    .child(icon(icon_path, 12.0, fg))
                    .child(label),
            )
            .when(has_remotes, |d| {
                d.child(div().w(px(1.0)).h_full().bg(rgb(p.border_subtle)))
                    .child(
                        div()
                            .id("tb_sync_more")
                            .h_full()
                            .px(px(6.0))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .flex()
                            .items_center()
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.popover = if this.popover == ActivePopover::SyncMenu {
                                    ActivePopover::None
                                } else {
                                    ActivePopover::SyncMenu
                                };
                                cx.notify();
                            }))
                            .child(icon("icons/chevron-down.svg", 11.0, p.text_muted)),
                    )
            })
    }

    fn run_registered_action(
        &mut self,
        id: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        match id {
            "repo_open" => self.pick_folder_for("open", cx),
            "repo_clone" => self.modal = Some(Modal::Clone),
            "repo_new" => self.modal = Some(Modal::NewRepo),
            "repo_new_win" => self.do_open_in_new_window(),
            "repo_ws" => self.modal = Some(Modal::Workspaces),
            "repo_mission" => self.open_mission_control(cx),
            "repo_term" => self.do_open_in_terminal(),
            "repo_explorer" => {
                if let Some(ref r) = self.repo_path {
                    git_ops::open_in_explorer(r);
                    self.set_toast("Opened repository in Explorer", false);
                }
            }
            "repo_github" => self.do_view_on_github(),
            "repo_cfg" => self.open_git_config_modal(),
            "repo_ssh" => self.open_ssh_signing_modal(),
            "br_new" => self.modal = Some(Modal::NewBranch),
            "br_rename" => self.open_rename_branch_modal(cx),
            "br_merge" => {
                self.modal = Some(Modal::MergeBranch {
                    no_ff: false,
                    squash: false,
                });
                self.request_preflight_for_branches();
            }
            "br_rebase" => {
                self.modal = Some(Modal::RebaseBranch);
                self.request_preflight_for_branches();
            }
            "br_tags" => self.open_tags_modal(),
            "br_cmp" => {
                let head = self.status.branch.clone();
                let base = self
                    .branches
                    .iter()
                    .find(|b| {
                        !b.is_remote && b.name != head && (b.name == "main" || b.name == "master")
                    })
                    .or_else(|| {
                        self.branches
                            .iter()
                            .find(|b| !b.is_remote && b.name != head)
                    })
                    .map(|b| b.name.clone())
                    .unwrap_or_else(|| "main".to_string());
                self.open_branch_diff_modal(base, head);
            }
            "br_cp" => self.open_cherry_pick_view(),
            "br_clean" => self.open_branch_cleanup_modal(),
            "br_backport" => self.modal = Some(Modal::Backport),
            "hist_view" => self.active_tab = ActiveTab::History,
            "hist_search" => self.open_code_search_modal(window, cx),
            "hist_ireb" => self.open_interactive_rebase_modal(5),
            "hist_squash" => self.modal = Some(Modal::SquashLastN { n: 2 }),
            "hist_reflog" => self.open_reflog_modal(),
            "hist_bisect" => self.open_bisect_modal(),
            "hist_undo_tl" => self.modal = Some(Modal::UndoTimeline),
            "hist_time_machine" => self.open_time_machine(cx),
            "hist_export_html" => self.do_export_selected_commit_html(cx),
            "ai_suggest_commit" => {
                let st_paths: Vec<String> =
                    self.status.staged.iter().map(|e| e.path.clone()).collect();
                self.do_ai_suggest_commit(st_paths, cx);
            }
            "ai_review_staged" => self.do_ai_review_staged(cx),
            "ai_explain_diff" => self.do_ai_explain_selected_diff(cx),
            "ai_explain_commit" => self.do_ai_explain_selected_commit(cx),
            "ai_ask_diff" => self.open_ai_ask_modal(cx),
            "ai_changelog" => self.do_ai_generate_changelog(cx),
            "ai_split_commits" => self.do_ai_split_commits(cx),
            "ai_bisect_rebase" => self.do_ai_bisect_rebase(cx),
            "hist_fix" => self.modal = Some(Modal::FixMistake),
            "st_view" => {
                self.active_tab = ActiveTab::Stashes;
                self.branches_subtab = BranchesSubTab::Stashes;
            }
            "st_quick" => self.do_stash_push(cx),
            "st_wt" => self.open_worktrees_modal(),
            "sync_fetch" => self.do_fetch(),
            "sync_pull" => self.do_pull(),
            "sync_pull_rb" => self.do_pull_rebase(),
            "sync_push" => self.do_push(false),
            "sync_force" => self.modal = Some(Modal::ConfirmForcePush),
            "sync_finish" => self.modal = Some(Modal::FinishFeature),
            "int_prs" => {
                self.active_tab = ActiveTab::Prs;
                if self.prs.is_empty() && !self.prs_loading {
                    self.load_prs(self.pr_state_filter);
                }
            }
            "int_actions" => self.open_actions_modal(),
            "int_rel" => self.open_releases_modal(),
            "int_iss" => self.open_issues_modal(),
            "int_sec" => self.open_security_alerts_modal(),
            "int_acc" => {
                self.modal = Some(Modal::Accounts);
                self.refresh_detected_identity();
            }
            "int_sub" => self.open_submodules_lfs_modal(),
            "mnt_clean" => self.open_clean_files_modal(false),
            "mnt_ins" => self.open_insights_modal(),
            "mnt_lock" => {
                if let Some(ref r) = self.repo_path {
                    if let Some((_, age_secs)) = git_ops::detect_index_lock(r) {
                        self.modal = Some(Modal::ConfirmRemoveIndexLock { age_secs });
                    } else {
                        self.set_toast("No .git/index.lock found", false);
                    }
                }
            }
            "app_settings" => self.open_settings_modal(cx),
            "app_theme" => self.toggle_theme(cx),
            "app_zoom_rst" => {
                self.config.ui_zoom = 1.0;
                self.config.diff_font_size = 12.5;
                self.config.save();
            }
            "app_keys" => self.modal = Some(Modal::ShortcutCheatSheet),
            "app_timings" => self.show_timings = !self.show_timings,
            "app_log" => self.open_notifications(true),
            "app_notifs" => self.open_notifications(false),
            "app_bug" => self.modal = Some(Modal::ReportProblem),
            "app_whats_new" => self.modal = Some(Modal::WhatsNew),
            "app_tour" => self.modal = Some(Modal::FirstRunTour { step: 0 }),
            "app_about" => self.modal = Some(Modal::About),
            _ => {}
        }
    }

    fn render_tools_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let has_repo = self.repo_path.is_some();
        let has_remote = !self.remotes.is_empty();
        let active_cat = self.tools_active_cat;
        let list_h = crate::popup_list::max_popup_height(self.config.window_height, 140.0, 440.0);

        let content: gpui::AnyElement = if let Some(cat) = active_cat {
            let entries = crate::action_registry::actions_in_category(cat);
            let total = entries.len();
            let row_h = 30.0_f32;
            let vis_rows = ((list_h / row_h).floor() as usize).max(1);
            let sb = crate::popup_list::render_popup_scrollbar_live(
                &self.tools_pop_scroll,
                total,
                vis_rows,
                list_h,
                &p,
            );
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(6.0))
                        .py(px(4.0))
                        .border_b_1()
                        .border_color(rgb(p.border_subtle))
                        .child(
                            div()
                                .id("tl_back")
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_default()
                                .text_size(px(FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tools_active_cat = None;
                                    this.tools_pop_selected_ix = 0;
                                    cx.notify();
                                }))
                                .child("← All Groups"),
                        )
                        .child(
                            div()
                                .text_size(px(FONT_XS))
                                .text_color(rgb(p.text_muted))
                                .child(cat.label()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_stretch()
                        .gap(px(4.0))
                        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                        .child(
                            uniform_list(
                                "tools_sub_list",
                                total,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    let p = this.palette;
                                    range
                                        .map(|ix| {
                                            let spec = entries[ix];
                                            let reason = crate::action_registry::disabled_reason(
                                                spec, has_repo, has_remote,
                                            );
                                            let aid = spec.id;
                                            let disabled = reason.is_some();
                                            div()
                                                .id(("tlsub", ix))
                                                .h(px(row_h))
                                                .w_full()
                                                .px(px(8.0))
                                                .rounded(px(R_MD))
                                                .hover(|s| {
                                                    if disabled { s } else { s.bg(rgb(p.bg_hover)) }
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .cursor(if disabled {
                                                    gpui::CursorStyle::Arrow
                                                } else {
                                                    gpui::CursorStyle::PointingHand
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        if !disabled {
                                                            this.popover = ActivePopover::None;
                                                            this.tools_active_cat = None;
                                                            this.run_registered_action(
                                                                aid,
                                                                Some(window),
                                                                cx,
                                                            );
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(icon(
                                                            spec.icon,
                                                            13.0,
                                                            if disabled {
                                                                p.text_muted
                                                            } else {
                                                                p.text_sec
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_size(px(FONT_SM))
                                                                .text_color(rgb(if disabled {
                                                                    p.text_muted
                                                                } else {
                                                                    p.text_pri
                                                                }))
                                                                .child(spec.label),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .ml(px(6.0))
                                                        .text_size(px(10.0))
                                                        .text_color(rgb(p.text_muted))
                                                        .child(reason.unwrap_or(spec.shortcut)),
                                                )
                                        })
                                        .collect()
                                }),
                            )
                            .track_scroll(&self.tools_pop_scroll)
                            .h(px((total as f32 * row_h).min(list_h)))
                            .flex_1(),
                        )
                        .when_some(sb, |d, bar| d.child(bar)),
                )
                .into_any_element()
        } else {
            let cats = crate::action_registry::ToolCategory::ALL;
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_muted))
                        .child("TOOLS — SELECT CATEGORY"),
                )
                .children(cats.into_iter().enumerate().map(|(ix, cat)| {
                    let cnt = crate::action_registry::actions_in_category(cat).len();
                    div()
                        .id(("tlcat", ix))
                        .h(px(32.0))
                        .px(px(8.0))
                        .rounded(px(R_MD))
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_default()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.tools_active_cat = Some(cat);
                            this.tools_pop_selected_ix = 0;
                            crate::popup_list::reveal_index(&this.tools_pop_scroll, 0);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icon(cat.icon(), 13.0, p.accent))
                                .child(
                                    div()
                                        .text_size(px(FONT_SM))
                                        .text_color(rgb(p.text_pri))
                                        .child(cat.label()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(pill_badge(format!("{cnt}"), p.text_sec, p.bg_elevated))
                                .child(icon("icons/chevron-right.svg", 11.0, p.text_muted)),
                        )
                }))
                .into_any_element()
        };

        div()
            .id("tools_pop_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.popover = ActivePopover::None;
                    this.tools_active_cat = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.popover = ActivePopover::None;
                    this.tools_active_cat = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(42.0))
                    .right(px(210.0))
                    .w(px(318.0))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(6.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(content),
            )
    }

    fn render_ai_menu_popover(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let has_repo = self.repo_path.is_some();
        let has_remote = !self.remotes.is_empty();
        let ai_actions =
            crate::action_registry::actions_in_category(crate::action_registry::ToolCategory::Ai);
        let prov_lbl = self.config.ai.provider.short_label();
        div()
            .id("ai_pop_bd")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.popover = ActivePopover::None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.popover = ActivePopover::None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(42.0))
                    .right(px(268.0))
                    .w(px(292.0))
                    .rounded(px(R_LG))
                    .bg(rgb(p.bg_overlay))
                    .border_1()
                    .border_color(rgb(p.border))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(4.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_muted))
                                    .child(icon("icons/sparkles.svg", 11.0, p.accent))
                                    .child("AI ASSISTANT"),
                            )
                            .child(pill_badge(prov_lbl, p.accent, p.accent_bg)),
                    )
                    .children(ai_actions.into_iter().enumerate().map(|(ix, spec)| {
                        let reason =
                            crate::action_registry::disabled_reason(spec, has_repo, has_remote);
                        let enabled = reason.is_none();
                        let aid = spec.id;
                        div()
                            .id(("ai_act", ix))
                            .h(px(30.0))
                            .px(px(8.0))
                            .rounded(px(R_MD))
                            .when(enabled, |d| {
                                d.hover(|s| s.bg(rgb(p.bg_hover))).cursor_default()
                            })
                            .when(!enabled, |d| d.opacity(0.5))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if !enabled {
                                    return;
                                }
                                this.popover = ActivePopover::None;
                                this.run_registered_action(aid, Some(window), cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .min_w_0()
                                    .child(icon(
                                        spec.icon,
                                        12.5,
                                        if enabled { p.accent } else { p.text_muted },
                                    ))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(FONT_SM))
                                            .text_color(rgb(p.text_pri))
                                            .child(spec.label),
                                    ),
                            )
                            .when_some(reason, |d, r| {
                                d.child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(rgb(p.text_muted))
                                        .child(r),
                                )
                            })
                    }))
                    .child(div().my(px(2.0)).h(px(1.0)).bg(rgb(p.border_subtle)))
                    .child(
                        div()
                            .id("ai_menu_settings")
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(R_MD))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .text_size(px(FONT_XS))
                            .text_color(rgb(p.text_sec))
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.popover = ActivePopover::None;
                                this.settings_category = SettingsCategory::Ai;
                                this.open_settings_modal(cx);
                            }))
                            .child(icon("icons/settings.svg", 12.0, p.text_muted))
                            .child("AI Settings…"),
                    ),
            )
    }

    #[allow(dead_code)]
    fn render_grouped_sync_control(
        &self,
        has_upstream: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let behind = self.status.behind;
        let ahead = self.status.ahead;

        let mut bar = div()
            .h(px(28.0))
            .rounded(px(R_MD))
            .bg(rgb(p.bg_elevated))
            .border_1()
            .border_color(rgb(p.border))
            .flex()
            .items_center()
            .overflow_hidden();

        if !has_upstream {
            bar = bar.child(
                div()
                    .id("grp_publish")
                    .h_full()
                    .px(px(10.0))
                    .bg(rgb(p.accent_bg))
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(FONT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.accent))
                    .cursor_default()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.busy {
                            this.do_publish();
                            cx.notify();
                        }
                    }))
                    .child(icon("icons/cloud.svg", 12.0, p.accent))
                    .child("Publish"),
            );
        } else {
            bar = bar
                // Fetch segment
                .child(
                    div()
                        .id("grp_fetch")
                        .h_full()
                        .px(px(9.0))
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_sec))
                        .cursor_default()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.busy {
                                this.do_fetch();
                                cx.notify();
                            }
                        }))
                        .child(icon("icons/refresh.svg", 12.0, p.text_sec))
                        .child("Fetch"),
                )
                .child(div().w(px(1.0)).h_full().bg(rgb(p.border_subtle)))
                // Pull segment with behind count
                .child(
                    div()
                        .id("grp_pull")
                        .h_full()
                        .px(px(9.0))
                        .bg(if behind > 0 {
                            rgb(p.mod_bg)
                        } else {
                            rgba(TRANSPARENT)
                        })
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(FONT_XS))
                        .font_weight(if behind > 0 {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(if behind > 0 { p.mod_fg } else { p.text_pri }))
                        .cursor_default()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.busy {
                                this.do_pull();
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            "icons/download.svg",
                            12.0,
                            if behind > 0 { p.mod_fg } else { p.text_sec },
                        ))
                        .child(if behind > 0 {
                            format!("Pull {behind}")
                        } else {
                            "Pull".to_string()
                        }),
                )
                .child(div().w(px(1.0)).h_full().bg(rgb(p.border_subtle)))
                // Push segment with ahead count
                .child(
                    div()
                        .id("grp_push")
                        .h_full()
                        .px(px(9.0))
                        .bg(if ahead > 0 {
                            rgb(p.accent_bg)
                        } else {
                            rgba(TRANSPARENT)
                        })
                        .hover(|s| s.bg(rgb(p.bg_hover)))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(FONT_XS))
                        .font_weight(if ahead > 0 {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(if ahead > 0 { p.accent } else { p.text_pri }))
                        .cursor_default()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.busy {
                                this.do_push(false);
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            "icons/upload.svg",
                            12.0,
                            if ahead > 0 { p.accent } else { p.text_sec },
                        ))
                        .child(if ahead > 0 {
                            format!("Push {ahead}")
                        } else {
                            "Push".to_string()
                        }),
                );
        }

        // Trailing menu button holding Force push (with confirmation)
        bar.child(div().w(px(1.0)).h_full().bg(rgb(p.border_subtle)))
            .child(
                div()
                    .id("grp_sync_menu")
                    .h_full()
                    .px(px(6.0))
                    .bg(if self.popover == ActivePopover::SyncMenu {
                        rgb(p.bg_hover)
                    } else {
                        rgba(TRANSPARENT)
                    })
                    .hover(|s| s.bg(rgb(p.bg_hover)))
                    .flex()
                    .items_center()
                    .cursor_default()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.popover = if this.popover == ActivePopover::SyncMenu {
                            ActivePopover::None
                        } else {
                            ActivePopover::SyncMenu
                        };
                        cx.notify();
                    }))
                    .child(icon("icons/chevron-down.svg", 12.0, p.text_muted)),
            )
    }

    // ========================================================================
    // RENDER: STATUS BAR (Branch · Sync · Last Refresh · Backend · Timings)
    // ========================================================================

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let sync_txt = if self.remotes.is_empty() {
            "Local only".to_string()
        } else if self.status.ahead == 0 && self.status.behind == 0 {
            if self.has_fetched_repo {
                "Up to date".to_string()
            } else {
                "Not fetched yet".to_string()
            }
        } else if self.status.behind > 0 && self.status.ahead > 0 {
            format!(
                "{} to pull · {} to push",
                self.status.behind, self.status.ahead
            )
        } else if self.status.behind > 0 {
            format!("{} to pull", self.status.behind)
        } else {
            format!("{} to push", self.status.ahead)
        };
        let refreshed = self
            .last_refresh_at
            .map(|ts| format!("Refreshed {}", format_relative_time(ts)))
            .unwrap_or_else(|| "Not loaded".to_string());

        div()
            .h(px(26.0))
            .w_full()
            .px(px(SPACE_3))
            .bg(rgb(p.bg_panel))
            .border_t_1()
            .border_color(rgb(p.border_subtle))
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .text_size(px(FONT_XS))
            .text_color(rgb(p.text_muted))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_3))
                    .when(self.repo_path.is_some(), |d| {
                        d.child(
                            div()
                                .id("sb_branch_btn")
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_color(rgb(p.text_sec))
                                .cursor_default()
                                .hover(|s| s.text_color(rgb(p.accent)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.popover = if this.popover == ActivePopover::Branch {
                                        ActivePopover::None
                                    } else {
                                        ActivePopover::Branch
                                    };
                                    cx.notify();
                                }))
                                .child(icon("icons/branch.svg", 11.0, p.text_muted))
                                .child(self.status.branch.clone()),
                        )
                        .child(div().child(sync_txt))
                        .child(div().child(refreshed))
                    })
                    .when(self.busy, |d| {
                        d.child(
                            div()
                                .text_color(rgb(p.accent))
                                .child(self.busy_label.clone()),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_2))
                    .when(self.busy && !self.busy_label.is_empty(), |d| {
                        d.child(
                            div()
                                .id("sb_activity_btn")
                                .cursor_default()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_notifications(true);
                                    cx.notify();
                                }))
                                .child(pill_badge(self.busy_label.clone(), p.accent, p.accent_bg)),
                        )
                    })
                    .when(self.config.ui_mode == UiMode::Advanced, |d| {
                        d.child(div().child("git-cli · gix"))
                    })
                    .when((self.config.ui_zoom - 1.0).abs() > 0.01, |d| {
                        let pct = (self.config.ui_zoom * 100.0).round() as i32;
                        d.child(
                            div()
                                .id("sb_zoom")
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(R_SM))
                                .bg(rgb(p.accent_bg))
                                .font_family("Cascadia Mono")
                                .text_size(px(10.0))
                                .text_color(rgb(p.accent))
                                .cursor_default()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.ui_zoom = 1.0;
                                    this.config.diff_font_size = 12.5;
                                    this.config.save();
                                    cx.notify();
                                }))
                                .child(format!("{pct}%")),
                        )
                    })
                    .child(div().child(format!("{:.1} MB", self.ram_mb)))
                    .child(
                        div()
                            .id("sb_notifs")
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(R_SM))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .text_color(rgb(
                                if self
                                    .notifications
                                    .iter()
                                    .any(|n| n.kind == ToastKind::Error)
                                {
                                    p.del_fg
                                } else {
                                    p.text_sec
                                },
                            ))
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_notifications(false);
                                cx.notify();
                            }))
                            .child(icon("icons/bell.svg", 11.0, p.text_muted))
                            .child(format!("Log ({})", self.notifications.len())),
                    )
                    .child(
                        div()
                            .id("sb_timings")
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(R_SM))
                            .bg(if self.show_timings {
                                rgb(p.accent_bg)
                            } else {
                                rgba(TRANSPARENT)
                            })
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .text_color(rgb(if self.show_timings {
                                p.accent
                            } else {
                                p.text_sec
                            }))
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_timings = !this.show_timings;
                                cx.notify();
                            }))
                            .child(icon(
                                "icons/clock.svg",
                                11.0,
                                if self.show_timings {
                                    p.accent
                                } else {
                                    p.text_muted
                                },
                            ))
                            .child("Timings"),
                    ),
            )
    }

    // ========================================================================
    // RENDER: CHANGES VIEW (Resizable sidebar, Staged/Unstaged groups, hover actions)
    // ========================================================================

    fn render_artifacts_banner(
        &self,
        id_prefix: &'static str,
        count: usize,
        rules: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if count == 0 || self.artifacts_banner_dismissed || rules.is_empty() {
            return div().into_any_element();
        }
        let p = self.palette;
        let preview: String = rules.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        let noun = if count == 1 { "artifact" } else { "artifacts" };
        let rules_add = rules.clone();
        div()
            .px(px(10.0))
            .py(px(6.0))
            .bg(rgb(p.mod_bg))
            .border_b_1()
            .border_color(rgb(p.mod_fg))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(10.5))
                    .text_color(rgb(p.mod_fg))
                    .child(icon("icons/alert.svg", 12.0, p.mod_fg))
                    .child(
                        div()
                            .truncate()
                            .child(format!("{count} likely build {noun} ({preview})")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .flex_shrink_0()
                    .child(
                        secondary_btn((id_prefix, 0usize), "Add to .gitignore", &p)
                            .h(px(20.0))
                            .px(px(6.0))
                            .text_size(px(10.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(ref repo) = this.repo_path {
                                    let mut added = 0usize;
                                    for rule in &rules_add {
                                        if matches!(
                                            git_ops::append_gitignore_rule(repo, rule),
                                            Ok(true)
                                        ) {
                                            added += 1;
                                        }
                                    }
                                    this.set_toast(
                                        if added > 0 {
                                            format!("Added {added} rule(s) to .gitignore")
                                        } else {
                                            "Matching rules are already in .gitignore".to_string()
                                        },
                                        false,
                                    );
                                    this.artifacts_banner_dismissed = true;
                                    this.refresh_repo();
                                } else {
                                    this.show_error(
                                        "Open a local repository to edit .gitignore.".to_string(),
                                    );
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id((id_prefix, 1usize))
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded(px(R_SM))
                            .hover(|s| s.bg(rgb(p.bg_hover)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_default()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.artifacts_banner_dismissed = true;
                                cx.notify();
                            }))
                            .child(icon("icons/x.svg", 10.0, p.text_muted)),
                    ),
            )
            .into_any_element()
    }
}

include!("changes_view_impl.rs");
include!("branches_stashes_impl.rs");
include!("history_pane_impl.rs");
include!("menus_popovers_impl.rs");
include!("prs_view_impl.rs");
include!("modals_impl.rs");
include!("accounts_toast_impl.rs");
include!("settings_dialog_impl.rs");
include!("superpowers_impl.rs");

impl Render for OxideGitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16.0 * self.config.ui_zoom.clamp(0.75, 1.50)));
        if self.pending_root_focus && self.modal.is_none() && self.popover == ActivePopover::None {
            self.pending_root_focus = false;
            if let Some(prev) = self.restore_focus.take() {
                prev.focus(window, cx);
            } else {
                self.root_focus.focus(window, cx);
            }
        }
        let bnds = window.bounds();
        let vw: f32 = bnds.size.width.into();
        let vh: f32 = bnds.size.height.into();
        let vx: f32 = bnds.origin.x.into();
        let vy: f32 = bnds.origin.y.into();
        let pos_changed = match (self.config.window_x, self.config.window_y) {
            (Some(ox), Some(oy)) => (vx - ox).abs() > 24.0 || (vy - oy).abs() > 24.0,
            _ => true,
        };
        if (900.0..=2560.0).contains(&vw)
            && (600.0..=1600.0).contains(&vh)
            && (((vw - self.config.window_width).abs() > 16.0
                || (vh - self.config.window_height).abs() > 16.0)
                || (pos_changed
                    && (-400.0..=3800.0).contains(&vx)
                    && (-200.0..=2100.0).contains(&vy)))
        {
            self.config.window_width = vw.round();
            self.config.window_height = vh.round();
            self.config.window_x = Some(vx.round());
            self.config.window_y = Some(vy.round());
            // Debounce disk write off the render path (flushed in drain_events after 500ms settle).
            self.config_dirty_since = Some(Instant::now());
        }
        let p = self.palette;
        self.win_focused = window.is_window_active();
        let now = Instant::now();
        let reduced = self.effective_reduced_motion();
        // Edge-detect UI transitions so every popover, modal, toast, tab & busy op animates cleanly
        if self.popover != self.last_popover {
            if self.popover != ActivePopover::None {
                self.motion.on_popover_open(reduced);
            }
            self.last_popover = self.popover;
        }
        let modal_open = self.modal.is_some();
        if modal_open && !self.last_modal_open {
            self.motion.on_modal_open(reduced);
            if let Some(ref m) = self.modal {
                let is_destructive_confirm = matches!(
                    m,
                    Modal::ConfirmDiscard(_)
                        | Modal::ConfirmDiscardBulk { .. }
                        | Modal::ConfirmForcePush
                        | Modal::ConfirmRemoveAccount { .. }
                        | Modal::ConfirmReset { hard: true, .. }
                        | Modal::ConfirmStashDrop { .. }
                        | Modal::ConfirmStashClearAll
                        | Modal::ConfirmDeleteTag { .. }
                        | Modal::ConfirmRemoveWorktree { .. }
                        | Modal::ConfirmAbortOp(_)
                        | Modal::ConfirmAcceptAllConflicts { .. }
                        | Modal::ConfirmRemoveIndexLock { .. }
                        | Modal::ConfirmRemoveRemote { .. }
                        | Modal::ConfirmBulkAction { .. }
                        | Modal::ConfirmBranchCleanup { .. }
                        | Modal::ConfirmInteractiveRebase { .. }
                        | Modal::ConfirmClosePr { .. }
                        | Modal::ConfirmDiscardHunk { .. }
                );
                if is_destructive_confirm
                    && initial_focus_is_safe(DialogKind::Confirm, DialogTone::Destructive)
                {
                    self.dlg_safe_focus.focus(window, cx);
                }
            }
        }
        self.last_modal_open = modal_open;
        let toast_at = self.toast_stack.last().map(|t| t.shown_at);
        if toast_at != self.last_toast_at {
            if toast_at.is_some() {
                self.motion.on_toast_show(reduced);
            }
            self.last_toast_at = toast_at;
        }
        if self.active_tab != self.last_active_tab {
            self.motion.on_tab_switch(reduced);
            self.last_active_tab = self.active_tab;
        }
        let is_loading = self.busy || self.ai_busy || self.history_loading;
        self.motion.sync_busy(is_loading || self.initial_loading);
        self.schedule_motion_tick(cx);

        let pop_t = self.motion.popover.sample(now, reduced);
        let mod_t = self.motion.modal.sample(now, reduced);
        let tab_t = self.motion.tab.sample(now, reduced);
        let busy_pos = self.motion.busy_bar_progress(now, reduced);
        let (pulse1, pulse2) = self.motion.busy_bar_pulses(now, reduced);
        let refresh_alpha = self.motion.refresh_flash_alpha(now, reduced);
        let commit_ok_alpha = self.motion.commit_check_opacity(now, reduced);
        let stage_move = self.motion.stage_move_progress(now, reduced);

        crate::diff_view::set_active_diff_highlight_style(self.config.diff_highlight_style);
        let main_body = if self.initial_loading {
            let repo_label = self
                .initial_loading_repo
                .clone()
                .unwrap_or_else(|| "repository".to_string());
            div()
                .flex_1()
                .size_full()
                .bg(rgb(p.bg_canvas))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.0))
                .child(
                    div()
                        .w(px(44.0))
                        .h(px(44.0))
                        .rounded(px(R_LG))
                        .bg(rgb(p.accent_bg))
                        .border_1()
                        .border_color(rgb(p.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("icons/branch.svg", 22.0, p.accent)),
                )
                .child(
                    div()
                        .text_size(px(FONT_LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_pri))
                        .child("OxideGit"),
                )
                .child(
                    div()
                        .text_size(px(FONT_XS))
                        .text_color(rgb(p.text_sec))
                        .child(format!("Loading {repo_label}…")),
                )
                .child(
                    div()
                        .w(px(220.0))
                        .h(px(3.0))
                        .rounded(px(2.0))
                        .bg(rgb(p.bg_elevated))
                        .overflow_hidden()
                        .relative()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(busy_pos * 160.0))
                                .w(px(68.0))
                                .h(px(3.0))
                                .rounded(px(2.0))
                                .bg(rgb(p.accent)),
                        ),
                )
                .into_any_element()
        } else if self.repo_path.is_none() {
            self.render_dashboard(cx).into_any_element()
        } else {
            match self.active_tab {
                ActiveTab::Changes => self.render_changes_view(cx).into_any_element(),
                ActiveTab::History => self.render_history_view(cx).into_any_element(),
                ActiveTab::Stashes => self.render_stashes_view(cx).into_any_element(),
                ActiveTab::Prs => self.render_prs_view(cx).into_any_element(),
            }
        };

        let mut root = div()
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::handle_global_key))
            .on_drop::<gpui::ExternalPaths>(cx.listener(
                |this, paths: &gpui::ExternalPaths, _, cx| {
                    for p in &paths.0 {
                        if p.is_dir() {
                            if p.join(".git").exists() {
                                this.open_repo(p.clone(), cx);
                                this.set_toast(
                                    format!(
                                        "Opened dropped repository '{}'",
                                        p.file_name().and_then(|n| n.to_str()).unwrap_or("repo")
                                    ),
                                    false,
                                );
                            } else {
                                this.show_error(format!(
                                    "Dropped folder '{}' is not a Git repository.",
                                    p.display()
                                ));
                            }
                            break;
                        } else if let Some(ref repo) = this.repo_path {
                            if let Ok(rel) = p.strip_prefix(repo) {
                                let rel_s = rel.to_string_lossy().replace('\\', "/");
                                match git_ops::append_gitignore_rule(repo, &rel_s) {
                                    Ok(true) => {
                                        this.set_toast(
                                            format!("Added '{rel_s}' to .gitignore"),
                                            false,
                                        );
                                        this.refresh_repo();
                                    }
                                    Ok(false) => this.set_toast(
                                        format!("'{rel_s}' is already in .gitignore"),
                                        false,
                                    ),
                                    Err(e) => this.show_error(e),
                                }
                                break;
                            }
                        }
                    }
                    cx.notify();
                },
            ))
            .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, cx| {
                if ev.modifiers.control {
                    let dy: f32 = ev.delta.pixel_delta(px(16.0)).y.into();
                    let step = if dy > 0.0 {
                        0.05
                    } else if dy < 0.0 {
                        -0.05
                    } else {
                        0.0
                    };
                    if step != 0.0 {
                        this.config.ui_zoom = (this.config.ui_zoom + step).clamp(0.75, 1.50);
                        this.config.diff_font_size = (12.5 * this.config.ui_zoom).clamp(9.5, 20.0);
                        this.config.save();
                        cx.notify();
                    }
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                this.tooltip_pos = ev.position;
                if this.resizing_sidebar {
                    let x: f32 = ev.position.x.into();
                    this.sidebar_width = x.clamp(260.0, 560.0);
                    cx.notify();
                } else if let Some((start_pos, start_size, is_sbs)) = this.commit_split_drag_start {
                    if is_sbs {
                        let x: f32 = ev.position.x.into();
                        this.commit_files_width =
                            (start_size + (x - start_pos)).clamp(200.0, 560.0);
                    } else {
                        let y: f32 = ev.position.y.into();
                        this.commit_files_height =
                            (start_size + (y - start_pos)).clamp(96.0, 440.0);
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.resizing_sidebar || this.commit_split_drag_start.is_some() {
                        let save_sb = this.resizing_sidebar;
                        let save_split = this.commit_split_drag_start.is_some();
                        this.resizing_sidebar = false;
                        this.commit_split_drag_start = None;
                        if save_sb {
                            this.config.sidebar_width = this.sidebar_width;
                        }
                        if save_split {
                            this.config.commit_files_height = this.commit_files_height;
                            this.config.commit_files_width = this.commit_files_width;
                        }
                        if save_sb || save_split {
                            this.config.save();
                        }
                        cx.notify();
                    }
                }),
            )
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(p.bg_canvas))
            .text_color(rgb(p.text_pri))
            .flex()
            .flex_col()
            .child(self.render_toolbar(window, cx))
            .when(is_loading, |d| {
                // Sleek 3px indeterminate progress rail glued directly beneath the toolbar:
                // two staggered smooth pulses clip cleanly at edges (zero teleport jump).
                let w1_px = (vw * pulse1.1).max(0.0);
                let x1_px = vw * pulse1.0;
                let w2_px = (vw * pulse2.1).max(0.0);
                let x2_px = vw * pulse2.0;
                d.child(
                    div()
                        .w_full()
                        .h(px(3.0))
                        .flex_shrink_0()
                        .relative()
                        .overflow_hidden()
                        .bg(rgba((p.accent << 8) | if reduced { 0x33 } else { 0x1e }))
                        .when(reduced, |track| {
                            track.child(div().size_full().bg(rgba((p.accent << 8) | 0xb0)))
                        })
                        .when(!reduced, |track| {
                            track
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left(px(x1_px))
                                        .w(px(w1_px))
                                        .h(px(3.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(p.accent)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left(px(x2_px))
                                        .w(px(w2_px))
                                        .h(px(3.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(p.accent_hover)),
                                )
                        }),
                )
            })
            .when(vw < 1280.0 && self.config.open_repo_tabs.len() > 1, |d| {
                d.child(self.render_repo_tabs_bar(cx))
            })
            .child(self.render_offline_banner(cx));

        if self.repo_path.is_some()
            && (self.status.active_op != ActiveGitOp::None || self.status.has_conflicts)
        {
            root = root.child(self.render_active_op_banner(cx));
        }

        if let Some(lock_age) = self.index_lock_age_secs {
            if self.repo_path.is_some() {
                root = root.child(self.render_index_lock_banner(lock_age, cx));
            }
        }

        root = root.child(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex()
                .flex_col()
                .opacity(if tab_t < 0.99 {
                    0.85 + 0.15 * tab_t
                } else {
                    1.0
                })
                .child(main_body),
        );

        // Brief highlight strip when a refresh finds/updates state
        if refresh_alpha > 0.02 {
            let a = (refresh_alpha * 110.0) as u32;
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(26.0))
                    .left(px(0.0))
                    .w_full()
                    .h(px(2.0))
                    .bg(rgba((p.accent << 8) | a)),
            );
        }

        // Brief fade + slide pill when a file moves between Unstaged <-> Staged
        if let Some((path, to_staged, prog)) = stage_move {
            let op = (1.0 - prog * 0.35).clamp(0.0, 1.0);
            let dy =
                (1.0 - prog) * crate::motion::SLIDE_STAGE_PX * if to_staged { 1.0 } else { -1.0 };
            let col = if to_staged { p.add_fg } else { p.mod_fg };
            let bg = if to_staged { p.add_bg } else { p.mod_bg };
            let verb = if to_staged {
                "↑ Staged"
            } else {
                "↓ Unstaged"
            };
            let short_name = path.rsplit('/').next().unwrap_or(&path).to_string();
            root = root.child(
                div()
                    .absolute()
                    .top(px(164.0 + dy))
                    .left(px(14.0))
                    .opacity(op)
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(R_MD))
                    .bg(rgb(bg))
                    .border_1()
                    .border_color(rgb(col))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(col))
                    .child(format!("{verb} {short_name}")),
            );
        }

        // Brief animated success check after commit
        if let Some(alpha) = commit_ok_alpha {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(38.0))
                    .left(px(16.0))
                    .opacity(alpha)
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(R_MD))
                    .bg(rgb(p.add_bg))
                    .border_1()
                    .border_color(rgb(p.add_fg))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(FONT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.add_fg))
                    .child(icon("icons/check-circle.svg", 13.0, p.add_fg))
                    .child("Committed"),
            );
        }

        if self.show_timings {
            root = root.child(self.render_timing_drawer(cx));
        }

        root = root.child(self.render_status_bar(cx));

        let pop_slide = (1.0 - pop_t) * crate::motion::SLIDE_SMALL_PX;
        match self.popover {
            ActivePopover::Repo => {
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(pop_slide))
                        .opacity(pop_t)
                        .child(self.render_repo_popover(cx)),
                )
            }
            ActivePopover::Branch => {
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(pop_slide))
                        .opacity(pop_t)
                        .child(self.render_branch_popover(cx)),
                )
            }
            ActivePopover::SyncMenu => {
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(pop_slide))
                        .opacity(pop_t)
                        .child(self.render_sync_menu_popover(cx)),
                )
            }
            ActivePopover::Tools => {
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(pop_slide))
                        .opacity(pop_t)
                        .child(self.render_tools_popover(cx)),
                )
            }
            ActivePopover::Ai => {
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(pop_slide))
                        .opacity(pop_t)
                        .child(self.render_ai_menu_popover(cx)),
                )
            }
            ActivePopover::None => {}
        }

        if self.commit_ctx_menu.is_some() {
            root = root.child(self.render_commit_context_menu(cx));
        }

        if self.ctx_menu.is_some() {
            root = root.child(self.render_ctx_menu(cx));
        }

        if self.modal.is_some() {
            if matches!(self.modal, Some(Modal::Settings)) {
                root = root.child(self.render_settings_dialog(window, cx));
            } else {
                let mod_slide = (1.0 - mod_t) * crate::motion::SLIDE_MODAL_PX;
                root = root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .pt(px(mod_slide))
                        .opacity(mod_t)
                        .child(self.render_modal(window, cx)),
                );
            }
        }

        #[cfg(debug_assertions)]
        if let Ok(cat_s) = std::env::var("OXIDE_PREVIEW_SETTINGS") {
            let cat = match cat_s.as_str() {
                "git" => SettingsCategory::Git,
                "network" => SettingsCategory::Network,
                "danger" => SettingsCategory::DangerZone,
                _ => SettingsCategory::General,
            };
            let dp = match std::env::var("OXIDE_PREVIEW_THEME").as_deref() {
                Ok("light") => Palette::light(),
                _ => Palette::dark(),
            };
            root = root.child(self.render_settings_dialog_with(cat, &dp, window, cx));
        }

        #[cfg(debug_assertions)]
        if let Ok(kind_s) = std::env::var("OXIDE_PREVIEW_DIALOG") {
            let dp = match std::env::var("OXIDE_PREVIEW_THEME").as_deref() {
                Ok("light") => Palette::light(),
                _ => Palette::dark(),
            };
            let vh: f32 = window.bounds().size.height.into();
            let max_h = (vh - 48.0).max(280.0);
            let el = match kind_s.as_str() {
                "confirm" => crate::dialog::render_dialog_shell_with_focus(
                    crate::dialog::DialogShellProps {
                        size: crate::dialog::DialogSize::Small,
                        kind: crate::dialog::DialogKind::Confirm,
                        icon_path: "icons/trash.svg",
                        icon_color: dp.del_fg,
                        title: "Reset branch to commit?".into(),
                        description: Some("Hard reset moves 'main' back to c7337c2 and discards the uncommitted changes listed below.".into()),
                        primary_tone: crate::dialog::DialogTone::Destructive,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: Some("Don't ask again for clean resets".into()),
                        remember_checked: false,
                        safe_label: "Keep current changes".into(),
                        primary_label: Some("Reset hard".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        crate::dialog::dialog_affected_items_box(
                            &[
                                "M  crates/oxide-app/src/app.rs  (+42 / -11)".to_string(),
                                "M  crates/oxide-app/src/dialog.rs  (+298 / -0)".to_string(),
                                "?  docs/notes.md  (untracked)".to_string(),
                            ],
                            &dp,
                        ),
                    ],
                    &dp,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    |_, _| {},
                    |_, _| {},
                    |_, _| {},
                    Some(Box::new(|_, _| {})),
                ),
                "form" => crate::dialog::render_dialog_shell_with_focus(
                    crate::dialog::DialogShellProps {
                        size: crate::dialog::DialogSize::Medium,
                        kind: crate::dialog::DialogKind::Form,
                        icon_path: "icons/branch.svg",
                        icon_color: dp.accent,
                        title: "Create branch".into(),
                        description: Some("Creates a new local branch from 'main' and switches to it immediately.".into()),
                        primary_tone: crate::dialog::DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Create branch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        crate::dialog::dialog_field_row(
                            "Branch name",
                            div().h(px(32.0)).px(px(10.0)).rounded(px(R_MD)).bg(rgb(dp.bg_input)).border_1().border_color(rgb(dp.del_fg))
                                .flex().items_center().text_size(px(FONT_XS)).text_color(rgb(dp.text_pri)).child("feat/my branch").into_any_element(),
                            Some("Branch names cannot contain spaces. Try 'feat/my-branch'."),
                            &dp,
                        ),
                        crate::dialog::dialog_field_row(
                            "Starting point",
                            div().h(px(32.0)).px(px(10.0)).rounded(px(R_MD)).bg(rgb(dp.bg_input)).border_1().border_color(rgb(dp.border))
                                .flex().items_center().text_size(px(FONT_XS)).text_color(rgb(dp.text_pri)).child("main (10befbf)").into_any_element(),
                            None,
                            &dp,
                        ),
                    ],
                    &dp,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    |_, _| {},
                    |_, _| {},
                    |_, _| {},
                    None,
                ),
                "picker" => crate::dialog::render_dialog_shell_with_focus(
                    crate::dialog::DialogShellProps {
                        size: crate::dialog::DialogSize::Medium,
                        kind: crate::dialog::DialogKind::Picker,
                        icon_path: "icons/branch.svg",
                        icon_color: dp.accent,
                        title: "Switch branch".into(),
                        description: Some("Choose a local or remote branch to check out. Recent branches appear first.".into()),
                        primary_tone: crate::dialog::DialogTone::Primary,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel".into(),
                        primary_label: Some("Switch branch".into()),
                        primary_enabled: true,
                        extra_footer_left: None,
                    },
                    vec![
                        div().h(px(32.0)).px(px(10.0)).rounded(px(R_MD)).bg(rgb(dp.bg_input)).border_1().border_color(rgb(dp.accent))
                            .flex().items_center().gap(px(6.0)).text_size(px(FONT_XS)).text_color(rgb(dp.text_muted))
                            .child(icon("icons/search.svg", 12.0, dp.text_muted))
                            .child("Filter branches…").into_any_element(),
                        div().rounded(px(R_MD)).border_1().border_color(rgb(dp.border_subtle)).bg(rgb(dp.bg_panel)).overflow_hidden()
                            .flex().flex_col()
                            .children([
                                ("main", "current · origin/main", true),
                                ("feat/dialog-system", "local · 1 commit ahead", false),
                                ("fix/post-merge-fetch-and-hint-toast", "origin · merged", false),
                                ("fix/merge-pr-modal-guards", "origin · merged", false),
                                ("origin/v1.0-release", "remote tracking", false),
                            ].into_iter().enumerate().map(|(ix, (name, sub, active))| {
                                div().id(("dpk", ix)).h(px(36.0)).px(px(10.0))
                                    .bg(rgb(if active { dp.accent_bg } else { dp.bg_panel }))
                                    .border_b_1().border_color(rgb(dp.border_subtle))
                                    .flex().items_center().justify_between().gap(px(8.0))
                                    .child(div().flex().items_center().gap(px(6.0))
                                        .child(icon("icons/branch.svg", 12.0, if active { dp.accent } else { dp.text_muted }))
                                        .child(div().text_size(px(FONT_XS)).font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).text_color(rgb(if active { dp.accent } else { dp.text_pri })).child(name)))
                                    .child(div().text_size(px(10.5)).text_color(rgb(dp.text_muted)).child(sub))
                            })).into_any_element(),
                    ],
                    &dp,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    |_, _| {},
                    |_, _| {},
                    |_, _| {},
                    None,
                ),
                "progress" => crate::dialog::render_dialog_shell_with_focus(
                    crate::dialog::DialogShellProps {
                        size: crate::dialog::DialogSize::Small,
                        kind: crate::dialog::DialogKind::Progress,
                        icon_path: "icons/download.svg",
                        icon_color: dp.accent,
                        title: "Cloning repository".into(),
                        description: Some("Downloading repository objects from GitHub. This dialog closes automatically when cloning finishes.".into()),
                        primary_tone: crate::dialog::DialogTone::Neutral,
                        motion_t: 1.0,
                        max_height_px: max_h,
                        remember_label: None,
                        remember_checked: false,
                        safe_label: "Cancel clone".into(),
                        primary_label: None,
                        primary_enabled: false,
                        extra_footer_left: None,
                    },
                    vec![
                        crate::dialog::dialog_progress_section(
                            0.64,
                            "Receiving objects (12,480 / 19,500)",
                            "https://github.com/Surajsinghpawar/oxide-git-v2.git → F:/Project/Desktop/",
                            &dp,
                        ),
                    ],
                    &dp,
                    Some(&self.dlg_safe_focus),
                    Some(&self.dlg_primary_focus),
                    |_, _| {},
                    |_, _| {},
                    |_, _| {},
                    None,
                ),
                _ => div().into_any_element(),
            };
            root = root.child(el);
        }

        if !self.toast_stack.is_empty() {
            root = root.child(self.render_toast(cx));
        }

        if self.tooltip_active.is_some()
            && self.modal.is_none()
            && self.popover == ActivePopover::None
            && self.ctx_menu.is_none()
            && self.commit_ctx_menu.is_none()
            && self.config.tooltip_mode != TooltipMode::Off
        {
            root = root.child(self.render_smart_tooltip());
        }

        root
    }
}

/// Compares two repository paths consistently across Windows separator/case/verbatim differences.
fn same_repo_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    let norm = |p: &std::path::Path| -> String {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.strip_prefix("//?/").unwrap_or(&s).trim_end_matches('/');
        if cfg!(target_os = "windows") {
            s.to_ascii_lowercase()
        } else {
            s.to_string()
        }
    };
    norm(a) == norm(b)
}

/// Ensures `active_norm` is always within the first `max_visible` inline tabs.
/// When it is already visible, keeps tab positions stable; when it is at index >= `max_visible`,
/// moves it into the last visible slot (replacing the oldest visible tab in the inline strip).
fn promote_active_repo_tab(tabs: &mut Vec<String>, active_norm: &str, max_visible: usize) {
    if max_visible == 0 {
        return;
    }
    let Some(pos) = tabs
        .iter()
        .position(|t| t.replace('\\', "/").to_lowercase() == active_norm)
    else {
        return;
    };
    if pos < max_visible {
        return;
    }
    let active = tabs.remove(pos);
    let insert_at = max_visible.saturating_sub(1).min(tabs.len());
    tabs.insert(insert_at, active);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MdLineKind {
    Heading,
    Bullet,
    Text,
}

fn strip_inline_md(s: &str) -> String {
    let mut out = s.replace("**", "").replace('`', "");
    // Trim symmetric single-asterisk emphasis around simple words without breaking `a * b`.
    while let Some(start) = out.find('*') {
        let rest = &out[start + 1..];
        let Some(end_rel) = rest.find('*') else { break };
        if end_rel == 0 || rest.starts_with(' ') {
            break;
        }
        let inner = rest[..end_rel].to_string();
        let before = out[..start].to_string();
        let after = rest[end_rel + 1..].to_string();
        out = format!("{before}{inner}{after}");
    }
    out
}

fn parse_simple_md_lines(raw: &str) -> Vec<(MdLineKind, String)> {
    let mut out = Vec::new();
    for line in raw.lines().take(12) {
        let t = line.trim();
        if t.is_empty() || t.starts_with("```") {
            continue;
        }
        if let Some(rest) = t
            .strip_prefix("### ")
            .or_else(|| t.strip_prefix("## "))
            .or_else(|| t.strip_prefix("# "))
        {
            out.push((MdLineKind::Heading, strip_inline_md(rest.trim())));
        } else if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            out.push((MdLineKind::Bullet, strip_inline_md(rest.trim())));
        } else {
            out.push((MdLineKind::Text, strip_inline_md(t)));
        }
    }
    out
}

fn render_simple_markdown_preview(raw: &str, p: &Palette) -> Vec<gpui::AnyElement> {
    parse_simple_md_lines(raw)
        .into_iter()
        .map(|(kind, text)| match kind {
            MdLineKind::Heading => div()
                .pt(px(2.0))
                .text_size(px(FONT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text_pri))
                .whitespace_normal()
                .child(text)
                .into_any_element(),
            MdLineKind::Bullet => div()
                .pl(px(8.0))
                .flex()
                .items_start()
                .gap(px(5.0))
                .text_size(px(FONT_XS))
                .text_color(rgb(p.text_sec))
                .child(div().text_color(rgb(p.text_muted)).child("•"))
                .child(div().flex_1().min_w_0().whitespace_normal().child(text))
                .into_any_element(),
            MdLineKind::Text => div()
                .text_size(px(FONT_XS))
                .text_color(rgb(p.text_sec))
                .whitespace_normal()
                .child(text)
                .into_any_element(),
        })
        .collect()
}

/// Matches genuine Git merge/rebase/cherry-pick conflict messages without false-triggering
/// on unrelated error text that merely mentions a filename containing "conflict" (e.g.
/// `conflict_radar.rs`).
fn is_merge_conflict_error(err: &str) -> bool {
    let low = err.to_ascii_lowercase();
    low.contains("merge conflict")
        || low.contains("unresolved conflict")
        || low.contains("unmerged files")
        || low.contains("fix conflicts and then commit")
        || low.contains("automatic merge failed")
        || low.contains("conflict (content)")
        || low.contains("conflict (add/add)")
        || low.contains("conflict (modify/delete)")
        || low.contains("conflict (rename/")
        || low.contains("could not apply ")
}

#[cfg(test)]
mod pr_markdown_tests {
    use super::*;

    #[test]
    fn parses_headings_bullets_and_inline_markdown() {
        let raw = "### Summary\nImproves *conflict* UI with **bold** and `code`.\n\n- **First** item\n* Second item\n";
        let lines = parse_simple_md_lines(raw);
        assert_eq!(lines[0], (MdLineKind::Heading, "Summary".to_string()));
        assert_eq!(
            lines[1],
            (
                MdLineKind::Text,
                "Improves conflict UI with bold and code.".to_string()
            )
        );
        assert_eq!(lines[2], (MdLineKind::Bullet, "First item".to_string()));
        assert_eq!(lines[3], (MdLineKind::Bullet, "Second item".to_string()));
    }

    #[test]
    fn repo_tab_promotion_keeps_active_visible() {
        let mut tabs = vec![
            "F:\\a".to_string(),
            "F:\\b".to_string(),
            "F:\\c".to_string(),
            "F:\\d".to_string(),
        ];
        // Already visible tab stays put.
        promote_active_repo_tab(&mut tabs, "f:/b", 3);
        assert_eq!(tabs, vec!["F:\\a", "F:\\b", "F:\\c", "F:\\d"]);

        // 4th tab replaces the last visible slot so it shows immediately in the title bar.
        promote_active_repo_tab(&mut tabs, "f:/d", 3);
        assert_eq!(tabs, vec!["F:\\a", "F:\\b", "F:\\d", "F:\\c"]);
    }

    #[test]
    fn no_sync_git_inside_branch_diff_render() {
        let src = include_str!("app.rs");
        let start = src
            .find("Modal::BranchDiff { base, head } => {")
            .expect("BranchDiff arm exists");
        let end = src[start..]
            .find("Modal::AiAsk {")
            .map(|rel| start + rel)
            .expect("following modal arm exists");
        let body = &src[start..end];
        assert!(
            !body.contains("fetch_commit_subjects_between"),
            "PERF-01: Modal::BranchDiff must not call fetch_commit_subjects_between during render"
        );
        assert!(
            !body.contains("list_changed_paths_between"),
            "PERF-01: Modal::BranchDiff must not call list_changed_paths_between during render"
        );
    }

    #[test]
    fn ai_gate_enforces_cloud_consent() {
        let src = include_str!("app.rs");
        let start = src
            .find("fn ensure_ai_ready_or_prompt(")
            .expect("ensure_ai_ready_or_prompt exists");
        let end = src[start..]
            .find("fn is_ai_menu_visible(")
            .map(|rel| start + rel)
            .expect("is_ai_menu_visible exists");
        let body = &src[start..end];
        assert!(
            body.contains("needs_cloud_consent()"),
            "AI-04: ensure_ai_ready_or_prompt must enforce needs_cloud_consent()"
        );
    }

    #[test]
    fn perf_03_window_resize_debounces_config_save() {
        let src = include_str!("app.rs");
        let idx = src
            .find("self.config.window_width = vw.round();")
            .expect("window resize handler exists");
        let slice = &src[idx..idx + 350];
        assert!(
            !slice.contains("self.config.save();"),
            "PERF-03: render() must not call self.config.save() synchronously on resize/move"
        );
        assert!(slice.contains("config_dirty_since"));
    }

    #[test]
    fn race_01_write_actions_serialize_with_lock_and_counter() {
        let src = include_str!("app.rs");
        let start = src
            .find("fn run_write_action_optimistic(")
            .expect("run_write_action_optimistic exists");
        let body = &src[start..start + 950];
        assert!(body.contains("in_flight_writes += 1"));
        assert!(body.contains("self.write_lock.clone()"));
        assert!(body.contains("lock.lock()"));
    }

    #[test]
    fn race_02_snapshot_rejects_stale_repo_path() {
        assert!(same_repo_path(
            std::path::Path::new(r"F:\Repos\App"),
            std::path::Path::new(r"\\?\f:/repos/app/")
        ));
        assert!(!same_repo_path(
            std::path::Path::new(r"F:\Repos\AppA"),
            std::path::Path::new(r"F:\Repos\AppB")
        ));
        let src = include_str!("app.rs");
        let start = src
            .find("WorkerEvent::Snapshot(path, res, ms) => {")
            .expect("Snapshot handler exists");
        assert!(src[start..start + 450].contains("same_repo_path(cur, &path)"));
    }

    #[test]
    fn data_03_bulk_destructive_actions_require_confirm_modal() {
        let src = include_str!("app.rs");
        for id in ["st_sel_drp", "tg_sel_del", "cp_upd_tgt"] {
            let pos = src.find(&format!("\"{id}\"")).expect(id);
            let slice = &src[pos..pos + 900];
            assert!(
                slice.contains("ConfirmBulkAction"),
                "DATA-03: {id} must open Modal::ConfirmBulkAction before mutating"
            );
        }
    }

    #[test]
    fn perf_02_render_removes_sync_file_read_and_lock_checks() {
        let src = include_str!("app.rs");
        let needle_cp = concat!("git_ops::", "has_cherry_pick_in_progress(");
        let needle_lock = concat!(
            "let lock_age = self.repo_path.as_ref().and_then(|r| ",
            "git_ops::detect_index_lock(r))"
        );
        let needle_read = concat!(
            "let txt = std::fs::",
            "read_to_string(repo.join(&sel.path))"
        );
        assert!(!src.contains(needle_cp));
        assert!(!src.contains(needle_lock));
        assert!(!src.contains(needle_read));
    }

    #[test]
    fn perf_04_pr_comments_indexed_and_wrapped_diff_capped() {
        let src = include_str!("app.rs");
        let chg_src = include_str!("changes_view_impl.rs");
        assert!(src.contains("let mut cmts_by_line: HashMap<u32, Vec<_>> = HashMap::new();"));
        assert!(chg_src.contains("self.diff_rows.iter().take(2500).cloned().collect()"));
    }

    #[test]
    fn merge_conflict_detector_ignores_conflict_filenames() {
        assert!(!is_merge_conflict_error(
            "error: cannot spawn : No such file or directory fatal: external diff died, stopping at crates/oxide-core/src/conflict_radar.rs"
        ));
        assert!(!is_merge_conflict_error("Failed opening conflict_radar.rs"));
        assert!(is_merge_conflict_error(
            "CONFLICT (content): Merge conflict in src/main.rs\nAutomatic merge failed; fix conflicts and then commit the result."
        ));
        assert!(is_merge_conflict_error(
            "error: Committing is not possible because you have unmerged files."
        ));
        assert!(is_merge_conflict_error(
            "fatal: Exiting because of an unresolved conflict."
        ));
    }
}
