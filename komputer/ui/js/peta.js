// Peta yang digambar sendiri dari peta.bin, jadi lokasi foto tidak pernah dikirim ke layanan peta.
import { D, T, linimasa, latar, diLembar, angka, saat } from './data.js'
import { panggil } from './api.js'
import { pegas, jepit, campur, halus, Laju, tanpaGerak } from './gerak.js'
import { $, buat } from './ui.js'
import { UBIN, buka, lukis as lukisUbin } from './ubin.js'

export const mx = lng => lng / 360 + 0.5
export const my = lat => {
  const s = Math.sin((jepit(lat, -85.05, 85.05) * Math.PI) / 180)
  return 0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)
}
const MIN = 1.1
const MAKS = 15

// ---- ubin, dipakai bersama oleh peta besar dan peta kecil
const Ubin = {
  isi: new Map(),
  minta: [],
  jalan: new Set(),
  dengar: new Set(),
  label: [],
  pilih: new Map(),
  siap: null,
  muat() {
    return (this.siap ||= fetch('h/peta.bin')
      .then(r => (r.ok ? r.arrayBuffer() : Promise.reject(Error('peta'))))
      .then(b => {
        const sendiri = () => {
          this.label = buka(b)
          this.kerja = null
        }
        if (!self.OffscreenCanvas || !new OffscreenCanvas(1, 1).getContext('2d')) return sendiri()
        return new Promise(ok => {
          const k = (this.kerja = new Worker(new URL('./ubin-kerja.js', import.meta.url), { type: 'module' }))
          k.onmessage = ({ data: m }) => {
            if (m.label) {
              this.label = m.label
              return ok()
            }
            this.jalan.delete(m.k)
            this.tiba(m.k, m.g)
          }
          k.onerror = () => {
            this.jalan.clear()
            sendiri()
            ok()
          }
          k.postMessage({ peta: b })
        })
      }))
  },
  tiba(k, g) {
    this.isi.set(k, g)
    while (this.isi.size > 90) {
      const [l, x] = this.isi.entries().next().value
      this.isi.delete(l)
      x.close?.()
    }
    this.dengar.forEach(f => f())
    this.pompa()
  },
  pompa() {
    for (const m of this.minta) {
      if (this.jalan.size >= (this.kerja ? 3 : 1)) return
      if (this.jalan.has(m.k) || this.isi.has(m.k)) continue
      this.jalan.add(m.k)
      if (this.kerja) this.kerja.postMessage(m)
      else
        setTimeout(() => {
          const c = Object.assign(document.createElement('canvas'), { width: UBIN, height: UBIN })
          lukisUbin(c.getContext('2d'), m.z, m.x, m.y, m.warna)
          this.jalan.delete(m.k)
          this.tiba(m.k, c)
        })
    }
  },
  ambil(k) {
    const g = this.isi.get(k)
    if (g) {
      this.isi.delete(k)
      this.isi.set(k, g)
    }
    return g
  },
}
/** Nama yang tidak saling menumpuk, dihitung per setengah tingkat zoom supaya tidak berkedip saat digeser. */
function namaDi(zoom) {
  const zi = Math.round(zoom * 2)
  let h = Ubin.pilih.get(zi)
  if (h) return h
  h = []
  const z = zi / 2
  const u = 256 * 2 ** z
  const pakai = new Map()
  for (const l of Ubin.label) {
    if (z < l.z || (l.negara && z > l.z + 3.4)) continue
    const x = l.x * u
    const y = l.y * u
    const w = l.n.length * 7.6 + 14
    const k = l.negara ? [x - w / 2, y - 11, x + w / 2, y + 11] : [x - 7, y - 11, x + w + 8, y + 11]
    const gx = Math.floor(x / 160)
    const gy = Math.floor(y / 160)
    let tabrak = false
    for (let a = gx - 1; a <= gx + 1 && !tabrak; a++)
      for (let b = gy - 1; b <= gy + 1 && !tabrak; b++) tabrak = !!pakai.get(a * 1e6 + b)?.some(p => k[0] < p[2] && k[2] > p[0] && k[1] < p[3] && k[3] > p[1])
    if (tabrak) continue
    const g = gx * 1e6 + gy
    ;(pakai.get(g) || pakai.set(g, []).get(g)).push(k)
    h.push(l)
  }
  Ubin.pilih.set(zi, h)
  return h
}
const warna = el => {
  const c = getComputedStyle(el)
  const v = n => c.getPropertyValue(n).trim()
  return {
    tema: document.documentElement.dataset.tema,
    laut: v('--laut'),
    darat: v('--darat'),
    garis: v('--batas'),
    pantai: v('--pantai'),
    kota: v('--kota'),
    jalan: v('--jalan'),
    tinta: v('--tinta'),
    tinta2: v('--tinta2'),
    aksen: v('--aksen'),
  }
}
/** `v` berisi titik tengah (0 sampai 1) dan tingkat zoom. */
function lukis(x, W, H, dp, v, C, label = true) {
  const u = 256 * 2 ** v.z
  const z = jepit(Math.round(Math.log2((u * dp) / UBIN)), 1, 12)
  const n = 2 ** z
  const s = (u * dp) / n
  const kiri = (W * dp) / 2 - v.x * u * dp
  const atas = (H * dp) / 2 - v.y * u * dp
  x.setTransform(1, 0, 0, 1, 0, 0)
  x.fillStyle = C.laut
  x.fillRect(0, 0, W * dp, H * dp)
  const batas = (a, b) => jepit(Math.floor((a - b) / s), 0, n - 1)
  const [x0, x1, y0, y1] = [batas(0, kiri), batas(W * dp, kiri), batas(0, atas), batas(H * dp, atas)]
  const perlu = []
  const kunci = (z, a, b) => `${C.tema}/${z}/${a}/${b}`
  for (let b = y0; b <= y1; b++)
    for (let a = x0; a <= x1; a++) {
      const l = Math.round(kiri + a * s)
      const t = Math.round(atas + b * s)
      const w = Math.round(kiri + (a + 1) * s) - l
      const h = Math.round(atas + (b + 1) * s) - t
      const k = kunci(z, a, b)
      const g = Ubin.ambil(k)
      if (g) {
        x.drawImage(g, l, t, w, h)
        continue
      }
      perlu.push({ k, z, x: a, y: b, warna: C, j: Math.hypot(a - (x0 + x1) / 2, b - (y0 + y1) / 2) })
      // Selama belum siap, ubin yang lebih kasar dipakai dulu.
      for (let i = 1; i < 6 && z - i > 0; i++) {
        const q = Ubin.ambil(kunci(z - i, a >> i, b >> i))
        if (!q) continue
        const p = UBIN >> i
        const m = (1 << i) - 1
        x.drawImage(q, (a & m) * p, (b & m) * p, p, p, l, t, w, h)
        break
      }
    }
  if (perlu.length) {
    Ubin.minta = perlu.sort((a, b) => a.j - b.j)
    Ubin.pompa()
  }
  x.setTransform(dp, 0, 0, dp, 0, 0)
  if (!label) return
  const ox = W / 2 - v.x * u
  const oy = H / 2 - v.y * u
  x.textBaseline = 'middle'
  x.lineJoin = 'round'
  x.strokeStyle = C.darat
  x.lineWidth = 3.4
  for (const l of namaDi(v.z)) {
    const a = l.x * u + ox
    const b = l.y * u + oy
    if (a < -200 || a > W + 60 || b < 0 || b > H) continue
    x.globalAlpha = jepit((v.z - l.z) / 0.5 + 0.55, 0.25, 1) * (l.negara ? 0.85 : 1)
    x.font = `${l.negara ? 700 : 600} 12.5px "Plus Jakarta Sans",sans-serif`
    x.textAlign = l.negara ? 'center' : 'left'
    const g = l.negara ? 0 : 7
    x.strokeText(l.n, a + g, b)
    x.fillStyle = l.negara ? C.tinta2 : C.tinta
    x.fillText(l.n, a + g, b)
    if (!l.negara) {
      x.fillStyle = C.tinta2
      x.beginPath()
      x.arc(a, b, 2.2, 0, 7)
      x.fill()
    }
  }
  x.globalAlpha = 1
}
export async function petaKecil(c, lat, lng) {
  await Ubin.muat().catch(() => {})
  const gambar = () => {
    if (!c.isConnected) return Ubin.dengar.delete(gambar)
    const W = c.clientWidth
    const H = c.clientHeight
    const dp = Math.min(devicePixelRatio || 1, 2)
    if (!W || !Ubin.label.length) return
    c.width = W * dp
    c.height = H * dp
    lukis(c.getContext('2d'), W, H, dp, { x: mx(lng), y: my(lat), z: 9.4 }, warna(c))
  }
  Ubin.dengar.add(gambar)
  gambar()
}
const kotakDari = L => {
  let [a, b, c, d] = [1, 0, 1, 0]
  for (const f of L) {
    a = Math.min(a, f._x)
    b = Math.max(b, f._x)
    c = Math.min(c, f._y)
    d = Math.max(d, f._y)
  }
  return [a, b, c, d]
}

