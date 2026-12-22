using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class PageToolsFixture {
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct Point { public int X,Y; }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr w,int id);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint command);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr child);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr Send(IntPtr h,uint m,IntPtr w,IntPtr l,uint flags,uint ms,out UIntPtr n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr WriteText(IntPtr h,uint m,IntPtr w,string l,uint flags,uint ms,out UIntPtr n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr ReadText(IntPtr h,uint m,IntPtr w,StringBuilder l,uint flags,uint ms,out UIntPtr n);

    public static IntPtr Window(int pid,string cls) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,cls,null))!=IntPtr.Zero){
            uint p;GetWindowThreadProcessId(h,out p);
            if(p==(uint)pid && IsWindowVisible(h))return h;
        }
        return IntPtr.Zero;
    }
    // A fresh test process can send its first CONNECT before a usable top-level
    // frame is discoverable. Only that exact unique PID/class may be closed.
    public static IntPtr ReadyBrowserFrame(int pid) {
        if(pid<=0)return IntPtr.Zero;
        IntPtr h=IntPtr.Zero,found=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDWindow",null))!=IntPtr.Zero){
            uint p;
            if(GetWindowThreadProcessId(h,out p)==0 || p!=(uint)pid ||
               !IsWindowVisible(h) || GetWindow(h,4)!=IntPtr.Zero)continue;
            if(found!=IntPtr.Zero)return IntPtr.Zero;
            found=h;
        }
        return found!=IntPtr.Zero && IsWindowEnabled(found) ? found : IntPtr.Zero;
    }
    public static void CloseBrowserFrame(int pid,IntPtr frame) {
        if(frame==IntPtr.Zero || ReadyBrowserFrame(pid)!=frame ||
           !PostMessage(frame,0x10,IntPtr.Zero,IntPtr.Zero))
            throw new Exception("Could not close the exact fixture browser frame");
    }
    public static IntPtr Owned(IntPtr owner,string cls) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,cls,null))!=IntPtr.Zero)
            if(GetWindow(h,4)==owner && IsWindowVisible(h))return h;
        return IntPtr.Zero;
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="GetWindowTextW",ExactSpelling=true)]
    static extern int GetWindowText(IntPtr h,StringBuilder text,int capacity);
    static string PopupWindowIdentity(IntPtr owner,int pid,IntPtr popup) {
        if(owner==IntPtr.Zero || ReadyBrowserFrame(pid)!=owner)return "owner";
        if(popup==IntPtr.Zero || Owned(owner,"NOIVARDPopup")!=popup)return "popup";
        uint actual;
        if(GetWindowThreadProcessId(popup,out actual)==0 || actual!=(uint)pid)return "pid";
        return ServiceSmoke.GetForegroundWindow()==owner ? "verified" : "foreground";
    }
    static bool VerifiedPopup(IntPtr owner,int pid,IntPtr popup) {
        return PopupWindowIdentity(owner,pid,popup)=="verified";
    }
    public static string PagePopupIdentity(IntPtr owner,int pid,IntPtr popup,bool reportDiagnostic=false) {
        var identity=PopupWindowIdentity(owner,pid,popup);
        if(identity!="verified")return identity;
        // Read only this top-level native caption, never remote controls or item text.
        var caption=new StringBuilder(96);
        var length=GetWindowText(popup,caption,caption.Capacity);
        identity=PopupWindowIdentity(owner,pid,popup);
        if(identity!="verified")return identity;
        if(length<=0)return "caption-unreadable";
        switch(caption.ToString()) {
            case "NOIVARD — Меню: Перевести выделенное…": return "translation";
            case "NOIVARD — Меню": return "generic";
            default:
                // Captions with one of these exact fixture-only veto codes
                // are still generic menus and never activate any command.
                var veto=System.Text.RegularExpressions.Regex.Match(caption.ToString(),
                    @"\ANOIVARD — Меню \[fixture:(foreground|tab-missing|ticket-not-live|ticket-busy|ticket-crashed|ticket-controller|ticket-suspend-pending|ticket-suspend-interface|ticket-suspend-query|ticket-asleep|ticket-document|ticket-source|ticket-source-mismatch|ticket-url|request-document|document-mismatch|sender-mismatch|target-query|target-missing|kind-query|editable-query|main-query|selection-query|kind-page|kind-image|kind-audio|kind-video|kind-unknown|editable|not-main|no-native-selection|uri-query|uri-invalid|uri-mismatch|callback-not-main-selected|callback-not-main-no-selection|callback-selected-post-selected-not-main|callback-selected-post-empty-not-main|callback-empty-post-selected-not-main|callback-empty-post-empty-not-main|callback-not-main-post-qualified-main|callback-not-main-post-main-no-selection|callback-not-main-post-unavailable)\]\z");
                return veto.Success ? (reportDiagnostic ? "native-"+veto.Groups[1].Value : "generic") : "caption-other";
        }
    }
    public static bool IsTranslationMenu(IntPtr owner,int pid,IntPtr popup) {
        return PagePopupIdentity(owner,pid,popup)=="translation";
    }
    public static void SelectTranslation(IntPtr owner,int pid,IntPtr popup) {
        // The menu does not activate. Foreground SendKeys can land in the
        // WebView's queue, and Home/Enter in a generic menu could invoke Copy.
        if(!IsTranslationMenu(owner,pid,popup) ||
           !PostMessage(popup,0x0100,(IntPtr)0x24,IntPtr.Zero) ||
           !VerifiedPopup(owner,pid,popup) ||
           !PostMessage(popup,0x0100,(IntPtr)0x0D,IntPtr.Zero))
            throw new Exception("Could not dispatch to the verified translation menu");
    }
    public static void DismissPageMenu(IntPtr owner,int pid,IntPtr popup) {
        if(!VerifiedPopup(owner,pid,popup) || !PostMessage(popup,0x0100,(IntPtr)0x1B,IntPtr.Zero))
            throw new Exception("Could not dismiss the verified page menu");
    }
    public static string Status(IntPtr find){return ServiceSmoke.Title(GetDlgItem(find,705));}
    public static string[] Rows(IntPtr find) {
        IntPtr list=GetDlgItem(find,702);UIntPtr n;
        if(list==IntPtr.Zero||Send(list,0x18b,IntPtr.Zero,IntPtr.Zero,2,1000,out n)==IntPtr.Zero||n.ToUInt64()>200)
            throw new Exception("No readable Page Find LISTBOX");
        var rows=new List<string>();
        for(int i=0;i<(int)n.ToUInt64();i++){
            UIntPtr len, got;
            if(Send(list,0x18a,(IntPtr)i,IntPtr.Zero,2,1000,out len)==IntPtr.Zero||len.ToUInt64()>12000)
                throw new Exception("Unbounded Page Find row");
            var text=new StringBuilder(1+(int)len.ToUInt64());
            if(ReadText(list,0x189,(IntPtr)i,text,2,1000,out got)==IntPtr.Zero)throw new Exception("Missing Page Find row");
            rows.Add(text.ToString());
        }
        return rows.ToArray();
    }
    public static void Submit(IntPtr find,string terms) {
        if(ServiceSmoke.GetForegroundWindow()!=find)throw new Exception("Refusing to fill an unfocused Page Find window");
        var edit=GetDlgItem(find,701);UIntPtr ignored;
        if(edit==IntPtr.Zero||WriteText(edit,0xC,IntPtr.Zero,terms,2,1000,out ignored)==IntPtr.Zero||ServiceSmoke.Title(edit)!=terms)
            throw new Exception("No native search input");
        Click(find,703);
    }
    public static void Select(IntPtr find,int row) {
        var list=GetDlgItem(find,702);UIntPtr moved;
        if(ServiceSmoke.GetForegroundWindow()!=find || list==IntPtr.Zero ||
           Send(list,0x186,(IntPtr)row,IntPtr.Zero,2,1000,out moved)==IntPtr.Zero || moved.ToUInt64()!=(uint)row)
            throw new Exception("No verified Page Find selection");
        // Native list box controls do not notify LBN_SELCHANGE for LB_SETCURSEL.
        if(!PostMessage(find,0x111,(IntPtr)((1 << 16)|702),list))throw new Exception("Missing native selection handler");
    }
    public static void Click(IntPtr w,int id) {
        var ctrl=GetDlgItem(w,id);
        if(ctrl==IntPtr.Zero || ServiceSmoke.GetForegroundWindow()!=w || !IsWindowVisible(ctrl) || !IsWindowEnabled(ctrl) ||
           !PostMessage(ctrl,0xf5,IntPtr.Zero,IntPtr.Zero))throw new Exception("Expected visible native Page Find control: "+id);
    }
    public static void ClickPage(IntPtr owner,double x,double y,bool right) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var web=ServiceSmoke.Child(owner,"STATIC","NOIVARD Web");
            Rect r;
            if(!ServiceSmoke.BelongsTo(ServiceSmoke.GetForegroundWindow(),owner) || web==IntPtr.Zero || !GetWindowRect(web,out r))
                throw new Exception("No foreground fixture page");
            var pt=new Point{X=r.L+(int)((r.R-r.L)*x),Y=r.T+(int)((r.B-r.T)*y)};
            var hit=WindowFromPoint(pt);
            if((hit!=web && !IsChild(web,hit)) || !SetCursorPos(pt.X,pt.Y))
                throw new Exception("Synthetic page control is obscured");
            uint dn=right?8u:2u,up=right?16u:4u;
            mouse_event(dn,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(35);mouse_event(up,0,0,0,UIntPtr.Zero);
        } finally{if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
    }
}
