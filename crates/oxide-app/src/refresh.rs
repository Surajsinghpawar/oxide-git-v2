//! Central invalidation-based auto-refresh system (Phase 12 #12).
//!
//! Every Git or GitHub write action declares a [`WriteAction`] variant, and
//! [`invalidation_for`] exhaustively maps it to the exact [`RefreshScope`] flags
//! that must reload silently in the background. Because the match is exhaustive,
//! adding a new action without declaring what it invalidates fails to compile.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Bitflag set describing which slices of UI/repo state must reload in the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RefreshScope(u32);

impl RefreshScope {
    pub const NONE: Self = Self(0);
    pub const CHANGES: Self = Self(1 << 0);
    pub const BRANCHES: Self = Self(1 << 1);
    pub const TAGS: Self = Self(1 << 2);
    pub const STASHES: Self = Self(1 << 3);
    pub const HISTORY: Self = Self(1 << 4);
    pub const STATUS_BAR: Self = Self(1 << 5);
    pub const PRS: Self = Self(1 << 6);
    pub const PR_DETAIL: Self = Self(1 << 7);
    pub const CHECKS: Self = Self(1 << 8);
    pub const WORKTREES: Self = Self(1 << 9);
    pub const ACCOUNTS: Self = Self(1 << 10);
    pub const REMOTES: Self = Self(1 << 11);

    pub const LOCAL_SNAPSHOT: Self = Self(
        Self::CHANGES.0 | Self::BRANCHES.0 | Self::STASHES.0 | Self::REMOTES.0 | Self::STATUS_BAR.0,
    );
    pub const ALL_LOCAL: Self = Self(
        Self::CHANGES.0
            | Self::BRANCHES.0
            | Self::TAGS.0
            | Self::STASHES.0
            | Self::HISTORY.0
            | Self::STATUS_BAR.0
            | Self::WORKTREES.0
            | Self::REMOTES.0,
    );
    pub const ALL_GITHUB: Self = Self(Self::PRS.0 | Self::PR_DETAIL.0 | Self::CHECKS.0);

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// True if another open tab/window on the same repository should be notified.
    #[inline]
    pub const fn should_broadcast_cross_tab(self) -> bool {
        self.intersects(Self::ALL_LOCAL)
    }
}

/// Every Git or GitHub write action in OxideGit (matches the Phase 12 #12 audit table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteAction {
    // Working tree & staging
    StageFile,
    UnstageFile,
    StageAll,
    UnstageAll,
    StageBulk,
    UnstageBulk,
    StageHunk,
    UnstageHunk,
    StageLine,
    IntentToAdd,
    DiscardFile,
    DiscardHunk,
    RestoreDiscardBackup,
    RestoreFileFromCommit,
    RestoreFileFromStash,
    CleanUntracked,
    UpdateGitignore,
    RemoveIndexLock,

    // Conflicts & active operations
    ResolveConflictSave,
    ResolveConflictMode,
    ContinueOp,
    AbortOp,

    // Commits & history
    Commit,
    RedoCommit,
    RemoveFilesFromCommit,
    CreateFixup,
    SquashCommits,
    InteractiveRebase,
    CherryPickCommit,
    RevertCommit,
    ResetBranch,
    UndoCherryPickBatch,

    // Branches
    CheckoutBranch,
    CheckoutCommit,
    CreateBranch,
    CreateBranchAt,
    DeleteBranch,
    DeleteBranchesBulk,
    RenameBranch,
    MergeBranch,
    RebaseBranch,

    // Tags
    CreateTag,
    CreateTagAtHead,
    DeleteTag,
    PushTag,
    PushAllTags,

    // Stashes
    StashPush,
    StashSingleFile,
    StashBulk,
    StashApplyOrPop,
    StashDrop,
    StashClear,
    StashRename,
    StashBranch,

    // Worktrees, remotes, submodules, LFS, settings
    AddWorktree,
    RemoveWorktree,
    SetRemote,
    RemoveRemote,
    UpdateSubmodules,
    LfsPull,
    SaveRepoIdentity,
    OptimizeSpeed,
    ExportArtifact,

    // Sync
    Fetch,
    Pull,
    Push,
    PublishBranch,

    // GitHub / Pull requests / Accounts / Actions
    CreatePr,
    EditPr,
    SetPrState,
    SetPrDraft,
    MergePr,
    EnablePrAutoMerge,
    UpdatePrBranch,
    CheckoutPr,
    AfterMergeCleanup,
    PostPrComment,
    PostPrInlineComment,
    ReplyPrComment,
    EditPrComment,
    DeletePrComment,
    ResolvePrThread,
    AddPrLabels,
    SubmitPrReview,
    RerunFailedActions,
    VerifyAccount,
    SaveAccount,
    RemoveAccount,
    AddSshKey,
}

