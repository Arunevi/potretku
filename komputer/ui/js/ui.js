// Potongan antarmuka bersama: pesan singkat, lembar bawah, menu, dialog, dan seret-lepas.
import { esc, latar } from './data.js'
import { pegas, gerakkan, jepit, Laju, tanpaGerak } from './gerak.js'
import { ikon } from './ikon.js'
export const $ = (s, a = document) => a.querySelector(s),
  $$ = (s, a = document) => [...a.querySelectorAll(s)]
export const buat = html => {
  const t = document.createElement('template')
  t.innerHTML = html.trim()
  return t.content.firstElementChild
}
export const app = () => $('#app')
export const lebar = () => app().classList.contains('lebar')
export const tunda = (f, ms) => {
  let t
  return (...a) => {
    clearTimeout(t)
    t = setTimeout(() => f(...a), ms)
  }
}
export const diLuar = e => e.clientX <= 0 || e.clientY <= 0 || e.clientX >= innerWidth - 1 || e.clientY >= innerHeight - 1
const kotakApp = () => app().getBoundingClientRect()

// ---- tumpukan lapisan: tombol Kembali dan Escape menutup yang paling atas
const tumpuk = []
export const Lapis = {
  dorong(tutup) {
    const o = { tutup }
    tumpuk.push(o)
    return () => {
      const i = tumpuk.indexOf(o)
      if (i >= 0) tumpuk.splice(i, 1)
    }
  },
  kembali() {
    const o = tumpuk.at(-1)
    if (!o) return false
    o.tutup()
    return true
  },
  get ada() {
    return tumpuk.length > 0
  },
}

// ---- pesan
let pesanEl, pesanT, urung
/** Ctrl Z menjalankan Urungkan terakhir, juga setelah pesannya hilang. */
export const urungkan = () => {
  const f = urung
  urung = null
  f?.()
  return !!f
}
export function pesan(teks, { aksi, fn, lama = 3800, ik } = {}) {
  clearTimeout(pesanT)
  pesanEl?.remove()
  const e = (pesanEl = buat(`<div class="pesan" role="status">${ik ? ikon(ik) : ''}<span>${esc(teks)}</span>${aksi ? `<button>${esc(aksi)}</button>` : ''}</div>`))
  $('#lapis').append(e)
  const pg = pegas(
    { y: 70, s: 0.9 },
    n => {
      e.style.transform = `translate(-50%,${n.y}px) scale(${n.s})`
      e.style.opacity = jepit(1 - n.y / 60, 0, 1)
    },
    { k: 420, r: 0.78 },
  )
  pg.set({ y: 70, s: 0.9 })
  pg.ke({ y: 0, s: 1 })
  const tutup = () => {
    if (pesanEl === e) pesanEl = null
    pg.ke({ y: 70, s: 0.94 }, { k: 500, r: 1, selesai: () => e.remove() })
  }
  if (aksi === 'Urungkan') urung = () => (pesanEl === e ? $('button', e).click() : fn())
  if (aksi)
    $('button', e).onclick = () => {
      clearTimeout(pesanT)
      if (aksi === 'Urungkan') urung = null
      fn()
      tutup()
    }
  pesanT = setTimeout(tutup, aksi ? 5600 : lama)
  return tutup
}

