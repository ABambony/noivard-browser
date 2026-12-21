param([Parameter(Mandatory)][string]$OldInstaller)
# Genuine in-place setup upgrade, not the in-browser auto-update handoff.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or !$env:RUNNER_TEMP) {
    throw 'Requires a disposable Windows Actions runner'
}
$oldVersion = '0.8.7'
if ($env:EXPECTED_VERSION -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
    [version]$env:EXPECTED_VERSION -le [version]$oldVersion) {
    throw 'Expected a candidate newer than the public migration baseline'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
$exe = Join-Path $dir 'NOIVARD.exe'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
$profile = Join-Path $profileDir 'profile.txt'
if ((Test-Path $dir) -or (Test-Path $key) -or (Test-Path $profileDir) -or
    (Get-Process -Name NOIVARD -ErrorAction SilentlyContinue)) {
    throw 'Migration requires an unused Windows user and no NOIVARD processes'
}
$candidate = (Get-Item -LiteralPath 'dist/NOIVARD-Setup.exe').FullName
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('noivard-migration-' + [guid]::NewGuid()))).FullName
$old = (Get-Item -LiteralPath $OldInstaller).FullName
# Canonical v0.8.7 release asset 913178437, independently pinned so a
# replaced release attachment cannot silently become the migration baseline.
$oldHash = 'ca52acf69007c87c18bbe9f33baa256c45d0e91f8af4219d6a453e83c25a02b2'
if ((Get-Item -LiteralPath $old).Length -ne 8946353 -or
    (Get-FileHash -LiteralPath $old -Algorithm SHA256).Hash.ToLowerInvariant() -cne $oldHash) {
    throw 'Public v0.8.7 installer differs from the pinned release asset'
}

function Install-Version([string]$setup, [string]$expected) {
    $process = Start-Process -FilePath $setup -ArgumentList '/S' -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "Setup $expected returned $($process.ExitCode)" }
    if ((Get-ItemProperty $key).DisplayVersion -cne $expected -or
        (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $expected) {
        throw "Expected registry and binary version $expected"
    }
}

$site = (New-Item -ItemType Directory -Path (Join-Path $root 'site')).FullName
$serverScript = Join-Path $root 'serve.py'
$serverSource = @'
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    # Handshake on a real file, not Start-Process stdout redirection.
    ready = Path(__file__).with_name("port.txt")
    pending = ready.with_suffix(".pending")
    pending.write_text(str(server.server_port), encoding="ascii")
    pending.replace(ready)
    server.serve_forever()
'@
[IO.File]::WriteAllText($serverScript, $serverSource)
$portFile = Join-Path $root 'port.txt'
$python = (Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
$server = Start-Process -FilePath $python -ArgumentList ('"' + $serverScript + '"') -WorkingDirectory $site -PassThru

function Write-Beta([string]$phase) {
    [IO.File]::WriteAllText((Join-Path $site 'beta.html'),
        "<!doctype html><title>Migration loading</title><script>document.title='$phase-' + (6*7)</script>")
}

function Open-And-Close([string]$expectedTitle) {
    # No URL or --new-window: actual WebView2 navigation on ordinary startup,
    # distinguished from a stale title copied from the saved profile.
    $page = Start-Process $exe -PassThru
    try {
        for ($i = 0; $i -lt 120; $i++) {
            $page.Refresh()
            if ($page.HasExited) { throw "NOIVARD exited early: $($page.ExitCode)" }
            if ($page.MainWindowTitle -ceq "$expectedTitle — NOIVARD") { break }
            Start-Sleep -Milliseconds 250
        }
        if ($page.MainWindowTitle -cne "$expectedTitle — NOIVARD") {
            throw "Expected restored page $expectedTitle, got '$($page.MainWindowTitle)'"
        }
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000) -or $page.ExitCode -ne 0) {
            throw 'Expected graceful exit after confirming the restored page'
        }
        Write-Host "Browser restored live page $expectedTitle and closed"
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
}

