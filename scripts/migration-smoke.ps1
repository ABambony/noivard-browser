[CmdletBinding(DefaultParameterSetName='Candidate')]
param(
    [Parameter(Mandatory,ParameterSetName='Candidate')][string]$OldInstaller,
    [Parameter(Mandatory,ParameterSetName='Published')][switch]$Published088To089
)
# Genuine in-place setup upgrade, not the in-browser auto-update handoff.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or !$env:RUNNER_TEMP) {
    throw 'Requires a disposable Windows Actions runner'
}
$oldVersion = if($Published088To089){'0.8.8'}else{'0.8.7'}
$targetVersion = if($Published088To089){'0.8.9'}else{$env:EXPECTED_VERSION}
if ($targetVersion -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+\z' -or
    [version]$targetVersion -le [version]$oldVersion) {
    throw 'Expected a candidate newer than the public migration baseline'
}
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
$exe = Join-Path $dir 'NOIVARD.exe'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
$profile = Join-Path $profileDir 'profile.txt'
if ((Test-Path $dir) -or (Test-Path $key) -or (Test-Path $profileDir) -or
    (Get-Process -Name NOIVARD -ErrorAction SilentlyContinue)) {
    throw 'Migration requires an unused Windows user and no NOIVARD processes'
}
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('noivard-migration-' + [guid]::NewGuid()))).FullName
function Assert-Installer([string]$path,[long]$size,[string]$digest) {
    if ((Get-Item -LiteralPath $path).Length -ne $size -or
        (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -cne $digest) {
        throw 'Installer bytes differ from the pinned release asset'
    }
}
function Read-PublishedInstaller([string]$version,[long]$id,[long]$size,[string]$digest,[string]$commit) {
    $repo='ABambony/noivard-browser'
    $tag='v'+$version
    $uri="https://github.com/$repo/releases/download/$tag/NOIVARD-Setup.exe"
    $release=Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/tags/$tag" -UserAgent 'NOIVARD-Published-Upgrade-Smoke' -TimeoutSec 30
    $assets=@($release.assets | Where-Object {$_.name -ceq 'NOIVARD-Setup.exe'})
    if($release.tag_name -cne $tag -or $release.target_commitish -cne $commit -or $release.draft -or
       $release.prerelease -or $assets.Count -ne 1 -or $assets[0].id -ne $id -or $assets[0].size -ne $size -or
       $assets[0].state -cne 'uploaded' -or $assets[0].digest -cne ('sha256:'+$digest) -or
       $assets[0].browser_download_url -cne $uri) {
        throw "Public release metadata differs from the pinned $tag asset"
    }
    $path=Join-Path $root "NOIVARD-$version-Setup.exe"
    Invoke-WebRequest -Uri $uri -OutFile $path -TimeoutSec 60
    Assert-Installer $path $size $digest
    return $path
}
if($Published088To089){
    if($env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or ![Environment]::UserInteractive){
        throw 'Published upgrade requires an unused interactive hosted Windows Actions desktop'
    }
    $old=Read-PublishedInstaller '0.8.8' 917633767 13174666 'e4013ba3cdce4157b450b6cd67dfda86889f5e041f77583e60a16d8e5806f8dc' '1a11061b01ac74d4e4049ec0bbe3bb06526b8632'
    $candidate=Read-PublishedInstaller '0.8.9' 917863316 12502738 '8ee4fc57733be1acb492bf795778800f0bccb684e0cf8939b0757da794ba8767' 'e1a207b9439c42e58acb1221230cb7d8be317ae7'
    Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs')
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PublishedUpgradeSearch {
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr owner,int id);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr edit);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr edit,uint msg,IntPtr w,string text);
    public static void Search(IntPtr owner) {
        var edit=GetDlgItem(owner,102);
        if(edit==IntPtr.Zero || !IsWindowVisible(edit))
            throw new Exception("Missing native Settings search");
        SendMessage(edit,0xc,IntPtr.Zero,"Кнопка вертикальных вкладок");
    }
}
'@
}else{
    $candidate = (Get-Item -LiteralPath 'dist/NOIVARD-Setup.exe').FullName
    $old = (Get-Item -LiteralPath $OldInstaller).FullName
    # Keep the original pinned public 0.8.7 baseline for candidate qualification.
    Assert-Installer $old 8946353 'ca52acf69007c87c18bbe9f33baa256c45d0e91f8af4219d6a453e83c25a02b2'
}

function Install-Version([string]$setup, [string]$expected) {
    $process = Start-Process -FilePath $setup -ArgumentList '/S' -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "Setup $expected returned $($process.ExitCode)" }
    if ((Get-ItemProperty $key).DisplayVersion -cne $expected -or
        (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $expected) {
        throw "Expected registry and binary version $expected"
    }
}

