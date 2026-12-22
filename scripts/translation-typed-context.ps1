# Test-only same-image typed SDK probe; never substitutes for mandatory consent.
function Install-TypedTranslationProbe([string]$Stage,[string]$FixtureSource) {
    $sdk=Join-Path $Stage 'typed-sdk.nupkg'
    $uri='https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.2903.40/microsoft.web.webview2.1.0.2903.40.nupkg'
    Invoke-WebRequest -Uri $uri -OutFile $sdk -TimeoutSec 45 -MaximumRedirection 0
    if((Get-FileHash -LiteralPath $sdk -Algorithm SHA256).Hash.ToLowerInvariant() -cne
        'ef128016dd1e51c59178c827ed5b8aa3322c57afa8675d930f8109505542ad74'){throw 'Typed SDK digest mismatch'}
    $files=@{
        'lib/net462/Microsoft.Web.WebView2.Core.dll'='Microsoft.Web.WebView2.Core.dll'
        'lib/net462/Microsoft.Web.WebView2.WinForms.dll'='Microsoft.Web.WebView2.WinForms.dll'
        'build/native/x64/WebView2Loader.dll'='WebView2Loader.dll'
    }
    $zip=[IO.Compression.ZipFile]::OpenRead($sdk)
    try{
        foreach($name in $files.Keys){
            $entry=$zip.GetEntry($name)
            if(!$entry -or $entry.Length -lt 1 -or $entry.Length -gt 8000000){throw 'Invalid typed SDK library'}
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,(Join-Path $Stage $files[$name]))
        }
    }finally{$zip.Dispose()}
    Remove-Item -LiteralPath $sdk
    $csc=Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
    $out=Join-Path $Stage 'NOIVARD.TypedContext.exe'
    $core=Join-Path $Stage 'Microsoft.Web.WebView2.Core.dll'
    $forms=Join-Path $Stage 'Microsoft.Web.WebView2.WinForms.dll'
    & $csc /nologo /target:exe /platform:x64 "/out:$out" /r:System.Windows.Forms.dll /r:System.Drawing.dll "/r:$core" "/r:$forms" $FixtureSource *> $null
    if($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $out -PathType Leaf)){throw 'Could not compile typed WebView2 fixture'}
}

function Invoke-TypedTranslationProbe($Broker,[string]$Root,[string]$RuntimeImage,[string]$OrdinaryWeb) {
    $evidence=@{nonce=$Broker.nonce;status='unavailable'}
    $sidecar=$null;$origin=$null;$udf=$null
    try{
        $image=Get-Item -LiteralPath $RuntimeImage -Force
        $sig=Get-AuthenticodeSignature -LiteralPath $image.FullName
        $version=$image.VersionInfo.FileVersion
        if($sig.Status -ne 'Valid' -or !$sig.SignerCertificate -or
           $sig.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)' -or
           $version -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+\z'){throw 'Typed probe runtime was not trusted'}
        $hash=(Get-FileHash -LiteralPath $image.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $ordinary=Get-TranslationPrivateRuntime $OrdinaryWeb
        if(!$ordinary -or $ordinary.ExecutablePath -ine $image.FullName){
            $evidence.status='ordinary-image-mismatch'
            throw 'Typed probe cannot compare to the installed ordinary browser'
        }
        # Do not intentionally launch a potentially overridden/unfenced image.
        foreach($v in 'WEBVIEW2_BROWSER_EXECUTABLE_FOLDER','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_RELEASE_CHANNEL_PREFERENCE'){
            if([Environment]::GetEnvironmentVariable($v,'Process')){throw 'Unexpected WebView2 resource override'}
        }
        foreach($hive in 'HKCU:\','HKLM:\'){
            foreach($policyRoot in 'SOFTWARE\Policies','SOFTWARE\WOW6432Node\Policies'){
                if(Test-Path -LiteralPath ($hive+$policyRoot+'\Microsoft\Edge\WebView2\BrowserExecutableFolder')){
                    throw 'Unexpected WebView2 browser executable policy'
                }
            }
        }
        $file=Get-Item -LiteralPath (Join-Path $Broker.stage 'NOIVARD.TypedContext.exe') -Force
        if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){
            throw 'Invalid staged typed probe'
        }
        $origin=[PageToolsOrigin]::new()
        $udf=Join-Path $Root 'TypedContextWeb'
        $stdout=Join-Path $Root 'typed-context.out'
        $stderr=Join-Path $Root 'typed-context.err'
        $argsForProbe=@(($origin.Url+'/'),$image.FullName,$udf,$hash,$version) | ForEach-Object {[SmokeMediumBrowser]::Quote($_)}
        $sidecar=Start-Process -FilePath $file.FullName -ArgumentList $argsForProbe -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        [SmokeMediumBrowser]::AssertMedium($sidecar)
        $activation=New-Object -ComObject WScript.Shell
        $until=[Diagnostics.Stopwatch]::StartNew()
        while(!$sidecar.WaitForExit(140) -and $until.Elapsed.TotalSeconds -lt 37){
            $sidecar.Refresh()
            if($sidecar.MainWindowTitle -ceq 'NOIVARD typed context diagnostic' -and
               $sidecar.MainWindowHandle -ne [ServiceSmoke]::GetForegroundWindow()){
                $null=$activation.AppActivate($sidecar.Id)
            }
        }
        if(!$sidecar.WaitForExit(0) -or $sidecar.ExitCode -ne 0 -or (Get-Item -LiteralPath $stdout).Length -gt 512){
            $evidence.status='typed-host-failed'
            throw 'Typed WebView2 probe did not return evidence'
        }
        $line=[IO.File]::ReadAllText($stdout).Trim()
        $record=[regex]::Match($line,'\ATYPED_CONTEXT ([0-9]+\.[0-9]+\.[0-9]+\.[0-9]+) ([0-9a-f]{64}) (m[01]s[01]e[01]k[01]u[012]) (m[01]s[01]e[01]k[01]u[012]|failed) (m[01]s[01]e[01]k[01]u[012]|failed)\z')
        if(!$record.Success -or $record.Groups[1].Value -cne $version -or $record.Groups[2].Value -cne $hash){
            $evidence.status='typed-record-invalid'
            throw 'Typed context evidence is not attested'
        }
        $evidence.status='observed'
        $evidence.version=$version;$evidence.imageHash=$hash
        $evidence.top=$record.Groups[3].Value;$evidence.same=$record.Groups[4].Value;$evidence.nested=$record.Groups[5].Value
    }catch{
        # Print no exception, path, URL or selection in the controller.
    }finally{
        try{
            if($sidecar){
                try{
                    if(!$sidecar.HasExited){$sidecar.Kill($true);if(!$sidecar.WaitForExit(5000)){throw 'Typed fixture process still active'}}
                }finally{$sidecar.Dispose()}
            }
            if($udf){
                $drain=[Diagnostics.Stopwatch]::StartNew()
                while((Get-TranslationPrivateRuntime $udf) -and $drain.ElapsedMilliseconds -lt 6000){
                    Start-Sleep -Milliseconds 100
                }
                if(Get-TranslationPrivateRuntime $udf){
                    $evidence.status='typed-cleanup-failed'
                    throw 'Typed fixture WebView process still active'
                }
            }
        }finally{
            if($origin){$origin.Dispose()}
            Write-TranslationBrokerRecord (Join-Path $Broker.result 'typed-context-result.json') $evidence
        }
    }
}
