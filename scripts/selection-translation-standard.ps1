# Disposable elevated controller. The ordinary worker owns the UI and proxy;
# only this controller can create, verify and remove the Windows egress fence.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'smoke-standard-user.ps1')
. (Join-Path $PSScriptRoot 'selection-translation-broker.ps1')
. (Join-Path $PSScriptRoot 'selection-translation-egress.ps1')
. (Join-Path $PSScriptRoot 'translation-fixed-context.ps1')
Assert-SmokeHostedController
if(!$env:RUNNER_TEMP -or $env:EXPECTED_SOURCE -cnotmatch '\A[0-9a-f]{40}\z' -or $env:EXPECTED_SOURCE -cne $env:GITHUB_SHA -or
   $env:EXPECTED_VERSION -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
   $env:EXPECTED_DIGEST -cnotmatch '\A[0-9a-f]{64}\z' -or $env:EXPECTED_EXE_SHA256 -cnotmatch '\A[0-9a-f]{64}\z'){
    throw 'Translation fixture requires immutable release source, installer and payload metadata'
}
$repo=(Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$head=& git -C $repo rev-parse HEAD
if($LASTEXITCODE -ne 0 -or $head -cne $env:EXPECTED_SOURCE){throw 'Translation controller source differs from the release artifact'}
$setup=Get-Item -LiteralPath (Join-Path $repo 'dist/NOIVARD-Setup.exe') -Force
if($setup.PSIsContainer -or ($setup.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
   (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST){
    throw 'Translation controller refused the unverified installer'
}
$public=Get-Item -LiteralPath $env:PUBLIC -Force
if(!$public.PSIsContainer -or ($public.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'Translation controller requires the ordinary local Public path for scoped fixture ACLs'
}
$session=[Diagnostics.Process]::GetCurrentProcess().SessionId
$nonce=[guid]::NewGuid().ToString('N')
$planned=Join-Path $public.FullName ('NoivardTranslation-'+$nonce)
$account=$null;$child=$null;$stage=$null;$results=$null;$fence=$null;$knownPrivateWeb=$null;$armed=$null;$positive=$false
$fencedImage=$null;$fixtureExecutable=$null;$fixedContext=$null
$fixedRules=[Collections.Generic.List[object]]::new()
$pinnedDirectories=[Collections.Generic.List[Microsoft.Win32.SafeHandles.SafeFileHandle]]::new()

function Read-TranslationWorkerEvidence([ValidateSet('arm-request.json','positive-request.json','worker-result.json','typed-context-result.json','fixed-context-result.json')][string]$Leaf) {
    # The elevated controller never replays the worker log or opens a path
    # supplied by its records: the common reader uses a single native handle,
    # a stable protected directory, no reparse/link and a strict size limit.
    $record=[SmokeStandardUser]::ReadEvidence($results,$Leaf,8192)
    if($null -eq $record){return}
    try{return $record | ConvertFrom-Json -AsHashtable -ErrorAction Stop}
    catch{throw 'Malformed bounded translation broker evidence'}
}

function Assert-TranslationProcessOwner($Record,[string]$Sid) {
    if(!$Record -or $Record.SessionId -ne $session){throw 'Translation broker process is not on the verified desktop session'}
    $owner=Invoke-CimMethod -InputObject $Record -MethodName GetOwnerSid -ErrorAction Stop
    if($owner.ReturnValue -ne 0 -or $owner.Sid -cne $Sid){throw 'Translation broker process is not owned by the disposable standard SID'}
}

function Inspect-TranslationRequest($Request,[string]$Phase) {
    if(!$Request -or $Request.Count -ne 7 -or $Request.nonce -isnot [string] -or $Request.nonce -cne $nonce -or
       $Request.phase -isnot [string] -or $Request.phase -cne $Phase -or $Request.privateWeb -isnot [string] -or
       $Request.runtimeImage -isnot [string] -or $Request.runtimeStarted -isnot [long] -or $Request.runtimeStarted -lt 1 -or
       $Request.guardPid -isnot [long] -or $Request.guardPid -lt 1 -or $Request.guardPid -gt [int]::MaxValue -or
       $Request.runtimePid -isnot [long] -or $Request.runtimePid -lt 1 -or $Request.runtimePid -gt [int]::MaxValue){
        throw 'Translation broker refused a malformed or mismatched request'
    }
    $sid=$account.Sid.Value
    $profile=@(Get-CimInstance Win32_UserProfile -Filter "SID='$sid'")
    if($profile.Count -ne 1 -or !$profile[0].Loaded -or $profile[0].Special -or !$profile[0].LocalPath -or
       $profile[0].SID -cne $sid){throw 'Cannot bind translation broker to the actual ordinary account profile'}
    $workerHome=Get-Item -LiteralPath $profile[0].LocalPath -Force
    $profileRoot=[IO.Path]::GetFullPath((Join-Path $env:SystemDrive 'Users'))
    if(!$workerHome.PSIsContainer -or ($workerHome.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       !$workerHome.Name.StartsWith($account.User.Name,[StringComparison]::OrdinalIgnoreCase) -or
       ![string]::Equals($workerHome.Parent.FullName,$profileRoot,[StringComparison]::OrdinalIgnoreCase)){
        throw 'Refusing an unexpected translation worker profile path'
    }
    $local=Join-Path $workerHome.FullName 'AppData/Local'
    $privateWeb=Join-Path $local 'NOIVARD Studio/Browser/PrivateWeb'
    $installed=Join-Path $local 'Programs/NOIVARD Browser/NOIVARD.exe'
    if(![string]::Equals([string]$Request.privateWeb,$privateWeb,[StringComparison]::OrdinalIgnoreCase)){
        throw 'Translation request does not name the exact private profile of the disposable account'
    }
    foreach($relative in 'AppData','AppData/Local','AppData/Local/Programs','AppData/Local/Programs/NOIVARD Browser',
        'AppData/Local/NOIVARD Studio','AppData/Local/NOIVARD Studio/Browser','AppData/Local/NOIVARD Studio/Browser/PrivateWeb',
        'AppData/Local/NOIVARD Studio/Browser/PrivateWeb/EBWebView'){
        $dir=Get-Item -LiteralPath (Join-Path $workerHome.FullName $relative) -Force
        if(!$dir.PSIsContainer -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)){
            throw 'Refusing redirected translation fixture paths'
        }
    }
    $candidate=Get-Item -LiteralPath $installed -Force
    if($candidate.PSIsContainer -or ($candidate.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       [TranslationControllerFile]::Sha256($candidate.FullName) -cne $env:EXPECTED_EXE_SHA256){
        throw 'Ordinary-user translation executable is not the immutable release payload'
    }
    $guard=Get-CimInstance Win32_Process -Filter "ProcessId=$($Request.guardPid)"
    Assert-TranslationProcessOwner $guard $sid
    if($guard.ParentProcessId -ne $child.Id -or $guard.ExecutablePath -ine $installed -or
       $guard.CommandLine -notmatch '(?:^|\s)"?--private"?(?:\s|$)' -or
       $guard.CommandLine -notmatch '(?:^|\s)"?https://noivard-translation-proxy\.test/"?(?:\s|$)'){
        throw 'Translation broker did not find the exact live private canary launched by its worker'
    }
    $runtime=Get-TranslationPrivateRuntime $privateWeb
    Assert-TranslationProcessOwner $runtime $sid
    if($runtime.ProcessId -ne $Request.runtimePid -or
       $runtime.CreationDate.ToUniversalTime().Ticks -ne $Request.runtimeStarted -or
       $runtime.ExecutablePath -cne $Request.runtimeImage){
        throw 'Private WebView runtime identity differs from the broker request'
    }
    return [pscustomobject]@{Runtime=$runtime;PrivateWeb=$privateWeb;Guard=$guard;Installed=$installed}
}

function Publish-TranslationPermit($Request,[string]$Phase) {
    # Called only after the controller checked the live exact runtime and all
    # effective firewall profiles through the existing OS policy verifier.
    Write-TranslationBrokerRecord (Join-Path $stage "$Phase-permit.json") @{
        nonce=$nonce;phase=$Phase;guardPid=$Request.guardPid;runtimePid=$Request.runtimePid
        runtimeStarted=$Request.runtimeStarted;runtimeImage=$Request.runtimeImage;privateWeb=$Request.privateWeb
        expires=[DateTime]::UtcNow.AddSeconds(10).Ticks
    }
}

function Assert-TranslationImagesStopped([string]$Sid,[string]$BrowserImage,[string]$RuntimeImage) {
    # The root loader process is not the only network-capable WebView process.
    # Check the whole exact image set for this disposable SID after account
    # cleanup, even if an orphan has no --user-data-dir switch to match.
    $images=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $null=$images.Add($BrowserImage);$null=$images.Add($RuntimeImage)
    foreach($process in @(Get-CimInstance Win32_Process -Filter "Name='NOIVARD.exe' OR Name='msedgewebview2.exe'")){
        if($process.SessionId -ne $session -or ($process.ExecutablePath -and !$images.Contains($process.ExecutablePath))){continue}
        $owner=Invoke-CimMethod -InputObject $process -MethodName GetOwnerSid -ErrorAction Stop
        if($owner.ReturnValue -ne 0 -or !$owner.Sid -or $owner.Sid -ceq $Sid){
            throw 'An image from the disposable translation session may still be running; leaving the egress fence armed'
        }
    }
}

try{
    Import-TranslationControllerHash
    $account=New-SmokeStandardAccount
    $root=New-SmokePrivateDirectory -Path $planned -Sid $account.Sid
    $stage=New-SmokePrivateDirectory -Path (Join-Path $root 'worker') -Sid $account.Sid
    $results=New-SmokePrivateDirectory -Path (Join-Path $root 'translation-result') -Sid $account.Sid -Evidence
    foreach($directory in $public.FullName,$root,$stage,$results){
        $pinnedDirectories.Add([SmokeStandardUser]::PinEvidenceDirectory($directory))
    }
    $files=@('selection-translation-standard-worker.ps1','selection-translation-broker.ps1','selection-translation-egress.ps1',
        'selection-translate-smoke.ps1','page-tools-profile.ps1','smoke-medium-browser.ps1','smoke-medium-browser.cs',
        'service-smoke.cs','browser-import-fixture.cs','omnibox-fixture.cs','page-tools-fixture.cs','page-tools-origin.cs',
        'translation-typed-context.ps1','translation-typed-context.cs')
    foreach($name in $files){
        $file=Get-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Force
        if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Translation source staging refused a redirected file'}
        Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $stage $name)
    }
    . (Join-Path $stage 'translation-typed-context.ps1')
    try{
        Install-TypedTranslationProbe $stage (Join-Path $stage 'translation-typed-context.cs')
    }catch{
        Write-Warning 'Typed WebView2 diagnostic FAIL: preparation or pinned SDK unavailable. Mandatory translation qualification still runs.'
    }
    if(Test-Path -LiteralPath (Join-Path $stage 'NOIVARD.TypedContext.exe') -PathType Leaf){
        $script:fixedContextStage='setup'
        try{
            $fixedContext=Install-FixedTranslationProbe $stage $root $pinnedDirectories $fixedRules $nonce
            Write-Host 'Prepared Microsoft Fixed Version 159.0.4402.78 with six independently verified, universal outbound fences.'
        }catch{
            Write-Warning "Fixed Version typed comparison unavailable at $fixedContextStage. Mandatory translation still runs."
        }
    }
    $stagedSetup=Join-Path $stage 'NOIVARD-Setup.exe'
    Copy-Item -LiteralPath $setup.FullName -Destination $stagedSetup
    Write-TranslationBrokerRecord (Join-Path $stage 'translation-worker.json') @{
        nonce=$nonce;sid=$account.Sid.Value;name=$account.User.Name;version=$env:EXPECTED_VERSION;session=$session
        payload=$env:EXPECTED_EXE_SHA256;setup=$env:EXPECTED_DIGEST;source=$env:EXPECTED_SOURCE;repository=$env:GITHUB_REPOSITORY
    }
    $child=Start-SmokeStandardWorker -Account $account -ScriptPath (Join-Path $stage 'selection-translation-standard-worker.ps1')
    $runtimeLimit=[Diagnostics.Stopwatch]::StartNew()
    while(!$child.WaitForExit(0) -and $runtimeLimit.Elapsed.TotalMinutes -lt 7){
        if(!$armed){
            $request=Read-TranslationWorkerEvidence 'arm-request.json'
            if($request){
                $arm=Inspect-TranslationRequest $request arm
                $knownPrivateWeb=$arm.PrivateWeb
                $fencedImage=$arm.Runtime.ExecutablePath;$fixtureExecutable=$arm.Installed
                $fence='NOIVARD-translation-qa-'+$nonce
                Install-TranslationEgressFence $fence $fencedImage
                Test-TranslationEgressPolicy $fence $fencedImage
                $armed=$arm
                Publish-TranslationPermit $request arm
                Write-Host 'Certified the signed private runtime and active all-profile outbound fence for the ordinary-user worker.'
            }
        }elseif(!$positive){
            $request=Read-TranslationWorkerEvidence 'positive-request.json'
            if($request){
                $confirm=Inspect-TranslationRequest $request positive
                if($confirm.Runtime.ProcessId -ne $armed.Runtime.ProcessId -or $confirm.Runtime.CreationDate -ne $armed.Runtime.CreationDate -or
                   $confirm.Runtime.ExecutablePath -cne $armed.Runtime.ExecutablePath -or $confirm.Guard.ProcessId -ne $armed.Guard.ProcessId -or
                   $confirm.Guard.CreationDate -ne $armed.Guard.CreationDate){throw 'Private translation runtime or canary changed before positive consent'}
                Test-TranslationEgressPolicy $fence $confirm.Runtime.ExecutablePath
                Publish-TranslationPermit $request positive
                $positive=$true
            }
        }
        Start-Sleep -Milliseconds 80
    }
    if(!$child.WaitForExit(0)){throw 'Ordinary-user translation smoke exceeded its bounded runtime'}
    $workerExit=$child.ReadExitCode()
    if($null -eq $workerExit){throw 'No verified ordinary-user translation exit code'}
    # This observation is independent of and cannot grant qualification.
    # Neither runtime paths nor raw worker output are reported here.
    try{
        $typed=Read-TranslationWorkerEvidence 'typed-context-result.json'
        if($armed -and $typed -and $typed.Count -eq 7 -and $typed.nonce -ceq $nonce -and
           $typed.status -ceq 'observed' -and $typed.version -cmatch '\A[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+\z' -and
           $typed.imageHash -cmatch '\A[0-9a-f]{64}\z' -and $typed.top -cmatch '\Am[01]s[01]e[01]k[01]u[012]\z' -and
           $typed.same -cmatch '\A(?:m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu))\z' -and
           $typed.nested -cmatch '\A(?:m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu))\z'){
            $signedImage=Get-Item -LiteralPath $armed.Runtime.ExecutablePath
            if($signedImage.VersionInfo.FileVersion -cne $typed.version -or
               ($signedImage.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
               (Get-FileHash -LiteralPath $signedImage.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $typed.imageHash){
                throw 'Typed runtime identity differs from certified image'
            }
            Write-Host "Typed SDK 1.0.2903.40 runtime $($typed.version) sha256 $($typed.imageHash): top=$($typed.top), same-url-iframe=$($typed.same), nested-iframe=$($typed.nested) (m=main,s=selection,e=editable,k=selected-text,u=frame-URI absent/equal/different)"
        }elseif($typed -and $typed.nonce -ceq $nonce -and $typed.status -cin
            'unavailable','typed-runtime-path','typed-runtime-signature','typed-runtime-version','typed-runtime-hash',
            'ordinary-image-mismatch','typed-environment-override','typed-registry-override','typed-staged-executable',
            'typed-scratch-directory','typed-local-origin','typed-host-launch','typed-host-identity','typed-host-supervision',
            'typed-host-failed','typed-record-invalid','typed-cleanup-failed'){
            Write-Warning "Typed WebView2 diagnostic FAIL: $($typed.status)."
        }else{
            Write-Warning 'Typed WebView2 diagnostic FAIL: no verified typed evidence.'
        }
    }catch{
        Write-Warning 'Typed WebView2 diagnostic FAIL: rejected typed evidence.'
    }
    if($fixedContext){
        try{
            $fixed=Read-TranslationWorkerEvidence 'fixed-context-result.json'
            if($fixed -and $fixed.Count -eq 7 -and $fixed.nonce -ceq $nonce -and $fixed.status -ceq 'observed' -and
               $fixed.version -ceq $fixedContext.version -and $fixed.imageHash -ceq $fixedContext.sha256 -and
               $fixed.top -cmatch '\Am[01]s[01]e[01]k[01]u[012]\z' -and
               $fixed.same -cmatch '\A(?:m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu))\z' -and
               $fixed.nested -cmatch '\A(?:m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu))\z'){
                foreach($rule in $fixedRules){Test-TranslationEgressPolicy $rule.Name $rule.Image}
                if([TranslationControllerFile]::Sha256($fixedContext.image) -cne $fixed.imageHash){
                    throw 'Fixed runtime image changed after proof'
                }
                Write-Host "Typed SDK 1.0.2903.40 independently fenced FIXED runtime $($fixed.version) sha256 $($fixed.imageHash): top=$($fixed.top), same-url-iframe=$($fixed.same), nested-iframe=$($fixed.nested)"
            }elseif($fixed -and $fixed.nonce -ceq $nonce -and $fixed.status -cin
              'typed-runtime-path','typed-runtime-signature','typed-runtime-version','typed-runtime-hash','fixed-permit-mismatch',
              'typed-environment-override','typed-registry-override','typed-staged-executable','typed-scratch-directory',
              'typed-local-origin','typed-host-launch','typed-host-identity','typed-host-supervision',
              'typed-host-failed','typed-record-invalid','typed-cleanup-failed'){
                Write-Warning "Fixed Version typed comparison failed at $($fixed.status)."
            }else{
                Write-Warning 'Fixed Version typed comparison returned no verified evidence.'
            }
        }catch{
            Write-Warning 'Fixed Version typed comparison rejected the evidence or the effective fence.'
        }
    }
    $complete=Read-TranslationWorkerEvidence 'worker-result.json'
    if($workerExit -ne 0 -or !$armed -or !$positive -or !$complete -or
       $complete.nonce -cne $nonce -or $complete.status -cne 'passed' -or $complete.checkpoint -cne 'native'){
        $where=if($complete -and $complete.nonce -ceq $nonce -and $complete.checkpoint -cin 'setup','native'){$complete.checkpoint}else{'unknown'}
        # Only fixed, synthetic checkpoints may cross from the worker into CI.
        $detail='unknown'
        $vetoPattern='\A(?:default|provider)-consent-context-native-(?:foreground|tab-missing|ticket-not-live|ticket-busy|ticket-crashed|ticket-controller|ticket-suspend-pending|ticket-suspend-interface|ticket-suspend-query|ticket-asleep|ticket-document|ticket-source|ticket-source-mismatch|ticket-url|request-document|document-mismatch|sender-mismatch|target-query|target-missing|kind-query|editable-query|main-query|selection-query|kind-page|kind-image|kind-audio|kind-video|kind-unknown|editable|not-main|no-native-selection|uri-query|uri-invalid|uri-mismatch|callback-not-main-selected|callback-not-main-no-selection|callback-selected-post-selected-not-main|callback-selected-post-empty-not-main|callback-empty-post-selected-not-main|callback-empty-post-empty-not-main|callback-not-main-post-qualified-main|callback-not-main-post-main-no-selection|callback-not-main-post-unavailable)\z'
        if($where -ceq 'native' -and $complete.detail -is [string] -and ($complete.detail -cmatch $vetoPattern -or $complete.detail -cin @(
            'bootstrap','installed-profile','fixture-seed','canary-launch','canary-connect','runtime-discovery',
            'guard-exited','arm-permit','armed-loopback-launch','armed-loopback-frame','armed-loopback-connect',
            'armed-loopback-probe-exit','armed-loopback-guard-exit','armed-loopback-runtime',
            'armed-loopback-close-post','armed-loopback-close-wait','armed-loopback-close-exit-code',
            'ordinary-launch','ordinary-ready','default-consent-foreground','default-consent-select',
            'default-consent-popup','default-consent-dispatch','default-consent-menu-owner','default-consent-menu-popup',
            'default-consent-menu-pid','default-consent-menu-foreground','default-consent-menu-caption-unreadable',
            'default-consent-menu-caption-other','default-consent-context-native-ineligible','default-consent-context-no-witness',
            'default-consent-select-range-count','default-consent-select-collapsed','default-consent-select-mismatch',
            'default-consent-context-hit','default-consent-context-range-count','default-consent-context-collapsed',
            'default-consent-context-mismatch','default-consent-context-witness-ambiguous',
            'default-consent-menu-dismiss','default-consent-dialog-discovery','default-consent-dialog-foreground','default-consent-text',
            'default-consent-button','default-consent-proxy','default-consent-clipboard','default-consent-cancel',
            'default-cancel-child','default-cancel-proxy','default-cancel-clipboard',
            'provider-settings-open','provider-settings-search','provider-settings-choice','provider-settings-proxy',
            'provider-settings-return','provider-consent-foreground','provider-consent-select','provider-consent-popup',
            'provider-consent-dispatch','provider-consent-menu-dismiss','provider-consent-menu-owner','provider-consent-menu-popup',
            'provider-consent-menu-pid','provider-consent-menu-foreground','provider-consent-menu-caption-unreadable',
            'provider-consent-menu-caption-other','provider-consent-context-native-ineligible','provider-consent-context-no-witness',
            'provider-consent-select-range-count','provider-consent-select-collapsed','provider-consent-select-mismatch',
            'provider-consent-context-hit','provider-consent-context-range-count','provider-consent-context-collapsed',
            'provider-consent-context-mismatch','provider-consent-context-witness-ambiguous',
            'provider-consent-dialog-discovery','provider-consent-dialog-foreground','provider-consent-text','provider-consent-button',
            'positive-permit','provider-handoff-click','provider-handoff-child','provider-handoff-address',
            'provider-handoff-connect','provider-handoff-clipboard','provider-handoff-close',
            'editable-foreground','editable-select','editable-refusal','private-ready','private-foreground',
            'private-select','private-select-range-count','private-select-collapsed','private-select-mismatch',
            'private-refusal','profile-isolation','native-proof'))){
            $detail=$complete.detail
        }
        throw "Ordinary-user translation did not pass its complete native assertions (exit $workerExit; phase $where; stage $detail)"
    }
    foreach($path in $setup.FullName,$stagedSetup){
        if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST){
            throw 'Candidate installer changed during translation qualification'
        }
    }
    Test-TranslationEgressPolicy $fence $armed.Runtime.ExecutablePath
    Write-Host 'Verified installed native translation under the isolated ordinary account; positive provider handoff remained fenced.'
}finally{
    try{
        if($child){
            try{
                if(!$child.WaitForExit(0)){$child.Kill();if(!$child.WaitForExit(8000)){throw 'Translation worker still active; leaving the fence in place'}}
            }finally{$child.Dispose()}
        }
    }finally{
      try{
        # The common controller stops *all* processes of the exact temporary
        # SID, including independent provider children not returned to the UI
        # worker. If cleanup cannot be verified, do not remove the fence.
        if($account){Remove-SmokeStandardAccount -Account $account}
        if($fixedRules.Count){Remove-FixedTranslationProbeFences $fixedRules $account.Sid.Value}
        if($fence){
            if(Get-TranslationPrivateRuntime $knownPrivateWeb){throw 'Private runtime still active; leaving the outbound fence in place'}
            Assert-TranslationImagesStopped $account.Sid.Value $fixtureExecutable $fencedImage
            $rule=Get-NetFirewallRule -PolicyStore PersistentStore -Name $fence -ErrorAction SilentlyContinue
            if($rule){
                if($rule.Description -cne "Only synthetic NOIVARD translation QA: $fence"){
                    throw 'Refusing to remove a rule not owned by this disposable fixture'
                }
                $rule|Remove-NetFirewallRule -ErrorAction Stop
            }
            if(Get-NetFirewallRule -PolicyStore ActiveStore -Name $fence -ErrorAction SilentlyContinue){
                throw 'Could not remove the test-only WebView2 egress fence'
            }
        }
      }finally{foreach($pin in $pinnedDirectories){$pin.Dispose()}}
      if(Test-Path -LiteralPath $planned){Remove-Item -LiteralPath $planned -Force -Recurse}
    }
}
