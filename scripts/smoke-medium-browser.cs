// Test-only launcher: use Windows' real standard token for the same user and
// desktop session. No token mutation, accounts, ACLs or production app hooks.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;

public static class SmokeMediumBrowser {
    const uint QueryAndDuplicate=0x000a, PrimaryAccess=0x000b;
    const uint CreateSuspended=4, UnicodeEnvironment=0x400;
    const int TokenSessionId=12, TokenElevationType=18, TokenLinkedToken=19, TokenElevation=20, TokenIntegrityLevel=25;
    const int Full=2, Limited=3, MediumRid=0x2000;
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
    [DllImport("advapi32.dll",SetLastError=true)] static extern bool DuplicateTokenEx(
        IntPtr token,uint access,IntPtr attributes,int impersonationLevel,int type,out IntPtr result);
    [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
    [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr OpenProcess(uint access,bool inherit,uint pid);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool QueryFullProcessImageName(
        IntPtr process,uint flags,StringBuilder path,ref int length);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcess(
        string app,StringBuilder args,IntPtr processSecurity,IntPtr threadSecurity,bool inherit,uint flags,
        IntPtr environment,string cwd,ref StartupInfo startup,out ProcessInfo info);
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
    static int ReadTokenNumber(IntPtr token,int kind,string what) {
        var value=Marshal.AllocHGlobal(4);
        try {
            int used;
            if(!GetTokenInformation(token,kind,value,4,out used)||used!=4)throw Last(what);
            return Marshal.ReadInt32(value);
        } finally {Marshal.FreeHGlobal(value);}
    }
    static IntPtr ReadLinkedLimited(IntPtr source) {
        if(ReadTokenNumber(source,TokenElevationType,"Read current UAC token type")!=Full)
            throw new InvalidOperationException("Current user does not expose a full split-UAC token");
        var value=Marshal.AllocHGlobal(IntPtr.Size);
        try {
            int used;
            if(!GetTokenInformation(source,TokenLinkedToken,value,IntPtr.Size,out used)||used!=IntPtr.Size)
                throw Last("Query linked standard UAC token");
            var token=Marshal.ReadIntPtr(value);
            if(token==IntPtr.Zero)throw new InvalidOperationException("Windows returned no linked UAC token");
            try {
                if(ReadTokenNumber(token,TokenElevationType,"Read linked UAC token type")!=Limited)
                    throw new InvalidOperationException("Linked token is not UAC Limited");
                return token;
            } catch {CloseHandle(token);throw;}
        } finally {Marshal.FreeHGlobal(value);}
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
    public static bool IsStandardContext(int integrity,int elevated,bool admin,bool sameUser,bool sameSession) {
        return integrity==MediumRid && elevated==0 && !admin && sameUser && sameSession;
    }
    static void CheckStandardToken(IntPtr token,string expectedUser,int expectedSession) {
        int integrity=ReadIntegrity(token),elevated=ReadTokenNumber(token,TokenElevation,"Read fixture token elevation");
        bool sameSession=ReadTokenNumber(token,TokenSessionId,"Read fixture token session")==expectedSession;
        using(var identity=new WindowsIdentity(token)) {
            bool admin=new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
            bool sameUser=identity.User!=null && identity.User.Value==expectedUser;
            if(!IsStandardContext(integrity,elevated,admin,sameUser,sameSession))
                throw new InvalidOperationException("Fixture token refused: medium="+(integrity==MediumRid)+
                    ", elevated="+(elevated!=0)+", administrator="+admin+", sameUser="+sameUser+", sameSession="+sameSession);
        }
    }
    static void CheckMedium(IntPtr process,string expectedUser,int expectedSession) {
        IntPtr token;
        if(!OpenProcessToken(process,QueryAndDuplicate,out token))throw Last("Open actual fixture process token");
        try {CheckStandardToken(token,expectedUser,expectedSession);}
        finally {CloseHandle(token);}
    }
    static IntPtr DuplicateVerifiedStandard(IntPtr candidate,string user,int session) {
        CheckStandardToken(candidate,user,session);
        IntPtr duplicate;
        if(!DuplicateTokenEx(candidate,PrimaryAccess,IntPtr.Zero,2,1,out duplicate))
            throw Last("Duplicate verified standard primary token");
        try {CheckStandardToken(duplicate,user,session);return duplicate;}
        catch {CloseHandle(duplicate);throw;}
    }
    static IntPtr DesktopShellToken(string user,int session) {
        var window=GetShellWindow();uint pid;
        if(window==IntPtr.Zero || GetWindowThreadProcessId(window,out pid)==0 || pid==0)
            throw new InvalidOperationException("This fixture session has no interactive Explorer shell");
        var process=OpenProcess(0x1000,false,pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if(process==IntPtr.Zero)throw Last("Read fixture Explorer shell identity");
        IntPtr token=IntPtr.Zero;
        try {
            int length=32768;var path=new StringBuilder(length);
            if(!QueryFullProcessImageName(process,0,path,ref length))throw Last("Identify fixture desktop shell");
            string expected=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe");
            if(!String.Equals(path.ToString(),expected,StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("Interactive shell is not Windows Explorer");
            if(!OpenProcessToken(process,QueryAndDuplicate,out token))throw Last("Open fixture Explorer token");
            return DuplicateVerifiedStandard(token,user,session);
        } finally {if(token!=IntPtr.Zero)CloseHandle(token);CloseHandle(process);}
    }
    static IntPtr SelectStandardPrimary(IntPtr current,string user,int session,out string source) {
        try {CheckStandardToken(current,user,session);source="current standard user";return IntPtr.Zero;}
        catch(InvalidOperationException) {}
        IntPtr linked=IntPtr.Zero;string linkedError;
        try {
            linked=ReadLinkedLimited(current);
            var standard=DuplicateVerifiedStandard(linked,user,session);
            source="Windows UAC-linked Limited";
            return standard;
        } catch(Exception e) when(e is InvalidOperationException || e is Win32Exception) {
            linkedError=e.Message;
        } finally {if(linked!=IntPtr.Zero)CloseHandle(linked);}
        try {
            var standard=DesktopShellToken(user,session);
            source="verified same-user Windows Explorer";
            return standard;
        } catch(Exception e) when(e is InvalidOperationException || e is Win32Exception) {
            throw new InvalidOperationException("No real standard token available; refusing to start the fixture. Linked token: "+
                linkedError+"; desktop token: "+e.Message,e);
        }
    }
    public static void AssertMedium(Process child) {
        int session=Process.GetCurrentProcess().SessionId;
        using(var identity=WindowsIdentity.GetCurrent())CheckMedium(child.Handle,identity.User.Value,session);
        if(child.SessionId!=session)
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
        // Forward only this literal switch, never an arbitrary diagnostics value.
        if(Environment.GetEnvironmentVariable("NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS")=="1")
            items.Add("NOIVARD_FIXTURE_CONTEXT_DIAGNOSTICS","1");
        var b=new StringBuilder();
        foreach(var item in items)b.Append(item.Key).Append('=').Append(item.Value).Append('\0');
        return b.Append('\0').ToString();
    }
    public static Process StartStandard(string exe,string[] args) {
        if(!OperatingSystem.IsWindows() || !Environment.UserInteractive ||
            Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
            Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted" ||
            String.IsNullOrEmpty(Environment.GetEnvironmentVariable("RUNNER_TEMP")))
            throw new InvalidOperationException("Standard fixture launch requires a disposable interactive GitHub-hosted Windows runner");
        string expected=Path.GetFullPath(Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs","NOIVARD Browser","NOIVARD.exe"));
        if(!String.Equals(Path.GetFullPath(exe),expected,StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException("Standard fixture launch requires the ordinary installed executable");
        IntPtr primary=IntPtr.Zero,token=IntPtr.Zero,environment=IntPtr.Zero;
        var pi=new ProcessInfo();Process child=null;bool resumed=false;
        try {
            string user;
            using(var identity=WindowsIdentity.GetCurrent())user=identity.User.Value;
            int session=Process.GetCurrentProcess().SessionId;
            if(!OpenProcessToken(GetCurrentProcess(),QueryAndDuplicate,out primary))throw Last("Open current test runner token");
            string source;
            token=SelectStandardPrimary(primary,user,session,out source);
            var command=new StringBuilder(Quote(exe));
            foreach(string arg in args)command.Append(' ').Append(Quote(arg));
            string cwd=Path.GetDirectoryName(exe);
            environment=Marshal.StringToHGlobalUni(FixtureEnvironment());
            var si=new StartupInfo{size=(uint)Marshal.SizeOf(typeof(StartupInfo)),desktop=@"winsta0\default"};
            uint flags=CreateSuspended|UnicodeEnvironment;
            if(token==IntPtr.Zero) {
                if(!CreateProcess(exe,command,IntPtr.Zero,IntPtr.Zero,false,flags,environment,cwd,ref si,out pi))
                    throw Last("Create suspended already-standard NOIVARD fixture");
            } else if(!CreateProcessWithTokenW(token,0,exe,new StringBuilder(command.ToString()),flags,
                environment,cwd,ref si,out pi)) {
                int error=Marshal.GetLastWin32Error();
                if(error!=1314)throw new Win32Exception(error,"Create suspended standard NOIVARD fixture (Win32 "+error+")");
                if(!CreateProcessAsUser(token,exe,command,IntPtr.Zero,IntPtr.Zero,false,flags,environment,cwd,ref si,out pi))
                    throw Last("Create suspended standard NOIVARD fixture (user API)");
            }
            CheckMedium(pi.process,user,session);
            child=Process.GetProcessById(pi.pid);
            if(child.SessionId!=session)
                throw new InvalidOperationException("Standard browser did not inherit the test desktop session");
            // A PID-only Process cannot read ExitCode after exit. Retain the
            // verified child while it is still suspended and pi.process is open.
            if(child.SafeHandle.IsInvalid)
                throw new InvalidOperationException("Could not retain the verified fixture browser handle");
            if(ResumeThread(pi.thread)!=1)throw Last("Resume verified Medium NOIVARD fixture");
            resumed=true;
            Console.WriteLine("Verified exact Medium, non-elevated fixture browser via "+source);
            return child;
        } finally {
            if(!resumed){if(pi.process!=IntPtr.Zero)TerminateProcess(pi.process,1);if(child!=null)child.Dispose();}
            if(pi.thread!=IntPtr.Zero)CloseHandle(pi.thread);
            if(pi.process!=IntPtr.Zero)CloseHandle(pi.process);
            if(environment!=IntPtr.Zero)Marshal.FreeHGlobal(environment);
            if(token!=IntPtr.Zero)CloseHandle(token);
            if(primary!=IntPtr.Zero)CloseHandle(primary);
        }
    }
}
