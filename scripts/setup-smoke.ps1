# Only run against a disposable Windows user, before the separate /S tests.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or !$IsWindows -or !$env:EXPECTED_VERSION) { throw 'Requires Windows CI' }
$setup = (Get-Item dist/NOIVARD-Setup.exe).FullName
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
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
            } finally { $canvas.ReleaseHdc($dc) }
        } finally { $canvas.Dispose() }
        $image.Save((Join-Path $screens.FullName "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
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
Close-Panel $window 102
Assert-Installed

Start-Process "$dir/Uninstall.exe"
$window = Wait-Panel 'Удаление' '08-remove'
[SetupWindow]::Click($window, 101)
$window = Wait-Panel 'Готово' '09-removed'
Close-Panel $window 101
Assert-Clean
Write-Host 'Interactive cancel, theme, shortcuts, install, upgrade, repair and uninstall passed'
