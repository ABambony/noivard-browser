$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Requires disposable Windows CI user' }
$dir = Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser'
$profileDir = Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
if ((Test-Path $dir) -or (Test-Path $profileDir)) { throw 'Requires clean installation' }
$task=Start-Process (Resolve-Path dist/NOIVARD-Setup.exe) -ArgumentList '/S' -Wait -PassThru
if ($task.ExitCode -ne 0) { throw 'Setup failed' }
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs')
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class ChromeWindow {
 [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW")] public static extern IntPtr Style(IntPtr h,int index);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,string text);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern int MapWindowPoints(IntPtr from,IntPtr to,ref Rect rect,uint count);
 [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
 public static int EditTop(IntPtr h,int id) {
   Rect r; if(!GetWindowRect(GetDlgItem(h,id),out r)) throw new Exception("Missing edit rectangle");
   MapWindowPoints(IntPtr.Zero,h,ref r,2); return (int)Math.Round(r.y*96.0/GetDpiForWindow(h));
 }
 public static void Filter(IntPtr h,string text) {
   var field=GetDlgItem(h,102);
   if(field==IntPtr.Zero)throw new Exception("Missing search field");
   SendMessage(field,0xC,IntPtr.Zero,text);
 }
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int x,y,w,h;}
 public static void Click(IntPtr h,int x,int y) {
  double s=GetDpiForWindow(h)/96.0;
  IntPtr p=(IntPtr)(((int)(y*s)<<16)|(int)(x*s));
  PostMessage(h,0x201,(IntPtr)1,p);PostMessage(h,0x202,IntPtr.Zero,p);
 }
 public static void ClickBrowserMenu(IntPtr h) {
  var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
  try {
   Rect client,edit;
   var address=GetDlgItem(h,101);
   if(address==IntPtr.Zero || !GetClientRect(h,out client) || !GetWindowRect(address,out edit) || edit.h<=edit.y)
    throw new Exception("Missing address/toolbar rectangle");
   // The address EDIT and the menu share the same vertical centre. Reading
   // it after layout keeps this click valid when the strip/toolbar gap changes.
   MapWindowPoints(IntPtr.Zero,h,ref edit,2);
   uint dpi=GetDpiForWindow(h); if(dpi==0)throw new Exception("Missing toolbar DPI");
   int x=client.w-(int)((27*dpi+48)/96),y=(edit.y+edit.h)/2;
   if(x<0 || y<0 || y>=client.h)throw new Exception("Toolbar resolved outside the client");
   var pt=(IntPtr)((y<<16)|x);
   if(!PostMessage(h,0x201,(IntPtr)1,pt) || !PostMessage(h,0x202,IntPtr.Zero,pt))
    throw new Exception("Could not dispatch the browser menu click");
  } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
 }
 public static int SecondTabPoint(int deviceWidth,uint dpi,bool railButtonVisible,bool compact) {
  if(dpi==0)throw new Exception("Missing tab-strip DPI");
  int width=(int)((long)deviceWidth*96/dpi);
  // This fixture has exactly two unpinned horizontal tabs. The left slot is
  // reclaimed when the optional vertical-tabs control is hidden.
  int first=railButtonVisible?48:8;
  int free=width-238-first;
  if(free<208)throw new Exception("Chrome smoke needs both tabs visible");
  int tabWidth=Math.Min(245,free/2);
  int x=first+tabWidth+tabWidth/2;
  int y=compact?18:24;
  return ((int)((y*dpi+48)/96)<<16)|(int)((x*dpi+48)/96);
 }
 public static void CloseSecondTab(IntPtr h,bool railButtonVisible,bool compact) {
  var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
  try {
   Rect client;if(!GetClientRect(h,out client))throw new Exception("Missing tab-strip rectangle");
   var pt=(IntPtr)SecondTabPoint(client.w,GetDpiForWindow(h),railButtonVisible,compact);
   if(!PostMessage(h,0x207,(IntPtr)16,pt) || !PostMessage(h,0x208,IntPtr.Zero,pt))
    throw new Exception("Could not dispatch the fixture middle-click");
  } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
 }
 public static void Key(IntPtr h,int key){PostMessage(h,0x100,(IntPtr)key,IntPtr.Zero);}
}
'@
function Wait-Popup {
 for($i=0;$i -lt 60;$i++){
  $h=[ChromeWindow]::FindWindow('NOIVARDPopup','NOIVARD — Меню')
  if($h -ne [IntPtr]::Zero){Start-Sleep -Milliseconds 200;return $h}
  Start-Sleep -Milliseconds 100
 }
 $p.Refresh()
 if (!$p.HasExited) { Save-Chrome $p.MainWindowHandle '10-menu-failure' }
 Write-Host "Browser exited $($p.HasExited), title $($p.MainWindowTitle)"
 throw 'Custom menu did not open'
}
function Save-Chrome($window,$name) {
 [ChromeWindow+Rect]$r=New-Object ChromeWindow+Rect
 if(![ChromeWindow]::GetClientRect($window,[ref]$r)){throw 'No rectangle'}
 $image=[Drawing.Bitmap]::new($r.w,$r.h,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
 $g=[Drawing.Graphics]::FromImage($image)
 try {
  $dc=$g.GetHdc()
  try {if(![ChromeWindow]::PrintWindow($window,$dc,3)){throw 'Capture failed'}}
  finally {$g.ReleaseHdc($dc)}
  $image.Save((Join-Path (Resolve-Path dist/setup-screenshots) "$name.png"))
 } finally {$g.Dispose();$image.Dispose()}
}
function Open-Browser {
 $p=Start-Process "$dir/NOIVARD.exe" -PassThru
 for($i=0;$i -lt 80;$i++){
  $p.Refresh()
  if($p.MainWindowTitle -like '* — NOIVARD'){return $p}
  Start-Sleep -Milliseconds 150
 }
 throw 'Browser window not found'
}
# Send Escape to the owner, not directly to the menu: the real modal loop
# must route the key, dismiss without invoking the highlighted item, and leave
# the browser usable. Test window state, not animation timings or pixel colors.
function Assert-MenuCancel($process,$owner,$popup,$name) {
 $process.Refresh()
 $title=$process.MainWindowTitle
 Save-Chrome $owner $name
 [ChromeWindow]::Key($owner,35) # End: highlight Exit
 [ChromeWindow]::Key($owner,27) # Escape: cancel, never activate Exit
 for($i=0;$i -lt 60 -and [ChromeWindow]::IsWindow($popup);$i++){
  Start-Sleep -Milliseconds 50
 }
 if([ChromeWindow]::IsWindow($popup)){throw "Escape did not dismiss menu ($name)"}
 $process.Refresh()
 if($process.HasExited -or $process.MainWindowHandle -ne $owner -or $process.MainWindowTitle -ne $title){
  throw "Menu cancellation changed the active window or title ($name)"
 }
 if(([ChromeWindow]::Style($owner,-16).ToInt64() -band 0x00c00000) -ne 0){throw "System caption returned after Escape ($name)"}
}
$currentDeck=[version](Get-Item -LiteralPath "$dir/NOIVARD.exe").VersionInfo.ProductVersion -ge [version]'0.8.10'
$studioCandidate=Test-Path -LiteralPath (Join-Path $dir 'filters/easylist.txt')
if($env:EXPECTED_SOURCE -and !$studioCandidate){ throw 'Candidate installer lacks filter data' }
$p=Open-Browser
try {
 Start-Sleep -Milliseconds 800
 $window=$p.MainWindowHandle
 Save-Chrome $window '10-before-menu'
 [ChromeWindow+Rect]$r=New-Object ChromeWindow+Rect
 [void][ChromeWindow]::GetClientRect($window,[ref]$r)
 $width=[int]($r.w*96/[ChromeWindow]::GetDpiForWindow($window))
 [ChromeWindow]::ClickBrowserMenu($window)
 $popup=Wait-Popup
 if(([ChromeWindow]::Style($window,-16).ToInt64() -band 0x00c00000) -ne 0){throw 'System caption covers tabs'}
 if(([ChromeWindow]::Style($popup,-20).ToInt64() -band 0x08000000) -eq 0){throw 'Popup can steal activation'}
 Save-Chrome $popup '10-browser-menu'
 Assert-MenuCancel $p $window $popup '10-owner-during-menu'
 # Reopen through the same control. Dismissal must leave it clickable.
 [ChromeWindow]::ClickBrowserMenu($window)
 $popup=Wait-Popup
 # Deliver keys through the real owner route. In the current deck
 # Settings, Tools, Exit are the last three enabled root rows.
 $settingsKeys=if($currentDeck){@(35,38,38,13)}else{@(35,38,38,38,13)}
 foreach($key in $settingsKeys){[ChromeWindow]::Key($window,$key)}
 for($i=0;$i -lt 60;$i++){
  $p.Refresh()
  if($p.HasExited -or (![ChromeWindow]::IsWindow($popup) -and $p.MainWindowTitle -like 'Основные*')){break}
  Start-Sleep -Milliseconds 100
 }
 if($p.HasExited -or [ChromeWindow]::IsWindow($popup) -or $p.MainWindowTitle -notlike 'Основные*'){
  throw "Settings menu command did not open Основные: $($p.MainWindowTitle)"
 }
 Save-Chrome $window '11-settings'
 # Use the actual visible search field and first exact result, independent of sidebar width.
 if($studioCandidate){
  [ChromeWindow]::Filter($window,'Поисковая система')
  Start-Sleep -Milliseconds 350
  [ServiceSmoke]::SelectFirstSettingsResult($window)
 }else{
  # Keep manual verification of an older published installer working.
  $side=if($width -lt 830){184}else{216}
  $bw=[Math]::Min(820,$width-$side-58)
  $bx=$side+[int](($width-$side-$bw)/2)
  [ChromeWindow]::Click($window,($bx+$bw-80),([ChromeWindow]::EditTop($window,102)+80))
 }
 $popup=Wait-Popup
 Save-Chrome $popup '12-selector'
 [ChromeWindow]::Key($popup,40)
 [ChromeWindow]::Key($popup,13)
 Start-Sleep -Milliseconds 250
 [ChromeWindow]::Filter($window,'Кнопка загрузок')
 Start-Sleep -Milliseconds 350
 Save-Chrome $window '12-toolbar-setting'
 if($studioCandidate){[ServiceSmoke]::SelectFirstSettingsResult($window)}
 else{[ChromeWindow]::Click($window,($bx+$bw-30),([ChromeWindow]::EditTop($window,102)+80))}
 Start-Sleep -Milliseconds 250
 $prefs=Join-Path $profileDir profile.txt
 # Settings is now a real tab. Close it before WM_CLOSE; keep the default
 # multiple-tab confirmation enabled for this otherwise unmodified user.
 $savedProfile=[IO.File]::ReadAllText($prefs)
 if ($savedProfile.Contains("O`t49`t0`n")) {
  $railButtonVisible=!$savedProfile.Contains("O`t51`t0`n")
  $compact=$savedProfile.Contains("O`t7`t1`n")
  [ChromeWindow]::CloseSecondTab($window,$railButtonVisible,$compact)
  for($i=0;$i -lt 75;$i++){
   $p.Refresh()
   if ($p.MainWindowTitle -eq 'Новая вкладка — NOIVARD') {break}
   Start-Sleep -Milliseconds 80
  }
  if ($p.MainWindowTitle -ne 'Новая вкладка — NOIVARD') {throw 'Closing Settings did not leave original tab'}
 }
 if(!$p.CloseMainWindow() -or !$p.WaitForExit(8000)){throw 'Close failed'}
 if(![IO.File]::ReadAllText($prefs).Contains("O`t0`t1`n")){throw 'Selector did not apply search engine'}
 if(![IO.File]::ReadAllText($prefs).Contains("O`t36`t0`n")){throw 'Toolbar switch did not hide Downloads'}
 $text=[IO.File]::ReadAllText($prefs)
 foreach($i in 32..38){$text=$text.Replace("O`t$i`t1`n","O`t$i`t0`n")}
 # Exercise the same key path with the application's motion preference off.
 if(!$text.Contains("O`t39`t1`n")){throw 'Expected default animation preference'}
 $text=$text.Replace("O`t39`t1`n","O`t39`t0`n")
 [IO.File]::WriteAllText($prefs,$text)
 $p=Open-Browser
 Start-Sleep -Milliseconds 400
 $window=$p.MainWindowHandle
 Save-Chrome $window '13-hidden-buttons'
 [ChromeWindow]::ClickBrowserMenu($window)
 $popup=Wait-Popup
 Assert-MenuCancel $p $window $popup '13-motion-off-owner-during-menu'
 if(!$p.CloseMainWindow() -or !$p.WaitForExit(8000)){throw 'Close after visibility check failed'}
} finally {if(!$p.HasExited){$p.Kill()}}
# Exercise the same silent handoff as Pending::launch. Use a disposable
# profile and an identical installer, without fetching or faking a GitHub release.
$p=Open-Browser
$group=$p.Id
$snapshot=Join-Path $profileDir "restart-$group-$group.tabs"
[IO.File]::WriteAllText($snapshot,"NOIVARD4`nS`t1`nA`t0`nN`nEND`n")
$gate=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::ManualReset,"Local\NOIVARD.Restart.$group")
try{
 $handoff=Start-Process (Resolve-Path dist/NOIVARD-Setup.exe) -ArgumentList '/S',"/NOIVARDUPDATE=$group" -PassThru
 if(!$gate.WaitOne(10000) -or $handoff.HasExited){throw 'Installer did not acknowledge restart'}
 if(!$p.CloseMainWindow() -or !$p.WaitForExit(8000)){throw 'Failed to release browser for upgrade'}
 if(!$handoff.WaitForExit(40000) -or $handoff.ExitCode -ne 0){throw 'Silent upgrade failed'}
 for($i=0;$i -lt 100;$i++){
  Start-Sleep -Milliseconds 120
  $resumed=Get-Process -Name NOIVARD -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq [IO.Path]::GetFullPath("$dir\NOIVARD.exe") -and $_.MainWindowTitle -like '* — NOIVARD'} | Select-Object -First 1
  if($resumed -and !(Test-Path $snapshot)){break}
 }
 if(!$resumed -or (Test-Path $snapshot)){throw 'Restart did not consume the snapshot'}
 if(!$resumed.CloseMainWindow() -or !$resumed.WaitForExit(8000)){throw 'Failed to close restarted browser'}
 Write-Host 'Silent installer waited for exit, restarted and consumed the tab snapshot'
}finally{
 $gate.Dispose()
 if(!$p.HasExited){$p.Kill()}
 if($resumed -and !$resumed.HasExited){$resumed.Kill()}
}
$task=Start-Process "$dir/Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
if($task.ExitCode -ne 0){throw 'Uninstall failed'}
Rename-Item $profileDir ('chrome-smoke-'+[guid]::NewGuid())
Write-Host 'Custom menu keyboard navigation, settings selector and hidden toolbar persistence passed'
