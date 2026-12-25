#!/usr/bin/env python3
"""Menyusun tangkapan layar emulator jadi lembar kecil, lalu mencetaknya sebagai base64 ke log.

Pakai: lembar_gambar.py <folder> [per lembar] [lebar]
`lebar` untuk layar komputer, yang gambarnya mendatar.
"""
import base64
import io
import sys
from pathlib import Path

from PIL import Image

per = int(sys.argv[2]) if len(sys.argv) > 2 else 6
ukuran = (900, round(900 * 773 / 1280)) if "lebar" in sys.argv else (420, 933)
files = sorted(Path(sys.argv[1]).glob("*.png"))
for n in range(0, len(files), per):
    gambar = [Image.open(f).convert("RGB").resize(ukuran, Image.LANCZOS) for f in files[n : n + per]]
    lembar = Image.new("RGB", ((ukuran[0] + 10) * len(gambar), ukuran[1]), (120, 120, 130))
    for i, g in enumerate(gambar):
        lembar.paste(g, ((ukuran[0] + 10) * i, 0))
    out = io.BytesIO()
    lembar.save(out, "JPEG", quality=72)
    data = base64.b64encode(out.getvalue()).decode()
    print(f"LEMBAR {n // per} {' '.join(f.stem for f in files[n : n + per])}")
    for i in range(0, len(data), 4000):
        print(f"ISI {n // per} {data[i : i + 4000]}")
