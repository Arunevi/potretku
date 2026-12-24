#!/usr/bin/env python3
"""Membuat peta.bin untuk layar Tempat dari Natural Earth (domain publik) dan GeoNames (CC BY 4.0).

  buat_peta.py <folder geojson Natural Earth> cities500.json id/territories.json keluaran.bin

Isi: peta jauh satu dunia, lalu peta dekat yang dipotong per petak 32 x 32 supaya tiap ubin
hanya menggambar isi petaknya sendiri.
"""
import json
import math
import struct
import sys

from shapely import make_valid
from shapely.geometry import box, shape
from shapely.ops import transform
from shapely.strtree import STRtree

DARAT, DANAU, KOTA, PANTAI, NEGARA, PROVINSI, JALAN, JALAN_KECIL, SUNGAI = range(9)
Q = 1 << 22
N = 32
ARAH = {"North": "Utara", "South": "Selatan", "East": "Timur", "West": "Barat", "Central": "Tengah"}


def merkator(lon, lat, z=None):
    def y(v):
        s = math.sin(math.radians(max(-85.05, min(85.05, v))))
        return (0.5 - math.log((1 + s) / (1 - s)) / (4 * math.pi)) * Q
    if hasattr(lon, "__iter__"):
        return [(v / 360 + 0.5) * Q for v in lon], [y(v) for v in lat]
    return (lon / 360 + 0.5) * Q, y(lat)


def baca(folder, nama, saring=lambda p: True):
    for f in json.load(open(f"{folder}/{nama}.json"))["features"]:
        if f["geometry"] and saring(f["properties"]):
            yield transform(merkator, shape(f["geometry"]))


def pecah(g):
    if g.is_empty:
        return
    if hasattr(g, "geoms"):
        for x in g.geoms:
            yield from pecah(x)
    else:
        yield g


def varint(b, v):
    v = (v << 1) ^ (v >> 63)
    while v > 127:
        b.append(v & 127 | 128)
        v >>= 7
    b.append(v)


def titik(b, koordinat, tutup):
    p = []
    for x, y in koordinat:
        t = (round(x), round(y))
        if not p or p[-1] != t:
            p.append(t)
    if tutup and len(p) > 1 and p[0] == p[-1]:
        p.pop()
    if len(p) < (3 if tutup else 2):
        return False
    varint(b, len(p))
    px = py = 0
    for x, y in p:
        varint(b, x - px)
        varint(b, y - py)
        px, py = x, y
    return True


def tulis(jenis, bentuk):
    b, n = bytearray(), 0
    for g in bentuk:
        for s in pecah(g):
            if s.geom_type == "Polygon":
                for r in [s.exterior, *s.interiors]:
                    n += titik(b, r.coords, True)
            elif s.geom_type == "LineString":
                n += titik(b, s.coords, False)
    return struct.pack("<BI", jenis, n) + bytes(b) if n else b""