// ---- lembar bawah di HP, panel tengah di komputer
export function lembar(isi, { judul, kelas = '', tutupSaat, tinggi } = {}) {
  const e = buat(
    `<div class="lembar-l ${kelas}"><div class="tirai"></div><section class="lembar" role="dialog" aria-modal="true" aria-label="${esc(judul || 'Pilihan')}"><div class="pegang" aria-hidden="true"></div>${judul ? `<header><h2>${esc(judul)}</h2><button class="tb" data-tutup aria-label="Tutup">${ikon('tutup')}</button></header>` : ''}<div class="lembar-i"></div></section></div>`,
  )
  const l = $('.lembar', e),
    i = $('.lembar-i', e),
    tr = $('.tirai', e)
  typeof isi === 'string' ? (i.innerHTML = isi) : i.append(isi)
  if (tinggi) l.style.height = tinggi
  $('#lapis').append(e)
  const luas = lebar(),
    H = luas ? 40 : l.offsetHeight + 20,
    dulu = document.activeElement
  const pg = pegas(
    { y: H, o: 0 },
    n => {
      l.style.transform = luas ? `translateY(${n.y * 0.6}px) scale(${1 - (n.y / H) * 0.05})` : `translateY(${Math.max(-8, n.y)}px)`
      if (luas) l.style.opacity = n.o
      tr.style.opacity = luas ? n.o : jepit(1 - n.y / H, 0, 1)
    },
    { k: luas ? 520 : 340, r: luas ? 0.9 : 0.92 },
  )
  pg.set({ y: H, o: 0 })
  pg.ke({ y: 0, o: 1 })
  let sudah
  const tutup = h => {
    if (sudah) return
    sudah = 1
    lepas()
    e.style.pointerEvents = 'none'
    tutupSaat?.(h)
    pg.ke({ y: H, o: 0 }, { k: 480, r: 1, selesai: () => e.remove() })
    try {
      dulu?.focus?.({ preventScroll: true })
    } catch {}
  }
  const lepas = Lapis.dorong(tutup)
  tr.onclick = () => tutup()
  e.addEventListener('click', x => {
    if (x.target.closest('[data-tutup]')) tutup()
  })
  // seret turun untuk menutup
  if (!luas) {
    let y0 = null,
      lj
    const pd = x => {
      if (x.target.closest('input,textarea,.slid,.tanpa-seret')) return
      const g = x.target.closest('.lembar-i')
      if (g && (g.scrollTop > 0 || x.target.closest('.gulir'))) return
      y0 = x.clientY
      lj = new Laju()
    }
    const pm = x => {
      if (y0 == null) return
      const d = x.clientY - y0
      lj.catat(0, x.clientY)
      if (d > 4 || pg.n.y > 1) {
        pg.berhenti()
        pg.set({ y: Math.max(-6, d) })
      }
    }
    const pu = () => {
      if (y0 == null) return
      y0 = null
      const v = lj.v.y
      if (pg.n.y > H * 0.33 || v > 700) tutup()
      else pg.ke({ y: 0 }, { v: { y: v } })
    }
    l.addEventListener('pointerdown', pd)
    l.addEventListener('pointermove', pm)
    l.addEventListener('pointerup', pu)
    l.addEventListener('pointercancel', pu)
  }
  setTimeout(() => {
    const f = $('[autofocus]', e)
    if (f) f.focus({ preventScroll: true })
    else if (luas) (l.setAttribute('tabindex', '-1'), l.focus({ preventScroll: true }))
  }, 60)
  return { el: e, isi: i, tutup }
}

