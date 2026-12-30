"""Stands in for the host of the groups, with a real one's distance.

    host.py FOLDER PORT [--delay MS] [--rate MBIT] [--silent] [--log FILE]

A new connection costs two round trips more, as TCP and TLS 1.3 do. --silent takes calls and never answers.
"""
import argparse, os, re, socketserver, threading, time

p = argparse.ArgumentParser(); p.add_argument("folder"); p.add_argument("port", type=int); p.add_argument("--delay", type=float, default=0)
p.add_argument("--rate", type=float, default=0); p.add_argument("--silent", action="store_true"); p.add_argument("--log"); a = p.parse_args()
line = threading.Lock(); free = [0.0]

class One(socketserver.StreamRequestHandler):
    disable_nagle_algorithm = True
    def handle(self):
        if a.silent: time.sleep(60); return
        time.sleep(a.delay / 500)
        while True:
            head = b""
            while not head.endswith(b"\r\n\r\n"):
                l = self.rfile.readline()
                if not l: return
                head += l
            time.sleep(a.delay / 1000); name = re.match(rb"GET /([0-9a-f]{32}) ", head)
            if a.log: open(a.log, "ab").write(head)
            path = os.path.join(a.folder, name[1].decode()) if name else ""
            body = open(path, "rb").read() if os.path.exists(path) else b""
            if a.rate:  # one line for everyone
                with line: free[0] = max(free[0], time.time()) + len(body) * 8 / a.rate / 1e6; until = free[0]
                time.sleep(max(0, until - time.time()))
            self.wfile.write(b"HTTP/1.1 %s\r\nContent-Length: %d\r\nCache-Control: public, max-age=31536000, immutable\r\n\r\n" % (b"200 OK" if body else b"404 Not Found", len(body)) + body)

class Host(socketserver.ThreadingTCPServer): allow_reuse_address = True; daemon_threads = True; request_queue_size = 64
Host(("127.0.0.1", a.port), One).serve_forever()
