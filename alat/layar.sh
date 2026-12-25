# Memakai layar emulator seperti jari. Dipanggil dengan `. alat/layar.sh` setelah $out diisi.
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
kembali() { adb shell input keyevent BACK; sleep "${1:-1}"; }
# Semua tulisan yang sedang tampil, satu baris per tulisan.
tulisan() {
  adb shell uiautomator dump /sdcard/layar.xml >/dev/null 2>&1
  adb shell cat /sdcard/layar.xml | grep -oE ' text="[^"]+"' | sed -E 's/ text="(.*)"/\1/'
}
# Menunggu satu baris log, lalu mencetaknya: tunggu_log <pola> <detik>
tunggu_log() {
  for _ in $(seq "$2"); do
    adb logcat -d -s Potretku:I | grep -m1 -E "$1" && return 0
    sleep 1
  done
  echo "TIDAK MUNCUL dalam $2 detik: $1"
  return 1
}
