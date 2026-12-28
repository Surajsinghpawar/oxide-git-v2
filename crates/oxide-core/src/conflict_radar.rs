//! Predictive Conflict Radar (pure Rust, read-only, zero AI required).
//!
//! Compares local uncommitted diff hunks against open Pull Request file patches
//! to warn developers *before* they commit or push when another open PR touches
//! overlapping lines in the same file.

use crate::models::{DiffLine, DiffLineKind};
use std::collections::BTreeMap;

/// Normalized changed-line range extracted from an open PR's unified diff patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrPatchRange {
    pub pr_number: u64,
    pub pr_title: String,
    pub pr_author: String,
    pub head_ref: String,
    pub base_ref: String,
    pub path: String,
    pub old_start: u32,
    pub old_end: u32,
    pub new_start: u32,
    pub new_end: u32,
}

/// Detected overlap between the currently edited local file and an open PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRadarHit {
    pub pr_number: u64,
    pub pr_title: String,
    pub pr_author: String,
    pub head_ref: String,
    pub base_ref: String,
    pub path: String,
    pub local_start: u32,
    pub local_end: u32,
    pub pr_start: u32,
    pub pr_end: u32,
}

/// Normalizes a repo-relative path for cross-platform matching (`\` -> `/`, ASCII lowercase on Windows).
pub fn normalize_radar_path(path: &str) -> String {
    let s = path.trim().replace('\\', "/");
    let stripped = s.strip_prefix("./").unwrap_or(&s);
    if cfg!(target_os = "windows") {
        stripped.to_ascii_lowercase()
    } else {
        stripped.to_string()
    }
}

/// Formats an inclusive 1-based line range cleanly (e.g. `"line 42"` or `"lines 84–118"`).
pub fn format_line_range(start: u32, end: u32) -> String {
    if start == end || end == 0 {
        format!("line {}", start.max(1))
    } else {
        format!("lines {start}–{end}")
    }
}

/// Parses unified diff hunk headers (`@@ -a[,b] +c[,d] @@`) into inclusive
/// `(old_start, old_end, new_start, new_end)` tuples.
pub fn parse_hunk_ranges(patch: &str) -> Vec<(u32, u32, u32, u32)> {
    let mut out = Vec::new();
    for line in patch.lines() {
        let Some(rest) = line.strip_prefix("@@ -") else {
            continue;
        };
        let Some((header, _)) = rest.split_once(" @@") else {
            continue;
        };
        let Some((old_part, new_part_raw)) = header.split_once(" +") else {
            continue;
        };
        let (old_start, old_end) = parse_side_range(old_part);
        let (new_start, new_end) = parse_side_range(new_part_raw);
        if old_start > 0 || new_start > 0 {
            out.push((old_start, old_end, new_start, new_end));
        }
    }
    out
}

fn parse_side_range(spec: &str) -> (u32, u32) {
    let (s_str, c_str) = match spec.split_once(',') {
        Some((s, c)) => (s, Some(c)),
        None => (spec, None),
    };
    let start: u32 = s_str.trim().parse().unwrap_or(0);
    let count: u32 = c_str
        .and_then(|c| c.trim().parse().ok())
        .unwrap_or(if start > 0 { 1 } else { 0 });
    if start == 0 {
        return (0, 0);
    }
    let end = if count == 0 {
        start
    } else {
        start.saturating_add(count - 1)
    };
    (start, end)
}

/// Extracts inclusive changed line ranges `(old_start, old_end)` from local `DiffLine` rows.
/// Uses old-file coordinates so local edits and open PR patches targeting the same base commit align accurately.
pub fn local_changed_ranges(lines: &[DiffLine]) -> Vec<(u32, u32)> {
    let mut changed: Vec<u32> = lines
        .iter()
        .filter(|l| matches!(l.kind, DiffLineKind::Add | DiffLineKind::Delete))
        .map(|l| {
            if l.old_line > 0 {
                l.old_line
            } else {
                l.new_line
            }
        })
        .filter(|&n| n > 0)
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }
    changed.sort_unstable();
    changed.dedup();

    let mut ranges = Vec::new();
    let mut rs = changed[0];
    let mut re = changed[0];
    for n in changed.into_iter().skip(1) {
        if n <= re.saturating_add(3) {
            re = n;
        } else {
            ranges.push((rs, re));
            rs = n;
            re = n;
        }
    }
    ranges.push((rs, re));
    ranges
}

#[inline]
fn ranges_overlap(a_start: u32, a_end: u32, b_start: u32, b_end: u32) -> bool {
    a_start > 0 && b_start > 0 && a_start <= b_end && b_start <= a_end
}

