$ErrorActionPreference = 'Stop'
$package = Get-Item dist/*.zip
$stage = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
Expand-Archive $package.FullName -DestinationPath $stage
$dir = Join-Path $stage NOIVARD
$exe = Join-Path $dir NOIVARD.exe
$version,$size,$digest = (Get-Content dist/update.txt -Raw).Trim().Split(' ')
if ((Get-FileHash $exe).Hash -ne $digest -or (Get-Item $exe).Length -ne [long]$size) { throw "Payload mismatch" }
if (!(Test-Path "$dir/WebView2Loader.dll")) { throw "Missing loader" }
if ((Get-Item $exe).VersionInfo.ProductVersion -ne $version) { throw "Wrong PE version" }
# Test the replacement protocol in an isolated scratch directory.
$helper = Join-Path $dir NOIVARD.next-1.exe
Copy-Item $exe $helper
Set-Content -Path $exe -Value 'previous' -NoNewline -Encoding ascii
$old = (Get-FileHash $exe).Hash.ToLowerInvariant()
$worker = Start-Process $helper -ArgumentList @('--finish-update', $old) -PassThru
if (!$worker.WaitForExit(25000)) { throw 'Updater timeout' }
if ((Get-FileHash $exe).Hash -ne $digest -or (Get-FileHash "$dir/NOIVARD.previous.exe").Hash -ne $old) { throw 'Replacement failed' }
$env:LOCALAPPDATA = Join-Path $stage Profile
$p = Start-Process $exe -PassThru
try {
    for ($i = 0; $i -lt 80; $i++) {
        Start-Sleep -Milliseconds 150
        $p.Refresh()
        if ($p.HasExited) { throw "Early exit $($p.ExitCode)" }
        if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -match 'NOIVARD' -and $p.Responding) { break }
    }
    if ($p.MainWindowTitle -notmatch 'NOIVARD' -or !$p.Responding) { throw 'Window unavailable' }
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(8000) -or $p.ExitCode -ne 0) { throw 'Close failed' }
    if (!(Test-Path "$env:LOCALAPPDATA/NOIVARD Studio/Browser/profile.txt")) { throw 'Profile missing' }
} finally {
    if (!$p.HasExited) { $p.Kill() }
}
