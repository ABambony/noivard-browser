using System;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public sealed class ImportTripwire : IDisposable {
    readonly TcpListener listener = new TcpListener(IPAddress.Loopback, 0);
    readonly Thread thread;
    int attempts,translationCanaries,translationFencedCanaries,translationProviders;
    readonly bool readTranslationProbe;
    volatile bool stopped;
    public string Url { get; private set; }
    public int Attempts { get { return Volatile.Read(ref attempts); } }
    public int TranslationCanaries { get { return Volatile.Read(ref translationCanaries); } }
    public int TranslationFencedCanaries { get { return Volatile.Read(ref translationFencedCanaries); } }
    public int TranslationProviders { get { return Volatile.Read(ref translationProviders); } }

    public ImportTripwire() : this(false) {}
    public ImportTripwire(bool readTranslationProbe) {
        this.readTranslationProbe=readTranslationProbe;
        listener.Start();
        Url = "http://127.0.0.1:" + ((IPEndPoint)listener.LocalEndpoint).Port;
        thread = new Thread(Run); thread.IsBackground = true; thread.Start();
    }
    void Run() {
        while (!stopped) {
            try {
                using (var client = listener.AcceptTcpClient()) {
                    Interlocked.Increment(ref attempts);
                    // No upstream connection or response, ever. For the
                    // translation smoke only, recognize exact synthetic CONNECT
                    // control lines without saving headers or arbitrary bytes.
                    if(readTranslationProbe) {
                        client.ReceiveTimeout=300;
                        try {
                            var raw=new byte[128];int count=0;var stream=client.GetStream();
                            while(count<raw.Length) {
                                int b=stream.ReadByte();if(b<0 || b==10)break;
                                raw[count++]=(byte)b;
                            }
                            string line=Encoding.ASCII.GetString(raw,0,count).TrimEnd('\r');
                            if(line=="CONNECT noivard-translation-proxy.test:443 HTTP/1.1")
                                Interlocked.Increment(ref translationCanaries);
                            if(line=="CONNECT noivard-translation-fenced-proxy.test:443 HTTP/1.1")
                                Interlocked.Increment(ref translationFencedCanaries);
                            if(line=="CONNECT www.deepl.com:443 HTTP/1.1")
                                Interlocked.Increment(ref translationProviders);
                        } catch(IOException) {} catch(SocketException) {}
                    }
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

    delegate bool DialogChild(IntPtr window,IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr dialog,DialogChild callback,IntPtr data);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr window);
    static IntPtr TranslationButton(IntPtr dialog,int id) {
        // Native versions can nest HWND buttons; enumerate only this dialog's
        // descendants and reject duplicates rather than picking the first hit.
        IntPtr found=IntPtr.Zero;
        uint expected;
        if(GetWindowThreadProcessId(dialog,out expected)==0)return found;
        int walked=0;
        bool ambiguous=false;
        EnumChildWindows(dialog,(window,_)=>{
            if(++walked>128){ambiguous=true;return false;}
            if(GetDlgCtrlID(window)!=id || !IsChild(dialog,window) ||
               !IsWindowVisible(window) || !IsWindowEnabled(window))return true;
            uint actual;
            if(GetWindowThreadProcessId(window,out actual)==0 || actual!=expected)return true;
            var cls=new StringBuilder(32);
            if(GetClassName(window,cls,cls.Capacity)<=0 ||
               !cls.ToString().Equals("Button",StringComparison.OrdinalIgnoreCase))return true;
            if(found!=IntPtr.Zero){ambiguous=true;return false;}
            found=window;
            return true;
        },IntPtr.Zero);
        return ambiguous ? IntPtr.Zero : found;
    }

    static IntPtr TranslationDialogFocus(IntPtr dialog,uint thread) {
        var info=new DialogThreadInfo{Size=Marshal.SizeOf(typeof(DialogThreadInfo))};
        return GetGUIThreadInfo(thread,ref info) && info.Active==dialog ? info.Focus : IntPtr.Zero;
    }

    static string TranslationCancelCheck(IntPtr owner,int pid,IntPtr dialog,bool requireTaskDialog,
                                         out uint thread,out IntPtr cancel) {
        thread=0;
        cancel=IntPtr.Zero;
        // Read only the exact foreground modal belonging to the launched fixture.
        // Never change focus to manufacture a safe default, and never use text
        // from the preview in a diagnostic.
        const string title="Перевод выделенного текста";
        if(dialog==IntPtr.Zero || pid<=0 || GetForegroundWindow()!=dialog ||
           Dialog(owner,pid,title)!=dialog || ServiceSmoke.Title(dialog)!=title)
            return "modal";
        uint process;
        thread=GetWindowThreadProcessId(dialog,out process);
        if(thread==0 || process!=(uint)pid)return "modal";

        var copy=TranslationButton(dialog,100);
        var open=TranslationButton(dialog,101);
        var yes=TranslationButton(dialog,6);
        var no=TranslationButton(dialog,7);
        bool task=copy!=IntPtr.Zero && open!=IntPtr.Zero && yes==IntPtr.Zero && no==IntPtr.Zero;
        bool fallback=yes!=IntPtr.Zero && no!=IntPtr.Zero && copy==IntPtr.Zero && open==IntPtr.Zero;
        if(!task && !fallback)return "layout";
        if(requireTaskDialog && !task)return "fallback";
        int cancelId=task ? 2 : 7;
        cancel=TranslationButton(dialog,cancelId);
        if(cancel==IntPtr.Zero)return "cancel-missing";

        int declared=DefaultButton(dialog);
        if(declared==100 || declared==101 || declared==6)return "dm-positive";
        if(declared!=0 && declared!=cancelId)return "dm-other";

        var focus=TranslationDialogFocus(dialog,thread);
        if(focus==IntPtr.Zero)return "focus-unavailable";
        if(focus!=cancel)
            return focus==copy || focus==open || focus==yes ? "focus-positive" : "focus-other";

        if(declared==cancelId)return "ready-dm";
        // Some dialogs do not expose DM_GETDEFID to a different process.
        // Only accept its absence with the actual focused Button positively
        // identifying itself as DLGC_DEFPUSHBUTTON (WM_GETDLGCODE).
        UIntPtr code;
        if(Send(cancel,0x0087,IntPtr.Zero,IntPtr.Zero,2,1300,out code)==IntPtr.Zero ||
           (code.ToUInt64()&0x10)==0)return "dm-unknown-no-style";
        return "ready-style";
    }

    public static string TranslationCancelState(IntPtr owner,int pid,IntPtr dialog,bool requireTaskDialog) {
        return TranslationCancelCheck(owner,pid,dialog,requireTaskDialog,out _,out _);
    }

    public static string PressTranslationCancelEnter(IntPtr owner,int pid,IntPtr dialog) {
        uint thread,process;
        IntPtr cancel;
        string state=TranslationCancelCheck(owner,pid,dialog,false,out thread,out cancel);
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

    // Microsoft Windows SDK UIAutomationClient.h, in vtable order. The
    // read-only prefix is used by the fixture when DirectUI buttons have no HWND.
    [ComImport,Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface NativeAutomation {
        [PreserveSig] int CompareElements(IntPtr one,IntPtr two,out int same);
        [PreserveSig] int CompareRuntimeIds(IntPtr one,IntPtr two,out int same);
        [PreserveSig] int GetRootElement(out NativeElement result);
        [PreserveSig] int ElementFromHandle(IntPtr window,out NativeElement result);
        [PreserveSig] int ElementFromPoint(DialogPoint point,out NativeElement result);
        [PreserveSig] int GetFocusedElement(out NativeElement result);
    }
    [StructLayout(LayoutKind.Sequential)]
    struct DialogPoint { public int X,Y; }
    [ComImport,Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface NativeElement {
        [PreserveSig] int SetFocus(); // ABI slot only; never called.
        [PreserveSig] int GetRuntimeId([MarshalAs(UnmanagedType.SafeArray,SafeArraySubType=VarEnum.VT_I4)] out int[] result);
        [PreserveSig] int FindFirst(int scope,IntPtr condition,out NativeElement result);
        [PreserveSig] int FindAll(int scope,IntPtr condition,out IntPtr result);
        [PreserveSig] int FindFirstBuildCache(int scope,IntPtr condition,IntPtr cache,out NativeElement result);
        [PreserveSig] int FindAllBuildCache(int scope,IntPtr condition,IntPtr cache,out IntPtr result);
        [PreserveSig] int BuildUpdatedCache(IntPtr cache,out NativeElement result);
        [PreserveSig] int GetCurrentPropertyValue(int property,[MarshalAs(UnmanagedType.Struct)] out object result);
        [PreserveSig] int GetCurrentPropertyValueEx(int property,int ignoreDefault,[MarshalAs(UnmanagedType.Struct)] out object result);
    }
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr child);

    static bool SameTaskFocus(NativeAutomation automation,int pid,int[] expected,out NativeElement element) {
        element=null;
        if(automation.GetFocusedElement(out element)<0 || element==null ||
           element.GetRuntimeId(out int[] actual)<0 || actual==null || actual.Length!=expected.Length) return false;
        for(int i=0;i<actual.Length;i++)if(actual[i]!=expected[i])return false;
        return element.GetCurrentPropertyValueEx(30002,1,out object process)>=0 && process is int id && id==pid;
    }

    public static string VerifyTaskCancel(IntPtr owner,int pid,IntPtr modal,int[] cancelRuntimeId,bool enter) {
        const string title="Перевод выделенного текста";
        if(modal==IntPtr.Zero || pid<=0 || GetForegroundWindow()!=modal || Dialog(owner,pid,title)!=modal ||
           ServiceSmoke.Title(modal)!=title) return "modal";
        if(cancelRuntimeId==null || cancelRuntimeId.Length==0 || cancelRuntimeId.Length>64)return "uia-identity";
        uint process;
        var thread=GetWindowThreadProcessId(modal,out process);
        if(thread==0 || process!=(uint)pid)return "modal";
        int declared=DefaultButton(modal);
        if(declared==100 || declared==101 || declared==6)return "dm-positive";
        if(declared!=0 && declared!=2)return "dm-other";
        object instance=null;
        NativeElement element=null,rechecked=null;
        try {
            instance=Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e"),true));
            var automation=(NativeAutomation)instance;
            if(!SameTaskFocus(automation,pid,cancelRuntimeId,out element))return "uia-focus";
            string evidence="ready-dm";
            if(declared==0) {
                // UIA_LegacyIAccessibleStatePropertyId + STATE_SYSTEM_DEFAULT,
                // not a guessed default value from the managed UIA property map.
                if(element.GetCurrentPropertyValueEx(30096,1,out object value)<0 ||
                   !(value is int || value is uint))return "uia-default-unavailable";
                uint state=value is int signed ? unchecked((uint)signed) : (uint)value;
                if((state&0x100)==0)return "uia-not-default";
                evidence="ready-uia";
            }
            if(!enter)return evidence;
            if(GetAsyncKeyState(0x0d)<0 || GetAsyncKeyState(0x11)<0 || GetAsyncKeyState(0x10)<0 ||
               GetAsyncKeyState(0x12)<0 || GetAsyncKeyState(0x5b)<0 || GetAsyncKeyState(0x5c)<0)return "modifiers";
            if(!SameTaskFocus(automation,pid,cancelRuntimeId,out rechecked))return "uia-focus";
            var focus=TranslationDialogFocus(modal,thread);
            if(focus==IntPtr.Zero || (focus!=modal && !IsChild(modal,focus)))return "focus-other";
            if(GetWindowThreadProcessId(modal,out process)!=thread || process!=(uint)pid ||
               GetWindow(modal,4)!=owner || GetForegroundWindow()!=modal)return "modal";
            keybd_event(0x0d,0x1c,0,UIntPtr.Zero);
            try {System.Threading.Thread.Sleep(35);}
            finally {keybd_event(0x0d,0x1c,2,UIntPtr.Zero);}
            return evidence;
        } catch(ExternalException) {return "uia-query";}
          catch(InvalidCastException) {return "uia-query";}
        finally {
            if(rechecked!=null)Marshal.ReleaseComObject(rechecked);
            if(element!=null)Marshal.ReleaseComObject(element);
            if(instance!=null && Marshal.IsComObject(instance))Marshal.ReleaseComObject(instance);
        }
    }

    public static bool InvokeNativeTranslationOpenOnly(IntPtr owner,int pid,IntPtr dialog) {
        string state=TranslationCancelState(owner,pid,dialog,true);
        if(state!="ready-dm" && state!="ready-style")return false;
        var open=TranslationButton(dialog,101);
        if(open==IntPtr.Zero || Dialog(owner,pid,"Перевод выделенного текста")!=dialog ||
           GetForegroundWindow()!=dialog)return false;
        return PostMessage(open,0x00F5,IntPtr.Zero,IntPtr.Zero); // Verified native Button, even if nested.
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
