# Windows PowerShell 5.1+ or pwsh; run on a disposable interactive Windows desktop.
[CmdletBinding()]
param(
    [string]$PreviewExe,
    [switch]$FixtureOnly
)
$ErrorActionPreference = 'Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'restored-tabs-origin.cs')
function Assert-Requests($origin, [int[]]$expected) {
    $actual = $origin.Counts()
    for ($i=0; $i -lt $expected.Length; $i++) {
        if ($actual[$i] -ne $expected[$i]) {
            throw "Tab $i fetched $($actual[$i]) time(s); expected $($expected[$i]). Counts: $($actual -join ',')"
        }
    }
}
if ($FixtureOnly) {
    # No WebView2 or GUI required. This checks request accounting, not browser behavior.
    $origin=[RestoredTabsOrigin]::new()
    try {
        $web=[Net.WebClient]::new(); $web.Proxy=$null
        try {
            $doc=$web.DownloadString($origin.Url(2))
            if (!$doc.Contains("<title>$($origin.Title(2))</title>")) {throw 'Missing unique document title'}
            $null=$web.DownloadString($origin.Url(5))
            $old=$origin.Title(5); $null=$web.DownloadString($origin.Url(5))
            if ($old -eq $origin.Title(5)) {throw 'Duplicate request did not change document title'}
            $expect=New-Object 'int[]' 40; $expect[2]=1; $expect[5]=2
            Assert-Requests $origin $expect
            $expect[5]=1
            $rejected=$false
            try { Assert-Requests $origin $expect } catch { $rejected=$true }
            if (!$rejected) {throw 'Unexpected second document request passed'}
            $expect[5]=2
            $null=$web.DownloadString($origin.Url(39))
            $rejected=$false
            try { Assert-Requests $origin $expect } catch { $rejected=$true }
            if (!$rejected) {throw 'Unexpected hidden tab document request passed'}
        } finally { $web.Dispose() }
        Write-Output 'PASS: loopback origin, document titles, all 40 counters and negative control. No browser executed.'
    } finally { $origin.Dispose() }
    return
}
if ($env:OS -ne 'Windows_NT' -or !$PreviewExe) {throw 'Supply -PreviewExe on a disposable Windows desktop with WebView2 installed'}
$exe=(Resolve-Path -LiteralPath $PreviewExe).Path
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs')
$utf8=New-Object Text.UTF8Encoding($false)
$shell=New-Object -ComObject WScript.Shell
function Wait-For([scriptblock]$probe, [string]$what) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $probe) {return}
        Start-Sleep -Milliseconds 80
    } while ($timer.Elapsed.TotalSeconds -lt 30)
    throw "Timed out: $what"
}
function Wait-Doc($proc,$origin,[int]$id,[int]$count,[bool]$splitVisible) {
    $suffix=if($splitVisible){' · Две страницы — NOIVARD'}else{' — NOIVARD'}
    Wait-For {
        $proc.Refresh()
        if($proc.HasExited) {throw "Preview exited early: $($proc.ExitCode)"}
        if($origin.Counts()[$id] -gt $count) {throw "Repeated request for tab $id"}
        $t=$origin.Title($id)
        $t -and $origin.Counts()[$id] -eq $count -and $proc.MainWindowHandle -and ($proc.MainWindowTitle -ceq ($t+$suffix))
    } "new live document title for tab $id, visit $count"
}
function Assert-Settled($origin,[int[]]$expected) {
    # Counters only increase; a prefetch or duplicate at any point is observable.
    Assert-Requests $origin $expected
    Start-Sleep -Milliseconds 1800
    Assert-Requests $origin $expected
}
function Send-TabKey($proc,[int]$digit) {
    $proc.Refresh(); $owner=$proc.MainWindowHandle
    if (!$owner -or $proc.HasExited) {throw 'Missing disposable test window'}
    $null=$shell.AppActivate($proc.Id)
    Wait-For { [ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner) } 'foreground test browser'
    if (![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)) {throw 'Refusing input to another window'}
    $shell.SendKeys('^'+$digit)
}
function Stop-Preview($proc) {
    if (!$proc.CloseMainWindow() -or !$proc.WaitForExit(12000) -or $proc.ExitCode -ne 0) {throw 'Graceful window close failed'}
}
function Assert-Profile([string]$file,$origin,[bool]$split) {
    $records=[IO.File]::ReadAllLines($file)
    $tabs=@($records|Where-Object {$_ -cmatch '^(?:T\t|U\t|N$)'})
    if ($tabs.Count -ne 40 -or $records -cnotcontains "A`t2" -or $records -cnotcontains "F`t0`t1") {throw 'Lost tab count, selected index or pinned flag'}
    for($i=0;$i -lt 40;$i++) {
        if (!($tabs[$i].EndsWith("`t"+$origin.Url($i),[StringComparison]::Ordinal))) {throw "Tab $i missing or reordered"}
    }
    $layout=@($records|Where-Object {$_.StartsWith("L`t")})
    if (($split -and ($layout.Count -ne 1 -or $layout[0] -cne "L`t2`t5`t50")) -or (!$split -and $layout.Count)) {
        throw 'Unexpected persisted split layout'
    }
}
function Run-Case([bool]$split) {
    $origin=[RestoredTabsOrigin]::new()
    $dir=Join-Path ([IO.Path]::GetTempPath()) ('noivard-40-tabs-'+[guid]::NewGuid().ToString('N'))
    $proc=$null; $saved=@{}
    try {
        foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS') {
            $saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
        }
        $env:LOCALAPPDATA=$dir
        $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $dir 'runtime'
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
        $profile=Join-Path $dir 'NOIVARD Studio/Preview'
        $null=[IO.Directory]::CreateDirectory($profile)
        $file=Join-Path $profile 'profile.txt'
        $records=@('NOIVARD4',"S`t1","O`t27`t0","O`t29`t0","A`t2")
        for($i=0;$i -lt 40;$i++) {$records+="T`tUnloaded $i`t"+$origin.Url($i)}
        $records+="F`t0`t1"
        if($split) {$records+="L`t2`t5`t50"}
        [IO.File]::WriteAllText($file,($records -join "`n")+"`n",$utf8)
        $expected=New-Object 'int[]' 40
        # First boot seeds the real on-disk checkpoint and exits cleanly. Second
        # boot never rewrites the fixture: it must recover what the browser saved.
        foreach($boot in 1,2) {
            $proc=Start-Process -FilePath $exe -PassThru
            $expected[2]++
            if($split) {$expected[5]++}
            Wait-Doc $proc $origin 2 $expected[2] $split
            if($split) {Wait-For {$origin.Counts()[5] -ge $expected[5]} 'second visible split pane'}
            Assert-Settled $origin $expected
            if($boot -eq 2) {
                Send-TabKey $proc 8
                $expected[7]++
                Wait-Doc $proc $origin 7 $expected[7] $false
                Assert-Settled $origin $expected
                Send-TabKey $proc 3
                Wait-Doc $proc $origin 2 $expected[2] $split
                Assert-Settled $origin $expected
            }
            Stop-Preview $proc; $proc.Dispose(); $proc=$null
            Assert-Profile $file $origin $split
            Assert-Requests $origin $expected
        }
        Write-Output "PASS: 40 tabs, split=$split; restored after real relaunch; only visible pages and the selected background page fetched."
    } finally {
        if($proc) {if(!$proc.HasExited){$proc.Kill();$null=$proc.WaitForExit(10000)}; $proc.Dispose()}
        foreach($k in $saved.Keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
        $origin.Dispose()
        if(Test-Path -LiteralPath $dir){
            # WebView2's child process may finish releasing its test profile after the host exits.
            for($attempt=0;$attempt -lt 12;$attempt++){
                try{Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction Stop; break}
                catch{if($attempt -eq 11){Write-Warning "Could not remove temporary fixture: $dir"}else{Start-Sleep -Milliseconds 400}}
            }
        }
    }
}
Run-Case $false
Run-Case $true