// ---- menu kecil di dekat titik
export function menu(x, y, butir, { ke = 'bawah' } = {}) {
  const r = kotakApp(),
    e = buat(
      `<div class="menu-l"><div class="menu" role="menu">${butir.map((b, i) => (b === '-' ? '<hr>' : `<button role="menuitem" data-i="${i}" class="${b.bahaya ? 'bahaya' : ''}">${b.ik ? ikon(b.ik) : ''}<span>${esc(b.n)}</span>${b.kunci ? `<kbd>${esc(b.kunci)}</kbd>` : b.pilih ? ikon('cek') : ''}</button>`)).join('')}</div></div>`,
    )
  $('#lapis').append(e)
  const m = e.firstChild,
    w = m.offsetWidth,
    h = m.offsetHeight
  x -= r.left
  y -= r.top
  const X = jepit(x, 10, r.width - w - 10),
    Y = y + h > r.height - 10 ? Math.max(10, y - h - (ke === 'bawah' ? 8 : 0)) : y
  m.style.left = X + 'px'
  m.style.top = Y + 'px'
  m.style.transformOrigin = `${x - X}px ${Y < y ? h : 0}px`
  gerakkan(
    m,
    [
      { opacity: 0, transform: 'scale(.86)' },
      { opacity: 1, transform: 'none' },
    ],
    { lama: 200, kurva: 'cubic-bezier(.2,1.2,.3,1)' },
  )
  const lepas = Lapis.dorong(() => tutup())
  let sudah
  const tutup = () => {
    if (sudah) return
    sudah = 1
    lepas()
    e.style.pointerEvents = 'none'
    gerakkan(m, [{ opacity: 1 }, { opacity: 0, transform: 'scale(.95)' }], { lama: 120, tahan: 1 }).then(() => e.remove())
  }
  e.addEventListener('pointerdown', v => {
    if (!v.target.closest('.menu')) tutup()
  })
  e.addEventListener('contextmenu', v => v.preventDefault())
  e.onclick = v => {
    const b = v.target.closest('[data-i]')
    if (b) {
      tutup()
      butir[b.dataset.i].fn()
    }
  }
  setTimeout(() => $('button', m)?.focus({ preventScroll: true }), 30)
  m.onkeydown = v => {
    const L = $$('button', m),
      i = L.indexOf(document.activeElement)
    if (v.key === 'ArrowDown' || v.key === 'ArrowUp') {
      v.preventDefault()
      v.stopPropagation()
      L[(i + (v.key === 'ArrowDown' ? 1 : -1) + L.length) % L.length].focus()
    }
  }
  return tutup
}
export const menuDi = (el, butir) => {
  const r = el.getBoundingClientRect()
  return menu(r.right - 8, r.bottom + 6, butir)
}

export function tanya({ judul, teks, ya = 'Lanjut', bahaya, isian, nilai = '', tempat = '' }) {
  return new Promise(ok => {
    let h = null
    const L = lembar(
      `<div class="tanya">${teks ? `<p>${esc(teks)}</p>` : ''}${isian ? `<label class="isian"><span>${esc(isian)}</span><input id="tanya-isi" autofocus value="${esc(nilai)}" placeholder="${esc(tempat)}" maxlength="60" autocomplete="off"></label>` : ''}<div class="tombol2"><button class="tl" data-tutup>Batal</button><button class="tu ${bahaya ? 'bahaya' : ''}" data-ya>${esc(ya)}</button></div></div>`,
      { judul, kelas: 'kecil', tutupSaat: () => ok(h) },
    )
    const inp = $('input', L.el),
      kirim = () => {
        const v = inp ? inp.value.trim() : true
        if (!v) {
          inp.focus()
          return gerakkan(inp, [{ transform: 'translateX(0)' }, { transform: 'translateX(-7px)' }, { transform: 'translateX(6px)' }, { transform: 'none' }], {
            lama: 260,
          })
        }
        h = v
        L.tutup()
      }
    $('[data-ya]', L.el).onclick = kirim
    if (inp) {
      inp.onkeydown = e => {
        if (e.key === 'Enter') kirim()
      }
      setTimeout(() => inp.select(), 80)
    }
  })
}

// ---- pengatur geser
export function slid({ id, min, maks, nilai, langkah = 1, nama, fmt = v => v, ubah, tengah }) {
  const e = buat(
    `<div class="slid ${tengah ? 'tengah' : ''}"><label for="${id}">${esc(nama)}</label><output for="${id}">${fmt(nilai)}</output><input type="range" id="${id}" min="${min}" max="${maks}" step="${langkah}" value="${nilai}"></div>`,
  )
  const i = $('input', e),
    o = $('output', e),
    isi = () => {
      const t = ((i.value - min) / (maks - min)) * 100
      i.style.setProperty('--t', t + '%')
      if (tengah) {
        i.style.setProperty('--a', Math.min(50, t) + '%')
        i.style.setProperty('--b', Math.max(50, t) + '%')
      }
      o.textContent = fmt(+i.value)
    }
  isi()
  i.oninput = () => {
    isi()
    ubah(+i.value)
  }
  e.set = v => {
    i.value = v
    isi()
  }
  if (tengah)
    i.ondblclick = () => {
      e.set(0)
      ubah(0)
    }
  return e
}
export const saklar = (id, nama, ket, ya) =>
  `<label class="saklar" for="${id}"><span><b>${esc(nama)}</b>${ket ? `<small>${esc(ket)}</small>` : ''}</span><input type="checkbox" role="switch" id="${id}" ${ya ? 'checked' : ''}><i></i></label>`
