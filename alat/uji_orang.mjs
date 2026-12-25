#!/usr/bin/env node
// Memakai layar Orang di komputer seperti orang: klik, ketik, dan seret sungguhan di Chrome.
// Layarnya dari `cargo run --example layar`, fotonya potret domain publik dari buat_foto_wajah.py.
// Pakai: node alat/uji_orang.mjs <alamat> <folder hasil>
import { spawn } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const [alamat, hasil] = process.argv.slice(2)
mkdirSync(hasil, { recursive: true })
const profil = mkdtempSync(join(tmpdir(), 'chrome-'))
const chrome = spawn(process.env.CHROME || 'google-chrome', [
  '--headless=new', '--no-first-run', '--no-sandbox', '--disable-gpu', '--remote-debugging-port=0', `--user-data-dir=${profil}`, '--window-size=1280,860', 'about:blank',
], { stdio: 'ignore' })
const tidur = ms => new Promise(r => setTimeout(r, ms))
let port
for (let i = 0; i < 100 && !port; i++) {
  await tidur(200)
  try {
    port = readFileSync(join(profil, 'DevToolsActivePort'), 'utf8').split('\n')[0]
  } catch {}
}
const laman = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === 'page')
const ws = new WebSocket(laman.webSocketDebuggerUrl)
await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = no)))
let ke = 0
const tunggal = new Map()
const galat = []
ws.onmessage = e => {
  const m = JSON.parse(e.data)
  if (m.id) return tunggal.get(m.id)?.(m)
  if (m.method === 'Runtime.exceptionThrown') galat.push(m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text)
  if (m.method === 'Network.responseReceived' && m.params.response.status >= 400 && !m.params.response.url.endsWith('/favicon.ico')) galat.push(`${m.params.response.status} ${new URL(m.params.response.url).pathname.split('/').slice(2).join('/')}`)
}
const cdp = (method, params = {}) =>
  new Promise((ok, no) => {
    const id = ++ke
    tunggal.set(id, m => (tunggal.delete(id), m.error ? no(Error(`${method}: ${m.error.message}`)) : ok(m.result)))
    ws.send(JSON.stringify({ id, method, params }))
  })
const js = async (f, ...a) => {
  const r = await cdp('Runtime.evaluate', { expression: `(${f})(...${JSON.stringify(a)})`, awaitPromise: true, returnByValue: true })
  if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text)
  return r.result.value
}
const tunggu = async (nama, f, detik = 15, ...a) => {
  for (let i = 0; i < detik * 10; i++) {
    const v = await js(f, ...a).catch(() => null)
    if (v) return v
    await tidur(100)
  }
  throw Error(`${nama} tidak muncul dalam ${detik} detik`)
}
/** Letak tengah elemen yang benar-benar bisa diklik di situ, dicari dari pemilih dan tulisannya. */
const letak = (pilih, teks, kanan) =>
  tunggu(
    `${pilih} ${teks || ''}`,
    (pilih, teks) => {
      for (const e of [...document.querySelectorAll(pilih)].reverse()) {
        if (teks && !e.textContent.includes(teks)) continue
        const r = e.getBoundingClientRect()
        const [x, y] = [r.x + r.width / 2, r.y + r.height / 2]
        const kena = document.elementFromPoint(x, y)
        if (r.width && kena && (e.contains(kena) || kena.contains(e))) return { x, y }
      }
    },
    8,
    pilih,
    teks || '',
  )
const tikus = (type, x, y, button = 'left', buttons = type === 'mouseReleased' ? 0 : button === 'left' ? 1 : 2) =>
  cdp('Input.dispatchMouseEvent', { type, x, y, button, buttons, clickCount: 1 })
