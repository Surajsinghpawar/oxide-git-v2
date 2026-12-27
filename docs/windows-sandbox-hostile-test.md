# Windows Sandbox Hostile-Filename Launch Verification

This guide repeats the hostile-filename and hostile-path launch checks inside an isolated **Windows Sandbox** using a harmless marker file (`$env:TEMP\oxide-sandbox-test\MARKER_MUST_NOT_EXIST.txt`).

## Prerequisites
- Windows 10/11 Pro, Enterprise, or Education with **Windows Sandbox** enabled:
  `Enable-WindowsOptionalFeature -Online -FeatureName "Containers-DisposableClientVM" -All`
- Verify the mapped host folder path in [hostile_launch_sandbox.wsb](../scripts/hostile_launch_sandbox.wsb) matches your local checkout (`F:\Project\Desktop\oxide-git-v2`). The folder is mounted **read-only**.

## Run
1. Double-click `scripts\hostile_launch_sandbox.wsb` (or run `Start-Process scripts\hostile_launch_sandbox.wsb`).
2. Windows Sandbox boots with **networking disabled** and automatically executes `scripts\hostile_launch_test.ps1`.
3. Confirm the output prints:
   - `Fixed terminal AST commands: Set-Location (errors: 0)`
   - `PASS: No marker file created. All hostile launch checks stayed isolated.`
4. To also test `OxideGit.v1.exe` manually inside the Sandbox, open `C:\OxideGit\OxideGit.v1.exe`, open `%TEMP%\oxide-sandbox-test`, and try **Open in Terminal**, **Open in Editor**, and **Show in Explorer** on the hostile filenames.
5. Close Windows Sandbox — all temp files and state are discarded automatically.
