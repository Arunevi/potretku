// Grid foto: tata letak rapi per hari, hanya menggambar yang terlihat, dan morf halus antar kerapatan.
import { D, S, T, saat, esc, kecil, besar, diNas, latar, potongan, diLembar, lamaVideo, urlVideo, urlGerak, namaTempat, angka } from './data.js'
import { pegas, jepit, campur, halus, gerakkan, tanpaGerak } from './gerak.js'
import { ikon, ikonIsi } from './ikon.js'
import { Pilih } from './pilih.js'

export const NAMA_PADAT = ['Tahun', 'Bulan', 'Hari', 'Nyaman', 'Besar']
const TINGGI = { hp: [31, 55, 124, 208, 0], lebar: [38, 70, 172, 262, 410] }
const kunciGrup = (f, p) => (p === 0 ? f.th : p === 1 ? f.bl : f.hr)

export function tata(L, W, p, { kepala = true } = {}) {
  const n = L.length,
    hp = W < 640,
    rapat = p < 2,
    c = rapat ? (p ? 2 : 1) : S.celah === 'lega' ? (hp ? 8 : 12) : hp ? 3 : 4
  const X = new Float32Array(n),
    Y = new Float32Array(n),
    B = new Float32Array(n),
    Ti = new Float32Array(n),
    K = []
  const t = TINGGI[hp ? 'hp' : 'lebar'][p],
    kotak = rapat || (S.bentuk === 'kotak' && !(hp && p === 4))
  const tk = !kepala ? 0 : p === 0 ? 62 : p === 1 ? 54 : 56
  let y = kepala ? 0 : c
  // kelompok
  const G = []
  if (kepala)
    for (let i = 0, a = 0; i < n; i++) {
      if (i === n - 1 || kunciGrup(L[i + 1], p) !== kunciGrup(L[i], p)) {
        G.push([a, i + 1])
        a = i + 1
      }
    }
  else if (n) G.push([0, n])
  const catat = (a, b, x, y, w) => kepala && K.push({ a, b, x, y, w })
  if (kotak) {
    const kol = Math.max(p === 4 ? 2 : 3, Math.round((W + c) / ((t || W) + c))),
      s = (W - c * (kol - 1)) / kol
    for (const [a, b] of G) {
      catat(a, b, 0, y, W)
      y += tk
      for (let i = a; i < b; i++) {
        const k = i - a
        X[i] = (k % kol) * (s + c)
        Y[i] = y + ((k / kol) | 0) * (s + c)
        B[i] = Ti[i] = s
      }
      y += Math.ceil((b - a) / kol) * (s + c) + (rapat ? 8 : 18)
    }
  } else if (!t) {
    // satu kolom penuh di HP
    for (const [a, b] of G) {
      catat(a, b, 0, y, W)
      y += tk
      for (let i = a; i < b; i++) {
        const h = Math.min(W * 1.33, (W * L[i].h) / L[i].w)
        X[i] = 0
        Y[i] = y
        B[i] = W
        Ti[i] = h
        y += h + c + 3
      }
      y += 14
    }
  } else {
    const ar = i => jepit(L[i].w / L[i].h, 0.5, 2.4),
      sela = hp ? 0 : 26
    const baris = (a, b, x0, w, penuh) => {
      // satu kelompok rata kiri kanan
      let i = a
      while (i < b) {
        let s = 0,
          j = i
        while (j < b) {
          s += ar(j)
          j++
          if (s * t + (j - i - 1) * c >= w) break
        }
        if (j - i > 1 && s * t + (j - i - 1) * c > w) {
          const s2 = s - ar(j - 1),
            h1 = (w - (j - i - 1) * c) / s,
            h2 = (w - (j - i - 2) * c) / s2
          if (Math.abs(h2 - t) < Math.abs(h1 - t)) {
            j--
            s = s2
          }
        }
        let h = (w - (j - i - 1) * c) / s
        if (j === b && h > t * (hp ? 1.45 : 1.25)) h = t * (hp ? 1.12 : 1)
        let x = x0
        for (; i < j; i++) {
          X[i] = x
          Y[i] = y
          B[i] = ar(i) * h
          Ti[i] = h
          x += B[i] + c
        }
        y += h + c
      }
    }
    let pita = [],
      isi = 0
    const tuang = () => {
      // beberapa hari yang fotonya sedikit duduk berdampingan
      if (!pita.length) return
      const tot = pita.reduce((s, g) => s + g.ar, 0),
        cc = pita.reduce((s, g) => s + (g.b - g.a - 1) * c, 0) + (pita.length - 1) * sela
      const h = Math.min((W - cc) / tot, t * 1.32)
      let x = 0
      for (const g of pita) {
        const x0 = x
        for (let i = g.a; i < g.b; i++) {
          X[i] = x
          Y[i] = y + tk
          B[i] = ar(i) * h
          Ti[i] = h
          x += B[i] + c
        }
        catat(g.a, g.b, x0, y, x - c - x0)
        x += sela - c
      }
      y += tk + h + 20
      pita = []
      isi = 0
    }
    for (const [a, b] of G) {
      let s = 0
      for (let i = a; i < b; i++) s += ar(i)
      const w = s * t + (b - a - 1) * c
      if (!hp && kepala && w < W * 0.94) {
        const butuh = Math.max(w, 150)
        if (isi && isi + sela + butuh > W * 1.04) tuang()
        pita.push({ a, b, ar: Math.max(s, 150 / t) === s ? s : s })
        isi += (isi ? sela : 0) + butuh
      } else {
        tuang()
        catat(a, b, 0, y, W)
        y += tk
        baris(a, b, 0, W)
        y += hp ? 14 : 18
      }
    }
    tuang()
  }
  return { X, Y, B, T: Ti, H: y, K, tk, n, p, W, c }
}

