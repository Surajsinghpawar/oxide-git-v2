use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const MAX_PENDING_PATHS: usize = 256;

/// Normalizes a filesystem path emitted by `notify` to a repo-relative slash path,
/// stripping Windows extended-length `\\?\` prefixes and comparing case-insensitively on Windows.
pub fn normalize_watch_rel_path(repo_path: &Path, event_path: &Path) -> Option<String> {
    let strip_verbatim = |p: &Path| -> String {
        let s = p.to_string_lossy().replace('\\', "/");
        s.strip_prefix("//?/").unwrap_or(&s).to_string()
    };
    let rp = strip_verbatim(repo_path);
    let ep = strip_verbatim(event_path);
    let rp_clean = rp.trim_end_matches('/');
    let rel = if cfg!(target_os = "windows") {
        if ep.len() > rp_clean.len()
            && ep[..rp_clean.len()].eq_ignore_ascii_case(rp_clean)
            && ep.as_bytes().get(rp_clean.len()) == Some(&b'/')
        {
            &ep[rp_clean.len() + 1..]
        } else {
            return None;
        }
    } else if let Some(rest) = ep.strip_prefix(rp_clean).and_then(|r| r.strip_prefix('/')) {
        rest
    } else {
        return None;
    };
    if rel.is_empty() {
        None
    } else {
        Some(rel.to_string())
    }
}

fn is_ignored_watch_path(rel: &str) -> bool {
    let low = rel.to_ascii_lowercase();
    low.starts_with("target/")
        || low.contains("/target/")
        || low.starts_with("node_modules/")
        || low.contains("/node_modules/")
        || low.starts_with(".angular/")
        || low.contains("/.angular/")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchUpdate {
    /// Working-tree paths changed — refresh ONLY these paths via `gix` incremental status!
    IncrementalPaths(Vec<String>),
    /// `.git/index` changed — refresh Changes & status bar.
    StructuralChange,
    /// `.git/HEAD`, refs, packed-refs, or active op markers changed — refresh branches/tags/stashes/history/status.
    RefsChange,
    /// Another OxideGit tab/window wrote a refresh ping for the same repo.
    CrossTabPing,
}

pub type RepoWatcher = RecommendedWatcher;

/// Starts a debounced recursive file watcher for `repo_path`.
/// Drops itself cleanly when returned `RecommendedWatcher` is dropped.
pub fn start_repo_watcher(
    repo_path: PathBuf,
    debounce_ms: u64,
    on_update: impl Fn(WatchUpdate) + Send + 'static,
) -> Result<RecommendedWatcher, String> {
    let (fs_tx, fs_rx): (_, Receiver<notify::Result<Event>>) = channel();
    let mut watcher = notify::recommended_watcher(fs_tx).map_err(|e| e.to_string())?;
    watcher
        .watch(&repo_path, RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;

    thread::spawn(move || {
        let debounce = Duration::from_millis(debounce_ms);
        let max_wait = Duration::from_millis(1000.max(debounce_ms * 4));
        let mut pending: HashSet<String> = HashSet::new();
        let mut structural = false;
        let mut refs_changed = false;
        let mut cross_tab = false;
        let mut first_event: Option<Instant> = None;
        let mut last_event: Option<Instant> = None;

        loop {
            let wait = if last_event.is_some() {
                Duration::from_millis(30)
            } else {
                Duration::from_millis(300)
            };
            match fs_rx.recv_timeout(wait) {
                Ok(Ok(ev)) => {
                    for p in ev.paths {
                        let Some(s) = normalize_watch_rel_path(&repo_path, &p) else {
                            continue;
                        };
                        let low = s.to_ascii_lowercase();
                        if low.starts_with(".git/") || low == ".git" {
                            // Ignore transient lock files, react to HEAD/index/refs/op markers.
                            if low.ends_with(".lock") || low.contains(".git/objects/") {
                                continue;
                            }
                            if low == ".git/oxide_refresh.ping" {
                                cross_tab = true;
                                first_event.get_or_insert_with(Instant::now);
                                last_event = Some(Instant::now());
                                continue;
                            }
                            if low == ".git/head"
                                || low.starts_with(".git/refs/")
                                || low == ".git/packed-refs"
                                || low == ".git/merge_head"
                                || low.starts_with(".git/rebase-merge")
                                || low.starts_with(".git/rebase-apply")
                                || low == ".git/cherry_pick_head"
                                || low == ".git/revert_head"
                                || low == ".git/config"
                            {
                                refs_changed = true;
                                first_event.get_or_insert_with(Instant::now);
                                last_event = Some(Instant::now());
                            } else if low == ".git/index" {
                                structural = true;
                                first_event.get_or_insert_with(Instant::now);
                                last_event = Some(Instant::now());
                            }
                            continue;
                        }
                        if is_ignored_watch_path(&s) {
                            continue;
                        }
                        if !structural {
                            if pending.len() >= MAX_PENDING_PATHS {
                                pending.clear();
                                structural = true;
                            } else {
                                pending.insert(s);
                            }
                        }
                        first_event.get_or_insert_with(Instant::now);
                        last_event = Some(Instant::now());
                    }
                }
                // Buffer overflow or watcher errors must trigger a full rescan rather than silently dropping edits.
                Ok(Err(_)) => {
                    pending.clear();
                    structural = true;
                    first_event.get_or_insert_with(Instant::now);
                    last_event = Some(Instant::now());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }

            if let Some(t) = last_event {
                let starved = first_event.is_some_and(|f| f.elapsed() >= max_wait);
                if t.elapsed() >= debounce || starved {
                    first_event = None;
                    last_event = None;
                    if cross_tab {
                        cross_tab = false;
                        on_update(WatchUpdate::CrossTabPing);
                    }
                    if refs_changed {
                        refs_changed = false;
                        structural = false;
                        pending.clear();
                        on_update(WatchUpdate::RefsChange);
                    } else if structural {
                        structural = false;
                        pending.clear();
                        on_update(WatchUpdate::StructuralChange);
                    } else if !pending.is_empty() {
                        let paths: Vec<String> = pending.drain().collect();
                        on_update(WatchUpdate::IncrementalPaths(paths));
                    }
                }
            }
        }
    });

    Ok(watcher)
}
