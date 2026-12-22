# Synthetic selected-text translation QA. The local proxy never forwards a
# provider request. Clipboard sequence numbers only: never read or set data.
[CmdletBinding()] param(
    [string]$PreviewExe,
    [switch]$FixtureOnly,
    [switch]$InstalledDisposableRunner,
    [string]$ExpectedExeSha256,
    [hashtable]$TranslationBroker,
    [ref]$NativeStage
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
$s=[PageToolsOrigin]::new();$trip=[ImportTripwire]::new($true)
$p=$null;$provider=$null;$guard=$null;$loopbackProbe=$null;$runtimeProcess=$null;$firewallName=$null;$fenceAuthorized=$false;$saved=@{}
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
    Set-TranslationNativeStage "$phase-text"
    $text=Get-ConsentText $dlg
    if(!$text.Contains('Ordinary selected thyme') -or !$text.Contains($name) -or
       $text.Contains('Neighbor Cedar') -or $text.Contains('Editable Amber') -or
       $text.Contains('Hidden Rowan')){
        throw 'Consent preview did not contain only the approved synthetic selection/provider'
    }
    Assert-FixtureConsent $dlg
    return $dlg
}
function Get-TaskConsentButtons([IntPtr]$dialog) {
    Assert-FixtureConsent $dialog
    if([ServiceSmoke]::Title($dialog) -cne 'Перевод выделенного текста'){return}
    $rootElement=[System.Windows.Automation.AutomationElement]::FromHandle($dialog)
    if(!$rootElement -or $rootElement.Current.ProcessId -ne $p.Id -or
       [IntPtr]$rootElement.Current.NativeWindowHandle -ne $dialog){
        return
    }
    $condition=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)
    $nodes=$rootElement.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
    if($nodes.Count -gt 32){return}
    $labels=@('Отмена','Скопировать и открыть','Открыть без копирования')
    $buttons=@{}
    for($i=0;$i -lt $nodes.Count;$i++){
        $button=$nodes.Item($i)
        $current=$button.Current
        if($current.ProcessId -ne $p.Id -or $current.Name -cnotin $labels){continue}
        if($buttons.ContainsKey($current.Name) -or !$current.IsEnabled -or $current.IsOffscreen -or
           $current.BoundingRectangle.IsEmpty){return}
        $buttons[$current.Name]=$button
    }
    if($buttons.Count -eq $labels.Count){
        Assert-FixtureConsent $dialog
        return $buttons
    }
}
function Assert-TranslationDefault([IntPtr]$dialog,[string]$phase,[bool]$requireTaskDialog,[switch]$Enter) {
    Set-TranslationNativeStage "$phase-button"
    $verification=[ImportUi]::TranslationCancelState($owner,$p.Id,$dialog,$requireTaskDialog)
    if($verification -cin 'layout','cancel-missing','dm-unknown-no-style'){
        # TaskDialog may render DirectUI buttons without individual Win32 HWNDs.
        try {
            $buttons=Get-TaskConsentButtons $dialog
            if(!$buttons){$verification='uia-layout'}
            else{
                $cancel=$buttons['Отмена']
                if(!$cancel.Current.HasKeyboardFocus){$verification='uia-focus'}
                else {
                    $runtimeId=$cancel.GetRuntimeId()
                    $verification=[ImportUi]::VerifyTaskCancel($owner,$p.Id,$dialog,$runtimeId,$Enter.IsPresent)
                }
            }
        } catch {$verification='uia-query'}
    }elseif($Enter -and $verification -cin 'ready-dm','ready-style'){
        $verification=[ImportUi]::PressTranslationCancelEnter($owner,$p.Id,$dialog)
    }
    if($verification -cnotin 'ready-dm','ready-style','ready-uia'){
        Set-TranslationNativeStage "$phase-button-$verification"
        throw "Consent default could not be verified: $verification"
    }
}
function Invoke-TranslationOpenOnly([IntPtr]$dialog) {
    $buttons=Get-TaskConsentButtons $dialog
    if(!$buttons){
        if([ImportUi]::InvokeNativeTranslationOpenOnly($owner,$p.Id,$dialog)){return}
        throw 'Missing complete owned TaskDialog button layout'
    }
    $open=$buttons['Открыть без копирования']
    $invoke=$open.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    Assert-FixtureConsent $dialog
    if($open.Current.ProcessId -ne $p.Id -or $open.Current.Name -cne 'Открыть без копирования' -or
       !$open.Current.IsEnabled -or $open.Current.IsOffscreen){throw 'Refusing mismatched Open-only control'}
    $invoke.Invoke()
}
function Get-ConsentText([IntPtr]$h) {
    # Only interrogate the exact modal owned by the fixture browser. TaskDialog
    # content is sometimes an accessibility Text node rather than a STATIC.
    $text=[ImportUi]::MessageText($h)
    $elem=[System.Windows.Automation.AutomationElement]::FromHandle($h)
    if($elem){
        $nodes=$elem.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
        for($i=0;$i -lt [Math]::Min($nodes.Count,100);$i++){$text+=" "+$nodes.Item($i).Current.Name}
    }
    return $text
}
function Provider-Children {
    @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId=$($p.Id)" |
        Where-Object {$_.ExecutablePath -eq $exe})
}
function Assert-NoTranslation([string]$Stage,[int]$BeforeProxy,[uint32]$BeforeClip) {
    Set-TranslationNativeStage $Stage
    $wait=[Diagnostics.Stopwatch]::StartNew()
    do{
        if([ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero -or
            @(Provider-Children).Count -ne 0 -or $trip.Attempts -ne $BeforeProxy -or
            [PageToolsFixture]::GetClipboardSequenceNumber() -ne $BeforeClip){
            throw 'A prohibited shortcut produced a consent or handoff'
        }
        Start-Sleep -Milliseconds 80
    }while($wait.ElapsedMilliseconds -lt 2200)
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
    $beforeProxy=$trip.Attempts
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
        }finally{$client.Dispose()}
        'PASS: shared helpers compile, synthetic selection fixture and non-forwarding proxy work. No Windows UI.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on an interactive disposable Windows desktop'}
    Set-TranslationNativeStage 'installed-profile'
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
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
        # This is a reserved test name, not a service. Keep this verified private
        # browser alive so the later child uses the same PrivateWeb runtime.
        $privateWeb=Join-Path $profile 'PrivateWeb'
        Set-TranslationNativeStage 'canary-launch'
        $guard=New-Browser @('--private','--new-window','https://noivard-translation-proxy.test/')
        Set-TranslationNativeStage 'canary-connect'
        $null=Await {
            if($guard.HasExited){Set-TranslationNativeStage 'guard-exited';throw 'Private canary exited before CONNECT'}
            $trip.TranslationCanaries -gt 0
        } 'reserved private HTTPS CONNECT through the closed local proxy'
        Set-TranslationNativeStage 'runtime-discovery'
        $runtime=Await {
            if($guard.HasExited){Set-TranslationNativeStage 'guard-exited';throw 'Private canary exited before runtime discovery'}
            Get-TranslationPrivateRuntime $privateWeb
        } 'one WebView2 browser process owning the exact private fixture directory'
        $runtimeProcess=Get-Process -Id $runtime.ProcessId -ErrorAction Stop
        $null=$runtimeProcess.Handle # retain this specific process, not a later recycled PID
        $runtimeImage=$runtime.ExecutablePath
        if(!$runtimeImage -or $guard.HasExited -or $runtimeProcess.HasExited){throw 'Private proxy guard exited before egress certification'}
        Set-TranslationNativeStage 'arm-permit'
        if($TranslationBroker){
            Request-TranslationFence $TranslationBroker arm $guard $runtime $runtimeProcess $privateWeb
        }else{
            $firewallName='NOIVARD-translation-qa-'+[guid]::NewGuid().ToString('N')
            Install-TranslationEgressFence $firewallName $runtimeImage
        }
        $fenceAuthorized=$true
        # The post-arm probe has a distinct reserved hostname and counter:
        # a delayed CONNECT from the original guard cannot satisfy it.
        Set-TranslationNativeStage 'armed-loopback-launch'
        if($trip.TranslationFencedCanaries -ne 0){throw 'Unexpected fenced canary before launch'}
        $loopbackProbe=New-Browser @('--private','--new-window','https://noivard-translation-fenced-proxy.test/')
        Set-TranslationNativeStage 'armed-loopback-frame'
        $probeFrame=Await {
            Assert-ArmedLoopbackLive
            $h=[PageToolsFixture]::ReadyBrowserFrame($loopbackProbe.Id)
            if($h -ne [IntPtr]::Zero){$h}
        } 'visible enabled frame of the exact fenced loopback process'
        Set-TranslationNativeStage 'armed-loopback-connect'
        $null=Await {
            Assert-ArmedLoopbackLive
            $trip.TranslationFencedCanaries -gt 0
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
        $loopbackProbe.Dispose();$loopbackProbe=$null
        Write-Host 'Verified Medium private fixture, fresh reserved loopback CONNECT and active program-only WebView2 egress block'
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
    $clip=[PageToolsFixture]::GetClipboardSequenceNumber()
    $base=$trip.Attempts
    $dlg=Preview-Selection 'Google Translate' 'default-consent'
    Assert-TranslationDefault $dlg 'default-consent' $false
    Set-TranslationNativeStage 'default-consent-proxy'
    if($trip.Attempts -ne $base){throw 'Displaying a preview unexpectedly touched the proxy'}
    Set-TranslationNativeStage 'default-consent-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Displaying a preview changed Clipboard sequence'}
    Set-TranslationNativeStage 'default-consent-cancel'
    Assert-FixtureConsent $dlg
    # Exercise Enter without changing focus or choosing a button by ID.
    Assert-TranslationDefault $dlg 'default-consent' $false -Enter
    $null=Await {[ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -eq [IntPtr]::Zero} 'consent cancelled'
    Start-Sleep -Milliseconds 400
    Set-TranslationNativeStage 'default-cancel-child'
    if(@(Provider-Children).Count -ne 0){throw 'Cancel opened a provider'}
    Set-TranslationNativeStage 'default-cancel-proxy'
    if($trip.Attempts -ne $base){throw 'Cancel touched the proxy'}
    Set-TranslationNativeStage 'default-cancel-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Cancel changed Clipboard sequence'}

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
    if((Context-Witness $nativeSequence) -cne 'ready' -or $trip.Attempts -ne $base -or
        [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip -or
        [ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero){
        throw 'The verified right-click witness was not isolated'
    }

    Set-TranslationNativeStage 'ordinary-reload'
    Focus-FixtureBrowser
    $expectedReload=$s.Loads('/translate')+1
    Keys '^r'
    $null=Await {$s.Loads('/translate') -eq $expectedReload -and $p.MainWindowTitle -like 'Probe-Translate*'} 'fresh document after the real reload'
    if($trip.Attempts -ne $base -or [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){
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
    Set-TranslationNativeStage 'provider-settings-proxy'
    if($trip.Attempts -ne $base){throw 'Changing the provider touched the proxy'}
    Set-TranslationNativeStage 'provider-settings-return'
    Focus-FixtureBrowser
    Keys '^1';$null=Await {$p.MainWindowTitle -like 'Probe-Translate*'} 'same reloaded local article after Settings'
    $dlg=Preview-Selection 'DeepL' 'provider-consent'
    Assert-TranslationDefault $dlg 'provider-consent' $true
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
    $beforeOpen=$trip.TranslationProviders
    if($beforeOpen -ne 0){throw 'Provider was contacted before explicit positive fixture action'}
    $positiveParentId=$p.Id
    $positiveStart=[DateTime]::UtcNow.AddSeconds(-1)
    Invoke-TranslationOpenOnly $dlg # Verified provider permit; never paste or submit text.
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
    Set-TranslationNativeStage 'provider-handoff-clipboard'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Open without copying changed Clipboard sequence'}
    Set-TranslationNativeStage 'provider-handoff-close'
    if(!$provider.CloseMainWindow() -or !$provider.WaitForExit(12000)){throw 'Synthetic provider window did not close'}
    $provider.Dispose();$provider=$null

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
    $editProxy=$trip.Attempts
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    Assert-NoTranslation 'editable-shortcut' $editProxy $clip
    Assert-FrameShortcut 'translate-frame-same' $clip
    Assert-FrameShortcut 'translate-frame-nested' $clip
    Close-Browser;$p=$null
    $plain=[IO.File]::ReadAllText($file)
    if($plain.Contains('Ordinary selected thyme') -or $plain.Contains($landing)){throw 'Ordinary browser profile retained translation payload/destination'}
    $hash=(Get-FileHash -LiteralPath $file).Hash
    Set-TranslationNativeStage 'private-ready'
    $expectedPrivateOpen=$s.Loads('/translate')+1
    $p=New-Browser @('--private',"$($s.Url)/translate")
    $owner=Await {
        $h=[PageToolsFixture]::ReadyBrowserFrame($p.Id)
        if($h -ne [IntPtr]::Zero){$h}
    } 'unique private browser frame'
    $null=Await {$p.MainWindowTitle -like '*Приватно*' -and $s.Loads('/translate') -eq $expectedPrivateOpen} 'private local fixture document'
    Set-TranslationNativeStage 'private-foreground'
    Focus-FixtureBrowser
    $privateProxy=$trip.Attempts
    $null=Select-FixtureSnippet 'private'
    Set-TranslationNativeStage 'private-refusal'
    Click-FixturePage .36 .16 $true
    $popup=Menu
    if([PageToolsFixture]::PagePopupIdentity($owner,$p.Id,$popup) -cne 'generic'){
        throw 'Expected the verified generic menu in a prohibited page context'
    }
    [PageToolsFixture]::DismissPageMenu($owner,$p.Id,$popup)
    Menu-Gone
    Assert-FixtureForeground
    [ServiceSmoke]::PressTranslationShortcut($owner,$p.Id)
    Assert-NoTranslation 'private-shortcut' $privateProxy $clip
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
    if($installedFixture){Remove-PageToolsInstalledFixture $installedFixture}
    if(Test-Path -LiteralPath $root){
        try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop}catch{Write-Warning 'Could not remove unique synthetic fixture'}
    }
}
