using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;

// Synthetic loopback traffic only. An acknowledged pulse means the live DOM
// received and handled an SSE message, not that real voice/video works.
public sealed class GameModeFixture : IDisposable {
    sealed class Page {
        public string Token;
        public int Loads, Ack;
    }
    readonly object gate = new object();
    readonly Dictionary<string,Page> pages = new Dictionary<string,Page>(StringComparer.Ordinal);
    readonly List<TcpListener> servers = new List<TcpListener>();
    readonly List<Thread> listeners = new List<Thread>();
    readonly Dictionary<string,string> urls = new Dictionary<string,string>(StringComparer.Ordinal);
    volatile bool stopped, fast;
    int downloads, bytes;
    public const int FileBytes = 12*1024*1024;
    public string BaseUrl { get; private set; }
    public GameModeFixture() {
        // One loopback origin per page. Otherwise long EventSource sockets
        // can fill Chromium's HTTP/1.1 connection pool and starve ack requests.
        foreach (string name in new[]{"active","split","pinned","audio","download","call"}) {
            pages.Add(name,new Page());
            var server=new TcpListener(IPAddress.Loopback,0);
            server.Start();servers.Add(server);
            urls.Add(name,"http://127.0.0.1:"+((IPEndPoint)server.LocalEndpoint).Port);
            var listener=new Thread(()=>Listen(server));listener.IsBackground=true;
            listeners.Add(listener);listener.Start();
        }
        BaseUrl=urls["call"];
    }
    public string PageUrl(string name) {return urls[name]+"/page/"+name;}
    public int Loads(string page) { lock(gate) return pages[page].Loads; }
    public int Acks(string page) { lock(gate) return pages[page].Ack; }
    public string Token(string page) { lock(gate) return pages[page].Token; }
    public int DownloadStarts { get {return Volatile.Read(ref downloads);} }
    public int DownloadBytes { get {return Volatile.Read(ref bytes);} }
    public void ReleaseDownload() {fast=true;}
    void Listen(TcpListener server) {
        while(!stopped) {
            try {ThreadPool.QueueUserWorkItem(Serve,server.AcceptTcpClient());}
            catch (SocketException) {if(!stopped) throw;}
            catch (ObjectDisposedException) {if(!stopped) throw;}
        }
    }
    static void Write(NetworkStream stream,string text) {
        var b=Encoding.UTF8.GetBytes(text);stream.Write(b,0,b.Length);
    }
    static string Line(NetworkStream stream) {
        var s=new StringBuilder();
        for(int i=0;i<8192;i++) {
            int b=stream.ReadByte();
            if(b<0 || b==10) return s.ToString().TrimEnd('\r');
            s.Append((char)b);
        }
        return "";
    }
    static void Header(NetworkStream s,string status,string type,string extra) {
        Write(s,"HTTP/1.1 "+status+"\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Type: "+type+"\r\n"+extra+"\r\n");
    }
    static void Empty(NetworkStream s,string status) {Header(s,status,"text/plain","Content-Length: 0\r\n");}
    void Serve(object wire) {
        using(var client=(TcpClient)wire) {
            try {
                client.ReceiveTimeout=4000;client.SendTimeout=4000;
                var s=client.GetStream();
                var request=Line(s).Split(' ');
                if(request.Length!=3 || request[0]!="GET")return;
                for(int i=0;i<=100;i++){if(Line(s).Length==0)break;if(i==100)return;}
                var p=request[1].Split('/');
                if(p.Length==2 && p[1]=="attachment") {
                    Interlocked.Increment(ref downloads);
                    var block=new byte[64*1024];
                    for(int i=0;i<block.Length;i++)block[i]=(byte)'Q';
                    Header(s,"200 OK","application/octet-stream","Content-Disposition: attachment; filename=game-fixture.txt\r\nContent-Length: "+FileBytes+"\r\n");
                    for(int i=0;i<FileBytes && !stopped;i+=block.Length) {
                        s.Write(block,0,block.Length);Interlocked.Add(ref bytes,block.Length);
                        if(!fast)Thread.Sleep(650);
                    }
                    return;
                }
                if(p.Length<3 || !pages.ContainsKey(p[2])){Empty(s,"404 Not Found");return;}
                var page=p[2];var state=pages[page];
                if(p.Length==3 && p[1]=="page") {
                    string token;
                    lock(gate){state.Loads++;state.Ack=0;token=state.Token=Guid.NewGuid().ToString("N");}
                    string title="Probe-"+page+"-"+token;
                    string button=page=="download" ? "<a href='/attachment' download>Start synthetic attachment</a>" :
                        "<button id='one'>Start/continue fixture</button>";
                    string music=page!="audio" ? "" :
                        "one.onclick=async()=>{const a=new AudioContext(),o=a.createOscillator(),v=a.createGain();v.gain.value=.02;o.frequency.value=220;o.connect(v).connect(a.destination);o.start();await a.resume();window.fixtureAudio=a;document.title+='-Sound';};";
                    string body="<!doctype html><meta charset=utf-8><link rel=icon href='data:,'><title>"+title+"</title>"+
                        "<style>html,body,button,a{width:100%;height:100%;margin:0;display:block}</style>"+button+
                        "<script>const e=new EventSource('/pulse/"+page+"/"+token+"');e.onmessage=(x)=>fetch('/ack/"+page+"/"+token+"/'+x.data).catch(()=>{});"+music+"</script>";
                    Header(s,"200 OK","text/html; charset=utf-8","Content-Length: "+Encoding.UTF8.GetByteCount(body)+"\r\n");
                    Write(s,body);return;
                }
                if(p.Length>=4) {
                    lock(gate)if(state.Token!=p[3]){Empty(s,"404 Not Found");return;}
                    if(p.Length==5 && p[1]=="ack") {
                        int serial;
                        if(Int32.TryParse(p[4],NumberStyles.None,CultureInfo.InvariantCulture,out serial) && serial>0)
                            lock(gate)if(state.Token==p[3])state.Ack=Math.Max(state.Ack,serial);
                        Empty(s,"204 No Content");return;
                    }
                    if(p.Length==4 && p[1]=="pulse") {
                        int serial;
                        lock(gate)serial=state.Ack;
                        Header(s,"200 OK","text/event-stream","");
                        while(!stopped) {
                            lock(gate)if(state.Token!=p[3])return;
                            Write(s,"id: "+(++serial)+"\ndata: "+serial+"\n\n");
                            Thread.Sleep(550);
                        }
                        return;
                    }
                }
                Empty(s,"404 Not Found");
            } catch(IOException) {} catch(SocketException) {}
        }
    }
    public void Dispose(){stopped=true;foreach(var s in servers)s.Stop();foreach(var l in listeners)l.Join(2000);}
}

