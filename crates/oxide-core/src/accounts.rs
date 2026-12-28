use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Metadata for a configured Git / GitHub account.
/// Secrets live strictly in Windows Credential Manager (never in JSON).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitAccount {
    pub id: String,
    pub label: String,
    pub host: String,
    pub git_name: String,
    pub git_email: String,
    pub github_login: Option<String>,
    pub has_token: bool,
    pub is_gh_cli: bool,
    #[serde(default)]
    pub is_gcm: bool,
}

impl GitAccount {
    pub fn display_handle(&self) -> String {
        if let Some(ref login) = self.github_login {
            format!("@{login}")
        } else if !self.git_name.is_empty() {
            self.git_name.clone()
        } else if !self.git_email.is_empty() {
            self.git_email.clone()
        } else {
            self.label.clone()
        }
    }

    pub fn initials(&self) -> String {
        let src = if !self.git_name.trim().is_empty() {
            self.git_name.as_str()
        } else if let Some(ref login) = self.github_login {
            login.as_str()
        } else {
            self.label.as_str()
        };
        let mut s = String::new();
        for part in src.split_whitespace().take(2) {
            if let Some(c) = part.chars().next() {
                s.push(c.to_ascii_uppercase());
            }
        }
        if s.is_empty() {
            s.push('?');
        }
        s
    }

    pub fn normalized_host(&self) -> String {
        crate::github::normalize_host(&self.host)
    }

    pub fn api_base(&self) -> String {
        crate::github::api_base_for_host(&self.host)
    }
}

#[derive(Debug, Clone, Default)]
pub struct DetectedIdentity {
    pub global_name: String,
    pub global_email: String,
    pub local_name: String,
    pub local_email: String,
    pub gh_accounts: Vec<(String, String)>,
    pub gcm_accounts: Vec<(String, String)>,
}

fn run_capture(program: &str, args: &[&str], cwd: Option<&Path>) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn parse_gcm_account_list(output: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in output.lines() {
        let s = line.trim();
        if s.is_empty()
            || s.starts_with("warning:")
            || s.starts_with("fatal:")
            || s.starts_with("error:")
            || s.contains(' ')
        {
            continue;
        }
        if !out.iter().any(|x: &String| x.eq_ignore_ascii_case(s)) {
            out.push(s.to_string());
        }
    }
    out
}

pub fn list_gcm_accounts(host: &str) -> Vec<String> {
    let clean = crate::github::normalize_host(host);
    let url = if clean.is_empty() || clean == "github.com" {
        "https://github.com".to_string()
    } else {
        format!("https://{clean}")
    };
    let mut cmd = Command::new("git");
    cmd.args([
        "credential-manager",
        "github",
        "list",
        "--url",
        &url,
        "--no-ui",
    ])
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("GCM_INTERACTIVE", "never")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => {
            parse_gcm_account_list(&String::from_utf8_lossy(&out.stdout))
        }
        _ => Vec::new(),
    }
}

/// Zero-PAT automatic OAuth browser sign-in via Git Credential Manager.
pub fn gcm_browser_login(host: &str) -> Result<Vec<String>, String> {
    let clean = crate::github::normalize_host(host);
    let url = if clean.is_empty() || clean == "github.com" {
        "https://github.com".to_string()
    } else {
        format!("https://{clean}")
    };
    let mut cmd = Command::new("git");
    cmd.args([
        "credential-manager",
        "github",
        "login",
        "--url",
        &url,
        "--browser",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed starting Git Credential Manager browser login: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            "Browser sign-in was cancelled or failed".to_string()
        } else {
            msg
        });
    }
    Ok(list_gcm_accounts(&clean))
}

/// Builds a `git credential fill` stdin request, rejecting embedded newlines/NUL/control chars.
pub fn format_credential_fill_query(host: &str, username: &str) -> Option<String> {
    let clean_host = crate::github::normalize_host(host);
    let clean_user = username.trim();
    if clean_host.is_empty()
        || clean_user.is_empty()
        || clean_host
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
        || clean_user.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some(format!(
        "protocol=https\nhost={clean_host}\nusername={clean_user}\n\n"
    ))
}

