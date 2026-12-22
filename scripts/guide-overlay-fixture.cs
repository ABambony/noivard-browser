using System;
using System.Runtime.InteropServices;
using System.Text;

public static class GuideOverlayFixture {
    [StructLayout(LayoutKind.Sequential)] public struct Rect {public int L,T,R,B;}
    [StructLayout(LayoutKind.Sequential)] struct Monitor {public int Size; public Rect Bounds,Work; public uint Flags;}
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW")] static extern IntPtr WindowStyle(IntPtr h,int which);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr h,ref Monitor info);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr h);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int he,uint flags);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr extra);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h,uint m,UIntPtr w,StringBuilder text,uint flags,uint timeout,out UIntPtr count);
    public static string Caption(IntPtr h) {
        var text=new StringBuilder(1024);UIntPtr length;
        return SendMessageTimeout(h,0xD,(UIntPtr)(uint)text.Capacity,text,2,1000,out length)!=IntPtr.Zero ? text.ToString() : "";
    }
    public static bool ShowsReason(IntPtr h,string expected) {
        var c=IntPtr.Zero;
        while((c=FindWindowEx(h,c,"Static",null))!=IntPtr.Zero)
            if(IsWindowVisible(c) && Caption(c).Contains(expected))return true;
        return false;
    }
    public static IntPtr Guide(int pid) {
        var h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDGuideWindow",null))!=IntPtr.Zero) {
            uint owner; GetWindowThreadProcessId(h,out owner);
            if(owner==(uint)pid)return h;
        }
        return IntPtr.Zero;
    }
    public static bool UnexpectedVisibleWindow(int pid,IntPtr allowed) {
        // Enumerate only the child's exact PID. Never inspect or dismiss the
        // text of an installation prompt or any other unexpected window.
        var h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,null,null))!=IntPtr.Zero) {
            uint owner;GetWindowThreadProcessId(h,out owner);
            if(owner==(uint)pid && h!=allowed && IsWindowVisible(h))return true;
        }
        return false;
    }
    public static bool Compact(Rect window,Rect work) {
        int w=window.R-window.L,h=window.B-window.T;
        return w>=210 && h>=150 && w<work.R-work.L && h<work.B-work.T &&
            window.L>=work.L-12 && window.T>=work.T-12 &&
            window.R<=work.R+12 && window.B<=work.B+12;
    }
    public static Rect AssertGuide(IntPtr h) {
        if((WindowStyle(h,-20).ToInt64() & (8L|0x40000L))!=(8L|0x40000L))
            throw new Exception("Expected topmost, independently closable native window");
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            Rect r;
            var info=new Monitor{Size=Marshal.SizeOf(typeof(Monitor))};
            if(!GetWindowRect(h,out r)||!GetMonitorInfo(MonitorFromWindow(h,2),ref info)||!Compact(r,info.Work))
                throw new Exception("Guide is not compact and inside the usable monitor");
            return r;
        } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
    }
    // This proves the window tolerates ordinary OS move/resize. The companion
    // procedure checks physical caption drag and edge resizing separately.
    public static void TestPlacement(IntPtr h) {
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        try {
            Rect a,b;
            var info=new Monitor{Size=Marshal.SizeOf(typeof(Monitor))};
            if(!GetWindowRect(h,out a)||!GetMonitorInfo(MonitorFromWindow(h,2),ref info))
                throw new Exception("Missing test window geometry");
            int x=Math.Max(info.Work.L+4,a.L-32), y=Math.Max(info.Work.T+4,a.T-28);
            if(x==a.L)x+=16;if(y==a.T)y+=14;
            int w=a.R-a.L-22, he=a.B-a.T-18;
            if(!SetWindowPos(h,IntPtr.Zero,x,y,w,he,0x14) || !GetWindowRect(h,out b) ||
               (a.L==b.L && a.T==b.T) || ((a.R-a.L)==(b.R-b.L) && (a.B-a.T)==(b.B-b.T)))
                throw new Exception("Real top-level window did not move and resize");
            if(!SetWindowPos(h,IntPtr.Zero,a.L,a.T,a.R-a.L,a.B-a.T,0x14))
                throw new Exception("Could not restore fixture geometry");
        } finally {if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);}
    }
    public static void Toggle(IntPtr expectedForeground) {
        if(expectedForeground==IntPtr.Zero||GetForegroundWindow()!=expectedForeground)
            throw new Exception("Refusing to send a key outside the synthetic focus window");
        foreach(int k in new[]{0x10,0x11,0x12,0x78})
            if(GetAsyncKeyState(k)<0)throw new Exception("Release held keys before using the fixture");
        keybd_event(0x11,0,0,UIntPtr.Zero);keybd_event(0x10,0,0,UIntPtr.Zero);
        keybd_event(0x78,0,0,UIntPtr.Zero);keybd_event(0x78,0,2,UIntPtr.Zero);
        keybd_event(0x10,0,2,UIntPtr.Zero);keybd_event(0x11,0,2,UIntPtr.Zero);
    }
}
