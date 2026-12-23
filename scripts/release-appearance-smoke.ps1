param(
 [Parameter(Mandatory)][string]$Executable,
 [Parameter(Mandatory)][string]$OutputDirectory,
 [int]$ExpectedDpi=0,
 [switch]$InstalledDisposableRunner
)
# Native appearance gate. Does not install, change display settings or publish.
# Preview gets a synthetic LOCALAPPDATA; installed builds require an isolated hosted runner.
$ErrorActionPreference='Stop'
if (!$IsWindows -or ![Environment]::UserInteractive -or
    ($env:NOIVARD_DISPOSABLE_QA -cne '1' -and $env:GITHUB_ACTIONS -cne 'true')) {
    throw 'Requires an interactive disposable Windows user and NOIVARD_DISPOSABLE_QA=1'
}
$exe=(Get-Item -LiteralPath $Executable).FullName
if(Test-Path -LiteralPath $OutputDirectory){throw 'Choose a fresh output directory to avoid stale captures'}
$stableProfile=$null
$previousProfile=$null
if($InstalledDisposableRunner){
 # Production binds its launch path to the install path in real LOCALAPPDATA.
 # Never simulate it by spoofing the executable, uninstall path or installed version.
 if($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or !$env:RUNNER_TEMP -or
    (Get-Process NOIVARD -ErrorAction SilentlyContinue)){throw 'Installed mode requires an unused hosted Windows Actions desktop'}
 $expectedExe=[IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/NOIVARD Browser/NOIVARD.exe'))
 if(!([StringComparer]::OrdinalIgnoreCase.Equals($exe,$expectedExe)) -or
    (Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'ValeBrowser/profile.txt'))){
  throw 'Installed mode requires the ordinary installed path and no legacy profile override'
 }
 $stableProfile=Join-Path $env:LOCALAPPDATA 'NOIVARD Studio/Browser'
 foreach($path in @([IO.Path]::GetDirectoryName($stableProfile),$stableProfile)){
  $original=Get-Item -LiteralPath $path -ErrorAction SilentlyContinue
  if($original -and (!$original.PSIsContainer -or ($original.Attributes -band [IO.FileAttributes]::ReparsePoint))){
   throw 'Refusing a redirected or non-directory installed profile'
  }
 }
}
$out=(New-Item -ItemType Directory -Path $OutputDirectory).FullName
Add-Type -AssemblyName System.Drawing
Add-Type -Path (Join-Path $PSScriptRoot 'service-smoke.cs')
. (Join-Path $PSScriptRoot 'service-smoke.ps1')
$keyboard=New-Object -ComObject WScript.Shell
function Focus-QABrowserFrame([Diagnostics.Process]$app,[IntPtr]$win,[string]$name) {
 $activation=[Diagnostics.Stopwatch]::StartNew()
 $null=Wait-ServiceState {
  if($app.HasExited){throw "Browser exited before activation in $name"}
  if(![ServiceSmoke]::IsFixtureBrowserFrame($win,$app.Id)){return $false}
  if([ServiceSmoke]::GetForegroundWindow() -eq $win){return $true}
  if($activation.ElapsedMilliseconds -ge 240){
   $null=$keyboard.AppActivate($app.Id)
   $activation.Restart()
  }
  return $false
 } "exact fixture foreground $name"
}
function Save-QAFrame([IntPtr]$hwnd,[string]$name,[int]$expectedRgb=-1) {
 if ($hwnd -eq [IntPtr]::Zero) {throw "Missing handle for $name"}
 $size=[ServiceSmoke]::CaptureSize($hwnd)
 $bmp=[Drawing.Bitmap]::new($size[0],$size[1],[Drawing.Imaging.PixelFormat]::Format24bppRgb)
 $g=[Drawing.Graphics]::FromImage($bmp)
 try {
     $dc=$g.GetHdc()
     try {if(![ServiceSmoke]::PrintWindow($hwnd,$dc,3)){throw "PrintWindow failed for $name"}}
     finally {$g.ReleaseHdc($dc)}
     # Reject a blank/title-only capture. Capture only the browser window, never the desktop.
     $variety=[Collections.Generic.HashSet[int]]::new();$matching=0
     for($y=2;$y -lt $bmp.Height;$y+=9){for($x=2;$x -lt $bmp.Width;$x+=9){
       $rgb=$bmp.GetPixel($x,$y).ToArgb() -band 0xffffff; $null=$variety.Add($rgb); if($rgb -eq $expectedRgb){$matching++}
     }}
     if($expectedRgb -ge 0 -and $matching -lt 12){throw ('Wrong theme or missing expected surface for {0}: {1:X6}' -f $name,$expectedRgb)}
     if($variety.Count -lt 5){throw "Flat/unusable native frame $name"}
     $bmp.Save((Join-Path $out ($name+'.png')),[Drawing.Imaging.ImageFormat]::Png)
 } finally {$g.Dispose();$bmp.Dispose()}
}
# Frozen design acceptance values for large-area frame surfaces, independently of runtime.
$workspace=[version](Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ge [version]'0.8.10'
if($workspace){
 $presets=5
 $panels=@(0x203034,0x302421,0x242424,0x29292b,0x202b44,0xf5faf9,0xfcf5ee,0xf2f4ef,0xfaf8f5,0xf4f7ff)
 $frame=@(0x162326,0x251b18,0x1a1a1a,0x1d1d1f,0x171f32,0xe9f1f1,0xf4e9e0,0xe7eae4,0xeeeae5,0xeaf0fb)
}else{
 $presets=4
 $panels=@(0x203034,0x302421,0x242424,0x272727,0xf5faf9,0xfcf5ee,0xf2f4ef,0xf5f5f5)
 $frame=@(0x162326,0x251b18,0x1a1a1a,0x1d1d1d,0xe9f1f1,0xf4e9e0,0xe7eae4,0xeaeaea)
}
function Blend-Rgb([int]$rgb,[int]$tint,[int]$weight) {
 $v=0
 foreach($k in @(0,8,16)){ $a=($rgb -shr $k) -band 255; $b=($tint -shr $k) -band 255; $v=$v -bor (((($a*(256-$weight)+$b*$weight) -shr 8) -band 255) -shl $k) }
 return $v
}
$log=[Collections.Generic.List[object]]::new()
$fixtureOwned=$false
$fixtureArchive=$null
try {
if($stableProfile -and (Test-Path -LiteralPath $stableProfile)){
 $saved=Join-Path ([IO.Path]::GetDirectoryName($stableProfile)) ('appearance-before-'+[guid]::NewGuid())
 [IO.Directory]::Move($stableProfile,$saved)
 $previousProfile=$saved
}
$backgroundCases=@(0..($presets-1) | ForEach-Object { @{theme=$_;style=0} })
# Cover the saved theme/style combination that used to crash the installed app.
if($workspace){$backgroundCases+=@{theme=4;style=1}}
foreach($private in @($false,$true)){foreach($light in @(0,1)){foreach($case in $backgroundCases){
 $back=$case.theme
 $style=$case.style
 $name=('p{0}-l{1}-b{2}-s{3}' -f [int]$private,$light,$back,$style)
 $profileRoot=Join-Path ([IO.Path]::GetTempPath()) ('noivard-appearance-'+[guid]::NewGuid())
 $null=New-Item -ItemType Directory -Path $profileRoot
 $prefs="NOIVARD4`nO`t5`t$light`nO`t6`t$back`nO`t45`t$style`nO`t27`t0`nO`t29`t0`nO`t49`t0`n"
 # Use the real installed browser root on a hosted runner, otherwise isolated preview.
 if($stableProfile){
  $fixtureArchive=Join-Path ([IO.Path]::GetDirectoryName($stableProfile)) ('appearance-fixture-'+[guid]::NewGuid())
  if(Test-Path -LiteralPath $stableProfile){throw 'Unexpected existing installed profile before test'}
  $caseProfile=$stableProfile
 }else{
  $caseProfile=Join-Path $profileRoot 'NOIVARD Studio/Preview'
 }
 $d=(New-Item -ItemType Directory -Path $caseProfile -Force).FullName
 if($stableProfile){$fixtureOwned=$true}
 [IO.File]::WriteAllText((Join-Path $d 'profile.txt'),$prefs)
 # Saved records use actual on-disk JSON shape, no URLs/files from the owner's profile.
 # Both ordinary and private runs get identical records: the latter must never render them.
 $history=(New-Item -ItemType Directory -Path (Join-Path $d 'downloads') -Force).FullName
 foreach($i in 1..18){
  $path=Join-Path $profileRoot ('qa-file-{0:00}.txt' -f $i)
  $record=@{path=$path;size=32768+$i}|ConvertTo-Json -Compress
  [IO.File]::WriteAllText((Join-Path $history (''+$i+'.json')),$record)
 }
 $psi=[Diagnostics.ProcessStartInfo]::new()
 $psi.FileName=$exe
 $psi.WorkingDirectory=[IO.Path]::GetDirectoryName($exe)
 $psi.UseShellExecute=$false
 if(!$stableProfile){$psi.Environment['LOCALAPPDATA']=$profileRoot}
 $psi.Environment['WEBVIEW2_USER_DATA_FOLDER']=(Join-Path $profileRoot 'Web')
 $null=$psi.ArgumentList.Add('--new-window')
 if($private){$null=$psi.ArgumentList.Add('--private')}
 $app=[Diagnostics.Process]::Start($psi)
 try{
  $win=Wait-ServiceState {
   $app.Refresh();if($app.HasExited){throw "Exited in $name"}
   if($app.MainWindowHandle -ne [IntPtr]::Zero -and $app.MainWindowTitle -like '*NOIVARD*'){$app.MainWindowHandle}
  } "browser $name"
  $dpi=[ServiceSmoke]::WindowDpi($win)
  if($ExpectedDpi -gt 0 -and $dpi -ne $ExpectedDpi){throw "Expected $ExpectedDpi DPI but saw $dpi for $name"}
  Focus-QABrowserFrame $app $win "$name Start"
  if($private -ne ([ServiceSmoke]::Title($win) -like '*Приватно*')){throw "Wrong private-window state $name"}
  $index=$presets*$light+$back
  $expected=$frame[$index]
  $expectedPanel=$panels[$index]
  if($private){
    $tint=if($light){0xe0d5ec}else{0x302437}
    $expected=Blend-Rgb $expected $tint 92
    $expectedPanel=Blend-Rgb $expectedPanel $tint 92
  }
  # The merged toolbar/header is a solid midpoint; the Start page itself
  # now uses a gradient, so do not look for the flat underlying base there.
  if($workspace){$expected=Blend-Rgb $expected $expectedPanel 128}
  Save-QAFrame $win "$name-start" $expected
  # Capture/PNG encoding is not part of the foreground input lease.
  Focus-QABrowserFrame $app $win "$name Settings"
  [ServiceSmoke]::PressSettingsShortcut($win,$app.Id)
  try {
   $null=Wait-ServiceState {
    if($app.HasExited -or ![ServiceSmoke]::IsFixtureBrowserFrame($win,$app.Id)){throw 'Settings fixture frame disappeared'}
    ([ServiceSmoke]::Title($win) -like 'Основные* — NOIVARD*') -and [ServiceSmoke]::SearchVisible($win)
   } "visible Settings tab $name"
  } catch {
   $frameAlive=!$app.HasExited -and [ServiceSmoke]::IsFixtureBrowserFrame($win,$app.Id)
   $foreground=$frameAlive -and ([ServiceSmoke]::GetForegroundWindow() -eq $win)
   $settingsTitle=$frameAlive -and ([ServiceSmoke]::Title($win) -like 'Основные* — NOIVARD*')
   $search=$frameAlive -and [ServiceSmoke]::SearchVisible($win)
   $overlay=$frameAlive -and ([ServiceSmoke]::Child($win,'NOIVARDServiceWindow',$null) -ne [IntPtr]::Zero)
   throw "$($_.Exception.Message); frame=$frameAlive foreground=$foreground settingsTitle=$settingsTitle searchVisible=$search overlay=$overlay"
  }
  if([ServiceSmoke]::Child($win,'NOIVARDServiceWindow',$null) -ne [IntPtr]::Zero){throw 'Unexpected overlay'}
  Save-QAFrame $win "$name-settings" $expected
  [ServiceSmoke]::ClickDownloadsArrow($win)
  $fly=Wait-ServiceFlyout $win
  [ServiceSmoke]::AssertRoundedFlyout($win,$fly)
  Save-QAFrame $fly "$name-downloads" $expectedPanel
  if([ServiceSmoke]::VisibleLabel($fly,32) -cne 'Открыть папку' -or [ServiceSmoke]::VisibleLabel($fly,30) -cne 'Все загрузки'){
   throw "Missing header or full history action: $name"
  }
  if($private){
   if([ServiceSmoke]::VisibleLabel($fly,100) -ne '' -or [ServiceSmoke]::VisibleLabel($fly,5) -cne 'Пока нет загрузок'){throw "Private history leak or missing empty state: $name"}
  }else{
   $null=Wait-ServiceState { [ServiceSmoke]::VisibleLabel($fly,100) -ceq 'qa-file-18.txt' } "latest saved fixture $name"
   $keyboard.SendKeys('{END}')
   $null=Wait-ServiceState { [ServiceSmoke]::DownloadRowVisible($fly,'qa-file-01.txt') } "scrolled to oldest fixture $name"
   $keyboard.SendKeys('{HOME}')
   $null=Wait-ServiceState { [ServiceSmoke]::VisibleLabel($fly,100) -ceq 'qa-file-18.txt' } "back to newest fixture $name"
   # Physical ellipsis click on a synthetic local history record. Escape must
   # dismiss the submenu, never perform an action or close the parent flyout.
   [ServiceSmoke]::ClickDownloadControl($win,$fly,200,'Действия с файлом')
   $null=Wait-ServiceState { [ServiceSmoke]::DownloadActionsMenu($fly) -ne [IntPtr]::Zero } "visible file actions $name"
   if(![ServiceSmoke]::BelongsTo([ServiceSmoke]::GetForegroundWindow(),$win)){throw 'File actions took focus outside the browser'}
   $keyboard.SendKeys('{ESC}')
   $null=Wait-ServiceState {
    [ServiceSmoke]::DownloadActionsMenu($fly) -eq [IntPtr]::Zero -and
    [ServiceSmoke]::Flyout($win) -eq $fly -and
    [ServiceSmoke]::VisibleLabel($fly,100) -ceq 'qa-file-18.txt'
   } "file-actions Escape preserved original transfer and flyout $name"
   [ServiceSmoke]::ClickDownloadControl($win,$fly,31,'Скрыть загруженные')
   $null=Wait-ServiceState { [ServiceSmoke]::VisibleLabel($fly,5) -ceq 'Нет незавершённых загрузок' -and [ServiceSmoke]::VisibleLabel($fly,100) -eq '' } "finished files hidden $name"
   [ServiceSmoke]::ClickDownloadControl($win,$fly,31,'Показать загруженные')
   $null=Wait-ServiceState { [ServiceSmoke]::VisibleLabel($fly,100) -ceq 'qa-file-18.txt' } "saved fixture restored $name"
  }
  [ServiceSmoke]::ClickDownloadsArrow($win)
  Wait-StablyClosedFlyout $win
  if(!$app.CloseMainWindow() -or !$app.WaitForExit(10000) -or $app.ExitCode -ne 0){throw "Graceful exit failed for $name"}
  $log.Add([pscustomobject]@{case=$name;private=$private;light=$light;backdrop=$back;style=$style;dpi=$dpi;status='passed'})
 } finally {
  if(!$app.HasExited){$app.Kill();if(!$app.WaitForExit(10000)){throw 'Test executable still owns fixture profile'}}
  $app.Dispose()
 }
 if($fixtureOwned){[IO.Directory]::Move($stableProfile,$fixtureArchive);$fixtureOwned=$false}
}}}
} finally {
 if($fixtureOwned -and (Test-Path -LiteralPath $stableProfile)){
   if(Get-Process NOIVARD -ErrorAction SilentlyContinue){throw 'Test executable still running; left preserved profile untouched'}
   [IO.Directory]::Move($stableProfile,$fixtureArchive)
 }
 if($previousProfile){[IO.Directory]::Move($previousProfile,$stableProfile)}
}
if($log.Count -ne (4*$backgroundCases.Count)){throw 'Appearance matrix incomplete'}
[pscustomobject]@{
 exeSha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
 mode=if($stableProfile){'installed'}else{'portable-preview'}
 os=[Environment]::OSVersion.Version.ToString()
 cases=$log
} | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'native-appearance.json') -Encoding utf8
Write-Host "$($log.Count) native appearance cases; review the saved unscaled frames in $out"
