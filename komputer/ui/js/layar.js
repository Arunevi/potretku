// Semua layar: Foto, Tempat, Album, dan halaman di atasnya.
import {
  D,
  S,
  T,
  saat,
  lapor,
  esc,
  angka,
  linimasa,
  favorit,
  videoSaja,
  tangkapan,
  bergerak,
  arsip,
  sampah,
  terkunci,
  terbuka,
  isiAlbum,
  sampulAlbum,
  isiFolder,
  daftarFolder,
  daftarTempat,
  namaTempat,
  namaTempatPanjang,
  potret,
  kecil,
  besar,
  usul,
  urai,
  saring,
  kamus,
  cocokAturan,
  namaJenis,
  kilasBalik,
  aturSetelan,
  muat,
  muatNama,
  ubah,
  folderNas,
} from './data.js'
import { panggil } from './api.js'
import { $, $$, buat, lebar, app, lembar, menu, pesan, tanya, saklar, pilihan, gulirTeks, tunda } from './ui.js'
import { pegas, gerakkan, jepit } from './gerak.js'
import { ikon, kawung } from './ikon.js'
import { Grid } from './grid.js'
import { Pilih } from './pilih.js'
import { Aksi, jml, petak } from './aksi.js'
import { Peta, batangWaktu } from './peta.js'
import { cerita } from './cerita.js'
import { Nav, bukaFoto, seretFoto, menuFoto, terapTema } from './app.js'
import { tambahFolder } from './sumber.js'
import { kartuPembaruan } from './pembaruan.js'
import { kartuNas, jalurNas } from './nas.js'
import { halamanOrang, kartuWajah, orangTampil } from './orang.js'

const n1 = n => angka(n) + ' foto'
const isi1 = L => jml(L.length ? L : { length: 0 })
const cap = s => s[0].toUpperCase() + s.slice(1)
const maaf = e => pesan(e.message, { ik: 'info', lama: 6000 })
const gbr = (f, b) =>
  f ? `<img src="${b ? besar(f) : kecil(f)}" alt="" loading="lazy" decoding="async" draggable="false" style="background:${f.d}">` : '<i class="hampa"></i>'
/** Yang layak jadi wajah sebuah kumpulan: favorit, lalu foto biasa, baru yang lain. */
const wakil = L => L.find(f => f.fav && !f.v) || L.find(f => !f.v && !f.lay) || L[0]
const opsiGrid = x => ({
  buka: (i, g) => bukaFoto(g.L, i, { grid: g, sumber: g.o.isi }),
  padat: () => S.padat,
  simpanPadat: n => {
    aturSetelan({ padat: n })
    lapor('padat', n)
  },
  seret: (e, L, k) => seretFoto(e, L, k),
  menu: (e, f, g) => menuFoto(e, f, g, x),
  ...x,
})

// ================= Foto
export function layarFoto() {
  const e = buat(
    `<section class="layar foto" aria-label="Foto"><header class="atas"><h1 class="jg" aria-live="off"></h1><label class="cari-u">${ikon('cari')}<input placeholder="Cari orang, tempat, atau tanggal" aria-label="Cari" readonly><kbd>/</kbd></label><div class="atas-k"><div class="padat-k" title="Kerapatan">${ikon('besar')}<input type="range" id="padat" min="0" max="4" step="1" aria-label="Kerapatan grid"></div><button class="tb" data-lompat aria-label="Lompat ke tanggal" title="Lompat ke tanggal (T)">${ikon('kalender')}</button><button class="tb" data-pilih aria-label="Pilih foto" title="Pilih foto">${ikon('pilih')}</button></div></header><div class="wadah"></div></section>`,
  )
  const kl = buat('<div class="kilas"></div>')
  const jg = $('.jg', e)
  const rs = $('#padat', e)
  let kunciK = null
  const isiKilas = () => {
    const K = S.kilas ? kilasBalik() : []
    const k = JSON.stringify(K.map(k => [k.n, k.w, k.L.length]))
    if (k === kunciK) return
    kunciK = k
    kl.hidden = !K.length
    kl.innerHTML = K.map(
      (k, i) => `<button data-i="${i}" class="kl">${gbr(D.peta.get(k.sampul) || wakil(k.L))}<span><small>${esc(k.w)}</small><b>${esc(k.n)}</b></span></button>`,
    ).join('')
  }
  const g = new Grid(
    $('.wadah', e),
    opsiGrid({
      isi: linimasa,
      atas: kl,
      kosong: `<div>${kawung()}<h2>Belum ada foto di sini</h2><p>Foto dari folder yang kamu tambahkan muncul di sini. Yang diarsipkan atau dibuang tidak tampil.</p></div>`,
      saatGulir: ({ s, arah, foto }) => {
        if (foto) gulirTeks(jg, g.padat ? T.bulan(foto.ts) : T.tahun(foto.ts), arah)
        e.classList.toggle('turun', s > 12)
      },
    }),
  )
  isiKilas()
  saat('foto', isiKilas)
  saat('setelan', x => 'kilas' in x && isiKilas())
  kl.onclick = v => {
    const b = v.target.closest('[data-i]')
    const k = b && kilasBalik()[b.dataset.i]
    if (k) cerita(k.L, { judul: k.n, sub: k.w, dari: b.getBoundingClientRect(), lihat: () => Nav.ke('hari', { dari: k.dari, sampai: k.sampai, n: k.n }) })
  }
  rs.value = g.padat
  rs.oninput = () => g.ubahPadat(+rs.value)
  saat('padat', n => (rs.value = n))
  $('.cari-u', e).onclick = () => Nav.ke('cari')
  jg.onclick = () => g.keAtas()
  $('[data-pilih]', e).onclick = () => (Pilih.ada ? Pilih.kosong() : Pilih.mulai())
  const lompat = () => lompatTanggal(g)
  $('[data-lompat]', e).onclick = lompat
  return { el: e, grid: g, kunci: v => g.kunci(v), masuk: () => (rs.value = g.padat), lompat }
}
function lompatTanggal(g) {
  const L = linimasa()
  if (!L.length) return
  const M = {}
  for (const f of L) (M[f.th] ||= Array(12).fill(0))[f.bl % 12]++
  const mk = Math.max(...Object.values(M).flat())
  const l = lembar(
    `<div class="lompat">${Object.keys(M)
      .sort((a, b) => b - a)
      .map(
        t =>
          `<section><h3>${t}</h3><div>${M[t].map((n, b) => `<button ${n ? '' : 'disabled'} data-t="${t}" data-b="${b}" style="--p:${n ? 14 + 60 * Math.sqrt(n / mk) : 0}%">${T.namaBulan(Date.UTC(2024, b, 3)).slice(0, 3)}<small>${n ? angka(n) : ''}</small></button>`).join('')}</div></section>`,
      )
      .join('')}</div>`,
    { judul: 'Lompat ke tanggal' },
  )
  l.isi.onclick = e => {
    const b = e.target.closest('[data-t]')
    if (!b) return
    l.tutup()
    g.keTanggal(Date.UTC(+b.dataset.t, +b.dataset.b + 1, 0, 23, 59, 59))
  }
}

