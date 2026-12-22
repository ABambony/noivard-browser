# Only use a disposable Windows CI user. Never overwrite an existing installation.
param([string]$PythonPath)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or !$env:EXPECTED_VERSION) { throw 'Requires Windows CI' }
function Set-SmokeCheckpoint([string]$name) {
    if($env:NOIVARD_SMOKE_DIAGNOSTICS){$env:NOIVARD_SMOKE_PHASE=$name}
}
Set-SmokeCheckpoint 'install'
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
$exe = Join-Path $dir NOIVARD.exe
$setup = (Get-Item dist/NOIVARD-Setup.exe).FullName
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
$profileFile = Join-Path $profileDir profile.txt
if ((Test-Path $dir) -or (Test-Path $key) -or (Test-Path $profileDir)) { throw 'Not a clean user' }
. (Join-Path $PSScriptRoot 'service-smoke.ps1')
. (Join-Path $PSScriptRoot 'smoke-medium-browser.ps1')
function Install-Browser {
    if($env:EXPECTED_DIGEST -and ($env:EXPECTED_DIGEST -cnotmatch '\A[0-9a-f]{64}\z' -or
        (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_DIGEST)){
        throw 'Installed smoke requires the exact qualified installer before every install'
    }
    $task = Start-Process $setup -ArgumentList '/S' -PassThru -Wait
    if ($task.ExitCode -ne 0) { throw "Installer failed $($task.ExitCode)" }
    if ((Get-ItemProperty $key).DisplayVersion -ne $env:EXPECTED_VERSION) { throw 'Missing registration' }
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne $env:EXPECTED_VERSION) { throw 'Wrong PE version' }
    if($env:EXPECTED_DIGEST -and ($env:EXPECTED_EXE_SHA256 -cnotmatch '\A[0-9a-f]{64}\z' -or
        (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:EXPECTED_EXE_SHA256)){
        throw 'Installed smoke requires the exact qualified executable before launching it'
    }
    if (!(Test-Path "$dir/WebView2Loader.dll")) { throw 'Missing loader' }
    if (!(Test-Path "$dir/ThirdParty.txt") -or !(Test-Path "$dir/AdAway.txt")) { throw 'Missing license notices' }
    if (!(Test-Path "$dir/Uninstall.exe")) { throw 'No uninstaller' }
}
Install-Browser
Set-SmokeCheckpoint 'startup-and-reinstall'
$p = Start-Process $exe -PassThru
try {
    for ($i = 0; $i -lt 80; $i++) {
        Start-Sleep -Milliseconds 150
        $p.Refresh()
        if ($p.HasExited) { throw "Early exit $($p.ExitCode)" }
        if ($p.MainWindowTitle -like '* — NOIVARD' -and $p.Responding) { break }
    }
    if ($p.MainWindowTitle -notlike '* — NOIVARD' -or !$p.Responding) { throw 'Window unavailable' }
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(8000) -or $p.ExitCode -ne 0) { throw 'Close failed' }
    if (!(Test-Path $profileFile)) { throw 'Profile missing' }
} finally {
    if (!$p.HasExited) { $p.Kill() }
}
$before = (Get-FileHash $profileFile).Hash
Install-Browser
if ((Get-FileHash $profileFile).Hash -ne $before) { throw 'Reinstall changed profile' }
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $root | Out-Null
# Serve only the generated document, never the project directory.
$www = New-Item -ItemType Directory -Path "$root/www"
Copy-Item ./assets/mark.png "$www/icon.png"
Set-Content -Path "$www/index.html" -Encoding utf8 -Value '<!doctype html><title>Initial</title><link rel="icon" href="/icon.png"><script>document.title="Ready-"+(20+22)</script>'
if($PythonPath){
    $server = Start-Process -FilePath $PythonPath -ArgumentList ('-I -B "' + (Resolve-Path ./scripts/slow_download.py).Path + '"') -WorkingDirectory $www.FullName -WindowStyle Hidden -PassThru
}else{
    $server = Start-Process python -ArgumentList ('"' + (Resolve-Path ./scripts/slow_download.py).Path + '"') -WorkingDirectory $www.FullName -PassThru
}
try {
    Start-Sleep -Seconds 2
    if ($server.HasExited) { throw 'Local test server failed' }
    function Test-Page([string]$expected, [string]$url='http://127.0.0.1:17836/', [switch]$fresh, [switch]$Medium) {
        $launchArgs = if ($fresh) { @('--new-window',$url) } else { @($url) }
        $page = if($Medium){
            Start-VerifiedMediumBrowser -Executable $exe -Arguments $launchArgs -Installed -ExpectedExeSha256 $env:EXPECTED_EXE_SHA256
        }else{Start-Process $exe -ArgumentList $launchArgs -PassThru}
        try {
            for ($i=0; $i -lt 100; $i++) {
                Start-Sleep -Milliseconds 400
                $page.Refresh()
                if ($page.HasExited) { throw 'Browser exited early' }
                if ($page.MainWindowTitle -like "$expected*") { break }
            }
            Write-Host "Page title $($page.MainWindowTitle)"
            Start-Sleep -Milliseconds 600
            $page.Refresh()
            if ($page.MainWindowTitle -notlike "$expected*") { throw 'JavaScript navigation failed' }
            if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) { throw 'Close failed' }
        } finally {
            if (!$page.HasExited) { $page.Kill() }
        }
    }
    # The initial close can now persist the blank startup tab. This independent
    # page check must create a fresh window, not restore and append to that tab.
    Set-SmokeCheckpoint 'javascript-and-warm-session'
    Test-Page 'Ready-42' -fresh
    # The first URL is saved by default. Verify an ordinary restart before
    # isolating later scenarios, which each expect exactly one fresh page.
    $sessionText=[IO.File]::ReadAllText($profileFile)
    $sessionSidecars=Read-SmokeSessionSidecars $profileDir
    if($env:EXPECTED_SOURCE -and $null -eq $sessionSidecars['session-live.v1']){
        throw 'Missing Ready-42 native session checkpoint'
    }
    if(!$sessionText.Contains("O`t1`t1`n") -or !$sessionText.Contains("O`t3`t1`n") -or !$sessionText.Contains("T`tReady-42`t")){throw 'Missing session or defaults'}
    $resumed=Start-Process $exe -PassThru
    try {
        for($i=0;$i -lt 100;$i++){
            Start-Sleep -Milliseconds 150
            $resumed.Refresh()
            if($resumed.MainWindowTitle -like 'Ready-42*'){break}
        }
        if($resumed.MainWindowTitle -notlike 'Ready-42*'){throw 'Session did not restore on startup'}
        if(!$resumed.CloseMainWindow() -or !$resumed.WaitForExit(8000)){throw 'Exit after session restore failed'}
    }finally{if(!$resumed.HasExited){$resumed.Kill()}}
    # Independent scenarios use --new-window. A legacy startup preference is
    # not a session reset, and must never be used to disable restoration.
    # A local download must use the configured directory, keep existing files and
    # record the final, collision-free name reported by WebView2.
    Set-SmokeCheckpoint 'download-and-collision'
    $target = New-Item -ItemType Directory -Path "$root/Тест загрузки"
    $prefs = [IO.File]::ReadAllText($profileFile)
    if (!$prefs.Contains("O`t26`t1`n") -or !$prefs.Contains("D`t`n")) {throw 'Missing download preferences'}
    $prefs = $prefs.Replace("O`t26`t1`n","O`t26`t0`n").Replace("D`t`n","D`t$($target.FullName)`n")
    [IO.File]::WriteAllText($profileFile,$prefs)
    [IO.File]::WriteAllText("$target/test.txt","original")
    [IO.File]::WriteAllText("$www/file.txt","NOIVARD-test")
    Set-Content -Path "$www/save.html" -Encoding utf8 -Value '<!doctype html><title>SaveTest</title><a id="save" href="file.txt" download="test.txt">file</a><script>document.getElementById("save").click()</script>'
    $page = Start-Process $exe -ArgumentList '--new-window','http://127.0.0.1:17836/save.html' -PassThru
    try {
        for ($i=0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 400
            $page.Refresh()
            if ($page.HasExited) {throw 'Download process exited'}
            $record = Get-ChildItem "$profileDir/downloads/*.json" -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($record) {break}
        }
        Write-Host "Saved files $((Get-ChildItem $target).Name)"
        if (!$record) {throw 'Download did not finish'}
        $data = Get-Content -Raw -LiteralPath $record.FullName | ConvertFrom-Json
        if ((Split-Path $data.path) -ne $target.FullName -or $data.size -ne 12 -or [IO.File]::ReadAllText($data.path) -ne "NOIVARD-test") {throw 'Incorrect saved file'}
        if ([IO.File]::ReadAllText("$target/test.txt") -ne "original") {throw 'Overwrote existing file'}
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) { throw 'Close after download failed' }
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    # Exercise the installed UI through normal mouse messages, with no test hooks in the app.
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public class BrowserWindow {
    public static bool StudioLayout, ServiceDeckLayout, WorkspaceLayout, BookmarkBarVisible;
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect r);
    struct Rect { public int x,y,w,h; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string name);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    public static IntPtr SaveDialog(int process) {
        IntPtr dlg=FindWindow("#32770","NOIVARD — Сохранить файл");
        int pid;
        GetWindowThreadProcessId(dlg,out pid);
        return pid==process?dlg:IntPtr.Zero;
    }
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    public static bool ConfirmSave(int process) {
        // The shell may publish the dialog handle before its controls are ready.
        var dlg=SaveDialog(process);
        if(dlg==IntPtr.Zero || !IsWindowVisible(dlg) || !IsWindowEnabled(dlg)) return false;
        var button=GetDlgItem(dlg,1);
        if(button==IntPtr.Zero || !IsWindowVisible(button) || !IsWindowEnabled(button)) return false;
        if(!PostMessage(button,0xf5,IntPtr.Zero,IntPtr.Zero)) throw new Exception("Save click failed");
        return true;
    }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern int MapWindowPoints(IntPtr from,IntPtr to,ref Rect rect,uint count);
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")] public static extern IntPtr GetClipboardOwner();
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint command);
    public static IntPtr BrowserPopup(IntPtr owner) {
        var popup=FindWindow("NOIVARDPopup","NOIVARD — Меню");
        return popup!=IntPtr.Zero && IsWindowVisible(popup) && GetWindow(popup,4)==owner ? popup : IntPtr.Zero;
    }
    public static void PopupKey(IntPtr owner, int key) {
        if(BrowserPopup(owner)==IntPtr.Zero || !PostMessage(owner,0x100,(IntPtr)key,IntPtr.Zero))
            throw new Exception("Owned popup keyboard route unavailable");
    }
    public static int[] ServiceDeckPoint(string button,int width,int height,int top,int fieldLeft,int fieldRight,int fieldMid) {
        switch(button) {
            case "sets":
                // Services rail is 9 entries; Tab sets is index 6, after the gap.
                int step=Math.Clamp((height-top-94-8-12)/9,22,38);
                return new int[]{80,top+94+6*step+8+(step-2)/2};
            case "add-article": case "save-set":
                // Panels paint the primary action beside the native search EDIT.
                return new int[]{fieldRight+99,fieldMid};
            case "restore":
                // Open the body (not the delete icon) of the first saved set row.
                return new int[]{fieldLeft+46,fieldMid+99};
            case "pause": case "resume": case "cancel":
                int side=width<720?145:width<830?166:212;
                int deck=Math.Min(1136,width-side);
                int library=Math.Min(1080,deck-2*Math.Clamp(deck/18,14,48));
                int right=side+(deck-library)/2+library-36;
                bool table=library>=700;
                int offset=button=="cancel"?18:table?96:52;
                return new int[]{right-offset,fieldMid+(library>=690?100:148)};
            case "swap": return new int[]{width*62/100,top+17};
            default: throw new ArgumentException(button);
        }
    }
    static int[] WorkspacePoint(string button,int width,int height,int top,int nav,int fieldLeft,int fieldRight,int fieldMid,int editLeft) {
        const int rail=52;
        bool compact=nav==49;
        switch(button) {
            case "reading": case "sets":
                // Four earlier utility buttons, with two visual group gaps.
                int y=top-(BookmarkBarVisible?30:0);
                bool shortRail=height-y<440;
                return new int[]{26,y+(shortRail?52:60)+4*36+2*(shortRail?8:13)+17+(button=="sets"?36:0)};
            case "shield": return new int[]{editLeft-(compact?20:22),nav};
            case "split": return new int[]{width-(compact?94:99),nav};
            case "resize": return new int[]{rail+(width-rail)/2,top+64};
            case "swap": return new int[]{rail+(width-rail)*62/100,top+17};
            case "pause": case "resume": case "cancel":
                int deck=width-rail;
                int frame=deck<735?deck-24:Math.Min(deck-36,Math.Clamp(deck*81/100,645,1176));
                int service=frame-2*(frame<580?17:27)-8;
                int library=Math.Min(1080,service-2*Math.Clamp(service/18,14,48));
                int right=rail+(deck-frame)/2+(frame<580?17:27)+(service-library)/2+library-36;
                bool shortLibrary=(height-top-86-12)<365;
                int offset=button=="cancel"?18:library>=700?96:52;
                int row=shortLibrary?94:100;
                if(library<690)row+=shortLibrary?43:48;
                return new int[]{right-offset,fieldMid+row};
            default: return ServiceDeckPoint(button,width,height,top,fieldLeft,fieldRight,fieldMid);
        }
    }
    public static void Click(IntPtr h, string button) {
        var previous=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {ClickClient(h,button);}
        finally {if(previous!=IntPtr.Zero)SetThreadDpiAwarenessContext(previous);}
    }
    static void ClickClient(IntPtr h, string button) {
        Rect r;
        if (!GetClientRect(h, out r)) throw new Exception("Missing window");
        double scale=GetDpiForWindow(h)/96.0;
        int width=(int)(r.w/scale);
        int side=StudioLayout?(width<720?145:width<830?166:198):(width<830?184:216);
        int panel=Math.Min(820,width-side-58);
        int right=side+(width-side-panel)/2+panel;
        int height=(int)(r.h/scale);
        // Use the actual address EDIT for toolbar actions; default Sage has a
        // taller header than the older candidate used by the release verifier.
        Rect edit; if(!GetWindowRect(GetDlgItem(h,101),out edit))throw new Exception("Missing address field");
        MapWindowPoints(IntPtr.Zero,h,ref edit,2);
        int addressCenter=(int)Math.Round((edit.y+edit.h)/(2*scale));
        int nav=ServiceDeckLayout?addressCenter:(int)Math.Round(edit.y/scale)+9;
        int inset=nav>=71?8:0;
        int chromeTop=WorkspaceLayout
            ? (addressCenter==49?70:89)+(BookmarkBarVisible?30:0)
            : addressCenter+(addressCenter>=75?26:20)+(BookmarkBarVisible?30:0);
        bool newPoint=WorkspaceLayout && (button=="shield" || button=="reading" || button=="split" || button=="resize");
        bool libraryPoint=button=="sets" || button=="add-article" || button=="save-set" ||
            button=="restore" || button=="pause" || button=="resume" || button=="cancel" || button=="swap";
        if((ServiceDeckLayout && libraryPoint) || newPoint){
            Rect field=new Rect();
            if(!newPoint && button!="sets" && button!="swap"){
                var hwnd=GetDlgItem(h,102);
                if(hwnd==IntPtr.Zero || !IsWindowVisible(hwnd) || !GetWindowRect(hwnd,out field) || field.w<=field.x || field.h<=field.y)
                    throw new Exception("Missing native service edit for fixture click");
                MapWindowPoints(IntPtr.Zero,h,ref field,2);
            }
            int fieldLeft=(int)Math.Round(field.x/scale),fieldRight=(int)Math.Round(field.w/scale),
                fieldMid=(int)Math.Round((field.y+field.h)/(2*scale));
            var pt=WorkspaceLayout
                ? WorkspacePoint(button,width,height,chromeTop,addressCenter,fieldLeft,fieldRight,fieldMid,(int)Math.Round(edit.x/scale))
                : ServiceDeckPoint(button,width,height,chromeTop,fieldLeft,fieldRight,fieldMid);
            if(pt[0]<0 || pt[0]>=width || pt[1]<0 || pt[1]>=height)
                throw new Exception("Service fixture resolved outside the client");
            var hit=(IntPtr)(((int)Math.Round(pt[1]*scale)<<16)|(int)Math.Round(pt[0]*scale));
            if(!PostMessage(h,0x201,(IntPtr)1,hit))throw new Exception("Could not dispatch fixture press");
            if(button=="resize"){
                int to=52+(width-52)*625/1000;
                hit=(IntPtr)(((int)Math.Round(pt[1]*scale)<<16)|(int)Math.Round(to*scale));
                if(!PostMessage(h,0x200,(IntPtr)1,hit))throw new Exception("Could not dispatch fixture drag");
            }
            if(!PostMessage(h,0x202,IntPtr.Zero,hit))throw new Exception("Could not dispatch fixture release");
            return;
        }
        int step=StudioLayout?Math.Clamp((height-92-inset-93)/15,14,41):Math.Clamp((height-92-inset-99)/14,21,41);
        int x,y;
        switch(button) {
            // Normal horizontal strip, no pinned tabs; pick stable hit centers in DIPs.
            case "session-add-third": x=48+2*Math.Min(245,(width-286)/2)+18; y=22; break;
            case "session-second-of-three": x=48+Math.Min(245,(width-286)/3)*3/2; y=22; break;
            case "session-third-of-three": x=48+Math.Min(245,(width-286)/3)*5/2; y=22; break;
            case "session-first": x=99; y=22; break;
            case "legacy-copy": x=right-panel/6; y=262; break;
            case "restore": x=right-180; y=282; break;
            case "vertical": x=22; y=18; break;
            case "split": x=width-171; y=nav; break;
            case "resize": x=width/2; y=225; break;
            case "swap": x=width*62/100; y=110; break;
            case "list": x=width-63; y=nav; break;
            case "pause": case "resume": x=right-100; y=243; break;
            case "cancel": x=right-25; y=243; break;
            case "shield": x=width-219; y=nav; break;
            case "reading": x=width-135; y=nav; break;
            case "sets": x=80; y=(StudioLayout?173:179)+12*step+step/2; break;
            case "add-article": case "save-set": x=right-80; y=187; break;
            default: throw new ArgumentException(button);
        }
        if (button=="legacy-copy" || button=="restore" || button=="resize" || button=="swap" ||
            button=="pause" || button=="resume" || button=="cancel" || button=="sets" ||
            button=="add-article" || button=="save-set") y+=inset;
        IntPtr point=(IntPtr)(((int)(y*scale)<<16)|(int)(x*scale));
        PostMessage(h,0x201,(IntPtr)1,point);
        if(button=="resize"){
            point=(IntPtr)(((int)(y*scale)<<16)|(int)(width*0.625*scale));
            PostMessage(h,0x200,(IntPtr)1,point);
        }
        PostMessage(h,0x202,IntPtr.Zero,point);
    }
}
'@
    function Wait-Title($page, $pattern, [string]$notTitle = '') {
        for ($i=0; $i -lt 140; $i++) {
            Start-Sleep -Milliseconds 150
            $page.Refresh()
            if ($page.HasExited) {throw 'Browser exited unexpectedly'}
            if ($page.MainWindowTitle -like $pattern -and $page.MainWindowTitle -cne $notTitle) {
                Write-Host "Window title $($page.MainWindowTitle)"
                return
            }
        }
        throw "Expected $pattern, got $($page.MainWindowTitle)"
    }
    # A build handed down by release.yml must implement the new model. The
    # separate published-release verifier can still exercise pre-service builds.
    $studioCandidate=Test-Path -LiteralPath (Join-Path $dir 'filters/easylist.txt')
    if($env:EXPECTED_SOURCE -and !$studioCandidate){ throw 'New candidate is missing its bundled network filter data' }
    [BrowserWindow]::StudioLayout=$studioCandidate
    $serviceProfile=[IO.File]::ReadAllText($profileFile)
    $servicePages=$serviceProfile.Contains("O`t49`t0`n")
    [BrowserWindow]::ServiceDeckLayout=$studioCandidate -and $servicePages -and ([version]$env:EXPECTED_VERSION -ge [version]'0.8.9')
    $workspaceCandidate=[version](Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ge [version]'0.8.10'
    [BrowserWindow]::WorkspaceLayout=$workspaceCandidate
    [BrowserWindow]::BookmarkBarVisible=$serviceProfile.Contains("O`t10`t1`n")
    if ($env:EXPECTED_SOURCE -and !$servicePages) {throw 'Built candidate has no default-off service overlay setting'}
    if ($servicePages) {
        Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs')
        Set-SmokeCheckpoint 'service-and-downloads'
        Invoke-ServiceSmoke $exe $profileFile $www.FullName 'http://127.0.0.1:17836/service-probe.html'
    }
    # Resume the real session saved above. The window opens the second local URL,
    # then creates a third, blank tab through the UI. It must not drop that blank
    # tab just because a different tab was selected when the window closed.
    Set-SmokeCheckpoint 'cold-session'
    $sessionControls = [IO.File]::ReadAllText($profileFile)
    $sessionControlSidecars=Read-SmokeSessionSidecars $profileDir
    # Exercise an existing profile whose old startup preference was "new tab".
    # The multi-tab fixture disables the confirm-on-close modal in this
    # disposable profile only, so WM_CLOSE can exercise real checkpointing.
    $resumeFixture = $sessionText.Replace("O`t1`t1`n","O`t1`t0`n").Replace("O`t39`t1`n","O`t39`t0`n").Replace("O`t27`t1`n","O`t27`t0`n")
    if(!$resumeFixture.Contains("O`t27`t0`n")){throw 'Could not prepare noninteractive session close'}
    [IO.File]::WriteAllText($profileFile,$resumeFixture)
    # Ordinary launch gives the journal priority over the profile's tab rows.
    # Restore the original Ready-42 journal, not the download/service probe.
    Restore-SmokeSessionSidecars $profileDir $sessionSidecars
    $secondUrl = 'http://127.0.0.1:17836/session-two.html'
    Set-Content "$www/session-two.html" -Encoding utf8 -Value '<!doctype html><script>document.title="SessionTwo-"+Date.now()</script>'
    $page = Start-Process $exe -ArgumentList $secondUrl -PassThru
    try {
        Wait-Title $page 'SessionTwo-*'
        [BrowserWindow]::Click($page.MainWindowHandle, 'session-add-third')
        Wait-Title $page 'Новая вкладка — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'session-second-of-three')
        Wait-Title $page 'SessionTwo-*'
        $priorTitle = $page.MainWindowTitle
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000) -or $page.ExitCode -ne 0) {throw 'Normal session close failed'}
        $lines = [IO.File]::ReadAllLines($profileFile)
        $tabs = @($lines | Where-Object {$_ -ceq 'N' -or $_.StartsWith("T`t")})
        if ($tabs.Count -ne 3 -or $tabs[0] -cne "T`tReady-42`thttp://127.0.0.1:17836/" -or
            !$tabs[1].EndsWith("`t$secondUrl") -or $tabs[2] -cne 'N' -or $lines -cnotcontains "A`t1") {
            throw 'Graceful close lost tab order, selection, or inactive blank tab'
        }
        # Launch normally, without URL/restore switches. A different JS-generated
        # title proves the selected WebView reloaded; its old saved title is not enough.
        $page = Start-Process $exe -PassThru
        Wait-Title $page 'SessionTwo-*' $priorTitle
        [BrowserWindow]::Click($page.MainWindowHandle, 'session-third-of-three')
        Wait-Title $page 'Новая вкладка — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'session-first')
        Wait-Title $page 'Ready-42 — NOIVARD'
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000) -or $page.ExitCode -ne 0) {throw 'Close after restored session failed'}
        Write-Host 'Cold relaunch restored ordered pages, active selection, and an inactive blank tab'
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    [IO.File]::WriteAllText($profileFile,$sessionControls)
    Restore-SmokeSessionSidecars $profileDir $sessionControlSidecars
    # Use two different hosts on one loopback server. Give each request its own
    # URL so a cached script cannot mask changes to the filter or exceptions.
    Set-Content "$www/probe.js" -Encoding utf8 -Value 'window.probe = "Allowed";'
    foreach ($case in 'default','rule','exception') {
        $html = '<!doctype html><title>Loading</title><script src="http://localhost:17836/probe.js?CASE"></script><script>document.title=window.probe || "Blocked"</script>'
        Set-Content "$www/$case.html" -Encoding utf8 -Value $html.Replace('CASE',$case)
    }
    $baseUrl = 'http://127.0.0.1:17836'
    if($studioCandidate){
        . (Join-Path $PSScriptRoot 'shield-network-smoke.ps1')
        Set-SmokeCheckpoint 'network-shield'
        Test-NetworkShieldSnapshot
        # Build metadata pins the source containing cosmetic filtering. The
        # separate live verifier may intentionally be checking an older stable.
        Set-SmokeCheckpoint 'cosmetic-shield'
        if($env:EXPECTED_SOURCE){Test-CosmeticShieldSnapshot}
    }
    Test-Page 'Allowed' "$baseUrl/default.html" -fresh
    $prefs = [IO.File]::ReadAllText($profileFile)
    $withRule = $prefs.Replace("O`t27`t1`n","O`t27`t0`n") + "R`tlocalhost`n"
    [IO.File]::WriteAllText($profileFile,$withRule)
    $libraryFile = Join-Path $profileDir 'library.json'
    function Wait-LibraryEntry([string]$collection) {
        for ($i=0; $i -lt 50; $i++) {
            Start-Sleep -Milliseconds 150
            if (!(Test-Path $libraryFile)) {continue}
            $library = [IO.File]::ReadAllText($libraryFile) | ConvertFrom-Json
            if ($library.$collection.Count -eq 1) {return}
        }
        throw "Missing saved entry in $collection"
    }
    Set-SmokeCheckpoint 'custom-shield-rule'
    $url = "$baseUrl/rule.html?utm_medium=test&keep=42"
    $page = Start-Process $exe -ArgumentList '--new-window',$url -PassThru
    try {
        Wait-Title $page 'Blocked — NOIVARD'
        Set-SmokeCheckpoint 'shield-copy-input'
        $owner=$page.MainWindowHandle
        $initial=[BrowserWindow]::GetClipboardSequenceNumber()
        [BrowserWindow]::Click($owner,'shield')
        if($workspaceCandidate){
            $popup=Wait-ServiceState {
                $hit=[BrowserWindow]::BrowserPopup($owner)
                if($hit -ne [IntPtr]::Zero){$hit}
            } 'compact Shield attached to the active fixture'
            if([ServiceSmoke]::Title($owner) -cne 'Blocked — NOIVARD'){throw 'Shield replaced the original website'}
            [BrowserWindow]::PopupKey($owner,35) # End: see Дополнительно
            [BrowserWindow]::PopupKey($owner,39) # Right: open it natively
            # Wait for the distinct owned branch before sending any choice.
            $null=Wait-ServiceState {
                $h=[BrowserWindow]::BrowserPopup($owner)
                $h -ne [IntPtr]::Zero -and $h -ne $popup
            } 'Shield advanced options'
            [BrowserWindow]::PopupKey($owner,35)
            [BrowserWindow]::PopupKey($owner,38)
            [BrowserWindow]::PopupKey($owner,38)
            [BrowserWindow]::PopupKey($owner,13) # copy tracking-free link
        }elseif($studioCandidate -and $servicePages){
            Wait-Title $page 'Защита сайта — NOIVARD'
            # Exercise the public browser shortcut, not the custom-drawn
            # footer's hit target. The Shield must already be the foreground
            # window of this fixture; never redirect or synthesize focus here.
            $keySender=New-Object -ComObject WScript.Shell
            $null=Wait-ServiceState {
                [ServiceSmoke]::GetForegroundWindow() -eq $owner -and
                [ServiceSmoke]::Title($owner) -ceq 'Защита сайта — NOIVARD'
            } 'the clean-copy Shield tab to own input'
            $initial=[BrowserWindow]::GetClipboardSequenceNumber()
            if([ServiceSmoke]::GetForegroundWindow() -ne $owner -or
               [ServiceSmoke]::Title($owner) -cne 'Защита сайта — NOIVARD'){
                throw 'Refusing clean-copy keys outside the verified Shield host'
            }
            $keySender.SendKeys('^+c')
        }else{
            Wait-Title $page 'Защита сайта — NOIVARD'
            [BrowserWindow]::Click($owner, 'legacy-copy')
        }
        Set-SmokeCheckpoint 'shield-copy-owner'
        $newClipSequence=Wait-ServiceState {
            $sequence=[BrowserWindow]::GetClipboardSequenceNumber()
            if($sequence -ne 0 -and $sequence -ne $initial -and [BrowserWindow]::GetClipboardOwner() -eq $owner){$sequence}
        } 'a new clipboard write by the fixture browser'
        Set-SmokeCheckpoint 'shield-copy-value'
        # Read only after confirming the test browser owns the new contents.
        if([BrowserWindow]::GetClipboardOwner() -ne $owner -or
           [BrowserWindow]::GetClipboardSequenceNumber() -ne $newClipSequence -or
           (Get-Clipboard -Raw) -cne "$baseUrl/rule.html?keep=42" -or
           [BrowserWindow]::GetClipboardOwner() -ne $owner -or
           [BrowserWindow]::GetClipboardSequenceNumber() -ne $newClipSequence){
            throw 'Clean copy failed'
        }
        if($workspaceCandidate -and ([BrowserWindow]::BrowserPopup($owner) -ne [IntPtr]::Zero -or
           [ServiceSmoke]::Title($owner) -cne 'Blocked — NOIVARD')){throw 'Clean copy left the Shield open or displaced the website'}
        Write-Host 'Clean copy passed'
        Set-SmokeCheckpoint 'reading-open'
        [BrowserWindow]::Click($page.MainWindowHandle, 'reading')
        Wait-Title $page 'Список чтения — NOIVARD'
        Set-SmokeCheckpoint 'reading-save'
        [BrowserWindow]::Click($page.MainWindowHandle, 'add-article')
        Wait-LibraryEntry 'reading'
        Set-SmokeCheckpoint 'tab-sets-open'
        [BrowserWindow]::Click($page.MainWindowHandle, 'sets')
        Wait-Title $page 'Наборы вкладок — NOIVARD'
        Set-SmokeCheckpoint 'tab-sets-save'
        [BrowserWindow]::Click($page.MainWindowHandle, 'save-set')
        Wait-LibraryEntry 'sets'
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) {throw 'Close after saving tabs failed'}
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    Set-SmokeCheckpoint 'tab-sets-persist'
    [IO.File]::WriteAllText($profileFile,$withRule + "X`t127.0.0.1`n")
    Test-Page 'Allowed' "$baseUrl/exception.html" -fresh
    [IO.File]::WriteAllText($profileFile,$prefs)
    $library = [IO.File]::ReadAllText($libraryFile) | ConvertFrom-Json
    $article = $library.reading[0]
    $saved = $library.sets[0]
    if ($article.url -ne $url -or $article.read -ne $false -or $article.label -ne 'Blocked') {throw 'Invalid saved article'}
    if ($saved.name -ne 'Blocked' -or $saved.selected -ne 0 -or $saved.tabs.Count -ne 1 -or $saved.tabs[0].url -ne $url) {throw 'Invalid saved tab set'}
    Write-Host 'Custom filter, per-site exception, reading list and tab set persistence passed'
    Set-SmokeCheckpoint 'split-layout'
    # A local page reports its actual CSS viewport size through the window title.
    Set-Content "$www/width.html" -Encoding utf8 -Value '<!doctype html><script>window.onresize = () => document.title = "Width-" + innerWidth; window.onresize()</script>'
    [IO.File]::WriteAllText($profileFile,$prefs.Replace("O`t27`t1`n","O`t27`t0`n"))
    function Wait-Width($page, $low, $high, [bool]$dual) {
        for ($i=0; $i -lt 65; $i++) {
            Start-Sleep -Milliseconds 200
            $page.Refresh()
            if ($page.HasExited) {throw 'Window closed during layout test'}
            if ($page.MainWindowTitle -match '^Width-([0-9]+)' -and ($page.MainWindowTitle.Contains('Две страницы') -eq $dual)) {
                $width = [int]$Matches[1]
                if ($width -ge $low -and $width -le $high) {
                    Write-Host "Viewport verified $($page.MainWindowTitle)"
                    return $width
                }
            }
        }
        throw "Layout failed, expected $low to $high, got $($page.MainWindowTitle)"
    }
    $page = Start-Process $exe -ArgumentList '--new-window',"$baseUrl/width.html" -PassThru
    try {
        $windowWidth = Wait-Width $page 600 2400 $false
        [BrowserWindow]::Click($page.MainWindowHandle, 'vertical')
        Wait-Width $page 400 ($windowWidth-40) $false | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'vertical')
        Wait-Width $page ($windowWidth-4) ($windowWidth+4) $false | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'split')
        $half = Wait-Width $page ($windowWidth*0.46) ($windowWidth*0.54) $true
        [BrowserWindow]::Click($page.MainWindowHandle, 'resize')
        Wait-Width $page 205 ($half-25) $true | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'swap')
        Wait-Width $page ($half+25) $windowWidth $true | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'split')
        Wait-Width $page ($windowWidth-4) ($windowWidth+4) $false | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'split')
        Wait-Width $page ($windowWidth*0.46) ($windowWidth*0.54) $true | Out-Null
        [BrowserWindow]::Click($page.MainWindowHandle, 'resize')
        Wait-Width $page ($half+25) $windowWidth $true | Out-Null
        Set-SmokeCheckpoint 'split-set-save'
        [BrowserWindow]::Click($page.MainWindowHandle, 'reading')
        Wait-Title $page 'Список чтения — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'sets')
        Wait-Title $page 'Наборы вкладок — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'save-set')
        for ($i=0;$i -lt 50;$i++) {
            Start-Sleep -Milliseconds 150
            $saved = ([IO.File]::ReadAllText($libraryFile) | ConvertFrom-Json).sets[0]
            if ($saved.split) {break}
        }
        if ($saved.split.ratio -ne 62 -or $saved.tabs.Count -ne 2) {throw 'Lost pane layout'}
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) {throw 'Close before restart failed'}
        Set-SmokeCheckpoint 'split-set-restore'
        $page = Start-Process $exe -ArgumentList '--new-window' -PassThru
        Wait-Title $page '* — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'reading')
        Wait-Title $page 'Список чтения — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'sets')
        Wait-Title $page 'Наборы вкладок — NOIVARD'
        [BrowserWindow]::Click($page.MainWindowHandle, 'restore')
        Wait-Width $page ($half+25) $windowWidth $true | Out-Null
        Write-Host 'Restored paired pages with custom divider after restart'
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) {throw 'Close after split failed'}
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    [IO.File]::WriteAllText($profileFile,$prefs.Replace("O`t27`t1`n","O`t27`t0`n"))
    foreach ($name in 'slow','cancel') {
        $html = '<title>Transfer</title><a id="save" href="NAME.txt" download>test</a><script>document.getElementById("save").click()</script>'
        Set-Content "$www/$name.html" -Value $html.Replace('NAME',$name)
        $page = Start-Process $exe -ArgumentList '--new-window',"http://127.0.0.1:17836/$name.html" -PassThru
        try {
            Set-SmokeCheckpoint 'transfer-open'
            Wait-Title $page 'Transfer*'
            $hostWindow=$page.MainWindowHandle
            if ($servicePages) {
                # Click the production toolbar and real native footer, using
                # the same mouse activation path checked by service-smoke.
                $null=Wait-ServiceState { [ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$hostWindow) } 'foreground transfer fixture'
                [ServiceSmoke]::ClickDownloadsArrow($hostWindow)
                $fly=Wait-ServiceFlyout $hostWindow
                if ([ServiceSmoke]::Title($hostWindow) -notlike 'Transfer*') {throw 'Toolbar replaced site during transfer'}
                $null=Wait-ServiceState { [ServiceSmoke]::DownloadsFlyoutHasInput($hostWindow,$fly) } 'active transfer flyout'
                [ServiceSmoke]::AllDownloads($hostWindow,$fly)
                Wait-StablyClosedFlyout $hostWindow
            }else{
                [BrowserWindow]::Click($hostWindow,'list')
            }
            Wait-Title $page 'Загрузки*загружается*'
            if ($name -eq 'slow') {
                Set-SmokeCheckpoint 'transfer-pause'
                [BrowserWindow]::Click($page.MainWindowHandle, 'pause')
                Wait-Title $page 'Загрузки*на паузе*'
                Start-Sleep -Seconds 1
                Set-SmokeCheckpoint 'transfer-resume'
                [BrowserWindow]::Click($page.MainWindowHandle, 'resume')
                Wait-Title $page 'Загрузки*загружается*'
                Wait-Title $page 'Загрузки — NOIVARD'
                if ((Get-Item "$target/slow.txt").Length -ne 8388608) {throw 'Incomplete resumed download'}
            } else {
                Set-SmokeCheckpoint 'transfer-cancel'
                [BrowserWindow]::Click($page.MainWindowHandle, 'cancel')
            }
            Wait-Title $page 'Загрузки — NOIVARD'
            if (Test-Path "$target/cancel.txt") {throw 'Cancel failed'}
            if (@(Get-ChildItem "$profileDir/downloads/*.json").Count -ne 2) {throw 'Unexpected saved history'}
            if ($servicePages) {
                [BrowserWindow]::Click($hostWindow, 'session-first')
            } else {
                [BrowserWindow]::Click($page.MainWindowHandle, 'list')
            }
            Wait-Title $page 'Transfer*'
            if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) {throw 'Close after transfer failed'}
        } finally {
            if (!$page.HasExited) { $page.Kill() }
        }
    }
    Set-SmokeCheckpoint 'private-save-as'
    # Check the default Save As flow and private history isolation together.
    $prefs = [IO.File]::ReadAllText($profileFile).Replace("O`t26`t0`n","O`t26`t1`n")
    [IO.File]::WriteAllText($profileFile,$prefs)
    $privateHtml = '<a id="save" href="file.txt" download="private.txt">file</a><script>document.getElementById("save").click()</script>'
    Set-Content "$www/private.html" -Value $privateHtml
    $normalProfileBeforePrivate = (Get-FileHash $profileFile).Hash
    $page = Start-Process $exe -ArgumentList '--private','http://127.0.0.1:17836/private.html' -PassThru
    try {
        $dialog = [IntPtr]::Zero
        for ($i=0; $i -lt 80; $i++) {
            Start-Sleep -Milliseconds 200
            $page.Refresh()
            $dialog = [BrowserWindow]::SaveDialog($page.Id)
            if ($dialog -ne [IntPtr]::Zero) {break}
        }
        if ($dialog -eq [IntPtr]::Zero) {throw 'Save As not shown'}
        $clicked=$false
        for ($i=0; $i -lt 100; $i++) {
            Start-Sleep -Milliseconds 150
            if ($page.HasExited) {throw 'Browser exited while opening Save As'}
            if ([BrowserWindow]::ConfirmSave($page.Id)) {$clicked=$true; break}
        }
        if (!$clicked) {throw 'Save button unavailable after 15 seconds'}
        for ($i=0; $i -lt 80; $i++) {
            Start-Sleep -Milliseconds 200
            if ((Test-Path "$target/private.txt") -and (Get-Item "$target/private.txt").Length -eq 12) {break}
        }
        Write-Host "Dialog after Save: $([BrowserWindow]::SaveDialog($page.Id))   target files: $((Get-ChildItem $target -Force).Name)"
        if ([IO.File]::ReadAllText("$target/private.txt") -ne 'NOIVARD-test') {throw 'Wrong Save As folder or contents'}
        Start-Sleep -Seconds 2
        $page.Refresh()
        if (!$page.CloseMainWindow() -or !$page.WaitForExit(10000)) {throw 'Close after private download failed'}
        if (@(Get-ChildItem "$profileDir/downloads/*.json").Count -ne 2) {throw 'Private history persisted'}
        if ((Get-FileHash $profileFile).Hash -ne $normalProfileBeforePrivate) {throw 'Private tab changed ordinary profile/session'}
        Write-Host 'Private Save As and history/session isolation passed'
    } finally {
        if (!$page.HasExited) { $page.Kill() }
    }
    $prefs = [IO.File]::ReadAllText($profileFile)
    if (!$prefs.Contains("O`t20`t1`n")) { throw 'JavaScript setting not found' }
    [IO.File]::WriteAllText($profileFile,$prefs.Replace("O`t20`t1`n","O`t20`t0`n"))
    Set-SmokeCheckpoint 'javascript-and-private-window'
    Test-Page 'Initial' -fresh
    if (![IO.File]::ReadAllText($profileFile).Contains("O`t20`t0`n")) { throw 'JavaScript unexpectedly enabled' }
    $digest = (Get-FileHash $profileFile).Hash
    $private = Start-Process $exe -ArgumentList '--private' -PassThru
    try {
        for ($i=0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 200
            $private.Refresh()
            if ($private.MainWindowTitle -like '*Приватно*') { break }
        }
        if ($private.MainWindowTitle -notlike '*Приватно*' -or !$private.CloseMainWindow() -or !$private.WaitForExit(10000)) { throw 'Private window failed' }
    } finally {
        if (!$private.HasExited) { $private.Kill() }
    }
    if ((Get-FileHash $profileFile).Hash -ne $digest) { throw 'Private window changed profile' }
} finally {
    if (!$server.HasExited) { $server.Kill() }
}
Set-SmokeCheckpoint 'uninstall'
$task = Start-Process "$dir/Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
if ($task.ExitCode -ne 0 -or (Test-Path $exe) -or (Test-Path $key)) { throw 'Uninstall failed' }
if (!(Test-Path $profileFile)) { throw 'Uninstall removed profile' }
