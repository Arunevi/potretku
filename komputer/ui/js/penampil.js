// Penampil layar penuh: membesar dari grid, geser, cubit, zoom, info, dan pita foto.
import { D, S, T, saat, esc, kecil, besar, latar, urlVideo, urlGerak, namaTempat, namaTempatPanjang, ukuran, lamaVideo, isiAlbum, rincian, aturSetelan } from './data.js'
import { panggil } from './api.js'
import { pegas, Laju, jepit, karet, gerakkan } from './gerak.js'
import { $, buat, Lapis, lebar, pesan, diLuar } from './ui.js'
import { ikon, ikonIsi, kawung } from './ikon.js'
import { Aksi } from './aksi.js'
import { petaKecil } from './peta.js'
import { KotakWajah, wajahDi } from './orang.js'

const SELA = 28
export class Penampil {
  // o: {L, i, sumber:()=>L, grid, edit(f), putar(L,i), saatTutup, pergi(jenis,k)}
  constructor(o) {
    Object.assign(this, { o, L: o.L, i: o.i, ox: 0, sl: new Map(), krom: true, info: false, jari: new Map() })
    const e = (this.e = buat(`<div class="penampil" role="dialog" aria-modal="true" aria-label="Penampil foto">
      <div class="p-latar"></div><div class="p-pentas"></div>
      <button class="p-nav kiri" aria-label="Foto sebelumnya">${ikon('kiri')}</button><button class="p-nav kanan" aria-label="Foto berikutnya">${ikon('kanan')}</button>
      <header class="p-atas"><button class="tb" data-a="tutup" aria-label="Kembali">${ikon('kiri')}</button><div class="p-jd"><b></b><span></span></div><div class="p-tb"></div></header>
      <footer class="p-bawah"><div class="p-vid" hidden><button class="tb" data-a="main" aria-label="Putar atau jeda">${ikon('jeda')}</button><div class="p-vr"><i></i></div><span></span><button class="tb" data-a="suara" aria-label="Suara"></button></div><div class="pita"><div class="pita-i"></div></div><div class="p-ak"></div></footer>
      <aside class="p-info" aria-label="Info foto"><div class="pegang"></div><div class="p-info-i"></div></aside></div>`))
    $('#lapis-foto').append(e)
    this.lt = $('.p-latar', e)
    this.pt = $('.p-pentas', e)
    this.pi = $('.pita-i', e)
    this.ie = $('.p-info', e)
    this.lepas = [
      Lapis.dorong(() => (this.info && !lebar() ? this.bukaInfo(false) : this.zg.t.s > 1.02 ? this.zoomKe(1) : this.tutup())),
      saat('foto', () => this._segar()),
      saat('album', () => this._isi()),
      saat('lembar', () => this._pita(1)),
      saat('orang', () => this.info && this._isiInfo()),
      () => this.wj?.hancur(),
    ]
    this.ro = new ResizeObserver(() => this._ukur())
    this.ro.observe(e)
    this.W = e.clientWidth
    this.H = e.clientHeight
    this.ar = pegas({ t: 0, r: 0, b: 0 }, () => this._atur(), { k: 300, r: 0.95 })
    this.zg = pegas({ s: 1, x: 0, y: 0 }, () => this._atur(), { k: 300, r: 0.95 })
    this.og = pegas(
      { x: 0 },
      n => {
        this.ox = n.x
        this._atur()
      },
      { k: 260, r: 0.98 },
    )
    this.dg = pegas({ x: 0, y: 0 }, () => this._atur(), { k: 360, r: 0.9 })
    this.pg = pegas({ p: this.i }, () => this._pita(), { k: 260, r: 1 })
    this.pg.set({ p: this.i })
    this._bt = D.bentuk
    this._pad(true)
    this._susun()
    this._isi()
    this._acara()
    this._mulai()
  }
  get f() {
    return this.L[this.i]
  }
  get sl0() {
    return this.sl.get(this.i)
  }
  _pad(langsung) {
    const l = lebar(),
      n = { t: l && this.krom ? 62 : 0, r: l && this.info ? 348 : 0, b: this.info && !l ? this.H * 0.54 : l && this.krom ? 92 : 0 }
    langsung ? this.ar.set(n) : this.ar.ke(n)
  }
  _pas(f, a = this.ar.n) {
    const W = this.W - a.r,
      H = this.H - a.t - a.b,
      s = Math.min(W / f.w, H / f.h, f.w > 900 ? 9 : 1.6),
      w = f.w * s,
      h = f.h * s
    return { x: (W - w) / 2, y: a.t + (H - h) / 2, w, h }
  }
  _ukur() {
    const W = this.e.clientWidth,
      H = this.e.clientHeight
    if (!W || (W === this.W && H === this.H)) return
    this.W = W
    this.H = H
    this._pad(true)
    for (const [i, s] of this.sl) this._dasar(s)
    this._atur()
    this._pita(1)
    this._isi()
  }