export class Grid {
  // o: {isi:()=>[], buka(i,grid), kepala, padat:()=>n, simpanPadat(n), saatGulir(info), seret(ev,ids), atas:elemen, kosong:html, gosok:bool}
  constructor(wadah, o) {
    this.o = o
    this.w = wadah
    wadah.classList.add('grid')
    wadah.innerHTML =
      '<div class="gulir" tabindex="0" role="grid" aria-label="Foto"><div class="g-atas"></div><div class="g-isi"></div></div><canvas class="g-morf" hidden></canvas>'
    this.gulir = wadah.firstChild
    this.atas = this.gulir.firstChild
    this.dalam = this.gulir.lastChild
    this.kan = wadah.lastChild
    if (o.atas) this.atas.append(o.atas)
    this.el = new Map()
    this.hd = new Map()
    this.bekas = []
    this.hdBekas = []
    this.padat = o.padat?.() ?? 2
    this.fokus = -1
    if (o.gosok !== false) this._gosok()
    this.lepas = [
      saat('foto', x => this.segar(x)),
      saat('lembar', n => this._lembar(n)),
      saat('setelan', x => {
        if ('bentuk' in x || 'celah' in x) this.segar({ geser: 1 })
      }),
      Pilih.saat(() => this._pilih()),
      // Gambar yang gagal karena NAS terputus dicoba lagi begitu tersambung.
      saat('nas', () => {
        if (!D.nas?.ada) return
        for (const e of this.el.values())
          if (e._gagal && e._gagal === e._f) {
            e._gagal = null
            e._img?.remove()
            this._gbr(e)
          }
      }),
    ]
    this.ro = new ResizeObserver(() => this._ukur())
    this.ro.observe(wadah)
    this.ro.observe(this.atas)
    this.gulir.addEventListener('scroll', () => this._saatGulir(), { passive: true })
    this._jari()
    this._tikus()
    this.L = o.isi()
    this._tv = D.bentuk
    this._ukur()
  }
  hancur() {
    this.lepas.forEach(f => f())
    this.ro.disconnect()
    this.w.replaceChildren()
  }
  get W() {
    return this._W || 0
  }
  _ukur() {
    const g = this.gulir,
      cs = getComputedStyle(this.dalam),
      W = Math.floor(this.dalam.clientWidth - parseFloat(cs.paddingLeft || 0) - parseFloat(cs.paddingRight || 0)),
      V = g.clientHeight
    this.oy = this.dalam.offsetTop
    this.ox = parseFloat(cs.paddingLeft || 0)
    if (!W || !V) return
    if (W === this._W && V === this.V && this.lay) {
      this._gambar()
      return
    }
    const awal = !this.lay,
      j = awal ? null : this._jangkar()
    this._W = W
    this.V = V
    this._tataUlang()
    if (j) this._keJangkar(j)
    this._gambar(1)
    this._saatGulir()
  }
  _tataUlang() {
    this.lay = tata(this.L, this._W, this.padat, { kepala: this.o.kepala !== false })
    this.dalam.style.height = this.lay.H + 'px'
    this.versi = (this.versi || 0) + 1
    this.w.classList.toggle('padat', this.padat < 2)
    this.w.classList.toggle('kosong', !this.L.length)
    if (!this.L.length && this.o.kosong) {
      this.kos ||= Object.assign(document.createElement('div'), { className: 'g-kosong', innerHTML: this.o.kosong })
      this.dalam.append(this.kos)
    } else this.kos?.remove()
    this._titik()
  }
  _jangkar() {
    const s = this.gulir.scrollTop
    if (s < 40) return null
    const i = this._cari(s - this.oy + 90)
    return i < this.L.length ? { id: this.L[i].id, d: this.lay.Y[i] + this.oy - s } : null
  }
  _keJangkar(j) {
    const i = this.L.findIndex(f => f.id === j.id)
    if (i >= 0) this.gulir.scrollTop = this.lay.Y[i] + this.oy - j.d
  }
  _cari(y) {
    // indeks pertama yang bawahnya melewati y
    const { Y, T, n } = this.lay
    let a = 0,
      b = n
    while (a < b) {
      const m = (a + b) >> 1
      Y[m] + T[m] < y ? (a = m + 1) : (b = m)
    }
    return a
  }
  _rentang(lay, s, lebih) {
    const { Y, T, n } = lay
    let a = 0,
      b = n
    const y0 = s - this.oy - lebih,
      y1 = s - this.oy + this.V + lebih
    while (a < b) {
      const m = (a + b) >> 1
      Y[m] + T[m] < y0 ? (a = m + 1) : (b = m)
    }
    let c = a,
      d = n
    while (c < d) {
      const m = (c + d) >> 1
      Y[m] <= y1 ? (c = m + 1) : (d = m)
    }
    return [a, c]
  }

