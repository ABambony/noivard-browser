# Dot-source only from the disposable Windows test. No production automation hooks.
# Capture actual checkpoint bytes and file absence, never reconstruct checksums.
function Read-SmokeSessionSidecars([string]$profileDir) {
    $snapshot=@{}
    foreach($name in 'session-live.v1','session-previous.v1'){
        $path=Join-Path $profileDir $name
        $snapshot[$name]=$null
        if(Test-Path -LiteralPath $path){$snapshot[$name]=[IO.File]::ReadAllBytes($path)}
    }
    return $snapshot
}
function Restore-SmokeSessionSidecars([string]$profileDir,[hashtable]$snapshot) {
    foreach($name in 'session-live.v1','session-previous.v1'){
        $path=Join-Path $profileDir $name
        if($null -ne $snapshot[$name]){
            [IO.File]::WriteAllBytes($path,$snapshot[$name])
        }elseif(Test-Path -LiteralPath $path){
            Remove-Item -LiteralPath $path
        }
    }
}
function Wait-ServiceState([scriptblock]$probe,[string]$description) {
    $timeout=[Diagnostics.Stopwatch]::StartNew()
    while ($timeout.Elapsed.TotalSeconds -lt 15) {
        $result=& $probe
        if ($result) {return $result}
        Start-Sleep -Milliseconds 80
    }
    throw "Timed out waiting for $description"
}
function Wait-ServiceFlyout([IntPtr]$owner) {
    Wait-ServiceState { $fly=[ServiceSmoke]::Flyout($owner); if($fly -ne [IntPtr]::Zero){$fly} } 'anchored downloads flyout'
}
function Wait-StablyClosedFlyout([IntPtr]$owner) {
    $null=Wait-ServiceState { [ServiceSmoke]::Flyout($owner) -eq [IntPtr]::Zero } 'closed downloads flyout'
    # A queued arrow command can reopen the popup with a new HWND after destroy.
    for($i=0;$i -lt 8;$i++) {
        Start-Sleep -Milliseconds 50
        if([ServiceSmoke]::Flyout($owner) -ne [IntPtr]::Zero){throw 'Downloads reopened after dismissal'}
    }
}
function Invoke-ServiceSmoke([string]$executable,[string]$prefsFile,[string]$wwwDir,[string]$url) {
    if ($env:GITHUB_ACTIONS -ne 'true' -or $env:OS -ne 'Windows_NT') {throw 'Requires disposable interactive Windows runner'}
    $saved=[IO.File]::ReadAllBytes($prefsFile)
    $smokeProfileDir=[IO.Path]::GetDirectoryName($prefsFile)
    $savedSidecars=Read-SmokeSessionSidecars $smokeProfileDir
    $prefs=[IO.File]::ReadAllText($prefsFile)
    if (!$prefs.Contains("O`t49`t0`n")) {throw 'Overlay preference must ship off by default'}
    # Only the confirmation on multi-tab window close is disabled in the fixture.
    $page=$null
    $shell=New-Object -ComObject WScript.Shell
    function CurrentOwner {
        $page.Refresh()
        if ($page.HasExited) {throw "Browser exited with $($page.ExitCode)"}
        $window=$page.MainWindowHandle
        if ($window -eq [IntPtr]::Zero) {throw 'Owner not found'}
        return $window
    }
    function SendToBrowser([IntPtr]$owner,[string]$keys) {
        if (![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)) {throw 'Refusing keys: browser is not foreground'}
        $shell.SendKeys($keys)
    }
    function Assert-InitialServiceForeground([IntPtr]$owner) {
        if ($page.HasExited -or ![ServiceSmoke]::IsFixtureBrowserFrame($owner,$page.Id) -or
            [ServiceSmoke]::GetForegroundWindow() -ne $owner) {
            throw 'Refusing initial service input outside the exact fixture frame'
        }
    }
    function Focus-InitialServiceFrame([IntPtr]$owner) {
        $activation=[Diagnostics.Stopwatch]::StartNew()
        $null=Wait-ServiceState {
            if($page.HasExited){throw 'Initial service fixture exited before activation'}
            if(![ServiceSmoke]::IsFixtureBrowserFrame($owner,$page.Id)){return $false}
            if([ServiceSmoke]::GetForegroundWindow() -eq $owner){return $true}
            if($activation.ElapsedMilliseconds -ge 240){
                $null=$shell.AppActivate($page.Id)
                $activation.Restart()
            }
            return $false
        } 'exact initial service fixture foreground'
        Assert-InitialServiceForeground $owner
    }
    function SendToInitialServiceFrame([IntPtr]$owner,[string]$keys) {
        Assert-InitialServiceForeground $owner
        $shell.SendKeys($keys)
    }
    function WaitOwnerTitle([IntPtr]$owner,[string]$pattern) {
        Wait-ServiceState { $s=[ServiceSmoke]::Title($owner); if($s -like $pattern){$s} } "owner title: $pattern"
    }
    function StopClean {
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(12000) -or $page.ExitCode -ne 0) {throw 'Graceful close failed'}
    }
    # These static checkpoints may be relayed by the disposable worker.
    # Never add window titles, URLs, paths, OCR, handle values or exceptions.
    function Set-FullDownloadsStage([ValidateSet(
        'initial-fixture','initial-default-page','initial-default-input',
        'initial-default-settings','initial-default-save','initial-default-restore',
        'initial-optin-search','initial-optin-save','initial-overlay-page',
        'initial-overlay-input','initial-overlay-open','initial-overlay-search',
        'initial-overlay-escape','initial-overlay-dom',
        'initial-default-focus','initial-default-click','initial-default-caret',
        'initial-default-type','initial-default-title','initial-overlay-focus',
        'initial-overlay-click','initial-overlay-caret','initial-overlay-type',
        'initial-overlay-title',
        'overlay-input','overlay-click','overlay-open','overlay-layout','overlay-return','overlay-dom',
        'optout-settings','optout-settings-title','optout-settings-card','optout-settings-search','optout-save','optout-promote','optout-return',
        'tab-input','tab-click','tab-open','tab-session','cleanup'
    )][string]$phase) {
        if($env:NOIVARD_SMOKE_DIAGNOSTICS){$env:NOIVARD_SMOKE_PHASE='service-full-'+$phase}
    }
    function Type-InitialServicePage([IntPtr]$owner, [ValidateSet('initial-default','initial-overlay')][string]$phase,
                                     [ValidateSet('alpha','live')][string]$value) {
        Set-FullDownloadsStage "$phase-focus"
        Focus-InitialServiceFrame $owner
        $empty=WaitOwnerTitle $owner 'Surface-*- — NOIVARD'
        $pageId=[regex]::Match($empty,'\ASurface-([a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12})- — NOIVARD\z')
        if(!$pageId.Success){throw 'Initial synthetic page did not publish its exact nonce'}
        $nonce=$pageId.Groups[1].Value
        Set-FullDownloadsStage "$phase-click"
        [ServiceSmoke]::ClickInitialWebProbe($owner,$page.Id)
        Set-FullDownloadsStage "$phase-caret"
        $ready="Surface-$nonce-pointer-ready — NOIVARD"
        $null=Wait-ServiceState {
            [ServiceSmoke]::InitialWebProbeHasInput($owner,$page.Id) -and
                [ServiceSmoke]::Title($owner) -ceq $ready
        } 'actual trusted click and native input focus in the same live document'
        Set-FullDownloadsStage "$phase-type"
        [ServiceSmoke]::TypeInitialWebProbe($owner,$page.Id,$value)
        Set-FullDownloadsStage "$phase-title"
        WaitOwnerTitle $owner "Surface-$nonce-$value — NOIVARD"
    }
    $cardClass='NOIVARDServiceWindow'
    try {
        Set-FullDownloadsStage 'initial-fixture'
        [IO.File]::WriteAllText($prefsFile,$prefs.Replace("O`t27`t1`n","O`t27`t0`n"))
        # Each document has its own nonpersisted nonce; typed text also lives only in this DOM.
        # A recreated or navigated WebView cannot pass by showing the old saved title.
        @'
<!doctype html><meta charset="utf-8"><style>html,body,input{box-sizing:border-box;width:100%;height:100%;margin:0;background:#dfaa74}input{border:0;outline:none;color:#141414}</style>
<input id="q" aria-label="probe"><script>
const input=document.querySelector('#q'), id=crypto.randomUUID();
// Observe the real pointer event and actual DOM focus; never set either.
input.addEventListener('click', event => {
    if (event.isTrusted && document.activeElement === input && input.value === '')
        document.title='Surface-'+id+'-pointer-ready';
});
function show(){document.title='Surface-'+id+'-'+input.value}
input.addEventListener('input',show); show()
</script>
'@ | Set-Content -LiteralPath (Join-Path $wwwDir 'service-probe.html') -Encoding utf8
        Set-FullDownloadsStage 'initial-default-page'
        $page=Start-Process $executable -ArgumentList '--new-window',$url -PassThru
        Wait-Title $page 'Surface-*'
        $owner=CurrentOwner
        $null=Type-InitialServicePage $owner 'initial-default' 'alpha'
        Set-FullDownloadsStage 'initial-default-settings'
        [ServiceSmoke]::PressSettingsShortcut($owner,$page.Id)
        $null=WaitOwnerTitle $owner 'Основные — NOIVARD'
        if ([ServiceSmoke]::Child($owner,$cardClass,$null) -ne [IntPtr]::Zero) {throw 'Default unexpectedly opened overlay'}
        # Prove this is a real extra tab and survives session storage, not a title change on the old tab.
        Set-FullDownloadsStage 'initial-default-save'
        StopClean
        $rows=[IO.File]::ReadAllLines($prefsFile)
        $tabs=@($rows | Where-Object {$_ -cmatch '^(?:[TU]\t|N$)'})
        if ($rows -cnotcontains "A`t1" -or $tabs.Count -ne 2 -or !$tabs[0].EndsWith("`t$url") -or $tabs[1] -cne "U`tnoivard://settings") {
            throw "Settings did not persist alongside the originating tab: $($tabs -join '; ')"
        }
        Set-FullDownloadsStage 'initial-default-restore'
        $page=Start-Process $executable -PassThru
        Wait-Title $page 'Основные — NOIVARD'
        $owner=CurrentOwner
        Set-FullDownloadsStage 'initial-optin-search'
        Focus-InitialServiceFrame $owner
        [ServiceSmoke]::FilterServiceOverlay($owner)
        # Wait for the renderer to update filter results before pressing the first (and only) match.
        Start-Sleep -Milliseconds 450
        [ServiceSmoke]::SelectFirstSettingsResult($owner)
        $null=Wait-ServiceState { [IO.File]::ReadAllText($prefsFile).Contains("O`t49`t1`n") } 'persisted opt-in'
        Set-FullDownloadsStage 'initial-optin-save'
        SendToInitialServiceFrame $owner '^w'
        $prior=WaitOwnerTitle $owner 'Surface-*- — NOIVARD'
        # Restart after closing Settings: opt-in is rewritten by the app and then reloaded from disk.
        StopClean
        Set-FullDownloadsStage 'initial-overlay-page'
        $page=Start-Process $executable -PassThru
        Wait-Title $page 'Surface-*- — NOIVARD' $prior
        $owner=CurrentOwner
        $before=Type-InitialServicePage $owner 'initial-overlay' 'live'
        Set-FullDownloadsStage 'initial-overlay-open'
        [ServiceSmoke]::PressSettingsShortcut($owner,$page.Id)
        $card=Wait-ServiceState {
            $h=[ServiceSmoke]::Child($owner,$cardClass,'Служебное окно NOIVARD')
            if ($h -ne [IntPtr]::Zero) {$h}
        } 'visible Settings overlay'
        Set-FullDownloadsStage 'initial-overlay-search'
        [ServiceSmoke]::AssertCardAndWeb($owner,$card)
        $null=Wait-ServiceState { [ServiceSmoke]::SearchVisible($owner) } 'first Settings overlay native search'
        [ServiceSmoke]::AssertSearchInServiceCard($owner,$card)
        Set-FullDownloadsStage 'initial-overlay-escape'
        SendToInitialServiceFrame $owner '{ESC}'
        $null=Wait-ServiceState { [ServiceSmoke]::Child($owner,$cardClass,$null) -eq [IntPtr]::Zero } 'dismissed overlay'
        $null=WaitOwnerTitle $owner $before
        # Do not click or refocus the web page: Escape must return focus to the same DOM.
        Set-FullDownloadsStage 'initial-overlay-dom'
        SendToInitialServiceFrame $owner 'again'
        $after=$before.Replace('live —','liveagain —')
        $null=WaitOwnerTitle $owner $after
        $edgeReport=$null
        if($env:EXPECTED_SOURCE){
            $diag=if($env:NOIVARD_SMOKE_DIAGNOSTICS){
                (Get-Item -LiteralPath $env:NOIVARD_SMOKE_DIAGNOSTICS).FullName
            }else{(New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot '../dist/download-edge-qa') -Force).FullName}
            $edgeReport=Join-Path $diag 'synthetic-corner.txt'
        }
        try {
            # Maximize only this disposable local window so the lower control
            # strip can fit entirely over the synthetic WebView, not the desktop.
            [ServiceSmoke]::MaximizeDownloadsFixture($owner)
            $null=Wait-ServiceState { [ServiceSmoke]::IsZoomed($owner) -and [ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner) } 'maximized disposable Downloads fixture'
            [ServiceSmoke]::ClickDownloadsArrow($owner)
            $fly=Wait-ServiceFlyout $owner
            [ServiceSmoke]::AssertRoundedFlyout($owner,$fly)
            $edgeProbe=[ServiceSmoke]::SampleDownloadEdge($owner,$fly)
            if ([ServiceSmoke]::Title($owner) -cne $after) {throw 'Download button replaced active page'}
            # Click the same physical point again with the popup active. A posted down/up
            # skips WM_MOUSEACTIVATE/WM_ACTIVATE ordering and cannot catch immediate reopen.
            [ServiceSmoke]::ClickDownloadsArrow($owner)
            Wait-StablyClosedFlyout $owner
            Write-Host ([ServiceSmoke]::VerifyDownloadEdgeAfterClose($owner,$edgeProbe,$edgeReport))
        } catch {
            # Even an early capture/geometry failure gets a diagnostic, no raw pixels.
            if($edgeReport -and (!(Test-Path -LiteralPath $edgeReport) -or
                (Get-Item -LiteralPath $edgeReport).Length -eq 0)){
                [IO.File]::WriteAllText($edgeReport,'capture-unavailable')
            }
            throw
        }
        # Same DOM nonce and continuous typed text prove keyboard focus returned, not just the title.
        SendToBrowser $owner 'arrow'
        $after=$after.Replace('liveagain —','liveagainarrow —')
        $null=WaitOwnerTitle $owner $after
        [ServiceSmoke]::ClickDownloadsArrow($owner)
        $fly=Wait-ServiceFlyout $owner
        SendToBrowser $owner '{ESC}'
        Wait-StablyClosedFlyout $owner
        SendToBrowser $owner 'escape'
        $after=$after.Replace('liveagainarrow —','liveagainarrowescape —')
        $null=WaitOwnerTitle $owner $after
        SendToBrowser $owner '^j'
        $fly=Wait-ServiceFlyout $owner
        SendToBrowser $owner '^j'
        Wait-StablyClosedFlyout $owner
        [ServiceSmoke]::ClickDownloadsArrow($owner)
        $fly=Wait-ServiceFlyout $owner
        # Real outside click on the same local WebView must dismiss without navigation.
        # Do not force activation: Windows can briefly have no foreground HWND
        # during the native handoff. The actual click must return keyboard focus.
        $trace=[Collections.Generic.List[string]]::new()
        $elapsed=[Diagnostics.Stopwatch]::StartNew()
        try {
            # Visibility can be published before the flyout receives active/input
            # focus. Test a handoff from an actually active native Downloads popup.
            $trace.Add("after flyout became visible: $([ServiceSmoke]::DownloadsInputState($owner))")
            $null=Wait-ServiceState { [ServiceSmoke]::DownloadsFlyoutHasInput($owner,$fly) } 'active Downloads flyout before outside click'
            $trace.Add("before mouse down: $([ServiceSmoke]::DownloadsInputState($owner))")
            [ServiceSmoke]::ClickLivePage($owner)
            $trace.Add("after mouse up: $([ServiceSmoke]::DownloadsInputState($owner))")
            Wait-StablyClosedFlyout $owner
            $null=WaitOwnerTitle $owner $after
            $settle=[Diagnostics.Stopwatch]::StartNew()
            $last=''
            $readyCount=0
            do {
                $state=[ServiceSmoke]::DownloadsInputState($owner)
                $desc=$state.ToString()
                if($desc -cne $last){
                    $trace.Add("passive settle +$($settle.ElapsedMilliseconds) ms: $desc")
                    $last=$desc
                }
                if($state.Ready){$readyCount++}else{$readyCount=0}
                if($readyCount -ge 2){break}
                Start-Sleep -Milliseconds 50
            } while($settle.ElapsedMilliseconds -lt 2400)
            if($readyCount -lt 2){throw "Outside click did not restore the usable foreground owner: $last"}
            SendToBrowser $owner 'outside'
            $expected=$after.Replace('liveagainarrowescape —','liveagainarrowescapeoutside —')
            if($expected -ceq $after){throw 'The outside-click DOM checkpoint is malformed'}
            try { $null=WaitOwnerTitle $owner $expected }
            catch { throw 'Outside click did not restore typing to the same live WebView input' }
            $trace.Add("same live DOM accepted outside-click typing at $($elapsed.ElapsedMilliseconds) ms")
            [ServiceSmoke]::ClickDownloadsArrow($owner)
            $fly=Wait-ServiceFlyout $owner
            $trace.Add("physical Downloads arrow reopened at $($elapsed.ElapsedMilliseconds) ms")
        } finally {
            $trace.Add("last input state: $([ServiceSmoke]::DownloadsInputState($owner))")
            if($edgeReport){
                [IO.File]::WriteAllLines((Join-Path ([IO.Path]::GetDirectoryName($edgeReport)) 'outside-click-focus.txt'),$trace.ToArray())
            }
            foreach($line in $trace){Write-Host $line}
        }
        # The regular Downloads chevron always opens the quick flyout; its
        # explicit full-list action follows the same opt-in as other services.
        Set-FullDownloadsStage 'overlay-input'
        $null=Wait-ServiceState { [ServiceSmoke]::DownloadsFlyoutHasInput($owner,$fly) } 'active flyout for full Downloads overlay'
        Set-FullDownloadsStage 'overlay-click'
        [ServiceSmoke]::AllDownloads($owner,$fly)
        Set-FullDownloadsStage 'overlay-open'
        $downloadsCard=Wait-ServiceState {
            $h=[ServiceSmoke]::Child($owner,$cardClass,'Служебное окно NOIVARD')
            if($h -ne [IntPtr]::Zero -and [ServiceSmoke]::Title($owner) -like 'Загрузки*' -and [ServiceSmoke]::SearchVisible($owner)){$h}
        } 'full Downloads overlay with the native search field'
        Set-FullDownloadsStage 'overlay-layout'
        Wait-StablyClosedFlyout $owner
        [ServiceSmoke]::AssertCardAndWeb($owner,$downloadsCard)
        Set-FullDownloadsStage 'overlay-return'
        SendToBrowser $owner '{ESC}'
        $null=Wait-ServiceState { [ServiceSmoke]::Child($owner,$cardClass,$null) -eq [IntPtr]::Zero } 'dismissed Downloads overlay'
        $null=WaitOwnerTitle $owner $expected
        Set-FullDownloadsStage 'overlay-dom'
        SendToBrowser $owner 'library'
        $afterLibrary=$expected.Replace('outside —','outsidelibrary —')
        if($afterLibrary -ceq $expected){throw 'The Downloads-overlay DOM checkpoint is malformed'}
        $null=WaitOwnerTitle $owner $afterLibrary

        # Turn the option off through the real Settings search/result. Retain
        # the default full-list tab/session test instead of replacing it.
        Set-FullDownloadsStage 'optout-settings'
        [ServiceSmoke]::PressSettingsShortcut($owner)
        Set-FullDownloadsStage 'optout-settings-title'
        $null=WaitOwnerTitle $owner 'Основные — NOIVARD'
        Set-FullDownloadsStage 'optout-settings-card'
        $optoutCard=Wait-ServiceState {
            $h=[ServiceSmoke]::Child($owner,$cardClass,'Служебное окно NOIVARD')
            if($h -ne [IntPtr]::Zero){$h}
        } 'Settings service card for disabling opt-in'
        Set-FullDownloadsStage 'optout-settings-search'
        $null=Wait-ServiceState { [ServiceSmoke]::SearchVisible($owner) } 'Settings overlay native search for disabling opt-in'
        [ServiceSmoke]::AssertSearchInServiceCard($owner,$optoutCard)
        Set-FullDownloadsStage 'optout-save'
        [ServiceSmoke]::FilterServiceOverlay($owner)
        Start-Sleep -Milliseconds 450
        [ServiceSmoke]::SelectFirstSettingsResult($owner)
        $null=Wait-ServiceState { [IO.File]::ReadAllText($prefsFile).Contains("O`t49`t0`n") } 'persisted opt-out'
        # Turning the option off promotes the current Settings overlay into
        # a real tab; closing that tab must still leave the original WebView.
        Set-FullDownloadsStage 'optout-promote'
        $null=WaitOwnerTitle $owner 'Основные — NOIVARD'
        $null=Wait-ServiceState { [ServiceSmoke]::Child($owner,$cardClass,$null) -eq [IntPtr]::Zero } 'Settings promoted to a tab after disabling opt-in'
        Set-FullDownloadsStage 'optout-return'
        SendToBrowser $owner '^w'
        $null=WaitOwnerTitle $owner $afterLibrary
        Set-FullDownloadsStage 'tab-input'
        [ServiceSmoke]::ClickDownloadsArrow($owner)
        $fly=Wait-ServiceFlyout $owner
        $null=Wait-ServiceState { [ServiceSmoke]::DownloadsFlyoutHasInput($owner,$fly) } 'active flyout for a full Downloads tab'
        Set-FullDownloadsStage 'tab-click'
        [ServiceSmoke]::AllDownloads($owner,$fly)
        Set-FullDownloadsStage 'tab-open'
        $null=WaitOwnerTitle $owner 'Загрузки*'
        Wait-StablyClosedFlyout $owner
        if([ServiceSmoke]::Child($owner,$cardClass,$null) -ne [IntPtr]::Zero){throw 'All downloads with opt-in off did not open a tab'}
        if(![ServiceSmoke]::SearchVisible($owner)){throw 'Full Downloads tab has no visible native search'}
        Set-FullDownloadsStage 'tab-session'
        StopClean
        $rows=[IO.File]::ReadAllLines($prefsFile)
        $tabs=@($rows | Where-Object {$_ -cmatch '^(?:[TU]\t|N$)'})
        if ($rows -cnotcontains "A`t1" -or $tabs.Count -ne 2 -or !$tabs[0].EndsWith("`t$url") -or $tabs[1] -cne "U`tnoivard://downloads") {
            throw 'Overlay or flyout polluted the tab list, or All downloads did not create a real tab'
        }
        Set-FullDownloadsStage 'cleanup'
        Write-Host 'Verified service tabs, Downloads overlay and tab, persisted preference and live WebView focus'
    } finally {
        if ($null -ne $page -and !$page.HasExited) {$page.Kill();$null=$page.WaitForExit(10000)}
        [IO.File]::WriteAllBytes($prefsFile,$saved)
        Restore-SmokeSessionSidecars $smokeProfileDir $savedSidecars
    }
}
