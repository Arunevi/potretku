// Kerangka aplikasi: navigasi, tema, bilah pilihan, dan papan ketik.
import { D, diNas, S, muat, saat, lapor, esc, angka, sampulAlbum, aturSetelan } from './data.js'
import { panggil } from './api.js'
import { $, $$, buat, app, Lapis, pesan, mulaiSeret, urungkan } from './ui.js'
import { pegas, gerakkan, mode, tanpaGerak, tunggu } from './gerak.js'
import { ikon, kawung } from './ikon.js'
import { Pilih } from './pilih.js'
import { Aksi, petak } from './aksi.js'
import { Penampil } from './penampil.js'
import { editor } from './editor.js'
import { cerita } from './cerita.js'
import { layarOrang } from './orang.js'
import { layarFoto, layarTempat, layarAlbum, Halaman, pintasan } from './layar.js'
import { pantau, sambut, statusMesin, tambahFolder } from './sumber.js'
import { bannerPembaruan } from './pembaruan.js'

const TAB = [
  ['foto', 'foto', 'Foto', layarFoto],
  ['tempat', 'tempat', 'Tempat', layarTempat],
  ['orang', 'orang', 'Orang', layarOrang],
  ['album', 'album', 'Album', layarAlbum],
]
const SAMPING = [
  ['favorit', 'hati', 'Favorit'],
  ['video', 'video', 'Video'],
  ['arsip', 'arsip', 'Arsip'],
  ['terkunci', 'kunci', 'Terkunci'],
  ['sampah', 'buang', 'Sampah'],
]
const layar = {}
let tabKini = 'foto'
let tumpuk = []
let tl
let tp

// ---- tema
const gelapOs = matchMedia('(prefers-color-scheme: dark)')
let temaJendela = 'ikut'
export function terapTema() {
  const g = S.tema === 'gelap' || (S.tema === 'ikut' && gelapOs.matches)
  const r = document.documentElement
  const lama = r.dataset.tema + r.dataset.aksen
  mode.gerak = S.gerak
  if (lama !== (g ? 'gelap' : 'terang') + S.aksen && !tanpaGerak()) {
    r.classList.add('ganti-tema')
    setTimeout(() => r.classList.remove('ganti-tema'), 420)
  }
  r.dataset.tema = g ? 'gelap' : 'terang'
  r.dataset.aksen = S.aksen
  r.dataset.gerak = S.gerak
  if (temaJendela !== S.tema) panggil('tema_jendela', { tema: (temaJendela = S.tema) }).catch(() => {})
  setTimeout(() => lapor('tema'), 30)
}

