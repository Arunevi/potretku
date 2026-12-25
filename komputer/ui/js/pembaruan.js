// Pembaruan aplikasi: diperiksa sendiri saat dibuka, dipasang dengan satu tombol.
import { D, S, saat, lapor, esc, ukuran, aturSetelan } from './data.js'
import { panggil } from './api.js'
import { $, buat, lembar, pesan } from './ui.js'
import { ikon, kawung } from './ikon.js'
import { gerakkan } from './gerak.js'

// tahap: memeriksa, terbaru, ada, mengunduh, memasang, galat, tidak (tidak bisa memperbarui sendiri)
const B = { tahap: 'terbaru' }
let tm
async function periksa(baru) {
  clearTimeout(tm)
  try {
    Object.assign(B, { galat: null }, await panggil('pembaruan', { periksa: !!baru }))
  } catch (e) {
    Object.assign(B, { tahap: 'galat', galat: e.message })
  }
  lapor('pembaruan')
  if (['memeriksa', 'mengunduh', 'memasang'].includes(B.tahap)) tm = setTimeout(periksa, 300)
}
async function pasang() {
  B.tahap = 'mengunduh'
  B.maju = 0
  lapor('pembaruan')
  try {
    await panggil('pembaruan_pasang')
  } catch (e) {
    Object.assign(B, { tahap: 'galat', galat: e.message })
    return lapor('pembaruan')
  }
  periksa()
}
const daftar = () => (B.baru?.length ? `<ul class="pb-l">${B.baru.map(x => `<li>${esc(x)}</li>`).join('')}</ul>` : '')
const sedang = () => B.tahap === 'mengunduh' || B.tahap === 'memasang'

/** Pemberitahuan kecil di kaki menu samping. Hilang kalau versinya dilewati, dan tetap ada di Pengaturan. */
export function bannerPembaruan(wadah) {
  const e = buat(`<button class="s-baru" hidden>${kawung()}<span><b></b><small></small></span></button>`)
  wadah.prepend(e)
  let t = ''
  saat('pembaruan', () => {
    const tampil = sedang() || (B.tahap === 'ada' && S.lewatiVersi !== B.versi)
    const a = sedang() ? 'Memasang versi baru' : 'Versi baru siap'
    const b = B.tahap === 'mengunduh' ? `${Math.round((B.maju || 0) * 100)}%` : B.tahap === 'memasang' ? 'Sebentar lagi' : `Perbarui ke ${B.versi}`
    if (tampil && e.hidden) {
      e.hidden = false
      gerakkan(
        e,
        [
          { opacity: 0, transform: 'translateY(16px) scale(.94)' },
          { opacity: 1, transform: 'none' },
        ],
        { lama: 420 },
      )
    } else if (!tampil) e.hidden = true
    if (t !== a + b) {
      t = a + b
      $('b', e).textContent = a
      $('small', e).textContent = b
      e.title = `${a}. ${b}`
    }
  })
  e.onclick = lembarPembaruan
  setTimeout(() => periksa(true), 2500)
  // Aplikasi komputer sering dibiarkan terbuka berhari-hari.
  setInterval(() => !sedang() && periksa(true), 6 * 36e5)
}
export function lembarPembaruan() {
  const l = lembar('<div class="baru-l"></div>', { judul: 'Versi baru Potretku', kelas: 'kecil', tutupSaat: () => lepas() })
  const w = $('.baru-l', l.el)
  let t = ''
  const isi = () => {
    if (B.tahap === 'terbaru') return l.tutup()
    if (t !== B.tahap) {
      t = B.tahap
      w.innerHTML = sedang()
        ? `<p>Setelah selesai, Potretku menutup lalu terbuka lagi sendiri. Foto, album, dan setelanmu tetap ada.</p><div class="pal"><i></i></div><small class="pb-p"></small>`
        : B.tahap === 'galat'
          ? `<p>${esc(B.galat)}</p><div class="tombol2"><button class="tl" data-tutup>Nanti</button><button class="tu" data-y>Coba lagi</button></div>`
          : `<p>Versi ${esc(B.versi)}${B.ukuran ? `, ${ukuran(B.ukuran)}` : ''}. Kamu memakai versi ${esc(D.aplikasi)}.</p>${daftar()}<div class="tombol2"><button class="tl" data-n>Nanti saja</button><button class="tu" data-y>Perbarui sekarang</button></div>`
    }
    const i = $('.pal i', w)
    if (i) {
      i.style.transform = `scaleX(${B.tahap === 'memasang' ? 1 : B.maju || 0})`
      $('.pb-p', w).textContent = B.tahap === 'memasang' ? 'Memasang' : `Mengunduh, ${Math.round((B.maju || 0) * 100)}%`
    }
  }
  const lepas = saat('pembaruan', isi)
  isi()
  w.onclick = v => {
    if (v.target.closest('[data-y]')) B.versi ? pasang() : periksa(true)
    if (v.target.closest('[data-n]')) {
      aturSetelan({ lewatiVersi: B.versi })
      l.tutup()
      lapor('pembaruan')
      pesan('Pembaruannya tetap ada di Pengaturan', { ik: 'info' })
    }
  }
}
/** Kartu di Pengaturan. */
export function kartuPembaruan() {
  const e = buat(
    `<section class="kartu at-baru"><h2>Pembaruan</h2><div class="brs statis"><i class="petak plus">${ikon('ulang')}</i><span><b></b><small></small></span><button class="tl kecil"></button></div></section>`,
  )
  const b = $('button', e)
  const isi = () => {
    if (!e.isConnected && e._pernah) return lepas()
    e._pernah = e.isConnected
    const [a, k, t] = {
      memeriksa: ['Memeriksa pembaruan', '', ''],
      terbaru: ['Sudah versi terbaru', `Versi ${D.aplikasi}, diperiksa sendiri setiap Potretku dibuka`, 'Periksa'],
      ada: [`Versi ${B.versi} tersedia`, `Kamu memakai versi ${D.aplikasi}`, 'Perbarui'],
      mengunduh: ['Mengunduh versi baru', `${Math.round((B.maju || 0) * 100)}%`, 'Lihat'],
      memasang: ['Memasang versi baru', 'Potretku akan terbuka lagi sendiri', 'Lihat'],
      galat: ['Belum bisa memeriksa', B.galat, 'Coba lagi'],
    }[B.tahap]
    $('b', e).textContent = a
    $('small', e).textContent = k
    b.hidden = !t
    b.textContent = t
    b.className = B.tahap === 'ada' ? 'tu kecil' : 'tl kecil'
  }
  const lepas = saat('pembaruan', isi)
  b.onclick = () => (B.tahap === 'ada' || sedang() ? lembarPembaruan() : periksa(true))
  isi()
  return e
}
