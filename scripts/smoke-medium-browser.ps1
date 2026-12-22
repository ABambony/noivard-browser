# Native fixtures that require local WebView2 switches must not run elevated.
function Import-SmokeMediumBrowser {
    if(!('SmokeMediumBrowser' -as [type])){
        Add-Type -Path (Join-Path $PSScriptRoot 'smoke-medium-browser.cs')
    }
}
function Start-VerifiedMediumBrowser {
    param([string]$Executable,[AllowEmptyCollection()][string[]]$Arguments=@(),
          [switch]$Installed,[string]$ExpectedExeSha256)
    if(!$IsWindows -or ![Environment]::UserInteractive){throw 'Native Medium browser fixture requires an interactive Windows desktop'}
    Import-SmokeMediumBrowser
    foreach($arg in $Arguments){
        if($arg -cin '--private','--new-window'){continue}
        $uri=$null
        if(![uri]::TryCreate($arg,[UriKind]::Absolute,[ref]$uri) -or $uri.UserInfo -or
            !(($uri.Scheme -ceq 'http' -and $uri.Host -cin '127.0.0.1','noivard-cosmetic.localhost') -or
              ($uri.Scheme -ceq 'https' -and $uri.Host -ceq 'noivard-translation-proxy.test' -and $uri.IsDefaultPort) -or
              ($uri.AbsoluteUri -ceq 'https://noivard-translation-fenced-proxy.test/'))){
            throw 'Medium fixture launch arguments must address the synthetic local fixtures only'
        }
    }
    $file=Get-Item -LiteralPath $Executable -Force
    if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Medium fixture executable must be a real file'
    }
    if($Installed){
        $expected=[IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser/NOIVARD.exe'))
        if($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or !$env:RUNNER_TEMP -or
           ![StringComparer]::OrdinalIgnoreCase.Equals($file.FullName,$expected) -or
           $ExpectedExeSha256 -cnotmatch '\A[0-9a-f]{64}\z' -or
           (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedExeSha256){
            throw 'Medium installed fixture requires the exact verified hosted-runner executable'
        }
        foreach($dir in @($file.Directory,$file.Directory.Parent)){
            if($dir.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Installed fixture path must not be redirected'}
        }
        return [SmokeMediumBrowser]::StartStandard($file.FullName,$Arguments)
    }
    [SmokeMediumBrowser]::AssertMedium([Diagnostics.Process]::GetCurrentProcess())
    $psi=[Diagnostics.ProcessStartInfo]::new($file.FullName)
    $psi.UseShellExecute=$false
    foreach($arg in $Arguments){$psi.ArgumentList.Add($arg)}
    $child=[Diagnostics.Process]::Start($psi)
    try {
        [SmokeMediumBrowser]::AssertMedium($child)
        return $child
    }catch{
        if(!$child.HasExited){$child.Kill();$null=$child.WaitForExit(5000)}
        $child.Dispose()
        throw
    }
}
