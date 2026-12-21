# Elevated hosted-runner controller; do not launch the browser under this account.
param([Parameter(Mandatory)][string]$Python)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'smoke-standard-user.ps1')
Assert-SmokeHostedController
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
try {
    $account=New-SmokeStandardAccount
    $stage=New-SmokePrivateDirectory -Path $planned -Sid $account.Sid
    foreach($name in 'scripts','assets','dist'){New-Item -Path (Join-Path $stage $name) -ItemType Directory | Out-Null}
    foreach($name in 'temp','evidence'){$null=New-SmokePrivateDirectory -Path (Join-Path $stage $name) -Sid $account.Sid -Writable}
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
    if($child.ExitCode -ne 0){throw "Standard-user general smoke failed (exit $($child.ExitCode))"}
    $evidence=Get-Item -LiteralPath (Join-Path $stage 'evidence') -Force
    $workerProof=Get-Item -LiteralPath (Join-Path $evidence.FullName 'standard-worker.txt') -Force
    if(($evidence.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $workerProof.PSIsContainer -or ($workerProof.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        $workerProof.Length -gt 1048576 -or
        (Get-Content -LiteralPath $workerProof.FullName -Tail 1) -cne 'Full installed Windows smoke passed under the verified standard account.'){
        throw 'Missing successful standard-user fixture completion evidence'
    }
    foreach($file in @($setup,(Join-Path $stage 'dist/NOIVARD-Setup.exe'))){
        if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST){
            throw 'Candidate installer changed during standard-user testing'
        }
    }
} finally {
    try {
        if($child){
            try {
                if(!$child.HasExited){$child.Kill();if(!$child.WaitForExit(5000)){throw 'Standard worker did not stop'}}
            } finally {$child.Dispose()}
        }
    } finally {
        try {if($account){Remove-SmokeStandardAccount -Account $account}}
        finally {
            if($stage){
                $out=Get-Item -LiteralPath (Join-Path $stage 'evidence') -ErrorAction SilentlyContinue
                if($out -and $out.PSIsContainer -and !($out.Attributes -band [IO.FileAttributes]::ReparsePoint)){
                    $dest=Join-Path $repo 'dist/download-edge-qa'
                    New-Item -Path $dest -ItemType Directory -Force | Out-Null
                    foreach($name in 'standard-worker.txt','synthetic-corner.txt','outside-click-focus.txt','download-transitions.txt'){
                        $f=Get-Item -LiteralPath (Join-Path $out.FullName $name) -ErrorAction SilentlyContinue
                        if($f -and !$f.PSIsContainer -and !($f.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $f.Length -le 1048576){
                            Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $dest $name)
                            if($name -ceq 'standard-worker.txt'){Get-Content -LiteralPath $f.FullName | ForEach-Object {Write-Host "Worker: $_"}}
                        }
                    }
                }
            }
            if(Test-Path -LiteralPath $planned){Remove-Item -LiteralPath $planned -Force -Recurse}
        }
    }
}
