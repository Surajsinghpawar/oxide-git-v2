use crate::models::{
    ActiveGitOp, BlameLine, BranchInfo, CommitDetail, CommitFileStat, CommitRow, ConflictBlock,
    ConflictDiagnosis, ConflictFile, ConflictKind, ConflictRecommendation, DiffLine, DiffLineKind,
    FileDiff, FileEntry, FileStatusKind, RefBadge, RefBadgeKind, ReflogEntry, RemoteInfo,
    RepoSnapshot, RepoStatus, StashEntry, SubmoduleInfo, TagInfo, UndoneCommit, WorktreeInfo,
    format_full_date, format_local_date, format_relative_time, format_relative_time_at,
};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn git_cmd(repo: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo)
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.pager=cat",
            "-c",
            "core.quotepath=false",
        ])
        .env_remove("GIT_EXTERNAL_DIFF")
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn apply_auth_env(cmd: &mut Command, host: Option<&str>, token: Option<&str>) {
    if let (Some(h), Some(tok)) = (host, token)
        && !h.is_empty()
        && !tok.is_empty()
    {
        let encoded = base64_encode(format!("x-access-token:{tok}").as_bytes());
        let clean = crate::github::normalize_host(h);
        cmd.env("GIT_CONFIG_COUNT", "3")
            .env("GIT_CONFIG_KEY_0", "credential.helper")
            .env("GIT_CONFIG_VALUE_0", "")
            .env(
                "GIT_CONFIG_KEY_1",
                format!("credential.https://{clean}.helper"),
            )
            .env("GIT_CONFIG_VALUE_1", "")
            .env(
                "GIT_CONFIG_KEY_2",
                format!("http.https://{clean}/.extraheader"),
            )
            .env(
                "GIT_CONFIG_VALUE_2",
                format!("AUTHORIZATION: basic {encoded}"),
            );
    }
}

/// Injects `--no-ext-diff` on diff-producing git subcommands so untrusted `diff.external`
/// config or `GIT_EXTERNAL_DIFF` cannot execute — without passing `-c diff.external=`, which
/// breaks Git for Windows with `error: cannot spawn : No such file or directory`.
fn args_with_no_ext_diff<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let mut out = Vec::with_capacity(args.len() + 1);
    let insert_at = match (args.first().copied(), args.get(1).copied()) {
        (Some("diff" | "diff-tree" | "diff-files" | "diff-index" | "show"), _) => Some(1),
        (Some("stash"), Some("show")) => Some(2),
        (Some("log"), _) if args.iter().any(|a| *a == "-p" || *a == "--patch") => Some(1),
        _ => None,
    };
    if let Some(pos) = insert_at
        && !args.contains(&"--no-ext-diff")
    {
        out.extend_from_slice(&args[..pos]);
        out.push("--no-ext-diff");
        out.extend_from_slice(&args[pos..]);
    } else {
        out.extend_from_slice(args);
    }
    out
}

pub fn run_git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let safe_args = args_with_no_ext_diff(args);
    let out = git_cmd(repo)
        .args(&safe_args)
        .output()
        .map_err(|e| format!("Failed executing git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        Err(if msg.is_empty() {
            format!("git {:?} exited with {}", args, out.status)
        } else {
            msg
        })
    }
}

pub fn run_git_bytes(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let safe_args = args_with_no_ext_diff(args);
    let out = git_cmd(repo)
        .args(&safe_args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn run_git_auth(
    repo: &Path,
    args: &[&str],
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<String, String> {
    let mut cmd = git_cmd(repo);
    cmd.args(args);
    if auth_token.is_some() {
        apply_auth_env(&mut cmd, auth_host, auth_token);
    } else if allow_prompt {
        cmd.env_remove("GCM_INTERACTIVE");
        cmd.env_remove("GIT_TERMINAL_PROMPT");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed executing git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        Err(if msg.is_empty() {
            format!("git {:?} exited with {}", args, out.status)
        } else {
            msg
        })
    }
}

pub fn discover_repo_root(path: &Path) -> Result<PathBuf, String> {
    let out = run_git(path, &["rev-parse", "--show-toplevel"])?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        Err("Not a Git repository".to_string())
    } else {
        Ok(PathBuf::from(trimmed))
    }
}

/// Resolves the actual gitdir path without spawning `git rev-parse` (~0.02 ms vs ~90 ms).
/// Supports standard `.git/` directories as well as linked worktree/submodule `.git` files
/// containing `gitdir: <path>`.
pub fn resolve_git_dir(repo: &Path) -> PathBuf {
    let dot_git = repo.join(".git");
    if dot_git.is_dir() {
        return dot_git;
    }
    if dot_git.is_file()
        && let Ok(content) = std::fs::read_to_string(&dot_git)
        && let Some(rest) = content
            .lines()
            .find_map(|l| l.trim().strip_prefix("gitdir:"))
    {
        let p = PathBuf::from(rest.trim());
        return if p.is_absolute() { p } else { repo.join(p) };
    }
    dot_git
}

pub fn detect_active_op(repo: &Path) -> ActiveGitOp {
    let git_dir = resolve_git_dir(repo);
    if git_dir.join("MERGE_HEAD").exists() {
        ActiveGitOp::Merge
    } else if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        ActiveGitOp::Rebase
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        ActiveGitOp::CherryPick
    } else if git_dir.join("REVERT_HEAD").exists() {
        ActiveGitOp::Revert
    } else {
        ActiveGitOp::None
    }
}

// ============================================================================
// STATUS: Fastest backend = git CLI for full (213ms on 100k), gix for incremental (62ms)
// ============================================================================

pub fn parse_status_porcelain_v2_z(bytes: &[u8]) -> RepoStatus {
    let mut status = RepoStatus::default();
    let mut iter = bytes.split(|&b| b == 0);
    while let Some(rec) = iter.next() {
        if rec.is_empty() {
            continue;
        }
        let s = String::from_utf8_lossy(rec);
        if let Some(rest) = s.strip_prefix("# branch.oid ") {
            if rest != "(initial)" {
                status.head_oid = rest.to_string();
            }
        } else if let Some(rest) = s.strip_prefix("# branch.head ") {
            status.branch = rest.to_string();
        } else if let Some(rest) = s.strip_prefix("# branch.upstream ") {
            status.upstream = Some(rest.to_string());
        } else if let Some(rest) = s.strip_prefix("# branch.ab ") {
            for tok in rest.split_whitespace() {
                if let Some(a) = tok.strip_prefix('+') {
                    status.ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = tok.strip_prefix('-') {
                    status.behind = b.parse().unwrap_or(0);
                }
            }
        } else if rec[0] == b'1' {
            let mut parts = s.splitn(9, ' ');
            let _ = parts.next();
            let xy = parts.next().unwrap_or("..");
            for _ in 0..6 {
                let _ = parts.next();
            }
            let path = parts.next().unwrap_or("").to_string();
            let mut chars = xy.chars();
            let x = chars.next().unwrap_or('.');
            let y = chars.next().unwrap_or('.');
            if x != '.' {
                status.staged.push(FileEntry {
                    path: path.clone(),
                    status: FileStatusKind::from_char(x),
                    staged: true,
                });
            }
            if y != '.' {
                status.unstaged.push(FileEntry {
                    path,
                    status: FileStatusKind::from_char(y),
                    staged: false,
                });
            }
        } else if rec[0] == b'2' {
            let mut parts = s.splitn(10, ' ');
            let _ = parts.next();
            let xy = parts.next().unwrap_or("..");
            for _ in 0..7 {
                let _ = parts.next();
            }
            let path = parts.next().unwrap_or("").to_string();
            let _orig = iter.next();
            let mut chars = xy.chars();
            let x = chars.next().unwrap_or('.');
            let y = chars.next().unwrap_or('.');
            if x != '.' {
                status.staged.push(FileEntry {
                    path: path.clone(),
                    status: FileStatusKind::from_char(x),
                    staged: true,
                });
            }
            if y != '.' {
                status.unstaged.push(FileEntry {
                    path,
                    status: FileStatusKind::from_char(y),
                    staged: false,
                });
            }
        } else if rec[0] == b'u' {
            if let Some(path) = s.splitn(11, ' ').nth(10) {
                status.has_conflicts = true;
                status.unstaged.push(FileEntry {
                    path: path.to_string(),
                    status: FileStatusKind::Conflict,
                    staged: false,
                });
            }
        } else if let Some(path) = s.strip_prefix("? ") {
            status.unstaged.push(FileEntry {
                path: path.to_string(),
                status: FileStatusKind::Untracked,
                staged: false,
            });
        }
    }
    if status.branch.is_empty() {
        status.branch = "HEAD".to_string();
    }
    status
}

/// Full repository status via `git` CLI (`--porcelain=v2 -z -uall`, `core.fsmonitor=false`).
/// Measured fastest backend for full status on 100k-file repos (212.9 ms).
pub fn fetch_status_full(repo: &Path) -> Result<RepoStatus, String> {
    let bytes = run_git_bytes(
        repo,
        &[
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "-uall",
        ],
    )?;
    let mut status = parse_status_porcelain_v2_z(&bytes);
    status.active_op = detect_active_op(repo);
    Ok(status)
}

struct CachedIncrementalRepo {
    repo_path: PathBuf,
    index_mtime: Option<SystemTime>,
    index_len: u64,
    head_oid: Option<gix::ObjectId>,
    ts_repo: gix::ThreadSafeRepository,
    index: gix::index::File,
}

static INCR_CACHE: OnceLock<Mutex<Option<CachedIncrementalRepo>>> = OnceLock::new();

fn stat_file_sig(path: &Path) -> (Option<SystemTime>, u64) {
    match std::fs::metadata(path) {
        Ok(m) => (m.modified().ok(), m.len()),
        Err(_) => (None, 0),
    }
}

/// Incremental path-scoped status via `gix` 0.91.
/// Caches the parsed `.git/index` keyed by `(repo_path, mtime, len, HEAD)` and checks
/// only the requested paths via direct index/HEAD-tree lookup + `fs::symlink_metadata`,
/// avoiding full 100k-file dirwalks on every file-watcher event.
pub fn fetch_status_incremental_gix(
    repo: &Path,
    paths: &[String],
) -> Result<(Vec<FileEntry>, Vec<FileEntry>), String> {
    if paths.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let normalized: Vec<String> = paths
        .iter()
        .map(|p| p.replace('\\', "/").trim_start_matches('/').to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if normalized.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    // For large bursts, fall back to gix's full pathspec status walker.
    if normalized.len() > 64 {
        let r = gix::open(repo).map_err(|e| e.to_string())?;
        let platform = r
            .status(gix::progress::Discard)
            .map_err(|e| e.to_string())?
            .untracked_files(gix::status::UntrackedFiles::Files);
        let patterns: Vec<gix::bstr::BString> = normalized
            .iter()
            .map(|p| gix::bstr::BString::from(p.as_str()))
            .collect();
        let iter = platform.into_iter(patterns).map_err(|e| e.to_string())?;
        let mut staged = Vec::new();
        let mut unstaged = Vec::new();
        for item in iter {
            let item = item.map_err(|e| e.to_string())?;
            let path = item.location().to_string().replace('\\', "/");
            match item {
                gix::status::Item::IndexWorktree(iw) => {
                    let kind = match iw {
                        gix::status::index_worktree::Item::DirectoryContents { .. } => {
                            FileStatusKind::Untracked
                        }
                        gix::status::index_worktree::Item::Rewrite { .. } => {
                            FileStatusKind::Renamed
                        }
                        gix::status::index_worktree::Item::Modification { .. } => {
                            FileStatusKind::Modified
                        }
                    };
                    unstaged.push(FileEntry {
                        path,
                        status: kind,
                        staged: false,
                    });
                }
                gix::status::Item::TreeIndex(_) => {
                    staged.push(FileEntry {
                        path,
                        status: FileStatusKind::Modified,
                        staged: true,
                    });
                }
            }
        }
        return Ok((staged, unstaged));
    }

    let cache_mutex = INCR_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache_mutex.lock().unwrap_or_else(|e| e.into_inner());

    let idx_path = resolve_git_dir(repo).join("index");
    let (cur_mtime, cur_len) = stat_file_sig(&idx_path);
    let need_reload = match guard.as_ref() {
        Some(c) => {
            c.repo_path != repo
                || c.index_mtime != cur_mtime
                || c.index_len != cur_len
                || cur_mtime.is_none()
        }
        None => true,
    };

    if need_reload {
        let r = gix::open(repo).map_err(|e| e.to_string())?;
        let actual_idx = r.index_path();
        let (m, l) = stat_file_sig(&actual_idx);
        let idx_file = match r.open_index() {
            Ok(i) => gix::index::File::clone(&i),
            Err(e) => return Err(e.to_string()),
        };
        let head_oid = r.head_id().ok().map(|id| id.detach());
        *guard = Some(CachedIncrementalRepo {
            repo_path: repo.to_path_buf(),
            index_mtime: m,
            index_len: l,
            head_oid,
            ts_repo: r.into_sync(),
            index: idx_file,
        });
    }

    let cached = guard.as_ref().unwrap();
    let r = cached.ts_repo.to_thread_local();
    // Refresh head_oid cheaply if HEAD moved (e.g. commit/checkout without index touch).
    let head_oid = r.head_id().ok().map(|id| id.detach());
    let head_tree = head_oid
        .and_then(|oid| r.find_commit(oid).ok())
        .and_then(|c| c.tree().ok());
    let index = &cached.index;
    let hash_kind = r.object_hash();
    let _ = cached.head_oid;

    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked_candidates = Vec::new();

    for path in &normalized {
        let bpath = gix::bstr::BStr::new(path.as_bytes());
        let idx_entry = index.entry_by_path(bpath);
        let head_entry_oid = head_tree
            .as_ref()
            .and_then(|t| t.lookup_entry_by_path(path).ok().flatten())
            .map(|e| e.id().detach());

        // 1. Staged check (index vs HEAD tree)
        match (idx_entry, head_entry_oid) {
            (Some(e), Some(h_oid)) => {
                if e.id != h_oid {
                    staged.push(FileEntry {
                        path: path.clone(),
                        status: FileStatusKind::Modified,
                        staged: true,
                    });
                }
            }
            (Some(_), None) => {
                staged.push(FileEntry {
                    path: path.clone(),
                    status: FileStatusKind::Added,
                    staged: true,
                });
            }
            (None, Some(_)) => {
                staged.push(FileEntry {
                    path: path.clone(),
                    status: FileStatusKind::Deleted,
                    staged: true,
                });
            }
            (None, None) => {}
        }

        // 2. Unstaged check (worktree vs index)
        let full = repo.join(path);
        match (idx_entry, std::fs::symlink_metadata(&full)) {
            (Some(_), Err(_)) => {
                unstaged.push(FileEntry {
                    path: path.clone(),
                    status: FileStatusKind::Deleted,
                    staged: false,
                });
            }
            (Some(e), Ok(meta)) => {
                let wt_len = meta.len();
                let wt_mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| (d.as_secs() as u32, d.subsec_nanos()));
                let size_matches = wt_len < u32::MAX as u64 && wt_len as u32 == e.stat.size;
                let stat_matches =
                    size_matches && wt_mtime == Some((e.stat.mtime.secs, e.stat.mtime.nsecs));
                if !stat_matches {
                    let same_content = if !size_matches {
                        false
                    } else if let Ok(bytes) = std::fs::read(&full) {
                        gix::objs::compute_hash(hash_kind, gix::objs::Kind::Blob, &bytes)
                            .ok()
                            .is_some_and(|oid| oid == e.id)
                    } else {
                        false
                    };
                    if !same_content {
                        unstaged.push(FileEntry {
                            path: path.clone(),
                            status: FileStatusKind::Modified,
                            staged: false,
                        });
                    }
                }
            }
            (None, Ok(meta)) if meta.is_file() || meta.file_type().is_symlink() => {
                untracked_candidates.push(path.clone());
            }
            _ => {}
        }
    }

    drop(guard);

    // Only invoke gix untracked dirwalk when a requested path is genuinely not in the index.
    if !untracked_candidates.is_empty() {
        let platform = r
            .status(gix::progress::Discard)
            .map_err(|e| e.to_string())?
            .untracked_files(gix::status::UntrackedFiles::Files);
        let patterns: Vec<gix::bstr::BString> = untracked_candidates
            .iter()
            .map(|p| gix::bstr::BString::from(p.as_str()))
            .collect();
        if let Ok(iter) = platform.into_iter(patterns) {
            for item in iter.flatten() {
                if let gix::status::Item::IndexWorktree(
                    gix::status::index_worktree::Item::DirectoryContents { .. },
                ) = item
                {
                    let p = item.location().to_string().replace('\\', "/");
                    unstaged.push(FileEntry {
                        path: p,
                        status: FileStatusKind::Untracked,
                        staged: false,
                    });
                }
            }
        }
    }

    Ok((staged, unstaged))
}

pub fn fetch_branches(repo: &Path) -> Vec<BranchInfo> {
    let mut list = Vec::new();
    if let Ok(out) = run_git(
        repo,
        &[
            "for-each-ref",
            "--format=%(HEAD)|%(refname:short)|%(refname)",
            "refs/heads",
            "refs/remotes",
        ],
    ) {
        for line in out.lines() {
            let mut p = line.splitn(3, '|');
            let head = p.next().unwrap_or("") == "*";
            let short = p.next().unwrap_or("").trim().to_string();
            let full = p.next().unwrap_or("").trim();
            if short.is_empty() || short.ends_with("/HEAD") {
                continue;
            }
            list.push(BranchInfo {
                name: short,
                is_current: head,
                is_remote: full.starts_with("refs/remotes/"),
            });
        }
    }
    list.sort_by_key(|b| crate::models::branch_sort_key(&b.name));
    list
}

pub fn fetch_remotes(repo: &Path) -> Vec<RemoteInfo> {
    let mut out = Vec::new();
    if let Ok(raw) = run_git(repo, &["remote", "-v"]) {
        for line in raw.lines() {
            if !line.ends_with("(fetch)") {
                continue;
            }
            let mut parts = line.split_whitespace();
            if let (Some(name), Some(url)) = (parts.next(), parts.next()) {
                out.push(RemoteInfo {
                    name: name.to_string(),
                    url: url.to_string(),
                });
            }
        }
    }
    out
}

pub fn fetch_stashes(repo: &Path) -> Vec<StashEntry> {
    let mut out = Vec::new();
    if let Ok(raw) = run_git(repo, &["stash", "list", "--format=%gd%x1f%cr%x1f%gs"]) {
        for line in raw.lines() {
            let mut p = line.splitn(3, '\x1f');
            if let (Some(r), Some(d), Some(m)) = (p.next(), p.next(), p.next()) {
                out.push(StashEntry {
                    reference: r.to_string(),
                    relative_date: d.to_string(),
                    message: m.to_string(),
                });
            }
        }
    }
    out
}

pub fn fetch_snapshot(repo: &Path) -> Result<RepoSnapshot, String> {
    let status = fetch_status_full(repo)?;
    let branches = fetch_branches(repo);
    let remotes = fetch_remotes(repo);
    let stashes = fetch_stashes(repo);
    let local_name = run_git(repo, &["config", "user.name"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let local_email = run_git(repo, &["config", "user.email"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    Ok(RepoSnapshot {
        status,
        branches,
        remotes,
        stashes,
        local_name,
        local_email,
    })
}

// ============================================================================
// DIFF: Fastest backend = gix Histogram + UnifiedDiff (47ms on 50k lines!)
// Falls back to `git diff` CLI for untracked files, staged diffs, or binary files.
// ============================================================================

pub fn parse_unified_diff(
    path: &str,
    raw: &str,
    backend: &'static str,
    elapsed_ms: f64,
) -> FileDiff {
    let mut lines = Vec::new();
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut is_binary = false;
    let mut old_ln: u32 = 0;
    let mut new_ln: u32 = 0;

    for l in raw.lines() {
        if l.starts_with("Binary files ") || l == "GIT binary patch" {
            is_binary = true;
            lines.push(DiffLine {
                kind: DiffLineKind::Note,
                old_line: 0,
                new_line: 0,
                text: l.trim().to_string(),
            });
            continue;
        }
        if let Some(rest) = l.strip_prefix("@@ ") {
            if let Some((hdr, _)) = rest.split_once(" @@") {
                for tok in hdr.split_whitespace() {
                    if let Some(o) = tok.strip_prefix('-') {
                        old_ln = o
                            .split(',')
                            .next()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                    } else if let Some(n) = tok.strip_prefix('+') {
                        new_ln = n
                            .split(',')
                            .next()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                    }
                }
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old_line: old_ln,
                new_line: new_ln,
                text: l.to_string(),
            });
        } else if l.starts_with("diff ")
            || l.starts_with("index ")
            || l.starts_with("--- ")
            || l.starts_with("+++ ")
            || l.starts_with("new file mode")
            || l.starts_with("deleted file mode")
            || l.starts_with("old mode ")
            || l.starts_with("new mode ")
            || l.starts_with("similarity index ")
            || l.starts_with("dissimilarity index ")
            || l.starts_with("rename from ")
            || l.starts_with("rename to ")
            || l.starts_with("copy from ")
            || l.starts_with("copy to ")
        {
            lines.push(DiffLine {
                kind: DiffLineKind::Header,
                old_line: 0,
                new_line: 0,
                text: l.to_string(),
            });
        } else if let Some(t) = l.strip_prefix('+') {
            additions += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: new_ln,
                text: t.to_string(),
            });
            new_ln += 1;
        } else if let Some(t) = l.strip_prefix('-') {
            deletions += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Delete,
                old_line: old_ln,
                new_line: 0,
                text: t.to_string(),
            });
            old_ln += 1;
        } else if let Some(t) = l.strip_prefix('\\') {
            lines.push(DiffLine {
                kind: DiffLineKind::Note,
                old_line: 0,
                new_line: 0,
                text: t.trim().to_string(),
            });
        } else {
            let t = l.strip_prefix(' ').unwrap_or(l);
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: old_ln,
                new_line: new_ln,
                text: t.to_string(),
            });
            old_ln += 1;
            new_ln += 1;
        }
    }

    FileDiff {
        path: path.to_string(),
        lines,
        additions,
        deletions,
        is_binary,
        backend,
        elapsed_ms,
    }
}

fn diff_blobs_gix(
    path: &str,
    old_bytes: &[u8],
    new_bytes: &[u8],
    elapsed_start: Instant,
) -> Result<FileDiff, String> {
    if old_bytes.iter().take(8000).any(|&b| b == 0) || new_bytes.iter().take(8000).any(|&b| b == 0)
    {
        return Ok(FileDiff {
            path: path.to_string(),
            lines: Vec::new(),
            additions: 0,
            deletions: 0,
            is_binary: true,
            backend: "gix",
            elapsed_ms: elapsed_start.elapsed().as_secs_f64() * 1000.0,
        });
    }

    let input = gix::diff::blob::InternedInput::new(old_bytes, new_bytes);
    let mut diff = gix::diff::blob::Diff::compute(gix::diff::blob::Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);

    struct Collector {
        lines: Vec<DiffLine>,
        additions: usize,
        deletions: usize,
    }
    impl gix::diff::blob::unified_diff::ConsumeHunk for Collector {
        type Out = (Vec<DiffLine>, usize, usize);
        fn consume_hunk(
            &mut self,
            header: gix::diff::blob::unified_diff::HunkHeader,
            lines: &[(gix::diff::blob::unified_diff::DiffLineKind, &[u8])],
        ) -> std::io::Result<()> {
            let mut old_ln = header.before_hunk_start;
            let mut new_ln = header.after_hunk_start;
            self.lines.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old_line: old_ln,
                new_line: new_ln,
                text: format!(
                    "@@ -{},{} +{},{} @@",
                    header.before_hunk_start,
                    header.before_hunk_len,
                    header.after_hunk_start,
                    header.after_hunk_len
                ),
            });
            for (kind, content) in lines {
                let text = String::from_utf8_lossy(content)
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_string();
                let (k, o, n) = match kind {
                    gix::diff::blob::unified_diff::DiffLineKind::Add => {
                        self.additions += 1;
                        let v = (DiffLineKind::Add, 0, new_ln);
                        new_ln += 1;
                        v
                    }
                    gix::diff::blob::unified_diff::DiffLineKind::Remove => {
                        self.deletions += 1;
                        let v = (DiffLineKind::Delete, old_ln, 0);
                        old_ln += 1;
                        v
                    }
                    gix::diff::blob::unified_diff::DiffLineKind::Context => {
                        let v = (DiffLineKind::Context, old_ln, new_ln);
                        old_ln += 1;
                        new_ln += 1;
                        v
                    }
                };
                self.lines.push(DiffLine {
                    kind: k,
                    old_line: o,
                    new_line: n,
                    text,
                });
            }
            Ok(())
        }
        fn finish(self) -> Self::Out {
            (self.lines, self.additions, self.deletions)
        }
    }

    let (lines, additions, deletions) = gix::diff::blob::UnifiedDiff::new(
        &diff,
        &input,
        Collector {
            lines: Vec::new(),
            additions: 0,
            deletions: 0,
        },
        gix::diff::blob::unified_diff::ContextSize::symmetrical(3),
    )
    .consume()
    .map_err(|e| e.to_string())?;

    Ok(FileDiff {
        path: path.to_string(),
        lines,
        additions,
        deletions,
        is_binary: false,
        backend: "gix",
        elapsed_ms: elapsed_start.elapsed().as_secs_f64() * 1000.0,
    })
}

#[inline]
fn has_crlf(bytes: &[u8]) -> bool {
    bytes.windows(2).any(|w| w == b"\r\n")
}

pub fn fetch_working_diff(repo: &Path, entry: &FileEntry) -> Result<FileDiff, String> {
    let t0 = Instant::now();
    // Fast path: unstaged modification uses pure-Rust gix Histogram diff against the INDEX blob
    // (matching `git diff`, even for partially staged `MM` files). When line endings differ
    // between index and worktree (e.g. Windows `core.autocrlf=true` or `.gitattributes`), fall
    // back to `git diff` so clean/smudge filters are applied identically to History & Staging.
    if !entry.staged
        && entry.status == FileStatusKind::Modified
        && let Ok(r) = gix::open(repo)
        && let Ok(index) = r.index_or_empty()
        && let Some(idx_entry) = index.entry_by_path(gix::bstr::BStr::new(entry.path.as_bytes()))
        && matches!(
            idx_entry.mode,
            gix::index::entry::Mode::FILE | gix::index::entry::Mode::FILE_EXECUTABLE
        )
        && let Ok(old_obj) = r.find_blob(idx_entry.id)
        && let Ok(new_bytes) = std::fs::read(repo.join(&entry.path))
        && has_crlf(&old_obj.data) == has_crlf(&new_bytes)
        && let Ok(diff) = diff_blobs_gix(&entry.path, &old_obj.data, &new_bytes, t0)
    {
        return Ok(diff);
    }

    // Untracked new file preview (zero spawn!)
    if entry.status == FileStatusKind::Untracked {
        let bytes = std::fs::read(repo.join(&entry.path)).unwrap_or_default();
        if bytes.iter().take(8000).any(|&b| b == 0) {
            return Ok(FileDiff {
                path: entry.path.clone(),
                is_binary: true,
                backend: "fs",
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                ..Default::default()
            });
        }
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = Vec::new();
        let mut additions = 0usize;
        lines.push(DiffLine {
            kind: DiffLineKind::Header,
            old_line: 0,
            new_line: 0,
            text: format!("new file: {}", entry.path),
        });
        for (idx, l) in text.lines().take(50_000).enumerate() {
            additions += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: (idx + 1) as u32,
                text: l.to_string(),
            });
        }
        return Ok(FileDiff {
            path: entry.path.clone(),
            lines,
            additions,
            deletions: 0,
            is_binary: false,
            backend: "fs",
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        });
    }

    // Staged / deleted / renamed / EOL-filtered fallback via git CLI
    let raw = if entry.staged {
        run_git(
            repo,
            &[
                "diff",
                "--cached",
                "-M",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "-U3",
                "--",
                &entry.path,
            ],
        )?
    } else {
        run_git(
            repo,
            &[
                "diff",
                "-M",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "-U3",
                "--",
                &entry.path,
            ],
        )?
    };
    Ok(parse_unified_diff(
        &entry.path,
        &raw,
        "git-cli",
        t0.elapsed().as_secs_f64() * 1000.0,
    ))
}