/// Returns per-PR overlapping conflicts for `local_path` sorted by `pr_number` ascending.
pub fn detect_overlapping_conflicts(
    local_path: &str,
    local_diff_lines: &[DiffLine],
    pr_ranges: &[PrPatchRange],
) -> Vec<ConflictRadarHit> {
    let norm_local = normalize_radar_path(local_path);
    let local_ranges = local_changed_ranges(local_diff_lines);
    if local_ranges.is_empty() {
        return Vec::new();
    }

    let mut by_pr: BTreeMap<u64, ConflictRadarHit> = BTreeMap::new();
    for pr in pr_ranges {
        if normalize_radar_path(&pr.path) != norm_local {
            continue;
        }
        let (pr_s, pr_e) = if pr.old_start > 0 {
            (pr.old_start, pr.old_end)
        } else {
            (pr.new_start, pr.new_end)
        };
        for &(ls, le) in &local_ranges {
            if ranges_overlap(ls, le, pr_s, pr_e) {
                by_pr
                    .entry(pr.pr_number)
                    .and_modify(|h| {
                        h.local_start = h.local_start.min(ls);
                        h.local_end = h.local_end.max(le);
                        h.pr_start = h.pr_start.min(pr_s);
                        h.pr_end = h.pr_end.max(pr_e);
                    })
                    .or_insert_with(|| ConflictRadarHit {
                        pr_number: pr.pr_number,
                        pr_title: pr.pr_title.clone(),
                        pr_author: pr.pr_author.clone(),
                        head_ref: pr.head_ref.clone(),
                        base_ref: pr.base_ref.clone(),
                        path: local_path.to_string(),
                        local_start: ls,
                        local_end: le,
                        pr_start: pr_s,
                        pr_end: pr_e,
                    });
            }
        }
    }
    by_pr.into_values().collect()
}

/// Checks whether a given 1-based line number falls inside any overlapping hit (for gutter highlighting).
pub fn line_in_overlap(line_no: u32, hits: &[ConflictRadarHit]) -> bool {
    line_no > 0
        && hits
            .iter()
            .any(|h| line_no >= h.local_start && line_no <= h.local_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_line(kind: DiffLineKind, old_line: u32, new_line: u32) -> DiffLine {
        DiffLine {
            kind,
            old_line,
            new_line,
            text: String::new(),
        }
    }

    fn mk_pr(pr_number: u64, author: &str, path: &str, old_s: u32, old_e: u32) -> PrPatchRange {
        PrPatchRange {
            pr_number,
            pr_title: format!("PR {pr_number}"),
            pr_author: author.to_string(),
            head_ref: format!("feat/pr-{pr_number}"),
            base_ref: "main".to_string(),
            path: path.to_string(),
            old_start: old_s,
            old_end: old_e,
            new_start: old_s,
            new_end: old_e,
        }
    }

    #[test]
    fn parses_unified_hunk_ranges_including_zero_count_and_single_line() {
        let patch = "@@ -10,5 +12,7 @@ fn a()\n-x\n@@ -42 +44,0 @@\n@@ -84,35 +90,40 @@ fn b()\n";
        let ranges = parse_hunk_ranges(patch);
        assert_eq!(
            ranges,
            vec![(10, 14, 12, 18), (42, 42, 44, 44), (84, 118, 90, 129)]
        );
    }

    #[test]
    fn detects_overlapping_hunks_and_merges_per_pr() {
        let local = vec![
            mk_line(DiffLineKind::Delete, 85, 0),
            mk_line(DiffLineKind::Add, 0, 86),
            mk_line(DiffLineKind::Add, 0, 100),
            mk_line(DiffLineKind::Delete, 115, 0),
        ];
        let prs = vec![
            mk_pr(142, "Sarah Chen", "src/diff_view.rs", 84, 92),
            mk_pr(142, "Sarah Chen", "src/diff_view.rs", 110, 118),
            mk_pr(138, "Alex Kim", "src/git_ops.rs", 80, 120),
            mk_pr(150, "Maya", "src/diff_view.rs", 200, 220),
        ];
        let hits = detect_overlapping_conflicts("src\\diff_view.rs", &local, &prs);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].pr_number, 142);
        assert_eq!(hits[0].pr_author, "Sarah Chen");
        assert_eq!(hits[0].pr_start, 84);
        assert_eq!(hits[0].pr_end, 118);
        assert!(line_in_overlap(86, &hits));
        assert!(!line_in_overlap(40, &hits));
    }

    #[test]
    fn non_overlapping_or_empty_local_diff_returns_empty() {
        let local = vec![mk_line(DiffLineKind::Context, 90, 90)];
        let prs = vec![mk_pr(142, "Sarah Chen", "src/diff_view.rs", 84, 118)];
        assert!(detect_overlapping_conflicts("src/diff_view.rs", &local, &prs).is_empty());

        let local_far = vec![mk_line(DiffLineKind::Delete, 5, 0)];
        assert!(detect_overlapping_conflicts("src/diff_view.rs", &local_far, &prs).is_empty());
    }

    #[test]
    fn formats_single_and_multi_line_ranges() {
        assert_eq!(format_line_range(42, 42), "line 42");
        assert_eq!(format_line_range(84, 118), "lines 84–118");
    }
}
