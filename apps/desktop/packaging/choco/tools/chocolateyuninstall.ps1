# Runs the uninstaller Inno Setup left beside the app. The library, settings and downloads in
# the user's AppData stay, as with an uninstall from Windows' own settings.
$ErrorActionPreference = 'Stop'
$key = Get-UninstallRegistryKey -SoftwareName 'Anibeam' | Select-Object -First 1
if (-not $key) { Write-Warning 'Anibeam is not installed for this user; nothing to remove.'; return }
Uninstall-ChocolateyPackage -PackageName 'anibeam' -FileType 'exe' `
  -SilentArgs '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -File ($key.UninstallString -replace '"', '')
