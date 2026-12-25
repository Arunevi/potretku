// Editor foto: atur cahaya, filter, dan potong. Dihitung per piksel, jadi pratinjau sama dengan hasil simpan.
import { D, besar, muat } from './data.js'
import { kirimEdit } from './api.js'
import { $, $$, buat, Lapis, slid, pesan, tanya } from './ui.js'
import { ikon } from './ikon.js'
import { gerakkan, jepit } from './gerak.js'

const NOL = { cahaya: 0, kontras: 0, sorot: 0, bayang: 0, jenuh: 0, hangat: 0, pudar: 0, vinyet: 0 }
const ATUR = [
  ['cahaya', 'Cahaya'],
  ['kontras', 'Kontras'],
  ['sorot', 'Bagian terang'],
  ['bayang', 'Bagian gelap'],
  ['jenuh', 'Warna'],
  ['hangat', 'Kehangatan'],
  ['pudar', 'Pudar'],
  ['vinyet', 'Tepi gelap'],
]
const FILTER = [
  ['Asli', {}],
  ['Pagi', { cahaya: 0.1, hangat: 0.18, bayang: 0.2, jenuh: 0.08 }],
  ['Senja', { hangat: 0.5, kontras: 0.1, jenuh: 0.16, sorot: -0.2 }],
  ['Laut', { hangat: -0.38, jenuh: 0.12, kontras: 0.12 }],
  ['Kertas', { pudar: 0.5, jenuh: -0.28, hangat: 0.14 }],
  ['Film', { kontras: 0.22, pudar: 0.3, jenuh: -0.1, hangat: 0.1, vinyet: 0.3 }],
  ['Tajam', { kontras: 0.36, jenuh: 0.26, bayang: -0.1 }],
  ['Perak', { jenuh: -1, kontras: 0.16 }],
  ['Arang', { jenuh: -1, kontras: 0.5, bayang: -0.25, vinyet: 0.4 }],
]
const RASIO = [
  ['bebas', 'Bebas', 0],
  ['asli', 'Asli', -1],
  ['1', '1:1', 1],
  ['4:5', '4:5', 0.8],
  ['3:2', '3:2', 1.5],
  ['16:9', '16:9', 16 / 9],
  ['9:16', '9:16', 9 / 16],
]
const kanvas = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) })