  _gambar(paksa) {
    if (!this.lay || this.morf) return
    const lay = this.lay,
      s = this.gulir.scrollTop,
      [a, b] = this._rentang(lay, s, this.padat < 2 ? 160 : this.ngebut ? 80 : 520)
    if (!paksa && a === this.ra && b === this.rb) return
    this.ra = a
    this.rb = b
    for (const [i, e] of this.el)
      if (i < a || i >= b || (paksa && e._f !== this.L[i])) {
        this.el.delete(i)
        this._lepas(e)
      }
    for (let i = a; i < b; i++) this._ubin(i)
    const y0 = s - this.oy - 300,
      y1 = s - this.oy + this.V + 300,
      K = lay.K
    let u = 0,
      v = K.length
    while (u < v) {
      const m = (u + v) >> 1
      K[m].y + lay.tk < y0 ? (u = m + 1) : (v = m)
    }
    const tampak = new Set()
    for (let k = u; k < K.length && K[k].y < y1; k++) tampak.add(k)
    for (const [k, e] of this.hd)
      if (!tampak.has(k) || e._v !== this.versi) {
        this.hd.delete(k)
        e.remove()
        this.hdBekas.push(e)
      }
    for (const k of tampak) if (!this.hd.has(k)) this._kepala(k)
  }
  _lepas(e) {
    e.remove()
    const m = e._img
    if (m) {
      m.onload = null
      m.remove()
      e._img = null
    }
    e._vid?.remove()
    e._vid = null
    if (this.bekas.length < 400) this.bekas.push(e)
  }
  _ubin(i) {
    let e = this.el.get(i)
    const f = this.L[i],
      y = this.lay
    if (e && e._v === this.versi && e._f === f) return e
    if (!e) {
      e = this.bekas.pop()
      if (!e) {
        e = document.createElement('div')
        e.className = 'k'
        e.setAttribute('role', 'button')
        e.innerHTML = '<div class="kg"></div>'
      }
      this.el.set(i, e)
      this.dalam.append(e)
    }
    const w = y.B[i],
      h = y.T[i],
      ganti = e._f !== f || e._u !== f.w / f.h || Math.abs((e._w || 0) - w) > 0.5 || Math.abs((e._h || 0) - h) > 0.5 || !e._w
    e._i = i
    e._v = this.versi
    e.dataset.i = i
    e.style.transform = `translate(${y.X[i] + this.ox}px,${y.Y[i]}px)`
    if (ganti) {
      e._f = f
      e._u = f.w / f.h
      e._w = w
      e._h = h
      e.style.width = w + 'px'
      e.style.height = h + 'px'
      e.setAttribute('aria-label', f.c || T.penuh(f.ts))
      e.firstChild.style.cssText = latar(f, w, h)
      e._img?.remove()
      e._img = null
      if (w > 84 && !this.ngebut) this._gbr(e)
      this._lencana(e)
    } else if (w > 84 && !e._img && !this.ngebut) this._gbr(e)
    e.classList.toggle('pilih', Pilih.punya(f.id))
    e.classList.toggle('fokus', i === this.fokus)
    e.classList.toggle('hilang', this.hilang === f.id)
    e.setAttribute('aria-pressed', Pilih.punya(f.id))
    return e
  }
  _gbr(e) {
    const f = e._f,
      m = new Image()
    m.alt = ''
    m.draggable = false
    m.decoding = 'async'
    m.onload = () => {
      m.classList.add('ada')
      // Ubin yang lebih besar dari gambar kecilnya menyusul dengan foto aslinya, setelah gulirannya berhenti di situ.
      if (!f.v && !f.gif && !diNas(f) && Math.min(e._w, e._h) * Math.min(devicePixelRatio, 2) > 560)
        setTimeout(() => {
          if (e._img !== m || this.ngebut) return
          const b = new Image()
          b.src = besar(f)
          b.decode().then(
            () => e._img === m && (m.src = b.src),
            () => {},
          )
        }, 350)
      m.onload = null
    }
    m.onerror = () => (e._gagal = f)
    m.src = kecil(f)
    if (m.complete) m.classList.add('ada', 'langsung')
    e._img = m
    e.firstChild.append(m)
  }
  _lencana(e) {
    const f = e._f,
      b = e._w > 84
    let h = b ? `<button class="cek" tabindex="-1" aria-label="Pilih">${ikon('cek')}</button>` : '<span class="cek">' + ikon('cek') + '</span>'
    if (b) {
      if (f.v) h += `<span class="dur">${ikonIsi('putar')}${lamaVideo(f.lama)}</span>`
      else if (f.gerak || f.gif) h += `<span class="dur">${f.gif ? 'GIF' : ikon('gerak')}</span>`
      if (f.fav) h += `<span class="lh">${ikonIsi('hati')}</span>`
    }
    while (e.childNodes.length > 1) e.lastChild.remove()
    e.insertAdjacentHTML('beforeend', h)
  }
  _tanda() {
    for (const e of this.el.values()) this._lencana(e)
  }
  _lembar(n) {
    for (const e of this.el.values()) if (diLembar(e._f, n)) e.firstChild.style.cssText = latar(e._f, e._w, e._h)
  }
  _kepala(k) {
    const g = this.lay.K[k],
      e = this.hdBekas.pop() || Object.assign(document.createElement('div'), { className: 'gk' }),
      f = this.L[g.a]
    const { a: jud, b: sub } = this._judul(g)
    e.innerHTML = `<div class="gk-t"><b>${esc(jud)}</b>${sub ? `<span>${esc(sub)}</span>` : ''}</div>${this.padat > 0 && this.o.pilih !== false ? `<button class="gk-p" tabindex="-1" aria-label="Pilih semua ${esc(jud)}">${ikon('pilih')}</button>` : ''}`
    e.className = 'gk gk' + this.padat
    e._v = this.versi
    e._g = g
    e.style.cssText = `transform:translate(${g.x + this.ox}px,${g.y}px);width:${Math.max(g.w, 90)}px;height:${this.lay.tk}px`
    this._pilihKepala(e)
    this.hd.set(k, e)
    this.dalam.append(e)
  }
  _judul(g) {
    const f = this.L[g.a],
      p = this.padat
    if (g._j && g._p === p) return g._j
    let a,
      b = ''
    if (p === 0) {
      a = T.tahun(f.ts)
      b = angka(g.b - g.a) + ' foto dan video'
    } else if (p === 1) {
      a = T.bulan(f.ts)
      b = this._tmp(g)
    } else {
      a = T.hari(f.ts)
      b = this._tmp(g)
    }
    g._p = p
    return (g._j = { a, b })
  }
  _tmp(g) {
    const s = new Set()
    for (let i = g.a; i < Math.min(g.b, g.a + 60) && s.size < 3; i++) {
      const n = namaTempat(this.L[i])
      n && s.add(n)
    }
    return [...s].slice(0, 2).join(', ') + (s.size > 2 ? ', dan lainnya' : '')
  }
  _pilih() {
    for (const e of this.el.values()) {
      const p = Pilih.punya(e._f.id)
      if (p !== e.classList.contains('pilih')) e.classList.toggle('pilih', p)
      e.setAttribute('aria-pressed', p)
    }
    this.w.classList.toggle('memilih', Pilih.ada)
    for (const e of this.hd.values()) this._pilihKepala(e)
  }
  _pilihKepala(e) {
    let s = Pilih.isi.size > 0
    const g = e._g
    for (let i = g.a; s && i < g.b; i++) s = Pilih.punya(this.L[i].id)
    e.classList.toggle('penuh', s)
  }

