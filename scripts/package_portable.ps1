param(
    [string]$Version = "v1.3.0",
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$ExePath = Join-Path $Root "OxideGit.v1.exe"
if (-not (Test-Path $ExePath)) {
    throw "OxideGit.v1.exe not found at $ExePath. Build release first."
}

$PkgName = "OxideGit-$Version-win64"
$StageDir = Join-Path $Root (Join-Path $OutDir $PkgName)
$ZipPath = Join-Path $Root (Join-Path $OutDir "$PkgName.zip")

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

$Items = @(
    "OxideGit.v1.exe",
    "oxide.cmd",
    "USER_GUIDE.md",
    "PRIVACY.md",
    "THIRD_PARTY_LICENSES.md",
    "CHANGELOG.md",
    "CONTRIBUTING.md"
)

foreach ($f in $Items) {
    $src = Join-Path $Root $f
    if (Test-Path $src) {
        Copy-Item $src -Destination $StageDir -Force
    }
}

Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
$Hash = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$HashPath = "$ZipPath.sha256"
[System.IO.File]::WriteAllText($HashPath, "$Hash  $PkgName.zip`n", [System.Text.UTF8Encoding]::new($false))
$SizeMb = [math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
Write-Host "Packaged $ZipPath ($SizeMb MB)"
Write-Host "SHA-256: $Hash -> $HashPath"
