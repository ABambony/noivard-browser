// In-process loopback fixture. No HTTP.sys registration, external network,
// third-party packages, browser instrumentation, input capture or real profile.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;

public sealed class RestoredTabsOrigin : IDisposable {
    readonly TcpListener listener = new TcpListener(IPAddress.Loopback, 0);
    readonly object gate = new object();
    readonly int[] counts = new int[40];
    readonly string[] tokens = new string[40];
    readonly string prefix = Guid.NewGuid().ToString("N").Substring(0, 8);
    volatile bool stopping;
    Thread loop;
    public string BaseUrl { get; private set; }

    public RestoredTabsOrigin() {
        listener.Start();
        BaseUrl = "http://127.0.0.1:" + ((IPEndPoint)listener.LocalEndpoint).Port;
        loop = new Thread(Accept); loop.IsBackground = true; loop.Start();
    }
    public string Url(int tab) {
        if (tab < 0 || tab >= counts.Length) throw new ArgumentOutOfRangeException("tab");
        return BaseUrl + "/t/" + tab.ToString("D2", CultureInfo.InvariantCulture);
    }
    public int[] Counts() { lock(gate) return (int[])counts.Clone(); }
    public string Title(int tab) { lock(gate) return tokens[tab]; }
    public void Dispose() {
        stopping = true; listener.Stop(); loop.Join(2000);
    }
    void Accept() {
        try {
            while (!stopping) {
                var client = listener.AcceptTcpClient();
                // Chromium may pre-connect, so a socket with no request must not
                // stall a real document request on a different connection.
                ThreadPool.QueueUserWorkItem(Serve,client);
            }
        } catch (SocketException) { if (!stopping) throw; }
          catch (ObjectDisposedException) { if (!stopping) throw; }
    }
    static string RequestLine(NetworkStream s) {
        var line = new List<byte>();
        for (int i=0; i<8192; ++i) {
            int c=s.ReadByte();
            if (c<0) return "";
            if (c==10) return Encoding.ASCII.GetString(line.ToArray()).TrimEnd('\r');
            line.Add((byte)c);
        }
        return "";
    }
    void Serve(object state) {
        using (var client=(TcpClient)state) {
            try {
                client.ReceiveTimeout=4000; client.SendTimeout=4000;
                var s=client.GetStream();
                var request=RequestLine(s).Split(' ');
                if (request.Length!=3) return;
                // Drain HTTP headers before closing, avoiding a TCP reset with
                // unread request bytes. We serve GET only and accept no body.
                for(int i=0;i<=100;i++) {
                    if (RequestLine(s).Length==0) break;
                    if(i==100) return;
                }
                string path=request[1], body="", status="404 Not Found";
                int id;
                if(request[0]=="GET" && path.Length==5 && path.StartsWith("/t/",StringComparison.Ordinal)
                    && Int32.TryParse(path.Substring(3),NumberStyles.None,CultureInfo.InvariantCulture,out id)
                    && id>=0 && id<counts.Length) {
                    string title;
                    lock(gate) {
                        ++counts[id];
                        title="Lazy-"+prefix+"-"+id+"-"+counts[id];
                        tokens[id]=title;
                    }
                    status="200 OK";
                    body="<!doctype html><meta charset=utf-8><link rel=icon href='data:,'><title>"+title+"</title><p>"+title+"</p>";
                }
                byte[] payload=Encoding.ASCII.GetBytes(body);
                byte[] header=Encoding.ASCII.GetBytes("HTTP/1.1 "+status+"\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: "+payload.Length+"\r\n\r\n");
                s.Write(header,0,header.Length); s.Write(payload,0,payload.Length);
            } catch(IOException) { /* A client can abandon a speculative socket. */ }
              catch(SocketException) { }
        }
    }
}
