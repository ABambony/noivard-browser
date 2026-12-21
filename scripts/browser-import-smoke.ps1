# Synthetic, explicit file imports on a disposable interactive Windows desktop.
# Run with the exact unpacked Preview EXE (beside its WebView2Loader.dll).
[CmdletBinding()]
param([string]$PreviewExe,[switch]$FixtureOnly)
$ErrorActionPreference='Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'),(Join-Path $PSScriptRoot 'browser-import-fixture.cs')
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-import-smoke-'+[guid]::NewGuid().ToString('N'))
$guard=[ImportTripwire]::new()
$utf8=[Text.UTF8Encoding]::new($false)
$proc=$null
$saved=@{}
$tab=[char]9
$nl=[char]10
$protected='https://seed.example.test/preserved'
function Save-Utf8([string]$path,[string]$data) {
    $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $path))
    [IO.File]::WriteAllText($path,$data,$utf8)
}
function Await([scriptblock]$probe,[string]$what) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if($proc){$proc.Refresh();if($proc.HasExited){throw "Unexpected Preview exit: $($proc.ExitCode)"}}
        $result=& $probe
        if($result){return $result}
        Start-Sleep -Milliseconds 80
    }while($timer.Elapsed.TotalSeconds -lt 20)
    throw "Timed out: $what"
}
function Hash([string]$path) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash }
function Check-Inert {
    Start-Sleep -Milliseconds 400
    if($guard.Attempts -ne 0){throw "Imported address or HTML resource initiated $($guard.Attempts) connection(s) before explicit opening"}
}
function Owned-Dialog([string]$caption) {
    Await { $h=[ImportUi]::Dialog($owner,$proc.Id,$caption);if($h -ne [IntPtr]::Zero){$h} } "owned dialog: $caption"
}
function Import-File([string]$query,[string]$file,[string]$token,[bool]$accept) {
    $null=$shell.AppActivate($proc.Id)
    $null=Await { [ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner) } 'foreground fixture window'
    [ImportUi]::Search($owner,$query)
    Start-Sleep -Milliseconds 350
    # Uses Win32 click to focus the native edit and Down+Enter to invoke the
    # first search result in the actual browser, not a hidden command hook.
    [ServiceSmoke]::SelectFirstSettingsResult($owner)
    $dialog=Owned-Dialog ($query+' —')
    [ImportUi]::OpenFile($dialog,$file)
    $preview=Owned-Dialog 'NOIVARD'
    if(![ImportUi]::HasConfirmationButtons($preview) -or [ImportUi]::DefaultButton($preview) -ne 7){throw "Expected a Yes/No preview defaulting to No for $query"}
    $body=[ImportUi]::MessageText($preview)
    if(!$body.Contains($token) -or $body.Contains('MIGRATION-BLOCKED')){
        throw "Missing expected summary or carrying protected fixture data: $query"
    }
    Check-Inert
    [ImportUi]::ClickButton($preview, $(if($accept){6}else{7}))
    $null=Await { [ImportUi]::Dialog($owner,$proc.Id,'NOIVARD') -eq [IntPtr]::Zero } 'confirmation dismissed'
    Check-Inert
}
function Profile-Text {
    try{[IO.File]::ReadAllText($profile)}catch [IO.IOException]{''}
}
function Check-Preservation {
    $body=Profile-Text
    foreach($row in @(
        "B$($tab)Existing bookmark$($tab)$protected",
        "V$($tab)Existing visit$($tab)$protected",
        "O$($tab)1$($tab)0","O$($tab)14$($tab)1","O$($tab)15$($tab)1",
        "O$($tab)29$($tab)0","O$($tab)49$($tab)0"
    )){
        if(($body -split '\r?\n') -cnotcontains $row){throw "Lost a pre-existing protected preference/history/bookmark: $row"}
    }
    # No URL from tabs, bookmarks, settings or history becomes an opened tab.
    $opened=@(($body -split '\r?\n')|Where-Object {$_.StartsWith("T$tab")})
    if($opened.Count){throw 'A migration unexpectedly restored the imported addresses as live tabs'}
    foreach($file in @($profile,$library,$bookmarkFile)){
        if(Test-Path -LiteralPath $file){
            $text=[IO.File]::ReadAllText($file)
            if($text.Contains('MIGRATION-BLOCKED') -or $text.Contains('hidden-fixture') -or
               $text.Contains('unvisited-fixture')){throw "Protected synthetic content ended up in $([IO.Path]::GetFileName($file))"}
        }
    }
}
try {
    $inputDir=Join-Path $root 'explicit exports with spaces'
    $null=[IO.Directory]::CreateDirectory($inputDir)
    $local=Join-Path $root 'fake LocalAppData'
    $roaming=Join-Path $root 'fake AppData'
    $bookmarkSource=Join-Path $inputDir 'synthetic Firefox bookmarks.html'
    $tabSource=Join-Path $inputDir 'Fixture tabs.txt'
    $chromeHistory=Join-Path $inputDir 'History'
    $firefoxHistory=Join-Path $inputDir 'places.sqlite'
    $settingsSource=Join-Path $inputDir 'Preferences'
    Save-Utf8 $bookmarkSource ('<!DOCTYPE NETSCAPE-Bookmark-file-1><TITLE>Bookmarks</TITLE><H1>Bookmarks</H1><DL><p><DT><A HREF="{0}/imported-bookmark" ICON="{0}/MIGRATION-BLOCKED-icon">Imported bookmark</A></DL>' -f $guard.Url)
    Save-Utf8 $tabSource ((@("$($guard.Url)/safe-tab-a","$($guard.Url)/safe-tab-b","$($guard.Url)/safe-tab-a",
        "$($guard.Url)/reject-tab?access_token=MIGRATION-BLOCKED-token",'file:///MIGRATION-BLOCKED-private','chrome://settings') -join $nl)+$nl)
    Save-Utf8 $settingsSource '{"bookmark_bar":{"show_on_all_tabs":true},"download":{"prompt_for_download":true,"default_directory":"MIGRATION-BLOCKED-folder"},"profile":{"password_manager_enabled":false,"secret":"MIGRATION-BLOCKED-pref"},"session":{"restore_on_startup":4,"startup_urls":["https://MIGRATION-BLOCKED-start.invalid/"]},"safebrowsing":{"enabled":false},"extensions":{"settings":{"marker":"MIGRATION-BLOCKED-extension"}}}'
    [ImportFixtureDb]::Create($chromeHistory,$guard.Url,$false)
    [ImportFixtureDb]::Create($firefoxHistory,$guard.Url,$true)
    foreach($file in @(
        (Join-Path $inputDir 'Login Data'),(Join-Path $inputDir 'Cookies'),(Join-Path $inputDir 'sessionstore.jsonlz4'),
        (Join-Path $local 'Google/Chrome/User Data/Default/Login Data'),
        (Join-Path $local 'Google/Chrome/User Data/Default/Network/Cookies'),
        (Join-Path $local 'Google/Chrome/User Data/Default/Cache/noivard-canary'),
        (Join-Path $roaming 'Mozilla/Firefox/Profiles/fixture/logins.json'),
        (Join-Path $roaming 'Mozilla/Firefox/Profiles/fixture/cookies.sqlite')
    )){
        Save-Utf8 $file "MIGRATION-BLOCKED-never-import"
    }
    $originals=@{}
    Get-ChildItem -LiteralPath $root -Recurse -File | ForEach-Object {$originals[$_.FullName]=Hash $_.FullName}
    if($FixtureOnly){
        if($originals.Count -ne 13){throw 'Synthetic fixture was not fully created'}
        $head=[IO.File]::ReadAllBytes($chromeHistory)
        if([Text.Encoding]::ASCII.GetString($head,0,15) -ne 'SQLite format 3') {throw 'Missing SQLite header'}
        $client=[Net.Sockets.TcpClient]::new()
        try {$client.Connect('127.0.0.1',([uri]$guard.Url).Port);$null=Await {$guard.Attempts -eq 1} 'loopback tripwire negative control'}
        finally {$client.Dispose()}
        Write-Output 'PASS: all synthetic inputs, SQLite, profile canaries and tripwire. No Windows UI executed.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on a disposable interactive Windows desktop with WebView2'}
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    $profileDir=Join-Path $local 'NOIVARD Studio/Preview'
    $profile=Join-Path $profileDir 'profile.txt'
    $library=Join-Path $profileDir 'library.json'
    $bookmarkFile=Join-Path $profileDir 'bookmark-folders-v1.json'
    $seed=@('NOIVARD4',"S$($tab)1","A$($tab)0",'N',"O$($tab)1$($tab)0",
        "O$($tab)10$($tab)0","O$($tab)14$($tab)1","O$($tab)15$($tab)1","O$($tab)26$($tab)0",
        "O$($tab)27$($tab)0","O$($tab)29$($tab)0","O$($tab)49$($tab)0",
        "B$($tab)Existing bookmark$($tab)$protected","V$($tab)Existing visit$($tab)$protected")
    Save-Utf8 $profile (($seed -join $nl)+$nl)
    Save-Utf8 $library ('{"version":1,"last_id":1,"reading":[{"id":1,"title":"Existing article","label":"Existing article","url":"'+$protected+'","read":false}],"sets":[]}')
    foreach($k in 'LOCALAPPDATA','APPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS') {
        $saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
    }
    $env:LOCALAPPDATA=$local; $env:APPDATA=$roaming
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'test runtime only'
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    $proc=Start-Process -FilePath $exe -PassThru
    $owner=Await { if($proc.MainWindowHandle -ne [IntPtr]::Zero){$proc.MainWindowHandle} } 'Preview window'
    $shell=New-Object -ComObject WScript.Shell
    $null=$shell.AppActivate($proc.Id)
    $null=Await {[ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)} 'foreground Preview'
    $shell.SendKeys('^,')
    $null=Await {$proc.MainWindowTitle -like 'Основные*'} 'Settings'
    Check-Inert
    $initialTabLibrary=Hash $library
    Import-File 'Импорт вкладок' $tabSource 'Вкладки: 2' $false
    if((Hash $library) -cne $initialTabLibrary){throw 'Cancel changed the tab-set library'}
    Import-File 'Импорт вкладок' $tabSource 'Вкладки: 2' $true
    $null=Await {(Hash $library) -cne $initialTabLibrary} 'saved tab set'
    $stored=Get-Content -Raw -LiteralPath $library | ConvertFrom-Json
    if($stored.sets.Count -ne 1 -or $stored.sets[0].name -cne 'Fixture tabs' -or
        $stored.sets[0].tabs.Count -ne 2 -or $stored.sets[0].tabs[0].url -cne "$($guard.Url)/safe-tab-a" -or
        $stored.sets[0].tabs[1].url -cne "$($guard.Url)/safe-tab-b" -or $stored.reading[0].url -cne $protected){
        throw 'Expected an inert named set in order, alongside the existing reading list'
    }
    Import-File 'Импорт истории' $chromeHistory 'Будет добавлено: 1' $true
    $null=Await {(Profile-Text).Contains("$($guard.Url)/chromium-history")} 'Chromium history saved'
    Import-File 'Импорт истории' $firefoxHistory 'Будет добавлено: 1' $true
    $null=Await {(Profile-Text).Contains("$($guard.Url)/firefox-history")} 'Firefox history saved'
    Import-File 'Импорт настроек' $settingsSource 'Изменятся настройки' $true
    $null=Await {(Profile-Text).Contains("O$($tab)10$($tab)1") -and (Profile-Text).Contains("O$($tab)26$($tab)1")} 'allowlisted settings saved'
    Import-File 'Импорт закладок' $bookmarkSource 'Закладки: 1' $true
    $null=Await {(Test-Path -LiteralPath $bookmarkFile) -and [IO.File]::ReadAllText($bookmarkFile).Contains("$($guard.Url)/imported-bookmark")} 'bookmark saved'
    Check-Preservation
    Check-Inert
    if(!$proc.CloseMainWindow() -or !$proc.WaitForExit(12000) -or $proc.ExitCode -ne 0){throw 'Graceful close failed'}
    $proc.Dispose();$proc=$null
    Check-Preservation
    Check-Inert
    # Private Settings exposes no working file import and never changes the
    # actual Preview's disposable regular profile or the browser-source files.
    $privateProtected=@{}
    foreach($path in @($profile,$library,$bookmarkFile)){$privateProtected[$path]=Hash $path}
    $proc=Start-Process -FilePath $exe -ArgumentList '--private' -PassThru
    $owner=Await { if($proc.MainWindowHandle -ne [IntPtr]::Zero){$proc.MainWindowHandle} } 'private Preview window'
    $null=$shell.AppActivate($proc.Id)
    $null=Await { [ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner) } 'foreground private Preview'
    $shell.SendKeys('^,')
    $null=Await { $proc.MainWindowTitle -like 'Основные*Приватно*' } 'private Settings'
    foreach($query in 'Импорт вкладок','Импорт истории','Импорт настроек','Импорт закладок'){
        [ImportUi]::Search($owner,$query)
        Start-Sleep -Milliseconds 350
        [ServiceSmoke]::SelectFirstSettingsResult($owner)
        Start-Sleep -Milliseconds 250
        if([ImportUi]::Dialog($owner,$proc.Id,$query) -ne [IntPtr]::Zero){
            throw "Private Settings opened a file picker for $query"
        }
    }
    if(!$proc.CloseMainWindow() -or !$proc.WaitForExit(12000) -or $proc.ExitCode -ne 0){throw 'Graceful private close failed'}
    $proc.Dispose();$proc=$null
    Check-Inert
    foreach($path in $privateProtected.Keys){if((Hash $path) -cne $privateProtected[$path]){throw 'Private Settings modified the ordinary profile'}}
    foreach($path in $originals.Keys){if((Hash $path) -cne $originals[$path]){throw 'Source export or synthetic canary modified'}}
    Write-Output 'PASS: native file picker, cancel, four import types, protected canaries, local history/sets/settings/bookmarks, and no automatic opening.'
} finally {
    if($proc){if(!$proc.HasExited){$proc.Kill();$null=$proc.WaitForExit(10000)};$proc.Dispose()}
    foreach($k in $saved.Keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
    $guard.Dispose()
    if(Test-Path -LiteralPath $root){
        for($i=0;$i -lt 12;$i++){
            try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop;break}
            catch{if($i -eq 11){Write-Warning 'Could not remove the unique synthetic fixture directory'}else{Start-Sleep -Milliseconds 400}}
        }
    }
}
