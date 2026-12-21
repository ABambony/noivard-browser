// Test-only launcher: lower the current interactive user's privileges. No
// account switching, rights grants, registry changes, or production app hooks.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;

public static class SmokeMediumBrowser {
    const uint QueryAndDuplicate=0x000a, RestrictAccess=0x008b, DisableMaxPrivilege=1;
    const uint CreateSuspended=4, UnicodeEnvironment=0x400;
    const int TokenElevation=20, TokenIntegrityLevel=25, MediumRid=0x2000;
    [StructLayout(LayoutKind.Sequential)] struct SidLabel { public IntPtr sid; public uint attributes; }
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct StartupInfo {
        public uint size;
        public string reserved,desktop,title;
        public uint x,y,xsize,ysize,xchars,ychars,fill,flags;
        public ushort show,reservedSize;
        public IntPtr reservedBytes,stdin,stdout,stderr;
    }
    [StructLayout(LayoutKind.Sequential)] struct ProcessInfo {
        public IntPtr process,thread;
        public int pid,tid;
    }
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll",SetLastError=true)] static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr process,uint code);
    [DllImport("advapi32.dll",SetLastError=true)] static extern bool OpenProcessToken(IntPtr process,uint access,out IntPtr token);
    [DllImport("advapi32.dll",SetLastError=true)] static extern bool CreateRestrictedToken(
        IntPtr token,uint flags,uint denyCount,ref SidLabel deny,uint deleteCount,IntPtr deletePrivileges,
        uint restrictCount,IntPtr restrictSids,out IntPtr result);
    [DllImport("advapi32.dll",SetLastError=true)] static extern bool SetTokenInformation(IntPtr token,int kind,IntPtr data,int length);
    [DllImport("advapi32.dll",SetLastError=true)] static extern bool GetTokenInformation(IntPtr token,int kind,IntPtr data,int length,out int used);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
    [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid,uint index);
    [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessAsUser(
        IntPtr token,string app,StringBuilder args,IntPtr processSecurity,IntPtr threadSecurity,bool inherit,
        uint flags,IntPtr environment,string cwd,ref StartupInfo startup,out ProcessInfo info);
    [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true,ExactSpelling=true)] static extern bool CreateProcessWithTokenW(
        IntPtr token,uint logon,string app,StringBuilder args,uint flags,IntPtr environment,
        string cwd,ref StartupInfo startup,out ProcessInfo info);

