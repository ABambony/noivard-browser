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
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint process);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder cls,int size);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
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
    public static void AllDownloads(IntPtr owner,IntPtr fly) {
        // This control has a stable native ID. Use its actual rectangle, not
        // a fixed footer offset or BM_CLICK (which bypasses input routing).
        ClickDownloadControl(owner,fly,30,"Все загрузки");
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
            if(!IsWindow(owner))throw new Exception("Downloads owner HWND no longer exists");
            if(!BelongsTo(GetForegroundWindow(),owner))
                throw new Exception("Downloads owner is not foreground; "+DownloadsInputState(owner));
            if(!GetClientRect(owner,out client) || client.R<=0 || client.B<=0)
                throw new Exception("Downloads owner client bounds unavailable");
            if(!ClientToScreen(owner,ref origin))throw new Exception("Downloads owner client origin unavailable");
            var address=GetDlgItem(owner,101);
            if(address==IntPtr.Zero || !IsWindow(address))throw new Exception("Downloads address EDIT #101 missing");
            if(!IsWindowVisible(address))throw new Exception("Downloads address EDIT #101 is hidden");
            if(!GetWindowRect(address,out edit) || edit.R<=edit.L || edit.B<=edit.T)
                throw new Exception("Downloads address EDIT #101 bounds unavailable");
            double scale=GetDpiForWindow(owner)/96.0;
            var p=new Point{X=origin.X+client.R-(int)Math.Round(63*scale),Y=(edit.T+edit.B)/2};
            var hit=WindowFromPoint(p);
            if(hit!=owner)throw new Exception("Physical Downloads arrow is obscured; target="+WindowRole(owner,hit));
            if(!SetCursorPos(p.X,p.Y))throw new Exception("Cannot position the physical Downloads pointer");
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
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr hwnd,int command);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hwnd);
    public static void MaximizeDownloadsFixture(IntPtr owner) {
        if(!BelongsTo(GetForegroundWindow(),owner))throw new Exception("Synthetic Downloads fixture is not foreground");
        if(!IsZoomed(owner) && !ShowWindowAsync(owner,3))throw new Exception("Cannot maximize synthetic Downloads fixture");
    }
    [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW")] static extern IntPtr WindowStyle(IntPtr hwnd,int slot);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc,IntPtr gdi);
    [DllImport("gdi32.dll")] static extern bool GdiFlush();
    [DllImport("gdi32.dll",SetLastError=true)] static extern bool BitBlt(IntPtr dest,int x,int y,int w,int h,IntPtr src,int sx,int sy,uint operation);
    [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr h,ref DibHeader header,uint usage,out IntPtr pixels,IntPtr section,uint offset);
    [DllImport("dwmapi.dll")] static extern int DwmFlush();
    [StructLayout(LayoutKind.Sequential)] struct DibHeader {
        public uint size;
        public int width,height;
        public ushort planes,bits;
        public uint compression,imageSize;
        public int xppm,yppm;
        public uint colors,important;
    }
    const uint SrcCopy=0x00cc0020, CaptureBlt=0x40000000;
    static int[] CaptureCorner(int x,int y,int width,int height,bool layered) {
        var screen=GetDC(IntPtr.Zero);
        var scratch=IntPtr.Zero;var bitmap=IntPtr.Zero;var old=IntPtr.Zero;var invalid=new IntPtr(-1);
        if(screen==IntPtr.Zero)throw new Exception("No screen DC for controlled corner crop");
        try {
            scratch=CreateCompatibleDC(screen);
            if(scratch==IntPtr.Zero)throw new Exception("Could not create corner crop DC");
            IntPtr pixels;
            var header=new DibHeader{size=40,width=width,height=-height,planes=1,bits=32};
            bitmap=CreateDIBSection(screen,ref header,0,out pixels,IntPtr.Zero,0);
            if(bitmap==IntPtr.Zero || pixels==IntPtr.Zero)throw new Exception("Could not create corner crop DIB");
            old=SelectObject(scratch,bitmap);
            if(old==IntPtr.Zero || old==invalid)throw new Exception("Could not select corner crop DIB");
            // CAPTUREBLT explicitly includes the separate WS_EX_LAYERED edge.
            if(!BitBlt(scratch,0,0,width,height,screen,x,y,SrcCopy|(layered?CaptureBlt:0)))
                throw new Exception("Corner BitBlt failed; layered="+layered+" Win32="+Marshal.GetLastWin32Error());
            if(!GdiFlush())throw new Exception("Corner crop GDI flush failed");
            var result=new int[width*height];Marshal.Copy(pixels,result,0,result.Length);
            return result;
        } finally {
            if(old!=IntPtr.Zero && old!=invalid)SelectObject(scratch,old);
            if(bitmap!=IntPtr.Zero)DeleteObject(bitmap);
            if(scratch!=IntPtr.Zero)DeleteDC(scratch);
            ReleaseDC(IntPtr.Zero,screen);
        }
    }
    static bool SameRgb(int[] a,int[] b) {
        for(int i=0;i<a.Length;i++)if(((a[i]^b[i])&0x00ffffff)!=0)return false;
        return true;
    }
    static bool IsLocalPageHit(IntPtr live,IntPtr hit) {
        return hit!=IntPtr.Zero && (hit==live || IsChild(live,hit));
    }
    static int[] StableCorner(IntPtr owner,IntPtr live,IntPtr fly,EdgeProbe probe) {
        int[] prior=null;
        for(int attempt=0;attempt<5;++attempt) {
            if(!BelongsTo(GetForegroundWindow(),owner) ||
                (fly==IntPtr.Zero ? Flyout(owner)!=IntPtr.Zero : Flyout(owner)!=fly))
                throw new Exception("Controlled browser/flyout changed during corner capture");
            if(DwmFlush()<0)throw new Exception("Desktop compositor did not flush the synthetic frame");
            for(int j=0;j<probe.Height;j++)for(int i=0;i<probe.Side;i++) {
                int k=j*probe.Side+i;
                var hit=WindowFromPoint(new Point{X=probe.X+i,Y=probe.Y+j});
                if(!BelongsTo(hit,owner))throw new Exception("Synthetic corner crop is obscured");
                if(fly==IntPtr.Zero || probe.Exterior[k]) {
                    // A cross-thread WindowFromPoint may report the owned layered HWND
                    // without asking WM_NCHITTEST. Accept only the actual checked,
                    // click-through Edge; never the opaque input window or another app.
                    bool checkedEdge=fly!=IntPtr.Zero && hit==probe.Edge &&
                        probe.EdgeVisible && probe.EdgeLayered && probe.EdgeTransparent;
                    if(!IsLocalPageHit(live,hit) && !checkedEdge)
                        throw new Exception("Download corner hits an opaque or unexpected window rather than the local WebView");
                }
            }
            var frame=CaptureCorner(probe.X,probe.Y,probe.Side,probe.Height,true);
            if(prior!=null && SameRgb(frame,prior))return frame;
            prior=frame;
            System.Threading.Thread.Sleep(45);
        }
        throw new Exception("The synthetic corner did not produce two stable composed frames");
    }
    // Only a tiny, foreground-owned synthetic WebView crop is sampled.
    // Persist categorical deltas, never the actual RGB data or any desktop pixels.
    public sealed class EdgeProbe {
        internal int X,Y,Side,Height,Dpi;
        internal int[] Shown,Plain;
        internal bool[] Exterior;
        internal bool EdgeVisible,EdgeLayered,EdgeTransparent,EdgeBehindFront,EdgeContainsCorner,ControlOutsideLayer;
        internal IntPtr Edge;
        internal string PlainStatus;
    }
    public static EdgeProbe SampleDownloadEdge(IntPtr owner,IntPtr fly) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        var region=CreateRectRgn(0,0,0,0);
        try {
            Rect r,site;
            var live=Child(owner,"Static","NOIVARD Web");
            if(region==IntPtr.Zero || !BelongsTo(GetForegroundWindow(),owner) ||
               GetWindow(fly,4)!=owner || GetWindowRgn(fly,region)<=1 ||
               !GetWindowRect(fly,out r) || live==IntPtr.Zero || !GetWindowRect(live,out site))
                throw new Exception("Missing local foreground surface for edge verification");
            var probe=new EdgeProbe{Dpi=(int)GetDpiForWindow(fly)};
            probe.Side=Math.Min(54,Math.Max(22,(int)Math.Round(27*probe.Dpi/96.0)));
            probe.X=r.R-probe.Side;probe.Y=r.B-probe.Side;
            // Existing square sees the contour, not necessarily any unaffected
            // background: at 96 DPI the rounded corner is only ~5.5 px from
            // the path, inside the 8 px cubic shadow. The final row is beyond it.
            int shadowPad=(8*probe.Dpi+48)/96;
            probe.Height=probe.Side+shadowPad+1;
            if(probe.X<site.L || probe.Y<site.T || r.R>site.R || r.B+shadowPad+1>site.B)
                throw new Exception("Corner crop and "+(shadowPad+1)+" px below it must fit over the controlled local page");
            probe.Exterior=new bool[probe.Side*probe.Height];
            for(int j=0;j<probe.Height;j++)for(int i=0;i<probe.Side;i++)
                probe.Exterior[j*probe.Side+i]=!PtInRegion(region,probe.X+i-r.L,probe.Y+j-r.T);

            var edge=IntPtr.Zero;
            while((edge=FindWindowEx(IntPtr.Zero,edge,"NOIVARDDownloadEdge",null))!=IntPtr.Zero)
                if(GetWindow(edge,4)==owner && IsWindowVisible(edge))break;
            if(edge!=IntPtr.Zero) {
                Rect bounds;
                long style=WindowStyle(edge,-20).ToInt64();
                probe.Edge=edge;
                probe.EdgeVisible=true;
                probe.EdgeLayered=(style&0x80000)!=0;
                probe.EdgeTransparent=(style&0x20)!=0;
                if(GetWindowRect(edge,out bounds)) {
                    probe.EdgeContainsCorner=bounds.L<=probe.X && bounds.T<=probe.Y && bounds.R>=r.R && bounds.B>=r.B;
                    probe.ControlOutsideLayer=bounds.B<=probe.Y+probe.Height-1;
                }
                var below=fly;
                for(int step=0;step<128;++step) {
                    below=GetWindow(below,2);
                    if(below==edge){probe.EdgeBehindFront=true;break;}
                    if(below==IntPtr.Zero || below==owner)break;
                }
            }
            probe.Shown=StableCorner(owner,live,fly,probe);
            try {
                probe.Plain=CaptureCorner(probe.X,probe.Y,probe.Side,probe.Height,false);
                probe.PlainStatus="ok";
            } catch(Exception e) {probe.PlainStatus=e.Message;}
            return probe;
        } finally {
            if(region!=IntPtr.Zero)DeleteObject(region);
            if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);
        }
    }
    public sealed class EdgeCoverage {
        public int Changed,Unchanged,Levels,Max,CornerExterior,ControlExterior,ControlUnchanged;
        public bool Passed {
            get { return Unchanged>=3 && Changed>=4 && Levels>=3 && (ControlExterior==0 || ControlUnchanged>=3); }
        }
        internal char[] Categories;
        public override string ToString() {
            return "cornerExterior="+CornerExterior+" cornerChanged="+Changed+" cornerLevels="+Levels+
                " cornerMaxDifference="+Max+" allUnchanged="+Unchanged+" farControlUnchanged="+ControlUnchanged+"/"+ControlExterior;
        }
    }
    public static EdgeCoverage CompareDownloadCoverage(int[] shown,int[] background,bool[] exterior) {
        return CompareDownloadCoverage(shown,background,exterior,shown.Length,shown.Length);
    }
    public static EdgeCoverage CompareDownloadCoverage(int[] shown,int[] background,bool[] exterior,int cornerEnd,int controlStart) {
        if(shown.Length!=background.Length || shown.Length!=exterior.Length ||
            cornerEnd<0 || controlStart<cornerEnd || controlStart>shown.Length)
            throw new ArgumentException("Corner arrays and control bounds must match");
        var stats=new EdgeCoverage{Categories=new char[shown.Length]};
        var levels=new System.Collections.Generic.HashSet<int>();
        for(int k=0;k<shown.Length;k++) {
            if(!exterior[k]){stats.Categories[k]='I';continue;}
            int d=0;
            for(int shift=0;shift<24;shift+=8)
                d=Math.Max(d,Math.Abs(((background[k]>>shift)&255)-((shown[k]>>shift)&255)));
            // Only the original corner square contributes changed levels.
            // The lower strip cannot turn a hard contour into a passing one.
            if(k<cornerEnd) {
                stats.CornerExterior++;
                stats.Max=Math.Max(stats.Max,d);
                if(d>=2){stats.Changed++;levels.Add(d/4);}
            }
            if(k>=controlStart){stats.ControlExterior++;if(d<2)stats.ControlUnchanged++;}
            if(d<2){stats.Unchanged++;stats.Categories[k]='.';}
            else {stats.Categories[k]=d<8?'+':d<32?'*':'#';}
        }
        stats.Levels=levels.Count;
        return stats;
    }
    public static string VerifyDownloadEdgeAfterClose(IntPtr owner,EdgeProbe probe,string diagnosticsPath) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var live=Child(owner,"Static","NOIVARD Web");
            if(!BelongsTo(GetForegroundWindow(),owner) || live==IntPtr.Zero || Flyout(owner)!=IntPtr.Zero)
                throw new Exception("Controlled page unavailable after close");
            var background=StableCorner(owner,live,IntPtr.Zero,probe);
            int cornerEnd=probe.Side*probe.Side,controlStart=probe.Side*(probe.Height-1);
            var composite=CompareDownloadCoverage(probe.Shown,background,probe.Exterior,cornerEnd,controlStart);
            string summary="CAPTUREBLT "+composite+"; dpi="+probe.Dpi+" sample="+probe.Side+"x"+probe.Height+
                " edgeVisible="+probe.EdgeVisible+" layered="+probe.EdgeLayered+" transparent="+probe.EdgeTransparent+
                " behindFront="+probe.EdgeBehindFront+" containsCorner="+probe.EdgeContainsCorner+
                " controlOutsideLayer="+probe.ControlOutsideLayer+
                "; plain capture: "+(probe.Plain==null?probe.PlainStatus:CompareDownloadCoverage(probe.Plain,background,probe.Exterior,cornerEnd,controlStart).ToString());
            if(!String.IsNullOrEmpty(diagnosticsPath)) {
                var rows=new StringBuilder().AppendLine(summary).AppendLine("I=inside . unchanged + low * medium # high");
                for(int j=0;j<probe.Height;j++)rows.Append(composite.Categories,j*probe.Side,probe.Side).AppendLine();
                System.IO.File.WriteAllText(diagnosticsPath,rows.ToString());
            }
            // Preserve exact existing changed/unchanged/distinct-level thresholds.
            if(!composite.Passed || composite.ControlExterior!=probe.Side)
                throw new Exception("Composited download corner has insufficient blended coverage beyond the HWND; "+summary);
            if(!probe.EdgeVisible || !probe.EdgeLayered || !probe.EdgeTransparent || !probe.EdgeBehindFront ||
                !probe.EdgeContainsCorner || !probe.ControlOutsideLayer)
                throw new Exception("Composited pixels do not match the expected owned, input-transparent layer; "+summary);
            return summary;
        } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
    }
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    public static int WindowDpi(IntPtr hwnd) {return (int)GetDpiForWindow(hwnd);}
    public static bool SearchVisible(IntPtr hwnd) {return IsWindowVisible(GetDlgItem(hwnd,102));}
    public static int[] CaptureSize(IntPtr hwnd) {
        Rect r;if(!GetClientRect(hwnd,out r) || r.R<=0 || r.B<=0)throw new Exception("Invalid capture bounds");
        return new int[]{r.R,r.B};
    }
    public static void AssertSearchInServiceCard(IntPtr owner,IntPtr card) {
        var previous=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var edit=GetDlgItem(owner,102);
            Rect field,panel;
            if(GetAncestor(card,1)!=owner || edit==IntPtr.Zero || !IsWindowVisible(edit) ||
               !IsWindowEnabled(edit) || !GetWindowRect(edit,out field) || !GetWindowRect(card,out panel) ||
               field.R<=field.L || field.B<=field.T || field.L<panel.L || field.R>panel.R ||
               field.T<panel.T || field.B>panel.B)
                throw new Exception("Settings search is not inside the visible service card");
            var center=new Point{X=(field.L+field.R)/2,Y=(field.T+field.B)/2};
            if(WindowFromPoint(center)!=edit)throw new Exception("Settings search is obscured");
        } finally {if(previous!=IntPtr.Zero)SetThreadDpiAwarenessContext(previous);}
    }
    public static void FilterServiceOverlay(IntPtr owner) {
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
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    static IntPtr InitialWebProbe(IntPtr owner,int pid) {
        if(!IsFixtureBrowserFrame(owner,pid) || GetForegroundWindow()!=owner)return IntPtr.Zero;
        var live=Child(owner,"Static","NOIVARD Web");
        return live!=IntPtr.Zero && IsWindowEnabled(live) ? live : IntPtr.Zero;
    }
    public static void ClickInitialWebProbe(IntPtr owner,int pid) {
        var dpi=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var live=InitialWebProbe(owner,pid); Rect r;
            if(live==IntPtr.Zero || !GetWindowRect(live,out r) || r.R<=r.L || r.B<=r.T)
                throw new Exception("No exact visible interactive initial WebView");
            foreach(int eighth in new int[]{4,2,6,1,7}) {
                var p=new Point{X=r.L+((r.R-r.L)*eighth)/8,Y=(r.T+r.B)/2};
                var hit=WindowFromPoint(p);
                // The bare STATIC wrapper is not the actual WebView input target.
                if(hit==IntPtr.Zero || hit==live || !IsChild(live,hit))continue;
                Point cursor;
                if(!SetCursorPos(p.X,p.Y) || !GetCursorPos(out cursor) || cursor.X!=p.X || cursor.Y!=p.Y ||
                   InitialWebProbe(owner,pid)!=live || WindowFromPoint(p)!=hit)
                    throw new Exception("Initial WebView click target changed before input");
                mouse_event(2,0,0,0,UIntPtr.Zero);
                try { System.Threading.Thread.Sleep(35); }
                finally { mouse_event(4,0,0,0,UIntPtr.Zero); }
                return;
            }
            throw new Exception("No exposed renderer child for initial WebView click");
        } finally { if(dpi!=IntPtr.Zero)SetThreadDpiAwarenessContext(dpi); }
    }
    public static bool InitialWebProbeHasInput(IntPtr owner,int pid) {
        var live=InitialWebProbe(owner,pid);
        var queue=new GuiThreadInfo{size=Marshal.SizeOf(typeof(GuiThreadInfo))};
        return live!=IntPtr.Zero && GetGUIThreadInfo(0,ref queue) && queue.focus!=IntPtr.Zero &&
            (queue.focus==live || IsChild(live,queue.focus));
    }
    public static void TypeInitialWebProbe(IntPtr owner,int pid,string value) {
        if(value!="alpha" && value!="live") throw new ArgumentException("Unknown initial WebView fixture word");
        foreach(char letter in value) {
            if(!InitialWebProbeHasInput(owner,pid) || GetAsyncKeyState(0x10)<0 ||
               GetAsyncKeyState(0x11)<0 || GetAsyncKeyState(0x12)<0 ||
               GetAsyncKeyState(0x5b)<0 || GetAsyncKeyState(0x5c)<0)
                throw new Exception("Refusing initial letters outside the verified WebView input");
            var vk=(byte)(letter-'a'+'A');
            keybd_event(vk,0,0,UIntPtr.Zero);
            try { System.Threading.Thread.Sleep(32); }
            finally { keybd_event(vk,0,2,UIntPtr.Zero); }
            System.Threading.Thread.Sleep(22);
        }
    }
    [StructLayout(LayoutKind.Sequential)]
    struct GuiThreadInfo {
        public int size,flags;
        public IntPtr active,focus,capture,menu,moveSize,caret;
        public Rect caretRect;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread,ref GuiThreadInfo info);
    public static bool DownloadsFlyoutHasInput(IntPtr owner,IntPtr fly) {
        if(fly==IntPtr.Zero || GetForegroundWindow()!=fly || GetWindow(fly,4)!=owner)return false;
        var info=new GuiThreadInfo{size=Marshal.SizeOf(typeof(GuiThreadInfo))};
        return GetGUIThreadInfo(0,ref info) && (info.focus==fly || IsChild(fly,info.focus));
    }
    // Captures Win32 topology only, never a title, address, text, raw HWND or PID.
    public sealed class DownloadsInputProbe {
        public bool OwnerExists,ForegroundBelongs,ClientBounds,ClientOrigin,AddressExists,AddressVisible,AddressBounds;
        internal string Foreground,ForegroundQueue,OwnerQueue;
        public bool Ready {
            get {return OwnerExists && ForegroundBelongs && ClientBounds && ClientOrigin &&
                AddressExists && AddressVisible && AddressBounds;}
        }
        public override string ToString() {
            return "owner="+OwnerExists+" foreground="+Foreground+" belongs="+ForegroundBelongs+
                " client="+ClientBounds+" origin="+ClientOrigin+" address="+AddressExists+
                " addressVisible="+AddressVisible+" addressBounds="+AddressBounds+
                " liveQueue=["+ForegroundQueue+"] ownerQueue=["+OwnerQueue+"]";
        }
    }
    static string WindowRole(IntPtr owner,IntPtr window) {
        if(window==IntPtr.Zero)return "none";
        if(!IsWindow(window))return "stale";
        string role=window==owner?"owner":IsChild(owner,window)?"owner-child":BelongsTo(window,owner)?"owned":"foreign";
        uint process,ownerProcess;
        uint thread=GetWindowThreadProcessId(window,out process);
        uint ownerThread=GetWindowThreadProcessId(owner,out ownerProcess);
        var cls=new StringBuilder(100);
        string raw=GetClassName(window,cls,cls.Capacity)>0?cls.ToString():"";
        // Use only fixed class categories in shared CI artifacts.
        string kind=raw.StartsWith("NOIVARD",StringComparison.Ordinal)?"browser":
            raw.StartsWith("Chrome_",StringComparison.Ordinal)?"webview":
            raw=="Edit" || raw=="EDIT"?"edit":
            raw=="Static" || raw=="STATIC"?"static":
            raw=="Button" || raw=="BUTTON"?"button":
            raw=="#32770"?"dialog":
            raw=="Shell_TrayWnd" || raw=="Shell_SecondaryTrayWnd"?"taskbar":
            raw=="Progman" || raw=="WorkerW"?"desktop":"other";
        return role+"/"+kind+"/process="+(process!=0 && process==ownerProcess?"browser":"other")+
            "/thread="+(thread!=0 && thread==ownerThread?"owner":"other");
    }
    static string QueueState(IntPtr owner,uint thread) {
        var info=new GuiThreadInfo{size=Marshal.SizeOf(typeof(GuiThreadInfo))};
        if(!GetGUIThreadInfo(thread,ref info))return "unavailable";
        return "active="+WindowRole(owner,info.active)+" focus="+WindowRole(owner,info.focus)+
            " capture="+WindowRole(owner,info.capture);
    }
    public static DownloadsInputProbe DownloadsInputState(IntPtr owner) {
        var dpi=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            var observed=new DownloadsInputProbe();
            Rect r; Point origin=new Point();
            var foreground=GetForegroundWindow();
            observed.OwnerExists=IsWindow(owner);
            observed.ForegroundBelongs=BelongsTo(foreground,owner);
            observed.Foreground=WindowRole(owner,foreground);
            observed.ClientBounds=GetClientRect(owner,out r) && r.R>0 && r.B>0;
            observed.ClientOrigin=ClientToScreen(owner,ref origin);
            var address=GetDlgItem(owner,101);
            observed.AddressExists=address!=IntPtr.Zero && IsWindow(address);
            observed.AddressVisible=observed.AddressExists && IsWindowVisible(address);
            observed.AddressBounds=observed.AddressExists && GetWindowRect(address,out r) && r.R>r.L && r.B>r.T;
            uint ownerProcess;
            uint thread=GetWindowThreadProcessId(owner,out ownerProcess);
            observed.ForegroundQueue=QueueState(owner,0);
            observed.OwnerQueue=thread==0?"unavailable":QueueState(owner,thread);
            return observed;
        } finally {if(dpi!=IntPtr.Zero)SetThreadDpiAwarenessContext(dpi);}
    }
    [DllImport("user32.dll")] static extern void keybd_event(byte vk,byte scan,uint flags,UIntPtr extra);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    public static bool IsFixtureBrowserFrame(IntPtr owner,int pid) {
        if(owner==IntPtr.Zero || pid<=0)return false;
        IntPtr h=IntPtr.Zero,found=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDWindow",null))!=IntPtr.Zero){
            uint actual;
            if(GetWindowThreadProcessId(h,out actual)==0 || actual!=(uint)pid ||
               !IsWindowVisible(h) || GetWindow(h,4)!=IntPtr.Zero)continue;
            if(found!=IntPtr.Zero)return false;
            found=h;
        }
        return found==owner && IsWindowEnabled(owner);
    }
    public static void PressSettingsShortcut(IntPtr owner,int pid) {
        if(pid<=0)throw new ArgumentOutOfRangeException(nameof(pid));
        PressSettingsShortcutCore(owner,pid);
    }
    public static void PressSettingsShortcut(IntPtr owner) {
        PressSettingsShortcutCore(owner,0);
    }
    static bool SettingsShortcutForeground(IntPtr owner,int pid) {
        return pid>0 ? IsFixtureBrowserFrame(owner,pid) && GetForegroundWindow()==owner :
            BelongsTo(GetForegroundWindow(),owner);
    }
    static void PressSettingsShortcutCore(IntPtr owner,int pid) {
        if(!SettingsShortcutForeground(owner,pid) || GetAsyncKeyState(0x11)<0 ||
           GetAsyncKeyState(0x10)<0 || GetAsyncKeyState(0x12)<0)
            throw new Exception("Settings shortcut needs the foreground browser and released modifiers");
        // Exercise the same Ctrl+Comma accelerator a person would use. Keep
        // Ctrl down across WebView2's callback; an instantaneous SendKeys
        // chord can release the modifier before the asynchronous dispatch.
        keybd_event(0x11,0,0,UIntPtr.Zero);
        try {
            System.Threading.Thread.Sleep(30);
            if(!SettingsShortcutForeground(owner,pid))
                throw new Exception("Browser lost the foreground before the Settings chord");
            keybd_event(0xbc,0,0,UIntPtr.Zero); // VK_OEM_COMMA, not typed text
            try {System.Threading.Thread.Sleep(85);}
            finally {keybd_event(0xbc,0,2,UIntPtr.Zero);}
        } finally {keybd_event(0x11,0,2,UIntPtr.Zero);}
    }
    public static void PressTranslationShortcut(IntPtr owner,int pid) {
        if(pid<=0 || !SettingsShortcutForeground(owner,pid) || GetAsyncKeyState(0x11)<0 ||
           GetAsyncKeyState(0x10)<0 || GetAsyncKeyState(0x12)<0)
            throw new Exception("Translation chord needs the foreground browser and released modifiers");
        keybd_event(0xa2,0x1d,0,UIntPtr.Zero);
        try {
            keybd_event(0xa4,0x38,0,UIntPtr.Zero);
            try {
                System.Threading.Thread.Sleep(35);
                if(!SettingsShortcutForeground(owner,pid))
                    throw new Exception("Browser lost the foreground before the translation chord");
                keybd_event(0x59,0x15,0,UIntPtr.Zero);
                try {System.Threading.Thread.Sleep(70);}
                finally {keybd_event(0x59,0x15,2,UIntPtr.Zero);}
            } finally {keybd_event(0xa4,0x38,2,UIntPtr.Zero);}
        } finally {keybd_event(0xa2,0x1d,2,UIntPtr.Zero);}
    }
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
