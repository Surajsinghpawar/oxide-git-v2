pub mod accounts;
pub mod ai;
pub mod config;
pub mod git_ops;
pub mod github;
pub mod graph;
pub mod highlight;
pub mod mem;
pub mod models;
pub mod service;
pub mod timing;
pub mod watcher;

pub use accounts::{DetectedIdentity, GitAccount};
pub use ai::{AiConfig, AiProviderKind, AiReply, LocalAiProbe};
pub use config::{AppConfig, CoAuthor, UiMode, Workspace};
pub use github::GitHubRemote;
pub use graph::{compute_graph, GraphEdge, GraphRow};
pub use models::{
    author_avatar, branch_sort_key, format_count, format_full_date, format_local_date,
    format_relative_time, repo_has_remote, ActiveGitOp, BlameLine, BranchInfo, CommitDetail,
    CommitFileStat, CommitRow, ConflictBlock, ConflictDiagnosis, ConflictFile, ConflictKind,
    ConflictRecommendation, DiffLine, DiffLineKind, FileDiff,
    FileEntry, FileStatusKind, RefBadge, RefBadgeKind, ReflogEntry, RemoteInfo, RepoSnapshot,
    RepoStatus, StashEntry, SubmoduleInfo, TagInfo, UndoneCommit, WorktreeInfo,
};
pub use highlight::{split_display_path, tokenize_line, word_diff_ranges, HighlightSpan, Lang, TokenKind};
pub use timing::{TimingEntry, TimingLog, TimingScope};
pub use watcher::{start_repo_watcher, RepoWatcher, WatchUpdate};
