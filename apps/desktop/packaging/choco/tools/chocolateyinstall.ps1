# The release's own setup.exe, run silently: the per-user Inno Setup install the download page
# hands out. publish.sh fills in the URL and checksum.
$ErrorActionPreference = 'Stop'
Install-ChocolateyPackage -PackageName 'anibeam' -FileType 'exe' `
  -Url64bit '@URL@' -Checksum64 '@SHA256@' -ChecksumType64 'sha256' `
  -SilentArgs '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CLOSEAPPLICATIONS' -ValidExitCodes @(0)
