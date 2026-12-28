# Potretku

Galeri foto pribadi yang cepat, untuk Android, Mac, dan Windows. Fotomu tersusun menurut tanggal, tempat, dan orangnya, dan semuanya diproses di perangkatmu sendiri.

Di **Android**, lengkap dengan **sync ke NAS sendiri**:

- Lima kerapatan dari Tahun sampai Besar, diganti dengan cubitan, dan lompat ke bulan mana pun.
- Kilas balik dari perjalanan dan hari yang sama di tahun lalu, diputar sebagai cerita.
- Penampil foto, video, dan foto bergerak, lengkap dengan perbesaran tajam, keterangan, tanggal, dan lokasi yang bisa diubah.
- Editor: cahaya dan warna, filter, potong, putar, dan luruskan. Hasilnya disimpan sebagai foto baru.
- Bagikan dalam ukuran asli atau lebih kecil, dengan lokasi dibuang dari salinannya.
- Album sendiri, album pintar yang terisi menurut aturan, arsip, folder terkunci, favorit, tangkapan layar, dan sampah.
- Peta tempat yang jalan tanpa internet, dengan rentang waktu, jejak, dan pemutar perjalanan.
- Orang: foto dikelompokkan menurut wajah yang mirip. Kelompoknya bisa dinamai, digabung, disembunyikan, dan dibetulkan. Setiap pembetulan diingat.
- Foto mirip, untuk memilih yang terbaik dari jepretan beruntun.
- Cari dengan kata biasa, misalnya `video Bandung 2022` atau nama orang.
- Tema terang dan gelap, lima warna, dan pilihan mengurangi gerak.
- Sync ke NAS: foto asli tersalin utuh ke layanan kecil di NAS sendiri, lanjut dari potongan terakhir kalau terputus, dan dicek ulang dengan SHA-256. Yang ada di HP tidak pernah dihapus, dan file di NAS tidak pernah ditimpa.
- Foto yang hanya ada di NAS, termasuk foto lama sebelum memakai Potretku, tampil di linimasa yang sama. Ukuran sedangnya diambil saat dibuka, file aslinya baru saat diperbesar, diputar, atau dibagikan. Bisa dimatikan.
- Menghapus di HP hanya menghapus di HP. Menghapus di NAS perintahnya terpisah, dan fotonya menunggu 30 hari di tempat sampah NAS.
- Memperbarui diri: versi baru muncul di atas foto dan dipasang dengan sekali ketuk.

Di **Mac dan Windows**, tampilannya sama dengan menu di samping:

- Membaca folder mana pun di komputer, termasuk folder NAS yang dibuka lewat Finder atau Explorer. File aslinya hanya dibaca.
- Tersambung ke layanan NAS Potretku: foto baru dan foto lama tampil bersama foto di komputer, tanpa dobel. Isinya baru diambil saat dibuka, dan foto lama di NAS tidak pernah diubah atau dihapus.
- Orang: wajah dicari di komputer, juga di foto yang hanya ada di NAS. Beri nama, gabungkan, betulkan, dan cari foto beberapa orang sekaligus.
- Album, favorit, arsip, keterangan, tanggal, lokasi, dan nama orang sama di semua perangkat yang tersambung ke NAS itu.
- Hampir semuanya bisa dengan keyboard. Tekan `?` untuk melihat pintasannya.
- Foto diseret keluar jendela untuk menyalinnya, dan folder diseret masuk untuk menambahkannya.
- Memperbarui diri dengan satu tombol, seperti di HP.

Tanggal, lokasi, dan keterangan yang diubah hanya dicatat di Potretku, file fotonya tetap. Folder terkunci menyembunyikan foto di dalam Potretku saja: filenya tidak dienkripsi, jadi aplikasi galeri lain masih bisa melihatnya.

Potretku memakai internet untuk dua hal: mengambil versi baru dari halaman Releases repo ini, dan mengirim foto ke NAS yang dipasangkan pemiliknya sendiri. Tanpa NAS, foto, lokasi, dan data wajahnya tidak dikirim ke mana pun. Membuang dan menghapus foto selalu lewat konfirmasi Android.

### Pengenalan wajah

Di HP, wajah dicari di HP itu sendiri. Empat puluh foto terbaru dipindai setiap aplikasinya dibuka, sisanya saat HP diisi daya, atau kapan saja lewat **Pindai sekarang**. Di komputer, pencariannya jalan di latar belakang, dan foto lama di NAS dikerjakan di sini. Pencarian wajah bisa dimatikan di Pengaturan.

Kalau NAS-nya tersambung, hasil pindai, nama, dan pembetulannya disimpan juga di NAS itu, supaya satu foto cukup dipindai sekali dan orangnya sama di semua perangkat. Layanan NAS hanya menyimpannya, tidak ikut mengenali wajah.

