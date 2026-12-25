// Mesin gerak: pegas yang bisa dipotong di tengah jalan, pelacak kecepatan, dan kurva bantu.
export const kurang = matchMedia('(prefers-reduced-motion: reduce)')
export const mode = { gerak: 'penuh' } // penuh | ringan | mati
export const tanpaGerak = () => mode.gerak === 'mati' || (mode.gerak === 'penuh' && kurang.matches)

const aktif = new Set()
let jalan = 0
function detak(t) {
  jalan = 0
  for (const p of [...aktif]) p._langkah(t)
  if (aktif.size) jalan = requestAnimationFrame(detak)
}
function nyala(p) {
  aktif.add(p)
  if (!jalan) jalan = requestAnimationFrame(detak)
}

// Pegas banyak sumbu. nilai: {x:0,...}. ubah(n) dipanggil tiap frame.
export class Pegas {
  constructor(awal, ubah, { k = 320, r = 0.9 } = {}) {
    this.n = { ...awal }
    this.v = {}
    this.t = { ...awal }
    this.ubah = ubah
    this.k = k
    this.r = r
    for (const s in awal) this.v[s] = 0
  }
  set(n) {
    Object.assign(this.n, n)
    Object.assign(this.t, n)
    for (const s in n) this.v[s] = 0
    this.ubah(this.n)
    return this
  }
  ke(t, { v, k, r, selesai } = {}) {
    Object.assign(this.t, t)
    if (v) Object.assign(this.v, v)
    if (k) this.k = k
    if (r) this.r = r
    this.selesai?.(false)
    this.selesai = null
    if (tanpaGerak()) {
      aktif.delete(this)
      Object.assign(this.n, this.t)
      for (const s in this.v) this.v[s] = 0
      this.ubah(this.n)
      selesai?.(true)
      return this
    }
    this.selesai = selesai
    this.akhir = 0
    nyala(this)
    return this
  }
  berhenti() {
    aktif.delete(this)
    const f = this.selesai
    this.selesai = null
    f?.(false)
    return this
  }
  get bergerak() {
    return aktif.has(this)
  }
  _langkah(t) {
    let dt = this.akhir ? Math.min(0.034, (t - this.akhir) / 1000) : 1 / 90
    this.akhir = t
    if (dt <= 0) return
    const k = this.k * (mode.gerak === 'ringan' ? 2 : 1),
      c = 2 * Math.sqrt(k) * (mode.gerak === 'ringan' ? 1 : this.r)
    let diam = true
    const n = Math.max(1, Math.ceil(dt / 0.004)),
      h = dt / n
    for (const s in this.t) {
      let x = this.n[s],
        v = this.v[s] || 0
      const g = this.t[s]
      for (let i = 0; i < n; i++) {
        v += (-k * (x - g) - c * v) * h
        x += v * h
      }
      const halus = Math.max(1e-4, Math.abs(g) < 3 ? 6e-4 : 0.05)
      if (Math.abs(v) < halus * 12 && Math.abs(x - g) < halus) {
        x = g
        v = 0
      } else diam = false
      this.n[s] = x
      this.v[s] = v
    }
    if (diam) {
      aktif.delete(this)
      this.ubah(this.n)
      const f = this.selesai
      this.selesai = null
      f?.(true)
    } else this.ubah(this.n)
  }
}
export const pegas = (awal, ubah, o) => new Pegas(awal, ubah, o)

export class Laju {
  // kecepatan jari dari beberapa titik terakhir, px per detik
  constructor() {
    this.a = []
  }
  catat(x, y, t = performance.now()) {
    this.a.push([x, y, t])
    while (this.a.length > 2 && t - this.a[0][2] > 90) this.a.shift()
  }
  get v() {
    const a = this.a
    if (a.length < 2) return { x: 0, y: 0 }
    const p = a[0],
      q = a.at(-1),
      d = (q[2] - p[2]) / 1000
    return d < 0.004 || performance.now() - q[2] > 80 ? { x: 0, y: 0 } : { x: (q[0] - p[0]) / d, y: (q[1] - p[1]) / d }
  }
}
export const jepit = (v, a, b) => Math.min(b, Math.max(a, v))
export const campur = (a, b, t) => a + (b - a) * t
export const karet = (d, batas = 220) => {
  const s = Math.sign(d),
    a = Math.abs(d)
  return s * (1 - 1 / ((a * 0.55) / batas + 1)) * batas
}
export const halus = t => t * t * (3 - 2 * t)
// Animasi CSS singkat lewat WAAPI, sudah menghormati setelan gerak
export function gerakkan(el, kf, o = {}) {
  // WebKit tidak pernah menyelesaikan animasi elemen yang belum terpasang.
  if (!el?.animate || !el.isConnected) return Promise.resolve()
  const d = tanpaGerak() ? 1 : (o.lama ?? 320) * (mode.gerak === 'ringan' ? 0.55 : 1)
  const a = el.animate(kf, { duration: d, easing: o.kurva || 'cubic-bezier(.2,.8,.2,1)', fill: o.isi || 'both', delay: tanpaGerak() ? 0 : o.tunda || 0 })
  return a.finished.then(
    () => {
      if (!o.tahan) a.cancel()
    },
    () => {},
  )
}
export const tunggu = ms => new Promise(r => setTimeout(r, ms))
