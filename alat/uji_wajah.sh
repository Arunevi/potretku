#!/usr/bin/env bash
# Mencoba pengenalan wajah di emulator yang sudah menyala, dengan potret domain publik. Isi DCIM emulator diganti.
# Pakai: alat/uji_wajah.sh <apk> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/.."
apk=$1 out=$2
app=site.potretku.app
mkdir -p "$out"
. alat/layar.sh
gagal=0
harus() { if "${@:2}" >/dev/null; then echo "OK $1"; else echo "GAGAL $1"; gagal=1; fi; }
tampil() { tulisan | grep -qE "$1"; }

python3 alat/buat_foto_wajah.py /tmp/wajah
python3 alat/buat_foto_uji.py /tmp/latar 120
mkdir -p /tmp/susulan
ls /tmp/wajah/*.jpg | tail -5 | xargs -I{} mv {} /tmp/susulan/
adb shell 'rm -rf /sdcard/DCIM/*; mkdir -p /sdcard/DCIM/Wajah'
adb push /tmp/latar/. /sdcard/DCIM/ >/dev/null
adb push /tmp/wajah/. /sdcard/DCIM/Wajah/ >/dev/null
adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null
adb install -r "$apk" >/dev/null || exit 1
adb shell pm clear $app >/dev/null
for p in READ_MEDIA_IMAGES READ_MEDIA_VIDEO ACCESS_MEDIA_LOCATION POST_NOTIFICATIONS; do adb shell pm grant $app android.permission.$p; done
read -r W H < <(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1 | tr x ' ')
X=$((W / 2))
adb logcat -c

echo "== dibuka tanpa diisi daya: hanya sedikit foto terbaru"
adb shell dumpsys battery unplug
adb shell am start -W -n $app/.MainActivity >/dev/null
tunggu_log 'Wajah: .*Open' 120
klik Orang
shot w01-orang-awal 2
echo "== pindai sekarang"
klik "Pindai sekarang"
sleep 2
adb shell dumpsys activity services $app | grep -E 'isForeground|FaceService' | head -3
adb shell cmd statusbar expand-notifications
shot w02-pemberitahuan 2
adb shell cmd statusbar collapse
tunggu_log 'Wajah: .*Hand' 420 || gagal=1
sleep 3
shot w03-orang 2
tulisan
harus "ada kelompok wajah" tampil 'Siapa ini'

echo "== aplikasi ditutup, foto baru datang, lalu HP diisi daya"
adb shell input keyevent HOME
sleep 1
adb push /tmp/susulan/. /sdcard/DCIM/Wajah/ >/dev/null
adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null
adb shell dumpsys battery set ac 1
adb shell dumpsys battery set status 2
adb shell cmd jobscheduler run -f $app 41
tunggu_log 'Wajah: .*Charging' 120 || gagal=1
adb shell am start -W -n $app/.MainActivity >/dev/null
sleep 2
klik Foto
sleep 1
klik Orang
sleep 2
echo "== beri nama"
klik "Siapa ini?"
sleep 1.5
adb shell input text "Contoh%sSatu"
shot w04-beri-nama 1.5
adb shell input keyevent ENTER
shot w05-dinamai 1.5
harus "namanya tampil" tampil '^Contoh Satu$'
echo "== halaman orang dan kotak wajah"
sleep 4
klik "Contoh Satu"
shot w06-halaman 2.5
tap $((W * 15 / 100)) $((H * 72 / 100))
sleep 2.5
klik "Tampilkan nama"
shot w07-kotak 2
harus "nama di kotak wajah" tampil '^Contoh Satu$'
klik Lainnya
shot w08-menu-foto 1.5
kembali
klik Info
shot w09-info 2
kembali 1.5
kembali 2
kembali 2
echo "== menu tahan, gabung, urungkan"
adb shell input swipe $((W * 14 / 100)) $((H * 24 / 100)) $((W * 14 / 100)) $((H * 24 / 100)) 900
shot w10-menu 1.5
harus "menu tahan" tampil 'Sematkan di atas'
kembali 1.5
klik "Pilih untuk digabung"
sleep 1
klik "Contoh Satu"
klik "Siapa ini?"
shot w11-gabung 1.5
klik Gabungkan
shot w12-digabung 1.5
klik Urungkan
shot w13-diurungkan 2
echo "== cari menurut orang"
klik Cari
sleep 1.5
shot w15-cari 1
klik "Contoh Satu"
shot w16-hasil 2
harus "pencarian orang" tampil '^1[0-9] hasil'
tulisan | grep hasil
kembali
kembali 1.5
klik Album
sleep 1
klik "Buat album"
sleep 1
klik "Album pintar"
sleep 1.5
klik "Contoh Satu"
shot w17-album-pintar 1.5
kembali
klik Pengaturan
sleep 1
adb shell input swipe $X $((H * 8 / 10)) $X $((H * 3 / 10)) 300
shot w18-pengaturan 1.5
adb shell dumpsys battery reset
adb logcat -d -s Potretku:I | grep -iE 'wajah'
adb logcat -d > "$out/logcat-wajah.txt"
if grep -E "FATAL EXCEPTION|Fatal signal|ANR in $app" "$out/logcat-wajah.txt"; then
  grep -A40 -E 'FATAL EXCEPTION|Fatal signal' "$out/logcat-wajah.txt" | head -80
  exit 1
fi
adb shell pidof $app >/dev/null || { echo "aplikasinya mati"; exit 1; }
exit $gagal
