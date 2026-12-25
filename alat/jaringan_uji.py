#!/usr/bin/env python3
"""Perantara antara HP uji dan layanan NAS, supaya jaringannya bisa dibuat lambat atau putus.

Pakai: jaringan_uji.py <port masuk> <port NAS> <berkas keadaan>
Isi berkas keadaan: "putus", atau kecepatan kirim dalam MB per detik. 0 berarti secepatnya.
Jumlah byte dari HP ditulis ke <berkas keadaan>.byte.
"""
import socket
import sys
import threading
import time
from pathlib import Path

masuk, nas, berkas = int(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
keadaan = "0"
terkirim = 0
terbuka = set()
kunci = threading.Lock()


def salin(dari, ke, dihitung):
    global terkirim
    try:
        while data := dari.recv(65536):
            if dihitung:
                with kunci:
                    terkirim += len(data)
                laju = 0 if keadaan == "putus" else float(keadaan)
                if laju:
                    time.sleep(len(data) / laju / 1e6)
            ke.sendall(data)
    except OSError:
        pass
    for s in (dari, ke):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def layani(hp):
    try:
        tujuan = socket.create_connection(("127.0.0.1", nas))
    except OSError:
        hp.close()
        return
    terbuka.update((hp, tujuan))
    t = threading.Thread(target=salin, args=(tujuan, hp, False), daemon=True)
    t.start()
    salin(hp, tujuan, True)
    t.join()
    for s in (hp, tujuan):
        terbuka.discard(s)
        s.close()


def awasi():
    global keadaan
    while True:
        try:
            baru = berkas.read_text().strip() or keadaan
        except OSError:
            baru = keadaan
        if baru == "putus" and keadaan != "putus":
            keadaan = baru
            for s in list(terbuka):
                try:
                    s.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
        keadaan = baru
        Path(f"{berkas}.byte").write_text(str(terkirim))
        time.sleep(0.1)


threading.Thread(target=awasi, daemon=True).start()
server = socket.create_server(("127.0.0.1", masuk))
while True:
    s, _ = server.accept()
    if keadaan == "putus":
        s.close()
    else:
        threading.Thread(target=layani, args=(s,), daemon=True).start()
