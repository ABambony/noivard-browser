# Controller-only, optional Fixed Version SDK comparison. This does not
# install/update any registered Runtime or grant release qualification.
function Install-FixedTranslationProbe($Stage,$Root,$Pins,$Rules,[string]$Nonce) {
    Assert-SmokeHostedController
    if($Nonce -cnotmatch '\A[0-9a-f]{32}\z' -or
       [IO.Path]::GetFileName($Root) -cne "NoivardTranslation-$Nonce" -or
       ![StringComparer]::OrdinalIgnoreCase.Equals([IO.Path]::GetDirectoryName($Stage),$Root)){
        throw 'Unexpected disposable fixed-runtime stage'
    }
    $version='159.0.4402.78'
    $expected=@{
        'msedgewebview2.exe'='480db2225ed98d5969e3a26f90dfb06c5954bfbda980fe789bbdb4b99b428ee5'
        'copilotapp.exe'='b35afe9ec678e83daf895196309af0b507c17e29914880d0fb2027af50a10b2e'
        'mscopilot.exe'='c22c4b86dbcb5722abad617cbc520b84c305e9907b24f1cac1d4dee2cf278e0f'
        'notification_helper.exe'='24a3a78ca821b7cd8472225cf6755e7162af5924883dda95b670af022139ead6'
        'platform_experiences_helper.exe'='c88a58641a11185e973cd989666f49df8931529c5c22ba36307fda30a303dabd'
        'Installer\copilot_setup.exe'='00ad637c767520cc95d86888b88aceeb1434f90981138a2416c79bf574566b82'
    }
    $uri='https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/bedba21e-005c-4139-81c2-3d01146d4940/Microsoft.WebView2.FixedVersionRuntime.159.0.4402.78.x64.cab'
    $cab=Join-Path $Root 'fixed-context.cab'
    $container=Join-Path $Root 'fixed-runtime'
    $runtime=Join-Path $container "Microsoft.WebView2.FixedVersionRuntime.$version.x64"
    # Root is already held and grants the worker only RX. Never extract into an
    # existing location or perform an elevated operation on a worker path.
    if((Test-Path -LiteralPath $cab) -or (Test-Path -LiteralPath $container)){throw 'Fixed runtime path already exists'}
    $script:fixedContextStage='download'
    $ProgressPreference='SilentlyContinue'
    Invoke-WebRequest -Uri $uri -OutFile $cab -TimeoutSec 120 -MaximumRedirection 0
    $script:fixedContextStage='cabinet'
    $cabFile=Get-Item -LiteralPath $cab -Force
    if($cabFile.PSIsContainer -or ($cabFile.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       $cabFile.Length -ne 437108272 -or
       (Get-FileHash -LiteralPath $cab -Algorithm SHA256).Hash.ToLowerInvariant() -cne
          'd54077f554cd2c9091184320396a4264dc21507c21c5985b487287ab9840682a'){throw 'Fixed runtime cabinet identity mismatch'}
    $script:fixedContextStage='extract'
    $null=New-Item -Path $container -ItemType Directory
    $Pins.Add([SmokeStandardUser]::PinEvidenceDirectory($container))
    & (Join-Path $env:WINDIR 'System32/expand.exe') $cab '-F:*' $container *> $null
    if($LASTEXITCODE -ne 0){throw 'Fixed runtime cabinet extraction failed'}
    $Pins.Add([SmokeStandardUser]::PinEvidenceDirectory($runtime))
    $staged=@(Get-ChildItem -LiteralPath $runtime -Force -Recurse)
    if(@(Get-ChildItem -LiteralPath $container -Force).Count -ne 1 -or $staged.Count -lt 251 -or $staged.Count -gt 512 -or
       @($staged | Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count){
        throw 'Unexpected or redirected fixed runtime tree'
    }
    foreach($dir in $staged | Where-Object PSIsContainer){
        $Pins.Add([SmokeStandardUser]::PinEvidenceDirectory($dir.FullName))
    }
    $script:fixedContextStage='images'
    $images=@($staged | Where-Object {!$_.PSIsContainer -and $_.Extension -ieq '.exe'})
    if($images.Count -ne $expected.Count){throw 'Unexpected fixed runtime executable count'}
    foreach($image in $images){
        $relative=[IO.Path]::GetRelativePath($runtime,$image.FullName)
        if(!$expected.ContainsKey($relative) -or [TranslationControllerFile]::Sha256($image.FullName) -cne $expected[$relative]){
            throw 'Fixed runtime image did not match its cabinet manifest'
        }
        $sig=Get-AuthenticodeSignature -LiteralPath $image.FullName
        if($sig.Status -ne 'Valid' -or !$sig.SignerCertificate -or
           $sig.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)'){
            throw 'Fixed runtime executable is not signed by Microsoft'
        }
    }
    $main=Join-Path $runtime 'msedgewebview2.exe'
    if((Get-Item -LiteralPath $main).VersionInfo.FileVersion -cne $version){throw 'Unexpected fixed runtime file version'}
    $script:fixedContextStage='sandbox-acl'
    # The v159 renderer runs in AppContainer. Allow traversal, not directory
    # listing or reads, on ancestors; grant documented inherited RX on runtime.
    $icacls=Join-Path $env:WINDIR 'System32/icacls.exe'
    foreach($path in $Root,$container){
        & $icacls $path /grant '*S-1-15-2-1:(X)' '*S-1-15-2-2:(X)' *> $null
        if($LASTEXITCODE -ne 0){throw 'Could not grant traversal to the fixed runtime'}
    }
    & $icacls $runtime /grant '*S-1-15-2-1:(OI)(CI)(RX)' '*S-1-15-2-2:(OI)(CI)(RX)' *> $null
    if($LASTEXITCODE -ne 0){throw 'Could not configure documented Fixed Version AppContainer rights'}
    $need=[Security.AccessControl.FileSystemRights]::ReadAndExecute
    foreach($path in @($runtime)+@($images.FullName)){
        $access=(Get-Acl -LiteralPath $path).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
        foreach($sid in 'S-1-15-2-1','S-1-15-2-2'){
            if(!@($access | Where-Object {$_.IdentityReference.Value -ceq $sid -and
                $_.AccessControlType -eq 'Allow' -and ($_.FileSystemRights -band $need) -eq $need -and
                !($_.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly)}).Count){
                throw 'Missing required effective AppContainer file ACE'
            }
        }
    }
    $script:fixedContextStage='firewall'
    foreach($image in $images){
        $name='NOIVARD-translation-fixed-'+[guid]::NewGuid().ToString('N')
        if(Get-NetFirewallRule -PolicyStore PersistentStore -Name $name -ErrorAction SilentlyContinue){
            throw 'Refusing to overwrite firewall policy'
        }
        $rule=[pscustomobject]@{Name=$name;Image=$image.FullName}
        # Track even a partial install so the controller owns cleanup.
        $Rules.Add($rule)
        $null=New-NetFirewallRule -PolicyStore PersistentStore -Name $name -DisplayName $name -Direction Outbound -Action Block `
            -Description "Only synthetic NOIVARD fixed runtime QA: $name" `
            -Program $image.FullName -Profile Any -Enabled True -RemoteAddress Any
        Test-TranslationEgressPolicy $name $image.FullName
    }
    foreach($rule in $Rules){Test-TranslationEgressPolicy $rule.Name $rule.Image}
    $script:fixedContextStage='permit'
    $permit=@{nonce=$Nonce;image=$main;version=$version;sha256=$expected['msedgewebview2.exe']}
    Write-TranslationBrokerRecord (Join-Path $Stage 'fixed-context-permit.json') $permit
    return $permit
}

function Remove-FixedTranslationProbeFences($Rules,[string]$Sid) {
    if(!$Rules.Count){return}
    $paths=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $names=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach($rule in $Rules){
        $null=$paths.Add($rule.Image)
        $null=$names.Add([IO.Path]::GetFileName($rule.Image))
    }
    $filter=(@($names | ForEach-Object {"Name='$_'"})) -join ' OR '
    foreach($process in @(Get-CimInstance Win32_Process -Filter $filter)){
        if($process.ExecutablePath){
            if($paths.Contains($process.ExecutablePath)){throw 'Fixed runtime still active; leaving its outbound fences in place'}
        }else{
            $owner=Invoke-CimMethod -InputObject $process -MethodName GetOwnerSid -ErrorAction Stop
            if($owner.ReturnValue -ne 0 -or !$owner.Sid -or $owner.Sid -ceq $Sid){
                throw 'Could not exclude surviving fixed fixture process; leaving its outbound fences in place'
            }
        }
    }
    foreach($rule in $Rules){
        $stored=Get-NetFirewallRule -PolicyStore PersistentStore -Name $rule.Name -ErrorAction SilentlyContinue
        if($stored){
            if($stored.Description -cne "Only synthetic NOIVARD fixed runtime QA: $($rule.Name)" -or
               ($stored | Get-NetFirewallApplicationFilter).Program -ine $rule.Image){
                throw 'Refusing to remove an unrelated firewall rule'
            }
            $stored | Remove-NetFirewallRule -ErrorAction Stop
        }
        if(Get-NetFirewallRule -PolicyStore ActiveStore -Name $rule.Name -ErrorAction SilentlyContinue){
            throw 'Could not remove the fixed-runtime test fence'
        }
    }
}