$site = (New-Item -ItemType Directory -Path (Join-Path $root 'site')).FullName
$serverScript = Join-Path $root 'serve.py'
$serverSource = @'
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    # Handshake on a real file, not Start-Process stdout redirection.
    ready = Path(__file__).with_name("port.txt")
    pending = ready.with_suffix(".pending")
    pending.write_text(str(server.server_port), encoding="ascii")
    pending.replace(ready)
    server.serve_forever()
'@
[IO.File]::WriteAllText($serverScript, $serverSource)
$portFile = Join-Path $root 'port.txt'
$python = (Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
$server = Start-Process -FilePath $python -ArgumentList ('"' + $serverScript + '"') -WorkingDirectory $site -PassThru

function Write-Beta([string]$phase) {
    [IO.File]::WriteAllText((Join-Path $site 'beta.html'),
        "<!doctype html><title>Migration loading</title><script>document.title='$phase-' + (6*7)</script>")
}

function Wait-BrowserTitle($page,[string]$title) {
    for ($i=0;$i -lt 120;$i++) {
        $page.Refresh()
        if ($page.HasExited) {throw 'Browser exited before the expected migration page'}
        if ($page.MainWindowTitle -ceq $title) {return}
        Start-Sleep -Milliseconds 250
    }
    throw 'Browser did not reach the expected migration page'
}
function Hide-RailButton($page,[string]$returnTitle) {
    $owner=$page.MainWindowHandle
    $keyboard=New-Object -ComObject WScript.Shell
    if(![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)){
        $null=$keyboard.AppActivate($page.Id)
    }
    for($i=0;$i -lt 50 -and ![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner);$i++){
        Start-Sleep -Milliseconds 50
    }
    [ServiceSmoke]::PressSettingsShortcut($owner)
    Wait-BrowserTitle $page 'Основные — NOIVARD'
    if(![ServiceSmoke]::SearchVisible($owner)){throw 'Settings search not visible during upgrade check'}
    [PublishedUpgradeSearch]::Search($owner)
    Start-Sleep -Milliseconds 450
    [ServiceSmoke]::SelectFirstSettingsResult($owner)
    for($i=0;$i -lt 80;$i++){
        if([IO.File]::ReadAllLines($profile) -ccontains "O`t51`t0"){break}
        Start-Sleep -Milliseconds 100
    }
    if([IO.File]::ReadAllLines($profile) -cnotcontains "O`t51`t0" -or
       ![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)){
        throw 'The new control did not persist its hidden state'
    }
    $keyboard.SendKeys('^w')
    Wait-BrowserTitle $page $returnTitle
}

function Open-And-Close([string]$expectedTitle,[switch]$HideButton) {
    # Start without any arguments, exercising real WebView2 session restore.
    $page = Start-Process $exe -PassThru
    try {
        $title="$expectedTitle — NOIVARD"
        Wait-BrowserTitle $page $title
        if ($HideButton) { Hide-RailButton $page $title }
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000) -or $page.ExitCode -ne 0) {
            throw 'Expected graceful exit after confirming the restored page'
        }
        Write-Host "Browser restored live page $expectedTitle and closed"
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
}

function Assert-Profile([string]$betaTitle,[ValidateSet(-1,0,1)][int]$railButton=-1) {
    $lines = [IO.File]::ReadAllLines($profile)
    $tabs = @($lines | Where-Object { $_ -cmatch '^T\t|^N$' })
    if ($tabs.Count -ne 3 -or $tabs[1] -cne 'N' -or ($tabs[0] -split '\t')[-1] -cne $alpha -or
        $tabs[2] -cne "T`t$betaTitle`t$beta") {
        throw 'Restored tab order, pinned blank or navigated page not persisted'
    }
    $required = @(
        'NOIVARD4', "S`t1", "A`t2", "F`t0`t1", "F`t1`t1", "Z`t0`t125", "Z`t2`t150",
        "O`t1`t1", "O`t5`t1", "O`t10`t1", "O`t27`t0", "O`t29`t0", "B`tMigration bookmark`t$alpha"
    )
    if($Published088To089){
        $required+=@("O`t6`t1","O`t7`t1","O`t8`t0","O`t31`t1","O`t39`t0","O`t40`t1","O`t41`t2","O`t42`t0")
        $rows51=@($lines | Where-Object {$_ -clike "O`t51`t*"})
        if(($railButton -lt 0 -and $rows51.Count -ne 0) -or
           ($railButton -ge 0 -and ($rows51.Count -ne 1 -or $rows51[0] -cne "O`t51`t$railButton"))){
            throw 'Show-vertical-tabs-button preference did not migrate or persist'
        }
        $folders=[IO.File]::ReadAllText((Join-Path $profileDir 'bookmark-folders-v1.json')) | ConvertFrom-Json
        if($folders.version -ne 1 -or $folders.entries.Count -ne 1 -or $folders.entries[0].name -cne 'Fixture Folder' -or
           $folders.entries[0].children.Count -ne 2 -or $folders.entries[0].children[0].label -cne 'Nested bookmark' -or
           $folders.entries[0].children[0].url -cne $beta -or $folders.entries[0].children[1].name -cne 'Nested folder' -or
           $folders.entries[0].children[1].children.Count -ne 1 -or
           $folders.entries[0].children[1].children[0].label -cne 'Deep bookmark' -or
           $folders.entries[0].children[1].children[0].url -cne $alpha){
            throw 'The saved bookmark folder or its nested bookmarks were not preserved'
        }
    }
    foreach ($row in $required) {
        if ($lines -cnotcontains $row) { throw "Profile lost expected row '$row'" }
    }
}