// ---- navigasi bertumpuk
export const Nav = {
  get kini() {
    return tumpuk.at(-1) || layar[tabKini]
  },
  tab(k, diam) {
    const sama = k === tabKini && !tumpuk.length
    Pilih.kosong()
    if (sama && !diam) {
      const l = layar[k]
      if (l.grid) l.grid.keAtas()
      else $('.gulir', l.el)?.scrollTo({ top: 0, behavior: 'smooth' })
    }
    if (tumpuk.length) {
      const L = tumpuk
      tumpuk = []
      L.forEach((h, i) => {
        h.lepas()
        i === L.length - 1 && !diam ? gerakkan(h.el, [{ opacity: 1 }, { opacity: 0 }], { lama: 160, tahan: 1 }).then(() => buangHal(h)) : buangHal(h)
      })
      tl.style.transform = ''
      tl.classList.remove('bawah')
    }
    if (k !== tabKini || !layar[k]) {
      const i = TAB.findIndex(t => t[0] === tabKini),
        j = TAB.findIndex(t => t[0] === k),
        d = Math.sign(j - i) || 1,
        lama = layar[tabKini]
      if (!layar[k]) {
        layar[k] = TAB[j][3]()
        tl.append(layar[k].el)
      }
      const n = layar[k]
      tabKini = k
      n.el.hidden = false
      if (lama && lama !== n) {
        gerakkan(
          n.el,
          [
            { opacity: 0, transform: `translateX(${d * 26}px)` },
            { opacity: 1, transform: 'none' },
          ],
          { lama: 300 },
        )
        lama.el.hidden = true
      }
      n.masuk?.()
      n.grid?._ukur()
    }
    tandai()
  },
  ke(j, k, { dari } = {}) {
    if (j === 'peta') {
      Nav.tab('tempat', 1)
      return layar.tempat.ke(k)
    }
    if (j === 'foto' || ((j === 'tempat' || j === 'orang') && !k)) return Nav.tab(j)
    const s = tumpuk.at(-1)
    if (s && s.kunciH === kunciHal(j, k)) return
    const h = Halaman[j]?.(k)
    if (!h) return
    h.kunciH = kunciHal(j, k)
    h.j = j
    Pilih.kosong()
    tp.append(h.el)
    tumpuk.push(h)
    if (tumpuk.length > 8) {
      const x = tumpuk.shift()
      x.lepas()
      buangHal(x)
    }
    h.lepas = Lapis.dorong(() => Nav.balik())
    tandai()
    h.grid?._ukur()
    const bw = tumpuk.at(-2)?.el || tl,
      r = dari?.getBoundingClientRect?.(),
      sp = h.sampulEl
    if (r && sp && !tanpaGerak() && r.width) {
      // sampul terbang dari kartunya
      gerakkan(h.el, [{ opacity: 0 }, { opacity: 1 }], { lama: 240 })
      const t = sp.getBoundingClientRect(),
        a = app().getBoundingClientRect(),
        im = $('img', dari),
        g = buat('<div class="terbang"></div>')
      if (im) {
        const m = im.cloneNode()
        m.className = ''
        m.removeAttribute('loading')
        g.append(m)
      } else if (sp.firstElementChild) g.style.cssText = sp.firstElementChild.style.cssText
      $('#lapis-foto').append(g)
      sp.style.visibility = 'hidden'
      g.style.width = t.width + 'px'
      g.style.height = t.height + 'px'
      const ra = 20,
        rb = parseFloat(getComputedStyle(sp).borderRadius) || 0,
        p = pegas(
          { x: r.left - a.left, y: r.top - a.top, w: r.width / t.width, h: r.height / t.height, q: 0 },
          n => {
            g.style.transform = `translate(${n.x}px,${n.y}px) scale(${n.w},${n.h})`
            g.style.borderRadius = `${(ra + (rb - ra) * n.q) / n.w}px / ${(ra + (rb - ra) * n.q) / n.h}px`
            if (g.firstChild) {
              const k = Math.max(n.w, n.h)
              g.firstChild.style.transform = `scale(${k / n.w},${k / n.h})`
            }
          },
          { k: 260, r: 0.9 },
        )
      p.set(p.n)
      p.ke(
        { x: t.left - a.left, y: t.top - a.top, w: 1, h: 1, q: 1 },
        {
          selesai: () => {
            sp.style.visibility = ''
            g.remove()
          },
        },
      )
      bw.classList.add('bawah')
    } else {
      gerakkan(
        h.el,
        [
          { opacity: 0, transform: 'translateY(14px)' },
          { opacity: 1, transform: 'none' },
        ],
        { lama: 280 },
      )
      bw.classList.add('bawah')
    }
    h.tampil && setTimeout(h.tampil, 40)
  },
  balik() {
    const h = tumpuk.pop()
    if (!h) return false
    h.lepas()
    Pilih.kosong()
    const bw = tumpuk.at(-1)?.el || tl
    bw.classList.remove('bawah')
    h.el.style.pointerEvents = 'none'
    tandai()
    tumpuk.at(-1)?.grid?._ukur()
    if (!tumpuk.length) {
      layar[tabKini].masuk?.()
      layar[tabKini].grid?._ukur()
    }
    gerakkan(
      h.el,
      [
        { opacity: 1, transform: 'none' },
        { opacity: 0, transform: 'translateY(10px)' },
      ],
      { lama: 180, tahan: 1 },
    ).then(() => buangHal(h))
    return true
  },
}
const buangHal = h => {
  h.tutup?.()
  h.el.remove()
}
/** Halaman yang sama tidak ditumpuk dua kali. */
const kunciHal = (j, k) => `${j}:${k == null ? '' : typeof k === 'object' ? k.n || k.dari : k}`
function tandai() {
  const h = tumpuk.at(-1)
  const k = h ? h.kunciH : tabKini
  const diSamping = h && $(`.samping [data-nav="${CSS.escape(k)}"]`)
  $$('[data-nav]').forEach(b => {
    const on = b.dataset.nav === k || (!diSamping && b.dataset.nav === tabKini)
    b.classList.toggle('on', on)
    on ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current')
  })
}