export class Peta {
  // o: {pilih(L, judul), kosong(), buka(L,i,rectFn)}
  constructor(wadah, o) {
    this.o = o
    this.e = buat('<div class="peta"><canvas aria-label="Peta foto"></canvas><div class="peta-m"></div></div>')
    wadah.append(this.e)
    this.c = this.e.firstChild
    this.m = this.e.lastChild
    this.x = this.c.getContext('2d')
    this.v = { x: mx(114), y: my(-3.4), z: 3.4 }
    this.mk = new Map()
    this.rentang = null
    this.jejak = false
    this.pad = { t: 0, r: 0, b: 0 }
    this.ro = new ResizeObserver(() => this._ukur())
    this.ro.observe(this.e)
    this.lepas = [
      saat('foto', () => {
        this.data()
        this._gugus(1)
      }),
      saat('lembar', n => {
        for (const m of this.mk.values()) if (diLembar(m.wakil, n)) m.e.firstChild.style.cssText = latar(m.wakil, 54, 54)
      }),
      saat('tema', () => {
        this.C = null
        this.minta()
      }),
    ]
    this.data()
    Ubin.dengar.add((this._ub = () => this.minta()))
    Ubin.muat().then(
      () => {
        this.siap = 1
        this._ukur()
        this.e.classList.add('siap')
      },
      () => this.e.classList.add('gagal'),
    )
    this._acara()
  }
  hancur() {
    this.lepas.forEach(f => f())
    Ubin.dengar.delete(this._ub)
    this.ro.disconnect()
    cancelAnimationFrame(this.rf)
    this.stopJalan()
  }
  data() {
    this.semua = linimasa().filter(f => f.lat != null)
    this.semua.forEach(f => {
      if (f._la !== f.lat || f._lo !== f.lng) {
        f._la = f.lat
        f._lo = f.lng
        f._x = mx(f.lng)
        f._y = my(f.lat)
      }
    })
    this.L = this.rentang ? this.semua.filter(f => f.ts >= this.rentang[0] && f.ts <= this.rentang[1]) : this.semua
    this._tk = null
  }
  aturRentang(a, b) {
    this.rentang = a == null ? null : [a, b]
    this.data()
    this._gugus(1)
  }
  _ukur() {
    const W = this.e.clientWidth,
      H = this.e.clientHeight
    if (!W || !H) return
    const dp = (this.dp = Math.min(devicePixelRatio || 1, 2)),
      awal = !this.W
    this.W = W
    this.H = H
    this.c.width = W * dp
    this.c.height = H * dp
    if (awal && !this.tujuan) {
      this.v.z = Math.log2((Math.max(W - this.pad.r, 360) / 256 / (mx(142) - mx(94))) * 0.94)
      if (this.L.length) this.muatBatas(this.L, 1)
    }
    if (this.tujuan) {
      const t = this.tujuan
      this.tujuan = null
      this.v = t
    }
    this._gugus(1)
    this._lukis()
  }
  minta() {
    if (!this.rf)
      this.rf = requestAnimationFrame(() => {
        this.rf = 0
        this._lukis()
      })
  }
  get _u() {
    return 256 * 2 ** this.v.z
  }
  get _cx() {
    return (this.W - this.pad.r) / 2
  }
  get _cy() {
    return (this.H + this.pad.t - this.pad.b) / 2
  }
  layar(x, y) {
    const u = this._u
    return [(x - this.v.x) * u + this._cx, (y - this.v.y) * u + this._cy]
  }
  _jepit() {
    this.v.z = jepit(this.v.z, MIN, MAKS)
    this.v.x = jepit(this.v.x, 0, 1)
    this.v.y = jepit(this.v.y, 0.08, 0.9)
  }
  _lukis() {
    if (!this.siap || !this.W) return
    this._jepit()
    const v = this.v,
      u = this._u,
      C = (this.C ||= warna(this.e))
    lukis(this.x, this.W, this.H, this.dp, { x: v.x + (this.W / 2 - this._cx) / u, y: v.y + (this.H / 2 - this._cy) / u, z: v.z }, C)
    if (this.jejak || this.jalan) this._garis(C)
    const zi = Math.round(v.z * 2) / 2
    if (zi !== this.zi) this._gugus()
    else this._lengkapi()
    for (const m of this.mk.values()) this._taruh(m)
  }
  _taruh(m) {
    const [a, b] = this.layar(m.x, m.y),
      n = m.pg.n,
      X = a + n.x,
      Y = b + n.y
    if (X < -90 || Y < -90 || X > this.W + 90 || Y > this.H + 90) {
      if (!m.luar) {
        m.luar = 1
        m.e.style.display = 'none'
      }
      return
    }
    if (m.luar) {
      m.luar = 0
      m.e.style.display = ''
    }
    m.e.style.transform = `translate(${X}px,${Y}px) scale(${n.s})`
    m.e.style.opacity = jepit(n.s * 1.6, 0, 1)
  }

