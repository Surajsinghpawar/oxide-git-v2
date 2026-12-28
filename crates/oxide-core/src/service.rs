use crate::models::FileEntry;
use crate::timing::TimingLog;
use rayon::prelude::*;

/// Minimum list size where benchmark measurements prove `rayon` beats sequential iteration.
pub const PARALLEL_FILTER_THRESHOLD: usize = 10_000;

/// Filters changed files using sequential scan for small repos and `rayon` parallel scan
/// above `PARALLEL_FILTER_THRESHOLD` (measured 4.3–5.7× faster at 50,000 files).
pub fn filter_files_smart(files: &[FileEntry], query: &str, timing: &TimingLog) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..files.len()).collect();
    }
    let q = query.trim().to_ascii_lowercase();
    let use_par = files.len() >= PARALLEL_FILTER_THRESHOLD;
    let mut scope = timing.scope("filter_files", if use_par { "rayon" } else { "seq" });
    let idxs: Vec<usize> = if use_par {
        files
            .par_iter()
            .enumerate()
            .filter(|(_, f)| f.path.to_ascii_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    } else {
        files
            .iter()
            .enumerate()
            .filter(|(_, f)| f.path.to_ascii_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    };
    scope.set_items(idxs.len());
    scope.set_parallel(use_par);
    scope.set_note(format!("of {} files, q='{q}'", files.len()));
    scope.finish();
    idxs
}

/// Checks whether a git error indicates authentication / private-repo access failure.
pub fn is_auth_or_not_found_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("repository not found")
        || lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("returned error: 403")
        || lower.contains("returned error: 401")
        || lower.contains("terminal prompts disabled")
}

/// Lightweight built-in commit summary spellcheck helper (reused from legacy OxideGit).
pub fn check_commit_typos(summary: &str) -> Vec<(&'static str, &'static str)> {
    const DICT: &[(&str, &str)] = &[
        ("teh", "the"),
        ("recieve", "receive"),
        ("seperate", "separate"),
        ("occured", "occurred"),
        ("commited", "committed"),
        ("funtion", "function"),
        ("definately", "definitely"),
        ("untill", "until"),
        ("wich", "which"),
        ("becuase", "because"),
        ("improvment", "improvement"),
        ("refacor", "refactor"),
        ("udpate", "update"),
        ("upate", "update"),
        ("adn", "and"),
        ("compoennt", "component"),
        ("dependecy", "dependency"),
        ("dependancy", "dependency"),
        ("configuraton", "configuration"),
        ("enviroment", "environment"),
        ("implment", "implement"),
        ("intial", "initial"),
        ("persistance", "persistence"),
        ("refrence", "reference"),
        ("succesful", "successful"),
        ("threshhold", "threshold"),
        ("unfortunatly", "unfortunately"),
        ("accomodate", "accommodate"),
        ("occurence", "occurrence"),
        ("proccess", "process"),
        ("requierd", "required"),
        ("resposne", "response"),
        ("parmeter", "parameter"),
        ("arguement", "argument"),
        ("compelte", "complete"),
        ("deafult", "default"),
        ("delted", "deleted"),
        ("excecute", "execute"),
        ("mesage", "message"),
        ("permision", "permission"),
        ("releas", "release"),
        ("serach", "search"),
        ("tets", "test"),
    ];
    let mut hits = Vec::new();
    for raw in summary.split(|c: char| !c.is_ascii_alphabetic()) {
        let lower = raw.to_ascii_lowercase();
        for &(bad, good) in DICT {
            if lower == bad && !hits.iter().any(|&(b, _)| b == bad) {
                hits.push((bad, good));
            }
        }
    }
    hits
}

