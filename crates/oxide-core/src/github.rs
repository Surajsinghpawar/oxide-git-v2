use crate::accounts::GitAccount;
use serde::Deserialize;
use std::io::Write;
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Canonicalizes a Git/GitHub host: strips scheme, `user@`, path, trailing slash,
/// and default ports (`:443`, `:80`, `:22`), while preserving custom ports (e.g. `:8443`).
pub fn normalize_host(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\r' | '\n' | '\0'))
        .collect();
    let mut h = cleaned.as_str();
    for prefix in ["https://", "http://", "ssh://", "git://"] {
        if let Some(rest) = h.strip_prefix(prefix) {
            h = rest;
            break;
        }
    }
    h = h.split('/').next().unwrap_or(h);
    if let Some((_, after_at)) = h.rsplit_once('@') {
        h = after_at;
    }
    let h = h.trim_end_matches('/').to_ascii_lowercase();
    if let Some((name, port)) = h.rsplit_once(':') {
        if matches!(port, "443" | "80" | "22") {
            return name.to_string();
        }
    }
    h
}

/// Computes the GitHub REST API base URL for github.com, GitHub Enterprise Cloud
/// Data Residency (`*.ghe.com` -> `https://api.<host>`), and GitHub Enterprise Server
/// (`https://<host>/api/v3`).
pub fn api_base_for_host(raw_host: &str) -> String {
    let h = normalize_host(raw_host);
    if h.is_empty() || h == "github.com" {
        "https://api.github.com".to_string()
    } else if h.ends_with(".ghe.com") {
        format!("https://api.{h}")
    } else {
        format!("https://{h}/api/v3")
    }
}

#[derive(Debug, Clone)]
pub struct GitHubRemote {
    pub host: String,
    pub owner: String,
    pub repo: String,
}

impl GitHubRemote {
    pub fn web_url(&self) -> String {
        format!("https://{}/{}/{}", self.host, self.owner, self.repo)
    }

    pub fn api_base(&self) -> String {
        api_base_for_host(&self.host)
    }
}