try {
    $port = ''
    for ($i = 0; $i -lt 60; $i++) {
        $server.Refresh()
        if ($server.HasExited) { throw 'Loopback fixture server failed' }
        try { $port = [IO.File]::ReadAllText($portFile).Trim() } catch [IO.IOException] { }
        if ($port -cmatch '^[1-9][0-9]{0,4}$') { break }
        Start-Sleep -Milliseconds 100
    }
    if ($port -cnotmatch '^[1-9][0-9]{0,4}$') { throw 'Loopback fixture server never became ready' }
    $alpha = "http://127.0.0.1:$port/alpha.html"
    $beta = "http://127.0.0.1:$port/beta.html"
    [IO.File]::WriteAllText((Join-Path $site 'alpha.html'), '<!doctype html><title>Migration Alpha</title>')
    Write-Beta 'Legacy'
    Install-Version $old $oldVersion
    New-Item -ItemType Directory -Path $profileDir | Out-Null
    # Seed once, then require the actual 0.8.7 executable to persist the
    # session, including a freshly navigated title. v0.8.7 preserves blank
    # pinned tabs alongside sites. Only this disposable profile opts out of the
    # multi-tab close confirmation so WM_CLOSE exercises a real graceful exit.
    # Disable auto-update in the fixture too.
    $seed = @(
        'NOIVARD4', "S`t1", "A`t2",
        "O`t1`t1", "O`t5`t1", "O`t10`t1", "O`t27`t0", "O`t29`t0",
        "B`tMigration bookmark`t$alpha",
        "T`tAlpha seed`t$alpha", 'N', "T`tBeta seed`t$beta",
        "F`t0`t1", "F`t1`t1", "Z`t0`t125", "Z`t2`t150"
    )
    if($Published088To089){
        # v0.8.8 already supports this version-1 sidecar. Do not preseed key 51:
        # it did not exist before v0.8.9. Key 31 controls the actual tab mode.
        $seed += @("O`t6`t1","O`t7`t1","O`t8`t0","O`t31`t1","O`t39`t0","O`t40`t1","O`t41`t2","O`t42`t0")
        $folders=@{version=1;entries=@(@{name='Fixture Folder';children=@(
            @{url=$beta;label='Nested bookmark'},
            @{name='Nested folder';children=@(@{url=$alpha;label='Deep bookmark'})}
        )})}
        [IO.File]::WriteAllText((Join-Path $profileDir 'bookmark-folders-v1.json'),($folders | ConvertTo-Json -Depth 8 -Compress))
    }
    [IO.File]::WriteAllText($profile, ($seed -join "`n") + "`n")
    Open-And-Close 'Legacy-42'
    Assert-Profile 'Legacy-42'
    $tracked=@('profile.txt')
    if($Published088To089){$tracked+=@('bookmark-folders-v1.json','session-live.v1')}
    $hashes=@{}
    foreach($name in $tracked){
        $hashes[$name]=(Get-FileHash -LiteralPath (Join-Path $profileDir $name) -Algorithm SHA256).Hash
    }

    Install-Version $candidate $targetVersion
    if (!$Published088To089 -and $env:EXPECTED_EXE_SHA256 -and
        ($env:EXPECTED_EXE_SHA256 -cnotmatch '\A[0-9a-f]{64}\z' -or
         (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_EXE_SHA256)) {
        throw 'The installed candidate does not match the packaged executable digest'
    }
    foreach($name in $tracked){
        if((Get-FileHash -LiteralPath (Join-Path $profileDir $name) -Algorithm SHA256).Hash -cne $hashes[$name]){
            throw 'Installing the upgrade rewrote old profile or session data'
        }
    }
    Write-Beta 'Candidate'
    Open-And-Close 'Candidate-42'
    if($Published088To089){
        Assert-Profile 'Candidate-42' 1
        Write-Beta 'Hide'
        Open-And-Close 'Hide-42' -HideButton
        Assert-Profile 'Hide-42' 0
        Write-Beta 'Restarted'
        Open-And-Close 'Restarted-42'
        Assert-Profile 'Restarted-42' 0
        Write-Host 'Published installer upgrade 0.8.8 -> 0.8.9 passed on Windows'
    }else{
        Assert-Profile 'Candidate-42'
        Write-Host "Manual installer migration $oldVersion -> $targetVersion passed"
    }
} finally {
    if (!$server.HasExited) { $server.Kill() }
}
