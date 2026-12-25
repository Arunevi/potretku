#!/usr/bin/env python3
"""Mengubah foto menjadi piksel mentah untuk `cargo run --example wajah`: u32 lebar, u32 tinggi, lalu RGBA.

Pakai: mentah.py <folder> <sisi terpanjang> <jumlah> > file
"""
import struct
import sys
from pathlib import Path

from PIL import Image

for f in sorted(Path(sys.argv[1]).glob("*.jpg"))[: int(sys.argv[3])]:
    im = Image.open(f).convert("RGBA")
    k = int(sys.argv[2]) / max(im.size)
    im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    sys.stdout.buffer.write(struct.pack("<II", *im.size) + im.tobytes())