// ================= Tempat
export function layarTempat() {
  const e = buat(
    `<section class="layar tempat" aria-label="Tempat"><header class="atas"><h1>Tempat</h1></header><div class="peta-w"></div><div class="peta-tb"><button class="tb" data-p="plus" aria-label="Perbesar">${ikon('tambah')}</button><button class="tb" data-p="min" aria-label="Perkecil">${ikon('kurang')}</button><button class="tb" data-p="semua" aria-label="Tampilkan semua" title="Tampilkan semua">${ikon('besar')}</button><button class="tb" data-p="jejak" aria-label="Tampilkan jejak perjalanan" title="Jejak perjalanan" aria-pressed="false">${ikon('rute')}</button></div><div class="peta-pl"><button class="pil" data-p="jalan">${ikon('putar')}<span>Putar perjalanan</span></button></div><aside class="peta-b"><div class="peta-bi"></div></aside></section>`,
  )
  const w = $('.peta-bi', e)
  const pl = $('[data-p=jalan]', e)
  const pb = $('.peta-b', e)
  let pil = null
  const wkt = buat('<div class="pb-w"></div>')
  let kunciW = ''
  const usaiJalan = () => {
    pl.classList.remove('on')
    $('span', pl).textContent = 'Putar perjalanan'
  }
  const pt = new Peta($('.peta-w', e), {
    pilih: (L, j) => {
      pil = { L, j }
      isi()
    },
    kosong: () => {
      if (!pil) return
      pil = null
      isi()
    },
    berhentiJalan: () => {
      usaiJalan()
      isi()
    },
  })
  const pad = () => {
    pt.pad = { t: 60, r: pb.offsetWidth, b: 0 }
    pt.minta()
  }
  const isi = halus => {
    if (pil) {
      pil.L = pil.L.filter(f => !f.sph && !f.ars && !f.knc)
      if (!pil.L.length) {
        pil = null
        return isi()
      }
      const s = new Set(pil.L.map(f => f.tp))
      const satu = s.size === 1 && [...s][0]
      const [a, b] = [pil.L[0].ts, pil.L.at(-1).ts]
      w.innerHTML = `<div class="pb-k"><button class="tb" data-p="balik" aria-label="Kembali ke daftar tempat">${ikon('kiri')}</button><span><b>${esc(pil.j)}</b><small>${isi1(pil.L)} · ${T.blnPendek(b) === T.blnPendek(a) ? T.blnPendek(a) : `${T.blnPendek(b)} sampai ${T.blnPendek(a)}`}</small></span>${satu ? `<button class="tl" data-p="lihat" data-k="${satu}">Lihat semua</button>` : ''}</div><div class="pb-f">${pil.L.slice(
        0,
        80,
      )
        .map((f, i) => `<button data-f="${i}" aria-label="Foto ${i + 1}">${gbr(f)}</button>`)
        .join('')}</div>`
    } else {
      const A = daftarTempat()
      w.innerHTML = A.length
        ? `<h2>${angka(A.length)} tempat</h2><div class="pb-t">${A.slice(0, 400)
            .map(
              t =>
                `<button data-t="${t.k}">${gbr(wakil(t.L))}<span><b>${esc(t.n)}</b><small>${esc(t.d === t.n || !t.d ? t.g : t.d)} · ${angka(t.L.length)}</small></span></button>`,
            )
            .join('')}</div>`
        : `<div class="kosong-b"><div>${kawung()}<h2>Belum ada lokasi</h2><p>Foto yang menyimpan titik lokasi muncul di peta ini. Lokasi juga bisa diisi sendiri dari Info foto.</p></div></div>`
      const k = `${pt.semua.length}/${pt.semua[0]?.ts}/${pt.semua.at(-1)?.ts}`
      if (k !== kunciW) {
        kunciW = k
        wkt.replaceChildren()
        if (pt.semua.length > 1) wkt.append(batangWaktu(pt.semua, (a, b) => pt.aturRentang(a, b)))
      }
      w.prepend(wkt)
    }
    if (halus !== false)
      gerakkan(
        w,
        [
          { opacity: 0, transform: 'translateY(8px)' },
          { opacity: 1, transform: 'none' },
        ],
        { lama: 260 },
      )
  }
  const jejak = () => pt.muatJejak().then(L => (pl.parentNode.hidden = L.length < 2))
  isi()
  jejak()
  saat('foto', () => {
    if (!pil) isi(false)
    jejak()
  })
  new ResizeObserver(pad).observe(pb)
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-p],[data-f],[data-t]')
    if (!b) return
    if (b.dataset.f)
      return bukaFoto(pil.L, +b.dataset.f, {
        sumber: () => pil?.L.filter(f => !f.sph) || [],
        rect: id => {
          const q = $$('[data-f]', w)[pil?.L.findIndex(f => f.id === id)]
          q?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
          return q?.getBoundingClientRect()
        },
      })
    if (b.dataset.t) {
      const t = daftarTempat().find(t => t.k === +b.dataset.t)
      if (!t) return
      pt.terpilih = t.L[0]
      pil = { L: t.L, j: t.n }
      isi()
      return pt.muatBatas(t.L)
    }
    const p = b.dataset.p
    if (p === 'plus') pt.zum(1)
    if (p === 'min') pt.zum(-1)
    if (p === 'semua' || p === 'balik') {
      pil = null
      pt.lepasPilih()
      isi()
      if (p === 'semua') pt.muatBatas(pt.L)
    }
    if (p === 'lihat') Nav.ke('tempat-isi', +b.dataset.k)
    if (p === 'jejak') {
      const y = !pt.jejak
      pt.aturJejak(y)
      b.classList.toggle('on', y)
      b.setAttribute('aria-pressed', y)
      if (y) pesan(pt.titik().length > 1 ? 'Garis menghubungkan perjalanan sesuai urutan waktu' : 'Belum ada perjalanan yang bisa dihubungkan', { ik: 'rute' })
    }
    if (p === 'jalan') {
      if (pt.jalan) {
        pt.stopJalan()
        usaiJalan()
        pil = null
        return isi()
      }
      pl.classList.add('on')
      pil = null
      pt.mainJalan((t, i, n) => {
        if (t) $('span', pl).textContent = `Berhenti, ${i + 1} dari ${n}`
        else usaiJalan()
        pil = t && { L: t.L, j: t.n }
        isi()
      })
    }
  })
  return {
    el: e,
    peta: pt,
    masuk() {
      pt._ukur()
      pad()
    },
    ke(f) {
      if (!f) return
      pil = { L: f.tp ? pt.semua.filter(x => x.tp === f.tp) : [f], j: namaTempat(f) || 'Titik foto' }
      if (!pil.L.length) pil.L = [f]
      isi()
      pt.data()
      setTimeout(() => pt.terbang(f._x, f._y, 12), 120)
    },
  }
}