    static Exception Last(string what) { int error=Marshal.GetLastWin32Error();return new Win32Exception(error,what+" (Win32 "+error+")"); }
    static byte[] SidBytes(string name) {
        var sid=new SecurityIdentifier(name);
        var bytes=new byte[sid.BinaryLength];sid.GetBinaryForm(bytes,0);return bytes;
    }
    static void LowerIntegrity(IntPtr token) {
        byte[] medium=SidBytes("S-1-16-8192");
        int head=Marshal.SizeOf(typeof(SidLabel)),length=head+medium.Length;
        var data=Marshal.AllocHGlobal(length);
        try {
            var sid=IntPtr.Add(data,head);
            Marshal.Copy(medium,0,sid,medium.Length);
            Marshal.StructureToPtr(new SidLabel{sid=sid,attributes=0x20},data,false); // SE_GROUP_INTEGRITY
            if(!SetTokenInformation(token,TokenIntegrityLevel,data,length))throw Last("Lower fixture token to Medium");
        } finally {Marshal.FreeHGlobal(data);}
    }
    static int ReadElevation(IntPtr token) {
        var value=Marshal.AllocHGlobal(4);
        try {int used;if(!GetTokenInformation(token,TokenElevation,value,4,out used)||used!=4)throw Last("Read fixture token elevation");
            return Marshal.ReadInt32(value);}
        finally {Marshal.FreeHGlobal(value);}
    }
    static int ReadIntegrity(IntPtr token) {
        int length;
        GetTokenInformation(token,TokenIntegrityLevel,IntPtr.Zero,0,out length);
        if(length<Marshal.SizeOf(typeof(SidLabel)) || length>4096)throw Last("Size fixture token integrity");
        var data=Marshal.AllocHGlobal(length);
        try {
            if(!GetTokenInformation(token,TokenIntegrityLevel,data,length,out length))throw Last("Read fixture token integrity");
            var sid=Marshal.ReadIntPtr(data);
            int count=Marshal.ReadByte(GetSidSubAuthorityCount(sid));
            if(count<1)throw new InvalidOperationException("Fixture token integrity SID is empty");
            return Marshal.ReadInt32(GetSidSubAuthority(sid,(uint)(count-1)));
        } finally {Marshal.FreeHGlobal(data);}
    }
    static void CheckMedium(IntPtr process,string expectedUser) {
        IntPtr token;
        if(!OpenProcessToken(process,QueryAndDuplicate,out token))throw Last("Open actual fixture process token");
        try {
            int integrity=ReadIntegrity(token),elevated=ReadElevation(token);
            using(var identity=new WindowsIdentity(token)) {
                bool admin=new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
                if(integrity!=MediumRid || elevated!=0 || admin || identity.User.Value!=expectedUser)
                    throw new InvalidOperationException("Fixture token refused: medium="+(integrity==MediumRid)+
                        ", elevated="+(elevated!=0)+", administrator="+admin+", sameUser="+(identity.User.Value==expectedUser));
            }
        } finally {CloseHandle(token);}
    }
    public static void AssertMedium(Process child) {
        using(var identity=WindowsIdentity.GetCurrent())CheckMedium(child.Handle,identity.User.Value);
        if(child.SessionId!=Process.GetCurrentProcess().SessionId)
            throw new InvalidOperationException("Fixture browser is not in the current interactive session");
    }
    public static string Quote(string value) {
        var b=new StringBuilder().Append('"');int run=0;
        foreach(char ch in value) {
            if(ch=='\\') {++run;continue;}
            if(ch=='"')b.Append('\\',run*2+1);
            else b.Append('\\',run);
            b.Append(ch);run=0;
        }
        return b.Append('\\',run*2).Append('"').ToString();
    }
    public static string FixtureEnvironment() {
        // Never pass the Actions environment wholesale (it can contain secrets).
        var names=new[]{"SystemRoot","SystemDrive","WINDIR","PATH","USERPROFILE","LOCALAPPDATA","APPDATA",
            "USERNAME","USERDOMAIN","COMPUTERNAME","TEMP","TMP","ProgramData","ProgramFiles","ProgramFiles(x86)",
            "PROCESSOR_ARCHITECTURE","NUMBER_OF_PROCESSORS","WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS","WEBVIEW2_USER_DATA_FOLDER"};
        var items=new SortedDictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        foreach(string name in names) {
            string value=Environment.GetEnvironmentVariable(name);
            if(!String.IsNullOrEmpty(value))items.Add(name,value);
        }
        var b=new StringBuilder();
        foreach(var item in items)b.Append(item.Key).Append('=').Append(item.Value).Append('\0');
        return b.Append('\0').ToString();
    }
    public static Process StartRestricted(string exe,string[] args) {
        if(!OperatingSystem.IsWindows() || !Environment.UserInteractive ||
            Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
            Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted" ||
            String.IsNullOrEmpty(Environment.GetEnvironmentVariable("RUNNER_TEMP")))
            throw new InvalidOperationException("Restricted fixture launch requires a disposable interactive GitHub-hosted Windows runner");
        string expected=Path.GetFullPath(Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs","NOIVARD Browser","NOIVARD.exe"));
        if(!String.Equals(Path.GetFullPath(exe),expected,StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException("Restricted fixture launch requires the ordinary installed executable");
        IntPtr primary=IntPtr.Zero,token=IntPtr.Zero,denyData=IntPtr.Zero,environment=IntPtr.Zero;
        var pi=new ProcessInfo();Process child=null;bool resumed=false;
        try {
            if(!OpenProcessToken(GetCurrentProcess(),RestrictAccess,out primary))throw Last("Open test runner token for restriction");
            byte[] deny=SidBytes("S-1-5-32-544"); // Administrators -> deny-only
            denyData=Marshal.AllocHGlobal(deny.Length);Marshal.Copy(deny,0,denyData,deny.Length);
            var label=new SidLabel{sid=denyData};
            if(!CreateRestrictedToken(primary,DisableMaxPrivilege,1,ref label,0,IntPtr.Zero,0,IntPtr.Zero,out token))
                throw Last("Restrict test runner token");
            LowerIntegrity(token);
            var command=new StringBuilder(Quote(exe));
            foreach(string arg in args)command.Append(' ').Append(Quote(arg));
            string cwd=Path.GetDirectoryName(exe);
            environment=Marshal.StringToHGlobalUni(FixtureEnvironment());
            var si=new StartupInfo{size=(uint)Marshal.SizeOf(typeof(StartupInfo)),desktop=@"winsta0\default"};
            uint flags=CreateSuspended|UnicodeEnvironment;
            if(!CreateProcessAsUser(token,exe,new StringBuilder(command.ToString()),IntPtr.Zero,IntPtr.Zero,false,
                flags,environment,cwd,ref si,out pi)) {
                int error=Marshal.GetLastWin32Error();
                // Some hosted tokens lack SeIncreaseQuota for CreateProcessAsUser.
                // The alternate API receives the very same restricted token.
                if(error!=1314)throw new Win32Exception(error,"Create suspended restricted NOIVARD fixture (Win32 "+error+")");
                if(!CreateProcessWithTokenW(token,0,exe,new StringBuilder(command.ToString()),flags,
                    environment,cwd,ref si,out pi))throw Last("Create suspended restricted NOIVARD fixture (token API)");
            }
            using(var identity=WindowsIdentity.GetCurrent())CheckMedium(pi.process,identity.User.Value);
            child=Process.GetProcessById(pi.pid);
            if(child.SessionId!=Process.GetCurrentProcess().SessionId)
                throw new InvalidOperationException("Restricted browser did not inherit the test desktop session");
            if(ResumeThread(pi.thread)!=1)throw Last("Resume verified Medium NOIVARD fixture");
            resumed=true;
            return child;
        } finally {
            if(!resumed){if(pi.process!=IntPtr.Zero)TerminateProcess(pi.process,1);if(child!=null)child.Dispose();}
            if(pi.thread!=IntPtr.Zero)CloseHandle(pi.thread);
            if(pi.process!=IntPtr.Zero)CloseHandle(pi.process);
            if(environment!=IntPtr.Zero)Marshal.FreeHGlobal(environment);
            if(denyData!=IntPtr.Zero)Marshal.FreeHGlobal(denyData);
            if(token!=IntPtr.Zero)CloseHandle(token);
            if(primary!=IntPtr.Zero)CloseHandle(primary);
        }
    }
}
