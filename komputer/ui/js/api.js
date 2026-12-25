// Jalan satu-satunya ke mesin aplikasi. Alamatnya relatif, jadi kode acaknya ikut dari alamat halaman.
export class Galat extends Error {}

export async function panggil(nama, isi) {
  let r
  try {
    r = await fetch('api/' + nama, { method: 'POST', body: isi === undefined ? '' : JSON.stringify(isi) })
  } catch {
    throw new Galat('Potretku tidak menjawab. Coba tutup lalu buka lagi aplikasinya.')
  }
  const j = await r.json().catch(() => null)
  if (!r.ok) throw new Galat(j?.galat || 'Ada kesalahan di Potretku.')
  return j
}

export async function kirimEdit(id, blob) {
  const r = await fetch('edit/' + id, { method: 'POST', body: blob })
  const j = await r.json().catch(() => null)
  if (!r.ok) throw new Galat(j?.galat || 'Hasil edit gagal disimpan.')
  return j
}
