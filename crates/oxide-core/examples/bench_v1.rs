use oxide_core::git_ops;
use oxide_core::highlight::{Lang, tokenize_line};
use oxide_core::mem::process_memory_mb;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::time::Instant;

fn main() {
    let strict_check = std::env::args().any(|a| a == "--check");
    let base_buf = std::env::var_os("OXIDE_BENCH_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(
                r"C:\Users\suraj\.gemini\antigravity\scratch\oxide-git-bench\bench-data",
            )
        });
    let repo_100k = base_buf.join("repo-100k");
    let repo_200k = base_buf.join("repo-log-200k");
    let mut failures: Vec<&'static str> = Vec::new();

    println!("=== OxideGit v1.0 Release Benchmark Check ===");
    println!("Initial RAM: {:.1} MB\n", process_memory_mb());

    // 1. Changes: 100k-file repo full status & incremental refresh
    if repo_100k.is_dir() {
        let t0 = Instant::now();
        let st = git_ops::fetch_status_full(&repo_100k).expect("status 100k");
        let ms_100k = t0.elapsed().as_secs_f64() * 1000.0;
        if ms_100k > 300.0 {
            failures.push("Changes 100k full status <= 300 ms");
        }
        println!(
            "[Changes 100k] full status: {:.1} ms  (budget <= 300 ms) | {} staged / {} unstaged | RAM={:.1} MB | {}",
            ms_100k,
            st.staged.len(),
            st.unstaged.len(),
            process_memory_mb(),
            if ms_100k <= 300.0 {
                "PASS"
            } else {
                "OVER BUDGET"
            }
        );

        if let Some(first_path) = st.unstaged.first().map(|f| f.path.clone()) {
            let t1 = Instant::now();
            let _ = git_ops::fetch_status_incremental_gix(&repo_100k, &[first_path.clone()]);
            let ms_inc_cold = t1.elapsed().as_secs_f64() * 1000.0;
            let t2 = Instant::now();
            let _ = git_ops::fetch_status_incremental_gix(&repo_100k, &[first_path]);
            let ms_inc_warm = t2.elapsed().as_secs_f64() * 1000.0;
            if ms_inc_warm > 70.0 {
                failures.push("Changes 100k incremental warm <= 70 ms");
            }
            println!(
                "[Changes 100k] incremental (1 path): cold={:.1} ms / warm={:.2} ms  (budget <= 70 ms) | {}",
                ms_inc_cold,
                ms_inc_warm,
                if ms_inc_warm <= 70.0 {
                    "PASS"
                } else {
                    "OVER BUDGET"
                }
            );
        }
    } else {
        println!(
            "[Changes 100k] SKIP (fixture not found at {}; set OXIDE_BENCH_DATA_DIR to enable)",
            repo_100k.display()
        );
    }

    // 2. Diff: 50,000-line unified diff parse + syntax highlight sample
    let mut raw_diff = String::with_capacity(2_500_000);
    raw_diff.push_str("--- a/big.rs\n+++ b/big.rs\n@@ -1,50000 +1,50000 @@\n");
    for i in 0..50_000 {
        match i % 10 {
            0 => raw_diff.push_str(&format!("-let old_{i} = \"value_{i}\";\n")),
            1 => raw_diff.push_str(&format!("+let new_{i} = \"updated_{i}\";\n")),
            _ => raw_diff.push_str(&format!(" fn helper_{i}() {{ return {i}; }}\n")),
        }
    }
    let t_diff = Instant::now();
    let parsed = git_ops::parse_unified_diff("big.rs", &raw_diff, "bench", 0.0);
    let ms_diff = t_diff.elapsed().as_secs_f64() * 1000.0;
    let t_hl = Instant::now();
    for line in parsed.lines.iter().take(200) {
        let _ = tokenize_line(&line.text, Lang::Rust);
    }
    let ms_hl = t_hl.elapsed().as_secs_f64() * 1000.0;
    if ms_diff > 60.0 {
        failures.push("Diff 50k parse <= 60 ms");
    }
    println!(
        "[Diff 50k] parse: {:.1} ms (budget <= 60 ms) | {} lines | 200-line highlight: {:.2} ms | {}",
        ms_diff,
        parsed.lines.len(),
        ms_hl,
        if ms_diff <= 60.0 {
            "PASS"
        } else {
            "OVER BUDGET"
        }
    );

    // 3. History: 200k-commit repo streamed via gix
    if repo_200k.is_dir() {
        let (tx, rx) = channel();
        let cancel = AtomicBool::new(false);
        let repo_h = repo_200k.clone();
        let t_log = Instant::now();
        let handle = std::thread::spawn(move || {
            git_ops::stream_log_gix(&repo_h, 500, 200_000, &tx, &cancel)
        });
        let mut first_page_ms = 0.0;
        let mut total_rows = 0usize;
        while let Ok(page) = rx.recv() {
            if first_page_ms == 0.0 {
                first_page_ms = t_log.elapsed().as_secs_f64() * 1000.0;
            }
            total_rows += page.len();
        }
        let total_log_ms = t_log.elapsed().as_secs_f64() * 1000.0;
        let _ = handle.join().unwrap();
        let ram_after_200k = process_memory_mb();
        if first_page_ms > 150.0 {
            failures.push("History 200k first page <= 150 ms");
        }
        if total_log_ms > 2000.0 {
            failures.push("History 200k full stream <= 2000 ms");
        }
        if ram_after_200k > 250.0 {
            failures.push("History 200k RAM <= 250 MB");
        }
        println!(
            "[History 200k] first page (500): {:.1} ms (budget <= 150 ms) | full stream ({total_rows}): {:.1} ms (budget <= 2000 ms) | RAM={:.1} MB (budget <= 250 MB) | {}",
            first_page_ms,
            total_log_ms,
            ram_after_200k,
            if first_page_ms <= 150.0 && total_log_ms <= 2000.0 && ram_after_200k <= 250.0 {
                "PASS"
            } else {
                "OVER BUDGET"
            }
        );

        // 4. Cherry-pick / Compare: 50k divergence in real 200k repo
        let tmp_branch = "bench-cp-tgt-50k";
        let _ = Command::new("git")
            .arg("-C")
            .arg(&repo_200k)
            .args(["branch", "-f", tmp_branch, "HEAD~50000"])
            .output();

        let t_cp_fast = Instant::now();
        let cp_fast = git_ops::load_cherry_pick_compare_fast(&repo_200k, "main", tmp_branch, 400)
            .expect("cherry-pick first page 50k");
        let ms_cp_fast = t_cp_fast.elapsed().as_secs_f64() * 1000.0;
        println!(
            "[Cherry-pick 50k (window 400)] first page (gix): {:.1} ms (budget <= 200 ms) | src={} tgt={} | {}",
            ms_cp_fast,
            cp_fast.source_commits.len(),
            cp_fast.target_commits.len(),
            if ms_cp_fast <= 200.0 {
                "PASS"
            } else {
                "OVER BUDGET"
            }
        );

        let t_cp = Instant::now();
        let cp = git_ops::load_cherry_pick_compare(&repo_200k, "main", tmp_branch, 400)
            .expect("cherry-pick compare 50k");
        let ms_cp_400 = t_cp.elapsed().as_secs_f64() * 1000.0;
        let ram_cp = process_memory_mb();
        println!(
            "[Cherry-pick 50k (window 400)] full + counts + patch-id: {:.1} ms | +{}/-{} | src={} tgt={} | RAM={:.1} MB (budget <= 320 MB) | {}",
            ms_cp_400,
            cp.ahead,
            cp.behind,
            cp.source_commits.len(),
            cp.target_commits.len(),
            ram_cp,
            if ram_cp <= 320.0 {
                "PASS"
            } else {
                "OVER BUDGET"
            }
        );

        let t_cp2 = Instant::now();
        let cp2 = git_ops::load_cherry_pick_compare(&repo_200k, "main", tmp_branch, 2_000)
            .expect("cherry-pick compare 50k (2000)");
        let ms_cp_2k = t_cp2.elapsed().as_secs_f64() * 1000.0;
        println!(
            "[Cherry-pick 50k (window 2000)] compare + patch-id: {:.1} ms | src={} tgt={} | RAM={:.1} MB",
            ms_cp_2k,
            cp2.source_commits.len(),
            cp2.target_commits.len(),
            process_memory_mb()
        );

        if ms_cp_fast > 200.0 {
            failures.push("Cherry-pick 50k first page <= 200 ms");
        }
        if ram_cp > 320.0 {
            failures.push("Cherry-pick 50k RAM <= 320 MB");
        }

        // Clean up temporary benchmark branch
        let _ = Command::new("git")
            .arg("-C")
            .arg(&repo_200k)
            .args(["branch", "-D", tmp_branch])
            .output();
    } else {
        println!(
            "[History 200k / Cherry-pick 50k] SKIP (fixture not found at {}; set OXIDE_BENCH_DATA_DIR to enable)",
            repo_200k.display()
        );
    }

    if failures.is_empty() {
        println!("\n=== Benchmark Complete: ALL BUDGETS PASS ===");
    } else {
        println!(
            "\n=== Benchmark Complete: {} OVER BUDGET ===",
            failures.len()
        );
        for f in &failures {
            println!("  - {f}");
        }
        if strict_check {
            std::process::exit(1);
        }
    }
}
