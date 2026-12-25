#!/usr/bin/env python3
"""Mengambil potret domain publik dan membuat foto uji berwajah darinya. Hasilnya tidak ikut masuk repo.

Potretnya foto resmi Government Printing Office Amerika Serikat dari github.com/unitedstates/images (domain publik).
Letak wajahnya ditulis ke wajah.txt untuk pratinjau: file, nomor orang, x, y, lebar, tinggi, semuanya bagian dari ukuran foto.

Pakai: buat_foto_wajah.py <folder>
"""
import datetime as dt
import io
import random
import sys
import time
import urllib.request
from pathlib import Path

from PIL import Image, ImageEnhance

SUMBER = "https://raw.githubusercontent.com/unitedstates/images/aec3e4a88af843b282c0576f420b930f6a9a46ad/congress/450x550/{}.jpg"
# Kotak wajah dalam piksel pada potret 450 x 550.
ORANG = {
    "L000598": (89, 100, 258, 363), "W000807": (93, 92, 244, 333), "B001262": (105, 117, 242, 337), "R000570": (97, 124, 245, 328),
    "K000365": (121, 95, 233, 331), "S000344": (114, 67, 238, 350), "S001185": (94, 99, 242, 329), "J000070": (99, 116, 225, 330),
    "B000117": (98, 100, 242, 322), "B000243": (124, 129, 204, 286), "C001089": (85, 59, 252, 348), "H001071": (115, 94, 239, 358),
}
JUMLAH = [7, 6, 6, 5, 5, 5, 4, 4, 4, 3, 3, 3]

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
r = random.Random(11)
potret = []


def unduh(alamat: str) -> bytes:
    """Servernya kadang sibuk sebentar, jadi dicoba lagi dengan jeda yang makin panjang."""
    for jeda in (2, 5, 15, 30, None):
        try:
            with urllib.request.urlopen(alamat, timeout=60) as f:
                return f.read()
        except OSError as e:
            if jeda is None:
                raise
            print(f"{alamat}: {e}, dicoba lagi", file=sys.stderr)
            time.sleep(jeda)


for nama, kotak in ORANG.items():
    potret.append((Image.open(io.BytesIO(unduh(SUMBER.format(nama)))).convert("RGB"), kotak))
catatan = []
hari = dt.datetime(2026, 12, 23, 9, 30)


def simpan(im: Image.Image, isi: list):
    global hari
    hari -= dt.timedelta(hours=r.randint(3, 40), minutes=r.randint(0, 59))
    nama = f"IMG_{hari:%Y%m%d_%H%M%S}.jpg"
    exif = Image.Exif()
    exif[0x0132] = exif[0x9003] = f"{hari:%Y:%m:%d %H:%M:%S}"
    im.save(out / nama, quality=r.randint(70, 92), exif=exif)
    for orang, (x, y, w, h) in isi:
        catatan.append(f"{nama} {orang} {x / im.width:.4f} {y / im.height:.4f} {w / im.width:.4f} {h / im.height:.4f}")


def ubah(im: Image.Image) -> Image.Image:
    """Cahaya, warna, dan ketajaman yang berbeda, seperti jepretan lain dari orang yang sama."""
    im = ImageEnhance.Brightness(im).enhance(r.uniform(0.7, 1.3))
    im = ImageEnhance.Contrast(im).enhance(r.uniform(0.8, 1.2))
    im = ImageEnhance.Color(im).enhance(r.uniform(0.4, 1.4))
    return im


foto = []
for n, ((im, (x, y, w, h)), banyak) in enumerate(zip(potret, JUMLAH)):
    for _ in range(banyak):
        s = r.uniform(1.2, 2.6)
        a = ubah(im).rotate(r.uniform(-9, 9), Image.BICUBIC, fillcolor=im.getpixel((5, 5)))
        kiri, atas = r.randint(0, 40), r.randint(0, 30)
        a = a.crop((kiri, atas, 450, 550))
        foto.append((a.resize((int(a.width * s), int(a.height * s)), Image.LANCZOS), [(n, ((x - kiri) * s, (y - atas) * s, w * s, h * s))]))
# Foto bersama.
for siapa in [(0, 1), (0, 1, 2), (0, 3), (1, 4), (2, 5, 6), (0, 1, 7), (3, 4), (8, 0)]:
    a = Image.new("RGB", (450 * len(siapa), 550))
    isi = []
    for k, n in enumerate(siapa):
        im, (x, y, w, h) = potret[n]
        a.paste(ubah(im), (450 * k, 0))
        isi.append((n, (x + 450 * k, y, w, h)))
    foto.append((a, isi))
r.shuffle(foto)
for im, isi in foto:
    simpan(im, isi)
(out / "wajah.txt").write_text("\n".join(catatan) + "\n")
print(f"{len(foto)} foto, {len(catatan)} wajah, {len(ORANG)} orang")
