# GitHub-hosted Windows runner. Isolate both install and profile from the user.
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
Expand-Archive (Get-Item fixture/*.zip).FullName -DestinationPath $root
$dir = Join-Path $root NOIVARD
$exe = Join-Path $dir NOIVARD.exe
$original = (Get-FileHash $exe).Hash
$profileDir = Join-Path $root Profile
$feed = 'https://github.com/ABambony/noivard-browser/releases/latest/download/update.txt'
$manifest = (Invoke-WebRequest -Uri $feed -MaximumRetryCount 3).Content
if ($manifest -is [byte[]]) { $manifest = [Text.Encoding]::UTF8.GetString($manifest) }
$version,$size,$hash = $manifest.Trim().Split(' ')
if ($hash -notmatch '^[0-9a-f]{64}$' -or $original -eq $hash) { throw "Bad manifest or fixture" }
$env:LOCALAPPDATA = $profileDir
$p = Start-Process $exe -PassThru
try {
    $pending = Join-Path $dir "NOIVARD.next-$($p.Id).exe"
    for ($i=0; $i -lt 180; $i++) {
        if ($p.HasExited) { throw 'Fixture exited early' }
        if ((Test-Path $pending) -and (Get-Item $pending).Length -eq [long]$size) { break }
        Start-Sleep -Milliseconds 500
    }
    if (!(Test-Path $pending)) { Get-ChildItem $profileDir -Filter last-update.txt -Recurse | Get-Content; throw 'Client did not stage release' }
    Start-Sleep -Seconds 3
    if ((Get-FileHash $pending).Hash -ne $hash) { throw 'Wrong download' }
    $p.Refresh()
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(10000)) { throw 'Failed to close client' }
    for ($i=0; $i -lt 45; $i++) {
        Start-Sleep -Milliseconds 500
        if ((Get-FileHash $exe).Hash -eq $hash) { break }
    }
    if ((Get-FileHash $exe).Hash -ne $hash) { throw 'Update not installed' }
    if ((Get-FileHash "$dir/NOIVARD.previous.exe").Hash -ne $original) { throw 'Wrong backup' }
    Write-Host "Client updated from 0.0.0 to $version and preserved previous EXE"
} finally {
    if (!$p.HasExited) { $p.Kill() }
}

# Serve only the generated document, never the project directory.
$www = New-Item -ItemType Directory -Path "$root/www"
Set-Content -Path "$www/index.html" -Encoding utf8 -Value '<!doctype html><title>Initial</title><script>document.title="Ready-"+(20+22)</script>'
$server = Start-Process python -ArgumentList @('-m','http.server','17836','--bind','127.0.0.1') -WorkingDirectory $www.FullName -PassThru
try {
    Start-Sleep -Seconds 2
    if ($server.HasExited) { throw 'Local test server failed' }
    $page = Start-Process $exe -ArgumentList 'http://127.0.0.1:17836/' -PassThru
    try {
        for ($i=0; $i -lt 100; $i++) {
            Start-Sleep -Milliseconds 400
            $page.Refresh()
            if ($page.HasExited) { throw 'Browser exited early' }
            if ($page.MainWindowTitle -like 'Ready-42*') { break }
        }
        Write-Host "Page title $($page.MainWindowTitle)"
        if ($page.MainWindowTitle -notlike 'Ready-42*') { throw 'JavaScript navigation failed' }
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) { throw 'Close failed' }
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
} finally {
    if (!$server.HasExited) { $server.Kill() }
}
