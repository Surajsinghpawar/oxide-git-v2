# Distribution & Code-Signing Guide — OxideGit

## 1. Automated GitHub Releases

Every push of a semantic version tag (`v*`, e.g. `v1.2.0` or `v1.3.0-beta.1`) automatically triggers [.github/workflows/release.yml](../.github/workflows/release.yml):

1. Builds `oxide-app` with `--release` on `windows-latest`.
2. Stages `OxideGit.v1.exe` and runs `scripts/package_portable.ps1` to generate:
   - `OxideGit-<tag>-win64.zip`
   - `OxideGit-<tag>-win64.zip.sha256`
3. Verifies the SHA-256 digest before continuing.
4. Builds `dist/OxideGit-<ver>-setup.exe` with Inno Setup (`scripts/OxideGit.iss`) when `iscc.exe` is available (and Authenticode-signs both installer and uninstaller when signing secrets are set).
5. Publishes the GitHub Release (marks pre-release automatically when the tag contains `-`).

## 2. Authenticode Code Signing (Optional — removes SmartScreen warning)

Add two repository secrets under **Settings → Secrets and variables → Actions**:

- `SIGN_CERT_BASE64`: base64-encoded `.pfx` code-signing certificate:
  ```powershell
  [Convert]::ToBase64String([IO.File]::ReadAllBytes("codesign.pfx")) | Set-Clipboard
  ```
- `SIGN_CERT_PASSWORD`: password for the `.pfx` certificate.

`release.yml` detects both automatically and passes `/DSIGN_TOOL=...` to `iscc.exe`.

## 3. Publishing to Scoop

1. Create a public GitHub repo named `scoop-oxidegit`.
2. Copy `packaging/oxidegit.json` into `bucket/oxidegit.json` and push.
3. Users install and update with:
   ```powershell
   scoop bucket add oxidegit https://github.com/Surajsinghpawar/scoop-oxidegit
   scoop install oxidegit
   scoop update oxidegit
   ```

## 4. Submitting to WinGet (`microsoft/winget-pkgs`)

1. Fork `https://github.com/microsoft/winget-pkgs`.
2. Copy `packaging/winget/SurajSinghPawar.OxideGit.yaml` to:
   `manifests/s/SurajSinghPawar/OxideGit/<version>/SurajSinghPawar.OxideGit.yaml`
3. Validate with `winget validate --manifest <folder>` (requires Windows App Installer).
4. Open a PR against `microsoft/winget-pkgs`.

## 5. Manual Security Verification

- **Diff Parser Fuzzing (WSL / Linux):**
  ```bash
  # Install Rust + cargo-fuzz in Ubuntu WSL once, then run:
  ./scripts/fuzz_diff_wsl.sh
  ```
- **Windows Sandbox Hostile-Filename Launch Test:**
  See [windows-sandbox-hostile-test.md](windows-sandbox-hostile-test.md) and launch `scripts/hostile_launch_sandbox.wsb` on a host with Windows Sandbox enabled.
