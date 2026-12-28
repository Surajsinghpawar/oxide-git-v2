//! Centralized motion tokens, easing curves, Windows reduced-motion detection,
//! and interruptible animation tracks.
//!
//! Performance contract:
//! - Only cheap properties are animated (opacity + small pixel offsets).
//! - Virtualized rows, scrolling, typing, and selection are NEVER animated.
//! - Zero timers or redraws run when `MotionState::any_active` is false.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

// ============================================================================
// Motion Tokens (single source of truth)
// ============================================================================

pub const DURATION_INSTANT_MS: u64 = 0;
pub const DURATION_FAST_MS: u64 = 100;
pub const DURATION_NORMAL_MS: u64 = 160;
pub const DURATION_SLOW_MS: u64 = 250;
pub const DURATION_COMMIT_CHECK_MS: u64 = 1100;

pub const SLIDE_SMALL_PX: f32 = 6.0;
pub const SLIDE_MODAL_PX: f32 = 8.0;
pub const SLIDE_TOAST_PX: f32 = 14.0;
pub const SLIDE_STAGE_PX: f32 = 10.0;

// ============================================================================
// Easing Curves
// ============================================================================

/// Cubic ease-out — crisp start, gentle landing (used for appearing elements).
pub fn ease_out(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    let inv = 1.0 - x;
    1.0 - inv * inv * inv
}

/// Cubic ease-in — soft start, swift exit (used for leaving elements).
pub fn ease_in(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x
}

#[allow(dead_code)]
/// Smooth ease-in-out curve for progress indicators.
pub fn ease_in_out(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        let p = -2.0 * x + 2.0;
        1.0 - (p * p * p) / 2.0
    }
}

// ============================================================================
// System Reduced-Motion Detection
// ============================================================================

#[cfg(target_os = "windows")]
fn query_windows_reduced_motion() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut i32,
            f_win_ini: u32,
        ) -> i32;
    }
    let mut anim_enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut anim_enabled as *mut i32,
            0,
        )
    };
    ok != 0 && anim_enabled == 0
}

#[cfg(not(target_os = "windows"))]
fn query_windows_reduced_motion() -> bool {
    false
}

/// Cached query of the OS "Reduce motion" / "Animation effects" preference.
pub fn windows_prefers_reduced_motion() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(query_windows_reduced_motion)
}

/// Effective reduced-motion flag combining app setting and OS setting.
pub fn effective_reduced_motion(app_setting: bool) -> bool {
    app_setting || windows_prefers_reduced_motion()
}

// ============================================================================
// Interruptible Motion Track
// ============================================================================

#[derive(Debug, Clone)]
pub struct MotionTrack {
    from: f32,
    to: f32,
    start: Option<Instant>,
    duration_ms: u64,
    entering: bool,
}

impl MotionTrack {
    pub const fn settled(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: None,
            duration_ms: DURATION_INSTANT_MS,
            entering: true,
        }
    }

    /// Starts (or smoothly interrupts) a transition toward `target`.
    pub fn trigger(
        &mut self,
        from_override: Option<f32>,
        target: f32,
        duration_ms: u64,
        entering: bool,
        reduced: bool,
    ) {
        let now = Instant::now();
        if reduced || duration_ms == DURATION_INSTANT_MS {
            self.from = target;
            self.to = target;
            self.start = None;
            self.duration_ms = DURATION_INSTANT_MS;
            self.entering = entering;
            return;
        }
        let cur = from_override.unwrap_or_else(|| self.sample(now, false));
        self.from = cur;
        self.to = target;
        self.start = Some(now);
        self.duration_ms = duration_ms;
        self.entering = entering;
    }

    /// Samples the current value in `[0.0, 1.0]` (or interpolated between `from`..`to`).
    pub fn sample(&self, now: Instant, reduced: bool) -> f32 {
        if reduced || self.duration_ms == 0 {
            return self.to;
        }
        let Some(t0) = self.start else {
            return self.to;
        };
        let elapsed_ms = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
        let raw = (elapsed_ms / self.duration_ms as f32).clamp(0.0, 1.0);
        let eased = if self.entering {
            ease_out(raw)
        } else {
            ease_in(raw)
        };
        self.from + (self.to - self.from) * eased
    }

    pub fn is_active(&self, now: Instant, reduced: bool) -> bool {
        if reduced || self.duration_ms == 0 {
            return false;
        }
        let Some(t0) = self.start else {
            return false;
        };
        now.saturating_duration_since(t0) < Duration::from_millis(self.duration_ms)
    }
}

// ============================================================================
// App-Wide Motion State (zero idle cost)
// ============================================================================