/// Derives a conventional commit summary prefix from a branch name (e.g. `feat/user-login` -> `feat: user login`).
pub fn prefill_summary_from_branch(branch: &str) -> Option<String> {
    let b = branch.trim();
    if b.is_empty()
        || matches!(b, "main" | "master" | "develop" | "dev" | "HEAD")
        || b.starts_with("HEAD ")
    {
        return None;
    }
    let (prefix, rest) = if let Some((p, r)) = b.split_once('/') {
        let norm = match p.to_ascii_lowercase().as_str() {
            "feat" | "feature" => "feat",
            "fix" | "bugfix" | "hotfix" => "fix",
            "chore" => "chore",
            "refactor" => "refactor",
            "docs" | "doc" => "docs",
            "test" | "tests" => "test",
            "perf" => "perf",
            _ => return Some(format!("{p}: {}", r.replace(['-', '_'], " ").trim())),
        };
        (norm, r)
    } else {
        ("feat", b)
    };
    let clean = rest
        .split(['-', '_', '/'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() {
        None
    } else {
        Some(format!("{prefix}: {clean}"))
    }
}

/// Flags staged file names that commonly contain secrets (never echoes file contents).
pub fn detect_likely_secret_paths(paths: &[String]) -> Vec<String> {
    let mut hits = Vec::new();
    for p in paths {
        let lower = p.to_ascii_lowercase();
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        let is_env = name == ".env"
            || (name.starts_with(".env.")
                && !name.ends_with(".example")
                && !name.ends_with(".sample"));
        let is_key = name.ends_with(".pem")
            || name.ends_with(".key")
            || name.ends_with(".p12")
            || name.ends_with(".pfx")
            || matches!(
                name,
                "id_rsa"
                    | "id_ed25519"
                    | "credentials.json"
                    | "secrets.json"
                    | "secrets.yaml"
                    | "secrets.yml"
            );
        if is_env || is_key {
            hits.push(p.clone());
        }
    }
    hits
}

/// Flags staged content for likely hardcoded secret patterns — returns category names only, never matched values.
pub fn detect_likely_secret_labels(text: &str) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = Vec::new();
    let mut push = |lbl: &'static str| {
        if !found.contains(&lbl) {
            found.push(lbl);
        }
    };
    for line in text.lines() {
        if line.contains("BEGIN PRIVATE KEY")
            || line.contains("BEGIN RSA PRIVATE KEY")
            || line.contains("BEGIN OPENSSH PRIVATE KEY")
        {
            push("Private key");
        }
        if line.contains("AKIA") && line.len() >= 20 {
            push("AWS access key");
        }
        if line.contains("ghp_") || line.contains("github_pat_") {
            push("GitHub token");
        }
        if line.contains("sk-") && line.len() >= 24 {
            push("API key");
        }
        let low = line.to_ascii_lowercase();
        if (low.contains("\"password\"")
            || low.contains("password=")
            || low.contains("api_key=")
            || low.contains("client_secret="))
            && !low.contains("example")
            && !low.contains("placeholder")
            && !low.contains("changeme")
        {
            push("Hardcoded password/secret");
        }
    }
    found
}

/// Saves a byte-exact backup of a file before Discard so it can be restored via Undo.
pub fn save_discard_backup(repo: &std::path::Path, rel_path: &str) -> Option<std::path::PathBuf> {
    let src = repo.join(rel_path);
    if !src.is_file() {
        return None;
    }
    let dir = std::env::temp_dir().join("oxide-git-discard-backups");
    std::fs::create_dir_all(&dir).ok()?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let safe_name: String = rel_path
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dst = dir.join(format!("{ts}-{safe_name}"));
    std::fs::copy(&src, &dst).ok()?;
    Some(dst)
}

/// Restores a previously discarded file from its backup snapshot.
pub fn restore_discard_backup(
    repo: &std::path::Path,
    rel_path: &str,
    backup_path: &std::path::Path,
) -> Result<(), String> {
    if !crate::ai::is_safe_repo_relative_path(rel_path) {
        return Err(format!("Refusing unsafe restore path: {rel_path}"));
    }
    let dst = repo.join(rel_path);
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create folder: {e}"))?;
        if let (Ok(canon_repo), Ok(canon_parent)) = (repo.canonicalize(), parent.canonicalize()) {
            if !canon_parent.starts_with(&canon_repo) {
                return Err(format!(
                    "Refusing restore path outside repository: {rel_path}"
                ));
            }
        }
    }
    std::fs::copy(backup_path, &dst).map_err(|e| format!("Failed to restore backup: {e}"))?;
    let _ = std::fs::remove_file(backup_path);
    Ok(())
}

/// Maps common Git/GitHub errors to a short, actionable next-step hint.
pub fn explain_git_error(raw: &str) -> Option<&'static str> {
    let l = raw.to_ascii_lowercase();
    if l.contains("index.lock") {
        Some(
            "Next step: wait for any running Git command to finish, or remove the stale .git/index.lock file.",
        )
    } else if l.contains("non-fast-forward")
        || l.contains("fetch first")
        || l.contains("[rejected]")
    {
        Some("Next step: Pull (or Pull with Rebase) to integrate remote commits, then Push again.")
    } else if l.contains("conflict (")
        || l.contains("merge conflict")
        || l.contains("fix conflicts")
    {
        Some(
            "Next step: open the conflicted files in Changes, resolve each block, then click Continue.",
        )
    } else if l.contains("would be overwritten") {
        Some("Next step: commit, stash, or discard your local changes before switching or pulling.")
    } else if l.contains("not fully merged") {
        Some(
            "Next step: merge this branch first, or use Force Delete (-D) only if you intentionally want to discard it.",
        )
    } else if l.contains("could not resolve host")
        || l.contains("timed out")
        || l.contains("failed to connect")
    {
        Some("Next step: check your network connection, VPN, or proxy settings and retry.")
    } else if l.contains("rate limit") || l.contains("api rate limit") {
        Some(
            "Next step: sign in with a GitHub token in Accounts for higher API limits, or retry shortly.",
        )
    } else if l.contains("detached head") {
        Some("Next step: create a new branch from this commit before committing changes.")
    } else if l.contains("permission denied") || l.contains("returned error: 403") {
        Some("Next step: verify your account has write access to this repository in Accounts.")
    } else if l.contains("nothing to commit") {
        Some("Next step: stage at least one modified or new file before committing.")
    } else {
        None
    }
}

