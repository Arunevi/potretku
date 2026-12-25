// Semua tindakan pada foto, dipakai dari grid, penampil, menu, dan papan ketik.
import { D, S, T, lapor, esc, angka, ukuran, isiAlbum, sampulAlbum, latar, namaTempatPanjang, muat, ubah, aturSetelan, diNas } from './data.js'
import { panggil } from './api.js'
import { $, lembar, menu, pesan, tanya, saklar, pilihan, tunda } from './ui.js'
import { ikon } from './ikon.js'
import { Pilih } from './pilih.js'

export const jml = L => (L.length === 1 ? (L[0]?.v ? '1 video' : '1 foto') : angka(L.length) + (L.every?.(f => f?.v) ? ' video' : ' foto'))
export const petak = (f, s, x = '') => `<i class="petak ${x}" style='width:${s}px;height:${s}px;${f ? latar(f, s, s) : ''}'></i>`
const ids = L => L.map(f => f.id)
const maaf = e => pesan(e.message, { ik: 'info', lama: 6000 })

/** Mengubah satu tanda, langsung tampak di layar, lalu disimpan. Kalau gagal, layar kembali seperti semula. */
function balikkan(L, k, nama, v, kata, ik) {
  const lama = L.map(f => f[k])
  const pasang = (nilai, F = L) => {
    F.forEach((f, i) => (f[k] = Array.isArray(nilai) ? nilai[i] : nilai))
    lapor('foto')
  }
  const kirim = (F, ya) => (F.length ? ubah(nama, { ids: ids(F), ya }) : null)
  pasang(v)
  kirim(L, v).catch(e => {
    pasang(lama)
    maaf(e)
  })
  if (kata)
    pesan(kata, {
      ik,
      aksi: 'Urungkan',
      fn: () => {
        pasang(lama)
        const beda = L.filter((_, i) => lama[i] !== v)
        kirim(beda, !v)?.catch(maaf)
      },
    })
}

async function buatAlbum(n, L, x = {}) {
  const id = await ubah('album_buat', { nama: n, ids: ids(L), ...x })
  await muat()
  return id
}

