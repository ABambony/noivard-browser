param([switch]$Record)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Requires GitHub Actions metadata' }
if ($env:EXPECTED_SOURCE -cnotmatch '\A[0-9a-f]{40}\z' -or $env:EXPECTED_SOURCE -cne $env:GITHUB_SHA) {
    throw 'Missing or mismatched source commit from build'
}
$checkedOut = git rev-parse HEAD
if ($LASTEXITCODE -ne 0 -or $checkedOut -cne $env:EXPECTED_SOURCE) { throw 'Smoke checkout differs from build source' }

if ($env:EXPECTED_DIGEST -cnotmatch '\A[0-9a-f]{64}\z') { throw 'Missing or invalid installer SHA-256 from build' }
$actual = (Get-FileHash -LiteralPath 'dist/NOIVARD-Setup.exe' -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -cne $env:EXPECTED_DIGEST) { throw 'Installer SHA-256 does not match the immutable build output' }
Write-Host "Verified installer SHA-256 $actual from $checkedOut"

if ($Record) {
    if (!$env:GITHUB_OUTPUT) { throw 'Missing GITHUB_OUTPUT' }
    "digest=$actual" >> $env:GITHUB_OUTPUT
    "source=$checkedOut" >> $env:GITHUB_OUTPUT
}