pub fn parse_github_remote(url: &str) -> Option<GitHubRemote> {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git");
    if let Some(rest) = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .or_else(|| u.strip_prefix("ssh://"))
    {
        let mut parts = rest.split('/');
        let host = normalize_host(parts.next()?);
        let owner = parts.next()?.to_string();
        let repo = parts.next()?.to_string();
        if !host.is_empty() && !owner.is_empty() && !repo.is_empty() {
            return Some(GitHubRemote { host, owner, repo });
        }
    } else if let Some(rest) = u.split_once('@').map(|(_, r)| r) {
        if let Some((raw_host, path)) = rest.split_once(':') {
            let host = normalize_host(raw_host);
            let mut parts = path.split('/');
            let owner = parts.next()?.to_string();
            let repo = parts.next()?.to_string();
            if !host.is_empty() && !owner.is_empty() && !repo.is_empty() {
                return Some(GitHubRemote { host, owner, repo });
            }
        }
    }
    None
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubUser {
    pub login: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRepo {
    pub full_name: String,
    pub clone_url: String,
    pub description: Option<String>,
    pub private: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrUser {
    pub login: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrBranchRef {
    #[serde(rename = "ref")]
    pub branch_ref: String,
    pub sha: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckStatus {
    #[default]
    Unknown,
    Passing,
    Failing,
    Pending,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    #[serde(default)]
    pub draft: bool,
    pub html_url: String,
    pub user: PrUser,
    pub head: PrBranchRef,
    pub base: PrBranchRef,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(skip)]
    pub ci_status: CheckStatus,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrChangedFile {
    pub filename: String,
    pub status: String,
    pub additions: usize,
    pub deletions: usize,
    #[serde(default)]
    pub patch: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkflowRun {
    pub id: u64,
    pub name: String,
    pub head_branch: String,
    pub status: String,
    #[serde(default)]
    pub conclusion: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub display_title: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
struct WorkflowRunsResp {
    workflow_runs: Vec<WorkflowRun>,
}

#[derive(Debug, Clone, Deserialize)]
struct CheckRunItem {
    status: String,
    conclusion: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CheckRunsResp {
    check_runs: Vec<CheckRunItem>,
}

use std::sync::RwLock;

static NET_OPTS: RwLock<(String, String)> = RwLock::new((String::new(), String::new()));

/// Configures optional HTTP proxy and custom CA bundle path for GitHub API requests.
pub fn set_network_options(http_proxy: &str, ca_bundle_path: &str) {
    if let Ok(mut g) = NET_OPTS.write() {
        *g = (
            http_proxy.trim().to_string(),
            ca_bundle_path.trim().to_string(),
        );
    }
}

/// Returns the currently configured `(http_proxy, ca_bundle_path)` pair.
pub fn current_network_options() -> (String, String) {
    NET_OPTS.read().map(|g| g.clone()).unwrap_or_default()
}

fn friendly_network_error(raw: &str) -> String {
    let low = raw.to_ascii_lowercase();
    if low.contains("timed out") || low.contains("operation timed out") || low.contains("(28)") {
        format!("Request timed out (check internet, VPN, or proxy settings). Details: {raw}")
    } else if low.contains("could not resolve host") || low.contains("(6)") {
        format!("Offline or DNS failure — could not reach host. Details: {raw}")
    } else if low.contains("ssl certificate")
        || low.contains("certificate problem")
        || low.contains("(60)")
    {
        format!(
            "TLS/SSL certificate error — set a Custom CA Bundle in Settings → General if using a corporate proxy. Details: {raw}"
        )
    } else if low.contains("failed to connect") || low.contains("(7)") || low.contains("proxy") {
        format!(
            "Connection/proxy error — check HTTP Proxy in Settings → General or VPN status. Details: {raw}"
        )
    } else {
        raw.to_string()
    }
}

/// Percent-encodes a single URL path segment (RFC 3986 unreserved characters kept raw).
pub fn encode_url_path_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

struct GhTempFileGuard(std::path::PathBuf);
impl Drop for GhTempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn curl_json(
    method: &str,
    url: &str,
    token: Option<&str>,
    json_body: Option<&str>,
) -> Result<String, String> {
    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };
    let clean_url = url
        .replace(['\r', '\n'], "")
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let proto_line = if clean_url.to_ascii_lowercase().starts_with("https://") {
        "proto = \"=https\"\nproto-redir = \"=https\"\n"
    } else {
        "proto = \"=http\"\nproto-redir = \"=http\"\n"
    };
    let mut cfg = format!(
        "url = \"{clean_url}\"\n{proto_line}request = \"{method}\"\nsilent\nshow-error\nlocation\nmax-redirs = 5\nconnect-timeout = 15\nmax-time = 60\nheader = \"Accept: application/vnd.github+json\"\nheader = \"User-Agent: OxideGit/0.5\"\n"
    );
    if let Ok(g) = NET_OPTS.read() {
        if !g.0.is_empty() {
            let p =
                g.0.replace(['\r', '\n'], "")
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"");
            cfg.push_str(&format!("proxy = \"{p}\"\n"));
        }
        if !g.1.is_empty() {
            let ca =
                g.1.replace(['\r', '\n'], "")
                    .replace('\\', "/")
                    .replace('"', "\\\"");
            cfg.push_str(&format!("cacert = \"{ca}\"\n"));
        }
    }
    if let Some(tok) = token {
        if !tok.is_empty() {
            let clean_tok = tok
                .replace(['\r', '\n'], "")
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            cfg.push_str(&format!("header = \"Authorization: Bearer {clean_tok}\"\n"));
        }
    }
    let _tmp_body_guard = if let Some(body) = json_body {
        let p = std::env::temp_dir().join(format!(
            "oxide-gh-body-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&p, body).map_err(|e| e.to_string())?;
        let ps = p
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "")
            .replace('"', "\\\"");
        cfg.push_str("header = \"Content-Type: application/json\"\n");
        cfg.push_str(&format!("data-binary = \"@{ps}\"\n"));
        Some(GhTempFileGuard(p))
    } else {
        None
    };

    let mut cmd = Command::new(curl_bin);
    cmd.args(["--config", "-", "--write-out", "\n%{http_code}"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let run_res = (|| -> Result<String, String> {
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed invoking {curl_bin}: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            let raw = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(friendly_network_error(&raw));
        }
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let (body, code_str) = stdout.rsplit_once('\n').unwrap_or((&stdout, "0"));
        let code: u16 = code_str.trim().parse().unwrap_or(0);
        if (200..300).contains(&code) {
            Ok(body.to_string())
        } else {
            let msg = parse_github_error_body(body);
            Err(friendly_http_error(code, &msg))
        }
    })();
    run_res
}

/// Fetches workflow run jobs & step statuses as a readable plain-text summary for inspection or AI explanation.
pub fn fetch_workflow_run_jobs_summary(
    remote: &GitHubRemote,
    token: Option<&str>,
    run_id: u64,
) -> Result<(String, bool), String> {
    let url = format!(
        "{}/repos/{}/{}/actions/runs/{run_id}/jobs?per_page=30",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let raw = curl_json("GET", &url, token, None)?;
    let v: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid Actions jobs response: {e}"))?;
    let mut lines = Vec::new();
    let mut has_failure = false;
    if let Some(jobs) = v.get("jobs").and_then(|j| j.as_array()) {
        for job in jobs {
            let name = job.get("name").and_then(|n| n.as_str()).unwrap_or("job");
            let conc = job
                .get("conclusion")
                .and_then(|c| c.as_str())
                .or_else(|| job.get("status").and_then(|s| s.as_str()))
                .unwrap_or("unknown");
            if matches!(conc, "failure" | "cancelled" | "timed_out") {
                has_failure = true;
            }
            lines.push(format!("[{conc}] {name}"));
            if let Some(steps) = job.get("steps").and_then(|s| s.as_array()) {
                for st in steps {
                    let sname = st.get("name").and_then(|n| n.as_str()).unwrap_or("step");
                    let sconc = st
                        .get("conclusion")
                        .and_then(|c| c.as_str())
                        .or_else(|| st.get("status").and_then(|s| s.as_str()))
                        .unwrap_or("pending");
                    if sconc != "success" && sconc != "skipped" {
                        lines.push(format!("    - [{sconc}] {sname}"));
                    }
                }
            }
        }
    }
    if lines.is_empty() {
        lines.push("No job details returned for this workflow run.".to_string());
    }
    Ok((lines.join("\n"), has_failure))
}

/// Fetches raw GitHub Releases JSON (used by `oxide_core::updater`).
pub fn fetch_releases_json(repo_slug: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{repo_slug}/releases?per_page=10");
    curl_json("GET", &url, None, None)
}

/// Checks GitHub Releases for a newer release than `current_tag` (including beta pre-releases when requested).
pub fn check_oxide_update(
    repo_slug: &str,
    current_tag: &str,
    include_prerelease: bool,
) -> Result<Option<(String, String, bool)>, String> {
    let raw = fetch_releases_json(repo_slug)?;
    let arr: Vec<serde_json::Value> =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid releases response: {e}"))?;
    let cur = parse_semver_key(current_tag);
    for rel in arr {
        let is_pre = rel
            .get("prerelease")
            .and_then(|b| b.as_bool())
            .unwrap_or(false);
        let is_draft = rel.get("draft").and_then(|b| b.as_bool()).unwrap_or(false);
        if is_draft || (is_pre && !include_prerelease) {
            continue;
        }
        let tag = rel.get("tag_name").and_then(|t| t.as_str()).unwrap_or("");
        let html = rel.get("html_url").and_then(|u| u.as_str()).unwrap_or("");
        if !tag.is_empty() && parse_semver_key(tag) > cur {
            return Ok(Some((tag.to_string(), html.to_string(), is_pre)));
        }
    }
    Ok(None)
}

/// Parses `v1.0.0-beta.3` -> `(1, 0, 0, 0, 3)` and `v1.0.0` -> `(1, 0, 0, 1, 0)` so
/// final releases always sort higher than pre-releases of the same version.
pub fn parse_semver_key(tag: &str) -> (u64, u64, u64, u8, u64) {
    let t = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let (core, pre) = match t.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (t, None),
    };
    let mut parts = core.split('.');
    let maj = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let min = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pat = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    match pre {
        None => (maj, min, pat, 1, 0),
        Some(p) => {
            let num = p
                .rsplit('.')
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            (maj, min, pat, 0, num)
        }
    }
}

pub fn verify_user(account: &GitAccount, token: &str) -> Result<GitHubUser, String> {
    let url = format!("{}/user", account.api_base());
    let body = curl_json("GET", &url, Some(token), None)?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

pub fn list_repos(account: &GitAccount, token: &str) -> Result<Vec<GitHubRepo>, String> {
    let url = format!(
        "{}/user/repos?per_page=100&sort=updated&visibility=all&affiliation=owner,collaborator,organization_member",
        account.api_base()
    );
    let body = curl_json("GET", &url, Some(token), None)?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

fn fetch_check_status(remote: &GitHubRemote, token: Option<&str>, sha: &str) -> CheckStatus {
    let url = format!(
        "{}/repos/{}/{}/commits/{sha}/check-runs?per_page=20",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let Ok(body) = curl_json("GET", &url, token, None) else {
        return CheckStatus::Unknown;
    };
    let Ok(resp) = serde_json::from_str::<CheckRunsResp>(&body) else {
        return CheckStatus::Unknown;
    };
    if resp.check_runs.is_empty() {
        return CheckStatus::Unknown;
    }
    let mut pending = false;
    let mut fail = false;
    for r in &resp.check_runs {
        if r.status != "completed" {
            pending = true;
        } else if matches!(
            r.conclusion.as_deref(),
            Some("failure" | "cancelled" | "timed_out" | "action_required")
        ) {
            fail = true;
        }
    }
    if fail {
        CheckStatus::Failing
    } else if pending {
        CheckStatus::Pending
    } else {
        CheckStatus::Passing
    }
}

pub fn list_pull_requests(
    remote: &GitHubRemote,
    token: Option<&str>,
    state: &str,
) -> Result<Vec<PullRequest>, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls?state={state}&per_page=40",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let mut prs: Vec<PullRequest> =
        serde_json::from_str(&body).map_err(|e| format!("Invalid PR response: {e}"))?;
    for pr in prs.iter_mut().take(8) {
        pr.ci_status = fetch_check_status(remote, token, &pr.head.sha);
    }
    Ok(prs)
}

pub fn list_pr_files(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<PrChangedFile>, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/files?per_page=60",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    serde_json::from_str(&body).map_err(|e| format!("Invalid PR files response: {e}"))
}

/// Parses GitHub REST error JSON including both `message` and `errors[]` details
/// (GitHub frequently returns generic `"Unprocessable Entity"` in `message` while putting
/// the actual reason inside `errors[]`).
pub fn parse_github_error_body(body: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return body.chars().take(240).collect();
    };
    let mut parts: Vec<String> = Vec::new();
    if let Some(m) = v
        .get("message")
        .and_then(|m| m.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(m.to_string());
    }
    if let Some(arr) = v.get("errors").and_then(|e| e.as_array()) {
        let mut details = Vec::new();
        for item in arr {
            if let Some(s) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                details.push(s.to_string());
            } else if let Some(obj) = item.as_object() {
                if let Some(m) = obj
                    .get("message")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    details.push(m.to_string());
                } else {
                    let field = obj.get("field").and_then(|x| x.as_str()).unwrap_or("");
                    let code = obj.get("code").and_then(|x| x.as_str()).unwrap_or("");
                    let combined = match (field.is_empty(), code.is_empty()) {
                        (false, false) => format!("{field}: {code}"),
                        (false, true) => field.to_string(),
                        (true, false) => code.to_string(),
                        (true, true) => String::new(),
                    };
                    if !combined.is_empty() {
                        details.push(combined);
                    }
                }
            }
        }
        if !details.is_empty() {
            parts.push(details.join("; "));
        }
    }
    if parts.is_empty() {
        body.chars().take(240).collect()
    } else {
        parts.join(" — ")
    }
}

pub fn submit_pr_review(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    event: &str,
    body: &str,
) -> Result<(), String> {
    submit_pr_review_with_comments(remote, token, pr_number, event, body, "", &[])
}

/// Submits a PR review together with any pending inline comments in a single atomic API request.
pub fn submit_pr_review_with_comments(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    event: &str,
    body: &str,
    commit_id: &str,
    comments: &[(String, u32, Option<u32>, String)],
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/reviews",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let trimmed_body = body.trim();
    let mut payload = serde_json::Map::new();
    payload.insert(
        "event".to_string(),
        serde_json::Value::String(event.to_string()),
    );
    if !commit_id.trim().is_empty() {
        payload.insert(
            "commit_id".to_string(),
            serde_json::Value::String(commit_id.trim().to_string()),
        );
    }
    if !trimmed_body.is_empty() || event != "APPROVE" {
        payload.insert(
            "body".to_string(),
            serde_json::Value::String(trimmed_body.to_string()),
        );
    }
    if !comments.is_empty() {
        let arr: Vec<serde_json::Value> = comments
            .iter()
            .filter_map(|(path, line, end_opt, cbody)| {
                let b = cbody.trim();
                let p = path.trim();
                if b.is_empty() || p.is_empty() || *line == 0 {
                    return None;
                }
                let mut c = serde_json::Map::new();
                c.insert("path".to_string(), serde_json::Value::String(p.to_string()));
                c.insert("body".to_string(), serde_json::Value::String(b.to_string()));
                c.insert(
                    "side".to_string(),
                    serde_json::Value::String("RIGHT".to_string()),
                );
                if let Some(end_ln) = end_opt.filter(|e| *e > *line) {
                    c.insert("start_line".to_string(), serde_json::json!(*line));
                    c.insert(
                        "start_side".to_string(),
                        serde_json::Value::String("RIGHT".to_string()),
                    );
                    c.insert("line".to_string(), serde_json::json!(end_ln));
                } else {
                    c.insert("line".to_string(), serde_json::json!(*line));
                }
                Some(serde_json::Value::Object(c))
            })
            .collect();
        if !arr.is_empty() {
            payload.insert("comments".to_string(), serde_json::Value::Array(arr));
        }
    }
    let json = serde_json::Value::Object(payload).to_string();
    curl_json("POST", &url, Some(token), Some(&json)).map(|_| ())
}

pub fn list_workflow_runs(
    remote: &GitHubRemote,
    token: Option<&str>,
) -> Result<Vec<WorkflowRun>, String> {
    let url = format!(
        "{}/repos/{}/{}/actions/runs?per_page=25",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let resp: WorkflowRunsResp =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Actions response: {e}"))?;
    Ok(resp.workflow_runs)
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCodeStart {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default = "default_device_interval")]
    pub interval: u64,
}

fn default_device_interval() -> u64 {
    5
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceFlowPoll {
    Pending,
    AccessToken(String),
    Expired,
    Denied,
}

/// Starts GitHub OAuth Device Flow using a user-supplied OAuth App `client_id`
/// (supports GitHub.com and GitHub Enterprise hosts, zero hardcoded secrets).
pub fn start_device_flow(host: &str, client_id: &str) -> Result<DeviceCodeStart, String> {
    let h = normalize_host(host);
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("Enter your OAuth App Client ID to start Device Flow.".to_string());
    }
    let url = format!("https://{h}/login/device/code");
    let payload = serde_json::json!({ "client_id": cid, "scope": "repo read:user" }).to_string();
    let body = curl_json("POST", &url, None, Some(&payload))?;
    serde_json::from_str(&body).map_err(|e| format!("Invalid device code response: {e}"))
}

/// Polls GitHub OAuth Device Flow once for an access token.
pub fn poll_device_flow(
    host: &str,
    client_id: &str,
    device_code: &str,
) -> Result<DeviceFlowPoll, String> {
    let h = normalize_host(host);
    let url = format!("https://{h}/login/oauth/access_token");
    let payload = serde_json::json!({
        "client_id": client_id.trim(),
        "device_code": device_code,
        "grant_type": "urn:ietf:params:oauth:grant-type:device_code"
    })
    .to_string();
    let body = curl_json("POST", &url, None, Some(&payload))?;
    let v: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid token poll response: {e}"))?;
    if let Some(tok) = v.get("access_token").and_then(|x| x.as_str()) {
        return Ok(DeviceFlowPoll::AccessToken(tok.to_string()));
    }
    match v.get("error").and_then(|x| x.as_str()) {
        Some("authorization_pending") | Some("slow_down") => Ok(DeviceFlowPoll::Pending),
        Some("expired_token") => Ok(DeviceFlowPoll::Expired),
        Some("access_denied") => Ok(DeviceFlowPoll::Denied),
        Some(other) => Err(format!("Device Flow error: {other}")),
        None => Ok(DeviceFlowPoll::Pending),
    }
}

pub fn friendly_http_error(code: u16, msg: &str) -> String {
    let low = msg.to_ascii_lowercase();
    if code == 429 || (code == 403 && low.contains("rate limit")) {
        format!(
            "GitHub API rate limit reached (HTTP {code}). Sign in with a token or wait a few minutes. ({msg})"
        )
    } else if code == 401 {
        format!(
            "GitHub authentication required or token expired (HTTP 401). Re-verify or sign in via Accounts. ({msg})"
        )
    } else if code == 403 {
        format!(
            "Permission denied by GitHub (HTTP 403) — check token scopes / repository access. ({msg})"
        )
    } else if code == 404 {
        format!("Not found on GitHub (HTTP 404) — verify repo access or branch name. ({msg})")
    } else if code == 422 {
        if low.contains("own pull request") {
            format!(
                "GitHub doesn't allow approving or requesting changes on your own pull request. Choose \"Comment\" instead. ({msg})"
            )
        } else {
            format!("GitHub rejected the request (HTTP 422): {msg}")
        }
    } else {
        format!("GitHub API HTTP {code}: {msg}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

impl MergeMethod {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Squash => "squash",
            Self::Rebase => "rebase",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Merge => "Merge commit",
            Self::Squash => "Squash & merge",
            Self::Rebase => "Rebase & merge",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RepoMergeSettings {
    #[serde(default = "default_true")]
    pub allow_merge_commit: bool,
    #[serde(default = "default_true")]
    pub allow_squash_merge: bool,
    #[serde(default = "default_true")]
    pub allow_rebase_merge: bool,
    #[serde(default)]
    pub default_branch: Option<String>,
}

fn default_true() -> bool {
    true
}

impl Default for RepoMergeSettings {
    fn default() -> Self {
        Self {
            allow_merge_commit: true,
            allow_squash_merge: true,
            allow_rebase_merge: true,
            default_branch: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrMergeDetail {
    pub number: u64,
    #[serde(default)]
    pub node_id: String,
    pub mergeable: Option<bool>,
    #[serde(default)]
    pub mergeable_state: Option<String>,
    #[serde(default)]
    pub draft: bool,
    pub head: PrBranchRef,
    pub base: PrBranchRef,
}

pub fn get_repo_merge_settings(
    remote: &GitHubRemote,
    token: Option<&str>,
) -> Result<RepoMergeSettings, String> {
    let url = format!(
        "{}/repos/{}/{}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    serde_json::from_str(&body).map_err(|e| format!("Invalid repo settings response: {e}"))
}

pub fn get_pr_detail(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<PrMergeDetail, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    serde_json::from_str(&body).map_err(|e| format!("Invalid PR detail response: {e}"))
}

pub fn merge_pull_request(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    method: MergeMethod,
    commit_title: &str,
    commit_message: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/merge",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let mut obj = serde_json::json!({ "merge_method": method.as_api_str() });
    if !commit_title.trim().is_empty() {
        obj["commit_title"] = serde_json::Value::String(commit_title.trim().to_string());
    }
    if !commit_message.trim().is_empty() {
        obj["commit_message"] = serde_json::Value::String(commit_message.trim().to_string());
    }
    curl_json("PUT", &url, Some(token), Some(&obj.to_string())).map(|_| ())
}

pub fn update_pr_branch(remote: &GitHubRemote, token: &str, pr_number: u64) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/update-branch",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    curl_json("PUT", &url, Some(token), Some("{}")).map(|_| ())
}

pub fn create_pull_request(
    remote: &GitHubRemote,
    token: &str,
    title: &str,
    body: &str,
    head: &str,
    base: &str,
    draft: bool,
) -> Result<u64, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({
        "title": title.trim(),
        "body": body,
        "head": head.trim(),
        "base": base.trim(),
        "draft": draft,
    })
    .to_string();
    let resp = curl_json("POST", &url, Some(token), Some(&payload))?;
    let v: serde_json::Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
    v.get("number")
        .and_then(|n| n.as_u64())
        .ok_or_else(|| "PR created, missing number in response".to_string())
}

pub fn set_pr_state(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    state: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "state": state }).to_string();
    curl_json("PATCH", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn delete_remote_branch(
    remote: &GitHubRemote,
    token: &str,
    branch: &str,
) -> Result<(), String> {
    let encoded: String = branch
        .trim()
        .split('/')
        .map(encode_url_path_segment)
        .collect::<Vec<_>>()
        .join("/");
    let url = format!(
        "{}/repos/{}/{}/git/refs/heads/{encoded}",
        remote.api_base(),
        encode_url_path_segment(&remote.owner),
        encode_url_path_segment(&remote.repo),
    );
    curl_json("DELETE", &url, Some(token), None).map(|_| ())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrTimelineItem {
    pub author: String,
    pub body: String,
    pub created_at: String,
    pub kind: &'static str, // "comment" | "review"
    pub state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrCommitItem {
    pub sha: String,
    pub short_sha: String,
    pub subject: String,
    pub author: String,
    pub date: String,
}

pub fn list_pr_conversation(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<PrTimelineItem>, String> {
    let mut items = Vec::new();
    let comments_url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/comments?per_page=50",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    if let Ok(body) = curl_json("GET", &comments_url, token, None) {
        if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&body) {
            for v in arr {
                let author = v
                    .pointer("/user/login")
                    .and_then(|x| x.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let text = v
                    .get("body")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let created_at = v
                    .get("created_at")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                items.push(PrTimelineItem {
                    author,
                    body: text,
                    created_at,
                    kind: "comment",
                    state: None,
                });
            }
        }
    }
    let reviews_url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/reviews?per_page=50",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    if let Ok(body) = curl_json("GET", &reviews_url, token, None) {
        if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&body) {
            for v in arr {
                let author = v
                    .pointer("/user/login")
                    .and_then(|x| x.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let text = v
                    .get("body")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let state = v
                    .get("state")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());
                let created_at = v
                    .get("submitted_at")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                if !text.trim().is_empty() || state.as_deref() != Some("COMMENTED") {
                    items.push(PrTimelineItem {
                        author,
                        body: text,
                        created_at,
                        kind: "review",
                        state,
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(items)
}

pub fn post_pr_comment(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/comments",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "body": body.trim() }).to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn edit_pr_comment(
    remote: &GitHubRemote,
    token: &str,
    comment_id: u64,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/comments/{comment_id}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "body": body.trim() }).to_string();
    curl_json("PATCH", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn delete_pr_comment(
    remote: &GitHubRemote,
    token: &str,
    comment_id: u64,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/comments/{comment_id}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    curl_json("DELETE", &url, Some(token), None).map(|_| ())
}

pub fn reply_to_pr_review_comment(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    comment_id: u64,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/comments/{comment_id}/replies",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "body": body.trim() }).to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

/// Computes the GraphQL endpoint URL for github.com, `*.ghe.com`, and GHES hosts.
pub fn graphql_url_for_host(raw_host: &str) -> String {
    let h = normalize_host(raw_host);
    if h.is_empty() || h == "github.com" {
        "https://api.github.com/graphql".to_string()
    } else if h.ends_with(".ghe.com") {
        format!("https://api.{h}/graphql")
    } else {
        format!("https://{h}/api/graphql")
    }
}

/// Builds a parameterized JSON payload for enabling PR auto-merge (no string interpolation).
pub fn build_enable_auto_merge_payload(node_id: &str, merge_method: MergeMethod) -> String {
    let m = match merge_method {
        MergeMethod::Merge => "MERGE",
        MergeMethod::Squash => "SQUASH",
        MergeMethod::Rebase => "REBASE",
    };
    serde_json::json!({
        "query": "mutation($id: ID!, $method: PullRequestMergeMethod!) { enablePullRequestAutoMerge(input: { pullRequestId: $id, mergeMethod: $method }) { pullRequest { number } } }",
        "variables": { "id": node_id.trim(), "method": m }
    })
    .to_string()
}

/// Builds a parameterized JSON payload for resolving/unresolving a PR review thread.
pub fn build_resolve_thread_payload(thread_id: &str, resolved: bool) -> String {
    let query = if resolved {
        "mutation($id: ID!) { resolveReviewThread(input: { threadId: $id }) { thread { isResolved } } }"
    } else {
        "mutation($id: ID!) { unresolveReviewThread(input: { threadId: $id }) { thread { isResolved } } }"
    };
    serde_json::json!({
        "query": query,
        "variables": { "id": thread_id.trim() }
    })
    .to_string()
}

/// Builds a parameterized JSON payload for converting a PR to draft or marking ready.
pub fn build_set_pr_draft_payload(node_id: &str, to_draft: bool) -> String {
    let query = if to_draft {
        "mutation($id: ID!) { convertPullRequestToDraft(input: { pullRequestId: $id }) { pullRequest { isDraft } } }"
    } else {
        "mutation($id: ID!) { markPullRequestReadyForReview(input: { pullRequestId: $id }) { pullRequest { isDraft } } }"
    };
    serde_json::json!({
        "query": query,
        "variables": { "id": node_id.trim() }
    })
    .to_string()
}

pub fn enable_pr_auto_merge(
    remote: &GitHubRemote,
    token: &str,
    node_id: &str,
    merge_method: MergeMethod,
) -> Result<(), String> {
    let graphql_url = graphql_url_for_host(&remote.host);
    let payload = build_enable_auto_merge_payload(node_id, merge_method);
    let resp = curl_json("POST", &graphql_url, Some(token), Some(&payload))?;
    if resp.contains("\"errors\"") {
        return Err(format!(
            "GitHub GraphQL error: {}",
            resp.chars().take(240).collect::<String>()
        ));
    }
    Ok(())
}

pub fn resolve_pr_review_thread(
    remote: &GitHubRemote,
    token: &str,
    thread_id: &str,
    resolved: bool,
) -> Result<(), String> {
    let graphql_url = graphql_url_for_host(&remote.host);
    let payload = build_resolve_thread_payload(thread_id, resolved);
    let resp = curl_json("POST", &graphql_url, Some(token), Some(&payload))?;
    if resp.contains("\"errors\"") {
        return Err(format!(
            "GitHub GraphQL error: {}",
            resp.chars().take(240).collect::<String>()
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SecurityAlert {
    pub number: u64,
    pub severity: String,
    pub package: String,
    pub summary: String,
    pub html_url: String,
}

pub fn parse_dependabot_alerts_json(json: &str) -> Result<Vec<SecurityAlert>, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid alerts JSON: {e}"))?;
    let Some(arr) = val.as_array() else {
        return Ok(Vec::new());
    };
    Ok(arr
        .iter()
        .map(|it| {
            let number = it.get("number").and_then(|v| v.as_u64()).unwrap_or(0);
            let html_url = it
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let adv = it.get("security_advisory");
            let severity = adv
                .and_then(|a| a.get("severity"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            let summary = adv
                .and_then(|a| a.get("summary"))
                .and_then(|v| v.as_str())
                .unwrap_or("Security advisory")
                .to_string();
            let package = it
                .get("dependency")
                .and_then(|d| d.get("package"))
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("dependency")
                .to_string();
            SecurityAlert {
                number,
                severity,
                package,
                summary,
                html_url,
            }
        })
        .collect())
}

pub fn list_dependabot_alerts(
    remote: &GitHubRemote,
    token: Option<&str>,
) -> Result<Vec<SecurityAlert>, String> {
    let url = format!(
        "{}/repos/{}/{}/dependabot/alerts?state=open&per_page=25",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    parse_dependabot_alerts_json(&body)
}

pub fn list_pr_commits(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<PrCommitItem>, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/commits?per_page=50",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let arr: Vec<serde_json::Value> =
        serde_json::from_str(&body).map_err(|e| format!("Invalid PR commits response: {e}"))?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let sha = v
            .get("sha")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let short_sha = sha.chars().take(7).collect();
        let msg = v
            .pointer("/commit/message")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let subject = msg.lines().next().unwrap_or("").to_string();
        let author = v
            .pointer("/author/login")
            .or_else(|| v.pointer("/commit/author/name"))
            .and_then(|x| x.as_str())
            .unwrap_or("unknown")
            .to_string();
        let date = v
            .pointer("/commit/author/date")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        out.push(PrCommitItem {
            sha,
            short_sha,
            subject,
            author,
            date,
        });
    }
    Ok(out)
}

pub fn update_pull_request(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    title: &str,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "title": title.trim(), "body": body }).to_string();
    curl_json("PATCH", &url, Some(token), Some(&payload)).map(|_| ())
}

/// Re-runs only the failed jobs of a GitHub Actions workflow run.
pub fn rerun_failed_actions_jobs(
    remote: &GitHubRemote,
    token: &str,
    run_id: u64,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/actions/runs/{run_id}/rerun-failed-jobs",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    curl_json("POST", &url, Some(token), Some("{}")).map(|_| ())
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    pub id: u64,
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    pub html_url: String,
}

/// Fetches the latest GitHub releases for a repository.
pub fn list_releases(
    remote: &GitHubRemote,
    token: Option<&str>,
) -> Result<Vec<GitHubRelease>, String> {
    let url = format!(
        "{}/repos/{}/{}/releases?per_page=20",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    serde_json::from_str(&body).map_err(|e| format!("Invalid releases response: {e}"))
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubIssueLabel {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubIssue {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub html_url: String,
    pub user: PrUser,
    #[serde(default)]
    pub labels: Vec<GitHubIssueLabel>,
    #[serde(default)]
    pub pull_request: Option<serde_json::Value>,
}

/// Fetches open GitHub issues (excluding pull requests).
pub fn list_issues(remote: &GitHubRemote, token: Option<&str>) -> Result<Vec<GitHubIssue>, String> {
    let url = format!(
        "{}/repos/{}/{}/issues?state=open&per_page=30",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let all: Vec<GitHubIssue> =
        serde_json::from_str(&body).map_err(|e| format!("Invalid issues response: {e}"))?;
    Ok(all
        .into_iter()
        .filter(|i| i.pull_request.is_none())
        .collect())
}

/// Toggles a Pull Request between Draft and Ready for Review using GitHub GraphQL.
pub fn set_pr_draft(
    remote: &GitHubRemote,
    token: &str,
    node_id: &str,
    to_draft: bool,
) -> Result<(), String> {
    if node_id.trim().is_empty() {
        return Err("PR node_id unavailable — click Refresh and try again.".to_string());
    }
    let graphql_url = graphql_url_for_host(&remote.host);
    let payload = build_set_pr_draft_payload(node_id, to_draft);
    let resp = curl_json("POST", &graphql_url, Some(token), Some(&payload))?;
    if resp.contains("\"errors\"") {
        return Err(format!(
            "GitHub GraphQL error: {}",
            resp.chars().take(240).collect::<String>()
        ));
    }
    Ok(())
}

/// Adds an SSH public key to the authenticated user's GitHub (or GHES) account.
pub fn add_ssh_key(host: &str, token: &str, title: &str, public_key: &str) -> Result<(), String> {
    let url = format!("{}/user/keys", api_base_for_host(host));
    let payload = serde_json::json!({
        "title": title.trim(),
        "key": public_key.trim(),
    })
    .to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

/// Detects GitLab, Bitbucket, or Azure DevOps remote URLs (`("gitlab"|"bitbucket"|"azure", host)`).
pub fn detect_other_git_host(url: &str) -> Option<(&'static str, String)> {
    let low = url.trim().to_ascii_lowercase();
    let host = if let Some(rest) = low
        .strip_prefix("https://")
        .or_else(|| low.strip_prefix("http://"))
        .or_else(|| low.strip_prefix("ssh://git@"))
    {
        rest.split('/').next().unwrap_or("").to_string()
    } else if let Some(rest) = low.strip_prefix("git@") {
        rest.split(':').next().unwrap_or("").to_string()
    } else {
        return None;
    };
    if host.contains("gitlab") {
        Some(("gitlab", host))
    } else if host.contains("bitbucket") {
        Some(("bitbucket", host))
    } else if host.contains("dev.azure.com") || host.contains("visualstudio.com") {
        Some(("azure", host))
    } else {
        None
    }
}

/// Builds a web URL for GitLab, Bitbucket, or Azure DevOps (`section`: `"prs"` / `"commits"` / `"repo"`).
pub fn other_host_web_url(
    provider: &str,
    host: &str,
    owner: &str,
    repo: &str,
    section: &str,
) -> String {
    match provider {
        "gitlab" => match section {
            "prs" => format!("https://{host}/{owner}/{repo}/-/merge_requests"),
            "commits" => format!("https://{host}/{owner}/{repo}/-/commits"),
            _ => format!("https://{host}/{owner}/{repo}"),
        },
        "bitbucket" => match section {
            "prs" => format!("https://{host}/{owner}/{repo}/pull-requests"),
            "commits" => format!("https://{host}/{owner}/{repo}/commits"),
            _ => format!("https://{host}/{owner}/{repo}"),
        },
        "azure" => match section {
            "prs" => format!("https://{host}/{owner}/_git/{repo}/pullrequests"),
            "commits" => format!("https://{host}/{owner}/_git/{repo}/commits"),
            _ => format!("https://{host}/{owner}/_git/{repo}"),
        },
        _ => format!("https://{host}/{owner}/{repo}"),
    }
}

pub fn list_pr_reviewers(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<String>, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/requested_reviewers",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid reviewers JSON: {e}"))?;
    Ok(val
        .get("users")
        .and_then(|u| u.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.get("login").and_then(|n| n.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

pub fn list_pr_assignees(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<String>, String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid issue JSON: {e}"))?;
    Ok(val
        .get("assignees")
        .and_then(|u| u.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.get("login").and_then(|n| n.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

pub fn list_pr_labels(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<String>, String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/labels",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid labels JSON: {e}"))?;
    Ok(val
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.get("name").and_then(|n| n.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

#[derive(Debug, Clone)]
pub struct PrCheckRun {
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub html_url: String,
}

pub fn parse_check_runs_json(json: &str) -> Result<Vec<PrCheckRun>, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid check-runs JSON: {e}"))?;
    let Some(arr) = val.get("check_runs").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    Ok(arr
        .iter()
        .map(|it| PrCheckRun {
            name: it
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("check")
                .to_string(),
            status: it
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            conclusion: it
                .get("conclusion")
                .and_then(|v| v.as_str())
                .unwrap_or("pending")
                .to_string(),
            html_url: it
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect())
}

pub fn list_pr_checks(
    remote: &GitHubRemote,
    token: Option<&str>,
    sha: &str,
) -> Result<Vec<PrCheckRun>, String> {
    let url = format!(
        "{}/repos/{}/{}/commits/{}/check-runs?per_page=30",
        remote.api_base(),
        remote.owner,
        remote.repo,
        sha.trim()
    );
    let body = curl_json("GET", &url, token, None)?;
    parse_check_runs_json(&body)
}

pub fn get_repo_default_branch(
    remote: &GitHubRemote,
    token: Option<&str>,
) -> Result<String, String> {
    let url = format!(
        "{}/repos/{}/{}",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid repo JSON: {e}"))?;
    Ok(val
        .get("default_branch")
        .and_then(|v| v.as_str())
        .unwrap_or("main")
        .to_string())
}

pub fn add_pr_labels(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    labels: &[String],
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/labels",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "labels": labels }).to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn remove_pr_label(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    label: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/labels/{}",
        remote.api_base(),
        encode_url_path_segment(&remote.owner),
        encode_url_path_segment(&remote.repo),
        encode_url_path_segment(label.trim()),
    );
    curl_json("DELETE", &url, Some(token), None).map(|_| ())
}

pub fn request_pr_reviewers(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    reviewers: &[String],
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/requested_reviewers",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "reviewers": reviewers }).to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn add_pr_assignees(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    assignees: &[String],
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{pr_number}/assignees",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({ "assignees": assignees }).to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

#[derive(Debug, Clone)]
pub struct PrReviewComment {
    pub id: u64,
    pub path: String,
    pub line: u32,
    pub author: String,
    pub body: String,
}

pub fn parse_pr_review_comments_json(json: &str) -> Result<Vec<PrReviewComment>, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid review comments: {e}"))?;
    let Some(arr) = val.as_array() else {
        return Ok(Vec::new());
    };
    Ok(arr
        .iter()
        .map(|it| PrReviewComment {
            id: it.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
            path: it
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            line: it
                .get("line")
                .or_else(|| it.get("original_line"))
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as u32,
            author: it
                .get("user")
                .and_then(|u| u.get("login"))
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            body: it
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect())
}

pub fn list_pr_review_comments(
    remote: &GitHubRemote,
    token: Option<&str>,
    pr_number: u64,
) -> Result<Vec<PrReviewComment>, String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/comments?per_page=100",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let body = curl_json("GET", &url, token, None)?;
    parse_pr_review_comments_json(&body)
}

pub fn post_pr_inline_comment(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    commit_id: &str,
    path: &str,
    line: u32,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/comments",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({
        "body": body.trim(),
        "commit_id": commit_id.trim(),
        "path": path.trim(),
        "line": line,
        "side": "RIGHT",
    })
    .to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

pub fn post_pr_multiline_comment(
    remote: &GitHubRemote,
    token: &str,
    pr_number: u64,
    commit_id: &str,
    path: &str,
    start_line: u32,
    line: u32,
    body: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{pr_number}/comments",
        remote.api_base(),
        remote.owner,
        remote.repo
    );
    let payload = serde_json::json!({
        "body": body.trim(),
        "commit_id": commit_id.trim(),
        "path": path.trim(),
        "start_line": start_line,
        "start_side": "RIGHT",
        "line": line,
        "side": "RIGHT",
    })
    .to_string();
    curl_json("POST", &url, Some(token), Some(&payload)).map(|_| ())
}

#[derive(Debug, Clone)]
pub struct GitHubNotificationItem {
    pub id: String,
    pub reason: String,
    pub title: String,
    pub repo: String,
}

pub fn parse_notifications_json(json: &str) -> Result<Vec<GitHubNotificationItem>, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid notifications JSON: {e}"))?;
    let Some(arr) = val.as_array() else {
        return Ok(Vec::new());
    };
    Ok(arr
        .iter()
        .map(|it| GitHubNotificationItem {
            id: it
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            reason: it
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            title: it
                .get("subject")
                .and_then(|s| s.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            repo: it
                .get("repository")
                .and_then(|r| r.get("full_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect())
}

pub fn list_user_notifications(
    host: &str,
    token: &str,
) -> Result<Vec<GitHubNotificationItem>, String> {
    let url = format!("{}/notifications?per_page=20", api_base_for_host(host));
    let body = curl_json("GET", &url, Some(token), None)?;
    parse_notifications_json(&body)
}

/// Parses a GitHub PR file `patch` string into `oxide_core::models::FileDiff` so the
/// exact same virtualized syntax-highlighted diff renderer can display PR file diffs.
pub fn parse_pr_patch_to_diff(filename: &str, patch: &str) -> crate::models::FileDiff {
    use crate::models::{DiffLine, DiffLineKind, FileDiff};
    let mut lines = Vec::new();
    let mut old_ln = 0u32;
    let mut new_ln = 0u32;
    let mut adds = 0usize;
    let mut dels = 0usize;

    for raw in patch.lines() {
        if raw.starts_with("@@ ") {
            if let Some(rest) = raw.strip_prefix("@@ -") {
                if let Some((op, after)) = rest.split_once(" +") {
                    old_ln = op
                        .split(',')
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(1);
                    new_ln = after
                        .split_whitespace()
                        .next()
                        .and_then(|np| np.split(',').next())
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(1);
                }
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old_line: old_ln,
                new_line: new_ln,
                text: raw.to_string(),
            });
        } else if let Some(txt) = raw.strip_prefix('+') {
            adds += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old_line: 0,
                new_line: new_ln,
                text: txt.to_string(),
            });
            new_ln += 1;
        } else if let Some(txt) = raw.strip_prefix('-') {
            dels += 1;
            lines.push(DiffLine {
                kind: DiffLineKind::Delete,
                old_line: old_ln,
                new_line: 0,
                text: txt.to_string(),
            });
            old_ln += 1;
        } else if let Some(txt) = raw.strip_prefix('\\') {
            lines.push(DiffLine {
                kind: DiffLineKind::Note,
                old_line: 0,
                new_line: 0,
                text: txt.trim().to_string(),
            });
        } else {
            let txt = raw.strip_prefix(' ').unwrap_or(raw);
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: old_ln,
                new_line: new_ln,
                text: txt.to_string(),
            });
            old_ln += 1;
            new_ln += 1;
        }
    }

    FileDiff {
        path: filename.to_string(),
        lines,
        additions: adds,
        deletions: dels,
        is_binary: false,
        backend: "github-patch",
        elapsed_ms: 0.0,
    }
}

pub fn parse_latest_release_tag(json: &str) -> Option<(String, String)> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag = val.get("tag_name")?.as_str()?.trim().to_string();
    let url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if tag.is_empty() {
        None
    } else {
        Some((tag, url))
    }
}

/// Checks GitHub Releases API for a newer version tag than `current_tag` (read-only, graceful on error).
pub fn check_latest_release(
    owner_repo: &str,
    current_tag: &str,
) -> Result<Option<(String, String)>, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        owner_repo.trim()
    );
    let body = curl_json("GET", &url, None, None)?;
    if let Some((tag, html_url)) = parse_latest_release_tag(&body) {
        if tag.trim_start_matches('v') != current_tag.trim_start_matches('v') {
            return Ok(Some((tag, html_url)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_latest_release_tag() {
        let j =
            r#"{"tag_name":"v1.0.1","html_url":"https://github.com/org/app/releases/tag/v1.0.1"}"#;
        let (t, u) = parse_latest_release_tag(j).expect("release");
        assert_eq!(t, "v1.0.1");
        assert!(u.contains("/releases/tag/v1.0.1"));
        assert!(parse_latest_release_tag("{}").is_none());
    }

    #[test]
    fn friendly_rate_limit_and_permission_errors() {
        assert!(friendly_http_error(403, "API rate limit exceeded").contains("rate limit reached"));
        assert!(friendly_http_error(429, "too many").contains("rate limit reached"));
        assert!(friendly_http_error(401, "Bad credentials").contains("authentication required"));
        assert!(friendly_http_error(403, "Resource not accessible").contains("Permission denied"));
    }

    #[test]
    fn parses_other_git_hosts() {
        assert_eq!(
            super::detect_other_git_host("https://gitlab.com/org/app.git"),
            Some(("gitlab", "gitlab.com".to_string()))
        );
        assert_eq!(
            super::detect_other_git_host("git@bitbucket.org:team/repo.git"),
            Some(("bitbucket", "bitbucket.org".to_string()))
        );
        assert_eq!(
            super::detect_other_git_host("https://dev.azure.com/org/proj/_git/repo"),
            Some(("azure", "dev.azure.com".to_string()))
        );
        assert_eq!(
            super::detect_other_git_host("https://github.com/org/repo.git"),
            None
        );
        assert_eq!(
            super::other_host_web_url("gitlab", "gitlab.com", "org", "app", "prs"),
            "https://gitlab.com/org/app/-/merge_requests"
        );
        assert_eq!(
            super::other_host_web_url("bitbucket", "bitbucket.org", "team", "repo", "commits"),
            "https://bitbucket.org/team/repo/commits"
        );
        assert_eq!(
            super::other_host_web_url("azure", "dev.azure.com", "org/proj", "repo", "prs"),
            "https://dev.azure.com/org/proj/_git/repo/pullrequests"
        );
    }

    #[test]
    fn parses_check_runs_json() {
        let sample = r#"{"check_runs":[{"name":"ci-build","status":"completed","conclusion":"success","html_url":"https://github.com/o/r/runs/1"}]}"#;
        let runs = super::parse_check_runs_json(sample).expect("parse checks");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].name, "ci-build");
        assert_eq!(runs[0].conclusion, "success");
    }

    #[test]
    fn parses_notifications_and_review_comments_json() {
        let notif = r#"[{"id":"1","reason":"review_requested","subject":{"title":"Fix bug"},"repository":{"full_name":"org/app"}}]"#;
        let ns = super::parse_notifications_json(notif).expect("parse notif");
        assert_eq!(ns.len(), 1);
        assert_eq!(ns[0].reason, "review_requested");

        let rc =
            r#"[{"id":9,"path":"src/lib.rs","line":14,"user":{"login":"alice"},"body":"nit"}]"#;
        let rcs = super::parse_pr_review_comments_json(rc).expect("parse rc");
        assert_eq!(rcs.len(), 1);
        assert_eq!(rcs[0].author, "alice");
        assert_eq!(rcs[0].line, 14);
    }

    #[test]
    fn parses_dependabot_alert_json() {
        let sample = r#"[{"number":7,"html_url":"https://github.com/o/r/security/dependabot/7","security_advisory":{"severity":"high","summary":"Prototype pollution"},"dependency":{"package":{"name":"lodash"}}}]"#;
        let alerts = super::parse_dependabot_alerts_json(sample).expect("parse alerts");
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].number, 7);
        assert_eq!(alerts[0].severity, "high");
        assert_eq!(alerts[0].package, "lodash");
    }

    #[test]
    fn parses_pr_patch_into_file_diff() {
        let p = "@@ -10,2 +10,3 @@\n fn a() {\n-let x = 1;\n+let x = 2;\n+let y = 3;\n }";
        let d = parse_pr_patch_to_diff("src/lib.rs", p);
        assert_eq!(d.additions, 2);
        assert_eq!(d.deletions, 1);
        assert_eq!(d.lines[1].old_line, 10);
        assert_eq!(d.lines[2].old_line, 11);
        assert_eq!(d.lines[3].new_line, 11);
        assert_eq!(d.lines[4].new_line, 12);
    }

    #[test]
    fn parses_github_422_errors_array() {
        let s1 = r#"{"message":"Unprocessable Entity","errors":["Review Can not request changes on your own pull request"]}"#;
        let parsed1 = super::parse_github_error_body(s1);
        assert!(parsed1.contains("own pull request"), "got: {parsed1}");
        let friendly = super::friendly_http_error(422, &parsed1);
        assert!(friendly.contains("Comment"), "got: {friendly}");

        let s2 = r#"{"message":"Validation Failed","errors":[{"resource":"PullRequestReview","field":"body","code":"missing_field"}]}"#;
        let parsed2 = super::parse_github_error_body(s2);
        assert!(parsed2.contains("body: missing_field"), "got: {parsed2}");
    }

    #[test]
    fn compares_prerelease_and_stable_semver_tags() {
        assert!(
            super::parse_semver_key("v1.0.0-beta.3") > super::parse_semver_key("v1.0.0-beta.2")
        );
        assert!(super::parse_semver_key("v1.0.0") > super::parse_semver_key("v1.0.0-beta.9"));
        assert!(super::parse_semver_key("v1.0.1-beta.1") > super::parse_semver_key("v1.0.0"));
    }
}