  // isi berubah: foto yang tersisa meluncur ke tempat barunya
  segar({ geser } = {}) {
    if (!this.lay) return
    const lama = new Map(),
      s0 = this.gulir.scrollTop
    for (const e of this.el.values()) lama.set(e._f.id, [this.lay.X[e._i], this.lay.Y[e._i] - s0, e._w, e._h])
    const j = this._jangkar(),
      L = this.o.isi(),
      sama = L.length === this.L.length && !geser && this._tv === D.bentuk && L.every((f, i) => f === this.L[i])
    this.L = L
    this._tv = D.bentuk
    this.oy = this.dalam.offsetTop
    if (sama) {
      this.versi++
      this._gambar(1)
      this._tanda()
      return
    }
    this._tataUlang()
    if (j) this._keJangkar(j)
    this._gambar(1)
    this._saatGulir()
    if (tanpaGerak() || !lama.size) return
    const s1 = this.gulir.scrollTop
    let k = 0
    for (const e of this.el.values()) {
      const l = lama.get(e._f.id),
        x = this.lay.X[e._i],
        y = this.lay.Y[e._i]
      if (y - s1 > this.V + 200 || y - s1 < -400 || k++ > 140) continue
      if (!l)
        gerakkan(
          e.firstChild,
          [
            { opacity: 0, transform: 'scale(.8)' },
            { opacity: 1, transform: 'none' },
          ],
          { lama: 340 },
        )
      else {
        const dx = l[0] - x,
          dy = l[1] + s1 - y
        if (Math.abs(dx) + Math.abs(dy) > 1)
          gerakkan(
            e,
            [{ transform: `translate(${x + dx + this.ox}px,${y + dy}px) scale(${l[2] / e._w},${l[3] / e._h})` }, { transform: `translate(${x + this.ox}px,${y}px)` }],
            { lama: 460, kurva: 'cubic-bezier(.25,1,.3,1)' },
          )
      }
    }
  }

  // posisi satu foto di layar, untuk animasi buka dan tutup
  kotak(id, bawa) {
    const i = this.L.findIndex(f => f.id === id)
    if (i < 0 || !this.lay) return null
    const y = this.lay.Y[i] + this.oy,
      h = this.lay.T[i],
      s = this.gulir.scrollTop
    if (bawa && (y < s + 90 || y + h > s + this.V - 100)) {
      this.gulir.scrollTop = y - (this.V - h) / 2
      this._gambar(1)
    }
    const r = this.gulir.getBoundingClientRect()
    return { x: r.left + this.lay.X[i] + this.ox, y: r.top + y - this.gulir.scrollTop, w: this.lay.B[i], h, r: this.padat < 2 ? 2 : 7 }
  }
  sembunyikan(id) {
    this.hilang = id
    for (const e of this.el.values()) e.classList.toggle('hilang', e._f.id === id)
  }

  // gulir
  _saatGulir() {
    if (this._rg) return
    this._rg = requestAnimationFrame(t => {
      this._rg = 0
      if (!this.lay) return
      const s = this.gulir.scrollTop,
        d = Math.abs(s - (this._s0 ?? s)) / Math.max(8, t - (this._t0 || t - 16))
      this._arah = s - (this._s0 ?? s)
      this._s0 = s
      this._t0 = t
      this.ngebut = d > 7
      clearTimeout(this._tn)
      if (this.ngebut)
        this._tn = setTimeout(() => {
          this.ngebut = false
          this._gambar(1)
          for (const e of this.el.values()) if (e._w > 84 && !e._img) this._gbr(e)
        }, 90)
      this._gambar()
      const i = jepit(this._cari(s - this.oy + 70), 0, this.L.length - 1)
      this.o.saatGulir?.({ s, arah: this._arah, foto: this.L[i], maks: this.gulir.scrollHeight - this.V })
      this._gosokIkut(s)
    })
  }
  keAtas() {
    if (this.gulir.scrollTop > this.V * 3) this.gulir.scrollTop = this.V * 1.5
    this.gulir.scrollTo({ top: 0, behavior: tanpaGerak() ? 'auto' : 'smooth' })
  }
  keTanggal(ts) {
    let a = 0,
      b = this.L.length
    while (a < b) {
      const m = (a + b) >> 1
      this.L[m].ts > ts ? (a = m + 1) : (b = m)
    }
    const i = Math.min(a, this.L.length - 1)
    if (i >= 0) this.gulir.scrollTop = this.lay.Y[i] + this.oy - this.lay.tk - 70
  }

