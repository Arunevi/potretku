// Orang: daftar wajah yang dikenali, halaman tiap orang, dan wajah di dalam foto.
import { D, saat, esc, angka, norm, dariUid, isiOrang, namaOrang, potret, ubah, muatOrang, lapor } from './data.js'
import { panggil } from './api.js'
import { $, buat, lembar, menu, pesan, tanya, saklar } from './ui.js'
import { gerakkan } from './gerak.js'
import { ikon, kawung } from './ikon.js'
import { jml } from './aksi.js'
import { cerita } from './cerita.js'
import { Nav } from './app.js'
import { Pilih } from './pilih.js'

const maaf = e => pesan(e.message, { ik: 'info', lama: 6000 })
const wajah = (o, x = '') => `<i class="or-p ${x}">${o ? `<img src="${potret(o)}" alt="" loading="lazy" decoding="async" draggable="false">` : ikon('orang')}</i>`
const cariId = id => D.orang.find(o => o.id === id)
export const orangTampil = () => D.orang.filter(o => !o.sembunyi)

/** Setiap keputusan tentang orang bisa diurungkan, termasuk akibatnya pada wajah lain. */
async function catat(nama, isi, kata, ik = 'orang') {
  try {
    const h = await ubah(nama, isi)
    await muatOrang()
    if (kata)
      pesan(kata, {
        ik,
        aksi: 'Urungkan',
        fn: () => ubah('orang_urung', { id: h.urung }).then(muatOrang, maaf),
      })
    return true
  } catch (e) {
    maaf(e)
    return false
  }
}

export const Orang = {
  async nama(o) {
    const n = await tanya({ judul: o.n ? 'Ganti nama' : 'Siapa ini?', isian: 'Nama', nilai: o.n, tempat: 'Misalnya Naya', ya: 'Simpan' })
    if (!n || n === o.n) return
    const kembar = D.orang.find(x => x.id !== o.id && x.n && norm(x.n) === norm(n))
    if (
      kembar &&
      (await tanya({ judul: `Gabungkan dengan ${kembar.n}?`, teks: `Sudah ada ${kembar.n} dengan ${jml(isiOrang(kembar))}. Kalau orangnya sama, fotonya dijadikan satu.`, ya: 'Gabungkan' }))
    )
      return Orang.gabung(o, kembar)
    catat('orang_nama', { id: o.id, teks: n }, o.n ? `${o.n} menjadi ${n}` : `Diberi nama ${n}`)
  },
  semat: o => catat('orang_semat', { id: o.id, ya: !o.semat }, o.semat ? `${namaOrang(o)} tidak lagi di depan` : `${namaOrang(o)} selalu di depan`, 'pin'),
  sembunyi: o =>
    catat('orang_sembunyi', { id: o.id, ya: !o.sembunyi }, o.sembunyi ? `${namaOrang(o)} tampil lagi` : `${namaOrang(o)} disembunyikan. Fotonya tetap ada.`, 'sembunyi'),
  /** Semua foto `dari` menjadi milik `ke`. */
  gabung: (dari, ke) => catat('orang_gabung', { id: ke.id, ids: [dari.id] }, `Digabung ke ${namaOrang(dari.n && !ke.n ? dari : ke)}`, 'gabung'),
  beda: (a, b) => catat('orang_beda', { id: a.id, orang: b.id }, 'Dicatat sebagai dua orang berbeda'),
  sampul: (o, f) => catat('orang_sampul', { id: o.id, ids: [f.id] }, 'Potretnya diganti', 'pin'),
  bukan(o, L) {
    Pilih.kosong()
    return catat('orang_bukan', { id: o.id, ids: L.map(f => f.id) }, `${jml(L)} dikeluarkan dari ${namaOrang(o)}`)
  },
  async gabungDengan(o) {
    const k = await pilihOrang(`Gabungkan ${o.n || 'orang ini'} dengan`, { kecuali: o.id })
    if (!k) return
    // Yang bernama dipertahankan.
    o.n && !k.n ? Orang.gabung(k, o) : Orang.gabung(o, k)
  },
  menu(x, y, o) {
    menu(x, y, [
      { n: o.n ? 'Ganti nama' : 'Beri nama', ik: 'edit', fn: () => Orang.nama(o) },
      { n: o.semat ? 'Lepas sematan' : 'Sematkan di depan', ik: 'pin', fn: () => Orang.semat(o) },
      { n: 'Gabungkan dengan orang lain', ik: 'gabung', fn: () => Orang.gabungDengan(o) },
      { n: 'Putar fotonya', ik: 'putar', fn: () => cerita([...isiOrang(o)].reverse(), { judul: namaOrang(o), sub: jml(isiOrang(o)) }) },
      '-',
      { n: o.sembunyi ? 'Tampilkan lagi' : 'Sembunyikan', ik: 'sembunyi', fn: () => Orang.sembunyi(o) },
    ])
  },
}