  // ---- slide
  _dasar(s) {
    const r = this._pas(s.f, { t: 0, r: 0, b: 0 })
    s.bw = r.w
    s.bh = r.h
    s.bk.style.width = s.gb.style.width = r.w + 'px'
    s.bk.style.height = s.gb.style.height = r.h + 'px'
    s.gb.style.background = latar(s.f, r.w, r.h).slice(11)
  }
  _susun() {
    for (const [i, s] of this.sl)
      if (Math.abs(i - this.i) > 1 || this.L[i] !== s.f) {
        s.v?.pause()
        s.e.remove()
        this.sl.delete(i)
      }
    for (const i of [this.i, this.i + 1, this.i - 1]) {
      const f = this.L[i]
      if (!f || this.sl.has(i)) continue
      const e = buat('<div class="sl"><div class="bk"><div class="gb"></div></div></div>'),
        s = { e, f, bk: e.firstChild, gb: e.firstChild.firstChild }
      this._dasar(s)
      const k = new Image()
      k.alt = f.c || ''
      k.draggable = false
      k.src = kecil(f)
      s.gb.append(k)
      this.pt.append(e)
      this.sl.set(i, s)
    }
    clearTimeout(this._tb)
    this._tb = setTimeout(() => this._tajam(), this.sl0?.tj ? 160 : 40)
    for (const [i, s] of this.sl)
      if (i !== this.i && s.v) {
        s.v.pause()
        s.v.remove()
        s.v = null
      }
  }
  _tajam() {
    if (this.usai) return
    for (const i of [this.i, this.i + 1, this.i - 1]) {
      const s = this.sl.get(i)
      if (!s || s.tj) continue
      s.tj = 1
      const m = new Image()
      m.alt = ''
      m.draggable = false
      m.decoding = 'async'
      m.className = 'tj'
      m.src = besar(s.f)
      ;(m.decode ? m.decode() : Promise.resolve()).then(
        () => {
          if (this.sl.get(i) === s) {
            s.gb.append(m)
            if (s.v) s.gb.append(s.v)
            requestAnimationFrame(() => m.classList.add('ada'))
          }
        },
        () => {},
      )
    }
    this._video()
  }
  _video() {
    const s = this.sl0,
      f = this.f,
      b = $('.p-vid', this.e)
    b.hidden = !f?.v
    if (!f?.v || s.v) return
    const v = (s.v = Object.assign(document.createElement('video'), { src: urlVideo(f), loop: true, muted: !!S.bisu, playsInline: true }))
    s.gb.append(v)
    this._suara()
    v.onerror = () => {
      if (this.sl0 !== s || this.usai) return
      b.hidden = true
      v.remove()
      pesan('Video ini tidak bisa diputar di sini', { ik: 'video', aksi: 'Buka di pemutar lain', fn: () => panggil('buka', { ids: [f.id] }).catch(() => {}), lama: 6000 })
    }
    const br = $('i', b),
      tx = $('span', b)
    v.ontimeupdate = () => {
      if (v.duration) {
        br.style.transform = `scaleX(${v.currentTime / v.duration})`
        tx.textContent = `${lamaVideo(v.currentTime)} / ${lamaVideo(v.duration)}`
      }
    }
    v.onplay = v.onpause = () => {
      $('[data-a=main]', b).innerHTML = ikon(v.paused ? 'putar' : 'jeda')
    }
    // Bersuara butuh sentuhan lebih dulu di sebagian mesin peramban, jadi mundur ke tanpa suara.
    v.play().catch(() => {
      if (v.muted) return
      v.muted = true
      this._suara()
      v.play().catch(() => {})
    })
  }
  _suara() {
    $('[data-a=suara]', this.e).innerHTML = ikon(this.sl0?.v?.muted ? 'bisu' : 'suara')
  }
  /** Potongan video di dalam foto bergerak, diputar sekali di atas fotonya. */
  _gerak() {
    const s = this.sl0
    if (!s?.f.gerak || s.mv) return
    const v = (s.mv = Object.assign(document.createElement('video'), { src: urlGerak(s.f), muted: !!S.bisu, playsInline: true, className: 'mv' }))
    const usai = () => {
      s.mv = null
      gerakkan(v, [{ opacity: 1 }, { opacity: 0 }], { lama: 260, tahan: 1 }).then(() => v.remove())
    }
    v.onended = usai
    v.onerror = () => {
      usai()
      pesan('Gerakannya tidak bisa diputar di komputer ini', { ik: 'gerak' })
    }
    s.gb.append(v)
    v.play().catch(usai)
  }
  _pose(s, r, rad = 0) {
    const sx = r.w / s.bw,
      sy = r.h / s.bh,
      k = Math.max(sx, sy)
    s.bk.style.transform = `translate3d(${r.x}px,${r.y}px,0) scale(${sx},${sy})`
    s.gb.style.transform = Math.abs(sx - sy) < 1e-4 ? '' : `scale(${k / sx},${k / sy})`
    // Nama di kotak wajah tetap seukuran walau fotonya diperbesar.
    if (this.wj) s.bk.style.setProperty('--z', 1 / k)
    s.bk.style.borderRadius = rad ? `${rad / sx}px / ${rad / sy}px` : ''
  }
  _kini() {
    // kotak foto aktif menurut zoom dan seret
    const p = this._pas(this.f),
      z = this.zg.n,
      d = this.dg.n,
      sd = 1 - Math.min(0.42, (Math.abs(d.y) / this.H) * 0.62),
      s = z.s * sd,
      w = p.w * s,
      h = p.h * s
    return { x: p.x + p.w / 2 - w / 2 + z.x + d.x + this.ox, y: p.y + p.h / 2 - h / 2 + z.y + d.y, w, h }
  }
  _atur() {
    if (this.hr || !this.f) return
    for (const [i, s] of this.sl) {
      if (i === this.i) this._pose(s, this._kini(), Math.min(18, Math.abs(this.dg.n.y) / 8))
      else {
        const p = this._pas(s.f),
          t = i - this.i
        this._pose(s, { ...p, x: p.x + this.ox + t * (this.W + SELA) })
      }
    }
    this.lt.style.opacity = jepit(1 - Math.abs(this.dg.n.y) / (this.H * 0.5), 0, 1)
  }