pub fn fetch_commit_detail(repo: &Path, hash: &str) -> Result<CommitDetail, String> {
    let meta = run_git(
        repo,
        &[
            "show",
            "-s",
            "--format=%H%x1f%h%x1f%s%x1f%an%x1f%ae%x1f%at%x1f%P%x1f%G?%x1f%b",
            hash,
        ],
    )?;
    let mut mp = meta.splitn(9, '\x1f');
    let full_hash = mp.next().unwrap_or(hash).trim().to_string();
    let short_hash = mp
        .next()
        .unwrap_or(&full_hash[..full_hash.len().min(7)])
        .trim()
        .to_string();
    let subject = mp.next().unwrap_or("").trim().to_string();
    let author = mp.next().unwrap_or("").trim().to_string();
    let email = mp.next().unwrap_or("").trim().to_string();
    let timestamp: i64 = mp.next().unwrap_or("0").trim().parse().unwrap_or(0);
    let parents_raw = mp.next().unwrap_or("").trim();
    let parents: Vec<String> = parents_raw
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    let sig_status = mp.next().unwrap_or("").trim().to_string();
    let body = mp.next().unwrap_or("").trim().to_string();

    // Fetch status letters + numstat in two super-fast calls and merge cleanly by path.
    // For merge commits, diff against first parent (`p1..hash`) so only the merged changes appear once.
    let (status_res, numstat_res) =
        if let Some(first_parent) = parents.first().filter(|_| parents.len() > 1) {
            (
                run_git(repo, &["diff", "--name-status", first_parent, hash]),
                run_git(repo, &["diff", "--numstat", first_parent, hash]),
            )
        } else {
            (
                run_git(
                    repo,
                    &[
                        "diff-tree",
                        "--no-commit-id",
                        "--name-status",
                        "-r",
                        "--root",
                        hash,
                    ],
                ),
                run_git(
                    repo,
                    &[
                        "diff-tree",
                        "--no-commit-id",
                        "--numstat",
                        "-r",
                        "--root",
                        hash,
                    ],
                ),
            )
        };

    let mut status_map = std::collections::HashMap::new();
    if let Ok(ns) = status_res {
        status_map.reserve(ns.len() / 24);
        for line in ns.lines() {
            let mut p = line.split('\t');
            if let (Some(st), Some(path)) = (p.next(), p.next()) {
                let final_path = p.next().unwrap_or(path);
                let c = st.chars().next().unwrap_or('M');
                status_map.insert(final_path.to_string(), FileStatusKind::from_char(c));
            }
        }
    }
    let mut files = Vec::with_capacity(status_map.len());
    let mut total_additions = 0usize;
    let mut total_deletions = 0usize;
    if let Ok(numstat) = numstat_res {
        for line in numstat.lines() {
            let mut p = line.split('\t');
            if let (Some(a), Some(d), Some(path)) = (p.next(), p.next(), p.next()) {
                let additions = a.parse().unwrap_or(0);
                let deletions = d.parse().unwrap_or(0);
                total_additions = total_additions.saturating_add(additions);
                total_deletions = total_deletions.saturating_add(deletions);
                let status = status_map
                    .get(path)
                    .copied()
                    .unwrap_or(FileStatusKind::Modified);
                files.push(CommitFileStat {
                    path: path.to_string(),
                    status,
                    additions,
                    deletions,
                });
            }
        }
    }
    Ok(CommitDetail {
        hash: full_hash,
        short_hash,
        subject,
        body,
        author,
        email,
        timestamp,
        full_date: format_full_date(timestamp),
        local_date: format_local_date(timestamp),
        relative_time: format_relative_time(timestamp),
        parents,
        files,
        total_additions,
        total_deletions,
        sig_status,
    })
}

pub fn fetch_commit_file_diff(repo: &Path, hash: &str, path: &str) -> Result<FileDiff, String> {
    let t0 = Instant::now();
    let raw = run_git(
        repo,
        &[
            "show",
            "--format=",
            "-M",
            "-m",
            "--first-parent",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "-U3",
            hash,
            "--",
            path,
        ],
    )?;
    Ok(parse_unified_diff(
        path,
        &raw,
        "git-cli",
        t0.elapsed().as_secs_f64() * 1000.0,
    ))
}

// ============================================================================
// LOG: Fastest backend = gix rev_walk (103ms for 10k, 1.83s for 200k!)
// Streams pages immediately so even huge repos feel instantaneous!
// ============================================================================

#[inline]
fn oid_to_hex_string(id: &gix::ObjectId) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = id.as_bytes();
    let mut buf = [0u8; 64]; // Supports SHA-1 (40) and SHA-256 (64) without intermediate Vec alloc.
    for (i, &b) in bytes.iter().enumerate() {
        buf[i * 2] = HEX[(b >> 4) as usize];
        buf[i * 2 + 1] = HEX[(b & 0x0f) as usize];
    }
    let hex_len = bytes.len() * 2;
    // SAFETY: HEX only contains ASCII lowercase hex digits.
    unsafe { std::str::from_utf8_unchecked(&buf[..hex_len]) }.to_string()
}

/// Collects all local/remote branches, tags, and HEAD keyed by `gix::ObjectId` in-process
/// (zero `git.exe` subprocess spawns — ~1–3 ms instead of ~150–250 ms!).
fn fetch_ref_badge_map_gix(
    r: &gix::Repository,
) -> std::collections::HashMap<gix::ObjectId, Vec<RefBadge>> {
    let mut map: std::collections::HashMap<gix::ObjectId, Vec<RefBadge>> =
        std::collections::HashMap::new();
    if let Ok(head) = r.head_id() {
        map.entry(head.detach()).or_default().push(RefBadge {
            name: "HEAD".to_string(),
            kind: RefBadgeKind::Head,
        });
    }
    if let Ok(refs) = r.references()
        && let Ok(iter) = refs.all()
    {
        for reference in iter.flatten() {
            let full_name = reference.name().as_bstr().to_string();
            let (kind, prefix) = if let Some(s) = full_name.strip_prefix("refs/tags/") {
                (RefBadgeKind::Tag, s)
            } else if let Some(s) = full_name.strip_prefix("refs/remotes/") {
                (RefBadgeKind::RemoteBranch, s)
            } else if let Some(s) = full_name.strip_prefix("refs/heads/") {
                (RefBadgeKind::LocalBranch, s)
            } else {
                continue;
            };
            if prefix.is_empty() || prefix.ends_with("/HEAD") {
                continue;
            }
            let short = prefix.to_string();
            if let Ok(peeled) = reference.into_fully_peeled_id() {
                map.entry(peeled.detach())
                    .or_default()
                    .push(RefBadge { name: short, kind });
            }
        }
    }
    map
}

