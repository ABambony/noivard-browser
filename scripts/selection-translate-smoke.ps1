# Synthetic selected-text translation QA. The local proxy never forwards a
# provider request. Clipboard sequence numbers only: never read or set data.
[CmdletBinding()] param(
    [string]$PreviewExe,
    [switch]$FixtureOnly,
    [switch]$InstalledDisposableRunner,
    [string]$ExpectedExeSha256,
    [hashtable]$TranslationBroker,
    [ref]$NativeStage,
    [ref]$CancellationProxyEvidence,
    [ref]$PreOrdinaryConnectEvidence
)
$ErrorActionPreference='Stop'
function Set-TranslationNativeStage([string]$Stage) {
    if($NativeStage){$NativeStage.Value=$Stage}
}
Set-TranslationNativeStage 'bootstrap'
. (Join-Path $PSScriptRoot 'page-tools-profile.ps1')
. (Join-Path $PSScriptRoot 'smoke-medium-browser.ps1')
. (Join-Path $PSScriptRoot 'selection-translation-egress.ps1')
. (Join-Path $PSScriptRoot 'selection-translation-broker.ps1')
Import-SmokeMediumBrowser
$installedFixture=$null
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'),(Join-Path $PSScriptRoot 'browser-import-fixture.cs'),
    (Join-Path $PSScriptRoot 'omnibox-fixture.cs'),(Join-Path $PSScriptRoot 'page-tools-fixture.cs'),(Join-Path $PSScriptRoot 'page-tools-origin.cs')
