// Hosted fixture launcher only. No browser or desktop-policy changes.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security;
using System.Security.Principal;
using System.Text;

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
    public static Process Launch(string account,string sid,SecureString secret,string engine,string script) {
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
        Process result=null;
        bool running=false;
        try {
            VerifyStandard(child.process,sid,session);
            result=Process.GetProcessById(child.pid);
            if(ResumeThread(child.thread)!=1)throw Error("Resume verified fixture worker");
            running=true;
            return result;
        } finally {
            if(!running) {
                if(result!=null)result.Dispose();
                if(TerminateProcess(child.process,1))WaitForSingleObject(child.process,5000);
            }
            CloseHandle(child.thread);CloseHandle(child.process);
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
