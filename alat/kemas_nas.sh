#!/usr/bin/env bash
# Membangun Potretku di NAS dan mengemasnya jadi satu file untuk halaman rilis, lalu mencobanya dari file itu.
# Pakai: alat/kemas_nas.sh <folder hasil>
set -euo pipefail
hasil=$1
versi=$(awk -F'"' '/^version/ { print $2; exit }' nas/Cargo.toml)
image=potretku:$versi
file=$hasil/Potretku-$versi-nas-$(uname -m).tar.gz
grep -qx "    image: $image" nas/docker-compose.yml || { echo "Versi di nas/docker-compose.yml bukan $versi." >&2; exit 1; }
mkdir -p "$hasil"
docker build -q -f nas/Dockerfile --provenance=false \
  --label "org.opencontainers.image.source=https://github.com/Arunevi/potretku" \
  --label "org.opencontainers.image.version=$versi" -t "$image" .
docker save "$image" | gzip -9n > "$file"
# Yang dicoba adalah isi filenya, sama seperti yang nanti dimuat di NAS.
docker rmi "$image" > /dev/null
docker load -i "$file"
alat/uji_image_nas.sh "$image"
echo "$image" > "$hasil/nama"
ls -l "$file"
