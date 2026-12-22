# Native per-window Page Find QA. Disposable Windows + exact unpacked Preview.
# Linux -FixtureOnly compiles the helpers and checks the synthetic server only.
[CmdletBinding()] param(
    [string]$PreviewExe,
    [switch]$FixtureOnly,
    [switch]$InstalledDisposableRunner,
    [string]$ExpectedExeSha256
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'page-tools-profile.ps1')
$installedFixture=$null
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'),(Join-Path $PSScriptRoot 'browser-import-fixture.cs'),
    (Join-Path $PSScriptRoot 'page-tools-fixture.cs'),(Join-Path $PSScriptRoot 'page-tools-origin.cs')
$s=[PageToolsOrigin]::new();$trip=[ImportTripwire]::new()
$p=$null;$saved=@{};$t=[char]9;$n=[char]10
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-page-find-'+[guid]::NewGuid().ToString('N'))
$profile=Join-Path $root 'NOIVARD Studio/Preview'
$utf8=[Text.UTF8Encoding]::new($false)
function Await([scriptblock]$probe,[string]$what,[int]$seconds=22) {
    $d=[Diagnostics.Stopwatch]::StartNew()
    do{
        if($p){$p.Refresh();if($p.HasExited){throw "Browser exited before $what"}}
        $r=& $probe;if($r){return $r};Start-Sleep -Milliseconds 80
    }while($d.Elapsed.TotalSeconds -lt $seconds)
    throw "Timed out: $what"
}
function Keys([string]$text,[string]$phase) {
    # WebView2/controller setup can change activation after the frame appears.
    # Wait for this exact launched frame, never send a key to acquire focus.
    $activation=[Diagnostics.Stopwatch]::StartNew()
    $null=Await {
        if([PageToolsFixture]::Window($p.Id,'NOIVARDWindow') -ne $owner){
            throw "Lost verified browser frame before ${phase}"
        }
        if([ServiceSmoke]::GetForegroundWindow() -eq $owner){return $true}
        if($activation.ElapsedMilliseconds -ge 240){
            $null=$shell.AppActivate($p.Id)
            $activation.Restart()
        }
        return $false
    } ("verified browser foreground before " + $phase) 8
    if([PageToolsFixture]::Window($p.Id,'NOIVARDWindow') -ne $owner -or
       [ServiceSmoke]::GetForegroundWindow() -ne $owner){
        throw "Refusing keys outside verified fixture browser: ${phase}"
    }
    $shell.SendKeys($text)
}
function Search([string]$terms,[int]$number) {
    [PageToolsFixture]::Submit($find,$terms)
    $null=Await {([PageToolsFixture]::Status($find)).StartsWith("Найдено: $number.") -and ([PageToolsFixture]::Rows($find)).Length -eq $number} "expected $number match(es) for $terms"
    # This also guards against accepting a stale empty list during dispatch.
    Start-Sleep -Milliseconds 500
    if(([PageToolsFixture]::Rows($find)).Length -ne $number){throw "Wrong settled result count for $terms"}
    Check-Network
}
function Check-Network {
    if($s.Loads('/a') -ne 1 -or $s.Loads('/b') -ne 1 -or $s.Loads('/sleep') -ne 0 -or $trip.Attempts -ne $proxyBase){
        throw 'A page text search woke a tab, reloaded a document or started non-local browsing'
    }
}
function Close-Browser {
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Graceful Preview close failed'}
    $p.Dispose()
}
try{
    if($FixtureOnly){
        $client=[Net.WebClient]::new();$client.Proxy=$null
        try{
            if(!$client.DownloadString("$($s.Url)/a").Contains('Form Acorn')){throw 'Blank form fixture'}
            if(!$client.DownloadString("$($s.Url)/b").Contains('Cobble Prism')){throw 'Blank visible match fixture'}
            if(!$client.DownloadString("$($s.Url)/translate").Contains('Editable Amber')){throw 'Blank translation fixture'}
            $s.Rewrite()
            if(!$client.DownloadString("$($s.Url)/flip").Contains('data: apply') -or !$s.ListeningForFlip){throw 'Stale source fixture failed'}
            $null=$client.DownloadString("$($s.Url)/changed")
            if(!$s.Changed -or $s.Loads('/sleep') -ne 0){throw 'Fixture counters did not stay separate'}
        }finally{$client.Dispose()}
        'PASS: common Win32 helpers compile and synthetic visible/hidden/form/SSE/selection cases serve offline. No Windows UI.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on an interactive disposable Windows desktop'}
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    if($InstalledDisposableRunner){
        $installedFixture=New-PageToolsInstalledFixture $exe $ExpectedExeSha256
        $profile=$installedFixture.Profile
    }
    $null=[IO.Directory]::CreateDirectory($profile)
    $file=Join-Path $profile 'profile.txt'
    $seed=@('NOIVARD4',("S$t"+'1'),("A$t"+'0'))
    foreach($key in 11,12,27,29,39,49){$seed+="O$t$key$t"+'0'}
    foreach($name in 'a','b','sleep'){$seed+="T$($t)Fixture $name$t$($s.Url)/$name"}
    $seed+='N' # Separate truly blank tab, no persisted URL or engine view.
    [IO.File]::WriteAllText($file,($seed -join $n)+$n,$utf8)
    foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
    if(!$InstalledDisposableRunner){$env:LOCALAPPDATA=$root}
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'runtime'
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --proxy-server='+$trip.Url+
        ' --proxy-bypass-list=127.0.0.1;localhost --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    $p=Start-Process -FilePath $exe -PassThru
    $owner=Await {
        $h=[PageToolsFixture]::Window($p.Id,'NOIVARDWindow')
        if($h -ne [IntPtr]::Zero){$h}
    } 'verified browser frame'
    $shell=New-Object -ComObject WScript.Shell
    $null=Await {$p.MainWindowTitle -like 'Probe-A*' -and $s.Loads('/a') -eq 1} 'initial document A is live'
    Keys '^2' 'selecting B';$null=Await {$p.MainWindowTitle -like 'Probe-B*' -and $s.ListeningForFlip} 'background candidate B was opened explicitly'
    Keys '^1' 'returning to A';$null=Await {$p.MainWindowTitle -like 'Probe-A*'} 'A active before search'
    $proxyBase=$trip.Attempts
    Keys '^+f' 'opening Page Find'
    $find=Await {$h=[PageToolsFixture]::Window($p.Id,'NOIVARDPageFind');if($h -ne [IntPtr]::Zero){$h}} 'native Page Find surface'
    $null=Await {[ServiceSmoke]::GetForegroundWindow() -eq $find} 'search surface foreground'
    Search 'Cobble Prism' 1
    foreach($q in 'Hidden Thistle','Hidden Lilac','Form Acorn','Editable Hemlock','Editor Maple','Unloaded Citron'){Search $q 0}
    Search 'Stale Eucalyptus' 1
    $s.Rewrite()
    $null=Await {$s.Changed} 'site altered its old result in the same live document'
    [PageToolsFixture]::Select($find,0);Start-Sleep -Milliseconds 150
    [PageToolsFixture]::Click($find,704)
    $null=Await {([PageToolsFixture]::Status($find)).Contains('Страница изменилась. Выполните поиск снова.')} 'explicit stale selection refusal'
    $p.Refresh()
    if($p.MainWindowTitle -notlike 'Probe-A*'){throw 'Stale match incorrectly selected another document'}
    Check-Network

    if([PageToolsFixture]::Window($p.Id,'NOIVARDPageFind') -eq [IntPtr]::Zero){
        Keys '^+f' 'reopening Page Find'
        $find=Await {$h=[PageToolsFixture]::Window($p.Id,'NOIVARDPageFind');if($h -ne [IntPtr]::Zero){$h}} 'Page Find reopened'
    }
    $null=Await {[ServiceSmoke]::GetForegroundWindow() -eq $find} 'active find window again'
    Search 'Cobble Prism' 1
    [PageToolsFixture]::Select($find,0);Start-Sleep -Milliseconds 150
    [PageToolsFixture]::Click($find,704)
    $null=Await {$p.MainWindowTitle -like 'Probe-B-Jump*'} 'selected result scrolled its original live document into view'
    Check-Network
    Close-Browser;$p=$null
    foreach($path in @(Get-ChildItem -LiteralPath $profile -File|Where-Object {$_.Name -eq 'profile.txt' -or $_.Name -like 'session-*.v1'})){
        $local=[IO.File]::ReadAllText($path.FullName)
        foreach($q in 'Cobble Prism','Stale Eucalyptus','Form Acorn','Unloaded Citron'){if($local.Contains($q)){throw 'Search input was persisted'}}
    }
    if(([IO.File]::ReadAllLines($file) -cnotcontains 'N')){throw 'Untouched blank tab was lost'}
    $hash=(Get-FileHash -LiteralPath $file).Hash
    # Private tab opens the same explicitly local test document, not the regular session.
    $p=Start-Process -FilePath $exe -ArgumentList @('--private',"$($s.Url)/a") -PassThru
    $owner=Await {
        $h=[PageToolsFixture]::Window($p.Id,'NOIVARDWindow')
        if($h -ne [IntPtr]::Zero){$h}
    } 'verified private browser frame'
    $null=Await {$p.MainWindowTitle -like '*Приватно*' -and $s.Loads('/a') -eq 2} 'private fixture document'
    Keys '^+f' 'checking private refusal';Start-Sleep -Milliseconds 500
    if([PageToolsFixture]::Window($p.Id,'NOIVARDPageFind') -ne [IntPtr]::Zero){throw 'Private text search unexpectedly opened'}
    Close-Browser;$p=$null
    if((Get-FileHash -LiteralPath $file).Hash -cne $hash){throw 'Private attempt changed ordinary browser profile'}
    'PASS: current-window live text only, no blank wake/network/persistence, stale anchor declined, visible result scroll, private off.'
}finally{
    if($p){if(!$p.HasExited){$p.Kill();$null=$p.WaitForExit(8000)};$p.Dispose()}
    foreach($key in $saved.Keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    $s.Dispose();$trip.Dispose()
    if($installedFixture){Remove-PageToolsInstalledFixture $installedFixture}
    if(Test-Path -LiteralPath $root){
        try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop}catch{Write-Warning 'Could not remove unique synthetic fixture'}
    }
}
