#!/usr/bin/env python3
"""Memakai aplikasi komputer yang sudah terpasang, lalu memperbaruinya dari dalam aplikasi.

Pakai: uji_komputer.py <aplikasi> <hasil> [berkas pembaruan] [versi pembaruan]
Aplikasinya harus dibangun dengan fitur `uji`.
"""

import atexit
import base64
import functools
import http.server
import io
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ALAT = pathlib.Path(__file__).resolve().parent
MAC, WIN = platform.system() == "Darwin", platform.system() == "Windows"
PY = sys.executable
JUMLAH = int(os.environ.get("JUMLAH", 600))
# Benar kalau satu foto sampai utuh di folder lain.
SERET = []


def potret(ke):
    if MAC:
        subprocess.run(["screencapture", "-x", ke], check=False)
    elif WIN:
        ps = (
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;"
            "$g=New-Object System.Drawing.Bitmap $b.Width,$b.Height;[System.Drawing.Graphics]::FromImage($g).CopyFromScreen(0,0,0,0,$g.Size);"
            f"$g.Save('{ke}')"
        )
        subprocess.run(["powershell", "-NoProfile", "-Command", ps], check=False)
    else:
        subprocess.run(["import", "-window", "root", ke], check=False)


def jendela_folder(folder, x, y, w, h):
    """Membuka folder di Finder atau Explorer, di sebelah jendela Potretku."""
    if MAC:
        skrip = f'''tell application "Finder"
            open (POSIX file "{folder}" as alias)
            set bounds of front Finder window to {{{x}, {y}, {x + w}, {y + h}}}
            set current view of front Finder window to icon view
        end tell'''
        print(subprocess.run(["osascript", "-e", skrip], capture_output=True, text=True, timeout=60).stderr)
    elif WIN:
        import ctypes

        os.startfile(folder)
        for _ in range(40):
            time.sleep(0.25)
            if j := ctypes.windll.user32.FindWindowW("CabinetWClass", None):
                ctypes.windll.user32.MoveWindow(j, x, y, w, h, True)
                return


def seret(dari, ke):
    """Menekan tombol tetikus, bergerak pelan melewati tepi jendela, lalu melepasnya."""
    titik = [(dari[0] + (ke[0] - dari[0]) * i / 40, dari[1] + (ke[1] - dari[1]) * i / 40) for i in range(41)]
    if MAC:
        # cliclick memakai titik logis.
        a = [f"dd:{int(dari[0])},{int(dari[1])}", "w:900"] + [x for t in titik for x in (f"dm:{int(t[0])},{int(t[1])}", "w:30")]
        subprocess.run(["cliclick", *a, "w:900", f"du:{int(ke[0])},{int(ke[1])}"], check=False, timeout=60)
    elif WIN:
        import ctypes

        u = ctypes.windll.user32
        u.SetCursorPos(int(dari[0]), int(dari[1]))
        time.sleep(0.3)
        u.mouse_event(2, 0, 0, 0, 0)
        time.sleep(0.9)
        for x, y in titik:
            u.SetCursorPos(int(x), int(y))
            u.mouse_event(1, 0, 0, 0, 0)
            time.sleep(0.03)
        time.sleep(0.9)
        u.mouse_event(4, 0, 0, 0, 0)


def siapkan_foto(folder):
    subprocess.run([PY, ALAT / "buat_foto_uji.py", folder, str(JUMLAH)], check=True)
    shutil.copy(ALAT / "uji_video.mp4", folder / "Camera" / "VID_uji.mp4")
    (folder / "Camera" / "rusak.jpg").write_bytes(b"\xff\xd8\xff\xe0 bukan foto")
    khusus = ["VID_uji.mp4"]
    if MAC:
        satu = next((folder / "Camera").glob("IMG_*.jpg"))
        subprocess.run(["sips", "-s", "format", "heic", satu, "--out", folder / "Camera" / "uji.heic"], check=True, stdout=subprocess.DEVNULL)
        khusus.append("uji.heic")
    # Yang khusus harus berada di antara foto terbaru.
    for n in [*khusus, "rusak.jpg"]:
        os.utime(folder / "Camera" / n)
    return sum(1 for f in folder.rglob("*") if f.is_file()), khusus


def terbuka_versi(apl):
    """Versi aplikasi yang sedang terbuka di Windows, dan nomor prosesnya."""
    ps = f"Get-Process Potretku -ErrorAction SilentlyContinue | Where-Object Path -eq '{apl}' | ForEach-Object {{ \"$($_.Id) $($_.MainModule.FileVersionInfo.ProductVersion)\" }}"
    k = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, check=False).stdout.split()
    return (int(k[0]), k[1]) if len(k) > 1 else (None, None)