/// Returns staged files larger than `threshold_bytes` (e.g. 5 MB) with their size in MB.
pub fn detect_large_staged_files(
    repo: &std::path::Path,
    paths: &[String],
    threshold_bytes: u64,
) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for p in paths {
        if let Ok(meta) = std::fs::metadata(repo.join(p)) {
            if meta.is_file() && meta.len() >= threshold_bytes {
                out.push((p.clone(), meta.len() as f64 / (1024.0 * 1024.0)));
            }
        }
    }
    out
}

/// Redacts common personal access tokens, JWTs, Bearer headers, basic-auth URLs, private keys, and `.env` secrets.
/// Delegates to the single shared redactor in `oxide_core::ai`.
pub fn redact_secrets(input: &str) -> String {
    crate::ai::redact_secrets(input).0
}

/// Extracts linked issue numbers from PR body text (`Fixes #123`, `Closes #45`, `Resolves #9`).
pub fn parse_pr_linked_issues(body: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let lower = body.to_ascii_lowercase();
    for kw in [
        "fixes #",
        "closes #",
        "resolves #",
        "fix #",
        "close #",
        "resolve #",
    ] {
        let mut rest = lower.as_str();
        while let Some(pos) = rest.find(kw) {
            let after = &rest[pos + kw.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(num) = digits.parse::<u64>() {
                if num > 0 && !out.contains(&num) {
                    out.push(num);
                }
            }
            rest = after;
        }
    }
    out.sort_unstable();
    out
}

/// Extracts original commit SHA from a `-x` trailer: `(cherry picked from commit <sha>)`.
pub fn parse_cherry_pick_origin(body: &str) -> Option<String> {
    const MARKER: &str = "(cherry picked from commit ";
    let idx = body.find(MARKER)?;
    let rest = &body[idx + MARKER.len()..];
    let sha: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (sha.len() >= 7).then_some(sha)
}

/// Generates a concise offline conventional commit summary from staged file paths.
pub fn suggest_commit_message(staged_paths: &[String]) -> Option<String> {
    if staged_paths.is_empty() {
        return None;
    }
    let all_docs = staged_paths.iter().all(|p| {
        let low = p.to_ascii_lowercase();
        low.ends_with(".md") || low.ends_with(".txt") || low.contains("docs/")
    });
    let all_tests = staged_paths.iter().all(|p| {
        let low = p.to_ascii_lowercase();
        low.contains("test") || low.contains("spec")
    });
    let all_cfg = staged_paths.iter().all(|p| {
        let low = p.to_ascii_lowercase();
        low.ends_with(".toml")
            || low.ends_with(".json")
            || low.ends_with(".yml")
            || low.ends_with(".yaml")
            || low.ends_with(".gitattributes")
            || low.ends_with(".gitignore")
    });
    let prefix = if all_docs {
        "docs"
    } else if all_tests {
        "test"
    } else if all_cfg {
        "chore"
    } else {
        "feat"
    };
    if staged_paths.len() == 1 {
        let name = staged_paths[0]
            .rsplit('/')
            .next()
            .unwrap_or(&staged_paths[0]);
        Some(format!("{prefix}: update {name}"))
    } else {
        let first = staged_paths[0]
            .rsplit('/')
            .next()
            .unwrap_or(&staged_paths[0]);
        Some(format!(
            "{prefix}: update {first} and {} more",
            staged_paths.len() - 1
        ))
    }
}

/// Formats a GitHub inline suggested-change fenced block.
pub fn format_suggested_change(code: &str) -> String {
    format!("```suggestion\n{}\n```", code.trim_end_matches('\n'))
}

/// Formats a compact copyable summary for a multi-commit selection range.
pub fn format_commit_range_summary(items: &[(String, String)]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut out = if items.len() == 1 {
        format!("{} {}", items[0].0, items[0].1)
    } else {
        format!(
            "{}..{} ({} commits)\n",
            items.last().map(|x| x.0.as_str()).unwrap_or(""),
            items[0].0,
            items.len()
        )
    };
    if items.len() > 1 {
        for (sha, subj) in items {
            out.push_str(&format!("- {sha} {subj}\n"));
        }
        out.pop();
    }
    out
}

/// Summarizes Markdown or CSV file contents for the quick preview chip.
pub fn summarize_preview_doc(rel_path: &str, text: &str) -> Option<String> {
    let low = rel_path.to_ascii_lowercase();
    if low.ends_with(".md") || low.ends_with(".markdown") {
        let headings = text
            .lines()
            .filter(|l| l.trim_start().starts_with('#'))
            .count();
        let lines = text.lines().count();
        Some(format!("Markdown · {lines} lines · {headings} headings"))
    } else if low.ends_with(".csv") {
        let rows = text.lines().count();
        let cols = text
            .lines()
            .next()
            .map(|h| h.split(',').count())
            .unwrap_or(0);
        Some(format!("CSV · {rows} rows × {cols} cols"))
    } else {
        None
    }
}

/// Extracts ticket IDs like `PROJ-123` or `#456` from commit messages or branch names.
pub fn extract_ticket_id(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let digits: String = text[i + 1..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                return Some(format!("#{digits}"));
            }
        }
        if bytes[i].is_ascii_uppercase() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_uppercase() {
                i += 1;
            }
            if i - start >= 2 && i < bytes.len() && bytes[i] == b'-' {
                let dstart = i + 1;
                let digits: String = text[dstart..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if !digits.is_empty() {
                    return Some(format!("{}-{digits}", &text[start..i]));
                }
            }
        }
        i += 1;
    }
    None
}

