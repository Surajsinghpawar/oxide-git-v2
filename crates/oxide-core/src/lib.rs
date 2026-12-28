pub mod accounts;
pub mod ai;
pub mod config;
pub mod conflict_radar;
pub mod error;
pub mod git_ops;
pub mod github;
pub mod graph;
pub mod highlight;
pub mod mem;
pub mod models;
pub mod service;
pub mod timing;
pub mod updater;
pub mod watcher;

pub use accounts::{DetectedIdentity, GitAccount};
pub use ai::{AiConfig, AiProviderKind, AiReply, LocalAiProbe};
pub use config::{AccentColor, AppConfig, CoAuthor, CustomCommand, UiMode, Workspace};
pub use error::{OxideError, OxideResult};
pub use github::GitHubRemote;
pub use graph::{GraphEdge, GraphRow, compute_graph};
pub use highlight::{
    HighlightSpan, Lang, TokenKind, split_display_path, tokenize_line, word_diff_ranges,
};
pub use models::{
    ActiveGitOp, BlameLine, BranchInfo, CommitDetail, CommitFileStat, CommitRow, ConflictBlock,
    ConflictDiagnosis, ConflictFile, ConflictKind, ConflictRecommendation, DiffLine, DiffLineKind,
    FileDiff, FileEntry, FileStatusKind, RefBadge, RefBadgeKind, ReflogEntry, RemoteInfo,
    RepoSnapshot, RepoStatus, StashEntry, SubmoduleInfo, TagInfo, UndoneCommit, WorktreeInfo,
    author_avatar, branch_sort_key, format_count, format_full_date, format_local_date,
    format_relative_time, repo_has_remote,
};
pub use timing::{TimingEntry, TimingLog, TimingScope};
pub use watcher::{RepoWatcher, WatchUpdate, start_repo_watcher};