def jalankan(apl, uji, lingkungan, gambar, awal, batas, dibuka_pemasang=None, asli=()):
    """Mengembalikan laporan terakhir dari layarnya.

    Pemasang Windows membuka aplikasinya tanpa setelan uji, jadi versi `dibuka_pemasang` dikenali dari prosesnya.
    """
    kerja = pathlib.Path(tempfile.mkdtemp())
    hasil, skrip = kerja / "hasil.json", kerja / "skrip.js"
    skrip.write_text(f"self.UJI = {json.dumps(uji)};\n" + (ALAT / "uji_layar.js").read_text(encoding="utf-8"), encoding="utf-8")
    env = {**os.environ, "POTRETKU_HASIL": str(hasil), "POTRETKU_SKRIP": str(skrip), **lingkungan}
    # Dibuka lebih dulu, supaya Potretku tetap jendela yang terdepan saat fotonya diseret.
    tujuan = pathlib.Path(tempfile.mkdtemp()).resolve()
    if uji.get("seret"):
        # Jendela Finder paling sempit 460 titik, dan bagian kirinya daftar tempat, bukan isi foldernya. Bagian itu
        # disembunyikan di belakang jendela Potretku, karena layar sebagian Mac uji hanya 1024 titik.
        jendela_folder(tujuan, 560 if MAC else 800, 60, 460 if MAC else 220, 600)
        time.sleep(1.5)
    with open(gambar / f"{awal}.log", "ab") as log:
        p = subprocess.Popen([apl], env=env, stdout=log, stderr=log)
    mulai, h = time.time(), {"langkah": {}, "galat": []}
    while time.time() - mulai < batas:
        time.sleep(0.2)
        # Saat memperbarui, aplikasi lamanya memang menutup diri.
        if p.poll() is not None and "baru" not in uji and not hasil.exists():
            print(f"\n== {awal}: aplikasinya berhenti sendiri, kode {p.returncode}")
            time.sleep(15)
            break
        if dibuka_pemasang and p.poll() is not None:
            pid, v = terbuka_versi(apl)
            if v == dibuka_pemasang:
                time.sleep(4)
                potret(str(gambar / f"{awal}-dibuka-pemasang.png"))
                print(f"\n== Pemasang membuka lagi aplikasinya, versi {v}, setelah {time.time() - mulai:.0f} detik")
                subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], check=False, stdout=subprocess.DEVNULL)
                time.sleep(2)
                return None
            time.sleep(1)
        if not hasil.exists():
            continue
        try:
            h = json.loads(hasil.read_text(encoding="utf-8"))
        except ValueError:
            continue
        if h.get("selesai"):
            time.sleep(1)
            return h
        if l := h.get("letak"):
            s = l["skala"] if MAC else 1
            seret((l["x"] / s, l["y"] / s), (910, 420))
            for _ in range(20):
                time.sleep(0.5)
                sampai = [f for f in tujuan.iterdir() if not f.name.startswith(".")]
                if sampai and all(f.read_bytes() in asli for f in sampai):
                    break
            print("\n== Diseret ke folder lain:", [f"{f.name} {f.stat().st_size}" for f in sampai] or "TIDAK ADA YANG SAMPAI")
            SERET.append(len(sampai) == 1 and sampai[0].read_bytes() in asli)
        potret(str(gambar / f"{awal}-{h['potret']}.png"))
        hasil.unlink()
    potret(str(gambar / f"{awal}-macet.png"))
    p.kill()
    periksa(awal, h)
    laporan_macet()
    sys.exit(f"{awal}: tidak ada laporan sampai {time.time() - mulai:.0f} detik")


def laporan_macet():
    """Inti laporan macOS tentang aplikasi yang berhenti mendadak."""
    for f in sorted((pathlib.Path.home() / "Library/Logs/DiagnosticReports").glob("Potretku*.ips")) if MAC else []:
        isi = json.loads(f.read_text().split("\n", 1)[1])
        gambar = [g.get("name", "?") for g in isi["usedImages"]]
        print(f"\n== {f.name}", json.dumps(isi.get("exception")), json.dumps(isi.get("asi")), json.dumps(isi.get("termination")))
        for nama, bingkai in (("pengecualian", isi.get("lastExceptionBacktrace")), ("utas", isi["threads"][isi.get("faultingThread", 0)]["frames"])):
            for b in (bingkai or [])[:32]:
                print(f"  {nama}: {gambar[b['imageIndex']]} {b.get('symbol') or hex(b['imageOffset'])} {b.get('sourceFile', '')}:{b.get('sourceLine', '')}")


