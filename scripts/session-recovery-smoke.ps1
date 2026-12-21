# Native GUI smoke for an unpacked preview. No installer, CI, web page, or
# installed browser profile. Use an interactive disposable Windows desktop.
[CmdletBinding()] param([Parameter(Mandatory)][string]$PreviewExe)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') {throw 'Requires Windows desktop + WebView2'}
$exe = (Resolve-Path -LiteralPath $PreviewExe).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('noivard-tab-recovery-' + [guid]::NewGuid())
$profile = Join-Path $root 'NOIVARD Studio/Preview'
[void][IO.Directory]::CreateDirectory($profile)
$save = @{}
foreach ($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS') {
    $save[$k] = [Environment]::GetEnvironmentVariable($k,'Process')
}
# Local service tabs do not navigate WebView2 to a remote web site. Disable
# component/background networking as well; updates are disabled in the seed.
$env:LOCALAPPDATA = $root
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'runtime'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND"'
$utf8 = New-Object Text.UTF8Encoding($false)
$profileFile = Join-Path $profile 'profile.txt'
$live = Join-Path $profile 'session-live.v1'
$prev = Join-Path $profile 'session-previous.v1'
$handles = New-Object 'System.Collections.Generic.List[System.Diagnostics.Process]'
function Open-Synthetic([string[]]$options=@()) {
    if ($options.Count) { $p=Start-Process -FilePath $exe -ArgumentList $options -PassThru }
    else { $p=Start-Process -FilePath $exe -PassThru }
    $handles.Add($p)
    return $p
}
function Wait-Window($p,[string]$wanted) {
    $until=[DateTime]::UtcNow.AddSeconds(25)
    do {
        $p.Refresh()
        if ($p.HasExited) {throw "Early process exit: $($p.ExitCode)"}
        if ($p.MainWindowHandle -and $p.MainWindowTitle -like "$wanted*") {return}
        Start-Sleep -Milliseconds 125
    } while ([DateTime]::UtcNow -lt $until)
    throw "Expected '$wanted', saw '$($p.MainWindowTitle)'"
}
function Close-Ordinary($p) {
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0) {throw 'Clean close failed'}
}
try {
    $settings='noivard://settings'
    $book='noivard://bookmarks'
    $rows=@('NOIVARD4', "S`t1", "O`t1`t0", "O`t27`t0", "O`t29`t0", "A`t1", "U`t$settings", "U`t$book", "F`t0`t1", "Z`t0`t110", "Z`t1`t90")
    [IO.File]::WriteAllText($profileFile, ($rows -join "`n")+"`n", $utf8)
    $p=Open-Synthetic
    Wait-Window $p 'Закладки'
    if (!(Test-Path -LiteralPath $live) -or !(Test-Path -LiteralPath $prev)) {throw 'No journals'}
    $p.Kill()
    if (!$p.WaitForExit(10000)) {throw 'Synthetic process did not stop'}
    [IO.File]::WriteAllBytes($live,[byte[]](42,17)) # interrupted/corrupt copy
    [IO.File]::WriteAllText($profileFile,"NOIVARD4`nS`t1`nO`t29`t0`nO`t27`t0`n",$utf8)
    $a=Open-Synthetic; Wait-Window $a 'Закладки'
    $b=Open-Synthetic -options @('--previous-session'); Wait-Window $b 'Закладки'
    if ($a.Id -eq $b.Id -or $a.HasExited) {throw 'Recovery replaced the original process'}
    Close-Ordinary $b; Close-Ordinary $a
    $p=Open-Synthetic; Wait-Window $p 'Закладки'; Close-Ordinary $p
    $data=[IO.File]::ReadAllText($profileFile)
    foreach ($r in @("U`t$settings","U`t$book","F`t0`t1","Z`t0`t110","Z`t1`t90","A`t1")) {
        if (!($data -split "`n" -ccontains $r)) {throw "Missing restored row: $r"}
    }
    Write-Output 'PASS: process kill, damaged checkpoint, prior layout, separate window, graceful restart.'
} finally {
    foreach ($p in $handles) {
        if (!$p.HasExited) {$p.Kill();[void]$p.WaitForExit(10000)}
        $p.Dispose()
    }
    foreach ($k in $save.Keys) {[Environment]::SetEnvironmentVariable($k,$save[$k],'Process')}
    # Unique directory created by this test, not the original LOCALAPPDATA.
    if (Test-Path -LiteralPath $root) {Remove-Item -LiteralPath $root -Recurse -Force}
}
