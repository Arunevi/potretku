set -euo pipefail
d=$(mktemp -d); mkdir -p $d/{data,tujuan,lama}; printf 'foto lama' > $d/lama/lama.jpg
jalan() { id=$(docker run -d -p 127.0.0.1:8471:8470 --user "$(id -u):$(id -g)" --read-only --cap-drop ALL --security-opt no-new-privileges:true \
  -e POTRETKU_ALAMAT=https://nas.contoh.ts.net -e POTRETKU_SISA_GB=1 -v $d/data:/data -v $d/tujuan:/tujuan -v "$d/lama:/lama/Foto lama:ro" $1)
  for _ in $(seq 40); do docker exec $id potretku-nas sehat 2>/dev/null && break; sleep 0.5; done; sleep 3; docker logs $id 2>&1 | head -1; }
cat > $d/a.py <<'PY'
import hashlib, json, sys, urllib.request, urllib.error
def tanya(cara, alamat, isi=None, kunci=None, mentah=False):
    data = isi if isinstance(isi, bytes) else None if isi is None else json.dumps(isi).encode()
    r = urllib.request.Request("http://127.0.0.1:8471/v1/" + alamat, data, {"content-type": "application/json"}, method=cara)
    if kunci: r.add_header("authorization", "Bearer " + kunci)
    with urllib.request.urlopen(r, timeout=30) as j:
        b = j.read(); return b if mentah else json.loads(b)
d = sys.argv[1]; langkah = sys.argv[2]
foto = [b"foto %d " % i * 1000 for i in range(5)]; sha = [hashlib.sha256(f).hexdigest() for f in foto]
if langkah == "lama":
    k = tanya("POST", "pair", {"code": sys.argv[3], "device": "uji", "kind": "phone"})["key"]; open(d + "/k", "w").write(k)
    for i, f in enumerate(foto):
        tanya("POST", "uploads", {"sha256": sha[i], "size": len(f), "name": f"IMG_{i}.jpg", "mime": "image/jpeg", "taken": 1798185600 + i, "modified": 1700000000}, k)
        tanya("PATCH", f"uploads/{sha[i]}?offset=0", f, k)
        assert tanya("POST", f"uploads/{sha[i]}/finish", {}, k)["state"] == "stored"
    try: tanya("POST", "trash", {"photos": [sha[0]]}, k); raise SystemExit("versi lama punya sampah?")
    except urllib.error.HTTPError as e: print("0.1.0 menolak hapus:", e.code, e.read())
    for i in range(5): assert tanya("GET", f"photos/{sha[i]}/file", None, k, True) == foto[i]
    json.dump(tanya("GET", "photos?after=0", None, k), open(d + "/daftar", "w"))
else:
    k = open(d + "/k").read()
    assert tanya("GET", "photos?after=0", None, k) == json.load(open(d + "/daftar")), "daftar berubah"
    print("perangkat tetap terpasang, daftar foto sama")
    r = tanya("POST", "trash", {"photos": [sha[0]]}, k); assert r["done"] == [sha[0]], r
    assert len(tanya("GET", "trash", None, k)["photos"]) == 1
    r = tanya("POST", "trash/restore", {"photos": [sha[0]]}, k); assert r["done"] == [sha[0]], r
    for i in range(5): assert tanya("GET", f"photos/{sha[i]}/file", None, k, True) == foto[i]
    print("buang dan kembalikan benar, semua isi sama")
PY
jalan ghcr.io/arunevi/potretku-nas:0.1.0
python3 $d/a.py $d lama "$(docker logs $id 2>&1 | sed -n 's/^Kode   : //p' | tail -1)"
docker stop -t 10 $id >/dev/null; docker rm $id >/dev/null
(cd $d; find tujuan lama -type f -not -path '*/.potretku/*' -exec sha256sum {} + | sort) > /tmp/sebelum
jalan baru
python3 $d/a.py $d baru
docker logs $id 2>&1 | tail -5; docker rm -f $id >/dev/null
(cd $d; find tujuan lama -type f -not -path '*/.potretku/*' -exec sha256sum {} + | sort) > /tmp/sesudah
diff /tmp/sebelum /tmp/sesudah && wc -l < /tmp/sesudah && echo "NAIK VERSI AMAN"
