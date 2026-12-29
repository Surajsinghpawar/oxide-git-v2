use oxide_core::git_ops;
use oxide_core::models::{DiffLine, DiffLineKind, FileDiff};
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "oxide-suite-{tag}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn git(repo: &PathBuf, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn odd_unicode_names_and_encodings_and_eol() {
    let repo = temp_dir("unicode");
    git_ops::init_repo_with_options(&repo, Some("Rust"), true).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    let nested = repo.join("sub folder").join("café notes (1).txt");
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::write(&nested, "hello\r\nworld\r\n").unwrap();
    assert_eq!(
        git_ops::detect_line_endings(&repo, "sub folder/café notes (1).txt"),
        Some("CRLF")
    );
    assert_eq!(
        git_ops::detect_text_encoding(&repo, "sub folder/café notes (1).txt"),
        None
    );

    let latin1 = repo.join("legacy.txt");
    std::fs::write(&latin1, [0x63, 0x61, 0x66, 0xe9, 0x0a]).unwrap();
    assert_eq!(
        git_ops::detect_text_encoding(&repo, "legacy.txt"),
        Some("Non-UTF-8")
    );
    assert_eq!(
        git_ops::detect_line_endings(&repo, "legacy.txt"),
        Some("LF")
    );

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn real_merge_conflict_parse_and_draft_recovery() {
    let repo = temp_dir("conflict");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join("file.txt"), "base\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base"]);

    git(&repo, &["checkout", "-b", "feature"]);
    std::fs::write(repo.join("file.txt"), "theirs\n").unwrap();
    git(&repo, &["commit", "-am", "theirs"]);

    git(&repo, &["checkout", "main"]);
    std::fs::write(repo.join("file.txt"), "ours\n").unwrap();
    git(&repo, &["commit", "-am", "ours"]);

    let _ = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["merge", "feature"])
        .output();

    let cf = git_ops::parse_conflict_file(&repo, "file.txt").expect("conflict parsed");
    assert_eq!(cf.blocks.len(), 1);
    assert!(cf.blocks[0].ours.contains("ours"));
    assert!(cf.blocks[0].theirs.contains("theirs"));

    git_ops::save_conflict_draft(&repo, "file.txt", "both\n");
    assert_eq!(
        git_ops::load_conflict_draft(&repo, "file.txt").as_deref(),
        Some("both\n")
    );
    git_ops::clear_conflict_draft(&repo, "file.txt");
    assert!(git_ops::load_conflict_draft(&repo, "file.txt").is_none());

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn single_line_patch_applies_cleanly_in_git() {
    let repo = temp_dir("sgl");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join("a.txt"), "1\n2\n3\n4\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init"]);

    std::fs::write(repo.join("a.txt"), "1\n2\nADDED_A\n3\nADDED_B\n4\n").unwrap();
    let diff = FileDiff {
        path: "a.txt".to_string(),
        lines: vec![
            DiffLine {
                kind: DiffLineKind::Hunk,
                old_line: 1,
                new_line: 1,
                text: "@@ -1,4 +1,6 @@".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Context,
                old_line: 1,
                new_line: 1,
                text: "1".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Context,
                old_line: 2,
                new_line: 2,
                text: "2".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: 3,
                text: "ADDED_A".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Context,
                old_line: 3,
                new_line: 4,
                text: "3".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: 5,
                text: "ADDED_B".to_string(),
            },
            DiffLine {
                kind: DiffLineKind::Context,
                old_line: 4,
                new_line: 6,
                text: "4".to_string(),
            },
        ],
        additions: 2,
        deletions: 0,
        is_binary: false,
        backend: "test",
        elapsed_ms: 0.0,
    };
    let patch = git_ops::build_single_line_patch(&diff, 3).expect("patch");
    git_ops::stage_hunk_patch(&repo, &patch, false).expect("apply patch");

    let staged = git(&repo, &["diff", "--cached"]);
    assert!(staged.contains("+ADDED_A"));
    assert!(!staged.contains("+ADDED_B"));

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn bare_repo_warning_and_cleanup_branches() {
    let bare = temp_dir("bare");
    git(&bare, &["init", "--bare"]);
    let warns = git_ops::detect_repo_warnings(&bare);
    assert!(
        warns
            .iter()
            .any(|w| w.to_ascii_lowercase().contains("bare"))
    );
    let _ = std::fs::remove_dir_all(&bare);

    let repo = temp_dir("cleanup");
    git_ops::init_repo_with_options(&repo, None, true).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init"]);
    git(&repo, &["branch", "feat/done"]);
    let prot = vec!["main".to_string(), "master".to_string()];
    let items = git_ops::list_cleanup_branches(&repo, &prot).expect("list");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "feat/done");
    let (del, errs) = git_ops::delete_branches_safe(&repo, &["feat/done".to_string()]);
    assert_eq!(del, vec!["feat/done"]);
    assert!(errs.is_empty());
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn interactive_rebase_fixup_drop_and_reorder() {
    let repo = temp_dir("rebase");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join("a.txt"), "base\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base"]);

    std::fs::write(repo.join("a.txt"), "base\none\n").unwrap();
    git(&repo, &["commit", "-am", "first"]);

    std::fs::write(repo.join("b.txt"), "temp\n").unwrap();
    git(&repo, &["add", "b.txt"]);
    git(&repo, &["commit", "-m", "drop me"]);

    std::fs::write(repo.join("a.txt"), "base\none\ntwo\n").unwrap();
    git(&repo, &["commit", "-am", "second"]);

    let (base, mut entries) = git_ops::list_rebase_commits(&repo, 3).expect("list rebase");
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].subject, "first");
    assert_eq!(entries[1].subject, "drop me");
    assert_eq!(entries[2].subject, "second");

    // Drop "drop me" and fixup "second" into "first"
    entries[1].action = git_ops::RebaseAction::Drop;
    entries[2].action = git_ops::RebaseAction::Fixup;
    git_ops::run_interactive_rebase(&repo, &base, &entries).expect("run rebase");

    let log = git(&repo, &["log", "--format=%s"]);
    let subjects: Vec<&str> = log.lines().collect();
    assert_eq!(subjects, vec!["first", "base"]);
    assert!(!repo.join("b.txt").exists());
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "base\none\ntwo\n"
    );

    // Verify fixup! commit creation
    std::fs::write(repo.join("a.txt"), "base\none\ntwo\nthree\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    let head_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();
    git_ops::create_fixup_commit(&repo, &head_sha).expect("fixup commit");
    assert!(git(&repo, &["log", "-1", "--format=%s"]).starts_with("fixup! first"));

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn side_by_side_cherry_pick_patch_id_and_temp_worktree() {
    let repo = temp_dir("cherrypick");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join("base.txt"), "base\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base"]);

    // Target branch "release" starts at base
    git(&repo, &["branch", "release"]);

    // Source branch "main" gets two commits
    std::fs::write(repo.join("f1.txt"), "feature 1\n").unwrap();
    git(&repo, &["add", "f1.txt"]);
    git(&repo, &["commit", "-m", "feat: one"]);
    let sha1 = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    std::fs::write(repo.join("f2.txt"), "feature 2\n").unwrap();
    git(&repo, &["add", "f2.txt"]);
    git(&repo, &["commit", "-m", "feat: two"]);
    let sha2 = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    // Leave uncommitted dirty file on "main" — MUST stay untouched!
    std::fs::write(repo.join("dirty.txt"), "keep me\n").unwrap();

    // Cherry-pick feat: one onto "release" via temporary worktree
    let (applied, _orig) =
        git_ops::cherry_pick_to_target(&repo, "release", &[sha1.clone()], true, true)
            .expect("cherry-pick to release");
    assert_eq!(applied.len(), 1);
    assert!(repo.join("dirty.txt").exists());
    assert_eq!(
        git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(),
        "main"
    );

    // Now compare main -> release: feat: one MUST be marked already_applied by patch-id, feat: two MUST NOT!
    let cmp = git_ops::load_cherry_pick_compare(&repo, "main", "release", 100).expect("compare");
    let c1 = cmp.source_commits.iter().find(|c| c.hash == sha1).unwrap();
    let c2 = cmp.source_commits.iter().find(|c| c.hash == sha2).unwrap();
    assert!(
        c1.already_applied,
        "expected sha1 to be detected as already applied via patch-id"
    );
    assert!(
        !c2.already_applied,
        "expected sha2 to still be missing in release"
    );

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn clean_preview_restore_file_pickaxe_and_editor_args() {
    let repo = temp_dir("p8-safety");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join(".gitignore"), "*.log\n").unwrap();
    std::fs::write(repo.join("notes.txt"), "alpha_token_v1\n").unwrap();
    git(&repo, &["add", "."]);
    git_ops::commit_with_options(&repo, "initial", "", false, true).unwrap();
    let v1_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    std::fs::write(repo.join("notes.txt"), "beta_token_v2\n").unwrap();
    git(&repo, &["add", "notes.txt"]);
    git_ops::commit_with_options(&repo, "update notes", "", false, true).unwrap();

    // Pickaxe finds commit introducing/removing alpha_token_v1
    let hits = git_ops::search_history_pickaxe(&repo, "alpha_token_v1", 50).unwrap();
    assert!(hits.contains(&v1_sha));

    // Restore single file from v1
    git_ops::restore_file_from_commit(&repo, &v1_sha, "notes.txt").unwrap();
    assert_eq!(
        std::fs::read_to_string(repo.join("notes.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "alpha_token_v1\n"
    );

    // Clean preview (untracked vs ignored)
    std::fs::write(repo.join("scratch.tmp"), "temp\n").unwrap();
    std::fs::write(repo.join("debug.log"), "log\n").unwrap();
    let preview_only = git_ops::preview_clean_files(&repo, false).unwrap();
    assert!(preview_only.iter().any(|p| p == "scratch.tmp"));
    assert!(!preview_only.iter().any(|p| p == "debug.log"));
    let preview_all = git_ops::preview_clean_files(&repo, true).unwrap();
    assert!(preview_all.iter().any(|p| p == "debug.log"));

    git_ops::clean_untracked_files(&repo, false).unwrap();
    assert!(!repo.join("scratch.tmp").exists());
    assert!(repo.join("debug.log").exists());

    // Editor at line args
    assert_eq!(
        git_ops::editor_at_line_args("code", "C:/a/b.rs", 42),
        vec!["--goto", "C:/a/b.rs:42"]
    );
    assert_eq!(
        git_ops::editor_at_line_args("nvim", "src/main.rs", 7),
        vec!["+7", "src/main.rs"]
    );

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn insights_bisect_and_export_patch_zip() {
    let repo = temp_dir("p8-p2");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(repo.join("app.txt"), "v1\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "v1 good"]);
    let good_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    std::fs::write(repo.join("app.txt"), "v2 bug\n").unwrap();
    git(&repo, &["commit", "-am", "v2 bad"]);
    let bad_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    std::fs::write(repo.join("app.txt"), "v3 still bad\n").unwrap();
    git(&repo, &["commit", "-am", "v3 bad"]);

    // Insights
    let ins = git_ops::fetch_repo_insights(&repo).expect("insights");
    assert_eq!(ins.total_commits, 3);
    assert_eq!(
        ins.contributors.first().map(|c| c.name.as_str()),
        Some("Suite Bot")
    );

    // Export patch & zip
    let out_dir = temp_dir("p8-export");
    let patch_path = git_ops::export_commit_patch(&repo, &bad_sha, &out_dir).expect("patch");
    assert!(patch_path.exists());
    let zip_path = git_ops::export_commit_zip(&repo, &bad_sha, &out_dir).expect("zip");
    assert!(zip_path.exists());
    assert!(std::fs::metadata(&zip_path).unwrap().len() > 0);

    // Bisect start -> mark -> reset
    let _ = git_ops::bisect_start(&repo, "HEAD", &good_sha).expect("bisect start");
    let st = git_ops::fetch_bisect_status(&repo);
    assert!(st.active);
    let _ = git_ops::bisect_mark(&repo, "bad").expect("bisect bad");
    let _ = git_ops::bisect_reset(&repo).expect("bisect reset");
    assert!(!git_ops::fetch_bisect_status(&repo).active);

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn code_search_and_commit_signing_config() {
    let repo = temp_dir("p10-search-sign");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    std::fs::write(
        repo.join("lib.rs"),
        "pub fn oxide_needle_99() -> u32 {\n    99\n}\n",
    )
    .unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "add needle"]);

    let hits = git_ops::search_repo_code(&repo, "oxide_needle_99", 50).expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "lib.rs");
    assert_eq!(hits[0].line, 1);

    let miss = git_ops::search_repo_code(&repo, "definitely_absent_xyz", 50).expect("empty search");
    assert!(miss.is_empty());

    git_ops::set_commit_signing(&repo, true, "ssh", "C:/keys/id_ed25519.pub")
        .expect("enable signing");
    let st = git_ops::fetch_ssh_signing_status(Some(&repo));
    assert!(st.signing_enabled);
    assert_eq!(st.signing_format, "ssh");
    assert_eq!(st.signing_key, "C:/keys/id_ed25519.pub");

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn git_config_aliases_and_annotated_tags() {
    let repo = temp_dir("p11-cfg-tag");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("f.txt"), "hello\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init"]);

    git_ops::set_git_alias(&repo, "st", "status -sb").expect("set alias");
    let aliases = git_ops::list_git_aliases(&repo);
    assert!(aliases.iter().any(|(k, v)| k == "st" && v == "status -sb"));
    let local = git_ops::list_local_git_config(&repo);
    assert!(local.iter().any(|(k, _)| k == "alias.st"));
    git_ops::remove_git_alias(&repo, "st").expect("remove alias");
    assert!(
        !git_ops::list_git_aliases(&repo)
            .iter()
            .any(|(k, _)| k == "st")
    );

    git_ops::create_annotated_tag(&repo, "v1.0.0", "HEAD", "First RC release")
        .expect("annotated tag");
    let tags = git_ops::fetch_tags(&repo).expect("fetch tags");
    let t = tags.iter().find(|t| t.name == "v1.0.0").expect("tag found");
    assert!(t.is_annotated);
    assert!(t.message.contains("First RC release"));

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn intent_to_add_shows_untracked_file_in_diff() {
    let repo = temp_dir("p12-add-n");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("base.txt"), "base\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init"]);

    std::fs::write(repo.join("new_file.rs"), "pub fn tracked_intent() {}\n").unwrap();
    git_ops::stage_intent_to_add(&repo, "new_file.rs").expect("add -N");
    let diff = git(&repo, &["diff", "--", "new_file.rs"]);
    assert!(diff.contains("+pub fn tracked_intent() {}"));

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn blame_ignore_revs_and_apply_patch_file() {
    let repo = temp_dir("p13-blame-patch");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Author One", "one@oxide.local").unwrap();
    std::fs::write(repo.join("code.rs"), "fn main() { let x=1; }\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "initial code"]);

    // Second commit reformats the line
    git_ops::set_local_identity(&repo, "Fmt Bot", "fmt@oxide.local").unwrap();
    std::fs::write(repo.join("code.rs"), "fn main() {\n    let x = 1;\n}\n").unwrap();
    git(&repo, &["commit", "-am", "style: rustfmt"]);
    let fmt_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    // Without ignore-revs, blame reports Fmt Bot
    let b1 = git_ops::fetch_blame(&repo, "code.rs").expect("blame 1");
    assert!(b1.iter().any(|l| l.author == "Fmt Bot"));

    // With .git-blame-ignore-revs, blame skips the formatting commit
    std::fs::write(repo.join(".git-blame-ignore-revs"), format!("{fmt_sha}\n")).unwrap();
    let b2 = git_ops::fetch_blame(&repo, "code.rs").expect("blame 2");
    assert!(b2.iter().all(|l| l.author == "Author One"));

    // Export a patch and apply onto a clean clone
    let patch_dir = temp_dir("p13-patch");
    std::fs::write(repo.join("extra.txt"), "patched\n").unwrap();
    git(&repo, &["add", "extra.txt"]);
    git(&repo, &["commit", "-m", "add extra"]);
    let extra_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();
    let patch_file = git_ops::export_commit_patch(&repo, &extra_sha, &patch_dir).expect("export");
    git(&repo, &["reset", "--hard", "HEAD~1"]);
    assert!(!repo.join("extra.txt").exists());
    git_ops::apply_patch_file(&repo, &patch_file).expect("apply patch");
    assert!(repo.join("extra.txt").exists());

    let _ = std::fs::remove_dir_all(&patch_dir);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn bulk_stage_unstage_and_discard_single_command() {
    let repo = temp_dir("bulk-multi");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    let mut paths = Vec::new();
    for i in 0..50 {
        let name = format!("file_{i:03}.txt");
        std::fs::write(repo.join(&name), format!("line {i}\n")).unwrap();
        paths.push(name);
    }
    git_ops::stage_files_bulk(&repo, &paths).expect("bulk stage");
    git(&repo, &["commit", "-m", "initial 50"]);

    // Modify first 20 and add 5 untracked
    let mut mod_paths = Vec::new();
    for i in 0..20 {
        let name = format!("file_{i:03}.txt");
        std::fs::write(repo.join(&name), format!("edited {i}\n")).unwrap();
        mod_paths.push(name);
    }
    git_ops::stage_files_bulk(&repo, &mod_paths).expect("bulk stage modified");
    let st = git_ops::fetch_status_full(&repo).expect("status");
    assert_eq!(st.staged.len(), 20);

    git_ops::unstage_files_bulk(&repo, &mod_paths).expect("bulk unstage");
    let st2 = git_ops::fetch_status_full(&repo).expect("status 2");
    assert_eq!(st2.staged.len(), 0);
    assert_eq!(st2.unstaged.len(), 20);

    git_ops::discard_files_bulk(&repo, &st2.unstaged).expect("bulk discard");
    let st3 = git_ops::fetch_status_full(&repo).expect("status 3");
    assert_eq!(st3.total_changes(), 0);

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn clone_ext_and_submodule_validation() {
    let src = temp_dir("clone-ext-src");
    let parent = temp_dir("clone-ext-parent");
    git_ops::init_repo_with_options(&src, None, false).unwrap();
    git_ops::set_local_identity(&src, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(src.join("hello.txt"), "hi\n").unwrap();
    git(&src, &["add", "."]);
    git(&src, &["commit", "-m", "init"]);

    let url = format!("file:///{}", src.to_string_lossy().replace('\\', "/"));
    let cloned = git_ops::clone_repo_opts_ext(&url, &parent, "dst", Some(1), false, None, None)
        .expect("shallow clone");
    assert!(cloned.join("hello.txt").exists());
    assert!(git_ops::submodule_add(&src, "", "sub").is_err());
    assert!(git_ops::submodule_remove(&src, "").is_err());

    let _ = std::fs::remove_dir_all(&parent);
    let _ = std::fs::remove_dir_all(&src);
}

#[test]
fn gitattributes_append_and_read_dedup() {
    let repo = temp_dir("gitattributes-test");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::append_gitattributes_rule(&repo, "* text=auto").expect("append 1");
    git_ops::append_gitattributes_rule(&repo, "*.png binary").expect("append 2");
    git_ops::append_gitattributes_rule(&repo, "* text=auto").expect("dedup");
    let content = git_ops::read_gitattributes(&repo);
    assert_eq!(content.lines().count(), 2);
    assert!(content.contains("*.png binary"));
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn search_history_by_path_filters_commits() {
    let repo = temp_dir("history-path-filter");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "add a"]);
    std::fs::write(repo.join("b.txt"), "two\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "add b"]);
    std::fs::write(repo.join("a.txt"), "three\n").unwrap();
    git(&repo, &["commit", "-am", "update a"]);

    let a_hits = git_ops::search_history_by_path(&repo, "a.txt", 50).expect("path log");
    let b_hits = git_ops::search_history_by_path(&repo, "b.txt", 50).expect("path log b");
    assert_eq!(a_hits.len(), 2);
    assert_eq!(b_hits.len(), 1);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn restore_branch_at_sha_and_search_code_in_ref() {
    let repo = temp_dir("restore-branch-code-ref");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("main.rs"), "fn alpha() {}\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init alpha"]);

    git(&repo, &["checkout", "-b", "feat/temp"]);
    std::fs::write(repo.join("main.rs"), "fn beta_marker() {}\n").unwrap();
    git(&repo, &["commit", "-am", "add beta_marker"]);
    let sha = git_ops::rev_parse_branch_sha(&repo, "feat/temp").expect("branch sha");

    let hits =
        git_ops::search_code_in_ref(&repo, "feat/temp", "beta_marker", 20).expect("grep ref");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "main.rs");

    git(&repo, &["checkout", "main"]);
    git_ops::delete_branch(&repo, "feat/temp", true).expect("delete");
    assert!(git_ops::rev_parse_branch_sha(&repo, "feat/temp").is_none());

    git_ops::restore_branch_at_sha(&repo, "feat/temp", &sha).expect("restore");
    assert_eq!(git_ops::rev_parse_branch_sha(&repo, "feat/temp"), Some(sha));

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn set_upstream_remote_and_verify() {
    let repo = temp_dir("set-upstream-remote");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_remote(&repo, "upstream", "https://github.com/org/repo.git")
        .expect("set upstream");
    let out = git(&repo, &["remote", "get-url", "upstream"]);
    assert_eq!(out.trim(), "https://github.com/org/repo.git");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn compare_refs_and_rtl_and_cherry_pick_state() {
    let repo = temp_dir("compare-refs-rtl");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("a.txt"), "base\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base commit"]);
    git(&repo, &["checkout", "-b", "feat/cmp"]);
    std::fs::write(repo.join("b.txt"), "new\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "feat commit"]);

    let paths = git_ops::list_changed_paths_between(&repo, "main", "feat/cmp").expect("paths");
    assert_eq!(paths, vec!["b.txt".to_string()]);
    let subjs =
        git_ops::fetch_commit_subjects_between(&repo, "main", "feat/cmp", 10).expect("subjs");
    assert_eq!(subjs.len(), 1);
    assert_eq!(subjs[0].1, "feat commit");
    assert!(!git_ops::has_cherry_pick_in_progress(&repo));
    assert!(git_ops::is_rtl_text("مرحبا"));
    assert!(!git_ops::is_rtl_text("hello world"));
    std::fs::write(repo.join("untracked.txt"), "x").unwrap();
    assert_eq!(git_ops::count_untracked_files(&repo).expect("untracked"), 1);

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn file_at_ref_tags_and_branch_zip() {
    let repo = temp_dir("file-at-ref-tags-zip");
    let out_dir = temp_dir("branch-zip-out");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("note.txt"), "v1 content\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "v1"]);
    git_ops::create_annotated_tag(&repo, "v1.0", "HEAD", "First release").expect("tag");

    let content = git_ops::fetch_file_at_ref(&repo, "v1.0", "note.txt").expect("show at tag");
    assert!(content.contains("v1 content"));
    let tags = git_ops::list_tags_with_messages(&repo).expect("tags");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].0, "v1.0");
    assert!(tags[0].2.contains("First release"));

    let zip_path = git_ops::export_branch_zip(&repo, "main", &out_dir).expect("branch zip");
    assert!(zip_path.exists());
    assert!(git_ops::fetch_repo_git_dir_size_mb(&repo) > 0.0);

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn rebase_merge_helpers_and_conflict_list() {
    let repo = temp_dir("rebase-merge-helpers");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();
    std::fs::write(repo.join("f.txt"), "hello\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "one"]);
    std::fs::write(repo.join("f.txt"), "world\n").unwrap();
    git(&repo, &["commit", "-am", "two"]);

    assert!(!git_ops::has_rebase_in_progress(&repo));
    assert_eq!(git_ops::count_repo_commits(&repo).expect("count"), 2);
    assert!(
        git_ops::list_conflicted_files(&repo)
            .expect("conflicts")
            .is_empty()
    );
    assert!(git_ops::is_binary_diff_bytes(&[
        0x89, 0x50, 0x4E, 0x47, 0x00
    ]));
    assert!(!git_ops::is_binary_diff_bytes(b"plain utf8 text"));
    assert!(
        git_ops::list_submodule_status_lines(&repo)
            .expect("submod")
            .is_empty()
    );

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn cherry_pick_renames_binary_and_empty_commits() {
    let t0 = std::time::Instant::now();
    let repo = temp_dir("cp-edge-cases");
    git_ops::init_repo_with_options(&repo, None, false).unwrap();
    git_ops::set_local_identity(&repo, "Suite Bot", "suite@oxide.local").unwrap();

    // Base commit on main
    std::fs::write(repo.join("old_name.txt"), "hello world\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "base commit"]);
    git(&repo, &["branch", "-M", "main"]);

    // Feature branch: rename + binary file + empty commit
    git(&repo, &["checkout", "-b", "feat"]);
    git(&repo, &["mv", "old_name.txt", "new_name.txt"]);
    git(&repo, &["commit", "-m", "rename old_name to new_name"]);
    let rename_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    let bin_bytes: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x00, 0x01, 0x02, 0xFF];
    std::fs::write(repo.join("icon.bin"), bin_bytes).unwrap();
    git(&repo, &["add", "icon.bin"]);
    git(&repo, &["commit", "-m", "add binary icon"]);
    let bin_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    git(
        &repo,
        &["commit", "--allow-empty", "-m", "empty marker commit"],
    );
    let empty_sha = git(&repo, &["rev-parse", "HEAD"]).trim().to_string();

    // Switch back to main and cherry-pick all 3 with skip_empty = true
    git(&repo, &["checkout", "main"]);
    let (applied, _orig) = git_ops::cherry_pick_to_target(
        &repo,
        "main",
        &[rename_sha, bin_sha, empty_sha],
        true,
        true,
    )
    .expect("cherry-pick edge cases");

    assert!(
        applied.len() >= 2,
        "expected rename + binary commits applied, got {applied:?}"
    );
    assert!(
        !repo.join("old_name.txt").exists(),
        "old file should be renamed away"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("new_name.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "hello world\n"
    );
    assert_eq!(std::fs::read(repo.join("icon.bin")).unwrap(), bin_bytes);

    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("cherry_pick_renames_binary_and_empty_commits: {elapsed_ms:.1} ms");
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn working_diff_matches_git_on_crlf_autocrlf_and_partial_stage() {
    let repo = temp_dir("diff_crlf_mm");
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["config", "user.name", "Test"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "core.autocrlf", "true"]);

    // Commit a 100-line file (stored with LF in Git's object DB).
    let mut base = String::new();
    for i in 1..=100 {
        base.push_str(&format!("line {i}\n"));
    }
    std::fs::write(repo.join("Camera.kt"), &base).unwrap();
    git(&repo, &["add", "Camera.kt"]);
    git(&repo, &["commit", "-m", "init"]);

    // Case 1: Add 2 lines at the end with CRLF endings on disk.
    let mut wt_crlf = base.replace('\n', "\r\n");
    wt_crlf.push_str("added one\r\nadded two\r\n");
    std::fs::write(repo.join("Camera.kt"), &wt_crlf).unwrap();

    let unstaged_entry = oxide_core::models::FileEntry {
        path: "Camera.kt".to_string(),
        status: oxide_core::models::FileStatusKind::Modified,
        staged: false,
    };
    let diff = git_ops::fetch_working_diff(&repo, &unstaged_entry).expect("working diff");
    assert_eq!(
        (diff.additions, diff.deletions),
        (2, 0),
        "CRLF working tree vs LF blob must report +2 -0, not whole-file rewrite (got +{} -{})",
        diff.additions,
        diff.deletions
    );

    // Case 2: Partially staged (MM) file — stage change A, then add unstaged change B.
    let mut staged_ver = base.clone();
    staged_ver.push_str("staged line A\n");
    std::fs::write(repo.join("Camera.kt"), &staged_ver).unwrap();
    git(&repo, &["add", "Camera.kt"]);

    let mut both_ver = staged_ver.clone();
    both_ver.push_str("unstaged line B\n");
    std::fs::write(repo.join("Camera.kt"), &both_ver).unwrap();

    let mm_diff = git_ops::fetch_working_diff(&repo, &unstaged_entry).expect("mm unstaged diff");
    assert_eq!(
        (mm_diff.additions, mm_diff.deletions),
        (1, 0),
        "unstaged diff on MM file must compare against INDEX (only line B), got +{} -{}",
        mm_diff.additions,
        mm_diff.deletions
    );
    let has_a = mm_diff
        .lines
        .iter()
        .any(|l| l.text.contains("staged line A") && l.kind == DiffLineKind::Add);
    let has_b = mm_diff
        .lines
        .iter()
        .any(|l| l.text.contains("unstaged line B") && l.kind == DiffLineKind::Add);
    assert!(
        !has_a && has_b,
        "expected only unstaged line B added, got lines={:?}",
        mm_diff.lines
    );

    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn parse_unified_diff_and_pr_patch_handle_renames_modes_and_binary() {
    let raw = "\
diff --git a/old.kt b/new.kt
similarity index 95%
rename from old.kt
rename to new.kt
old mode 100644
new mode 100755
index 1111111..2222222 100755
--- a/old.kt
+++ b/new.kt
@@ -1,2 +1,2 @@
-let a = 1
+let a = 2
\\ No newline at end of file
";
    let d = git_ops::parse_unified_diff("new.kt", raw, "git-cli", 0.0);
    assert_eq!((d.additions, d.deletions), (1, 1));
    assert!(
        d.lines.iter().all(|l| l.kind != DiffLineKind::Context),
        "metadata lines must not leak as Context lines: {:?}",
        d.lines
    );
    assert!(
        d.lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Note && l.text == "No newline at end of file")
    );

    let bin_raw = "\
diff --git a/img.png b/img.png
index 1111111..2222222 100644
Binary files a/img.png and b/img.png differ
";
    let bd = git_ops::parse_unified_diff("img.png", bin_raw, "git-cli", 0.0);
    assert!(bd.is_binary);
    assert!(bd.lines.iter().all(|l| l.kind != DiffLineKind::Context));

    let pr_patch = "@@ -1,2 +1,2 @@\n-old\n+new\n\\ No newline at end of file\n";
    let pd = oxide_core::github::parse_pr_patch_to_diff("x.rs", pr_patch);
    let ud = git_ops::parse_unified_diff("x.rs", pr_patch, "github-patch", 0.0);
    assert_eq!(pd.additions, ud.additions);
    assert_eq!(pd.deletions, ud.deletions);
    assert_eq!(pd.lines.len(), ud.lines.len());
}
