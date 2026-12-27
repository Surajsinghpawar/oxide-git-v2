; Inno Setup installer script for OxideGit (Windows x64)
; Build with: iscc scripts\OxideGit.iss

#define MyAppName "OxideGit"
#define MyAppVersion "1.0.0"
#define MyAppExeName "OxideGit.v1.exe"

[Setup]
AppId={{8C1F4A72-5E10-4D88-9F02-3A7B1C2D4E91}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=OxideGit-{#MyAppVersion}-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
#ifdef SIGN_TOOL
; Pass /DSIGN_TOOL="signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a $f"
; to ISCC on release builds to Authenticode-sign both the installer and uninstaller (SEC-18).
SignTool=oxide {#SIGN_TOOL}
SignedUninstaller=yes
#endif

[Files]
Source: "..\OxideGit.v1.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\oxide.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\USER_GUIDE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked
Name: "startup"; Description: "Launch OxideGit when signing into Windows"; GroupDescription: "Startup:"; Flags: unchecked

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "OxideGit"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