/** Memilih orang yang sudah ada. Dengan `baru`, boleh juga mengetik nama baru: hasilnya `{ teks }`. */
export function pilihOrang(judul, { kecuali, baru } = {}) {
  return new Promise(ok => {
    let hasil = null
    const l = lembar(
      `<div class="pilih-tmp"><label class="cari-k">${ikon(baru ? 'orang' : 'cari')}<input autofocus placeholder="${baru ? 'Nama' : 'Cari nama'}" aria-label="Nama" maxlength="60" autocomplete="off"></label><div class="daftar-album"></div></div>`,
      { judul, tinggi: '70%', tutupSaat: () => ok(hasil) },
    )
    const w = $('.daftar-album', l.el)
    const inp = $('input', l.el)
    let A = []
    const isi = () => {
      const q = norm(inp.value.trim())
      A = D.orang.filter(o => o.id !== kecuali && (q ? o.n && norm(o.n).includes(q) : o.n || !baru)).slice(0, 80)
      const persis = A.some(o => norm(o.n) === q)
      w.innerHTML =
        (baru && q && !persis ? `<button class="brs" data-baru><i class="petak plus">${ikon('tambah')}</i><span><b>${esc(inp.value.trim())}</b><small>Orang baru</small></span></button>` : '') +
        (A.map(o => `<button class="brs" data-o="${o.id}">${wajah(o)}<span><b>${esc(namaOrang(o))}</b><small>${jml(isiOrang(o))}</small></span></button>`).join('') ||
          (baru && q ? '' : `<p class="ket tengah">${baru ? 'Ketik namanya.' : 'Tidak ada yang cocok.'}</p>`))
    }
    isi()
    inp.oninput = isi
    inp.onkeydown = e => {
      if (e.key === 'Enter') $('.brs', w)?.click()
    }
    w.onclick = e => {
      const b = e.target.closest('.brs')
      if (!b) return
      hasil = b.dataset.o ? cariId(+b.dataset.o) : { teks: inp.value.trim() }
      l.tutup()
    }
  })
}