// ================= Album
export function layarAlbum() {
  const e = buat(
    `<section class="layar album" aria-label="Album"><header class="atas"><h1>Album</h1><div class="atas-k"><button class="tb" data-baru aria-label="Buat album" title="Buat album">${ikon('tambah')}</button></div></header><div class="gulir isi"></div></section>`,
  )
  const w = $('.isi', e)
  const isi = () => {
    if (e.hidden) return (basi = true)
    basi = false
    const s = w.scrollTop
    const kt = (k, ik, n, j) => `<button class="kt" data-ke="${k}"><i>${ikon(ik)}</i><b>${n}</b><small>${angka(j)}</small></button>`
    const fo = daftarFolder()
    w.innerHTML = `<div class="kt-l">${kt('favorit', 'hati', 'Favorit', favorit().length)}${kt('video', 'video', 'Video', videoSaja().length)}${kt('tangkapan', 'layar', 'Tangkapan layar', tangkapan().length)}${kt('arsip', 'arsip', 'Arsip', arsip().length)}${kt('terkunci', 'kunci', 'Terkunci', terkunci().length)}${kt('sampah', 'buang', 'Sampah', sampah().length)}</div>
      <h2>Buatanmu</h2><div class="al-g">${D.album.map(kartuAlbum).join('')}<button class="al baru" data-baru><i>${ikon('tambah')}</i><b>Album baru</b><small>Pilih sendiri atau otomatis</small></button></div>
      ${fo.length ? `<h2>Folder</h2><div class="al-g">${fo.map(f => `<button class="al" data-fo="${f.i}" title="${esc(folderNas(f) ? jalurNas(f.jalur) : f.jalur)}"><i>${gbr(wakil(f.L))}</i><b>${f.sembunyi ? ikon('sembunyi') : ''}<span class="elip">${esc(f.n)}</span></b><small>${isi1(f.L)}</small></button>`).join('')}</div>` : ''}`
    w.scrollTop = s
  }
  let basi = false
  isi()
  saat('foto', isi)
  saat('album', isi)
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-ke],[data-al],[data-fo],[data-baru]')
    if (!b) return
    const d = b.dataset
    const i = $('i', b)
    if (d.ke) Nav.ke(d.ke)
    if (d.al) Nav.ke('album', +d.al, { dari: i })
    if (d.fo) Nav.ke('folder', D.folder[d.fo]?.id, { dari: i })
    if ('baru' in d) buatAlbum()
  })
  w.addEventListener('contextmenu', v => {
    const b = v.target.closest('[data-al],[data-fo]')
    if (!b) return
    v.preventDefault()
    if (b.dataset.al)
      menuAlbum(
        v.clientX,
        v.clientY,
        D.album.find(a => a.id === +b.dataset.al),
      )
    else menuFolder(v.clientX, v.clientY, D.folder[b.dataset.fo])
  })
  return { el: e, masuk: () => basi && isi() }
}
const kartuAlbum = a => {
  const L = isiAlbum(a)
  const s = sampulAlbum(a)
  const k = L.filter(f => f !== s)
  return `<button class="al" data-al="${a.id}" data-jatuh="${a.ids ? a.id : ''}"><i class="${L.length > 2 ? 'tiga' : ''}">${L.length ? [s, ...(L.length > 2 ? [k[Math.floor(k.length / 3)], k[Math.floor(k.length / 1.5)]] : [])].map(f => gbr(f)).join('') : '<i class="hampa"></i>'}</i><b>${a.aturan ? ikon('sulap') : ''}<span class="elip">${esc(a.n)}</span></b><small>${isi1(L)}</small></button>`
}
const menuFolder = (x, y, f) =>
  menu(x, y, [
    {
      n: f.sembunyi ? 'Tampilkan di Foto' : 'Sembunyikan dari Foto',
      ik: 'sembunyi',
      fn: () => sembunyikan(f, !f.sembunyi),
    },
    ...(folderNas(f) ? [] : [{ n: 'Buka foldernya', ik: 'folder', fn: () => panggil('tunjukkan', { jalur: f.jalur }).catch(maaf) }]),
  ])
