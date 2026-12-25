// Semua foto di memori, keadaan aplikasi, dan pencarian.
import { panggil } from './api.js'

const H = 864e5
export const D = {
  foto: [],
  peta: new Map(),
  folder: [],
  tempat: new Map(),
  album: [],
  kenangan: [],
  orang: [],
  /** Pasangan nomor orang yang mungkin sama. */
  tanya: [],
  /** Orang yang sudah digabung, dan yang mewakilinya. */
  ganti: {},
  orangVersi: 0,
  sumber: [],
  nas: null,
  versi: 0,
  keadaan: null,
  bentuk: 0,
  sistem: '',
  aplikasi: '',
}
export const S = {
  tema: 'ikut',
  aksen: 'kesumba',
  bentuk: 'alami',
  celah: 'rapat',
  padat: 2,
  gerak: 'penuh',
  kilas: true,
  pandu: 0,
  lewatiVersi: '',
}
const dengar = {}
export const saat = (k, f) => ((dengar[k] ||= new Set()).add(f), () => dengar[k].delete(f))
let cache = {}
export function lapor(k, x) {
  if (k === 'foto' || k === 'album' || k === 'orang') cache = {}
  dengar[k]?.forEach(f => f(x))
}
export const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c])

// ---- setelan
let jadwal
export function aturSetelan(o) {
  Object.assign(S, o)
  clearTimeout(jadwal)
  jadwal = setTimeout(() => panggil('setelan', S).catch(() => {}), 400)
  lapor('setelan', o)
}

// ---- memuat
// Waktu foto adalah jam dinding saat diambil, jadi semua hitungan tanggal memakai UTC dan tidak pernah bergeser zona.
export const kini = () => Date.now() - new Date().getTimezoneOffset() * 6e4

let tunda = 0
/** Mengubah data lewat mesin. Selama masih berjalan, daftar tidak dimuat ulang supaya layar tidak berkedip mundur. */
export async function ubah(nama, isi) {
  tunda++
  try {
    return await panggil(nama, isi)
  } catch (e) {
    lapor('galat', e)
    D.versi = -1
    throw e
  } finally {
    tunda--
  }
}
export const sibuk = () => tunda > 0

let sedang = null
export const muat = () => (sedang ||= muatSekali().finally(() => (sedang = null)))
async function muatSekali() {
  const r = await fetch('semua')
  if (!r.ok) throw Error('semua ' + r.status)
  const b = await r.arrayBuffer()
  const nk = new DataView(b).getUint32(0, true)
  const K = JSON.parse(new TextDecoder().decode(new Uint8Array(b, 4, nk)))
  // Kolom harus mulai di kelipatan 8, sedangkan panjang kepalanya bebas.
  const isi = b.slice(8 + nk)
  const n = new DataView(b).getInt32(4 + nk, true)
  let p = 0
  const kolom = (J, uk) => {
    const a = new J(isi, p, n)
    p += n * uk
    return a
  }
  const waktu = kolom(Float64Array, 8)
  const [id, fo, lama, warna, tempat, w, h] = Array.from({ length: 7 }, () => kolom(Int32Array, 4))
  const lat = kolom(Float32Array, 4)
  const lng = kolom(Float32Array, 4)
  const tanda = kolom(Uint16Array, 2)

  const lamaPeta = D.peta
  const peta = new Map()
  const foto = new Array(n)
  let beda = n !== D.foto.length
  let bentuk = false
  for (let i = 0; i < n; i++) {
    const t = tanda[i]
    let f = lamaPeta.get(id[i])
    if (!f) {
      f = { id: id[i], c: '', nm: '' }
      beda = true
    }
    const ts = waktu[i] * 1000
    if (f.ts !== ts) {
      f.ts = ts
      const d = new Date(ts)
      f.th = d.getUTCFullYear()
      f.bl = f.th * 12 + d.getUTCMonth()
      f.hr = Math.floor(ts / H)
      beda = bentuk = true
    }
    if (f.w !== (w[i] || 4) || f.h !== (h[i] || 3)) beda = bentuk = true
    if (f._t !== t || f.tp !== tempat[i] || f.fo !== fo[i]) beda = true
    f._t = t
    f.w = w[i] || 4
    f.h = h[i] || 3
    f.fo = fo[i]
    f.tp = tempat[i]
    f.lat = Number.isNaN(lat[i]) ? null : lat[i]
    f.lng = Number.isNaN(lng[i]) ? null : lng[i]
    f.d = warna[i] ? '#' + (warna[i] & 0xffffff).toString(16).padStart(6, '0') : 'var(--dasar3)'
    f.v = !!(t & 1)
    f.lama = lama[i] / 1000
    f.fav = !!(t & 2)
    f.gerak = !!(t & 4)
    f.gif = !!(t & 8)
    f.ars = !!(t & 16)
    f.knc = !!(t & 32)
    f.sph = !!(t & 64)
    f.lay = !!(t & 128)
    foto[i] = f
    peta.set(f.id, f)
  }
  if (bentuk) D.bentuk++
  D.foto = foto
  D.peta = peta
  D.folder = K.folder
  D.tempat = new Map(K.tempat.map(t => [t.id, t]))
  D.kenangan = K.kenangan
  D.isiLembar = K.lembar
  D.sumber = K.sumber
  D.nas = K.nas
  if (!D.versi && K.setelan) Object.assign(S, K.setelan)
  D.versi = K.versi
  const al = JSON.stringify(K.album)
  if (al !== D._album) {
    D._album = al
    D.album = K.album
    beda = true
    lapor('album')
  }
  if (beda) {
    namaSiap = null
    lapor('foto')
  }
  lapor('sumber')
}

