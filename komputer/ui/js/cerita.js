// Kilas balik dan putar otomatis: foto bergantian dengan gerak kamera pelan.
import { T, esc, besar, kecil, latar, urlVideo, namaTempat } from './data.js'
import { $, buat, Lapis } from './ui.js'
import { ikon } from './ikon.js'
import { gerakkan, pegas, tanpaGerak, Laju, jepit } from './gerak.js'
export function cerita(L, { judul, sub, dari, mulai = 0, lama = 4600, saatTutup, lihat } = {}) {
  const banyak = L.length > 24,
    e = buat(
      `<div class="cerita" role="dialog" aria-modal="true" aria-label="${esc(judul)}"><div class="c-p"></div><div class="c-ge"></div><div class="c-garis">${banyak ? '<i><b></b></i>' : L.map(() => '<i><b></b></i>').join('')}</div><header><div><b>${esc(judul)}</b><span></span></div><button class="tb" data-m aria-label="Jeda">${ikon('jeda')}</button><button class="tb" data-x aria-label="Tutup">${ikon('tutup')}</button></header><button class="c-n kiri" aria-label="Sebelumnya"></button><button class="c-n kanan" aria-label="Berikutnya"></button><footer><h2></h2><p></p><div class="c-ak">${lihat ? '<button class="tu" data-l>Lihat semua</button>' : ''}</div></footer></div>`,
    )
  $('#lapis-foto').append(e)
  const p = $('.c-p', e),
    G = [...e.querySelectorAll('.c-garis b')]
  let i = mulai,
    t = 0,
    t0 = 0,
    rf,
    jeda = false,
    tahan = false,
    usai = false,
    kini
  const rk = $('#app').getBoundingClientRect(),
    a = dari && { x: dari.left - rk.left, y: dari.top - rk.top, w: dari.width, h: dari.height }
  const pg = pegas(
    { t: a ? 0 : 1, y: 0 },
    n => {
      if (a && n.t < 1) {
        const W = rk.width,
          H = rk.height,
          q = 1 - n.t
        e.style.clipPath = `inset(${a.y * q}px ${(W - a.x - a.w) * q}px ${(H - a.y - a.h) * q}px ${a.x * q}px round ${22 * q}px)`
      } else e.style.clipPath = n.y ? 'inset(0 round 26px)' : ''
      e.style.transform = n.y ? `translateY(${n.y}px) scale(${1 - (n.y / rk.height) * 0.25})` : ''
    },
    { k: 240, r: 1 },
  )
  pg.set(pg.n)
  if (a) pg.ke({ t: 1 })
  else gerakkan(e, [{ opacity: 0 }, { opacity: 1 }], { lama: 240 })
  const tutup = () => {
    if (usai) return
    usai = true
    cancelAnimationFrame(rf)
    lepas()
    removeEventListener('keydown', kd, true)
    saatTutup?.(L[i])
    const h = () => e.remove()
    if (a && !pg.n.y) {
      e.classList.add('keluar')
      pg.ke({ t: 0 }, { k: 320, r: 1, selesai: h })
    } else gerakkan(e, [{ opacity: 1 }, { opacity: 0 }], { lama: 220, tahan: 1 }).then(h)
  }
  const lepas = Lapis.dorong(tutup)
  function tampil(j, arah = 1) {
    if (j >= L.length) return tutup()
    i = Math.max(0, j)
    t = 0
    const f = L[i],
      s = buat(`<div class="c-s"><div class="c-l" style='${latar(f, 60, 90)}'></div><div class="c-f"><img alt="${esc(f.c || '')}" src="${kecil(f)}"></div></div>`),
      lama0 = kini
    kini = s
    p.append(s)
    const im = $('img', s),
      pas = f.w > f.h === rk.width > rk.height || (f.w / f.h / (rk.width / rk.height) < 1.5 && f.w / f.h / (rk.width / rk.height) > 0.66)
    if (!pas) s.classList.add('pas')
    const b = new Image()
    b.src = besar(f)
    b.decode?.().then(
      () => {
        im.src = b.src
      },
      () => {},
    )
    if (f.v) {
      const v = Object.assign(document.createElement('video'), { src: urlVideo(f), muted: true, loop: true, playsInline: true })
      $('.c-f', s).append(v)
      v.play().catch(() => {})
    }
    if (L[i + 1]) new Image().src = besar(L[i + 1])
    const k = i % 4,
      A = [
        ['scale(1.03)', 'scale(1.14) translate(-1.5%,-1%)'],
        ['scale(1.14) translate(1.6%,1%)', 'scale(1.03)'],
        ['scale(1.08) translate(-2%,0)', 'scale(1.1) translate(2%,0)'],
        ['scale(1.12) translate(0,1.8%)', 'scale(1.06) translate(0,-1.8%)'],
      ][k]
    if (!tanpaGerak()) s._a = $('.c-f', s).animate([{ transform: A[0] }, { transform: A[1] }], { duration: lama + 1200, fill: 'both', easing: 'linear' })
    gerakkan(s, [{ opacity: 0 }, { opacity: 1 }], { lama: lama0 ? 620 : 10, kurva: 'ease' }).then(() => lama0?.remove())
    const h = $('footer h2', e),
      q = $('footer p', e)
    h.textContent = i === 0 && sub ? judul : f.c || namaTempat(f) || T.hari(f.ts)
    q.textContent = i === 0 && sub ? sub : [T.penuh(f.ts), namaTempat(f)].filter(Boolean).join(' · ')
    $('header span', e).textContent = `${i + 1} dari ${L.length}`
    gerakkan(
      h,
      [
        { opacity: 0, transform: 'translateY(16px)' },
        { opacity: 1, transform: 'none' },
      ],
      { lama: 560, tunda: 120 },
    )
    gerakkan(
      q,
      [
        { opacity: 0, transform: 'translateY(16px)' },
        { opacity: 1, transform: 'none' },
      ],
      { lama: 560, tunda: 190 },
    )
    G.forEach((g, n) => {
      if (!banyak) g.style.transform = `scaleX(${n < i ? 1 : 0})`
    })
  }
  const jl = n => {
    if (usai) return
    const d = t0 ? Math.min(100, n - t0) : 0
    t0 = n
    if (!jeda && !tahan) {
      t += d
      if (t >= lama) {
        tampil(i + 1)
        if (usai) return
      }
    }
    const r = t / lama
    banyak ? (G[0].style.transform = `scaleX(${(i + r) / L.length})`) : G[i] && (G[i].style.transform = `scaleX(${r})`)
    rf = requestAnimationFrame(jl)
  }
  const main = v => {
    jeda = v ?? !jeda
    $('[data-m]', e).innerHTML = ikon(jeda ? 'putar' : 'jeda')
    $('[data-m]', e).setAttribute('aria-label', jeda ? 'Putar' : 'Jeda')
    jeda ? kini?._a?.pause() : kini?._a?.play()
  }
  $('[data-m]', e).onclick = () => main()
  $('[data-x]', e).onclick = tutup
  if (lihat)
    $('[data-l]', e).onclick = () => {
      tutup()
      lihat()
    }
  let y0 = null,
    x0,
    lj,
    tm,
    td = 0
  e.addEventListener('pointerdown', v => {
    if (v.target.closest('.tb,.tu')) return
    y0 = v.clientY
    x0 = v.clientX
    lj = new Laju()
    td = performance.now()
    tm = setTimeout(() => {
      tahan = true
      kini?._a?.pause()
      e.classList.add('tahan')
    }, 180)
  })
  e.addEventListener('pointermove', v => {
    if (y0 == null) return
    lj.catat(0, v.clientY)
    const d = v.clientY - y0
    if (d > 8 || pg.n.y) {
      clearTimeout(tm)
      pg.berhenti()
      pg.set({ t: 1, y: Math.max(0, d) })
    }
  })
  const lp = v => {
    if (y0 == null) return
    clearTimeout(tm)
    const sg = tahan
    tahan = false
    e.classList.remove('tahan')
    if (!jeda) kini?._a?.play()
    y0 = null
    if (pg.n.y) {
      if (pg.n.y > 130 || lj.v.y > 700) tutup()
      else pg.ke({ y: 0 })
    } else if (!sg && v.type === 'pointerup' && performance.now() - td < 320) tampil(v.clientX - rk.left < rk.width * 0.32 ? i - 1 : i + 1)
  }
  e.addEventListener('pointerup', lp)
  e.addEventListener('pointercancel', lp)
  const kd = v => {
    const A = { ArrowRight: () => tampil(i + 1), ArrowLeft: () => tampil(i - 1), ' ': () => main(), Escape: () => Lapis.kembali() }[v.key]
    if (A) {
      v.preventDefault()
      v.stopImmediatePropagation()
      A()
    }
  }
  addEventListener('keydown', kd, true)
  tampil(i)
  rf = requestAnimationFrame(jl)
}
