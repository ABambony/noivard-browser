# Unpacked Preview on a disposable interactive Windows desktop with WebView2.
# Search destinations are intercepted by a closed local proxy, never forwarded.
[CmdletBinding()]
param([string]$PreviewExe,[switch]$FixtureOnly)
$ErrorActionPreference='Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'), (Join-Path $PSScriptRoot 'restored-tabs-origin.cs'), (Join-Path $PSScriptRoot 'browser-import-fixture.cs'), (Join-Path $PSScriptRoot 'omnibox-fixture.cs')
$origin=[RestoredTabsOrigin]::new();$proxy=[ImportTripwire]::new()
$p=$null;$save=@{}
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-omnibox-'+[guid]::NewGuid().ToString('N'))
$profile=Join-Path $root 'NOIVARD Studio/Preview'
$prefs=Join-Path $profile 'profile.txt';$lib=Join-Path $profile 'library.json'
$tab=[char]9;$nl=[char]10;$utf8=[Text.UTF8Encoding]::new($false)
$expect=New-Object 'int[]' 40
function Await([scriptblock]$probe,[string]$name) {
    $t=[Diagnostics.Stopwatch]::StartNew()
    do {
        if($p){$p.Refresh();if($p.HasExited){throw "Preview exited before: $name"}}
        $result=& $probe;if($result){return $result}
        Start-Sleep -Milliseconds 70
    }while($t.Elapsed.TotalSeconds -lt 25)
    throw "Timed out: $name"
}
function Keys([string]$keys) {
    if(![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)){throw 'Refusing input to another window'}
    $shell.SendKeys($keys)
}
function Close-Preview {
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Graceful Preview close failed'}
    $p.Dispose()
}
function Check-Requests {
    $actual=$origin.Counts()
    for($i=0;$i -lt $expect.Length;$i++){
        if($actual[$i] -ne $expect[$i]){throw "Fixture document $i : expected $($expect[$i]), got $($actual[$i])"}
    }
}
function Loaded([int]$index) {
    $null=Await {
        $title=$origin.Title($index)
        $title -and $origin.Counts()[$index] -eq $expect[$index] -and
            $p.MainWindowTitle.StartsWith($title+' ',[StringComparison]::Ordinal)
    } "active live fixture document $index"
    Check-Requests
}
function Entry([int]$id,[string]$query,[bool]$show=$true) {
    if($id -eq 101){Keys '^l'}
    $null=Await { [OmniboxFixture]::Focused($owner,$id) } "focus edit $id"
    if([OmniboxFixture]::EditText($owner,$id) -ceq $query){throw 'Fixture must type a new value to reopen suggestions'}
    [OmniboxFixture]::Input($owner,$id,$query)
    if($show){$null=Await { [OmniboxFixture]::PopupHeight($owner) -gt 0 } "suggestions for $query"}
    Start-Sleep -Milliseconds 220
    if(![OmniboxFixture]::Focused($owner,$id)){throw 'Suggestion surface stole edit focus'}
    Check-Requests
}
function Escape-Draft([int]$id,[string]$draft) {
    Keys '{ESC}'
    $null=Await {[OmniboxFixture]::PopupHeight($owner) -eq 0} 'popup closed via Escape'
    if(![OmniboxFixture]::Focused($owner,$id) -or [OmniboxFixture]::EditText($owner,$id) -cne $draft){
        throw 'Esc did not preserve focus and typed text'
    }
    Check-Requests
}
function Choose([int]$index,[bool]$request=$true,[string]$via='{DOWN}') {
    if($request){$expect[$index]++}
    Keys ($via+'{ENTER}');Loaded $index
    $null=Await {[OmniboxFixture]::PopupHeight($owner) -eq 0} 'selected popup closed'
}
function Text-Profile {
    try {[IO.File]::ReadAllText($prefs)} catch [IO.IOException] {''}
}
function Assert-OneTab([int]$index) {
    $url=$origin.Url($index)
    $found=@(((Text-Profile) -split '\r?\n') | Where-Object {$_.StartsWith("T$tab") -and $_.EndsWith("$tab$url")})
    if($found.Count -ne 1){throw "Expected exactly one saved tab at fixture address $index; got $($found.Count)"}
}
try {
    $null=[IO.Directory]::CreateDirectory($profile)
    $seed=@('NOIVARD4',"S$($tab)1","A$($tab)0",'N',"O$($tab)0$($tab)0","O$($tab)14$($tab)1","O$($tab)27$($tab)0",
        "O$($tab)29$($tab)0","T$($tab)Redis cover$($tab)$($origin.Url(0))","T$($tab)Saffron background$($tab)$($origin.Url(1))",
        "V$($tab)History Sage$($tab)$($origin.Url(2))","B$($tab)Orchid bookmark$($tab)$($origin.Url(3))",
        "P$($tab)Indigo shortcut$($tab)$($origin.Url(7))")
    [IO.File]::WriteAllText($prefs,($seed -join $nl)+$nl,$utf8)
    $libJson=(@{version=1;last_id=2;reading=@(@{id=1;label='Midnight reading';url=$origin.Url(4);read=$false});sets=@(
        @{id=2;name='Granite constellation';selected=0;tabs=@(
        @{label='Lynx project tab';url=$origin.Url(5);muted=$false;pinned=$false;zoom=100},
        @{label='Unloaded set tab';url=$origin.Url(8);muted=$false;pinned=$false;zoom=100})}
    )}|ConvertTo-Json -Depth 8 -Compress)
    [IO.File]::WriteAllText($lib,$libJson,$utf8)
    if($FixtureOnly){
        $w=[Net.WebClient]::new();$w.Proxy=$null
        try {
            $response=$w.DownloadString($origin.Url(2))
            if(!$response.Contains($origin.Title(2))){throw 'Unexpected origin fixture response'}
            $expect[2]++;Check-Requests
            $client=[Net.Sockets.TcpClient]::new()
            try {$client.Connect('127.0.0.1',([uri]$proxy.Url).Port);$null=Await {$proxy.Attempts -eq 1} 'proxy sink detects traffic'}
            finally {$client.Dispose()}
            if((Get-Content -Raw -LiteralPath $lib|ConvertFrom-Json).sets[0].tabs[1].url -ne $origin.Url(8)){throw 'Synthetic library roundtrip failed'}
        } finally {$w.Dispose()}
        'PASS: compiled popup/edit helpers; profile, library, loopback HTTP and proxy sink fixtures. No Windows GUI executed.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on a disposable interactive Windows desktop with WebView2'}
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'){
        $save[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
    }
    $env:LOCALAPPDATA=$root;$env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'runtime'
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --proxy-server='+$proxy.Url+
        ' --proxy-bypass-list=127.0.0.1;localhost --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    $shell=New-Object -ComObject WScript.Shell
    $p=Start-Process -FilePath $exe -PassThru
    $owner=Await {if($p.MainWindowHandle){$p.MainWindowHandle}} 'regular owner'
    $null=$shell.AppActivate($p.Id)
    $null=Await {[OmniboxFixture]::Focused($owner,102)} 'restored start screen'
    $before=$proxy.Attempts
    Entry 102 'sage history'
    Keys '{DOWN}{UP}'; Escape-Draft 102 'sage history'
    Entry 102 'history sage'
    if($proxy.Attempts -ne $before){throw 'Start suggestions contacted the proxy before activation'}
    Choose 2
    # Idle address focus surfaces only the seeded Start shortcut. Merely
    # opening/dismissing the popup cannot navigate or erase the current URL.
    Keys '^l'
    $null=Await {[OmniboxFixture]::PopupHeight($owner) -gt 0} 'idle quick access for a loaded page'
    Check-Requests
    Escape-Draft 101 ($origin.Url(2))
    Keys '^l'
    $null=Await {[OmniboxFixture]::PopupHeight($owner) -gt 0} 'quick access reopened'
    Choose 7
    Entry 101 'orchid bookmark'
    [ServiceSmoke]::ClickLivePage($owner)
    $null=Await {[OmniboxFixture]::PopupHeight($owner) -eq 0 -and ![OmniboxFixture]::Focused($owner,101)} 'popup closed on page focus'
    Check-Requests
    Entry 101 'bookmark orchid'
    # Up from the unselected draft wraps past raw Search to the local hit.
    Choose 3 $true '{UP}{UP}'
    # Warm existing tab, leave it running, then switch from omnibox.
    $expect[0]++;Keys '^2';Loaded 0
    Keys '^1';Loaded 3
    Entry 101 't/00 127.0.0.1'
    Choose 0 $false
    Assert-OneTab 0
    Keys '^t'
    Entry 102 'background saffron'
    Choose 1
    Assert-OneTab 1
    Keys '^t'
    Entry 101 'reading midnight'
    Choose 4
    Entry 101 'constellation granite'
    Choose 5
    Assert-OneTab 5
    Assert-OneTab 8
    Entry 101 'shortcut indigo'
    Choose 7
    # No arrow selection: raw URL and free query follow normal Enter behavior.
    Entry 101 ($origin.Url(6)) $false
    $expect[6]++;Keys '{ENTER}';Loaded 6
    $attemptsBeforeSearch=$proxy.Attempts
    Entry 101 'violet search phrase'
    if($proxy.Attempts -ne $attemptsBeforeSearch){throw 'Typing the free query triggered a network request'}
    Keys '{ENTER}'
    $rawSearch='https://www.google.com/search?q=violet%20search%20phrase'
    $null=Await {[OmniboxFixture]::EditText($owner,101) -ceq $rawSearch -or (Text-Profile).Contains($rawSearch)} 'untouched Enter encoded a web search'
    $null=Await {$proxy.Attempts -gt $attemptsBeforeSearch} 'explicit search reached the closed local proxy only'
    Check-Requests
    Close-Preview;$p=$null
    Assert-OneTab 0;Assert-OneTab 1;Assert-OneTab 8
    $beforePrefs=(Get-FileHash -LiteralPath $prefs).Hash
    $beforeLib=(Get-FileHash -LiteralPath $lib).Hash
    $p=Start-Process -FilePath $exe -ArgumentList '--private' -PassThru
    $owner=Await {if($p.MainWindowHandle){$p.MainWindowHandle}} 'private owner'
    $null=$shell.AppActivate($p.Id)
    $null=Await {$p.MainWindowTitle -like '*Приватно*'} 'private start'
    $before=$proxy.Attempts
    foreach($id in 102,101){
        Entry $id 'cotton xenon'
        $baseline=[OmniboxFixture]::PopupHeight($owner)
        Escape-Draft $id 'cotton xenon'
        foreach($query in 'sage history','orchid bookmark','midnight reading','granite constellation','saffron background'){
            Entry $id $query
            if([OmniboxFixture]::PopupHeight($owner) -ne $baseline){throw "Ordinary source exposed in private edit: $query"}
            Escape-Draft $id $query
        }
    }
    # After clearing the edit in a private window, the ordinary Start
    # shortcut must not appear, even though it is still present on disk.
    Keys '^l'
    [OmniboxFixture]::Input($owner,101,'')
    Start-Sleep -Milliseconds 250
    if([OmniboxFixture]::PopupHeight($owner) -ne 0){throw 'Quick access exposed ordinary pins in a private window'}
    if($proxy.Attempts -ne $before){throw 'Private suggestion typing triggered outbound proxy traffic'}
    Close-Preview;$p=$null
    if((Get-FileHash -LiteralPath $prefs).Hash -cne $beforePrefs -or (Get-FileHash -LiteralPath $lib).Hash -cne $beforeLib){
        throw 'Private suggestion typing modified the ordinary profile'
    }
    Check-Requests
    'PASS: Start+address, no prefetch, Escape/focus, switch without clone, history/bookmark/reading/set/shortcut, raw URL/search, private isolation.'
} finally {
    if($p){if(!$p.HasExited){$p.Kill();$null=$p.WaitForExit(10000)};$p.Dispose()}
    foreach($k in $save.Keys){[Environment]::SetEnvironmentVariable($k,$save[$k],'Process')}
    $origin.Dispose();$proxy.Dispose()
    if(Test-Path -LiteralPath $root){
        for($i=0;$i -lt 12;$i++){
            try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop;break}
            catch{if($i -eq 11){Write-Warning 'Could not remove the unique synthetic fixture'}else{Start-Sleep -Milliseconds 400}}
        }
    }
}