  // ---- kumpulan foto yang pecah dan menyatu mengikuti zoom
  _gugus(paksa) {
    if (!this.W) return
    const zi = (this.zi = Math.round(this.v.z * 2) / 2)
    const R = 62 / (256 * 2 ** zi)
    // Dikumpulkan per petak dulu, lalu petak bertetangga disatukan, jadi tetap cepat untuk ratusan ribu foto.
    const N = Math.ceil(1 / R) + 1
    const petak = new Map()
    for (const f of this.L) {
      const k = Math.floor(f._x / R) * N + Math.floor(f._y / R)
      const p = petak.get(k)
      if (p) {
        p.L.push(f)
        p.x += f._x
        p.y += f._y
      } else petak.set(k, { k, x: f._x, y: f._y, L: [f] })
    }
    const G = (this.G = [])
    for (const p of [...petak.values()].sort((a, b) => b.L.length - a.L.length)) {
      if (p.sudah) continue
      p.sudah = 1
      let { x, y, L } = p
      const [cx, cy] = [x / L.length, y / L.length]
      let campuran = false
      for (const d of [-N - 1, -N, -N + 1, -1, 1, N - 1, N, N + 1]) {
        const q = petak.get(p.k + d)
        if (!q || q.sudah || Math.hypot(q.x / q.L.length - cx, q.y / q.L.length - cy) > R) continue
        q.sudah = 1
        if (!campuran) L = [...L]
        campuran = true
        for (const f of q.L) L.push(f)
        x += q.x
        y += q.y
      }
      const wakil = L.find(f => f.fav) || L.reduce((a, b) => (b.ts > a.ts ? b : a))
      G.push({ x: x / L.length, y: y / L.length, L, wakil })
    }
    const lama = this.mk,
      asal = new Map()
    for (const m of lama.values()) for (const f of m.L) asal.set(f, m)
    const baru = new Map(),
      pakai = new Set()
    for (const g of G) {
      if (!this._dekat(g)) continue
      const wakil = g.wakil,
        id = wakil.id
      let m = lama.get(id)
      if (m && !pakai.has(m)) {
        const [a, b] = this.layar(m.x, m.y),
          [c, d] = this.layar(g.x, g.y)
        Object.assign(m, g)
        m.pg.set({ x: m.pg.n.x + a - c, y: m.pg.n.y + b - d, s: m.pg.n.s })
        m.pg.ke({ x: 0, y: 0, s: 1 })
      } else {
        const s = asal.get(wakil)
        m = this._buatTanda(g)
        if (s) {
          const [a, b] = this.layar(s.x, s.y),
            [c, d] = this.layar(g.x, g.y)
          m.pg.set({ x: a + s.pg.n.x - c, y: b + s.pg.n.y - d, s: 0.7 })
        } else m.pg.set({ x: 0, y: 0, s: 0 })
        m.pg.ke({ x: 0, y: 0, s: 1 })
      }
      pakai.add(m)
      this._isiTanda(m)
      baru.set(id, m)
    }
    for (const [id, m] of lama)
      if (!pakai.has(m)) {
        const t = G.find(g => g.L.includes(m.wakil)),
          e = m.e
        e.style.pointerEvents = 'none'
        if (t) {
          const [a, b] = this.layar(m.x, m.y),
            [c, d] = this.layar(t.x, t.y)
          m.x = t.x
          m.y = t.y
          m.pg.set({ x: m.pg.n.x + a - c, y: m.pg.n.y + b - d, s: m.pg.n.s })
        }
        m.pg.ke(
          { x: 0, y: 0, s: 0 },
          {
            k: 420,
            r: 1,
            selesai: () => {
              e.remove()
              this.sisa?.delete(m)
            },
          },
        )
        if (tanpaGerak()) e.remove()
        else (this.sisa ||= new Set()).add(m)
      }
    this.mk = baru
    if (paksa) this.minta()
  }
  _buatTanda(g) {
    const e = buat(`<button class="mk"><i style='${latar(g.wakil, 54, 54)}'></i><b></b></button>`)
    const m = { ...g, e }
    m.pg = pegas({ x: 0, y: 0, s: 0 }, () => this._taruh(m), { k: 300, r: 0.78 })
    this.m.append(e)
    e.onclick = ev => {
      ev.stopPropagation()
      this._klik(m)
    }
    return m
  }
  _isiTanda(m) {
    m.e.lastChild.textContent = m.L.length > 1 ? angka(m.L.length) : ''
    m.e.setAttribute('aria-label', `${this._nama(m.L)}, ${m.L.length} foto`)
    m.e.classList.toggle('dipilih', !!this.terpilih && m.L.includes(this.terpilih))
  }
  _dekat(g) {
    const [a, b] = this.layar(g.x, g.y)
    return a > -160 && b > -160 && a < this.W + 160 && b < this.H + 160
  }
  /** Tanda hanya dibuat untuk yang tampak, dan menyusul saat peta digeser. */
  _lengkapi() {
    for (const g of this.G || []) {
      const ada = this.mk.get(g.wakil.id)
      const dekat = this._dekat(g)
      if (dekat && !ada) {
        const m = this._buatTanda(g)
        this._isiTanda(m)
        this.mk.set(g.wakil.id, m)
        m.pg.set({ x: 0, y: 0, s: 1 })
      } else if (!dekat && ada) {
        ada.pg.berhenti()
        ada.e.remove()
        this.mk.delete(g.wakil.id)
      }
    }
  }
  _nama(L) {
    const s = [...new Set(L.map(f => f.tp))].map(k => D.tempat.get(k)).filter(Boolean)
    if (s.length === 1) return s[0].n
    const d = [...new Set(s.map(t => t.d))],
      g = [...new Set(s.map(t => t.g))]
    return d.length === 1 ? d[0] : g.length === 1 ? g[0] : g.length ? g.slice(0, 2).join(' dan ') + (g.length > 2 ? ', dan lainnya' : '') : 'Titik foto'
  }
  _klik(m) {
    if (performance.now() - (this._gsr || 0) < 250) return
    const [a, b, c, d] = kotakDari(m.L),
      dx = b - a,
      dy = d - c,
      tp = new Set(m.L.map(f => f.tp))
    this.terpilih = m.wakil
    m.L.sort((a, b) => b.ts - a.ts || b.id - a.id)
    this.o.pilih?.(m.L, this._nama(m.L))
    for (const q of this.mk.values()) q.e.classList.toggle('dipilih', q === m)
    if (tp.size > 1) this.muatBatas(m.L)
    else if (this.v.z < 10.4) this.terbang(m.x, m.y, 11.2)
    else if (Math.max(dx, dy) * this._u > 90) this.terbang(m.x, m.y, Math.min(MAKS, this.v.z + 1.4))
    else this.terbang(m.x, m.y, this.v.z)
  }
  muatBatas(L, lama) {
    if (!L.length) return
    const [a, b, c, d] = kotakDari(L),
      W = this.W - this.pad.r - 130,
      H = this.H - this.pad.t - this.pad.b - 150
    this.terbang((a + b) / 2, (c + d) / 2, jepit(Math.log2(Math.min(W / Math.max(1e-6, b - a), Math.max(120, H) / Math.max(1e-6, d - c)) / 256), 1.4, 11.5), lama)
  }
  lepasPilih() {
    this.terpilih = null
    for (const q of this.mk.values()) q.e.classList.remove('dipilih')
  }
  terbang(x, y, z, lama) {
    if (!this.W) {
      this.tujuan = { x, y, z }
      return Promise.resolve()
    }
    this.pp?.berhenti()
    cancelAnimationFrame(this.fr)
    const a = { ...this.v }
    if (tanpaGerak()) {
      Object.assign(this.v, { x, y, z })
      this.minta()
      return Promise.resolve()
    }
    const jr = Math.hypot(x - a.x, y - a.y) * 256 * 2 ** Math.min(a.z, z),
      lompat = jepit(Math.log2(1 + jr / 700) * 0.95, 0, Math.min(a.z, z) - 1.3),
      d = lama || jepit(420 + jr * 0.28 + Math.abs(z - a.z) * 130, 420, 1700)
    return new Promise(ok => {
      let t0
      const f = t => {
        t0 ??= t
        const p = jepit((t - t0) / d, 0, 1),
          e = p < 0.5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2
        this.v.z = campur(a.z, z, e) - Math.sin(Math.PI * p) * lompat
        const s0 = 2 ** a.z,
          s1 = 2 ** z,
          w = Math.abs(z - a.z) > 0.3 && lompat < 0.4 ? (1 - 2 ** -(this.v.z - a.z)) / (1 - s0 / s1) : e
        this.v.x = campur(a.x, x, jepit(w, 0, 1))
        this.v.y = campur(a.y, y, jepit(w, 0, 1))
        this._lukis()
        if (p < 1) this.fr = requestAnimationFrame(f)
        else ok()
      }
      this.fr = requestAnimationFrame(f)
    })
  }
  zum(d) {
    this.terbang(this.v.x, this.v.y, jepit(this.v.z + d, MIN, MAKS), 320)
  }