  // ---- buka dan tutup dari ubinnya
  _mulai() {
    const g = this.o.grid?.kotak(this.f.id, true),
      r0 = this.e.getBoundingClientRect(),
      t = this._pas(this.f)
    this.e.classList.add('masuk')
    if (!g) {
      this.e.classList.remove('masuk')
      this._atur()
      gerakkan(
        this.pt,
        [
          { opacity: 0, transform: 'scale(.94)' },
          { opacity: 1, transform: 'none' },
        ],
        { lama: 260 },
      )
      return
    }
    this.o.grid.sembunyikan(this.f.id)
    const s = this.sl0
    const a = { x: g.x - r0.left, y: g.y - r0.top, w: g.w, h: g.h, r: g.r, o: 0 }
    this.hr = pegas(
      a,
      n => {
        this._pose(s, n, n.r)
        this.lt.style.opacity = n.o
      },
      { k: 330, r: 0.86 },
    )
    this.hr.set(a)
    this.hr.ke(
      { ...t, r: 0, o: 1 },
      {
        selesai: ok => {
          if (!ok) return
          this.hr = null
          this.o.grid?.sembunyikan(null)
          this._atur()
        },
      },
    )
    requestAnimationFrame(() => this.e.classList.remove('masuk'))
  }
  tutup() {
    if (this.usai) {
      return
    }
    this.usai = 1
    const s = this.sl0
    s?.v?.pause()
    this.e.classList.add('keluar')
    this.og.berhenti()
    this.zg.berhenti()
    this.dg.berhenti()
    this.ar.berhenti()
    const now = this.hr ? { ...this.hr.n } : { ...this._kini(), r: Math.min(18, Math.abs(this.dg.n.y) / 8), o: +this.lt.style.opacity || 1 },
      v = this.hr ? { ...this.hr.v } : { x: this.dg.v.x || 0, y: this.dg.v.y || 0 }
    this.hr?.berhenti()
    const habis = () => {
      this.lepas.forEach(f => f())
      this.ro.disconnect()
      this.o.grid?.sembunyikan(null)
      this.e.remove()
      removeEventListener('keydown', this._kd, true)
      this.o.saatTutup?.(this)
    }
    const g = this.f && this.o.grid?.kotak(this.f.id, true),
      r0 = this.e.getBoundingClientRect()
    if (!g || !s) {
      this.hr = null
      gerakkan(this.e, [{ opacity: 1 }, { opacity: 0 }], { lama: 200, tahan: 1 }).then(habis)
      return
    }
    for (const [i, x] of this.sl) if (x !== s) x.e.remove()
    this.o.grid.sembunyikan(this.f.id)
    const H = (this.hr = pegas(
      now,
      n => {
        this._pose(s, n, n.r)
        this.lt.style.opacity = jepit(n.o, 0, 1)
      },
      { k: 340, r: 0.92 },
    ))
    H.set(now)
    this._habis = habis
    H.ke({ x: g.x - r0.left, y: g.y - r0.top, w: g.w, h: g.h, r: g.r, o: 0 }, { v, selesai: ok => ok && habis() })
  }
  _batalTutup() {
    // sentuh saat menutup: foto kembali membesar
    this.usai = 0
    this.e.classList.remove('keluar')
    this.dg.set({ x: 0, y: 0 })
    this.zg.set({ s: 1, x: 0, y: 0 })
    this.hr.ke(
      { ...this._pas(this.f), r: 0, o: 1 },
      {
        selesai: ok => {
          if (ok) {
            this.hr = null
            this.o.grid?.sembunyikan(null)
            for (const [i, x] of this.sl) if (!x.e.isConnected) this.sl.delete(i)
            this._susun()
            this._atur()
          }
        },
      },
    )
  }

