//! Verified self-updater helpers for OxideGit (pure Rust, zero external crypto deps).
//!
//! All APIs use typed [`OxideResult`] (`OxideError`) so callers get actionable errors.

use crate::error::{OxideError, OxideResult};
use std::path::{Path, PathBuf};

/// Metadata for an available OxideGit release asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAsset {
    pub tag: String,
    pub html_url: String,
    pub zip_url: String,
    pub sha256_url: String,
    pub is_prerelease: bool,
}

/// Computes lowercase hex SHA-256 (FIPS 180-4) using pure Rust with zero dependencies.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut buf = Vec::with_capacity(data.len() + 72);
    buf.extend_from_slice(data);
    buf.push(0x80);
    while (buf.len() % 64) != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in buf.as_chunks::<64>().0 {
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

/// Parses the expected hex digest from a `.sha256` file (`<hex>  <filename>` or `<hex>`).
pub fn parse_sha256_file(contents: &str) -> OxideResult<String> {
    let tok = contents
        .split_whitespace()
        .next()
        .ok_or_else(|| OxideError::InvalidInput("Empty .sha256 checksum file".into()))?;
    if tok.len() != 64 || !tok.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(OxideError::InvalidInput(format!(
            "Invalid SHA-256 digest format: '{tok}'"
        )));
    }
    Ok(tok.to_ascii_lowercase())
}

/// Verifies `data` matches the expected SHA-256 checksum file contents.
pub fn verify_sha256(data: &[u8], sha256_file_contents: &str) -> OxideResult<()> {
    let expected = parse_sha256_file(sha256_file_contents)?;
    let actual = sha256_hex(data);
    if actual != expected {
        return Err(OxideError::InvalidInput(format!(
            "SHA-256 verification failed: expected {expected}, got {actual}"
        )));
    }
    Ok(())
}

/// Resolves the newest downloadable release zip + `.sha256` asset from GitHub Releases JSON.
pub fn select_update_asset(
    releases_json: &str,
    current_tag: &str,
    include_prerelease: bool,
) -> OxideResult<Option<UpdateAsset>> {
    let arr: Vec<serde_json::Value> = serde_json::from_str(releases_json)
        .map_err(|e| OxideError::Network(format!("Invalid releases JSON: {e}")))?;
    let cur = crate::github::parse_semver_key(current_tag);
    for rel in arr {
        let is_pre = rel
            .get("prerelease")
            .and_then(|b| b.as_bool())
            .unwrap_or(false);
        let is_draft = rel.get("draft").and_then(|b| b.as_bool()).unwrap_or(false);
        if is_draft || (is_pre && !include_prerelease) {
            continue;
        }
        let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
        if tag.is_empty() || crate::github::parse_semver_key(tag) <= cur {
            continue;
        }
        let html_url = rel
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let assets = rel
            .get("assets")
            .and_then(|a| a.as_array())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut zip_url = None;
        let mut sha_url = None;
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let dl = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !dl.starts_with("https://") {
                continue;
            }
            if name.ends_with("-win64.zip") {
                zip_url = Some(dl.to_string());
            } else if name.ends_with("-win64.zip.sha256") {
                sha_url = Some(dl.to_string());
            }
        }
        if let (Some(zip_url), Some(sha256_url)) = (zip_url, sha_url) {
            return Ok(Some(UpdateAsset {
                tag: tag.to_string(),
                html_url,
                zip_url,
                sha256_url,
                is_prerelease: is_pre,
            }));
        }
    }
    Ok(None)
}

/// Builds a safe PowerShell script that waits for `pid` to exit, replaces `target_exe` with
/// `staged_exe`, cleans up `stage_dir`, and relaunches OxideGit. All paths pass via env vars.
pub fn swap_script_contents() -> &'static str {
    concat!(
        "$ErrorActionPreference = 'Stop'\n",
        "$pidToWait = [int]$env:OXIDE_UPDATE_PID\n",
        "while (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 150 }\n",
        "Copy-Item -LiteralPath $env:OXIDE_UPDATE_NEW -Destination $env:OXIDE_UPDATE_TARGET -Force\n",
        "Start-Process -FilePath $env:OXIDE_UPDATE_TARGET\n",
        "Remove-Item -LiteralPath $env:OXIDE_UPDATE_STAGE -Recurse -Force -ErrorAction SilentlyContinue\n",
    )
}

