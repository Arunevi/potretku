"""Menggambar ikon aplikasi komputer dari lambang yang sama dengan Android.

Pakai: python3 alat/buat_ikon_komputer.py   (perlu Pillow)
"""

import math
import pathlib
import re

from PIL import Image, ImageDraw, ImageFilter

AKAR = pathlib.Path(__file__).resolve().parent.parent
DRAWABLE = AKAR / "android/app/src/main/res/drawable"
TUJUAN = AKAR / "komputer/aplikasi/icons"
S = 2048  # digambar besar lalu dikecilkan supaya tepinya halus


def daun():
    """Satu kelopak sebagai titik-titik, dalam kotak 100 x 100."""
    d = re.search(r'pathData="([^"]+)"', (DRAWABLE / "ikon_depan.xml").read_text()).group(1)
    n = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", d)]
    p0, sisa, titik = (n[0], n[1]), n[2:], []
    for i in range(0, len(sisa), 6):
        a, b, c = [(sisa[i + j], sisa[i + j + 1]) for j in (0, 2, 4)]
        for k in range(64):
            t = k / 64
            u = 1 - t
            titik.append(tuple(u**3 * p0[m] + 3 * u * u * t * a[m] + 3 * u * t * t * b[m] + t**3 * c[m] for m in (0, 1)))
        p0 = c
    return titik


def warna():
    x = (DRAWABLE / "ikon_latar.xml").read_text()
    return [tuple(int(re.search(rf'{k}="#(\w+)"', x).group(1)[i : i + 2], 16) for i in (0, 2, 4)) for k in ("startColor", "endColor")]


def gambar(isi, bayangan):
    """`isi` adalah lebar kotaknya dibanding seluruh gambar."""
    a, b = warna()
    kecil = Image.new("RGB", (256, 256))
    kecil.putdata([tuple(round(a[i] + (b[i] - a[i]) * (x + y) / 510) for i in range(3)) for y in range(256) for x in range(256)])
    w = round(S * isi)
    t = (S - w) // 2
    topeng = Image.new("L", (S, S))
    # Sudutnya melengkung seperti ikon aplikasi lain di Mac.
    n, r, titik = 5, w / 2, []
    for i in range(720):
        s = i / 720 * 2 * math.pi
        c, d = math.cos(s), math.sin(s)
        titik.append((S / 2 + r * math.copysign(abs(c) ** (2 / n), c), S / 2 + r * math.copysign(abs(d) ** (2 / n), d)))
    ImageDraw.Draw(topeng).polygon(titik, fill=255)
    g = Image.new("RGBA", (S, S))
    if bayangan:
        b2 = Image.new("L", (S, S))
        b2.paste(topeng, (0, round(S * 0.012)))
        g.paste((0, 0, 0, 90), (0, 0), b2.filter(ImageFilter.GaussianBlur(S * 0.012)).point(lambda v: v * 90 // 255))
    latar = Image.new("RGBA", (S, S))
    latar.paste(kecil.resize((w, w), Image.BICUBIC), (t, t))
    g = Image.alpha_composite(g, Image.composite(latar, Image.new("RGBA", (S, S)), topeng))
    d, k = ImageDraw.Draw(g), w * 0.62 / 100
    for putar in range(4):
        c, s = [(1, 0), (0, 1), (-1, 0), (0, -1)][putar]
        d.polygon([(S / 2 + ((x - 50) * c - (y - 50) * s) * k, S / 2 + ((x - 50) * s + (y - 50) * c) * k) for x, y in daun()], fill="white")
    return g


def ukur(g, n):
    return g.resize((n, n), Image.LANCZOS)


mac, win = gambar(0.805, True), gambar(0.96, False)
TUJUAN.mkdir(parents=True, exist_ok=True)
ukur(mac, 1024).save(TUJUAN / "icon.icns", append_images=[ukur(mac, n) for n in (512, 256, 128, 64, 32, 16)])
ukur(win, 256).save(TUJUAN / "icon.ico", sizes=[(n, n) for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)])
ukur(win, 256).save(TUJUAN / "icon.png", optimize=True)
