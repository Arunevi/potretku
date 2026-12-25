// Menggambar ubin peta dari peta.bin. Bentuk filenya dijelaskan di alat/buat_peta.py.
const Q = 4194304
const TINGKAT_SEL = 5
const SEL = 32
export const UBIN = 512
const [DARAT, DANAU, KOTA, PANTAI, NEGARA, PROVINSI, JALAN, GANG, SUNGAI] = [0, 1, 2, 3, 4, 5, 6, 7, 8]

let B, D, jauh, badan
const sel = new Map()
const simpan = new Map()

/** Mengembalikan nama kota dan negara, dari yang paling dulu tampil. */
export function buka(b) {
  B = new Uint8Array(b)
  D = new DataView(b)
  if (D.getUint32(0, true) !== 0x31505450) throw Error('peta.bin rusak')
  const [pj, ns, nb, nl] = [4, 8, 12, 16].map(o => D.getUint32(o, true))
  jauh = lapisan(24, 24 + pj)
  let p = 24 + pj
  for (let i = 0; i < ns; i++, p += 12) sel.set(D.getUint16(p + 2, true) * SEL + D.getUint16(p, true), [D.getUint32(p + 4, true), D.getUint32(p + 8, true)])
  badan = p
  p += nb
  const teks = new TextDecoder()
  const L = []
  for (let i = 0; i < nl; i++) {
    const n = B[p + 13]
    L.push({
      negara: B[p] === 0,
      z: D.getFloat32(p + 1, true),
      x: D.getInt32(p + 5, true) / Q,
      y: D.getInt32(p + 9, true) / Q,
      n: teks.decode(B.subarray(p + 14, p + 14 + n)),
    })
    p += 14 + n
  }
  // Pulau jauh ikut membawa nama negaranya. Cukup satu nama per negara.
  const utama = new Map()
  for (const l of L) if (l.negara && !(utama.get(l.n)?.z <= l.z)) utama.set(l.n, l)
  return L.filter(l => !l.negara || utama.get(l.n) === l)
}
function lapisan(p, akhir) {
  const angka = () => {
    let v = 0
    let s = 0
    for (;;) {
      const c = B[p++]
      v |= (c & 127) << s
      if (c < 128) return (v >>> 1) ^ -(v & 1)
      s += 7
    }
  }
  const h = []
  while (p < akhir) {
    const jenis = B[p]
    const n = D.getUint32(p + 1, true)
    p += 5
    const bentuk = []
    for (let i = 0; i < n; i++) {
      const t = new Int32Array(angka() * 2)
      let [x, y, a, b, c, d] = [0, 0, 1e9, 1e9, -1e9, -1e9]
      for (let j = 0; j < t.length; j += 2) {
        t[j] = x += angka()
        t[j + 1] = y += angka()
        if (x < a) a = x
        if (x > c) c = x
        if (y < b) b = y
        if (y > d) d = y
      }
      bentuk.push({ t, a, b, c, d })
    }
    h.push({ jenis, bentuk })
  }
  return h
}
function lapisanDi(z, x, y) {
  if (z < TINGKAT_SEL) return jauh
  const k = (y >> (z - TINGKAT_SEL)) * SEL + (x >> (z - TINGKAT_SEL))
  let l = simpan.get(k)
  if (!l) {
    const c = sel.get(k)
    l = c ? lapisan(badan + c[0], badan + c[0] + c[1]) : []
  }
  simpan.delete(k)
  simpan.set(k, l)
  if (simpan.size > 14) simpan.delete(simpan.keys().next().value)
  return l
}
export function lukis(x, z, tx, ty, W) {
  x.fillStyle = W.laut
  x.fillRect(0, 0, UBIN, UBIN)
  x.lineCap = x.lineJoin = 'round'
  const bentang = Q / 2 ** z
  const k = UBIN / bentang
  const ox = tx * bentang
  const oy = ty * bentang
  const tepi = 12 / k
  for (const { jenis, bentuk } of lapisanDi(z, tx, ty)) {
    const tebal =
      jenis === PANTAI
        ? 1.6
        : jenis === NEGARA
          ? z < 5
            ? 1.6
            : 2.6
          : jenis === PROVINSI
            ? z < 5
              ? 0
              : 1.5
            : jenis === JALAN
              ? z < 6
                ? 0
                : Math.min(6, 1.6 + (z - 6) * 0.9)
              : jenis === GANG
                ? z < 8
                  ? 0
                  : Math.min(4, 1.2 + (z - 8) * 0.8)
                : jenis === SUNGAI
                  ? z < 6
                    ? 0
                    : 1.8
                  : jenis === KOTA && z < 7
                    ? 0
                    : -1
    if (!tebal) continue
    const isi = jenis === DARAT || jenis === DANAU || jenis === KOTA
    let ada = false
    x.beginPath()
    for (const { t, a, b, c, d } of bentuk) {
      if (c < ox - tepi || a > ox + bentang + tepi || d < oy - tepi || b > oy + bentang + tepi) continue
      ada = true
      let px = (t[0] - ox) * k
      let py = (t[1] - oy) * k
      x.moveTo(px, py)
      for (let i = 2; i < t.length; i += 2) {
        const nx = (t[i] - ox) * k
        const ny = (t[i + 1] - oy) * k
        // Titik yang jaraknya kurang dari satu piksel dilewati.
        if (i === t.length - 2 || Math.abs(nx - px) + Math.abs(ny - py) > 0.7) {
          x.lineTo(nx, ny)
          px = nx
          py = ny
        }
      }
      if (isi) x.closePath()
    }
    if (!ada) continue
    const w =
      jenis === DARAT
        ? W.darat
        : jenis === DANAU
          ? W.laut
          : jenis === KOTA
            ? W.kota
            : jenis === PANTAI || jenis === SUNGAI
              ? W.pantai
              : jenis === JALAN || jenis === GANG
                ? W.jalan
                : W.garis
    if (tebal < 0) {
      x.fillStyle = w
      x.fill('evenodd')
    } else {
      x.strokeStyle = w
      x.lineWidth = tebal
      x.stroke()
    }
  }
}