  // ---- jejak perjalanan
  async muatJejak() {
    const L = await panggil('perjalanan').catch(() => [])
    this.perjalanan = L.map(t => ({ ...t, x: mx(t.lng), y: my(t.lat) }))
    this._tk = null
    this.minta()
    return this.perjalanan
  }
  titik() {
    if (this._tk) return this._tk
    const r = this.rentang?.map(t => Math.floor(t / 864e5))
    return (this._tk = (this.perjalanan || []).filter(t => !r || (t.sampai >= r[0] && t.dari <= r[1])).sort((a, b) => a.dari - b.dari))
  }
  _garis(C) {
    const Tk = this.jalan?.T || this.titik(),
      x = this.x,
      n = this.jalan ? this.jalan.i : Tk.length - 1
    x.lineCap = 'round'
    x.strokeStyle = C.aksen
    for (let i = 1; i <= Math.min(n, Tk.length - 1); i++) {
      const [a, b] = this.layar(Tk[i - 1].x, Tk[i - 1].y),
        [c, d] = this.layar(Tk[i].x, Tk[i].y),
        jr = Math.hypot(c - a, d - b)
      if (jr < 14) continue
      const p = this.jalan && i === n ? this.jalan.p : 1,
        qx = (a + c) / 2 - (d - b) * 0.18,
        qy = (b + d) / 2 - Math.abs(c - a) * 0.16,
        L = jr * 1.12
      x.globalAlpha = this.jalan && i < n ? 0.32 : 0.85
      x.lineWidth = 2.6
      x.setLineDash(p < 1 ? [L * p, L * 2] : this.jalan ? [] : [2, 8])
      x.beginPath()
      x.moveTo(a, b)
      x.quadraticCurveTo(qx, qy, c, d)
      x.stroke()
    }
    x.setLineDash([])
    x.globalAlpha = 1
  }
  aturJejak(v) {
    this.jejak = v
    this.minta()
  }
  async mainJalan(kabar) {
    this.stopJalan()
    const T0 = this.titik().map(t => ({ ...t, L: this.L.filter(f => f.hr >= t.dari && f.hr <= t.sampai) }))
    if (T0.length < 2) return false
    const J = (this.jalan = { T: T0, i: 0, p: 1 })
    this.e.classList.add('berjalan')
    for (let i = 0; i < T0.length && this.jalan === J; i++) {
      const t = T0[i],
        s = T0[i - 1]
      J.i = i
      J.p = 0
      const jauh = s ? Math.hypot(t.x - s.x, t.y - s.y) : 1
      kabar?.(t, i, T0.length)
      const t0 = performance.now(),
        g = () => {
          if (this.jalan !== J || J.i !== i) return
          J.p = halus(jepit((performance.now() - t0) / 1000, 0, 1))
          this.minta()
          if (J.p < 1) requestAnimationFrame(g)
        }
      g()
      await this.terbang(t.x, t.y, jauh < 0.004 ? 9 : 7.4, i ? undefined : 900)
      if (this.jalan !== J) return
      await new Promise(r => {
        J.lewati = r
        J.tm = setTimeout(r, 1500)
      })
    }
    if (this.jalan === J) {
      this.stopJalan()
      kabar?.(null)
      this.muatBatas(this.L)
    }
  }
  stopJalan() {
    if (!this.jalan) return
    clearTimeout(this.jalan.tm)
    this.jalan.lewati?.()
    this.jalan = null
    cancelAnimationFrame(this.fr)
    this.e.classList.remove('berjalan')
    this.minta()
  }

