use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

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
        let mut pending: HashSet<String> = HashSet::new();
        let mut structural = false;
        let mut refs_changed = false;
        let mut cross_tab = false;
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
                        let Ok(rel) = p.strip_prefix(&repo_path) else {
                            continue;
                        };
                        let s = rel.to_string_lossy().replace('\\', "/");
                        if s.is_empty() {
                            continue;
                        }
                        if s.starts_with(".git/") || s == ".git" {
                            // Ignore transient lock files, react to HEAD/index/refs/op markers.
                            if s.ends_with(".lock") || s.contains(".git/objects/") {
                                continue;
                            }
                            if s == ".git/oxide_refresh.ping" {
                                cross_tab = true;
                                last_event = Some(Instant::now());
                                continue;
                            }
                            if s == ".git/HEAD"
                                || s.starts_with(".git/refs/")
                                || s == ".git/packed-refs"
                                || s == ".git/MERGE_HEAD"
                                || s == ".git/CHERRY_PICK_HEAD"
                                || s == ".git/REVERT_HEAD"
                                || s.starts_with(".git/rebase-merge")
                                || s.starts_with(".git/rebase-apply")
                                || s == ".git/config"
                            {
                                refs_changed = true;
                                last_event = Some(Instant::now());
                            } else if s == ".git/index" {
                                structural = true;
                                last_event = Some(Instant::now());
                            }
                            continue;
                        }
                        if s.starts_with("target/") || s.starts_with("node_modules/") || s.starts_with(".angular/") {
                            continue;
                        }
                        pending.insert(s);
                        last_event = Some(Instant::now());
                    }
                }
                Ok(Err(_)) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }

            if let Some(t) = last_event {
                if t.elapsed() >= debounce {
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
