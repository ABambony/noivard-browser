using System;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public sealed class ImportTripwire : IDisposable {
    readonly TcpListener listener = new TcpListener(IPAddress.Loopback, 0);
    readonly Thread thread;
    readonly object gate = new object();
    int attempts,completed;
    readonly int[] categories=new int[10];
    int runtimeOwners,otherOwners,unseenOwners;
    string attestedRuntimeImage;
    bool preOrdinary=true,preOverflow;
    int privatePid,confirmedBackground;
    IntPtr privateHandle;
    int ordinaryWorkerPid,ordinarySmartNav;
    IntPtr ordinaryWorkerHandle;
    readonly SortedDictionary<string,int> preDetails=new SortedDictionary<string,int>(StringComparer.Ordinal);
    readonly bool readTranslationProbe;
    volatile bool stopped;
    public string Url { get; private set; }
    public int Attempts { get { return Volatile.Read(ref attempts); } }
    public int TranslationCanaries { get { lock(gate) return categories[0]; } }
    public int TranslationFencedCanaries { get { lock(gate) return categories[1]; } }
    public int TranslationProviders { get { lock(gate) return categories[3]; } } // Existing exact DeepL positive counter.

    public sealed class ProbeCounts {
        public readonly int Accepted,Completed,Canary,FencedCanary,Google,DeepL,Yandex,
            Empty,Idle,OtherConnect,OtherRequest,Invalid,RuntimeOwner,OtherOwner,UnseenOwner,SmartNav;
        internal ProbeCounts(int attempts,int complete,int[] kinds,int runtime,int other,int unseen,int smartNav) {
            Accepted=attempts;Completed=complete;Canary=kinds[0];FencedCanary=kinds[1];
            Google=kinds[2];DeepL=kinds[3];Yandex=kinds[4];Empty=kinds[5];Idle=kinds[6];
            OtherConnect=kinds[7];OtherRequest=kinds[8];Invalid=kinds[9];
            RuntimeOwner=runtime;OtherOwner=other;UnseenOwner=unseen;SmartNav=smartNav;
        }
        public int Pending { get {return Accepted-Completed;} }
        public int Providers { get {return Google+DeepL+Yandex;} }
        public int OtherData { get {return OtherConnect+OtherRequest+Invalid;} }
        // SmartNav is a tightly proved subset of raw OtherConnect, never of
        // provider/HTTP/invalid counts. Keep both raw and effective accounting.
        public int UnclassifiedData { get {return OtherData-SmartNav;} }
        static int N(int n) {return Math.Min(999,Math.Max(0,n));}
        public string Delta(ProbeCounts before) {
            // Only bounded numeric categories, never a raw request, PID, address, or image path.
            return "a"+N(Accepted-before.Accepted)+"-g"+N(Google-before.Google)+
                "-d"+N(DeepL-before.DeepL)+"-y"+N(Yandex-before.Yandex)+
                "-c"+N(Canary-before.Canary)+"-f"+N(FencedCanary-before.FencedCanary)+
                "-e"+N(Empty-before.Empty)+"-i"+N(Idle-before.Idle)+
                "-x"+N(OtherConnect-before.OtherConnect)+"-h"+N(OtherRequest-before.OtherRequest)+
                "-v"+N(Invalid-before.Invalid)+"-r"+N(RuntimeOwner-before.RuntimeOwner)+
                "-o"+N(OtherOwner-before.OtherOwner)+"-u"+N(UnseenOwner-before.UnseenOwner)+"-p"+N(Pending)+
                "-s"+N(SmartNav-before.SmartNav);
        }
    }
    public static ProbeCounts EmptyTranslationSnapshot() {return new ProbeCounts(0,0,new int[10],0,0,0,0);}
    public ProbeCounts TranslationSnapshot() {
        lock(gate) return new ProbeCounts(attempts,completed,categories,runtimeOwners,otherOwners,unseenOwners,ordinarySmartNav);
    }
    // Exact Microsoft-published hostnames, never a suffix/wildcard exception:
    // learn.microsoft.com/deployedge/microsoft-edge-security-endpoints
    // learn.microsoft.com/windows/privacy/manage-windows-11-endpoints
    static readonly string[] DocumentedHosts={
        "config.edge.skype.com","msedge.api.cdp.microsoft.com","edge.microsoft.com",
        "ping-edge.smartscreen.microsoft.com","nav-edge.smartscreen.microsoft.com",
        "data-edge.smartscreen.microsoft.com","checkappexec.microsoft.com"
    };
    static readonly string[] HostTags={"config","update","edge","smart-ping","smart-nav","smart-data","smart-app"};

    static string CanonicalHttpsHost(string authority) {
        if(authority.Length<7 || authority.Length>124 || !authority.EndsWith(":443",StringComparison.Ordinal))return null;
        var host=authority.Substring(0,authority.Length-4).ToLowerInvariant();
        string[] labels=host.Split('.');
        if(labels.Length<2 || labels[labels.Length-1].Length<2 ||
           labels[labels.Length-1][0]<'a' || labels[labels.Length-1][0]>'z')return null;
        foreach(string part in labels){
            if(part.Length<1 || part.Length>63 || part[0]=='-' || part[part.Length-1]=='-')return null;
            foreach(char ch in part)
                if(!(ch>='a' && ch<='z') && !(ch>='0' && ch<='9') && ch!='-')return null;
        }
        return host;
    }
    public static string DocumentedPreOrdinaryCategory(string authority) {
        if(String.IsNullOrEmpty(authority))return null;
        int index=Array.IndexOf(DocumentedHosts,CanonicalHttpsHost(authority));
        return index<0 ? null : HostTags[index];
    }
    public sealed class PrivateProof {
        public readonly ProbeCounts Counts;
        public readonly int Confirmed;
        public readonly bool Overflow,Armed;
        public readonly string Details;
        internal PrivateProof(ProbeCounts counts,int confirmed,bool overflow,bool armed,string details) {
            Counts=counts;Confirmed=confirmed;Overflow=overflow;Armed=armed;Details=details;
        }
    }
    public bool ArmPreOrdinaryDiagnostics(string independentlyAttestedImage,int browserPid,IntPtr pinnedBrowser) {
        lock(gate){
            if(!readTranslationProbe || !preOrdinary || privatePid!=0 ||
               Environment.OSVersion.Platform!=PlatformID.Win32NT || browserPid<=0 ||
               String.IsNullOrEmpty(independentlyAttestedImage) || pinnedBrowser==IntPtr.Zero ||
               GetProcessId(pinnedBrowser)!=(uint)browserPid || !IsLive(pinnedBrowser))return false;
            attestedRuntimeImage=independentlyAttestedImage;
            privatePid=browserPid; privateHandle=pinnedBrowser;
            return true;
        }
    }
    public bool ArmOrdinaryDiagnostics(int workerPid,IntPtr pinnedWorker) {
        lock(gate){
            if(!readTranslationProbe || preOrdinary || ordinaryWorkerPid!=0 ||
               Environment.OSVersion.Platform!=PlatformID.Win32NT || String.IsNullOrEmpty(attestedRuntimeImage) ||
               privatePid==0 || privateHandle==IntPtr.Zero || !IsLive(privateHandle) ||
               workerPid<=0 || pinnedWorker==IntPtr.Zero || (uint)workerPid!=GetCurrentProcessId() ||
               GetProcessId(pinnedWorker)!=(uint)workerPid || !IsLive(pinnedWorker))return false;
            ordinaryWorkerPid=workerPid;ordinaryWorkerHandle=pinnedWorker;
            return true;
        }
    }
    static bool IsAttributedSmartNav(string authority,bool ordinaryArmedAtAccept,int owner) {
        return ordinaryArmedAtAccept && owner==3 &&
            String.Equals(authority,"nav-edge.smartscreen.microsoft.com:443",StringComparison.OrdinalIgnoreCase);
    }
    public PrivateProof FreezePreOrdinaryDiagnostics() {
        lock(gate){
            if(!preOrdinary)throw new InvalidOperationException("Preordinary proxy classification already frozen");
            preOrdinary=false; // Irreversible, before the first ordinary process/selection.
            string details=String.Join(";",preDetails.Select(item=>item.Key+"|"+Math.Min(item.Value,999)));
            var counts=new ProbeCounts(attempts,completed,categories,runtimeOwners,otherOwners,unseenOwners,ordinarySmartNav);
            return new PrivateProof(counts,confirmedBackground,preOverflow,privatePid!=0,details);
        }
    }
    static string DiagnosticHostDigest(string host) {
        using (var hash=System.Security.Cryptography.SHA256.Create()) {
            return "sha256:"+BitConverter.ToString(hash.ComputeHash(Encoding.ASCII.GetBytes(host)))
                .Replace("-","").ToLowerInvariant();
        }
    }
    void RecordPreOrdinary(string authority,int owner,bool armedAtAccept) {
        var host=authority==null ? null : CanonicalHttpsHost(authority);
        var official=authority==null ? null : DocumentedPreOrdinaryCategory(authority);
        string source=!armedAtAccept ? "unarmed" : owner==3 ? "private" : owner==1 ? "image" : owner==2 ? "other" : "unresolved";
        // Unknown DNS produces only a digest, only from the verified
        // disposable private runtime. Never retain a raw unknown authority.
        string tag=official ?? (armedAtAccept && owner==3 && host!=null ? DiagnosticHostDigest(host) : "unknown");
        string key=tag+"|"+source;
        int n;
        if(!preDetails.TryGetValue(key,out n) && preDetails.Count>=20){preOverflow=true;return;}
        preDetails[key]=n+1;
        if(armedAtAccept && owner==3 && official!=null)confirmedBackground++;
    }

    public ImportTripwire() : this(false) {}
    public ImportTripwire(bool readTranslationProbe) {
        this.readTranslationProbe=readTranslationProbe;
        listener.Start();
        Url = "http://127.0.0.1:" + ((IPEndPoint)listener.LocalEndpoint).Port;
        thread = new Thread(Run); thread.IsBackground = true; thread.Start();
    }

    // Exact synthetic authorities and exact provider landing authorities. A
    // longer hostname, absolute URI, unexpected port or malformed line is not a match.
    static readonly string[] ConnectAuthorities={
        "noivard-translation-proxy.test:443","noivard-translation-fenced-proxy.test:443",
        "translate.google.com:443","www.deepl.com:443","translate.yandex.ru:443",
    };
    static int ReadCategory(TcpClient client,bool retainAuthorityForClassification,out string peer) {
        peer=null;
        var raw=new byte[192];
        int count=0;
        var clock=System.Diagnostics.Stopwatch.StartNew();
        var stream=client.GetStream();
        try {
            while(count<raw.Length) {
                int remaining=350-(int)clock.ElapsedMilliseconds;
                if(remaining<=0)return count==0 ? 6 : 9;
                client.ReceiveTimeout=remaining;
                int b=stream.ReadByte();
                if(b<0)return count==0 ? 5 : 9;
                if(b==10) {
                    if(count<2 || raw[count-1]!=13)return 9;
                    var line=Encoding.ASCII.GetString(raw,0,count-1);
                    if(!line.StartsWith("CONNECT ",StringComparison.Ordinal))return 8;
                    int end=line.IndexOf(' ',8);
                    if(end<=8)return 9;
                    var suffix=line.Substring(end);
                    if(suffix!=" HTTP/1.1" && suffix!=" HTTP/1.0")return 9;
                    var authority=line.Substring(8,end-8);
                    for(int i=0;i<ConnectAuthorities.Length;i++)
                        if(authority.Equals(ConnectAuthorities[i],StringComparison.OrdinalIgnoreCase))return i;
                    if(retainAuthorityForClassification)peer=authority;
                    return 7;
                }
                if(raw.Length==count+1 || (count>0 && raw[count-1]==13) ||
                   (b!=13 && (b<32 || b>126)))return 9;
                raw[count++]=(byte)b;
            }
        } catch(IOException ex) {
            var socket=ex.InnerException as SocketException;
            return count==0 && socket!=null && (socket.SocketErrorCode==SocketError.TimedOut ||
                socket.SocketErrorCode==SocketError.WouldBlock) ? 6 : 9;
        } catch(SocketException ex) {
            return count==0 && (ex.SocketErrorCode==SocketError.TimedOut ||
                ex.SocketErrorCode==SocketError.WouldBlock) ? 6 : 9;
        }
        return 9;
    }

    [DllImport("iphlpapi.dll")] static extern uint GetExtendedTcpTable(IntPtr table,ref int size,bool order,uint family,int tableClass,uint reserved);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access,bool inherit,int pid);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr process,uint flags,StringBuilder path,ref int size);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr process);

    [DllImport("kernel32.dll")] static extern uint GetProcessId(IntPtr process);
    [DllImport("kernel32.dll")] static extern uint GetCurrentProcessId();
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr process,out uint code);
    [DllImport("kernel32.dll")] static extern bool GetProcessTimes(IntPtr process,out long created,out long exit,out long kernel,out long user);
    [DllImport("kernel32.dll")] static extern bool ProcessIdToSessionId(uint pid,out uint session);
    [DllImport("kernel32.dll")] static extern IntPtr CreateToolhelp32Snapshot(uint flags,uint pid);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern bool Process32First(IntPtr snapshot,ref ProcessEntry entry);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern bool Process32Next(IntPtr snapshot,ref ProcessEntry entry);
    [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process,uint access,out IntPtr token);
    [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token,int kind,IntPtr data,int size,out int needed);
    [DllImport("advapi32.dll")] static extern bool EqualSid(IntPtr one,IntPtr two);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    struct ProcessEntry {
        public uint Size,Use,Pid;
        public UIntPtr Heap;
        public uint Module,Threads,Parent;
        public int Priority;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=260)] public string Name;
    }
    static bool IsLive(IntPtr process) {return GetExitCodeProcess(process,out uint code) && code==259;}
    static bool CreatedAt(IntPtr process,out long at) {return GetProcessTimes(process,out at,out _,out _,out _) && at>0;}
    static IntPtr ReadUserSid(IntPtr process,out IntPtr buffer) {
        buffer=IntPtr.Zero;
        if(!OpenProcessToken(process,8,out IntPtr token))return IntPtr.Zero; // TOKEN_QUERY
        try {
            GetTokenInformation(token,1,IntPtr.Zero,0,out int size); // TokenUser only.
            if(size<IntPtr.Size || size>2048)return IntPtr.Zero;
            buffer=Marshal.AllocHGlobal(size);
            if(!GetTokenInformation(token,1,buffer,size,out _))return IntPtr.Zero;
            IntPtr sid=Marshal.ReadIntPtr(buffer);
            long offset=sid.ToInt64()-buffer.ToInt64();
            return offset>=IntPtr.Size && offset<=size-8 ? sid : IntPtr.Zero;
        } finally {CloseHandle(token);}
    }
    static bool SameUser(IntPtr a,IntPtr b) {
        IntPtr ab=IntPtr.Zero,bb=IntPtr.Zero;
        try {
            var one=ReadUserSid(a,out ab);var two=ReadUserSid(b,out bb);
            return one!=IntPtr.Zero && two!=IntPtr.Zero && EqualSid(one,two);
        } finally {
            if(ab!=IntPtr.Zero)Marshal.FreeHGlobal(ab);
            if(bb!=IntPtr.Zero)Marshal.FreeHGlobal(bb);
        }
    }
    static bool IsFixtureDescendantSocket(int pid,IntPtr actual,int rootPid,IntPtr root) {
        if(rootPid<=0 || root==IntPtr.Zero || GetProcessId(root)!=(uint)rootPid ||
           GetProcessId(actual)!=(uint)pid || !IsLive(root) ||
           !ProcessIdToSessionId((uint)pid,out uint current) ||
           !ProcessIdToSessionId((uint)rootPid,out uint session) || current!=session ||
           !SameUser(actual,root) || !CreatedAt(actual,out long childTime) ||
           !CreatedAt(root,out long rootTime) || childTime<rootTime)return false;
        if(pid==rootPid)return childTime==rootTime;
        var snapshot=CreateToolhelp32Snapshot(2,0); // TH32CS_SNAPPROCESS
        if(snapshot==IntPtr.Zero || snapshot==(IntPtr)(-1))return false;
        try {
            var entry=new ProcessEntry{Size=(uint)Marshal.SizeOf(typeof(ProcessEntry))};
            if(!Process32First(snapshot,ref entry))return false;
            var parents=new Dictionary<uint,uint>();
            do {
                if(parents.Count>=4096)return false;
                parents[entry.Pid]=entry.Parent;
            } while(Process32Next(snapshot,ref entry));
            uint child=(uint)pid;
            for(int depth=0;depth<8;depth++){
                if(!parents.TryGetValue(child,out uint parent) || parent==child || parent==0)return false;
                if(parent==(uint)rootPid)return rootTime<=childTime && IsLive(root);
                var parentProcess=OpenProcess(0x1000,false,unchecked((int)parent));
                if(parentProcess==IntPtr.Zero)return false;
                try {
                    if(!CreatedAt(parentProcess,out long born) || born>childTime || born<rootTime)return false;
                    childTime=born;
                } finally {CloseHandle(parentProcess);}
                child=parent;
            }
            return false;
        } finally {CloseHandle(snapshot);}
    }

    static int NetworkPort(int port) {return (ushort)IPAddress.HostToNetworkOrder(unchecked((short)port));}
    static int ClientOwner(TcpClient client,string expectedImage,int rootPid,IntPtr rootHandle) {
        // Diagnostic only. Match the exact reversed loopback TCP 4-tuple in
        // the OS-owned table; never save identifiers or use them to permit data.
        if(String.IsNullOrEmpty(expectedImage))return 0;
        var remote=client.Client.RemoteEndPoint as IPEndPoint;
        var local=client.Client.LocalEndPoint as IPEndPoint;
        if(remote==null || local==null || !IPAddress.Loopback.Equals(remote.Address) ||
           !IPAddress.Loopback.Equals(local.Address))return 0;
        int size=0;
        if(GetExtendedTcpTable(IntPtr.Zero,ref size,false,2,4,0)!=122 || size<4 || size>1048576)return 0;
        IntPtr table=Marshal.AllocHGlobal(size);
        try {
            int allocation=size;
            if(GetExtendedTcpTable(table,ref size,false,2,4,0)!=0)return 0;
            int rows=Marshal.ReadInt32(table);
            if(rows<0 || rows>(allocation-4)/24)return 0;
            int portA=NetworkPort(remote.Port),portB=NetworkPort(local.Port);
            int loopback=BitConverter.ToInt32(IPAddress.Loopback.GetAddressBytes(),0), pid=0;
            for(int i=0;i<rows;i++){
                int at=4+i*24;
                if(Marshal.ReadInt32(table,at+4)!=loopback || Marshal.ReadInt32(table,at+12)!=loopback ||
                   (Marshal.ReadInt32(table,at+8)&0xffff)!=portA ||
                   (Marshal.ReadInt32(table,at+16)&0xffff)!=portB)continue;
                int candidate=Marshal.ReadInt32(table,at+20);
                if(candidate<=0 || (pid!=0 && candidate!=pid))return 0;
                pid=candidate;
            }
            if(pid<=0)return 0;
            var process=OpenProcess(0x1000,false,pid); // PROCESS_QUERY_LIMITED_INFORMATION.
            if(process==IntPtr.Zero)return 0;
            try {
                var image=new StringBuilder(1024);int n=image.Capacity;
                if(!QueryFullProcessImageName(process,0,image,ref n))return 0;
                if(!image.ToString().Equals(expectedImage,StringComparison.OrdinalIgnoreCase))return 2;
                return IsFixtureDescendantSocket(pid,process,rootPid,rootHandle) ? 3 : 1;
            } finally {CloseHandle(process);}
        } finally {Marshal.FreeHGlobal(table);}
    }

    void Run() {
        while (!stopped) {
            try {
                using (var client = listener.AcceptTcpClient()) {
                    if(!readTranslationProbe) {
                        Interlocked.Increment(ref attempts); // Old import detector remains accept-only.
                        continue;
                    }
                    bool beforeOrdinary,ordinaryArmedAtAccept;
                    int rootPid;
                    IntPtr rootHandle;
                    string image;
                    lock(gate) {
                        attempts++;
                        beforeOrdinary=preOrdinary;
                        ordinaryArmedAtAccept=!beforeOrdinary && ordinaryWorkerPid!=0;
                        rootPid=beforeOrdinary ? privatePid : ordinaryWorkerPid;
                        rootHandle=beforeOrdinary ? privateHandle : ordinaryWorkerHandle;
                        image=attestedRuntimeImage;
                    }
                    int owner=0, category=9;
                    string peer=null;
                    try {
                        try {owner=ClientOwner(client,image,rootPid,rootHandle);}
                        catch(SocketException) {} catch(EntryPointNotFoundException) {} catch(DllNotFoundException) {}
                        category=ReadCategory(client,beforeOrdinary || ordinaryArmedAtAccept,out peer);
                    } catch(IOException) {} catch(SocketException) {}
                    finally {
                        lock(gate){
                            categories[category]++;completed++;
                            if(owner==1 || owner==3)runtimeOwners++;else if(owner==2)otherOwners++;else unseenOwners++;
                            if(beforeOrdinary && preOrdinary && category==7)
                                RecordPreOrdinary(peer,owner,rootPid!=0);
                            // Attribution and authority come from this same
                            // socket. Do not save the authority or a hash after
                            // ordinary launch. The proxy never answers/forwards.
                            if(category==7 && IsAttributedSmartNav(peer,ordinaryArmedAtAccept,owner))
                                ordinarySmartNav++;
                        }
                    }
                    // No upstream connection or response, ever. Discard local bytes.
                }
            } catch (SocketException) { if (!stopped) throw; }
              catch (ObjectDisposedException) { if (!stopped) throw; }
        }
    }
    public void Dispose() { stopped = true; listener.Stop(); thread.Join(2000); }
}

