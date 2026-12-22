# Positive provider interaction requires an independent OS egress fence.
# It is unique, program-scoped, tests-only, and removed by the parent fixture.
function Test-TranslationRuntimeCommand([string]$CommandLine,[string]$RuntimeDirectory) {
    $path=[regex]::Escape($RuntimeDirectory)
    $forms='"--user-data-dir='+$path+'"|--user-data-dir="'+$path+'"'
    if($RuntimeDirectory -notmatch '\s'){$forms+='|--user-data-dir='+$path}
    return $CommandLine -match ('(?:^|\s)(?:'+$forms+')(?=\s|$)') -and
        [regex]::Matches($CommandLine,'(?i)(?:^|\s)"?--user-data-dir=').Count -eq 1 -and
        $CommandLine -notmatch '(?:^|\s)"?--type='
}

function Get-TranslationPrivateRuntime([string]$PrivateWeb) {
    # The host supplies PrivateWeb, but WebView2 launches Chromium with its
    # exact EBWebView child as --user-data-dir. This match also serves cleanup
    # after the disposable user's profile directory may already be removed.
    $dataDirectory=Join-Path ([IO.Path]::GetFullPath($PrivateWeb)) 'EBWebView'
    $runtimes=@(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" |
        Where-Object {Test-TranslationRuntimeCommand $_.CommandLine $dataDirectory})
    if($runtimes.Count -eq 1){return $runtimes[0]}
    if($runtimes.Count -gt 1){throw 'Private WebView fixture has more than one candidate runtime'}
}
function Test-TranslationAnyFilter($Value) {
    $tokens=@($Value)
    return $tokens.Count -eq 1 -and [string]$tokens[0] -ieq 'Any'
}
function Test-TranslationEgressPolicy([string]$Name,[string]$Image) {
    $profiles=@(Get-NetFirewallProfile -PolicyStore ActiveStore)
    if($profiles.Count -ne 3 -or @($profiles|Where-Object {
        $_.Enabled -ne 'True' -or $_.AllowLocalFirewallRules -eq 'False' -or
        @($_.DisabledInterfaceAliases|Where-Object {$_ -and $_ -ne 'NotConfigured'}).Count
    }).Count){
        throw 'Cannot certify effective Windows Firewall settings for all disposable runner profiles'
    }
    $rules=@(Get-NetFirewallRule -PolicyStore ActiveStore -Name $Name -ErrorAction Stop)
    if($rules.Count -ne 1 -or $rules[0].Direction -ne 'Outbound' -or $rules[0].Action -ne 'Block' -or
        $rules[0].Enabled -ne 'True' -or $rules[0].Profile -ne 'Any'){
        throw 'Disposable program-scoped egress block is not active on all profiles'
    }
    $app=$rules[0]|Get-NetFirewallApplicationFilter
    if(![StringComparer]::OrdinalIgnoreCase.Equals([string]$app.Program,$Image)){
        throw 'Egress rule is not scoped to the proven WebView2 executable'
    }
    # NetSecurity's semantic Any covers both families; unlike a zero-length
    # prefix it is a supported firewall scope. Never infer it from an empty filter.
    $address=@($rules[0]|Get-NetFirewallAddressFilter)
    $ports=@($rules[0]|Get-NetFirewallPortFilter)
    $interfaces=@($rules[0]|Get-NetFirewallInterfaceFilter)
    $types=@($rules[0]|Get-NetFirewallInterfaceTypeFilter)
    if($address.Count -ne 1 -or !(Test-TranslationAnyFilter $address[0].LocalAddress) -or
       !(Test-TranslationAnyFilter $address[0].RemoteAddress)){
        throw 'Active WebView2 egress block did not cover all local and remote addresses'
    }
    if($ports.Count -ne 1 -or
       (!(Test-TranslationAnyFilter $ports[0].Protocol) -and [string]$ports[0].Protocol -cne '256') -or
       !(Test-TranslationAnyFilter $ports[0].LocalPort) -or !(Test-TranslationAnyFilter $ports[0].RemotePort)){
        throw 'Active WebView2 egress block did not cover all protocols and ports'
    }
    if($interfaces.Count -ne 1 -or $types.Count -ne 1 -or
       !(Test-TranslationAnyFilter $interfaces[0].InterfaceAlias) -or
       !(Test-TranslationAnyFilter $types[0].InterfaceType)){
        throw 'Active WebView2 egress block did not cover all network interfaces'
    }
}
function Install-TranslationEgressFence([string]$Name,[string]$Image) {
    if(!$IsWindows -or ![Environment]::UserInteractive -or $env:GITHUB_ACTIONS -cne 'true' -or
       $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or !$env:RUNNER_TEMP -or
       $Name -cnotmatch '\ANOIVARD-translation-qa-[a-f0-9]{32}\z'){
        throw 'The positive translation check requires an explicitly disposable GitHub-hosted Windows runner'
    }
    $roots=@([Environment]::GetEnvironmentVariable('ProgramFiles(x86)'),$env:ProgramFiles)|Where-Object {$_}
    $item=Get-Item -LiteralPath $Image -Force
    $allowed=$false
    foreach($root in $roots){
        $prefix=[regex]::Escape((Join-Path $root 'Microsoft/EdgeWebView/Application').Replace('/','\'))
        if($item.FullName -match ("\A$prefix\\[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+\\msedgewebview2\.exe\z")){$allowed=$true}
    }
    if(!$allowed -or $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       ($item.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Refusing to set a test rule on an unrecognized runtime executable'
    }
    $signature=Get-AuthenticodeSignature -LiteralPath $item.FullName
    if($signature.Status -ne 'Valid' -or !$signature.SignerCertificate -or
        $signature.SignerCertificate.Subject -notmatch '(?:^|,\s*)O=Microsoft Corporation(?:,|$)'){
        throw 'The selected WebView2 runtime signature could not be certified'
    }
    if(Get-NetFirewallRule -PolicyStore PersistentStore -Name $Name -ErrorAction SilentlyContinue){
        throw 'Refusing to overwrite an existing egress rule'
    }
    $null=New-NetFirewallRule -PolicyStore PersistentStore -Name $Name -DisplayName $Name -Direction Outbound -Action Block `
        -Description "Only synthetic NOIVARD translation QA: $Name" `
        -Program $item.FullName -Profile Any -Enabled True -RemoteAddress Any
    Test-TranslationEgressPolicy $Name $item.FullName
}

function Get-TranslationFixtureChildren([int]$ParentId,[datetime]$Started,[string]$Exe) {
    @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $ParentId AND Name = 'NOIVARD.exe'" |
      Where-Object {$_.ExecutablePath -eq $Exe -and $_.CreationDate.ToUniversalTime() -ge $Started})
}
function Stop-TranslationFixtureChildren([int]$ParentId,[datetime]$Started,[string]$Exe) {
    # Even if the known parent has crashed, find only its exact synthetic children.
    for($attempt=0;$attempt -lt 4;$attempt++){
        $children=@(Get-TranslationFixtureChildren $ParentId $Started $Exe)
        if(!$children){return}
        foreach($record in $children){
            $proc=Get-Process -Id $record.ProcessId -ErrorAction SilentlyContinue
            if(!$proc){continue}
            try{
                if($proc.HasExited){continue}
                $null=$proc.Handle
                if($proc.MainModule.FileName -ne $Exe -or
                    [Math]::Abs(($proc.StartTime.ToUniversalTime()-$record.CreationDate.ToUniversalTime()).TotalSeconds) -gt 1){
                    throw 'Could not certify identity of a process created during fixture handoff'
                }
                $proc.Kill($true)
                if(!$proc.WaitForExit(5000)){throw 'Synthetic provider process is still running'}
            }finally{$proc.Dispose()}
        }
    }
    if(@(Get-TranslationFixtureChildren $ParentId $Started $Exe).Count){throw 'Synthetic provider cleanup did not stabilize'}
}
