#!/usr/bin/env python3
"""Tanda tangan untuk pembaruan aplikasi komputer, dalam bentuk yang dibaca pemasangnya (minisign).

Pakai: tanda_komputer.py kunci                    mencetak kunci publik untuk tauri.conf.json
       tanda_komputer.py tanda <file> <versi>     mencetak tanda tangan file itu

Kunci rahasianya diturunkan dari kunci tanda tangan APK, jadi tidak ada kunci kedua yang harus dijaga.
Yang dibaca: POTRETKU_KEYSTORE (file .p12) dan POTRETKU_KEY_PASSWORD, atau POTRETKU_BENIH untuk pengujian.
"""

import base64
import hashlib
import hmac
import os
import subprocess
import sys
import time

# Ed25519 menurut RFC 8032, ditulis di sini supaya tidak perlu memasang apa pun di mesin rilis.
P = 2**255 - 19
Q = 2**252 + 27742317777372353535851937790883648493
D = -121665 * pow(121666, P - 2, P) % P


def tambah(a, b):
    e, f = (a[1] - a[0]) * (b[1] - b[0]) % P, (a[1] + a[0]) * (b[1] + b[0]) % P
    g, h = 2 * a[3] * b[3] * D % P, 2 * a[2] * b[2] % P
    i, j, k, m = f - e, h - g, h + g, f + e
    return i * j % P, k * m % P, j * k % P, i * m % P


def kali(s, t):
    r = (0, 1, 1, 0)
    while s:
        if s & 1:
            r = tambah(r, t)
        t = tambah(t, t)
        s >>= 1
    return r


def titik_dasar():
    y = 4 * pow(5, P - 2, P) % P
    x2 = (y * y - 1) * pow(D * y * y + 1, P - 2, P) % P
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P:
        x = x * pow(2, (P - 1) // 4, P) % P
    x = P - x if x & 1 else x
    return x, y, 1, x * y % P


G = titik_dasar()


def padat(t):
    z = pow(t[2], P - 2, P)
    x, y = t[0] * z % P, t[1] * z % P
    return (y | (x & 1) << 255).to_bytes(32, "little")


def angka(*b):
    return int.from_bytes(hashlib.sha512(b"".join(b)).digest(), "little")


def rahasia(benih):
    h = hashlib.sha512(benih).digest()
    a = int.from_bytes(h[:32], "little") & (1 << 254) - 8 | 1 << 254
    return a, h[32:]


def publik(benih):
    return padat(kali(rahasia(benih)[0], G))


def tandai(benih, isi):
    a, awalan = rahasia(benih)
    pk = publik(benih)
    r = angka(awalan, isi) % Q
    rr = padat(kali(r, G))
    return rr + ((r + angka(rr, pk, isi) % Q * a) % Q).to_bytes(32, "little")


def benih():
    if b := os.environ.get("POTRETKU_BENIH"):
        return hashlib.sha256(b.encode()).digest()

    def openssl(*a, masuk=None):
        return subprocess.run(["openssl", *a], input=masuk, check=True, capture_output=True).stdout

    pem = openssl("pkcs12", "-in", os.environ["POTRETKU_KEYSTORE"], "-nodes", "-nocerts", "-passin", "env:POTRETKU_KEY_PASSWORD")
    der = openssl("rsa", "-traditional", "-outform", "DER", masuk=pem)
    return hmac.digest(der, b"potretku pembaruan komputer v1", "sha256")


def b64(b):
    return base64.b64encode(b).decode()


def main(perintah, *a):
    s = benih()
    pk = publik(s)
    nomor = hashlib.sha256(pk).digest()[:8]
    if perintah == "kunci":
        teks = f"untrusted comment: minisign public key: {nomor[::-1].hex().upper()}\n{b64(b'Ed' + nomor + pk)}\n"
    elif perintah == "tanda":
        file, versi = a
        with open(file, "rb") as f:
            isi = hashlib.blake2b(f.read()).digest()
        tanda = tandai(s, isi)
        # Versinya ikut ditandatangani, jadi berkas lama tidak bisa diaku sebagai versi baru.
        ket = f"timestamp:{int(time.time())}\tfile:{os.path.basename(file)}\tversion:{versi}"
        semua = tandai(s, tanda + ket.encode())
        teks = f"untrusted comment: tanda tangan Potretku\n{b64(b'ED' + nomor + tanda)}\ntrusted comment: {ket}\n{b64(semua)}\n"
    else:
        sys.exit(__doc__)
    print(b64(teks.encode()))


main(*sys.argv[1:])