// Only creates the exact synthetic database under the test temp directory.
public static class ImportFixtureDb {
    [DllImport("winsqlite3.dll", EntryPoint="sqlite3_open", CallingConvention=CallingConvention.Cdecl)] static extern int OpenWindows(byte[] name, out IntPtr db);
    [DllImport("winsqlite3.dll", EntryPoint="sqlite3_exec", CallingConvention=CallingConvention.Cdecl)] static extern int ExecWindows(IntPtr db, byte[] sql, IntPtr callback, IntPtr data, IntPtr error);
    [DllImport("winsqlite3.dll", EntryPoint="sqlite3_close", CallingConvention=CallingConvention.Cdecl)] static extern int CloseWindows(IntPtr db);
    [DllImport("libsqlite3.so.0", EntryPoint="sqlite3_open", CallingConvention=CallingConvention.Cdecl)] static extern int OpenLinux(byte[] name, out IntPtr db);
    [DllImport("libsqlite3.so.0", EntryPoint="sqlite3_exec", CallingConvention=CallingConvention.Cdecl)] static extern int ExecLinux(IntPtr db, byte[] sql, IntPtr callback, IntPtr data, IntPtr error);
    [DllImport("libsqlite3.so.0", EntryPoint="sqlite3_close", CallingConvention=CallingConvention.Cdecl)] static extern int CloseLinux(IntPtr db);
    static byte[] Utf8z(string s) { return Encoding.UTF8.GetBytes(s+"\0"); }
    public static void Create(string filename, string origin, bool firefox) {
        if(File.Exists(filename) || !origin.StartsWith("http://127.0.0.1:",StringComparison.Ordinal))
            throw new Exception("Fixture may only create a new local file");
        bool win=Path.DirectorySeparatorChar=='\\';
        IntPtr db;
        int rc=win ? OpenWindows(Utf8z(filename),out db) : OpenLinux(Utf8z(filename),out db);
        try {
            if(rc!=0 || db==IntPtr.Zero) throw new Exception("Could not create fixture SQLite database");
            string table=firefox ? "moz_places" : "urls";
            string time=firefox ? "last_visit_date" : "last_visit_time";
            string kind=firefox ? "firefox" : "chromium";
            string sql="PRAGMA journal_mode=DELETE; CREATE TABLE "+table+"(id INTEGER PRIMARY KEY, url TEXT,title TEXT, "+time+" INTEGER,hidden INTEGER);"+
                "INSERT INTO "+table+" VALUES(1,'"+origin+"/"+kind+"-history','Visible "+kind+"',3,0);"+
                "INSERT INTO "+table+" VALUES(2,'"+origin+"/hidden-history','hidden-fixture',4,1);"+
                "INSERT INTO "+table+" VALUES(3,'"+origin+"/unvisited-history','unvisited-fixture',0,0);"+
                "CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY,title TEXT); INSERT INTO moz_bookmarks VALUES(1,'MIGRATION-BLOCKED-catalog');"+
                "CREATE TABLE logins(secret TEXT); INSERT INTO logins VALUES('MIGRATION-BLOCKED-database');";
            rc=win ? ExecWindows(db,Utf8z(sql),IntPtr.Zero,IntPtr.Zero,IntPtr.Zero)
                   : ExecLinux(db,Utf8z(sql),IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
            if(rc!=0) throw new Exception("Could not seed synthetic SQLite database: "+rc);
        } finally {
            if(db!=IntPtr.Zero){if(win) CloseWindows(db); else CloseLinux(db);}
        }
    }
}

public static class ImportUi {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window,uint command);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr window,int id);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window,uint message,IntPtr word,IntPtr value);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr SetText(IntPtr h,uint msg,IntPtr w,string text,uint flags,uint ms,out UIntPtr result);
    public static IntPtr Dialog(IntPtr owner,int pid,string titlePrefix) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"#32770",null))!=IntPtr.Zero) {
            uint process; GetWindowThreadProcessId(h,out process);
            if(process==(uint)pid && GetWindow(h,4)==owner && IsWindowVisible(h)
               && ServiceSmoke.Title(h).StartsWith(titlePrefix,StringComparison.Ordinal)) return h;
        }
        return IntPtr.Zero;
    }
    public static void Search(IntPtr owner,string query) {
        if(!ServiceSmoke.BelongsTo(GetForegroundWindow(),owner)) throw new Exception("Refusing input to a different window");
        Write(GetDlgItem(owner,102),query);
    }
    static void Write(IntPtr field,string value) {
        UIntPtr wrote;
        if(field==IntPtr.Zero || !IsWindowVisible(field) || !IsWindowEnabled(field) ||
           SetText(field,0x000C,IntPtr.Zero,value,2,1300,out wrote)==IntPtr.Zero ||
           ServiceSmoke.Title(field)!=value) throw new Exception("Could not fill verified visible edit");
    }
    public static void OpenFile(IntPtr dialog,string chosen) {
        if(GetForegroundWindow()!=dialog) throw new Exception("Refusing input outside fixture file picker");
        IntPtr edit=GetDlgItem(dialog,0x480);
        if(edit==IntPtr.Zero || !IsWindowVisible(edit)) {
            var wrapper=GetDlgItem(dialog,0x47c);
            if(wrapper==IntPtr.Zero) wrapper=FindWindowEx(dialog,IntPtr.Zero,"ComboBoxEx32",null);
            if(wrapper!=IntPtr.Zero) {
                var combo=FindWindowEx(wrapper,IntPtr.Zero,"ComboBox",null);
                edit=FindWindowEx(combo!=IntPtr.Zero ? combo : wrapper,IntPtr.Zero,"Edit",null);
            }
        }
        Write(edit,chosen);
        ClickButton(dialog,1);
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr h,uint msg,IntPtr w,IntPtr l,uint flags,uint ms,out UIntPtr result);
    public static int DefaultButton(IntPtr dialog) {
        UIntPtr result;
        if(Send(dialog,0x400,IntPtr.Zero,IntPtr.Zero,2,1300,out result)==IntPtr.Zero) return 0;
        ulong value=result.ToUInt64();
        return (value >> 16)==0x534B ? (int)(value & 0xffff) : 0;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct DialogRect { public int Left,Top,Right,Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    struct DialogThreadInfo {
        public int Size,Flags;
        public IntPtr Active,Focus,Capture,Menu,MoveSize,Caret;
        public DialogRect CaretRect;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread,ref DialogThreadInfo info);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr window,StringBuilder name,int capacity);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr extra);

    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr window);
    const string ConsentTitle="Перевод выделенного текста";

    static bool ExactTranslationDialog(IntPtr owner,int pid,IntPtr dialog) {
        return dialog!=IntPtr.Zero && pid>0 && GetForegroundWindow()==dialog &&
            Dialog(owner,pid,ConsentTitle)==dialog && ServiceSmoke.Title(dialog)==ConsentTitle;
    }
    static IntPtr TranslationChild(IntPtr dialog,int pid,int id,string kind) {
        var control=GetDlgItem(dialog,id);
        uint actual;
        if(control==IntPtr.Zero || GetParent(control)!=dialog || !IsWindowVisible(control) ||
           !IsWindowEnabled(control) || GetWindowThreadProcessId(control,out actual)==0 || actual!=(uint)pid)
            return IntPtr.Zero;
        var cls=new StringBuilder(32);
        return GetClassName(control,cls,cls.Capacity)>0 &&
            cls.ToString().Equals(kind,StringComparison.OrdinalIgnoreCase) ? control : IntPtr.Zero;
    }
    static IntPtr TranslationButton(IntPtr dialog,int pid,int id,string label) {
        var button=TranslationChild(dialog,pid,id,"Button");
        return button!=IntPtr.Zero && ServiceSmoke.Title(button)==label ? button : IntPtr.Zero;
    }
    public static string TranslationLayout(IntPtr owner,int pid,IntPtr dialog) {
        // Fixed categories only: no excerpt, title, HWND, PID or foreign text is logged.
        if(!ExactTranslationDialog(owner,pid,dialog))return "modal";
        if(TranslationButton(dialog,pid,2,"Отмена")==IntPtr.Zero)return "layout-cancel";
        if(TranslationButton(dialog,pid,100,"Скопировать и открыть")==IntPtr.Zero)return "layout-copy";
        if(TranslationButton(dialog,pid,101,"Открыть без копирования")==IntPtr.Zero)return "layout-open";
        if(TranslationChild(dialog,pid,104,"Static")==IntPtr.Zero)return "layout-preview";
        if(TranslationChild(dialog,pid,105,"Static")==IntPtr.Zero)return "layout-heading";
        if(TranslationChild(dialog,pid,106,"Static")==IntPtr.Zero)return "layout-warning";
        return "ready";
    }
    public static string[] TranslationText(IntPtr owner,int pid,IntPtr dialog) {
        if(TranslationLayout(owner,pid,dialog)!="ready")
            throw new Exception("Refusing to inspect a different consent layout");
        var texts=new string[3];
        for(int i=0;i<texts.Length;i++){
            var child=TranslationChild(dialog,pid,104+i,"Static");
            if(child==IntPtr.Zero || !ExactTranslationDialog(owner,pid,dialog))
                throw new Exception("Refusing to read a different consent control");
            texts[i]=ServiceSmoke.Title(child);
        }
        return texts; // Preview, provider heading, warning; only compared in the worker.
    }

    static IntPtr TranslationDialogFocus(IntPtr dialog,uint thread) {
        var info=new DialogThreadInfo{Size=Marshal.SizeOf(typeof(DialogThreadInfo))};
        return GetGUIThreadInfo(thread,ref info) && info.Active==dialog ? info.Focus : IntPtr.Zero;
    }
    static string TranslationCancelCheck(IntPtr owner,int pid,IntPtr dialog,out uint thread,out IntPtr cancel) {
        thread=0;
        cancel=IntPtr.Zero;
        var layout=TranslationLayout(owner,pid,dialog);
        if(layout!="ready")return layout;
        uint process;
        thread=GetWindowThreadProcessId(dialog,out process);
        if(thread==0 || process!=(uint)pid)return "modal";
        cancel=TranslationButton(dialog,pid,2,"Отмена");
        if(cancel==IntPtr.Zero)return "layout-cancel";
        int declared=DefaultButton(dialog);
        if(declared==100 || declared==101)return "dm-positive";
        if(declared!=0 && declared!=2)return "dm-other";
        var focus=TranslationDialogFocus(dialog,thread);
        if(focus==IntPtr.Zero)return "focus-unavailable";
        if(focus!=cancel)
            return focus==GetDlgItem(dialog,100) || focus==GetDlgItem(dialog,101) ? "focus-positive" : "focus-other";
        if(declared==2)return "ready-dm";
        UIntPtr code;
        if(Send(cancel,0x0087,IntPtr.Zero,IntPtr.Zero,2,1300,out code)==IntPtr.Zero ||
           (code.ToUInt64()&0x10)==0)return "dm-unknown-no-style"; // DLGC_DEFPUSHBUTTON.
        return "ready-style";
    }
    public static string TranslationCancelState(IntPtr owner,int pid,IntPtr dialog) {
        return TranslationCancelCheck(owner,pid,dialog,out _,out _);
    }
    public static string PressTranslationCancelEnter(IntPtr owner,int pid,IntPtr dialog) {
        uint thread,process;
        IntPtr cancel;
        string state=TranslationCancelCheck(owner,pid,dialog,out thread,out cancel);
        if(state!="ready-dm" && state!="ready-style")return state;
        if(GetAsyncKeyState(0x0d)<0 || GetAsyncKeyState(0x11)<0 || GetAsyncKeyState(0x10)<0 ||
           GetAsyncKeyState(0x12)<0 || GetAsyncKeyState(0x5b)<0 || GetAsyncKeyState(0x5c)<0)
            return "modifiers";
        if(GetWindowThreadProcessId(dialog,out process)!=thread || process!=(uint)pid ||
           GetWindow(dialog,4)!=owner || GetForegroundWindow()!=dialog)return "modal";
        if(TranslationDialogFocus(dialog,thread)!=cancel)return "focus-other";
        keybd_event(0x0d,0x1c,0,UIntPtr.Zero);
        try {System.Threading.Thread.Sleep(35);}
        finally {keybd_event(0x0d,0x1c,2,UIntPtr.Zero);}
        return state;
    }
    public static bool InvokeNativeTranslationOpenOnly(IntPtr owner,int pid,IntPtr dialog) {
        if(TranslationLayout(owner,pid,dialog)!="ready")return false;
        var open=TranslationButton(dialog,pid,101,"Открыть без копирования");
        return open!=IntPtr.Zero && ExactTranslationDialog(owner,pid,dialog) &&
            PostMessage(open,0x00F5,IntPtr.Zero,IntPtr.Zero);
    }

    public static bool HasConfirmationButtons(IntPtr dialog) {
        return GetDlgItem(dialog,6)!=IntPtr.Zero && GetDlgItem(dialog,7)!=IntPtr.Zero;
    }
    public static string MessageText(IntPtr dialog) {
        var text=new StringBuilder();
        var child=IntPtr.Zero;
        while((child=FindWindowEx(dialog,child,"Static",null))!=IntPtr.Zero)
            text.AppendLine(ServiceSmoke.Title(child));
        return text.ToString();
    }
    public static void ClickButton(IntPtr dialog,int id) {
        var ctrl=GetDlgItem(dialog,id);
        if(GetForegroundWindow()!=dialog || ctrl==IntPtr.Zero || !IsWindowVisible(ctrl) ||
           !IsWindowEnabled(ctrl) || !PostMessage(ctrl,0x00F5,IntPtr.Zero,IntPtr.Zero))
            throw new Exception("Expected an active native dialog button: "+id);
    }
}
