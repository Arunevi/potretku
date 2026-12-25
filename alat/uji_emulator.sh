#!/usr/bin/env bash
# Memasang APK di emulator yang sudah menyala, mengisinya dengan ribuan foto palsu, lalu memakainya seperti orang.
# Pakai: alat/uji_emulator.sh <apk> <folder hasil> [jumlah foto]
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 out=$2 jumlah=${3:-6000}
app=site.potretku.app
mkdir -p "$out"

shot() { sleep "${2:-1.2}"; adb exec-out screencap -p > "$out/$1.png"; echo "gambar $1"; }
tap() { adb shell input tap "$1" "$2"; }
# Mengetuk teks yang tampil di layar, dicari lewat label aksesibilitas.
klik() {
  adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1
  local at
  at=$(adb shell cat /sdcard/layar.xml | python3 -c '
import re, sys
semua = re.findall(r"<node [^>]*>", sys.stdin.read())
nama = r"(text|content-desc)=\"" + re.escape(sys.argv[1])
# Yang persis sama didahulukan daripada yang hanya berawalan sama.
for n in [n for n in semua if re.search(nama + "\"", n)] + [n for n in semua if re.search(nama, n)]:
    if n:
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2)
        break' "$1")
  if [ -n "$at" ]; then adb shell input tap $at; else echo "TIDAK KETEMU: $1"; fi
}
# Waktu per tahap di utas tampilan. Angka GPU diabaikan karena emulator menggambar dengan CPU.
frame() {
  echo "== $1"
  adb shell dumpsys gfxinfo $app framestats | python3 -c '
import sys
rows, head = [], None
for l in sys.stdin:
    c = l.strip().rstrip(",").split(",")
    if c[0] == "Flags": head = c
    elif head and len(c) == len(head) and c[0] == "0": rows.append(dict(zip(head, map(int, c))))
def tahap(nama, a, b):
    v = sorted((r[b] - r[a]) / 1e6 for r in rows)
    if v: print(f"{nama:22} tengah {v[len(v) // 2]:6.1f} ms   p90 {v[len(v) * 9 // 10]:6.1f} ms   terburuk {v[-1]:6.1f} ms")
print(len(rows), "frame")
tahap("masukan dan animasi", "HandleInputStart", "PerformTraversalsStart")
tahap("susun", "PerformTraversalsStart", "DrawStart")
tahap("catat gambar", "DrawStart", "SyncQueued")
tahap("kirim ke GPU", "SyncStart", "SwapBuffers")'
  adb shell dumpsys gfxinfo $app reset >/dev/null
}

python3 alat/buat_foto_uji.py /tmp/foto "$jumlah"
tar -C /tmp/foto -cf /tmp/foto.tar .
adb push /tmp/foto.tar /data/local/tmp/ >/dev/null
adb shell "mkdir -p /sdcard/DCIM && tar -C /sdcard/DCIM -xf /data/local/tmp/foto.tar && rm /data/local/tmp/foto.tar"
(for i in 1 2 3 4 5 6; do adb shell input swipe 500 1500 500 600 300; adb shell input swipe 500 600 500 1500 300; done) &
adb shell screenrecord --time-limit 5 --size 720x1280 /sdcard/DCIM/Camera/VID_20261219_101010.mp4
adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null
adb shell cmd uimode night no
adb shell settings put secure navigation_mode 2 2>/dev/null
adb install -r "$apk" || exit 1
adb logcat -c