function sembunyikan(f, ya) {
  ubah('folder_sembunyi', { id: f.id, ya }).then(muat, maaf)
  pesan(ya ? `${f.n} tidak tampil di Foto` : `${f.n} tampil lagi di Foto`, {
    ik: 'folder',
    aksi: 'Urungkan',
    fn: () => ubah('folder_sembunyi', { id: f.id, ya: !ya }).then(muat, maaf),
  })
}
function menuAlbum(x, y, a) {
  menu(x, y, [
    {
      n: 'Ganti nama',
      ik: 'edit',
      fn: async () => {
        const n = await tanya({ judul: 'Ganti nama album', isian: 'Nama album', nilai: a.n, ya: 'Simpan' })
        if (!n) return
        a.n = n
        lapor('album')
        ubah('album_ubah', { id: a.id, nama: n, aturan: a.aturan || undefined }).catch(maaf)
      },
    },
    ...(a.aturan ? [{ n: 'Ubah aturan', ik: 'sulap', fn: () => albumPintar(a) }] : [{ n: 'Tambah foto', ik: 'tambah', fn: () => pilihUntuk(a) }]),
    ...(isiAlbum(a).length
      ? [
          { n: 'Putar album', ik: 'putar', fn: () => cerita(isiAlbum(a), { judul: a.n, sub: isi1(isiAlbum(a)) }) },
          { n: 'Simpan salinan isinya', ik: 'bagi', fn: () => Aksi.bagikan(isiAlbum(a)) },
        ]
      : []),
    '-',
    {
      n: 'Hapus album',
      ik: 'buang',
      bahaya: 1,
      fn: () => {
        if (Nav.kini?.album?.id === a.id) Nav.balik()
        Aksi.hapusAlbum(a)
      },
    },
  ])
}
function buatAlbum() {
  const l = lembar(
    `<div class="daftar-album"><button class="brs" data-b="biasa"><i class="petak plus">${ikon('album')}</i><span><b>Pilih sendiri</b><small>Kamu yang menentukan foto mana saja</small></span></button><button class="brs" data-b="pintar"><i class="petak plus">${ikon('sulap')}</i><span><b>Album pintar</b><small>Terisi otomatis menurut tempat, tahun, atau jenisnya</small></span></button></div>`,
    { judul: 'Album baru' },
  )
  l.isi.onclick = async v => {
    const b = v.target.closest('[data-b]')
    if (!b) return
    l.tutup()
    if (b.dataset.b === 'pintar') return albumPintar()
    const n = await tanya({ judul: 'Album baru', isian: 'Nama album', tempat: 'Misalnya Ulang tahun Naya', ya: 'Buat' })
    if (!n) return
    try {
      const id = await Aksi.buatAlbum(n, [])
      Nav.ke('album', id)
      setTimeout(() => pilihUntuk(D.album.find(a => a.id === id)), 350)
    } catch (e) {
      maaf(e)
    }
  }
}
function pilihUntuk(a) {
  // memilih foto untuk album
  if (!a) return
  const l = lembar('<div class="pilih-g"></div>', {
    judul: `Pilih foto untuk ${a.n}`,
    tinggi: '86%',
    kelas: 'luas',
    tutupSaat: () => {
      g.hancur()
      Pilih.kosong()
    },
  })
  Pilih.kosong()
  Pilih.mulai()
  const g = new Grid($('.pilih-g', l.el), {
    isi: () => {
      const s = new Set(a.ids)
      return linimasa().filter(f => !s.has(f.id))
    },
    padat: () => 2,
    buka: () => {},
  })
  const b = buat('<div class="pilih-k"><button class="tu penuh" disabled>Pilih foto dulu</button></div>')
  l.isi.append(b)
  const t = $('button', b)
  const u = Pilih.saat(() => {
    if (!Pilih.paksa && !Pilih.isi.size) return
    t.disabled = !Pilih.isi.size
    t.textContent = Pilih.isi.size ? `Tambahkan ${n1(Pilih.isi.size)}` : 'Pilih foto dulu'
  })
  t.onclick = () => {
    const L = Pilih.foto()
    u()
    l.tutup()
    Aksi.keAlbum(a.id, L)
  }
}
function albumPintar(a) {
  const q = { tempat: [...(a?.aturan?.tempat || [])], tahun: [...(a?.aturan?.tahun || [])], jenis: [...(a?.aturan?.jenis || [])], orang: [...(a?.aturan?.orang || [])], salah_satu: !!a?.aturan?.salah_satu }
  const ch = (j, k, n) => `<button class="chip ${q[j].includes(k) ? 'on' : ''}" data-j="${j}" data-k="${esc(k)}">${esc(n)}</button>`
  const tempat = new Map()
  for (const t of daftarTempat()) for (const n of [t.d || t.n, t.g]) if (n) tempat.set(n, (tempat.get(n) || 0) + t.L.length)
  const th = [...new Set(linimasa().map(f => f.th))]
  const bagian = (j, isi) => (isi ? `<section><h3>${j}</h3><div class="chip-l">${isi}</div></section>` : '')
  const l = lembar(
    `<div class="pintar"><label class="isian"><span>Nama album</span><input id="pintar-n" maxlength="60" autocomplete="off" value="${esc(a?.n || '')}" placeholder="Terisi otomatis kalau dikosongkan"></label>${bagian(
      'Orang',
      orangTampil()
        .filter(o => o.n || q.orang.includes(o.uid))
        .slice(0, 40)
        .map(o => ch('orang', o.uid, o.n || 'Belum bernama'))
        .join('') + saklar('pintar-s', 'Cukup salah satu orang', 'Kalau mati, semuanya harus ada di foto yang sama', q.salah_satu),
    )}${bagian(
      'Tempat',
      [...new Set([...q.tempat, ...[...tempat].sort((a, b) => b[1] - a[1]).map(x => x[0])])]
        .slice(0, 40)
        .map(n => ch('tempat', n, n))
        .join(''),
    )}${bagian('Tahun', th.map(t => ch('tahun', t, String(t))).join(''))}${bagian('Jenis', ['favorit', 'foto', 'video', 'tangkapan', 'bergerak'].map(k => ch('jenis', k, namaJenis(k))).join(''))}</div><div class="pintar-k"><div class="pintar-p"></div><button class="tu" data-ya></button></div>`,
    { judul: a ? 'Ubah aturan' : 'Album pintar', tinggi: '86%' },
  )
  const p = $('.pintar-p', l.el)
  const y = $('[data-ya]', l.el)
  const hit = () => {
    const ada = q.tempat.length + q.tahun.length + q.jenis.length + q.orang.length
    $('#pintar-s', l.el).closest('.saklar').hidden = q.orang.length < 2
    const L = ada ? linimasa().filter(f => cocokAturan(f, q)) : []
    p.innerHTML =
      L.slice(0, 5)
        .map(f => petak(f, 44))
        .join('') || '<span class="ket">Pilih minimal satu aturan</span>'
    y.disabled = !L.length
    y.textContent = L.length ? `${a ? 'Simpan' : 'Buat'}, ${isi1(L)}` : ada ? 'Tidak ada yang cocok' : 'Buat album'
  }
  hit()
  $('#pintar-s', l.el).onchange = v => {
    q.salah_satu = v.target.checked
    hit()
  }
  l.el.addEventListener('click', v => {
    const c = v.target.closest('.chip')
    if (!c) return
    const s = q[c.dataset.j]
    const k = c.dataset.j === 'tahun' ? +c.dataset.k : c.dataset.k
    const i = s.indexOf(k)
    i < 0 ? s.push(k) : s.splice(i, 1)
    c.classList.toggle('on', i < 0)
    hit()
  })
  y.onclick = async () => {
    const n = $('#pintar-n', l.el).value.trim() || [D.orang.filter(o => o.n && q.orang.includes(o.uid)).map(o => o.n).join(' dan '), q.jenis.map(namaJenis).join(', '), q.tempat.join(', '), q.tahun.join(', ')].filter(Boolean).join(', ')
    l.tutup()
    try {
      if (a) await ubah('album_ubah', { id: a.id, nama: n, aturan: q })
      const id = a ? a.id : await Aksi.buatAlbum(n, [], { aturan: q })
      await muat()
      if (!a) Nav.ke('album', id)
      pesan(a ? 'Aturan disimpan' : `Album ${n} dibuat dan terisi sendiri`, { ik: 'sulap' })
    } catch (e) {
      maaf(e)
    }
  }
}

