#!/usr/bin/env python3
"""Membuat core/data/tempat.bin dari data GeoNames (CC BY 4.0) dan nama negara CLDR.

Dijalankan sesekali saja, hasilnya disimpan di repo.

  buat_data_tempat.py cities500.json rg_cities1000.csv id/territories.json en/territories.json keluaran.bin

Dua berkas pertama ada di paket PyPI geonamescache dan reverse_geocoder.
"""
import collections
import csv
import json
import struct
import sys

PROVINSI = {
    "01": "Aceh", "02": "Bali", "03": "Bengkulu", "04": "DKI Jakarta", "05": "Jambi",
    "07": "Jawa Tengah", "08": "Jawa Timur", "10": "DI Yogyakarta", "11": "Kalimantan Barat",
    "12": "Kalimantan Selatan", "13": "Kalimantan Tengah", "14": "Kalimantan Timur",
    "15": "Lampung", "17": "Nusa Tenggara Barat", "18": "Nusa Tenggara Timur",
    "21": "Sulawesi Tengah", "22": "Sulawesi Tenggara", "24": "Sumatera Barat",
    "26": "Sumatera Utara", "28": "Maluku", "29": "Maluku Utara", "30": "Jawa Barat",
    "31": "Sulawesi Utara", "32": "Sumatera Selatan", "33": "Banten", "34": "Gorontalo",
    "35": "Kepulauan Bangka Belitung", "36": "Papua", "37": "Riau", "38": "Sulawesi Selatan",
    "39": "Papua Barat", "40": "Kepulauan Riau", "41": "Sulawesi Barat", "42": "Kalimantan Utara",
    "PD": "Papua Barat Daya", "PT": "Papua Tengah", "PS": "Papua Selatan", "PE": "Papua Pegunungan",
}
MIN_PENDUDUK_LUAR = 5000
ARAH = {"North": "Utara", "South": "Selatan", "East": "Timur", "West": "Barat", "Central": "Tengah"}


def negara(berkas, bahasa):
    data = json.load(open(berkas))["main"][bahasa]["localeDisplayNames"]["territories"]
    return {k: v for k, v in data.items() if len(k) == 2}


def nama_kota(k):
    """GeoNames memakai nama Inggris untuk sebagian kota, misalnya South Tangerang."""
    awal, _, sisa = k["name"].partition(" ")
    return f"{sisa} {ARAH[awal]}" if k["countrycode"] == "ID" and sisa and awal in ARAH else k["name"]


def main():
    kota_json, rg_csv, id_json, en_json, keluaran = sys.argv[1:]
    kota = list(json.load(open(kota_json)).values())
    nama_id, nama_en = negara(id_json, "id"), negara(en_json, "en")

    letak = {}
    for r in csv.DictReader(open(rg_csv)):
        letak[(r["cc"], r["name"], round(float(r["lat"]), 1), round(float(r["lon"]), 1))] = r["admin1"]
    suara = collections.defaultdict(collections.Counter)
    for k in kota:
        a = letak.get((k["countrycode"], k["name"], round(k["latitude"], 1), round(k["longitude"], 1)))
        if a:
            suara[(k["countrycode"], k["admin1code"])][a] += 1
    wilayah = {k: v.most_common(1)[0][0] for k, v in suara.items()}
    wilayah.update({("ID", k): v for k, v in PROVINSI.items()})

    teks, posisi = bytearray(), {}

    def simpan(s):
        if s not in posisi:
            b = s.encode()[:255]
            posisi[s] = len(teks)
            teks.append(len(b))
            teks.extend(b)
        return posisi[s]

    simpan("")
    pilih = [k for k in kota if k["countrycode"] == "ID" or k["population"] >= MIN_PENDUDUK_LUAR]
    cc = sorted({k["countrycode"] for k in pilih})
    admin = sorted({(k["countrycode"], k["admin1code"]) for k in pilih})
    no_cc, no_admin = {c: i for i, c in enumerate(cc)}, {a: i for i, a in enumerate(admin)}
    pilih.sort(key=lambda k: (int(k["latitude"] + 90) * 360 + int(k["longitude"] + 180), k["geonameid"]))

    badan = bytearray()
    for k in pilih:
        badan += struct.pack("<ffIIHH", k["latitude"], k["longitude"], k["population"], simpan(nama_kota(k)),
                             no_admin[(k["countrycode"], k["admin1code"])], no_cc[k["countrycode"]])
    t_admin = b"".join(struct.pack("<I", simpan(wilayah.get(a, ""))) for a in admin)
    t_cc = b"".join(struct.pack("<2sII", c.encode(), simpan(nama_id.get(c, c)), simpan(nama_en.get(c, c))) for c in cc)
    with open(keluaran, "wb") as f:
        f.write(struct.pack("<4sIIII", b"PTK1", len(pilih), len(admin), len(cc), len(teks)))
        f.write(badan + t_admin + t_cc + teks)
    print(len(pilih), "tempat,", len(admin), "wilayah,", len(cc), "negara")


main()