#[derive(Debug, Clone)]
pub struct MotionState {
    pub popover: MotionTrack,
    pub modal: MotionTrack,
    pub toast: MotionTrack,
    pub tab: MotionTrack,
    pub group: MotionTrack,
    pub stage_flash: Option<(String, bool, Instant)>,
    pub refresh_flash_at: Option<Instant>,
    pub commit_success_at: Option<Instant>,
    pub busy_started_at: Option<Instant>,
    pub tick_running: bool,
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            popover: MotionTrack::settled(1.0),
            modal: MotionTrack::settled(1.0),
            toast: MotionTrack::settled(1.0),
            tab: MotionTrack::settled(1.0),
            group: MotionTrack::settled(1.0),
            stage_flash: None,
            refresh_flash_at: None,
            commit_success_at: None,
            busy_started_at: None,
            tick_running: false,
        }
    }
}

impl MotionState {
    pub fn on_popover_open(&mut self, reduced: bool) {
        self.popover
            .trigger(Some(0.0), 1.0, DURATION_FAST_MS, true, reduced);
    }

    pub fn on_modal_open(&mut self, reduced: bool) {
        self.modal
            .trigger(Some(0.0), 1.0, DURATION_NORMAL_MS, true, reduced);
    }

    pub fn on_toast_show(&mut self, reduced: bool) {
        self.toast
            .trigger(Some(0.0), 1.0, DURATION_NORMAL_MS, true, reduced);
    }

    pub fn on_tab_switch(&mut self, reduced: bool) {
        self.tab
            .trigger(Some(0.0), 1.0, DURATION_FAST_MS, true, reduced);
    }

    #[allow(dead_code)]
    pub fn on_group_toggle(&mut self, reduced: bool) {
        self.group
            .trigger(Some(0.0), 1.0, DURATION_FAST_MS, true, reduced);
    }

    /// Triggers a brief fade/slide transition when a file moves between Unstaged ↔ Staged.
    pub fn on_file_stage_move(&mut self, path: String, to_staged: bool, reduced: bool) {
        if reduced {
            self.stage_flash = None;
        } else {
            self.stage_flash = Some((path, to_staged, Instant::now()));
        }
    }

    pub fn on_refresh_changed(&mut self, reduced: bool) {
        if !reduced {
            self.refresh_flash_at = Some(Instant::now());
        }
    }

    pub fn on_commit_success(&mut self) {
        self.commit_success_at = Some(Instant::now());
    }

    pub fn sync_busy(&mut self, busy: bool) {
        if busy {
            if self.busy_started_at.is_none() {
                self.busy_started_at = Some(Instant::now());
            }
        } else {
            self.busy_started_at = None;
        }
    }

    /// Returns `0.0..1.0` sliding indicator position while a network/git op is active.
    pub fn busy_bar_progress(&self, now: Instant, reduced: bool) -> f32 {
        if reduced {
            return 0.5;
        }
        let Some(t0) = self.busy_started_at else {
            return 0.0;
        };
        let secs = now.saturating_duration_since(t0).as_secs_f32();
        let cycle = (secs * 1.15) % 1.0;
        ease_in_out(cycle)
    }

    /// Returns two staggered `(start_frac, width_frac)` spans in `[-0.35..1.35]` for a smooth
    /// Material/Linear-style indeterminate progress bar that glides off-edge instead of teleporting.
    pub fn busy_bar_pulses(&self, now: Instant, reduced: bool) -> ((f32, f32), (f32, f32)) {
        if reduced {
            return ((0.0, 1.0), (0.0, 0.0));
        }
        let Some(t0) = self.busy_started_at else {
            return ((0.0, 0.0), (0.0, 0.0));
        };
        let secs = now.saturating_duration_since(t0).as_secs_f32();
        // Primary pulse: 1.45s smooth glide across full width with slight stretch in the middle.
        let p1 = (secs / 1.45) % 1.0;
        let e1 = ease_in_out(p1);
        let w1 = 0.20 + 0.14 * (std::f32::consts::PI * p1).sin().max(0.0);
        let s1 = -w1 + (1.0 + w1) * e1;
        // Secondary trailing pulse: offset by half a cycle for continuous motion.
        let p2 = (secs / 1.45 + 0.52) % 1.0;
        let e2 = ease_in_out(p2);
        let w2 = 0.10 + 0.08 * (std::f32::consts::PI * p2).sin().max(0.0);
        let s2 = -w2 + (1.0 + w2) * e2;
        ((s1, w1), (s2, w2))
    }