/// Exhaustive mapping from every [`WriteAction`] to its invalidated [`RefreshScope`].
pub const fn invalidation_for(action: WriteAction) -> RefreshScope {
    use RefreshScope as R;
    match action {
        // Working tree & staging
        WriteAction::StageFile
        | WriteAction::UnstageFile
        | WriteAction::StageAll
        | WriteAction::UnstageAll
        | WriteAction::StageBulk
        | WriteAction::UnstageBulk
        | WriteAction::StageHunk
        | WriteAction::UnstageHunk
        | WriteAction::StageLine
        | WriteAction::IntentToAdd
        | WriteAction::DiscardFile
        | WriteAction::DiscardHunk
        | WriteAction::RestoreDiscardBackup
        | WriteAction::RestoreFileFromCommit
        | WriteAction::RestoreFileFromStash
        | WriteAction::CleanUntracked
        | WriteAction::UpdateGitignore
        | WriteAction::RemoveIndexLock => R::CHANGES.union(R::STATUS_BAR),

        // Conflicts & active operations
        WriteAction::ResolveConflictSave | WriteAction::ResolveConflictMode => {
            R::CHANGES.union(R::STATUS_BAR)
        }
        WriteAction::ContinueOp | WriteAction::AbortOp => R::CHANGES
            .union(R::BRANCHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),

        // Commits & history
        WriteAction::Commit
        | WriteAction::RedoCommit
        | WriteAction::RemoveFilesFromCommit
        | WriteAction::CreateFixup
        | WriteAction::SquashCommits
        | WriteAction::InteractiveRebase
        | WriteAction::CherryPickCommit
        | WriteAction::RevertCommit
        | WriteAction::ResetBranch => R::CHANGES
            .union(R::BRANCHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),
        WriteAction::UndoCherryPickBatch => R::BRANCHES.union(R::HISTORY).union(R::STATUS_BAR),

        // Branches
        WriteAction::CheckoutBranch
        | WriteAction::CheckoutCommit
        | WriteAction::CreateBranch
        | WriteAction::CreateBranchAt
        | WriteAction::DeleteBranch
        | WriteAction::DeleteBranchesBulk
        | WriteAction::RenameBranch
        | WriteAction::MergeBranch
        | WriteAction::RebaseBranch => R::CHANGES
            .union(R::BRANCHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),

        // Tags
        WriteAction::CreateTag | WriteAction::CreateTagAtHead | WriteAction::DeleteTag => {
            R::TAGS.union(R::HISTORY).union(R::BRANCHES)
        }
        WriteAction::PushTag | WriteAction::PushAllTags => R::TAGS.union(R::STATUS_BAR),

        // Stashes
        WriteAction::StashPush
        | WriteAction::StashSingleFile
        | WriteAction::StashBulk
        | WriteAction::StashApplyOrPop => R::CHANGES.union(R::STASHES).union(R::STATUS_BAR),
        WriteAction::StashDrop | WriteAction::StashClear | WriteAction::StashRename => R::STASHES,
        WriteAction::StashBranch => R::CHANGES
            .union(R::BRANCHES)
            .union(R::STASHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),

        // Worktrees, remotes, submodules, LFS, settings
        WriteAction::AddWorktree | WriteAction::RemoveWorktree => R::WORKTREES.union(R::BRANCHES),
        WriteAction::SetRemote | WriteAction::RemoveRemote => R::REMOTES
            .union(R::BRANCHES)
            .union(R::STATUS_BAR)
            .union(R::PRS),
        WriteAction::UpdateSubmodules | WriteAction::LfsPull => R::CHANGES.union(R::STATUS_BAR),
        WriteAction::SaveRepoIdentity => R::STATUS_BAR.union(R::ACCOUNTS),
        WriteAction::OptimizeSpeed | WriteAction::ExportArtifact => R::NONE,

        // Sync
        WriteAction::Fetch => R::BRANCHES
            .union(R::TAGS)
            .union(R::HISTORY)
            .union(R::STATUS_BAR)
            .union(R::PRS),
        WriteAction::Pull => R::CHANGES
            .union(R::BRANCHES)
            .union(R::TAGS)
            .union(R::HISTORY)
            .union(R::STATUS_BAR)
            .union(R::PRS),
        WriteAction::Push | WriteAction::PublishBranch => R::BRANCHES
            .union(R::HISTORY)
            .union(R::STATUS_BAR)
            .union(R::PRS)
            .union(R::CHECKS),

        // GitHub / Pull requests / Accounts / Actions
        WriteAction::CreatePr
        | WriteAction::EditPr
        | WriteAction::SetPrState
        | WriteAction::SetPrDraft
        | WriteAction::EnablePrAutoMerge => R::PRS.union(R::PR_DETAIL),
        WriteAction::MergePr => R::PRS
            .union(R::PR_DETAIL)
            .union(R::CHECKS)
            .union(R::BRANCHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),
        WriteAction::UpdatePrBranch => R::PR_DETAIL.union(R::CHECKS).union(R::PRS),
        WriteAction::CheckoutPr => R::CHANGES
            .union(R::BRANCHES)
            .union(R::HISTORY)
            .union(R::STATUS_BAR),
        WriteAction::AfterMergeCleanup => R::BRANCHES
            .union(R::HISTORY)
            .union(R::STATUS_BAR)
            .union(R::PRS),
        WriteAction::PostPrComment
        | WriteAction::PostPrInlineComment
        | WriteAction::ReplyPrComment
        | WriteAction::EditPrComment
        | WriteAction::DeletePrComment
        | WriteAction::ResolvePrThread
        | WriteAction::AddPrLabels
        | WriteAction::SubmitPrReview => R::PR_DETAIL.union(R::PRS),
        WriteAction::RerunFailedActions => R::CHECKS.union(R::PR_DETAIL),
        WriteAction::VerifyAccount
        | WriteAction::SaveAccount
        | WriteAction::RemoveAccount
        | WriteAction::AddSshKey => R::ACCOUNTS,
    }
}