  _acara() {
    const e = this.e,
      J = new Map()
    let lj,
      v0,
      p0,
      tk = 0,
      gs = 0
    const pos = ev => {
      const r = e.getBoundingClientRect()
      return [ev.clientX - r.left, ev.clientY - r.top]
    }
    const zumDi = (z, X, Y) => {
      const u0 = this._u,
        wx = this.v.x + (X - this._cx) / u0,
        wy = this.v.y + (Y - this._cy) / u0
      this.v.z = jepit(z, MIN, MAKS)
      const u1 = this._u
      this.v.x = wx - (X - this._cx) / u1
      this.v.y = wy - (Y - this._cy) / u1
    }
    e.addEventListener('pointerdown', ev => {
      if (ev.button) return
      cancelAnimationFrame(this.fr)
      this.pp?.berhenti()
      if (this.jalan) {
        this.stopJalan()
        this.o.berhentiJalan?.()
      }
      J.set(ev.pointerId, pos(ev))
      lj = new Laju()
      gs = 0
      v0 = { ...this.v }
      p0 = [...J.values()].map(a => [...a])
    })
    addEventListener(
      'pointermove',
      (this._pm = ev => {
        if (!J.has(ev.pointerId)) return
        J.set(ev.pointerId, pos(ev))
        lj.catat(ev.clientX, ev.clientY)
        const a = [...J.values()]
        if (a.length === 1) {
          const dx = a[0][0] - p0[0][0],
            dy = a[0][1] - p0[0][1]
          if (!gs && Math.hypot(dx, dy) < 5) return
          if (!gs) {
            gs = 1
            try {
              e.setPointerCapture(ev.pointerId)
            } catch {}
            e.classList.add('geser')
          }
          this._gsr = performance.now()
          this.v.x = v0.x - dx / this._u
          this.v.y = v0.y - dy / this._u
        } else {
          gs = 1
          this._gsr = performance.now()
          const d = Math.hypot(a[0][0] - a[1][0], a[0][1] - a[1][1]),
            d0 = Math.hypot(p0[0][0] - p0[1][0], p0[0][1] - p0[1][1]) || 1,
            X0 = (p0[0][0] + p0[1][0]) / 2,
            Y0 = (p0[0][1] + p0[1][1]) / 2,
            X = (a[0][0] + a[1][0]) / 2,
            Y = (a[0][1] + a[1][1]) / 2
          this.v = { ...v0 }
          zumDi(v0.z + Math.log2(d / d0), X0, Y0)
          this.v.x -= (X - X0) / this._u
          this.v.y -= (Y - Y0) / this._u
        }
        this.minta()
      }),
    )
    const usai = ev => {
      if (!J.delete(ev.pointerId)) return
      if (J.size) {
        v0 = { ...this.v }
        p0 = [...J.values()].map(a => [...a])
        return
      }
      e.classList.remove('geser')
      if (gs) {
        const v = lj.v,
          u = this._u
        if (Math.hypot(v.x, v.y) > 60) {
          this.pp = pegas(
            { x: this.v.x, y: this.v.y },
            n => {
              this.v.x = n.x
              this.v.y = n.y
              this.minta()
            },
            { k: 26, r: 1 },
          )
          this.pp.ke({ x: this.v.x - (v.x * 0.3) / u, y: this.v.y - (v.y * 0.3) / u }, { v: { x: -v.x / u, y: -v.y / u } })
          this._luncur(v, u)
        }
      } else if (ev.target === this.c) {
        const n = performance.now(),
          [X, Y] = pos(ev)
        if (n - tk < 300) {
          tk = 0
          const w = this.v.x + (X - this._cx) / this._u,
            h = this.v.y + (Y - this._cy) / this._u
          this.terbang(campur(this.v.x, w, 0.55), campur(this.v.y, h, 0.55), this.v.z + 1.4, 380)
        } else {
          tk = n
          this.lepasPilih()
          this.o.kosong?.()
        }
      }
    }
    addEventListener('pointerup', usai)
    addEventListener('pointercancel', usai)
    e.addEventListener(
      'wheel',
      ev => {
        ev.preventDefault()
        cancelAnimationFrame(this.fr)
        this.pp?.berhenti()
        const [X, Y] = pos(ev)
        this._zt = jepit((performance.now() - (this._wt || 0) < 260 ? this._zt : this.v.z) - ev.deltaY * (ev.ctrlKey ? 0.012 : 0.0032), MIN, MAKS)
        this._wt = performance.now()
        const jl = () => {
          const d = this._zt - this.v.z
          if (Math.abs(d) < 0.004) {
            this._wj = 0
            return
          }
          zumDi(this.v.z + d * 0.26, X, Y)
          this._lukis()
          this._wj = requestAnimationFrame(jl)
        }
        cancelAnimationFrame(this._wj)
        jl()
      },
      { passive: false },
    )
    // cubitan touchpad di WebKit
    let z0 = 0
    e.addEventListener('gesturestart', ev => {
      ev.preventDefault()
      cancelAnimationFrame(this.fr)
      z0 = this.v.z
    })
    e.addEventListener('gesturechange', ev => {
      ev.preventDefault()
      zumDi(z0 + Math.log2(ev.scale), ...pos(ev))
      this.minta()
    })
    e.addEventListener('gestureend', ev => ev.preventDefault())
  }
  _luncur(v, u) {
    // peluruhan bebas, bukan pegas, supaya terasa licin
    this.pp.berhenti()
    let vx = v.x,
      vy = v.y,
      t0 = performance.now(),
      hidup = 1
    this.pp = {
      berhenti() {
        hidup = 0
      },
    }
    const f = t => {
      if (!hidup) return
      const d = Math.min(0.034, (t - t0) / 1000)
      t0 = t
      const k = Math.exp(-d * 4.2)
      this.v.x -= (vx * d) / u
      this.v.y -= (vy * d) / u
      vx *= k
      vy *= k
      this._lukis()
      if (Math.hypot(vx, vy) > 12) requestAnimationFrame(f)
    }
    requestAnimationFrame(f)
  }
}

