#!/usr/bin/env python3
"""Server berkas untuk uji pembaruan. File bernama putus.apk sengaja terputus di tengah saat pertama diminta.

Pakai: server_uji.py <port> <folder>
"""
import re
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Berkas(BaseHTTPRequestHandler):
    def do_GET(self):
        f = Path(sys.argv[2], Path(self.path).name)
        if not f.is_file():
            return self.send_error(404)
        isi = f.read_bytes()
        dari = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range", ""))
        awal = int(dari[1]) if dari else 0
        self.send_response(206 if dari else 200)
        self.send_header("Content-Length", str(len(isi) - awal))
        if dari:
            self.send_header("Content-Range", f"bytes {awal}-{len(isi) - 1}/{len(isi)}")
        self.end_headers()
        akhir = len(isi) * 2 // 5 if f.name == "putus.apk" and not dari else len(isi)
        self.wfile.write(isi[awal:akhir])
        self.close_connection = True


ThreadingHTTPServer(("", int(sys.argv[1])), Berkas).serve_forever()