  // ---- pindah foto
  pindah(d, v = 0) {
    const j = this.i + d
    if (!this.L[j]) {
      this.og.ke({ x: 0 }, { v: { x: v } })
      return false
    }
    this.i = j
    this.zg.set({ s: 1, x: 0, y: 0 })
    this._susun()
    this.og.set({ x: this.ox + d * (this.W + SELA) })
    this.og.ke({ x: 0 }, { v: { x: v } })
    this.pg.ke({ p: j })
    this._isi()
    this.o.grid?.kotak(this.f.id, true)
    return true
  }
  lompat(j) {
    if (j === this.i || !this.L[j]) return
    this.i = j
    this.og.set({ x: 0 })
    this.zg.set({ s: 1, x: 0, y: 0 })
    this._susun()
    this._atur()
    this._isi()
  }
  _segar() {
    if (this.usai) return
    const lama = this.f,
      id = lama?.id,
      i0 = this.i
    this.L = this.o.sumber ? this.o.sumber() : this.L.filter(f => D.peta.has(f.id))
    if (!this.L.length) {
      this.i = 0
      if (!this.usai) {
        this.usai = 1
        this.lepas.forEach(f => f())
        this.e.remove()
        removeEventListener('keydown', this._kd, true)
        this.o.grid?.sembunyikan(null)
        this.o.saatTutup?.(this)
      }
      return
    }
    const n = this.L.findIndex(f => f.id === id),
      hilang = n < 0
    this.i = hilang ? Math.min(this.i, this.L.length - 1) : n
    if (!hilang && this._bt === D.bentuk) {
      // Fotonya masih sama, jadi cukup nomornya yang disesuaikan. Video yang sedang berjalan tidak terputus.
      const sl = new Map()
      for (const [i, s] of this.sl)
        if (this.L[n + i - i0] === s.f) sl.set(n + i - i0, s)
        else s.e.remove()
      this.sl = sl
      this._susun()
      this.pg.set({ p: n })
      this._atur()
      this._pita(1)
      this._isi()
      return
    }
    this._bt = D.bentuk
    if (hilang) {
      const l = [...this.sl.values()].find(s => s.f.id === id)
      if (l) {
        const c = l.e
        for (const [i, s] of this.sl) if (s === l) this.sl.delete(i)
        c.style.zIndex = 3
        gerakkan(
          c,
          [
            { transform: 'none', opacity: 1 },
            { transform: `translateY(${this.H * 0.3}px) scale(.3)`, opacity: 0 },
          ],
          { lama: 320, tahan: 1 },
        ).then(() => c.remove())
      }
    }
    for (const s of this.sl.values()) s.e.remove()
    this.sl.clear()
    this._susun()
    this.pg.set({ p: this.i })
    this._atur()
    this._pita(1)
    this._isi()
    if (hilang && this.sl0)
      gerakkan(
        this.sl0.e,
        [
          { transform: 'scale(.9)', opacity: 0 },
          { transform: 'none', opacity: 1 },
        ],
        { lama: 340 },
      )
  }