let sedangOrang = null
/** Orang dimuat terpisah, karena berubah jauh lebih sering daripada fotonya selama wajah masih dicari. */
export const muatOrang = () => (sedangOrang ||= muatOrangSekali().finally(() => (sedangOrang = null)))
async function muatOrangSekali() {
  const k = await panggil('orang')
  k.orang.forEach(o => (o.s = new Set(o.ids)))
  Object.assign(D, { orang: k.orang, tanya: k.tanya, ganti: k.ganti, orangVersi: k.versi })
  lapor('orang')
  // Isi album pintar bisa bergantung pada orangnya.
  if (D.album.some(a => a.aturan?.orang?.length)) lapor('album')
}

let namaSiap = null
/** Nama file dan keterangan dimuat terpisah, karena hanya pencarian dan cerita yang memerlukannya. */
export const muatNama = () =>
  (namaSiap ||= panggil('nama').then(L => {
    for (const [id, n, c] of L) {
      const f = D.peta.get(id)
      if (f) {
        f.nm = n
        f.c = c || ''
      }
    }
  }))
export const rincian = f => panggil('foto', { id: f.id })

// ---- daftar turunan
const ingat = (k, f) => (cache[k] ||= f())
const hidup = f => !f.sph && !f.knc
const tampil = f => hidup(f) && !f.ars && !D.folder[f.fo]?.sembunyi
export const linimasa = () => ingat('l', () => D.foto.filter(tampil))
export const terbuka = () => ingat('t', () => D.foto.filter(hidup))
export const favorit = () => ingat('f', () => terbuka().filter(f => f.fav))
export const videoSaja = () => ingat('v', () => linimasa().filter(f => f.v))
export const tangkapan = () => ingat('tl', () => terbuka().filter(f => f.lay))
export const bergerak = () => ingat('g', () => linimasa().filter(f => f.gerak))
export const arsip = () => ingat('a', () => terbuka().filter(f => f.ars))
export const sampah = () => ingat('s', () => D.foto.filter(f => f.sph))
export const terkunci = () => ingat('k', () => D.foto.filter(f => f.knc && !f.sph))
export const isiAlbum = a =>
  ingat('al' + a.id, () => {
    if (a.aturan) return linimasa().filter(f => cocokAturan(f, a.aturan))
    const s = new Set(a.ids)
    return terbuka().filter(f => s.has(f.id))
  })
export const sampulAlbum = a => {
  const L = isiAlbum(a)
  return L.find(f => f.id === a.s) || L[0]
}
export const isiFolder = i => ingat('fo' + i, () => terbuka().filter(f => f.fo === i))
export const dariUid = u => D.orang.find(o => o.uid === (D.ganti[u] || u))
export const isiOrang = o => ingat('or' + o.id, () => terbuka().filter(f => o.s?.has(f.id) && !D.folder[f.fo]?.sembunyi))
export const namaOrang = o => o.n || 'Belum bernama'
export const potret = o => `potret/${o.foto}/${o.k.map(v => Math.round(v * 4096)).join('_')}`
/** Folder yang ada isinya, yang fotonya paling baru lebih dulu. */
export const daftarFolder = () =>
  ingat('df', () => {
    const m = new Map()
    for (const f of terbuka()) if (f.fo >= 0) (m.get(f.fo) || m.set(f.fo, []).get(f.fo)).push(f)
    return [...m].map(([i, L]) => ({ i, ...D.folder[i], L }))
  })
