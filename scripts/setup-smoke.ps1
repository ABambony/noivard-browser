# Only run against a disposable Windows user, before the separate /S tests.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or !$IsWindows -or !$env:EXPECTED_VERSION) { throw 'Requires Windows CI' }
$setup = (Get-Item dist/NOIVARD-Setup.exe).FullName
$dir = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'))
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NOIVARDBrowser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'NOIVARD Browser.lnk'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'NOIVARD Browser.lnk'
$screens = New-Item -ItemType Directory -Path dist/setup-screenshots

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SetupWindow {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int process);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect rect);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int x,y,width,height; }

    public static IntPtr Find(string page) {
        IntPtr h = FindWindow("NOIVARDSetup", "NOIVARD Browser — " + page);
        return IsWindowVisible(h) ? h : IntPtr.Zero;
    }
    public static int Owner(IntPtr h) {
        int process;
        GetWindowThreadProcessId(h, out process);
        return process;
    }
    public static Rect Size(IntPtr h) {
        Rect rect;
        if (!GetClientRect(h, out rect) || rect.width < 1 || rect.height < 1)
            throw new Exception("Missing installer window");
        return rect;
    }
    public static void Click(IntPtr h, int id) {
        IntPtr control = GetDlgItem(h, id);
        if (!IsWindowVisible(control) || !IsWindowEnabled(control) ||
            !PostMessage(control, 0x00F5, IntPtr.Zero, IntPtr.Zero)) // BM_CLICK
            throw new Exception("Unavailable installer control " + id);
    }
}
'@

function Wait-Panel([string]$page, [string]$name) {
    for ($i = 0; $i -lt 150; $i++) {
        $window = [SetupWindow]::Find($page)
        if ($window -ne [IntPtr]::Zero) {
            Write-Host "Found installer screen $page"
            Start-Sleep -Milliseconds 200
            if ($name) { Save-Panel $window $name }
            return $window
        }
        Start-Sleep -Milliseconds 150
    }
    throw "Missing installer screen $page"
}

