using System;
using System.Runtime.InteropServices;
public static class OmniboxFixture {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct GuiThread { public int size,flags; public IntPtr active,focus,capture,menu,moveSize,caret; public Rect caretRect; }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint command);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint id,ref GuiThread info);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] static extern IntPtr SetText(IntPtr h,uint msg,IntPtr word,string text,uint flags,uint ms,out UIntPtr result);
    public static int PopupHeight(IntPtr owner) {
        var popup=IntPtr.Zero;
        while((popup=FindWindowEx(IntPtr.Zero,popup,"NOIVARDSuggestions",null))!=IntPtr.Zero) {
            Rect r;
            if(GetWindow(popup,4)==owner && IsWindowVisible(popup) && GetWindowRect(popup,out r)) return r.B-r.T;
        }
        return 0;
    }
    public static bool Focused(IntPtr owner,int id) {
        var e=GetDlgItem(owner,id);
        uint process, thread=GetWindowThreadProcessId(owner,out process);
        var gui=new GuiThread{size=Marshal.SizeOf(typeof(GuiThread))};
        return e!=IntPtr.Zero && IsWindowVisible(e) && ServiceSmoke.BelongsTo(ServiceSmoke.GetForegroundWindow(),owner) &&
               thread!=0 && GetGUIThreadInfo(thread,ref gui) && gui.focus==e;
    }
    public static string EditText(IntPtr owner,int id) {
        var e=GetDlgItem(owner,id);
        return e!=IntPtr.Zero && IsWindowVisible(e) ? ServiceSmoke.Title(e) : "";
    }
    public static void Input(IntPtr owner,int id,string value) {
        UIntPtr result;
        if(!Focused(owner,id) || SetText(GetDlgItem(owner,id),0xc,IntPtr.Zero,value,2,1500,out result)==IntPtr.Zero ||
           EditText(owner,id)!=value) throw new Exception("The expected foreground omnibox edit did not take input");
    }
}
