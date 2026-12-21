// Hosted fixture launcher only. No browser or desktop-policy changes.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security;
using System.Security.Principal;
using System.Text;
using Microsoft.Win32.SafeHandles;

public static class SmokeStandardUser {
    const uint QueryAndDuplicate=0x000a, QueryAndTerminateAndWait=0x00101001;
    const uint LogonWithProfile=1, CreateSuspended=4, CreateNoWindow=0x08000000;
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    struct Startup {
        public uint size;
        public string reserved,desktop,title;
        public uint x,y,width,height,cx,cy,fill,flags;
        public ushort show,reservedSize;
        public IntPtr reservedBytes,stdin,stdout,stderr;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Child { public IntPtr process,thread; public int pid,tid; }
    [DllImport("advapi32.dll",CharSet=CharSet.Unicode,ExactSpelling=true,SetLastError=true)]
    static extern bool CreateProcessWithLogonW(string user,string domain,IntPtr password,uint logonFlags,string app,
        StringBuilder command,uint creationFlags,IntPtr environment,string cwd,ref Startup info,out Child child);
    [DllImport("advapi32.dll",SetLastError=true)]
    static extern bool OpenProcessToken(IntPtr process,uint access,out IntPtr token);
    [DllImport("advapi32.dll",SetLastError=true)]
    static extern bool GetTokenInformation(IntPtr token,int type,IntPtr buffer,int length,out int used);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid,uint index);
    [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr OpenProcess(uint access,bool inherit,int pid);
    [DllImport("kernel32.dll",SetLastError=true)] static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll",SetLastError=true)] static extern bool TerminateProcess(IntPtr process,uint code);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr handle,uint timeout);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll",EntryPoint="WaitForSingleObject",SetLastError=true)]
    static extern uint WaitWorker(SafeProcessHandle handle,uint timeout);
    [DllImport("kernel32.dll",EntryPoint="TerminateProcess",SetLastError=true)]
    static extern bool TerminateWorker(SafeProcessHandle handle,uint code);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool GetExitCodeProcess(SafeProcessHandle handle,out uint result);

    public sealed class VerifiedWorker : IDisposable {
        // Own the original CreateProcessWithLogonW handle through wait and status
        // retrieval. A PID-only Process can lose exit state or refer to a reused PID.
        readonly SafeProcessHandle process;
        public int Id {get;}
        internal VerifiedWorker(SafeProcessHandle process,int id) {this.process=process;Id=id;}
        public bool WaitForExit(int milliseconds) {
            if(milliseconds<0)throw new ArgumentOutOfRangeException(nameof(milliseconds));
            var state=WaitWorker(process,(uint)milliseconds);
            if(state==0)return true;
            if(state==258)return false; // WAIT_TIMEOUT
            throw Error("Wait on the verified smoke worker");
        }
        public uint ReadExitCode() {
            // An explicit method deliberately lets PowerShell propagate a native
            // status error; PS can silently turn property getter exceptions into null.
            if(!WaitForExit(0))throw new InvalidOperationException("Verified smoke worker is still running");
            uint code;
            if(!GetExitCodeProcess(process,out code))throw Error("Read the verified smoke worker exit code");
            return code;
        }
        public void Kill() {
            if(WaitForExit(0))return;
            if(!TerminateWorker(process,1)) {
                var error=Error("Stop the verified smoke worker");
                if(!WaitForExit(0))throw error;
            }
        }
        public void Dispose() {process.Dispose();}
    }


    const uint FileRead=0x80000000, FileReadAttributes=0x80, FileListDirectory=1, ShareRead=1, ShareWrite=2;
    const uint OpenExisting=3, OpenReparse=0x00200000, DirectoryAccess=0x02000000;
    const uint DirectoryAttribute=0x10, DeviceAttribute=0x40, ReparseAttribute=0x400, DiskType=1;
    [StructLayout(LayoutKind.Sequential)]
    struct EvidenceInfo {
        public uint attributes,createdLow,createdHigh,accessLow,accessHigh,writeLow,writeHigh;
        public uint serial,sizeHigh,sizeLow,linkCount,indexHigh,indexLow;
    }
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,ExactSpelling=true,SetLastError=true)]
    static extern SafeFileHandle CreateFileW(string name,uint access,uint share,IntPtr security,
        uint disposition,uint flags,IntPtr template);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle,out EvidenceInfo info);
    [DllImport("kernel32.dll")] static extern uint GetFileType(SafeFileHandle handle);

    // Pin both the controller-owned staging root and the evidence subdirectory
    // before starting a worker. No share-delete means no rename/replacement while
    // the non-elevated worker runs, even if its staging ancestor is Public.
    public static SafeFileHandle PinEvidenceDirectory(string directory) {
        if(!Path.IsPathFullyQualified(directory))
            throw new ArgumentException("Evidence directory must be explicit");
        var h=CreateFileW(directory,FileReadAttributes|FileListDirectory,ShareRead|ShareWrite,IntPtr.Zero,
            OpenExisting,OpenReparse|DirectoryAccess,IntPtr.Zero);
        if(h.IsInvalid) {
            var e=Error("Open fixed fixture directory");
            h.Dispose();
            throw e;
        }
        try {
            EvidenceInfo info;
            if(!GetFileInformationByHandle(h,out info))throw Error("Check fixed fixture directory");
            if((info.attributes & (ReparseAttribute|DeviceAttribute|DirectoryAttribute))!=DirectoryAttribute ||
               GetFileType(h)!=DiskType)throw new InvalidOperationException("Unsafe fixture evidence directory");
            return h;
        } catch {h.Dispose();throw;}
    }
    public static bool IsRegularEvidence(uint attributes,uint type,uint links,ulong length,int limit) {
        return type==DiskType && (attributes & (ReparseAttribute|DeviceAttribute|DirectoryAttribute))==0 &&
            links==1 && limit>0 && limit<=65536 && length<=(ulong)limit;
    }
    public static string ReadEvidence(string directory,string leaf,int maxBytes) {
        if(leaf==null || !System.Text.RegularExpressions.Regex.IsMatch(leaf,@"\A[a-z0-9][a-z0-9-]{0,50}\.(?:txt|json)\z") ||
           maxBytes<1 || maxBytes>65536)
            throw new ArgumentException("Invariant fixture evidence name and bounded read required");
        using(var dir=PinEvidenceDirectory(directory))
        using(var file=CreateFileW(Path.Combine(directory,leaf),FileRead,ShareRead,IntPtr.Zero,
                 OpenExisting,OpenReparse,IntPtr.Zero)) {
            if(file.IsInvalid) {
                int error=Marshal.GetLastWin32Error();
                if(error==2)return null; // Only a missing leaf under a held, proven directory.
                throw new Win32Exception(error,"Fixture evidence open refused (Win32 "+error+")");
            }
            EvidenceInfo info;
            if(!GetFileInformationByHandle(file,out info))throw Error("Check opened fixture evidence");
            ulong length=((ulong)info.sizeHigh<<32)|info.sizeLow;
            if(!IsRegularEvidence(info.attributes,GetFileType(file),info.linkCount,length,maxBytes))
                throw new InvalidOperationException("Non-regular, hard-linked or oversized fixture evidence refused");
            var bytes=new byte[(int)length];
            using(var stream=new FileStream(file,FileAccess.Read,4096,false)) {
                stream.ReadExactly(bytes,0,bytes.Length);
                if(stream.ReadByte()!=-1 || !GetFileInformationByHandle(file,out info) ||
                   !IsRegularEvidence(info.attributes,GetFileType(file),info.linkCount,
                       ((ulong)info.sizeHigh<<32)|info.sizeLow,maxBytes) ||
                   (((ulong)info.sizeHigh<<32)|info.sizeLow)!=length)
                    throw new InvalidOperationException("Fixture evidence changed while held");
            }
            // Fail closed on invalid bytes. Strip at most one legitimate UTF-8 BOM.
            int offset=bytes.Length>=3 && bytes[0]==239 && bytes[1]==187 && bytes[2]==191?3:0;
            return new UTF8Encoding(false,true).GetString(bytes,offset,bytes.Length-offset);
        }
    }
    static Exception Error(string what) {
        int error=Marshal.GetLastWin32Error();
        return new Win32Exception(error,what+" (Win32 "+error+")");
    }
    static int Number(IntPtr token,int field) {
        var v=Marshal.AllocHGlobal(4);
        try {
            int used;
            if(!GetTokenInformation(token,field,v,4,out used)||used!=4) throw Error("Read smoke worker token");
            return Marshal.ReadInt32(v);
        } finally {Marshal.FreeHGlobal(v);}
    }
    static int Integrity(IntPtr token) {
        int length;
        GetTokenInformation(token,25,IntPtr.Zero,0,out length);
        if(length<IntPtr.Size||length>4096)throw Error("Size smoke worker integrity");
        var v=Marshal.AllocHGlobal(length);
        try {
            if(!GetTokenInformation(token,25,v,length,out length))throw Error("Read smoke worker integrity");
            var sid=Marshal.ReadIntPtr(v);
            var parts=Marshal.ReadByte(GetSidSubAuthorityCount(sid));
            if(parts<1)throw new InvalidOperationException("Smoke worker integrity SID invalid");
            return Marshal.ReadInt32(GetSidSubAuthority(sid,(uint)(parts-1)));
        } finally {Marshal.FreeHGlobal(v);}
    }
    public static bool IsStandard(int integrity,int elevated,bool admin,bool intendedUser,bool expectedSession) {
        return integrity==0x2000 && elevated==0 && !admin && intendedUser && expectedSession;
    }
    static void VerifyStandard(IntPtr process,string sid,int session) {
        IntPtr token;
        if(!OpenProcessToken(process,QueryAndDuplicate,out token))throw Error("Open smoke worker token");
        try {
            var i=Integrity(token);var e=Number(token,20);var sameSession=Number(token,12)==session;
            using(var id=new WindowsIdentity(token)) {
                bool admin=new WindowsPrincipal(id).IsInRole(WindowsBuiltInRole.Administrator);
                bool intended=id.User!=null && id.User.Value==sid;
                if(!IsStandard(i,e,admin,intended,sameSession))
                    throw new InvalidOperationException("Worker token refused: medium="+(i==0x2000)+", elevated="+(e!=0)+
                        ", administrator="+admin+", intendedSid="+intended+", sameSession="+sameSession);
            }
        } finally {CloseHandle(token);}
    }
    public static void AssertCurrent(string sid,int session) {
        using(var current=Process.GetCurrentProcess())VerifyStandard(current.Handle,sid,session);
    }
    public static string ShortCommand(string engine,string script) {
        // Full paths, no embedded script, value interpolation or console handles.
        if(!Path.IsPathFullyQualified(engine)||!Path.IsPathFullyQualified(script)||
            engine.IndexOfAny(new[]{'"','\r','\n','\0'})>=0||script.IndexOfAny(new[]{'"','\r','\n','\0'})>=0)
            throw new ArgumentException("Expected explicit local fixture paths");
        string command="\""+engine+"\" -NoLogo -NoProfile -NonInteractive -STA -File \""+script+"\"";
        if(command.Length>=1024)throw new ArgumentException("Native logon command exceeds the supported limit");
        return command;
    }
    static void GuardController() {
        if(!OperatingSystem.IsWindows() || !Environment.UserInteractive ||
            Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
            Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted" ||
            Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="ABambony/noivard-browser")
            throw new InvalidOperationException("Only the disposable interactive NOIVARD hosted runner may create a smoke worker");
    }
    public static VerifiedWorker Launch(string account,string sid,SecureString secret,string engine,string script) {
        GuardController();
        if(!System.Text.RegularExpressions.Regex.IsMatch(account,@"\Anvsmk[a-f0-9]{12}\z"))
            throw new ArgumentException("Expected the temporary fixture account");
        int session;
        using(var self=Process.GetCurrentProcess())session=self.SessionId;
        if(session==0)throw new InvalidOperationException("Smoke runner is not in an interactive session");
        var command=new StringBuilder(ShortCommand(engine,script));
        var startup=new Startup{size=(uint)Marshal.SizeOf<Startup>()};
        // Same profile/desktop creation as the tested short -File runner probe.
        // NULL environment lets Windows build it for the new account. No Actions
        // variables or elevated stdin/stdout handles are inherited from us.
        Child child;
        var password=Marshal.SecureStringToGlobalAllocUnicode(secret);
        try {
            if(!CreateProcessWithLogonW(account,Environment.MachineName,password,LogonWithProfile,
                 engine,command,CreateNoWindow|CreateSuspended,IntPtr.Zero,Path.GetDirectoryName(script),ref startup,out child))
                throw Error("Create suspended fixture worker");
        } finally {Marshal.ZeroFreeGlobalAllocUnicode(password);}
        SafeProcessHandle process=null;
        bool handedOff=false;
        try {
            process=new SafeProcessHandle(child.process,true);
            VerifyStandard(child.process,sid,session);
            var worker=new VerifiedWorker(process,child.pid);
            if(ResumeThread(child.thread)!=1)throw Error("Resume verified fixture worker");
            handedOff=true;
            return worker;
        } finally {
            try {
                if(!handedOff) {
                    try {if(TerminateProcess(child.process,1))WaitForSingleObject(child.process,5000);}
                    finally {if(process!=null)process.Dispose();else CloseHandle(child.process);}
                }
            } finally {CloseHandle(child.thread);}
        }
    }
    public static int StopAccountProcesses(string sid) {
        GuardController();
        using(var caller=WindowsIdentity.GetCurrent())
            if(caller.User==null||caller.User.Value==sid||!sid.StartsWith("S-1-5-21-",StringComparison.Ordinal))
                throw new ArgumentException("Cleanup requires the generated local-account SID, not the controller");
        int stopped=0;
        foreach(var item in Process.GetProcesses())using(item) {
            IntPtr handle=OpenProcess(QueryAndTerminateAndWait,false,item.Id);
            if(handle==IntPtr.Zero)continue;
            try {
                IntPtr token;
                if(!OpenProcessToken(handle,QueryAndDuplicate,out token))continue;
                try {
                    using(var identity=new WindowsIdentity(token))
                        if(identity.User==null||identity.User.Value!=sid)continue;
                    // Terminate on the same held handle whose SID was checked,
                    // never on a PID that may have been reused in the interim.
                    if(TerminateProcess(handle,1) && WaitForSingleObject(handle,3000)==0)++stopped;
                } finally {CloseHandle(token);}
            } finally {CloseHandle(handle);}
        }
        return stopped;
    }
}
