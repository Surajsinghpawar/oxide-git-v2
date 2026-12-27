use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileStatusKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Conflict,
}

impl FileStatusKind {
    pub fn from_char(c: char) -> Self {
        match c {
            'A' => Self::Added,
            'D' => Self::Deleted,
            'R' | 'C' => Self::Renamed,
            '?' => Self::Untracked,
            'U' => Self::Conflict,
            _ => Self::Modified,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Untracked => "?",
            Self::Conflict => "U",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Modified => "Modified",
            Self::Added => "Added",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
            Self::Untracked => "Untracked",
            Self::Conflict => "Conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub status: FileStatusKind,
    pub staged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveGitOp {
    #[default]
    None,
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl ActiveGitOp {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Merge => "Merge in progress",
            Self::Rebase => "Rebase in progress",
            Self::CherryPick => "Cherry-pick in progress",
            Self::Revert => "Revert in progress",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepoStatus {
    pub branch: String,
    pub head_oid: String,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<FileEntry>,
    pub unstaged: Vec<FileEntry>,
    pub has_conflicts: bool,
    pub active_op: ActiveGitOp,
}

impl RepoStatus {
    pub fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len()
    }
}

#[derive(Debug, Clone)]
pub struct BranchInfo {
    pub name: String,
    pub is_current: bool,
    pub is_remote: bool,
}

#[derive(Debug, Clone)]
pub struct RemoteInfo {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct StashEntry {
    pub reference: String,
    pub relative_date: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct TagInfo {
    pub name: String,
    pub oid: String,
    pub short_oid: String,
    pub is_annotated: bool,
    pub date: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct WorktreeInfo {
    pub path: String,
    pub branch: String,
    pub head: String,
    pub is_main: bool,
}

#[derive(Debug, Clone)]
pub struct ReflogEntry {
    pub hash: String,
    pub short_hash: String,
    pub selector: String,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone)]
pub struct ConflictBlock {
    pub ours_label: String,
    pub base_label: String,
    pub theirs_label: String,
    pub ours: String,
    pub base: String,
    pub theirs: String,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    BothAddedDifferent,
    BothModified,
    YoursDeletedIncomingChanged,
    IncomingDeletedYoursChanged,
    Identical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictRecommendation {
    Yours,
    Incoming,
    Both,
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDiagnosis {
    pub kind: ConflictKind,
    pub ours_lines: usize,
    pub theirs_lines: usize,
    pub shared_lines: usize,
    pub unique_ours_lines: usize,
    pub unique_theirs_lines: usize,
    pub headline: String,
    pub detail: String,
    pub recommendation: ConflictRecommendation,
}

#[derive(Debug, Clone)]
pub struct ConflictFile {
    pub path: String,
    pub lines: Vec<String>,
    pub blocks: Vec<ConflictBlock>,
}

#[derive(Debug, Clone)]
pub struct UndoneCommit {
    pub hash: String,
    pub parent: String,
    pub summary: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct SubmoduleInfo {
    pub name: String,
    pub state: char,
    pub sha: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Context,
    Add,
    Delete,
    Note,
}

impl DiffLineKind {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Header => "",
            Self::Hunk => "@",
            Self::Context => " ",
            Self::Add => "+",
            Self::Delete => "-",
            Self::Note => "\\",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: u32,
    pub new_line: u32,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct FileDiff {
    pub path: String,
    pub lines: Vec<DiffLine>,
    pub additions: usize,
    pub deletions: usize,
    pub is_binary: bool,
    pub backend: &'static str,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefBadgeKind {
    Head,
    LocalBranch,
    RemoteBranch,
    Tag,
}

#[derive(Debug, Clone)]
pub struct RefBadge {
    pub name: String,
    pub kind: RefBadgeKind,
}

#[derive(Debug, Clone)]
pub struct CommitRow {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub email: String,
    pub timestamp: i64,
    pub relative_time: String,
    pub subject: String,
    pub refs: String,
    pub refs_list: Vec<RefBadge>,
    pub parents: Vec<String>,
    pub parent_count: u8,
}

#[derive(Debug, Clone, Default)]
pub struct CommitDetail {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub body: String,
    pub author: String,
    pub email: String,
    pub timestamp: i64,
    pub full_date: String,
    pub local_date: String,
    pub relative_time: String,
    pub parents: Vec<String>,
    pub files: Vec<CommitFileStat>,
    pub total_additions: usize,
    pub total_deletions: usize,
    pub sig_status: String,
}

#[derive(Debug, Clone)]
pub struct BlameLine {
    pub line_no: usize,
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub date: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CommitFileStat {
    pub path: String,
    pub status: FileStatusKind,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone)]
pub struct RepoSnapshot {
    pub status: RepoStatus,
    pub branches: Vec<BranchInfo>,
    pub remotes: Vec<RemoteInfo>,
    pub stashes: Vec<StashEntry>,
    pub local_name: String,
    pub local_email: String,
}

/// Fast zero-spawn check for whether a local repo path has any configured Git remote (`CLONE` vs `LOCAL`).
pub fn repo_has_remote(path: &std::path::Path) -> bool {
    let cfg = path.join(".git").join("config");
    if let Ok(text) = std::fs::read_to_string(cfg) {
        return text.contains("[remote \"");
    }
    if let Ok(ptr) = std::fs::read_to_string(path.join(".git")) {
        if let Some(dir) = ptr.lines().next().and_then(|l| l.strip_prefix("gitdir:")) {
            let gd = std::path::Path::new(dir.trim());
            let resolved = if gd.is_absolute() {
                gd.to_path_buf()
            } else {
                path.join(gd)
            };
            if let Ok(text) = std::fs::read_to_string(resolved.join("config")) {
                return text.contains("[remote \"");
            }
        }
    }
    false
}

/// Sort key pinning `main` and `master` (including `origin/main`, `origin/master`) at the top.
pub fn branch_sort_key(name: &str) -> (u8, String) {
    let lower = name.to_ascii_lowercase();
    let short = lower.rsplit('/').next().unwrap_or(&lower);
    let rank = if lower == "main" || (short == "main" && lower.matches('/').count() <= 1) {
        0
    } else if lower == "master" || (short == "master" && lower.matches('/').count() <= 1) {
        1
    } else {
        2
    };
    (rank, lower)
}

/// Formats unix epoch seconds into UTC `YYYY-MM-DD HH:MM` (zero external crate).
pub fn format_full_date(epoch_secs: i64) -> String {
    let secs = epoch_secs.max(0) as u64;
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    // Howard Hinnant's civil_from_days algorithm
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{min:02} UTC")
}

/// Formats a count with ASCII comma thousands separators (e.g. `5,000`).
pub fn format_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Formats unix epoch seconds into the machine's local timezone `YYYY-MM-DD HH:MM`.
#[cfg(target_os = "windows")]
pub fn format_local_date(epoch_secs: i64) -> String {
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToLocalFileTime(in_ft: *const FileTime, out_ft: *mut FileTime) -> i32;
        fn FileTimeToSystemTime(ft: *const FileTime, st: *mut SystemTime) -> i32;
    }

    // Windows FILETIME epoch is 1601-01-01 (11,644,473,600 seconds before Unix epoch)
    let Some(unix_100ns) = (epoch_secs.max(0) as u64)
        .checked_add(11_644_473_600)
        .and_then(|s| s.checked_mul(10_000_000))
    else {
        return format_full_date(epoch_secs);
    };
    let in_ft = FileTime {
        low: (unix_100ns & 0xFFFF_FFFF) as u32,
        high: (unix_100ns >> 32) as u32,
    };
    let mut local_ft = FileTime { low: 0, high: 0 };
    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        if FileTimeToLocalFileTime(&in_ft, &mut local_ft) != 0
            && FileTimeToSystemTime(&local_ft, &mut st) != 0
        {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                st.year, st.month, st.day, st.hour, st.minute
            );
        }
    }
    format_full_date(epoch_secs)
}

#[cfg(not(target_os = "windows"))]
pub fn format_local_date(epoch_secs: i64) -> String {
    format_full_date(epoch_secs)
}

/// Returns a deterministic 2-letter avatar initial + hue index for an author name.
pub fn author_avatar(name: &str) -> (String, usize) {
    let mut initials = String::new();
    for part in name.split_whitespace().take(2) {
        if let Some(c) = part.chars().next() {
            initials.push(c.to_ascii_uppercase());
        }
    }
    if initials.is_empty() {
        initials.push('?');
    }
    let mut hash: usize = 5381;
    for b in name.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(b as usize);
    }
    (initials, hash % 8)
}
pub fn format_relative_time(epoch_secs: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(epoch_secs);
    format_relative_time_at(epoch_secs, now)
}

pub fn format_relative_time_at(epoch_secs: i64, now_secs: i64) -> String {
    let diff = (now_secs - epoch_secs).max(0);
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 86_400 * 30 {
        format!("{}d ago", diff / 86_400)
    } else if diff < 86_400 * 365 {
        format!("{}mo ago", diff / (86_400 * 30))
    } else {
        format!("{}y ago", diff / (86_400 * 365))
    }
}
