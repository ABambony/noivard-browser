# Use an interactive disposable Windows desktop and the unpacked Preview EXE.
[CmdletBinding()] param([Parameter(Mandatory)][string]$PreviewExe)
$ErrorActionPreference='Stop'
if ($env:OS -ne 'Windows_NT') {throw 'Requires interactive Windows + WebView2'}
$exe=(Resolve-Path -LiteralPath $PreviewExe).Path
if ([IO.Path]::GetFileName($exe) -notlike '*Preview*.exe'){throw 'Supply an unpacked Preview executable, not an installed browser'}
if (-not ('NoivardOrganizerProbe' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class NoivardOrganizerProbe {
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int l,t,r,b; }
  [StructLayout(LayoutKind.Sequential)] struct Info { public int size,flags; public IntPtr active,focus,capture,menu,move,caret; public Rect r; }
  [DllImport("user32")] static extern bool GetGUIThreadInfo(uint t,ref Info i);
  [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder s,int len);
  public static bool FocusIs(IntPtr owner, bool edit) {
    if(GetForegroundWindow()!=owner)return false;
    uint p; var thread=GetWindowThreadProcessId(owner,out p);
    var i=new Info();i.size=Marshal.SizeOf(typeof(Info));
    if(!GetGUIThreadInfo(thread,ref i))return false;
    if(!edit)return i.focus==owner;
    uint focusPid;GetWindowThreadProcessId(i.focus,out focusPid);
    var cls=new StringBuilder(100);
    return focusPid==p && GetClassName(i.focus,cls,100)>0 && cls.ToString().Equals("Edit",StringComparison.OrdinalIgnoreCase);
  }
}
'@
}
$root=Join-Path ([IO.Path]::GetTempPath()) ('noivard-org-smoke-'+[guid]::NewGuid())
$dir=Join-Path $root 'NOIVARD Studio/Preview'
[void][IO.Directory]::CreateDirectory($dir)
$profile=Join-Path $dir 'profile.txt';$folders=Join-Path $dir 'bookmark-folders-v1.json'
$envSave=@{}
foreach ($k in @('LOCALAPPDATA','WEBVIEW2_USER_DATA_FOLDER','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS')) {$envSave[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
$env:LOCALAPPDATA=$root
$env:WEBVIEW2_USER_DATA_FOLDER=Join-Path $root 'runtime'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--disable-background-networking --disable-component-update --host-resolver-rules="MAP * ~NOTFOUND"'
$shell=New-Object -ComObject WScript.Shell
$p=$null
function WaitProbe([scriptblock]$probe,[string]$what) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    while($timer.Elapsed.TotalSeconds -lt 15) {
        $p.Refresh();if ($p.HasExited){throw "Preview exited before $what"}
        if (& $probe){return};Start-Sleep -Milliseconds 90
    }
    throw "Timeout: $what"
}
function Keys([string]$keys) {
    if ([NoivardOrganizerProbe]::GetForegroundWindow() -ne $p.MainWindowHandle){throw 'Refusing input outside isolated Preview'}
    $shell.SendKeys($keys);Start-Sleep -Milliseconds 150
}
function ActivateIndex([int]$n){
    for ($i=0;$i -lt $n;$i++){Keys '{TAB}'}
    Keys '{ENTER}'
}
function RootFocus { WaitProbe { [NoivardOrganizerProbe]::FocusIs($p.MainWindowHandle,$false) } 'organizer action focus' }
function EditFocus { WaitProbe { [NoivardOrganizerProbe]::FocusIs($p.MainWindowHandle,$true) } 'folder name edit focus' }
function Tree { if (Test-Path -LiteralPath $folders) {return ([IO.File]::ReadAllText($folders)|ConvertFrom-Json)} }
function CheckFolder($name,[string[]]$links) {
    $tree=Tree
    if (!$tree -or @($tree.entries).Count -ne 1 -or $tree.entries[0].name -cne $name){return $false}
    $items=@($tree.entries[0].children|ForEach-Object {$_.url})
    return (($items -join '|') -ceq ($links -join '|'))
}
function CloseClean {if (!$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw 'Clean exit failed'}}
try {
    $urls=@('https://one.example.test/','https://two.example.test/')
    $lines=@('NOIVARD4',"S`t1","O`t1`t0","O`t27`t0","O`t29`t0","O`t49`t0","A`t0","U`tnoivard://bookmarks","B`tOne`t$($urls[0])","B`tTwo`t$($urls[1])")
    [IO.File]::WriteAllText($profile,($lines -join "`n")+"`n",(New-Object Text.UTF8Encoding($false)))
    $p=Start-Process -FilePath $exe -PassThru
    WaitProbe {$p.MainWindowHandle -and $p.MainWindowTitle -like 'Закладки*'} 'bookmarks service tab'
    [void]$shell.AppActivate($p.Id)
    WaitProbe {[NoivardOrganizerProbe]::GetForegroundWindow() -eq $p.MainWindowHandle} 'foreground Preview'
    Keys '%m';RootFocus
    ActivateIndex 1;EditFocus;Keys 'Work';Keys '{ENTER}'
    WaitProbe {CheckFolder 'Work' @()} 'new folder on disk';RootFocus
    Keys '^a';ActivateIndex 2 # New / Move...
    ActivateIndex 3 # Destination at root: Move here / Cancel / Work
    ActivateIndex 2 # Destination inside Work: Up / Move here
    WaitProbe {(CheckFolder 'Work' $urls) -and @([IO.File]::ReadAllLines($profile)|Where-Object {$_ -like "B`t*"}).Count -eq 0} 'both bookmarks moved from root in order'
    RootFocus;ActivateIndex 4 # Up / New / Rename / Undo move
    WaitProbe {(CheckFolder 'Work' @()) -and @([IO.File]::ReadAllLines($profile)|Where-Object {$_ -like "B`t*"}).Count -eq 2} 'undo restored both root links'
    RootFocus;ActivateIndex 3;EditFocus;Keys '^a';Keys 'Renamed';Keys '{ENTER}'
    WaitProbe {CheckFolder 'Renamed' @()} 'renamed existing folder'
    CloseClean;$p.Dispose();$p=Start-Process -FilePath $exe -PassThru
    WaitProbe {$p.MainWindowHandle -and $p.MainWindowTitle -like 'Закладки*'} 'restart to bookmarks';CloseClean
    if (!(CheckFolder 'Renamed' @())){throw 'Folder not retained'}
    $flat=@([IO.File]::ReadAllLines($profile)|Where-Object {$_ -like "B`t*"})
    if (($flat -join '|') -cne ("B`tOne`t"+$urls[0]+"|B`tTwo`t"+$urls[1])){throw 'Restored root order or labels changed'}
    'PASS: native bookmark UI (create, multiselect, move, undo, rename and restart).'
}finally{
    if ($null -ne $p){if (!$p.HasExited){$p.Kill();[void]$p.WaitForExit(10000)};$p.Dispose()}
    foreach($k in $envSave.Keys){[Environment]::SetEnvironmentVariable($k,$envSave[$k],'Process')}
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
