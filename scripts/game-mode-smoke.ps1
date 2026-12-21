# Disposable interactive Windows + WebView2 Runtime; matching unpacked Preview.
# Click-to-audio and same-document SSE acks are synthetic, not a real call.
# No memory, audio-quality, game performance or FPS claims.
[CmdletBinding()] param([string]$PreviewExe,[switch]$FixtureOnly)
$ErrorActionPreference='Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'),(Join-Path $PSScriptRoot 'browser-import-fixture.cs'),(Join-Path $PSScriptRoot 'game-mode-fixture.cs')
$source=[GameModeFixture]::new()
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-game-check-'+[guid]::NewGuid().ToString('N'))
$process=$null;$saved=@{};$tab=[char]9;$nl=[char]10
$labels=@('active','split','pinned','audio','download','call')
$tokens=@{}
$utf8=[Text.UTF8Encoding]::new($false)
function Await([scriptblock]$probe,[string]$what,[int]$seconds=22) {
    $t=[Diagnostics.Stopwatch]::StartNew()
    do {
        if($process){$process.Refresh();if($process.HasExited){throw "Preview exited before $what"}}
        $out=& $probe;if($out){return $out}
        Start-Sleep -Milliseconds 90
    }while($t.Elapsed.TotalSeconds -lt $seconds)
    throw "Timed out: $what"
}
function Keys([string]$key) {
    if(![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)){throw 'Refusing input outside the fixture browser'}
    $shell.SendKeys($key)
}
function Select-Page([int]$index,[string]$page) {
    Keys ('^'+$index)
    $null=Await {$process.MainWindowTitle -like "Probe-$page-*"} "active synthetic document $page"
}
function Read-Tokens {
    foreach($name in $labels){
        $null=Await {$source.Acks($name) -ge 2} "document-generated ack for $name"
        if($source.Loads($name) -ne 1){throw "Unintentional reload or an extra tab: $name"}
        $tokens[$name]=$source.Token($name)
    }
}
function Assert-Alive([string]$phase) {
    $old=@{}
    foreach($name in $labels){$old[$name]=$source.Acks($name)}
    $transferred=$source.DownloadBytes
    foreach($name in $labels){
        $null=Await {$source.Acks($name) -gt $old[$name]} "$phase : original $name page still processes traffic"
        if($source.Loads($name) -ne 1 -or $source.Token($name) -ne $tokens[$name]){
            throw "$phase changed original document identity: $name"
        }
    }
    $null=Await {$source.DownloadBytes -gt $transferred} "$phase : original attachment kept transferring"
    if($source.DownloadStarts -ne 1){throw "$phase restarted the active download"}
}
function Choose-GameMenu {
    Keys '%f'
    $popup=Await {$h=[GameModeMenu]::Handle($owner);if($h -ne [IntPtr]::Zero){$h}} 'game row in main menu'
    Keys '{END}{UP}{UP}{UP}{UP}'
    Start-Sleep -Milliseconds 260
    return $popup
}
function Close-GameMenu([string]$key) {
    Keys $key
    $null=Await {[GameModeMenu]::Handle($owner) -eq [IntPtr]::Zero} 'main menu closed'
}
function Toggle-ThroughSettings {
    Keys '^,'
    $null=Await {$process.MainWindowTitle -like 'Основные*'} 'normal settings tab'
    [ImportUi]::Search($owner,'Режим для игр')
    Start-Sleep -Milliseconds 350
    [ServiceSmoke]::SelectFirstSettingsResult($owner)
    Start-Sleep -Milliseconds 200
    Select-Page 1 'active'
}
try {
    $null=[IO.Directory]::CreateDirectory($root)
    if($FixtureOnly){
        $cli=[Net.WebClient]::new();$cli.Proxy=$null
        try {
            $null=$cli.DownloadString($source.PageUrl('call'))
            if(([uri]$source.PageUrl('call')).Port -eq ([uri]$source.PageUrl('active')).Port){throw 'Live probes must use independent loopback origins'}
            $token=$source.Token('call')
            $request=[Net.WebRequest]::Create("$($source.BaseUrl)/pulse/call/$token")
            $request.Proxy=$null;$request.Timeout=4000
            $response=$request.GetResponse()
            try {
                $reader=[IO.StreamReader]::new($response.GetResponseStream())
                if($reader.ReadLine() -cne 'id: 1' -or $reader.ReadLine() -cne 'data: 1'){throw 'Wrong loopback SSE framing'}
            } finally {$response.Dispose()}
            $null=$cli.DownloadString("$($source.BaseUrl)/ack/call/$token/3")
            if($source.Acks('call') -ne 3 -or $source.Loads('call') -ne 1){throw 'Loopback ack/canary fixture failed'}
            $dst=Join-Path $root 'loopback-check.txt'
            $cli.DownloadFileAsync([uri]("$($source.BaseUrl)/attachment"),$dst)
            $null=Await {$source.DownloadBytes -gt 0 -and $source.DownloadBytes -lt [GameModeFixture]::FileBytes} 'throttled local attachment'
            $source.ReleaseDownload()
            $null=Await {(Test-Path -LiteralPath $dst) -and (Get-Item -LiteralPath $dst).Length -eq [GameModeFixture]::FileBytes} 'final controlled byte count'
        } finally {$cli.Dispose()}
        'PASS: compiled fixture; per-document canary/ack and real slow local attachment. No Windows GUI or WebView2 run.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on a disposable interactive Windows desktop with WebView2'}
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    $profile=Join-Path $root 'NOIVARD Studio/Preview'
    $outDir=Join-Path $root 'downloads'
    $null=[IO.Directory]::CreateDirectory($profile);$null=[IO.Directory]::CreateDirectory($outDir)
    $seed=@('NOIVARD4',("S$tab"+'1'),("A$tab"+'0'),"D$tab$outDir")
    foreach($key in 11,12,26,27,28,29,39,49){$seed+="O$tab$key$tab"+'0'}
    foreach($name in $labels){$seed+="T$($tab)Test $name$tab$($source.PageUrl($name))"}
    $seed+=(@('F',2,1) -join $tab);$seed+=(@('L',0,1,50) -join $tab)
    [IO.File]::WriteAllText((Join-Path $profile 'profile.txt'),($seed -join $nl)+$nl,$utf8)
    foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'){
        $saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
    }
    $env:LOCALAPPDATA=$root
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'runtime'
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    $process=Start-Process -FilePath $exe -PassThru
    $owner=Await {if($process.MainWindowHandle){$process.MainWindowHandle}} 'real Preview frame'
    $shell=New-Object -ComObject WScript.Shell
    $null=$shell.AppActivate($process.Id)
    $null=Await {[ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)} 'foreground Preview'
    $null=Await {$source.Acks('active') -gt 0 -and $source.Acks('split') -gt 0} 'both split pages live'
    Select-Page 3 'pinned'
    Select-Page 4 'audio'
    [ServiceSmoke]::ClickLivePage($owner)
    $null=Await {$process.MainWindowTitle -like 'Probe-audio-*-Sound*'} 'synthetic audio started by a real click'
    Select-Page 5 'download'
    [ServiceSmoke]::ClickLivePage($owner)
    $null=Await {$source.DownloadStarts -eq 1 -and $source.DownloadBytes -gt 0} 'slow download already running'
    Select-Page 6 'call'
    Select-Page 1 'active'
    Read-Tokens

    $menu=Choose-GameMenu
    $off=[GameModeMenu]::Sample($owner,$menu)
    Close-GameMenu '{ESC}'
    Toggle-ThroughSettings
    $menu=Choose-GameMenu
    $on=[GameModeMenu]::Sample($owner,$menu)
    if($on -eq $off){throw 'Settings did not change the visible game mode menu state'}
    Close-GameMenu '{ESC}'
    # Leave the plain call page unselected past the background grace.
    # The test does not infer actual private bytes or real call quality.
    $callBefore=$source.Acks('call')
    Start-Sleep -Seconds 23
    if($source.Acks('call') -le $callBefore){throw 'Background connection did not process traffic past the eligible window'}
    Assert-Alive 'mode on'
    Select-Page 4 'audio'
    if($process.MainWindowTitle -notlike 'Probe-audio-*-Sound*'){throw 'Original audio document lost its running marker'}
    Select-Page 1 'active'
    $null=Await {$process.MainWindowTitle -like '*Две страницы*'} 'both original split panes still selected'
    $menu=Choose-GameMenu
    Close-GameMenu '{ENTER}'
    $menu=Choose-GameMenu
    if([GameModeMenu]::Sample($owner,$menu) -ne $off){throw 'Menu did not restore its visible Off state'}
    Close-GameMenu '{ESC}'
    Assert-Alive 'mode off'
    $source.ReleaseDownload()
    $final=Join-Path $outDir 'game-fixture.txt'
    $null=Await {(Test-Path -LiteralPath $final) -and (Get-Item -LiteralPath $final).Length -eq [GameModeFixture]::FileBytes} 'original download completed'
    if($source.DownloadStarts -ne 1){throw 'Attachment fetched more than once'}
    if(!$process.CloseMainWindow() -or !$process.WaitForExit(12000) -or $process.ExitCode -ne 0){throw 'Graceful Preview close failed'}
    $process.Dispose();$process=$null
    'PASS: native settings/menu on/off, same active/split/pinned/audio/call documents, live SSE acknowledgements, and one continued download.'
} finally {
    if($process){if(!$process.HasExited){$process.Kill();$null=$process.WaitForExit(10000)};$process.Dispose()}
    $source.Dispose()
    foreach($k in $saved.Keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
    if(Test-Path -LiteralPath $root){
        for($i=0;$i -lt 12;$i++){
            try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop;break}
            catch{if($i -eq 11){Write-Warning 'Could not remove the unique temporary fixture'}else{Start-Sleep -Milliseconds 400}}
        }
    }
}
