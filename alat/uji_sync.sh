#!/usr/bin/env bash
# Mengirim foto palsu dari emulator ke layanan NAS yang jalan di komputer ini, sambil jaringannya diganggu.
# Emulatornya harus sudah menyala dan boleh diisi ulang.
# Pakai: alat/uji_sync.sh <apk> <potretku-nas> <folder hasil> [jumlah foto]
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 nas=$(realpath "$2") out=$3 jumlah=${4:-600}
app=site.potretku.app
d=$(mktemp -d)
net=$d/jaringan
mkdir -p "$out" "$d/data" "$d/tujuan" "$d/lama/Foto lama"
gagal=0

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$out/$1.png"; echo "gambar $1"; }
layar() { adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1; adb shell cat /sdcard/layar.xml; }
# letak <pola> [akhir]: tengah tulisan pertama, atau yang terakhir, yaitu yang paling depan.
letak() {
  layar | python3 -c '
import re, sys
L = re.findall(r"<node [^>]*>", sys.stdin.read())
for n in reversed(L) if len(sys.argv) > 2 else L:
    if re.search(r"(text|content-desc)=\"(" + sys.argv[1] + ")", n):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2)
        break' "$@"
}
klik_akhir() { local at; at=$(letak "$1" akhir); [ -n "$at" ] && adb shell input tap $at || echo "TIDAK KETEMU: $1"; }
klik() {
  local at
  for _ in $(seq "${2:-10}"); do at=$(letak "$1"); [ -n "$at" ] && { adb shell input tap $at; return 0; }; sleep 1; done
  echo "TIDAK KETEMU: $1"; return 1
}
tunggu() { for _ in $(seq "${2:-20}"); do [ -n "$(letak "$1")" ] && return 0; sleep 1; done; return 1; }
ada() { if tunggu "$2" "${3:-20}"; then echo "BENAR  $1"; else echo "SALAH  $1: tidak tampil '$2'"; layar | grep -oE '(text|content-desc)="[^"]+"' | head -25; gagal=1; fi; }
cek() { if [ "$2" = "$3" ]; then echo "BENAR  $1: $3"; else echo "SALAH  $1: harusnya '$2', hasilnya '$3'"; gagal=1; fi; }
buka() { adb shell am start -W -n $app/.MainActivity >/dev/null; }
di_hp() { adb shell "cd /sdcard/DCIM && find . -type f ! -path '*/.*' -exec sha256sum {} +" | tr -d '\r' | sort -k2; }
di_nas() { (cd "$d/tujuan" && find . -type f ! -path './.*' ! -path '*/@*' -exec sha256sum {} +); }
banyak() { di_nas | wc -l; }
# Menunggu sampai semua isi yang diminta ada di folder NAS.
sampai() {
  for _ in $(seq "${2:-120}"); do
    di_nas | cut -d' ' -f1 | sort -u > "$d/ada"
    [ -z "$(comm -23 "$1" "$d/ada")" ] && return 0
    sleep 1
  done
  return 1
}
# Menunggu Potretku menyebut semua foto aman, lalu mencetak jumlah "Aman di NAS" dari tampilan yang sama.
# Sekali saja tulisannya muncul dengan jumlah yang salah, itu janji palsu, jadi tidak ditunggu sampai benar.
jumlah_aman() {
  local l
  for _ in $(seq "${1:-90}"); do
    l=$(layar)
    if [[ $l == *'text="Semua foto aman di NAS"'* ]]; then
      python3 -c 'import re, sys; print(re.search(r"text=\"Aman di NAS\".*?text=\"([\d.]+)\"", sys.stdin.read(), re.S)[1].replace(".", ""))' <<< "$l"
      return
    fi
    sleep 1
  done
  echo "tidak pernah disebut aman"
}
wifi() { adb shell cmd wifi status | grep -q "Wifi is connected"; }
pindai() { adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null; }