/// All `WriteAction` variants in audit order, used by tests to verify coverage.
#[cfg(test)]
pub const ALL_WRITE_ACTIONS: &[WriteAction] = &[
    WriteAction::StageFile,
    WriteAction::UnstageFile,
    WriteAction::StageAll,
    WriteAction::UnstageAll,
    WriteAction::StageBulk,
    WriteAction::UnstageBulk,
    WriteAction::StageHunk,
    WriteAction::UnstageHunk,
    WriteAction::StageLine,
    WriteAction::IntentToAdd,
    WriteAction::DiscardFile,
    WriteAction::DiscardHunk,
    WriteAction::RestoreDiscardBackup,
    WriteAction::RestoreFileFromCommit,
    WriteAction::RestoreFileFromStash,
    WriteAction::CleanUntracked,
    WriteAction::UpdateGitignore,
    WriteAction::RemoveIndexLock,
    WriteAction::ResolveConflictSave,
    WriteAction::ResolveConflictMode,
    WriteAction::ContinueOp,
    WriteAction::AbortOp,
    WriteAction::Commit,
    WriteAction::RedoCommit,
    WriteAction::RemoveFilesFromCommit,
    WriteAction::CreateFixup,
    WriteAction::SquashCommits,
    WriteAction::InteractiveRebase,
    WriteAction::CherryPickCommit,
    WriteAction::RevertCommit,
    WriteAction::ResetBranch,
    WriteAction::UndoCherryPickBatch,
    WriteAction::CheckoutBranch,
    WriteAction::CheckoutCommit,
    WriteAction::CreateBranch,
    WriteAction::CreateBranchAt,
    WriteAction::DeleteBranch,
    WriteAction::DeleteBranchesBulk,
    WriteAction::RenameBranch,
    WriteAction::MergeBranch,
    WriteAction::RebaseBranch,
    WriteAction::CreateTag,
    WriteAction::CreateTagAtHead,
    WriteAction::DeleteTag,
    WriteAction::PushTag,
    WriteAction::PushAllTags,
    WriteAction::StashPush,
    WriteAction::StashSingleFile,
    WriteAction::StashBulk,
    WriteAction::StashApplyOrPop,
    WriteAction::StashDrop,
    WriteAction::StashClear,
    WriteAction::StashRename,
    WriteAction::StashBranch,
    WriteAction::AddWorktree,
    WriteAction::RemoveWorktree,
    WriteAction::SetRemote,
    WriteAction::RemoveRemote,
    WriteAction::UpdateSubmodules,
    WriteAction::LfsPull,
    WriteAction::SaveRepoIdentity,
    WriteAction::OptimizeSpeed,
    WriteAction::ExportArtifact,
    WriteAction::Fetch,
    WriteAction::Pull,
    WriteAction::Push,
    WriteAction::PublishBranch,
    WriteAction::CreatePr,
    WriteAction::EditPr,
    WriteAction::SetPrState,
    WriteAction::SetPrDraft,
    WriteAction::MergePr,
    WriteAction::EnablePrAutoMerge,
    WriteAction::UpdatePrBranch,
    WriteAction::CheckoutPr,
    WriteAction::AfterMergeCleanup,
    WriteAction::PostPrComment,
    WriteAction::PostPrInlineComment,
    WriteAction::ReplyPrComment,
    WriteAction::EditPrComment,
    WriteAction::DeletePrComment,
    WriteAction::ResolvePrThread,
    WriteAction::AddPrLabels,
    WriteAction::SubmitPrReview,
    WriteAction::RerunFailedActions,
    WriteAction::VerifyAccount,
    WriteAction::SaveAccount,
    WriteAction::RemoveAccount,
    WriteAction::AddSshKey,
];

