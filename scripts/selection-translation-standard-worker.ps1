# The release controller owns firewall changes; this worker runs only as its
# newly provisioned ordinary account and never logs controller credentials.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'selection-translation-broker.ps1')
. (Join-Path $PSScriptRoot 'smoke-medium-browser.ps1')
if(!$IsWindows -or ![Environment]::UserInteractive){throw 'Translation worker requires an interactive disposable Windows desktop'}
$settings=Read-TranslationBrokerRecord (Join-Path $PSScriptRoot 'translation-worker.json')
$id=[Security.Principal.WindowsIdentity]::GetCurrent()
try{
    if(!$settings -or $settings.nonce -cnotmatch '\A[0-9a-f]{32}\z' -or $settings.sid -cne $id.User.Value -or
       $settings.name -cne $env:USERNAME -or $settings.name -cnotmatch '\Anvsmk[a-f0-9]{12}\z' -or
       $settings.version -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
       $settings.payload -cnotmatch '\A[0-9a-f]{64}\z' -or $settings.setup -cnotmatch '\A[0-9a-f]{64}\z' -or
       $settings.source -cnotmatch '\A[0-9a-f]{40}\z' -or $settings.repository -cne 'ABambony/noivard-browser'){
        throw 'Invalid identity or pinned packages for the disposable translation worker'
    }
}finally{$id.Dispose()}
Import-SmokeMediumBrowser
[SmokeMediumBrowser]::AssertMedium([Diagnostics.Process]::GetCurrentProcess())
if([Diagnostics.Process]::GetCurrentProcess().SessionId -ne $settings.session){
    throw 'Translation worker is outside the controller-attested desktop session'
}
foreach($name in 'GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','ACTIONS_CACHE_URL'){
    if([Environment]::GetEnvironmentVariable($name,'Process')){throw 'Translation worker inherited an unexpected controller credential or endpoint'}
}
$resultPath=Join-Path ([IO.Path]::GetDirectoryName($PSScriptRoot)) 'translation-result'
$result=Get-Item -LiteralPath $resultPath -Force
if(!$result.PSIsContainer -or ($result.Attributes -band [IO.FileAttributes]::ReparsePoint)){
    throw 'Translation worker output directory must not be redirected'
}
$log=Join-Path $result.FullName 'worker.log'
$checkpoint='setup';$nativeStage='bootstrap';$cancelProxy='';$preOrdinaryConnect=''
try{
    $local=[Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
    if(!$local -or ![string]::Equals($env:LOCALAPPDATA,$local,[StringComparison]::OrdinalIgnoreCase)){
        throw 'Translation worker did not inherit its actual LocalAppData profile'
    }
    $installDir=Join-Path $local 'Programs/NOIVARD Browser'
    $reg='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
    if((Test-Path -LiteralPath $installDir) -or (Test-Path -LiteralPath $reg) -or
       (Test-Path -LiteralPath (Join-Path $local 'NOIVARD Studio/Browser'))){
        throw 'Translation worker account is not clean'
    }
    $setup=Get-Item -LiteralPath (Join-Path $PSScriptRoot 'NOIVARD-Setup.exe') -Force
    if($setup.PSIsContainer -or ($setup.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $settings.setup){
        throw 'Staged installer does not match the immutable candidate'
    }
    $installer=Start-Process -FilePath $setup.FullName -ArgumentList '/S' -PassThru
    try{
        if(!$installer.WaitForExit(45000) -or $installer.ExitCode -ne 0){throw 'Silent ordinary-user candidate installation failed'}
    }finally{
        if(!$installer.HasExited){$installer.Kill($true);$null=$installer.WaitForExit(8000)}
        $installer.Dispose()
    }
    $exe=Join-Path $installDir 'NOIVARD.exe'
    if((Get-ItemProperty -LiteralPath $reg).DisplayVersion -cne $settings.version -or
       (Get-Item -LiteralPath $exe).VersionInfo.FileVersion -cne $settings.version -or
       (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $settings.payload){
        throw 'Ordinary-user installed version or executable hash differs from the verified candidate'
    }
    # Only these synthetic hosted-fixture attestations are supplied to the
    # prior guard. The OS, not the controller, owns USERPROFILE/LOCALAPPDATA.
    $env:GITHUB_ACTIONS='true';$env:RUNNER_ENVIRONMENT='github-hosted';$env:RUNNER_TEMP=$result.FullName
    $broker=@{nonce=$settings.nonce;stage=$PSScriptRoot;result=$result.FullName}
    $checkpoint='native'
    & (Join-Path $PSScriptRoot 'selection-translate-smoke.ps1') -PreviewExe $exe -InstalledDisposableRunner `
        -ExpectedExeSha256 $settings.payload -TranslationBroker $broker -NativeStage ([ref]$nativeStage) -CancellationProxyEvidence ([ref]$cancelProxy) -PreOrdinaryConnectEvidence ([ref]$preOrdinaryConnect) *>&1 | Out-File -LiteralPath $log -Encoding utf8 -Width 4096
    $nativeStage='native-proof'
    if((Get-Content -LiteralPath $log -Tail 1) -cne 'PASS: selected text only, provider choice, default cancel, non-copy empty private handoff intercepted locally, no automatic action in editable/private context.'){
        throw 'Missing exact native translation success proof'
    }
    Write-TranslationBrokerRecord (Join-Path $result.FullName 'worker-result.json') @{
        nonce=$settings.nonce;status='passed';checkpoint='native';cancelProxy=$cancelProxy;preOrdinaryConnect=$preOrdinaryConnect
    }
    exit 0
}catch{
    [IO.File]::AppendAllText($log,($_|Out-String)+[Environment]::NewLine)
    Write-TranslationBrokerRecord (Join-Path $result.FullName 'worker-result.json') @{
        nonce=$settings.nonce;status='failed';checkpoint=$checkpoint;detail=$nativeStage;cancelProxy=$cancelProxy;preOrdinaryConnect=$preOrdinaryConnect
    }
    exit 1
}

