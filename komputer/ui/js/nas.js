// Sambungan ke NAS lewat layanan Potretku: menyambungkan, keadaannya, perangkat lain, dan melepas.
import { D, saat, lapor, angka, esc, ukuran, ubah, muat } from './data.js'
import { panggil } from './api.js'
import { $, buat, lembar, menuDi, pesan, saklar, tanya } from './ui.js'
import { ikon } from './ikon.js'
import { gerakkan } from './gerak.js'

const maaf = e => pesan(e.message, { ik: 'info', lama: 6000 })
/** `nas:/new/2026/12/` menjadi `NAS, 2026/12`. */
export const jalurNas = j =>
  [
    D.nas?.nama || 'NAS',
    j
      .slice(5)
      .replace(/\/$/, '')
      .replace(/^new\/?/, ''),
  ]
    .filter(Boolean)
    .join(', ')

export function sambungNas() {
  const l = lembar(
    `<form class="tanya nas-s"><p>Di Potretku di HP, buka Pengaturan, Sync ke NAS, lalu Pasangkan perangkat lain. Kalau HP-mu belum tersambung, kodenya ada di log layanan Potretku di NAS.</p>
    <label class="isian"><span>Alamat NAS atau tautannya</span><input name="alamat" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://nas.contoh.ts.net" maxlength="300" value="${esc(D.nas?.alamat || '')}"></label>
    <label class="isian"><span>Kode</span><input name="kode" autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX" maxlength="12"></label>
    <p class="nas-g" role="alert" hidden></p>
    <div class="tombol2"><button type="button" class="tl" data-tutup>Batal</button><button class="tu">Sambungkan</button></div></form>`,
    { judul: 'Sambungkan NAS', kelas: 'kecil' },
  )
  const f = $('form', l.el)
  const [a, k] = [f.alamat, f.kode]
  const g = $('.nas-g', f)
  const b = $('.tu', f)
  // Tautan dari kode QR sudah memuat kodenya.
  const lengkap = () => /^potretku:\/\/pasang\?|\/pasang#./.test(a.value.trim())
  a.oninput = () => {
    k.closest('label').hidden = lengkap()
    g.hidden = true
  }
  a.oninput()
  setTimeout(() => (a.value ? k : a).focus(), 80)
  f.onsubmit = async e => {
    e.preventDefault()
    const kurang = !a.value.trim() ? a : !lengkap() && !k.value.trim() ? k : null
    if (kurang) {
      kurang.focus()
      return gerakkan(kurang, [{ transform: 'translateX(0)' }, { transform: 'translateX(-7px)' }, { transform: 'translateX(6px)' }, { transform: 'none' }], { lama: 260 })
    }
    b.disabled = true
    b.textContent = 'Menyambungkan'
    g.hidden = true
    try {
      D.nas = await panggil('nas_sambung', { alamat: a.value.trim(), kode: k.value.trim() })
      lapor('nas')
      l.tutup()
      pesan(`Tersambung ke ${D.nas.nama}. Daftar fotonya sedang dibaca.`, { ik: 'nas', lama: 6000 })
      muat()
    } catch (x) {
      g.textContent = x.message
      g.hidden = false
      b.disabled = false
      b.textContent = 'Sambungkan'
    }
  }
}