// ---- foto
let pen = null
export function bukaFoto(L, i, { grid, sumber, rect } = {}) {
  if (pen) return
  const g =
    grid ||
    (rect && {
      kotak: id => {
        const r = rect(id)
        return r?.width ? { x: r.left, y: r.top, w: r.width, h: r.height, r: 12 } : null
      },
      sembunyikan() {},
    })
  pen = new Penampil({
    L,
    i,
    sumber,
    grid: g,
    edit: bukaEditor,
    putar: (L, i) =>
      cerita(L, {
        judul: 'Putar otomatis',
        mulai: i,
        saatTutup: f => {
          const j = pen?.L.findIndex(x => x.id === f?.id)
          if (j >= 0) pen.lompat(j)
        },
      }),
    saatTutup: () => {
      pen = null
    },
    pergi: (j, k) => setTimeout(() => Nav.ke(j, k), 60),
  })
}
export const bukaEditor = f =>
  f.v || f.gif
    ? pesan(f.v ? 'Video belum bisa diedit' : 'GIF belum bisa diedit', { ik: 'edit' })
    : editor(f, {
        lihat: g => {
          if (!g) return
          if (pen) {
            const j = pen.L.indexOf(g)
            if (j >= 0) return pen.lompat(j)
          }
          const G = layar.foto.grid
          const i = G.L.indexOf(g)
          if (i >= 0) bukaFoto(G.L, i, { grid: G, sumber: G.o.isi })
        },
      })
export function menuFoto(e, f, g, x = {}) {
  const L = Pilih.punya(f.id) && Pilih.isi.size > 1 ? Pilih.foto() : [f]
  Aksi.menuFoto(e.clientX, e.clientY, L, {
    buka: () => bukaFoto(g.L, g.L.indexOf(f), { grid: g, sumber: g.o.isi }),
    edit: bukaEditor,
    putar: f => cerita(g.L, { judul: 'Putar otomatis', mulai: g.L.indexOf(f) }),
    album: x.album,
    tambahan: x.tambahan?.(L),
  })
}
export const seretFoto = (e, L, k) => {
  // File dari NAS diambil sejak mulai diseret, supaya sudah siap saat keluar dari jendela.
  const jauh = L.filter(diNas)
  if (jauh.length && jauh.length <= 20) panggil('nas_ambil', { ids: jauh.map(f => f.id) }).catch(() => {})
  mulaiSeret(e, L, k, { jatuh: (id, L) => Aksi.keAlbum(id, L), keluar: L => Aksi.seretKeluar(L) })
}

// ---- bilah saat memilih
function bilahPilih() {
  const e = buat(
      `<div class="bilah" role="toolbar" aria-label="Foto terpilih" inert><button class="tb" data-b="batal" aria-label="Batal memilih">${ikon('tutup')}</button><b class="bl-n"><span>0</span></b><div class="bl-k"></div></div>`,
    ),
    k = $('.bl-k', e),
    n = $('.bl-n', e)
  app().append(e)
  let ada = false,
    st = ''
  const pg = pegas(
    { y: 120 },
    v => {
      e.style.transform = `translate(-50%,${v.y}px)`
      e.style.visibility = v.y > 118 ? 'hidden' : ''
    },
    { k: 380, r: 0.8 },
  )
  pg.set({ y: 120 })
  const isi = () => {
    const v = Pilih.ada
    if (v !== ada) {
      ada = v
      e.inert = !v
      app().classList.toggle('memilih', v)
      pg.ke({ y: v ? 0 : 120 })
    }
    if (!v) return
    const L = Pilih.foto(),
      s = L[0]?.sph
    if (n.dataset.v !== String(L.length)) {
      const naik = L.length > +(n.dataset.v || 0)
      n.dataset.v = L.length
      n.innerHTML = `<span>${angka(L.length)}</span>`
      gerakkan(
        n.firstChild,
        [
          { transform: `translateY(${naik ? 12 : -12}px)`, opacity: 0 },
          { transform: 'none', opacity: 1 },
        ],
        { lama: 200 },
      )
    }
    const B = s
        ? [
            ['pulih', 'ulang', 'Kembalikan'],
            ['tuntas', 'buang', 'Hapus'],
          ]
        : [
            ['fav', 'hati', L.length && L.every(f => f.fav) ? 'Lepas' : 'Favorit'],
            ['album', 'album', 'Album'],
            ['bagi', 'bagi', 'Salinan'],
            ['buang', 'buang', 'Buang'],
            ['lain', 'titik', 'Lainnya'],
          ],
      q = JSON.stringify([B, !L.length])
    if (q !== st) {
      st = q
      k.innerHTML = B.map(([a, i, t]) => `<button data-b="${a}" ${L.length ? '' : 'disabled'}>${ikon(i)}<span>${t}</span></button>`).join('')
    }
  }
  Pilih.saat(isi)
  saat('foto', () => {
    Pilih.isi.forEach(i => {
      if (!D.peta.has(i)) Pilih.isi.delete(i)
    })
    isi()
  })
  e.onclick = v => {
    const b = v.target.closest('[data-b]')
    if (!b) return
    const a = b.dataset.b,
      L = Pilih.foto()
    if (a === 'batal') return Pilih.kosong()
    if (!L.length) return
    if (a === 'lain') {
      const r = b.getBoundingClientRect()
      return Aksi.menuFoto(r.right, r.top - 6, L, { edit: bukaEditor, album: Nav.kini.album, tambahan: Nav.kini.tambahan?.(L) })
    }
    if (a === 'fav') {
      Aksi.favorit(L)
      return Pilih.kosong()
    }
    if (a === 'album') return Aksi.album(L)
    if (a === 'bagi') return Aksi.bagikan(L)
    Pilih.kosong()
    if (a === 'buang') Aksi.buang(L)
    if (a === 'pulih') Aksi.pulih(L)
    if (a === 'tuntas') Aksi.tuntas(L)
  }
}

