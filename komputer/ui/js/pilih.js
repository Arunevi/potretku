// Foto yang sedang dipilih, dipakai bersama oleh semua grid.
import { D } from './data.js'
const isi = new Set(),
  dengar = new Set()
export const Pilih = {
  isi,
  jangkar: null,
  get ada() {
    return isi.size > 0 || Pilih.paksa
  },
  paksa: false,
  punya: id => isi.has(id),
  saat: f => (dengar.add(f), () => dengar.delete(f)),
  _kabar() {
    dengar.forEach(f => f())
  },
  balik(id) {
    isi.has(id) ? isi.delete(id) : isi.add(id)
    Pilih.jangkar = id
    Pilih._kabar()
  },
  set(ids, ya) {
    let b = 0
    for (const i of ids)
      if (isi.has(i) !== ya) {
        ya ? isi.add(i) : isi.delete(i)
        b = 1
      }
    if (b) Pilih._kabar()
  },
  ganti(ids) {
    isi.clear()
    ids.forEach(i => isi.add(i))
    Pilih._kabar()
  },
  kosong() {
    if (!isi.size && !Pilih.paksa) return
    isi.clear()
    Pilih.paksa = false
    Pilih.jangkar = null
    Pilih._kabar()
  },
  mulai() {
    Pilih.paksa = true
    Pilih._kabar()
  },
  foto: () => [...isi].map(i => D.peta.get(i)).filter(Boolean),
}