function Save-Panel([IntPtr]$window, [string]$name) {
    # PrintWindow can return before the runner's first composited frame.
    # Retain all pixel assertions and allow up to one second for painting.
    for ($attempt=0; ; $attempt++) {
        try { Save-ReadyPanel $window $name; return }
        catch {
            if ($attempt -ge 4) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}
function Save-ReadyPanel([IntPtr]$window, [string]$name) {
    # Capture only our own client, even when the runner covers it with another window.
    $size = [SetupWindow]::Size($window)
    # GDI does not set alpha when painting into the destination DC.
    $image = [Drawing.Bitmap]::new($size.width, $size.height, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
    try {
        $canvas = [Drawing.Graphics]::FromImage($image)
        try {
            $dc = $canvas.GetHdc()
            try {
                if (![SetupWindow]::PrintWindow($window, $dc, 3)) { throw "Cannot capture $name" }
                [void][SetupWindow]::SendMessage($window, 0x318, $dc, [IntPtr]::Zero)
            } finally { $canvas.ReleaseHdc($dc) }
        } finally { $canvas.Dispose() }
        $image.Save((Join-Path $screens.FullName "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
        # Check the real composited controls. A native erase between paints used
        # to leave a white rectangle in place of the secondary button.
        $scale = $image.Width / 864.0
        if ($image.GetPixel([int](460*$scale),[int](432*$scale)).R -lt 190) {
            throw "Missing primary action on $name"
        }
        if ($image.GetPixel([int](460*$scale),[int](485*$scale)).R -gt 80) {
            throw "Secondary action background flashed white on $name"
        }
        if ($name -ne '09-removed') {
            $ink = 0
            for ($y = 475; $y -le 498; $y+=2) {
                for ($x = 590; $x -le 664; $x+=2) {
                    if ($image.GetPixel([int]($x*$scale),[int]($y*$scale)).R -gt 100) { $ink++ }
                }
            }
            if ($ink -lt 5) { throw "Missing secondary label on $name" }
        }
    } finally { $image.Dispose() }
}

function Close-Panel([IntPtr]$window, [int]$button, [int]$expectedCode = 0) {
    # NSIS may run the actual uninstaller from a temporary copy.
    $owner = [Diagnostics.Process]::GetProcessById([SetupWindow]::Owner($window))
    try {
        $null = $owner.Handle
        [SetupWindow]::Click($window, $button)
        if (!$owner.WaitForExit(12000)) { throw 'Installer did not close' }
        if ($owner.ExitCode -ne $expectedCode) { throw "Installer returned $($owner.ExitCode), expected $expectedCode" }
    } finally { $owner.Dispose() }
}

function Assert-Clean {
    foreach ($path in $dir, $profileDir, $key, $desktop, $startMenu, 'HKCU:\Software\Clients\StartMenuInternet\NOIVARDBrowser', 'HKCU:\Software\Classes\NOIVARD.URL') {
        if (Test-Path -LiteralPath $path) { throw "Expected clean user, found $path" }
    }
}

function Assert-Installed {
    if ((Get-ItemProperty $key).DisplayVersion -ne $env:EXPECTED_VERSION) { throw 'Wrong registration' }
    if ((Get-Item "$dir/NOIVARD.exe").VersionInfo.ProductVersion -ne $env:EXPECTED_VERSION) { throw 'Wrong browser version' }
    foreach ($path in $desktop, $startMenu, "$dir/Uninstall.exe") {
        if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing $path" }
    }
    if (Test-Path $profileDir) { throw 'Browser launched after choosing Close' }
}

Assert-Clean
Start-Process $setup
$window = Wait-Panel 'Установка' '01-welcome'
[SetupWindow]::Click($window, 108)
Start-Sleep -Milliseconds 250
Save-Panel $window '01-ember'
[SetupWindow]::Click($window, 110)
Start-Sleep -Milliseconds 350
if ((Get-Clipboard -Raw) -ne $dir) { throw 'Wrong application directory copied' }
Close-Panel $window 102 1
Assert-Clean

Start-Process $setup
$window = Wait-Panel 'Установка'
[SetupWindow]::Click($window, 103) # Desktop shortcut
[SetupWindow]::Click($window, 107) # Ice theme
Start-Sleep -Milliseconds 300
Save-Panel $window '02-ice'
[SetupWindow]::Click($window, 101)
$window = Wait-Panel 'Готово' '03-installed'
Close-Panel $window 102
Assert-Installed
if ([IO.File]::ReadAllText("$dir/initial-theme.txt").Trim() -cne 'ice') { throw 'Selected theme not installed' }

# Simulate an older registration without downloading or executing another release.
Set-ItemProperty $key -Name DisplayVersion -Value '0.8.0'
Start-Process $setup
$window = Wait-Panel 'Обновление' '04-upgrade'
[SetupWindow]::Click($window, 101)
$window = Wait-Panel 'Готово' '05-updated'
Close-Panel $window 102
Assert-Installed

Start-Process $setup
$window = Wait-Panel 'Восстановление' '06-repair'
[SetupWindow]::Click($window, 101)
$window = Wait-Panel 'Готово' '07-repaired'
Assert-Installed
Close-Panel $window 101
# Verify the actual launch action and check the theme the browser adopted.
for ($i=0; $i -lt 80; $i++) {
    Start-Sleep -Milliseconds 150
    $browser = Get-Process -Name NOIVARD -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq (Join-Path $dir NOIVARD.exe) -and $_.MainWindowTitle -like '* — NOIVARD' } |
        Select-Object -First 1
    if ($browser) { break }
}
if (!$browser) { throw 'Finish did not launch NOIVARD' }
try {
    Start-Process "$dir/Uninstall.exe"
    $window = Wait-Panel 'Удаление' '08-remove'
    [SetupWindow]::Click($window, 101)
    Start-Sleep -Milliseconds 400
    if ([SetupWindow]::Find('Удаление') -ne $window -or !(Test-Path "$dir/NOIVARD.exe")) {
        throw 'Uninstaller ignored a running browser'
    }
    Save-Panel $window '08-running'
    if (!$browser.CloseMainWindow() -or !$browser.WaitForExit(8000)) { throw 'Failed to close first run' }
} finally {
    if (!$browser.HasExited) { $browser.Kill() }
}
$savedPrefs = Join-Path $profileDir profile.txt
if (![IO.File]::ReadAllText($savedPrefs).Contains("O`t6`t0`n")) { throw 'Browser did not apply Ice' }
$digest = (Get-FileHash $savedPrefs).Hash
[SetupWindow]::Click($window, 101)
$window = Wait-Panel 'Готово' '09-removed'
Close-Panel $window 101
if ((Get-FileHash $savedPrefs).Hash -ne $digest) { throw 'Uninstall changed the browser profile' }
# Keep the profile created by this test separate from the clean-user /S suite.
for ($i=0; ; $i++) {
    try {
        Rename-Item -LiteralPath $profileDir -NewName ('smoke-' + [guid]::NewGuid().ToString())
        break
    } catch {
        if ($i -ge 20) { throw }
        Start-Sleep -Milliseconds 300
    }
}
Assert-Clean
Write-Host 'Interactive cancel, copy path, theme, shortcuts, install, upgrade, repair, launch, retry, profile and uninstall passed'
