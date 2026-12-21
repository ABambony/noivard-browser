# Interactive disposable Windows desktop + WebView2; use the private Preview.
# No installation, cloud traffic, profile import, or changes to the host profile.
[CmdletBinding()] param([Parameter(Mandatory)][string]$PreviewExe)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Requires interactive Windows + WebView2' }
$exe = (Resolve-Path -LiteralPath $PreviewExe).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('noivard-opener-' + [guid]::NewGuid())
$profile = Join-Path $root 'NOIVARD Studio/Preview'
[void][IO.Directory]::CreateDirectory($profile)
$save=@{}
foreach ($k in 'LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS') {
    $save[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
}
$server=$null; $p=$null
try {
    if (-not ('ServiceSmoke' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs') }
    # Return fixed documents only, from an ephemeral IPv4 loopback listener.
    $server=Start-Job -ArgumentList $root -ScriptBlock {
        param($root)
        $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0); $listener.Start()
        try {
            [IO.File]::WriteAllText((Join-Path $root port),[string]$listener.LocalEndpoint.Port)
            while ($true) {
                $c=$listener.AcceptTcpClient()
                try {
                    $c.ReceiveTimeout=3500; $stream=$c.GetStream()
                    $r=[IO.StreamReader]::new($stream)
                    $request=$r.ReadLine()
                    while ($r.ReadLine()) {}
                    if ($request -match '^GET /origin HTTP/') {
                        $body='<!doctype html><style>html,body,a{height:100%;width:100%;margin:0;display:block}</style><a id="result" href="/child" target="_blank">Open child</a><script>const marker=crypto.randomUUID(); document.title="Origin-"+marker; result.onclick=()=>{document.title="Retained-"+marker};</script>'
                    } elseif ($request -match '^GET /child HTTP/') {
                        $body='<!doctype html><title>Opened-child</title>'
                    } else { $body='<!doctype html><title>Unrelated</title>' }
                    $bytes=[Text.Encoding]::UTF8.GetBytes($body)
                    $head=[Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: text/html; charset=utf-8`r`nCache-Control: no-store`r`nConnection: close`r`nContent-Length: $($bytes.Length)`r`n`r`n")
                    $stream.Write($head,0,$head.Length); $stream.Write($bytes,0,$bytes.Length)
                } catch [IO.IOException] {} finally { $c.Dispose() }
            }
        } finally { $listener.Stop() }
    }
    $portfile=Join-Path $root port
    $url=$null
    for ($i=0;$i -lt 100;$i++) {
        if (Test-Path -LiteralPath $portfile) {
            $port=0
            if ([int]::TryParse([IO.File]::ReadAllText($portfile),[ref]$port) -and $port -gt 0) {
                $url="http://127.0.0.1:$port"; break
            }
        }
        Start-Sleep -Milliseconds 100
    }
    if (!$url) { throw 'Loopback server did not start' }
    $env:LOCALAPPDATA=$root
    $env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root runtime
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"'
    # Source, unrelated neighbor. Opening a link creates a third tab, so the
    # former "neighbor on close" behavior definitively fails this test.
    [IO.File]::WriteAllText((Join-Path $profile profile.txt),"NOIVARD4`nS`t1`nO`t2`t0`nO`t27`t0`nO`t29`t0`nA`t0`nT`tSource`t$url/origin`nT`tOther`t$url/other`n")
    $p=Start-Process -FilePath $exe -PassThru
    function AwaitTitle([string]$pattern) {
        $end=[DateTime]::UtcNow.AddSeconds(30)
        while ([DateTime]::UtcNow -lt $end) {
            $p.Refresh()
            if ($p.HasExited) { throw 'Preview closed early' }
            if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -match $pattern) { return $p.MainWindowTitle }
            Start-Sleep -Milliseconds 80
        }
        throw "Expected title $pattern; got '$($p.MainWindowTitle)'"
    }
    $title=AwaitTitle '^Origin-([a-fA-F0-9-]{36}) '
    $marker=[regex]::Match($title,'^Origin-([a-fA-F0-9-]{36}) ').Groups[1].Value
    $owner=$p.MainWindowHandle
    $shell=New-Object -ComObject WScript.Shell
    if (!$shell.AppActivate($p.Id)) {throw 'Cannot activate the isolated Preview'}
    [ServiceSmoke]::ClickLivePage($owner)
    $null=AwaitTitle '^Opened-child '
    if (![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$owner)) {throw 'Refusing keys outside Preview'}
    $shell.SendKeys('^w')
    $null=AwaitTitle ('^Retained-'+[regex]::Escape($marker)+' ')
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0) {throw 'Graceful close failed'}
    'PASS: physical page link -> nonadjacent child -> Ctrl+W -> same live origin document.'
} finally {
    if ($p) { if (!$p.HasExited) { $p.Kill(); [void]$p.WaitForExit(10000) }; $p.Dispose() }
    if ($server) { Stop-Job $server; Remove-Job $server }
    foreach ($k in $save.Keys) { [Environment]::SetEnvironmentVariable($k,$save[$k],'Process') }
    if (Test-Path -LiteralPath $root) {Remove-Item -LiteralPath $root -Recurse -Force}
}