// ================= halaman isi: album, tempat, dan kumpulan lain
export function halamanIsi(o) {
  // {judul(), sub(L), isi(), sampul(), ak(L), lain(x, y), kosong, album, putar}
  const e = buat(
    `<section class="hal isi-h ${o.sampul ? 'bersampul' : ''} ${o.kelas || ''}"><header class="hal-a"><button class="tb" data-balik aria-label="Kembali">${ikon('kiri')}</button><b class="hal-j"></b><div class="hal-k">${o.lain ? `<button class="tb" data-lain aria-label="Pilihan">${ikon('titik')}</button>` : ''}</div></header><div class="wadah"></div></section>`,
  )
  const h = buat('<div class="hal-s"><div class="sp"></div><div class="sp-t"><h1></h1><p></p><div class="sp-a"></div></div></div>')
  const sp = $('.sp', h)
  const g = new Grid(
    $('.wadah', e),
    opsiGrid({
      isi: o.isi,
      atas: h,
      album: o.album,
      tambahan: o.tambahan,
      kosong: `<div>${kawung()}<h2>${esc(o.kosong?.[0] || 'Belum ada foto')}</h2><p>${esc(o.kosong?.[1] || 'Foto yang cocok akan muncul di sini.')}</p></div>`,
      padat: () => Math.max(2, S.padat),
      simpanPadat: () => {},
      saatGulir: ({ s }) => e.classList.toggle('turun', s > 70),
    }),
  )
  let sm
  const isi = () => {
    const L = o.isi()
    const f = o.sampul?.()
    const j = o.judul()
    $('.hal-j', e).textContent = j
    $('h1', h).textContent = j
    $('.sp-t p', h).textContent = o.sub
      ? o.sub(L)
      : L.length
        ? `${isi1(L)} · ${T.blnPendek(L.at(-1).ts) === T.blnPendek(L[0].ts) ? T.blnPendek(L[0].ts) : `${T.blnPendek(L.at(-1).ts)} sampai ${T.blnPendek(L[0].ts)}`}`
        : 'Kosong'
    const url = f && (o.gambar?.() || kecil(f))
    if (o.sampul && url !== sm) {
      sm = url
      sp.innerHTML = f ? `<img src="${url}" alt="">` : ''
    }
    sp.classList.toggle('kosong', !f)
    const A = (o.ak?.(L) || []).concat(
      L.length > 1 && o.putar !== false ? [{ n: 'Putar', ik: 'putar', fn: () => cerita([...L].reverse(), { judul: j, sub: $('.sp-t p', h).textContent }) }] : [],
    )
    $('.sp-a', h).replaceChildren(
      ...A.map(a => {
        const b = buat(`<button class="${a.utama ? 'tu' : 'tl'}">${ikon(a.ik)}<span>${esc(a.n)}</span></button>`)
        b.onclick = a.fn
        return b
      }),
    )
  }
  isi()
  const lp = [saat('foto', isi), saat('album', isi), saat('album', () => g.segar())]
  if (o.segarSaat) lp.push(saat(o.segarSaat, () => (isi(), g.segar())))
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-lain]')
    if (!b) return
    const r = b.getBoundingClientRect()
    o.lain(r.right - 8, r.bottom + 6)
  })
  return {
    el: e,
    grid: g,
    album: o.album,
    tambahan: o.tambahan,
    kunci: v => g.kunci(v),
    sampulEl: o.sampul ? sp : null,
    tutup: () => {
      lp.forEach(f => f())
      g.hancur()
    },
  }
}
export const Halaman = {
  album: id => {
    // Isi memori diganti setiap kali dimuat ulang, jadi albumnya selalu dicari lagi.
    const a = () => D.album.find(x => x.id === id) || awal
    const awal = D.album.find(x => x.id === id)
    return (
      awal &&
      halamanIsi({
        get album() {
          return a()
        },
        judul: () => a().n,
        isi: () => isiAlbum(a()),
        sampul: () => sampulAlbum(a()),
        lain: (x, y) => menuAlbum(x, y, a()),
        ak: () =>
          a().aturan ? [{ n: 'Ubah aturan', ik: 'sulap', fn: () => albumPintar(a()) }] : [{ n: 'Tambah foto', ik: 'tambah', utama: 1, fn: () => pilihUntuk(a()) }],
        kosong: awal.aturan
          ? ['Belum ada yang cocok', 'Ubah aturannya supaya albumnya terisi.']
          : ['Album ini masih kosong', 'Tekan Tambah foto, atau seret foto dari grid ke album ini di menu samping.'],
      })
    )
  },
  'tempat-isi': k => {
    const isi = () => linimasa().filter(f => f.tp === k)
    const t = D.tempat.get(k)
    return (
      t &&
      halamanIsi({
        judul: () => t.n,
        sub: L => `${namaTempatPanjang(t)} · ${isi1(L)}`,
        isi,
        sampul: () => wakil(isi()),
        ak: L => (L.length ? [{ n: 'Buka di peta', ik: 'tempat', fn: () => Nav.ke('peta', L[0]) }] : []),
      })
    )
  },
  orang: id => {
    const o = halamanOrang(id)
    return o && halamanIsi(o)
  },
  hari: k => {
    const isi = () => linimasa().filter(f => f.hr >= k.dari && f.hr <= k.sampai)
    return halamanIsi({
      judul: () => k.n,
      isi,
      sampul: () => wakil(isi()),
      ak: L => [{ n: 'Jadikan album', ik: 'album', fn: () => jadikanAlbum(k.n, L) }],
    })
  },
  folder: id => {
    const i = () => D.folder.findIndex(f => f.id === id)
    const f = D.folder[i()]
    return (
      f &&
      halamanIsi({
        judul: () => f.n,
        isi: () => isiFolder(i()),
        sampul: () => wakil(isiFolder(i())),
        lain: (x, y) => menuFolder(x, y, D.folder[i()] || f),
      })
    )
  },
  favorit: () =>
    halamanIsi({ judul: () => 'Favorit', isi: favorit, kosong: ['Belum ada favorit', 'Tekan F saat memilih atau melihat foto, dan fotonya muncul di sini.'] }),
  video: () => halamanIsi({ judul: () => 'Video', isi: videoSaja, putar: false, kosong: ['Belum ada video', 'Video dari folder yang kamu tambahkan muncul di sini.'] }),
  bergerak: () => halamanIsi({ judul: () => 'Bergerak', isi: bergerak }),
  tangkapan: () => halamanIsi({ judul: () => 'Tangkapan layar', isi: tangkapan, putar: false }),
  arsip: () =>
    halamanIsi({
      judul: () => 'Arsip',
      sub: L => (L.length ? `${isi1(L)}, tidak tampil di Foto` : 'Kosong'),
      isi: arsip,
      kosong: ['Arsip kosong', 'Foto yang diarsipkan tidak tampil di Foto, tapi tetap ada di albumnya.'],
    }),
  sampah: () =>
    halamanIsi({
      judul: () => 'Sampah',
      sub: L => (L.length ? `${isi1(L)}. Filenya masih di tempatnya, sampai kamu menghapusnya dari sini.` : 'Kosong'),
      isi: sampah,
      putar: false,
      ak: L =>
        L.length
          ? [
              { n: 'Kembalikan semua', ik: 'ulang', fn: () => Aksi.pulih([...L]) },
              { n: 'Kosongkan', ik: 'buang', fn: () => Aksi.tuntas([...L]) },
            ]
          : [],
      kosong: ['Sampah kosong', 'Foto yang dibuang menunggu di sini. Potretku tidak pernah menghapusnya sendiri.'],
    }),
  terkunci: () => halamanKunci(),
  cari: x => halamanCari(x),
  pengaturan: x => halamanAtur(x),
  kembar: () => halamanKembar(),
}
const jadikanAlbum = (n, L) =>
  Aksi.buatAlbum(
    n,
    L.filter(f => D.peta.has(f.id)),
  ).then(id => pesan(`Album ${n} dibuat`, { ik: 'album', aksi: 'Buka', fn: () => Nav.ke('album', id) }), maaf)
const kerangka = (judul, isi, kelas = '') =>
  buat(
    `<section class="hal biasa ${kelas}"><header class="hal-a"><button class="tb" data-balik aria-label="Kembali">${ikon('kiri')}</button><b class="hal-j">${esc(judul)}</b><div class="hal-k"></div></header><div class="gulir hal-i">${isi}</div></section>`,
  )