  // ---- geser cepat ke tanggal
  _gosok() {
    const g = (this.gs = document.createElement('div'))
    g.className = 'gosok'
    g.innerHTML = '<div class="gs-th"></div><div class="gs-j" role="slider" aria-label="Geser cepat ke tanggal" tabindex="-1"><i></i><span class="gs-b"></span></div>'
    this.w.append(g)
    this.gj = g.lastChild
    this.gb = this.gj.lastChild
    let id = null,
      dy = 0
    const ke = e => {
      const r = g.getBoundingClientRect(),
        t = jepit((e.clientY - r.top - dy) / (r.height - 48), 0, 1)
      this.gulir.scrollTop = t * (this.gulir.scrollHeight - this.V)
    }
    g.addEventListener('pointerdown', e => {
      const r = this.gj.getBoundingClientRect()
      id = e.pointerId
      try {
        g.setPointerCapture(id)
      } catch {}
      dy = e.clientY >= r.top && e.clientY <= r.bottom ? e.clientY - r.top : 24
      g.classList.add('tarik')
      this.w.classList.add('digosok')
      ke(e)
      e.preventDefault()
    })
    g.addEventListener('pointermove', e => {
      if (e.pointerId === id) ke(e)
    })
    const usai = e => {
      if (e.pointerId !== id) return
      id = null
      g.classList.remove('tarik')
      this.w.classList.remove('digosok')
    }
    g.addEventListener('pointerup', usai)
    g.addEventListener('pointercancel', usai)
  }
  _titik() {
    if (!this.gs) return
    const th = this.gs.firstChild,
      H = this.lay.H
    th.replaceChildren()
    this.gs.classList.toggle('sedikit', H < (this.V || 600) * 1.8)
    let akhir = null,
      py = -99
    const K = this.lay.K,
      tot = (this.V || 600) - 190
    for (const g of K) {
      const t = this.L[g.a].th
      if (t === akhir) continue
      akhir = t
      const y = (g.y / H) * tot
      if (y - py < 26) continue
      py = y
      const e = document.createElement('span')
      e.textContent = t
      e.style.top = (g.y / H) * 100 + '%'
      th.append(e)
    }
  }
  _gosokIkut(s) {
    if (!this.gs) return
    const m = this.gulir.scrollHeight - this.V,
      t = m > 0 ? jepit(s / m, 0, 1) : 0
    this.gj.style.transform = `translateY(${t * (this.gs.clientHeight - 48)}px)`
    if (this.gs.classList.contains('tarik') || this.gs.matches(':hover')) {
      const f = this.L[jepit(this._cari(s - this.oy + 70), 0, this.L.length - 1)]
      if (f) {
        const b = this.padat ? T.bulan(f.ts) : T.tahun(f.ts)
        if (this.gb.textContent !== b) this.gb.textContent = b
      }
    }
    this.gs.classList.add('tampil')
    clearTimeout(this._tg)
    this._tg = setTimeout(() => this.gs.classList.remove('tampil'), 1100)
  }

