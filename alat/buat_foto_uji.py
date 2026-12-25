#!/usr/bin/env python3
"""Membuat ribuan foto palsu untuk diuji di emulator. Tidak ada foto asli yang dipakai.

Pakai: buat_foto_uji.py <folder> <jumlah>
"""
import colorsys
import datetime as dt
import math
import random
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

KOTA = [(-6.2, 106.82), (-6.91, 107.61), (-7.8, 110.37), (-8.65, 115.22), (-7.26, 112.75), (-7.94, 112.95), (3.59, 98.67), (1.29, 103.85), (35.68, 139.76)]
UKURAN = [(800, 600), (600, 800), (800, 450), (450, 800), (600, 600), (1200, 400)]


def gambar(seed: int) -> Image.Image:
    """Pemandangan sederhana: langit, matahari, dan beberapa lapis bukit."""
    r = random.Random(seed)
    w, h = r.choice(UKURAN)
    hue = r.random()

    def warna(s, v, d=0.0):
        return tuple(int(c * 255) for c in colorsys.hsv_to_rgb((hue + d) % 1, s, max(v, 0)))

    langit = Image.new("RGB", (1, 2))
    langit.putpixel((0, 0), warna(0.55, 0.75))
    langit.putpixel((0, 1), warna(0.2, 1.0, 0.08))
    im = langit.resize((w, h), Image.BILINEAR)
    d = ImageDraw.Draw(im)
    x, y, k = r.uniform(0.15, 0.85) * w, r.uniform(0.15, 0.5) * h, min(w, h) * r.uniform(0.05, 0.12)
    d.ellipse((x - k, y - k, x + k, y + k), fill=warna(0.1, 1.0, 0.1))
    for lapis in range(4):
        dasar, a, f, p = h * (0.5 + lapis * 0.13), h * 0.07, r.uniform(1, 4), r.random() * 6
        titik = [(i * w / 40, dasar + a * math.sin(f * i / 40 * 6.28 + p) + a * 0.4 * math.sin(f * 2.7 * i / 40 * 6.28)) for i in range(41)]
        d.polygon([(0, h), *titik, (w, h)], fill=warna(0.45 + lapis * 0.1, 0.65 - lapis * 0.14, -0.05 * lapis))
    return im.filter(ImageFilter.GaussianBlur(0.6))


def besar(folder: Path):
    """Satu foto 12 MP yang disimpan miring, untuk memeriksa perbesaran tajam."""
    im = Image.new("RGB", (3000, 4000), (24, 60, 74))
    d = ImageDraw.Draw(im)
    for y in range(0, 4000, 200):
        for x in range(0, 3000, 200):
            d.rectangle((x + 6, y + 6, x + 194, y + 194), fill=(40 + x // 16, 90 + y // 32, 120))
            d.text((x + 40, y + 60), f"{x // 200}.{y // 200}", fill="white", font_size=60)
    ex = Image.Exif()
    ex[0x0112] = 6
    ex.get_ifd(0x8769)[0x9003] = "2026:12:23 09:00:00"
    im.transpose(Image.ROTATE_90).save(folder / "Camera" / "IMG_20261223_090000.jpg", quality=90, exif=ex)


def beruntun(folder: Path):
    """Tiga jepretan yang hampir sama, untuk memeriksa Foto mirip."""
    asal = gambar(77).resize((900, 680))
    for i in range(3):
        ex = Image.Exif()
        ex.get_ifd(0x8769)[0x9003] = f"2025:03:02 10:00:{i * 2:02}"
        asal.crop((i * 6, i * 4, i * 6 + 860, i * 4 + 650)).save(folder / "Camera" / f"IMG_20250302_10000{i * 2}.jpg", quality=85, exif=ex)


def gps(v: float):
    v = abs(v)
    return (int(v), int(v * 60) % 60, round(v * 3600 % 60, 2))


def satu(tugas):
    folder, n, jumlah = tugas
    r = random.Random(n * 7 + 1)
    im = gambar(n)
    # Makin lama makin jarang, seperti galeri sungguhan.
    kapan = dt.datetime(2026, 12, 20, 18) - dt.timedelta(days=int(2400 * (n / jumlah) ** 1.6), minutes=r.randrange(600))
    ex = Image.Exif()
    ex[0x010F], ex[0x0110] = "Uji", "Kamera Uji"
    ex.get_ifd(0x8769)[0x9003] = kapan.strftime("%Y:%m:%d %H:%M:%S")
    if r.random() < 0.7:
        a, b = KOTA[(n // 40) % len(KOTA)]
        a, b = a + r.gauss(0, 0.05), b + r.gauss(0, 0.05)
        g = ex.get_ifd(0x8825)
        g[1], g[2], g[3], g[4] = "S" if a < 0 else "N", gps(a), "W" if b < 0 else "E", gps(b)
    sub = "Screenshots" if n % 23 == 0 else "WhatsApp Images" if n % 5 == 0 else "Camera"
    im.save(folder / sub / f"IMG_{kapan:%Y%m%d_%H%M%S}_{n:05}.jpg", quality=78, exif=ex)


if __name__ == "__main__":
    folder, jumlah = Path(sys.argv[1]), int(sys.argv[2])
    for sub in ("Camera", "Screenshots", "WhatsApp Images"):
        (folder / sub).mkdir(parents=True, exist_ok=True)
    besar(folder)
    beruntun(folder)
    with ProcessPoolExecutor() as p:
        list(p.map(satu, ((folder, n, jumlah) for n in range(jumlah)), chunksize=50))