  // ---- zoom
  _batas(z) {
    const p = this._pas(this.f),
      a = this.ar.n,
      W = this.W - a.r,
      H = this.H - a.t - a.b,
      mx = Math.max(0, (p.w * z.s - W) / 2),
      my = Math.max(0, (p.h * z.s - H) / 2)
    return { s: z.s, x: jepit(z.x, -mx, mx), y: jepit(z.y, -my, my) }
  }
  zoomKe(s, cx = this.W / 2, cy = this.H / 2) {
    const p = this._pas(this.f),
      z = this.zg.n,
      mx = p.x + p.w / 2,
      my = p.y + p.h / 2,
      k = s / z.s,
      n = s <= 1.01 ? { s: 1, x: 0, y: 0 } : this._batas({ s, x: cx - mx - (cx - mx - z.x) * k, y: cy - my - (cy - my - z.y) * k })
    this.zg.ke(n)
    if (s > 1.02) this._krom(false)
  }
  _acara() {
    const e = this.e,
      pt = this.pt,
      J = this.jari
    let mod = null,
      lj,
      x0,
      y0,
      z0,
      tk = 0,
      tx = 0,
      ty = 0,
      tt,
      cubit
    pt.addEventListener('pointerdown', ev => {
      if (ev.button) return
      if (this.usai && this.hr) {
        this._batalTutup()
        return
      }
      if (this.hr) return
      try {
        pt.setPointerCapture(ev.pointerId)
      } catch {}
      J.set(ev.pointerId, [ev.clientX, ev.clientY])
      lj = new Laju()
      lj.catat(ev.clientX, ev.clientY)
      if (J.size === 1) {
        x0 = ev.clientX
        y0 = ev.clientY
        mod = null
        this.og.berhenti()
        this.zg.berhenti()
        z0 = { ...this.zg.n }
        this._ox0 = this.ox
      }
      if (J.size === 2) {
        const [a, b] = [...J.values()]
        mod = 'cubit'
        z0 = { ...this.zg.n }
        cubit = { d: Math.hypot(a[0] - b[0], a[1] - b[1]), x: (a[0] + b[0]) / 2, y: (a[1] + b[1]) / 2 }
        this.dg.set({ x: 0, y: 0 })
        this.og.ke({ x: 0 })
      }
    })
    pt.addEventListener('pointermove', ev => {
      if (!J.has(ev.pointerId)) return
      J.set(ev.pointerId, [ev.clientX, ev.clientY])
      lj.catat(ev.clientX, ev.clientY)
      const dx = ev.clientX - x0,
        dy = ev.clientY - y0
      if (mod && mod !== 'geser' && ev.pointerType === 'mouse' && diLuar(ev)) {
        // Diseret keluar jendela: sistem yang meneruskan, sebagai file.
        J.clear()
        mod = null
        this.e.classList.remove('digeser')
        this.og.ke({ x: 0 })
        this.dg.ke({ x: 0, y: 0 })
        Aksi.seretKeluar([this.f])
        return
      }
      if (mod === 'cubit' && J.size >= 2) {
        const [a, b] = [...J.values()],
          r = e.getBoundingClientRect(),
          p = this._pas(this.f),
          mx = p.x + p.w / 2 + r.left,
          my = p.y + p.h / 2 + r.top,
          X = (a[0] + b[0]) / 2,
          Y = (a[1] + b[1]) / 2
        let s = (z0.s * Math.hypot(a[0] - b[0], a[1] - b[1])) / cubit.d
        s = s < 1 ? 1 - (1 - s) * 0.55 : s > 7 ? 7 + (s - 7) * 0.2 : s
        const k = s / z0.s
        this.zg.set({ s, x: X - mx - (cubit.x - mx - z0.x) * k, y: Y - my - (cubit.y - my - z0.y) * k })
        if (s > 1.05) this._krom(false)
        return
      }
      if (J.size > 1) return
      if (!mod) {
        if (Math.hypot(dx, dy) < 7) return
        mod = this.zg.n.s > 1.02 ? 'geser' : Math.abs(dx) > Math.abs(dy) ? 'pindah' : this.info && !lebar() ? 'info' : dy > 0 || lebar() ? 'tutup' : 'info'
        x0 = ev.clientX
        y0 = ev.clientY
        this._ib = this.ar.n.b
        this.e.classList.add('digeser')
        return
      }
      if (mod === 'geser') {
        const n = { s: z0.s, x: z0.x + dx, y: z0.y + dy },
          b = this._batas(n)
        this.zg.set({ s: n.s, x: b.x + karet(n.x - b.x, 160), y: b.y + karet(n.y - b.y, 160) })
      } else if (mod === 'pindah') {
        let x = this._ox0 + dx
        if ((x > 0 && !this.L[this.i - 1]) || (x < 0 && !this.L[this.i + 1])) x = karet(x, 200)
        this.og.set({ x })
      } else if (mod === 'tutup') {
        this.dg.set({ x: dx * 0.8, y: dy > 0 ? dy : karet(dy, 120) })
      } else if (mod === 'info') {
        const m = this.H * 0.54,
          b = jepit(this._ib - dy, 0, m * 1.08)
        this.ar.berhenti()
        this.ar.set({ b })
        this._infoPos(b / m)
      }
    })
    const usai = ev => {
      if (!J.delete(ev.pointerId)) return
      if (mod === 'cubit') {
        if (J.size) {
          const [q] = [...J.values()]
          x0 = q[0]
          y0 = q[1]
          z0 = { ...this.zg.n }
          mod = this.zg.n.s > 1.02 ? 'geser' : 'habis'
          return
        }
        this.zg.ke(this.zg.n.s < 1.05 ? { s: 1, x: 0, y: 0 } : this._batas({ ...this.zg.n, s: Math.min(6, this.zg.n.s) }))
        mod = null
        return
      }
      if (J.size) return
      this.e.classList.remove('digeser')
      const v = lj.v
      if (mod === 'geser') this.zg.ke(this._batas({ s: this.zg.n.s, x: this.zg.n.x + v.x * 0.22, y: this.zg.n.y + v.y * 0.22 }), { v: { x: v.x, y: v.y }, k: 160, r: 1 })
      else if (mod === 'habis') this.zg.ke({ s: 1, x: 0, y: 0 })
      else if (mod === 'pindah') {
        const d = v.x < -350 || (this.ox < -this.W * 0.38 && v.x < 200) ? 1 : v.x > 350 || (this.ox > this.W * 0.38 && v.x > -200) ? -1 : 0
        d ? this.pindah(d, v.x) : this.og.ke({ x: 0 }, { v: { x: v.x } })
      } else if (mod === 'tutup') {
        if (this.dg.n.y > this.H * 0.16 || v.y > 650) {
          this.dg.v = { x: v.x, y: v.y }
          this.tutup()
        } else this.dg.ke({ x: 0, y: 0 }, { v: { x: v.x, y: v.y } })
      } else if (mod === 'info') {
        const m = this.H * 0.54
        this.bukaInfo(v.y < -300 || (v.y < 300 && this.ar.n.b > m * 0.45))
      } else if (!mod && ev.type === 'pointerup') {
        // ketuk
        const n = performance.now()
        if (n - tk < 300 && Math.hypot(ev.clientX - tx, ev.clientY - ty) < 34) {
          clearTimeout(tt)
          tk = 0
          const r = e.getBoundingClientRect()
          this.zoomKe(this.zg.t.s > 1.05 ? 1 : 2.6, ev.clientX - r.left, ev.clientY - r.top)
        } else {
          tk = n
          tx = ev.clientX
          ty = ev.clientY
          tt = setTimeout(() => {
            if (this.zg.n.s <= 1.02 || !this.krom) this._krom(!this.krom)
          }, 240)
        }
      }
      mod = null
    }
    pt.addEventListener('pointerup', usai)
    pt.addEventListener('pointercancel', usai)
    e.addEventListener(
      'wheel',
      ev => {
        if (ev.target.closest('.p-info')) return
        ev.preventDefault()
        const r = e.getBoundingClientRect()
        if (ev.ctrlKey || this.zg.n.s > 1.02 || Math.abs(ev.deltaY) > Math.abs(ev.deltaX)) {
          const s = jepit(this.zg.t.s * Math.exp(-ev.deltaY * (ev.ctrlKey ? 0.012 : 0.0022)), 1, 7)
          this.zoomKe(s, ev.clientX - r.left, ev.clientY - r.top)
        } else if (Math.abs(ev.deltaX) > 12 && performance.now() - (this._wr || 0) > 420) {
          this._wr = performance.now()
          this.pindah(ev.deltaX > 0 ? 1 : -1)
        }
      },
      { passive: false },
    )
    e.addEventListener('click', ev => {
      const b = ev.target.closest('[data-a]')
      if (b) this._tombol(b.dataset.a, b)
      if (ev.target.closest('.p-nav.kiri')) this.pindah(-1)
      if (ev.target.closest('.p-nav.kanan')) this.pindah(1)
    })
    addEventListener(
      'keydown',
      (this._kd = ev => {
        if (ev.target.closest?.('input,textarea,select') || $('.lembar-l,.menu-l,.editor,.cerita')) return
        const k = ev.key,
          A = {
            ArrowRight: () => this.pindah(1),
            ArrowLeft: () => this.pindah(-1),
            Escape: () => Lapis.kembali(),
            ArrowDown: () => this.tutup(),
            f: () => this._tombol('fav'),
            F: () => this._tombol('fav'),
            i: () => this.bukaInfo(!this.info),
            w: () => this._tombol('wajah'),
            Delete: () => this._tombol('buang'),
            Backspace: () => this._tombol('buang'),
            e: () => this._tombol('edit'),
            b: () => this._tombol('album'),
            g: () => this._gerak(),
            m: () => this._tombol('suara'),
            '+': () => this.zoomKe(Math.min(7, this.zg.t.s * 1.6)),
            '=': () => this.zoomKe(Math.min(7, this.zg.t.s * 1.6)),
            '-': () => this.zoomKe(Math.max(1, this.zg.t.s / 1.6)),
            0: () => this.zoomKe(1),
            ' ': () => (this.sl0?.v ? this._tombol('main') : this._krom(!this.krom)),
          }[k]
        if (A && !ev.metaKey && !ev.ctrlKey) {
          ev.preventDefault()
          ev.stopImmediatePropagation()
          A()
        }
      }),
      true,
    )
    // pita foto bisa digosok
    const ps = $('.pita', e)
    let px = null,
      p0
    ps.addEventListener('pointerdown', ev => {
      px = ev.clientX
      p0 = this.pg.n.p
      this.pg.berhenti()
      this._pm = 0
      try {
        ps.setPointerCapture(ev.pointerId)
      } catch {}
    })
    ps.addEventListener('pointermove', ev => {
      if (px == null) return
      const d = ev.clientX - px
      if (Math.abs(d) > 4) this._pm = 1
      const p = jepit(p0 - d / 38, 0, this.L.length - 1)
      this.pg.set({ p })
      if (this._pm) this.lompat(Math.round(p))
    })
    const pu = ev => {
      if (px == null) return
      px = null
      if (!this._pm) {
        const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest?.('[data-p]')
        if (t) {
          const j = +t.dataset.p
          Math.abs(j - this.i) === 1 ? this.pindah(j - this.i) : this.lompat(j)
        }
      }
      this.pg.ke({ p: this.i })
    }
    ps.addEventListener('pointerup', pu)
    ps.addEventListener('pointercancel', pu)
    const vr = $('.p-vr', e)
    vr.addEventListener('pointerdown', ev => {
      const g = x => {
        const r = vr.getBoundingClientRect(),
          v = this.sl0?.v
        if (v?.duration) v.currentTime = jepit((x.clientX - r.left) / r.width, 0, 0.999) * v.duration
      }
      g(ev)
      const u = () => {
        removeEventListener('pointermove', g)
        removeEventListener('pointerup', u)
      }
      addEventListener('pointermove', g)
      addEventListener('pointerup', u)
    })
    // seret panel info di HP
    let iy = null,
      il
    this.ie.addEventListener('pointerdown', ev => {
      if (lebar() || ev.target.closest('input,textarea,button,a') || $('.p-info-i', this.ie).scrollTop > 2) return
      iy = ev.clientY
      il = new Laju()
    })
    this.ie.addEventListener('pointermove', ev => {
      if (iy == null) return
      il.catat(0, ev.clientY)
      const m = this.H * 0.54,
        d = ev.clientY - iy
      if (d < 0) return
      this.ar.berhenti()
      this.ar.set({ b: m - d })
      this._infoPos(1 - d / m)
    })
    const iu = () => {
      if (iy == null) return
      iy = null
      const v = il.v.y
      this.bukaInfo(!(v > 400 || this.ar.n.b < this.H * 0.36))
    }
    this.ie.addEventListener('pointerup', iu)
    this.ie.addEventListener('pointercancel', iu)
  }
  _krom(v) {
    if (this.krom === v) return
    this.krom = v
    this.e.classList.toggle('polos', !v)
    this._pad()
  }
  _infoPos(t) {
    this.ie.style.transform = `translateY(${(1 - t) * 100}%)`
  }
  bukaInfo(v) {
    this.info = v
    this.e.classList.toggle('berinfo', v)
    this.ie.style.transform = ''
    if (v) {
      this._krom(true)
      this.zg.ke({ s: 1, x: 0, y: 0 })
      this._isiInfo()
    }
    this._pad()
    this._isiTombol()
  }