// ================= tab Orang
export function layarOrang() {
  const e = buat(
    `<section class="layar orang" aria-label="Orang"><header class="atas"><h1>Orang</h1><span class="or-st" role="status"></span></header><div class="gulir isi"></div></section>`,
  )
  const w = $('.isi', e)
  const st = $('.or-st', e)
  const lewat = new Set()
  let semua = false
  let basi = false
  let t = ''
  const kartu = o =>
    `<button class="or" data-o="${o.id}" title="${esc(namaOrang(o))}">${wajah(o)}<b>${o.semat ? ikon('pin') : ''}<span class="elip">${esc(o.n || 'Beri nama')}</span></b><small>${jml({ length: o.ids.length })}</small></button>`
  const isi = () => {
    if (e.hidden) return (basi = true)
    basi = false
    const nyala = D.keadaan?.orang?.nyala !== false
    const L = orangTampil()
    const bernama = L.filter(o => o.n || o.semat)
    const belum = L.filter(o => !o.n && !o.semat)
    const tutup = D.orang.filter(o => o.sembunyi)
    const p = D.tanya.map(([a, b]) => [cariId(a), cariId(b)]).find(([a, b]) => a && b && !lewat.has(a.id + '/' + b.id))
    const h = !nyala
      ? `<div class="kosong-b"><div>${kawung()}<h2>Pengenalan wajah mati</h2><p>Potretku tidak mencari wajah di fotomu. Kalau dinyalakan, semuanya dikerjakan di komputer ini.</p><button class="tu" data-nyala>Nyalakan</button></div></div>`
      : !D.orang.length
        ? `<div class="kosong-b"><div>${kawung()}<h2>Belum ada orang</h2><p>Potretku sedang mencari wajah di fotomu. Orang yang muncul di tiga foto atau lebih tampil di sini.</p></div></div>`
        : `${
            p
              ? `<section class="kartu or-t" data-a="${p[0].id}" data-b="${p[1].id}"><h2>Orang yang sama?</h2><div class="or-dua">${p.map(o => `<button data-o="${o.id}">${wajah(o, 'besar')}<b>${esc(namaOrang(o))}</b><small>${jml({ length: o.ids.length })}</small></button>`).join('')}</div><div class="kt-t"><button class="tl" data-j="lewat">Lewati</button><button class="tl" data-j="beda">Bukan</button><button class="tu" data-j="sama">Ya, sama</button></div></section>`
              : ''
          }${bernama.length ? `<div class="or-g">${bernama.map(kartu).join('')}</div>` : ''}${
            belum.length ? `<h2>Belum bernama</h2><div class="or-g">${belum.slice(0, 200).map(kartu).join('')}</div>` : ''
          }${tutup.length ? `<h2>${semua ? 'Disembunyikan' : ''}</h2>${semua ? `<div class="or-g redup">${tutup.map(kartu).join('')}</div>` : ''}<button class="tl or-s" data-semua>${semua ? 'Tutup yang disembunyikan' : `Lihat ${angka(tutup.length)} yang disembunyikan`}</button>` : ''}`
    if (h === t) return
    const s = w.scrollTop
    w.innerHTML = t = h
    w.scrollTop = s
  }
  const status = () => {
    const k = D.keadaan?.orang
    st.textContent = k?.nyala && k.jalan && k.sisa ? `Mencari wajah, tersisa ${angka(k.sisa)} foto` : ''
  }
  let nyala
  const lp = [
    saat('orang', isi),
    saat('foto', isi),
    saat('keadaan', () => {
      status()
      if (nyala !== D.keadaan?.orang?.nyala) {
        nyala = D.keadaan?.orang?.nyala
        isi()
      }
    }),
  ]
  isi()
  status()
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-j],[data-nyala],[data-semua],[data-o]')
    if (!b) return
    const d = b.dataset
    if ('nyala' in d) return nyalakanWajah(true)
    if ('semua' in d) {
      semua = !semua
      return isi()
    }
    if (d.j) {
      const k = b.closest('.or-t')
      const [x, y] = [cariId(+k.dataset.a), cariId(+k.dataset.b)]
      gerakkan(
        $('.or-dua', k),
        [
          { opacity: 1, transform: 'none' },
          { opacity: 0, transform: d.j === 'sama' ? 'scale(.8)' : 'translateX(30px)' },
        ],
        { lama: 180 },
      )
      if (d.j === 'sama') return Orang.gabung(x, y)
      if (d.j === 'beda') return Orang.beda(x, y)
      lewat.add(x.id + '/' + y.id)
      return isi()
    }
    const o = cariId(+d.o)
    if (!o) return
    if (!o.n && v.target.closest('.or > b')) return Orang.nama(o)
    Nav.ke('orang', o.id, { dari: $('.or-p', b) })
  })
  e.addEventListener('contextmenu', v => {
    const o = cariId(+v.target.closest('[data-o]')?.dataset.o)
    if (!o) return
    v.preventDefault()
    Orang.menu(v.clientX, v.clientY, o)
  })
  return { el: e, masuk: () => basi && isi(), tutup: () => lp.forEach(f => f()) }
}