// ---- batang waktu dengan dua pegangan
export function batangWaktu(L, ubah) {
  const e = buat(
    '<div class="waktu"><div class="waktu-b"></div><div class="waktu-r"><i class="a" role="slider" tabindex="0" aria-label="Awal rentang"></i><i class="b" role="slider" tabindex="0" aria-label="Akhir rentang"></i></div><output></output></div>',
  )
  if (!L.length) return e
  const a = L.at(-1).ts,
    b = L[0].ts,
    N = 44,
    h = Array(N).fill(0)
  L.forEach(f => h[Math.min(N - 1, (((f.ts - a) / (b - a || 1)) * N) | 0)]++)
  const m = Math.max(...h)
  $('.waktu-b', e).innerHTML = h.map(n => `<s style="height:${n ? 14 + 86 * Math.sqrt(n / m) : 5}%"></s>`).join('')
  const r = $('.waktu-r', e),
    P0 = [0, 1],
    S0 = [...$('.waktu-b', e).children],
    o = $('output', e),
    pg = [$('.a', e), $('.b', e)]
  const isi = () => {
    pg.forEach((p, i) => {
      p.style.left = P0[i] * 100 + '%'
    })
    S0.forEach((s, i) => s.classList.toggle('luar', (i + 1) / N <= P0[0] + 0.001 || i / N >= P0[1] - 0.001))
    const x = a + (b - a) * P0[0],
      y = a + (b - a) * P0[1]
    o.textContent = P0[0] <= 0 && P0[1] >= 1 ? 'Semua waktu' : `${T.blnPendek(x)} sampai ${T.blnPendek(y)}`
    pg[0].setAttribute('aria-valuetext', T.blnPendek(x))
    pg[1].setAttribute('aria-valuetext', T.blnPendek(y))
    clearTimeout(isi.t)
    isi.t = setTimeout(() => (P0[0] <= 0 && P0[1] >= 1 ? ubah(null) : ubah(x - 6e4, y + 6e4)), 40)
  }
  let k = null,
    g0
  r.addEventListener('pointerdown', ev => {
    const q = r.getBoundingClientRect(),
      t = (ev.clientX - q.left) / q.width
    k =
      Math.abs(t - P0[0]) < 0.06 || Math.abs(t - P0[1]) < 0.06
        ? Math.abs(t - P0[0]) < Math.abs(t - P0[1])
          ? 0
          : 1
        : t > P0[0] && t < P0[1] && P0[1] - P0[0] < 0.98
          ? 2
          : t < P0[0] || Math.abs(t - P0[0]) < Math.abs(t - P0[1])
            ? 0
            : 1
    g0 = [t, ...P0]
    try {
      r.setPointerCapture(ev.pointerId)
    } catch {}
    pm(ev)
  })
  const pm = ev => {
    if (k == null) return
    const q = r.getBoundingClientRect(),
      t = jepit((ev.clientX - q.left) / q.width, 0, 1)
    if (k === 2) {
      const d = jepit(t - g0[0], -g0[1], 1 - g0[2])
      P0[0] = g0[1] + d
      P0[1] = g0[2] + d
    } else P0[k] = k ? Math.max(t, P0[0] + 0.03) : Math.min(t, P0[1] - 0.03)
    isi()
  }
  r.addEventListener('pointermove', pm)
  const u = () => {
    k = null
  }
  r.addEventListener('pointerup', u)
  r.addEventListener('pointercancel', u)
  pg.forEach((p, i) =>
    p.addEventListener('keydown', ev => {
      const d = ev.key === 'ArrowRight' ? 0.03 : ev.key === 'ArrowLeft' ? -0.03 : 0
      if (!d) return
      ev.preventDefault()
      ev.stopPropagation()
      P0[i] = i ? jepit(P0[1] + d, P0[0] + 0.03, 1) : jepit(P0[0] + d, 0, P0[1] - 0.03)
      isi()
    }),
  )
  isi()
  return e
}