async function klik(pilih, teks, button) {
  await tidur(350)
  const { x, y } = await letak(pilih, teks)
  await tikus('mouseMoved', x, y, 'none', 0)
  await tikus('mousePressed', x, y, button)
  await tikus('mouseReleased', x, y, button)
  await tidur(250)
}
const ketik = text => cdp('Input.insertText', { text })
async function tombol(key, text) {
  const kode = { Enter: 13, Escape: 27 }[key] || key.toUpperCase().charCodeAt(0)
  await cdp('Input.dispatchKeyEvent', { type: 'keyDown', key, windowsVirtualKeyCode: kode, ...(text ? { text } : {}) })
  await cdp('Input.dispatchKeyEvent', { type: 'keyUp', key, windowsVirtualKeyCode: kode })
  await tidur(300)
}
let nomor = 0
async function potret(nama) {
  await tidur(900)
  const { data } = await cdp('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(hasil, `${String(++nomor).padStart(2, '0')}-${nama}.png`), Buffer.from(data, 'base64'))
}
let gagal = 0
async function langkah(nama, f) {
  try {
    const v = await f()
    console.log(`BENAR  ${nama}${v == null ? '' : ': ' + JSON.stringify(v)}`)
  } catch (e) {
    gagal++
    console.log(`SALAH  ${nama}: ${e.message}`)
    await potret('salah').catch(() => {})
    for (let i = 0; i < 3; i++) await tombol('Escape').catch(() => {})
  }
}
const sama = (nama, mau, dapat) => {
  if (JSON.stringify(mau) !== JSON.stringify(dapat)) throw Error(`${nama}: harusnya ${JSON.stringify(mau)}, hasilnya ${JSON.stringify(dapat)}`)
}
const orang = n => js(n => POTRETKU.D.orang.filter(o => o.n === n).map(o => ({ id: o.id, uid: o.uid, foto: o.ids.length })), n)

await cdp('Page.enable')
await cdp('Runtime.enable')
await cdp('Network.enable')
await cdp('Page.navigate', { url: alamat })
await langkah('semua wajah selesai dicari', () =>
  tunggu('orang', () => {
    const { D } = POTRETKU
    const k = D.keadaan.orang
    return D.foto.length > 60 && !D.keadaan.memindai && !k.jalan && !k.sisa && D.orang.length > 4 && D.orangVersi === k.versi && { foto: k.semua, orang: D.orang.length }
  }, 600),
)
await langkah('tab Orang', async () => {
  await klik('.samping [data-nav=orang]')
  await tunggu('potret', () => [...document.querySelectorAll('.or img')].filter(g => g.naturalWidth > 60).length > 4)
  await potret('orang')
})
await langkah('memberi nama', async () => {
  // Dua orang yang paling sering difoto bersama.
  const L = await js(() => {
    const O = POTRETKU.D.orang
    const n = (a, b) => a.ids.filter(x => b.ids.includes(x)).length
    return O.flatMap(a => O.filter(b => b.id > a.id).map(b => [n(a, b), a.id, b.id])).sort((a, b) => b[0] - a[0])[0]
  })
  if (!L[0]) throw Error('tidak ada dua orang di satu foto')
  for (const [n, id] of [['Naya', L[1]], ['Bima', L[2]]]) {
    await klik(`.or-g .or[data-o="${id}"] > b`)
    await ketik(n)
    await tombol('Enter')
    await tunggu(n, n => POTRETKU.D.orang.some(o => o.n === n), 10, n)
  }
  await potret('bernama')
  return [await orang('Naya'), await orang('Bima')].map(L => L[0].foto)
})
await langkah('nama yang sudah ada ditawari digabung, dan bisa diurungkan', async () => {
  const [{ foto }] = await orang('Bima')
  await klik('.or-g .or > b', 'Beri nama')
  await ketik('bima')
  await tombol('Enter')
  await potret('gabung')
  await klik('.lembar [data-ya]', 'Gabungkan')
  await tunggu('gabung', n => POTRETKU.D.orang.find(o => o.n === 'Bima').ids.length > n, 10, foto)
  await klik('.pesan button', 'Urungkan')
  await tunggu('urung', n => POTRETKU.D.orang.find(o => o.n === 'Bima').ids.length === n, 10, foto)
})
await langkah('halaman orang, lalu "Ini bukan dia"', async () => {
  const [{ foto }] = await orang('Naya')
  await klik('.or', 'Naya')
  await tunggu('halaman', () => document.querySelector('.orang-h h1, .orang-h h2')?.textContent.includes('Naya'))
  await potret('halaman')
  await klik('.orang-h .k .kg', '', 'right')
  await potret('menu')
  await klik('.menu button', 'Ini bukan Naya')
  await tunggu('keluar', n => POTRETKU.D.orang.find(o => o.n === 'Naya').ids.length === n - 1, 10, foto)
  await klik('.pesan button', 'Urungkan')
  await tunggu('urung', n => POTRETKU.D.orang.find(o => o.n === 'Naya').ids.length === n, 10, foto)
})
await langkah('kotak wajah di foto', async () => {
  await klik('.orang-h .k .kg')
  await tunggu('penampil', () => POTRETKU.pen)
  await tidur(600)
  await tombol('w', 'w')
  const n = await tunggu('kotak', () => document.querySelectorAll('.wj[data-w]').length)
  await potret('wajah')
  await klik('.wj[data-w]', 'Naya')
  await potret('wajah-menu')
  await klik('.menu button', 'Bukan Naya')
  await tunggu('bukan', () => ![...document.querySelectorAll('.wj')].some(b => b.textContent.includes('Naya')))
  await klik('.pesan button', 'Urungkan')
  await tunggu('kembali', () => [...document.querySelectorAll('.wj')].some(b => b.textContent.includes('Naya')))
  return n
})
await langkah('menandai wajah sendiri dengan menarik kotak', async () => {
  await klik('#lapis-foto [data-a=lain]')
  await klik('.menu button', 'Tandai wajah')
  const r = await js(() => {
    const r = document.querySelector('.wj-l').getBoundingClientRect()
    return [r.x, r.y, r.width, r.height]
  })
  const di = (a, b) => [r[0] + r[2] * a, r[1] + r[3] * b]
  await tikus('mousePressed', ...di(0.02, 0.02))
  for (let i = 1; i <= 8; i++) await tikus('mouseMoved', ...di(0.02 + i * 0.02, 0.02 + i * 0.02))
  await tikus('mouseReleased', ...di(0.18, 0.18))
  await tidur(500)
  await ketik('Tamu')
  await potret('tandai')
  await tombol('Enter')
  await tunggu('tanda', () => [...document.querySelectorAll('.wj')].some(b => b.textContent.includes('Tamu')))
  await potret('ditandai')
  await tombol('i', 'i')
  await tunggu('info', () => [...document.querySelectorAll('[data-a=ke-orang]')].some(b => b.textContent.includes('Tamu')))
  await potret('info')
  await tombol('Escape')
  await tombol('Escape')
  await tunggu('tutup', () => !POTRETKU.pen)
})
const bersama = () =>
  js(() => {
    const [a, b] = ['Naya', 'Bima'].map(n => new Set(POTRETKU.D.orang.find(o => o.n === n).ids))
    return [[...a].filter(x => b.has(x)).length, new Set([...a, ...b]).size]
  })
await langkah('mencari dua orang sekaligus', async () => {
  await tombol('Escape')
  await tombol('/', '/')
  await ketik('naya bima')
  const [dan, atau] = await bersama()
  const isi = n => tunggu(`${n} hasil`, n => POTRETKU.Nav.kini.grid?.L.length === n || document.querySelector('.hs-k b')?.textContent.startsWith(n + ' '), 8, n)
  await isi(dan)
  await potret('cari')
  await klik('[data-satu]')
  await isi(atau)
  await potret('cari-salah-satu')
  return [dan, atau]
})
await langkah('album pintar dari orang', async () => {
  const [dan] = await bersama()
  await js(async () => {
    const uid = n => POTRETKU.D.orang.find(o => o.n === n).uid
    await fetch('api/album_buat', { method: 'POST', body: JSON.stringify({ nama: 'Berdua', aturan: { orang: [uid('Naya'), uid('Bima')] } }) })
  })
  const id = await tunggu('album', () => POTRETKU.D.album.find(a => a.n === 'Berdua')?.id)
  await klik('.samping [data-nav]', 'Berdua')
  await tunggu(`${dan} foto`, n => POTRETKU.Nav.kini.grid?.L.length === n, 8, dan)
  await potret('album')
  return id
})
await langkah('dimatikan di Pengaturan, namanya tetap ada', async () => {
  await klik('.samping [data-nav="pengaturan:"]')
  await tidur(500)
  await js(() => document.querySelector('#at-wajah').closest('.kartu').scrollIntoView({ block: 'center' }))
  await potret('pengaturan')
  await js(() => document.querySelector('#at-wajah').click())
  await tunggu('mati', () => POTRETKU.D.keadaan.orang.nyala === false)
  sama('Naya', 1, (await orang('Naya')).length)
  await js(() => document.querySelector('#at-wajah').click())
  await tunggu('nyala', () => POTRETKU.D.keadaan.orang.nyala)
})
await langkah('tidak ada galat', async () => {
  if (galat.length) throw Error(galat.join('\n'))
})
chrome.kill()
process.exit(gagal ? 1 : 0)