/// Rate-limit-aware GitHub background polling scheduler.
/// Pauses automatically when the window is unfocused/hidden and backs off on HTTP 403/429.
#[derive(Debug, Clone)]
pub struct RateLimitState {
    pub backoff_until: Option<Instant>,
    pub last_poll: Instant,
    pub base_interval: Duration,
    pub consecutive_limits: u32,
}

impl Default for RateLimitState {
    fn default() -> Self {
        Self {
            backoff_until: None,
            last_poll: Instant::now(),
            base_interval: Duration::from_secs(120),
            consecutive_limits: 0,
        }
    }
}

impl RateLimitState {
    pub fn is_rate_limit_error(err: &str) -> bool {
        let l = err.to_ascii_lowercase();
        l.contains("rate limit")
            || l.contains("http 403")
            || l.contains("http 429")
            || l.contains("403 forbidden")
            || l.contains("429 too many")
            || l.contains("secondary rate")
    }

    pub fn on_error(&mut self, err: &str, now: Instant) {
        if !Self::is_rate_limit_error(err) {
            return;
        }
        self.consecutive_limits = self.consecutive_limits.saturating_add(1);
        let secs = match self.consecutive_limits {
            1 => 60,
            2 => 180,
            3 => 360,
            _ => 900,
        };
        self.backoff_until = Some(now + Duration::from_secs(secs));
    }

    pub fn on_success(&mut self) {
        self.backoff_until = None;
        self.consecutive_limits = 0;
    }

    pub fn is_backed_off(&self, now: Instant) -> bool {
        self.backoff_until.is_some_and(|until| now < until)
    }

    pub fn should_poll(
        &self,
        now: Instant,
        window_focused: bool,
        has_github_remote: bool,
        busy: bool,
    ) -> bool {
        if !window_focused || !has_github_remote || busy {
            return false;
        }
        if self.is_backed_off(now) {
            return false;
        }
        now.saturating_duration_since(self.last_poll) >= self.base_interval
    }

    pub fn mark_polled(&mut self, now: Instant) {
        self.last_poll = now;
    }
}

/// Decides whether regaining window focus (or returning from long idle) should trigger a silent refresh.
pub fn should_refresh_on_focus(
    prev_focused: bool,
    now_focused: bool,
    last_refresh: Instant,
    now: Instant,
    idle_threshold: Duration,
) -> bool {
    if !now_focused {
        return false;
    }
    let gained_focus = !prev_focused && now_focused;
    let long_idle = now.saturating_duration_since(last_refresh) >= idle_threshold;
    gained_focus || long_idle
}

/// Generation-based guard ensuring stale async responses never overwrite newer state.
#[inline]
pub const fn is_fresh_generation(response_gen: u64, current_gen: u64) -> bool {
    response_gen == current_gen
}

/// Rollback snapshot for optimistic PR mutations.
#[derive(Debug, Clone)]
pub enum OptimisticPrRollback {
    /// Remove an optimistically inserted PR placeholder (identified by `temp_number`).
    RemoveInsertedPr { temp_number: u64 },
    /// Restore a PR's previous title and body.
    RestorePrMeta {
        pr_number: u64,
        title: String,
        body: Option<String>,
    },
    /// Restore a PR's previous state (`open`/`closed`) and list position if removed.
    RestorePrState {
        pr_number: u64,
        prev_state: String,
        removed_index: Option<usize>,
        removed_pr: Option<oxide_core::github::PullRequest>,
    },
    /// Restore a PR's previous draft flag.
    RestorePrDraft { pr_number: u64, prev_draft: bool },
    /// Restore a review thread resolved/unresolved toggle.
    RestoreThreadResolved { comment_id: u64, was_resolved: bool },
    /// Restore a deleted inline review comment if deletion fails.
    RestoreInlineComment {
        index: usize,
        comment: oxide_core::github::PrReviewComment,
    },
}

