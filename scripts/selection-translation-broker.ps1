# Cross-account release fixture handshake. Request files are writable only by
# the disposable worker and the controller; permits are on the worker-read-only
# staging path. The controller re-derives the native runtime from OS state.
function Read-TranslationBrokerRecord([string]$Path) {
    $file=Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if(!$file){return}
    if($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       $file.Length -lt 2 -or $file.Length -gt 8192){throw 'Invalid translation fixture broker record'}
    return [IO.File]::ReadAllText($file.FullName) | ConvertFrom-Json -AsHashtable -ErrorAction Stop
}

function Write-TranslationBrokerRecord([string]$Path,[hashtable]$Record) {
    $part="$Path-$([guid]::NewGuid().ToString('N')).tmp"
    try{
        [IO.File]::WriteAllText($part,($Record|ConvertTo-Json -Compress -Depth 4),[Text.UTF8Encoding]::new($false))
        [IO.File]::Move($part,$Path)
    }finally{
        if([IO.File]::Exists($part)){[IO.File]::Delete($part)}
    }
}

function Import-TranslationControllerHash {
    if('TranslationControllerFile' -as [type]){return}
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Win32.SafeHandles;

public static class TranslationControllerFile {
    [StructLayout(LayoutKind.Sequential)]
    struct Metadata {
        public uint Attributes, CreatedLow, CreatedHigh, AccessLow, AccessHigh, WriteLow, WriteHigh;
        public uint VolumeSerial, SizeHigh, SizeLow, LinkCount, IndexHigh, IndexLow;
    }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern SafeFileHandle CreateFileW(string path,uint access,uint share,IntPtr security,
        uint disposition,uint flags,IntPtr template);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern uint GetFinalPathNameByHandleW(SafeFileHandle handle,StringBuilder result,uint length,uint flags);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle,out Metadata data);
    [DllImport("kernel32.dll")] static extern uint GetFileType(SafeFileHandle handle);

    public static string Sha256(string path) {
        if(!Path.IsPathFullyQualified(path) || path.StartsWith(@"\\",StringComparison.Ordinal))
            throw new ArgumentException("The installed fixture image must use a local absolute path");
        using(var file=CreateFileW(path,0x80000000,1,IntPtr.Zero,3,0x00200000,IntPtr.Zero)) {
            if(file.IsInvalid)throw new Win32Exception(Marshal.GetLastWin32Error(),"Open installed fixture payload");
            Metadata data;
            if(!GetFileInformationByHandle(file,out data))
                throw new Win32Exception(Marshal.GetLastWin32Error(),"Read installed fixture payload metadata");
            const uint Directory=0x10, Device=0x40, Reparse=0x400;
            if(GetFileType(file)!=1 || (data.Attributes & (Directory|Device|Reparse))!=0 ||
               data.LinkCount!=1 || data.SizeHigh!=0 || data.SizeLow==0 || data.SizeLow>64*1024*1024)
                throw new InvalidOperationException("Refusing a redirected or non-regular installed fixture payload");
            var resolved=new StringBuilder(32768);
            uint length=GetFinalPathNameByHandleW(file,resolved,(uint)resolved.Capacity,0);
            if(length==0 || length>=resolved.Capacity ||
               !String.Equals(resolved.ToString(),@"\\?\"+Path.GetFullPath(path),StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("The installed fixture payload resolved outside its expected path");
            using(var stream=new FileStream(file,FileAccess.Read))
                return Convert.ToHexString(SHA256.HashData(stream)).ToLowerInvariant();
        }
    }
}
'@
}

function Request-TranslationFence($Broker,[ValidateSet('arm','positive')][string]$Phase,$Guard,$Runtime,$RuntimeProcess,[string]$PrivateWeb) {
    if(!$Broker -or $Broker.nonce -cnotmatch '\A[0-9a-f]{32}\z' -or $Guard.HasExited -or $RuntimeProcess.HasExited){
        throw 'Translation fixture cannot request authority for an unverified private runtime'
    }
    $request=@{
        phase=$Phase;nonce=$Broker.nonce;guardPid=$Guard.Id;runtimePid=$RuntimeProcess.Id
        runtimeImage=[string]$Runtime.ExecutablePath;runtimeStarted=$Runtime.CreationDate.ToUniversalTime().Ticks
        privateWeb=$PrivateWeb
    }
    Write-TranslationBrokerRecord (Join-Path $Broker.result "$Phase-request.json") $request
    $permit=Join-Path $Broker.stage "$Phase-permit.json"
    $limit=[Diagnostics.Stopwatch]::StartNew()
    do{
        if($Guard.HasExited -or $RuntimeProcess.HasExited){throw 'Verified private runtime exited before egress authorization'}
        $reply=Read-TranslationBrokerRecord $permit
        if($reply){
            if($reply.nonce -cne $Broker.nonce -or $reply.phase -cne $Phase -or
               $reply.guardPid -ne $request.guardPid -or $reply.runtimePid -ne $request.runtimePid -or
               $reply.runtimeStarted -ne $request.runtimeStarted -or $reply.runtimeImage -cne $request.runtimeImage -or
               $reply.privateWeb -cne $request.privateWeb -or [long]$reply.expires -lt [DateTime]::UtcNow.Ticks){
                throw 'Translation fixture rejected a stale or mismatched egress authorization'
            }
            return
        }
        Start-Sleep -Milliseconds 80
    }while($limit.Elapsed.TotalSeconds -lt 35)
    throw 'Controller did not certify the private WebView egress fence; provider action withheld'
}