echo 0 > "$net"
python3 alat/jaringan_uji.py 8470 8471 "$net" & jaringan=$!
python3 alat/buat_foto_uji.py "$d/foto" "$jumlah"
# Isi besar yang acak, supaya kirimannya cukup lama untuk diganggu.
head -c 180000000 /dev/urandom > "$d/foto/Camera/VID_20270101_080000.mp4"
# Satu foto sudah ada di folder lama NAS. Yang ini tidak boleh dikirim lagi.
lama=$(find "$d/foto/Camera" -name '*.jpg' | sort | sed -n 5p)
cp "$lama" "$d/lama/Foto lama/dari dulu.jpg"
sha_lama=$(sha256sum < "$lama" | cut -d' ' -f1)
# Satu foto lama hanya ada di NAS. Tanggalnya paling baru, supaya jadi yang pertama di linimasa.
foto_nas() {
  python3 - "$1" "$2" "$3" <<'PY'
import sys
from PIL import Image
sys.path.insert(0, "alat")
from buat_foto_uji import gambar
ex = Image.Exif()
ex.get_ifd(0x8769)[0x9003] = sys.argv[3]
gambar(int(sys.argv[2])).save(sys.argv[1], quality=90, exif=ex)
PY
}
foto_nas "$d/lama/Foto lama/kakek.jpg" 990003 "2027:02:01 09:00:00"
POTRETKU_TUJUAN=$d/tujuan POTRETKU_DATA=$d/data POTRETKU_LAMA=$d/lama POTRETKU_PORT=8471 POTRETKU_SISA_GB=1 POTRETKU_NAMA="NAS uji" "$nas" > "$out/nas.txt" 2>&1 & layanan=$!
trap 'kill $jaringan $layanan 2>/dev/null; rm -rf "$d"' EXIT
for _ in $(seq 60); do
  kode=$(sed -n 's/^Kode   : //p' "$out/nas.txt" | tail -1)
  [ -n "$kode" ] && break
  sleep 0.5
done
[ -n "$kode" ] || { echo "Layanan NAS tidak mencetak kode."; cat "$out/nas.txt"; exit 1; }

adb uninstall $app >/dev/null 2>&1
adb shell 'rm -rf /sdcard/DCIM/*'
tar -C "$d/foto" -cf "$d/foto.tar" . && adb push "$d/foto.tar" /data/local/tmp/ >/dev/null
adb shell "mkdir -p /sdcard/DCIM && tar -C /sdcard/DCIM -xf /data/local/tmp/foto.tar && rm /data/local/tmp/foto.tar"
rm "$d/foto.tar"
pindai
adb shell cmd uimode night no
# Emulatornya kadang menyala tanpa Wi-Fi, dan Potretku memang menunggu Wi-Fi.
for n in $(seq 60); do
  wifi && break
  [ $((n % 15)) = 0 ] && { echo "Wi-Fi belum tersambung, dinyalakan ulang"; adb shell svc wifi disable; sleep 2; adb shell svc wifi enable; }
  sleep 2
done
wifi || { echo "Emulatornya tidak punya Wi-Fi, jadi sync tidak bisa diuji."; adb shell cmd wifi status; exit 1; }
adb reverse tcp:8470 tcp:8470
adb install -r "$apk" >/dev/null || exit 1
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO ACCESS_MEDIA_LOCATION POST_NOTIFICATIONS; do adb shell pm grant $app android.permission.$p; done
adb logcat -c
awal=$(di_hp)
echo "$awal" | awk -v l="$sha_lama" '$1 != l { print $1 }' | sort -u > "$d/harus"

echo "== memasangkan lewat tautan QR"
adb shell "am start -W -a android.intent.action.VIEW -d 'potretku://pasang?alamat=http%3A%2F%2F127.0.0.1%3A8470&kode=$kode'" >/dev/null
ada "menanyakan dulu sebelum menyambung" "Sambungkan ke NAS ini" 30
shot sync-01-pasangkan
klik "Pasangkan$|Pasangkan\""
ada "tersambung" "Siap mengirim"
shot sync-02-siap 2
cek "belum ada yang dikirim sebelum Mulai" 0 "$(banyak)"

echo "== mengirim, lalu jaringan putus di tengah video"
echo 6 > "$net"
klik "Mulai kirim"
ada "sedang mengirim" "Mengirim"
for _ in $(seq 40); do [ "$(cat "$net.byte")" -gt 40000000 ] && break; sleep 0.5; done
shot sync-03-mengirim 0
echo putus > "$net"
ada "putusnya diberitahukan" "NAS tidak terjangkau" 40
shot sync-04-putus 0
# Lebih pelan, supaya videonya masih dikirim saat Potretku ditinggal walau emulatornya lambat.
# Sesudah video hanya ada foto kecil, dan kirimannya tidak sampai 1 MB dalam beberapa detik.
echo 1.5 > "$net"
ada "lanjut sendiri setelah tersambung" "Mengirim" 60

echo "== Potretku ditinggal, kirimannya jalan terus"
adb shell input keyevent HOME
sleep 3
adb shell cmd jobscheduler get-job-state $app 4
di=$(cat "$net.byte")
sleep 6
echo "Terkirim: $di lalu $(cat "$net.byte") byte"
cek "tetap mengirim di latar belakang" ya "$([ "$(cat "$net.byte")" -gt "$((di + 1000000))" ] && echo ya)"
adb shell cmd statusbar expand-notifications; shot sync-05-notifikasi 1.5; adb shell cmd statusbar collapse
echo 0 > "$net"
if sampai "$d/harus" 240; then echo "BENAR  semua foto sampai, isinya sama persis"; else echo "SALAH  masih kurang $(comm -23 "$d/harus" "$d/ada" | wc -l) foto"; gagal=1; fi
cek "tidak ada yang tersimpan dua kali" "$(wc -l < "$d/harus")" "$(banyak)"
cek "foto yang sudah ada di folder lama tidak dikirim" 0 "$(di_nas | grep -c "$sha_lama")"
isi=$(adb shell "du -cb /sdcard/DCIM/*/* | tail -1" | awk '{ print $1 }' | tr -d '\r')
cek "video dilanjutkan, tidak diulang dari awal" ya "$([ "$(cat "$net.byte")" -lt "$((isi + 45000000))" ] && echo ya)"
buka
ada "layarnya menyebut beres" "Semua foto aman di NAS" 40
shot sync-06-beres 2

