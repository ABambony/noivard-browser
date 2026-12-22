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

function New-TypedTranslationScratch([string]$Root) {
    $temp=Get-Item -LiteralPath ([IO.Path]::GetTempPath()) -Force
    $full=[IO.Path]::GetFullPath($Root)
    if(!$temp.PSIsContainer -or ($temp.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       ![StringComparer]::OrdinalIgnoreCase.Equals([IO.Path]::GetDirectoryName($full),$temp.FullName.TrimEnd('\','/')) -or
       [IO.Path]::GetFileName($full) -cnotmatch '\Anoivard-translation-[0-9a-f]{32}\z'){
        throw 'Typed diagnostic refused an unexpected worker scratch path'
    }
    # Without -Force this fails if a directory or link already exists.
    $created=New-Item -Path $temp.FullName -Name ([IO.Path]::GetFileName($full)) -ItemType Directory -ErrorAction Stop
    if(!$created.PSIsContainer -or ($created.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       ![StringComparer]::OrdinalIgnoreCase.Equals($created.FullName,$full)){
        throw 'Typed diagnostic scratch is not a new regular local directory'
    }
    return $created.FullName
}

function Assert-TypedTranslationEnvironment([string]$ProxyOrigin) {
    # The ordinary worker supplies this exact, live non-forwarding proxy.
    # Keep its existing closed-network flags; reject injected arguments and overrides.
    $loopback=[regex]::Match($ProxyOrigin,'\Ahttp://127\.0\.0\.1:([1-9][0-9]{0,4})\z')
    if(!$loopback.Success -or [int]$loopback.Groups[1].Value -gt 65535){
        throw 'Typed diagnostic requires the exact IPv4 loopback fixture proxy'
    }
    $expected='--disable-background-networking --disable-component-update --proxy-server='+$ProxyOrigin+
        ' --proxy-bypass-list=127.0.0.1;localhost --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    if([Environment]::GetEnvironmentVariable('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','Process') -cne $expected){
        throw 'Unexpected WebView2 additional browser arguments'
    }
    foreach($v in 'WEBVIEW2_BROWSER_EXECUTABLE_FOLDER','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_RELEASE_CHANNEL_PREFERENCE',
        'WEBVIEW2_CHANNEL_SEARCH_KIND','WEBVIEW2_RELEASE_CHANNELS','WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER',
        'WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER'){
        if([Environment]::GetEnvironmentVariable($v,'Process')){throw 'Unexpected WebView2 resource override'}
    }
}

function Invoke-TypedTranslationProbe($Broker,[string]$Root,[string]$RuntimeImage,[string]$OrdinaryWeb,[string]$ProxyOrigin) {
    Invoke-TypedTranslationImage $Broker $Root $RuntimeImage $OrdinaryWeb 'typed-context-result.json' $ProxyOrigin
    $fixed=Read-TranslationBrokerRecord (Join-Path $Broker.stage 'fixed-context-permit.json')
    if($fixed){
        # A second fresh UDF in worker temp; never alter installed Evergreen.
        $scratch=Join-Path ([IO.Path]::GetTempPath()) ('noivard-translation-'+[guid]::NewGuid().ToString('N'))
        Invoke-TypedTranslationImage $Broker $scratch $fixed.image $OrdinaryWeb 'fixed-context-result.json' $ProxyOrigin $fixed
    }
}

function Invoke-TypedTranslationImage($Broker,[string]$Root,[string]$RuntimeImage,[string]$OrdinaryWeb,
    [ValidateSet('typed-context-result.json','fixed-context-result.json')][string]$EvidenceLeaf,[string]$ProxyOrigin,$Fixed) {
    $evidence=@{nonce=$Broker.nonce;status='typed-runtime-path'}
    $sidecar=$null;$origin=$null;$udf=$null
    try{
        $image=Get-Item -LiteralPath $RuntimeImage -Force
        $evidence.status='typed-runtime-signature'
        $sig=Get-AuthenticodeSignature -LiteralPath $image.FullName
        if($sig.Status -ne 'Valid' -or !$sig.SignerCertificate -or
           $sig.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)'){
            throw 'Typed probe runtime signature was not trusted'
        }
        $evidence.status='typed-runtime-version'
        $version=$image.VersionInfo.FileVersion
        if($version -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+\z'){throw 'Typed probe runtime version is invalid'}
        $evidence.status='typed-runtime-hash'
        $hash=(Get-FileHash -LiteralPath $image.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        if($Fixed){
            $evidence.status='fixed-permit-mismatch'
            $rootPath=[IO.Path]::GetDirectoryName($Broker.stage)
            $expectedImage=Join-Path $rootPath 'fixed-runtime/Microsoft.WebView2.FixedVersionRuntime.159.0.4402.78.x64/msedgewebview2.exe'
            if($Fixed.Count -ne 4 -or $Fixed.nonce -cne $Broker.nonce -or $Fixed.version -cne '159.0.4402.78' -or
               $Fixed.version -cne $version -or $Fixed.sha256 -cne $hash -or
               $image.FullName -ine $expectedImage.Replace('/','\') -or $image.FullName -ine $Fixed.image -or
               ($image.Attributes -band [IO.FileAttributes]::ReparsePoint)){
                throw 'Typed Fixed Version probe lacks its controller-attested runtime permit'
            }
        }else{
            $evidence.status='ordinary-image-mismatch'
            $ordinary=Get-TranslationPrivateRuntime $OrdinaryWeb
            if(!$ordinary -or $ordinary.ExecutablePath -ine $image.FullName){
                throw 'Typed probe cannot compare to the installed ordinary browser'
            }
        }
        # Do not intentionally launch a potentially overridden/unfenced image.
        $evidence.status='typed-environment-override'
        Assert-TypedTranslationEnvironment $ProxyOrigin
        $evidence.status='typed-registry-override'
        foreach($hive in 'HKCU:\','HKLM:\'){
            foreach($policyRoot in 'SOFTWARE\Policies','SOFTWARE\WOW6432Node\Policies'){
                foreach($key in 'BrowserExecutableFolder','UserDataFolder','ReleaseChannelPreference','ChannelSearchKind',
                    'ReleaseChannels','AdditionalBrowserArguments'){
                    if(Test-Path -LiteralPath ($hive+$policyRoot+'\Microsoft\Edge\WebView2\'+$key)){
                        throw 'Unexpected WebView2 environment policy'
                    }
                }
            }
        }
        $evidence.status='typed-staged-executable'
        $file=Get-Item -LiteralPath (Join-Path $Broker.stage 'NOIVARD.TypedContext.exe') -Force
        if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){
            throw 'Invalid staged typed probe'
        }
        $evidence.status='typed-scratch-directory'
        # Installed mode seeds the actual installed profile, not this scratch.
        # Start-Process opens redirected files before starting the sidecar.
        $scratch=New-TypedTranslationScratch $Root
        $evidence.status='typed-local-origin'
        $origin=[PageToolsOrigin]::new()
        $udf=Join-Path $scratch 'TypedContextWeb'
        $stdout=Join-Path $scratch 'typed-context.out'
        $stderr=Join-Path $scratch 'typed-context.err'
        $argsForProbe=@(($origin.Url+'/'),$image.FullName,$udf,$hash,$version) | ForEach-Object {[SmokeMediumBrowser]::Quote($_)}
        $evidence.status='typed-host-launch'
        $sidecar=Start-Process -FilePath $file.FullName -ArgumentList $argsForProbe -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        $evidence.status='typed-host-identity'
        [SmokeMediumBrowser]::AssertMedium($sidecar)
        $evidence.status='typed-host-supervision'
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
        $evidence.status='typed-record-invalid'
        $line=[IO.File]::ReadAllText($stdout).Trim()
        $record=[regex]::Match($line,'\ATYPED_CONTEXT ([0-9]+\.[0-9]+\.[0-9]+\.[0-9]+) ([0-9a-f]{64}) (m[01]s[01]e[01]k[01]u[012]) (m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu)) (m[01]s[01]e[01]k[01]u[012]|failed-(?:navigation|document|focus|input|selection|menu))\z')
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
            Write-TranslationBrokerRecord (Join-Path $Broker.result $EvidenceLeaf) $evidence
        }
    }
}
