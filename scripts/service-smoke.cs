// Win32-only GUI observations for the disposable Windows smoke fixture.
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ServiceSmoke {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct Point { public int X,Y; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,UIntPtr w,StringBuilder text,uint flags,uint ms,out UIntPtr count);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr w,string text);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint cmd);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,uint flags);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint dx,uint dy,uint data,UIntPtr extra);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    public static bool BelongsTo(IntPtr h,IntPtr owner) {return h!=IntPtr.Zero && (h==owner || GetAncestor(h,3)==owner);}
    public static string Title(IntPtr h) {
        var b=new StringBuilder(1024);UIntPtr length;
        if(SendMessageTimeout(h,0xD,(UIntPtr)(uint)b.Capacity,b,2,1000,out length)==IntPtr.Zero)
            return "";
        return b.ToString();
    }
    public static IntPtr Child(IntPtr owner,string cls,string title) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(owner,h,cls,null))!=IntPtr.Zero)
            if(IsWindowVisible(h) && (title==null || Title(h)==title)) return h;
        return IntPtr.Zero;
    }
    public static IntPtr Flyout(IntPtr owner) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDDownloadFlyout",null))!=IntPtr.Zero) {
            if(GetWindow(h,4)==owner && IsWindowVisible(h)) return h;
        }
        return IntPtr.Zero;
    }
    public static IntPtr DownloadActionsMenu(IntPtr fly) {
        var h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDPopup",null))!=IntPtr.Zero)
            if(GetWindow(h,4)==fly && IsWindowVisible(h))return h;
        return IntPtr.Zero;
    }
    public static string VisibleLabel(IntPtr fly,int id) {
        var c=GetDlgItem(fly,id);
        return c!=IntPtr.Zero && IsWindowVisible(c) ? Title(c) : "";
    }
    public static bool DownloadRowVisible(IntPtr fly,string name) {
        for(int i=0;i<10;i++)if(VisibleLabel(fly,100+i*4)==name)return true;
        return false;
    }
    public static void ClickDownloadControl(IntPtr owner,IntPtr fly,int id,string expected) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var c=GetDlgItem(fly,id); Rect r;
            if (!BelongsTo(GetForegroundWindow(),owner) || GetWindow(fly,4)!=owner ||
                c==IntPtr.Zero || VisibleLabel(fly,id)!=expected || !IsWindowEnabled(c) ||
                !GetWindowRect(c,out r)) throw new Exception("Missing visible Downloads action: "+expected);
            var point=new Point{X=(r.L+r.R)/2,Y=(r.T+r.B)/2};
            if(WindowFromPoint(point)!=c || !SetCursorPos(point.X,point.Y))
                throw new Exception("Downloads action is not physically reachable: "+expected);
            mouse_event(2,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(35);
            mouse_event(4,0,0,0,UIntPtr.Zero);
        } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
    }
    public static void AllDownloads(IntPtr fly) {
        var b=GetDlgItem(fly,30);
        if(b==IntPtr.Zero || !IsWindowVisible(b) || !IsWindowEnabled(b) || Title(b)!="Все загрузки" ||
            !PostMessage(b,0x00F5,IntPtr.Zero,IntPtr.Zero)) throw new Exception("Missing active All downloads button");
    }
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern int GetWindowRgn(IntPtr h,IntPtr region);
    [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int l,int t,int r,int b);
    [DllImport("gdi32.dll")] static extern bool PtInRegion(IntPtr region,int x,int y);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr handle);
    public static void ClickDownloadsArrow(IntPtr owner) {
        // Physically click the painted toolbar icon, not a posted WM_LBUTTONDOWN.
        // Pointer activation is part of the regression; sending messages bypasses it.
        var previous=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            Rect client,edit; Point origin=new Point();
            if (!BelongsTo(GetForegroundWindow(),owner) || !GetClientRect(owner,out client) ||
                !ClientToScreen(owner,ref origin) || !GetWindowRect(GetDlgItem(owner,101),out edit))
                throw new Exception("Foreground owner or address field missing");
            double scale=GetDpiForWindow(owner)/96.0;
            var p=new Point{X=origin.X+client.R-(int)Math.Round(63*scale),Y=(edit.T+edit.B)/2};
            if (WindowFromPoint(p)!=owner || !SetCursorPos(p.X,p.Y))
                throw new Exception("Physical downloads-arrow target obscured (or layout changed)");
            // Separate down and up to let Windows deliver real activation, as with a physical mouse.
            mouse_event(2,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(40);
            mouse_event(4,0,0,0,UIntPtr.Zero);
        } finally {if(previous!=IntPtr.Zero)SetThreadDpiAwarenessContext(previous);}
    }
    public static void AssertRoundedFlyout(IntPtr owner,IntPtr fly) {
        var previous=SetThreadDpiAwarenessContext((IntPtr)(-4));
        var region=CreateRectRgn(0,0,0,0);
        try {
            Rect r;if (region==IntPtr.Zero || !GetWindowRect(fly,out r) || GetWindow(fly,4)!=owner)
                throw new Exception("Missing downloads window");
            int w=r.R-r.L,h=r.B-r.T;
            // The interactive surface has a rounded hit region. The layered
            // contour outside it is verified separately over the controlled page.
            if (GetWindowRgn(fly,region)==0 || w<100 || h<40 ||
                PtInRegion(region,1,1) || PtInRegion(region,w-2,1) ||
                PtInRegion(region,1,h-2) || PtInRegion(region,w-2,h-2) ||
                !PtInRegion(region,w/2,h/2)) throw new Exception("Downloads surface is not physically rounded");
        } finally {
            if(region!=IntPtr.Zero)DeleteObject(region);
            if(previous!=IntPtr.Zero)SetThreadDpiAwarenessContext(previous);
        }
    }
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd,IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [DllImport("dwmapi.dll")] static extern int DwmFlush();

    // The inset HWND alone cannot demonstrate a smooth visible edge. Collect a
    // tiny, foreground-only sample over our disposable local WebView. Do not
    // capture the desktop or save pixels, URLs, filenames or screenshots.
    public sealed class EdgeProbe {
        internal int X,Y,Side;
        internal uint[] Shown;
        internal bool[] Exterior;
    }
    public static EdgeProbe SampleDownloadEdge(IntPtr owner,IntPtr fly) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        var region=CreateRectRgn(0,0,0,0); var dc=IntPtr.Zero;
        try {
            Rect r,site;
            var live=Child(owner,"Static","NOIVARD Web");
            if(region==IntPtr.Zero || !BelongsTo(GetForegroundWindow(),owner) ||
               GetWindow(fly,4)!=owner || GetWindowRgn(fly,region)<=1 ||
               !GetWindowRect(fly,out r) || live==IntPtr.Zero || !GetWindowRect(live,out site))
                throw new Exception("Missing local foreground surface for edge verification");
            var probe=new EdgeProbe();
            probe.Side=Math.Min(54,Math.Max(22,(int)Math.Round(27*GetDpiForWindow(fly)/96.0)));
            probe.X=r.R-probe.Side;probe.Y=r.B-probe.Side;
            if(probe.X<site.L || probe.Y<site.T || r.R>site.R || r.B>site.B)
                throw new Exception("Bottom rounded corner must be over the controlled local page");
            probe.Shown=new uint[probe.Side*probe.Side]; probe.Exterior=new bool[probe.Shown.Length];
            if(DwmFlush()<0 || (dc=GetDC(IntPtr.Zero))==IntPtr.Zero) throw new Exception("No composed desktop");
            for(int j=0;j<probe.Side;j++)for(int i=0;i<probe.Side;i++) {
                var k=j*probe.Side+i; int x=probe.X+i,y=probe.Y+j;
                var hit=WindowFromPoint(new Point{X=x,Y=y});
                // No reading from another app even on a shared test desktop.
                if(!BelongsTo(hit,owner)) throw new Exception("Local fixture is obscured");
                probe.Exterior[k]=!PtInRegion(region,x-r.L,y-r.T);
                probe.Shown[k]=GetPixel(dc,x,y);
                if(probe.Shown[k]==0xffffffff)throw new Exception("Screen pixel unavailable");
            }
            return probe;
        } finally {
            if(dc!=IntPtr.Zero)ReleaseDC(IntPtr.Zero,dc);
            if(region!=IntPtr.Zero)DeleteObject(region);
            if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);
        }
    }
    public static void VerifyDownloadEdgeAfterClose(IntPtr owner,EdgeProbe probe) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));var dc=IntPtr.Zero;
        try {
            var live=Child(owner,"Static","NOIVARD Web");
            if(!BelongsTo(GetForegroundWindow(),owner) || live==IntPtr.Zero ||
               Flyout(owner)!=IntPtr.Zero || DwmFlush()<0 || (dc=GetDC(IntPtr.Zero))==IntPtr.Zero)
                throw new Exception("Controlled page unavailable after close");
            var levels=new System.Collections.Generic.HashSet<int>(); int changed=0,unchanged=0;
            for(int j=0;j<probe.Side;j++)for(int i=0;i<probe.Side;i++) {
                int k=j*probe.Side+i;if(!probe.Exterior[k])continue;
                int x=probe.X+i,y=probe.Y+j;
                var hit=WindowFromPoint(new Point{X=x,Y=y});
                if(hit!=live && !IsChild(live,hit))throw new Exception("Comparison would sample a foreign window");
                uint background=GetPixel(dc,x,y);if(background==0xffffffff)throw new Exception("No comparison pixel");
                int d=0;
                for(int shift=0;shift<24;shift+=8)
                    d=Math.Max(d,Math.Abs((int)((background>>shift)&255)-(int)((probe.Shown[k]>>shift)&255)));
                if(d<2)unchanged++;
                else {changed++;levels.Add(d/4);}
            }
            // Some exterior must show the page unchanged, while several pixels
            // outside the binary HWND must have distinct blended strengths.
            if(unchanged<3 || changed<4 || levels.Count<3)
                throw new Exception("Composited download corner has insufficient blended coverage beyond the HWND");
        } finally {
            if(dc!=IntPtr.Zero)ReleaseDC(IntPtr.Zero,dc);
            if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);
        }
    }
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    public static int WindowDpi(IntPtr hwnd) {return (int)GetDpiForWindow(hwnd);}
    public static bool SearchVisible(IntPtr hwnd) {return IsWindowVisible(GetDlgItem(hwnd,102));}
    public static int[] CaptureSize(IntPtr hwnd) {
        Rect r;if(!GetClientRect(hwnd,out r) || r.R<=0 || r.B<=0)throw new Exception("Invalid capture bounds");
        return new int[]{r.R,r.B};
    }
    public static void SetOptIn(IntPtr owner) {
        var field=GetDlgItem(owner,102);
        if(field==IntPtr.Zero || !IsWindowVisible(field)) throw new Exception("No settings search field");
        SendMessage(field,0xc,IntPtr.Zero,"Открывать служебные страницы поверх сайта");
    }
    public static void AssertCardAndWeb(IntPtr owner,IntPtr card) {
        Rect c,w; Point o=new Point();
        var live=Child(owner,"Static","NOIVARD Web");
        if(live==IntPtr.Zero || !GetClientRect(owner,out c) || !ClientToScreen(owner,ref o) ||
            !GetWindowRect(card,out w)) throw new Exception("Content host or service window missing");
        int gap=Math.Max(1,(int)GetDpiForWindow(owner)/12);
        if(w.L<o.X+gap || w.R>o.X+c.R-gap || w.T<o.Y+gap || w.B>o.Y+c.B-gap ||
           w.R-w.L<100 || w.B-w.T<100) throw new Exception("Service window is not an inset, usable card");
        if(IsWindowEnabled(live)) throw new Exception("Site can receive input behind service window");
        // Real hit testing at the panel centre must reach the panel or its control, never the web underneath.
        var center=new Point{X=(w.L+w.R)/2,Y=(w.T+w.B)/2};
        var hit=WindowFromPoint(center);
        if(hit!=card && !IsChild(card,hit)) throw new Exception("Site or another window covers the panel");
    }
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr h);
    public static void ClickLivePage(IntPtr owner) {
        var before=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var live=Child(owner,"Static","NOIVARD Web"); Rect r;
            if(!BelongsTo(GetForegroundWindow(),owner) || live==IntPtr.Zero ||
               !IsWindowEnabled(live) || !GetWindowRect(live,out r)) throw new Exception("Web surface not available");
            // The taller flyout can cover the middle of a narrow window. Click only
            // an exposed part of the intended synthetic page, never the owned popup.
            foreach(int eighth in new int[]{4,2,1,6,7}) {
                var p=new Point{X=r.L+((r.R-r.L)*eighth)/8,Y=(r.T+r.B)/2};
                var hit=WindowFromPoint(p);
                if(hit==IntPtr.Zero || (hit!=live && !IsChild(live,hit))) continue;
                if(!SetCursorPos(p.X,p.Y)) throw new Exception("Cannot position pointer over local page");
                mouse_event(2,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(35);
                mouse_event(4,0,0,0,UIntPtr.Zero);return;
            }
            throw new Exception("No exposed area of the intended WebView");
        } finally {if(before!=IntPtr.Zero)SetThreadDpiAwarenessContext(before);}
    }
    [StructLayout(LayoutKind.Sequential)]
    struct GuiThreadInfo {
        public int size,flags;
        public IntPtr active,focus,capture,menu,moveSize,caret;
        public Rect caretRect;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread,ref GuiThreadInfo info);
    [DllImport("user32.dll")] static extern void keybd_event(byte vk,byte scan,uint flags,UIntPtr extra);
    public static void SelectFirstSettingsResult(IntPtr owner) {
        var previous=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var edit=GetDlgItem(owner,102);Rect r;
            if(!BelongsTo(GetForegroundWindow(),owner) || edit==IntPtr.Zero ||
               !IsWindowVisible(edit) || !GetWindowRect(edit,out r))
                throw new Exception("No foreground settings field");
            var point=new Point{X=(r.L+r.R)/2,Y=(r.T+r.B)/2};
            if(WindowFromPoint(point)!=edit || !SetCursorPos(point.X,point.Y))
                throw new Exception("Settings field is obscured");
            mouse_event(2,0,0,0,UIntPtr.Zero);System.Threading.Thread.Sleep(35);
            mouse_event(4,0,0,0,UIntPtr.Zero);
            var focus=new GuiThreadInfo{size=Marshal.SizeOf(typeof(GuiThreadInfo))};
            for(int i=0;i<25;i++){
                if(GetGUIThreadInfo(0,ref focus)&&focus.focus==edit)break;
                System.Threading.Thread.Sleep(20);
            }
            if(focus.focus!=edit || !BelongsTo(GetForegroundWindow(),owner))
                throw new Exception("Real click did not focus the search field");
            // Navigate the actual result list, not an assumed pixel offset from
            // a field that can now be in the sidebar or above a compact sheet.
            keybd_event(0x28,0,0,UIntPtr.Zero);keybd_event(0x28,0,2,UIntPtr.Zero);
            System.Threading.Thread.Sleep(120);
            if(!GetGUIThreadInfo(0,ref focus) || focus.focus!=edit ||
               !BelongsTo(GetForegroundWindow(),owner))
                throw new Exception("Keyboard navigation lost settings search focus");
            keybd_event(0x0d,0,0,UIntPtr.Zero);keybd_event(0x0d,0,2,UIntPtr.Zero);
        } finally {if(previous!=IntPtr.Zero)SetThreadDpiAwarenessContext(previous);}
    }
}
