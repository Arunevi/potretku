#!/usr/bin/env python3
"""Menulis terbaru.json, daftar versi terbaru yang dibaca aplikasi untuk memperbarui diri.

Pakai: buat_daftar_versi.py <perangkat> <file> <versi> <url> <catatan.md> [daftar lama] > terbaru.json

Satu daftar berisi semua perangkat ("android", "mac", "windows"). Setiap rilis membawa bagian
perangkat lain dari daftar lama, jadi rilis HP tidak menghapus versi komputer dan sebaliknya.
Tanda tangan untuk aplikasi komputer diambil dari TANDA (lihat tanda_komputer.py).
"""
import hashlib
import json
import os
import re
import sys

perangkat, file, versi, url, catatan, *lama = sys.argv[1:]
isi = open(file, "rb").read()
kode = 0
for n in versi.split("."):
    kode = kode * 100 + int(n)  # rumusnya sama dengan versionCode di android/app/build.gradle.kts
baru = [re.sub(r"[*`]", "", b[2:]).strip() for b in open(catatan, encoding="utf-8").read().splitlines() if b.startswith("- ")]
if not baru:
    sys.exit(f"{catatan} harus punya baris yang diawali '- '.")

daftar = json.load(open(lama[0])) if lama else {}
daftar[perangkat] = {"versi": versi, "kode": kode, "url": url, "ukuran": len(isi), "sha256": hashlib.sha256(isi).hexdigest(), "baru": baru}
if tanda := os.environ.get("TANDA"):
    daftar[perangkat]["tanda"] = tanda
json.dump(daftar, sys.stdout, ensure_ascii=False, indent=1)
