#!/usr/bin/env bash
# Memperbarui Potretku dari dalam aplikasinya sendiri di emulator yang sudah menyala, dengan daftar versi dari komputer ini.
# APK-nya harus dibangun dengan -Psumber=http://10.0.2.2:8931/terbaru.json.
# Pakai: alat/uji_pembaruan.sh <apk lama> <apk baru, versi 9.9.9> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/.."
lama=$1 baru=$2 out=$3
app=site.potretku.app
web=$(mktemp -d)
mkdir -p "$out"
gagal=0

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$out/$1.png"; echo "gambar $1"; }
layar() { adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1; adb shell cat /sdcard/layar.xml; }
# Letak tengah teks yang tampil, atau kosong.
letak() {
  layar | python3 -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    if re.search(r"(text|content-desc)=\"(" + sys.argv[1] + ")", n):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2)
        break' "$1"
}
# Menunggu teksnya muncul, lalu mengetuknya.
klik() {
  local at
  for _ in $(seq "${2:-8}"); do at=$(letak "$1"); [ -n "$at" ] && { adb shell input tap $at; return 0; }; sleep 1; done
  echo "TIDAK KETEMU: $1"; return 1
}
tunggu() { for _ in $(seq "${2:-20}"); do [ -n "$(letak "$1")" ] && return 0; sleep 1; done; return 1; }
versi() { adb shell dumpsys package $app | sed -nE 's/.*versionName=([^ ]+).*/\1/p' | head -1 | tr -d '\r'; }
buka() { adb shell am force-stop $app; adb shell am start -W -n $app/.MainActivity >/dev/null; }
cek() { if [ "$2" = "$3" ]; then echo "BENAR  $1: $3"; else echo "SALAH  $1: harusnya '$2', hasilnya '$3'"; gagal=1; fi; }
ada() { if tunggu "$2" "${3:-20}"; then echo "BENAR  $1"; else echo "SALAH  $1: tidak tampil '$2'"; layar | grep -oE '(text|content-desc)="[^"]+"' | head -20; gagal=1; fi; }
daftar() { python3 alat/buat_daftar_versi.py android "$1" 9.9.9 "http://10.0.2.2:8931/$2" alat/catatan-rilis/0.1.1.md > "$web/terbaru.json"; }
# Isi yang dibuat pengguna, dibaca langsung dari indeksnya.
isi() {
  rm -rf /tmp/indeks; mkdir /tmp/indeks
  adb shell am force-stop $app
  for f in indeks.db indeks.db-wal; do adb pull /data/data/$app/databases/$f /tmp/indeks/ >/dev/null 2>&1; done
  python3 -c '
import sqlite3
d = sqlite3.connect("/tmp/indeks/indeks.db")
q = lambda s: d.execute(s).fetchone()[0]
print("album", q("select count(*) from album"), "isi", q("select count(*) from album_item"), "favorit", q("select count(*) from photo where favorite=1"), "keterangan", q("select count(*) from photo where caption is not null"), "foto", q("select count(*) from photo"))'
}

python3 alat/server_uji.py 8931 "$web" > "$out/server.txt" 2>&1 &
server=$!
trap 'kill $server' EXIT
adb root >/dev/null; sleep 2; adb wait-for-device
adb logcat -c

echo "== APK berubah satu byte: daftar menyebut SHA-256 yang asli"
cp "$baru" "$web/rusak.apk"
daftar "$baru" rusak.apk
python3 -c 'import sys; f = open(sys.argv[1], "r+b"); f.seek(5000000); b = f.read(1); f.seek(5000000); f.write(bytes([b[0] ^ 1]))' "$web/rusak.apk"
awal=$(versi)
buka
ada "kartu versi baru tampil" "Potretku 9.9.9 tersedia"
shot 50-kartu
klik "Potretku 9.9.9 tersedia"
shot 51-yang-baru 1.5
klik "Perbarui \("
ada "file rusak ditolak" "File yang diunduh rusak" 40
shot 52-rusak