/// Formats a concise title for comparing two branches/refs.
pub fn format_branch_compare_title(base: &str, head: &str, commit_count: usize) -> String {
    let noun = if commit_count == 1 {
        "commit"
    } else {
        "commits"
    };
    format!("{base}..{head} ({commit_count} {noun})")
}

/// Prefix-first case-insensitive type-to-find matcher returning matching indices.
pub fn filter_type_to_find(items: &[String], query: &str) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for (i, s) in items.iter().enumerate() {
        let low = s.to_ascii_lowercase();
        if low.starts_with(&q) {
            prefix.push(i);
        } else if low.contains(&q) {
            contains.push(i);
        }
    }
    prefix.extend(contains);
    prefix
}

/// Detects common pasted image MIME types or extensions for PR comments.
pub fn detect_image_paste_ext(mime_or_name: &str) -> Option<&'static str> {
    let low = mime_or_name.to_ascii_lowercase();
    if low.contains("png") {
        Some("png")
    } else if low.contains("jpeg") || low.contains("jpg") {
        Some("jpg")
    } else if low.contains("webp") {
        Some("webp")
    } else if low.contains("gif") {
        Some("gif")
    } else {
        None
    }
}

/// Autocompletes `@` mentions or `#` issue references by prefix.
pub fn autocomplete_mentions(candidates: &[String], prefix: &str) -> Vec<String> {
    let q = prefix
        .trim()
        .trim_start_matches(['@', '#'])
        .to_ascii_lowercase();
    if q.is_empty() {
        return candidates.iter().take(8).cloned().collect();
    }
    candidates
        .iter()
        .filter(|c| c.to_ascii_lowercase().starts_with(&q))
        .take(8)
        .cloned()
        .collect()
}

/// Combines a raw Git error with actionable next-step guidance when available.
pub fn format_error_with_next_step(err: &str) -> String {
    if let Some(hint) = explain_git_error(err) {
        format!("{err}\nNext step: {hint}")
    } else {
        err.to_string()
    }
}

/// Checks protected branch rules supporting exact names and prefix globs (e.g. `release/*`).
pub fn is_protected_branch_glob(branch: &str, rules: &[String]) -> bool {
    let b = branch.trim();
    rules.iter().any(|r| {
        let rule = r.trim();
        if let Some(prefix) = rule.strip_suffix('*') {
            b.starts_with(prefix)
        } else {
            b == rule
        }
    })
}

/// Formats millisecond durations cleanly for timing logs and status bars.
pub fn format_duration_ms(ms: f64) -> String {
    if ms < 1.0 {
        format!("{ms:.2} ms")
    } else if ms < 1000.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{:.2} s", ms / 1000.0)
    }
}

/// Extracts Markdown heading outline (level, text) for quick document preview.
pub fn extract_markdown_toc(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .filter_map(|l| {
            let tr = l.trim_start();
            let level = tr.chars().take_while(|&c| c == '#').count();
            if (1..=6).contains(&level) {
                let title = tr[level..].trim();
                if !title.is_empty() {
                    return Some((level, title.to_string()));
                }
            }
            None
        })
        .take(24)
        .collect()
}

/// Parses CSV header columns and row count for quick document preview.
pub fn count_csv_columns_and_rows(text: &str) -> (usize, Vec<String>) {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let headers: Vec<String> = lines
        .next()
        .map(|h| h.split(',').map(|c| c.trim().to_string()).collect())
        .unwrap_or_default();
    let data_rows = lines.count();
    (data_rows, headers)
}

/// Formats conflict / multi-commit progress labels (e.g. `"3 of 12"`).
pub fn format_conflict_progress(current_1based: usize, total: usize) -> String {
    if total == 0 {
        "0 of 0".to_string()
    } else {
        format!("{} of {total}", current_1based.min(total))
    }
}

/// Identifies previewable document types for Changes diff headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Markdown,
    Csv,
    Pdf,
    Image,
}

