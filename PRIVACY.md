# OxideGit Privacy Statement

- **Zero Telemetry**: OxideGit collects **no** analytics, usage tracking, or crash reports by default.
- **Local-First**: All repository operations run locally using `gix` and your installed `git` CLI.
- **Credential Storage**: GitHub OAuth and tokens are stored via Windows Credential Manager / Git Credential Manager — never written in plaintext to `config.json`.
- **Redacted Diagnostics**: `Tools ▾ → Report a problem…` passes output through secret redaction (`Bearer`, `ghp_`, `github_pat_`) and excludes local repository paths before copying to your clipboard.
- **Network Requests**: Outbound calls occur only when you interact with a Git remote or GitHub API (or enable auto-fetch).