def lembar(folder):
    """Semua gambar layar menjadi satu gambar kecil di log, karena log selalu bisa dibuka."""
    from PIL import Image

    g = [(f.stem, Image.open(f).convert("RGB")) for f in sorted(folder.glob("*.png"))]
    for _, i in g:
        i.thumbnail((900, 700))
    if g:
        w, t = max(i.width for _, i in g), max(i.height for _, i in g)
        s = Image.new("RGB", (w * 2, t * ((len(g) + 1) // 2)))
        for n, (_, i) in enumerate(g):
            s.paste(i, (n % 2 * w, n // 2 * t))
        b = io.BytesIO()
        s.save(b, "JPEG", quality=60)
        print("\n== Gambar:", ", ".join(n for n, _ in g))
        print("LEMBAR", base64.b64encode(b.getvalue()).decode())


def periksa(nama, h):
    print(f"\n== {nama}: versi {h.get('versi')} di {h.get('sistem')}")
    for k, v in h["langkah"].items():
        print(("  ok    " if v["ok"] else "  GAGAL ") + k, "" if v["isi"] is None else json.dumps(v["isi"], ensure_ascii=False))
    for g in h["galat"]:
        print("  GALAT", g)
    return not h["galat"] and all(v["ok"] for v in h["langkah"].values()) and h["langkah"]


def main():
    apl, keluar = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
    keluar.mkdir(parents=True, exist_ok=True)
    atexit.register(lambda: [print(f"\n== {f.name}\n" + f.read_text(errors="replace")[-3000:]) for f in keluar.glob("*.log")])
    atexit.register(lembar, keluar)
    kerja = pathlib.Path(tempfile.mkdtemp()).resolve()
    foto, data = kerja / "Foto Uji", kerja / "data"
    foto.mkdir()
    data.mkdir()
    jumlah, khusus = siapkan_foto(foto)
    (data / "sumber.json").write_text(json.dumps([{"alamat": str(foto)}]))
    sidik = {f: f.stat().st_mtime_ns for f in foto.rglob("*") if f.is_file()}
    env = {"POTRETKU_DATA": str(data), "POTRETKU_DAFTAR": "http://127.0.0.1:9/tidak-ada"}
    baik = periksa("Memakai aplikasi", jalankan(apl, {"jumlah": jumlah, "khusus": khusus, "rusak": ["rusak.jpg"], "seret": MAC or WIN}, {**env, "POTRETKU_JENDELA": "0,30,790,690"}, keluar, "pakai", 600, asli={f.read_bytes() for f in sidik}))
    if (MAC or WIN) and SERET != [True]:
        print("  GAGAL foto yang diseret tidak sampai utuh")
        baik = False
    if {f: f.stat().st_mtime_ns for f in foto.rglob("*") if f.is_file()} != sidik:
        print("  GAGAL foto asli berubah")
        baik = False

    if len(sys.argv) > 4:
        baru, versi = pathlib.Path(sys.argv[3]), sys.argv[4]
        situs = kerja / "situs"
        situs.mkdir()
        shutil.copy(baru, situs / baru.name)
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(http.server.SimpleHTTPRequestHandler, directory=situs))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        akar = f"http://127.0.0.1:{srv.server_port}"
        benih = {**os.environ, "POTRETKU_BENIH": "uji", "PYTHONUTF8": "1"}

        def tanda(*a):
            return subprocess.run([PY, ALAT / "tanda_komputer.py", *a], env=benih, check=True, capture_output=True, text=True).stdout.strip()

        (kerja / "catatan.md").write_text("- Percobaan pembaruan\n")
        bagian = "mac" if MAC else "windows"
        env |= {"POTRETKU_DAFTAR": f"{akar}/terbaru.json", "POTRETKU_KUNCI": tanda("kunci")}

        def daftar(t):
            isi = subprocess.run([PY, ALAT / "buat_daftar_versi.py", bagian, baru, versi, f"{akar}/{baru.name}", kerja / "catatan.md"], env={**benih, "TANDA": t}, check=True, capture_output=True, text=True, encoding="utf-8").stdout
            (situs / "terbaru.json").write_text(isi, encoding="utf-8")

        # Berkas yang ditandatangani untuk versi lain harus ditolak.
        daftar(tanda("tanda", str(baru), "0.0.1"))
        h = jalankan(apl, {"baru": versi, "jumlah": jumlah}, env, keluar, "palsu", 180)
        tolak = h["versi"] != versi and not h["langkah"]["pembaruan"]["ok"] and "rusak" in h["langkah"]["pembaruan"]["isi"]
        print("\n== Berkas dengan tanda tangan yang salah", "ditolak" if tolak else f"TIDAK DITOLAK {h}")
        daftar(tanda("tanda", str(baru), versi))
        h = jalankan(apl, {"baru": versi, "jumlah": jumlah}, env, keluar, "baru", 240, versi if WIN else None)
        if h is None:
            # Data dan setelan lama harus tetap terbaca oleh versi barunya.
            h = jalankan(apl, {"baru": versi, "jumlah": jumlah}, env, keluar, "sesudah", 120)
        baik = periksa("Memperbarui dari dalam aplikasi", h) and h["versi"] == versi and tolak and baik
    sys.exit(0 if baik else 1)


if __name__ == "__main__":
    main()