export const Aksi = {
  buatAlbum,
  favorit(L, diam) {
    const v = !L.every(f => f.fav)
    const x = L.filter(f => f.fav !== v)
    balikkan(x, 'fav', 'favorit', v, !diam && L.length > 1 && (v ? jml(L) + ' jadi favorit' : jml(L) + ' keluar dari favorit'), 'hati')
    return v
  },
  arsip(L) {
    const v = !L.every(f => f.ars)
    balikkan(L, 'ars', 'arsip', v, v ? jml(L) + ' diarsipkan, tidak tampil di Foto' : jml(L) + ' kembali ke Foto', 'arsip')
  },
  kunci(L) {
    const v = !L.every(f => f.knc)
    balikkan(L, 'knc', 'kunci', v, v ? jml(L) + ' masuk Terkunci' : jml(L) + ' keluar dari Terkunci', 'kunci')
  },
  buang(L) {
    if (L.length) balikkan(L, 'sph', 'buang', true, `${jml(L)} masuk Sampah. Filenya belum dihapus.`, 'buang')
  },
  pulih(L) {
    if (L.length) balikkan(L, 'sph', 'buang', false, jml(L) + ' dikembalikan', 'ulang')
  },
  async tuntas(L) {
    const jauh = L.filter(diNas)
    const teks = [
      jauh.length < L.length && `${jauh.length ? `${jml(L.filter(f => !diNas(f)))} di komputer` : 'Filenya'} dipindah ke tempat sampah komputer, jadi masih bisa diambil lagi dari sana sebelum dikosongkan.`,
      jauh.length &&
        `${jauh.length < L.length ? `${jml(jauh)} di NAS` : 'Fotonya'} dipindah ke tempat sampah Potretku di NAS dan hilang dari semua perangkat. Masih bisa dikembalikan dari Pengaturan, NAS. Foto yang masih ada di HP akan dikirim lagi ke NAS.`,
    ].filter(Boolean)
    if (
      !L.length ||
      !(await tanya({
        judul: `Hapus ${jml(L)} ${!jauh.length ? 'dari komputer' : jauh.length < L.length ? 'dari komputer dan NAS' : 'dari NAS'}?`,
        teks: teks.join(' '),
        ya: 'Hapus',
        bahaya: 1,
      }))
    )
      return false
    try {
      const h = await ubah('hapus', { ids: ids(L) })
      await muat()
      const sisa = [
        h.hilang && `${jml({ length: h.hilang })} dipindah ke tempat sampah komputer`,
        h.nas && `${jml({ length: h.nas })} dipindah ke tempat sampah NAS`,
        h.baca && `${jml({ length: h.baca })} di disk jaringan tidak disentuh, karena foto di sana hanya dibaca`,
        h.tolak && `${jml({ length: h.tolak })} di NAS tetap ada. ${h.alasan[0].replace(/\.$/, '')}`,
        h.gagal && `${jml({ length: h.gagal })} gagal dihapus`,
      ].filter(Boolean)
      pesan(sisa.join('. '), { ik: h.hilang || h.nas ? 'buang' : 'info', lama: h.baca || h.gagal || h.tolak ? 8000 : 3800 })
    } catch (e) {
      maaf(e)
    }
    return true
  },
  keterangan(f, teks) {
    f.c = teks
    ubah('keterangan', { id: f.id, teks }).then(() => pesan('Keterangan disimpan', { ik: 'cek' }), maaf)
  },

  album(L) {
    const A = D.album.filter(a => a.ids)
    const l = lembar(
      `<div class="daftar-album"><button class="brs" data-baru><i class="petak plus">${ikon('tambah')}</i><span><b>Album baru</b><small>Beri nama lalu langsung diisi</small></span></button>${A.map(
        a => {
          const s = new Set(a.ids)
          const ada = L.every(f => s.has(f.id))
          return `<button class="brs" data-a="${a.id}">${petak(sampulAlbum(a), 54)}<span><b>${esc(a.n)}</b><small>${ada ? 'Sudah ada di sini' : jml({ length: isiAlbum(a).length })}</small></span>${ada ? ikon('cek') : ''}</button>`
        },
      ).join('')}</div>`,
      { judul: `Tambah ${jml(L)} ke album` },
    )
    l.isi.onclick = async e => {
      const b = e.target.closest('.brs')
      if (!b) return
      l.tutup()
      if (b.dataset.a) return Aksi.keAlbum(b.dataset.a, L)
      const n = await tanya({ judul: 'Album baru', isian: 'Nama album', tempat: 'Misalnya Akhir pekan', ya: 'Buat' })
      if (!n) return
      Pilih.kosong()
      buatAlbum(n, L).then(() => pesan(`${jml(L)} masuk ke ${n}`, { ik: 'album' }), maaf)
    }
  },
  keAlbum(id, L) {
    if (id === 'fav') {
      const x = L.filter(f => !f.fav)
      if (x.length) balikkan(x, 'fav', 'favorit', true, jml(x) + ' jadi favorit', 'hati')
      else pesan('Sudah jadi favorit', { ik: 'hati' })
      return Pilih.kosong()
    }
    if (id === 'arsip' || id === 'sampah') {
      Pilih.kosong()
      return id === 'arsip' ? Aksi.arsip(L) : Aksi.buang(L)
    }
    const a = D.album.find(a => a.id === +id)
    if (!a?.ids) return pesan('Album pintar terisi sendiri dari aturannya', { ik: 'sulap' })
    const s = new Set(a.ids)
    const x = L.filter(f => !s.has(f.id))
    Pilih.kosong()
    if (!x.length) return pesan(`Semuanya sudah ada di ${a.n}`, { ik: 'album' })
    Aksi._isi(a, x, true)
    pesan(`${jml(x)} masuk ke ${a.n}`, { ik: 'album', aksi: 'Urungkan', fn: () => Aksi._isi(a, x, false) })
  },
  _isi(a, L, ya) {
    const s = new Set(ids(L))
    const lama = a.ids
    a.ids = ya ? [...a.ids, ...s] : a.ids.filter(i => !s.has(i))
    lapor('album')
    ubah('album_isi', { id: a.id, ids: [...s], ya }).catch(e => {
      a.ids = lama
      lapor('album')
      maaf(e)
    })
  },
  keluarkan(a, L) {
    Aksi._isi(a, L, false)
    pesan(`${jml(L)} dikeluarkan dari ${a.n}`, { ik: 'album', aksi: 'Urungkan', fn: () => Aksi._isi(a, L, true) })
  },
  /** Fotonya tidak ikut terhapus. Urungkan membuat album yang sama lagi. */
  async hapusAlbum(a) {
    const kembali = { nama: a.n, ids: a.ids || [], aturan: a.aturan || undefined, sampul: a.s || undefined }
    try {
      await ubah('album_hapus', { id: a.id })
      await muat()
    } catch (e) {
      return maaf(e)
    }
    pesan(`Album ${a.n} dihapus. Fotonya tetap ada.`, { ik: 'album', aksi: 'Urungkan', fn: () => ubah('album_buat', kembali).then(muat, maaf) })
  },

  /** Menulis salinan ke folder pilihan. Yang asli tidak berubah. */
  bagikan(L) {
    const lok = L.filter(f => f.lat != null).length
    let u = S.salinUkuran || 'asli'
    const l = lembar(
      `<div class="bagi"><div class="bagi-p">${L.slice(0, 5)
        .map(f => petak(f, 84))
        .join('')}${L.length > 5 ? `<b>+${angka(L.length - 5)}</b>` : ''}</div>${pilihan(
        'bagi-u',
        'Ukuran',
        [
          ['asli', 'Asli'],
          ['sedang', 'Sedang'],
          ['kecil', 'Kecil'],
        ],
        u,
      )}${saklar('bagi-l', 'Hapus lokasi dari salinan', lok ? `${jml({ length: lok })} menyimpan titik lokasi` : 'Tidak ada lokasi di foto ini', !!S.salinBersih)}<div class="tombol2"><button class="tl" data-papan>${ikon('dobel')}<span>Salin</span></button><button class="tu" data-kirim>${ikon('folder')}<span>Pilih folder tujuan</span></button></div><p class="ket tengah">Bisa juga langsung diseret dari Potretku ke folder atau aplikasi lain.</p></div>`,
      { judul: `Simpan salinan ${jml(L)}` },
    )
    $('#bagi-u', l.el).onchange = e => aturSetelan({ salinUkuran: (u = e.target.value) })
    $('#bagi-l', l.el).onchange = e => aturSetelan({ salinBersih: e.target.checked })
    $('[data-papan]', l.el).onclick = () => {
      l.tutup()
      Aksi.papan(L)
    }
    $('[data-kirim]', l.el).onclick = async () => {
      try {
        const tujuan = await panggil('pilih_folder', { judul: 'Simpan salinan di' })
        if (!tujuan) return
        const tanpa_lokasi = $('#bagi-l', l.el).checked
        l.tutup()
        Pilih.kosong()
        const t = L.length > 3 || u !== 'asli' ? pesan(`Menyalin ${jml(L)}`, { ik: 'folder', lama: 6e5 }) : null
        const h = await panggil('salin', { ids: ids(L), tujuan, ukuran: u, tanpa_lokasi })
        t?.()
        pesan(
          `${jml({ length: h.jadi.length })} disalin${tanpa_lokasi && lok ? ' tanpa lokasi' : ''}${h.gagal.length ? `. ${jml({ length: h.gagal.length })} gagal: ${h.gagal[0]}` : ''}`,
          {
            ik: 'cek',
            aksi: 'Lihat',
            fn: () => panggil('tunjukkan', { jalur: h.jadi[0] }).catch(maaf),
            lama: 6000,
          },
        )
      } catch (e) {
        pesan(e.message, { ik: 'info', lama: 7000 })
      }
    }
  },
  /** Menaruh filenya di papan klip, supaya bisa ditempel di folder atau obrolan. */
  papan(L) {
    panggil('salin_gambar', { ids: ids(L) }).then(() => pesan(`${jml(L)} disalin, tinggal ditempel`, { ik: 'dobel' }), maaf)
    Pilih.kosong()
  },
  seretKeluar(L) {
    panggil('seret', { ids: ids(L) }).catch(maaf)
  },

  tanggal(L) {
    const v = new Date(L[0].ts).toISOString().slice(0, 16)
    const l = lembar(
      `<div class="tanya"><label class="isian"><span>${L.length > 1 ? 'Tanggal foto pertama, foto lain ikut bergeser' : 'Tanggal dan jam'}</span><input type="datetime-local" id="ubah-tgl" value="${v}"></label><p class="ket">Dicatat di Potretku, file aslinya tidak diubah.</p><div class="tombol2"><button class="tl" data-tutup>Batal</button><button class="tu" data-ya>Simpan</button></div></div>`,
      { judul: 'Ubah tanggal', kelas: 'kecil' },
    )
    $('[data-ya]', l.el).onclick = async () => {
      const n = Date.parse($('#ubah-tgl', l.el).value + 'Z')
      if (!n) return
      const lama = L.map(f => Math.round(f.ts / 1000))
      const g = Math.round(n / 1000) - lama[0]
      l.tutup()
      Pilih.kosong()
      try {
        await ubah('tanggal', { ids: ids(L), waktu: lama.map(t => t + g) })
        await muat()
        pesan(`Tanggal ${jml(L)} diubah ke ${T.pendek(n)}`, {
          ik: 'kalender',
          aksi: 'Urungkan',
          fn: () => ubah('tanggal', { ids: ids(L), waktu: lama }).then(muat, maaf),
        })
      } catch (e) {
        maaf(e)
      }
    }
  },
  lokasi(L) {
    const l = lembar(
      `<div class="pilih-tmp"><label class="cari-k">${ikon('cari')}<input id="ubah-tmp" autofocus placeholder="Cari kota atau daerah" autocomplete="off"></label><div class="daftar-album"></div></div>`,
      { judul: 'Ubah lokasi', tinggi: '70%' },
    )
    const dft = $('.daftar-album', l.el)
    let A = []
    const isi = async q => {
      if (q) A = await panggil('cari_tempat', { q }).catch(() => [])
      else {
        // Tempat yang baru dipakai lebih mungkin benar daripada daftar kosong.
        const m = new Map()
        for (const f of D.foto) {
          if (f.tp && f.lat != null && !m.has(f.tp)) m.set(f.tp, { ...D.tempat.get(f.tp), lat: f.lat, lng: f.lng })
          if (m.size > 11) break
        }
        A = [...m.values()]
      }
      if ($('#ubah-tmp', l.el).value.trim() !== q) return
      dft.innerHTML =
        (q
          ? ''
          : `<button class="brs" data-t=""><i class="petak plus">${ikon('tutup')}</i><span><b>Tanpa lokasi</b><small>Lokasinya tidak ditampilkan di Potretku</small></span></button>`) +
        (A.map(
          (t, i) =>
            `<button class="brs" data-t="${i}"><i class="petak plus">${ikon('tempat')}</i><span><b>${esc(t.n)}</b><small>${esc(namaTempatPanjang(t))}</small></span></button>`,
        ).join('') || '<p class="ket tengah">Tidak ada yang cocok.</p>')
    }
    isi('')
    $('input', l.el).oninput = tunda(e => isi(e.target.value.trim()), 120)
    dft.onclick = async e => {
      const b = e.target.closest('.brs')
      if (!b) return
      const t = A[b.dataset.t === '' ? -1 : +b.dataset.t]
      const lama = L.map(f => [f.id, f.lat, f.lng])
      l.tutup()
      Pilih.kosong()
      try {
        await ubah(
          'lokasi',
          L.map(f => [f.id, t?.lat ?? null, t?.lng ?? null]),
        )
        await muat()
        pesan(t ? `Lokasi ${jml(L)} diubah ke ${t.n}` : `Lokasi ${jml(L)} dihapus`, { ik: 'tempat', aksi: 'Urungkan', fn: () => ubah('lokasi', lama).then(muat, maaf) })
      } catch (e) {
        maaf(e)
      }
    }
  },

  menuFoto(x, y, L, A) {
    // klik kanan atau tombol titik tiga
    const s = L.length === 1
    const f = L[0]
    if (f.sph)
      return menu(x, y, [
        { n: 'Kembalikan', ik: 'ulang', fn: () => Aksi.pulih(L) },
        { n: L.every(diNas) ? 'Hapus dari NAS' : L.some(diNas) ? 'Hapus dari komputer dan NAS' : 'Hapus dari komputer', ik: 'buang', bahaya: 1, fn: () => Aksi.tuntas(L) },
      ])
    const mac = D.sistem === 'macos'
    const berkas = nama => panggil(nama, { ids: ids(L) }).catch(maaf)
    menu(x, y, [
      ...(s && A.buka ? [{ n: 'Buka', ik: 'besar', kunci: 'Enter', fn: A.buka }] : []),
      { n: L.every(f => f.fav) ? 'Keluarkan dari favorit' : 'Jadikan favorit', ik: 'hati', kunci: 'F', fn: () => Aksi.favorit(L) },
      { n: 'Tambah ke album', ik: 'album', kunci: 'B', fn: () => Aksi.album(L) },
      ...(A.album?.ids
        ? [
            { n: 'Keluarkan dari album ini', ik: 'kurang', fn: () => Aksi.keluarkan(A.album, L) },
            ...(s
              ? [
                  {
                    n: 'Jadikan sampul album',
                    ik: 'pin',
                    fn: () => {
                      A.album.s = f.id
                      lapor('album')
                      ubah('album_sampul', { id: A.album.id, ids: [f.id] }).then(() => pesan('Sampul album diganti', { ik: 'pin' }), maaf)
                    },
                  },
                ]
              : []),
          ]
        : []),
      ...(A.tambahan || []),
      ...(s && !f.v ? [{ n: 'Edit', ik: 'edit', kunci: 'E', fn: () => A.edit(f) }] : []),
      '-',
      { n: 'Simpan salinan', ik: 'bagi', kunci: 'S', fn: () => Aksi.bagikan(L) },
      { n: 'Salin', ik: 'dobel', kunci: mac ? '⌘C' : 'Ctrl+C', fn: () => Aksi.papan(L) },
      ...(s
        ? [
            { n: mac ? 'Tunjukkan di Finder' : 'Tunjukkan di foldernya', ik: 'folder', fn: () => berkas('tunjukkan') },
            { n: 'Buka di aplikasi lain', ik: 'buka', fn: () => berkas('buka') },
          ]
        : []),
      '-',
      { n: 'Ubah tanggal', ik: 'kalender', fn: () => Aksi.tanggal(L) },
      { n: 'Ubah lokasi', ik: 'tempat', fn: () => Aksi.lokasi(L) },
      { n: L.every(f => f.ars) ? 'Keluarkan dari arsip' : 'Arsipkan', ik: 'arsip', fn: () => Aksi.arsip(L) },
      { n: L.every(f => f.knc) ? 'Keluarkan dari Terkunci' : 'Kunci', ik: 'kunci', fn: () => Aksi.kunci(L) },
      ...(s && A.putar ? [{ n: 'Putar mulai dari sini', ik: 'putar', fn: () => A.putar(f) }] : []),
      '-',
      { n: 'Buang', ik: 'buang', bahaya: 1, kunci: 'Del', fn: () => Aksi.buang(L) },
    ])
  },
}
