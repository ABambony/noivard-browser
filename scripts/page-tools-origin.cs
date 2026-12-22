using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;

public sealed class PageToolsOrigin : IDisposable {
    readonly TcpListener listener=new TcpListener(IPAddress.Loopback,0);
    readonly Thread accept;
    readonly ManualResetEventSlim flip=new ManualResetEventSlim(false);
    readonly object gate=new object();
    readonly Dictionary<string,int> docs=new Dictionary<string,int>();
    readonly string guardPath,guardProofPath,guardProofBody,privatePath;
    volatile bool ending;
    int changed, duplex;
    public string Url {get; private set;}
    public bool Changed {get{return Volatile.Read(ref changed)>0;}}
    public bool ListeningForFlip {get{return Volatile.Read(ref duplex)>0;}}
    public PageToolsOrigin() : this(null) {}
    public PageToolsOrigin(string guardNonce) {
        if(guardNonce!=null){
            if(!System.Text.RegularExpressions.Regex.IsMatch(guardNonce,@"\A[0-9a-f]{32}\z"))
                throw new ArgumentException("Invalid synthetic translation guard nonce");
            guardPath="/translation-guard-"+guardNonce;
            privatePath="/translate-private-"+guardNonce;
            guardProofPath="/translation-guard-proof-"+guardNonce;
            guardProofBody="NOIVARD-translation-guard-ready-"+guardNonce;
        }
        listener.Start();
        Url="http://127.0.0.1:"+((IPEndPoint)listener.LocalEndpoint).Port;
        accept=new Thread(Loop);accept.IsBackground=true;accept.Start();
    }
    public int Loads(string route){lock(gate){int n;return docs.TryGetValue(route,out n)?n:0;}}
    public void Rewrite(){flip.Set();}
    void Loop(){
        while(!ending){
            try{ThreadPool.QueueUserWorkItem(Serve,listener.AcceptTcpClient());}
            catch(SocketException){if(!ending)throw;}
            catch(ObjectDisposedException){if(!ending)throw;}
        }
    }
    static void Write(NetworkStream s,string text){var b=Encoding.UTF8.GetBytes(text);s.Write(b,0,b.Length);}
    static string Line(NetworkStream s){
        var b=new StringBuilder();
        for(int i=0;i<8192;i++){
            int c=s.ReadByte();if(c<0||c==10)return b.ToString().TrimEnd('\r');b.Append((char)c);
        }
        return "";
    }
    static void Reply(NetworkStream s,string status,string body){
        Write(s,"HTTP/1.1 "+status+"\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: "+Encoding.UTF8.GetByteCount(body)+"\r\n\r\n"+body);
    }
    // This page is only served by the nonce-scoped synthetic translation
    // fixture. It never reports selection text, URLs, or browsing state.
    const string PrivateWitnessPage=@"<title>Probe-Private-Translation</title>
<p id='box'><span id='snippet'>Ordinary selected thyme</span><small>Neighbor Cedar</small></p>
<textarea id='typed'>Editable Amber</textarea><span hidden>Hidden Rowan</span>
<script>
const snippet = document.getElementById('snippet');
let serial = 0, pendingLeft = 0;
function selected() {
    const s = getSelection();
    if (!s || s.rangeCount !== 1) return 'range-count';
    if (s.isCollapsed) return 'collapsed';
    return s.toString() === snippet.textContent && s.getRangeAt(0).intersectsNode(snippet) ? 'ready' : 'mismatch';
}
function report(kind, n, category) {
    if (n >= 1 && n <= 4) fetch(location.pathname + '/' + kind + '/' + n + '/' + category,
        {cache:'no-store'}).catch(() => {});
}
snippet.addEventListener('mousedown', e => {
    if (e.isTrusted && e.button === 0 && e.target === snippet) pendingLeft = ++serial;
});
snippet.addEventListener('mouseup', e => {
    if (!e.isTrusted || e.button !== 0 || e.target !== snippet) return;
    const n = pendingLeft;
    pendingLeft = 0;
    if (n !== 0) requestAnimationFrame(() => {
        if (serial === n) report('selection', n, selected());
    });
});
addEventListener('contextmenu', e => {
    if (e.isTrusted) report('context', serial, e.target === snippet ? selected() : 'hit');
});
addEventListener('keydown', e => {
    if (e.isTrusted && e.code === 'KeyY' && e.ctrlKey && e.altKey &&
        !e.shiftKey && !e.metaKey && !e.repeat && !e.isComposing) report('chord', serial, selected());
}, true);
</script>";
    void Serve(object state){
        using(var c=(TcpClient)state){
            try {
                c.ReceiveTimeout=4000;c.SendTimeout=4000;
                var s=c.GetStream();var request=Line(s).Split(' ');
                if(request.Length!=3||request[0]!="GET")return;
                bool iframe=false;
                for(int i=0;i<=100;i++){
                    var header=Line(s);
                    if(header==String.Empty)break;
                    if(i==100)return;
                    if(header.Equals("Sec-Fetch-Dest: iframe",StringComparison.OrdinalIgnoreCase))iframe=true;
                }
                string path=request[1];
                if(guardPath!=null && path==guardPath){
                    // The pre-fence browser has exactly one inert local document:
                    // no redirects, network subresources, scripts or user text.
                    Reply(s,"200 OK","<!doctype html><meta charset=utf-8><title>Probe-Translation-Guard</title><link rel=icon href='data:,'><p>Local test fixture.</p>");
                    lock(gate){int n;docs.TryGetValue(path,out n);docs[path]=n+1;}
                    return;
                }
                if(guardProofPath!=null && path==guardProofPath){
                    bool ready=Loads(guardPath)==1;
                    Reply(s,ready ? "200 OK" : "404 Not Found",ready ? guardProofBody : "");
                    return;
                }
                if(privatePath!=null && path.StartsWith(privatePath+"/",StringComparison.Ordinal)){
                    string marker=path.Substring(privatePath.Length+1);
                    bool accepted=false;
                    if(System.Text.RegularExpressions.Regex.IsMatch(marker,@"\A(?:selection|context|chord)/[1-4]/(?:ready|hit|range-count|collapsed|mismatch)\z")){
                        lock(gate){
                            int current;
                            if(docs.TryGetValue(privatePath,out current) && current==1){
                                int count;docs.TryGetValue(path,out count);docs[path]=count+1;
                                accepted=true;
                            }
                        }
                    }
                    Reply(s,accepted ? "204 No Content" : "404 Not Found","");return;
                }
                if(path=="/translate-frame-shell"){
                    Reply(s,"200 OK","<!doctype html><style>body{margin:0}iframe{display:block;border:0;width:100vw;height:100vh}</style><iframe src='/translate-frame-same'></iframe>");
                    return;
                }
                if(path=="/translate-frame-same" && iframe){
                    Reply(s,"200 OK","<!doctype html><style>body{margin:0;font:22px Segoe UI}span{position:absolute;left:18%;width:36%;top:20.8333vh;transform:translateY(-50%);text-align:center;user-select:all}</style><span id='child'>Synthetic child fern</span><script>child.onmouseup=()=>requestAnimationFrame(()=>{if(getSelection().toString()===child.textContent)top.document.title='Probe-Child-Selected';});addEventListener('keydown',e=>{if(e.isTrusted&&e.code==='KeyY'&&e.ctrlKey&&e.altKey&&!e.repeat&&getSelection().toString()===child.textContent)fetch('/translate-child-chord',{cache:'no-store'});},true);</script>");
                    return;
                }
                if(path=="/translate-child-chord" ||
                   System.Text.RegularExpressions.Regex.IsMatch(path,@"\A/translate-mutation-[1-4]\z")){
                    lock(gate){int n;docs.TryGetValue(path,out n);docs[path]=n+1;}
                    Reply(s,"204 No Content","");return;
                }
                if(path=="/changed"){Interlocked.Increment(ref changed);Reply(s,"204 No Content","");return;}
                if(System.Text.RegularExpressions.Regex.IsMatch(path,@"\A/translate-context-[1-4]-(ready|hit|range-count|collapsed|mismatch)\z")){
                    lock(gate){int n;docs.TryGetValue(path,out n);docs[path]=n+1;}
                    Reply(s,"204 No Content","");return;
                }
                if(path=="/flip"){
                    Interlocked.Exchange(ref duplex,1);
                    Write(s,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
                    if(flip.Wait(115000)&&!ending)Write(s,"data: apply\n\n");
                    return;
                }
                if(path!="/a"&&path!="/b"&&path!="/sleep"&&path!="/translate" &&
                   path!="/translate-frame-same"&&path!="/translate-frame-nested"&&path!=privatePath){Reply(s,"404 Not Found","");return;}
                lock(gate){int n;docs.TryGetValue(path,out n);docs[path]=n+1;}
                const string page="<!doctype html><meta charset=utf-8><link rel=icon href='data:,'><style>body{margin:0;font:22px Segoe UI}#jump{margin-top:1700px}#box,#typed{height:46vh;width:100%;display:block;box-sizing:border-box;margin:0}#box{position:relative}#snippet{position:absolute;left:18%;width:36%;top:16vh;transform:translateY(-50%);text-align:center;white-space:nowrap;user-select:all}#box small{position:absolute;left:32%;bottom:10%}</style>";
                if(path==privatePath){Reply(s,"200 OK",page+PrivateWitnessPage);return;}
                string body;
                switch(path){
                    case "/a":body="<title>Probe-A</title><p>Ordinary local page</p><p hidden>Hidden Thistle</p><input value='Form Acorn'><textarea>Editable Hemlock</textarea><div contenteditable>Editor Maple</div><span aria-hidden='true' style='display:none'>Hidden Lilac</span>";break;
                    case "/b":body="<title>Probe-B</title><p id='stale'>Stale Eucalyptus</p><p id='jump'>Cobble Prism</p><div style='height:900px'></div><script>const e=new EventSource('/flip');e.onmessage=()=>{stale.textContent='Updated document';document.title='Probe-B-Changed';fetch('/changed');e.close();};addEventListener('scroll',()=>{if(scrollY>1000)document.title='Probe-B-Jump';});</script>";break;
                    case "/sleep":body="<title>Probe-Sleep</title><p>Unloaded Citron</p>";break;
                    default:body="<title>Probe-Translate</title><p id='box'><span id='snippet'>Ordinary selected thyme</span><small>Neighbor Cedar</small></p><textarea id='typed'>Editable Amber</textarea><span hidden>Hidden Rowan</span><script>let gestures=0;const selectionState=()=>{const s=getSelection();return !s||s.rangeCount!==1?'range-count':s.isCollapsed?'collapsed':s.toString()!==snippet.textContent?'mismatch':'ready';};snippet.addEventListener('mousedown',e=>{if(e.button===0)++gestures;});snippet.addEventListener('mouseup',e=>{if(e.button!==0||gestures<1||gestures>4)return;const n=gestures;requestAnimationFrame(()=>{if(n===gestures){const state=selectionState();document.title=(state==='ready'?'Probe-Selected-':'Probe-Selection-'+state+'-')+n;}});});typed.onfocus=()=>{typed.select();document.title='Probe-Editable';};addEventListener('contextmenu',e=>{const category=e.target!==snippet?'hit':selectionState();if(gestures>=1&&gestures<=4)fetch('/translate-context-'+gestures+'-'+category,{cache:'no-store'}).catch(()=>{});});</script>";break;
                }
                if(path=="/translate"){
                    // This later page listener actually replaces the range
                    // during the key dispatch. Only the earlier isolated
                    // snapshot may appear in the browser-owned preview.
                    body+="<script>addEventListener('keydown',e=>{if(!e.isTrusted||e.code!=='KeyY'||!e.ctrlKey||!e.altKey||e.repeat||gestures<1||gestures>4||selectionState()!=='ready')return;const n=document.querySelector('#box small');const r=document.createRange();r.selectNodeContents(n);const s=getSelection();s.removeAllRanges();s.addRange(r);if(s.toString()===n.textContent)fetch('/translate-mutation-'+gestures,{cache:'no-store'});},true);</script>";
                }
                if(path=="/translate-frame-same" || path=="/translate-frame-nested"){
                    string frame=path=="/translate-frame-same"?"/translate-frame-same":"/translate-frame-shell";
                    body+="<iframe style='position:absolute;top:50vh;left:0;width:100vw;height:48vh;border:0' src='"+frame+"'></iframe>";
                }
                Reply(s,"200 OK",page+body);
            }catch(IOException){}catch(SocketException){}
        }
    }
    public void Dispose(){ending=true;flip.Set();listener.Stop();accept.Join(2000);}
}
