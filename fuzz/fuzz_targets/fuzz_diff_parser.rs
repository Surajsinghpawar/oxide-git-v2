#![no_main]

use libfuzzer_sys::fuzz_target;
use oxide_core::git_ops::{parse_conflict_text, parse_status_porcelain_v2_z, parse_unified_diff};

fuzz_target!(|data: &[u8]| {
    // 1. NUL-delimited porcelain v2 status parser (accepts arbitrary bytes).
    let _ = parse_status_porcelain_v2_z(data);

    // 2. Unified diff & conflict parsers (UTF-8 lossy to match CLI output path).
    let s = String::from_utf8_lossy(data);
    let _ = parse_unified_diff("fuzz.rs", &s, "fuzz", 0.0);
    let _ = parse_conflict_text("fuzz.rs", &s);
});
