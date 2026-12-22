# Entry point of the temporary, already attested standard-user process.
$ErrorActionPreference='Stop'
$stage=$PSScriptRoot
$log=Join-Path $stage 'evidence/standard-worker.txt'
$utf8=[Text.UTF8Encoding]::new($false)
function Write-WorkerLog($value) {
    [IO.File]::AppendAllText($log,([string]$value)+[Environment]::NewLine,$utf8)
}
$phase='bootstrap'
try {
    $cfg=Get-Content -Raw -LiteralPath (Join-Path $stage 'smoke-input.json') | ConvertFrom-Json
    Add-Type -Path (Join-Path $stage 'scripts/smoke-standard-user.cs')
    [SmokeStandardUser]::AssertCurrent([string]$cfg.Sid,[int]$cfg.Session)
    if(!$IsWindows -or ![Environment]::UserInteractive -or ![Threading.Thread]::CurrentThread.GetApartmentState().Equals([Threading.ApartmentState]::STA)){
        throw 'General smoke requires a standard STA worker on the runner desktop'
    }
    if($cfg.Source -cnotmatch '\A[0-9a-f]{40}\z' -or $cfg.Version -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
       $cfg.InstallerSha -cnotmatch '\A[0-9a-f]{64}\z' -or $cfg.ExeSha -cnotmatch '\A[0-9a-f]{64}\z'){
        throw 'Invalid readonly staged qualification metadata'
    }
    $phase='profile'
    if(!$env:LOCALAPPDATA -or !$env:USERPROFILE -or
       $env:LOCALAPPDATA -ine [Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData) -or
       $env:USERPROFILE -ine [Environment]::GetFolderPath([Environment+SpecialFolder]::UserProfile) -or
       $env:USERPROFILE -ieq [string]$cfg.ControllerProfile -or
       $env:LOCALAPPDATA -ieq [string]$cfg.ControllerLocalAppData -or
       (Get-ChildItem Env: | Where-Object Name -Like 'WEBVIEW2_*')){
        throw 'Unexpected profile or inherited WebView2 environment in standard worker'
    }
    $phase='inputs'
    $python=Get-Item -LiteralPath ([string]$cfg.Python)
    if($python.PSIsContainer -or $python.Name -ine 'python.exe' -or ($python.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'The staged smoke requires the explicitly resolved Python executable'
    }
    $setup=Join-Path $stage 'dist/NOIVARD-Setup.exe'
    if((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant() -cne $cfg.InstallerSha){
        throw 'The standard worker received different installer bytes'
    }
    # Pass ONLY deliberate qualification inputs into the environment created for this
    # local user. Do not forward the controller PATH, GITHUB_TOKEN or other context.
    $env:EXPECTED_VERSION=[string]$cfg.Version
    $env:EXPECTED_SOURCE=[string]$cfg.Source
    $env:EXPECTED_DIGEST=[string]$cfg.InstallerSha
    $env:EXPECTED_EXE_SHA256=[string]$cfg.ExeSha
    $env:GITHUB_ACTIONS='true'
    $env:RUNNER_ENVIRONMENT='github-hosted'
    $env:RUNNER_TEMP=Join-Path $stage 'temp'
    $env:NOIVARD_SMOKE_DIAGNOSTICS=Join-Path $stage 'evidence'
    Set-Location -LiteralPath $stage
    $phase='installed-smoke'
    $env:NOIVARD_SMOKE_PHASE=$null
    Write-WorkerLog 'standard-profile-and-artifact-verified'
    # Do not put arbitrary browser titles, exception messages, or subprocess
    # text in a file the controller will read. Only fixed fixture checkpoints.
    & ./scripts/smoke.ps1 -PythonPath $python.FullName *>&1 | ForEach-Object {
        $line=[string]$_
        if($line -ceq 'Cold relaunch restored ordered pages, active selection, and an inactive blank tab'){
            Write-WorkerLog 'session-restored'
        }elseif($line -ceq 'Verified service tabs, Downloads overlay and tab, persisted preference and live WebView focus'){
            Write-WorkerLog 'downloads-and-service-verified'
        }elseif($line -ceq 'Clean copy passed'){
            Write-WorkerLog 'clean-copy-verified'
        }elseif($line -ceq 'Private Save As and history/session isolation passed'){
            Write-WorkerLog 'private-save-as-verified'
        }elseif($line -cmatch '\APage title CssProbe-(Hidden|Visible)-FormIntact — NOIVARD\z'){
            if($Matches[1] -ceq 'Hidden'){Write-WorkerLog 'cosmetic-hidden-form-intact'}
            else{Write-WorkerLog 'cosmetic-visible-form-intact'}
        }
    }
    $phase='installer-recheck'
    if((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant() -cne $cfg.InstallerSha){
        throw 'Staged installer changed during the standard-user smoke'
    }
    Write-WorkerLog 'passed'
    exit 0
} catch {
    if($phase -ceq 'installed-smoke' -and $env:NOIVARD_SMOKE_PHASE -cmatch '\A(?:install|startup-and-reinstall|javascript-and-warm-session|download-and-collision|service-and-downloads|service-full-(?:initial-(?:default|overlay)-(?:focus|click|caret|type|title)|initial-fixture|initial-default-page|initial-default-input|initial-default-settings|initial-default-save|initial-default-restore|initial-optin-search|initial-optin-save|initial-overlay-page|initial-overlay-input|initial-overlay-open|initial-overlay-search|initial-overlay-escape|initial-overlay-dom|overlay-input|overlay-click|overlay-open|overlay-layout|overlay-return|overlay-dom|optout-settings(?:-(?:title|card|search))?|optout-save|optout-promote|optout-return|tab-input|tab-click|tab-open|tab-session|cleanup)|cold-session|network-shield|cosmetic-shield|custom-shield-rule|shield-copy-(?:input|owner|value)|reading-and-tab-sets|split-and-transfer|reading-open|reading-save|tab-sets-open|tab-sets-save|tab-sets-persist|split-layout|split-set-save|split-set-restore|transfer-open|transfer-pause|transfer-resume|transfer-cancel|private-save-as|javascript-and-private-window|uninstall)\z'){
        $phase=$env:NOIVARD_SMOKE_PHASE
    }
    Write-WorkerLog ('failed-'+$phase)
    exit 1
}
