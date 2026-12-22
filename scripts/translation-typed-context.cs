// Fixture-only typed Microsoft WebView2 SDK A/B. No provider, clipboard,
// selection text getters, or arbitrary navigation. Never shipped.
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

static class TypedContext {
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr child);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra);
    const string AtomicTitle="Probe-Selected-1";

    static void VerifyImage(CoreWebView2 engine,string file,string digest,string version) {
        using(var browser=Process.GetProcessById(checked((int)engine.BrowserProcessId))) {
            var actual=browser.MainModule.FileName;
            if(!String.Equals(Path.GetFullPath(actual),file,StringComparison.OrdinalIgnoreCase) ||
               FileVersionInfo.GetVersionInfo(actual).FileVersion!=version)
                throw new InvalidOperationException();
            using(var sha=SHA256.Create())using(var input=File.OpenRead(actual)) {
                var hash=BitConverter.ToString(sha.ComputeHash(input)).Replace("-","").ToLowerInvariant();
                if(hash!=digest || browser.HasExited)throw new InvalidOperationException();
            }
        }
    }

    static async Task<T> Within<T>(Task<T> work) {
        if(await Task.WhenAny(work,Task.Delay(4000))!=work)throw new TimeoutException();
        return await work;
    }

    static async Task Click(Form form,WebView2 view,double x,double y,bool right) {
        Point p=view.PointToScreen(new Point((int)(x*view.Width),(int)(y*view.Height)));
        IntPtr hit=WindowFromPoint(p);
        if(GetForegroundWindow()!=form.Handle || (hit!=view.Handle && !IsChild(view.Handle,hit)) ||
           !SetCursorPos(p.X,p.Y))throw new InvalidOperationException();
        mouse_event(right?8u:2u,0,0,0,UIntPtr.Zero);
        try{await Task.Delay(40);}
        finally{mouse_event(right?16u:4u,0,0,0,UIntPtr.Zero);}
    }

    // This expression reads only title markers on this fixture's same-origin
    // frame tree. The native SDK callback never inspects SelectionText.
    const string DocumentAt="(()=>{let d=document;for(let i=0;i<DEPTH;i++){const f=d.querySelector('iframe');if(!f||!f.contentDocument)return null;d=f.contentDocument;}return d.title;})()";
    static async Task AwaitTitle(CoreWebView2 engine,int depth,string title) {
        var timer=Stopwatch.StartNew();
        string script=DocumentAt.Replace("DEPTH",depth.ToString(System.Globalization.CultureInfo.InvariantCulture));
        do {
            if(await Within(engine.ExecuteScriptAsync(script))=="\""+title+"\"")return;
            await Task.Delay(50);
        } while(timer.ElapsedMilliseconds<4000);
        throw new TimeoutException();
    }

    static async Task<string> Probe(Form form,WebView2 view,string address,int depth,Action<string> phase) {
        phase("navigation");
        var engine=view.CoreWebView2;
        var ready=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        EventHandler<CoreWebView2NavigationCompletedEventArgs> nav=(s,e)=>ready.TrySetResult(e.IsSuccess);
        engine.NavigationCompleted+=nav;
        try {
            engine.Navigate(address);
            if(!await Within(ready.Task))throw new InvalidOperationException();
        } finally{engine.NavigationCompleted-=nav;}
        phase("document");
        await AwaitTitle(engine,depth,"Probe-Translate");
        phase("focus");
        for(int i=0;i<30 && GetForegroundWindow()!=form.Handle;i++) {
            form.Activate();
            await Task.Delay(70);
        }
        phase("input");
        await Click(form,view,.80,.16,false);
        await Task.Delay(50);
        await Click(form,view,.36,.16,false);
        phase("selection");
        await AwaitTitle(engine,depth,AtomicTitle);
        phase("menu");

        var result=new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
        EventHandler<CoreWebView2ContextMenuRequestedEventArgs> menu=(s,e)=>{
            try {
                var t=e.ContextMenuTarget;
                string code=(t.IsRequestedForMainFrame?"m1":"m0")+
                    (t.HasSelection?"s1":"s0")+(t.IsEditable?"e1":"e0")+
                    (t.Kind==CoreWebView2ContextMenuTargetKind.SelectedText?"k1":"k0")+
                    (String.IsNullOrEmpty(t.FrameUri)?"u0":
                        (String.Equals(t.PageUri,t.FrameUri,StringComparison.Ordinal)?"u1":"u2"));
                e.Handled=true;
                result.TrySetResult(code);
            } catch { result.TrySetException(new InvalidOperationException()); }
        };
        engine.ContextMenuRequested+=menu;
        try {
            await Click(form,view,.36,.16,true);
            return await Within(result.Task);
        } finally{engine.ContextMenuRequested-=menu;}
    }

    static async Task<string> ProbeChild(Form form,WebView2 view,string address,int depth) {
        string phase="navigation";
        try{return await Probe(form,view,address,depth,s=>phase=s);}
        catch{return "failed-"+phase;}
    }

    [STAThread]
    static int Main(string[] args) {
        // All values come from the attested disposable standard user's worker.
        if(args.Length!=5 || !Regex.IsMatch(args[0],@"\Ahttp://127\.0\.0\.1:[1-9][0-9]{0,4}/\z") ||
           !Regex.IsMatch(args[3],@"\A[0-9a-f]{64}\z") || !Regex.IsMatch(args[4],@"\A[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+\z") ||
           !Path.IsPathRooted(args[1]) || !Path.IsPathRooted(args[2]) || !Environment.UserInteractive ||
           Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true")
            return 2;
        SetProcessDPIAware();
        Application.EnableVisualStyles();
        int exit=1;
        using(var form=new Form {Text="NOIVARD typed context diagnostic",ClientSize=new Size(900,520),StartPosition=FormStartPosition.CenterScreen})
        using(var view=new WebView2 {Dock=DockStyle.Fill})
        using(var watchdog=new System.Windows.Forms.Timer {Interval=33000}) {
            form.Controls.Add(view);
            watchdog.Tick+=(s,e)=>{watchdog.Stop();form.Close();};
            form.Shown+=async (s,e)=>{
                try {
                    string image=Path.GetFullPath(args[1]);
                    var options=new CoreWebView2EnvironmentOptions();
                    options.AreBrowserExtensionsEnabled=true; // same as ordinary NOIVARD when available
                    var env=await CoreWebView2Environment.CreateAsync(Path.GetDirectoryName(image),args[2],options);
                    await view.EnsureCoreWebView2Async(env);
                    var engine=view.CoreWebView2;
                    VerifyImage(engine,image,args[3],args[4]);
                    if(!String.Equals(env.BrowserVersionString,args[4],StringComparison.Ordinal))throw new InvalidOperationException();
                    engine.Settings.AreDevToolsEnabled=false;
                    engine.NavigationStarting+=(a,b)=>{if(!b.Uri.StartsWith(args[0],StringComparison.Ordinal))b.Cancel=true;};
                    engine.FrameNavigationStarting+=(a,b)=>{if(b.Uri!="about:blank" && !b.Uri.StartsWith(args[0],StringComparison.Ordinal))b.Cancel=true;};
                    engine.NewWindowRequested+=(a,b)=>b.Handled=true;
                    engine.AddWebResourceRequestedFilter("*",CoreWebView2WebResourceContext.All);
                    engine.WebResourceRequested+=(a,b)=>{
                        if(!b.Request.Uri.StartsWith(args[0],StringComparison.Ordinal))
                            b.Response=env.CreateWebResourceResponse(null,403,"Blocked","");
                    };
                    string top=await Probe(form,view,args[0]+"translate",0,unusedPhase=>{});
                    string same=await ProbeChild(form,view,args[0]+"typed-same",1);
                    string nested=await ProbeChild(form,view,args[0]+"typed-nested",2);
                    VerifyImage(engine,image,args[3],args[4]);
                    Console.WriteLine("TYPED_CONTEXT "+args[4]+" "+args[3]+" "+top+" "+same+" "+nested);
                    exit=0;
                } catch{} finally {watchdog.Stop();form.Close();}
            };
            watchdog.Start();
            Application.Run(form);
        }
        return exit;
    }
}
