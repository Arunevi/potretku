# Aturan bicara dengan NAS, versi 1

HP, komputer, dan layanan NAS Potretku memakai aturan ini. Bentuk datanya ada satu kali saja di [`sync/src/wire.rs`](../sync/src/wire.rs), dan dipakai langsung oleh ketiganya. Kalau isi dokumen ini dan file itu berbeda, file itu yang benar.

## Janji yang tidak boleh dilanggar

1. **File yang sudah ada di NAS tidak pernah ditimpa atau diganti isinya.** Nama yang bentrok mendapat akhiran, misalnya `IMG_1 (2).jpg`. Satu-satunya yang menyingkirkan foto adalah [tempat sampah](#tempat-sampah): hanya atas perintah pengguna, hanya foto di folder tujuan, dan masih bisa dikembalikan selama 30 hari.
2. **Folder foto lama hanya dibaca.** Layanan hanya menulis di folder tujuan dan folder datanya sendiri.
3. **Foto baru disebut aman setelah NAS membaca ulang filenya dari disk dan SHA-256-nya cocok.**
4. **Tidak ada perintah yang membuat HP menghapus foto.**

## Dasar

- Alamat dasar: `https://<nas>.<tailnet>.ts.net` ditambah `/v1`. Klien menolak `http://`, kecuali ke komputer yang sama (`127.0.0.1`, `localhost`, `::1`) untuk pengujian.
- Isi permintaan dan jawaban berupa JSON UTF-8, kecuali isi file dan gambar.
- Setiap permintaan membawa `Authorization: Bearer <kunci perangkat>`, kecuali `hello` dan `pair`.
- **Identitas foto adalah SHA-256 dari isi file asli**, ditulis 64 huruf hex kecil. Isi yang sama di dua tempat adalah satu foto dengan dua file.
- **`taken` adalah detik lokal**: jam yang tertera di dinding saat foto diambil, dihitung sejak 1970 seolah-olah UTC. Sama dengan `taken` di indeks inti. `modified`, `added`, dan `seen` adalah detik Unix biasa. `at` di catatan perubahan adalah milidetik Unix.
- Kolom JSON yang tidak dikenal diabaikan, dan kolom opsional boleh tidak ada. Menambah kolom atau alamat baru tidak menaikkan versi. Mengubah arti yang sudah ada berarti `/v2`.

### Galat

Status HTTP selain 2xx berisi `{"error": "<kode>", "message": "<kalimat untuk pengguna>"}`.

| Status | `error` | Yang dilakukan klien |
|---|---|---|
| 400 | `bad_request` | Kesalahan program, jangan diulang |
| 401 | `unpaired` | Kunci tidak dikenal atau sudah dicabut. Minta pengguna memasangkan ulang |
| 403 | `wrong_code` | Kode pasangan salah atau sudah dipakai |
| 404 | `not_found` | Tidak ada |
| 409 | `offset` | Potongan tidak bersambung. Jawaban memuat `offset` yang benar, lanjutkan dari sana |
| 422 | `mismatch` | Isi yang diterima tidak cocok dengan SHA-256. Potongannya sudah dibuang. Hitung ulang SHA-256, lalu mulai dari nol |
| 429 | `slow_down` | Terlalu sering mencoba kode. Tunggu satu menit |
| 503 | `listing` | NAS sedang mendata isinya setelah dinyalakan. Coba lagi beberapa detik lagi |
| 503 | `read_only` | Folder tujuan tidak bisa ditulis, atau disknya tidak terpasang |
| 507 | `full` | Ruang NAS habis atau tinggal cadangannya. Berhenti mengirim dan beri tahu pengguna |

Selain itu (sambungan putus, 5xx lain): ulangi dengan jeda yang makin panjang.

## Memasangkan perangkat

| Alamat | Isi | Jawaban |
|---|---|---|
| `GET /v1/hello` | | `Hello` |
| `POST /v1/pair` | `PairRequest` | `Paired` |
| `POST /v1/pair/codes` | | `PairCode` |
| `GET /v1/devices` | | `{"devices": [Device]}` |
| `DELETE /v1/devices/{id}` | | 204 |

Layanan yang belum punya perangkat menulis satu kode di log-nya. Setelah itu, kode baru hanya bisa dibuat oleh perangkat yang sudah terpasang, dan berlaku 10 menit. Satu kode untuk satu perangkat. Bentuknya `XXXX-XXXX`, tanpa huruf yang mudah tertukar. Huruf kecil dan tanda hubung diabaikan.

Tautannya `https://<nas>/pasang#<kode>`: halaman kecil dari layanan yang membuka aplikasi lewat `potretku://pasang?alamat=<https...>&kode=<kode>`. Kode ditaruh setelah `#` supaya tidak pernah masuk log.

Kunci hanya dikirim sekali, di jawaban `pair`. NAS cuma menyimpan SHA-256-nya.

## Mengirim foto

```
HP                                              NAS
 1. hitung SHA-256 dari file asli
 2. POST /v1/photos/check   ───────────────▶   mana yang sudah ada?
 3. POST /v1/uploads        ───────────────▶   {"state":"partial","offset":0}
 4. PATCH /v1/uploads/{sha}?offset=N  ─────▶   {"offset":N+panjang}      (berulang)
 5. POST /v1/uploads/{sha}/finish  ────────▶   {"state":"checking"}      (ulangi)
                                               {"state":"stored","path":"2026/12/IMG_1.jpg"}
 6. tandai aman
```

| Alamat | Isi | Jawaban |
|---|---|---|
| `POST /v1/photos/check` | `CheckRequest`, paling banyak 500 | `CheckReply`, hanya yang **ada** |
| `POST /v1/uploads` | `UploadStart` | `UploadState` |
| `PATCH /v1/uploads/{sha256}?offset=N` | isi mentah, paling banyak `chunk` byte | `{"offset": N}` |
| `POST /v1/uploads/{sha256}/finish` | | `UploadState` |
| `DELETE /v1/uploads/{sha256}` | | 204, potongannya dibuang |

- **`check` membaca ulang keadaan disk.** Jawaban "ada" berarti filenya saat itu memang ada dengan ukuran dan waktu ubah yang sama seperti saat SHA-256-nya dihitung. Kalau ada file lama berukuran sama yang belum dihitung, NAS menghitungnya dulu, jadi jawabannya bisa lama. Pakai batas waktu 10 menit.
- **Semua langkah aman diulang.** `POST /v1/uploads` untuk kiriman yang terputus menjawab `offset` terakhir, dan `finish` yang diulang menjawab hasil yang sama.
- Jawaban `partial` memuat `chunk`, ukuran potongan paling besar yang diterima (sekarang 8 MB). Potongan yang terputus di tengah tetap tersimpan sebagian, jadi sesudah putus tanya lagi lewat `POST /v1/uploads`.
- `finish` bisa menjawab `checking` untuk file besar. Ulangi setiap detik sampai `stored`.
- Kiriman yang tidak disentuh 7 hari dibuang. Yang dibuang hanya potongannya, bukan foto.
- **Izin lokasi foto harus aktif di Android sebelum SHA-256 dihitung**, karena tanpa izin itu isi filenya berbeda.

File disimpan di `<tujuan>/<tahun>/<bulan>/<nama asli>` menurut `taken`. Susunan foldernya diatur di NAS.

## Membaca pustaka

| Alamat | Jawaban |
|---|---|
| `GET /v1/status` | `Status` |
| `GET /v1/photos?after=<seq>&limit=<n>` | `PhotoPage`, paling banyak 2.000 per halaman |
| `GET /v1/photos/{sha256}` | `NasPhoto` |
| `GET /v1/photos/{sha256}/file` | isi asli, mendukung `Range` |
| `GET /v1/photos/{sha256}/thumb/{small,medium}` | JPEG atau WebP, 404 kalau belum ada yang membuatnya |
| `PUT /v1/photos/{sha256}/thumb/{small,medium}` | 204 |

- **Menyusul perubahan:** simpan `next` dari halaman terakhir, lalu minta lagi dengan `after` itu. Foto yang berubah muncul lagi dengan `seq` baru, dan foto yang semua filenya hilang muncul dengan `gone: true`. Mulai dari `after=0` untuk semuanya. Kalau `Status.library` berbeda dari yang disimpan klien, data NAS dibuat ulang, jadi mulai lagi dari 0.
- Isinya mencakup foto kiriman **dan** foto di folder lama. `files[].root` bernilai `new` untuk folder tujuan, atau nama folder lamanya. Foto lama baru muncul setelah SHA-256-nya dihitung. `Status.scan` menunjukkan kemajuannya.
- **NAS tidak membuat gambar kecil**, karena prosesornya lemah dan tidak bisa membuka HEIC. HP atau komputer membuatnya lalu mengirimnya dengan `PUT`. `small` bersisi terpanjang 512 piksel, `medium` 2.048 piksel, sudah tegak, tanpa EXIF, paling besar 4 MB.

## Tempat sampah

| Alamat | Isi | Jawaban |
|---|---|---|
| `POST /v1/trash` | `{"photos": ["<sha256>", …]}`, paling banyak 500 | `{"done": ["<sha256>"], "kept": [{"sha256":…, "why":…}]}` |
| `GET /v1/trash` | | `{"days": 30, "photos": [{"at":…, "until":…, "photo": NasPhoto}]}` |
| `POST /v1/trash/restore` | sama seperti `POST /v1/trash` | sama seperti `POST /v1/trash` |

- **Hanya foto di folder tujuan.** Foto yang salah satu salinannya ada di folder lama ditolak dan masuk `kept`, karena folder itu hanya dibaca.
- Filenya dipindah ke `<tujuan>/.potretku/sampah/<sha256>/<letak asalnya>`, bukan disalin atau dihapus. Kalau layanannya rusak pun, fotonya masih bisa diambil dari sana dengan File Station.
- Foto di tempat sampah berstatus `gone` di daftar foto, dan **tidak** disebut ada oleh `photos/check`. Jadi HP tidak pernah menganggapnya aman.
- **Kalau fotonya masih ada di HP, HP mengirimnya lagi.** `POST /v1/uploads` untuk foto yang ada di tempat sampah langsung mengembalikannya ke tempat semula tanpa mengirim ulang. Untuk benar-benar menyingkirkan foto, hapus juga dari HP.
- `restore` memeriksa SHA-256-nya dulu, lalu memasang filenya di letak asalnya. Kalau nama itu sudah dipakai, fotonya mendapat akhiran.
- Isinya dihapus selamanya setelah `POTRETKU_SAMPAH_HARI` hari, 30 kalau tidak diatur. `0` berarti tidak pernah. Tidak ada perintah untuk mengosongkannya lebih cepat.

## Album, favorit, dan catatan lain

| Alamat | Isi | Jawaban |
|---|---|---|
| `GET /v1/changes?after=<seq>&limit=<n>` | | `ChangePage` |
| `POST /v1/changes` | `{"changes": [ChangeIn]}`, paling banyak 1.000 | `{"next": <seq>}` |

HP dan komputer menyamakannya lewat [`core/src/share.rs`](../core/src/share.rs). Setiap catatan punya jenis (`kind`), kunci (`key`), nilai (`value`, JSON apa saja, `null` berarti dihapus), dan waktu (`at`). NAS menyimpan nilai terakhir untuk setiap pasangan `kind` dan `key`. **Yang `at`-nya paling baru berlaku**, dan kalau sama persis, yang datang belakangan. `at` di masa depan dipotong ke jam NAS.

NAS tidak memeriksa arti nilainya. Jenis yang sudah disepakati:

| `kind` | `key` | `value` |
|---|---|---|
| `favorite` | `<sha256>` | `true` atau `null` |
| `archived` | `<sha256>` | `true` atau `null` |
| `caption` | `<sha256>` | teks |
| `taken` | `<sha256>` | detik lokal yang diubah sendiri |
| `spot` | `<sha256>` | `{"lat":…, "lon":…}`, atau `false` kalau lokasinya dibuang |
| `album` | `<id album>` | `{"name":…, "created":…, "cover":"<sha256>", "rule":…}` |
| `album_item` | `<id album>/<sha256>` | waktu ditambahkan |
| `person` | `<uid orang>` | `{"name":…, "hidden":…, "pinned":…, "cover":"<sha256>", "into":"<uid>"}`, `into` hanya berisi kalau sudah digabung ke orang lain |
| `person_faces` | `<uid orang>` | wajah contoh: `[["<sha256>", [x, y, w, h], masa], …]`, paling banyak 80, `masa` adalah `taken` dibagi 90 hari |
| `face_mark` | `<uid tanda>` | `{"photo":"<sha256>", "x":…, "y":…, "w":…, "h":…, "person":"<uid>", "yes":…, "at":…}` |
| `person_apart` | `<uid>/<uid>`, yang kecil dulu | `true` |
| `faces` | `<sha256>` | hasil pindai: `{"model":1, "faces":[{"x":…, "y":…, "w":…, "h":…, "score":…, "quality":…, "print":"<base64>"}]}` |

`<id album>` dibuat di perangkat: 32 huruf hex acak, supaya dua perangkat tidak pernah memakai nomor yang sama. Foto terkunci tidak dikirim dan tidak dicatat di sini.

**Wajah:** HP dan komputer menyamakannya lewat [`core/src/share_people.rs`](../core/src/share_people.rs). Letak kotaknya bagian dari lebar dan tinggi foto yang sudah tegak, 0 sampai 1. `person`, `face_mark`, dan `person_apart` adalah keputusan pengguna, sama dengan tabel bernama sama di `core/src/people.rs` (kolom `changed` menjadi `at`, baris `void = 1` dikirim sebagai `null`). Orang dengan `changed = 0` belum pernah disentuh pengguna dan tidak dikirim. `face_mark` tanpa `person` berarti kotak itu bukan wajah, dan `"yes": false` berarti bukan orang itu.

Tiap perangkat mengelompokkan wajahnya sendiri. `person_faces` memberi tahu perangkat lain wajah mana saja milik orang yang sudah diberi nama. Isinya hanya bertambah, atau berkurang kalau wajahnya ditandai salah, supaya dua perangkat tidak saling mengubah terus. `faces` dikirim untuk foto yang sudah aman di NAS, supaya perangkat lain tidak perlu memindai foto yang sama. Kalau berbeda, `face_mark` yang menang. Nama yang sama di dua perangkat, dengan wajah contoh yang sama, digabung ke `uid` yang lebih kecil.

## Yang sengaja belum ada

- **Lebih dari satu pemilik.** Kolom `owner` sudah ada di setiap perangkat dan foto, dan sekarang selalu `0`.