// ---- samping
function samping() {
  const e = buat(
    `<aside class="samping"><button class="merek-s" data-nav-k="foto" aria-label="Potretku, ke Foto">${kawung()}<b>Potretku</b></button><nav aria-label="Menu utama"><div>${TAB.map(([k, i, n]) => `<button data-nav="${k}" title="${n}">${ikon(i)}<span>${n}</span></button>`).join('')}</div><div>${SAMPING.map(([k, i, n]) => `<button data-nav="${k}:" title="${n}" ${{ favorit: 'data-jatuh="fav"', arsip: 'data-jatuh="arsip"', sampah: 'data-jatuh="sampah"' }[k] || ''}>${ikon(i)}<span>${n}</span></button>`).join('')}</div><h2>Album</h2><div class="s-al"></div></nav><div class="s-bw"><button class="s-sync" data-pergi="pengaturan"><svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="17"/><circle class="maju" cx="20" cy="20" r="17" pathLength="100"/></svg>${ikon('folder')}<span><b></b><small></small></span></button><div class="s-tb"><button data-nav="pengaturan:" title="Pengaturan">${ikon('atur')}<span>Pengaturan</span></button></div></div></aside>`,
  )
  const al = $('.s-al', e)
  let html = ''
  const isi = () => {
    const h =
      D.album
        .map(
          a =>
            `<button data-nav="album:${a.id}" ${a.ids ? `data-jatuh="${a.id}"` : ''} title="${esc(a.n)}">${petak(sampulAlbum(a), 30)}<span>${esc(a.n)}</span></button>`,
        )
        .join('') || '<p class="s-ko">Album yang kamu buat muncul di sini.</p>'
    if (h === html) return
    al.innerHTML = html = h
    tandai()
  }
  isi()
  saat('album', isi)
  saat('foto', isi)
  saat('lembar', isi)
  statusMesin($('.s-sync', e))
  bannerPembaruan($('.s-bw', e))
  e.addEventListener('click', v => {
    if (v.target.closest('[data-nav-k]')) return Nav.tab('foto')
    const b = v.target.closest('[data-nav]')
    if (!b) return
    const [j, k] = b.dataset.nav.split(':')
    if (k == null) return Nav.tab(j)
    if (tumpuk.at(-1)?.kunciH === b.dataset.nav) return
    const L = tumpuk
    tumpuk = []
    L.forEach(h => {
      h.lepas()
      buangHal(h)
    })
    tl.classList.remove('bawah')
    Nav.ke(j, k ? +k : undefined)
  })
  return e
}
function ukur() {
  const a = app()
  const rel = a.clientWidth < 1080
  if (a.classList.contains('rel') === rel) return
  a.classList.toggle('rel', rel)
  requestAnimationFrame(tandai)
}

