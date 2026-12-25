#!/usr/bin/env bash
# Menjalankan image NAS seketat di Synology, lalu mengirim satu foto ke sana.
# Pakai: alat/uji_image_nas.sh <image>
set -euo pipefail
image=$1
d=$(mktemp -d)
mkdir -p "$d/data" "$d/tujuan" "$d/lama"
printf 'foto lama' > "$d/lama/lama.jpg"
id=$(docker run -d -p 127.0.0.1:8471:8470 --user "$(id -u):$(id -g)" --read-only --cap-drop ALL --security-opt no-new-privileges:true \
  -e POTRETKU_ALAMAT=https://nas.contoh.ts.net -e POTRETKU_SISA_GB=1 \
  -v "$d/data:/data" -v "$d/tujuan:/tujuan" -v "$d/lama:/lama/Foto lama:ro" "$image")
trap 'docker logs "$id" | tail -5; docker rm -f "$id" > /dev/null; rm -rf "$d"' EXIT
for _ in $(seq 20); do docker exec "$id" potretku-nas sehat 2> /dev/null && break; sleep 0.5; done
kode=$(docker logs "$id" 2>&1 | sed -n 's/^Kode   : //p' | tail -1)
python3 - "$kode" <<'PY'
import hashlib, json, sys, urllib.request

def tanya(cara, alamat, isi=None, kunci=None):
    data = isi if isinstance(isi, bytes) else None if isi is None else json.dumps(isi).encode()
    r = urllib.request.Request("http://127.0.0.1:8471/v1/" + alamat, data, {"content-type": "application/json"}, method=cara)
    if kunci:
        r.add_header("authorization", "Bearer " + kunci)
    with urllib.request.urlopen(r, timeout=30) as j:
        return json.load(j)

kunci = tanya("POST", "pair", {"code": sys.argv[1], "device": "uji", "kind": "phone"})["key"]
foto = b"foto baru" * 1000
sha = hashlib.sha256(foto).hexdigest()
lama = hashlib.sha256(b"foto lama").hexdigest()
ada = tanya("POST", "photos/check", {"files": [{"sha256": lama, "size": 9}, {"sha256": sha, "size": len(foto)}]}, kunci)
assert ada == {"present": [{"sha256": lama, "path": "Foto lama/lama.jpg"}]}, ada
mulai = {"sha256": sha, "size": len(foto), "name": "IMG_1.jpg", "mime": "image/jpeg", "taken": 1798185600, "modified": 1700000000}
assert tanya("POST", "uploads", mulai, kunci)["offset"] == 0
assert tanya("PATCH", f"uploads/{sha}?offset=0", foto, kunci)["offset"] == len(foto)
hasil = tanya("POST", f"uploads/{sha}/finish", {}, kunci)
assert hasil == {"state": "stored", "path": "2026/12/IMG_1.jpg"}, hasil
PY
[ "$(sha256sum < "$d/tujuan/2026/12/IMG_1.jpg")" = "$(python3 -c 'import sys; sys.stdout.write("foto baru" * 1000)' | sha256sum)" ]
echo "Image NAS bekerja."