async function perangkatNas() {
  const l = lembar('<div class="brs-l nas-p"><p class="ket">Memuat</p></div>', { judul: 'Perangkat yang tersambung', kelas: 'kecil' })
  const w = $('.nas-p', l.el)
  const isi = async () => {
    try {
      const P = await panggil('nas_perangkat')
      w.innerHTML = P.map(
        p =>
          `<div class="brs statis"><i class="petak plus">${ikon(p.komputer ? 'komputer' : 'layar')}</i><span><b>${esc(p.nama)}</b><small>${p.ini ? 'Komputer ini' : `Terakhir ${new Date(p.terlihat * 1000).toLocaleString('id-ID', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })}`}</small></span>${p.ini ? '' : `<button class="tl kecil" data-cabut="${p.id}">Cabut</button>`}</div>`,
      ).join('')
    } catch (e) {
      w.innerHTML = `<p class="ket">${esc(e.message)}</p>`
    }
  }
  w.onclick = async v => {
    const id = v.target.closest('[data-cabut]')?.dataset.cabut
    if (!id) return
    if (
      await tanya({
        judul: 'Cabut akses perangkat ini?',
        teks: 'Perangkat itu tidak bisa lagi membuka atau mengirim foto ke NAS sampai disambungkan ulang. Fotonya tetap ada.',
        ya: 'Cabut',
        bahaya: 1,
      })
    )
      panggil('nas_cabut', { id: +id }).then(isi, maaf)
  }
  isi()
}

async function kodeNas() {
  try {
    const k = await panggil('nas_kode')
    const l = lembar(
      `<div class="tanya nas-k"><p>Masukkan kode ini di Potretku di perangkat lain. Berlaku ${Math.round(k.detik / 60)} menit, untuk satu perangkat.</p><output>${esc(k.kode)}</output><small class="patah">${esc(D.nas?.alamat || '')}</small><div class="tombol2"><button class="tl" data-tutup>Tutup</button><button class="tu" data-salin>Salin tautannya</button></div></div>`,
      { judul: 'Sambungkan perangkat lain', kelas: 'kecil' },
    )
    $('[data-salin]', l.el).onclick = () => {
      const t = buat(`<textarea style="position:fixed;opacity:0"></textarea>`)
      t.value = k.tautan
      l.el.append(t)
      t.select()
      document.execCommand('copy')
      t.remove()
      pesan('Tautan disalin', { ik: 'cek' })
    }
  } catch (e) {
    maaf(e)
  }
}

const hari = t => new Date(t * 1000).toLocaleDateString('id-ID', { day: 'numeric', month: 'long', year: 'numeric' })

/** Foto yang dibuang dari NAS, dan masih bisa dikembalikan. */
async function sampahNas() {
  const l = lembar('<div class="brs-l nas-p"><p class="ket">Memuat</p></div>', { judul: 'Tempat sampah NAS', kelas: 'kecil' })
  const w = $('.nas-p', l.el)
  let S = { hari: 0, isi: [] }
  const isi = async () => {
    try {
      S = await panggil('nas_sampah')
      w.innerHTML = S.isi.length
        ? `<p class="ket">${S.hari ? `Dihapus selamanya setelah ${S.hari} hari.` : 'Disimpan sampai kamu menghapusnya sendiri dari NAS.'}</p><div class="kt-t"><button class="tl kecil" data-pulih="*">Kembalikan semua</button></div>` +
          S.isi
            .slice(0, 300)
            .map(
              f =>
                `<div class="brs statis"><i class="petak plus">${ikon('buang')}</i><span><b class="patah">${esc(f.nama)}</b><small>${ukuran(f.besar)}, ${f.sampai ? `sampai ${hari(f.sampai)}` : `dibuang ${hari(f.dibuang)}`}</small></span><button class="tl kecil" data-pulih="${esc(f.sha)}">Kembalikan</button></div>`,
            )
            .join('') +
          (S.isi.length > 300 ? `<p class="ket">Dan ${angka(S.isi.length - 300)} lagi</p>` : '')
        : '<p class="ket">Kosong. Foto NAS yang kamu hapus dari Sampah menunggu di sini.</p>'
    } catch (e) {
      w.innerHTML = `<p class="ket">${esc(e.message)}</p>`
    }
  }
  w.onclick = async v => {
    const b = v.target.closest('[data-pulih]')
    if (!b) return
    b.disabled = true
    const sha = b.dataset.pulih === '*' ? S.isi.map(f => f.sha) : [b.dataset.pulih]
    try {
      const h = await panggil('nas_pulih', { sha })
      pesan(h.tetap.length ? h.tetap[0] : `${angka(h.pulih)} foto dikembalikan`, { ik: h.tetap.length ? 'info' : 'ulang' })
    } catch (e) {
      maaf(e)
    }
    isi()
  }
  isi()
}