function Assert-Profile([string]$betaTitle) {
    $lines = [IO.File]::ReadAllLines($profile)
    $tabs = @($lines | Where-Object { $_ -cmatch '^T\t|^N$' })
    if ($tabs.Count -ne 3 -or $tabs[1] -cne 'N' -or ($tabs[0] -split '\t')[-1] -cne $alpha -or
        $tabs[2] -cne "T`t$betaTitle`t$beta") {
        throw 'Restored tab order, pinned blank or navigated page not persisted'
    }
    $required = @(
        'NOIVARD4', "S`t1", "A`t2", "F`t0`t1", "F`t1`t1", "Z`t0`t125", "Z`t2`t150",
        "O`t1`t1", "O`t5`t1", "O`t10`t1", "O`t27`t0", "O`t29`t0", "B`tMigration bookmark`t$alpha"
    )
    foreach ($row in $required) {
        if ($lines -cnotcontains $row) { throw "Profile lost expected row '$row'" }
    }
}

try {
    $port = ''
    for ($i = 0; $i -lt 60; $i++) {
        $server.Refresh()
        if ($server.HasExited) { throw 'Loopback fixture server failed' }
        try { $port = [IO.File]::ReadAllText($portFile).Trim() } catch [IO.IOException] { }
        if ($port -cmatch '^[1-9][0-9]{0,4}$') { break }
        Start-Sleep -Milliseconds 100
    }
    if ($port -cnotmatch '^[1-9][0-9]{0,4}$') { throw 'Loopback fixture server never became ready' }
    $alpha = "http://127.0.0.1:$port/alpha.html"
    $beta = "http://127.0.0.1:$port/beta.html"
    [IO.File]::WriteAllText((Join-Path $site 'alpha.html'), '<!doctype html><title>Migration Alpha</title>')
    Write-Beta 'Legacy'
    Install-Version $old $oldVersion
    New-Item -ItemType Directory -Path $profileDir | Out-Null
    # Seed once, then require the actual 0.8.7 executable to persist the
    # session, including a freshly navigated title. v0.8.7 preserves blank
    # pinned tabs alongside sites. Only this disposable profile opts out of the
    # multi-tab close confirmation so WM_CLOSE exercises a real graceful exit.
    # Disable auto-update in the fixture too.
    $seed = @(
        'NOIVARD4', "S`t1", "A`t2",
        "O`t1`t1", "O`t5`t1", "O`t10`t1", "O`t27`t0", "O`t29`t0",
        "B`tMigration bookmark`t$alpha",
        "T`tAlpha seed`t$alpha", 'N', "T`tBeta seed`t$beta",
        "F`t0`t1", "F`t1`t1", "Z`t0`t125", "Z`t2`t150"
    )
    [IO.File]::WriteAllText($profile, ($seed -join "`n") + "`n")
    Open-And-Close 'Legacy-42'
    Assert-Profile 'Legacy-42'
    $oldProfileHash = (Get-FileHash -LiteralPath $profile -Algorithm SHA256).Hash

    Install-Version $candidate $env:EXPECTED_VERSION
    if ($env:EXPECTED_EXE_SHA256 -and
        ($env:EXPECTED_EXE_SHA256 -cnotmatch '\A[0-9a-f]{64}\z' -or
         (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_EXE_SHA256)) {
        throw 'The installed candidate does not match the packaged executable digest'
    }
    if ((Get-FileHash -LiteralPath $profile -Algorithm SHA256).Hash -cne $oldProfileHash) {
        throw 'Installing the candidate rewrote the old browser profile'
    }
    Write-Beta 'Candidate'
    Open-And-Close 'Candidate-42'
    Assert-Profile 'Candidate-42'
    Write-Host "Manual installer migration $oldVersion -> $env:EXPECTED_VERSION passed"
} finally {
    if (!$server.HasExited) { $server.Kill() }
}
