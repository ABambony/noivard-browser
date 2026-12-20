# Only use a disposable Windows CI user. Never overwrite an existing installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or !$env:EXPECTED_VERSION) { throw 'Requires Windows CI' }
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
$exe = Join-Path $dir NOIVARD.exe
$setup = (Get-Item dist/NOIVARD-Setup.exe).FullName
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
$profileFile = Join-Path $profileDir profile.txt
if ((Test-Path $dir) -or (Test-Path $key) -or (Test-Path $profileDir)) { throw 'Not a clean user' }
function Install-Browser {
    $task = Start-Process $setup -ArgumentList '/S' -PassThru -Wait
    if ($task.ExitCode -ne 0) { throw "Installer failed $($task.ExitCode)" }
    if ((Get-ItemProperty $key).DisplayVersion -ne $env:EXPECTED_VERSION) { throw 'Missing registration' }
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne $env:EXPECTED_VERSION) { throw 'Wrong PE version' }
    if (!(Test-Path "$dir/WebView2Loader.dll")) { throw 'Missing loader' }
    if (!(Test-Path "$dir/ThirdParty.txt") -or !(Test-Path "$dir/AdAway.txt")) { throw 'Missing license notices' }
    if (!(Test-Path "$dir/Uninstall.exe")) { throw 'No uninstaller' }
}
Install-Browser
$p = Start-Process $exe -PassThru
try {
    for ($i = 0; $i -lt 80; $i++) {
        Start-Sleep -Milliseconds 150
        $p.Refresh()
        if ($p.HasExited) { throw "Early exit $($p.ExitCode)" }
        if ($p.MainWindowTitle -like '* — NOIVARD' -and $p.Responding) { break }
    }
    if ($p.MainWindowTitle -notlike '* — NOIVARD' -or !$p.Responding) { throw 'Window unavailable' }
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(8000) -or $p.ExitCode -ne 0) { throw 'Close failed' }
    if (!(Test-Path $profileFile)) { throw 'Profile missing' }
} finally {
    if (!$p.HasExited) { $p.Kill() }
}
$before = (Get-FileHash $profileFile).Hash
Install-Browser
if ((Get-FileHash $profileFile).Hash -ne $before) { throw 'Reinstall changed profile' }
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $root | Out-Null
# Serve only the generated document, never the project directory.
$www = New-Item -ItemType Directory -Path "$root/www"
Set-Content -Path "$www/index.html" -Encoding utf8 -Value '<!doctype html><title>Initial</title><script>document.title="Ready-"+(20+22)</script>'
$server = Start-Process python -ArgumentList @('-m','http.server','17836','--bind','127.0.0.1') -WorkingDirectory $www.FullName -PassThru
try {
    Start-Sleep -Seconds 2
    if ($server.HasExited) { throw 'Local test server failed' }
    function Test-Page([string]$expected) {
        $page = Start-Process $exe -ArgumentList 'http://127.0.0.1:17836/' -PassThru
        try {
            for ($i=0; $i -lt 100; $i++) {
                Start-Sleep -Milliseconds 400
                $page.Refresh()
                if ($page.HasExited) { throw 'Browser exited early' }
                if ($page.MainWindowTitle -like "$expected*") { break }
            }
            Write-Host "Page title $($page.MainWindowTitle)"
            Start-Sleep -Milliseconds 600
            $page.Refresh()
            if ($page.MainWindowTitle -notlike "$expected*") { throw 'JavaScript navigation failed' }
            if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) { throw 'Close failed' }
        } finally {
            if (!$page.HasExited) { $page.Kill() }
        }
    }
    Test-Page 'Ready-42'
    # A local download must use the configured directory, keep existing files and
    # record the final, collision-free name reported by WebView2.
    $target = New-Item -ItemType Directory -Path "$root/Тест загрузки"
    $prefs = [IO.File]::ReadAllText($profileFile)
    if (!$prefs.Contains("O`t26`t1`n") -or !$prefs.Contains("D`t`n")) {throw 'Missing download preferences'}
    $prefs = $prefs.Replace("O`t26`t1`n","O`t26`t0`n").Replace("D`t`n","D`t$($target.FullName)`n")
    [IO.File]::WriteAllText($profileFile,$prefs)
    [IO.File]::WriteAllText("$target/test.txt","original")
    [IO.File]::WriteAllText("$www/file.txt","NOIVARD-test")
    Set-Content -Path "$www/save.html" -Encoding utf8 -Value '<!doctype html><title>SaveTest</title><a id="save" href="file.txt" download="test.txt">file</a><script>document.getElementById("save").click()</script>'
    $page = Start-Process $exe -ArgumentList 'http://127.0.0.1:17836/save.html' -PassThru
    try {
        for ($i=0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 400
            $page.Refresh()
            if ($page.HasExited) {throw 'Download process exited'}
            $record = Get-ChildItem "$profileDir/downloads/*.json" -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($record) {break}
        }
        Write-Host "Saved files $((Get-ChildItem $target).Name)"
        if (!$record) {throw 'Download did not finish'}
        $data = Get-Content -Raw -LiteralPath $record.FullName | ConvertFrom-Json
        if ((Split-Path $data.path) -ne $target.FullName -or $data.size -ne 12 -or [IO.File]::ReadAllText($data.path) -ne "NOIVARD-test") {throw 'Incorrect saved file'}
        if ([IO.File]::ReadAllText("$target/test.txt") -ne "original") {throw 'Overwrote existing file'}
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) { throw 'Close after download failed' }
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    $prefs = [IO.File]::ReadAllText($profileFile)
    if (!$prefs.Contains("O`t20`t1`n")) { throw 'JavaScript setting not found' }
    [IO.File]::WriteAllText($profileFile,$prefs.Replace("O`t20`t1`n","O`t20`t0`n"))
    Test-Page 'Initial'
    if (![IO.File]::ReadAllText($profileFile).Contains("O`t20`t0`n")) { throw 'JavaScript unexpectedly enabled' }
    $digest = (Get-FileHash $profileFile).Hash
    $private = Start-Process $exe -ArgumentList '--private' -PassThru
    try {
        for ($i=0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 200
            $private.Refresh()
            if ($private.MainWindowTitle -like '*Приватно*') { break }
        }
        if ($private.MainWindowTitle -notlike '*Приватно*' -or !$private.CloseMainWindow() -or !$private.WaitForExit(10000)) { throw 'Private window failed' }
    } finally {
        if (!$private.HasExited) { $private.Kill() }
    }
    if ((Get-FileHash $profileFile).Hash -ne $digest) { throw 'Private window changed profile' }
} finally {
    if (!$server.HasExited) { $server.Kill() }
}
$task = Start-Process "$dir/Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
if ($task.ExitCode -ne 0 -or (Test-Path $exe) -or (Test-Path $key)) { throw 'Uninstall failed' }
if (!(Test-Path $profileFile)) { throw 'Uninstall removed profile' }
