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
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if re.search(r"(text|content-desc)=\"" + re.escape(sys.argv[1]), n):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2)
        break' "$1")
  if [ -n "$at" ]; then adb shell input tap $at; else echo "TIDAK KETEMU: $1"; fi
}
frame() { echo "== $1"; adb shell dumpsys gfxinfo $app | grep -E 'Total frames|Janky frames:|50th|90th|95th|99th|Slow UI|Slow bitmap' | sort -u; adb shell dumpsys gfxinfo $app reset >/dev/null; }

python3 alat/buat_foto_uji.py /tmp/foto "$jumlah"
tar -C /tmp/foto -cf /tmp/foto.tar .
adb push /tmp/foto.tar /data/local/tmp/ >/dev/null
adb shell "mkdir -p /sdcard/DCIM && tar -C /sdcard/DCIM -xf /data/local/tmp/foto.tar && rm /data/local/tmp/foto.tar"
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
klik Tempat
shot 10-tempat 4
frame "peta"
klik Album
shot 11-album 2
klik Cari
shot 12-cari 2
klik Foto
sleep 1
adb shell input swipe $((W / 4)) $((H / 2)) $((W / 4)) $((H / 2)) 700
shot 13-pilih 1
klik Buang
shot 14-buang 1.5
klik Buang
shot 15-konfirmasi-android 2.5
klik Allow
shot 16-setelah-dibuang 2
klik Album
sleep 1
klik Sampah
shot 17-sampah 2
adb shell input keyevent BACK
sleep 1
klik Foto
adb shell cmd uimode night yes
shot 18-gelap 2
adb shell cmd uimode night no
adb shell dumpsys meminfo $app | grep -E 'TOTAL PSS|Graphics|Native Heap|Java Heap' | head -4
adb logcat -d > "$out/logcat.txt"
if grep -E "FATAL EXCEPTION|Fatal signal|ANR in $app" "$out/logcat.txt"; then
  grep -A40 -E 'FATAL EXCEPTION|Fatal signal' "$out/logcat.txt" | head -80
  exit 1
fi
adb shell pidof $app >/dev/null || { echo "aplikasinya mati"; exit 1; }