pub fn detect_preview_kind(rel_path: &str) -> Option<PreviewKind> {
    let low = rel_path.to_ascii_lowercase();
    if low.ends_with(".md") || low.ends_with(".markdown") {
        Some(PreviewKind::Markdown)
    } else if low.ends_with(".csv") {
        Some(PreviewKind::Csv)
    } else if low.ends_with(".pdf") {
        Some(PreviewKind::Pdf)
    } else if low.ends_with(".png")
        || low.ends_with(".jpg")
        || low.ends_with(".jpeg")
        || low.ends_with(".webp")
        || low.ends_with(".gif")
    {
        Some(PreviewKind::Image)
    } else {
        None
    }
}

/// Converts arbitrary branch input into a safe Git branch name.
pub fn sanitize_branch_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.trim().chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.') {
            out.push(c);
        } else if c.is_whitespace() {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    out.trim_matches(['-', '/', '.']).replace("..", ".")
}

/// Basic validation for supported Git remote URL schemes.
pub fn is_valid_git_remote_url(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("https://")
        || u.starts_with("http://")
        || u.starts_with("ssh://")
        || u.starts_with("git@")
        || u.starts_with("file:///")
}

/// Formats byte counts cleanly (`512 B`, `1.4 KB`, `3.2 MB`).
pub fn format_bytes_human(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Normalizes non-English or mixed-case shortcut labels into canonical `Ctrl+Shift+Key` form.
pub fn normalize_shortcut_key(raw: &str) -> String {
    raw.split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "strg" => "Ctrl".to_string(),
            "shift" | "umschalt" => "Shift".to_string(),
            "alt" | "opt" => "Alt".to_string(),
            "cmd" | "meta" | "win" => "Meta".to_string(),
            other => {
                let mut ch = other.chars();
                match ch.next() {
                    Some(c) => format!("{}{}", c.to_ascii_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Returns a screen-reader-friendly plain-language label for key UI actions.
pub fn accessibility_action_label(id: &str) -> &'static str {
    match id {
        "changes" => "Changes tab: staged and unstaged files",
        "history" => "History tab: commit graph and details",
        "branches" => "Branches and Stashes tab",
        "prs" => "Pull Requests tab",
        "palette" => "Open Command Palette",
        "settings" => "Open Settings",
        "notifications" => "Open Notification Center and Activity Log",
        _ => "OxideGit control",
    }
}

/// Detects likely build artifacts or dependency directories in a list of changed paths.
/// Returns `(matched_file_count, suggested_gitignore_rules)`.
pub fn detect_build_artifacts(paths: &[&str]) -> (usize, Vec<String>) {
    let dir_rules: [(&str, &str); 5] = [
        ("target/", "target/"),
        ("node_modules/", "node_modules/"),
        ("dist/", "dist/"),
        ("bin/", "bin/"),
        ("obj/", "obj/"),
    ];
    let ext_rules: [(&str, &str); 3] = [
        (".rlib", "*.rlib"),
        (".pdb", "*.pdb"),
        (".timestamp", "*.timestamp"),
    ];
    let mut matched_files = 0usize;
    let mut rules: Vec<String> = Vec::new();
    let mut add_rule = |r: &str| {
        if !rules.iter().any(|x| x == r) {
            rules.push(r.to_string());
        }
    };
    for raw in paths {
        let p = raw.replace('\\', "/");
        let lower = p.to_ascii_lowercase();
        let mut hit = false;
        for (seg, rule) in dir_rules {
            if lower.starts_with(seg) || lower.contains(&format!("/{seg}")) {
                add_rule(rule);
                hit = true;
            }
        }
        for (ext, rule) in ext_rules {
            if lower.ends_with(ext) {
                add_rule(rule);
                hit = true;
            }
        }
        if lower == "cachedir.tag" || lower.ends_with("/cachedir.tag") {
            add_rule("CACHEDIR.TAG");
            hit = true;
        }
        if hit {
            matched_files += 1;
        }
    }
    (matched_files, rules)
}

/// Runs a user-defined `CustomCommand` directly (NO shell invocation) inside `repo`,
/// returning redacted stdout/stderr using typed `OxideResult<String>`.
pub fn run_custom_command(
    cmd: &crate::config::CustomCommand,
    repo: &std::path::Path,
) -> crate::error::OxideResult<String> {
    let prog = cmd.program.trim();
    if prog.is_empty() {
        return Err(crate::error::OxideError::InvalidInput(
            "Custom command program cannot be empty.".into(),
        ));
    }
    if prog.chars().any(|c| c.is_control())
        || cmd.args.iter().any(|a| a.chars().any(|c| c.is_control()))
    {
        return Err(crate::error::OxideError::InvalidInput(
            "Custom command cannot contain control characters or newlines.".into(),
        ));
    }
    let base = std::path::Path::new(prog)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(prog)
        .to_ascii_lowercase();
    if matches!(
        base.as_str(),
        "cmd" | "cmd.exe" | "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe" | "sh" | "bash"
    ) {
        return Err(crate::error::OxideError::InvalidInput(
            "Shell wrappers (cmd, powershell, pwsh, sh, bash) are blocked for safety; invoke the executable directly.".into(),
        ));
    }
    let mut c = std::process::Command::new(prog);
    c.current_dir(repo).args(&cmd.args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c
        .output()
        .map_err(|e| crate::error::OxideError::Io(format!("Failed running '{prog}': {e}")))?;
    let stdout = crate::ai::redact_secrets(&String::from_utf8_lossy(&out.stdout)).0;
    let stderr = crate::ai::redact_secrets(&String::from_utf8_lossy(&out.stderr)).0;
    let summary = if !stdout.trim().is_empty() {
        stdout.trim().lines().last().unwrap_or("").to_string()
    } else if !stderr.trim().is_empty() {
        stderr.trim().lines().last().unwrap_or("").to_string()
    } else {
        format!("Exited with status {}", out.status.code().unwrap_or(-1))
    };
    if out.status.success() {
        Ok(summary)
    } else {
        Err(crate::error::OxideError::Other(format!(
            "'{}' failed: {summary}",
            cmd.name
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        check_commit_typos, detect_likely_secret_labels, detect_likely_secret_paths,
        explain_git_error, prefill_summary_from_branch, restore_discard_backup,
        save_discard_backup,
    };
    use crate::git_ops::parse_status_porcelain_v2_z;
    use crate::github::{api_base_for_host, normalize_host, parse_github_remote};
    use crate::models::{FileStatusKind, branch_sort_key};

    #[test]
    fn explains_common_git_errors_with_next_step() {
        assert!(
            explain_git_error("fatal: Unable to create '.git/index.lock'")
                .unwrap()
                .contains("index.lock")
        );
        assert!(
            explain_git_error("! [rejected] main -> main (non-fast-forward)")
                .unwrap()
                .contains("Pull")
        );
        assert!(
            explain_git_error("Could not resolve host: github.com")
                .unwrap()
                .contains("network")
        );
        assert_eq!(explain_git_error("totally unknown xyz"), None);
    }

    #[test]
    fn saves_and_restores_discard_backup() {
        let dir = std::env::temp_dir().join("oxide-git-discard-test-repo");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let file = dir.join("src/hello.rs");
        std::fs::write(&file, "fn main() {}\n").unwrap();
        let backup = save_discard_backup(&dir, "src/hello.rs").expect("backup created");
        std::fs::remove_file(&file).unwrap();
        assert!(!file.exists());
        restore_discard_backup(&dir, "src/hello.rs", &backup).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "fn main() {}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefills_summary_from_branch_name() {
        assert_eq!(
            prefill_summary_from_branch("feat/user-login"),
            Some("feat: user login".to_string())
        );
        assert_eq!(
            prefill_summary_from_branch("bugfix/450253_dropdown_lag"),
            Some("fix: 450253 dropdown lag".to_string())
        );
        assert_eq!(prefill_summary_from_branch("main"), None);
        assert_eq!(prefill_summary_from_branch("master"), None);
    }

    #[test]
    fn detects_likely_secrets_without_leaking_values() {
        let paths = vec![
            ".env".to_string(),
            ".env.example".to_string(),
            "src/app.rs".to_string(),
            "keys/id_rsa".to_string(),
        ];
        assert_eq!(
            detect_likely_secret_paths(&paths),
            vec![".env".to_string(), "keys/id_rsa".to_string()]
        );
        let labels = detect_likely_secret_labels(
            "-----BEGIN OPENSSH PRIVATE KEY-----\ntoken=ghp_abc1234567890",
        );
        assert!(labels.contains(&"Private key"));
        assert!(labels.contains(&"GitHub token"));
    }

    #[test]
    fn parses_linked_issues_and_cherry_pick_origin() {
        let issues =
            super::parse_pr_linked_issues("Summary\nFixes #42 and closes #108. Also resolves #42.");
        assert_eq!(issues, vec![42, 108]);
        assert_eq!(
            super::parse_cherry_pick_origin("msg\n\n(cherry picked from commit abcdef1234567890)"),
            Some("abcdef1234567890".to_string())
        );
        assert_eq!(super::parse_cherry_pick_origin("normal commit"), None);
    }

    #[test]
    fn branch_sanitize_url_bytes_and_preview() {
        assert_eq!(
            super::sanitize_branch_name(" feat/my new branch! "),
            "feat/my-new-branch"
        );
        assert!(super::is_valid_git_remote_url("https://github.com/o/r.git"));
        assert!(super::is_valid_git_remote_url("git@github.com:o/r.git"));
        assert!(!super::is_valid_git_remote_url("not a url"));
        assert_eq!(super::format_bytes_human(512), "512 B");
        assert_eq!(super::format_bytes_human(2048), "2.0 KB");
        assert_eq!(super::format_bytes_human(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(super::format_conflict_progress(3, 12), "3 of 12");
        assert_eq!(
            super::detect_preview_kind("docs/spec.PDF"),
            Some(super::PreviewKind::Pdf)
        );
        assert_eq!(
            super::detect_preview_kind("img/a.png"),
            Some(super::PreviewKind::Image)
        );
        assert_eq!(super::detect_preview_kind("src/main.rs"), None);
    }

    #[test]
    fn glob_protected_branch_and_markdown_toc() {
        let rules = vec!["main".to_string(), "release/*".to_string()];
        assert!(super::is_protected_branch_glob("main", &rules));
        assert!(super::is_protected_branch_glob("release/1.2", &rules));
        assert!(!super::is_protected_branch_glob("feat/ui", &rules));

        assert_eq!(super::format_duration_ms(0.42), "0.42 ms");
        assert_eq!(super::format_duration_ms(273.34), "273.3 ms");
        assert_eq!(super::format_duration_ms(1820.0), "1.82 s");

        let toc = super::extract_markdown_toc("# Root\nbody\n## Child\n");
        assert_eq!(toc, vec![(1, "Root".to_string()), (2, "Child".to_string())]);
        let (rows, cols) = super::count_csv_columns_and_rows("id,name\n1,a\n2,b\n");
        assert_eq!(rows, 2);
        assert_eq!(cols, vec!["id".to_string(), "name".to_string()]);
        assert!(
            super::format_error_with_next_step("fatal: Unable to create '.git/index.lock'")
                .contains("Next step:")
        );
    }

    #[test]
    fn ticket_type_to_find_and_mentions() {
        assert_eq!(
            super::extract_ticket_id("feat(ui): OX-42 add tabs"),
            Some("OX-42".to_string())
        );
        assert_eq!(
            super::extract_ticket_id("fix #109 crash"),
            Some("#109".to_string())
        );
        assert_eq!(super::extract_ticket_id("plain message"), None);

        let items = vec![
            "beta.rs".to_string(),
            "alpha.rs".to_string(),
            "my_alpha.rs".to_string(),
        ];
        assert_eq!(super::filter_type_to_find(&items, "alp"), vec![1, 2]);

        let ppl = vec!["alice".to_string(), "alex".to_string(), "bob".to_string()];
        assert_eq!(
            super::autocomplete_mentions(&ppl, "@al"),
            vec!["alice".to_string(), "alex".to_string()]
        );
    }

    #[test]
    fn image_paste_and_compare_title() {
        assert_eq!(super::detect_image_paste_ext("image/png"), Some("png"));
        assert_eq!(super::detect_image_paste_ext("shot.JPEG"), Some("jpg"));
        assert_eq!(super::detect_image_paste_ext("notes.txt"), None);
        assert_eq!(
            super::format_branch_compare_title("main", "feat", 1),
            "main..feat (1 commit)"
        );
        assert_eq!(
            super::format_branch_compare_title("main", "feat", 4),
            "main..feat (4 commits)"
        );
    }

    #[test]
    fn formats_suggested_change_and_commit_range() {
        assert_eq!(
            super::format_suggested_change("let x = 2;"),
            "```suggestion\nlet x = 2;\n```"
        );
        let range = super::format_commit_range_summary(&[
            ("bbb2222".to_string(), "feat: two".to_string()),
            ("aaa1111".to_string(), "feat: one".to_string()),
        ]);
        assert!(range.contains("aaa1111..bbb2222 (2 commits)"));
        assert_eq!(
            super::summarize_preview_doc("data/users.csv", "id,name,role\n1,A,dev\n"),
            Some("CSV · 2 rows × 3 cols".to_string())
        );
        assert_eq!(
            super::summarize_preview_doc("README.md", "# Title\nbody\n## Sub\n"),
            Some("Markdown · 3 lines · 2 headings".to_string())
        );
    }

    #[test]
    fn suggests_conventional_commit_messages() {
        assert_eq!(
            super::suggest_commit_message(&["README.md".to_string()]),
            Some("docs: update README.md".to_string())
        );
        assert_eq!(
            super::suggest_commit_message(&[
                "tests/foo.rs".to_string(),
                "tests/bar.rs".to_string()
            ]),
            Some("test: update foo.rs and 1 more".to_string())
        );
        assert_eq!(
            super::suggest_commit_message(&["Cargo.toml".to_string()]),
            Some("chore: update Cargo.toml".to_string())
        );
        assert_eq!(super::suggest_commit_message(&[]), None);
    }

    #[test]
    fn redacts_tokens_and_secrets_in_logs() {
        let raw = "Authorization: Bearer super_secret_abc\nurl=https://ghp_1234567890abcdef@github.com\nok line";
        let clean = super::redact_secrets(raw);
        assert!(!clean.contains("super_secret_abc"));
        assert!(!clean.contains("1234567890abcdef"));
        assert!(clean.contains("[REDACTED]"));
        assert!(clean.contains("ok line"));
    }

    #[test]
    fn detects_common_commit_typos() {
        let hits = check_commit_typos("feat: udpate teh seperate configuraton");
        assert_eq!(
            hits,
            vec![
                ("udpate", "update"),
                ("teh", "the"),
                ("seperate", "separate"),
                ("configuraton", "configuration")
            ]
        );
        assert!(check_commit_typos("feat: update the separate configuration").is_empty());
        assert!(check_commit_typos("fix: implment intial dependancy").len() == 3);
        assert_eq!(
            super::normalize_shortcut_key("strg + shift + r"),
            "Ctrl+Shift+R"
        );
        assert!(super::accessibility_action_label("palette").contains("Palette"));
    }

    #[test]
    fn branch_sort_pins_main_and_master_first() {
        let mut names = vec![
            "zebra",
            "feat/login",
            "master",
            "alpha",
            "main",
            "origin/main",
            "origin/master",
        ];
        names.sort_by_key(|n| branch_sort_key(n));
        assert_eq!(names[0], "main");
        assert_eq!(names[1], "origin/main");
        assert_eq!(names[2], "master");
        assert_eq!(names[3], "origin/master");
    }

    #[test]
    fn normalizes_enterprise_and_ghe_hosts() {
        assert_eq!(
            normalize_host("https://user@mycorp.ghe.com:443/team/repo.git"),
            "mycorp.ghe.com"
        );
        assert_eq!(
            api_base_for_host("mycorp.ghe.com"),
            "https://api.mycorp.ghe.com"
        );
        assert_eq!(
            api_base_for_host("github.company.com"),
            "https://github.company.com/api/v3"
        );
        let r = parse_github_remote("git@github.com:org/app.git").unwrap();
        assert_eq!(
            (r.host.as_str(), r.owner.as_str(), r.repo.as_str()),
            ("github.com", "org", "app")
        );
    }

    #[test]
    fn detects_build_artifacts_and_gitignore_rules() {
        let paths = [
            "src/main.rs",
            "target/debug/oxide.rlib",
            "target/debug/oxide.pdb",
            "node_modules/pkg/index.js",
            "dist/bundle.js",
            "app/bin/out.dll",
            "app/obj/tmp.timestamp",
            "target/CACHEDIR.TAG",
            "README.md",
        ];
        let (count, rules) = super::detect_build_artifacts(&paths);
        assert_eq!(count, 7);
        assert!(rules.contains(&"target/".to_string()));
        assert!(rules.contains(&"node_modules/".to_string()));
        assert!(rules.contains(&"dist/".to_string()));
        assert!(rules.contains(&"bin/".to_string()));
        assert!(rules.contains(&"obj/".to_string()));
        assert!(rules.contains(&"*.rlib".to_string()));
        assert!(rules.contains(&"*.pdb".to_string()));
        assert!(rules.contains(&"*.timestamp".to_string()));
        assert!(rules.contains(&"CACHEDIR.TAG".to_string()));
    }

    #[test]
    fn parses_porcelain_v2_z_staged_and_untracked() {
        let sample = b"# branch.oid abcdef\x00# branch.head main\x00# branch.upstream origin/main\x00# branch.ab +2 -1\x001 M. N... 100644 100644 100644 a b src/a.rs\x001 .M N... 100644 100644 100644 a b src/b.rs\x00? src/new.rs\x00";
        let st = parse_status_porcelain_v2_z(sample);
        assert_eq!(st.branch, "main");
        assert_eq!(st.ahead, 2);
        assert_eq!(st.behind, 1);
        assert_eq!(st.staged.len(), 1);
        assert_eq!(st.unstaged.len(), 2);
        assert_eq!(st.unstaged[1].status, FileStatusKind::Untracked);
    }

    #[test]
    fn custom_command_blocks_shell_wrappers_and_control_chars() {
        let tmp = std::env::temp_dir();
        let bad_shell = crate::config::CustomCommand {
            name: "shell".into(),
            program: "powershell.exe".into(),
            args: vec!["-Command".into(), "echo hi".into()],
        };
        assert!(super::run_custom_command(&bad_shell, &tmp).is_err());

        let bad_ctrl = crate::config::CustomCommand {
            name: "ctrl".into(),
            program: "git".into(),
            args: vec!["status\n--short".into()],
        };
        assert!(super::run_custom_command(&bad_ctrl, &tmp).is_err());

        let ok_cmd = crate::config::CustomCommand {
            name: "git version".into(),
            program: "git".into(),
            args: vec!["--version".into()],
        };
        let out = super::run_custom_command(&ok_cmd, &tmp).expect("git --version");
        assert!(out.to_lowercase().contains("git version"));
    }
}
