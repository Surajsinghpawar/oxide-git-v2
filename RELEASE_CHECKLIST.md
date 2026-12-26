# OxideGit `v1.0.0` Release Checklist

## Build & Quality Gates
- [x] `oxide-core` unit tests passing (`35/35`)
- [x] `oxide-core` integration test suite (`repo_suite.rs`) passing (`22/22`)
- [x] `oxide-app` unit tests passing (`3/3`)
- [x] Zero compiler errors and zero warnings across workspace
- [x] Warm `bench_v1.exe --check` passes all `DESIGN_RULES.md` budgets
- [x] Portable zip (`OxideGit-v1.0.0-win64.zip` + `.sha256`) extracts and launches cleanly
- [x] Secret redaction verified in `Report a Problem` & `%APPDATA%\OxideGit\logs\oxide-errors.log`
- [x] `USER_GUIDE.md`, `CONTRIBUTING.md`, `PRIVACY.md`, `THIRD_PARTY_LICENSES.md`, `CHANGELOG.md` bundled

## Packaging & Distribution
- [x] `scripts/package_portable.ps1` generates versioned portable `.zip`
- [x] `scripts/OxideGit.iss` Inno Setup installer script prepared
- [ ] Compile `.exe` setup installer with Inno Setup (`iscc scripts\OxideGit.iss`) on a machine with Inno Setup installed
- [ ] Authenticode code-sign `OxideGit.v1.exe` and setup `.exe` (optional for internal builds, recommended for public release)

## Real-World Dogfooding Before Tagging `v1.0.0`
- [ ] Test private GitHub.com and GitHub Enterprise OAuth/PAT login + fetch/push/pull
- [ ] Test real merge conflict resolution (Ours/Theirs/Both/Manual + undo + crash draft restore)
- [ ] Test PR review workflow (Files inline comment, multi-line comment, Reply, Edit, Delete, Resolve, Merge)
- [ ] Test side-by-side Cherry-Pick across two real branches (with `-x`, `-S`, `Skip hooks`, `Undo Last`, `Backport PR…`)
- [ ] Gather feedback from at least 3 real users on Windows 10/11
- [ ] Tag `v1.0.0`, publish GitHub Release with `OxideGit-v1.0.0-win64.zip` + SHA-256 checksums