$guardNonce=if($TranslationBroker){[string]$TranslationBroker.nonce}else{[guid]::NewGuid().ToString('N')}
$guardPath="/translation-guard-$guardNonce"
$guardProofPath="/translation-guard-proof-$guardNonce"
$privateTestPath="/translate-private-$guardNonce"
$s=[PageToolsOrigin]::new($guardNonce);$trip=[ImportTripwire]::new($true)
$p=$null;$provider=$null;$guard=$null;$loopbackProbe=$null;$runtimeProcess=$null;$ordinaryRuntimeProcess=$null;$ordinaryWorker=$null;$firewallName=$null;$fenceAuthorized=$false;$saved=@{}
$positiveParentId=0;$positiveStart=$null
$t=[char]9;$n=[char]10;$utf8=[Text.UTF8Encoding]::new($false)
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-translation-'+[guid]::NewGuid().ToString('N'))
$profile=Join-Path $root 'NOIVARD Studio/Preview'
function Await([scriptblock]$probe,[string]$what,[int]$seconds=22) {
    $d=[Diagnostics.Stopwatch]::StartNew()
    do{
        if($p){$p.Refresh();if($p.HasExited){throw "Browser exited before $what"}}
        $r=& $probe;if($r){return $r};Start-Sleep -Milliseconds 80
    }while($d.Elapsed.TotalSeconds -lt $seconds)
    throw "Timed out: $what"
}
function Assert-FixtureForeground {
    if([PageToolsFixture]::ReadyBrowserFrame($p.Id) -ne $owner -or
       [ServiceSmoke]::GetForegroundWindow() -ne $owner){
        throw 'Refusing input outside the exact visible fixture browser'
    }
}
function Focus-FixtureBrowser {
    # A newly created WebView can change activation after the HWND first appears.
    # Reacquire after document readiness; never send keys to acquire focus.
    $activation=[Diagnostics.Stopwatch]::StartNew()
    $null=Await {
        if([PageToolsFixture]::ReadyBrowserFrame($p.Id) -ne $owner){
            throw 'Lost the unique fixture browser frame while acquiring focus'
        }
        if([ServiceSmoke]::GetForegroundWindow() -eq $owner){return $true}
        if($activation.ElapsedMilliseconds -ge 240){
            $null=$shell.AppActivate($p.Id)
            $activation.Restart()
        }
        return $false
    } 'verified fixture browser foreground' 8
    Assert-FixtureForeground
}
function Click-FixturePage([double]$x,[double]$y,[bool]$right) {
    Assert-FixtureForeground
    [PageToolsFixture]::ClickPage($owner,$x,$y,$right)
}
function Keys([string]$text,[IntPtr]$popup=[IntPtr]::Zero) {
    if($popup -ne [IntPtr]::Zero -and [PageToolsFixture]::Owned($owner,'NOIVARDPopup') -ne $popup){
        throw 'Refusing keys after the verified fixture popup changed'
    }
    Assert-FixtureForeground
    $shell.SendKeys($text)
}
function Assert-ArmedLoopbackLive {
    if($guard.HasExited -or $runtimeProcess.HasExited){
        Set-TranslationNativeStage 'armed-loopback-guard-exit'
        throw 'Attested private guard or runtime exited during the fenced loopback check'
    }
    if($loopbackProbe.HasExited){
        Set-TranslationNativeStage 'armed-loopback-probe-exit'
        throw 'Synthetic private loopback probe exited before the required checks'
    }
}
function New-Browser([string[]]$options) {
    Start-VerifiedMediumBrowser -Executable $exe -Arguments $options -Installed:$InstalledDisposableRunner `
        -ExpectedExeSha256 $ExpectedExeSha256
}
function Invoke-TranslationFencedCanary([switch]$Fenced) {
    if(!$fenceAuthorized){throw 'Reserved HTTPS canary cannot launch before the egress fence'}
    $url=if($Fenced){'https://noivard-translation-fenced-proxy.test/'}else{'https://noivard-translation-proxy.test/'}
    $counter=if($Fenced){{ $trip.TranslationFencedCanaries }}else{{ $trip.TranslationCanaries }}
    Set-TranslationNativeStage 'armed-loopback-launch'
    if((& $counter) -ne 0){throw 'Unexpected reserved CONNECT before its own fenced launch'}
    # Script scope allows the outer finally to close this exact child even on exception.
    $script:loopbackProbe=New-Browser @('--private','--new-window',$url)
    Set-TranslationNativeStage 'armed-loopback-frame'
    $probeFrame=Await {
        Assert-ArmedLoopbackLive
        $h=[PageToolsFixture]::ReadyBrowserFrame($loopbackProbe.Id)
        if($h -ne [IntPtr]::Zero){$h}
    } 'visible enabled frame of the exact fenced loopback process'
    Set-TranslationNativeStage 'armed-loopback-connect'
    $null=Await {
        Assert-ArmedLoopbackLive
        (& $counter) -gt 0
    } 'fresh distinct reserved loopback CONNECT under the active egress block'
    Set-TranslationNativeStage 'armed-loopback-runtime'
    $armedRuntime=Get-TranslationPrivateRuntime $privateWeb
    if(!$armedRuntime -or $armedRuntime.ProcessId -ne $runtimeProcess.Id -or
       $armedRuntime.CreationDate -ne $runtime.CreationDate -or $armedRuntime.ExecutablePath -cne $runtimeImage){
        throw 'The attested private runtime changed during the fenced loopback check'
    }
    Assert-ArmedLoopbackLive
    Set-TranslationNativeStage 'armed-loopback-close-post'
    [PageToolsFixture]::CloseBrowserFrame($loopbackProbe.Id,$probeFrame)
    Set-TranslationNativeStage 'armed-loopback-close-wait'
    if(!$loopbackProbe.WaitForExit(12000)){throw 'Synthetic fenced loopback browser did not close'}
    Set-TranslationNativeStage 'armed-loopback-close-exit-code'
    if($loopbackProbe.ExitCode -ne 0){throw 'Synthetic fenced loopback browser did not close cleanly'}
    $loopbackProbe.Dispose();$script:loopbackProbe=$null
}
function Modal {
    Await {
        $h=[ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста')
        if($h -ne [IntPtr]::Zero){$h}
    } 'owned translation consent'
}
function Menu {
    Await {
        $h=[PageToolsFixture]::Owned($owner,'NOIVARDPopup')
        if($h -ne [IntPtr]::Zero){$h}
    } 'browser-owned context popup'
}
function Menu-Gone {
    $null=Await {[PageToolsFixture]::Owned($owner,'NOIVARDPopup') -eq [IntPtr]::Zero} 'owned context popup dismissed'
}
function Assert-FixtureConsent([IntPtr]$dialog) {
    if([ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne $dialog -or
       [ServiceSmoke]::GetForegroundWindow() -ne $dialog){
        throw 'Refusing to read or click a different consent dialog'
    }
}
function Select-FixtureSnippet([string]$phase) {
    Set-TranslationNativeStage "$phase-select"
    Assert-FixtureForeground
    $previousTitle=$p.MainWindowTitle
    # A second click on already-selected text clears it in Chromium.
    # Deselect at a known empty point, then use the span's native atomic selection.
    Click-FixturePage .80 .16 $false
    Start-Sleep -Milliseconds 50
    Click-FixturePage .36 .16 $false
    $title=Await {
        $current=$p.MainWindowTitle
        if($current -cne $previousTitle -and $current -cmatch '\AProbe-(?:Selected|Selection-(?:range-count|collapsed|mismatch))-[1-4](?![0-9])'){
            $current
        }
    } 'fresh native synthetic text selection'
    if($title -cmatch '\AProbe-Selection-(range-count|collapsed|mismatch)-[1-4](?![0-9])'){
        Set-TranslationNativeStage "$phase-select-$($Matches[1])"
        throw 'The native click did not select exactly the synthetic text'
    }
    $serial=[regex]::Match($title,'\AProbe-Selected-([1-4])(?![0-9])')
    if(!$serial.Success){throw 'No bounded fresh synthetic selection identifier'}
    return [int]$serial.Groups[1].Value
}
function Get-PrivateFixtureWitness([ValidateSet('selection','context','chord')][string]$Kind) {
    # One fresh fixture document, one actual first selection serial, only a
    # fixed categorical receipt. No private document title or content readout.
    if($s.Loads($privateTestPath) -ne 1){return 'ambiguous'}
    $observed=$null
    foreach($serial in 1..4){
        foreach($category in 'ready','hit','range-count','collapsed','mismatch'){
            $count=$s.Loads("$privateTestPath/$Kind/$serial/$category")
            if($count -gt 1 -or ($count -eq 1 -and ($observed -or $serial -ne 1))){return 'ambiguous'}
            if($count -eq 1){$observed=$category}
        }
    }
    return $observed
}
function Assert-PrivateFixtureWitness([ValidateSet('selection','context','chord')][string]$Kind,[switch]$Settled) {
    Set-TranslationNativeStage "private-witness-$Kind"
    $observed=if($Settled){Get-PrivateFixtureWitness $Kind}
        else{Await {Get-PrivateFixtureWitness $Kind} "one fresh synthetic private $Kind receipt"}
    if($observed -cne 'ready'){
        $category=if($observed -cin 'hit','range-count','collapsed','mismatch','ambiguous'){$observed}else{'missing'}
        Set-TranslationNativeStage "private-witness-$Kind-$category"
        throw 'Private fixture did not prove the exact native selected-text gesture'
    }
}
function Context-Witness([int]$sequence) {
    # This is only a synthetic loopback marker, never selection text or a URL
    # read from the browser. A deferred menu can delay the event until dismissal.
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do{
        $observed=$null
        foreach($category in 'ready','hit','range-count','collapsed','mismatch'){
            $count=$s.Loads("/translate-context-$sequence-$category")
            if($count -gt 1 -or ($count -eq 1 -and $observed)){return 'witness-ambiguous'}
            if($count -eq 1){$observed=$category}
        }
        if($observed){return $observed}
        Start-Sleep -Milliseconds 80
    }while($clock.Elapsed.TotalSeconds -lt 3)
    return 'no-witness'
}
function Preview-Selection([string]$name,[string]$phase) {
    Set-TranslationNativeStage "$phase-foreground"
    Focus-FixtureBrowser
    $serial=Select-FixtureSnippet $phase
    $beforeMutation=$s.Loads("/translate-mutation-$serial")
    Set-TranslationNativeStage "$phase-shortcut"
    Assert-FixtureForeground
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    Set-TranslationNativeStage "$phase-dialog-discovery"
    $dlg=Modal
    Set-TranslationNativeStage "$phase-dialog-foreground"
    $null=Await {[ServiceSmoke]::GetForegroundWindow() -eq $dlg} 'foreground consent only'
    Assert-FixtureConsent $dlg
    Set-TranslationNativeStage "$phase-mutation"
    $null=Await {$s.Loads("/translate-mutation-$serial") -eq $beforeMutation+1} 'real page selection mutation after the trusted chord'
    $layout=[ImportUi]::TranslationLayout($owner,$p.Id,$dlg)
    if($layout -cne 'ready'){
        Set-TranslationNativeStage "$phase-button-$layout"
        throw "Consent native control layout could not be verified: $layout"
    }
    Set-TranslationNativeStage "$phase-text"
    $text=[ImportUi]::TranslationText($owner,$p.Id,$dlg)
    if($text.Count -ne 3 -or $text[0] -cne '«Ordinary selected thyme»' -or
       $text[1] -cne "Перевод через $name" -or
       !$text[2].Contains('NOIVARD не отправляет выделенный текст.') -or
       !$text[2].Contains('Сайт откроется в отдельном приватном окне.')){
        throw 'Consent did not preview exactly the approved synthetic text/provider and disclosure'
    }
    Assert-FixtureConsent $dlg
    return $dlg
}
function Assert-TranslationDefault([IntPtr]$dialog,[string]$phase,[switch]$Enter) {
    Set-TranslationNativeStage "$phase-button"
    if($Enter){$verification=[ImportUi]::PressTranslationCancelEnter($owner,$p.Id,$dialog)}
    else{$verification=[ImportUi]::TranslationCancelState($owner,$p.Id,$dialog)}
    if($verification -cnotin 'ready-dm','ready-style'){
        Set-TranslationNativeStage "$phase-button-$verification"
        throw "Consent default could not be verified: $verification"
    }
}
function Provider-Children {
    @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId=$($p.Id)" |
        Where-Object {$_.ExecutablePath -eq $exe})
}
# The non-forwarding proxy can receive an accepted TCP socket without any
# request. Wait briefly for classification before interpreting a boundary;
# the raw total remains available in categorical evidence.
function Read-TranslationProbe([ref]$Settled) {
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $changed=0L;$last=-1
    do{
        $snap=$trip.TranslationSnapshot()
        if($snap.Accepted -ne $last){$last=$snap.Accepted;$changed=$watch.ElapsedMilliseconds}
        if($snap.Pending -eq 0 -and $watch.ElapsedMilliseconds-$changed -ge 105){
            $Settled.Value=$true
            return $snap
        }
        Start-Sleep -Milliseconds 25
    }while($watch.ElapsedMilliseconds -lt 1400)
    $Settled.Value=$false
    return $snap
}
function Assert-TranslationProxy([string]$Stage,$Before,[switch]$PrePermit,[switch]$AllowFencedDeepL) {
    if($ordinaryRuntimeProcess -and $ordinaryRuntimeProcess.HasExited){
        Set-TranslationNativeStage 'ordinary-runtime-fence'
        throw 'Ordinary fixture runtime exited while testing translation'
    }
    $settled=$false
    $now=Read-TranslationProbe ([ref]$settled)
    # Only empty/no-byte sockets, fixture canaries and the exact separately
    # proved SmartScreen CONNECT can be ambient. Every unproved CONNECT,
    # other request or invalid partial line still fails this closed proxy.
    $wrongProvider=if($PrePermit){$now.Providers -ne 0}
        elseif($AllowFencedDeepL){$now.Google -ne 0 -or $now.Yandex -ne 0 -or $now.DeepL -lt $Before.DeepL}
        else{$now.Providers -ne $Before.Providers}
    if(!$settled -or $wrongProvider -or $now.UnclassifiedData -ne $Before.UnclassifiedData){
        Set-TranslationNativeStage "$Stage-net-$($now.Delta($Before))"
        throw 'Forbidden or unclassified data reached the strictly non-forwarding fixture proxy'
    }
    return $now
}
function Assert-NoTranslation([string]$Stage,$BeforeProxy,[uint32]$BeforeClip) {
    Set-TranslationNativeStage $Stage
    $wait=[Diagnostics.Stopwatch]::StartNew()
    do{
        if([ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero -or
            @(Provider-Children).Count -ne 0 -or
            [PageToolsFixture]::GetClipboardSequenceNumber() -ne $BeforeClip){
            throw 'A prohibited shortcut produced a consent or handoff'
        }
        $fast=$trip.TranslationSnapshot()
        if($fast.Providers -ne $BeforeProxy.Providers -or $fast.UnclassifiedData -ne $BeforeProxy.UnclassifiedData){
            $null=Assert-TranslationProxy $Stage $BeforeProxy
        }
        Start-Sleep -Milliseconds 80
    }while($wait.ElapsedMilliseconds -lt 2200)
    $null=Assert-TranslationProxy $Stage $BeforeProxy
}

function Assert-FrameShortcut([string]$Route,[uint32]$BeforeClip) {
    Set-TranslationNativeStage 'frame-navigation'
    Focus-FixtureBrowser
    Keys '^l'
    Keys ($s.Url+'/'+$Route+'{ENTER}')
    $null=Await {$p.MainWindowTitle -like 'Probe-Translate*' -and $s.Loads('/'+$Route) -eq 1} 'top document with a synthetic frame'
    Focus-FixtureBrowser
    $null=Select-FixtureSnippet 'frame'
    Set-TranslationNativeStage 'frame-selection'
    Click-FixturePage .36 .60 $false
    $null=Await {$p.MainWindowTitle -like 'Probe-Child-Selected*'} 'child document focus and selection'
    Assert-FixtureForeground
    $beforeProxy=Assert-TranslationProxy 'frame-shortcut' $postPositive
    $beforeChord=$s.Loads('/translate-child-chord')
    Set-TranslationNativeStage 'frame-shortcut'
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    $null=Await {$s.Loads('/translate-child-chord') -eq $beforeChord+1} 'actual shortcut delivered to the selected child'
    Assert-NoTranslation 'frame-shortcut' $beforeProxy $BeforeClip
    Click-FixturePage .36 .60 $true
    $popup=Menu
    if([PageToolsFixture]::PagePopupIdentity($owner,$p.Id,$popup) -cne 'generic'){
        throw 'A child context offered an unverified translation action'
    }
    [PageToolsFixture]::DismissPageMenu($owner,$p.Id,$popup)
    Menu-Gone
    Assert-NoTranslation 'frame-context' $beforeProxy $BeforeClip
}
function Close-Browser {
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Graceful browser close failed'}
    $p.Dispose()
}
try{
    if($FixtureOnly){
        # Only the exact EBWebView child is valid; paths are synthetic and no
        # actual running process is queried on fixture-only platforms.
        $parent='C:\noivard synthetic\PrivateWeb'
        $data=$parent+'\EBWebView'
        $launch=('msedgewebview2.exe --user-data-dir="{0}"' -f $data)
        $literal=('msedgewebview2.exe "--user-data-dir={0}"' -f $data)
        if(!(Test-TranslationRuntimeCommand $launch $data) -or !(Test-TranslationRuntimeCommand $literal $data)){
            throw 'Exact browser data directory was not recognized'
        }
        foreach($wrong in @(
            ('msedgewebview2.exe --user-data-dir="{0}"' -f $parent),
            ($launch+' --type=renderer'),
            ($launch+' --user-data-dir=C:\elsewhere'),
            ('msedgewebview2.exe --user-data-dir="{0}\nested"' -f $data),
            ('msedgewebview2.exe --user-data-dir="{0}-sibling"' -f $data),
            ('msedgewebview2.exe --user-data-dir={0}' -f $data))){
            if(Test-TranslationRuntimeCommand $wrong $data){throw 'Accepted a non-exact browser data argument'}
        }
        $client=[Net.WebClient]::new();$client.Proxy=$null
        try{
            try{
                $null=$client.DownloadString($s.Url+$guardProofPath)
                throw 'Local guard was falsely witnessed before the page load'
            }catch [Net.WebException]{
                if(!$_.Exception.Response -or [int]$_.Exception.Response.StatusCode -ne 404){throw}
            }
            $guardHtml=$client.DownloadString($s.Url+$guardPath)
            if(!$guardHtml.Contains('<title>Probe-Translation-Guard</title>') -or
               $guardHtml -match '(?i)(?:<script|<iframe|https?://)' -or $s.Loads($guardPath) -ne 1 -or
               $client.DownloadString($s.Url+$guardProofPath) -cne "NOIVARD-translation-guard-ready-$guardNonce"){
                throw 'Local-only nonce guard proof was not exact'
            }
            $privateMarker="$privateTestPath/selection/1/ready"
            foreach($route in $privateMarker,"$privateTestPath-other"){
                try{
                    $null=$client.DownloadString($s.Url+$route)
                    throw 'Private marker must not be accepted for an absent document or foreign nonce'
                }catch [Net.WebException]{
                    if(!$_.Exception.Response -or [int]$_.Exception.Response.StatusCode -ne 404){throw}
                }
            }
            $privateFixture=$client.DownloadString($s.Url+$privateTestPath)
            if(!$privateFixture.Contains('Probe-Private-Translation') -or $s.Loads($privateTestPath) -ne 1 -or
               $privateFixture -match '(?i)(?:<iframe|https?://)'){
                throw 'Private document must be the unique local synthetic article'
            }
            foreach($kind in 'selection','context','chord'){
                $marker="$privateTestPath/$kind/1/ready"
                $null=$client.DownloadString($s.Url+$marker)
                if($s.Loads($marker) -ne 1 -or $s.Loads("$privateTestPath/$kind/2/ready") -ne 0){
                    throw 'Private marker serials and gesture categories must stay independent'
                }
            }
            $null=$client.DownloadString($s.Url+$privateTestPath)
            try{
                $null=$client.DownloadString($s.Url+$privateMarker)
                throw 'Private marker must not be accepted after the document becomes ambiguous'
            }catch [Net.WebException]{
                if(!$_.Exception.Response -or [int]$_.Exception.Response.StatusCode -ne 404){throw}
            }
            if($s.Loads($privateMarker) -ne 1){throw 'Private marker counter changed after duplicate document'}
            $fixture=$client.DownloadString("$($s.Url)/translate")
            foreach($term in 'Ordinary selected thyme','Neighbor Cedar','Editable Amber','Hidden Rowan'){
                if(!$fixture.Contains($term)){throw 'Missing a synthetic selection control'}
            }
            foreach($category in 'ready','hit','range-count','collapsed','mismatch'){
                $route="/translate-context-2-$category"
                $null=$client.DownloadString("$($s.Url)$route")
                if($s.Loads($route) -ne 1 -or $s.Loads("/translate-context-1-$category") -ne 0){
                    throw 'Synthetic context witness was not recorded independently per attempt'
                }
            }
            $conn=[Net.Sockets.TcpClient]::new()
            try{$conn.Connect('127.0.0.1',([uri]$trip.Url).Port);$null=Await {$trip.Attempts -eq 1} 'closed proxy detects local attempts'}
            finally{$conn.Dispose()}
            foreach($connect in 'unrelated.test','noivard-translation-proxy.test','noivard-translation-fenced-proxy.test',
                'noivard-translation-fenced-proxy.test.invalid','www.deepl.com'){
                $conn=[Net.Sockets.TcpClient]::new()
                try{
                    $conn.Connect('127.0.0.1',([uri]$trip.Url).Port)
                    $bytes=[Text.Encoding]::ASCII.GetBytes("CONNECT ${connect}:443 HTTP/1.1`r`n`r`n")
                    $conn.GetStream().Write($bytes,0,$bytes.Length)
                }finally{$conn.Dispose()}
            }
            $null=Await {
                $trip.Attempts -eq 6 -and $trip.TranslationCanaries -eq 1 -and
                    $trip.TranslationFencedCanaries -eq 1 -and $trip.TranslationProviders -eq 1
            } 'exact and separate fixture CONNECT classifiers'
            $classified=$trip.TranslationSnapshot()
            if($classified.Empty -ne 1 -or $classified.Providers -ne 1 -or $classified.OtherConnect -ne 2 -or
               $classified.OtherData -ne 2 -or $classified.Pending -ne 0){
                throw 'Fixture baseline did not classify empty and unrelated sockets independently'
            }
            $check=[ImportTripwire]::new($true)
            try{
                foreach($line in @(
                    "CONNECT TRANSLATE.GOOGLE.COM:443 HTTP/1.1`r`n",
                    "CONNECT translate.yandex.ru:443 HTTP/1.0`r`n",
                    "GET http://unrelated.test/ HTTP/1.1`r`n",
                    "CONNECT translate.google.com.invalid:443 HTTP/1.1`r`n",
                    "CONNECT www.deepl.com:443 HTTP/1.1`n",
                    "CONNECT translate.yandex.ru:443 HTTP/1.1")){
                    $conn=[Net.Sockets.TcpClient]::new()
                    try{
                        $conn.Connect('127.0.0.1',([uri]$check.Url).Port)
                        $bytes=[Text.Encoding]::ASCII.GetBytes($line)
                        $conn.GetStream().Write($bytes,0,$bytes.Length)
                    }finally{$conn.Dispose()}
                }
                $null=Await {
                    $snap=$check.TranslationSnapshot()
                    $snap.Completed -eq 6 -and $snap.Google -eq 1 -and $snap.Yandex -eq 1 -and
                    $snap.DeepL -eq 0 -and $snap.OtherConnect -eq 1 -and
                    $snap.OtherRequest -eq 1 -and $snap.Invalid -eq 2
                } 'bounded provider union, HTTP and malformed first-line classification'
                if([ImportTripwire]::DocumentedPreOrdinaryCategory('CONFIG.EDGE.SKYPE.COM:443') -cne 'config' -or
                   [ImportTripwire]::DocumentedPreOrdinaryCategory('nav-edge.smartscreen.microsoft.com:443') -cne 'smart-nav' -or
                   [ImportTripwire]::DocumentedPreOrdinaryCategory('nav-edge.smartscreen.microsoft.com:80') -or
                   [ImportTripwire]::DocumentedPreOrdinaryCategory('edge.microsoft.com:443/path') -or
                   [ImportTripwire]::DocumentedPreOrdinaryCategory('edge.microsoft.com.invalid:443') -or
                   [ImportTripwire]::DocumentedPreOrdinaryCategory('arbitrary.smartscreen.microsoft.com:443')){
                    throw 'Preordinary catalog must accept only exact documented HTTPS authorities'
                }
                $offline=$check.FreezePreOrdinaryDiagnostics()
                if($offline.Armed -or $offline.Confirmed -ne 0 -or $offline.Details -match 'dns:' -or
                   $offline.Details -cne 'unknown|unarmed|1'){
                    throw 'Unarmed proxy may not disclose raw authorities or approve background'
                }
                $classify=[ImportTripwire].GetMethod('IsAttributedSmartNav',[Reflection.BindingFlags]'NonPublic,Static')
                $authority='nav-edge.smartscreen.microsoft.com:443'
                if(!$classify.Invoke($null,[object[]]@($authority.ToUpperInvariant(),$true,3)) -or
                   $classify.Invoke($null,[object[]]@($authority,$false,3))){
                    throw 'SmartScreen authority must be exact and armed for this socket'
                }
                foreach($otherOwner in 0,1,2){
                    if($classify.Invoke($null,[object[]]@($authority,$true,$otherOwner))){
                        throw 'SmartScreen classification requires exact disposable process lineage, not image alone'
                    }
                }
                foreach($otherSite in @('nav-edge.smartscreen.microsoft.com:80','ping-edge.smartscreen.microsoft.com:443',
                    'nav-edge.smartscreen.microsoft.com.invalid:443','nav-edge.smartscreen.microsoft.com.:443',
                    'nav-edge.smartscreen.microsoft.com:443/','www.deepl.com:443')){
                    if($classify.Invoke($null,[object[]]@($otherSite,$true,3))){
                        throw 'Unexpected authority was classified as the observed SmartScreen endpoint'
                    }
                }
                $conn=[Net.Sockets.TcpClient]::new()
                try{
                    $conn.Connect('127.0.0.1',([uri]$check.Url).Port)
                    $bytes=[Text.Encoding]::ASCII.GetBytes("CONNECT $authority HTTP/1.1`r`n")
                    $conn.GetStream().Write($bytes,0,$bytes.Length)
                }finally{$conn.Dispose()}
                $null=Await {
                    $snap=$check.TranslationSnapshot()
                    $snap.Completed -eq 7 -and $snap.SmartNav -eq 0 -and
                    $snap.OtherConnect -eq 2 -and $snap.UnclassifiedData -eq 5
                } 'a real unarmed SmartScreen CONNECT is still raw unclassified data after freeze'
            }finally{$check.Dispose()}
        }finally{$client.Dispose()}
        'PASS: shared helpers compile, synthetic selection fixture and non-forwarding proxy work. No Windows UI.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on an interactive disposable Windows desktop'}
    Set-TranslationNativeStage 'installed-profile'
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    if($InstalledDisposableRunner){
        $installedFixture=New-PageToolsInstalledFixture $exe $ExpectedExeSha256
        $profile=$installedFixture.Profile
    }
    Set-TranslationNativeStage 'fixture-seed'
    $null=[IO.Directory]::CreateDirectory($profile)
    $file=Join-Path $profile 'profile.txt'
    $seed=@('NOIVARD4',("S$t"+'1'),("A$t"+'0'))
    foreach($key in 11,12,27,29,39,49,50){$seed+="O$t$key$t"+'0'}
    $seed+="T$($t)Local article$t$($s.Url)/translate"
    [IO.File]::WriteAllText($file,($seed -join $n)+$n,$utf8)
    foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS',
        'NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS'){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
    $env:NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS=$null
    if(!$InstalledDisposableRunner){$env:LOCALAPPDATA=$root}
    $env:WEBVIEW2_USER_DATA_FOLDER=$null
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --proxy-server='+$trip.Url+
        ' --proxy-bypass-list=127.0.0.1;localhost --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    if($InstalledDisposableRunner){
        # Bootstrap the persistent private runtime on literal loopback only.
        # Its exact one-time nonce document is witnessed before asking for the
        # program-only rule. Neither reserved HTTPS navigation starts yet.
        $privateWeb=Join-Path $profile 'PrivateWeb'
        Set-TranslationNativeStage 'guard-local-launch'
        $guard=New-Browser @('--private','--new-window',($s.Url+$guardPath))
        Set-TranslationNativeStage 'guard-local-load'
        $guardFrame=Await {
            if($guard.HasExited){Set-TranslationNativeStage 'guard-exited';throw 'Local private guard exited before load'}
            $frame=[PageToolsFixture]::ReadyBrowserFrame($guard.Id)
            if($frame -ne [IntPtr]::Zero -and [ServiceSmoke]::Title($frame) -ceq 'NOIVARD • Приватно' -and
               $s.Loads($guardPath) -eq 1){$frame}
        } 'exact private guard frame and single nonce loopback document'
        Set-TranslationNativeStage 'runtime-discovery'
        $runtime=Await {
            if($guard.HasExited){Set-TranslationNativeStage 'guard-exited';throw 'Private canary exited before runtime discovery'}
            Get-TranslationPrivateRuntime $privateWeb
        } 'one WebView2 browser process owning the exact private fixture directory'
        $runtimeProcess=Get-Process -Id $runtime.ProcessId -ErrorAction Stop
        $null=$runtimeProcess.Handle # retain this specific process, not a later recycled PID
        $runtimeImage=$runtime.ExecutablePath
        if(!$runtimeImage -or $guard.HasExited -or $runtimeProcess.HasExited -or
           [PageToolsFixture]::ReadyBrowserFrame($guard.Id) -ne $guardFrame -or $s.Loads($guardPath) -ne 1){
            throw 'Local private guard or runtime changed before egress certification'
        }
        Set-TranslationNativeStage 'arm-permit'
        if($TranslationBroker){
            Request-TranslationFence $TranslationBroker arm $guard $runtime $runtimeProcess $privateWeb
        }else{
            $firewallName='NOIVARD-translation-qa-'+[guid]::NewGuid().ToString('N')
            Install-TranslationEgressFence $firewallName $runtimeImage
        }
        $fenceAuthorized=$true
        if(!$trip.ArmPreOrdinaryDiagnostics($runtimeImage,$runtimeProcess.Id,$runtimeProcess.Handle)){
            throw 'Could not pin private runtime identity for preordinary proxy attribution'
        }
        # Both reserved names retain different counters and fresh window proof.
        # Only this independently armed stage may navigate either HTTPS canary.
        Invoke-TranslationFencedCanary
        Invoke-TranslationFencedCanary -Fenced
        Write-Host 'Verified nonce loopback guard and two fresh reserved CONNECTs under the active WebView2 image fence'
    }
    $ordinarySettled=$false
    $drained=Read-TranslationProbe ([ref]$ordinarySettled)
    $privateProof=$trip.FreezePreOrdinaryDiagnostics()
    $beforeOrdinary=$privateProof.Counts
    if($PreOrdinaryConnectEvidence){
        $summary="verified=$([Math]::Min(999,$privateProof.Confirmed))"
        if($privateProof.Details){$summary+=";$($privateProof.Details)"}
        $PreOrdinaryConnectEvidence.Value=$summary
    }
    # This is observation, not an egress allowance: only same-run exact official
    # first-party authorities, on the private fenced image with proven live
    # disposable SID/session/lineage, may explain a preordinary CONNECT. Every
    # byte remains at the closed proxy. Freeze this broad preordinary catalog
    # permanently: the ordinary phase has its own one-host, worker-bound class.
    if(!$ordinarySettled -or $drained.Accepted -ne $beforeOrdinary.Accepted -or $beforeOrdinary.Pending -ne 0 -or
       $beforeOrdinary.Providers -ne 0 -or $privateProof.Overflow -or
       ($InstalledDisposableRunner -and (!$fenceAuthorized -or !$privateProof.Armed -or
          $runtimeProcess.HasExited -or $guard.HasExited)) -or
       $beforeOrdinary.OtherData -ne $privateProof.Confirmed){
        $empty=[ImportTripwire]::EmptyTranslationSnapshot()
        Set-TranslationNativeStage "ordinary-launch-net-$($beforeOrdinary.Delta($empty))"
        throw 'Proxy was unsettled or received unproved data before ordinary fixture launch'
    }
    if($InstalledDisposableRunner){
        Set-TranslationNativeStage 'ordinary-proxy-root'
        # In hosted qualification this is the disposable SID/session worker
        # retained and verified by the broker before its egress permit. Arm
        # before creating the ordinary browser so startup is never reclassified.
        $ordinaryWorker=[Diagnostics.Process]::GetCurrentProcess()
        if(!$trip.ArmOrdinaryDiagnostics($ordinaryWorker.Id,$ordinaryWorker.Handle)){
            throw 'Could not pin the fenced disposable worker for ordinary proxy attribution'
        }
    }
    Set-TranslationNativeStage 'ordinary-launch'
    if($InstalledDisposableRunner){$env:NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS='1'}
    $p=New-Browser @()
    $env:NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS=$null
    $owner=Await {
        $h=[PageToolsFixture]::ReadyBrowserFrame($p.Id)
        if($h -ne [IntPtr]::Zero){$h}
    } 'unique ordinary browser frame'
    $shell=New-Object -ComObject WScript.Shell
    Set-TranslationNativeStage 'ordinary-ready'
    $null=Await {$p.MainWindowTitle -like 'Probe-Translate*'} 'synthetic local article'
    if($InstalledDisposableRunner){
        Set-TranslationNativeStage 'ordinary-runtime-fence'
        $ordinaryWeb=Join-Path $profile 'Web'
        $ordinaryRuntime=Await {Get-TranslationPrivateRuntime $ordinaryWeb} 'exact ordinary WebView2 fixture runtime'
        if($ordinaryRuntime.ExecutablePath -ine $runtimeImage -or
           $ordinaryRuntime.ProcessId -eq $runtimeProcess.Id -or !$fenceAuthorized -or
           $runtimeProcess.HasExited -or $guard.HasExited){
            throw 'Ordinary WebView2 is not under the same independently fenced executable'
        }
        $runtimeOwner=Invoke-CimMethod -InputObject $ordinaryRuntime -MethodName GetOwnerSid -ErrorAction Stop
        if($runtimeOwner.ReturnValue -ne 0 -or
           $runtimeOwner.Sid -cne [Security.Principal.WindowsIdentity]::GetCurrent().User.Value -or
           $ordinaryRuntime.SessionId -ne $p.SessionId){
            throw 'Ordinary WebView2 is not owned by the disposable fixture session'
        }
        $ordinaryRuntimeProcess=Get-Process -Id $ordinaryRuntime.ProcessId -ErrorAction Stop
        $null=$ordinaryRuntimeProcess.Handle
        if($ordinaryRuntimeProcess.HasExited){throw 'Ordinary fenced runtime exited before gestures'}
    }
    $clip=[PageToolsFixture]::GetClipboardSequenceNumber()
    $base=Assert-TranslationProxy 'ordinary-ready' $beforeOrdinary -PrePermit
    $dlg=Preview-Selection 'Google Translate' 'default-consent'
    Assert-TranslationDefault $dlg 'default-consent'
    $null=Assert-TranslationProxy 'default-consent-proxy' $base -PrePermit
    Set-TranslationNativeStage 'default-consent-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Displaying a preview changed Clipboard sequence'}
    $beforeCancel=Assert-TranslationProxy 'default-consent-proxy' $base -PrePermit
    $p.Refresh()
    $beforeCancelTitle=$p.MainWindowTitle
    $beforeCancelLoads=$s.Loads('/translate')
    Set-TranslationNativeStage 'default-consent-cancel'
    Assert-FixtureConsent $dlg
    # Exercise Enter without changing focus or choosing a button by ID.
    Assert-TranslationDefault $dlg 'default-consent' -Enter
    $null=Await {[ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -eq [IntPtr]::Zero} 'consent cancelled'
    Start-Sleep -Milliseconds 400
    Set-TranslationNativeStage 'default-cancel-child'
    if(@(Provider-Children).Count -ne 0){throw 'Cancel opened a provider'}
    Set-TranslationNativeStage 'default-cancel-source'
    $p.Refresh()
    if($p.HasExited -or $p.MainWindowTitle -cne $beforeCancelTitle -or $s.Loads('/translate') -ne $beforeCancelLoads){
        throw 'Cancel changed the original synthetic page'
    }
    Set-TranslationNativeStage 'default-cancel-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Cancel changed Clipboard sequence'}
    $afterCancel=Assert-TranslationProxy 'default-cancel-proxy' $base -PrePermit
    if($CancellationProxyEvidence){$CancellationProxyEvidence.Value=$afterCancel.Delta($beforeCancel)}

    Set-TranslationNativeStage 'native-right-click-before'
    Focus-FixtureBrowser
    $nativeSequence=Select-FixtureSnippet 'default-consent'
    Set-TranslationNativeStage 'native-right-click-before'
    Click-FixturePage .36 .16 $true
    $popup=Menu
    $nativeIdentity=[PageToolsFixture]::PagePopupIdentity($owner,$p.Id,$popup,$true)
    if($nativeIdentity -notin 'native-callback-selected-post-selected-not-main','generic'){
        throw 'Known selected native context did not return its expected classified menu'
    }
    [PageToolsFixture]::DismissPageMenu($owner,$p.Id,$popup)
    Menu-Gone
    $null=Assert-TranslationProxy 'native-right-click-before' $base -PrePermit
    if((Context-Witness $nativeSequence) -cne 'ready' -or
        [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip -or
        [ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero){
        throw 'The verified right-click witness was not isolated'
    }

    Set-TranslationNativeStage 'ordinary-reload'
    Focus-FixtureBrowser
    $expectedReload=$s.Loads('/translate')+1
    Keys '^r'
    $null=Await {$s.Loads('/translate') -eq $expectedReload -and $p.MainWindowTitle -like 'Probe-Translate*'} 'fresh document after the real reload'
    $null=Assert-TranslationProxy 'ordinary-reload' $base -PrePermit
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){
        throw 'Reload changed the provider or clipboard evidence'
    }

    # Pick a service in normal Settings; no provider is opened by changing it.
    Set-TranslationNativeStage 'provider-settings-open'
    Focus-FixtureBrowser
    [ServiceSmoke]::PressSettingsShortcut($owner)
    $null=Await {$p.MainWindowTitle -like 'Основные*'} 'normal Settings'
    Set-TranslationNativeStage 'provider-settings-search'
    Assert-FixtureForeground
    [ImportUi]::Search($owner,'Сервис перевода');Start-Sleep -Milliseconds 350
    [ServiceSmoke]::SelectFirstSettingsResult($owner)
    $popup=Menu
    Set-TranslationNativeStage 'provider-settings-choice'
    Keys '{HOME}{DOWN}{ENTER}' $popup
    Menu-Gone
    $null=Await {(Get-Content -Raw -LiteralPath $file).Contains("O$($t)50$($t)1")} 'DeepL chosen in Settings'
    $null=Assert-TranslationProxy 'provider-settings-proxy' $base -PrePermit
    Set-TranslationNativeStage 'provider-settings-return'
    Focus-FixtureBrowser
    Keys '^1';$null=Await {$p.MainWindowTitle -like 'Probe-Translate*'} 'same reloaded local article after Settings'
    $dlg=Preview-Selection 'DeepL' 'provider-consent'
    Assert-TranslationDefault $dlg 'provider-consent'
    Set-TranslationNativeStage 'positive-permit'
    # No actual provider URL may be triggered unless the same private runtime
    # is still pinned under the active, independently verified OS egress block.
    if(!$fenceAuthorized -or !$guard -or $guard.HasExited -or !$runtimeProcess -or $runtimeProcess.HasExited){
        throw 'Positive provider action withheld: no active disposable-runner egress fence'
    }
    $currentRuntime=Get-TranslationPrivateRuntime $privateWeb
    if(!$currentRuntime -or $currentRuntime.ProcessId -ne $runtimeProcess.Id -or
       $currentRuntime.CreationDate -ne $runtime.CreationDate -or $currentRuntime.ExecutablePath -ne $runtimeImage){
        throw 'Positive provider action withheld: the verified private runtime changed'
    }
    if($TranslationBroker){
        Request-TranslationFence $TranslationBroker positive $guard $runtime $runtimeProcess $privateWeb
    }else{
        Test-TranslationEgressPolicy $firewallName $runtimeImage
    }
    Set-TranslationNativeStage 'provider-handoff-click'
    Assert-FixtureConsent $dlg
    $positiveBaseline=Assert-TranslationProxy 'provider-handoff-click' $base -PrePermit
    $beforeOpen=$trip.TranslationProviders
    if($beforeOpen -ne 0){throw 'Provider was contacted before explicit positive fixture action'}
    $positiveParentId=$p.Id
    $positiveStart=[DateTime]::UtcNow.AddSeconds(-1)
    if(![ImportUi]::InvokeNativeTranslationOpenOnly($owner,$p.Id,$dlg)){
        throw 'Refusing Open-only without the verified foreground consent button'
    }
    Set-TranslationNativeStage 'provider-handoff-child'
    $child=Await {$cs=Provider-Children;if($cs.Count -eq 1){$cs[0]}} 'one isolated provider process'
    $provider=Get-Process -Id $child.ProcessId
    [SmokeMediumBrowser]::AssertMedium($provider)
    $landing='https://www.deepl.com/translator'
    if(!$child.CommandLine.Contains($landing) -or !$child.CommandLine.Contains('--private') -or
       $child.CommandLine.Contains('Ordinary selected thyme')){
        throw 'Unexpected provider process destination or non-private handoff'
    }
    Set-TranslationNativeStage 'provider-handoff-address'
    $null=Await {
        $provider.Refresh()
        !$provider.HasExited -and $provider.MainWindowHandle -ne [IntPtr]::Zero -and
          [OmniboxFixture]::EditText($provider.MainWindowHandle,101) -ceq $landing
    } 'provider address is the exact empty landing URL'
    Set-TranslationNativeStage 'provider-handoff-connect'
    $null=Await {$trip.TranslationProviders -gt $beforeOpen} 'exact private provider CONNECT at the non-forwarding proxy'
    $null=Assert-TranslationProxy 'provider-handoff-connect' $positiveBaseline -AllowFencedDeepL
    Set-TranslationNativeStage 'provider-handoff-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Open without copying changed Clipboard sequence'}
    Set-TranslationNativeStage 'provider-handoff-close'
    if(!$provider.CloseMainWindow() -or !$provider.WaitForExit(12000)){throw 'Synthetic provider window did not close'}
    $provider.Dispose();$provider=$null
    $postPositive=Assert-TranslationProxy 'provider-handoff-close' $positiveBaseline -AllowFencedDeepL

    Set-TranslationNativeStage 'editable-foreground'
    # Native negative cases do not trigger arbitrary existing context commands.
    Focus-FixtureBrowser
    Set-TranslationNativeStage 'editable-select'
    Click-FixturePage .4 .64 $false
    $null=Await {$p.MainWindowTitle -like 'Probe-Editable*'} 'editable control selected'
    Set-TranslationNativeStage 'editable-refusal'
    Click-FixturePage .4 .64 $true
    $popup=Menu
    if([PageToolsFixture]::PagePopupIdentity($owner,$p.Id,$popup) -cne 'generic'){
        throw 'Expected the verified generic menu in a prohibited page context'
    }
    [PageToolsFixture]::DismissPageMenu($owner,$p.Id,$popup)
    Menu-Gone
    Assert-FixtureForeground
    $editProxy=Assert-TranslationProxy 'editable-shortcut' $postPositive
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    Assert-NoTranslation 'editable-shortcut' $editProxy $clip
    Assert-FrameShortcut 'translate-frame-same' $clip
    Assert-FrameShortcut 'translate-frame-nested' $clip
    Close-Browser;$p=$null
    if($ordinaryRuntimeProcess){$ordinaryRuntimeProcess.Dispose();$ordinaryRuntimeProcess=$null}
    $plain=[IO.File]::ReadAllText($file)
    if($plain.Contains('Ordinary selected thyme') -or $plain.Contains($landing)){throw 'Ordinary browser profile retained translation payload/destination'}
    $hash=(Get-FileHash -LiteralPath $file).Hash
    Set-TranslationNativeStage 'private-ready'
    if($s.Loads($privateTestPath) -ne 0){throw 'Private synthetic document was not fresh'}
    $p=New-Browser @('--private',($s.Url+$privateTestPath))
    $owner=Await {
        $h=[PageToolsFixture]::ReadyBrowserFrame($p.Id)
        if($h -ne [IntPtr]::Zero){$h}
    } 'unique private browser frame'
    $null=Await {
        [ServiceSmoke]::Title($owner) -ceq 'NOIVARD • Приватно' -and $s.Loads($privateTestPath) -eq 1
    } 'one private local fixture document with a sanitized native caption'
    Set-TranslationNativeStage 'private-foreground'
    Focus-FixtureBrowser
    $privateProxy=Assert-TranslationProxy 'private-shortcut' $postPositive
    Set-TranslationNativeStage 'private-select'
    foreach($kind in 'selection','context','chord'){
        if(Get-PrivateFixtureWitness $kind){throw 'Unexpected private gesture receipt before native input'}
    }
    Click-FixturePage .80 .16 $false
    Start-Sleep -Milliseconds 50
    Click-FixturePage .36 .16 $false
    Assert-PrivateFixtureWitness 'selection'
    Set-TranslationNativeStage 'private-refusal'
    Click-FixturePage .36 .16 $true
    $popup=Menu
    if([PageToolsFixture]::PagePopupIdentity($owner,$p.Id,$popup) -cne 'generic'){
        throw 'Expected the verified generic menu in a prohibited page context'
    }
    [PageToolsFixture]::DismissPageMenu($owner,$p.Id,$popup)
    Menu-Gone
    Assert-PrivateFixtureWitness 'context'
    Assert-FixtureForeground
    if(Get-PrivateFixtureWitness 'chord'){throw 'Unexpected private chord receipt before native input'}
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    Assert-PrivateFixtureWitness 'chord'
    Assert-NoTranslation 'private-shortcut' $privateProxy $clip
    foreach($kind in 'selection','context','chord'){Assert-PrivateFixtureWitness $kind -Settled}
    if([ServiceSmoke]::Title($owner) -cne 'NOIVARD • Приватно'){
        throw 'Private fixture caption unexpectedly disclosed the document title'
    }
    Close-Browser;$p=$null
    Set-TranslationNativeStage 'profile-isolation'
    if((Get-FileHash -LiteralPath $file).Hash -cne $hash){throw 'Private attempt changed the ordinary profile'}
    'PASS: selected text only, provider choice, default cancel, non-copy empty private handoff intercepted locally, no automatic action in editable/private context.'
}finally{
    foreach($active in $provider,$p,$loopbackProbe,$guard){
        if($active){
            if(!$active.HasExited){
                $active.Kill($true)
                if(!$active.WaitForExit(8000)){throw 'Fixture still owns a browser; the egress block remains in place'}
            }
            $active.Dispose()
        }
    }
    if($positiveParentId){Stop-TranslationFixtureChildren $positiveParentId $positiveStart $exe}
    if($ordinaryRuntimeProcess){$ordinaryRuntimeProcess.Dispose()}
    if($runtimeProcess){
        if(!$runtimeProcess.WaitForExit(6000)){
            $runtimeProcess.Kill($true)
            if(!$runtimeProcess.WaitForExit(6000)){throw 'Private runtime still active; the egress block remains in place'}
        }
        $runtimeProcess.Dispose()
    }
    if($fenceAuthorized -or $firewallName){
        if((Get-TranslationPrivateRuntime $privateWeb) -or
            ($positiveParentId -and @(Get-TranslationFixtureChildren $positiveParentId $positiveStart $exe).Count)){
            throw 'Private fixture remains active; leave the scoped egress fence on this disposable runner'
        }
    }
    if($firewallName){
        $rule=Get-NetFirewallRule -PolicyStore PersistentStore -Name $firewallName -ErrorAction SilentlyContinue
        if($rule){
            if($rule.Description -cne "Only synthetic NOIVARD translation QA: $firewallName"){
                throw 'Refusing to remove a rule not owned by this disposable fixture'
            }
            $rule|Remove-NetFirewallRule -ErrorAction Stop
        }
        if(Get-NetFirewallRule -PolicyStore ActiveStore -Name $firewallName -ErrorAction SilentlyContinue){
            throw 'Could not remove the test-only WebView2 egress fence'
        }
    }
    foreach($key in $saved.Keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    $s.Dispose();$trip.Dispose()
    if($ordinaryWorker){$ordinaryWorker.Dispose()}
    if($installedFixture){Remove-PageToolsInstalledFixture $installedFixture}
    if(Test-Path -LiteralPath $root){
        try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop}catch{Write-Warning 'Could not remove unique synthetic fixture'}
    }
}