echo "== APK ditandatangani kunci lain"
bt=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
keytool -genkeypair -keystore /tmp/lain.p12 -storetype PKCS12 -storepass rahasia -alias lain -keyalg RSA -keysize 2048 -dname CN=Lain -validity 30 2>/dev/null
"$bt/apksigner" sign --ks /tmp/lain.p12 --ks-pass pass:rahasia --out "$web/palsu.apk" "$baru"
daftar "$web/palsu.apk" palsu.apk
buka
klik "Perbarui" 20
ada "kunci lain ditolak" "File ini bukan Potretku yang asli" 40
shot 53-kunci-lain
cek "versi tetap yang lama" "$awal" "$(versi)"

echo "== Unduhan terputus lalu dilanjutkan, izin memasang sudah pernah diberikan"
cp "$baru" "$web/putus.apk"
daftar "$baru" putus.apk
adb shell appops set $app REQUEST_INSTALL_PACKAGES allow
# Favorit dan album buatan pengguna, supaya ada yang harus bertahan.
buka
sleep 5
read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1 | tr x ' ')
pilih() { adb shell input swipe $((W / 3)) $((H * 62 / 100)) $((W / 3)) $((H * 62 / 100)) 700; sleep 1; }
adb shell input swipe $((W / 2)) $((H * 7 / 10)) $((W / 2)) $((H * 3 / 10)) 400
sleep 1.5
pilih
klik Favorit
sleep 1.5
pilih
# Tombol Album di bilah pilihan, yang paling bawah di layar.
klik "Album"
klik "Album baru"
sleep 1
adb shell input text Bertahan
klik "Buat"
sleep 2
sebelum=$(isi)
echo "$sebelum"
buka
klik "Perbarui" 20
ada "unduhan terputus dikabari" "Unduhan terputus"
klik "Perbarui"
mulai=$(date +%s)
for _ in $(seq 60); do [ "$(versi)" = 9.9.9 ] && break; sleep 1; done
shot 54-setelah-pasang 0
cek "terpasang tanpa pertanyaan" 9.9.9 "$(versi)"
echo "selesai dalam $(($(date +%s) - mulai)) detik"
adb shell dumpsys activity activities | grep -E 'topResumedActivity|ResumedActivity' | head -2
sesudah=$(isi)
grep -E 'GET /putus' "$out/server.txt"
cek "album, favorit, dan indeks bertahan" "$sebelum" "$sesudah"
buka
ada "kabar versi baru" "Potretku sekarang versi 9.9.9" 8
shot 55-versi-baru 0
klik Album
sleep 1
klik Pengaturan
sleep 1
# Panjang Pengaturan berubah tiap ada bagian baru, jadi digulir sampai barisnya benar-benar tampil.
for _ in $(seq 8); do
  adb shell input swipe 500 1800 500 700 300
  sleep 1
  [ -n "$(letak "Cek versi baru")" ] && break
done
klik "Cek versi baru"
ada "cek manual" "Sudah versi terbaru" 10
shot 56-pengaturan

echo "== Pemasangan pertama: izin memasang belum ada"
adb uninstall $app >/dev/null
adb install "$lama" >/dev/null
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO ACCESS_MEDIA_LOCATION; do adb shell pm grant $app android.permission.$p; done
cp "$baru" "$web/utuh.apk"; daftar "$baru" utuh.apk
buka
klik "Potretku 9.9.9 tersedia" 25
shot 57-pertama-kali 1.5
klik "Perbarui \("
ada "Android bertanya izin" "Settings" 40
shot 58-izin
klik Settings
shot 59-saklar 2
klik "Allow from this source"
sleep 2
shot 60-setelah-saklar 0
klik "Update" 5 || { adb shell input keyevent BACK; sleep 2; shot 61-kembali 0; klik "Update" 5; }
for _ in $(seq 40); do [ "$(versi)" = 9.9.9 ] && break; sleep 1; done
shot 62-terpasang 1
cek "terpasang setelah izin diberikan" 9.9.9 "$(versi)"

adb logcat -d -s PotretkuBaru | tail -30
if adb logcat -d | grep -A30 -E "FATAL EXCEPTION|ANR in $app" | grep -q "$app"; then adb logcat -d | grep -A30 -E "FATAL EXCEPTION|ANR in $app" | head -60; gagal=1; fi
exit $gagal