// ================= Terkunci
function halamanKunci() {
  const e = kerangka(
    'Terkunci',
    `<div class="kunci-p"><button class="sidik" aria-label="Tahan untuk membuka"><svg viewBox="0 0 120 120"><circle cx="60" cy="60" r="54"/><circle class="maju" cx="60" cy="60" r="54" pathLength="100"/></svg>${ikon('kunci')}</button><h1>Tahan untuk membuka</h1><p>Isinya tidak muncul di Foto, pencarian, atau album. Ini menyembunyikan, bukan menyandikan: filenya tetap bisa dibuka lewat foldernya.</p></div>`,
  )
  let hi
  const h = { el: e, tutup: () => hi?.tutup() }
  const s = $('.sidik', e)
  const m = $('.maju', e)
  const pg = pegas(
    { t: 0 },
    n => {
      m.style.strokeDashoffset = 100 - n.t * 100
      s.style.transform = `scale(${1 + n.t * 0.08})`
    },
    { k: 30, r: 1 },
  )
  pg.set({ t: 0 })
  const buka = () => {
    if (hi) return
    hi = halamanIsi({
      judul: () => 'Terkunci',
      isi: terkunci,
      sub: L => (L.length ? `${isi1(L)}, hanya terlihat di sini` : 'Kosong'),
      kosong: ['Belum ada yang dikunci', 'Klik kanan sebuah foto, lalu pilih Kunci.'],
    })
    h.grid = hi.grid
    h.kunci = hi.kunci
    gerakkan(
      $('.kunci-p', e),
      [
        { opacity: 1, transform: 'none' },
        { opacity: 0, transform: 'scale(1.2)' },
      ],
      { lama: 240, tahan: 1 },
    ).then(() => {
      e.replaceChildren(...hi.el.childNodes)
      e.className = hi.el.className
      hi.grid._ukur()
      gerakkan(e, [{ opacity: 0 }, { opacity: 1 }], { lama: 240 })
    })
  }
  const tekan = v => {
    v.preventDefault?.()
    s.classList.add('tekan')
    const t0 = performance.now()
    const f = () => {
      if (!s.classList.contains('tekan')) return
      const t = (performance.now() - t0) / 750
      pg.berhenti()
      pg.set({ t: jepit(t, 0, 1) })
      t >= 1 ? buka() : requestAnimationFrame(f)
    }
    f()
  }
  const lepas = () => {
    s.classList.remove('tekan')
    if (!hi) pg.ke({ t: 0 }, { k: 200 })
  }
  s.addEventListener('pointerdown', tekan)
  s.addEventListener('pointerup', lepas)
  s.addEventListener('pointerleave', lepas)
  s.addEventListener('pointercancel', lepas)
  s.addEventListener('contextmenu', v => v.preventDefault())
  s.addEventListener('keydown', v => {
    if ((v.key === 'Enter' || v.key === ' ') && !v.repeat) tekan(v)
  })
  s.addEventListener('keyup', lepas)
  return h
}

// ================= Cari
function halamanCari(awal) {
  const e = buat(
    `<section class="hal cari-h"><header class="hal-a"><button class="tb" data-balik aria-label="Kembali">${ikon('kiri')}</button><div class="cari-b">${ikon('cari')}<div class="tok"></div><input id="cari" type="search" aria-label="Cari foto" autocomplete="off" enterkeyhint="search"><button class="tb" data-hps aria-label="Hapus pencarian" hidden>${ikon('tutup')}</button></div></header><div class="usul"></div><div class="gulir awal-c"></div><div class="hasil" hidden></div></section>`,
  )
  const inp = $('input', e)
  const tk = $('.tok', e)
  const us = $('.usul', e)
  const aw = $('.awal-c', e)
  const hs = $('.hasil', e)
  const hp = $('[data-hps]', e)
  const J = { orang: 'orang', tempat: 'tempat', tahun: 'kalender', bulan: 'kalender', jenis: 'video', album: 'album', folder: 'folder' }
  let chip = awal ? [awal] : []
  let g
  let H = []
  let salahSatu = false
  const isiAwal = () => {
    const A = daftarTempat()
    const th = linimasa()[0]?.th
    // Contohnya diambil dari isi galeri sendiri, jadi selalu ada hasilnya.
    const O = orangTampil().filter(o => o.n)
    const contoh = [
      O[0] && (th ? `${O[0].n} ${th}` : O[0].n),
      A[0] && th && `${A[0].n} ${th}`,
      videoSaja()[0] && `video ${videoSaja()[0].th}`,
      A[1]?.n,
      tangkapan().length && 'tangkapan layar',
      bergerak().length && 'bergerak',
      th && T.bulan(linimasa()[0].ts).toLowerCase(),
    ].filter(Boolean)
    const tahun = [...linimasa().reduce((m, f) => m.set(f.th, (m.get(f.th) || []).concat(m.get(f.th)?.length > 40 ? [] : f)), new Map())]
    aw.innerHTML = `${contoh.length ? `<h2>Coba cari</h2><div class="contoh">${contoh.map(q => `<button data-q="${esc(q)}">${ikon('cari')}${esc(q)}</button>`).join('')}</div>` : ''}${
      A.length
        ? `<h2>Tempat</h2><div class="hal-l">${A.slice(0, 12)
            .map(t => `<button data-c="tempat" data-k="${esc(t.n)}">${gbr(wakil(t.L))}<span>${esc(t.n)}</span></button>`)
            .join('')}</div>`
        : ''
    }${
      O.length
        ? `<h2>Orang</h2><div class="hal-l">${O.slice(0, 12)
            .map(o => `<button data-c="orang" data-k="${esc(o.uid)}"><img src="${potret(o)}" alt="" loading="lazy" draggable="false"><span>${esc(o.n)}</span></button>`)
            .join('')}</div>`
        : ''
    }${tahun.length ? `<h2>Tahun</h2><div class="hal-l">${tahun.map(([t, L]) => `<button data-c="tahun" data-k="${t}">${gbr(wakil(L))}<span>${t}</span></button>`).join('')}</div>` : ''}`
  }
  const cari = () => {
    tk.innerHTML = chip.map((c, i) => `<button class="chip on" data-x="${i}" aria-label="Hapus ${esc(c.n)}">${ikon(J[c.j])}${esc(c.n)}${ikon('tutup')}</button>`).join('')
    inp.placeholder = chip.length ? 'Tambah saringan' : 'Orang, tempat, tahun, bulan, album, atau nama file'
    const t = inp.value.trim()
    const ada = chip.length || t
    hp.hidden = !ada
    aw.hidden = !!ada
    hs.hidden = !ada
    const u = t ? usul(t).filter(k => !chip.some(c => c.j === k.j && c.k === k.k)) : []
    us.innerHTML = u.map(k => `<button data-c="${k.j}" data-k="${esc(k.k)}">${ikon(J[k.j])}<b>${esc(k.n)}</b></button>`).join('')
    us.hidden = !u.length
    if (!ada) return
    const r = urai(t)
    H = saring([...chip, ...r.dapat], r.sisa, salahSatu)
    const berdua = [...chip, ...r.dapat].filter(c => c.j === 'orang').length > 1
    if (r.sisa) muatNama().then(() => (namaSudah ? 0 : ((namaSudah = true), cari())))
    if (!g) {
      g = new Grid(
        hs,
        opsiGrid({
          isi: () => H,
          atas: buat('<div class="hs-k"></div>'),
          padat: () => 2,
          simpanPadat: () => {},
          kosong: `<div>${kawung()}<h2>Tidak ada yang cocok</h2><p>Hapus salah satu saringan, atau coba kata lain seperti nama kota, tahun, atau nama file.</p></div>`,
        }),
      )
    } else {
      g.gulir.scrollTop = 0
      g.segar({ geser: 1 })
    }
    $('.hs-k', hs).innerHTML =
      `<b>${H.length ? isi1(H) : ''}</b>${berdua ? `<button class="tl ${salahSatu ? 'on' : ''}" data-satu aria-pressed="${salahSatu}">${ikon('orang')}<span>${salahSatu ? 'Cukup salah satu' : 'Bersama-sama'}</span></button>` : ''}${H.length > 1 ? `<button class="tl" data-jadi>${ikon('album')}<span>Jadikan album</span></button>` : ''}`
  }
  let namaSudah = false
  const pasang = (j, k) => {
    const m = kamus().find(x => x.j === j && String(x.k) === k)
    if (m && !chip.some(c => c.j === m.j && c.k === m.k)) chip.push(m)
    cari()
    inp.focus()
  }
  inp.oninput = tunda(cari, 70)
  inp.onkeydown = v => {
    if (v.key === 'Backspace' && !inp.value && chip.length) {
      chip.pop()
      cari()
    }
    if (v.key === 'Enter') {
      const r = urai(inp.value)
      if (r.dapat.length) {
        r.dapat.forEach(k => {
          if (!chip.some(c => c.j === k.j && c.k === k.k)) chip.push(k)
        })
        inp.value = r.sisa
        cari()
      } else if (us.firstChild && !us.hidden) us.firstChild.click()
      else inp.blur()
    }
    if (v.key === 'ArrowDown') {
      v.preventDefault()
      inp.blur()
      g?.keFokus(0)
    }
  }
  const judul = () => {
    const r = urai(inp.value)
    return [...chip, ...r.dapat].map(c => c.n).concat(r.sisa ? [cap(r.sisa)] : [])
  }
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-c],[data-q],[data-x],[data-hps],[data-jadi],[data-satu]')
    if (!b) return
    const d = b.dataset
    if (d.c) {
      if (b.closest('.usul')) {
        const a = inp.value.trim().split(/\s+/)
        inp.value = usul(inp.value).some(x => x.j === d.c && String(x.k) === d.k) ? '' : a.slice(0, -1).join(' ')
      }
      pasang(d.c, d.k)
    }
    if (d.q) {
      const r = urai(d.q)
      chip = r.dapat
      inp.value = r.sisa
      cari()
    }
    if (d.x) {
      chip.splice(+d.x, 1)
      cari()
    }
    if ('hps' in d) {
      chip = []
      inp.value = ''
      cari()
      inp.focus()
    }
    if ('satu' in d) {
      salahSatu = !salahSatu
      cari()
    }
    if ('jadi' in d) jadikanAlbum(judul().join(', ').slice(0, 60), H)
  })
  isiAwal()
  cari()
  const lp = [
    saat('foto', () => {
      isiAwal()
      const r = urai(inp.value)
      if (chip.length || inp.value) H = saring([...chip, ...r.dapat], r.sisa, salahSatu)
      g?.segar()
    }),
    saat('orang', isiAwal),
  ]
  return {
    el: e,
    get grid() {
      return g
    },
    kunci: v => g && !hs.hidden && document.activeElement !== inp && g.kunci(v),
    tampil: () => inp.focus({ preventScroll: true }),
    tutup: () => {
      lp.forEach(f => f())
      g?.hancur()
    },
  }
}

