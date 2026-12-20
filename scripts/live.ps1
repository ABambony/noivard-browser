$ErrorActionPreference = 'Stop'
$repo = 'ABambony/noivard-browser'
$release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
if ($release.tag_name -notmatch '^v([0-9]+\.[0-9]+\.[0-9]+)$' -or $release.prerelease -or $release.draft) { throw 'Invalid stable release' }
$env:EXPECTED_VERSION = $release.tag_name.Substring(1)
if ($release.assets.Count -ne 1 -or $release.assets[0].name -ne 'NOIVARD-Setup.exe') { throw 'Expected installer only' }
$asset = $release.assets[0]
New-Item -ItemType Directory -Path dist -Force | Out-Null
$path = 'dist/NOIVARD-Setup.exe'
Invoke-WebRequest -Uri "https://github.com/$repo/releases/download/$($release.tag_name)/NOIVARD-Setup.exe" -OutFile $path
if ($asset.size -ne (Get-Item $path).Length -or $asset.digest -ne "sha256:$((Get-FileHash $path).Hash)") { throw 'Invalid installer' }
& "$PSScriptRoot/setup-smoke.ps1"
& "$PSScriptRoot/chrome-smoke.ps1"
& "$PSScriptRoot/smoke.ps1"
