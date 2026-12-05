# Anibeam's installer for Windows, in PowerShell:  irm https://anibeam.app/install.ps1 | iex
# The newest nightly instead:  $env:ANIBEAM_CHANNEL = "nightly"; irm https://anibeam.app/install.ps1 | iex
#
# It downloads the newest release's setup.exe and runs it silently: the same per-user install the
# download page hands out, in %LOCALAPPDATA%\Programs\Anibeam with a Start menu entry, no
# administrator prompt. Run it again to update; Anibeam also updates itself from Settings > About.
# Read it first if you like: https://anibeam.app/install.ps1
#   ANIBEAM_BASE     where the site lives (default https://anibeam.app), for testing
#   ANIBEAM_CHANNEL  stable (the default) or nightly
#
# Everything runs inside one script block at the very end, so a download cut off half way runs
# nothing, and none of its variables are left behind in the shell that ran it.
& {
  $ErrorActionPreference = 'Stop'
  # The progress bar makes Invoke-WebRequest many times slower on Windows PowerShell 5.1
  $ProgressPreference = 'SilentlyContinue'
  $base = if ($env:ANIBEAM_BASE) { $env:ANIBEAM_BASE } else { 'https://anibeam.app' }
  $repo = 'marcusbandit/Anibeam'
  $channel = if ($env:ANIBEAM_CHANNEL) { $env:ANIBEAM_CHANNEL } else { 'stable' }

  function Say($text) { Write-Host '==> ' -ForegroundColor Yellow -NoNewline; Write-Host $text }
  function Fail($text) { Write-Host 'error: ' -ForegroundColor Red -NoNewline; Write-Host $text; throw 'Anibeam was not installed' }

  if ($channel -ne 'stable' -and $channel -ne 'nightly') { Fail "ANIBEAM_CHANNEL is stable or nightly, not $channel" }
  if (-not [Environment]::Is64BitOperatingSystem) { Fail 'Anibeam for Windows is built for 64-bit Windows only.' }
  # Windows PowerShell 5.1 may still offer only TLS 1.0, which GitHub refuses
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

  # The newest setup.exe on the channel, asked of GitHub first so a site deploy that failed after a
  # release never hands out the one before it, the same as install.sh. A stable release newer than
  # every nightly counts as the newest nightly; test builds (-pr.) never do.
  $url = $null
  try {
    $api = "https://api.github.com/repos/$repo/releases" + $(if ($channel -eq 'nightly') { '?per_page=30' } else { '/latest' })
    $pattern = '/Anibeam-[0-9.]+(-nightly\.[0-9.]+)?-windows-x64-setup\.exe$'
    $url = @(Invoke-RestMethod -Uri $api -TimeoutSec 20 -UseBasicParsing) |
      ForEach-Object { $_ } | ForEach-Object { $_.assets } | ForEach-Object { $_.browser_download_url } |
      Where-Object { $_ -match $pattern } | Select-Object -First 1
  } catch { $url = $null }
  if (-not $url) {
    # GitHub out of reach or out of requests: the links the site keeps
    try { $url = (Invoke-RestMethod -Uri "$base/releases.json" -TimeoutSec 20 -UseBasicParsing).$channel.assets.setup } catch { $url = $null }
  }
  if (-not $url) { Fail "Could not find the newest Anibeam for Windows. Download it from $base/download/" }

  $setup = Join-Path ([IO.Path]::GetTempPath()) ("anibeam-setup-" + [guid]::NewGuid().ToString('N') + '.exe')
  try {
    Say "Downloading $(Split-Path $url -Leaf)"
    Invoke-WebRequest -Uri $url -OutFile $setup -UseBasicParsing
    # /CLOSEAPPLICATIONS: an Anibeam left running is closed so its files can be replaced
    Say 'Installing Anibeam for this user'
    $run = Start-Process -FilePath $setup -Wait -PassThru `
      -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/CLOSEAPPLICATIONS'
    if ($run.ExitCode -ne 0) { Fail "The installer stopped with code $($run.ExitCode). Download it from $base/download/ and run it yourself" }
  } finally {
    Remove-Item -LiteralPath $setup -Force -ErrorAction SilentlyContinue
  }
  Say 'Anibeam is installed. Open it from the Start menu'
}