/** Isi untuk halaman satu orang, dipakai `halamanIsi`. */
export function halamanOrang(id) {
  const awal = cariId(id)
  // Kalau orangnya digabung, halamannya berlanjut ke yang mewakilinya.
  const o = () => cariId(id) || dariUid(awal.uid) || awal
  return (
    awal && {
      judul: () => namaOrang(o()),
      isi: () => isiOrang(o()),
      sampul: () => D.peta.get(o().foto),
      gambar: () => potret(o()),
      kelas: 'orang-h',
      segarSaat: 'orang',
      lain: (x, y) => Orang.menu(x, y, o()),
      ak: () => [{ n: o().n ? 'Ganti nama' : 'Beri nama', ik: 'edit', utama: !o().n, fn: () => Orang.nama(o()) }],
      tambahan: L => [
        { n: `Ini bukan ${o().n || 'dia'}`, ik: 'tutup', fn: () => Orang.bukan(o(), L) },
        ...(L.length === 1 ? [{ n: 'Jadikan potretnya', ik: 'pin', fn: () => Orang.sampul(o(), L[0]) }] : []),
      ],
      kosong: ['Tidak ada fotonya lagi', 'Foto orang ini mungkin sudah digabung ke orang lain.'],
    }
  )
}

export const nyalakanWajah = ya =>
  panggil('wajah_nyala', { ya }).then(() => {
    if (D.keadaan?.orang) D.keadaan.orang.nyala = ya
    lapor('keadaan', D.keadaan)
    pesan(ya ? 'Mencari wajah di latar belakang' : 'Tidak mencari wajah lagi', { ik: 'wajah' })
  }, maaf)

/** Kartu di Pengaturan. */
export function kartuWajah() {
  const e = buat('<section class="kartu"><h2>Orang</h2><div></div></section>')
  let t = ''
  const isi = () => {
    const k = D.keadaan?.orang
    const n = orangTampil().filter(o => o.n).length
    const s = !k?.nyala ? 'Mati' : k.jalan && k.sisa ? `Tersisa ${angka(k.sisa)} dari ${angka(k.semua)} foto` : `${angka(k.semua)} foto diperiksa, ${angka(n)} orang bernama`
    const h = `${saklar('at-wajah', 'Kenali wajah', s, k?.nyala !== false)}<p class="ket">Dikerjakan di komputer ini. Hasilnya hanya disimpan di perangkatmu, dan di NAS-mu kalau tersambung, supaya nama orangnya sama di semua perangkat.</p>`
    if (h !== t) e.lastElementChild.innerHTML = t = h
  }
  isi()
  const lp = [saat('keadaan', isi), saat('orang', isi)]
  e.addEventListener('change', v => {
    if (v.target.id !== 'at-wajah') return
    v.stopPropagation()
    nyalakanWajah(v.target.checked)
  })
  return { el: e, tutup: () => lp.forEach(f => f()) }
}

// ================= wajah di dalam foto
export const wajahDi = f => panggil('wajah', { id: f.id })