    /// Opacity `[0..1]` for the brief post-commit success checkmark badge.
    pub fn commit_check_opacity(&self, now: Instant, reduced: bool) -> Option<f32> {
        let t0 = self.commit_success_at?;
        let elapsed = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
        if elapsed >= DURATION_COMMIT_CHECK_MS as f32 {
            return None;
        }
        if reduced {
            return Some(1.0);
        }
        if elapsed < DURATION_NORMAL_MS as f32 {
            Some(ease_out(elapsed / DURATION_NORMAL_MS as f32))
        } else if elapsed > (DURATION_COMMIT_CHECK_MS - DURATION_SLOW_MS) as f32 {
            let tail = (elapsed - (DURATION_COMMIT_CHECK_MS - DURATION_SLOW_MS) as f32)
                / DURATION_SLOW_MS as f32;
            Some(1.0 - ease_in(tail))
        } else {
            Some(1.0)
        }
    }

    /// Returns `(opacity_boost, y_offset_px)` for the `refresh_flash_at` highlight.
    pub fn refresh_flash_alpha(&self, now: Instant, reduced: bool) -> f32 {
        if reduced {
            return 0.0;
        }
        let Some(t0) = self.refresh_flash_at else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(t0).as_secs_f32() * 1000.0;
        if elapsed >= DURATION_SLOW_MS as f32 {
            return 0.0;
        }
        1.0 - ease_out(elapsed / DURATION_SLOW_MS as f32)
    }

    /// Returns `(progress_0_to_1, to_staged)` while a stage/unstage move animation is active.
    pub fn stage_move_progress(&self, now: Instant, reduced: bool) -> Option<(String, bool, f32)> {
        if reduced {
            return None;
        }
        let (path, to_staged, t0) = self.stage_flash.as_ref()?;
        let elapsed = now.saturating_duration_since(*t0).as_secs_f32() * 1000.0;
        if elapsed >= DURATION_SLOW_MS as f32 {
            return None;
        }
        Some((
            path.clone(),
            *to_staged,
            ease_out(elapsed / DURATION_SLOW_MS as f32),
        ))
    }

    /// True ONLY when at least one animation or busy spinner is active.
    /// Guarantees zero background redraws and near-0 idle CPU.
    pub fn any_active(&self, now: Instant, busy: bool, reduced: bool) -> bool {
        if self.commit_check_opacity(now, reduced).is_some() {
            return true;
        }
        if reduced {
            return false;
        }
        busy || self.popover.is_active(now, false)
            || self.modal.is_active(now, false)
            || self.toast.is_active(now, false)
            || self.tab.is_active(now, false)
            || self.group.is_active(now, false)
            || self.stage_move_progress(now, false).is_some()
            || self.refresh_flash_alpha(now, false) > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_tokens_match_spec() {
        assert_eq!(DURATION_INSTANT_MS, 0);
        assert_eq!(DURATION_FAST_MS, 100);
        assert_eq!(DURATION_NORMAL_MS, 160);
        assert_eq!(DURATION_SLOW_MS, 250);
    }

    #[test]
    fn easing_curves_are_monotonic_with_correct_shape() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(
            ease_out(0.5) > 0.7,
            "ease_out should accelerate fast and settle softly"
        );

        assert_eq!(ease_in(0.0), 0.0);
        assert_eq!(ease_in(1.0), 1.0);
        assert!(
            ease_in(0.5) < 0.3,
            "ease_in should start softly and accelerate out"
        );
    }

    #[test]
    fn reduced_motion_is_instant_and_idle() {
        let mut tr = MotionTrack::settled(0.0);
        tr.trigger(Some(0.0), 1.0, DURATION_NORMAL_MS, true, true);
        let now = Instant::now();
        assert_eq!(tr.sample(now, true), 1.0);
        assert!(!tr.is_active(now, true));

        let st = MotionState::default();
        assert!(!st.any_active(now, false, true));
        assert!(!st.any_active(now, false, false));
    }

    #[test]
    fn track_is_interruptible_mid_flight() {
        let mut tr = MotionTrack::settled(0.0);
        tr.trigger(Some(0.0), 1.0, DURATION_SLOW_MS, true, false);
        let mid = tr.sample(Instant::now(), false);
        tr.trigger(None, 0.0, DURATION_FAST_MS, false, false);
        assert!(tr.from >= mid);
        assert_eq!(tr.to, 0.0);
    }

    #[test]
    fn stage_move_and_busy_report_active() {
        let mut st = MotionState::default();
        st.on_file_stage_move("README.md".to_string(), true, false);
        assert!(st.any_active(Instant::now(), false, false));
        st.stage_flash = None;
        assert!(!st.any_active(Instant::now(), false, false));
        st.sync_busy(true);
        assert!(st.any_active(Instant::now(), true, false));
        st.sync_busy(false);
        assert!(!st.any_active(Instant::now(), false, false));
    }
}