def main():
    folder, kota_json, cldr, keluaran = sys.argv[1:]
    luas = lambda g, a: g.area > a
    # Peta jauh.
    jauh = [
        (DARAT, [g.simplify(180) for g in baca(folder, "ne_50m_land") if luas(g, 60_000)]),
        (DANAU, [g.simplify(200) for g in baca(folder, "l50", lambda p: (p.get("scalerank") or 9) <= 3)]),
        (NEGARA, [g.simplify(200) for g in baca(folder, "b50")]),
    ]
    jauh.insert(1, (PANTAI, [g.boundary for g in jauh[0][1]]))
    # Peta dekat.
    darat = [make_valid(g.simplify(6)) for n in ("ne_10m_land", "ne_10m_minor_islands") for m in baca(folder, n) for g in pecah(m)]
    danau = [make_valid(g.simplify(8)) for g in baca(folder, "ne_10m_lakes")]
    asia = lambda p: (p.get("continent") or "") in ("Asia", "Oceania")
    lapis = {
        DARAT: darat,
        PANTAI: [g.boundary for g in darat] + [g.boundary for g in danau],
        DANAU: danau,
        KOTA: [make_valid(g.simplify(12)) for g in baca(folder, "ne_10m_urban_areas") if luas(g, 900)],
        NEGARA: [g.simplify(6) for g in baca(folder, "ne_10m_admin_0_boundary_lines_land")],
        PROVINSI: [g.simplify(14) for g in baca(folder, "ne_10m_admin_1_states_provinces_lines", lambda p: (p.get("ADM0_A3") or p.get("adm0_a3")) in ("IDN", "JPN", "MYS", "AUS", "THA", "VNM", "PHL", "CHN", "IND", "USA", "SAU", "TUR", "KOR"))],
        SUNGAI: [g.simplify(14) for g in baca(folder, "ne_10m_rivers_lake_centerlines", lambda p: (p.get("scalerank") or 9) <= 6)],
        JALAN: [g.simplify(14) for g in baca(folder, "ne_10m_roads", lambda p: p["scalerank"] <= 5 or asia(p) and p["scalerank"] <= 7)],
        JALAN_KECIL: [g.simplify(12) for g in baca(folder, "ne_10m_roads", lambda p: asia(p) and p["scalerank"] > 7)],
    }
    petak = {}
    sisi = Q / N
    for jenis, isi in lapis.items():
        pohon = STRtree(isi)
        for cy in range(N):
            for cx in range(N):
                b = box(cx * sisi - 60, cy * sisi - 60, (cx + 1) * sisi + 60, (cy + 1) * sisi + 60)
                kena = [isi[i].intersection(b) for i in pohon.query(b, "intersects")]
                t = tulis(jenis, kena)
                if t:
                    petak.setdefault((cx, cy), {})[jenis] = t
        print(jenis, len(isi), sum(len(p.get(jenis, b"")) for p in petak.values()) // 1024, "KB")

    urut = [SUNGAI, DARAT, DANAU, KOTA, SUNGAI, PROVINSI, NEGARA, JALAN_KECIL, JALAN, PANTAI]
    susun = lambda d: b"".join(d[j] for j in urut[1:] if j in d)
    awal = b"".join(tulis(j, g) for j, g in jauh)
    kepala, badan = bytearray(), bytearray()
    for (cx, cy), d in sorted(petak.items()):
        t = susun(d)
        kepala += struct.pack("<HHII", cx, cy, len(badan), len(t))
        badan += t

    # Nama: negara, lalu kota dari yang terbesar.
    nama_id = json.load(open(cldr))["main"]["id"]["localeDisplayNames"]["territories"]
    nama = []
    for f in json.load(open(f"{folder}/c.json"))["features"]:
        p = f["properties"]
        kode = p["ISO_A2_EH"]
        if kode in nama_id and p["LABELRANK"] <= 6:
            x, y = merkator(p["LABEL_X"], p["LABEL_Y"])
            nama.append((0, max(1.6, p["MIN_LABEL"]), x, y, nama_id[f"{kode}-alt-short"] if f"{kode}-alt-short" in nama_id else nama_id[kode]))
    kota = [k for k in json.load(open(kota_json)).values() if k["population"] >= (12_000 if k["countrycode"] == "ID" else 120_000)]
    for k in sorted(kota, key=lambda k: -k["population"]):
        p = k["population"] * (3 if k["countrycode"] == "ID" else 1)
        zoom = max(3.2, 11.2 - 1.02 * math.log2(p / 30_000 + 1))
        x, y = merkator(k["longitude"], k["latitude"])
        a, _, sisa = k["name"].partition(" ")
        n = f"{sisa} {ARAH[a]}" if k["countrycode"] == "ID" and sisa and a in ARAH else k["name"]
        nama.append((1, zoom, x, y, n))
    ekor = b"".join(struct.pack("<BfiiB", j, z, round(x), round(y), len(n.encode())) + n.encode() for j, z, x, y, n in nama)
    with open(keluaran, "wb") as f:
        f.write(struct.pack("<4sIIIII", b"PTP1", len(awal), len(petak), len(badan), len(nama), len(ekor)))
        f.write(awal + kepala + badan + ekor)
    print(len(petak), "petak,", len(nama), "nama,", (24 + len(awal) + len(kepala) + len(badan) + len(ekor)) // 1024, "KB")


main()
