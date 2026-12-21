# Shared profile guard for installed text-tool smoke. No profile is read or
# replaced on an owner desktop; Linux fixture-only does not call these functions.
function Assert-PageToolsDirectory([string]$Path) {
    $item=Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if($item -and (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint))){
        throw 'Refusing a redirected or non-directory fixture path'
    }
}

function New-PageToolsInstalledFixture([string]$Exe,[string]$ExpectedExeSha256) {
    if(!$IsWindows -or ![Environment]::UserInteractive -or
        $env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
        !$env:RUNNER_TEMP -or !$env:LOCALAPPDATA -or (Get-Process NOIVARD -ErrorAction SilentlyContinue)){
        throw 'Installed text-tool smoke requires an unused, interactive GitHub-hosted Windows runner'
    }
    $expected=[IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser/NOIVARD.exe'))
    $app=Get-Item -LiteralPath $Exe -Force
    if(![StringComparer]::OrdinalIgnoreCase.Equals($app.FullName,$expected) -or
        $app.PSIsContainer -or ($app.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'ValeBrowser/profile.txt'))){
        throw 'Installed smoke requires the exact ordinary install path and no legacy profile override'
    }
    foreach($path in @($env:LOCALAPPDATA,[IO.Path]::GetDirectoryName($app.DirectoryName),$app.DirectoryName)){
        Assert-PageToolsDirectory $path
    }
    if($ExpectedExeSha256 -cnotmatch '\A[0-9a-f]{64}\z' -or
        (Get-FileHash -LiteralPath $app.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedExeSha256){
        throw 'Installed NOIVARD executable does not match the immutable packaged payload'
    }

    $parent=Join-Path $env:LOCALAPPDATA 'NOIVARD Studio'
    $profile=Join-Path $parent 'Browser'
    Assert-PageToolsDirectory $parent
    Assert-PageToolsDirectory $profile
    $token=[Guid]::NewGuid().ToString('N')
    $fixture=[pscustomobject]@{
        Profile=$profile
        Backup=$null
        Marker=(Join-Path $profile ('.noivard-text-fixture-'+$token))
    }
    if(Test-Path -LiteralPath $profile){
        $backup=Join-Path $parent ('text-smoke-before-'+$token)
        [IO.Directory]::Move($profile,$backup)
        $fixture.Backup=$backup
    }
    $owned=$false
    try{
        $null=[IO.Directory]::CreateDirectory($parent)
        $null=New-Item -ItemType Directory -Path $profile -ErrorAction Stop
        $owned=$true
        [IO.File]::WriteAllText($fixture.Marker,'synthetic and disposable')
        return $fixture
    }catch{
        if($owned){Remove-Item -LiteralPath $profile -Recurse -Force -ErrorAction Stop}
        if($fixture.Backup -and !(Test-Path -LiteralPath $profile)){[IO.Directory]::Move($fixture.Backup,$profile)}
        throw
    }
}

function Remove-PageToolsInstalledFixture($Fixture) {
    if(Get-Process NOIVARD -ErrorAction SilentlyContinue){throw 'Test executable still running; original profile preserved separately'}
    Assert-PageToolsDirectory ([IO.Path]::GetDirectoryName($Fixture.Profile))
    Assert-PageToolsDirectory $Fixture.Profile
    $marker=Get-Item -LiteralPath $Fixture.Marker -Force -ErrorAction SilentlyContinue
    if(!$marker -or $marker.PSIsContainer -or ($marker.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        [IO.File]::ReadAllText($Fixture.Marker) -cne 'synthetic and disposable'){
        throw 'Refusing to delete a profile without its fixture-only marker'
    }
    Remove-Item -LiteralPath $Fixture.Profile -Recurse -Force -ErrorAction Stop
    if($Fixture.Backup){[IO.Directory]::Move($Fixture.Backup,$Fixture.Profile)}
}