// ---- papan ketik
function kunci(e) {
  const k = e.key
  const tulis = e.target.closest?.('input:not([type=range],[type=checkbox],[type=radio]),textarea,select')
  if (tulis && k !== 'Escape') return
  if (pen && (e.ctrlKey || e.metaKey) && !$('.lembar-l,.menu-l,.editor')) {
    const A = { z: urungkan, c: () => Aksi.papan([pen.f]) }[k.toLowerCase()]
    if (!A) return
    e.preventDefault()
    return A()
  }
  if ($('.lembar-l,.menu-l') || pen) {
    if (k === 'Escape') {
      e.preventDefault()
      Lapis.kembali()
    }
    return
  }
  const h = Nav.kini
  const g = h.grid
  const L = Pilih.isi.size ? Pilih.foto() : g?.fotoFokus ? [g.fotoFokus] : []
  if (k === 'Escape') {
    e.preventDefault()
    if (Pilih.ada) Pilih.kosong()
    else if (!Lapis.kembali() && g) {
      g.fokus = -1
      g.versi++
      g._gambar(1)
    }
    return
  }
  const huruf = k.length === 1 ? k.toLowerCase() : k
  if (e.ctrlKey || e.metaKey) {
    const A = {
      a: () =>
        g &&
        Pilih.set(
          g.L.map(f => f.id),
          true,
        ),
      k: () => Nav.ke('cari'),
      f: () => Nav.ke('cari'),
      z: urungkan,
      c: () => L.length && Aksi.papan(L),
      ',': () => Nav.ke('pengaturan'),
    }[huruf]
    if (!A) return
    e.preventDefault()
    return A()
  }
  if (e.altKey) return
  if (h.kunci?.(e)) return e.preventDefault()
  const buang = () => {
    if (!L.length) return
    Pilih.kosong()
    L[0].sph ? Aksi.tuntas(L) : Aksi.buang(L)
  }
  const A = {
    '/': () => Nav.ke('cari'),
    '?': pintasan,
    1: () => Nav.tab('foto'),
    2: () => Nav.tab('tempat'),
    3: () => Nav.tab('orang'),
    4: () => Nav.tab('album'),
    t: () => Nav.kini === layar.foto && layar.foto.lompat(),
    '+': () => g?.ubahPadat(g.padat + 1),
    '=': () => g?.ubahPadat(g.padat + 1),
    '-': () => g?.ubahPadat(g.padat - 1),
    f: () => L.length && Aksi.favorit(L),
    b: () => L.length && Aksi.album(L),
    e: () => L.length === 1 && bukaEditor(L[0]),
    s: () => L.length && Aksi.bagikan(L),
    Delete: buang,
    Backspace: buang,
  }[huruf]
  if (A) {
    e.preventDefault()
    A()
  }
}

/** Dipanggil jendelanya: folder ditarik dari Finder atau Explorer, dan pilihan di menu atas. */
const Jendela = {
  tarik: ya => app().classList.toggle('dijatuhi', ya),
  jatuh(L) {
    app().classList.remove('dijatuhi')
    L.forEach(a => tambahFolder(a))
  },
  pengaturan: () => Nav.ke('pengaturan'),
}

async function mulai() {
  const m = $('.muat')
  try {
    const [v] = await Promise.all([panggil('versi'), muat()])
    D.aplikasi = v.versi
    D.sistem = v.sistem
  } catch {
    $('p', m).textContent = 'Daftar foto gagal dibuka. Tutup lalu buka lagi Potretku.'
    return
  }
  terapTema()
  gelapOs.addEventListener('change', terapTema)
  const a = app()
  a.classList.add('lebar')
  a.dataset.sistem = D.sistem
  ukur()
  tl = $('.tab-l')
  tp = $('.tumpuk')
  $('.utama').before(samping())
  layar.foto = layarFoto()
  tl.append(layar.foto.el)
  layar.foto.grid._ukur()
  bilahPilih()
  tandai()
  sambut($('.utama'))
  a.addEventListener('click', v => {
    const p = v.target.closest('[data-pergi]')
    if (p) Nav.ke(p.dataset.pergi)
    if (v.target.closest('[data-balik]')) Nav.balik()
  })
  new ResizeObserver(ukur).observe(a)
  addEventListener('keydown', kunci)
  addEventListener('contextmenu', e => !e.target.closest('input,textarea') && e.preventDefault())
  addEventListener('dragover', e => e.preventDefault())
  addEventListener('drop', e => e.preventDefault())
  const lihat = pantau()
  // Perubahan yang gagal disimpan langsung diluruskan dari data di mesin.
  saat('galat', lihat)
  self.POTRETKU = {
    D,
    S,
    Nav,
    Pilih,
    Aksi,
    Jendela,
    layar,
    saat,
    get pen() {
      return pen
    },
  }
  await tunggu(tanpaGerak() ? 0 : 300)
  m.classList.add('buka')
  setTimeout(() => m.remove(), 900)
  if (!S.pandu && (D.sumber.length || D.nas))
    setTimeout(() => {
      if (pen || tumpuk.length || $('.lembar-l')) return
      pesan('Tekan ? untuk melihat semua pintasan', { ik: 'keyboard', lama: 6000 })
      aturSetelan({ pandu: 1 })
    }, 3200)
}
mulai()
