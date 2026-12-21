# Called inside scripts/smoke.ps1 on its pre-checked disposable Windows CI user.
# Test-Page, $www, $profileFile and $baseUrl are defined there. No remote site.
function Test-NetworkShieldSnapshot {
    $original = [IO.File]::ReadAllText($profileFile)
    try {
        Set-Content "$www/adanalytics.js" -Encoding utf8 -Value 'window.adMarker=1'
        Set-Content "$www/article-main.js" -Encoding utf8 -Value 'window.articleMarker=1'
        foreach ($mode in 'on','except') {
            $html = '<!doctype html><title>Loading</title><script src="/article-main.js?MODE"></script><script src="/adanalytics.js?MODE"></script><script>document.title=(window.articleMarker?"Article":"Broken")+"-"+(window.adMarker?"Allowed":"Filtered")</script>'
            Set-Content "$www/shield-$mode.html" -Encoding utf8 -Value $html.Replace('MODE',$mode)
        }
        Test-Page 'Article-Filtered' "$baseUrl/shield-on.html" -fresh
        [IO.File]::WriteAllText($profileFile, $original + "X`t127.0.0.1`n")
        Test-Page 'Article-Allowed' "$baseUrl/shield-except.html" -fresh
    } finally {
        [IO.File]::WriteAllText($profileFile, $original)
    }
}

function Test-CosmeticShieldSnapshot {
    if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or !$env:RUNNER_TEMP) {throw 'Requires a disposable Windows runner'}
    $original = [IO.File]::ReadAllText($profileFile)
    $savedSidecars = Read-SmokeSessionSidecars $profileDir
    # Explicitly suppress the app's automatic update request in this local case.
    $fixture = [regex]::Replace($original,'(?m)^O	29	[01]
?$','')
    $fixture += "O`t29`t0`n"
    $savedArguments = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
    $savedFolder = $env:WEBVIEW2_USER_DATA_FOLDER
    try {
        # Reserved loopback subdomain, pinned to this IPv4 fixture by the
        # isolated browser. Bare localhost/IP remain excluded by the style rules.
        # Never edit system DNS/hosts, use a proxy, or visit any real site.
        $hostMap = 'noivard-cosmetic.localhost'
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--disable-background-networking --disable-component-update --no-proxy-server --host-resolver-rules="MAP noivard-cosmetic.localhost 127.0.0.1, MAP * ~NOTFOUND"'
        $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'cosmetic-webview-fixture'
        $origin = ([Uri]::new($baseUrl))
        if (!$origin.IsLoopback -or $origin.Scheme -cne 'http') {throw 'Refusing non-loopback CSS fixture'}
        $probeUrl = ('http://{0}:{1}' -f $hostMap,$origin.Port)
        $html = @'
<!doctype html><meta charset="utf-8">@@policy@@<title>CssProbe-Waiting</title>
<ins class="adsbygoogle" data-ad-slot="001" id="ad">Synthetic ad box</ins>
<ins class="adsbygoogle" data-ad-slot="002" id="protected"><input value="Field must stay visible"></ins>
<script>
const display = id => getComputedStyle(document.getElementById(id)).display;
function measure() {
  document.title = 'CssProbe-' + (display('ad') === 'none' ? 'Hidden' : 'Visible')
      + (display('protected') === 'none' ? '-FormBroken' : '-FormIntact');
}
addEventListener('load', () => {setTimeout(() => {measure(); setInterval(measure,120);}, 1500);});
</script>
'@
        Set-Content "$www/cosmetic-on.html" -Encoding utf8 -Value $html.Replace('@@policy@@','')
        Set-Content "$www/cosmetic-except.html" -Encoding utf8 -Value $html.Replace('@@policy@@','')
        Set-Content "$www/cosmetic-csp.html" -Encoding utf8 -Value $html.Replace('@@policy@@','<meta http-equiv="Content-Security-Policy" content="style-src ''none''">')
        [IO.File]::WriteAllText($profileFile, $fixture)
        Test-Page 'CssProbe-Hidden-FormIntact' "$probeUrl/cosmetic-on.html" -fresh -Medium
        Test-Page 'CssProbe-Visible-FormIntact' "$probeUrl/cosmetic-csp.html" -fresh -Medium
        [IO.File]::WriteAllText($profileFile, $fixture + "X`t$hostMap`n")
        Test-Page 'CssProbe-Visible-FormIntact' "$probeUrl/cosmetic-except.html" -fresh -Medium
    } finally {
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $savedArguments
        $env:WEBVIEW2_USER_DATA_FOLDER = $savedFolder
        [IO.File]::WriteAllText($profileFile, $original)
        Restore-SmokeSessionSidecars $profileDir $savedSidecars
    }
}