fn hidden_cmd(program: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Downloads a URL to `dest` via `curl.exe` enforcing HTTPS-only (`--proto =https`) and bounded redirects.
fn download_https(url: &str, dest: &Path) -> OxideResult<()> {
    if !url.starts_with("https://") {
        return Err(OxideError::InvalidInput(
            "Update downloads must use https://".into(),
        ));
    }
    let out = hidden_cmd("curl.exe")
        .args([
            "-sSL",
            "--fail",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            "-o",
            &dest.to_string_lossy(),
            "--",
            url,
        ])
        .output()
        .map_err(|e| OxideError::Network(format!("Failed running curl.exe: {e}")))?;
    if !out.status.success() {
        return Err(OxideError::Network(format!(
            "Download failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// Stages, verifies SHA-256, extracts, and launches the atomic swap helper for `asset`.
/// Returns the staged directory path on success (caller should then exit the running process).
pub fn download_verify_and_stage_update(
    asset: &UpdateAsset,
    current_exe: &Path,
) -> OxideResult<PathBuf> {
    let stage = std::env::temp_dir().join(format!(
        "oxide-update-{}-{}",
        std::process::id(),
        asset.tag.replace(
            |c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-',
            "_"
        )
    ));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;

    let zip_path = stage.join("update.zip");
    let sha_path = stage.join("update.zip.sha256");
    download_https(&asset.zip_url, &zip_path)?;
    download_https(&asset.sha256_url, &sha_path)?;

    let zip_bytes = std::fs::read(&zip_path)?;
    let sha_text = std::fs::read_to_string(&sha_path)?;
    verify_sha256(&zip_bytes, &sha_text)?;

    let extract_dir = stage.join("extracted");
    std::fs::create_dir_all(&extract_dir)?;
    let expand = hidden_cmd("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Expand-Archive -LiteralPath $env:OXIDE_UPD_ZIP -DestinationPath $env:OXIDE_UPD_OUT -Force",
        ])
        .env("OXIDE_UPD_ZIP", &zip_path)
        .env("OXIDE_UPD_OUT", &extract_dir)
        .output()
        .map_err(|e| OxideError::Io(format!("Failed extracting update archive: {e}")))?;
    if !expand.status.success() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(OxideError::Io(format!(
            "Failed extracting update: {}",
            String::from_utf8_lossy(&expand.stderr).trim()
        )));
    }

    let new_exe = extract_dir.join("OxideGit.v1.exe");
    if !new_exe.is_file() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(OxideError::NotFound(
            "Update archive did not contain OxideGit.v1.exe".into(),
        ));
    }

    let script_path = stage.join("apply_update.ps1");
    std::fs::write(&script_path, swap_script_contents())?;
    hidden_cmd("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .env("OXIDE_UPDATE_PID", std::process::id().to_string())
        .env("OXIDE_UPDATE_NEW", &new_exe)
        .env("OXIDE_UPDATE_TARGET", current_exe)
        .env("OXIDE_UPDATE_STAGE", &stage)
        .spawn()
        .map_err(|e| OxideError::Io(format!("Failed launching update swap script: {e}")))?;

    Ok(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_sha256_rejects_mismatch_and_bad_format() {
        let good = format!("{}  OxideGit-v1.1.0-win64.zip\n", sha256_hex(b"hello"));
        assert!(verify_sha256(b"hello", &good).is_ok());
        assert!(verify_sha256(b"tampered", &good).is_err());
        assert!(verify_sha256(b"hello", "not-a-hash  file.zip").is_err());
    }

    #[test]
    fn selects_newer_stable_release_with_verified_assets() {
        let sample = r#"[
            {"tag_name":"v1.2.0-beta.1","prerelease":true,"draft":false,"html_url":"https://github.com/o/r/releases/tag/v1.2.0-beta.1","assets":[]},
            {"tag_name":"v1.1.1","prerelease":false,"draft":false,"html_url":"https://github.com/o/r/releases/tag/v1.1.1","assets":[
                {"name":"OxideGit-v1.1.1-win64.zip","browser_download_url":"https://github.com/o/r/releases/download/v1.1.1/OxideGit-v1.1.1-win64.zip"},
                {"name":"OxideGit-v1.1.1-win64.zip.sha256","browser_download_url":"https://github.com/o/r/releases/download/v1.1.1/OxideGit-v1.1.1-win64.zip.sha256"}
            ]}
        ]"#;
        let picked = select_update_asset(sample, "v1.1.0", false)
            .expect("parse")
            .expect("update found");
        assert_eq!(picked.tag, "v1.1.1");
        assert!(!picked.is_prerelease);
        assert!(picked.zip_url.starts_with("https://"));
    }

    #[test]
    fn swap_script_uses_env_vars_not_interpolation() {
        let s = swap_script_contents();
        assert!(s.contains("$env:OXIDE_UPDATE_NEW"));
        assert!(s.contains("$env:OXIDE_UPDATE_TARGET"));
        assert!(s.contains("$env:OXIDE_UPDATE_PID"));
    }
}