adb shell am start -W -n $app/.MainActivity | grep -E 'TotalTime|Status'
shot 01-izin 4
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO ACCESS_MEDIA_LOCATION; do adb shell pm grant $app android.permission.$p; done
adb shell am force-stop $app
echo "== buka pertama, indeks kosong"
adb shell am start -W -n $app/.MainActivity | grep TotalTime
shot 02-memindai 1
shot 03-hari 10
adb shell am force-stop $app
adb logcat -d -s Potretku:I | tail -20
echo "== buka kedua"
adb shell am start -W -n $app/.MainActivity | grep TotalTime
sleep 3
read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1 | tr x ' ')
X=$((W / 2))
adb shell dumpsys gfxinfo $app reset >/dev/null
for _ in 1 2 3 4 5 6; do adb shell input swipe $X $((H * 7 / 10)) $X $((H / 4)) 90; sleep 0.5; done
shot 04-setelah-lempar 0
frame "lempar di tampilan Hari"
shot 05-berhenti 2
tap $((W / 4)) $((H / 2))
shot 06-foto 1.5
adb shell input swipe $((W * 8 / 10)) $((H / 2)) $((W * 2 / 10)) $((H / 2)) 120
shot 07-foto-berikutnya 1
adb shell input swipe $X $((H * 6 / 10)) $X $((H * 3 / 10)) 150
shot 08-info 1.5
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
shot 09-kembali 1
frame "penampil"
# Gulir ke atas sedikit supaya bilah bawah muncul lagi.
adb shell input swipe $X $((H * 4 / 10)) $X $((H * 6 / 10)) 200
sleep 1.5
klik Tempat
shot 10-tempat 4
frame "peta"
klik Album
shot 11-album 2
klik Foto
sleep 1
klik Menu
shot 12a-menu 1
klik "Kerapatan grid"
shot 12-kerapatan 1.5
adb shell input keyevent BACK
sleep 1
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 4
adb shell input swipe $X $((H * 7 / 10)) $X $((H * 3 / 10)) 400
sleep 1.5
adb shell input swipe $((W / 3)) $((H * 62 / 100)) $((W / 3)) $((H * 62 / 100)) 700
shot 13-pilih 1
klik Buang
shot 14-buang 1.5
shot 15-konfirmasi-android 2.5
klik Allow
shot 16-setelah-dibuang 2
# Gulir ke atas sedikit supaya bilah bawah muncul lagi.
adb shell input swipe $X $((H * 4 / 10)) $X $((H * 6 / 10)) 200
sleep 1.5
klik Album
sleep 1
klik Sampah
shot 17-sampah 2
adb shell input keyevent BACK
sleep 1
klik Foto
# Pulihkan dari sampah.
klik Album
sleep 1
klik Sampah
sleep 1.5
klik "Kembalikan semua"
sleep 2
klik Allow
shot 19-dipulihkan 2
kembali() { adb shell input keyevent BACK; sleep "${1:-1}"; }
kembali
klik Foto
sleep 1
# Edit satu foto lalu simpan sebagai foto baru.
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 4
klik Menu
sleep 1
klik "Lompat ke tanggal"
shot 30-lompat 1.5
kembali
adb shell input swipe $X $((H * 7 / 10)) $X $((H * 3 / 10)) 400
sleep 1.5
tap $((W / 3)) $((H * 62 / 100))
sleep 1.5
klik Edit
sleep 2.5
klik Filter
sleep 1.5
klik Senja
shot 31-filter 1.5
klik Potong
sleep 1
klik 1:1
sleep 0.5
klik Putar
shot 32-potong 1.5
klik Simpan
shot 33-tersimpan 4
klik Info
sleep 1.5
klik "Keterangan foto"
sleep 1
adb shell input text "Bukit%sbiru"
shot 34-keterangan 1.5
kembali 1.5
kembali 1.5
klik Lainnya
shot 35-menu-foto 1
klik Arsipkan
sleep 1.5
klik Lainnya
sleep 1
klik Kunci
sleep 1.5
klik Bagikan
shot 36-bagikan 1.5
klik Kecil
sleep 0.5
klik "Bagikan,"
shot 37-menu-android 3
kembali
kembali
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 3
klik Album
sleep 1.5
klik "Buat album"
sleep 1
klik "Album pintar"
sleep 1.5
klik Jakarta
shot 38-album-pintar 1.5
klik "Buat,"
shot 39-isi-album-pintar 2
kembali 1.5
klik Arsip
shot 40-arsip 2
kembali 1.5
klik Terkunci
sleep 1.5
adb shell locksettings set-pin 1234
adb shell input swipe $X $((H * 42 / 100)) $X $((H * 42 / 100)) 1500
sleep 2
adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1
adb shell cat /sdcard/layar.xml | grep -oE 'text="[^"]+"' | head -8
adb shell input text 1234
adb shell input keyevent ENTER
sleep 3
# Layar ini memakai FLAG_SECURE, jadi yang diperiksa teksnya, bukan gambarnya.
adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1
adb shell cat /sdcard/layar.xml | grep -oE '(text|content-desc)="[^"]+"' | sort -u | head -12
shot 41-terkunci 1
adb shell locksettings clear --old 1234
kembali 1.5
kembali 1.5
klik Album
sleep 1
klik Tempat
sleep 3
klik "Tampilkan jejak"
shot 42-jejak 2
klik "Putar perjalanan"
shot 43-perjalanan 4
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 4
# Kartu kilas balik pertama, kalau ada.
tap $((W / 6)) $((H * 20 / 100))
shot 44-cerita 3
kembali 1.5
klik Album
sleep 1
klik Pengaturan
sleep 1
klik "Foto mirip"
shot 45-mirip 2.5
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 3
klik Menu
sleep 1
klik Pengaturan
sleep 1
klik "Kilas balik di atas Foto"
kembali 1.5
tap $((W / 10)) $((H * 24 / 100))
shot 20-video 2.5
adb shell input swipe $((W * 8 / 10)) $((H / 2)) $((W * 2 / 10)) $((H / 2)) 120
shot 20b-digeser 1.5
adb shell "input tap $((W * 7 / 10)) $((H * 4 / 10)) & sleep 0.12; input tap $((W * 7 / 10)) $((H * 4 / 10))"
shot 21-besar 3
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
sleep 1
adb shell cmd uimode night yes
shot 22-gelap 2
adb shell cmd uimode night no
adb shell dumpsys meminfo $app | grep -E 'TOTAL PSS|Graphics|Native Heap|Java Heap' | head -4
adb logcat -d > "$out/logcat.txt"
if grep -E "FATAL EXCEPTION|Fatal signal|ANR in $app" "$out/logcat.txt"; then
  grep -A40 -E 'FATAL EXCEPTION|Fatal signal' "$out/logcat.txt" | head -80
  exit 1
fi
adb shell pidof $app >/dev/null || { echo "aplikasinya mati"; exit 1; }
