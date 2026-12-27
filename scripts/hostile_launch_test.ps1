# Harmless hostile-filename & hostile-path verification inside Windows Sandbox.
# Only creates/checks marker files inside $env:TEMP\oxide-sandbox-test — never alters host files.
$ErrorActionPreference = 'Stop'

$root = Join-Path $env:TEMP 'oxide-sandbox-test'
if (Test-Path $root) { Remove-Item -Recurse -Force $root }
New-Item -ItemType Directory -Path $root | Out-Null

$marker = Join-Path $root 'MARKER_MUST_NOT_EXIST.txt'
$rsq = [char]0x2019 # Unicode right single quotation mark
$lsq = [char]0x2018 # Unicode left single quotation mark

Write-Host "=== OxideGit Windows Sandbox Hostile Launch Test ===" -ForegroundColor Cyan

# 1. Hostile repository folder containing U+2019 smart quote + semicolon
$hostileRepo = Join-Path $root "repo${rsq}; New-Item -Path '$marker' -ItemType File; ${lsq}"
New-Item -ItemType Directory -Path $hostileRepo -ErrorAction SilentlyContinue | Out-Null
Write-Host "Hostile repo path created: $hostileRepo"

# 2. Verify PowerShell AST for the FIXED terminal command pattern
$fixedCmd = 'Set-Location -LiteralPath $env:OXIDE_REPO_DIR'
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($fixedCmd, [ref]$tokens, [ref]$errors)
$cmds = $ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] }, $true) |
    ForEach-Object { $_.GetCommandName() }
Write-Host "Fixed terminal AST commands: $($cmds -join ', ') (errors: $($errors.Count))"

# 3. Execute the fixed command with the hostile repo path in env var
$env:OXIDE_REPO_DIR = $hostileRepo
powershell.exe -NoProfile -Command $fixedCmd
Remove-Item Env:OXIDE_REPO_DIR -ErrorAction SilentlyContinue

# 4. Harmless hostile filenames on NTFS (leading dash, spaces, &, %, ^, quotes, backticks, Unicode)
$hostileFiles = @(
    '-dash-file.txt',
    'file with spaces.txt',
    "a&echo PWNED.txt",
    'pct%TEMP%name.txt',
    'caret^name.txt',
    "quote'name.txt",
    'tick`echo`.txt',
    'café-日本語.txt'
)
foreach ($f in $hostileFiles) {
    $fp = Join-Path $root $f
    Set-Content -Path $fp -Value "harmless test content for $f" -Encoding UTF8
    # Open in Notepad directly (no cmd.exe) — verify no marker created
    Start-Process -FilePath 'notepad.exe' -ArgumentList $fp -PassThru | ForEach-Object {
        Start-Sleep -Milliseconds 300
        Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
    }
}

# 5. Open Explorer on hostile repo path (read-only view check)
if (Test-Path $hostileRepo) {
    Start-Process -FilePath 'explorer.exe' -ArgumentList $hostileRepo
}

# 6. Verify marker was NEVER created
if (Test-Path $marker) {
    Write-Host "FAIL: Marker file was created! Injection succeeded: $marker" -ForegroundColor Red
    exit 1
} else {
    Write-Host "PASS: No marker file created. All hostile launch checks stayed isolated." -ForegroundColor Green
    exit 0
}