echo "== foto baru terkirim tanpa Potretku dibuka"
adb shell input keyevent HOME
sleep 2
python3 - "$d" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, "alat")
from buat_foto_uji import gambar
d = Path(sys.argv[1])
gambar(990001).save(d / "IMG_20270102_090000.jpg", quality=90)
gambar(990002).save(d / "IMG_20270102_090100.jpg", quality=90)
PY
adb push "$d/IMG_20270102_090000.jpg" /sdcard/DCIM/Camera/ >/dev/null
pindai
sha256sum < "$d/IMG_20270102_090000.jpg" | cut -d' ' -f1 > "$d/baru"
if sampai "$d/baru" 180; then echo "BENAR  foto baru sampai sendiri"; else echo "SALAH  foto baru tidak sampai"; adb shell dumpsys jobscheduler $app | tail -60; gagal=1; fi

echo "== foto kembar, foto yang diubah, dan Wi-Fi mati"
sebelum=$(banyak)
adb shell svc wifi disable; sleep 4
# Isi yang sama dengan nama lain, lalu satu foto ditimpa isi baru.
adb shell cp /sdcard/DCIM/Camera/IMG_20270102_090000.jpg /sdcard/DCIM/Camera/IMG_20270102_090000_salinan.jpg
adb push "$d/IMG_20270102_090100.jpg" /sdcard/DCIM/Camera/IMG_20270102_090000.jpg >/dev/null
adb shell touch /sdcard/DCIM/Camera/IMG_20270102_090000.jpg
pindai
buka
sleep 3
klik "Sync ke NAS|Menunggu Wi-Fi" 3 || true
ada "menunggu Wi-Fi" "Menunggu Wi-Fi" 30
shot sync-07-wifi 0
cek "tanpa Wi-Fi tidak ada yang dikirim" "$sebelum" "$(banyak)"
adb shell svc wifi enable
sha256sum < "$d/IMG_20270102_090100.jpg" | cut -d' ' -f1 > "$d/baru"
if sampai "$d/baru" 90; then echo "BENAR  isi barunya sampai"; else echo "SALAH  isi barunya tidak sampai"; gagal=1; fi
ada "beres lagi" "Semua foto aman di NAS" 40
cek "hanya satu file bertambah, yang lama tetap ada" "$((sebelum + 1))" "$(banyak)"

echo "== layar lain"
adb shell input swipe 500 1800 500 400 300; shot sync-08-bawah 1.5
adb shell input swipe 500 1800 500 400 300; shot sync-09-bawah 1.5
adb shell input keyevent BACK; shot sync-10-foto 2
# Yang ada di HP tidak boleh berubah sama sekali, selain yang diubah uji ini.
cek "file di HP tidak tersentuh" "$awal" "$(di_hp | grep -v IMG_20270102)"
cek "tidak ada sisa kiriman di NAS" 0 "$(find "$d/tujuan" -name '*.part' | wc -l)"

echo "== izin hanya untuk sebagian foto"
sebelum=$(banyak)
# Sama seperti memilih "Pilih foto" di Android 14 ke atas. Mencabut izin mematikan aplikasinya.
adb shell pm grant $app android.permission.READ_MEDIA_VISUAL_USER_SELECTED
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO; do adb shell pm revoke $app android.permission.$p; done
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity --ez sync true >/dev/null
ada "menyebut hanya foto yang diizinkan" "Foto yang diizinkan aman di NAS" 40
shot sync-11-sebagian 1
cek "tidak menyebut semua foto aman" "" "$(letak "Semua foto aman")"
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO; do adb shell pm grant $app android.permission.$p; done
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity --ez sync true >/dev/null
cek "disebut aman lagi hanya setelah semua foto di HP dihitung" "$(di_hp | wc -l)" "$(jumlah_aman)"
cek "tidak ada yang dikirim ulang" "$sebelum" "$(banyak)"