/** Kartu di Pengaturan. */
export function kartuNas() {
  const e = buat(`<section class="kartu at-nas"><h2>NAS</h2><div></div></section>`)
  const w = e.lastElementChild
  let t = ''
  const isi = () => {
    const n = D.nas
    const s = n?.status
    const persen = s?.semua ? (1 - s.sisa / s.semua) * 100 : 0
    const baru = !n
      ? `<p class="ket">Foto baru dan foto lama di NAS bisa dibuka dari sini, dan albummu sama di semua perangkat. Foto lama di NAS hanya dibaca, tidak pernah dipindah atau dihapus.</p><div class="kt-t"><button class="tl" data-n="sambung">${ikon('nas')}<span>Sambungkan NAS</span></button></div>`
      : `<div class="brs statis"><i class="petak plus">${ikon('nas')}</i><span><b>${esc(n.nama)}</b><small class="patah">${esc(
          n.menyusun != null
            ? `Membaca daftar foto, ${angka(n.menyusun)} sejauh ini`
            : n.galat
              ? `${n.galat}. Fotonya tetap tercatat.`
              : s
                ? `Tersambung, ${angka(s.foto)} foto${s.dikenal < s.file ? `. NAS masih mengenali foto lama, ${angka(s.dikenal)} dari ${angka(s.file)}` : ''}`
                : 'Menyambungkan',
        )}</small></span>${n.dicabut ? '<button class="tu kecil" data-n="sambung">Sambungkan lagi</button>' : `<button class="tb" data-n="lain" aria-label="Pilihan NAS">${ikon('titik')}</button>`}</div>${
          s?.semua
            ? `<div class="nas-r"><div class="pal"><i style="transform:scaleX(${persen / 100})"></i></div><small>Sisa ruang ${ukuran(s.sisa)} dari ${ukuran(s.semua)}</small></div>`
            : ''
        }${saklar('nas-siap', 'Siapkan gambar kecil foto lama', 'Fotonya diunduh sekali di latar belakang supaya grid langsung terisi. Matikan kalau internetmu dibatasi.', n.siapkan)}`
    if (baru !== t) w.innerHTML = t = baru
  }
  isi()
  const lp = [saat('nas', isi), saat('sumber', isi)]
  e.addEventListener('change', v => {
    if (v.target.id !== 'nas-siap') return
    v.stopPropagation()
    D.nas.siapkan = v.target.checked
    panggil('nas_siapkan', { ya: v.target.checked }).catch(maaf)
  })
  e.addEventListener('click', v => {
    const b = v.target.closest('[data-n]')
    if (b?.dataset.n === 'sambung') sambungNas()
    if (b?.dataset.n === 'lain') {
      menuDi(b, [
        { n: 'Segarkan sekarang', ik: 'ulang', fn: () => panggil('nas_segarkan').catch(maaf) },
        { n: 'Sambungkan perangkat lain', ik: 'tambah', fn: kodeNas },
        { n: 'Lihat perangkat', ik: 'komputer', fn: perangkatNas },
        { n: 'Tempat sampah NAS', ik: 'buang', fn: sampahNas },
        {
          n: 'Lepas NAS',
          ik: 'tutup',
          fn: async () => {
            if (
              await tanya({
                judul: `Lepas ${D.nas.nama}?`,
                teks: 'Foto NAS hilang dari komputer ini saja. Foto di NAS, dan album di perangkat lain, tetap ada.',
                ya: 'Lepas',
                bahaya: 1,
              })
            )
              ubah('nas_lepas').then(() => {
                D.nas = null
                lapor('nas')
                muat()
              }, maaf)
          },
        },
      ])
    }
  })
  return { el: e, tutup: () => lp.forEach(f => f()) }
}
