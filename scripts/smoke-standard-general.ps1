# Elevated hosted-runner controller; do not launch the browser under this account.
param([Parameter(Mandatory)][string]$Python)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'smoke-standard-user.ps1')
Assert-SmokeHostedController
function ConvertFrom-SmokeGeneralEvidence([string]$Name,[string]$Text) {
    if(!$Text){return $null}
    $lines=@($Text.TrimEnd([char]10,[char]13) -split '\r?\n')
    if($Name -ceq 'standard-worker.txt'){
        $allowed='standard-profile-and-artifact-verified','session-restored','downloads-and-service-verified',
            'private-save-as-verified','cosmetic-hidden-form-intact','cosmetic-visible-form-intact','clean-copy-verified',
            'passed','failed-bootstrap','failed-profile','failed-inputs','failed-installed-smoke','failed-installer-recheck',
            'failed-install','failed-startup-and-reinstall','failed-javascript-and-warm-session','failed-download-and-collision',
            'failed-service-and-downloads','failed-cold-session','failed-network-shield','failed-cosmetic-shield',
            'failed-custom-shield-rule','failed-shield-copy-input','failed-shield-copy-owner','failed-shield-copy-value',
            'failed-reading-and-tab-sets','failed-split-and-transfer','failed-private-save-as',
            'failed-reading-open','failed-reading-save','failed-tab-sets-open',
            'failed-tab-sets-save','failed-tab-sets-persist','failed-split-layout',
            'failed-split-set-save','failed-split-set-restore','failed-transfer-open',
            'failed-transfer-pause','failed-transfer-resume','failed-transfer-cancel',
            'failed-javascript-and-private-window','failed-uninstall',
            'failed-service-full-initial-fixture','failed-service-full-initial-default-page','failed-service-full-initial-default-input',
            'failed-service-full-initial-default-settings','failed-service-full-initial-default-save','failed-service-full-initial-default-restore',
            'failed-service-full-initial-optin-search','failed-service-full-initial-optin-save','failed-service-full-initial-overlay-page',
            'failed-service-full-initial-overlay-input','failed-service-full-initial-overlay-open','failed-service-full-initial-overlay-search',
            'failed-service-full-initial-overlay-escape','failed-service-full-initial-overlay-dom',
            'failed-service-full-initial-default-focus','failed-service-full-initial-default-click','failed-service-full-initial-default-caret',
            'failed-service-full-initial-default-type','failed-service-full-initial-default-title','failed-service-full-initial-overlay-focus',
            'failed-service-full-initial-overlay-click','failed-service-full-initial-overlay-caret','failed-service-full-initial-overlay-type',
            'failed-service-full-initial-overlay-title',
            'failed-service-full-overlay-input','failed-service-full-overlay-click','failed-service-full-overlay-open',
            'failed-service-full-overlay-layout','failed-service-full-overlay-return','failed-service-full-overlay-dom',
            'failed-service-full-optout-settings','failed-service-full-optout-settings-title',
            'failed-service-full-optout-settings-card','failed-service-full-optout-settings-search',
            'failed-service-full-optout-save','failed-service-full-optout-promote',
            'failed-service-full-optout-return','failed-service-full-tab-input','failed-service-full-tab-click',
            'failed-service-full-tab-open','failed-service-full-tab-session','failed-service-full-cleanup'
        if($lines.Count -gt 16 -or @($lines | Where-Object {$_ -cnotin $allowed}).Count){return $null}
        return ($lines -join "`n")
    }
    if($Name -ceq 'synthetic-corner.txt'){
        if($lines.Count -eq 1 -and $lines[0] -ceq 'capture-unavailable'){return 'capture-unavailable'}
        $coverage='cornerExterior=[0-9]{1,5} cornerChanged=[0-9]{1,5} cornerLevels=[0-9]{1,3} cornerMaxDifference=[0-9]{1,3} allUnchanged=[0-9]{1,5} farControlUnchanged=[0-9]{1,4}/[0-9]{1,4}'
        $boolean='(?:True|False)'
        $shape="\ACAPTUREBLT $coverage; dpi=[0-9]{2,4} sample=([0-9]{1,3})x([0-9]{1,3}) edgeVisible=$boolean layered=$boolean transparent=$boolean behindFront=$boolean containsCorner=$boolean controlOutsideLayer=$boolean(?=; plain capture: )"
        $m=[regex]::Match($lines[0],$shape)
        if(!$m.Success -or $lines.Count -lt 3 -or $lines[1] -cne 'I=inside . unchanged + low * medium # high'){return $null}
        $width=[int]$m.Groups[1].Value; $height=[int]$m.Groups[2].Value
        if($width -lt 1 -or $width -gt 512 -or $height -lt 1 -or $height -gt 512 -or $lines.Count -ne ($height+2)){return $null}
        $rows=$lines[2..($lines.Count-1)]
        if(@($rows | Where-Object {$_.Length -ne $width -or $_ -cnotmatch '\A[I.+*#]+\z'}).Count){return $null}
        # Keep the known synthetic categories only, never the renderer's raw
        # optional plain-capture error or any user/window text.
        return ((@($m.Value,$lines[1])+$rows) -join "`n")
    }
    if($Name -ceq 'outside-click-focus.txt'){
        $b='(?:True|False)'
        $role='(?:none|stale|(?:owner|owner-child|owned|foreign)/(?:browser|webview|edit|static|button|dialog|taskbar|desktop|other)/process=(?:browser|other)/thread=(?:owner|other))'
        $q="(?:unavailable|active=$role focus=$role capture=$role)"
        $state="owner=$b foreground=$role belongs=$b client=$b origin=$b address=$b addressVisible=$b addressBounds=$b liveQueue=\[$q\] ownerQueue=\[$q\]"
        # Both queues contain only fixed roles and control classes; no
        # free-form payload, title, process ID or HWND is allowed.
        $trace="\A(?:(?:after flyout became visible|before mouse down|after mouse up|passive settle \+[0-9]{1,6} ms|last input state): $state|(?:same live DOM accepted outside-click typing|physical Downloads arrow reopened) at [0-9]{1,6} ms)\z"
        if($lines.Count -gt 64 -or @($lines | Where-Object {$_ -cnotmatch $trace}).Count){return $null}
        return ($lines -join "`n")
    }
    return $null
}
if($env:EXPECTED_SOURCE -cnotmatch '\A[0-9a-f]{40}\z' -or $env:EXPECTED_VERSION -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
   $env:EXPECTED_DIGEST -cnotmatch '\A[0-9a-f]{64}\z' -or $env:EXPECTED_EXE_SHA256 -cnotmatch '\A[0-9a-f]{64}\z'){
    throw 'Missing immutable qualification metadata'
}
$repo=(Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$head=& git -C $repo rev-parse HEAD
if($LASTEXITCODE -ne 0 -or $head -cne $env:EXPECTED_SOURCE){throw 'Standard smoke source differs from artifact source'}
$setup=(Get-Item -LiteralPath (Join-Path $repo 'dist/NOIVARD-Setup.exe')).FullName
if((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST){
    throw 'Standard smoke refused an unverified installer'
}
$pythonExe=Get-Item -LiteralPath $Python
if($pythonExe.PSIsContainer -or $pythonExe.Name -ine 'python.exe' -or ($pythonExe.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'Resolve the installed Windows Python interpreter explicitly'
}
$controllerSession=[Diagnostics.Process]::GetCurrentProcess().SessionId
$public=Get-Item -LiteralPath $env:PUBLIC -Force
if(!$public.PSIsContainer -or ($public.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'Expected the ordinary local Public profile for staged ACLs'
}
$planned=Join-Path $public.FullName ('NoivardSmoke-'+[guid]::NewGuid().ToString('N'))
$account=$null
$child=$null
$stage=$null
$publicPin=$null
$stagePin=$null
$evidencePin=$null
$workerState=$null
$workerExit=$null
$evidenceManifest=[ordered]@{'standard-worker.txt'=4096;'synthetic-corner.txt'=65536;'outside-click-focus.txt'=16384}
try {
    $publicPin=[SmokeStandardUser]::PinEvidenceDirectory($public.FullName)
    $account=New-SmokeStandardAccount
    $stage=New-SmokePrivateDirectory -Path $planned -Sid $account.Sid
    foreach($name in 'scripts','assets','dist'){New-Item -Path (Join-Path $stage $name) -ItemType Directory | Out-Null}
    $null=New-SmokePrivateDirectory -Path (Join-Path $stage 'temp') -Sid $account.Sid -Writable
    $evidenceDir=New-SmokePrivateDirectory -Path (Join-Path $stage 'evidence') -Sid $account.Sid -Evidence -EvidenceFiles @($evidenceManifest.Keys)
    $stagePin=[SmokeStandardUser]::PinEvidenceDirectory($stage)
    $evidencePin=[SmokeStandardUser]::PinEvidenceDirectory($evidenceDir)
    # No workspace-wide ACL grants and no arbitrary source tree or Git credentials.
    $paths=@(
        'scripts/smoke.ps1','scripts/slow_download.py','scripts/service-smoke.ps1','scripts/service-smoke.cs',
        'scripts/shield-network-smoke.ps1','scripts/smoke-medium-browser.ps1','scripts/smoke-medium-browser.cs',
        'scripts/smoke-standard-user.cs','assets/mark.png','dist/NOIVARD-Setup.exe')
    foreach($name in $paths){
        $file=Get-Item -LiteralPath (Join-Path $repo $name) -Force
        if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Cannot stage input: $name"}
        Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $stage $name)
    }
    $entry=Join-Path $stage 'worker.ps1'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'smoke-standard-general-worker.ps1') -Destination $entry
    $cfg=[ordered]@{
        Version=$env:EXPECTED_VERSION; Source=$env:EXPECTED_SOURCE; InstallerSha=$env:EXPECTED_DIGEST; ExeSha=$env:EXPECTED_EXE_SHA256
        Sid=$account.Sid.Value; Session=$controllerSession; Python=$pythonExe.FullName
        ControllerProfile=$env:USERPROFILE; ControllerLocalAppData=$env:LOCALAPPDATA
    }
    $cfg | ConvertTo-Json -Compress | Set-Content -LiteralPath (Join-Path $stage 'smoke-input.json') -Encoding utf8
    Write-Host 'Starting the complete pre-existing installed smoke as a verified standard Windows user.'
    $child=Start-SmokeStandardWorker -Account $account -ScriptPath $entry
    if(!$child.WaitForExit(11*60*1000)){throw 'Standard-user general smoke exceeded its bounded runtime'}
    $workerExit=$child.ReadExitCode()
    foreach($file in @($setup,(Join-Path $stage 'dist/NOIVARD-Setup.exe'))){
        if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST){
            throw 'Candidate installer changed during standard-user testing'
        }
    }
} finally {
    try {
        try {
            if($child){
                try {
                    if(!$child.WaitForExit(0)){$child.Kill();if(!$child.WaitForExit(5000)){throw 'Standard worker did not stop'}}
                } finally {$child.Dispose()}
            }
        } finally {
            # Stop all processes with the dedicated SID and remove its local
            # profile before the controller opens any worker-controlled evidence.
            if($account){Remove-SmokeStandardAccount -Account $account}
        }
        if($stagePin -and $evidencePin){
            $dest=Join-Path $repo 'dist/download-edge-qa'
            New-Item -Path $dest -ItemType Directory -Force | Out-Null
            foreach($name in $evidenceManifest.Keys){
                $text=[SmokeStandardUser]::ReadEvidence($evidenceDir,$name,$evidenceManifest[$name])
                $safe=ConvertFrom-SmokeGeneralEvidence $name $text
                if($safe){[IO.File]::WriteAllText((Join-Path $dest $name),$safe+"`n")}
                if($name -ceq 'standard-worker.txt'){$workerState=$safe}
            }
        }
    } finally {
        if($evidencePin){$evidencePin.Dispose()}
        if($stagePin){$stagePin.Dispose()}
        try {if(Test-Path -LiteralPath $planned){Remove-Item -LiteralPath $planned -Force -Recurse}}
        finally {if($publicPin){$publicPin.Dispose()}}
    }
}
if($workerState){Write-Host ('Verified fixture stages: '+($workerState -replace '\n',', '))}
if($null -eq $workerExit){throw 'No verified standard-user general smoke exit code'}
if($workerExit -ne 0){throw "Standard-user general smoke failed (exit $workerExit)"}
if(!$workerState -or ($workerState -split '\n')[-1] -cne 'passed'){
    throw 'Missing successful standard-user fixture completion evidence'
}