/// Applies an [`OptimisticPrRollback`] to in-memory PR collections when a write fails.
pub fn apply_optimistic_rollback(
    rollback: OptimisticPrRollback,
    prs: &mut Vec<oxide_core::github::PullRequest>,
    inline_comments: &mut Vec<oxide_core::github::PrReviewComment>,
    resolved_ids: &mut std::collections::HashSet<u64>,
) {
    match rollback {
        OptimisticPrRollback::RemoveInsertedPr { temp_number } => {
            prs.retain(|p| p.number != temp_number);
        }
        OptimisticPrRollback::RestorePrMeta {
            pr_number,
            title,
            body,
        } => {
            if let Some(p) = prs.iter_mut().find(|p| p.number == pr_number) {
                p.title = title;
                p.body = body;
            }
        }
        OptimisticPrRollback::RestorePrState {
            pr_number,
            prev_state,
            removed_index,
            removed_pr,
        } => {
            if let Some(p) = prs.iter_mut().find(|p| p.number == pr_number) {
                p.state = prev_state;
            } else if let Some(pr) = removed_pr {
                let ix = removed_index.unwrap_or(0).min(prs.len());
                prs.insert(ix, pr);
            }
        }
        OptimisticPrRollback::RestorePrDraft {
            pr_number,
            prev_draft,
        } => {
            if let Some(p) = prs.iter_mut().find(|p| p.number == pr_number) {
                p.draft = prev_draft;
            }
        }
        OptimisticPrRollback::RestoreThreadResolved {
            comment_id,
            was_resolved,
        } => {
            if was_resolved {
                resolved_ids.insert(comment_id);
            } else {
                resolved_ids.remove(&comment_id);
            }
        }
        OptimisticPrRollback::RestoreInlineComment { index, comment } => {
            let ix = index.min(inline_comments.len());
            inline_comments.insert(ix, comment);
        }
    }
}

/// Cross-tab / multi-window invalidation ping file inside `<git_dir>/oxide_refresh.ping`.
pub fn cross_tab_ping_path(repo: &Path) -> PathBuf {
    oxide_core::git_ops::resolve_git_dir(repo).join("oxide_refresh.ping")
}

