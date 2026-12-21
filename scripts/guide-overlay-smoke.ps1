# No public URL or game is supplied by default. On a disposable interactive
# Windows desktop, pass a public HTTPS guide *you* approve, without signing in.
# This starts the actual standalone viewer, not the parent menu action; see docs.
[CmdletBinding()] param(
    [string]$PreviewExe,
    [string]$GuideUrl,
    [switch]$FixtureOnly,
    [switch]$NativeRefusalsOnly,
    [string]$ExpectedExeSha256
)
$ErrorActionPreference='Stop'
Add-Type -Path (Join-Path $PSScriptRoot 'guide-overlay-fixture.cs')
if($FixtureOnly){
    $work=[GuideOverlayFixture+Rect]@{L=0;T=0;R=1280;B=760}
    $tiny=[GuideOverlayFixture+Rect]@{L=10;T=10;R=90;B=90}
    $fits=[GuideOverlayFixture+Rect]@{L=720;T=60;R=1200;B=450}
    if(![GuideOverlayFixture]::Compact($fits,$work) -or [GuideOverlayFixture]::Compact($work,$work) -or [GuideOverlayFixture]::Compact($tiny,$work)){
        throw 'Synthetic geometry assertion failed'
    }
    'PASS: C# observer compiled and synthetic compact/fullscreen/tiny geometry checks passed. No Windows process or network used.'
    return
}
if($env:OS -ne 'Windows_NT' -or !$PreviewExe -or ![Environment]::UserInteractive){
    throw 'Use -PreviewExe on a disposable interactive Windows desktop'
}
$exe=(Resolve-Path -LiteralPath $PreviewExe).Path
if($NativeRefusalsOnly){
    # Do not accept arbitrary page input for CI. RFC-reserved .example is a
    # public-shaped string for the guard, never an actual service to load.
    $installed=[IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser/NOIVARD.exe'))
    if($GuideUrl -or $env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
       (Get-Process NOIVARD -ErrorAction SilentlyContinue) -or
       ![StringComparer]::OrdinalIgnoreCase.Equals($exe,$installed) -or
       $ExpectedExeSha256 -cnotmatch '\A[0-9a-f]{64}\z' -or
       (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedExeSha256){
        throw 'Native refusal-only mode requires the exact installed payload on an idle GitHub-hosted Windows runner'
    }
    $GuideUrl='https://noivard-guard.example/guide'
}
$uri=$null
if(![uri]::TryCreate($GuideUrl,[UriKind]::Absolute,[ref]$uri) -or $uri.Scheme -cne 'https' -or $uri.UserInfo -or $uri.Query -or $uri.Fragment -or
    !$uri.IsDefaultPort -or $uri.HostNameType -ne [UriHostNameType]::Dns -or $uri.Host -notmatch '\.[A-Za-z]+$' -or
    $uri.Host -match '\.(?:test|invalid|local|internal|intranet|onion|lan|home|corp|arpa)$'){
    throw 'Use an explicitly approved public HTTPS page without user information, query or fragment'
}
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-guide-qa-'+[guid]::NewGuid().ToString('N'))
$local=Join-Path $root 'fake-local';$tmp=Join-Path $root 'isolated-temp'
$override=Join-Path $root 'forbidden-override'
$fake=Join-Path $local 'NOIVARD Studio/Preview'
$encoding=[Text.UTF8Encoding]::new($false)
$runs=New-Object 'System.Collections.Generic.List[System.Diagnostics.Process]'
$dummy=$null
$blockedListener=$null
function Await([scriptblock]$probe,[string]$desc,[int]$seconds=25) {
    $t=[Diagnostics.Stopwatch]::StartNew()
    do{
        $result=& $probe;if($result){return $result}
        Start-Sleep -Milliseconds 90
    }while($t.Elapsed.TotalSeconds -lt $seconds)
    throw "Timed out: $desc"
}
function Run-Guide([string]$address,[bool]$blockOverride=$false) {
    $pinfo=[Diagnostics.ProcessStartInfo]::new($exe,'--noivard-guide')
    $pinfo.UseShellExecute=$false;$pinfo.RedirectStandardInput=$true
    if($pinfo.PSObject.Properties['StandardInputEncoding']){$pinfo.StandardInputEncoding=$encoding}
    $pinfo.EnvironmentVariables['TEMP']=$tmp;$pinfo.EnvironmentVariables['TMP']=$tmp
    $pinfo.EnvironmentVariables['LOCALAPPDATA']=$local
    foreach($key in @($pinfo.EnvironmentVariables.Keys)){
        if($key -like 'WEBVIEW2_*'){$pinfo.EnvironmentVariables.Remove($key)}
    }
    if($blockOverride){
        $pinfo.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER']=$override
        if($blockedListener){
            $port=([Net.IPEndPoint]$blockedListener.LocalEndpoint).Port
            $pinfo.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']=
                '--disable-background-networking --disable-component-update --proxy-server=http://127.0.0.1:'+$port+
                ' --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
        }
    }
    $p=[Diagnostics.Process]::Start($pinfo);$runs.Add($p)
    $inputStream=$p.StandardInput.BaseStream
    $bytes=$encoding.GetBytes($address)
    $header=[BitConverter]::GetBytes([uint32]$bytes.Length)
    $inputStream.Write($header,0,4)
    $inputStream.Write($bytes,0,$bytes.Length);$inputStream.Flush()
    # Keep this anonymous pipe open. Closing it simulates the source browser
    # exiting and must close the guide even if its window is currently hidden.
    return $p
}
function Assert-Refusal([string]$address,[bool]$overrideCase=$false) {
    $p=Run-Guide $address $overrideCase
    if($overrideCase){
        $null=Await {
            $h=[GuideOverlayFixture]::Guide($p.Id)
            $h -ne [IntPtr]::Zero -and [GuideOverlayFixture]::Caption($h) -ceq 'Гайд недоступен' -and
                [GuideOverlayFixture]::ShowsReason($h,'Изоляцию профиля нельзя гарантировать')
        } 'specific protective WebView override warning without loading a page' 10
        $p.StandardInput.BaseStream.Close()
    }
    $null=Await {
        if(!$overrideCase -and [GuideOverlayFixture]::Guide($p.Id) -ne [IntPtr]::Zero){throw 'Forbidden input created a guide window'}
        $p.HasExited
    } 'standalone viewer refused forbidden startup' 10
    if(@(Get-ChildItem -Directory -LiteralPath $tmp -Filter 'NoivardGuide-*').Count){
        throw 'Refused input created a guide profile'
    }
}
try {
    if($NativeRefusalsOnly){
        # No proxy implementation, no forwarding, no system-wide network changes.
        $blockedListener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
        $blockedListener.Start()
    }
    foreach($folder in $tmp,$fake,$override){$null=[IO.Directory]::CreateDirectory($folder)}
    $profile=Join-Path $fake 'profile.txt';$library=Join-Path $fake 'library.json'
    $canary=Join-Path $override 'do-not-touch.txt'
    foreach($path in $profile,$library,$canary){[IO.File]::WriteAllText($path,'synthetic-candidate-probe',$encoding)}
    $saved=@{}
    foreach($path in $profile,$library,$canary){$saved[$path]=(Get-FileHash -LiteralPath $path).Hash}
    Assert-Refusal 'http://127.0.0.1/'
    Assert-Refusal 'file:///synthetic-guide.txt'
    Assert-Refusal $GuideUrl $true
    if($NativeRefusalsOnly){
        foreach($path in $saved.Keys){if((Get-FileHash -LiteralPath $path).Hash -cne $saved[$path]){throw 'Profile canary changed'}}
        if(@(Get-ChildItem -Force -LiteralPath $override).Count -ne 1 -or $blockedListener.Pending()){
            throw 'Guide started profile use or a navigation connection despite native refusal'
        }
        'PASS: exact installed Guide launcher rejects local paths and external WebView overrides, without profile use or navigation. Positive Guide/topmost/hotkey not run.'
        return
    }

    $p=Run-Guide $GuideUrl
    $h=Await {
        if($p.HasExited){throw 'Guide did not start. Check WebView2 and any machine-wide policies on this disposable user.'}
        $w=[GuideOverlayFixture]::Guide($p.Id)
        if($w -ne [IntPtr]::Zero -and [GuideOverlayFixture]::IsWindowVisible($w)){
            $caption=[GuideOverlayFixture]::Caption($w)
            if($caption -ceq 'Гайд недоступен'){throw 'Guide startup showed a refusal (check WebView2 and machine-wide policies)'}
            if($caption.Contains('F9 недоступно')){throw 'The hotkey is already owned on this disposable desktop; use a clean session'}
            if($caption.Contains('Ctrl+Shift+F9')){$w}
        }
    } 'standalone guide window'
    $null=[GuideOverlayFixture]::AssertGuide($h)
    [GuideOverlayFixture]::TestPlacement($h)
    $profiles=@(Get-ChildItem -Directory -LiteralPath $tmp -Filter 'NoivardGuide-*')
    if($profiles.Count -ne 1 -or !(Test-Path -LiteralPath (Join-Path $profiles[0].FullName 'PrivateWeb'))){
        throw 'Guide did not use a dedicated temporary WebView directory'
    }
    $dummyScript=Join-Path $root 'sterile-focus-fixture.ps1'
    [IO.File]::WriteAllText($dummyScript,@'
Add-Type -AssemblyName System.Windows.Forms
$form=[Windows.Forms.Form]::new()
$form.Text='NOIVARD QA focus fixture'
$form.Width=250;$form.Height=170
$form.ShowInTaskbar=$true
[Windows.Forms.Application]::Run($form)
'@,$encoding)
    $powershell=Join-Path $env:WINDIR 'System32/WindowsPowerShell/v1.0/powershell.exe'
    $dummy=Start-Process -FilePath $powershell -ArgumentList ('-NoProfile -STA -File "'+$dummyScript+'"') -PassThru
    $focus=Await {$dummy.Refresh();if($dummy.MainWindowHandle){$dummy.MainWindowHandle}} 'synthetic foreground form'
    $shell=New-Object -ComObject WScript.Shell
    $null=$shell.AppActivate($dummy.Id)
    $null=Await {[GuideOverlayFixture]::GetForegroundWindow() -eq $focus} 'fixture form is the foreground window'
    [GuideOverlayFixture]::Toggle($focus)
    $null=Await {![GuideOverlayFixture]::IsWindowVisible($h)} 'registered hotkey hides independent guide'
    if([GuideOverlayFixture]::GetForegroundWindow() -ne $focus){throw 'Hiding stole focus'}
    [GuideOverlayFixture]::Toggle($focus)
    $null=Await {[GuideOverlayFixture]::IsWindowVisible($h)} 'registered hotkey shows independent guide'
    if([GuideOverlayFixture]::GetForegroundWindow() -ne $focus){throw 'Showing stole focus'}
    $null=[GuideOverlayFixture]::AssertGuide($h)
    # Hide once more to check that lifetime cleanup does not depend on a
    # visible native viewer or on an operator closing a stranded window.
    [GuideOverlayFixture]::Toggle($focus)
    $null=Await {![GuideOverlayFixture]::IsWindowVisible($h)} 'hidden guide before parent exits'
    $p.StandardInput.BaseStream.Close()
    if(!$p.WaitForExit(12000)){throw 'Guide did not close when the source browser pipe reached EOF'}
    $null=Await {@(Get-ChildItem -Directory -LiteralPath $tmp -Filter 'NoivardGuide-*').Count -eq 0} 'temporary viewer cleanup'
    foreach($path in $saved.Keys){if((Get-FileHash -LiteralPath $path).Hash -cne $saved[$path]){throw 'Ordinary profile or blocked override file changed'}}
    if(@(Get-ChildItem -Force -LiteralPath $override).Count -ne 1){throw 'Files appeared in prohibited WebView override directory'}
    'PASS: standalone compact topmost window, OS placement, registered hide/show without activation, refusal before profile creation, and hidden-view cleanup on parent EOF. Parent menu and page content still need manual checks.'
} finally {
    if($dummy){if(!$dummy.HasExited){$null=$dummy.CloseMainWindow();if(!$dummy.WaitForExit(4000)){$dummy.Kill()}};$dummy.Dispose()}
    foreach($p in $runs){if(!$p.HasExited){$p.Kill();$null=$p.WaitForExit(8000)};$p.Dispose()}
    if($blockedListener){$blockedListener.Stop()}
    if(Test-Path -LiteralPath $root){
        try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop}
        catch{Write-Warning 'Could not remove the unique synthetic test fixture'}
    }
}