// Only opaque pixels inside the exact foreground browser menu, never saved.
public static class GameModeMenu {
    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    struct Rect {public int L,T,R,B;}
    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    struct Point {public int X,Y;}
    [System.Runtime.InteropServices.DllImport("user32.dll",CharSet=System.Runtime.InteropServices.CharSet.Unicode)]
    static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint how);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [System.Runtime.InteropServices.DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [System.Runtime.InteropServices.DllImport("dwmapi.dll")] static extern int DwmFlush();
    public static IntPtr Handle(IntPtr owner) {
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowEx(IntPtr.Zero,h,"NOIVARDPopup","NOIVARD — Меню"))!=IntPtr.Zero)
            if(GetWindow(h,4)==owner && IsWindowVisible(h))return h;
        return IntPtr.Zero;
    }
    public static ulong Sample(IntPtr owner,IntPtr menu) {
        if(menu==IntPtr.Zero || menu!=Handle(owner) || !ServiceSmoke.BelongsTo(GetForegroundWindow(),owner))
            throw new Exception("Missing foreground browser-owned menu");
        var old=SetThreadDpiAwarenessContext((IntPtr)(-4));
        var dc=IntPtr.Zero;
        try {
            Rect r;if(!GetWindowRect(menu,out r) || r.R-r.L<100 || r.B-r.T<80)
                throw new Exception("Missing menu bounds");
            dc=GetDC(IntPtr.Zero);if(dc==IntPtr.Zero)throw new Exception("Cannot sample owned menu");
            DwmFlush();
            ulong sig=1469598103934665603UL;int n=0;
            for(int y=r.T+14;y<r.B-14;y+=3)
                for(int x=r.L+(r.R-r.L)/3;x<r.R-14;x+=3) {
                    if(WindowFromPoint(new Point{X=x,Y=y})!=menu)continue;
                    uint pixel=GetPixel(dc,x,y);
                    if(pixel==0xffffffff)continue;
                    unchecked {sig=(sig^pixel)*1099511628211UL;}n++;
                }
            if(n<200)throw new Exception("Menu is not fully visible on the disposable desktop");
            return sig;
        } finally {
            if(dc!=IntPtr.Zero)ReleaseDC(IntPtr.Zero,dc);
            if(old!=IntPtr.Zero)SetThreadDpiAwarenessContext(old);
        }
    }
}