/// Atomically writes `<sender_id>:<scope_bits>` via temp file + rename so concurrent readers
/// never see a truncated ping file (ARCH-03).
pub fn write_cross_tab_ping(repo: &Path, sender_id: u64, scope: RefreshScope) {
    if !scope.should_broadcast_cross_tab() {
        return;
    }
    let path = cross_tab_ping_path(repo);
    if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
        let tmp = parent.join(format!(
            "oxide_refresh.ping.{}.{}.tmp",
            std::process::id(),
            sender_id
        ));
        let payload = format!("{sender_id}:{}", scope.bits());
        if std::fs::write(&tmp, payload).is_ok() {
            if std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
}

/// Reads a cross-tab ping, returning `None` if it came from this same tab (`self_sender_id`) or is invalid.
pub fn read_cross_tab_ping(repo: &Path, self_sender_id: u64) -> Option<RefreshScope> {
    let raw = std::fs::read_to_string(cross_tab_ping_path(repo)).ok()?;
    let (sender_str, bits_str) = raw.trim().split_once(':')?;
    let sender = sender_str.parse::<u64>().ok()?;
    if sender == self_sender_id {
        return None;
    }
    let bits = bits_str.parse::<u32>().ok()?;
    let scope = RefreshScope::from_bits(bits);
    (!scope.is_empty()).then_some(scope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxide_core::github::{PrBranchRef, PrReviewComment, PrUser, PullRequest};
    use std::collections::HashSet;

    fn sample_pr(number: u64, title: &str, state: &str, draft: bool) -> PullRequest {
        PullRequest {
            number,
            title: title.to_string(),
            state: state.to_string(),
            draft,
            user: PrUser {
                login: "alice".to_string(),
            },
            head: PrBranchRef {
                branch_ref: "feat/test".to_string(),
                sha: "abc".to_string(),
            },
            base: PrBranchRef {
                branch_ref: "main".to_string(),
                sha: "def".to_string(),
            },
            html_url: "https://github.com/o/r/pull/1".to_string(),
            body: Some("old body".to_string()),
            ci_status: oxide_core::github::CheckStatus::Unknown,
        }
    }

    #[test]
    fn test_all_audit_table_invalidations() {
        // Every single row from the approved Step 1 audit table must declare accurate scopes.
        assert!(
            invalidation_for(WriteAction::StageFile)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR))
        );
        assert!(
            invalidation_for(WriteAction::UnstageFile)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STATUS_BAR))
        );
        assert!(invalidation_for(WriteAction::StageAll).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::UnstageAll).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::StageBulk).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::UnstageBulk).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::StageHunk).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::UnstageHunk).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::StageLine).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::IntentToAdd).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::DiscardFile).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::DiscardHunk).contains(RefreshScope::CHANGES));
        assert!(
            invalidation_for(WriteAction::RestoreDiscardBackup).contains(RefreshScope::CHANGES)
        );
        assert!(
            invalidation_for(WriteAction::RestoreFileFromCommit).contains(RefreshScope::CHANGES)
        );
        assert!(
            invalidation_for(WriteAction::RestoreFileFromStash).contains(RefreshScope::CHANGES)
        );
        assert!(invalidation_for(WriteAction::CleanUntracked).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::UpdateGitignore).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::RemoveIndexLock).contains(RefreshScope::CHANGES));

        assert!(invalidation_for(WriteAction::ResolveConflictSave).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::ResolveConflictMode).contains(RefreshScope::CHANGES));
        assert!(
            invalidation_for(WriteAction::ContinueOp).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );
        assert!(
            invalidation_for(WriteAction::AbortOp).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );

        assert!(
            invalidation_for(WriteAction::Commit).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
                    .union(RefreshScope::STATUS_BAR)
            )
        );
        assert!(invalidation_for(WriteAction::RedoCommit).contains(RefreshScope::HISTORY));
        assert!(invalidation_for(WriteAction::CreateFixup).contains(RefreshScope::HISTORY));
        assert!(invalidation_for(WriteAction::SquashCommits).contains(RefreshScope::HISTORY));
        assert!(
            invalidation_for(WriteAction::InteractiveRebase)
                .contains(RefreshScope::HISTORY.union(RefreshScope::BRANCHES))
        );
        assert!(invalidation_for(WriteAction::CherryPickCommit).contains(RefreshScope::HISTORY));
        assert!(invalidation_for(WriteAction::RevertCommit).contains(RefreshScope::HISTORY));
        assert!(
            invalidation_for(WriteAction::ResetBranch)
                .contains(RefreshScope::HISTORY.union(RefreshScope::CHANGES))
        );
        assert!(
            invalidation_for(WriteAction::UndoCherryPickBatch)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::HISTORY))
        );

        assert!(
            invalidation_for(WriteAction::CheckoutBranch).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );
        assert!(
            invalidation_for(WriteAction::CheckoutCommit).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );
        assert!(
            invalidation_for(WriteAction::CreateBranch)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::CreateBranchAt)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::DeleteBranch)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::DeleteBranchesBulk)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::HISTORY))
        );
        assert!(invalidation_for(WriteAction::RenameBranch).contains(RefreshScope::BRANCHES));
        assert!(
            invalidation_for(WriteAction::MergeBranch).contains(
                RefreshScope::BRANCHES
                    .union(RefreshScope::HISTORY)
                    .union(RefreshScope::CHANGES)
            )
        );
        assert!(
            invalidation_for(WriteAction::RebaseBranch).contains(
                RefreshScope::BRANCHES
                    .union(RefreshScope::HISTORY)
                    .union(RefreshScope::CHANGES)
            )
        );

        assert!(
            invalidation_for(WriteAction::CreateTag)
                .contains(RefreshScope::TAGS.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::CreateTagAtHead)
                .contains(RefreshScope::TAGS.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::DeleteTag)
                .contains(RefreshScope::TAGS.union(RefreshScope::HISTORY))
        );
        assert!(
            invalidation_for(WriteAction::PushTag)
                .contains(RefreshScope::TAGS.union(RefreshScope::STATUS_BAR))
        );
        assert!(
            invalidation_for(WriteAction::PushAllTags)
                .contains(RefreshScope::TAGS.union(RefreshScope::STATUS_BAR))
        );

        assert!(
            invalidation_for(WriteAction::StashPush)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STASHES))
        );
        assert!(
            invalidation_for(WriteAction::StashSingleFile)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STASHES))
        );
        assert!(
            invalidation_for(WriteAction::StashBulk)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STASHES))
        );
        assert!(
            invalidation_for(WriteAction::StashApplyOrPop)
                .contains(RefreshScope::CHANGES.union(RefreshScope::STASHES))
        );
        assert!(invalidation_for(WriteAction::StashDrop).contains(RefreshScope::STASHES));
        assert!(invalidation_for(WriteAction::StashClear).contains(RefreshScope::STASHES));
        assert!(invalidation_for(WriteAction::StashRename).contains(RefreshScope::STASHES));
        assert!(
            invalidation_for(WriteAction::StashBranch).contains(
                RefreshScope::STASHES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );

        assert!(
            invalidation_for(WriteAction::AddWorktree)
                .contains(RefreshScope::WORKTREES.union(RefreshScope::BRANCHES))
        );
        assert!(
            invalidation_for(WriteAction::RemoveWorktree)
                .contains(RefreshScope::WORKTREES.union(RefreshScope::BRANCHES))
        );
        assert!(
            invalidation_for(WriteAction::SetRemote)
                .contains(RefreshScope::REMOTES.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::RemoveRemote)
                .contains(RefreshScope::REMOTES.union(RefreshScope::PRS))
        );
        assert!(invalidation_for(WriteAction::UpdateSubmodules).contains(RefreshScope::CHANGES));
        assert!(invalidation_for(WriteAction::LfsPull).contains(RefreshScope::CHANGES));
        assert!(
            invalidation_for(WriteAction::SaveRepoIdentity)
                .contains(RefreshScope::STATUS_BAR.union(RefreshScope::ACCOUNTS))
        );
        assert_eq!(
            invalidation_for(WriteAction::OptimizeSpeed),
            RefreshScope::NONE
        );
        assert_eq!(
            invalidation_for(WriteAction::ExportArtifact),
            RefreshScope::NONE
        );

        assert!(
            invalidation_for(WriteAction::Fetch).contains(
                RefreshScope::BRANCHES
                    .union(RefreshScope::STATUS_BAR)
                    .union(RefreshScope::PRS)
            )
        );
        assert!(
            invalidation_for(WriteAction::Pull).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
                    .union(RefreshScope::PRS)
            )
        );
        assert!(
            invalidation_for(WriteAction::Push).contains(
                RefreshScope::BRANCHES
                    .union(RefreshScope::STATUS_BAR)
                    .union(RefreshScope::PRS)
                    .union(RefreshScope::CHECKS)
            )
        );
        assert!(
            invalidation_for(WriteAction::PublishBranch)
                .contains(RefreshScope::BRANCHES.union(RefreshScope::PRS))
        );

        // Previously stale/racy GitHub actions now explicitly invalidate PR/Detail/Checks/Accounts.
        assert!(
            invalidation_for(WriteAction::CreatePr)
                .contains(RefreshScope::PRS.union(RefreshScope::PR_DETAIL))
        );
        assert!(
            invalidation_for(WriteAction::EditPr)
                .contains(RefreshScope::PRS.union(RefreshScope::PR_DETAIL))
        );
        assert!(
            invalidation_for(WriteAction::SetPrState)
                .contains(RefreshScope::PRS.union(RefreshScope::PR_DETAIL))
        );
        assert!(
            invalidation_for(WriteAction::SetPrDraft)
                .contains(RefreshScope::PRS.union(RefreshScope::PR_DETAIL))
        );
        assert!(
            invalidation_for(WriteAction::MergePr).contains(
                RefreshScope::PRS
                    .union(RefreshScope::PR_DETAIL)
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );
        assert!(
            invalidation_for(WriteAction::EnablePrAutoMerge)
                .contains(RefreshScope::PRS.union(RefreshScope::PR_DETAIL))
        );
        assert!(
            invalidation_for(WriteAction::UpdatePrBranch).contains(
                RefreshScope::PR_DETAIL
                    .union(RefreshScope::CHECKS)
                    .union(RefreshScope::PRS)
            )
        );
        assert!(
            invalidation_for(WriteAction::CheckoutPr).contains(
                RefreshScope::CHANGES
                    .union(RefreshScope::BRANCHES)
                    .union(RefreshScope::HISTORY)
            )
        );
        assert!(
            invalidation_for(WriteAction::AfterMergeCleanup).contains(
                RefreshScope::BRANCHES
                    .union(RefreshScope::HISTORY)
                    .union(RefreshScope::PRS)
            )
        );
        assert!(
            invalidation_for(WriteAction::PostPrComment)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::PostPrInlineComment)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::ReplyPrComment)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::EditPrComment)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::DeletePrComment)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::ResolvePrThread)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::AddPrLabels)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::SubmitPrReview)
                .contains(RefreshScope::PR_DETAIL.union(RefreshScope::PRS))
        );
        assert!(
            invalidation_for(WriteAction::RerunFailedActions)
                .contains(RefreshScope::CHECKS.union(RefreshScope::PR_DETAIL))
        );
        assert!(invalidation_for(WriteAction::VerifyAccount).contains(RefreshScope::ACCOUNTS));
        assert!(invalidation_for(WriteAction::SaveAccount).contains(RefreshScope::ACCOUNTS));
        assert!(invalidation_for(WriteAction::RemoveAccount).contains(RefreshScope::ACCOUNTS));
        assert!(invalidation_for(WriteAction::AddSshKey).contains(RefreshScope::ACCOUNTS));

        // Every action except explicit no-UI-mutation items (OptimizeSpeed, ExportArtifact) invalidates >= 1 scope.
        for &act in ALL_WRITE_ACTIONS {
            let scope = invalidation_for(act);
            if !matches!(
                act,
                WriteAction::OptimizeSpeed | WriteAction::ExportArtifact
            ) {
                assert!(
                    !scope.is_empty(),
                    "Action {act:?} declared empty RefreshScope"
                );
            }
        }
    }

    #[test]
    fn test_rate_limit_backoff_and_focus_pause() {
        let t0 = Instant::now();
        let mut rl = RateLimitState {
            base_interval: Duration::from_secs(60),
            last_poll: t0,
            ..Default::default()
        };
        let t_due = t0 + Duration::from_secs(61);
        assert!(rl.should_poll(t_due, true, true, false));
        // Paused when window unfocused/hidden.
        assert!(!rl.should_poll(t_due, false, true, false));
        // Paused when no GitHub remote or busy.
        assert!(!rl.should_poll(t_due, true, false, false));
        assert!(!rl.should_poll(t_due, true, true, true));

        // HTTP 403 rate limit triggers backoff.
        rl.on_error("HTTP 403 Forbidden: API rate limit exceeded", t_due);
        assert!(rl.is_backed_off(t_due + Duration::from_secs(30)));
        assert!(!rl.should_poll(t_due + Duration::from_secs(30), true, true, false));
        assert!(!rl.is_backed_off(t_due + Duration::from_secs(65)));
        // Second limit escalates backoff to 180s.
        rl.on_error("HTTP 429 Too Many Requests", t_due);
        assert!(rl.is_backed_off(t_due + Duration::from_secs(120)));
        rl.on_success();
        assert!(!rl.is_backed_off(t_due));
    }

    #[test]
    fn test_focus_and_idle_refresh_gating() {
        let t0 = Instant::now();
        assert!(!should_refresh_on_focus(
            false,
            false,
            t0,
            t0 + Duration::from_secs(500),
            Duration::from_secs(120)
        ));
        assert!(should_refresh_on_focus(
            false,
            true,
            t0,
            t0 + Duration::from_secs(5),
            Duration::from_secs(120)
        ));
        assert!(!should_refresh_on_focus(
            true,
            true,
            t0,
            t0 + Duration::from_secs(5),
            Duration::from_secs(120)
        ));
        assert!(should_refresh_on_focus(
            true,
            true,
            t0,
            t0 + Duration::from_secs(121),
            Duration::from_secs(120)
        ));
    }

    #[test]
    fn test_stale_generation_ignored() {
        assert!(!is_fresh_generation(4, 5));
        assert!(is_fresh_generation(5, 5));
    }

    #[test]
    fn test_optimistic_pr_rollback_restores_state() {
        let mut prs = vec![sample_pr(10, "Original", "open", false)];
        let mut inline = vec![PrReviewComment {
            id: 99,
            path: "src/lib.rs".to_string(),
            line: 12,
            author: "bob".to_string(),
            body: "nit".to_string(),
        }];
        let mut resolved = HashSet::new();

        // 1. Insert placeholder -> rollback removes it.
        prs.insert(0, sample_pr(u64::MAX, "New PR", "open", false));
        apply_optimistic_rollback(
            OptimisticPrRollback::RemoveInsertedPr {
                temp_number: u64::MAX,
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].number, 10);

        // 2. Edit PR title/body -> rollback restores.
        prs[0].title = "Edited".to_string();
        prs[0].body = Some("edited body".to_string());
        apply_optimistic_rollback(
            OptimisticPrRollback::RestorePrMeta {
                pr_number: 10,
                title: "Original".to_string(),
                body: Some("old body".to_string()),
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert_eq!(prs[0].title, "Original");
        assert_eq!(prs[0].body.as_deref(), Some("old body"));

        // 3. Close & remove PR -> rollback reinserts.
        let removed = prs.remove(0);
        apply_optimistic_rollback(
            OptimisticPrRollback::RestorePrState {
                pr_number: 10,
                prev_state: "open".to_string(),
                removed_index: Some(0),
                removed_pr: Some(removed),
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].state, "open");

        // 4. Draft toggle -> rollback restores.
        prs[0].draft = true;
        apply_optimistic_rollback(
            OptimisticPrRollback::RestorePrDraft {
                pr_number: 10,
                prev_draft: false,
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert!(!prs[0].draft);

        // 5. Thread resolve -> rollback restores.
        resolved.insert(99);
        apply_optimistic_rollback(
            OptimisticPrRollback::RestoreThreadResolved {
                comment_id: 99,
                was_resolved: false,
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert!(!resolved.contains(&99));

        // 6. Delete inline comment -> rollback restores.
        let del = inline.remove(0);
        apply_optimistic_rollback(
            OptimisticPrRollback::RestoreInlineComment {
                index: 0,
                comment: del,
            },
            &mut prs,
            &mut inline,
            &mut resolved,
        );
        assert_eq!(inline.len(), 1);
        assert_eq!(inline[0].id, 99);
    }

    #[test]
    fn test_cross_tab_ping_roundtrip() {
        let dir = std::env::temp_dir().join(format!("oxide-refresh-ping-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join(".git"));
        let scope = RefreshScope::BRANCHES.union(RefreshScope::HISTORY);
        write_cross_tab_ping(&dir, 42, scope);
        // Sender ignores its own ping.
        assert_eq!(read_cross_tab_ping(&dir, 42), None);
        // Another tab receives exact scope bits.
        assert_eq!(read_cross_tab_ping(&dir, 99), Some(scope));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_no_undeclared_run_action_calls() {
        let src = include_str!("app.rs");
        let bad: Vec<(usize, &str)> = src
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                let t = line.trim();
                t.contains("self.run_action(") || t.contains("this.run_action(")
            })
            .collect();
        assert!(
            bad.is_empty(),
            "Found write action call sites using undeclared run_action() instead of run_write_action(WriteAction::..., ...): {bad:?}"
        );
    }
}
