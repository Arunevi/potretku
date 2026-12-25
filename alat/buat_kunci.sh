#!/usr/bin/env bash
# Membuat kunci tanda tangan Potretku sekali saja, lalu menyimpannya di GitHub Secrets.
# Dijalankan pemilik repo di komputernya sendiri (macOS atau Linux).
#
# Tanpa kunci yang tetap, APK versi baru tidak bisa dipasang menimpa yang lama.
# Kuncinya dibuat di komputer ini dan tidak pernah masuk repo.
set -euo pipefail
repo=Arunevi/potretku
dir=${1:-"$HOME/Kunci Potretku"}
file="$dir/potretku.p12"

command -v openssl >/dev/null || { echo "openssl tidak ditemukan." >&2; exit 1; }
umask 077
mkdir -p "$dir"

if [ -e "$file" ]; then
  echo "Kunci sudah ada di $dir, jadi dipakai lagi."
  pass=$(cat "$dir/sandi.txt")
else
  pass=$(openssl rand -hex 24)
  printf '%s' "$pass" > "$dir/sandi.txt"
  # Kunci mentahnya langsung dialirkan ke file bersandi, tidak pernah ditulis ke disk.
  openssl req -x509 -newkey rsa:3072 -sha256 -days 36500 -nodes -subj "/CN=Potretku" -keyout /dev/stdout 2>/dev/null \
    | PASS=$pass openssl pkcs12 -export -name potretku -certpbe PBE-SHA1-3DES -keypbe PBE-SHA1-3DES -macalg sha1 -passout env:PASS -out "$file"
  echo "Kunci dibuat di $dir."
fi

isi=$(openssl base64 -A -in "$file")
if command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
  printf '%s' "$isi" | gh secret set POTRETKU_KEYSTORE_BASE64 --repo "$repo"
  printf '%s' "$pass" | gh secret set POTRETKU_KEY_PASSWORD --repo "$repo"
  echo "Sudah tersimpan di GitHub Secrets."
elif command -v pbcopy >/dev/null; then
  halaman="https://github.com/$repo/settings/secrets/actions/new"
  printf '%s' "$isi" | pbcopy
  open "$halaman" || true
  echo
  echo "1. Di halaman GitHub yang terbuka, isi Name dengan POTRETKU_KEYSTORE_BASE64,"
  echo "   tempel (Cmd+V) di Secret, lalu klik Add secret."
  read -r -p "   Kalau sudah, tekan Enter di sini. "
  printf '%s' "$pass" | pbcopy
  open "$halaman" || true
  echo "2. Sekali lagi dengan Name POTRETKU_KEY_PASSWORD, tempel, lalu Add secret."
  read -r -p "   Kalau sudah, tekan Enter di sini. "
  printf '' | pbcopy
else
  echo "Pasang GitHub CLI (gh) dan masuk dengan 'gh auth login', lalu jalankan lagi." >&2
  exit 1
fi

echo
echo "Simpan salinan folder \"$dir\" di tempat aman. Kalau hilang, aplikasinya harus"
echo "dicopot dulu sebelum bisa memasang versi baru."
