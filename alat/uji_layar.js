// Dijalankan di dalam jendela aplikasi oleh alat/uji_komputer.py. Isinya memakai aplikasi seperti orang,
// lalu melaporkan apa yang benar-benar tampil. `UJI` diisi pemanggilnya.
;(() => {
  const H = { langkah: {}, galat: [] }
  addEventListener('error', e => H.galat.push(`${e.message} ${e.filename?.split('/').pop()}:${e.lineno}`))
  addEventListener('unhandledrejection', e => H.galat.push(`janji: ${e.reason?.message || e.reason}`))
  const tidur = ms => new Promise(r => setTimeout(r, ms))
  const api = async (n, isi) => {
    const r = await fetch('api/' + n, { method: 'POST', body: isi === undefined ? '' : JSON.stringify(isi) })
    const j = await r.json()
    if (!r.ok) throw Error(`${n}: ${j.galat}`)
    return j
  }
  const tunggu = async (nama, f, detik = 20) => {
    const awal = performance.now()
    for (;;) {
      const v = await f()
      if (v) return v
      if (performance.now() - awal > detik * 1000) throw Error(`${nama} tidak selesai dalam ${detik} detik`)
      await tidur(100)
    }
  }
  const lapor = tutup => api('uji_hasil', { ...H, tutup })
  const potret = async nama => {
    await tidur(700)
    H.potret = nama
    await lapor(false)
    // Pemanggilnya memotret layar, lalu menghapus laporannya. Lamanya tergantung komputernya, jadi ditunggu.
    await tunggu('memotret layar', () => api('uji_dilihat'), 150)
  }
  /** Letak tengah satu petak foto di layar komputer, dan nama filenya. */
  const letak = async () => {
    const [x, y, skala] = await api('uji_letak')
    // Yang kedua dari atas foto 12 MP. Yang pertama file rusak berukuran 15 byte.
    const r = [...document.querySelectorAll('.g-isi .k .kg')].map(e => e.getBoundingClientRect()).sort((a, b) => a.y - b.y || a.x - b.x)[1]
    return { x: x + (r.x + r.width / 2) * skala, y: y + (r.y + r.height / 2) * skala, skala }
  }
  const langkah = async (nama, f) => {
    try {
      H.langkah[nama] = { ok: true, isi: (await f()) ?? null }
    } catch (e) {
      H.langkah[nama] = { ok: false, isi: String(e.message || e) }
    }
  }
  const gambar = src =>
    new Promise((ok, no) => {
      const g = new Image()
      g.onload = () => ok([g.naturalWidth, g.naturalHeight])
      g.onerror = () => no(Error('gambar gagal ' + src))
      g.src = src
    })

  async function uji() {
    const P = await tunggu('layar', () => self.POTRETKU, 40)
    const { D, layar } = P
    H.versi = D.aplikasi
    H.sistem = D.sistem
    if (UJI.baru) {
      if (D.aplikasi === UJI.baru) {
        H.langkah.pembaruan = { ok: D.foto.length === UJI.jumlah || D.foto.length > 0, isi: { foto: D.foto.length } }
        return
      }
      await langkah('pembaruan', async () => {
        await tunggu('tawaran', () => document.querySelector('.s-baru:not([hidden])'), 30)
        document.querySelector('.s-baru').click()
        await tidur(600)
        await potret('tawaran')
        ;[...document.querySelectorAll('.baru-l button')].find(b => b.dataset.y !== undefined).click()
        const p = await tunggu('pemasangan', async () => ['galat'].includes((await api('pembaruan')).tahap) && api('pembaruan'), 120)
        throw Error(p.galat)
      })
      return
    }
    await langkah('pindai', async () => {
      const t = performance.now()
      const k = await tunggu(
        'pindai',
        async () => {
          const k = await api('keadaan', { lembar: 0 })
          return D.foto.length >= UJI.jumlah && !k.memindai && !k.gambar[1] && k
        },
        240,
      )
      return { foto: D.foto.length, detik: Math.round((performance.now() - t) / 100) / 10, gambar: k.gambar }
    })
    await langkah('gambar kecil', async () => {
      const L = await Promise.all(
        D.foto
          .filter((f, i) => f.v || i % 40 === 0 || i < 12)
          .map(f =>
            gambar('kecil/' + f.id).then(
              u => u[0] > 100 || f.id,
              () => f.id,
            ),
          ),
      )
      const gagal = L.filter(x => x !== true)
      const nama = await Promise.all(gagal.map(id => api('foto', { id }).then(f => f.nama)))
      if (nama.join() !== (UJI.rusak || []).join()) throw Error('gagal: ' + nama)
      return L.length
    })
    for (const n of UJI.khusus || [])
      await langkah('buka ' + n, async () => {
        const S = await Promise.all(D.foto.map(f => api('foto', { id: f.id })))
        const f = S.find(f => f.nama === n)
        if (!f) throw Error('tidak ada di daftar')
        return { kecil: await gambar('kecil/' + f.id), besar: f.mime.startsWith('image') ? await gambar('besar/' + f.id) : null, ukuran: f.ukuran, waktu: f.waktu }
      })
    const g = layar.foto.grid
    await langkah('putar video', async () => {
      const i = g.L.findIndex(f => f.v)
      g.o.buka(i, g)
      const v = await tunggu('video', () => document.querySelector('#lapis-foto video'))
      await tunggu('berjalan', () => v.currentTime > 0.4 && v.videoWidth)
      const isi = [v.videoWidth, v.videoHeight, v.duration]
      await potret('video')
      return isi
    })
    await langkah('tutup penampil', async () => {
      dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
      await tunggu('tutup', () => !P.pen && !document.querySelector('#lapis-foto video'))
    })
    await langkah('petak tergambar', () => tunggu('petak', () => document.querySelectorAll('.k .kg *, .g-isi canvas').length))
    await potret('foto')
    await langkah('gulir', async () => {
      const L = []
      let lama = performance.now()
      const s = g.gulir
      for (let i = 0; i < 120; i++) {
        s.scrollTop += 40
        await new Promise(requestAnimationFrame)
        const k = performance.now()
        L.push(k - lama)
        lama = k
      }
      L.sort((a, b) => a - b)
      const h = { tengah: Math.round(L[60] * 10) / 10, p95: Math.round(L[114] * 10) / 10 }
      s.scrollTop = 0
      return h
    })
    await langkah('album dan favorit', async () => {
      const ids = g.L.slice(0, 3).map(f => f.id)
      await api('favorit', { ids, ya: true })
      await api('album_buat', { nama: 'Uji', ids })
      await tunggu('termuat', () => D.album.some(a => a.n === 'Uji' || a.nama === 'Uji') && D.peta.get(ids[0]).fav)
    })
    await langkah('papan klip', () => api('salin_gambar', { ids: [g.L[0].id] }).then(() => {}))
    if (UJI.seret)
      await langkah('siap diseret', async () => {
        g.gulir.scrollTop = 300
        await tidur(600)
        H.letak = await letak()
        // Pemanggilnya menyeret petak itu ke jendela folder sebelum menghapus laporannya.
        await potret('seret')
        delete H.letak
        g.gulir.scrollTop = 0
        P.Pilih.kosong()
      })
    await langkah('tempat', async () => {
      P.Nav.ke('tempat')
      await tidur(1500)
      await potret('tempat')
    })
    await langkah('gelap', async () => {
      await api('tema_jendela', { tema: 'gelap' })
      P.S.tema = 'gelap'
      P.Nav.ke('foto')
      document.documentElement.dataset.tema = 'gelap'
      await potret('gelap')
    })
  }
  uji()
    .catch(e => H.galat.push(String(e.message || e)))
    .then(() => ((H.selesai = true), lapor(true)))
})()