// ================= Foto mirip
function halamanKembar() {
  const e = kerangka(
    'Foto mirip',
    '<div class="kolom"><p class="ket">Jepretan yang berdekatan dan mirip dikumpulkan di sini. Yang bertanda disimpan, sisanya masuk Sampah kalau kamu setuju.</p><div class="kb-l"></div></div>',
  )
  const w = $('.kb-l', e)
  const lewat = new Set()
  let G = null
  const isi = () => {
    if (!G) return (w.innerHTML = '<p class="ket tengah">Mencari foto yang mirip</p>')
    const A = G.map(g => ({ k: g[0], L: g.map(i => D.peta.get(i)).filter(f => f && !f.sph && !f.knc) })).filter(g => g.L.length > 1 && !lewat.has(g.k))
    w.innerHTML = A.length
      ? A.slice(0, 60)
          .map(g => {
            const s = g.L.find(f => f.fav) || g.L.reduce((a, b) => (b.w * b.h > a.w * a.h ? b : a))
            return `<section class="kartu kb" data-g="${g.k}"><div class="kb-f">${g.L.map(f => `<label title="Klik dua kali untuk melihat"><input type="checkbox" value="${f.id}" ${f === s ? 'checked' : ''}>${gbr(f)}<i>${ikon('cek')}</i></label>`).join('')}</div><div class="kb-a"><small>${[T.pendek(g.L[0].ts), esc(namaTempat(g.L[0]))].filter(Boolean).join(', ')}</small><button class="tl" data-l>Simpan semua</button><button class="tu" data-y>Buang yang lain</button></div></section>`
          })
          .join('') + (A.length > 60 ? `<p class="ket tengah">Dan ${angka(A.length - 60)} kumpulan lagi.</p>` : '')
      : `<div class="kosong-b"><div>${kawung()}<h2>Sudah rapi</h2><p>Tidak ada foto mirip yang perlu dipilih.</p></div></div>`
  }
  isi()
  panggil('mirip').then(x => {
    G = x
    isi()
  }, maaf)
  const lp = saat('foto', isi)
  w.ondblclick = v => {
    const i = $('input', v.target.closest('label') || e)
    const s = v.target.closest('[data-g]')
    if (!i || !s) return
    const L = $$('input', s).map(i => D.peta.get(+i.value))
    bukaFoto(
      L,
      L.findIndex(f => f.id === +i.value),
      { sumber: () => L.filter(f => !f.sph), rect: id => $(`input[value="${id}"]`, s)?.closest('label').getBoundingClientRect() },
    )
  }
  w.onclick = v => {
    const s = v.target.closest('[data-g]')
    if (!s) return
    const pergi = f =>
      gerakkan(
        s,
        [
          { opacity: 1, transform: 'none' },
          { opacity: 0, transform: 'translateX(40px)' },
        ],
        { lama: 220, tahan: 1 },
      ).then(f)
    if (v.target.closest('[data-l]'))
      pergi(() => {
        lewat.add(+s.dataset.g)
        isi()
      })
    if (v.target.closest('[data-y]')) {
      const b = $$('input', s)
        .filter(i => !i.checked)
        .map(i => D.peta.get(+i.value))
        .filter(Boolean)
      if (!b.length || b.length === $$('input', s).length)
        return pesan(b.length ? 'Tandai minimal satu yang disimpan' : 'Hilangkan tanda pada foto yang mau dibuang', { ik: 'dobel' })
      pergi(() => Aksi.buang(b))
    }
  }
  return { el: e, tutup: lp }
}

