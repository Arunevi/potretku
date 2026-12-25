// Folder sumber: menambah folder, layar pertama, dan status pemindaian di menu samping.
import { D, saat, lapor, angka, muat, muatOrang, ubah, lembarBerubah, sibuk, terbuka } from './data.js'
import { panggil } from './api.js'
import { $, buat, pesan } from './ui.js'
import { ikon, kawung } from './ikon.js'
import { gerakkan } from './gerak.js'
import { sambungNas } from './nas.js'

const maaf = e => pesan(e.message, { ik: 'info', lama: 6000 })
const nama = a => a.split(/[\\/]/).filter(Boolean).pop() || a

export async function tambahFolder(alamat) {
  try {
    const a = alamat || (await panggil('pilih_folder', { judul: 'Pilih folder foto' }))
    if (!a) return
    await ubah('sumber_tambah', { alamat: a })
    await muat()
    pesan(`${nama(a)} ditambahkan, fotonya sedang dibaca`, { ik: 'folder' })
  } catch (e) {
    maaf(e)
  }
}

/** Layar pertama, tampil selama belum ada satu folder pun. */
export function sambut(wadah) {
  let e = null
  const isi = async () => {
    if (D.sumber.length || D.nas) {
      if (!e) return
      const x = e
      e = null
      gerakkan(x, [{ opacity: 1 }, { opacity: 0, transform: 'scale(1.04)' }], { lama: 320, tahan: 1 }).then(() => x.remove())
      return
    }
    if (e) return
    e = buat(
      `<section class="sambut"><div>${kawung()}<h1>Pilih folder fotomu</h1><p>Potretku membaca foto dan video di dalamnya, lalu menyusunnya menurut tanggal dan tempat. File aslinya tidak dipindah atau diubah.</p><div class="sb-u"></div><button class="tu" data-pilih>${ikon('folder')}<span>Pilih folder</span></button><button class="tl" data-nas>${ikon('nas')}<span>Sambungkan NAS</span></button><small>Foldernya juga bisa ditarik langsung ke sini.</small></div></section>`,
    )
    wadah.append(e)
    e.onclick = v => {
      const b = v.target.closest('[data-a]')
      if (b) tambahFolder(b.dataset.a)
      else if (v.target.closest('[data-pilih]')) tambahFolder()
      else if (v.target.closest('[data-nas]')) sambungNas()
    }
    const U = await panggil('folder_lazim').catch(() => [])
    if (e && U.length)
      $('.sb-u', e).replaceChildren(
        ...U.map(u => {
          const b = buat(`<button class="brs"><i class="petak plus">${ikon('foto')}</i><span><b></b><small></small></span>${ikon('tambah')}</button>`)
          b.dataset.a = u
          $('b', b).textContent = nama(u)
          $('small', b).textContent = u
          return b
        }),
      )
  }
  isi()
  saat('sumber', isi)
}

/** Menanyakan keadaan mesin, memuat ulang kalau isinya berubah, dan menyampaikan kemajuannya. */
export function pantau() {
  let lembar = 0
  let gagal = 0
  let tm
  const sekali = async () => {
    clearTimeout(tm)
    let jeda = 3000
    try {
      const k = await panggil('keadaan', { lembar })
      gagal = 0
      lembar = k.lembar_ke
      D.keadaan = k
      if (JSON.stringify(k.nas) !== JSON.stringify(D.nas)) {
        D.nas = k.nas
        lapor('nas')
      }
      if (k.lembar.length) lembarBerubah(k.lembar)
      if (k.versi !== D.versi && !sibuk()) await muat()
      if (k.orang.versi !== D.orangVersi && !sibuk()) await muatOrang()
      if (k.memindai || k.gambar[1]) jeda = 700
      lapor('keadaan', k)
    } catch {
      if (++gagal === 3) pesan('Potretku tidak menjawab. Tutup lalu buka lagi aplikasinya.', { ik: 'info', lama: 9000 })
    }
    tm = setTimeout(sekali, document.hidden ? Math.max(jeda, 5000) : jeda)
  }
  sekali()
  addEventListener('focus', () => {
    panggil('pindai').catch(() => {})
    sekali()
  })
  return sekali
}

/** Kotak kecil di kaki menu samping. */
export function statusMesin(e) {
  const maju = $('.maju', e)
  let ik = ''
  const isi = () => {
    const k = D.keadaan
    if (!k) return
    const [selesai, semua] = k.gambar
    const putus = D.sumber.filter(s => !s.ada).length
    const n = terbuka().length
    const jauh = D.nas
    const sumber = [D.sumber.length && `${D.sumber.length} folder`, jauh && jauh.nama].filter(Boolean)
    const [a, b, p, i] = k.memindai
      ? k.perlu
        ? ['Membaca foto', `${angka(k.dibaca)} dari ${angka(k.perlu)}`, k.dibaca / k.perlu, 'jalan']
        : ['Mencari foto', `${angka(k.ditemukan)} ditemukan`, 0.08, 'jalan']
      : jauh?.menyusun != null
        ? ['Membaca daftar NAS', `${angka(jauh.menyusun)} foto`, 0.3, 'jalan']
        : semua
          ? ['Menyiapkan gambar', `${angka(selesai)} dari ${angka(semua)}`, selesai / semua, 'jalan']
          : k.orang.jalan && k.orang.sisa
            ? ['Mencari wajah', `Tersisa ${angka(k.orang.sisa)} foto`, 1 - k.orang.sisa / (k.orang.semua || 1), 'jalan']
          : putus
            ? ['Ada folder terputus', `${putus} tidak tersambung`, 1, 'henti']
            : [
                `${angka(n)} foto`,
                jauh?.galat ? `${jauh.nama}: ${jauh.galat.toLowerCase()}` : sumber.length > 1 || D.sumber.length > 1 ? sumber.join(' dan ') : 'Semua sudah terbaca',
                1,
                jauh?.dicabut ? 'henti' : 'beres',
              ]
    maju.style.strokeDashoffset = 100 - p * 100
    for (const x of ['jalan', 'henti', 'beres']) e.classList.toggle(x, x === i)
    if (ik !== i) {
      ik = i
      $('.ik', e).outerHTML = ikon(i === 'henti' ? 'info' : i === 'beres' ? 'cek' : 'folder')
    }
    const s = $('span', e)
    if (s.firstChild.textContent !== a) s.firstChild.textContent = a
    if (s.lastChild.textContent !== b) s.lastChild.textContent = b
    e.title = `${a}, ${b}`
  }
  saat('keadaan', isi)
  saat('foto', isi)
}