echo "== foto yang hanya ada di NAS"
# Foto ini dikirim dulu, lalu dihapus dari HP. Yang di NAS harus tetap ada, dan tetap terlihat dari HP.
foto_nas "$d/IMG_20270120_100000.jpg" 990004 "2027:01:20 10:00:00"
adb push "$d/IMG_20270120_100000.jpg" /sdcard/DCIM/Camera/ >/dev/null
pindai
sha_jauh=$(sha256sum < "$d/IMG_20270120_100000.jpg" | cut -d' ' -f1)
echo "$sha_jauh" > "$d/baru"
sampai "$d/baru" 120 || { echo "SALAH  foto untuk uji ini tidak sampai"; gagal=1; }
letak_jauh=$(di_nas | grep "$sha_jauh" | cut -c67-)
adb shell rm /sdcard/DCIM/Camera/IMG_20270120_100000.jpg
pindai
hp=$(di_hp)
sebelum=$(banyak)
adb shell am force-stop $app
buka
read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1 | tr x ' ')
sleep 12
shot sync-12-linimasa 1
# Petaknya digambar tanpa tulisan, jadi dicoba dari atas sampai foto yang dimaksud terbuka.
for y in 45 40 50 35 55; do
  adb shell input tap $((W / 10)) $((H * y / 100)); sleep 1.5
  [ -n "$(letak "Foto, .*1 Februari 2027")" ] && break
  adb shell input keyevent BACK; sleep 1
  [ -n "$(letak "Album\"")" ] || { buka; sleep 4; }
done
ada "foto lama di NAS tampil dan terbuka di HP" "Foto, .*1 Februari 2027" 5
sleep 4
shot sync-13-foto-nas 0
klik "Info\""
ada "disebut hanya ada di NAS" "Hanya ada di NAS" 15
shot sync-14-info-nas 1
adb shell input keyevent BACK; sleep 1

klik "Buang\""; sleep 1.5
klik_akhir "Buang\""
sleep 3
shot sync-15-lama-ditolak 0
cek "foto di folder lama tidak bisa dibuang" ya "$([ -f "$d/lama/Foto lama/kakek.jpg" ] && echo ya)"

# Di emulator yang lambat, satu geseran cepat bisa tidak terbaca.
for _ in 1 2 3; do
  adb shell input swipe $((W * 8 / 10)) $((H / 2)) $((W * 2 / 10)) $((H / 2)) 250; sleep 2
  [ -n "$(letak "Foto, .*1 Februari 2027")" ] || break
done
ada "foto yang dihapus dari HP masih bisa dibuka dari NAS" "Foto, .*20 Januari 2027" 10
cek "menghapus di HP tidak menghapus di NAS" "$sha_jauh" "$(sha256sum "$d/tujuan/$letak_jauh" | cut -d' ' -f1)"
klik "Buang\""; sleep 1.5
shot sync-16-tanya 0
cek "belum dibuang sebelum disetujui" ya "$([ -f "$d/tujuan/$letak_jauh" ] && echo ya)"
klik_akhir "Buang\""
for _ in $(seq 20); do [ -f "$d/tujuan/$letak_jauh" ] || break; sleep 1; done
sleep 1
shot sync-17-dibuang 0
cek "pindah utuh ke tempat sampah NAS" "$sha_jauh" "$(find "$d/tujuan/.potretku/sampah/$sha_jauh" -name '*.jpg' -exec sha256sum {} + | cut -d' ' -f1)"
cek "foto lain di NAS tidak ikut pindah" "$((sebelum - 1))" "$(banyak)"
adb shell am force-stop $app
adb shell am start -W -n $app/.MainActivity --ez sync true >/dev/null
sleep 3
for _ in 1 2 3 4 5; do
  [ -n "$(letak "Tempat sampah NAS")" ] && break
  adb shell input swipe $((W / 2)) $((H * 7 / 10)) $((W / 2)) $((H * 3 / 10)) 300; sleep 1.5
done
klik "Tempat sampah NAS"
ada "tampil di tempat sampah NAS" "IMG_20270120_100000" 15
shot sync-18-sampah-nas 1
klik "Kembalikan"
for _ in $(seq 20); do [ -f "$d/tujuan/$letak_jauh" ] && break; sleep 1; done
cek "kembali ke tempat asalnya dengan isi yang sama" "$sha_jauh" "$(sha256sum "$d/tujuan/$letak_jauh" | cut -d' ' -f1)"
cek "tidak ada foto NAS yang hilang" "$sebelum" "$(banyak)"
cek "file di HP tetap tidak tersentuh" "$hp" "$(di_hp)"

adb logcat -d > "$out/logcat-sync.txt"
grep -h PotretkuSync "$out/logcat-sync.txt" | tail -40
if grep -E "FATAL EXCEPTION|Fatal signal|ANR in $app" "$out/logcat-sync.txt"; then
  grep -A40 -E 'FATAL EXCEPTION|Fatal signal' "$out/logcat-sync.txt" | head -80
  gagal=1
fi
exit $gagal