pub fn read_gcm_token(host: &str, username: &str) -> Option<String> {
    use std::io::Write;
    let query = format_credential_fill_query(host, username)?;
    let mut cmd = Command::new("git");
    cmd.args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd.spawn().ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(query.as_bytes());
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(pw) = line.strip_prefix("password=") {
            let trimmed = pw.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn detect_system_identities(repo: Option<&Path>, extra_host: Option<&str>) -> DetectedIdentity {
    let global_name =
        run_capture("git", &["config", "--global", "user.name"], None).unwrap_or_default();
    let global_email =
        run_capture("git", &["config", "--global", "user.email"], None).unwrap_or_default();
    let (local_name, local_email) = if let Some(r) = repo {
        (
            run_capture("git", &["config", "--local", "user.name"], Some(r)).unwrap_or_default(),
            run_capture("git", &["config", "--local", "user.email"], Some(r)).unwrap_or_default(),
        )
    } else {
        (String::new(), String::new())
    };

    let mut gh_accounts = Vec::new();
    let mut gh_cmd = Command::new("gh");
    gh_cmd
        .args(["auth", "status"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    gh_cmd.creation_flags(CREATE_NO_WINDOW);
    if let Ok(out) = gh_cmd.output() {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let mut current_host = "github.com".to_string();
        for line in combined.lines() {
            let t = line.trim();
            if !t.starts_with('✓')
                && !t.starts_with('-')
                && !t.starts_with('X')
                && t.contains('.')
                && !t.contains(' ')
            {
                current_host = t.to_string();
            }
            if let Some(idx) = t.find("account ") {
                let login = t[idx + 8..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !login.is_empty() {
                    gh_accounts.push((current_host.clone(), login));
                }
            }
        }
    }

    let mut gcm_accounts = Vec::new();
    let mut hosts = vec!["github.com".to_string()];
    if let Some(h) = extra_host {
        let n = crate::github::normalize_host(h);
        if !n.is_empty() && !hosts.contains(&n) {
            hosts.push(n);
        }
    }
    for h in hosts {
        for login in list_gcm_accounts(&h) {
            gcm_accounts.push((h.clone(), login));
        }
    }

    DetectedIdentity {
        global_name,
        global_email,
        local_name,
        local_email,
        gh_accounts,
        gcm_accounts,
    }
}

pub fn get_token_for_account(account: &GitAccount) -> Option<String> {
    if account.is_gcm {
        let login = account.github_login.as_deref()?;
        return read_gcm_token(&account.host, login);
    }
    if account.is_gh_cli {
        let host = crate::github::normalize_host(&account.host);
        let user = account.github_login.as_deref().unwrap_or("").trim();
        if host.is_empty() || host.starts_with('-') || user.starts_with('-') {
            return None;
        }
        return run_capture(
            "gh",
            &["auth", "token", "--hostname", &host, "--user", user],
            None,
        )
        .filter(|s| !s.is_empty());
    }
    cred_read(&account.id)
}

pub fn store_token(account_id: &str, token: &str) -> Result<(), String> {
    cred_write(account_id, token)
}

pub fn delete_token(account_id: &str) {
    let _ = cred_delete(account_id);
}

fn cred_target(account_id: &str) -> String {
    format!("OxideGit/account/{account_id}")
}

/// Best-effort volatile zeroization for temporary secret byte buffers (SEC-17).
pub fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Best-effort volatile zeroization for temporary secret strings (SEC-17).
pub fn zeroize_string(s: &mut String) {
    // SAFETY: zero bytes are valid UTF-8.
    unsafe { zeroize_bytes(s.as_bytes_mut()) };
    s.clear();
}

#[cfg(target_os = "windows")]
mod win_cred {
    use std::ffi::c_void;
    use std::ptr;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

    #[repr(C)]
    #[allow(non_snake_case, clippy::upper_case_acronyms)]
    struct FILETIME {
        dwLowDateTime: u32,
        dwHighDateTime: u32,
    }

    #[repr(C)]
    #[allow(non_snake_case, clippy::upper_case_acronyms)]
    struct CREDENTIALW {
        Flags: u32,
        Type: u32,
        TargetName: *mut u16,
        Comment: *mut u16,
        LastWritten: FILETIME,
        CredentialBlobSize: u32,
        CredentialBlob: *mut u8,
        Persist: u32,
        AttributeCount: u32,
        Attributes: *mut c_void,
        TargetAlias: *mut u16,
        UserName: *mut u16,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn CredWriteW(credential: *const CREDENTIALW, flags: u32) -> i32;
        fn CredReadW(
            target_name: *const u16,
            cred_type: u32,
            flags: u32,
            credential: *mut *mut CREDENTIALW,
        ) -> i32;
        fn CredDeleteW(target_name: *const u16, cred_type: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn write(target: &str, secret: &str) -> Result<(), String> {
        let mut target_w = to_wide(target);
        let mut user_w = to_wide("oxide-git");
        let mut bytes_copy = secret.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target_w.as_mut_ptr(),
            Comment: ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: bytes_copy.len() as u32,
            CredentialBlob: bytes_copy.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: ptr::null_mut(),
            TargetAlias: ptr::null_mut(),
            UserName: user_w.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&cred, 0) } != 0;
        super::zeroize_bytes(&mut bytes_copy);
        if ok {
            Ok(())
        } else {
            let err = std::io::Error::last_os_error();
            Err(format!(
                "Windows Credential Manager rejected saving the token ({err})"
            ))
        }
    }

    pub fn read(target: &str) -> Option<String> {
        let target_w = to_wide(target);
        let mut cred_ptr: *mut CREDENTIALW = ptr::null_mut();
        if unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) } == 0
            || cred_ptr.is_null()
        {
            return None;
        }
        let result = unsafe {
            let cred = &*cred_ptr;
            if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                None
            } else {
                let slice = std::slice::from_raw_parts(
                    cred.CredentialBlob,
                    cred.CredentialBlobSize as usize,
                );
                String::from_utf8(slice.to_vec()).ok()
            }
        };
        unsafe { CredFree(cred_ptr as *mut c_void) };
        result
    }

    pub fn delete(target: &str) -> Result<(), String> {
        let target_w = to_wide(target);
        if unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            Ok(())
        } else {
            Err("Failed to delete credential".to_string())
        }
    }
}

fn cred_write(id: &str, tok: &str) -> Result<(), String> {
    save_named_secret(&cred_target(id), tok)
}

/// Stores an arbitrary secret in Windows Credential Manager under `target`.
pub fn save_named_secret(target: &str, secret: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_cred::write(target, secret)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (target, secret);
        Err("OS credential storage is Windows-only right now".to_string())
    }
}

/// Reads a secret from Windows Credential Manager under `target`.
pub fn read_named_secret(target: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        win_cred::read(target)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
        None
    }
}

/// Deletes a secret from Windows Credential Manager under `target`.
pub fn delete_named_secret(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_cred::delete(target)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
        Err("OS credential storage is Windows-only right now".to_string())
    }
}

fn cred_read(id: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        win_cred::read(&cred_target(id))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = id;
        None
    }
}

fn cred_delete(id: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_cred::delete(&cred_target(id))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = id;
        Ok(())
    }
}
