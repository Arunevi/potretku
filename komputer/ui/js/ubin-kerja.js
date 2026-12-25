// Menjalankan ubin.js di luar utas layar, supaya menggeser peta tidak pernah tersendat.
import { buka, lukis, UBIN } from './ubin.js'

onmessage = ({ data: m }) => {
  if (m.peta) return postMessage({ label: buka(m.peta) })
  const c = new OffscreenCanvas(UBIN, UBIN)
  lukis(c.getContext('2d', { alpha: false }), m.z, m.x, m.y, m.warna)
  const g = c.transferToImageBitmap()
  postMessage({ k: m.k, g }, [g])
}
