# Synthetic selected-text translation QA. The local proxy never forwards a
# provider request. Clipboard sequence numbers only: never read or set data.
[CmdletBinding()] param(
    [string]$PreviewExe,
    [switch]$FixtureOnly,
    [switch]$InstalledDisposableRunner,
    [string]$ExpectedExeSha256
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'page-tools-profile.ps1')
$installedFixture=$null
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs'),(Join-Path $PSScriptRoot 'browser-import-fixture.cs'),
    (Join-Path $PSScriptRoot 'omnibox-fixture.cs'),(Join-Path $PSScriptRoot 'page-tools-fixture.cs'),(Join-Path $PSScriptRoot 'page-tools-origin.cs')
$s=[PageToolsOrigin]::new();$trip=[ImportTripwire]::new()
$p=$null;$provider=$null;$saved=@{}
$t=[char]9;$n=[char]10;$utf8=[Text.UTF8Encoding]::new($false)
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-translation-'+[guid]::NewGuid().ToString('N'))
$profile=Join-Path $root 'NOIVARD Studio/Preview'
function Await([scriptblock]$probe,[string]$what,[int]$seconds=22) {
    $d=[Diagnostics.Stopwatch]::StartNew()
    do{
        if($p){$p.Refresh();if($p.HasExited){throw "Browser exited before $what"}}
        $r=& $probe;if($r){return $r};Start-Sleep -Milliseconds 80
    }while($d.Elapsed.TotalSeconds -lt $seconds)
    throw "Timed out: $what"
}
function Keys([string]$text) {
    if(![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)){throw 'Refusing keys outside verified fixture window'}
    $shell.SendKeys($text)
}
function New-Browser($options) {
    $pnew=if($options){Start-Process -FilePath $exe -ArgumentList $options -PassThru}else{Start-Process -FilePath $exe -PassThru}
    return $pnew
}
function Modal {
    Await {
        $h=[ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста')
        if($h -ne [IntPtr]::Zero){$h}
    } 'owned translation consent'
}
function Menu {
    Await {
        $h=[PageToolsFixture]::Owned($owner,'NOIVARDPopup')
        if($h -ne [IntPtr]::Zero){$h}
    } 'browser-owned context popup'
}
function Menu-Gone {
    $null=Await {[PageToolsFixture]::Owned($owner,'NOIVARDPopup') -eq [IntPtr]::Zero} 'owned context popup dismissed'
}
function Preview-Selection([string]$name) {
    # The disposable test page selects exactly one span on a physical click.
    [PageToolsFixture]::ClickPage($owner,.36,.16,$false)
    $null=Await {$p.MainWindowTitle -like 'Probe-Selected*'} 'synthetic selected span'
    [PageToolsFixture]::ClickPage($owner,.36,.16,$true)
    $null=Menu
    Keys '{HOME}{ENTER}'
    $dlg=Modal
    $text=Get-ConsentText $dlg
    if(!$text.Contains('Ordinary selected thyme') -or !$text.Contains($name) -or
       $text.Contains('Neighbor Cedar') -or $text.Contains('Editable Amber') -or
       $text.Contains('Hidden Rowan')){
        throw 'Consent preview did not contain only the approved synthetic selection/provider'
    }
    $null=Await {[ServiceSmoke]::GetForegroundWindow() -eq $dlg} 'foreground consent only'
    return $dlg
}
function Get-ConsentText([IntPtr]$h) {
    # Only interrogate the exact modal owned by the fixture browser. TaskDialog
    # content is sometimes an accessibility Text node rather than a STATIC.
    $text=[ImportUi]::MessageText($h)
    $elem=[System.Windows.Automation.AutomationElement]::FromHandle($h)
    if($elem){
        $nodes=$elem.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
        for($i=0;$i -lt [Math]::Min($nodes.Count,100);$i++){$text+=" "+$nodes.Item($i).Current.Name}
    }
    return $text
}
function Provider-Children {
    @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId=$($p.Id)" |
        Where-Object {$_.ExecutablePath -eq $exe})
}
function Close-Browser {
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Graceful browser close failed'}
    $p.Dispose()
}
try{
    if($FixtureOnly){
        $client=[Net.WebClient]::new();$client.Proxy=$null
        try{
            $fixture=$client.DownloadString("$($s.Url)/translate")
            foreach($term in 'Ordinary selected thyme','Neighbor Cedar','Editable Amber','Hidden Rowan'){
                if(!$fixture.Contains($term)){throw 'Missing a synthetic selection control'}
            }
            $conn=[Net.Sockets.TcpClient]::new()
            try{$conn.Connect('127.0.0.1',([uri]$trip.Url).Port);$null=Await {$trip.Attempts -eq 1} 'closed proxy detects local attempts'}
            finally{$conn.Dispose()}
        }finally{$client.Dispose()}
        'PASS: shared helpers compile, synthetic selection fixture and non-forwarding proxy work. No Windows UI.'
        return
    }
    if($env:OS -ne 'Windows_NT' -or !$PreviewExe){throw 'Supply -PreviewExe on an interactive disposable Windows desktop'}
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
    $exe=(Resolve-Path -LiteralPath $PreviewExe).Path
    if($InstalledDisposableRunner){
        $installedFixture=New-PageToolsInstalledFixture $exe $ExpectedExeSha256
        $profile=$installedFixture.Profile
    }
    $null=[IO.Directory]::CreateDirectory($profile)
    $file=Join-Path $profile 'profile.txt'
    $seed=@('NOIVARD4',("S$t"+'1'),("A$t"+'0'))
    foreach($key in 11,12,27,29,39,49,50){$seed+="O$t$key$t"+'0'}
    $seed+="T$($t)Local article$t$($s.Url)/translate"
    [IO.File]::WriteAllText($file,($seed -join $n)+$n,$utf8)
    foreach($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
    if(!$InstalledDisposableRunner){$env:LOCALAPPDATA=$root}
    $env:WEBVIEW2_USER_DATA_FOLDER=$null
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --proxy-server='+$trip.Url+
        ' --proxy-bypass-list=127.0.0.1;localhost --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    $p=New-Browser @()
    $owner=Await {if($p.MainWindowHandle){$p.MainWindowHandle}} 'ordinary browser frame'
    $shell=New-Object -ComObject WScript.Shell;$null=$shell.AppActivate($p.Id)
    $null=Await {$p.MainWindowTitle -like 'Probe-Translate*'} 'synthetic local article'
    $clip=[PageToolsFixture]::GetClipboardSequenceNumber()
    $base=$trip.Attempts
    $dlg=Preview-Selection 'Google Translate'
    $default=[ImportUi]::DefaultButton($dlg)
    if($default -notin 2,7){throw "Consent did not default to Cancel/No ($default)"}
    if($trip.Attempts -ne $base -or [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){
        throw 'Displaying a preview unexpectedly touched the proxy or Clipboard'
    }
    [ImportUi]::ClickButton($dlg,$default)
    $null=Await {[ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -eq [IntPtr]::Zero} 'consent cancelled'
    Start-Sleep -Milliseconds 400
    if(@(Provider-Children).Count -ne 0 -or $trip.Attempts -ne $base -or [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){
        throw 'Cancel opened a provider, hit the proxy or changed Clipboard sequence'
    }

    # Pick a service in normal Settings; no provider is opened by changing it.
    Keys '^,'
    $null=Await {$p.MainWindowTitle -like 'Основные*'} 'normal Settings'
    [ImportUi]::Search($owner,'Сервис перевода');Start-Sleep -Milliseconds 350
    [ServiceSmoke]::SelectFirstSettingsResult($owner)
    $null=Menu
    Keys '{HOME}{DOWN}{ENTER}';Menu-Gone
    $null=Await {(Get-Content -Raw -LiteralPath $file).Contains("O$($t)50$($t)1")} 'DeepL chosen in Settings'
    if($trip.Attempts -ne $base){throw 'Changing the provider touched the proxy'}
    Keys '^1';$null=Await {$p.MainWindowTitle -like 'Probe-Selected*'} 'same local article after Settings'
    $dlg=Preview-Selection 'DeepL'
    if([ImportUi]::DefaultButton($dlg) -ne 2){
        throw 'This runtime only offers the MessageBox fallback; do not exercise positive copy in the automated fixture'
    }
    $beforeOpen=$trip.Attempts
    [ImportUi]::ClickButton($dlg,101) # Open without copying; never paste or interact with provider.
    $child=Await {$cs=Provider-Children;if($cs.Count -eq 1){$cs[0]}} 'one isolated provider process'
    $provider=Get-Process -Id $child.ProcessId
    $landing='https://www.deepl.com/translator'
    if(!$child.CommandLine.Contains($landing) -or !$child.CommandLine.Contains('--private') -or
       $child.CommandLine.Contains('Ordinary selected thyme')){
        throw 'Unexpected provider process destination or non-private handoff'
    }
    $null=Await {
        $provider.Refresh()
        !$provider.HasExited -and $provider.MainWindowHandle -ne [IntPtr]::Zero -and
          [OmniboxFixture]::EditText($provider.MainWindowHandle,101) -ceq $landing
    } 'provider address is the exact empty landing URL'
    $null=Await {$trip.Attempts -gt $beforeOpen} 'only the dead local proxy received the explicit provider navigation'
    if([PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Open without copying changed Clipboard sequence'}
    if(!$provider.CloseMainWindow() -or !$provider.WaitForExit(12000)){throw 'Synthetic provider window did not close'}
    $provider.Dispose();$provider=$null

    # Native negative cases do not trigger arbitrary existing context commands.
    $null=$shell.AppActivate($p.Id)
    [PageToolsFixture]::ClickPage($owner,.4,.64,$false)
    $null=Await {$p.MainWindowTitle -like 'Probe-Editable*'} 'editable control selected'
    [PageToolsFixture]::ClickPage($owner,.4,.64,$true);$null=Menu;Keys '{ESC}';Menu-Gone
    if([ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero){throw 'Editable context automatically created a translation prompt'}
    Close-Browser;$p=$null
    $plain=[IO.File]::ReadAllText($file)
    if($plain.Contains('Ordinary selected thyme') -or $plain.Contains($landing)){throw 'Ordinary browser profile retained translation payload/destination'}
    $hash=(Get-FileHash -LiteralPath $file).Hash
    $p=New-Browser @('--private',"$($s.Url)/translate")
    $owner=Await {if($p.MainWindowHandle){$p.MainWindowHandle}} 'private browser frame'
    $null=$shell.AppActivate($p.Id)
    $null=Await {$p.MainWindowTitle -like '*Приватно*' -and $s.Loads('/translate') -eq 2} 'private local fixture document'
    $privateProxy=$trip.Attempts
    [PageToolsFixture]::ClickPage($owner,.36,.16,$false)
    [PageToolsFixture]::ClickPage($owner,.36,.16,$true);$null=Menu;Keys '{ESC}';Menu-Gone
    if([ImportUi]::Dialog($owner,$p.Id,'Перевод выделенного текста') -ne [IntPtr]::Zero -or
       @(Provider-Children).Count -ne 0 -or $trip.Attempts -ne $privateProxy -or
       [PageToolsFixture]::GetClipboardSequenceNumber() -ne $clip){throw 'Private selection caused a handoff'}
    Close-Browser;$p=$null
    if((Get-FileHash -LiteralPath $file).Hash -cne $hash){throw 'Private attempt changed the ordinary profile'}
    'PASS: selected text only, provider choice, default cancel, non-copy empty private handoff intercepted locally, no automatic action in editable/private context.'
}finally{
    foreach($active in $provider,$p){if($active){if(!$active.HasExited){$active.Kill();$null=$active.WaitForExit(8000)};$active.Dispose()}}
    foreach($key in $saved.Keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    $s.Dispose();$trip.Dispose()
    if($installedFixture){Remove-PageToolsInstalledFixture $installedFixture}
    if(Test-Path -LiteralPath $root){
        try{Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop}catch{Write-Warning 'Could not remove unique synthetic fixture'}
    }
}