  // ---- morf antar kerapatan
  _siapMorf(ke, fx, fy) {
    const A = this.lay,
      sA = this.gulir.scrollTop,
      r = this.gulir.getBoundingClientRect(),
      px = fx - r.left - this.ox,
      py = fy - r.top + sA - this.oy
    let [a, b] = this._rentang(A, sA, 0),
      best = a,
      bd = 1e9
    for (let i = a; i < b; i++) {
      const d = Math.hypot(jepit(px, A.X[i], A.X[i] + A.B[i]) - px, jepit(py, A.Y[i], A.Y[i] + A.T[i]) - py)
      if (d < bd) {
        bd = d
        best = i
      }
    }
    const pl = this.padat
    this.padat = ke
    const Bl = tata(this.L, this._W, ke, { kepala: this.o.kepala !== false })
    this.padat = pl
    const rel = this.L.length ? jepit((py - A.Y[best]) / A.T[best], 0, 1) : 0
    const maks = Math.max(0, Bl.H + this.oy + 120 - this.V)
    let sB = this.L.length ? Bl.Y[best] + Bl.T[best] * rel + this.oy - (fy - r.top) : 0
    if (sA < 8) sB = 0
    sB = jepit(sB, 0, maks)
    const [c, d] = this._rentang(Bl, sB, 0)
    const gambar = new Map()
    for (const [i, e] of this.el) if (e._img?.classList.contains('ada')) gambar.set(i, e._img)
    const k = this.kan,
      dp = Math.min(devicePixelRatio || 1, 2)
    k.width = this.w.clientWidth * dp
    k.height = this.V * dp
    k.hidden = false
    const cs = getComputedStyle(this.w)
    this.morf = {
      A,
      B: Bl,
      sA,
      sB,
      ke,
      i0: Math.min(a, c),
      i1: Math.max(b, d),
      a,
      b,
      c,
      d,
      gambar,
      dp,
      tinta: cs.color,
      redup: cs.getPropertyValue('--tinta2').trim() || '#777',
      p: 0,
    }
    this._lukis(0)
    this.dalam.style.visibility = 'hidden'
  }
  _lukis(p) {
    const M = this.morf,
      x = this.kan.getContext('2d'),
      { A, B, dp } = M,
      V = this.V
    M.p = p
    x.setTransform(dp, 0, 0, dp, 0, 0)
    x.clearRect(0, 0, this.w.clientWidth, V)
    x.imageSmoothingQuality = 'medium'
    const s = campur(M.sA, M.sB, p),
      oA = this.oy - M.sA,
      oB = this.oy - M.sB,
      ox = this.ox
    this.atas.style.transform = `translateY(${M.sA - s}px)`
    const lom = M.i1 - M.i0 > 3500 ? i => (i >= M.a && i < M.b) || (i >= M.c && i < M.d) : null
    const rA = this.padat < 2 ? 2 : 6,
      rB = M.ke < 2 ? 2 : 6,
      rr = campur(rA, rB, p)
    for (let i = M.i0; i < M.i1; i++) {
      if (lom && !lom(i)) continue
      const y = campur(A.Y[i] + oA, B.Y[i] + oB, p),
        h = campur(A.T[i], B.T[i], p)
      if (y > V || y + h < 0) continue
      const X = campur(A.X[i], B.X[i], p) + ox,
        w = campur(A.B[i], B.B[i], p),
        f = this.L[i]
      const m = M.gambar.get(i)
      let sx, sy, sw, sh, src
      if (m) {
        src = m
        sw = m.naturalWidth
        sh = m.naturalHeight
        const q = Math.max(w / sw, h / sh)
        sx = (sw - w / q) / 2
        sy = (sh - h / q) / 2
        sw = w / q
        sh = h / q
      } else {
        const c = potongan(f, w, h)
        if (c) [src, sx, sy, sw, sh] = c
      }
      if (w > 60) {
        x.save()
        x.beginPath()
        x.roundRect ? x.roundRect(X, y, w, h, rr) : x.rect(X, y, w, h)
        x.clip()
      }
      if (!src) {
        x.fillStyle = f.d
        x.fillRect(X, y, w, h)
      } else x.drawImage(src, sx, sy, sw, sh, X, y, w, h)
      if (w > 60) x.restore()
    }
    const kep = (lay, o, al, pd) => {
      if (al <= 0) return
      x.globalAlpha = al
      x.textBaseline = 'alphabetic'
      const p0 = this.padat
      this.padat = pd
      for (const g of lay.K) {
        const y = g.y + o
        if (y > V || y + lay.tk < 0) continue
        const j = this._judul(g),
          bs = lay.tk - (pd >= 2 ? 27 : 11),
          u = pd === 0 ? 27 : pd === 1 ? 20 : 16
        x.fillStyle = M.tinta
        x.font = `${pd < 2 ? 800 : 700} ${u}px "Plus Jakarta Sans",sans-serif`
        x.fillText(j.a, g.x + ox + 2, y + bs)
        if (j.b && pd >= 2) {
          x.fillStyle = M.redup
          x.font = '500 13px "Plus Jakarta Sans",sans-serif'
          x.fillText(j.b.slice(0, Math.max(12, (g.w / 7) | 0)), g.x + ox + 2, y + bs + 18)
        }
      }
      this.padat = p0
      x.globalAlpha = 1
    }
    kep(A, oA, 1 - p * 2.4, this.padat)
    kep(B, oB, p * 2.4 - 1.4, M.ke)
  }
  _tutupMorf(jadi) {
    const M = this.morf
    if (!M) return
    this.morf = null
    this.atas.style.transform = ''
    if (jadi) {
      this.padat = M.ke
      this.lay = M.B
      this.versi++
      this.dalam.style.height = M.B.H + 'px'
      this.w.classList.toggle('padat', this.padat < 2)
      this.gulir.scrollTop = M.sB
      this._titik()
    } else this.gulir.scrollTop = M.sA
    this._gambar(1)
    this.dalam.style.visibility = ''
    this._saatGulir()
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!this.morf) this.kan.hidden = true
      }),
    )
    if (jadi) this.o.simpanPadat?.(this.padat)
  }
  ubahPadat(ke, fx, fy) {
    ke = jepit(ke, 0, 4)
    if (this.pg?.bergerak) {
      this.pg.berhenti()
      this._tutupMorf(this.morf?.p > 0.5)
    }
    if (ke === this.padat || !this.L.length) {
      this.padat = ke
      this._tataUlang()
      this._gambar(1)
      this.o.simpanPadat?.(ke)
      return
    }
    const r = this.gulir.getBoundingClientRect()
    this._siapMorf(ke, fx ?? r.left + r.width / 2, fy ?? r.top + r.height * 0.42)
    this.pg = pegas({ p: 0 }, n => this.morf && this._lukis(n.p), { k: 210, r: 1 })
    this.pg.ke({ p: 1 }, { selesai: ok => ok && this._tutupMorf(true) })
  }
  _cubit(sk, fx, fy) {
    // sk: skala sejak mulai
    const C = this.cb,
      l = Math.log2(sk) * 1.25 - C.geser,
      arah = Math.sign(l)
    if (!this.morf) {
      if (Math.abs(l) < 0.05) return
      const ke = this.padat + arah
      if (ke < 0 || ke > 4) return
      C.arah = arah
      this._siapMorf(ke, fx, fy)
    }
    const p = l * C.arah
    if (p >= 1) {
      C.geser += C.arah
      this._tutupMorf(true)
      return
    }
    if (p <= -0.04) {
      this._tutupMorf(false)
      return
    }
    this._lukis(halus(jepit(p, 0, 1)) * 0.55 + jepit(p, 0, 1) * 0.45)
  }
  _cubitUsai(v = 0) {
    this.cb = null
    const M = this.morf
    if (!M) return
    const jadi = M.p > 0.42 || v * Math.sign(M.ke - this.padat) > 0.9
    this.pg = pegas({ p: M.p }, n => this.morf && this._lukis(n.p), { k: 260, r: 1 })
    this.pg.ke({ p: jadi ? 1 : 0 }, { selesai: ok => ok && this._tutupMorf(jadi) })
  }

  // ---- sentuhan
  _di(x, y) {
    const e = document.elementFromPoint(x, y)?.closest?.('.k')
    return e && this.dalam.contains(e) ? e : null
  }
  _jari() {
    const g = this.gulir
    let t0,
      lama,
      x0,
      y0,
      jl = null,
      rafS = 0,
      px,
      py
    const jarak = t => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY)
    const seretPilih = () => {
      const e = this._di(px, py)
      if (e) this._rentangPilih(jl, e._i)
    }
    const otomatis = () => {
      rafS = 0
      if (jl == null) return
      const r = g.getBoundingClientRect(),
        a = py - r.top,
        d = a < 110 ? -(110 - a) / 7 : a > r.height - 130 ? (a - r.height + 130) / 7 : 0
      if (d) {
        g.scrollTop += d
        seretPilih()
      }
      rafS = requestAnimationFrame(otomatis)
    }
    g.addEventListener(
      'touchstart',
      e => {
        clearTimeout(lama)
        if (e.touches.length === 2) {
          jl = null
          if (this.pg?.bergerak) {
            this.pg.berhenti()
            this._tutupMorf(this.morf?.p > 0.5)
          }
          this.cb = { d: jarak(e.touches), geser: 0, v: 0, s: 1, t: performance.now() }
          e.preventDefault()
          return
        }
        const t = e.touches[0]
        x0 = px = t.clientX
        y0 = py = t.clientY
        t0 = performance.now()
        if (this.o.pilih === false || e.target.closest('.cek')) return
        const el = this._di(x0, y0)
        if (el)
          lama = setTimeout(() => {
            jl = el._i
            this.pilihMulai = Pilih.punya(el._f.id)
            this._dasar = new Set(Pilih.isi)
            this._tekan = performance.now()
            navigator.vibrate?.(12)
            this._rentangPilih(jl, jl)
            rafS = requestAnimationFrame(otomatis)
          }, 360)
      },
      { passive: false },
    )
    g.addEventListener(
      'touchmove',
      e => {
        if (this.cb && e.touches.length >= 2) {
          e.preventDefault()
          const s = jarak(e.touches) / this.cb.d,
            t = performance.now()
          this.cb.v = (Math.log2(s) - Math.log2(this.cb.s)) / Math.max(0.008, (t - this.cb.t) / 1000)
          this.cb.s = s
          this.cb.t = t
          this._cubit(s, (e.touches[0].clientX + e.touches[1].clientX) / 2, (e.touches[0].clientY + e.touches[1].clientY) / 2)
          return
        }
        const t = e.touches[0]
        px = t.clientX
        py = t.clientY
        if (jl != null) {
          e.preventDefault()
          seretPilih()
          return
        }
        if (Math.hypot(px - x0, py - y0) > 9) clearTimeout(lama)
      },
      { passive: false },
    )
    const usai = e => {
      clearTimeout(lama)
      if (this.cb && e.touches.length < 2) this._cubitUsai(this.cb.v)
      if (jl != null) {
        jl = null
        cancelAnimationFrame(rafS)
        this._abai = performance.now()
      }
    }
    g.addEventListener('touchend', usai)
    g.addEventListener('touchcancel', usai)
  }
  _rentangPilih(a, b) {
    const [x, y] = a < b ? [a, b] : [b, a],
      ya = !this.pilihMulai,
      S1 = new Set(this._dasar)
    for (let i = x; i <= y; i++) ya ? S1.add(this.L[i].id) : S1.delete(this.L[i].id)
    Pilih.ganti(S1)
  }
  _tikus() {
    const g = this.gulir
    let tk = null,
      seret = null
    g.addEventListener('contextmenu', e => {
      const k = e.target.closest('.k')
      if (!k) return
      e.preventDefault()
      if (e.pointerType !== 'touch' && performance.now() - (this._abai || 0) > 600 && !('ontouchstart' in window && matchMedia('(pointer:coarse)').matches))
        this.o.menu?.(e, k._f, this)
    })
    g.addEventListener('pointerdown', e => {
      if (e.pointerType !== 'mouse' || e.button) return
      const k = e.target.closest('.k'),
        c = e.target.closest('.cek')
      if (!k) return
      if (c) {
        this._dasar = new Set(Pilih.isi)
        this.pilihMulai = Pilih.punya(k._f.id)
        tk = { a: k._i }
        return
      }
      seret = { x: e.clientX, y: e.clientY, k, id: e.pointerId }
    })
    addEventListener(
      'pointermove',
      (this._pm = e => {
        if (tk) {
          const k = this._di(e.clientX, e.clientY)
          if (k && (k._i !== tk.a || tk.g)) {
            tk.g = 1
            this._rentangPilih(tk.a, k._i)
          }
        }
        if (seret && Math.hypot(e.clientX - seret.x, e.clientY - seret.y) > 7 && this.o.seret) {
          const f = seret.k._f
          this.o.seret(e, Pilih.punya(f.id) ? Pilih.foto() : [f], this.kotak(f.id))
          this._abai = performance.now() + 1e6
          seret = null
        }
      }),
    )
    addEventListener('pointerup', () => {
      if (tk?.g) this._abai = performance.now()
      tk = null
      seret = null
      if (this._abai > performance.now()) setTimeout(() => (this._abai = 0), 30)
    })
    g.addEventListener('click', e => {
      if (performance.now() - (this._abai || -1e9) < 350 || this._abai > performance.now()) return
      const h = e.target.closest('.gk-p')
      if (h) {
        const q = h.parentNode._g,
          id = this.L.slice(q.a, q.b).map(f => f.id)
        Pilih.set(id, !h.parentNode.classList.contains('penuh'))
        return
      }
      const k = e.target.closest('.k')
      if (!k) {
        const j = e.target.closest('.gk0,.gk1')
        if (j) this.ubahPadat(this.padat + 1, e.clientX, j.getBoundingClientRect().bottom + 20)
        return
      }
      const f = k._f
      if (e.shiftKey && Pilih.jangkar) {
        const a = this.L.findIndex(x => x.id === Pilih.jangkar)
        if (a >= 0) {
          this._dasar = new Set(Pilih.isi)
          this.pilihMulai = false
          const j = Pilih.jangkar
          this._rentangPilih(a, k._i)
          Pilih.jangkar = j
          return
        }
      }
      if (e.target.closest('button.cek') || Pilih.ada || e.metaKey || e.ctrlKey) {
        Pilih.balik(f.id)
        return
      }
      this.fokus = k._i
      if (this.padat < 2) {
        this.ubahPadat(2, e.clientX, e.clientY)
        return
      }
      this.o.buka?.(k._i, this)
    })
    g.addEventListener(
      'wheel',
      e => {
        if (!e.ctrlKey) return
        e.preventDefault()
        if (!this.cb) {
          if (this.pg?.bergerak) return
          this.cb = { geser: 0 }
          this._rw = 1
        }
        this._rw *= Math.exp(-e.deltaY * 0.012)
        this._cubit(this._rw, e.clientX, e.clientY)
        clearTimeout(this._tw)
        this._tw = setTimeout(() => this._cubitUsai(), 130)
      },
      { passive: false },
    )
    // cubitan touchpad di WebKit datang sebagai gesture, bukan wheel
    g.addEventListener('gesturestart', e => {
      e.preventDefault()
      if (this.pg?.bergerak) {
        this.pg.berhenti()
        this._tutupMorf(this.morf?.p > 0.5)
      }
      this.cb = { geser: 0 }
    })
    g.addEventListener('gesturechange', e => {
      e.preventDefault()
      if (this.cb) this._cubit(e.scale, e.clientX, e.clientY)
    })
    g.addEventListener('gestureend', e => {
      e.preventDefault()
      this._cubitUsai()
    })
    // video berjalan saat disorot
    g.addEventListener('pointerover', e => {
      const k = e.pointerType === 'mouse' && e.target.closest('.k')
      if (!k || !(k._f.v || k._f.gerak) || k._vid || k._w < 84 || S.gerak !== 'penuh') return
      const v = Object.assign(document.createElement('video'), { muted: true, loop: true, playsInline: true, src: k._f.v ? urlVideo(k._f) : urlGerak(k._f) })
      v.onerror = () => v.remove()
      k._vid = v
      k.firstChild.append(v)
      v.play().catch(() => {})
      k.addEventListener(
        'pointerleave',
        () => {
          v.remove()
          if (k._vid === v) k._vid = null
        },
        { once: true },
      )
    })
  }

  // ---- papan ketik
  kunci(e) {
    const L = this.L
    if (!L.length) return false
    const y = this.lay
    let i = this.fokus
    const mulai = () => (i < 0 || i >= L.length ? this._cari(this.gulir.scrollTop - this.oy + 80) : null)
    const naik = d => {
      const c = y.X[i] + y.B[i] / 2
      let j = i
      const y0 = y.Y[i]
      while (j >= 0 && j < L.length && Math.abs(y.Y[j] - y0) < 1) j += d
      if (j < 0 || j >= L.length) return i
      const y1 = y.Y[j]
      let b = j,
        bd = 1e9
      while (j >= 0 && j < L.length && Math.abs(y.Y[j] - y1) < 1) {
        const q = Math.abs(y.X[j] + y.B[j] / 2 - c)
        if (q < bd) {
          bd = q
          b = j
        }
        j += d
      }
      return b
    }
    const k = e.key
    let n
    if (['ArrowRight', 'ArrowLeft', 'ArrowDown', 'ArrowUp'].includes(k)) {
      n = mulai()
      if (n == null) n = k === 'ArrowRight' ? Math.min(i + 1, L.length - 1) : k === 'ArrowLeft' ? Math.max(0, i - 1) : naik(k === 'ArrowDown' ? 1 : -1)
      const l = i
      this.keFokus(n)
      if (e.shiftKey && l >= 0) {
        Pilih.set([L[l].id, L[n].id], true)
      }
      return true
    }
    if (k === 'Home') {
      this.keFokus(0)
      return true
    }
    if (k === 'End') {
      this.keFokus(L.length - 1)
      return true
    }
    if (i < 0) return false
    if (k === 'Enter') {
      this.o.buka?.(i, this)
      return true
    }
    if (k === ' ' || k === 'x') {
      Pilih.balik(L[i].id)
      return true
    }
    return false
  }
  keFokus(i) {
    this.fokus = i
    const y = this.lay.Y[i] + this.oy,
      h = this.lay.T[i],
      s = this.gulir.scrollTop
    if (y < s + 96) this.gulir.scrollTop = Math.max(0, y - 130)
    else if (y + h > s + this.V - 90) this.gulir.scrollTop = y + h - this.V + 110
    this.versi++
    this._gambar(1)
  }
  get fotoFokus() {
    return this.L[this.fokus]
  }
}
