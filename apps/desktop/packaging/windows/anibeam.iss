; Anibeam's Windows installer, compiled by bundle.sh with Inno Setup 6. A per-user install:
; no administrator prompt, the app under %LOCALAPPDATA%\Programs\Anibeam, a Start menu entry
; and an uninstaller. The library, settings and downloads live in the user's own AppData and
; are left alone on uninstall.
; bundle.sh passes AppVersion, FullVersion, SourceDir, OutputDir and OutputName.

[Setup]
AppId={{6F3B2A51-5E0C-4C7B-9A0E-2B7D3E4A1C90}
AppName=Anibeam
AppVersion={#AppVersion}
AppVerName=Anibeam {#AppVersion}
VersionInfoVersion={#AppVersion}
VersionInfoProductTextVersion={#FullVersion}
AppPublisher=Marcus Rosado
AppPublisherURL=https://github.com/marcusbandit/Anibeam
DefaultDirName={autopf}\Anibeam
DefaultGroupName=Anibeam
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
SetupIconFile={#SourceDir}\anibeam.ico
UninstallDisplayIcon={app}\anibeam.exe
UninstallDisplayName=Anibeam
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Anibeam keeps running the qBittorrent it started; an update replaces its files too.
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
; An update starts from a clean folder, so a file the new version no longer ships is not left
; behind to be loaded by mistake.
Type: filesandordirs; Name: "{app}\qml"
; Older builds carried anirss and its Python here.
Type: filesandordirs; Name: "{app}\anirss"
; Shortcuts from before the name was spelled Anibeam. NTFS ignores case, so an update would
; overwrite Anibeam.lnk in place and keep the old name; deleting them first lets [Icons] make new ones.
Type: files; Name: "{autoprograms}\Anibeam.lnk"
Type: files; Name: "{autodesktop}\Anibeam.lnk"

[Icons]
Name: "{autoprograms}\Anibeam"; Filename: "{app}\anibeam.exe"; IconFilename: "{app}\anibeam.ico"
Name: "{autodesktop}\Anibeam"; Filename: "{app}\anibeam.exe"; IconFilename: "{app}\anibeam.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\anibeam.exe"; Description: "{cm:LaunchProgram,Anibeam}"; Flags: nowait postinstall skipifsilent

[Code]
// Before any file is replaced, nothing may hold one. The managed qBittorrent outlives the app on
// purpose and loads the DLLs in this folder, an older build's anirss runs Python from anirss\, and neither
// has a window, so Restart Manager cannot close them: an update stopped at "DeleteFile failed;
// code 5" on msvcp140.dll. This stops every process running from the folder, Anibeam included,
// waits for them to go, then moves any file still locked out of the way (Windows lets an in-use
// file be renamed), so the copy never stops on one. A qbittorrent-nox of the user's own, outside
// the folder, keeps running. The script is a file so the folder is passed as an argument and
// never quoted into a command line.
function Script: String;
begin
  Result :=
    'param([string]$Dir)' + #13#10 +
    '$ErrorActionPreference = ''SilentlyContinue''' + #13#10 +
    '$root = [IO.Path]::GetFullPath($Dir).TrimEnd(''\'') + ''\''' + #13#10 +
    'if (-not (Test-Path -LiteralPath $root)) { exit 0 }' + #13#10 +
    'Get-ChildItem -LiteralPath $root -Recurse -Force -Filter ''*.stale-*'' | Remove-Item -Force' + #13#10 +
    '$mine = { Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) } }' + #13#10 +
    'foreach ($p in & $mine) { Stop-Process -Id $p.ProcessId -Force }' + #13#10 +
    '$until = (Get-Date).AddSeconds(15)' + #13#10 +
    'while ((& $mine) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 250 }' + #13#10 +
    '$n = 0' + #13#10 +
    'foreach ($f in Get-ChildItem -LiteralPath $root -Recurse -Force -File) {' + #13#10 +
    '  try { $s = [IO.File]::Open($f.FullName, ''Open'', ''ReadWrite'', ''None''); $s.Close() }' + #13#10 +
    '  catch { $n++; Rename-Item -LiteralPath $f.FullName -NewName ($f.Name + ''.stale-'' + $n + ''-'' + [guid]::NewGuid().ToString(''N'').Substring(0, 8)) }' + #13#10 +
    '}' + #13#10;
end;

// Runs the script against the install folder and waits for it.
procedure FreeFolder;
var
  Ps1: String;
  Code: Integer;
begin
  Ps1 := ExpandConstant('{tmp}\free-folder.ps1');
  if SaveStringToFile(Ps1, Script, False) then
    Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + Ps1 + '" -Dir "' + ExpandConstant('{app}') + '"',
      '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  FreeFolder;
  Result := '';
end;

// Again right before files are copied, after Restart Manager has had its turn, in case
// anything started again from the folder in between.
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    FreeFolder;
end;

// The uninstaller frees the folder the same way before its files go.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    FreeFolder;
end;