export const daftarTempat = () =>
  ingat('dt', () => {
    const m = new Map()
    for (const f of linimasa()) if (f.tp) (m.get(f.tp) || m.set(f.tp, []).get(f.tp)).push(f)
    return [...m].map(([k, L]) => ({ k, ...D.tempat.get(k), L })).sort((a, b) => b.L.length - a.L.length)
  })
export const kilasBalik = () =>
  ingat('kb', () =>
    D.kenangan
      .map(k => ({
        ...k,
        L: linimasa()
          .filter(f => f.hr >= k.dari && f.hr <= k.sampai && !f.lay)
          .reverse(),
      }))
      .filter(k => k.L.length > 3),
  )
export const namaTempat = f => D.tempat.get(f.tp)?.n || (f.lat != null ? `${f.lat.toFixed(3)}, ${f.lng.toFixed(3)}` : '')
export const namaTempatPanjang = t => (t ? [...new Set([t.n, t.d, t.g].filter(Boolean))].join(', ') : '')

// ---- tanggal
const F = o => new Intl.DateTimeFormat('id-ID', { ...o, timeZone: 'UTC' })
const f1 = F({ weekday: 'long', day: 'numeric', month: 'long' })
const f2 = F({ weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
const f3 = F({ month: 'long', year: 'numeric' })
const f4 = F({ hour: '2-digit', minute: '2-digit' })
const f5 = F({ day: 'numeric', month: 'short', year: 'numeric' })
const f6 = F({ month: 'long' })
const f7 = F({ month: 'short', year: 'numeric' })
const tahun = ts => new Date(ts).getUTCFullYear()
export const T = {
  hari(ts) {
    const k = kini()
    const s = Math.floor(k / H) - Math.floor(ts / H)
    return s === 0 ? 'Hari ini' : s === 1 ? 'Kemarin' : (tahun(ts) === tahun(k) ? f1 : f2).format(ts)
  },
  bulan: ts => f3.format(ts),
  namaBulan: ts => f6.format(ts),
  jam: ts => f4.format(ts),
  pendek: ts => f5.format(ts),
  blnPendek: ts => f7.format(ts),
  penuh: ts => f2.format(ts),
  tahun: ts => String(tahun(ts)),
}
export const angka = n => new Intl.NumberFormat('id-ID').format(n)
export const ukuran = b => {
  const mb = b / 1048576
  if (mb >= 1024) return (mb / 1024).toFixed(1).replace('.', ',') + ' GB'
  if (mb >= 10) return Math.round(mb) + ' MB'
  return mb >= 0.1 ? mb.toFixed(1).replace('.', ',') + ' MB' : Math.max(1, Math.round(b / 1024)) + ' KB'
}
export const lamaVideo = s => {
  s = Math.round(s)
  const p = n => String(n).padStart(2, '0')
  return s >= 3600 ? `${Math.floor(s / 3600)}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`
}

// ---- gambar
export const folderNas = f => !!f?.jalur?.startsWith('nas:/')
/** Fotonya ada di NAS, jadi isi aslinya baru diambil saat dibutuhkan. */
export const diNas = f => folderNas(D.folder[f.fo])
export const kecil = f => 'kecil/' + f.id
export const besar = f => (f.v ? 'kecil/' : 'besar/') + f.id
export const urlVideo = f => 'file/' + f.id
export const urlGerak = f => 'gerak/' + f.id

// Lembar: 256 gambar mungil dalam satu gambar, supaya ribuan ubin langsung berwarna tanpa ribuan permintaan.
const SEL = 40
const KOL = 16
const LB = new Map()
const versiLembar = new Map()
const nomorLembar = f => Math.floor(f.id / (KOL * KOL))
export function lembarBerubah(L) {
  for (const [n, v] of L) versiLembar.set(n, v)
  for (const [n, v] of L) if (LB.has(n)) muatLembar(n, v)
}
const saku = Object.assign(document.createElement('canvas'), { width: KOL, height: KOL }).getContext('2d', { willReadFrequently: true })
/** Sel yang gambarnya belum dibuat berwarna abu-abu rata, dan tidak ikut dipakai. */
function kosong(m) {
  saku.drawImage(m, 0, 0, KOL, KOL)
  const p = saku.getImageData(0, 0, KOL, KOL).data
  const h = new Uint8Array(KOL * KOL)
  for (let i = 0; i < h.length; i++) h[i] = p[i * 4] === 128 && p[i * 4 + 1] === 128 && p[i * 4 + 2] === 128
  return h
}
function muatLembar(n, v) {
  const x = LB.get(n) || {}
  LB.delete(n)
  LB.set(n, x)
  if (x.v === v || x.muat) return x
  x.muat = true
  const m = new Image()
  m.onload = () => {
    if (x.url) URL.revokeObjectURL(x.url)
    x.url = m.src
    x.img = m
    x.kosong = kosong(m)
    x.v = v
    x.muat = false
    lapor('lembar', n)
    const baru = versiLembar.get(n) || 0
    if (baru !== v) setTimeout(() => muatLembar(n, baru), 900)
  }
  fetch(`lembar/${n}?v=${v}`)
    .then(r => (r.ok ? r.blob() : Promise.reject()))
    .then(b => (m.src = URL.createObjectURL(b)))
    .catch(() => (x.muat = false))
  while (LB.size > 120) {
    const [k, l] = LB.entries().next().value
    LB.delete(k)
    if (l.url) URL.revokeObjectURL(l.url)
  }
  return x
}
const lembar = f => {
  const n = nomorLembar(f)
  const x = LB.get(n)
  return x?.v === (versiLembar.get(n) || 0) || x?.muat ? x : muatLembar(n, versiLembar.get(n) || 0)
}
export const diLembar = (f, n) => nomorLembar(f) === n
/** Potongan lembar sebagai latar kotak w x h, terisi penuh seperti `object-fit: cover`. */
export function latar(f, w, h) {
  const l = lembar(f)
  const i = f.id % (KOL * KOL)
  if (!l?.url || l.kosong[i]) return `background:${f.d}`
  const s = Math.max(w / f.w, h / f.h) * 1.02
  const lb = f.w * s
  const tg = f.h * s
  const x = (w - lb) / 2 - (i % KOL) * lb
  const y = (h - tg) / 2 - Math.floor(i / KOL) * tg
  return `background:${f.d} url("${l.url}") ${x.toFixed(1)}px ${y.toFixed(1)}px / ${(lb * KOL).toFixed(1)}px ${(tg * KOL).toFixed(1)}px no-repeat`
}
/** Potongan yang sama untuk `drawImage`: [gambar, x, y, lebar, tinggi]. */
export function potongan(f, w, h) {
  const l = lembar(f)
  const i = f.id % (KOL * KOL)
  if (!l?.img || l.kosong[i]) return null
  const s = Math.max(w / f.w, h / f.h)
  const lb = (SEL * w) / (f.w * s)
  const tg = (SEL * h) / (f.h * s)
  return [l.img, (i % KOL) * SEL + (SEL - lb) / 2, Math.floor(i / KOL) * SEL + (SEL - tg) / 2, lb, tg]
}

// ---- pencarian
export const norm = s =>
  s
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
const LAIN = {
  jogja: 'yogyakarta',
  yogya: 'yogyakarta',
  jkt: 'jakarta',
  bdg: 'bandung',
  ss: 'tangkapan layar',
  screenshot: 'tangkapan layar',
  foto: 'foto',
  'live photo': 'bergerak',
}
const JENIS = [
  ['video', 'Video'],
  ['foto', 'Foto'],
  ['favorit', 'Favorit'],
  ['tangkapan', 'Tangkapan layar'],
  ['bergerak', 'Bergerak'],
]
export const namaJenis = k => JENIS.find(j => j[0] === k)?.[1] || k
export const kamus = () =>
  ingat('km', () => {
    // Nama orang didahulukan, karena sebagian nama juga nama kota.
    const K = D.orang.filter(o => o.n && !o.sembunyi).map(o => ({ j: 'orang', k: o.uid, n: o.n }))
    const lihat = new Set()
    for (const t of daftarTempat())
      for (const n of [t.n, t.d, t.g])
        if (n && !lihat.has(n)) {
          lihat.add(n)
          K.push({ j: 'tempat', k: n, n, lain: n === t.g && t.e !== t.g ? norm(t.e) : '' })
        }
    D.album.forEach(a => K.push({ j: 'album', k: a.id, n: a.n }))
    new Set(linimasa().map(f => f.th)).forEach(t => K.push({ j: 'tahun', k: t, n: String(t) }))
    for (let b = 0; b < 12; b++) K.push({ j: 'bulan', k: b, n: f6.format(Date.UTC(2024, b, 5)) })
    JENIS.forEach(([k, n]) => K.push({ j: 'jenis', k, n }))
    daftarFolder().forEach(f => K.push({ j: 'folder', k: f.i, n: f.n }))
    K.forEach(k => (k.cari = norm(k.n)))
    return K
  })
export function usul(teks) {
  let q = norm(teks.trim())
  if (!q) return []
  q = LAIN[q] || q
  return kamus()
    .map(k => {
      const i = k.cari.indexOf(q)
      if (i < 0 || (i > 0 && k.cari[i - 1] !== ' ')) return k.lain?.startsWith(q) ? { ...k, s: 1 } : null
      return { ...k, s: i * 2 + k.cari.length / 20 + (k.j === 'folder' ? 1 : 0) }
    })
    .filter(Boolean)
    .sort((a, b) => a.s - b.s)
    .slice(0, 7)
}
/** "video jepang 2025" menjadi beberapa saringan. */
export function urai(teks) {
  const kata = norm(teks).split(/\s+/).filter(Boolean)
  const K = kamus()
  const dapat = []
  const sisa = []
  for (let i = 0; i < kata.length;) {
    let ok = 0
    for (let n = Math.min(4, kata.length - i); n > 0 && !ok; n--) {
      const frasa = kata.slice(i, i + n).join(' ')
      const g = LAIN[frasa] || frasa
      const k = K.find(k => k.cari === g || (k.lain && k.lain === g))
      if (k) {
        dapat.push(k)
        i += n
        ok = 1
      }
    }
    if (!ok) {
      if (!['di', 'dan', 'dengan', 'pada', 'ke'].includes(kata[i])) sisa.push(kata[i])
      i++
    }
  }
  return { dapat, sisa: sisa.join(' ') }
}
const cocokJenis = (f, j) => (j === 'video' ? f.v : j === 'foto' ? !f.v : j === 'favorit' ? f.fav : j === 'tangkapan' ? f.lay : f.gerak)
const cocokTempat = (f, L) => {
  const t = D.tempat.get(f.tp)
  return !!t && L.some(k => k === t.n || k === t.d || k === t.g)
}
/** Semua orangnya harus ada di foto itu, atau cukup salah satu. */
const cocokOrang = (f, L, salahSatu) => L[salahSatu ? 'some' : 'every'](u => dariUid(u)?.s.has(f.id))
/** Sama dengan `SmartRule` di inti: satu yang cocok cukup di dalam kelompok, tapi semua jenis harus cocok. */
export const cocokAturan = (f, a) =>
  (a.tempat.length || a.tahun.length || a.jenis.length || a.orang?.length) > 0 &&
  (!a.orang?.length || cocokOrang(f, a.orang, a.salah_satu)) &&
  (!a.tempat.length || cocokTempat(f, a.tempat)) &&
  (!a.tahun.length || a.tahun.includes(f.th)) &&
  a.jenis.every(j => cocokJenis(f, j))
export function saring(chip, teks, salahSatu) {
  const q = {}
  chip.forEach(c => (q[c.j] ||= []).push(c.k))
  const kata = norm(teks || '')
    .split(' ')
    .filter(Boolean)
  const al = (q.album || []).map(id => new Set(isiAlbum(D.album.find(a => a.id === id) || { id: 0, ids: [] }).map(f => f.id)))
  return linimasa().filter(f => {
    if (q.orang && !cocokOrang(f, q.orang, salahSatu)) return false
    if (q.tempat && !cocokTempat(f, q.tempat)) return false
    if (q.tahun && !q.tahun.includes(f.th)) return false
    if (q.bulan && !q.bulan.includes(f.bl % 12)) return false
    if (q.jenis && !q.jenis.every(j => cocokJenis(f, j))) return false
    if (q.folder && !q.folder.includes(f.fo)) return false
    if (!al.every(s => s.has(f.id))) return false
    if (!kata.length) return true
    const t = norm(`${f.nm} ${f.c} ${D.folder[f.fo]?.n || ''} ${namaTempatPanjang(D.tempat.get(f.tp))}`)
    return kata.every(k => t.includes(k))
  })
}