export const pilihan = (id, nama, butir, nilai) =>
  `<fieldset class="ruas" id="${id}"><legend>${esc(nama)}</legend><div>${butir.map(([k, n]) => `<label><input type="radio" name="${id}" value="${k}" ${k === nilai ? 'checked' : ''}><span>${esc(n)}</span></label>`).join('')}</div></fieldset>`

// ---- seret foto ke album (komputer)
export function mulaiSeret(e, L, kotak, { jatuh, keluar }) {
  const r = kotakApp(),
    g = buat(
      `<div class="hantu">${L.slice(0, 3)
        .reverse()
        .map((f, i, a) => `<i style='${latar(f, 92, 92)};rotate:${(a.length - 1 - i) * 7}deg'></i>`)
        .join('')}${L.length > 1 ? `<b>${L.length}</b>` : ''}</div>`,
    )
  $('#lapis').append(g)
  app().classList.add('menyeret')
  let di = null
  const pg = pegas(
    { x: kotak ? kotak.x - r.left : e.clientX - r.left, y: kotak ? kotak.y - r.top : e.clientY - r.top, s: 1.5 },
    n => (g.style.transform = `translate(${n.x}px,${n.y}px) scale(${n.s})`),
    { k: 700, r: 0.82 },
  )
  pg.set(pg.n)
  const ke = v => pg.ke({ x: v.clientX - r.left - 30, y: v.clientY - r.top - 24, s: 1 })
  ke(e)
  const pm = v => {
    if (diLuar(v)) {
      // Lewat dari tepi jendela, seretannya diteruskan sistem sebagai file.
      lepas()
      di?.classList.remove('siap')
      g.remove()
      return keluar(L)
    }
    ke(v)
    const t = document.elementFromPoint(v.clientX, v.clientY)?.closest?.('[data-jatuh]')
    if (t !== di) {
      di?.classList.remove('siap')
      di = t
      di?.classList.add('siap')
    }
  }
  const lepas = () => {
    removeEventListener('pointermove', pm)
    removeEventListener('pointerup', pu)
    app().classList.remove('menyeret')
  }
  const pu = () => {
    lepas()
    if (di) {
      const q = di.getBoundingClientRect()
      di.classList.remove('siap')
      pg.ke({ x: q.left - r.left + 6, y: q.top - r.top - 20, s: 0.2 }, { k: 500, selesai: () => g.remove() })
      gerakkan(di, [{ transform: 'scale(1)' }, { transform: 'scale(1.05)' }, { transform: 'none' }], { lama: 320 })
      jatuh(di.dataset.jatuh, L)
    } else gerakkan(g, [{ opacity: 1 }, { opacity: 0 }], { lama: 160, tahan: 1 }).then(() => g.remove())
  }
  addEventListener('pointermove', pm)
  addEventListener('pointerup', pu)
}
// angka dan bulan yang berputar saat berubah
export function gulirTeks(el, teks, arah = 1) {
  if (el.dataset.t === teks) return
  el.dataset.t = teks
  const l = el.lastElementChild,
    n = document.createElement('span')
  n.textContent = teks
  el.append(n)
  if (!l || tanpaGerak()) {
    l?.remove()
    return
  }
  while (el.children.length > 2) el.firstElementChild.remove()
  const d = arah > 0 ? 1 : -1
  gerakkan(
    n,
    [
      { transform: `translateY(${d * 80}%)`, opacity: 0 },
      { transform: 'none', opacity: 1 },
    ],
    { lama: 340 },
  )
  l.style.position = 'absolute'
  gerakkan(
    l,
    [
      { transform: 'none', opacity: 1 },
      { transform: `translateY(${-d * 80}%)`, opacity: 0 },
    ],
    { lama: 260, tahan: 1 },
  ).then(() => l.remove())
}