/** Kotak wajah di atas foto yang sedang dibuka. `w` adalah bingkai fotonya. */
export class KotakWajah {
  constructor(f, w, { lihat }) {
    Object.assign(this, { f, lihat })
    this.e = buat('<div class="wj-l"></div>')
    w.append(this.e)
    this.lepas = saat('orang', () => this.isi())
    // Penampil ikut mendengar sentuhan di bawahnya, jadi yang mengenai kotak berhenti di sini.
    this.e.addEventListener('pointerdown', v => {
      if (this.gambar) return this._gambar(v)
      if (v.target.closest('button')) v.stopPropagation()
    })
    this.e.onclick = v => {
      const b = v.target.closest('[data-w]')
      const x = b && this.L.find(x => x.id === +b.dataset.w)
      if (!x) return
      v.stopPropagation()
      this.pilih(x, v.clientX, v.clientY)
    }
    this.isi()
  }
  async isi() {
    const L = await wajahDi(this.f).catch(() => null)
    if (!L || !this.e.isConnected) return
    this.L = L
    this.e.replaceChildren(
      ...L.map(x => {
        const b = buat(`<button class="wj ${x.n ? '' : 'baru'}" data-w="${x.id}"><span>${x.n ? esc(x.n) : ikon('tambah')}</span></button>`)
        b.setAttribute('aria-label', x.n || 'Beri nama')
        this._letak(b, x.k)
        return b
      }),
    )
    if (!L.length && !this.sudah) pesan('Belum ada wajah di foto ini', { ik: 'wajah', aksi: 'Tandai', fn: () => this.tandai() })
    this.sudah = true
  }
  _letak(b, [x, y, w, h]) {
    Object.assign(b.style, { left: x * 100 + '%', top: y * 100 + '%', width: w * 100 + '%', height: h * 100 + '%' })
  }
  pilih(x, cx, cy) {
    const o = cariId(x.o)
    if (!x.n)
      return menu(cx, cy, [
        { n: 'Beri nama', ik: 'edit', fn: () => (o ? this.namai(o, x) : this.siapa(x)) },
        ...(o ? [{ n: 'Lihat foto lainnya', ik: 'foto', fn: () => this.lihat(o.id) }] : []),
        { n: 'Bukan wajah', ik: 'tutup', fn: () => catat('wajah_buang', { id: x.id }, 'Tandanya dihapus', 'wajah') },
      ])
    menu(cx, cy, [
      { n: `Lihat foto ${x.n}`, ik: 'foto', fn: () => this.lihat(x.o) },
      { n: 'Ini orang lain', ik: 'orang', fn: () => this.siapa(x) },
      { n: `Bukan ${x.n}`, ik: 'tutup', fn: () => catat('wajah_bukan', { id: x.id }, `Dikeluarkan dari ${x.n}`) },
      { n: 'Bukan wajah', ik: 'buang', fn: () => catat('wajah_buang', { id: x.id }, 'Tandanya dihapus', 'wajah') },
    ])
  }
  /** Seluruh kelompoknya mendapat nama itu, bukan hanya wajah yang ini. */
  async namai(o, x) {
    const p = await pilihOrang('Siapa ini?', { baru: true, kecuali: o.id })
    if (!p) return
    p.id ? Orang.gabung(o, p) : catat('orang_nama', { id: o.id, teks: p.teks }, `Diberi nama ${p.teks}`)
  }
  async siapa(x) {
    const p = await pilihOrang('Siapa ini?', { baru: true, kecuali: x.o })
    if (p) catat('wajah_orang', { id: x.id, orang: p.id ?? null, teks: p.teks || '' }, `Ditandai sebagai ${p.n || p.teks}`)
  }
  tandai() {
    this.gambar = true
    this.e.classList.add('gambar')
    pesan('Tarik kotak di sekitar wajahnya', { ik: 'wajah', lama: 5000 })
  }
  _gambar(v) {
    v.stopPropagation()
    v.preventDefault()
    const r = this.e.getBoundingClientRect()
    const di = p => [Math.min(1, Math.max(0, (p.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (p.clientY - r.top) / r.height))]
    const [x0, y0] = di(v)
    const b = buat('<div class="wj baru"></div>')
    this.e.append(b)
    let k = [x0, y0, 0, 0]
    const gerak = p => {
      const [x, y] = di(p)
      k = [Math.min(x, x0), Math.min(y, y0), Math.abs(x - x0), Math.abs(y - y0)]
      this._letak(b, k)
    }
    const usai = async () => {
      removeEventListener('pointermove', gerak)
      removeEventListener('pointerup', usai)
      if (k[2] * r.width < 12 || k[3] * r.height < 12) return b.remove()
      this.gambar = false
      this.e.classList.remove('gambar')
      const p = await pilihOrang('Siapa ini?', { baru: true })
      if (p) await catat('wajah_gambar', { id: this.f.id, kotak: k, orang: p.id ?? null, teks: p.teks || '' }, `Ditandai sebagai ${p.n || p.teks}`)
      b.remove()
    }
    addEventListener('pointermove', gerak)
    addEventListener('pointerup', usai)
  }
  hancur() {
    this.lepas()
    this.e.remove()
  }
}
