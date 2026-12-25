#!/usr/bin/env python3
"""Membuat core/data/wajah.bin dari dua model resmi OpenCV Zoo.

Pakai: alat/buat_model_wajah.py <folder berisi kedua file onnx>

- YuNet (penemu wajah), lisensi MIT: face_detection_yunet_2026may.onnx
- SFace (pengenal wajah), lisensi Apache 2.0: face_recognition_sface_2021dec.onnx

Keduanya dari https://github.com/opencv/opencv_zoo. Batch normalization dilebur ke bobotnya, lalu bobot SFace
disimpan 8 bit dengan satu skala per baris: 38,7 MB menjadi 9,7 MB. Susunan jaringannya sendiri ditulis di
core/src/face/net.rs, jadi urutan di sini harus sama dengan urutan bacanya di sana.
"""
import hashlib, pathlib, struct, sys

import numpy as np
import onnx
from onnx import numpy_helper

SIDIK = {
    "face_detection_yunet_2026may.onnx": "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0",
    "face_recognition_sface_2021dec.onnx": "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
}
out = bytearray(b"WAJAH1\0\0")


def tulis(a, kecil=False):
    """Jenis, jumlah baris, isi per baris, lalu datanya."""
    a = np.asarray(a, dtype=np.float32)
    a = a.reshape(a.shape[0], -1)
    out.extend(struct.pack("<III", int(kecil), *a.shape))
    if not kecil:
        out.extend(a.astype("<f4").tobytes())
        return
    s = np.abs(a).max(1) / 127
    s[s == 0] = 1
    out.extend(s.astype("<f4").tobytes())
    out.extend(np.round(a / s[:, None]).astype(np.int8).tobytes())


def buka(folder, nama):
    isi = (folder / nama).read_bytes()
    if hashlib.sha256(isi).hexdigest() != SIDIK[nama]:
        sys.exit(f"{nama} bukan file yang diharapkan")
    g = onnx.load_from_string(isi).graph
    return g.node, {t.name: numpy_helper.to_array(t) for t in g.initializer}


folder = pathlib.Path(sys.argv[1])

node, w = buka(folder, "face_detection_yunet_2026may.onnx")
for n in node:
    if n.op_type == "Conv":
        tulis(w[n.input[1]])
        tulis(w[n.input[2]])

node, w = buka(folder, "face_recognition_sface_2021dec.onnx")
bobot = None
for n in node:
    if n.op_type in ("Conv", "Gemm"):
        bobot = w[n.input[1]].astype(np.float64)
        geser = w[n.input[2]].astype(np.float64) if len(n.input) > 2 else np.zeros(len(bobot))
    elif n.op_type == "BatchNormalization":
        eps = next(a.f for a in n.attribute if a.name == "epsilon")
        gamma, beta, rata, ragam = (w[i].astype(np.float64) for i in n.input[1:5])
        k = gamma / np.sqrt(ragam + eps)
        if bobot is None:  # sebelum lapisan terakhir, tidak punya bobot untuk dilebur
            tulis(k)
            tulis(beta - rata * k)
        else:
            tulis(bobot * k.reshape(-1, *[1] * (bobot.ndim - 1)), kecil=True)
            tulis((geser - rata) * k + beta)
            bobot = None
    elif n.op_type == "PRelu":
        tulis(w[n.input[1]].reshape(-1))

tujuan = pathlib.Path(__file__).resolve().parent.parent / "core/data/wajah.bin"
tujuan.write_bytes(out)
print(f"{tujuan}: {len(out):,} byte")