  // ---- isi
  _pita(paksa) {
    const p = this.pg.n.p,
      t = 38,
      a = Math.max(0, Math.round(p) - 22),
      b = Math.min(this.L.length, Math.round(p) + 23),
      m = (this._pe ||= new Map())
    for (const [i, e] of m)
      if (i < a || i >= b || paksa) {
        e.remove()
        m.delete(i)
      }
    for (let i = a; i < b; i++) {
      let e = m.get(i)
      if (!e) {
        const f = this.L[i]
        e = document.createElement('i')
        e.dataset.p = i
        e.style.cssText = latar(f, 46, 54)
        this.pi.append(e)
        m.set(i, e)
      }
      const d = i - p,
        q = Math.max(0, 1 - Math.abs(d))
      e.style.transform = `translate(${d * t + Math.sign(d) * Math.min(1, Math.abs(d)) * 9}px,0) scale(${0.72 + 0.28 * q},${0.84 + 0.16 * q})`
      e.style.opacity = 0.55 + 0.45 * q
    }
  }
  _isi() {
    const f = this.f
    if (!f) return
    $('.p-jd b', this.e).textContent = T.hari(f.ts)
    $('.p-jd span', this.e).textContent = [T.jam(f.ts), namaTempat(f)].filter(Boolean).join(' · ')
    this._isiTombol()
    this._pita()
    if (this.info) this._isiInfo()
    $('.p-nav.kiri', this.e).disabled = !this.L[this.i - 1]
    $('.p-nav.kanan', this.e).disabled = !this.L[this.i + 1]
  }
  /** Kotak wajah mengikuti foto yang sedang dibuka. */
  _wajah() {
    const s = this.sl0
    const f = this.wajah && !this.f?.v && !this.f?.sph ? this.f : null
    if (this.wj?.f === f && this.wj?.e.isConnected) return
    this.wj?.hancur()
    this.wj = f && s ? new KotakWajah(f, s.gb, { lihat: id => (this.tutup(), this.o.pergi('orang', id)) }) : null
    this._atur()
  }
  _isiTombol() {
    this._wajah()
    const f = this.f,
      l = lebar(),
      b = (a, ik, n, on) =>
        `<button class="tb ${on ? 'on' : ''}" data-a="${a}" aria-label="${n}" title="${n}" ${on != null ? `aria-pressed="${!!on}"` : ''}>${on && a === 'fav' ? ikonIsi(ik) : ikon(ik)}${l ? '' : `<span>${n}</span>`}</button>`
    const sampah = f.sph,
      u = sampah
        ? [b('pulih', 'ulang', 'Kembalikan'), b('tuntas', 'buang', 'Hapus')]
        : [
            b('fav', 'hati', 'Favorit', f.fav),
            b('bagi', 'bagi', 'Simpan salinan'),
            ...(f.v ? [] : [b('edit', 'edit', 'Edit')]),
            ...(f.v ? [] : [b('wajah', 'wajah', 'Nama orang', !!this.wajah)]),
            b('info', 'info', 'Info', this.info),
            b('buang', 'buang', 'Buang'),
          ]
    const lain = [
      ...(f.gerak ? [b('gerak', 'gerak', 'Putar gerakannya')] : []),
      ...(sampah ? [] : [`<button class="tb" data-a="lain" aria-label="Pilihan lain" title="Pilihan lain">${ikon('titik')}</button>`]),
    ]
    const s = JSON.stringify([f.id, f.fav, l, this.info, !!sampah, !!this.wajah])
    if (s === this._st) return
    this._st = s
    $('.p-tb', this.e).innerHTML = (l ? u.join('') : '') + lain.join('')
    $('.p-ak', this.e).innerHTML = l ? '' : u.join('')
  }
  _tombol(a, b) {
    const f = this.f,
      L = [f]
    ;({
      tutup: () => this.tutup(),
      fav: () => {
        const v = Aksi.favorit(L, 1)
        const t = $('[data-a=fav]', this.e)
        if (v && t) {
          const k = buat(`<div class="mekar">${kawung()}</div>`)
          t.append(k)
          gerakkan(
            k,
            [
              { transform: 'scale(.2) rotate(-60deg)', opacity: 1 },
              { transform: 'scale(1.7) rotate(20deg)', opacity: 0 },
            ],
            { lama: 620, tahan: 1 },
          ).then(() => k.remove())
          gerakkan(t.firstElementChild, [{ transform: 'scale(.5)' }, { transform: 'scale(1.25)' }, { transform: 'none' }], { lama: 420 })
        }
      },
      bagi: () => Aksi.bagikan(L),
      edit: () => !f.v && this.o.edit(f, this),
      info: () => this.bukaInfo(!this.info),
      wajah: () => {
        if (f.v) return
        this.wajah = !this.wajah
        this._isiTombol()
      },
      tandai: () => {
        this.wajah = true
        this._isiTombol()
        this.wj?.tandai()
      },
      'ke-orang': () => {
        const id = +b.dataset.k
        this.tutup()
        this.o.pergi('orang', id)
      },
      buang: () => (f.sph ? Aksi.tuntas(L) : Aksi.buang(L)),
      pulih: () => Aksi.pulih(L),
      tuntas: () => Aksi.tuntas(L),
      album: () => Aksi.album(L),
      gerak: () => this._gerak(),
      suara: () => {
        aturSetelan({ bisu: !S.bisu })
        if (this.sl0?.v) this.sl0.v.muted = S.bisu
        this._suara()
      },
      main: () => {
        const v = this.sl0?.v
        v && (v.paused ? v.play().catch(() => {}) : v.pause())
      },
      lain: () => {
        const r = b.getBoundingClientRect()
        Aksi.menuFoto(r.right - 10, r.bottom + 6, L, {
          edit: x => this.o.edit(x, this),
          putar: () => this.o.putar(this.L, this.i),
          tambahan: f.v ? [] : [{ n: 'Tandai wajah', ik: 'wajah', fn: () => this._tombol('tandai') }],
        })
      },
      'ubah-tgl': () => Aksi.tanggal(L),
      'ubah-lok': () => Aksi.lokasi(L),
      peta: () => {
        const t = f
        this.tutup()
        this.o.pergi('peta', t)
      },
      folder: () => panggil('tunjukkan', { ids: [f.id] }).catch(e => pesan(e.message, { ik: 'info' })),
    })[a]?.()
    const o = b?.dataset.k
    if (a === 'ke-album') {
      this.tutup()
      this.o.pergi('album', +o)
    }
  }
  _isiInfo() {
    const f = this.f,
      w = $('.p-info-i', this.ie),
      r = f._r || {},
      al = D.album.filter(a => isiAlbum(a).includes(f)),
      s = w.scrollTop
    if (w.contains(document.activeElement) && document.activeElement.id === 'info-ket' && w.dataset.f === f.id) return
    w.dataset.f = f.id
    if (!f._r)
      rincian(f).then(
        r => {
          f._r = r
          f.c = r.keterangan || ''
          if (this.f === f && this.info) this._isiInfo()
        },
        () => {},
      )
    if (!f.v && f._wv !== D.orangVersi) {
      f._wv = D.orangVersi
      wajahDi(f).then(
        L => {
          f._w = L.filter(x => x.n)
          if (this.f === f && this.info) this._isiInfo()
        },
        () => {},
      )
    }
    const alat = [r.f && `f/${String(+r.f.toFixed(1)).replace('.', ',')}`, r.s, r.mm && `${Math.round(r.mm)} mm`, r.iso && `ISO ${r.iso}`]
    w.innerHTML = `<label class="info-ket"><span class="sr">Keterangan</span><textarea id="info-ket" rows="1" maxlength="500" placeholder="Tulis keterangan">${esc(f.c || '')}</textarea></label>
      <button class="info-b" data-a="ubah-tgl">${ikon('kalender')}<span><b>${esc(T.penuh(f.ts))}</b><small>Pukul ${T.jam(f.ts)}</small></span>${ikon('edit', 'kcl')}</button>
      <div class="info-b">${ikon(f.v ? 'video' : r.kamera ? 'kamera' : 'layar')}<span><b class="patah">${esc(r.nama || '')}</b><small>${[f.w > 4 && `${f.w} × ${f.h}`, f.v && lamaVideo(f.lama), r.besar && ukuran(r.besar)].filter(Boolean).join(' · ')}${r.kamera ? `<br>${esc(r.kamera)}` : ''}${alat.some(Boolean) ? `<br>${alat.filter(Boolean).join(' · ')}` : ''}</small></span></div>
      ${
        r.nas
          ? `<div class="info-b">${ikon('nas')}<span><b>${esc(D.nas?.nama || 'NAS')}</b><small class="patah">${esc(r.di_nas)}</small></span></div>`
          : `<button class="info-b" data-a="folder" title="Tunjukkan filenya">${ikon('folder')}<span><b>${esc(D.folder[f.fo]?.n || '')}</b><small class="patah">${esc(r.jalur || '')}${r.ada === false ? '<br>Disk atau foldernya sedang tidak tersambung' : ''}</small></span>${ikon('kanan', 'kcl')}</button>${r.di_nas ? `<div class="info-b">${ikon('nas')}<span><b>Juga ada di ${esc(D.nas?.nama || 'NAS')}</b><small class="patah">${esc(r.di_nas)}</small></span></div>` : ''}`
      }
      ${f._w?.length ? `<section><h3>Orang</h3><div class="chip-l">${f._w.map(x => `<button class="chip" data-a="ke-orang" data-k="${x.o}">${ikon('orang')}${esc(x.n)}</button>`).join('')}</div></section>` : ''}
      <section><h3>Tempat</h3>${f.lat != null ? `<button class="info-peta" data-a="peta" aria-label="Buka di peta"><canvas></canvas><i></i></button>` : ''}<button class="info-b rapat" data-a="ubah-lok">${ikon('tempat')}<span><b>${esc(namaTempat(f) || 'Belum ada lokasi')}</b><small>${f.tp ? esc(namaTempatPanjang(D.tempat.get(f.tp))) : f.lat != null ? 'Titik di peta' : 'Klik untuk memilih tempat'}</small></span>${ikon('edit', 'kcl')}</button></section>
      ${al.length ? `<section><h3>Ada di album</h3><div class="chip-l">${al.map(a => `<button class="chip" data-a="ke-album" data-k="${a.id}">${esc(a.n)}</button>`).join('')}</div></section>` : ''}`
    w.scrollTop = s
    const c = $('canvas', w)
    if (c) petaKecil(c, f.lat, f.lng)
    const t = $('#info-ket', w),
      tinggi = () => {
        t.style.height = 'auto'
        t.style.height = t.scrollHeight + 'px'
      }
    tinggi()
    t.oninput = tinggi
    t.onkeydown = e => {
      if (e.key === 'Enter' || e.key === 'Escape') {
        e.preventDefault()
        t.blur()
      }
    }
    t.onblur = () => {
      const v = t.value.trim()
      if (v !== (f.c || '')) {
        Aksi.keterangan(f, v)
      }
    }
  }
}