function olah(src, dst, p) {
  // src: ImageData asli, dst: ImageData tujuan
  const a = src.data,
    b = dst.data,
    W = src.width,
    H = src.height,
    lut = [new Uint8ClampedArray(256), new Uint8ClampedArray(256), new Uint8ClampedArray(256)],
    g = 2 ** (-p.cahaya * 0.95),
    kn = p.kontras >= 0 ? 1 + p.kontras * 1.15 : 1 + p.kontras * 0.6
  for (let i = 0; i < 256; i++)
    for (let c = 0; c < 3; c++) {
      let v = (i / 255) ** g
      v += p.bayang * 0.34 * (1 - v) ** 2 * Math.sqrt(v + 0.02) * 1.6 + p.sorot * 0.34 * v * v * (1 - v * 0.35)
      v = (v - 0.5) * kn + 0.5
      v += p.hangat * (c === 0 ? 0.1 : c === 1 ? 0.015 : -0.12) * (0.35 + v * 0.9)
      if (p.pudar) v = v * (1 - 0.2 * p.pudar) + 0.13 * p.pudar
      lut[c][i] = v * 255
    }
  const s = p.jenuh >= 0 ? 1 + p.jenuh * 1.1 : 1 + p.jenuh,
    vg = p.vinyet,
    cx = W / 2,
    cy = H / 2,
    q = 1 / (cx * cx + cy * cy),
    [r1, g1, b1] = lut
  for (let y = 0, i = 0; y < H; y++) {
    const dy = (y - cy) * (y - cy)
    for (let x = 0; x < W; x++, i += 4) {
      let r = r1[a[i]],
        gg = g1[a[i + 1]],
        bb = b1[a[i + 2]]
      if (s !== 1) {
        const l = r * 0.299 + gg * 0.587 + bb * 0.114
        r = l + (r - l) * s
        gg = l + (gg - l) * s
        bb = l + (bb - l) * s
      }
      if (vg) {
        const d = ((x - cx) * (x - cx) + dy) * q,
          k = 1 - vg * 0.85 * d * d
        r *= k
        gg *= k
        bb *= k
      }
      b[i] = r
      b[i + 1] = gg
      b[i + 2] = bb
      b[i + 3] = 255
    }
  }
}
export async function editor(f, { saatTutup, lihat } = {}) {
  const e = buat(
    `<div class="editor" role="dialog" aria-modal="true" aria-label="Edit foto"><header><button class="tl" data-e="batal">Batal</button><div class="ed-t"><button class="tb" data-e="mundur" aria-label="Urungkan" title="Urungkan">${ikon('ulang')}</button><button class="tb" data-e="banding" aria-label="Tahan untuk melihat aslinya" title="Tahan untuk melihat aslinya">${ikon('dobel')}</button></div><button class="tu" data-e="simpan">Simpan</button></header><div class="ed-p"><canvas></canvas><div class="ptg" hidden><i class="grs"></i>${['kb', 'kt', 'bk', 'bt', 'a', 'b', 'k', 't'].map(h => `<b data-h="${h}"></b>`).join('')}</div></div><div class="ed-b"><div class="ed-i"></div><nav class="ed-tab" role="tablist">${[
      ['atur', 'atur', 'Atur'],
      ['filter', 'sulap', 'Filter'],
      ['potong', 'potong', 'Potong'],
    ]
      .map(([k, i, n]) => `<button role="tab" data-t="${k}">${ikon(i)}<span>${n}</span></button>`)
      .join('')}</nav></div></div>`,
  )
  $('#lapis-foto').append(e)
  gerakkan(e, [{ opacity: 0 }, { opacity: 1 }], { lama: 220 })
  const vk = $('.ed-p canvas', e),
    pp = $('.ed-p', e),
    pt = $('.ptg', e),
    isi = $('.ed-i', e)
  const st = { p: { ...NOL }, fl: 0, kuat: 1, rot: 0, balik: false, miring: 0, crop: { x: 0, y: 0, w: 1, h: 1 }, ras: 'bebas' },
    mundur = []
  let tab = 'atur',
    im,
    dasar,
    kerja,
    ck,
    banding = false,
    usai = false,
    lepas
  const tutup = () => {
    if (usai) return
    usai = true
    lepas()
    ro.disconnect()
    removeEventListener('keydown', kd, true)
    gerakkan(e, [{ opacity: 1 }, { opacity: 0 }], { lama: 180, tahan: 1 }).then(() => e.remove())
    saatTutup?.()
  }
  const batal = async () => {
    if (mundur.length && !(await tanya({ judul: 'Buang perubahan?', teks: 'Editan yang belum disimpan akan hilang.', ya: 'Buang', bahaya: 1 }))) return
    tutup()
  }
  lepas = Lapis.dorong(batal)
  const kd = v => {
    if ($('.lembar-l') || v.target.closest?.('input')) return
    if (v.key === 'Escape') {
      v.stopImmediatePropagation()
      batal()
    } else if ((v.ctrlKey || v.metaKey) && v.key === 'z') {
      v.preventDefault()
      balik()
    } else v.stopImmediatePropagation()
  }
  addEventListener('keydown', kd, true)
  const catat = () => {
      mundur.push(JSON.stringify(st))
      if (mundur.length > 40) mundur.shift()
      tbm()
    },
    tbm = () => {
      $('[data-e=mundur]', e).disabled = !mundur.length
    },
    balik = () => {
      const s = mundur.pop()
      if (!s) return
      Object.assign(st, JSON.parse(s))
      tbm()
      warna()
      isiTab()
    }
  tbm()
  const gab = () => {
    const q = FILTER[st.fl][1],
      o = {}
    for (const k in NOL) o[k] = jepit(st.p[k] + (q[k] || 0) * st.kuat, -1, 1)
    return o
  }
  // memutar, membalik, meluruskan
  const geo = c => {
    const w = c.width,
      h = c.height,
      g = st.rot % 2,
      W = g ? h : w,
      H = g ? w : h,
      k = kanvas(W, H),
      x = k.getContext('2d'),
      r = (Math.abs(st.miring) * Math.PI) / 180,
      sk = Math.cos(r) + Math.sin(r) * Math.max(W / H, H / W)
    x.imageSmoothingQuality = 'high'
    x.translate(W / 2, H / 2)
    x.rotate((st.miring * Math.PI) / 180)
    x.scale(sk, sk)
    x.rotate((st.rot * Math.PI) / 2)
    if (st.balik) x.scale(-1, 1)
    x.drawImage(c, -w / 2, -h / 2)
    return k
  }
  const warna = () => {
    if (!dasar) return
    const x = kerja.getContext('2d'),
      o = x.createImageData(kerja.width, kerja.height)
    banding ? o.data.set(dasar.data) : olah(dasar, o, gab())
    x.putImageData(o, 0, 0)
    lukis()
  }
  let rf = 0
  const minta = () => {
    if (!rf)
      rf = requestAnimationFrame(() => {
        rf = 0
        warna()
      })
  }
  const lukis = () => {
    if (!kerja) return
    ck = geo(kerja)
    const P = tab === 'potong',
      c = P || banding ? { x: 0, y: 0, w: 1, h: 1 } : st.crop,
      sw = ck.width * c.w,
      sh = ck.height * c.h,
      W = pp.clientWidth - 32,
      H = pp.clientHeight - (P ? 40 : 20),
      s = Math.min(W / sw, H / sh),
      w = sw * s,
      h = sh * s,
      dp = Math.min(devicePixelRatio || 1, 2)
    vk.width = w * dp
    vk.height = h * dp
    vk.style.width = w + 'px'
    vk.style.height = h + 'px'
    const x = vk.getContext('2d')
    x.imageSmoothingQuality = 'high'
    x.drawImage(ck, ck.width * c.x, ck.height * c.y, sw, sh, 0, 0, vk.width, vk.height)
    pt.hidden = !P
    if (P) {
      const r = vk.getBoundingClientRect(),
        q = pp.getBoundingClientRect()
      pt._r = { x: r.left - q.left, y: r.top - q.top, w, h }
      taruhPotong()
    }
  }
  const taruhPotong = () => {
    const r = pt._r,
      c = st.crop
    pt.style.cssText = `left:${r.x + c.x * r.w}px;top:${r.y + c.y * r.h}px;width:${c.w * r.w}px;height:${c.h * r.h}px`
  }
  const rasio = () => {
    const q = RASIO.find(r => r[0] === st.ras)[2]
    return q === -1 ? ck.width / ck.height : q
  }
  const pasRasio = () => {
    const q = rasio()
    if (!q) return
    const A = ck.width / ck.height
    let w = 1,
      h = A / q
    if (h > 1) {
      h = 1
      w = q / A
    }
    st.crop = { x: (1 - w) / 2, y: (1 - h) / 2, w, h }
  }
  pt.addEventListener('pointerdown', v => {
    v.preventDefault()
    catat()
    const h = v.target.dataset.h || 'x',
      c0 = { ...st.crop },
      x0 = v.clientX,
      y0 = v.clientY,
      R = pt._r,
      q = rasio(),
      A = R.w / R.h
    pt.classList.add('tarik')
    try {
      pt.setPointerCapture(v.pointerId)
    } catch {}
    const pm = n => {
        const dx = (n.clientX - x0) / R.w,
          dy = (n.clientY - y0) / R.h
        let { x, y, w, h: t } = c0,
          x2 = x + w,
          y2 = y + t
        const m = 0.12
        if (h === 'x') {
          x = jepit(x + dx, 0, 1 - w)
          y = jepit(y + dy, 0, 1 - t)
          st.crop = { x, y, w, h: t }
          return taruhPotong()
        }
        const L = 'kbk'.includes(h) && h !== 'b' ? 1 : 0,
          kiri = h === 'k' || h === 'kb' || h === 'kt',
          kanan = h === 't' || h === 'bk' || h === 'bt',
          atas = h === 'a' || h === 'kb' || h === 'bk',
          bawah = h === 'b' || h === 'kt' || h === 'bt'
        if (kiri) x = jepit(x + dx, 0, x2 - m)
        if (kanan) x2 = jepit(x2 + dx, x + m, 1)
        if (atas) y = jepit(y + dy, 0, y2 - m)
        if (bawah) y2 = jepit(y2 + dy, y + m, 1)
        w = x2 - x
        t = y2 - y
        if (q) {
          const k = A / q
          if (kiri || kanan) {
            t = w * k
            if (atas) {
              if (y2 - t < 0) {
                t = y2
                w = t / k
              }
              y = y2 - t
            } else {
              if (y + t > 1) {
                t = 1 - y
                w = t / k
              }
            }
            if (kiri) x = x2 - w
          } else {
            w = t / k
            if (x + w > 1) {
              w = 1 - x
              t = w * k
            }
            if (atas) y = y2 - t
          }
        }
        st.crop = { x, y, w, h: t }
        taruhPotong()
      },
      pu = () => {
        pt.removeEventListener('pointermove', pm)
        pt.removeEventListener('pointerup', pu)
        pt.removeEventListener('pointercancel', pu)
        pt.classList.remove('tarik')
      }
    pt.addEventListener('pointermove', pm)
    pt.addEventListener('pointerup', pu)
    pt.addEventListener('pointercancel', pu)
  })
  const isiTab = () => {
    $$('.ed-tab button', e).forEach(b => b.setAttribute('aria-selected', b.dataset.t === tab))
    isi.replaceChildren()
    isi.className = 'ed-i ' + tab
    if (tab === 'atur')
      ATUR.forEach(([k, n]) => {
        const s = slid({
          id: 'ed-' + k,
          min: k === 'pudar' || k === 'vinyet' ? 0 : -100,
          maks: 100,
          nilai: Math.round(st.p[k] * 100),
          nama: n,
          tengah: k !== 'pudar' && k !== 'vinyet',
          ubah: v => {
            st.p[k] = v / 100
            minta()
          },
        })
        $('input', s).addEventListener('pointerdown', catat)
        $('input', s).addEventListener('keydown', v => v.key.startsWith('Arrow') && catat())
        isi.append(s)
      })
    if (tab === 'filter') {
      const b = buat('<div class="flt"></div>')
      FILTER.forEach(([n], i) => {
        const t = buat(`<button class="${i === st.fl ? 'on' : ''}" data-i="${i}"><canvas width="84" height="84"></canvas><span>${n}</span></button>`)
        b.append(t)
        if (kecilD) {
          const x = $('canvas', t).getContext('2d'),
            o = x.createImageData(84, 84),
            p = {}
          for (const k in NOL) p[k] = FILTER[i][1][k] || 0
          olah(kecilD, o, p)
          x.putImageData(o, 0, 0)
        }
      })
      b.onclick = v => {
        const t = v.target.closest('button')
        if (!t) return
        catat()
        st.fl = +t.dataset.i
        $$('button', b).forEach(q => q.classList.toggle('on', q === t))
        ks.hidden = !st.fl
        minta()
      }
      const ks = slid({
        id: 'ed-kuat',
        min: 0,
        maks: 100,
        nilai: Math.round(st.kuat * 100),
        nama: 'Kekuatan',
        fmt: v => v + '%',
        ubah: v => {
          st.kuat = v / 100
          minta()
        },
      })
      ks.hidden = !st.fl
      $('input', ks).addEventListener('pointerdown', catat)
      isi.append(b, ks)
    }
    if (tab === 'potong') {
      const b = buat(
        `<div class="ptg-a"><div class="chip-l">${RASIO.map(([k, n]) => `<button class="chip ${k === st.ras ? 'on' : ''}" data-r="${k}">${n}</button>`).join('')}</div><div class="ptg-t"><button class="tb" data-g="putar" aria-label="Putar 90 derajat" title="Putar 90 derajat">${ikon('putarkanan')}</button><button class="tb" data-g="balik" aria-label="Balik kiri kanan" title="Balik kiri kanan">${ikon('balik')}</button></div></div>`,
      )
      const m = slid({
        id: 'ed-miring',
        min: -20,
        maks: 20,
        langkah: 0.5,
        nilai: st.miring,
        nama: 'Luruskan',
        tengah: 1,
        fmt: v => String(v).replace('.', ',') + '°',
        ubah: v => {
          st.miring = v
          lukis()
        },
      })
      $('input', m).addEventListener('pointerdown', catat)
      b.onclick = v => {
        const r = v.target.closest('[data-r]'),
          g = v.target.closest('[data-g]')
        if (r) {
          catat()
          st.ras = r.dataset.r
          $$('.chip', b).forEach(q => q.classList.toggle('on', q === r))
          pasRasio()
          if (st.ras === 'bebas') st.crop = { x: 0, y: 0, w: 1, h: 1 }
          taruhPotong()
        }
        if (g) {
          catat()
          if (g.dataset.g === 'putar') {
            st.rot = (st.rot + 1) % 4
            st.crop = { x: 0, y: 0, w: 1, h: 1 }
            lukis()
            if (rasio()) {
              pasRasio()
              taruhPotong()
            }
            gerakkan(
              vk,
              [{ transform: `rotate(-90deg) scale(${Math.min(vk.clientWidth / vk.clientHeight, vk.clientHeight / vk.clientWidth)})` }, { transform: 'none' }],
              { lama: 360 },
            )
          } else {
            st.balik = !st.balik
            st.crop.x = 1 - st.crop.x - st.crop.w
            lukis()
            gerakkan(vk, [{ transform: 'scaleX(-1)' }, { transform: 'none' }], { lama: 360 })
          }
        }
      }
      isi.append(b, m)
    }
    lukis()
  }
  $('.ed-tab', e).onclick = v => {
    const b = v.target.closest('[data-t]')
    if (b && b.dataset.t !== tab) {
      tab = b.dataset.t
      isiTab()
      gerakkan(
        isi,
        [
          { opacity: 0, transform: 'translateY(10px)' },
          { opacity: 1, transform: 'none' },
        ],
        { lama: 240 },
      )
    }
  }
  const bb = $('[data-e=banding]', e)
  bb.onpointerdown = v => {
    banding = true
    warna()
    try {
      bb.setPointerCapture(v.pointerId)
    } catch {}
  }
  bb.onpointerup = bb.onpointercancel = () => {
    banding = false
    warna()
  }
  $('header', e).onclick = async v => {
    const a = v.target.closest('[data-e]')?.dataset.e
    if (a === 'batal') batal()
    if (a === 'mundur') balik()
    if (a !== 'simpan') return
    if (!mundur.length) return tutup()
    if (!im) return
    const b = $('[data-e=simpan]', e)
    b.disabled = true
    b.textContent = 'Menyimpan'
    await new Promise(r => setTimeout(r, 30))
    const s = Math.min(1, 8192 / Math.max(im.naturalWidth, im.naturalHeight)),
      k = kanvas(im.naturalWidth * s, im.naturalHeight * s),
      x = k.getContext('2d')
    x.drawImage(im, 0, 0, k.width, k.height)
    const src = x.getImageData(0, 0, k.width, k.height),
      o = x.createImageData(k.width, k.height)
    olah(src, o, gab())
    x.putImageData(o, 0, 0)
    const g = geo(k),
      c = st.crop,
      h = kanvas(g.width * c.w, g.height * c.h)
    h.getContext('2d').drawImage(g, -g.width * c.x, -g.height * c.y)
    const blob = await new Promise(r => h.toBlob(r, 'image/jpeg', 0.93))
    try {
      const id = await kirimEdit(f.id, blob)
      await muat()
      tutup()
      pesan('Disimpan sebagai foto baru, yang asli tetap ada', { ik: 'cek', aksi: 'Lihat', fn: () => lihat?.(D.peta.get(id)) })
    } catch (salah) {
      b.disabled = false
      b.textContent = 'Simpan'
      pesan(salah.message, { ik: 'info', lama: 7000 })
    }
  }
  let kecilD = null
  const ro = new ResizeObserver(() => lukis())
  ro.observe(pp)
  isiTab()
  try {
    im = new Image()
    im.src = besar(f)
    await im.decode()
    if (usai) return
    const s = Math.min(1, 900 / Math.max(im.naturalWidth, im.naturalHeight))
    kerja = kanvas(im.naturalWidth * s, im.naturalHeight * s)
    const x = kerja.getContext('2d', { willReadFrequently: true })
    x.drawImage(im, 0, 0, kerja.width, kerja.height)
    dasar = x.getImageData(0, 0, kerja.width, kerja.height)
    const q = kanvas(84, 84),
      y = q.getContext('2d'),
      m = Math.min(im.naturalWidth, im.naturalHeight)
    y.drawImage(im, (im.naturalWidth - m) / 2, (im.naturalHeight - m) / 2, m, m, 0, 0, 84, 84)
    kecilD = y.getImageData(0, 0, 84, 84)
    warna()
    if (tab === 'filter') isiTab()
  } catch (err) {
    pesan('Foto ini tidak bisa dibuka untuk diedit', { ik: 'info' })
    tutup()
  }
}