- Menemukan wajah memakai model YuNet, mengenali orangnya memakai SFace, keduanya dari [OpenCV Zoo](https://github.com/opencv/opencv_zoo). Model diperkecil ke 8 bit oleh `alat/buat_model_wajah.py` dan dihitung oleh mesin kecil di `core/src/face/net.rs`.
- Diuji dengan 1.440 potret resmi dari 1.297 orang. Pada batas satu salah cocok per 100.000 pasangan, 98,2% pasangan orang yang sama dikenali. Itu potret studio orang dewasa. Foto anak kecil, kakak beradik yang mirip, dan wajah menyamping lebih sulit dan belum diukur.
- Yang disimpan hanya letak wajah dan 128 angka per wajah, di indeks milik aplikasi, dan di NAS sendiri kalau tersambung.

## Susunan

| Folder | Isi |
|---|---|
| `core/` | Inti Rust: indeks SQLite, tanggal, tempat, kumpulan peta, wajah, dan pencarian. Dipakai bersama oleh HP, komputer, dan NAS. |
| `sync/` | Bahasa bersama antara HP, komputer, dan NAS. Aturannya di [`docs/aturan-nas.md`](docs/aturan-nas.md). |
| `nas/` | Layanan kecil untuk NAS yang menerima, mengecek, dan menyimpan foto. [Cara memasangnya di Synology](docs/pasang-di-synology.md). |
| `komputer/mesin/` | Isi aplikasi komputer tanpa jendelanya: memindai folder, gambar kecil, foto NAS, dan semua perintah layar. |
| `komputer/ui/` | Layar aplikasi komputer, halaman biasa tanpa kerangka kerja. |
| `komputer/aplikasi/` | Jendela Tauri: dialog, seret, papan klip, menu, dan pembaruan. |
| `android/ui/` | Semua layar, ditulis dengan Compose tanpa kode khusus Android. |
| `android/app/` | Bagian yang bicara dengan Android: izin, MediaStore, gambar kecil, dan video. |
| `android/pratinjau/` | Menggambar layar `ui` di komputer tanpa Android SDK. |
| `alat/` | Skrip data tempat, data peta, uji emulator, dan kunci tanda tangan. |

## Membangun

Butuh JDK 21, Android SDK dengan NDK, dan Rust.

```sh
cargo test --release
cd android && ./gradlew :app:assembleRelease
```

APK ada di `android/app/build/outputs/apk/release/`. Setiap push juga dibangun di GitHub Actions, lalu dicoba di emulator dengan 6.000 foto palsu dan dengan NAS tiruan yang jaringannya sengaja diganggu.

### Aplikasi komputer

`komputer/` adalah workspace Cargo sendiri. Untuk mengembangkan layarnya, jalankan tanpa jendela lalu buka alamat yang dicetak:

```sh
cd komputer
cargo run --release -p potretku-mesin --example layar -- /tmp/data ui ~/Pictures
```

Aplikasinya dibangun dengan [Tauri](https://tauri.app): `cd komputer/aplikasi && npx @tauri-apps/cli build`. Setiap push dibangun di Mac dan Windows sungguhan, dipasang dari installernya, dipakai oleh [`alat/uji_layar.js`](alat/uji_layar.js), lalu memperbarui dirinya ke versi pura-pura yang lebih baru.

### Merilis dan memperbarui

Naikkan `versionName` di `android/app/build.gradle.kts`, tulis `alat/catatan-rilis/<versi>.md`, gabungkan ke `main`, lalu jalankan alur **Rilis**. Baris yang diawali `- ` di catatan itu tampil di aplikasi sebagai daftar yang baru.

Setiap rilis membawa `terbaru.json`, daftar versi terbaru yang alamatnya tidak pernah berubah: `releases/latest/download/terbaru.json`. Isinya satu bagian per perangkat, dan bagian perangkat lain ikut dibawa dari rilis sebelumnya:

```json
{"android": {"versi": "0.1.1", "kode": 101, "url": "https://…/Potretku-0.1.1.apk", "ukuran": 16707669, "sha256": "…", "baru": ["…"]}}
```

Aplikasi di HP mengecek daftar itu saat dibuka, paling sering sekali dalam enam jam. File baru dipasang hanya kalau SHA-256-nya cocok dan kunci tanda tangannya sama dengan yang terpasang. Mulai Android 12, pemasangannya tidak bertanya lagi setelah izin memasang diberikan sekali.

Untuk komputer, naikkan `version` di `komputer/Cargo.toml`, tulis catatannya, lalu jalankan alur **Rilis komputer**. Bagian `mac` dan `windows` di `terbaru.json` membawa `tanda`, tanda tangan yang dicek aplikasi sebelum memasang. Kuncinya diturunkan dari kunci APK, jadi tidak ada kunci kedua yang harus dijaga.

Untuk Potretku di NAS, naikkan `version` di `nas/Cargo.toml` dan di `image` pada `nas/docker-compose.yml`, tulis catatannya, lalu jalankan alur **Rilis NAS**. Rilisnya berisi image Docker untuk Intel, AMD, dan ARM beserta SHA-256-nya. Rilis ini tidak ditandai sebagai yang terbaru, jadi alamat `terbaru.json` tetap menunjuk ke rilis HP atau komputer.

HP, komputer, dan NAS berbagi satu urutan nomor versi. Halaman rilis terbaru bisa berisi satu perangkat saja, sedangkan `terbaru.json` selalu memuat HP dan komputer.

### Kunci tanda tangan

Supaya versi baru bisa dipasang menimpa yang lama, APK harus selalu memakai kunci yang sama. Pemilik repo cukup menjalankan ini sekali di komputernya:

```sh
bash alat/buat_kunci.sh
```

Kuncinya disimpan di komputer itu dan di GitHub Secrets, tidak pernah di repo. Tanpa kunci itu, APK dari GitHub Actions hanya untuk uji coba.

## Sumber data

- Nama tempat: [GeoNames](https://www.geonames.org/), CC BY 4.0.
- Peta: [Natural Earth](https://www.naturalearthdata.com/), domain publik.
- Huruf: Plus Jakarta Sans, SIL Open Font License (`lisensi/`).
- Menemukan wajah: YuNet, lisensi MIT. Mengenali wajah: SFace, lisensi Apache 2.0 (`lisensi/`).
- Foto uji: `core/tests/data/astronaut.rgb` dari NASA, domain publik. Potret uji di emulator dari [unitedstates/images](https://github.com/unitedstates/images), domain publik, diambil saat uji dan tidak disimpan di repo.
