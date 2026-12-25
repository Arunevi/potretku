#!/usr/bin/env bash
# Menggambar semua layar, tiap adegan di prosesnya sendiri dan dua sekaligus.
# Adegan yang lewat waktu dicetak isi utasnya, termasuk yang tidak lagi menjawab sinyal Java, lalu dianggap gagal.
# Pakai: alat/gambar_pratinjau.sh <folder contoh> <folder hasil>
set -uo pipefail
cd "$(dirname "$0")/../android/pratinjau"
export POTRETKU_CONTOH=$1 HASIL=$2
export BATAS=${BATAS:-240}
satu() {
  log=$(mktemp)
  build/install/pratinjau/bin/pratinjau "$HASIL" "$1" > "$log" 2>&1 &
  p=$!
  for _ in $(seq "$BATAS"); do
    kill -0 $p 2>/dev/null || { wait $p; k=$?; cat "$log"; return $k; }
    sleep 1
  done
  echo "MACET: $1"
  cat "$log"
  top -H -b -n 1 -p $p | head -20
  sudo -n env "PATH=$PATH" timeout 60 jhsdb jstack --mixed --pid $p 2>&1 | head -150
  kill -9 $p
  return 1
}
export -f satu
sed -nE 's/^    "([a-z]+)" to \{$/\1/p' src/main/kotlin/Scenes.kt | xargs -P 2 -I{} bash -c 'satu {}'