pub fn stream_log_gix(
    repo: &Path,
    page_size: usize,
    max_commits: usize,
    tx: &Sender<Vec<CommitRow>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<usize, String> {
    stream_log_gix_opts(repo, page_size, max_commits, false, tx, cancel)
}

pub fn stream_log_gix_opts(
    repo: &Path,
    page_size: usize,
    max_commits: usize,
    all_branches: bool,
    tx: &Sender<Vec<CommitRow>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<usize, String> {
    use std::sync::atomic::Ordering;
    let mut r = gix::open(repo).map_err(|e| e.to_string())?;
    r.object_cache_size_if_unset(4 * 1024 * 1024);
    let ref_map = fetch_ref_badge_map_gix(&r);
    let mut tips: Vec<gix::ObjectId> = Vec::new();
    if let Ok(id) = r.head_id() {
        tips.push(id.detach());
    }
    if all_branches
        && let Ok(refs) = r.references()
        && let Ok(iter) = refs.all()
    {
        for reference in iter.flatten() {
            if let Ok(peeled) = reference.into_fully_peeled_id() {
                let oid = peeled.detach();
                if !tips.contains(&oid) {
                    tips.push(oid);
                }
            }
        }
    }
    if tips.is_empty() {
        return Ok(0);
    }
    let now_secs = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let walk = r.rev_walk(tips).all().map_err(|e| e.to_string())?;
    let hash_kind = r.object_hash();
    let mut batch = Vec::with_capacity(page_size);
    let mut total = 0usize;
    let mut obj_buf: Vec<u8> = Vec::with_capacity(1024);

    for info in walk.take(max_commits) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let info = info.map_err(|e| e.to_string())?;
        let data = gix::prelude::FindExt::find(&r.objects, &info.id, &mut obj_buf)
            .map_err(|e| e.to_string())?;
        let raw =
            gix::objs::CommitRef::from_bytes(data.data, hash_kind).map_err(|e| e.to_string())?;
        let msg = raw.message();
        let author = raw.author().map_err(|e| e.to_string())?;
        let hex = oid_to_hex_string(&info.id);
        let short_hash = hex[..7.min(hex.len())].to_string();
        let ts = author.time().map(|t| t.seconds).unwrap_or(0);
        let parents: Vec<String> = if info.parent_ids.is_empty() {
            Vec::new()
        } else {
            let mut ps = Vec::with_capacity(info.parent_ids.len());
            for pid in &info.parent_ids {
                ps.push(oid_to_hex_string(pid));
            }
            ps
        };
        let parent_count = parents.len() as u8;
        let (refs, refs_list) = if let Some(list) = ref_map.get(&info.id) {
            let joined = if list.len() == 1 {
                list[0].name.clone()
            } else {
                list.iter()
                    .map(|b| b.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            (joined, list.clone())
        } else {
            (String::new(), Vec::new())
        };
        batch.push(CommitRow {
            short_hash,
            hash: hex,
            author: author.name.to_string(),
            email: author.email.to_string(),
            timestamp: ts,
            relative_time: format_relative_time_at(ts, now_secs),
            subject: msg.title.to_string(),
            refs,
            refs_list,
            parents,
            parent_count,
        });
        total += 1;
        if batch.len() >= page_size {
            if tx.send(std::mem::take(&mut batch)).is_err() {
                break;
            }
            batch = Vec::with_capacity(page_size);
        }
    }
    if !batch.is_empty() && !cancel.load(Ordering::Relaxed) {
        let _ = tx.send(batch);
    }
    Ok(total)
}

/// Rejects empty values, leading `-` flags (argument injection), and control characters.
pub fn validate_git_arg_not_flag<'a>(label: &str, value: &'a str) -> Result<&'a str, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} cannot be empty."));
    }
    if trimmed.starts_with('-') {
        return Err(format!("Refusing {label} starting with '-': {trimmed}"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!("Refusing {label} containing control characters."));
    }
    Ok(trimmed)
}

pub fn checkout_commit(repo: &Path, hash: &str) -> Result<(), String> {
    let h = validate_git_arg_not_flag("commit hash", hash)?;
    run_git(repo, &["checkout", h]).map(|_| ())
}

pub fn create_branch_at(repo: &Path, branch: &str, commit: &str) -> Result<(), String> {
    let b = validate_git_arg_not_flag("branch name", branch)?;
    let c = validate_git_arg_not_flag("commit ref", commit)?;
    run_git(repo, &["checkout", "-b", b, c]).map(|_| ())
}

pub fn create_tag(repo: &Path, name: &str, target: &str) -> Result<(), String> {
    let n = validate_git_arg_not_flag("tag name", name)?;
    let t = validate_git_arg_not_flag("tag target", target)?;
    run_git(repo, &["tag", n, t]).map(|_| ())
}

pub fn cherry_pick(repo: &Path, hash: &str) -> Result<(), String> {
    let h = validate_git_arg_not_flag("commit hash", hash)?;
    run_git(repo, &["cherry-pick", h]).map(|_| ())
}

pub fn revert_commit(repo: &Path, hash: &str) -> Result<(), String> {
    let h = validate_git_arg_not_flag("commit hash", hash)?;
    run_git(repo, &["revert", "--no-edit", h]).map(|_| ())
}

pub fn reset_to_commit(repo: &Path, hash: &str, hard: bool) -> Result<(), String> {
    let h = validate_git_arg_not_flag("commit hash", hash)?;
    let mode = if hard { "--hard" } else { "--soft" };
    run_git(repo, &["reset", mode, h]).map(|_| ())
}

pub fn fetch_blame(repo: &Path, path: &str) -> Result<Vec<BlameLine>, String> {
    let ignore_revs = repo.join(".git-blame-ignore-revs");
    let raw = if ignore_revs.is_file() {
        run_git(
            repo,
            &[
                "blame",
                "--line-porcelain",
                "--ignore-revs-file",
                ".git-blame-ignore-revs",
                "--",
                path,
            ],
        )?
    } else {
        run_git(repo, &["blame", "--line-porcelain", "--", path])?
    };
    let mut out = Vec::new();
    let mut hash = String::new();
    let mut author = String::new();
    let mut ts: i64 = 0;
    let mut line_no: usize = 0;
    for l in raw.lines() {
        if let Some(content) = l.strip_prefix('\t') {
            out.push(BlameLine {
                line_no,
                short_hash: hash[..hash.len().min(7)].to_string(),
                hash: hash.clone(),
                author: author.clone(),
                date: format_relative_time(ts),
                content: content.to_string(),
            });
        } else if let Some(rest) = l.strip_prefix("author ") {
            author = rest.to_string();
        } else if let Some(rest) = l.strip_prefix("author-time ") {
            ts = rest.parse().unwrap_or(0);
        } else {
            let mut p = l.split_whitespace();
            if let (Some(h), Some(_orig), Some(fin)) = (p.next(), p.next(), p.next())
                && h.len() == 40
                && h.chars().all(|c| c.is_ascii_hexdigit())
            {
                hash = h.to_string();
                line_no = fin.parse().unwrap_or(out.len() + 1);
            }
        }
    }
    Ok(out)
}

pub fn fetch_file_log(repo: &Path, path: &str, limit: usize) -> Result<Vec<CommitRow>, String> {
    let lim = format!("-n{limit}");
    let raw = run_git(
        repo,
        &[
            "log",
            &lim,
            "--format=%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%s%x1e",
            "--",
            path,
        ],
    )?;
    let mut out = Vec::new();
    for rec in raw.split('\x1e') {
        let rec = rec.trim_matches(&['\r', '\n'][..]);
        if rec.is_empty() {
            continue;
        }
        let mut p = rec.splitn(6, '\x1f');
        let hash = p.next().unwrap_or("").to_string();
        let short_hash = p.next().unwrap_or("").to_string();
        let author = p.next().unwrap_or("").to_string();
        let email = p.next().unwrap_or("").to_string();
        let ts: i64 = p.next().unwrap_or("0").parse().unwrap_or(0);
        let subject = p.next().unwrap_or("").to_string();
        out.push(CommitRow {
            hash,
            short_hash,
            author,
            email,
            timestamp: ts,
            relative_time: format_relative_time(ts),
            subject,
            refs: String::new(),
            refs_list: Vec::new(),
            parents: Vec::new(),
            parent_count: 1,
        });
    }
    Ok(out)
}

pub fn editor_at_line_args(editor: &str, file_path: &str, line: u32) -> Vec<String> {
    let base = std::path::Path::new(editor.trim())
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(editor.trim())
        .to_ascii_lowercase();
    let ln = line.max(1);
    match base.as_str() {
        "code" | "code-insiders" | "cursor" | "windsurf" => {
            vec!["--goto".to_string(), format!("{file_path}:{ln}")]
        }
        "zed" | "subl" | "sublime_text" => vec![format!("{file_path}:{ln}")],
        "notepad++" => vec![format!("-n{ln}"), file_path.to_string()],
        "vim" | "nvim" | "gvim" => vec![format!("+{ln}"), file_path.to_string()],
        _ => vec![file_path.to_string()],
    }
}

/// Validates an editor path argument before spawning. Rejects control chars unconditionally
/// and `cmd.exe` metacharacters when invoking a `.cmd`/`.bat` shim on Windows.
pub fn validate_editor_file_arg(file_path: &Path, is_batch_shim: bool) -> Result<String, String> {
    let s = file_path.to_string_lossy().into_owned();
    if s.chars()
        .any(|c| c.is_control() || matches!(c, '\0' | '\r' | '\n'))
    {
        return Err("Refusing file path containing control characters.".to_string());
    }
    if is_batch_shim
        && s.chars()
            .any(|c| matches!(c, '&' | '|' | '^' | '%' | '<' | '>' | '"'))
    {
        return Err(
            "Refusing to pass filename with shell metacharacters (& | ^ % < > \") to a .cmd/.bat editor shim."
                .to_string(),
        );
    }
    Ok(s)
}

/// Resolves an editor executable without invoking `cmd.exe /C`, preferring native `.exe`
/// binaries over `.cmd`/`.bat` shims on Windows.
pub fn resolve_editor_executable(editor: &str) -> (std::path::PathBuf, bool) {
    let ed = if editor.trim().is_empty() {
        "code"
    } else {
        editor.trim()
    };
    let candidate = std::path::PathBuf::from(ed);
    if candidate.is_absolute() || candidate.components().count() > 1 {
        let is_bat = candidate
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        return (candidate, is_bat);
    }
    #[cfg(target_os = "windows")]
    if let Some(path_var) = std::env::var_os("PATH") {
        let has_ext = candidate.extension().is_some();
        for dir in std::env::split_paths(&path_var) {
            if has_ext {
                let p = dir.join(ed);
                if p.is_file() {
                    let is_bat = p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat")
                    });
                    return (p, is_bat);
                }
            } else {
                let exe = dir.join(format!("{ed}.exe"));
                if exe.is_file() {
                    return (exe, false);
                }
            }
        }
        if !has_ext {
            for dir in std::env::split_paths(&path_var) {
                for ext in ["cmd", "bat"] {
                    let shim = dir.join(format!("{ed}.{ext}"));
                    if shim.is_file() {
                        return (shim, true);
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    let is_bat = candidate
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    #[cfg(not(target_os = "windows"))]
    let is_bat = false;
    (candidate, is_bat)
}

pub fn open_in_editor_at_line(file_path: &Path, editor: &str, line: u32) -> Result<(), String> {
    let ed = if editor.trim().is_empty() {
        "code"
    } else {
        editor.trim()
    };
    let (exe, is_bat) = resolve_editor_executable(ed);
    let path_s = validate_editor_file_arg(file_path, is_bat)?;
    let args = editor_at_line_args(ed, &path_s, line);
    let mut cmd = Command::new(&exe);
    cmd.args(&args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {ed}: {e}"))?;
    Ok(())
}

pub fn open_in_editor(file_path: &Path, editor: &str) -> Result<(), String> {
    let ed = if editor.trim().is_empty() {
        "code"
    } else {
        editor.trim()
    };
    let (exe, is_bat) = resolve_editor_executable(ed);
    let path_s = validate_editor_file_arg(file_path, is_bat)?;
    let mut cmd = Command::new(&exe);
    cmd.arg(&path_s);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {ed}: {e}"))?;
    Ok(())
}

// ============================================================================
// MUTATING / REMOTE GIT ACTIONS (silent git CLI + per-repo auth isolation)
// ============================================================================

pub fn stage_file(repo: &Path, path: &str) -> Result<(), String> {
    run_git(repo, &["add", "--", path]).map(|_| ())
}

pub fn unstage_file(repo: &Path, path: &str) -> Result<(), String> {
    run_git(repo, &["reset", "HEAD", "--", path])
        .or_else(|_| run_git(repo, &["rm", "--cached", "--", path]))
        .map(|_| ())
}

pub fn stage_all(repo: &Path) -> Result<(), String> {
    run_git(repo, &["add", "-A"]).map(|_| ())
}

pub fn unstage_all(repo: &Path) -> Result<(), String> {
    run_git(repo, &["reset", "HEAD"])
        .or_else(|_| run_git(repo, &["rm", "-r", "--cached", "."]))
        .map(|_| ())
}

/// Stages any number of paths in **one single `git add`** invocation using NUL-delimited stdin
/// (`--pathspec-from-file=- --pathspec-file-nul`) so even 50,000 files avoid Windows CLI limits.
pub fn stage_files_bulk(repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut payload = String::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
    for p in paths {
        payload.push_str(p);
        payload.push('\0');
    }
    run_git_with_stdin(
        repo,
        &["add", "--pathspec-from-file=-", "--pathspec-file-nul"],
        &payload,
    )
    .map(|_| ())
}

/// Unstages any number of paths in **one single `git reset`** invocation using NUL-delimited stdin.
pub fn unstage_files_bulk(repo: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut payload = String::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
    for p in paths {
        payload.push_str(p);
        payload.push('\0');
    }
    run_git_with_stdin(
        repo,
        &[
            "reset",
            "-q",
            "HEAD",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ],
        &payload,
    )
    .or_else(|_| {
        run_git_with_stdin(
            repo,
            &[
                "rm",
                "--cached",
                "-q",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ],
            &payload,
        )
    })
    .map(|_| ())
}

/// Discards any mix of tracked and untracked files in **one `git checkout` command** (plus
/// direct removal for untracked files).
pub fn discard_files_bulk(repo: &Path, entries: &[FileEntry]) -> Result<(), String> {
    let mut tracked_payload = String::new();
    let mut delete_errors: Vec<String> = Vec::new();
    for e in entries {
        if e.status == FileStatusKind::Untracked {
            if !crate::ai::is_safe_repo_relative_path(&e.path) {
                delete_errors.push(format!("{}: refused unsafe path", e.path));
                continue;
            }
            let full = repo.join(&e.path);
            let res = if full.is_dir() {
                std::fs::remove_dir_all(&full)
            } else if full.exists() {
                std::fs::remove_file(&full)
            } else {
                Ok(())
            };
            if let Err(err) = res {
                delete_errors.push(format!("{}: {err}", e.path));
            }
        } else {
            tracked_payload.push_str(&e.path);
            tracked_payload.push('\0');
        }
    }
    if !tracked_payload.is_empty() {
        run_git_with_stdin(
            repo,
            &["checkout", "--pathspec-from-file=-", "--pathspec-file-nul"],
            &tracked_payload,
        )?;
    }
    if !delete_errors.is_empty() {
        return Err(format!(
            "Failed to remove {} untracked file(s): {}",
            delete_errors.len(),
            delete_errors.join("; ")
        ));
    }
    Ok(())
}

/// Stashes the specified files in one `git stash push -u` command.
pub fn stash_files_bulk(repo: &Path, paths: &[String], message: &str) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["stash", "push", "-u"];
    let msg = message.trim();
    if !msg.is_empty() {
        args.push("-m");
        args.push(msg);
    }
    args.push("--");
    for p in paths {
        args.push(p.as_str());
    }
    run_git(repo, &args).map(|_| ())
}

pub fn discard_file(repo: &Path, entry: &FileEntry) -> Result<(), String> {
    if entry.status == FileStatusKind::Untracked {
        let full = repo.join(&entry.path);
        if full.is_dir() {
            std::fs::remove_dir_all(full).map_err(|e| e.to_string())
        } else {
            std::fs::remove_file(full).map_err(|e| e.to_string())
        }
    } else {
        run_git(repo, &["checkout", "--", &entry.path]).map(|_| ())
    }
}

pub fn commit(repo: &Path, summary: &str, description: &str, amend: bool) -> Result<(), String> {
    commit_with_options(repo, summary, description, amend, false)
}

pub fn commit_with_options(
    repo: &Path,
    summary: &str,
    description: &str,
    amend: bool,
    no_verify: bool,
) -> Result<(), String> {
    let mut msg = summary.trim().to_string();
    if !description.trim().is_empty() {
        msg.push_str("\n\n");
        msg.push_str(description.trim());
    }
    let mut cmd = git_cmd(repo);
    cmd.args(["commit", "-F", "-"]);
    if amend {
        cmd.arg("--amend");
    }
    if no_verify {
        cmd.arg("--no-verify");
    }
    cmd.stdin(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(msg.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let combined = match (stderr.is_empty(), stdout.is_empty()) {
            (false, false) => format!("{stderr}\n{stdout}"),
            (false, true) => stderr,
            (true, false) => stdout,
            (true, true) => "Commit failed with no output.".to_string(),
        };
        Err(combined)
    }
}

/// Dry-run preview of files/directories that `git clean` would remove.
pub fn preview_clean_files(repo: &Path, include_ignored: bool) -> Result<Vec<String>, String> {
    let flags = if include_ignored { "-ndx" } else { "-nd" };
    let out = run_git(repo, &["clean", flags])?;
    let mut list = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Would remove ") {
            let p = rest.trim();
            if !p.is_empty() {
                list.push(p.to_string());
            }
        }
    }
    Ok(list)
}

/// Permanently removes untracked (and optionally ignored) files/directories.
pub fn clean_untracked_files(repo: &Path, include_ignored: bool) -> Result<String, String> {
    let flags = if include_ignored { "-fdx" } else { "-fd" };
    run_git(repo, &["clean", flags])
}

/// Restores a single file's content from `commit_hash` into the working tree & index.
pub fn restore_file_from_commit(repo: &Path, commit_hash: &str, path: &str) -> Result<(), String> {
    run_git(repo, &["checkout", commit_hash, "--", path]).map(|_| ())
}

/// Removes one or more files from a commit (either by amending `HEAD` or by creating a new
/// PR-safe commit that restores modified files from the commit's parent and untracks added ones).
/// When `keep_in_worktree` is true, local copies on disk are preserved.
pub fn remove_files_from_commit(
    repo: &Path,
    commit_hash: &str,
    paths: &[String],
    amend_head: bool,
    keep_in_worktree: bool,
) -> Result<String, String> {
    if paths.is_empty() {
        return Err("Select at least one file to remove.".to_string());
    }
    for p in paths {
        if !crate::ai::is_safe_repo_relative_path(p) {
            return Err(format!("Refusing unsafe file path: {p}"));
        }
    }
    // Refuse while merge/rebase/cherry-pick/revert is in progress.
    let op = detect_active_op(repo);
    if op != ActiveGitOp::None {
        return Err(format!(
            "Finish or abort the active {:?} operation before removing files from a commit.",
            op
        ));
    }
    // Never silently mix unrelated staged changes into a commit amendment or PR-safe removal commit.
    let pre_staged = run_git(repo, &["diff", "--cached", "--name-only"])?;
    if !pre_staged.trim().is_empty() {
        return Err(
            "You have staged changes in the index. Commit or unstage them first before removing files from a commit."
                .to_string(),
        );
    }
    // Never silently overwrite unstaged edits when deleting/reverting target files from the working tree.
    if !keep_in_worktree {
        let mut diff_args = vec!["diff", "--name-only", "--"];
        for p in paths {
            diff_args.push(p.as_str());
        }
        let dirty = run_git(repo, &diff_args)?;
        if !dirty.trim().is_empty() {
            return Err(format!(
                "Target file(s) have unstaged local edits: {}. Commit, stash, or discard them first (or choose 'Keep files in working tree').",
                dirty.lines().collect::<Vec<_>>().join(", ")
            ));
        }
    }

    let head = run_git(repo, &["rev-parse", "HEAD"])?.trim().to_string();
    let target = run_git(repo, &["rev-parse", commit_hash])?
        .trim()
        .to_string();
    if amend_head && head != target {
        return Err(
            "Only the latest (HEAD) commit can be amended. Use 'New commit (safe for pushed PRs)' for older commits."
                .to_string(),
        );
    }
    let parent_ref = format!("{target}^");
    let has_parent = run_git(
        repo,
        &["cat-file", "-e", &format!("{parent_ref}^{{commit}}")],
    )
    .is_ok();

    let mut touched_paths: Vec<(&str, bool)> = Vec::with_capacity(paths.len());
    let rollback_index = |repo: &Path, touched: &[(&str, bool)]| {
        if !touched.is_empty() {
            let mut args = vec!["reset", "-q", "HEAD", "--"];
            for (p, _) in touched {
                args.push(*p);
            }
            let _ = run_git(repo, &args);
        }
    };

    // Phase 1: mutate ONLY the index so any error or empty-commit refusal never destroys working-tree files.
    for path in paths {
        let existed_in_parent = has_parent
            && run_git(repo, &["cat-file", "-e", &format!("{parent_ref}:{path}")]).is_ok();
        let step_res = if existed_in_parent {
            run_git(
                repo,
                &[
                    "restore",
                    &format!("--source={parent_ref}"),
                    "--staged",
                    "--",
                    path,
                ],
            )
        } else {
            run_git(repo, &["rm", "--cached", "--ignore-unmatch", "--", path])
        };
        if let Err(e) = step_res {
            rollback_index(repo, &touched_paths);
            return Err(e);
        }
        touched_paths.push((path.as_str(), existed_in_parent));
    }

    let n = paths.len();
    let word = if n == 1 { "file" } else { "files" };
    let short: String = target.chars().take(7).collect();
    let result_msg = if amend_head {
        // Ensure amending won't create an empty commit (both normal and root commits).
        let remaining = if has_parent {
            run_git(repo, &["diff", "--cached", "--name-only", &parent_ref])?
        } else {
            run_git(repo, &["ls-files", "--cached"])?
        };
        if remaining.trim().is_empty() {
            rollback_index(repo, &touched_paths);
            return Err(
                "Removing all changes from HEAD would leave an empty commit. Undo the commit instead, or keep at least one file."
                    .to_string(),
            );
        }
        if let Err(e) = run_git(repo, &["commit", "--amend", "--no-edit"]) {
            rollback_index(repo, &touched_paths);
            return Err(e);
        }
        format!(
            "Amended HEAD — removed {n} {word}{}",
            if keep_in_worktree {
                " (kept in working tree)"
            } else {
                ""
            }
        )
    } else {
        let diff_check = run_git(repo, &["diff", "--cached", "--name-only"])?;
        if diff_check.trim().is_empty() {
            rollback_index(repo, &touched_paths);
            return Err(
                "Those files already match the parent commit (nothing to remove).".to_string(),
            );
        }
        let msg = if n == 1 {
            format!("chore: remove {} from {short}", paths[0])
        } else {
            format!("chore: remove {n} files from {short}")
        };
        if let Err(e) = run_git(repo, &["commit", "-m", &msg]) {
            rollback_index(repo, &touched_paths);
            return Err(e);
        }
        format!(
            "Created commit removing {n} {word} from {short}{}",
            if keep_in_worktree {
                " (kept in working tree)"
            } else {
                ""
            }
        )
    };

    // Phase 2: only AFTER the commit succeeds, sync the working tree when keep_in_worktree == false.
    if !keep_in_worktree {
        for (path, existed_in_parent) in &touched_paths {
            if *existed_in_parent {
                let _ = run_git(
                    repo,
                    &[
                        "restore",
                        &format!("--source={parent_ref}"),
                        "--worktree",
                        "--",
                        path,
                    ],
                );
            } else {
                let full = repo.join(path);
                if full.is_file() {
                    let _ = std::fs::remove_file(&full);
                }
            }
        }
    }
    Ok(result_msg)
}

/// Pickaxe history search (`git log -S <needle>`): returns full commit SHAs where `needle`
/// was added or removed.
pub fn search_history_pickaxe(
    repo: &Path,
    needle: &str,
    max_commits: usize,
) -> Result<Vec<String>, String> {
    let q = needle.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let lim = format!("-n{}", max_commits.clamp(10, 5_000));
    let out = run_git(repo, &["log", "-S", q, "--format=%H", &lim])?;
    Ok(out
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

pub fn search_history_by_path(
    repo: &Path,
    path_filter: &str,
    max_commits: usize,
) -> Result<Vec<String>, String> {
    let q = path_filter.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let lim = format!("-n{}", max_commits.clamp(10, 5_000));
    let out = run_git(repo, &["log", "--format=%H", &lim, "--", q])?;
    Ok(out
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

// ============================================================================
// Phase 8 Priority 2: Insights, Maintenance, Bisect & Export Patch / Zip
// ============================================================================

#[derive(Debug, Clone)]
pub struct ContributorStat {
    pub name: String,
    pub commits: usize,
}

#[derive(Debug, Clone)]
pub struct FileHotspot {
    pub path: String,
    pub commits: usize,
    pub adds: usize,
    pub dels: usize,
    pub primary_owner: String,
    pub owner_share_pct: u8,
    pub unique_authors: usize,
    pub bus_factor_risk: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RepoInsights {
    pub total_commits: usize,
    pub object_size: String,
    pub pack_size: String,
    pub loose_objects: usize,
    pub pack_count: usize,
    pub contributors: Vec<ContributorStat>,
    pub hotspots: Vec<FileHotspot>,
}

pub fn fetch_repo_insights(repo: &Path) -> Result<RepoInsights, String> {
    let mut info = RepoInsights::default();
    if let Ok(cnt) = run_git(repo, &["rev-list", "--count", "HEAD"]) {
        info.total_commits = cnt.trim().parse().unwrap_or(0);
    }
    if let Ok(co) = run_git(repo, &["count-objects", "-vH"]) {
        for line in co.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "count" => info.loose_objects = val.parse().unwrap_or(0),
                    "size" => info.object_size = val.to_string(),
                    "packs" => info.pack_count = val.parse().unwrap_or(0),
                    "size-pack" => info.pack_size = val.to_string(),
                    _ => {}
                }
            }
        }
    }
    if info.object_size.is_empty() {
        info.object_size = "0 bytes".to_string();
    }
    if info.pack_size.is_empty() {
        info.pack_size = "0 bytes".to_string();
    }
    if let Ok(sl) = run_git(repo, &["shortlog", "-sn", "--no-merges", "HEAD"]) {
        for line in sl.lines().take(12) {
            let trimmed = line.trim();
            if let Some((num, name)) = trimmed.split_once('\t')
                && let Ok(commits) = num.trim().parse::<usize>()
            {
                info.contributors.push(ContributorStat {
                    name: name.trim().to_string(),
                    commits,
                });
            }
        }
    }
    info.hotspots = compute_file_hotspots(repo, 400);
    Ok(info)
}

/// Computes top file churn hotspots & bus-factor ownership from recent history
/// in a single fast `git log --numstat` pass.
pub fn compute_file_hotspots(repo: &Path, max_commits: usize) -> Vec<FileHotspot> {
    let lim = format!("-n{}", max_commits.clamp(10, 2000));
    let Ok(out) = run_git(
        repo,
        &["log", "--no-merges", &lim, "--numstat", "--format=%x1e%an"],
    ) else {
        return Vec::new();
    };
    #[derive(Default)]
    struct Acc {
        commits: usize,
        adds: usize,
        dels: usize,
        authors: std::collections::HashMap<String, usize>,
    }
    let mut map: std::collections::HashMap<String, Acc> = std::collections::HashMap::new();
    for block in out.split('\x1e') {
        let mut lines = block.lines();
        let Some(author_raw) = lines.next() else {
            continue;
        };
        let author = author_raw.trim();
        if author.is_empty() {
            continue;
        }
        for line in lines {
            let mut parts = line.splitn(3, '\t');
            let (Some(a_s), Some(d_s), Some(p_s)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let path = p_s.trim().replace('\\', "/");
            if path.is_empty() {
                continue;
            }
            let adds = a_s.trim().parse::<usize>().unwrap_or(0);
            let dels = d_s.trim().parse::<usize>().unwrap_or(0);
            let acc = map.entry(path).or_default();
            acc.commits += 1;
            acc.adds += adds;
            acc.dels += dels;
            *acc.authors.entry(author.to_string()).or_insert(0) += 1;
        }
    }
    let mut list: Vec<FileHotspot> = map
        .into_iter()
        .map(|(path, acc)| {
            let unique_authors = acc.authors.len();
            let (primary_owner, top_n) = acc
                .authors
                .into_iter()
                .max_by_key(|(_, n)| *n)
                .unwrap_or_else(|| ("Unknown".to_string(), 0));
            let share = if acc.commits == 0 {
                0
            } else {
                ((top_n as f64 / acc.commits as f64) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8
            };
            FileHotspot {
                path,
                commits: acc.commits,
                adds: acc.adds,
                dels: acc.dels,
                primary_owner,
                owner_share_pct: share,
                unique_authors,
                bus_factor_risk: acc.commits >= 2 && share >= 80,
            }
        })
        .collect();
    list.sort_by(|a, b| {
        b.commits
            .cmp(&a.commits)
            .then_with(|| (b.adds + b.dels).cmp(&(a.adds + a.dels)))
    });
    list.truncate(16);
    list
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Exports a commit as a self-contained, zero-dependency interactive offline HTML diff file
/// with Dark/Light toggle, file filter box, collapsible files, and Unified/Split views.
pub fn export_commit_html_diff(
    repo: &Path,
    hash: &str,
    title: &str,
    author: &str,
    date: &str,
) -> Result<PathBuf, String> {
    let patch = run_git(repo, &["show", "--patch", "--format=", hash])?;
    let raw_short: String = hash.chars().take(7).collect();
    let short_safe: String = raw_short
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let short_file = if short_safe.is_empty() {
        "commit"
    } else {
        short_safe.as_str()
    };
    let short = html_escape(&raw_short);
    let dir = std::env::temp_dir().join("oxide-git-html-diffs");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create export folder: {e}"))?;
    let out_path = dir.join(format!("oxide-diff-{short_file}.html"));

    struct FileSec {
        path: String,
        adds: usize,
        dels: usize,
        lines: Vec<(char, String)>,
    }
    let mut files: Vec<FileSec> = Vec::new();
    let mut cur: Option<FileSec> = None;
    for raw in patch.lines() {
        if let Some(rest) = raw.strip_prefix("diff --git ") {
            if let Some(f) = cur.take() {
                files.push(f);
            }
            let p = rest.split(" b/").nth(1).unwrap_or(rest).trim().to_string();
            cur = Some(FileSec {
                path: p,
                adds: 0,
                dels: 0,
                lines: Vec::new(),
            });
            continue;
        }
        if raw.starts_with("index ")
            || raw.starts_with("--- ")
            || raw.starts_with("+++ ")
            || raw.starts_with("new file mode ")
            || raw.starts_with("deleted file mode ")
        {
            continue;
        }
        if let Some(ref mut f) = cur {
            if raw.starts_with("@@") {
                f.lines.push(('@', raw.to_string()));
            } else if let Some(txt) = raw.strip_prefix('+') {
                f.adds += 1;
                f.lines.push(('+', txt.to_string()));
            } else if let Some(txt) = raw.strip_prefix('-') {
                f.dels += 1;
                f.lines.push(('-', txt.to_string()));
            } else if let Some(txt) = raw.strip_prefix(' ') {
                f.lines.push((' ', txt.to_string()));
            } else {
                f.lines.push((' ', raw.to_string()));
            }
        }
    }
    if let Some(f) = cur.take() {
        files.push(f);
    }

    let total_adds: usize = files.iter().map(|f| f.adds).sum();
    let total_dels: usize = files.iter().map(|f| f.dels).sum();
    let file_count = files.len();

    let mut sections_html = String::new();
    for f in &files {
        let ep = html_escape(&f.path);
        let mut unified_rows = String::new();
        let mut split_rows = String::new();
        let mut i = 0usize;
        while i < f.lines.len() {
            let (kind, ref txt) = f.lines[i];
            let et = html_escape(txt);
            match kind {
                '@' => {
                    unified_rows
                        .push_str(&format!("<tr class='hunk'><td colspan='2'>{et}</td></tr>"));
                    split_rows
                        .push_str(&format!("<tr class='hunk'><td colspan='2'>{et}</td></tr>"));
                    i += 1;
                }
                '+' => {
                    unified_rows.push_str(&format!(
                        "<tr class='add'><td class='mk'>+</td><td class='cd'>{et}</td></tr>"
                    ));
                    split_rows.push_str(&format!(
                        "<tr><td class='empty'></td><td class='add cd'>+ {et}</td></tr>"
                    ));
                    i += 1;
                }
                '-' => {
                    unified_rows.push_str(&format!(
                        "<tr class='del'><td class='mk'>-</td><td class='cd'>{et}</td></tr>"
                    ));
                    if i + 1 < f.lines.len() && f.lines[i + 1].0 == '+' {
                        let next_t = html_escape(&f.lines[i + 1].1);
                        unified_rows.push_str(&format!(
                            "<tr class='add'><td class='mk'>+</td><td class='cd'>{next_t}</td></tr>"
                        ));
                        split_rows.push_str(&format!("<tr><td class='del cd'>- {et}</td><td class='add cd'>+ {next_t}</td></tr>"));
                        i += 2;
                    } else {
                        split_rows.push_str(&format!(
                            "<tr><td class='del cd'>- {et}</td><td class='empty'></td></tr>"
                        ));
                        i += 1;
                    }
                }
                _ => {
                    unified_rows.push_str(&format!(
                        "<tr><td class='mk'> </td><td class='cd'>{et}</td></tr>"
                    ));
                    split_rows.push_str(&format!(
                        "<tr><td class='cd'>{et}</td><td class='cd'>{et}</td></tr>"
                    ));
                    i += 1;
                }
            }
        }
        sections_html.push_str(&format!(
            "<details class='file' open data-path='{ep}'><summary><span class='fname'>{ep}</span><span class='stats'><span class='p'>+{}</span> <span class='m'>-{}</span></span></summary><table class='diff unified'><tbody>{unified_rows}</tbody></table><table class='diff split'><tbody>{split_rows}</tbody></table></details>",
            f.adds, f.dels
        ));
    }

    let html = format!(
        "<!doctype html><html lang='en' data-theme='dark'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>OxideGit Diff · {short} — {}</title>\
<style>\
:root{{--bg:#0d1117;--panel:#161b22;--border:#30363d;--fg:#e6edf3;--muted:#8b949e;--accent:#58a6ff;--add-bg:#12261e;--add-fg:#3fb950;--del-bg:#2d1519;--del-fg:#f85149;--hunk:#1c2430;--empty:#11161d}}\
html[data-theme='light']{{--bg:#ffffff;--panel:#f6f8fa;--border:#d0d7de;--fg:#1f2328;--muted:#57606a;--accent:#0969da;--add-bg:#e6ffec;--add-fg:#1a7f37;--del-bg:#ffebe9;--del-fg:#cf222e;--hunk:#ddf4ff;--empty:#f0f3f6}}\
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--fg);font:13px/1.5 -apple-system,Segoe UI,Roboto,sans-serif}}\
header{{position:sticky;top:0;z-index:2;background:var(--panel);border-bottom:1px solid var(--border);padding:14px 20px;display:flex;flex-wrap:wrap;gap:12px;align-items:center;justify-content:space-between}}\
.meta{{min-width:0}}.title{{font-size:16px;font-weight:600;margin:0 0 3px}}.sub{{color:var(--muted);font-size:12px}}\
.badge{{font-family:Cascadia Mono,Consolas,monospace;color:var(--accent);background:var(--bg);border:1px solid var(--border);padding:2px 6px;border-radius:4px}}\
.controls{{display:flex;gap:8px;align-items:center;flex-wrap:wrap}}\
input,button{{background:var(--bg);color:var(--fg);border:1px solid var(--border);border-radius:6px;padding:5px 10px;font-size:12px}}\
button{{cursor:pointer}}button:hover{{border-color:var(--accent)}}button.on{{background:var(--accent);color:#fff;border-color:var(--accent)}}\
main{{max-width:1280px;margin:16px auto;padding:0 16px 40px}}\
details.file{{background:var(--panel);border:1px solid var(--border);border-radius:8px;margin-bottom:14px;overflow:hidden}}\
summary{{padding:9px 14px;cursor:pointer;display:flex;justify-content:space-between;align-items:center;font-family:Cascadia Mono,Consolas,monospace;font-size:12px;border-bottom:1px solid var(--border)}}\
.stats .p{{color:var(--add-fg)}}.stats .m{{color:var(--del-fg)}}\
table.diff{{width:100%;border-collapse:collapse;font:12px/1.45 Cascadia Mono,Consolas,monospace;table-layout:fixed}}\
table.diff td{{padding:1px 8px;white-space:pre-wrap;word-break:break-word;vertical-align:top}}\
td.mk{{width:26px;text-align:center;color:var(--muted);user-select:none}}tr.add td{{background:var(--add-bg)}}tr.add td.mk{{color:var(--add-fg)}}tr.del td{{background:var(--del-bg)}}tr.del td.mk{{color:var(--del-fg)}}\
tr.hunk td{{background:var(--hunk);color:var(--muted);padding:4px 10px}}td.add{{background:var(--add-bg)}}td.del{{background:var(--del-bg)}}td.empty{{background:var(--empty)}}\
body:not(.is-split) table.split{{display:none}}body.is-split table.unified{{display:none}}\
.foot{{text-align:center;color:var(--muted);font-size:11px;padding-top:8px}}\
</style></head><body>\
<header><div class='meta'><h1 class='title'>{}</h1><div class='sub'><span class='badge'>{short}</span> · {} · {} · {file_count} files · <span style='color:var(--add-fg)'>+{total_adds}</span> <span style='color:var(--del-fg)'>-{total_dels}</span></div></div>\
<div class='controls'><input id='flt' type='search' placeholder='Filter files…'><button id='btnU' class='on'>Unified</button><button id='btnS'>Split</button><button id='btnT'>Light / Dark</button></div></header>\
<main>{sections_html}<div class='foot'>Exported offline by OxideGit · Zero external dependencies</div></main>\
<script>\
const b=document.body,u=document.getElementById('btnU'),s=document.getElementById('btnS');\
u.onclick=()=>{{b.classList.remove('is-split');u.classList.add('on');s.classList.remove('on')}};\
s.onclick=()=>{{b.classList.add('is-split');s.classList.add('on');u.classList.remove('on')}};\
document.getElementById('btnT').onclick=()=>{{const h=document.documentElement;h.dataset.theme=h.dataset.theme==='dark'?'light':'dark'}};\
document.getElementById('flt').oninput=(e)=>{{const q=e.target.value.toLowerCase();document.querySelectorAll('details.file').forEach(d=>{{d.style.display=d.dataset.path.toLowerCase().includes(q)?'':'none'}})}};\
</script></body></html>",
        html_escape(title),
        html_escape(title),
        html_escape(author),
        html_escape(date),
    );

    std::fs::write(&out_path, html).map_err(|e| format!("Failed to write HTML diff: {e}"))?;
    Ok(out_path)
}

pub fn run_repo_gc(repo: &Path) -> Result<String, String> {
    run_git(repo, &["gc", "--auto"])
}

pub fn run_repo_prune(repo: &Path) -> Result<String, String> {
    run_git(repo, &["prune", "--expire=now"])
}

#[derive(Debug, Clone, Default)]
pub struct BisectStatus {
    pub active: bool,
    pub current_sha: String,
    pub current_subject: String,
    pub log_tail: Vec<String>,
}

pub fn fetch_bisect_status(repo: &Path) -> BisectStatus {
    let git_dir = resolve_git_dir(repo);
    let log_path = git_dir.join("BISECT_LOG");
    let active = log_path.exists();
    if !active {
        return BisectStatus::default();
    }
    let current_sha = run_git(repo, &["rev-parse", "--short", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let current_subject = run_git(repo, &["log", "-1", "--format=%s", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let log_tail = std::fs::read_to_string(&log_path)
        .ok()
        .map(|s| {
            s.lines()
                .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
                .rev()
                .take(6)
                .map(str::to_string)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        })
        .unwrap_or_default();
    BisectStatus {
        active: true,
        current_sha,
        current_subject,
        log_tail,
    }
}

pub fn bisect_start(repo: &Path, bad_ref: &str, good_ref: &str) -> Result<String, String> {
    run_git(repo, &["bisect", "start", bad_ref.trim(), good_ref.trim()])
}

pub fn bisect_mark(repo: &Path, verdict: &str) -> Result<String, String> {
    let v = match verdict {
        "good" | "bad" | "skip" => verdict,
        _ => return Err("Invalid bisect verdict.".to_string()),
    };
    run_git(repo, &["bisect", v])
}

pub fn bisect_reset(repo: &Path) -> Result<String, String> {
    run_git(repo, &["bisect", "reset"])
}

pub fn default_export_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let dl = PathBuf::from(&profile).join("Downloads");
            if dl.is_dir() {
                return dl;
            }
        }
    }
    std::env::temp_dir()
}

pub fn export_commit_patch(repo: &Path, hash: &str, out_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let dir_s = out_dir.to_string_lossy().into_owned();
    let out = run_git(repo, &["format-patch", "-1", hash, "-o", &dir_s])?;
    let path_str = out
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if path_str.is_empty() {
        Ok(out_dir.to_path_buf())
    } else {
        Ok(PathBuf::from(path_str))
    }
}

pub fn export_commit_zip(repo: &Path, hash: &str, out_dir: &Path) -> Result<PathBuf, String> {
    export_branch_zip(repo, hash, out_dir)
}

pub fn export_branch_zip(repo: &Path, git_ref: &str, out_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let safe_ref: String = git_ref
        .chars()
        .take(24)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name = repo
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "repo".to_string());
    let dest = out_dir.join(format!("{name}-{safe_ref}.zip"));
    let dest_s = dest.to_string_lossy().into_owned();
    run_git(
        repo,
        &["archive", "--format=zip", "-o", &dest_s, git_ref.trim()],
    )?;
    Ok(dest)
}

pub fn fetch_file_at_ref(repo: &Path, git_ref: &str, rel_path: &str) -> Result<String, String> {
    let spec = format!("{}:{}", git_ref.trim(), rel_path.trim().replace('\\', "/"));
    run_git(repo, &["show", &spec])
}

pub fn list_tags_with_messages(repo: &Path) -> Result<Vec<(String, String, String)>, String> {
    let out = run_git(
        repo,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)\t%(objectname:short)\t%(subject)",
            "refs/tags",
        ],
    )?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            let tag = parts.next()?.trim().to_string();
            let sha = parts.next().unwrap_or("").trim().to_string();
            let msg = parts.next().unwrap_or("").trim().to_string();
            if tag.is_empty() {
                None
            } else {
                Some((tag, sha, msg))
            }
        })
        .collect())
}

pub fn verify_commit_signature_detail(repo: &Path, hash: &str) -> Result<String, String> {
    run_git(
        repo,
        &[
            "log",
            "-1",
            "--show-signature",
            "--format=%H %G? %GS",
            hash.trim(),
        ],
    )
}

pub fn list_merged_branches(repo: &Path, base: &str) -> Result<Vec<String>, String> {
    let out = run_git(
        repo,
        &[
            "branch",
            "--merged",
            base.trim(),
            "--format=%(refname:short)",
        ],
    )?;
    Ok(out
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != base.trim())
        .map(str::to_string)
        .collect())
}

pub fn fetch_repo_git_dir_size_mb(repo: &Path) -> f64 {
    fn dir_bytes(p: &Path, depth: u8) -> u64 {
        if depth > 4 {
            return 0;
        }
        let mut total = 0u64;
        if let Ok(rd) = std::fs::read_dir(p) {
            for ent in rd.flatten() {
                if let Ok(meta) = ent.metadata() {
                    if meta.is_file() {
                        total += meta.len();
                    } else if meta.is_dir() {
                        total += dir_bytes(&ent.path(), depth + 1);
                    }
                }
            }
        }
        total
    }
    dir_bytes(&resolve_git_dir(repo), 0) as f64 / (1024.0 * 1024.0)
}

pub fn stash_push_path(repo: &Path, rel_path: &str, message: &str) -> Result<String, String> {
    run_git(
        repo,
        &["stash", "push", "-m", message.trim(), "--", rel_path.trim()],
    )
}

#[allow(dead_code)]
fn _export_commit_zip_unused_marker(
    repo: &Path,
    hash: &str,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let short: String = hash.chars().take(7).collect();
    let name = repo
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "repo".to_string());
    let dest = out_dir.join(format!("{name}-{short}.zip"));
    let dest_s = dest.to_string_lossy().into_owned();
    run_git(repo, &["archive", "--format=zip", "-o", &dest_s, hash])?;
    Ok(dest)
}

// ============================================================================
// Phase 10 #7 Code Search, Phase 8 SSH/Signing & Upstream Tracking
// ============================================================================

#[derive(Debug, Clone)]
pub struct CodeSearchHit {
    pub path: String,
    pub line: u32,
    pub snippet: String,
}

/// Fast repository-wide literal/regex code search via `git grep -n -I --untracked`.
pub fn search_repo_code(
    repo: &Path,
    query: &str,
    max_hits: usize,
) -> Result<Vec<CodeSearchHit>, String> {
    search_code_in_ref(repo, "", query, max_hits)
}

pub fn search_code_in_ref(
    repo: &Path,
    git_ref: &str,
    query: &str,
    max_hits: usize,
) -> Result<Vec<CodeSearchHit>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let mut cmd = git_cmd(repo);
    cmd.args(["grep", "-n", "-I", "-F", "--color=never", "-e", q]);
    let rf = git_ref.trim();
    if !rf.is_empty() {
        cmd.arg(rf);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    // Exit code 1 means "no matches", not an error.
    if !out.status.success() && out.status.code() != Some(1) {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let prefix = if rf.is_empty() {
        String::new()
    } else {
        format!("{rf}:")
    };
    let mut hits = Vec::new();
    for raw in stdout.lines() {
        if hits.len() >= max_hits {
            break;
        }
        let trimmed = if !prefix.is_empty() {
            raw.strip_prefix(&prefix).unwrap_or(raw)
        } else {
            raw
        };
        let mut p = trimmed.splitn(3, ':');
        let path = p.next().unwrap_or("").trim().replace('\\', "/");
        let line = p
            .next()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(1);
        let snippet = p.next().unwrap_or("").trim().to_string();
        if !path.is_empty() {
            hits.push(CodeSearchHit {
                path,
                line,
                snippet,
            });
        }
    }
    Ok(hits)
}

#[derive(Debug, Clone, Default)]
pub struct SshSigningStatus {
    pub ssh_keys: Vec<(String, String)>, // (filename, pubkey_content)
    pub agent_detected: bool,
    pub signing_enabled: bool,
    pub signing_format: String,
    pub signing_key: String,
}

pub fn user_ssh_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("USERPROFILE")
            .ok()
            .map(|p| PathBuf::from(p).join(".ssh"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("HOME")
            .ok()
            .map(|p| PathBuf::from(p).join(".ssh"))
    }
}

pub fn fetch_ssh_signing_status(repo: Option<&Path>) -> SshSigningStatus {
    let mut st = SshSigningStatus::default();
    if let Some(ssh_dir) = user_ssh_dir()
        && let Ok(rd) = std::fs::read_dir(&ssh_dir)
    {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) == Some("pub")
                && let Ok(content) = std::fs::read_to_string(&p)
            {
                let name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let trimmed = content.trim().to_string();
                if !trimmed.is_empty() {
                    st.ssh_keys.push((name, trimmed));
                }
            }
        }
    }
    st.agent_detected = std::env::var("SSH_AUTH_SOCK").is_ok_and(|v| !v.trim().is_empty());
    #[cfg(target_os = "windows")]
    if !st.agent_detected
        && let Ok(out) = Command::new("ssh-add")
            .arg("-l")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    {
        // Exit 0 (keys listed) or 1 (no identities, agent running) means ssh-agent is reachable.
        if matches!(out.status.code(), Some(0) | Some(1)) {
            st.agent_detected = true;
        }
    }
    if let Some(r) = repo {
        st.signing_enabled = run_git(r, &["config", "--get", "commit.gpgsign"])
            .map(|s| s.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        st.signing_format = run_git(r, &["config", "--get", "gpg.format"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        st.signing_key = run_git(r, &["config", "--get", "user.signingkey"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
    }
    if st.signing_format.is_empty() {
        st.signing_format = "ssh".to_string();
    }
    st
}

pub fn generate_ssh_ed25519(comment: &str) -> Result<PathBuf, String> {
    let ssh_dir =
        user_ssh_dir().ok_or_else(|| "Cannot determine user .ssh directory.".to_string())?;
    std::fs::create_dir_all(&ssh_dir).map_err(|e| e.to_string())?;
    let key_path = ssh_dir.join("id_ed25519_oxide");
    if key_path.exists() {
        return Ok(key_path.with_extension("pub"));
    }
    let key_s = key_path.to_string_lossy().into_owned();
    let mut cmd = Command::new("ssh-keygen");
    cmd.args([
        "-t",
        "ed25519",
        "-C",
        comment.trim(),
        "-f",
        &key_s,
        "-N",
        "",
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed launching ssh-keygen: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(PathBuf::from(format!("{key_s}.pub")))
}

pub fn set_commit_signing(
    repo: &Path,
    enabled: bool,
    format: &str,
    signing_key: &str,
) -> Result<(), String> {
    run_git(
        repo,
        &[
            "config",
            "--local",
            "commit.gpgsign",
            if enabled { "true" } else { "false" },
        ],
    )?;
    if enabled {
        let fmt = if format.trim().is_empty() {
            "ssh"
        } else {
            format.trim()
        };
        run_git(repo, &["config", "--local", "gpg.format", fmt])?;
        if !signing_key.trim().is_empty() {
            run_git(
                repo,
                &["config", "--local", "user.signingkey", signing_key.trim()],
            )?;
        }
    }
    Ok(())
}

pub fn set_branch_upstream(
    repo: &Path,
    local_branch: &str,
    remote: &str,
    remote_branch: &str,
) -> Result<(), String> {
    let target = format!("{}/{}", remote.trim(), remote_branch.trim());
    run_git(
        repo,
        &["branch", "--set-upstream-to", &target, local_branch.trim()],
    )
    .map(|_| ())
}

// ============================================================================
// Git Config & Aliases, Annotated Tags
// ============================================================================

pub fn list_local_git_config(repo: &Path) -> Vec<(String, String)> {
    let Ok(out) = run_git(repo, &["config", "--local", "--list"]) else {
        return Vec::new();
    };
    out.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

pub fn list_git_aliases(repo: &Path) -> Vec<(String, String)> {
    let Ok(out) = run_git(repo, &["config", "--get-regexp", "^alias\\."]) else {
        return Vec::new();
    };
    out.lines()
        .filter_map(|l| {
            let trimmed = l.trim();
            let (k, v) = trimmed.split_once(' ')?;
            let name = k.strip_prefix("alias.")?;
            Some((name.to_string(), v.trim().to_string()))
        })
        .collect()
}

pub fn set_git_alias(repo: &Path, name: &str, command: &str) -> Result<(), String> {
    let n = name.trim();
    let c = command.trim();
    if n.is_empty() || c.is_empty() {
        return Err("Alias name and command are required.".to_string());
    }
    let key = format!("alias.{n}");
    run_git(repo, &["config", "--local", &key, c]).map(|_| ())
}

pub fn remove_git_alias(repo: &Path, name: &str) -> Result<(), String> {
    let key = format!("alias.{}", name.trim());
    run_git(repo, &["config", "--local", "--unset", &key]).map(|_| ())
}

pub fn create_annotated_tag(
    repo: &Path,
    name: &str,
    target: &str,
    message: &str,
) -> Result<(), String> {
    let n = name.trim();
    let m = message.trim();
    if m.is_empty() {
        run_git(repo, &["tag", n, target]).map(|_| ())
    } else {
        run_git(repo, &["tag", "-a", n, "-m", m, target]).map(|_| ())
    }
}

pub fn fetch_working_diff_opts(
    repo: &Path,
    entry: &FileEntry,
    ignore_ws: bool,
) -> Result<FileDiff, String> {
    fetch_working_diff_ctx(repo, entry, ignore_ws, 3)
}

pub fn fetch_working_diff_ctx(
    repo: &Path,
    entry: &FileEntry,
    ignore_ws: bool,
    context_lines: u32,
) -> Result<FileDiff, String> {
    if !ignore_ws && context_lines == 3 {
        return fetch_working_diff(repo, entry);
    }
    if entry.status == FileStatusKind::Untracked {
        return fetch_working_diff(repo, entry);
    }
    let ctx_flag = format!("-U{context_lines}");
    let t0 = Instant::now();
    let mut args: Vec<&str> = vec!["diff"];
    if entry.staged {
        args.push("--cached");
    }
    if ignore_ws {
        args.push("-w");
    }
    args.extend([
        "-M",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        &ctx_flag,
        "--",
        &entry.path,
    ]);
    let raw = run_git(repo, &args)?;
    Ok(parse_unified_diff(
        &entry.path,
        &raw,
        "git-cli",
        t0.elapsed().as_secs_f64() * 1000.0,
    ))
}

fn run_git_with_stdin(repo: &Path, args: &[&str], stdin_data: &str) -> Result<String, String> {
    let mut cmd = git_cmd(repo);
    cmd.args(args).stdin(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_data.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        })
    }
}

/// Builds a valid unified patch for a single hunk (`hunk_idx`, 0-based) in `diff`.
pub fn build_hunk_patch(diff: &FileDiff, hunk_idx: usize) -> Option<String> {
    let mut cur_hunk: Option<usize> = None;
    let mut header: Option<&str> = None;
    let mut body = Vec::new();
    let mut next_idx = 0usize;

    for line in &diff.lines {
        if line.kind == DiffLineKind::Hunk {
            if cur_hunk == Some(hunk_idx) {
                break;
            }
            cur_hunk = Some(next_idx);
            if next_idx == hunk_idx {
                header = Some(line.text.as_str());
            }
            next_idx += 1;
            continue;
        }
        if cur_hunk == Some(hunk_idx) {
            match line.kind {
                DiffLineKind::Context => body.push(format!(" {}", line.text)),
                DiffLineKind::Add => body.push(format!("+{}", line.text)),
                DiffLineKind::Delete => body.push(format!("-{}", line.text)),
                DiffLineKind::Note => body.push(format!("\\ {}", line.text)),
                _ => {}
            }
        }
    }

    let hdr = header?;
    if body.is_empty() {
        return None;
    }
    Some(format!(
        "--- a/{}\n+++ b/{}\n{}\n{}\n",
        diff.path,
        diff.path,
        hdr,
        body.join("\n")
    ))
}

pub fn stage_hunk_patch(repo: &Path, patch: &str, reverse: bool) -> Result<(), String> {
    let args: &[&str] = if reverse {
        &["apply", "--cached", "--reverse", "--unidiff-zero", "-"]
    } else {
        &["apply", "--cached", "--unidiff-zero", "-"]
    };
    run_git_with_stdin(repo, args, patch).map(|_| ())
}

pub fn discard_hunk_patch(repo: &Path, patch: &str) -> Result<(), String> {
    run_git_with_stdin(repo, &["apply", "--reverse", "--unidiff-zero", "-"], patch).map(|_| ())
}

/// Builds a minimal 0-context unified patch for staging/unstaging a single added or deleted line.
/// Computes the enclosing `old_line`/`new_line` anchors so real parsed diffs (where `Add` lines have
/// `old_line == 0` and `Delete` lines have `new_line == 0`) apply at the exact target line.
pub fn build_single_line_patch(diff: &FileDiff, line_idx: usize) -> Option<String> {
    let ln = diff.lines.get(line_idx)?;
    if !matches!(ln.kind, DiffLineKind::Add | DiffLineKind::Delete) {
        return None;
    }

    let mut old_anchor = 0u32;
    let mut new_anchor = 0u32;
    for prev in &diff.lines[..line_idx] {
        match prev.kind {
            DiffLineKind::Hunk => {
                // Parse "@@ -old_start[,cnt] +new_start[,cnt] @@" as starting anchor - 1.
                if let Some((o, n)) = parse_hunk_starts(&prev.text) {
                    old_anchor = o.saturating_sub(1);
                    new_anchor = n.saturating_sub(1);
                } else {
                    old_anchor = prev.old_line.saturating_sub(1);
                    new_anchor = prev.new_line.saturating_sub(1);
                }
            }
            DiffLineKind::Context => {
                old_anchor = if prev.old_line > 0 {
                    prev.old_line
                } else {
                    old_anchor + 1
                };
                new_anchor = if prev.new_line > 0 {
                    prev.new_line
                } else {
                    new_anchor + 1
                };
            }
            DiffLineKind::Delete => {
                old_anchor = if prev.old_line > 0 {
                    prev.old_line
                } else {
                    old_anchor + 1
                };
            }
            DiffLineKind::Add => {
                new_anchor = if prev.new_line > 0 {
                    prev.new_line
                } else {
                    new_anchor + 1
                };
            }
            _ => {}
        }
    }

    let hdr = match ln.kind {
        DiffLineKind::Add => {
            let old_pos = if ln.old_line > 0 {
                ln.old_line
            } else {
                old_anchor
            };
            let new_pos = if ln.new_line > 0 {
                ln.new_line
            } else {
                new_anchor + 1
            };
            format!("@@ -{},0 +{},1 @@", old_pos, new_pos.max(1))
        }
        DiffLineKind::Delete => {
            let old_pos = if ln.old_line > 0 {
                ln.old_line
            } else {
                old_anchor + 1
            };
            let new_pos = if ln.new_line > 0 {
                ln.new_line
            } else {
                new_anchor
            };
            format!("@@ -{},1 +{},0 @@", old_pos.max(1), new_pos)
        }
        _ => return None,
    };
    let sign = ln.kind.prefix();
    Some(format!(
        "--- a/{}\n+++ b/{}\n{}\n{}{}\n",
        diff.path, diff.path, hdr, sign, ln.text
    ))
}

fn parse_hunk_starts(header: &str) -> Option<(u32, u32)> {
    let rest = header.strip_prefix("@@ -")?;
    let (old_part, after_old) = rest.split_once(" +")?;
    let new_part = after_old.split_whitespace().next()?;
    let old_start = old_part.split(',').next()?.parse::<u32>().ok()?;
    let new_start = new_part.split(',').next()?.parse::<u32>().ok()?;
    Some((old_start, new_start))
}

/// Detects whether `.git/index.lock` exists and returns `(path, age_secs)`.
pub fn detect_index_lock(repo: &Path) -> Option<(PathBuf, u64)> {
    let lock = resolve_git_dir(repo).join("index.lock");
    let meta = std::fs::metadata(&lock).ok()?;
    let age_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((lock, age_secs))
}

/// Removes a stale `.git/index.lock` file after explicit user confirmation.
pub fn remove_index_lock(repo: &Path) -> Result<(), String> {
    let lock = resolve_git_dir(repo).join("index.lock");
    if !lock.exists() {
        return Ok(());
    }
    std::fs::remove_file(&lock).map_err(|e| format!("Failed to remove index.lock: {e}"))
}

pub fn remove_remote(repo: &Path, name: &str) -> Result<(), String> {
    run_git(repo, &["remote", "remove", name.trim()]).map(|_| ())
}

pub fn set_remote(repo: &Path, name: &str, url: &str) -> Result<(), String> {
    let n = name.trim();
    let u = url.trim();
    if n.is_empty() || u.is_empty() {
        return Err("Remote name and URL are required.".to_string());
    }
    run_git(repo, &["remote", "set-url", n, u])
        .or_else(|_| run_git(repo, &["remote", "add", n, u]))
        .map(|_| ())
}

/// Returns true for common raster image formats eligible for visual diff preview info.
pub fn is_image_path(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".gif")
        || lower.ends_with(".webp")
        || lower.ends_with(".bmp")
}

/// Returns `(head_size_bytes, working_size_bytes)` for an image or binary file.
pub fn file_size_compare(repo: &Path, rel_path: &str) -> (Option<u64>, Option<u64>) {
    let before = run_git(repo, &["cat-file", "-s", &format!("HEAD:{rel_path}")])
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());
    let after = std::fs::metadata(repo.join(rel_path))
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len());
    (before, after)
}

/// Extracts `HEAD:<rel_path>` bytes to a temp cache file so GPUI `img(PathBuf)` can render
/// side-by-side BEFORE (HEAD) vs AFTER (WORKING) image diffs without blocking on re-paints.
pub fn extract_head_image_file(repo: &Path, rel_path: &str) -> Option<PathBuf> {
    let ext = rel_path
        .rsplit('.')
        .next()
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.len() <= 8)?;
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
        .args(["show", &format!("HEAD:{rel_path}")]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    let dir = std::env::temp_dir().join("oxide-git-img-cache");
    let _ = std::fs::create_dir_all(&dir);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in repo
        .to_string_lossy()
        .as_bytes()
        .iter()
        .chain(b":")
        .chain(rel_path.as_bytes())
        .chain(&(out.stdout.len() as u64).to_le_bytes())
    {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let target = dir.join(format!("head-{h:016x}.{ext}"));
    if !target.exists() {
        std::fs::write(&target, &out.stdout).ok()?;
    }
    Some(target)
}

/// Reads repo-local `(user.name, user.email)` config values.
pub fn get_local_identity(repo: &Path) -> (String, String) {
    let name = run_git(repo, &["config", "--local", "--get", "user.name"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let email = run_git(repo, &["config", "--local", "--get", "user.email"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    (name, email)
}

/// Sets repo-local `user.name` and/or `user.email`.
pub fn set_local_identity(repo: &Path, name: &str, email: &str) -> Result<(), String> {
    let n = name.trim();
    let e = email.trim();
    if !n.is_empty() {
        run_git(repo, &["config", "--local", "user.name", n])?;
    }
    if !e.is_empty() {
        run_git(repo, &["config", "--local", "user.email", e])?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupBranch {
    pub name: String,
    pub merged: bool,
    pub upstream_gone: bool,
    pub last_commit_rel: String,
    pub age_days: u64,
}

/// Lists merged and stale (`[gone]` upstream or > 30 days old) local branches eligible for safe cleanup.
/// Excludes the current branch and any protected branch (`main`, `master`, etc.).
pub fn list_cleanup_branches(
    repo: &Path,
    protected: &[String],
) -> Result<Vec<CleanupBranch>, String> {
    let current = run_git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let merged_out = run_git(
        repo,
        &["branch", "--format=%(refname:short)", "--merged", "HEAD"],
    )
    .unwrap_or_default();
    let merged_set: std::collections::HashSet<String> = merged_out
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let fmt =
        "%(refname:short)\t%(upstream:track)\t%(committerdate:unix)\t%(committerdate:relative)";
    let out = run_git(
        repo,
        &["for-each-ref", &format!("--format={fmt}"), "refs/heads"],
    )?;
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut items = Vec::new();
    for line in out.lines() {
        let mut parts = line.splitn(4, '\t');
        let name = parts.next().unwrap_or("").trim().to_string();
        if name.is_empty() || name == current {
            continue;
        }
        if protected.iter().any(|p| p.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let track = parts.next().unwrap_or("");
        let unix = parts
            .next()
            .unwrap_or("0")
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let rel = parts.next().unwrap_or("").trim().to_string();
        let age_days = if unix > 0 && now_unix > unix {
            (now_unix - unix) / 86_400
        } else {
            0
        };
        let merged = merged_set.contains(&name);
        let upstream_gone = track.contains("[gone]");
        if merged || upstream_gone || age_days >= 30 {
            items.push(CleanupBranch {
                name,
                merged,
                upstream_gone,
                last_commit_rel: rel,
                age_days,
            });
        }
    }
    items.sort_by(|a, b| {
        (b.merged, b.upstream_gone, b.age_days)
            .cmp(&(a.merged, a.upstream_gone, a.age_days))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(items)
}

/// Safely deletes local branches using `git branch -d` (refuses unmerged work).
pub fn delete_branches_safe(repo: &Path, branches: &[String]) -> (Vec<String>, Vec<String>) {
    let mut deleted = Vec::new();
    let mut errors = Vec::new();
    for b in branches {
        match run_git(repo, &["branch", "-d", b]) {
            Ok(_) => deleted.push(b.clone()),
            Err(e) => errors.push(format!("{b}: {e}")),
        }
    }
    (deleted, errors)
}

/// Detects dominant line ending style of a working-tree text file (`"CRLF"`, `"LF"`, or `"Mixed"`).
pub fn detect_line_endings(repo: &Path, rel_path: &str) -> Option<&'static str> {
    use std::io::Read;
    let full = repo.join(rel_path);
    let mut data = Vec::new();
    std::fs::File::open(&full)
        .ok()?
        .take(65_536)
        .read_to_end(&mut data)
        .ok()?;
    let sample = &data[..];
    if sample.contains(&0) {
        return None;
    }
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut i = 0usize;
    while i < sample.len() {
        if sample[i] == b'\r' && i + 1 < sample.len() && sample[i + 1] == b'\n' {
            crlf += 1;
            i += 2;
            continue;
        }
        if sample[i] == b'\n' {
            lf += 1;
        }
        i += 1;
    }
    match (crlf > 0, lf > 0) {
        (true, true) => Some("Mixed"),
        (true, false) => Some("CRLF"),
        (false, true) => Some("LF"),
        _ => None,
    }
}

/// Enables `core.fsmonitor`, `core.untrackedCache`, and writes a reachable `commit-graph`.
pub fn enable_repo_speedups(repo: &Path) -> Result<String, String> {
    let _ = run_git(repo, &["config", "core.fsmonitor", "true"]);
    let _ = run_git(repo, &["config", "core.untrackedCache", "true"]);
    let _ = run_git(repo, &["commit-graph", "write", "--reachable"]);
    Ok("Enabled fsmonitor, untrackedCache & updated commit-graph".to_string())
}

fn conflict_draft_path(repo: &Path, rel_path: &str) -> PathBuf {
    let base = {
        #[cfg(target_os = "windows")]
        {
            std::env::var("APPDATA")
                .map(|a| PathBuf::from(a).join("OxideGit").join("conflict-drafts"))
                .unwrap_or_else(|_| std::env::temp_dir().join("oxide-git-conflict-drafts"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::env::temp_dir().join("oxide-git-conflict-drafts")
        }
    };
    let mut h: u64 = 0xcbf29ce484222325;
    for b in repo
        .to_string_lossy()
        .as_bytes()
        .iter()
        .chain(b"::")
        .chain(rel_path.as_bytes())
    {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    base.join(format!("draft-{h:016x}.txt"))
}

pub fn save_conflict_draft(repo: &Path, rel_path: &str, text: &str) {
    let path = conflict_draft_path(repo, rel_path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, text);
}

pub fn load_conflict_draft(repo: &Path, rel_path: &str) -> Option<String> {
    std::fs::read_to_string(conflict_draft_path(repo, rel_path)).ok()
}

pub fn clear_conflict_draft(repo: &Path, rel_path: &str) {
    let _ = std::fs::remove_file(conflict_draft_path(repo, rel_path));
}

/// Returns `Some("Non-UTF-8")` if a non-binary working-tree file contains invalid UTF-8 bytes.
pub fn detect_text_encoding(repo: &Path, rel_path: &str) -> Option<&'static str> {
    let data = std::fs::read(repo.join(rel_path)).ok()?;
    let sample = &data[..data.len().min(65_536)];
    if sample.contains(&0) {
        return None;
    }
    if std::str::from_utf8(sample).is_err() {
        Some("Non-UTF-8")
    } else {
        None
    }
}

/// Inspects a repository for environment/path warnings (bare repo, WSL/network UNC path, Windows longpaths).
pub fn detect_repo_warnings(repo: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    let s = repo.to_string_lossy();
    let low = s.to_ascii_lowercase();
    if low.starts_with(r"\\wsl") || low.starts_with("//wsl") {
        warnings.push("WSL network path — performance may be slower than native NTFS".to_string());
    } else if s.starts_with(r"\\") {
        warnings.push("Network/UNC path detected — file watching may be limited".to_string());
    }
    if run_git(repo, &["rev-parse", "--is-bare-repository"])
        .is_ok_and(|out| out.trim().eq_ignore_ascii_case("true"))
    {
        warnings.push("Bare repository — working-tree staging & diffs are unavailable".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let lp = run_git(repo, &["config", "--get", "core.longpaths"]).unwrap_or_default();
        if lp.trim() != "true" {
            warnings.push(
                "Windows long paths disabled (set core.longpaths=true if >260 chars)".to_string(),
            );
        }
        let ac = run_git(repo, &["config", "--get", "core.autocrlf"]).unwrap_or_default();
        if ac.trim().eq_ignore_ascii_case("false") {
            warnings.push(
                "core.autocrlf is false on Windows — mixed CRLF/LF diffs may occur".to_string(),
            );
        }
        if let Ok(ls) = run_git(repo, &["ls-files"]) {
            let mut seen = std::collections::HashSet::new();
            for line in ls.lines().take(5_000) {
                let low_p = line.to_ascii_lowercase();
                if !seen.insert(low_p) {
                    warnings.push(format!("Case-only duplicate path detected (e.g. '{line}')"));
                    break;
                }
            }
        }
    }
    warnings
}

/// Checks whether per-user Windows Explorer context-menu integration ("Open with OxideGit") is registered.
pub fn is_explorer_integration_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("reg");
        cmd.args(["query", r"HKCU\Software\Classes\Directory\shell\OxideGit"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.output().is_ok_and(|o| o.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Registers per-user (no admin) Windows Explorer right-click menu entries for folders & folder backgrounds.
pub fn install_explorer_integration(exe_path: &Path) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let exe = exe_path.to_string_lossy();
        let dir_key = r"HKCU\Software\Classes\Directory\shell\OxideGit";
        let dir_cmd = r"HKCU\Software\Classes\Directory\shell\OxideGit\command";
        let bg_key = r"HKCU\Software\Classes\Directory\Background\shell\OxideGit";
        let bg_cmd = r"HKCU\Software\Classes\Directory\Background\shell\OxideGit\command";
        for args in [
            vec!["add", dir_key, "/ve", "/d", "Open with OxideGit", "/f"],
            vec!["add", dir_key, "/v", "Icon", "/d", &exe, "/f"],
            vec![
                "add",
                dir_cmd,
                "/ve",
                "/d",
                &format!("\"{exe}\" \"%1\""),
                "/f",
            ],
            vec!["add", bg_key, "/ve", "/d", "Open with OxideGit", "/f"],
            vec!["add", bg_key, "/v", "Icon", "/d", &exe, "/f"],
            vec![
                "add",
                bg_cmd,
                "/ve",
                "/d",
                &format!("\"{exe}\" \"%V\""),
                "/f",
            ],
        ] {
            let mut cmd = Command::new("reg");
            cmd.args(&args).creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| format!("reg.exe failed: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
        }
        Ok("Installed \"Open with OxideGit\" in Windows Explorer".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe_path;
        Err("Explorer integration is Windows-only.".to_string())
    }
}

/// Removes per-user Windows Explorer right-click menu entries.
pub fn remove_explorer_integration() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        for key in [
            r"HKCU\Software\Classes\Directory\shell\OxideGit",
            r"HKCU\Software\Classes\Directory\Background\shell\OxideGit",
        ] {
            let mut cmd = Command::new("reg");
            cmd.args(["delete", key, "/f"])
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output();
        }
        Ok("Removed \"Open with OxideGit\" from Windows Explorer".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("Not applicable on this OS.".to_string())
    }
}

/// Checks whether OxideGit is registered in Windows HKCU Run startup entries.
pub fn is_start_with_windows_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("reg");
        cmd.args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "OxideGit",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.output().is_ok_and(|o| o.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Registers or removes per-user Windows login auto-start (no admin required).
pub fn set_start_with_windows(enable: bool, exe_path: &Path) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let mut cmd = Command::new("reg");
        if enable {
            let val = format!("\"{}\"", exe_path.to_string_lossy());
            cmd.args([
                "add", key, "/v", "OxideGit", "/t", "REG_SZ", "/d", &val, "/f",
            ]);
        } else {
            cmd.args(["delete", key, "/v", "OxideGit", "/f"]);
        }
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().map_err(|e| format!("reg.exe failed: {e}"))?;
        if enable && !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(if enable {
            "Enabled launch at Windows sign-in".to_string()
        } else {
            "Disabled launch at Windows sign-in".to_string()
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (enable, exe_path);
        Err("Start with Windows is Windows-only.".to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebaseAction {
    Pick,
    Fixup,
    Squash,
    Drop,
}

impl RebaseAction {
    pub fn as_git_cmd(self) -> &'static str {
        match self {
            Self::Pick => "pick",
            Self::Fixup => "fixup",
            Self::Squash => "squash",
            Self::Drop => "drop",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pick => "Pick",
            Self::Fixup => "Fixup",
            Self::Squash => "Squash",
            Self::Drop => "Drop",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Pick => Self::Fixup,
            Self::Fixup => Self::Squash,
            Self::Squash => Self::Drop,
            Self::Drop => Self::Pick,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseTodoEntry {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub action: RebaseAction,
}

/// Lists up to `count` recent commits ordered **oldest-first** (exact execution order for `git rebase -i`)
/// together with the base ref (`--root` if history has <= `count` commits).
pub fn list_rebase_commits(
    repo: &Path,
    count: usize,
) -> Result<(String, Vec<RebaseTodoEntry>), String> {
    let limit = count.clamp(2, 50);
    let out = run_git(
        repo,
        &["log", "-n", &limit.to_string(), "--format=%H\t%h\t%s"],
    )?;
    let mut entries = Vec::new();
    for line in out.lines() {
        let mut parts = line.splitn(3, '\t');
        let hash = parts.next().unwrap_or("").trim().to_string();
        let short_hash = parts.next().unwrap_or("").trim().to_string();
        let subject = parts.next().unwrap_or("").trim().to_string();
        if hash.is_empty() {
            continue;
        }
        entries.push(RebaseTodoEntry {
            hash,
            short_hash,
            subject,
            action: RebaseAction::Pick,
        });
    }
    if entries.len() < 2 {
        return Err("Need at least 2 commits to run interactive rebase.".to_string());
    }
    // Reverse so oldest commit is first.
    entries.reverse();
    let oldest = &entries[0].hash;
    let base_ref = match run_git(repo, &["rev-parse", "--verify", &format!("{oldest}^")]) {
        Ok(parent) => parent.trim().to_string(),
        Err(_) => "--root".to_string(),
    };
    Ok((base_ref, entries))
}

/// Creates a `fixup!` commit targeting `target_hash` from currently staged changes.
pub fn create_fixup_commit(repo: &Path, target_hash: &str) -> Result<String, String> {
    run_git(repo, &["commit", &format!("--fixup={target_hash}")])
}

/// Fetches a GitHub PR ref (`pull/<N>/head`) into local branch `pr-<N>` and checks it out.
/// Works seamlessly for fork PRs AND when `pr-<N>` is already checked out, without overwriting
/// local unpushed commits on `pr-<N>`.
pub fn checkout_pr_branch(repo: &Path, pr_number: u64) -> Result<String, String> {
    let local_branch = format!("pr-{pr_number}");
    // Fetch to FETCH_HEAD first so Git never refuses when `pr-<N>` is currently checked out.
    run_git(
        repo,
        &["fetch", "origin", &format!("pull/{pr_number}/head")],
    )?;
    let current = run_git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if current == local_branch {
        match run_git(repo, &["merge", "--ff-only", "FETCH_HEAD"]) {
            Ok(out) => {
                let low = out.to_ascii_lowercase();
                if low.contains("already up to date") || low.contains("already up-to-date") {
                    Ok(format!(
                        "Already on PR #{pr_number} ('{local_branch}') — up to date with GitHub"
                    ))
                } else {
                    Ok(format!(
                        "Updated PR #{pr_number} ('{local_branch}') to latest remote commits"
                    ))
                }
            }
            Err(e) => Err(format!(
                "Already on '{local_branch}', but it diverged from GitHub PR #{pr_number} ({}). Commit/stash or reset before updating.",
                e.trim()
            )),
        }
    } else {
        // Protect local unpushed commits on an existing `pr-<N>` branch: only move it with `-B`
        // when it doesn't exist yet or is already an ancestor of FETCH_HEAD (pure fast-forward).
        let local_ref = format!("refs/heads/{local_branch}");
        let local_exists = run_git(repo, &["show-ref", "--verify", "--quiet", &local_ref]).is_ok();
        if local_exists
            && run_git(
                repo,
                &["merge-base", "--is-ancestor", &local_ref, "FETCH_HEAD"],
            )
            .is_err()
        {
            return Err(format!(
                "Local branch '{local_branch}' has commits not on GitHub PR #{pr_number}. Switch to '{local_branch}' and push, rebase, or delete it before overwriting."
            ));
        }
        run_git(repo, &["checkout", "-B", &local_branch, "FETCH_HEAD"])?;
        Ok(format!(
            "Checked out PR #{pr_number} as branch '{local_branch}'"
        ))
    }
}

/// Checks out PR `#<pr_number>` (`pr-<N>`) and starts merging `origin/<base_ref>` into it
/// so any GitHub merge conflicts appear immediately inside Changes → Conflicts.
pub fn checkout_pr_and_merge_base(
    repo: &Path,
    pr_number: u64,
    base_ref: &str,
) -> Result<String, String> {
    let base = base_ref.trim();
    if base.is_empty() {
        return checkout_pr_branch(repo, pr_number);
    }
    let local_branch = format!("pr-{pr_number}");
    // Check for an active conflict on `pr-<N>` BEFORE calling checkout_pr_branch(), because
    // `git merge --ff-only FETCH_HEAD` fails while unmerged files are present.
    let current = run_git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if current == local_branch {
        let existing = list_conflicted_files(repo).unwrap_or_default();
        if !existing.is_empty() {
            let w = if existing.len() == 1 { "file" } else { "files" };
            return Ok(format!(
                "PR #{pr_number} already has {} conflicted {w} ready to resolve in Changes",
                existing.len()
            ));
        }
    }
    let _ = checkout_pr_branch(repo, pr_number)?;
    let existing = list_conflicted_files(repo).unwrap_or_default();
    if !existing.is_empty() {
        let w = if existing.len() == 1 { "file" } else { "files" };
        return Ok(format!(
            "PR #{pr_number} already has {} conflicted {w} ready to resolve in Changes",
            existing.len()
        ));
    }
    run_git(repo, &["fetch", "origin", base])?;
    match run_git(repo, &["merge", "--no-edit", "FETCH_HEAD"]) {
        Ok(out) => {
            let low = out.to_ascii_lowercase();
            if low.contains("already up to date") || low.contains("already up-to-date") {
                Ok(format!(
                    "PR #{pr_number} is already up to date with '{base}' — no conflicts to resolve"
                ))
            } else {
                Ok(format!(
                    "Merged 'origin/{base}' into 'pr-{pr_number}' cleanly — no conflicts"
                ))
            }
        }
        Err(e) => {
            let conflicts = list_conflicted_files(repo).unwrap_or_default();
            if !conflicts.is_empty() {
                let w = if conflicts.len() == 1 {
                    "file"
                } else {
                    "files"
                };
                Ok(format!(
                    "Started merging 'origin/{base}' into 'pr-{pr_number}' — {} conflicted {w} ready in Changes",
                    conflicts.len()
                ))
            } else {
                let detail = e.trim();
                if detail.is_empty() {
                    Err(format!(
                        "Could not merge 'origin/{base}' into 'pr-{pr_number}'. Commit or stash local changes first."
                    ))
                } else {
                    Err(format!(
                        "Could not merge 'origin/{base}' into 'pr-{pr_number}': {detail}"
                    ))
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CherryPickCommit {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub author: String,
    pub relative_time: String,
    pub is_merge: bool,
    pub already_applied: bool,
    pub is_new: bool,
}

#[derive(Debug, Clone)]
pub struct CherryPickCompareData {
    pub source_branch: String,
    pub target_branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub source_commits: Vec<CherryPickCommit>,
    pub target_commits: Vec<CherryPickCommit>,
    pub elapsed_ms: f64,
}

fn collect_patch_ids(
    repo: &Path,
    branch: &str,
    max_commits: usize,
) -> std::collections::HashSet<String> {
    let mut ids = std::collections::HashSet::new();
    let range_arg = format!("-n{max_commits}");
    let mut log_cmd = git_cmd(repo);
    log_cmd
        .args([
            "log",
            "--no-ext-diff",
            &range_arg,
            "-p",
            "--no-merges",
            "--pretty=format:commit %H",
            branch,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(log_out) = log_cmd.output() else {
        return ids;
    };
    if !log_out.status.success() || log_out.stdout.is_empty() {
        return ids;
    }
    let mut pid_cmd = git_cmd(repo);
    pid_cmd
        .args(["patch-id", "--stable"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = pid_cmd.spawn() else {
        return ids;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&log_out.stdout);
    }
    if let Ok(out) = child.wait_with_output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(pid) = line.split_whitespace().next()
                && !pid.is_empty()
            {
                ids.insert(pid.to_string());
            }
        }
    }
    ids
}

fn commit_patch_id_map(
    repo: &Path,
    branch: &str,
    max_commits: usize,
) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let range_arg = format!("-n{max_commits}");
    let mut log_cmd = git_cmd(repo);
    log_cmd
        .args([
            "log",
            "--no-ext-diff",
            &range_arg,
            "-p",
            "--no-merges",
            "--pretty=format:commit %H",
            branch,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(log_out) = log_cmd.output() else {
        return map;
    };
    if !log_out.status.success() || log_out.stdout.is_empty() {
        return map;
    }
    let mut pid_cmd = git_cmd(repo);
    pid_cmd
        .args(["patch-id", "--stable"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = pid_cmd.spawn() else {
        return map;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&log_out.stdout);
    }
    if let Ok(out) = child.wait_with_output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut parts = line.split_whitespace();
            if let (Some(pid), Some(sha)) = (parts.next(), parts.next()) {
                map.insert(sha.to_string(), pid.to_string());
            }
        }
    }
    map
}

fn load_branch_commits_gix(
    repo: &Path,
    branch: &str,
    max_commits: usize,
    now_secs: i64,
) -> Result<Vec<CherryPickCommit>, String> {
    let r = gix::open(repo).map_err(|e| e.to_string())?;
    let oid = r
        .rev_parse_single(branch)
        .map_err(|e| e.to_string())?
        .object()
        .map_err(|e| e.to_string())?
        .peel_to_commit()
        .map_err(|e| e.to_string())?
        .id;
    let walk = r.rev_walk([oid]).all().map_err(|e| e.to_string())?;
    let hash_kind = r.object_hash();
    let mut list = Vec::with_capacity(max_commits);
    let mut obj_buf: Vec<u8> = Vec::with_capacity(1024);
    for info in walk.take(max_commits) {
        let info = info.map_err(|e| e.to_string())?;
        let data = gix::prelude::FindExt::find(&r.objects, &info.id, &mut obj_buf)
            .map_err(|e| e.to_string())?;
        let raw =
            gix::objs::CommitRef::from_bytes(data.data, hash_kind).map_err(|e| e.to_string())?;
        let msg = raw.message();
        let author = raw.author().map_err(|e| e.to_string())?;
        let hash = oid_to_hex_string(&info.id);
        let short_hash = hash[..7.min(hash.len())].to_string();
        let ts = author.time().map(|t| t.seconds).unwrap_or(0);
        list.push(CherryPickCommit {
            hash,
            short_hash,
            subject: msg.title.to_string(),
            author: author.name.to_string(),
            relative_time: format_relative_time_at(ts, now_secs),
            is_merge: info.parent_ids.len() > 1,
            already_applied: false,
            is_new: false,
        });
    }
    Ok(list)
}

/// Fast first-page loader for the side-by-side Cherry-pick view using parallel `gix` rev-walks
/// (zero `git.exe` spawns). Marks exact SHA matches immediately; call `compute_cherry_pick_meta`
/// in the background to fill exact ahead/behind counts and `patch-id` equivalence badges.
pub fn load_cherry_pick_compare_fast(
    repo: &Path,
    source_branch: &str,
    target_branch: &str,
    max_commits: usize,
) -> Result<CherryPickCompareData, String> {
    let t0 = Instant::now();
    let lim = max_commits.clamp(20, 2_000);
    let now_secs = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let (src_res, tgt_res) = std::thread::scope(|s| {
        let h1 = s.spawn(|| load_branch_commits_gix(repo, source_branch, lim, now_secs));
        let h2 = s.spawn(|| load_branch_commits_gix(repo, target_branch, lim, now_secs));
        (
            h1.join()
                .unwrap_or_else(|_| Err("Source branch walk panicked".to_string())),
            h2.join()
                .unwrap_or_else(|_| Err("Target branch walk panicked".to_string())),
        )
    });
    let mut source_commits = src_res?;
    let target_commits = tgt_res?;

    let target_shas: std::collections::HashSet<&str> =
        target_commits.iter().map(|c| c.hash.as_str()).collect();
    for c in &mut source_commits {
        if target_shas.contains(c.hash.as_str()) {
            c.already_applied = true;
        }
    }

    Ok(CherryPickCompareData {
        source_branch: source_branch.to_string(),
        target_branch: target_branch.to_string(),
        ahead: 0,
        behind: 0,
        source_commits,
        target_commits,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Computes `(ahead, behind, already_applied_source_shas)` in parallel using `git rev-list`
/// and `git patch-id --stable`.
pub fn compute_cherry_pick_meta(
    repo: &Path,
    source_branch: &str,
    target_branch: &str,
    max_commits: usize,
) -> (usize, usize, std::collections::HashSet<String>) {
    let pid_window = max_commits.clamp(20, 2_000).min(400);
    let (counts, target_pids, src_pid_map) = std::thread::scope(|s| {
        let h_cnt = s.spawn(|| {
            run_git(
                repo,
                &[
                    "rev-list",
                    "--left-right",
                    "--count",
                    &format!("{source_branch}...{target_branch}"),
                ],
            )
            .ok()
            .and_then(|out| {
                let mut p = out.split_whitespace();
                Some((
                    p.next()?.parse::<usize>().ok()?,
                    p.next()?.parse::<usize>().ok()?,
                ))
            })
            .unwrap_or((0, 0))
        });
        let h_tgt = s.spawn(|| collect_patch_ids(repo, target_branch, pid_window));
        let h_src = s.spawn(|| commit_patch_id_map(repo, source_branch, pid_window));
        (
            h_cnt.join().unwrap_or((0, 0)),
            h_tgt.join().unwrap_or_default(),
            h_src.join().unwrap_or_default(),
        )
    });
    let mut matched = std::collections::HashSet::new();
    for (sha, pid) in src_pid_map {
        if target_pids.contains(&pid) {
            matched.insert(sha);
        }
    }
    (counts.0, counts.1, matched)
}

/// Loads source & target branch commit lists, computes ahead/behind, and detects commits
/// already applied to `target_branch` via `git patch-id --stable` (plus exact SHA match).
/// Runs the `gix` rev-walks, `rev-list --count`, and both `patch-id` pipelines in parallel.
pub fn load_cherry_pick_compare(
    repo: &Path,
    source_branch: &str,
    target_branch: &str,
    max_commits: usize,
) -> Result<CherryPickCompareData, String> {
    let t0 = Instant::now();
    let (fast_res, meta) = std::thread::scope(|s| {
        let h_fast = s.spawn(|| {
            load_cherry_pick_compare_fast(repo, source_branch, target_branch, max_commits)
        });
        let h_meta =
            s.spawn(|| compute_cherry_pick_meta(repo, source_branch, target_branch, max_commits));
        (
            h_fast
                .join()
                .unwrap_or_else(|_| Err("Fast compare worker panicked".to_string())),
            h_meta
                .join()
                .unwrap_or_else(|_| (0, 0, std::collections::HashSet::new())),
        )
    });
    let mut data = fast_res?;
    data.ahead = meta.0;
    data.behind = meta.1;
    if !meta.2.is_empty() {
        for c in &mut data.source_commits {
            if meta.2.contains(&c.hash) {
                c.already_applied = true;
            }
        }
    }
    data.elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    Ok(data)
}

/// Applies selected commit hashes onto `target_branch` **safely**:
/// - If `target_branch` is NOT the current branch, uses a temporary `git worktree` so the
///   user's current branch and uncommitted changes are NEVER touched!
/// - If `target_branch` IS the current branch, requires a clean working tree.
///   Returns `(applied_new_shas, original_target_sha)`.
pub fn has_cherry_pick_in_progress(repo: &Path) -> bool {
    resolve_git_dir(repo).join("CHERRY_PICK_HEAD").exists()
}

pub fn cherry_pick_continue(repo: &Path) -> Result<String, String> {
    run_git(repo, &["cherry-pick", "--continue"])
}

pub fn cherry_pick_skip(repo: &Path) -> Result<String, String> {
    run_git(repo, &["cherry-pick", "--skip"])
}

pub fn cherry_pick_abort(repo: &Path) -> Result<String, String> {
    run_git(repo, &["cherry-pick", "--abort"])
}

pub fn has_rebase_in_progress(repo: &Path) -> bool {
    let git_dir = repo.join(".git");
    git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists()
}

pub fn rebase_continue(repo: &Path) -> Result<String, String> {
    run_git(repo, &["rebase", "--continue"])
}

pub fn rebase_skip(repo: &Path) -> Result<String, String> {
    run_git(repo, &["rebase", "--skip"])
}

pub fn rebase_abort(repo: &Path) -> Result<String, String> {
    run_git(repo, &["rebase", "--abort"])
}

pub fn merge_continue(repo: &Path) -> Result<String, String> {
    run_git(repo, &["merge", "--continue"])
}

pub fn merge_abort(repo: &Path) -> Result<String, String> {
    run_git(repo, &["merge", "--abort"])
}

pub fn list_conflicted_files(repo: &Path) -> Result<Vec<String>, String> {
    let out = run_git(repo, &["diff", "--name-only", "--diff-filter=U"])?;
    Ok(out
        .lines()
        .map(|l| l.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect())
}

pub fn count_repo_commits(repo: &Path) -> Result<usize, String> {
    let out = run_git(repo, &["rev-list", "--count", "HEAD"])?;
    out.trim()
        .parse::<usize>()
        .map_err(|e| format!("Invalid commit count: {e}"))
}

pub fn is_binary_diff_bytes(bytes: &[u8]) -> bool {
    bytes.iter().take(8_000).any(|&b| b == 0)
}

pub fn list_submodule_status_lines(repo: &Path) -> Result<Vec<String>, String> {
    let out = run_git(repo, &["submodule", "status"])?;
    Ok(out
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

pub fn fetch_branch_tracking_info(repo: &Path, branch: &str) -> Option<(String, usize, usize)> {
    let up_spec = format!("{}@{{upstream}}", branch.trim());
    let up = run_git(repo, &["rev-parse", "--abbrev-ref", &up_spec])
        .ok()?
        .trim()
        .to_string();
    if up.is_empty() {
        return None;
    }
    let range = format!("{up}...{}", branch.trim());
    let counts = run_git(repo, &["rev-list", "--left-right", "--count", &range]).ok()?;
    let mut parts = counts.split_whitespace();
    let behind = parts.next()?.parse::<usize>().ok()?;
    let ahead = parts.next()?.parse::<usize>().ok()?;
    Some((up, ahead, behind))
}

pub fn list_changed_paths_between(
    repo: &Path,
    base: &str,
    head: &str,
) -> Result<Vec<String>, String> {
    let range = format!("{}..{}", base.trim(), head.trim());
    let out = run_git(repo, &["diff", "--name-only", &range])?;
    Ok(out
        .lines()
        .map(|l| l.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect())
}

pub fn count_untracked_files(repo: &Path) -> Result<usize, String> {
    let out = run_git(repo, &["ls-files", "--others", "--exclude-standard"])?;
    Ok(out.lines().filter(|l| !l.trim().is_empty()).count())
}

/// Returns true if the text contains common RTL Unicode characters (Hebrew / Arabic).
pub fn is_rtl_text(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c as u32,
            0x0590..=0x05FF | 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}

pub fn fetch_commit_subjects_between(
    repo: &Path,
    base: &str,
    head: &str,
    limit: usize,
) -> Result<Vec<(String, String)>, String> {
    let range = format!("{}..{}", base.trim(), head.trim());
    let lim = format!("-n{}", limit.clamp(1, 500));
    let out = run_git(repo, &["log", &lim, "--format=%h\t%s", &range])?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let (sha, subj) = l.split_once('\t')?;
            Some((sha.trim().to_string(), subj.trim().to_string()))
        })
        .collect())
}

pub fn cherry_pick_to_target(
    repo: &Path,
    target_branch: &str,
    commit_hashes_oldest_first: &[String],
    add_x: bool,
    skip_empty: bool,
) -> Result<(Vec<String>, String), String> {
    cherry_pick_to_target_opts(
        repo,
        target_branch,
        commit_hashes_oldest_first,
        add_x,
        skip_empty,
        false,
        false,
    )
}

/// Cherry-picks commits onto `target_branch` with optional `-x`, `--empty=drop`/`--skip`,
/// `-S` re-signing, and hook-bypass (`-c core.hooksPath=NUL`) flags.
pub fn cherry_pick_to_target_opts(
    repo: &Path,
    target_branch: &str,
    commit_hashes_oldest_first: &[String],
    add_x: bool,
    skip_empty: bool,
    sign_commits: bool,
    no_verify: bool,
) -> Result<(Vec<String>, String), String> {
    if commit_hashes_oldest_first.is_empty() {
        return Err("Select at least one commit to cherry-pick.".to_string());
    }
    let cur_branch = run_git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let orig_sha = run_git(repo, &["rev-parse", target_branch]).map(|s| s.trim().to_string())?;

    let existing_wt: Option<PathBuf> = if cur_branch == target_branch {
        None
    } else {
        let target_ref = format!("refs/heads/{target_branch}");
        let list = run_git(repo, &["worktree", "list", "--porcelain"]).unwrap_or_default();
        let mut cur_path: Option<PathBuf> = None;
        let mut found: Option<PathBuf> = None;
        for line in list.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                cur_path = Some(PathBuf::from(p.trim()));
            } else if let Some(br) = line.strip_prefix("branch ") {
                if br.trim() == target_ref {
                    found = cur_path.clone();
                    break;
                }
            } else if line.trim().is_empty() {
                cur_path = None;
            }
        }
        found
    };

    let (work_dir, tmp_wt): (PathBuf, Option<PathBuf>) = if cur_branch == target_branch {
        let dirty = run_git(repo, &["status", "--porcelain"]).unwrap_or_default();
        if !dirty.trim().is_empty() {
            return Err("Target is your current branch and has uncommitted changes. Commit or stash them first.".to_string());
        }
        (repo.to_path_buf(), None)
    } else if let Some(wt_path) = existing_wt {
        let dirty = run_git(&wt_path, &["status", "--porcelain"]).unwrap_or_default();
        if !dirty.trim().is_empty() {
            return Err(format!(
                "Target branch '{target_branch}' is checked out in '{}' with uncommitted changes. Commit or stash them there first.",
                wt_path.display()
            ));
        }
        (wt_path, None)
    } else {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let wt = std::env::temp_dir().join(format!("oxide-cp-wt-{stamp}"));
        let wt_s = wt.to_string_lossy().into_owned();
        // Lightweight sparse temp worktree when supported; falls back cleanly to standard worktree.
        let mut touched: Vec<String> = Vec::new();
        for sha in commit_hashes_oldest_first {
            if let Ok(files) = run_git(
                repo,
                &["diff-tree", "--no-commit-id", "--name-only", "-r", sha],
            ) {
                for f in files.lines().map(str::trim).filter(|s| !s.is_empty()) {
                    if !touched.iter().any(|x| x == f) {
                        touched.push(f.to_string());
                    }
                }
            }
        }
        let sparse_ok = !touched.is_empty()
            && touched.len() <= 200
            && run_git(
                repo,
                &["worktree", "add", "--no-checkout", &wt_s, target_branch],
            )
            .is_ok()
            && run_git(&wt, &["sparse-checkout", "init", "--cone"]).is_ok()
            && {
                let mut dirs: Vec<String> = touched
                    .iter()
                    .filter_map(|p| p.rsplit_once('/').map(|(d, _)| d.to_string()))
                    .collect();
                dirs.sort();
                dirs.dedup();
                let mut sp = vec!["sparse-checkout", "set"];
                let refs: Vec<&str> = dirs.iter().map(String::as_str).collect();
                sp.extend(refs);
                (dirs.is_empty() || run_git(&wt, &sp).is_ok())
                    && run_git(&wt, &["checkout"]).is_ok()
            };
        if !sparse_ok {
            let _ = run_git(repo, &["worktree", "remove", "--force", &wt_s]);
            let _ = std::fs::remove_dir_all(&wt);
            run_git(repo, &["worktree", "add", &wt_s, target_branch])?;
        }
        (wt.clone(), Some(wt))
    };

    let mut applied = Vec::new();
    let mut err_out: Option<String> = None;
    for (idx, sha) in commit_hashes_oldest_first.iter().enumerate() {
        let mut args: Vec<&str> = Vec::new();
        if no_verify {
            let null_hooks = if cfg!(target_os = "windows") {
                "core.hooksPath=NUL"
            } else {
                "core.hooksPath=/dev/null"
            };
            args.extend(["-c", null_hooks]);
        }
        args.push("cherry-pick");
        if add_x {
            args.push("-x");
        }
        if sign_commits {
            args.push("-S");
        }
        if skip_empty {
            args.push("--empty=drop");
        }
        args.push(sha);
        match run_git(&work_dir, &args) {
            Ok(_) => {
                if let Ok(new_sha) = run_git(&work_dir, &["rev-parse", "HEAD"]) {
                    let ns = new_sha.trim().to_string();
                    if applied.last().map(String::as_str) != Some(ns.as_str()) {
                        applied.push(ns);
                    }
                }
            }
            Err(e) => {
                if skip_empty && e.contains("now empty") {
                    let _ = run_git(&work_dir, &["cherry-pick", "--skip"]);
                    continue;
                }
                err_out = Some(format!(
                    "Conflict/error on commit {} of {} ({}): {e}",
                    idx + 1,
                    commit_hashes_oldest_first.len(),
                    sha.chars().take(7).collect::<String>()
                ));
                break;
            }
        }
    }

    if let Some(wt) = tmp_wt {
        let wt_s = wt.to_string_lossy().into_owned();
        if err_out.is_none() {
            let _ = run_git(repo, &["worktree", "remove", "--force", &wt_s]);
            let _ = std::fs::remove_dir_all(&wt);
        } else {
            // DATA-05: abort the failed cherry-pick and clean up temp worktree so %TEMP% never leaks orphans.
            let _ = run_git(&wt, &["cherry-pick", "--abort"]);
            let _ = run_git(repo, &["worktree", "remove", "--force", &wt_s]);
            let _ = std::fs::remove_dir_all(&wt);
            if let Some(ref mut msg) = err_out {
                msg.push_str(&format!(" (temp worktree cleaned up: {wt_s})"));
            }
        }
    }

    if let Some(e) = err_out {
        Err(e)
    } else {
        append_cherry_pick_history(
            commit_hashes_oldest_first
                .first()
                .map(String::as_str)
                .unwrap_or(""),
            target_branch,
            applied.len(),
        );
        Ok((applied, orig_sha))
    }
}

/// Returns the path to the persistent cherry-pick history log.
pub fn cherry_pick_history_path() -> PathBuf {
    let base = crate::config::AppConfig::config_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    base.join("logs").join("cherry-pick-history.log")
}

pub fn append_cherry_pick_history(first_src_sha: &str, target_branch: &str, applied_count: usize) {
    use std::io::Write;
    let p = cherry_pick_history_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let short: String = first_src_sha.chars().take(7).collect();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
    {
        let _ = writeln!(
            f,
            "[{ts}] {short} -> {target_branch} ({applied_count} commit(s))"
        );
    }
}

pub fn count_cherry_pick_history() -> usize {
    std::fs::read_to_string(cherry_pick_history_path())
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0)
}

/// Persists a pending offline write op so work survives app restarts.
pub fn pending_ops_path() -> PathBuf {
    let base = crate::config::AppConfig::config_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    base.join("pending-op.txt")
}

pub fn save_pending_op(label: &str) {
    let p = pending_ops_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&p, label.trim());
}

pub fn load_pending_op() -> Option<String> {
    let s = std::fs::read_to_string(pending_ops_path()).ok()?;
    let t = s.trim().to_string();
    if t.is_empty() { None } else { Some(t) }
}

pub fn clear_pending_op() {
    let _ = std::fs::remove_file(pending_ops_path());
}

/// Executes a non-interactive `git rebase -i` using a generated todo file via `GIT_SEQUENCE_EDITOR`.
/// Preserves safety by keeping `GIT_EDITOR=true` so squash/reword never hang awaiting a TTY editor.
pub fn run_interactive_rebase(
    repo: &Path,
    base_ref: &str,
    entries: &[RebaseTodoEntry],
) -> Result<String, String> {
    if entries.is_empty() {
        return Err("No rebase actions provided.".to_string());
    }
    let mut todo = String::new();
    for e in entries {
        let clean_subj = e.subject.replace(['\r', '\n'], " ");
        todo.push_str(&format!(
            "{} {} {}\n",
            e.action.as_git_cmd(),
            e.hash,
            clean_subj
        ));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let todo_path = std::env::temp_dir().join(format!(
        "oxide-rebase-todo-{}-{stamp}.txt",
        std::process::id()
    ));
    std::fs::write(&todo_path, &todo).map_err(|e| format!("Failed writing rebase todo: {e}"))?;
    struct TodoGuard(PathBuf);
    impl Drop for TodoGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _todo_guard = TodoGuard(todo_path.clone());
    // SEC-12: escape single quotes for POSIX sh so usernames like O'Brien cannot break out.
    let todo_posix = todo_path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "'\\''");
    let seq_editor = format!("cp -f '{todo_posix}'");

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
        .args(["rebase", "-i", base_ref])
        .env("GIT_SEQUENCE_EDITOR", &seq_editor)
        .env("GIT_EDITOR", "true");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed launching git rebase: {e}"))?;
    if out.status.success() {
        Ok("Interactive rebase completed.".to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if err.is_empty() { stdout } else { err };
        Err(format!(
            "Rebase stopped (resolve conflicts or Abort): {msg}"
        ))
    }
}

pub fn fetch_head_commit_message(repo: &Path) -> Result<(String, String), String> {
    let summary = run_git(repo, &["log", "-1", "--format=%s", "HEAD"])?
        .trim()
        .to_string();
    let desc = run_git(repo, &["log", "-1", "--format=%b", "HEAD"])?
        .trim()
        .to_string();
    Ok((summary, desc))
}

pub fn undo_last_commit_record(repo: &Path) -> Result<UndoneCommit, String> {
    let hash = run_git(repo, &["rev-parse", "HEAD"])?.trim().to_string();
    let parent = run_git(repo, &["rev-parse", "HEAD~1"])
        .map(|s| s.trim().to_string())
        .map_err(|_| "Cannot undo the initial commit (no parent commit).".to_string())?;
    let summary = run_git(repo, &["log", "-1", "--format=%s", "HEAD"])
        .unwrap_or_default()
        .trim()
        .to_string();
    let description = run_git(repo, &["log", "-1", "--format=%b", "HEAD"])
        .unwrap_or_default()
        .trim()
        .to_string();
    run_git(repo, &["reset", "--soft", "HEAD~1"])?;
    Ok(UndoneCommit {
        hash,
        parent,
        summary,
        description,
    })
}

pub fn redo_undone_commit(repo: &Path, undone: &UndoneCommit) -> Result<(), String> {
    let current = run_git(repo, &["rev-parse", "HEAD"])?.trim().to_string();
    if current == undone.parent {
        run_git(repo, &["reset", "--soft", &undone.hash]).map(|_| ())
    } else {
        run_git(repo, &["commit", "-C", &undone.hash]).map(|_| ())
    }
}

pub fn undo_last_commit(repo: &Path) -> Result<(), String> {
    run_git(repo, &["reset", "--soft", "HEAD~1"]).map(|_| ())
}

pub fn checkout_branch(repo: &Path, branch: &str) -> Result<(), String> {
    run_git(repo, &["checkout", branch]).map(|_| ())
}

pub fn checkout_remote_branch(repo: &Path, remote_ref: &str) -> Result<String, String> {
    let local = remote_ref
        .split_once('/')
        .map(|(_, r)| r)
        .unwrap_or(remote_ref)
        .to_string();
    run_git(repo, &["checkout", "-b", &local, "--track", remote_ref])
        .or_else(|_| run_git(repo, &["checkout", &local]))?;
    Ok(local)
}

pub fn create_branch(repo: &Path, name: &str) -> Result<(), String> {
    run_git(repo, &["checkout", "-b", name.trim()]).map(|_| ())
}

pub fn delete_branch(repo: &Path, name: &str, force: bool) -> Result<(), String> {
    let n = validate_git_arg_not_flag("branch name", name)?;
    run_git(repo, &["branch", if force { "-D" } else { "-d" }, "--", n]).map(|_| ())
}

/// Deletes a remote branch via `git push <remote> --delete <branch>`.
pub fn delete_remote_branch_git(repo: &Path, remote: &str, branch: &str) -> Result<(), String> {
    let rem = if remote.trim().is_empty() {
        "origin"
    } else {
        validate_git_arg_not_flag("remote name", remote)?
    };
    let br_raw = branch
        .trim()
        .strip_prefix(&format!("{rem}/"))
        .unwrap_or(branch.trim());
    let br = validate_git_arg_not_flag("branch name", br_raw)?;
    run_git(repo, &["push", rem, "--delete", "--", br]).map(|_| ())
}

/// Returns true if local branch `refs/heads/<name>` exists.
pub fn local_branch_exists(repo: &Path, name: &str) -> bool {
    run_git(
        repo,
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{}", name.trim()),
        ],
    )
    .is_ok()
}

pub fn rev_parse_branch_sha(repo: &Path, name: &str) -> Option<String> {
    run_git(
        repo,
        &["rev-parse", "--verify", &format!("refs/heads/{name}")],
    )
    .ok()
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
}

pub fn restore_branch_at_sha(repo: &Path, name: &str, sha: &str) -> Result<(), String> {
    run_git(repo, &["branch", name.trim(), sha.trim()]).map(|_| ())
}

/// Returns true if `refs/remotes/<remote>/<name>` exists locally.
pub fn remote_branch_exists(repo: &Path, remote: &str, name: &str) -> bool {
    run_git(
        repo,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/remotes/{remote}/{name}"),
        ],
    )
    .is_ok()
}

/// Counts commits reachable from `branch` that are not reachable from any other local
/// or remote branch (excludes `refs/heads/<branch>` and `refs/remotes/*/<branch>` so
/// squash-merged branches with unique commits are caught before local deletion).
pub fn count_unique_local_commits(repo: &Path, branch: &str) -> usize {
    let b = branch.trim();
    if b.is_empty() {
        return 0;
    }
    let self_local = format!("refs/heads/{b}");
    let refs_out = run_git(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .unwrap_or_default();
    let others: Vec<String> = refs_out
        .lines()
        .map(str::trim)
        .filter(|r| {
            if r.is_empty() || *r == self_local || r.ends_with("/HEAD") {
                return false;
            }
            if let Some(rest) = r.strip_prefix("refs/remotes/")
                && let Some((_, rem_branch)) = rest.split_once('/')
                && rem_branch == b
            {
                return false;
            }
            true
        })
        .take(200)
        .map(|s| s.to_string())
        .collect();
    let mut args = vec!["rev-list".to_string(), "--count".to_string(), self_local];
    if !others.is_empty() {
        args.push("--not".to_string());
        args.extend(others);
    }
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_git(repo, &arg_refs)
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0)
}

pub fn sync_fork_from_upstream(repo: &Path, branch: &str) -> Result<String, String> {
    run_git(repo, &["fetch", "upstream"])?;
    run_git(
        repo,
        &["merge", "--ff-only", &format!("upstream/{}", branch.trim())],
    )
}

pub fn rename_branch(repo: &Path, old_name: &str, new_name: &str) -> Result<(), String> {
    let o = validate_git_arg_not_flag("branch name", old_name)?;
    let n = validate_git_arg_not_flag("new branch name", new_name)?;
    run_git(repo, &["branch", "-m", "--", o, n]).map(|_| ())
}

pub fn merge_branch(
    repo: &Path,
    branch: &str,
    no_ff: bool,
    squash: bool,
) -> Result<String, String> {
    let b = validate_git_arg_not_flag("branch name", branch)?;
    let mut args = vec!["merge"];
    if squash {
        args.push("--squash");
    } else if no_ff {
        args.push("--no-ff");
    }
    args.push(b);
    run_git(repo, &args)
}

pub fn rebase_onto(repo: &Path, target: &str) -> Result<String, String> {
    let t = validate_git_arg_not_flag("rebase target", target)?;
    run_git(repo, &["rebase", t])
}

pub fn stash_single_file(repo: &Path, path: &str, message: &str) -> Result<String, String> {
    let mut args = vec!["stash", "push", "-u"];
    let msg = message.trim();
    if !msg.is_empty() {
        args.push("-m");
        args.push(msg);
    }
    args.push("--");
    args.push(path);
    run_git(repo, &args)
}

pub fn stash_all_and_switch(repo: &Path, branch: &str) -> Result<(), String> {
    run_git(
        repo,
        &[
            "stash",
            "push",
            "-u",
            "-m",
            "OxideGit auto-stash on branch switch",
        ],
    )?;
    run_git(repo, &["checkout", branch]).map(|_| ())
}

// ============================================================================
// STASH OPERATIONS (full parity w/ old app, silent git CLI)
// ============================================================================

pub fn stash_push_opts(
    repo: &Path,
    message: &str,
    include_untracked: bool,
    keep_index: bool,
    staged_only: bool,
) -> Result<String, String> {
    let mut args = vec!["stash", "push"];
    if staged_only {
        args.push("--staged");
    } else if include_untracked {
        args.push("-u");
    }
    if keep_index && !staged_only {
        args.push("--keep-index");
    }
    let msg = message.trim();
    if !msg.is_empty() {
        args.push("-m");
        args.push(msg);
    }
    run_git(repo, &args)
}

pub fn fetch_stash_files(repo: &Path, reference: &str) -> Vec<CommitFileStat> {
    let mut status_map = std::collections::HashMap::new();
    let ns = run_git(
        repo,
        &[
            "stash",
            "show",
            "--name-status",
            "--include-untracked",
            reference,
        ],
    )
    .or_else(|_| run_git(repo, &["stash", "show", "--name-status", reference]))
    .unwrap_or_default();
    for line in ns.lines() {
        let mut p = line.split('\t');
        if let (Some(st), Some(path)) = (p.next(), p.next()) {
            let final_path = p.next().unwrap_or(path);
            let c = st.chars().next().unwrap_or('M');
            status_map.insert(final_path.to_string(), FileStatusKind::from_char(c));
        }
    }
    let numstat = run_git(
        repo,
        &[
            "stash",
            "show",
            "--numstat",
            "--include-untracked",
            reference,
        ],
    )
    .or_else(|_| run_git(repo, &["stash", "show", "--numstat", reference]))
    .unwrap_or_default();
    let mut files = Vec::with_capacity(status_map.len());
    for line in numstat.lines() {
        let mut p = line.split('\t');
        if let (Some(a), Some(d), Some(path)) = (p.next(), p.next(), p.next()) {
            let additions = a.parse().unwrap_or(0);
            let deletions = d.parse().unwrap_or(0);
            let status = status_map
                .get(path)
                .copied()
                .unwrap_or(FileStatusKind::Modified);
            files.push(CommitFileStat {
                path: path.to_string(),
                status,
                additions,
                deletions,
            });
        }
    }
    files
}

pub fn fetch_stash_file_diff(repo: &Path, reference: &str, path: &str) -> Result<FileDiff, String> {
    let t0 = Instant::now();
    let parent = format!("{reference}^1");
    let raw = run_git(
        repo,
        &[
            "diff",
            "-M",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "-U3",
            &parent,
            reference,
            "--",
            path,
        ],
    )
    .unwrap_or_default();
    if !raw.trim().is_empty() {
        return Ok(parse_unified_diff(
            path,
            &raw,
            "git-cli",
            t0.elapsed().as_secs_f64() * 1000.0,
        ));
    }

    // Fallback: file may live in the stash's untracked tree (^3)
    let spec = format!("{reference}^3:{path}");
    if let Ok(bytes) = run_git_bytes(repo, &["show", &spec]) {
        if bytes.iter().take(8000).any(|&b| b == 0) {
            return Ok(FileDiff {
                path: path.to_string(),
                is_binary: true,
                backend: "git-cli",
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                ..Default::default()
            });
        }
        let content = String::from_utf8_lossy(&bytes);
        let mut lines = Vec::new();
        let mut additions = 0usize;
        lines.push(DiffLine {
            kind: DiffLineKind::Hunk,
            old_line: 0,
            new_line: 0,
            text: format!(
                "@@ -0,0 +1,{} @@ (untracked file in stash)",
                content.lines().count()
            ),
        });
        for (idx, l) in content.lines().take(50_000).enumerate() {
            additions += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: (idx + 1) as u32,
                text: l.to_string(),
            });
        }
        return Ok(FileDiff {
            path: path.to_string(),
            lines,
            additions,
            deletions: 0,
            is_binary: false,
            backend: "git-cli",
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        });
    }

    Ok(parse_unified_diff(
        path,
        &raw,
        "git-cli",
        t0.elapsed().as_secs_f64() * 1000.0,
    ))
}

pub fn restore_file_from_stash(repo: &Path, reference: &str, path: &str) -> Result<(), String> {
    if run_git(repo, &["checkout", reference, "--", path]).is_ok() {
        return Ok(());
    }
    let spec = format!("{reference}^3:{path}");
    let content = run_git_bytes(repo, &["show", &spec])
        .map_err(|e| format!("Failed restoring '{path}' from {reference}: {e}"))?;
    let dest = repo.join(path);
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&dest, content)
        .map_err(|e| format!("Failed writing restored file '{path}': {e}"))
}

/// Renames a stash entry atomically without dropping `refs/stash`:
/// validates `stash@{idx}` and rewrites only its message field (after `\t`) in the
/// stash reflog via sibling temp file + atomic rename, preserving OID, timestamp, and order.
pub fn stash_rename(repo: &Path, reference: &str, new_message: &str) -> Result<(), String> {
    let msg: String = new_message
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '\r' | '\n' | '\t' | '\0') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let msg = msg.trim();
    if msg.is_empty() {
        return Err("Stash message cannot be empty.".to_string());
    }
    let idx: usize = reference
        .trim()
        .strip_prefix("stash@{")
        .and_then(|s| s.strip_suffix('}'))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Invalid stash reference: {reference}"))?;
    let expected_oid = run_git(repo, &["rev-parse", reference])?.trim().to_string();
    run_git(repo, &["cat-file", "-e", &expected_oid])?;

    let rel_log = run_git(repo, &["rev-parse", "--git-path", "logs/refs/stash"])?
        .trim()
        .to_string();
    let log_path = {
        let p = PathBuf::from(&rel_log);
        if p.is_absolute() { p } else { repo.join(p) }
    };
    let raw = std::fs::read_to_string(&log_path)
        .map_err(|e| format!("Failed reading stash reflog: {e}"))?;
    let trailing_nl = raw.ends_with('\n');
    let mut lines: Vec<String> = raw.lines().map(str::to_string).collect();
    if idx >= lines.len() {
        return Err(format!("Stash entry {reference} does not exist."));
    }
    let target_line_ix = lines.len() - 1 - idx;
    let (meta, _old_msg) = lines[target_line_ix]
        .split_once('\t')
        .ok_or_else(|| "Malformed stash reflog entry.".to_string())?;
    let logged_oid = meta.split_whitespace().nth(1).unwrap_or("");
    if logged_oid != expected_oid {
        return Err(format!(
            "Refusing to rename {reference}: reflog OID changed concurrently."
        ));
    }
    lines[target_line_ix] = format!("{meta}\t{msg}");
    let mut updated = lines.join("\n");
    if trailing_nl {
        updated.push('\n');
    }
    let tmp_path = log_path.with_extension(format!("stash.oxide-tmp-{}", std::process::id()));
    std::fs::write(&tmp_path, updated.as_bytes())
        .map_err(|e| format!("Failed writing temp stash reflog: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp_path, &log_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Failed replacing stash reflog atomically: {e}"));
    }
    Ok(())
}

pub fn stash_branch(repo: &Path, branch_name: &str, reference: &str) -> Result<String, String> {
    let b = validate_git_arg_not_flag("branch name", branch_name)?;
    let r = validate_git_arg_not_flag("stash ref", reference)?;
    run_git(repo, &["stash", "branch", b, r])
}

pub fn stash_apply(repo: &Path, reference: &str, pop: bool) -> Result<String, String> {
    let sub = if pop { "pop" } else { "apply" };
    run_git(repo, &["stash", sub, reference])
}

pub fn stash_drop(repo: &Path, reference: &str) -> Result<String, String> {
    run_git(repo, &["stash", "drop", reference])
}

pub fn stash_clear(repo: &Path) -> Result<String, String> {
    run_git(repo, &["stash", "clear"])
}

// ============================================================================
// TAGS, WORKTREES & REFLOG RECOVERY (silent git CLI)
// ============================================================================

pub fn fetch_tags(repo: &Path) -> Result<Vec<TagInfo>, String> {
    // Use %09 (tab) delimiter — `git for-each-ref` does not support `%x1f`.
    let out = run_git(
        repo,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)%09%(objecttype)%09%(objectname)%09%(*objectname)%09%(creatordate:relative)%09%(contents:subject)",
            "refs/tags",
        ],
    )?;
    let mut tags = Vec::new();
    for line in out.lines() {
        let mut p = line.splitn(6, '\t');
        let name = p.next().unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let obj_type = p.next().unwrap_or("").trim();
        let oid = p.next().unwrap_or("").trim();
        let peeled = p.next().unwrap_or("").trim();
        let target_oid = if !peeled.is_empty() { peeled } else { oid };
        let date = p.next().unwrap_or("").trim().to_string();
        let message = p.next().unwrap_or("").trim().to_string();
        tags.push(TagInfo {
            name,
            oid: target_oid.to_string(),
            short_oid: target_oid.chars().take(7).collect(),
            is_annotated: obj_type == "tag",
            date,
            message,
        });
    }
    Ok(tags)
}

pub fn delete_tag(repo: &Path, name: &str) -> Result<String, String> {
    run_git(repo, &["tag", "-d", name])
}

pub fn push_tag(
    repo: &Path,
    name: &str,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<String, String> {
    run_git_auth(
        repo,
        &["push", "origin", name],
        auth_host,
        auth_token,
        allow_prompt,
    )
}

pub fn push_tags(
    repo: &Path,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<String, String> {
    run_git_auth(
        repo,
        &["push", "--tags"],
        auth_host,
        auth_token,
        allow_prompt,
    )
}

pub fn fetch_worktrees(repo: &Path) -> Result<Vec<WorktreeInfo>, String> {
    let out = run_git(repo, &["worktree", "list", "--porcelain"])?;
    let mut list = Vec::new();
    let mut path = String::new();
    let mut head = String::new();
    let mut branch = String::new();
    let mut idx = 0usize;
    for line in out.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if !path.is_empty() {
                list.push(WorktreeInfo {
                    path: std::mem::take(&mut path),
                    branch: if branch.is_empty() {
                        "(detached)".to_string()
                    } else {
                        std::mem::take(&mut branch)
                    },
                    head: std::mem::take(&mut head),
                    is_main: idx == 0,
                });
                idx += 1;
            }
        } else if let Some(p) = line.strip_prefix("worktree ") {
            path = p.to_string();
        } else if let Some(h) = line.strip_prefix("HEAD ") {
            head = h.chars().take(7).collect();
        } else if let Some(b) = line.strip_prefix("branch ") {
            branch = b.strip_prefix("refs/heads/").unwrap_or(b).to_string();
        }
    }
    Ok(list)
}

pub fn add_worktree(
    repo: &Path,
    target_dir: &Path,
    branch: &str,
    new_branch: bool,
) -> Result<(), String> {
    let dir_s = target_dir.to_string_lossy().into_owned();
    if new_branch {
        run_git(repo, &["worktree", "add", "-b", branch.trim(), &dir_s]).map(|_| ())
    } else {
        run_git(repo, &["worktree", "add", &dir_s, branch.trim()]).map(|_| ())
    }
}

pub fn remove_worktree(repo: &Path, path: &str, force: bool) -> Result<(), String> {
    if force {
        run_git(repo, &["worktree", "remove", "--force", path]).map(|_| ())
    } else {
        run_git(repo, &["worktree", "remove", path]).map(|_| ())
    }
}

pub fn fetch_reflog(repo: &Path, limit: usize) -> Result<Vec<ReflogEntry>, String> {
    let limit_arg = format!("-n{limit}");
    let out = run_git(
        repo,
        &["reflog", &limit_arg, "--format=%H%x1f%gd%x1f%cr%x1f%gs"],
    )?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let mut p = line.splitn(4, '\x1f');
            let hash = p.next()?.to_string();
            let short_hash = hash.chars().take(7).collect();
            let selector = p.next()?.to_string();
            let date = p.next().unwrap_or("").to_string();
            let subject = p.next().unwrap_or("").to_string();
            Some(ReflogEntry {
                hash,
                short_hash,
                selector,
                date,
                subject,
            })
        })
        .collect())
}

// ============================================================================
// CONFLICT RESOLUTION & ACTIVE GIT OP (Merge / Rebase / Cherry-pick / Revert)
// ============================================================================

pub fn parse_conflict_text(path: &str, raw: &str) -> ConflictFile {
    let lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let Some(ours_lbl) = lines[i].strip_prefix("<<<<<<<") {
            let start_line = i;
            let ours_label = ours_lbl.trim().to_string();
            let mut base_label = String::new();
            let mut ours_lines = Vec::new();
            let mut base_lines = Vec::new();
            let mut theirs_lines = Vec::new();
            let mut section = 0u8; // 0 = ours, 1 = base (diff3), 2 = theirs
            i += 1;
            while i < lines.len() {
                if section == 0 && lines[i].starts_with("|||||||") {
                    base_label = lines[i].trim_start_matches('|').trim().to_string();
                    section = 1;
                } else if section != 2 && lines[i].starts_with("=======") {
                    section = 2;
                } else if let Some(lbl) = lines[i].strip_prefix(">>>>>>>") {
                    let theirs_label = lbl.trim().to_string();
                    blocks.push(ConflictBlock {
                        ours_label,
                        base_label,
                        theirs_label,
                        ours: ours_lines.join("\n"),
                        base: base_lines.join("\n"),
                        theirs: theirs_lines.join("\n"),
                        start_line,
                        end_line: i,
                    });
                    break;
                } else {
                    match section {
                        0 => ours_lines.push(lines[i].as_str()),
                        1 => base_lines.push(lines[i].as_str()),
                        _ => theirs_lines.push(lines[i].as_str()),
                    }
                }
                i += 1;
            }
        }
        i += 1;
    }
    ConflictFile {
        path: path.to_string(),
        lines,
        blocks,
    }
}

fn is_hex_sha(s: &str) -> bool {
    (12..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Shortens raw commit hashes in conflict marker labels (e.g. 40-char SHA -> 7 chars)
/// while keeping branch names like `HEAD`, `main`, or `origin/feat/foo` intact.
pub fn short_conflict_label(label: &str) -> String {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if is_hex_sha(trimmed) {
        return trimmed[..7].to_string();
    }
    trimmed
        .split_whitespace()
        .map(|tok| if is_hex_sha(tok) { &tok[..7] } else { tok })
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_decl_label(text: &str) -> Option<String> {
    let prefixes = [
        "pub(crate) async fn ",
        "pub(crate) fn ",
        "pub(crate) struct ",
        "pub(crate) enum ",
        "pub(crate) trait ",
        "pub(crate) mod ",
        "pub async fn ",
        "pub fn ",
        "async fn ",
        "fn ",
        "pub struct ",
        "struct ",
        "pub enum ",
        "enum ",
        "pub trait ",
        "trait ",
        "pub mod ",
        "mod ",
        "impl ",
        "export async function ",
        "export function ",
        "async function ",
        "function ",
        "export default class ",
        "export class ",
        "class ",
        "def ",
    ];
    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty()
            || t.starts_with("#[")
            || t.starts_with("//")
            || t.starts_with("/*")
            || t.starts_with('*')
            || t.starts_with('@')
        {
            continue;
        }
        for p in prefixes {
            if let Some(rest) = t.strip_prefix(p) {
                let ident: String = rest
                    .chars()
                    .take_while(|c| {
                        c.is_ascii_alphanumeric()
                            || *c == '_'
                            || *c == '<'
                            || *c == '>'
                            || *c == ':'
                    })
                    .collect();
                if !ident.is_empty() {
                    let clean = ident.trim_end_matches(['<', '>', ':']);
                    if !clean.is_empty() {
                        return Some(clean.to_string());
                    }
                }
            }
        }
        return None;
    }
    None
}

fn plural_lines(n: usize) -> String {
    if n == 1 {
        "1 line".to_string()
    } else {
        format!("{n} lines")
    }
}

/// Analyzes a conflict block and returns a plain-English summary, exact line diff counts,
/// and a suggested resolution to help users understand *what* conflicts without reading raw markers.
pub fn diagnose_conflict_block(blk: &ConflictBlock) -> ConflictDiagnosis {
    use std::collections::HashSet;

    let ours_vec: Vec<&str> = blk.ours.lines().collect();
    let theirs_vec: Vec<&str> = blk.theirs.lines().collect();
    let ours_lines = ours_vec.len();
    let theirs_lines = theirs_vec.len();

    let ours_trimmed: HashSet<&str> = ours_vec
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    let theirs_trimmed: HashSet<&str> = theirs_vec
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let unique_ours_lines = ours_vec
        .iter()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !theirs_trimmed.contains(t)
        })
        .count();
    let unique_theirs_lines = theirs_vec
        .iter()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !ours_trimmed.contains(t)
        })
        .count();
    let shared_lines = ours_trimmed.intersection(&theirs_trimmed).count();

    if blk.ours == blk.theirs {
        return ConflictDiagnosis {
            kind: ConflictKind::Identical,
            ours_lines,
            theirs_lines,
            shared_lines,
            unique_ours_lines: 0,
            unique_theirs_lines: 0,
            headline: "Both sides have the exact same code".to_string(),
            detail: "Pick Accept Yours or Accept Incoming — the result will be identical."
                .to_string(),
            recommendation: ConflictRecommendation::Yours,
        };
    }

    let ours_empty = blk.ours.trim().is_empty();
    let theirs_empty = blk.theirs.trim().is_empty();

    if ours_empty && !theirs_empty {
        return ConflictDiagnosis {
            kind: ConflictKind::YoursDeletedIncomingChanged,
            ours_lines,
            theirs_lines,
            shared_lines,
            unique_ours_lines,
            unique_theirs_lines,
            headline: "Yours removed this block; Incoming kept or changed it".to_string(),
            detail: format!(
                "Accept Yours to leave it deleted, or Accept Incoming to keep their {}.",
                plural_lines(theirs_lines)
            ),
            recommendation: ConflictRecommendation::Review,
        };
    }

    if !ours_empty && theirs_empty {
        return ConflictDiagnosis {
            kind: ConflictKind::IncomingDeletedYoursChanged,
            ours_lines,
            theirs_lines,
            shared_lines,
            unique_ours_lines,
            unique_theirs_lines,
            headline: "Incoming removed this block; Yours kept or changed it".to_string(),
            detail: format!(
                "Accept Yours to keep your {}, or Accept Incoming to delete it.",
                plural_lines(ours_lines)
            ),
            recommendation: ConflictRecommendation::Review,
        };
    }

    let ours_decl = extract_decl_label(&blk.ours);
    let theirs_decl = extract_decl_label(&blk.theirs);
    let distinct_decls = match (&ours_decl, &theirs_decl) {
        (Some(a), Some(b)) => a != b,
        _ => false,
    };

    if distinct_decls
        || (blk.base.trim().is_empty() && shared_lines == 0 && ours_lines.min(theirs_lines) >= 2)
    {
        let detail = if let (Some(a), Some(b)) = (ours_decl, theirs_decl) {
            format!(
                "Yours adds `{a}` ({}), Incoming adds `{b}` ({}). Click Accept Both to keep both.",
                plural_lines(ours_lines),
                plural_lines(theirs_lines),
            )
        } else {
            format!(
                "Yours has {}, Incoming has {}, with no matching lines between them. Click Accept Both if both should be kept.",
                plural_lines(ours_lines),
                plural_lines(theirs_lines),
            )
        };
        return ConflictDiagnosis {
            kind: ConflictKind::BothAddedDifferent,
            ours_lines,
            theirs_lines,
            shared_lines,
            unique_ours_lines,
            unique_theirs_lines,
            headline: "Both sides added different code at the same spot".to_string(),
            detail,
            recommendation: ConflictRecommendation::Both,
        };
    }

    let ours_diff_phrase = if unique_ours_lines == 1 {
        "1 line differs".to_string()
    } else {
        format!("{unique_ours_lines} lines differ")
    };
    ConflictDiagnosis {
        kind: ConflictKind::BothModified,
        ours_lines,
        theirs_lines,
        shared_lines,
        unique_ours_lines,
        unique_theirs_lines,
        headline: "Both sides changed the same lines".to_string(),
        detail: format!(
            "{ours_diff_phrase} in Yours, {unique_theirs_lines} in Incoming, and {shared_lines} match on both sides. Highlighted lines show the differences."
        ),
        recommendation: ConflictRecommendation::Review,
    }
}

/// Fetches the common ancestor (`:1:<path>`) for a conflicted file when diff3 markers aren't present.
pub fn fetch_conflict_base_lines(repo: &Path, path: &str) -> Vec<String> {
    run_git(repo, &["show", &format!(":1:{path}")])
        .map(|s| s.lines().map(|l| l.to_string()).collect())
        .unwrap_or_default()
}

fn detect_line_ending_info(path: &Path) -> (&'static str, bool) {
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
            let trailing = raw.ends_with('\n');
            (eol, trailing)
        }
        Err(_) => ("\n", true),
    }
}

pub fn parse_conflict_file(repo: &Path, path: &str) -> Result<ConflictFile, String> {
    let raw = std::fs::read_to_string(repo.join(path))
        .map_err(|e| format!("Failed reading conflicted file: {e}"))?;
    let mut cf = parse_conflict_text(path, &raw);
    // If blocks lack inline diff3 base sections, populate a base slice from Git stage :1:
    // ONLY when we can align it accurately by matching surrounding context lines (PARSE-04).
    if cf
        .blocks
        .iter()
        .any(|b| b.base.is_empty() && b.base_label.is_empty())
    {
        let base_lines = fetch_conflict_base_lines(repo, path);
        if !base_lines.is_empty() && cf.blocks.len() == 1 {
            let blk = &mut cf.blocks[0];
            if blk.base.is_empty() && blk.base_label.is_empty() {
                let prefix_len = cf.lines[..blk.start_line]
                    .iter()
                    .zip(base_lines.iter())
                    .take_while(|(a, b)| a == b)
                    .count();
                let suffix_slice = if blk.end_line + 1 < cf.lines.len() {
                    &cf.lines[blk.end_line + 1..]
                } else {
                    &[]
                };
                let suffix_len = suffix_slice
                    .iter()
                    .rev()
                    .zip(base_lines[prefix_len..].iter().rev())
                    .take_while(|(a, b)| a == b)
                    .count();
                let base_end = base_lines.len().saturating_sub(suffix_len);
                if prefix_len <= base_end {
                    let slice = &base_lines[prefix_len..base_end];
                    if !slice.is_empty() {
                        blk.base = slice.join("\n");
                        blk.base_label = "common ancestor (:1:)".to_string();
                    }
                }
            }
        }
    }
    Ok(cf)
}

/// Writes ALL resolved conflict blocks into disk in a single fast O(N) pass.
pub fn apply_all_conflict_resolutions(
    repo: &Path,
    file: &ConflictFile,
    replacements: &[String],
) -> Result<(), String> {
    if replacements.len() != file.blocks.len() {
        return Err("Every conflict block must have a resolution.".to_string());
    }
    let full_path = repo.join(&file.path);
    let (eol, trailing_nl) = detect_line_ending_info(&full_path);
    let mut out = Vec::with_capacity(file.lines.len());
    let mut cursor = 0usize;
    for (blk, rep) in file.blocks.iter().zip(replacements.iter()) {
        if blk.start_line > cursor && blk.start_line <= file.lines.len() {
            out.extend_from_slice(&file.lines[cursor..blk.start_line]);
        }
        if !rep.is_empty() {
            for l in rep.lines() {
                out.push(l.to_string());
            }
        }
        cursor = blk.end_line + 1;
    }
    if cursor < file.lines.len() {
        out.extend_from_slice(&file.lines[cursor..]);
    }
    let mut body = out.join(eol);
    if trailing_nl && !body.is_empty() {
        body.push_str(eol);
    }
    std::fs::write(&full_path, body).map_err(|e| format!("Failed saving resolved conflicts: {e}"))
}

pub fn apply_conflict_resolution(
    repo: &Path,
    file: &ConflictFile,
    block_idx: usize,
    replacement: &str,
) -> Result<(), String> {
    let block = file.blocks.get(block_idx).ok_or("Invalid conflict block")?;
    let full_path = repo.join(&file.path);
    let (eol, trailing_nl) = detect_line_ending_info(&full_path);
    let mut out = Vec::with_capacity(file.lines.len());
    out.extend_from_slice(&file.lines[..block.start_line]);
    if !replacement.is_empty() {
        for l in replacement.lines() {
            out.push(l.to_string());
        }
    }
    if block.end_line + 1 < file.lines.len() {
        out.extend_from_slice(&file.lines[block.end_line + 1..]);
    }
    let mut body = out.join(eol);
    if trailing_nl && !body.is_empty() {
        body.push_str(eol);
    }
    std::fs::write(&full_path, body).map_err(|e| format!("Failed saving resolved conflict: {e}"))
}

pub fn resolve_conflict(repo: &Path, path: &str, mode: &str) -> Result<(), String> {
    match mode {
        "ours" => {
            run_git(repo, &["checkout", "--ours", "--", path])?;
            run_git(repo, &["add", "--", path]).map(|_| ())
        }
        "theirs" => {
            run_git(repo, &["checkout", "--theirs", "--", path])?;
            run_git(repo, &["add", "--", path]).map(|_| ())
        }
        _ => run_git(repo, &["add", "--", path]).map(|_| ()),
    }
}

pub fn continue_op(repo: &Path, op: ActiveGitOp) -> Result<String, String> {
    let sub: &[&str] = match op {
        ActiveGitOp::Merge => &["merge", "--continue"],
        ActiveGitOp::Rebase => &["rebase", "--continue"],
        ActiveGitOp::CherryPick => &["cherry-pick", "--continue"],
        ActiveGitOp::Revert => &["revert", "--continue"],
        ActiveGitOp::None => return Ok(String::new()),
    };
    let mut cmd = git_cmd(repo);
    cmd.args(sub).env("GIT_EDITOR", "true");
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        })
    }
}

pub fn abort_op(repo: &Path, op: ActiveGitOp) -> Result<String, String> {
    let sub: &[&str] = match op {
        ActiveGitOp::Merge => &["merge", "--abort"],
        ActiveGitOp::Rebase => &["rebase", "--abort"],
        ActiveGitOp::CherryPick => &["cherry-pick", "--abort"],
        ActiveGitOp::Revert => &["revert", "--abort"],
        ActiveGitOp::None => return Ok(String::new()),
    };
    run_git(repo, sub)
}

#[cfg(test)]
mod conflict_tests {
    use super::*;

    #[test]
    fn parses_conflict_blocks() {
        let raw = "line1\n<<<<<<< HEAD\nlet x = 1;\n||||||| base\nlet x = 0;\n=======\nlet x = 2;\n>>>>>>> feat\nline2\n";
        let cf = parse_conflict_text("src/main.rs", raw);
        assert_eq!(cf.blocks.len(), 1);
        assert_eq!(cf.blocks[0].ours_label, "HEAD");
        assert_eq!(cf.blocks[0].base_label, "base");
        assert_eq!(cf.blocks[0].theirs_label, "feat");
        assert_eq!(cf.blocks[0].ours, "let x = 1;");
        assert_eq!(cf.blocks[0].base, "let x = 0;");
        assert_eq!(cf.blocks[0].theirs, "let x = 2;");
        assert_eq!(cf.blocks[0].start_line, 1);
        assert_eq!(cf.blocks[0].end_line, 7);
    }

    #[test]
    fn parses_fifty_conflicts_quickly() {
        let mut raw = String::new();
        for i in 0..50 {
            raw.push_str(&format!(
                "ctx_a_{i}\nctx_b_{i}\nctx_c_{i}\n<<<<<<< HEAD\nlet v_{i} = 1;\n=======\nlet v_{i} = 2;\n>>>>>>> feat\nctx_d_{i}\n"
            ));
        }
        let cf = parse_conflict_text("src/big.rs", &raw);
        assert_eq!(cf.blocks.len(), 50);
    }

    #[test]
    fn shortens_sha_conflict_labels() {
        assert_eq!(
            short_conflict_label("f6269d20479d8edd7592d3b9370d6eba896a8ca1"),
            "f6269d2"
        );
        assert_eq!(
            short_conflict_label("commit f6269d20479d8edd7592d3b9370d6eba896a8ca1"),
            "commit f6269d2"
        );
        assert_eq!(short_conflict_label("HEAD"), "HEAD");
        assert_eq!(short_conflict_label("origin/main"), "origin/main");
        assert_eq!(short_conflict_label(""), "");
    }

    #[test]
    fn diagnoses_distinct_added_functions_as_accept_both() {
        let blk = ConflictBlock {
            ours_label: "HEAD".to_string(),
            base_label: String::new(),
            theirs_label: "f6269d20479d8edd7592d3b9370d6eba896a8ca1".to_string(),
            ours: "fn checkout_pr_branch_succeeds_when_already_checked_out() {\n    let tmp = std::env::temp_dir();\n    assert!(true);\n}".to_string(),
            base: String::new(),
            theirs: "fn hotspots_and_html_diff_export_work_on_real_repo() {\n    let tmp = std::env::temp_dir();\n    assert!(true);\n}".to_string(),
            start_line: 10,
            end_line: 20,
        };
        let d = diagnose_conflict_block(&blk);
        assert_eq!(d.kind, ConflictKind::BothAddedDifferent);
        assert_eq!(d.recommendation, ConflictRecommendation::Both);
        assert!(
            d.detail
                .contains("checkout_pr_branch_succeeds_when_already_checked_out")
        );
        assert!(
            d.detail
                .contains("hotspots_and_html_diff_export_work_on_real_repo")
        );
        assert_eq!(d.unique_ours_lines, 1);
        assert_eq!(d.unique_theirs_lines, 1);
    }

    #[test]
    fn diagnoses_modified_line_and_deletions_and_identical() {
        let mod_blk = ConflictBlock {
            ours_label: "HEAD".to_string(),
            base_label: String::new(),
            theirs_label: "feat".to_string(),
            ours: "let timeout = 30;".to_string(),
            base: String::new(),
            theirs: "let timeout = 60;".to_string(),
            start_line: 0,
            end_line: 4,
        };
        assert_eq!(
            diagnose_conflict_block(&mod_blk).kind,
            ConflictKind::BothModified
        );
        assert_eq!(
            diagnose_conflict_block(&mod_blk).recommendation,
            ConflictRecommendation::Review
        );

        let del_blk = ConflictBlock {
            ours: String::new(),
            theirs: "keep_me();\n".to_string(),
            ..mod_blk.clone()
        };
        assert_eq!(
            diagnose_conflict_block(&del_blk).kind,
            ConflictKind::YoursDeletedIncomingChanged
        );

        let same_blk = ConflictBlock {
            ours: "let x = 1;".to_string(),
            theirs: "let x = 1;".to_string(),
            ..mod_blk
        };
        assert_eq!(
            diagnose_conflict_block(&same_blk).kind,
            ConflictKind::Identical
        );
    }

    #[test]
    fn builds_single_hunk_patch() {
        let diff = FileDiff {
            path: "src/lib.rs".to_string(),
            lines: vec![
                DiffLine {
                    kind: DiffLineKind::Hunk,
                    old_line: 0,
                    new_line: 0,
                    text: "@@ -1,2 +1,2 @@".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: 1,
                    new_line: 1,
                    text: "fn a() {}".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Delete,
                    old_line: 2,
                    new_line: 0,
                    text: "let x = 1;".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Add,
                    old_line: 0,
                    new_line: 2,
                    text: "let x = 2;".to_string(),
                },
            ],
            ..Default::default()
        };
        let patch = build_hunk_patch(&diff, 0).expect("patch");
        assert!(patch.starts_with("--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,2 +1,2 @@\n"));
        assert!(patch.contains("-let x = 1;\n+let x = 2;\n"));
    }
}

pub fn fetch_remote(
    repo: &Path,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<(), String> {
    run_git_auth(
        repo,
        &["fetch", "--all", "--prune", "--tags"],
        auth_host,
        auth_token,
        allow_prompt,
    )
    .map(|_| ())
}

pub fn pull(
    repo: &Path,
    rebase: bool,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<(), String> {
    let args: &[&str] = if rebase {
        &["pull", "--rebase"]
    } else {
        &["pull"]
    };
    run_git_auth(repo, args, auth_host, auth_token, allow_prompt).map(|_| ())
}

pub fn push(
    repo: &Path,
    force_with_lease: bool,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<(), String> {
    let args: &[&str] = if force_with_lease {
        &["push", "--force-with-lease"]
    } else {
        &["push"]
    };
    run_git_auth(repo, args, auth_host, auth_token, allow_prompt).map(|_| ())
}

pub fn publish_branch(
    repo: &Path,
    branch: &str,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
    allow_prompt: bool,
) -> Result<(), String> {
    run_git_auth(
        repo,
        &["push", "-u", "origin", branch],
        auth_host,
        auth_token,
        allow_prompt,
    )
    .map(|_| ())
}

pub fn clone_repo(
    url: &str,
    parent_dir: &Path,
    folder_name: &str,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
) -> Result<PathBuf, String> {
    clone_repo_opts(url, parent_dir, folder_name, None, auth_host, auth_token)
}

pub fn clone_repo_opts(
    url: &str,
    parent_dir: &Path,
    folder_name: &str,
    shallow_depth: Option<u32>,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
) -> Result<PathBuf, String> {
    clone_repo_opts_ext(
        url,
        parent_dir,
        folder_name,
        shallow_depth,
        false,
        auth_host,
        auth_token,
    )
}

pub fn clone_repo_opts_ext(
    url: &str,
    parent_dir: &Path,
    folder_name: &str,
    shallow_depth: Option<u32>,
    partial_blobless: bool,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
) -> Result<PathBuf, String> {
    clone_repo_opts_full(
        url,
        parent_dir,
        folder_name,
        shallow_depth,
        partial_blobless,
        false,
        auth_host,
        auth_token,
    )
}

/// Validates a Git clone/submodule remote URL or local repo path against argument injection
/// (leading `-`) and unsafe `ext::` transport helpers.
pub fn validate_git_remote_url(url: &str) -> Result<String, String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("Repository URL cannot be empty.".to_string());
    }
    if u.starts_with('-') {
        return Err("Refusing repository URL starting with '-'.".to_string());
    }
    if u.chars()
        .any(|c| c.is_control() || matches!(c, '\0' | '\r' | '\n'))
    {
        return Err("Refusing repository URL containing control characters.".to_string());
    }
    let low = u.to_ascii_lowercase();
    if low.starts_with("ext::") {
        return Err("Refusing unsafe ext:: Git transport URL.".to_string());
    }
    if low.starts_with("https://")
        || low.starts_with("http://")
        || low.starts_with("ssh://")
        || low.starts_with("git://")
        || low.starts_with("file://")
    {
        return Ok(u.to_string());
    }
    // Allow SCP-style git URLs (e.g. git@github.com:owner/repo.git)
    if let Some((user_host, path)) = u.split_once(':')
        && user_host.contains('@')
        && !user_host.chars().any(char::is_whitespace)
        && !path.is_empty()
    {
        return Ok(u.to_string());
    }
    // Allow local bare/repo filesystem paths (e.g. C:\repos\origin.git or /tmp/origin.git)
    let p = Path::new(u);
    if p.exists() {
        return Ok(u.to_string());
    }
    Err(format!(
        "Unsupported repository URL scheme: {u}. Use https://, http://, ssh://, git@, file://, or an existing local repository path."
    ))
}

#[allow(clippy::too_many_arguments)]
pub fn clone_repo_opts_full(
    url: &str,
    parent_dir: &Path,
    folder_name: &str,
    shallow_depth: Option<u32>,
    partial_blobless: bool,
    sparse: bool,
    auth_host: Option<&str>,
    auth_token: Option<&str>,
) -> Result<PathBuf, String> {
    let safe_url = validate_git_remote_url(url)?;
    let target = if folder_name.trim().is_empty() {
        let name = safe_url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("repo")
            .trim_end_matches(".git");
        parent_dir.join(name)
    } else {
        parent_dir.join(folder_name.trim())
    };
    let mut cmd = Command::new("git");
    cmd.args(["-c", "protocol.ext.allow=never", "clone"]);
    let depth_s = shallow_depth.map(|d| d.max(1).to_string());
    if let Some(ref ds) = depth_s {
        cmd.args(["--depth", ds]);
    }
    if partial_blobless {
        cmd.arg("--filter=blob:none");
    }
    if sparse {
        cmd.arg("--sparse");
    }
    cmd.args(["--", &safe_url, &target.to_string_lossy()])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_auth_env(&mut cmd, auth_host, auth_token);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(target)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Applies a `.patch` file to the working tree using `git apply --3way`.
pub fn apply_patch_file(repo: &Path, patch_path: &Path) -> Result<(), String> {
    let ps = patch_path.to_string_lossy().into_owned();
    if ps.chars().any(char::is_control) {
        return Err("Refusing patch path containing control characters.".to_string());
    }
    run_git(repo, &["apply", "--3way", "--", &ps]).map(|_| ())
}

pub fn init_repo(dir: &Path) -> Result<PathBuf, String> {
    init_repo_with_options(dir, None, false)
}

pub fn gitignore_template_body(template: &str) -> Option<&'static str> {
    match template {
        "Rust" => Some("/target/\nCargo.lock\n**/*.rs.bk\n*.pdb\n"),
        "Node" => Some("node_modules/\ndist/\nbuild/\n.env\n*.log\n"),
        "Python" => Some("__pycache__/\n*.py[cod]\n.venv/\nvenv/\ndist/\n.env\n"),
        "Go" => Some("/bin/\n/dist/\n*.exe\n*.test\n*.out\n"),
        "C/C++" => Some("build/\n*.o\n*.obj\n*.exe\n*.dll\n*.pdb\n"),
        _ => None,
    }
}

pub fn init_repo_with_options(
    dir: &Path,
    gitignore_template: Option<&str>,
    create_readme: bool,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    run_git(dir, &["init", "-b", "main"]).or_else(|_| run_git(dir, &["init"]))?;
    if let Some(tpl) = gitignore_template.and_then(gitignore_template_body) {
        let gi = dir.join(".gitignore");
        if !gi.exists() {
            std::fs::write(&gi, tpl).map_err(|e| e.to_string())?;
        }
    }
    if create_readme {
        let rm = dir.join("README.md");
        if !rm.exists() {
            let name = dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Repository".to_string());
            std::fs::write(&rm, format!("# {name}\n")).map_err(|e| e.to_string())?;
        }
    }
    Ok(dir.to_path_buf())
}

/// Validates that `url` is a safe `http://` or `https://` URL with no control or shell characters.
pub fn validate_external_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty.".to_string());
    }
    if trimmed.starts_with('-') {
        return Err("Refusing URL starting with '-'.".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '\0' | '\r' | '\n' | '<' | '>' | '"' | '^' | '|'))
    {
        return Err("Refusing URL containing control or unsafe characters.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err("Only http:// and https:// URLs may be opened externally.".to_string());
    }
    Ok(trimmed.to_string())
}

#[cfg(target_os = "windows")]
fn shell_execute_open(target: &str) -> Result<(), String> {
    use std::ffi::c_void;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }
    const SW_SHOWNORMAL: i32 = 1;
    let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Null-terminated UTF-16 buffers outlive the synchronous ShellExecuteW call;
    // ShellExecuteW returns > 32 on success.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if rc > 32 {
        Ok(())
    } else {
        Err(format!("Failed to open target (ShellExecuteW code {rc})."))
    }
}

/// Opens a validated `http://` or `https://` URL in the default browser without invoking a shell.
pub fn open_url(url: &str) -> Result<(), String> {
    let safe = validate_external_url(url)?;
    #[cfg(target_os = "windows")]
    {
        shell_execute_open(&safe)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = safe;
        Ok(())
    }
}

/// Opens a local file with its default OS handler without invoking `cmd.exe`.
pub fn open_local_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("File does not exist: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        shell_execute_open(&path.to_string_lossy())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Ok(())
    }
}

pub fn open_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
}

/// Builds safe `(program, args, env)` for launching a terminal at `repo` without `cmd.exe`
/// or string interpolation (immune to quotes, Unicode curly quotes, and shell metacharacters).
pub fn terminal_launch_spec(
    repo: &Path,
    terminal: &str,
) -> (String, Vec<String>, Vec<(String, String)>) {
    let t = terminal.trim();
    if t.eq_ignore_ascii_case("wt") {
        (
            "wt".to_string(),
            vec!["-d".to_string(), repo.to_string_lossy().into_owned()],
            Vec::new(),
        )
    } else {
        (
            "powershell.exe".to_string(),
            vec![
                "-NoExit".to_string(),
                "-Command".to_string(),
                "Set-Location -LiteralPath $env:OXIDE_REPO_DIR".to_string(),
            ],
            vec![(
                "OXIDE_REPO_DIR".to_string(),
                repo.to_string_lossy().into_owned(),
            )],
        )
    }
}

pub fn open_in_terminal(repo: &Path, terminal: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let (prog, args, envs) = terminal_launch_spec(repo, terminal);
        let mut cmd = Command::new(&prog);
        cmd.args(&args).current_dir(repo);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map_err(|e| format!("Failed launching terminal: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (repo, terminal);
        Ok(())
    }
}

pub fn detect_lfs(repo: &Path) -> bool {
    std::fs::read_to_string(repo.join(".gitattributes"))
        .map(|s| s.contains("filter=lfs"))
        .unwrap_or(false)
}

pub fn fetch_submodules(repo: &Path) -> Vec<SubmoduleInfo> {
    if !repo.join(".gitmodules").exists() {
        return Vec::new();
    }
    let Ok(out) = run_git(repo, &["submodule", "status"]) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for line in out.lines() {
        if line.len() < 3 {
            continue;
        }
        let state = line.chars().next().unwrap_or(' ');
        let rest = line
            .chars()
            .next()
            .map(|c| &line[c.len_utf8()..])
            .unwrap_or("")
            .trim();
        let mut parts = rest.split_whitespace();
        if let (Some(sha), Some(name)) = (parts.next(), parts.next()) {
            list.push(SubmoduleInfo {
                name: name.to_string(),
                state,
                sha: sha.chars().take(7).collect(),
            });
        }
    }
    list
}

pub fn update_submodules(repo: &Path) -> Result<String, String> {
    run_git(repo, &["submodule", "update", "--init", "--recursive"])
}

pub fn lfs_pull(repo: &Path) -> Result<String, String> {
    run_git(repo, &["lfs", "pull"])
}

pub fn lfs_track(repo: &Path, pattern: &str) -> Result<String, String> {
    run_git(repo, &["lfs", "track", pattern.trim()])
}

pub fn lfs_untrack(repo: &Path, pattern: &str) -> Result<String, String> {
    run_git(repo, &["lfs", "untrack", pattern.trim()])
}

pub fn read_gitattributes(repo: &Path) -> String {
    std::fs::read_to_string(repo.join(".gitattributes")).unwrap_or_default()
}

pub fn append_gitattributes_rule(repo: &Path, rule: &str) -> Result<(), String> {
    let r = rule.trim();
    if r.is_empty() {
        return Ok(());
    }
    let path = repo.join(".gitattributes");
    let mut cur = std::fs::read_to_string(&path).unwrap_or_default();
    if cur.lines().any(|l| l.trim() == r) {
        return Ok(());
    }
    if !cur.is_empty() && !cur.ends_with('\n') {
        cur.push('\n');
    }
    cur.push_str(r);
    cur.push('\n');
    std::fs::write(&path, cur).map_err(|e| format!("Failed writing .gitattributes: {e}"))
}

pub fn open_external_diff(repo: &Path, rel_path: &str) -> Result<(), String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(repo)
        .args(["difftool", "-y", "--", rel_path]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed launching git difftool: {e}"))
}

pub fn open_external_mergetool(repo: &Path, rel_path: &str) -> Result<(), String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args([
        "-c",
        "mergetool.keepBackup=false",
        "mergetool",
        "-y",
        "--",
        rel_path,
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed launching git mergetool: {e}"))
}

pub fn submodule_add(repo: &Path, url: &str, path: &str) -> Result<String, String> {
    let u = validate_git_remote_url(url)?;
    let p = path.trim();
    if p.starts_with('-') {
        return Err("Refusing submodule path starting with '-'.".to_string());
    }
    if p.is_empty() {
        run_git(
            repo,
            &[
                "-c",
                "protocol.ext.allow=never",
                "submodule",
                "add",
                "--",
                &u,
            ],
        )
    } else {
        run_git(
            repo,
            &[
                "-c",
                "protocol.ext.allow=never",
                "submodule",
                "add",
                "--",
                &u,
                p,
            ],
        )
    }
}

pub fn submodule_remove(repo: &Path, path: &str) -> Result<String, String> {
    let p = path.trim();
    if p.is_empty() {
        return Err("Submodule path cannot be empty.".to_string());
    }
    let _ = run_git(repo, &["submodule", "deinit", "-f", "--", p]);
    run_git(repo, &["rm", "-f", "--", p])
}

/// Marks an untracked file with `git add -N` (intent-to-add) so it appears in diffs
/// and supports line/hunk staging before committing.
pub fn stage_intent_to_add(repo: &Path, path: &str) -> Result<(), String> {
    run_git(repo, &["add", "-N", "--", path]).map(|_| ())
}

pub fn squash_last_n(repo: &Path, n: usize, message: &str) -> Result<String, String> {
    if n < 2 {
        return Err("Select at least 2 commits to squash.".to_string());
    }
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit message cannot be empty.".to_string());
    }
    let target = format!("HEAD~{n}");
    run_git(repo, &["reset", "--soft", &target])?;
    run_git(repo, &["commit", "-m", msg])
}

pub fn compare_branches(
    repo: &Path,
    base: &str,
    compare: &str,
) -> Result<(Vec<CommitRow>, Vec<CommitFileStat>), String> {
    let range = format!("{base}..{compare}");
    let log_out = run_git(
        repo,
        &[
            "log",
            "--max-count=100",
            "--format=%H%x09%h%x09%an%x09%at%x09%s",
            &range,
        ],
    )?;
    let mut commits = Vec::new();
    for line in log_out.lines() {
        let mut parts = line.splitn(5, '\t');
        if let (Some(hash), Some(short), Some(author), Some(ts_s), Some(subj)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) {
            let ts = ts_s.parse::<i64>().unwrap_or(0);
            commits.push(CommitRow {
                hash: hash.to_string(),
                short_hash: short.to_string(),
                author: author.to_string(),
                email: String::new(),
                relative_time: format_relative_time(ts),
                timestamp: ts,
                subject: subj.to_string(),
                parents: Vec::new(),
                parent_count: 1,
                refs: String::new(),
                refs_list: Vec::new(),
            });
        }
    }
    let num_out = run_git(repo, &["diff", "--numstat", base, compare])?;
    let mut files = Vec::new();
    for line in num_out.lines() {
        let mut parts = line.splitn(3, '\t');
        if let (Some(a), Some(d), Some(path)) = (parts.next(), parts.next(), parts.next()) {
            files.push(CommitFileStat {
                path: path.to_string(),
                status: FileStatusKind::Modified,
                additions: a.parse().unwrap_or(0),
                deletions: d.parse().unwrap_or(0),
            });
        }
    }
    Ok((commits, files))
}

/// Scans a parent folder (up to `max_depth`) for Git repositories.
pub fn scan_repos_in_folder(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    fn walk(cur: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
        if depth > max_depth {
            return;
        }
        if cur.join(".git").exists() {
            out.push(cur.to_path_buf());
            return;
        }
        let Ok(entries) = std::fs::read_dir(cur) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(name, "node_modules" | "target" | ".git" | "dist" | "build") {
                    continue;
                }
                walk(&p, depth + 1, max_depth, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 0, max_depth, &mut out);
    out.sort();
    out
}

/// Appends a rule to `<repo>/.gitignore` (creating the file if needed, skipping duplicates).
pub fn append_gitignore_rule(repo: &Path, rule: &str) -> Result<bool, String> {
    let trimmed = rule.trim();
    if trimmed.is_empty() {
        return Err("Ignore rule cannot be empty.".to_string());
    }
    let gi = repo.join(".gitignore");
    let existing = std::fs::read_to_string(&gi).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == trimmed) {
        return Ok(false);
    }
    let mut next = existing;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(trimmed);
    next.push('\n');
    std::fs::write(&gi, next).map_err(|e| format!("Failed to write .gitignore: {e}"))?;
    Ok(true)
}

/// Derives a `.gitignore` pattern for a file's extension (e.g. `*.log`).
pub fn gitignore_ext_rule(rel_path: &str) -> Option<String> {
    let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    let (_, ext) = name.rsplit_once('.')?;
    if ext.is_empty() {
        None
    } else {
        Some(format!("*.{ext}"))
    }
}

/// Derives a `.gitignore` pattern for a file's parent folder (e.g. `src/gen/`).
pub fn gitignore_folder_rule(rel_path: &str) -> Option<String> {
    let (dir, _) = rel_path.rsplit_once('/')?;
    if dir.is_empty() {
        None
    } else {
        Some(format!("{dir}/"))
    }
}

/// Loads a repository's PR template if present (`.github/PULL_REQUEST_TEMPLATE.md` etc.).
pub fn fetch_pr_template(repo: &Path) -> Option<String> {
    for rel in [
        ".github/PULL_REQUEST_TEMPLATE.md",
        ".github/pull_request_template.md",
        "PULL_REQUEST_TEMPLATE.md",
        "pull_request_template.md",
        "docs/pull_request_template.md",
    ] {
        let p = repo.join(rel);
        if p.is_file()
            && let Ok(txt) = std::fs::read_to_string(&p)
        {
            let t = txt.trim();
            if !t.is_empty() {
                return Some(txt);
            }
        }
    }
    None
}

/// Returns a compact unified diff preview for a single commit (used inside Cherry-pick preview).
pub fn fetch_single_commit_diff_preview(repo: &Path, sha: &str) -> Result<String, String> {
    let out = run_git(
        repo,
        &["show", "--stat", "--patch", "-U2", "--no-color", sha],
    )?;
    let mut lines = Vec::new();
    for l in out.lines().take(120) {
        lines.push(l);
    }
    Ok(lines.join("\n"))
}

/// Constant PowerShell script for native Windows toast notifications.
/// Text is read from `$env:OXIDE_TOAST_TITLE` and `$env:OXIDE_TOAST_BODY` (never interpolated).
pub const WINDOWS_TOAST_PS_SCRIPT: &str = "\
    [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
    $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
    $n = $x.GetElementsByTagName('text'); \
    $n.Item(0).AppendChild($x.CreateTextNode($env:OXIDE_TOAST_TITLE)) > $null; \
    $n.Item(1).AppendChild($x.CreateTextNode($env:OXIDE_TOAST_BODY)) > $null; \
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('OxideGit').Show([Windows.UI.Notifications.ToastNotification]::new($x))";

/// Fires a best-effort native Windows toast notification (non-blocking, no extra dependencies).
pub fn send_windows_toast(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        let t = title.replace(['\0', '\r', '\n'], " ");
        let b = body.replace(['\0', '\r', '\n'], " ");
        std::thread::spawn(move || {
            let _ = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    WINDOWS_TOAST_PS_SCRIPT,
                ])
                .env("OXIDE_TOAST_TITLE", t)
                .env("OXIDE_TOAST_BODY", b)
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, body);
    }
}

/// Deletes multiple local tags in a single git command.
pub fn delete_tags_batch(repo: &Path, tags: &[String]) -> Result<usize, String> {
    if tags.is_empty() {
        return Ok(0);
    }
    let mut args = vec!["tag", "-d", "--"];
    for t in tags {
        args.push(validate_git_arg_not_flag("tag name", t)?);
    }
    run_git(repo, &args)?;
    Ok(tags.len())
}

/// Returns the path to the crash-safe redacted error log file.
pub fn error_log_path() -> PathBuf {
    let base = crate::config::AppConfig::config_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    base.join("logs").join("oxide-errors.log")
}

/// Appends a secret-redacted error line to `%APPDATA%/OxideGit/logs/oxide-errors.log`.
pub fn append_error_log(raw_err: &str) {
    use std::io::Write;
    let p = error_log_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let clean = crate::service::redact_secrets(raw_err).replace(['\r', '\n'], " ");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
    {
        let _ = writeln!(f, "[{ts}] {clean}");
    }
}

#[cfg(test)]
mod gitignore_tests {
    use super::*;

    #[test]
    fn loads_pr_template_when_present() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide-prtpl-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(tmp.join(".github")).unwrap();
        assert!(fetch_pr_template(&tmp).is_none());
        std::fs::write(
            tmp.join(".github/PULL_REQUEST_TEMPLATE.md"),
            "## Summary\n- ",
        )
        .unwrap();
        assert!(fetch_pr_template(&tmp).unwrap().contains("## Summary"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn builds_ext_and_folder_gitignore_rules() {
        assert_eq!(
            gitignore_ext_rule("logs/app.log"),
            Some("*.log".to_string())
        );
        assert_eq!(gitignore_ext_rule("Makefile"), None);
        assert_eq!(
            gitignore_folder_rule("src/generated/out.rs"),
            Some("src/generated/".to_string())
        );
        assert_eq!(gitignore_folder_rule("README.md"), None);
    }

    #[test]
    fn builds_single_line_patch_and_detects_images() {
        let diff = FileDiff {
            path: "src/a.rs".to_string(),
            lines: vec![
                DiffLine {
                    kind: DiffLineKind::Hunk,
                    old_line: 10,
                    new_line: 10,
                    text: "@@ -10,2 +10,3 @@".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: 10,
                    new_line: 10,
                    text: "fn main() {".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Add,
                    old_line: 0,
                    new_line: 11,
                    text: "let x = 1;".to_string(),
                },
                DiffLine {
                    kind: DiffLineKind::Delete,
                    old_line: 11,
                    new_line: 0,
                    text: "let old = 0;".to_string(),
                },
            ],
            additions: 1,
            deletions: 1,
            is_binary: false,
            backend: "test",
            elapsed_ms: 0.0,
        };
        let add_patch = build_single_line_patch(&diff, 2).expect("add patch");
        assert!(add_patch.contains("@@ -10,0 +11,1 @@"), "got: {add_patch}");
        assert!(add_patch.contains("+let x = 1;"));
        let del_patch = build_single_line_patch(&diff, 3).expect("del patch");
        assert!(del_patch.contains("@@ -11,1 +11,0 @@"), "got: {del_patch}");
        assert!(del_patch.contains("-let old = 0;"));
        assert!(build_single_line_patch(&diff, 0).is_none());
        assert!(is_image_path("assets/logo.PNG"));
        assert!(!is_image_path("src/main.rs"));
    }

    #[test]
    fn init_repo_with_template_and_readme_and_identity() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide-init-opt-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let res = init_repo_with_options(&tmp, Some("Rust"), true).expect("init repo");
        assert_eq!(res, tmp);
        let gi = std::fs::read_to_string(tmp.join(".gitignore")).expect("gitignore");
        assert!(gi.contains("/target/"));
        let rm = std::fs::read_to_string(tmp.join("README.md")).expect("readme");
        assert!(rm.starts_with("# oxide-init-opt-"));
        set_local_identity(&tmp, "Oxide Test", "test@oxide.local").expect("set identity");
        let (n, e) = get_local_identity(&tmp);
        assert_eq!(n, "Oxide Test");
        assert_eq!(e, "test@oxide.local");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cleanup_branches_line_endings_and_conflict_drafts() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide-p10-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        init_repo_with_options(&tmp, None, true).expect("init");
        set_local_identity(&tmp, "T", "t@t.local").expect("id");
        std::fs::write(tmp.join("lf.txt"), "a\nb\nc\n").unwrap();
        std::fs::write(tmp.join("crlf.txt"), "a\r\nb\r\n").unwrap();
        std::fs::write(tmp.join("mix.txt"), "a\r\nb\nc\n").unwrap();
        assert_eq!(detect_line_endings(&tmp, "lf.txt"), Some("LF"));
        assert_eq!(detect_line_endings(&tmp, "crlf.txt"), Some("CRLF"));
        assert_eq!(detect_line_endings(&tmp, "mix.txt"), Some("Mixed"));

        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "init"]).unwrap();
        run_git(&tmp, &["branch", "feat/merged-one"]).unwrap();
        assert_eq!(count_unique_local_commits(&tmp, "feat/merged-one"), 0);
        run_git(&tmp, &["checkout", "-b", "feat/unmerged-one"]).unwrap();
        std::fs::write(tmp.join("u.txt"), "unique").unwrap();
        run_git(&tmp, &["add", "u.txt"]).unwrap();
        run_git(&tmp, &["commit", "-m", "unique commit"]).unwrap();
        assert_eq!(count_unique_local_commits(&tmp, "feat/unmerged-one"), 1);
        run_git(&tmp, &["checkout", "-"]).unwrap();
        run_git(&tmp, &["branch", "-D", "feat/unmerged-one"]).unwrap();
        let prot = vec!["main".to_string(), "master".to_string()];
        let list = list_cleanup_branches(&tmp, &prot).expect("list");
        assert!(list.iter().any(|b| b.name == "feat/merged-one" && b.merged));
        assert!(!list.iter().any(|b| b.name == "main" || b.name == "master"));

        let (del, errs) = delete_branches_safe(&tmp, &["feat/merged-one".to_string()]);
        assert_eq!(del, vec!["feat/merged-one"]);
        assert!(errs.is_empty());

        save_conflict_draft(&tmp, "a.rs", "resolved body");
        assert_eq!(
            load_conflict_draft(&tmp, "a.rs").as_deref(),
            Some("resolved body")
        );
        clear_conflict_draft(&tmp, "a.rs");
        assert!(load_conflict_draft(&tmp, "a.rs").is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

// ============================================================================
// 1. LIVE MERGE / REBASE CONFLICT PRE-FLIGHT (read-only git merge-tree)
// ============================================================================

#[derive(Debug, Clone)]
pub struct MergePreflight {
    pub target: String,
    pub clean: bool,
    pub conflicting_files: Vec<String>,
    pub ms: f64,
}

/// Runs a zero-mutation, in-memory merge simulation between `HEAD` and `target_ref`
/// using `git merge-tree --write-tree --name-only` (requires Git 2.38+).
pub fn preflight_merge(repo: &Path, target_ref: &str) -> Result<MergePreflight, String> {
    let target = target_ref.trim();
    if target.is_empty() {
        return Err("Target branch is empty.".to_string());
    }
    let t0 = std::time::Instant::now();
    let mut cmd = Command::new("git");
    cmd.args([
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        "HEAD",
        target,
    ])
    .current_dir(repo);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run git merge-tree: {e}"))?;
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    match out.status.code() {
        Some(0) => Ok(MergePreflight {
            target: target.to_string(),
            clean: true,
            conflicting_files: Vec::new(),
            ms,
        }),
        Some(1) => {
            // First line is the resulting tree OID; subsequent non-empty lines are conflicting paths.
            let files: Vec<String> = stdout
                .lines()
                .skip(1)
                .map(|l| l.trim().replace('\\', "/"))
                .filter(|s| !s.is_empty())
                .collect();
            Ok(MergePreflight {
                target: target.to_string(),
                clean: false,
                conflicting_files: files,
                ms,
            })
        }
        _ => Err(if stderr.trim().is_empty() {
            format!("git merge-tree failed (status {:?})", out.status.code())
        } else {
            stderr.trim().to_string()
        }),
    }
}

// ============================================================================
// 2. GIT TIME MACHINE — UNIFIED RESCUE TIMELINE
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeMachineKind {
    Reflog,
    DeletedBranch,
    DiscardBackup,
}

#[derive(Debug, Clone)]
pub struct TimeMachineItem {
    pub kind: TimeMachineKind,
    pub title: String,
    pub detail: String,
    pub date: String,
    pub sha: Option<String>,
    pub branch_name: Option<String>,
    pub backup_path: Option<PathBuf>,
}

/// Aggregates recoverable items from reflog, deleted branch checkouts found in reflog,
/// and disk-backed discard snapshots into one chronological rescue timeline.
pub fn load_time_machine(repo: &Path, limit: usize) -> Vec<TimeMachineItem> {
    let mut items = Vec::new();
    let existing_locals: std::collections::HashSet<String> = run_git(
        repo,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )
    .map(|o| {
        o.lines()
            .map(|l| l.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    })
    .unwrap_or_default();

    let mut seen_deleted = std::collections::HashSet::new();
    if let Ok(entries) = fetch_reflog(repo, limit.clamp(10, 120)) {
        for (idx, e) in entries.iter().enumerate() {
            // Detect deleted branch names from checkout transitions:
            // "checkout: moving from feat/old to main"
            if let Some(rest) = e.subject.strip_prefix("checkout: moving from ")
                && let Some((from_br, _to_br)) = rest.split_once(" to ")
            {
                let br = from_br.trim();
                let is_sha = br.len() >= 7 && br.chars().all(|c| c.is_ascii_hexdigit());
                if !br.is_empty()
                    && !is_sha
                    && !existing_locals.contains(br)
                    && seen_deleted.insert(br.to_string())
                {
                    // The previous reflog entry (idx + 1) points to the tip we moved off from.
                    let tip = entries
                        .get(idx + 1)
                        .map(|p| p.hash.clone())
                        .unwrap_or_else(|| e.hash.clone());
                    let short_tip: String = tip.chars().take(7).collect();
                    items.push(TimeMachineItem {
                        kind: TimeMachineKind::DeletedBranch,
                        title: format!("Deleted branch '{br}'"),
                        detail: format!("Last seen at {short_tip} before switching away"),
                        date: e.date.clone(),
                        sha: Some(tip),
                        branch_name: Some(br.to_string()),
                        backup_path: None,
                    });
                }
            }
            items.push(TimeMachineItem {
                kind: TimeMachineKind::Reflog,
                title: e.subject.clone(),
                detail: format!("{} · {}", e.selector, e.short_hash),
                date: e.date.clone(),
                sha: Some(e.hash.clone()),
                branch_name: None,
                backup_path: None,
            });
        }
    }

    // Surface recent discard backups written by service::save_discard_backup.
    let backup_dir = std::env::temp_dir().join("oxide-git-discard-backups");
    if let Ok(rd) = std::fs::read_dir(&backup_dir) {
        let mut files: Vec<(std::time::SystemTime, PathBuf, String)> = rd
            .flatten()
            .filter_map(|ent| {
                let p = ent.path();
                if !p.is_file() {
                    return None;
                }
                let mtime = ent.metadata().ok()?.modified().ok()?;
                let name = p.file_name()?.to_string_lossy().to_string();
                Some((mtime, p, name))
            })
            .collect();
        files.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_mt, p, name) in files.into_iter().take(12) {
            let display_name = name
                .split_once('-')
                .map(|(_, rest)| rest.to_string())
                .unwrap_or(name);
            items.push(TimeMachineItem {
                kind: TimeMachineKind::DiscardBackup,
                title: format!("Discarded file: {display_name}"),
                detail: "Saved snapshot available to inspect or copy back".to_string(),
                date: "snapshot".to_string(),
                sha: None,
                branch_name: None,
                backup_path: Some(p),
            });
        }
    }

    items
}

// ============================================================================
// 3. MULTI-REPO MISSION CONTROL SCANNER
// ============================================================================

#[derive(Debug, Clone)]
pub struct RepoOverview {
    pub path: PathBuf,
    pub name: String,
    pub branch: String,
    pub dirty_count: usize,
    pub ahead: usize,
    pub behind: usize,
    pub has_conflicts: bool,
    pub active_op: ActiveGitOp,
    pub lock_age_secs: Option<u64>,
    pub has_remote: bool,
    pub last_subject: String,
    pub last_date: String,
    pub error: Option<String>,
}

/// Scans multiple repositories in parallel (read-only) for the Mission Control dashboard.
pub fn scan_repo_overview(paths: &[PathBuf]) -> Vec<RepoOverview> {
    std::thread::scope(|s| {
        let handles: Vec<_> = paths
            .iter()
            .map(|path| {
                let p = path.clone();
                s.spawn(move || inspect_single_repo(&p))
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

fn inspect_single_repo(path: &Path) -> RepoOverview {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("repo")
        .to_string();
    if !path.join(".git").exists() {
        return RepoOverview {
            path: path.to_path_buf(),
            name,
            branch: String::new(),
            dirty_count: 0,
            ahead: 0,
            behind: 0,
            has_conflicts: false,
            active_op: ActiveGitOp::None,
            lock_age_secs: None,
            has_remote: false,
            last_subject: String::new(),
            last_date: String::new(),
            error: Some("Folder missing or not a Git repository".to_string()),
        };
    }
    let lock_age_secs = detect_index_lock(path).map(|(_, age)| age);
    let has_remote = run_git(path, &["remote"])
        .map(|o| !o.trim().is_empty())
        .unwrap_or(false);
    let (last_subject, last_date) = run_git(path, &["log", "-1", "--format=%s%x1f%cr"])
        .ok()
        .and_then(|o| {
            let line = o.lines().next()?;
            let (subj, dt) = line.split_once('\x1f')?;
            Some((subj.trim().to_string(), dt.trim().to_string()))
        })
        .unwrap_or_default();

    match fetch_status_full(path) {
        Ok(st) => RepoOverview {
            path: path.to_path_buf(),
            name,
            branch: st.branch,
            dirty_count: st.staged.len() + st.unstaged.len(),
            ahead: st.ahead,
            behind: st.behind,
            has_conflicts: st.has_conflicts,
            active_op: st.active_op,
            lock_age_secs,
            has_remote,
            last_subject,
            last_date,
            error: None,
        },
        Err(e) => RepoOverview {
            path: path.to_path_buf(),
            name,
            branch: String::new(),
            dirty_count: 0,
            ahead: 0,
            behind: 0,
            has_conflicts: false,
            active_op: ActiveGitOp::None,
            lock_age_secs,
            has_remote,
            last_subject,
            last_date,
            error: Some(e),
        },
    }
}

#[cfg(test)]
mod superpower_tests {
    use super::*;

    #[test]
    fn preflight_detects_clean_and_conflicting_merges_without_touching_tree() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide_preflight_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        run_git(&tmp, &["init", "-b", "main"]).unwrap();
        run_git(&tmp, &["config", "user.name", "Test"]).unwrap();
        run_git(&tmp, &["config", "user.email", "t@example.com"]).unwrap();
        std::fs::write(tmp.join("a.txt"), "base\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "init"]).unwrap();

        // Clean branch
        run_git(&tmp, &["checkout", "-b", "feat/clean"]).unwrap();
        std::fs::write(tmp.join("b.txt"), "clean\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "clean change"]).unwrap();

        // Conflicting branch
        run_git(&tmp, &["checkout", "main"]).unwrap();
        run_git(&tmp, &["checkout", "-b", "feat/conflict"]).unwrap();
        std::fs::write(tmp.join("a.txt"), "conflict branch\n").unwrap();
        run_git(&tmp, &["commit", "-am", "conflict edit"]).unwrap();

        run_git(&tmp, &["checkout", "main"]).unwrap();
        std::fs::write(tmp.join("a.txt"), "main branch\n").unwrap();
        run_git(&tmp, &["commit", "-am", "main edit"]).unwrap();

        let clean = preflight_merge(&tmp, "feat/clean").expect("clean preflight");
        assert!(clean.clean);
        assert!(clean.conflicting_files.is_empty());

        let bad = preflight_merge(&tmp, "feat/conflict").expect("conflict preflight");
        assert!(!bad.clean);
        assert!(bad.conflicting_files.iter().any(|f| f == "a.txt"));

        // Working tree must remain completely untouched
        assert_eq!(
            std::fs::read_to_string(tmp.join("a.txt")).unwrap(),
            "main branch\n"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn time_machine_and_mission_control_scan_real_repos() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide_tm_mc_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        run_git(&tmp, &["init", "-b", "main"]).unwrap();
        run_git(&tmp, &["config", "user.name", "Test"]).unwrap();
        run_git(&tmp, &["config", "user.email", "t@example.com"]).unwrap();
        std::fs::write(tmp.join("hello.txt"), "v1\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "initial"]).unwrap();

        // Create and delete a branch after switching away
        run_git(&tmp, &["checkout", "-b", "feat/gone"]).unwrap();
        std::fs::write(tmp.join("gone.txt"), "secret\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "work on gone"]).unwrap();
        run_git(&tmp, &["checkout", "main"]).unwrap();
        run_git(&tmp, &["branch", "-D", "feat/gone"]).unwrap();

        let tm = load_time_machine(&tmp, 40);
        assert!(tm.iter().any(|i| i.kind == TimeMachineKind::Reflog));
        assert!(tm.iter().any(|i| i.kind == TimeMachineKind::DeletedBranch
            && i.branch_name.as_deref() == Some("feat/gone")));

        // Dirty file + Mission Control scan
        std::fs::write(tmp.join("dirty.txt"), "untracked").unwrap();
        let over = scan_repo_overview(std::slice::from_ref(&tmp));
        assert_eq!(over.len(), 1);
        assert_eq!(over[0].branch, "main");
        assert_eq!(over[0].dirty_count, 1);
        assert!(over[0].error.is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn hotspots_and_html_diff_export_work_on_real_repo() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide_hs_html_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        run_git(&tmp, &["init", "-b", "main"]).unwrap();
        run_git(&tmp, &["config", "user.name", "Solo Owner"]).unwrap();
        run_git(&tmp, &["config", "user.email", "solo@example.com"]).unwrap();
        std::fs::write(tmp.join("core.rs"), "fn a() {}\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "feat: add core"]).unwrap();
        std::fs::write(
            tmp.join("core.rs"),
            "fn a() { let x = \"<script>alert(1)</script>\"; }\n",
        )
        .unwrap();
        run_git(&tmp, &["commit", "-am", "fix: xss <tag>"]).unwrap();

        let hs = compute_file_hotspots(&tmp, 100);
        assert_eq!(hs[0].path, "core.rs");
        assert_eq!(hs[0].commits, 2);
        assert_eq!(hs[0].primary_owner, "Solo Owner");
        assert_eq!(hs[0].owner_share_pct, 100);
        assert!(hs[0].bus_factor_risk);

        let sha = run_git(&tmp, &["rev-parse", "HEAD"])
            .unwrap()
            .trim()
            .to_string();
        let html_path =
            export_commit_html_diff(&tmp, &sha, "fix: xss <tag>", "Solo Owner", "just now")
                .expect("export html");
        let html = std::fs::read_to_string(&html_path).unwrap();
        assert!(html.contains("data-theme='dark'"));
        assert!(html.contains("table class='diff split'"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));

        let _ = std::fs::remove_file(&html_path);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn checkout_pr_branch_succeeds_when_already_checked_out() {
        let base = std::env::temp_dir().join(format!(
            "oxide_pr_co_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let remote = base.join("remote.git");
        let work = base.join("work");
        std::fs::create_dir_all(&remote).unwrap();
        std::fs::create_dir_all(&work).unwrap();

        run_git(&remote, &["init", "--bare", "-b", "main"]).unwrap();
        run_git(&work, &["init", "-b", "main"]).unwrap();
        run_git(&work, &["config", "user.name", "Test"]).unwrap();
        run_git(&work, &["config", "user.email", "t@example.com"]).unwrap();
        std::fs::write(work.join("f.txt"), "v1\n").unwrap();
        run_git(&work, &["add", "."]).unwrap();
        run_git(&work, &["commit", "-m", "init"]).unwrap();
        run_git(
            &work,
            &["remote", "add", "origin", &remote.to_string_lossy()],
        )
        .unwrap();
        run_git(&work, &["push", "-u", "origin", "main"]).unwrap();

        // Publish synthetic GitHub PR ref refs/pull/14/head
        run_git(&work, &["checkout", "-b", "feat/pr14"]).unwrap();
        std::fs::write(work.join("f.txt"), "v2\n").unwrap();
        run_git(&work, &["commit", "-am", "pr14 commit"]).unwrap();
        run_git(&work, &["push", "origin", "HEAD:refs/pull/14/head"]).unwrap();
        run_git(&work, &["checkout", "main"]).unwrap();

        // First checkout creates & switches to pr-14
        let msg1 = checkout_pr_branch(&work, 14).expect("first checkout_pr_branch");
        assert!(msg1.contains("Checked out PR #14"));

        // Second checkout while ALREADY on pr-14 must NOT fail with "refusing to fetch into branch"
        let msg2 = checkout_pr_branch(&work, 14).expect("second checkout_pr_branch");
        assert!(msg2.contains("Already on PR #14"));

        // Remote PR advances -> calling again fast-forwards pr-14 cleanly
        let work2 = base.join("work2");
        run_git(&base, &["clone", &remote.to_string_lossy(), "work2"]).unwrap();
        run_git(&work2, &["config", "user.name", "Test"]).unwrap();
        run_git(&work2, &["config", "user.email", "t@example.com"]).unwrap();
        run_git(&work2, &["fetch", "origin", "refs/pull/14/head"]).unwrap();
        run_git(&work2, &["checkout", "-b", "pr14-ext", "FETCH_HEAD"]).unwrap();
        std::fs::write(work2.join("f.txt"), "v3\n").unwrap();
        run_git(&work2, &["commit", "-am", "pr14 update"]).unwrap();
        run_git(&work2, &["push", "origin", "HEAD:refs/pull/14/head"]).unwrap();

        let msg3 = checkout_pr_branch(&work, 14).expect("ff update checkout_pr_branch");
        assert!(msg3.contains("Updated PR #14"));
        assert_eq!(
            std::fs::read_to_string(work.join("f.txt")).unwrap().trim(),
            "v3"
        );

        // Advance main with a conflicting edit -> checkout_pr_and_merge_base surfaces conflict!
        run_git(&work2, &["checkout", "main"]).unwrap();
        std::fs::write(work2.join("f.txt"), "main-conflict\n").unwrap();
        run_git(&work2, &["commit", "-am", "main conflict"]).unwrap();
        run_git(&work2, &["push", "origin", "main"]).unwrap();

        let msg4 = checkout_pr_and_merge_base(&work, 14, "main").expect("merge base conflict");
        assert!(msg4.contains("1 conflicted file"));
        let conflicted = list_conflicted_files(&work).unwrap();
        assert_eq!(conflicted, vec!["f.txt"]);

        // Calling checkout_pr_and_merge_base AGAIN while mid-merge must NOT fail on merge --ff-only
        let msg5 = checkout_pr_and_merge_base(&work, 14, "main")
            .expect("repeat merge base while already conflicted");
        assert!(msg5.contains("already has 1 conflicted file"));

        // Abort merge, add a local unpushed commit on pr-14, switch to main ->
        // checkout_pr_branch must refuse to silently overwrite local commits with `-B`
        run_git(&work, &["merge", "--abort"]).unwrap();
        std::fs::write(work.join("local_only.txt"), "keep me\n").unwrap();
        run_git(&work, &["add", "local_only.txt"]).unwrap();
        run_git(&work, &["commit", "-m", "local unpushed commit"]).unwrap();
        let local_sha = run_git(&work, &["rev-parse", "HEAD"])
            .unwrap()
            .trim()
            .to_string();
        run_git(&work, &["checkout", "main"]).unwrap();

        let err = checkout_pr_branch(&work, 14)
            .expect_err("must refuse to overwrite diverged local pr-14");
        assert!(err.contains("commits not on GitHub PR #14"));
        let after_sha = run_git(&work, &["rev-parse", "refs/heads/pr-14"])
            .unwrap()
            .trim()
            .to_string();
        assert_eq!(after_sha, local_sha);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_files_from_commit_handles_added_modified_and_modes() {
        let tmp = std::env::temp_dir().join(format!(
            "oxide_rm_files_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        run_git(&tmp, &["init", "-b", "main"]).unwrap();
        run_git(&tmp, &["config", "user.name", "Test"]).unwrap();
        run_git(&tmp, &["config", "user.email", "t@example.com"]).unwrap();

        std::fs::write(tmp.join("a.txt"), "v1\n").unwrap();
        std::fs::write(tmp.join("b.txt"), "base\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "init"]).unwrap();

        // Commit 2 modifies a.txt and adds c.txt and d.txt.
        std::fs::write(tmp.join("a.txt"), "v2\n").unwrap();
        std::fs::write(tmp.join("c.txt"), "added c\n").unwrap();
        std::fs::write(tmp.join("d.txt"), "added d\n").unwrap();
        run_git(&tmp, &["add", "."]).unwrap();
        run_git(&tmp, &["commit", "-m", "feat: multi"]).unwrap();
        let c2 = run_git(&tmp, &["rev-parse", "HEAD"])
            .unwrap()
            .trim()
            .to_string();

        // 1) Amend HEAD removing added c.txt + modified a.txt while keeping working tree files.
        let msg = remove_files_from_commit(
            &tmp,
            &c2,
            &["a.txt".to_string(), "c.txt".to_string()],
            true,
            true,
        )
        .unwrap();
        assert!(msg.contains("Amended HEAD"));
        let amended_files = run_git(
            &tmp,
            &["diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"],
        )
        .unwrap();
        assert_eq!(amended_files.trim(), "d.txt");
        // Working tree copies kept intact!
        assert_eq!(std::fs::read_to_string(tmp.join("a.txt")).unwrap(), "v2\n");
        assert!(tmp.join("c.txt").exists());

        // 2) Safe new commit (for pushed PRs) removing d.txt from HEAD without amending.
        let head_before = run_git(&tmp, &["rev-parse", "HEAD"])
            .unwrap()
            .trim()
            .to_string();
        let msg2 =
            remove_files_from_commit(&tmp, &head_before, &["d.txt".to_string()], false, true)
                .unwrap();
        assert!(msg2.contains("Created commit removing"));
        let parent = run_git(&tmp, &["rev-parse", "HEAD^"])
            .unwrap()
            .trim()
            .to_string();
        assert_eq!(parent, head_before);
        assert!(tmp.join("d.txt").exists());

        // 3) Rejects path traversal.
        assert!(
            remove_files_from_commit(
                &tmp,
                &head_before,
                &["../evil.txt".to_string()],
                false,
                true
            )
            .is_err()
        );

        // 4) Rejects when unrelated staged changes exist (never mixes them in).
        std::fs::write(tmp.join("wip.txt"), "unrelated staged\n").unwrap();
        run_git(&tmp, &["add", "wip.txt"]).unwrap();
        assert!(
            remove_files_from_commit(&tmp, &head_before, &["a.txt".to_string()], false, true)
                .unwrap_err()
                .contains("staged changes")
        );
        run_git(&tmp, &["reset", "-q", "HEAD", "--", "wip.txt"]).unwrap();

        // 5) Empty-commit guard rolls back index cleanly instead of leaving staged deletions.
        let tip = run_git(&tmp, &["rev-parse", "HEAD"])
            .unwrap()
            .trim()
            .to_string();
        assert!(
            remove_files_from_commit(&tmp, &tip, &["d.txt".to_string()], true, true)
                .unwrap_err()
                .contains("empty commit")
        );
        let staged_after = run_git(&tmp, &["diff", "--cached", "--name-only"]).unwrap();
        assert!(
            staged_after.trim().is_empty(),
            "index must be rolled back, got: {staged_after}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
