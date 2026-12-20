"""Local Windows smoke-test server. Support byte ranges for WebView2 resume."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from time import sleep


class Handler(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path not in ("/slow.txt", "/cancel.txt"):
            return super().do_GET()
        size = 8 * 1024 * 1024
        start = int(self.headers.get("Range", "bytes=0-").split("=")[1].split("-")[0])
        self.send_response(206 if start else 200)
        if start:
            self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("ETag", '"noivard-test"')
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Length", str(size - start))
        self.end_headers()
        try:
            while start < size:
                chunk = min(65536, size - start)
                self.wfile.write(b"N" * chunk)
                start += chunk
                sleep(0.06)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass


ThreadingHTTPServer(("127.0.0.1", 17836), Handler).serve_forever()