// ================= Pengaturan
function halamanAtur() {
  const e = kerangka(
    'Pengaturan',
    `<div class="kolom"><section class="kartu"><h2>Folder foto</h2><p class="ket">Potretku membaca foto di folder ini dan semua folder di dalamnya. File aslinya tidak pernah dipindah atau diubah.</p><div class="at-s brs-l"></div><div class="kt-t"><button class="tl" data-a="tambah">${ikon('tambah')}<span>Tambah folder</span></button><button class="tl" data-a="pindai">${ikon('ulang')}<span>Pindai ulang</span></button></div></section>
    <div class="at-nas"></div>
    <div class="at-wajah"></div>
    <section class="kartu"><h2>Tampilan</h2>${pilihan(
      'at-tema',
      'Tema',
      [
        ['ikut', 'Ikut komputer'],
        ['terang', 'Terang'],
        ['gelap', 'Gelap'],
      ],
      S.tema,
    )}<fieldset class="ruas aks"><legend>Warna</legend><div>${[
      ['kesumba', 'Kesumba'],
      ['nila', 'Nila'],
      ['pandan', 'Pandan'],
      ['kunyit', 'Kunyit'],
      ['arang', 'Arang'],
    ]
      .map(([k, n]) => `<label title="${n}"><input type="radio" name="at-aks" value="${k}" ${S.aksen === k ? 'checked' : ''}><span class="aks-${k}">${n}</span></label>`)
      .join('')}</div></fieldset>${pilihan(
      'at-bentuk',
      'Bentuk grid',
      [
        ['alami', 'Mengikuti foto'],
        ['kotak', 'Kotak rata'],
      ],
      S.bentuk,
    )}${pilihan(
      'at-celah',
      'Jarak antar foto',
      [
        ['rapat', 'Rapat'],
        ['lega', 'Lega'],
      ],
      S.celah,
    )}${pilihan(
      'at-gerak',
      'Animasi',
      [
        ['penuh', 'Penuh'],
        ['ringan', 'Ringan'],
        ['mati', 'Mati'],
      ],
      S.gerak,
    )}${saklar('at-kilas', 'Kilas balik di atas Foto', 'Foto lama yang layak dilihat lagi', S.kilas)}</section>
    <section class="kartu"><h2>Yang tampil di Foto</h2><div class="at-f"></div></section>
    <div class="at-baru"></div>
    <section class="kartu"><h2>Lainnya</h2><div class="brs-l"><button class="brs" data-pergi="kembar"><i class="petak plus">${ikon('dobel')}</i><span><b>Foto mirip</b><small>Pilih yang terbaik dari jepretan beruntun</small></span>${ikon('kanan')}</button><button class="brs" data-a="pintas"><i class="petak plus">${ikon('keyboard')}</i><span><b>Pintasan keyboard</b><small>Tekan ? kapan saja untuk melihatnya</small></span>${ikon('kanan')}</button><button class="brs" data-a="kredit"><i class="petak plus">${ikon('info')}</i><span><b>Sumber data</b><small>Peta, nama tempat, dan huruf</small></span>${ikon('kanan')}</button></div></section>
    <div class="merek">${kawung()}<b>Potretku</b><small>Versi ${esc(D.aplikasi)}</small></div></div>`,
  )
  const nas = kartuNas()
  $('.at-nas', e).replaceWith(nas.el)
  const wj = kartuWajah()
  $('.at-wajah', e).replaceWith(wj.el)
  $('.at-baru', e).replaceWith(kartuPembaruan())
  const sb = () => {
    $('.at-s', e).innerHTML = D.sumber
      .map(
        (s, i) =>
          `<div class="brs statis"><i class="petak plus">${ikon(s.baca ? 'nas' : 'folder')}</i><span><b>${esc(
            s.alamat.split(/[\\/]/).filter(Boolean).pop() || s.alamat,
          )}</b><small class="patah">${esc(s.alamat)}${s.ada ? (s.baca ? '<br>Folder jaringan, hanya dibaca' : '') : '<br>Sedang tidak tersambung, fotonya tetap tercatat'}</small></span><button class="tl kecil" data-lepas="${i}">Lepas</button></div>`,
      )
      .join('')
  }
  const fo = () => {
    $('.at-f', e).innerHTML =
      daftarFolder()
        .map(f => saklar('tp-' + f.id, f.n, `${isi1(f.L)} · ${folderNas(f) ? jalurNas(f.jalur) : f.jalur}`, !f.sembunyi))
        .join('') || '<p class="ket">Belum ada folder.</p>'
  }
  sb()
  fo()
  const lp = [saat('sumber', sb), saat('foto', fo), nas.tutup, wj.tutup]
  e.addEventListener('change', v => {
    const { name: n, value: x, id: i, checked: y } = v.target
    const k = { 'at-tema': 'tema', 'at-aks': 'aksen', 'at-bentuk': 'bentuk', 'at-celah': 'celah', 'at-gerak': 'gerak' }[n]
    if (k) aturSetelan({ [k]: x })
    if (['tema', 'aksen', 'gerak'].includes(k)) terapTema()
    if (i === 'at-kilas') aturSetelan({ kilas: y })
    const f = i.startsWith('tp-') && D.folder.find(f => 'tp-' + f.id === i)
    if (f) sembunyikan(f, !y)
  })
  e.addEventListener('click', async v => {
    const c = v.target.closest('[data-lepas]')
    const a = v.target.closest('[data-a]')?.dataset.a
    if (c) {
      const s = D.sumber[c.dataset.lepas]
      if (
        await tanya({
          judul: 'Lepas folder ini?',
          teks: 'Fotonya hilang dari Potretku, termasuk dari favorit dan album. File aslinya tetap ada di foldernya.',
          ya: 'Lepas',
          bahaya: 1,
        })
      )
        ubah('sumber_lepas', { alamat: s.alamat }).then(muat, maaf)
    }
    if (a === 'tambah') tambahFolder()
    if (a === 'pindai') panggil('pindai').then(() => pesan('Memeriksa foto baru', { ik: 'ulang' }), maaf)
    if (a === 'pintas') pintasan()
    if (a === 'kredit') kredit()
  })
  return { el: e, tutup: () => lp.forEach(f => f()) }
}
export function pintasan() {
  const c = D.sistem === 'macos' ? '⌘' : 'Ctrl'
  const P = [
    ['1 sampai 4', 'Foto, Tempat, Orang, Album'],
    ['/', 'Cari'],
    ['Panah', 'Pindah antar foto'],
    ['Enter', 'Buka foto'],
    ['Spasi atau X', 'Pilih foto'],
    ['Shift + klik', 'Pilih serentang'],
    ['+ dan −', 'Ubah kerapatan atau zoom'],
    ['F', 'Favorit'],
    ['B', 'Tambah ke album'],
    ['E', 'Edit'],
    ['I', 'Info foto'],
    ['W', 'Nama orang di foto'],
    ['S', 'Simpan salinan'],
    ['Delete', 'Buang ke Sampah'],
    [`${c} + A`, 'Pilih semua'],
    [`${c} + C`, 'Salin foto'],
    [`${c} + Z`, 'Urungkan'],
    ['T', 'Lompat ke tanggal'],
    ['Esc', 'Tutup atau kembali'],
  ]
  lembar(
    `<dl class="pintas">${P.map(
      ([k, n]) =>
        `<div><dt>${k
          .split(/ (atau|dan|sampai|\+) /)
          .map((x, i) => (i % 2 ? ` ${x} ` : `<kbd>${esc(x)}</kbd>`))
          .join('')}</dt><dd>${n}</dd></div>`,
    ).join('')}</dl><p class="ket">Klik kanan foto untuk menu. Seret foto ke album di samping, atau keluar jendela untuk menyalinnya.</p>`,
    { judul: 'Pintasan keyboard' },
  )
}
function kredit() {
  lembar(
    '<div class="kredit"><p>Garis pantai, batas, dan jalan di peta dari Natural Earth, bebas dipakai siapa saja.</p><p>Nama kota dan daerah dari GeoNames, berlisensi CC BY 4.0.</p><p>Huruf Plus Jakarta Sans dari Tokotype, berlisensi SIL OFL 1.1.</p><p>Peta dan nama tempat tersimpan di dalam aplikasi, jadi lokasi fotomu tidak pernah dikirim ke mana pun.</p></div>',
    { judul: 'Sumber data', kelas: 'kecil' },
  )
}
