# Potretku

Galeri foto pribadi yang cepat. Fotomu tersusun menurut tanggal, tempat, dan orangnya, dan semuanya diproses di HP sendiri.

Yang ada sekarang adalah **galeri di Android**, lengkap dengan **sync ke NAS sendiri**:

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
- Memperbarui diri: versi baru muncul di atas foto dan dipasang dengan sekali ketuk.

Tanggal, lokasi, dan keterangan yang diubah hanya dicatat di Potretku, file fotonya tetap. Folder terkunci menyembunyikan foto di dalam Potretku saja: filenya tidak dienkripsi, jadi aplikasi galeri lain masih bisa melihatnya.

Potretku memakai internet untuk dua hal: mengambil versi baru dari halaman Releases repo ini, dan mengirim foto ke NAS yang dipasangkan pemiliknya sendiri. Tanpa NAS, foto dan lokasinya tidak dikirim ke mana pun. Membuang dan menghapus foto selalu lewat konfirmasi Android.

### Pengenalan wajah

Wajah dicari di HP itu sendiri. Empat puluh foto terbaru dipindai setiap aplikasinya dibuka, sisanya saat HP diisi daya, atau kapan saja lewat **Pindai sekarang**. Pencarian wajah bisa dimatikan di Pengaturan.

- Menemukan wajah memakai model YuNet, mengenali orangnya memakai SFace, keduanya dari [OpenCV Zoo](https://github.com/opencv/opencv_zoo). Model diperkecil ke 8 bit oleh `alat/buat_model_wajah.py` dan dihitung oleh mesin kecil di `core/src/face/net.rs`.
- Diuji dengan 1.440 potret resmi dari 1.297 orang. Pada batas satu salah cocok per 100.000 pasangan, 98,2% pasangan orang yang sama dikenali. Itu potret studio orang dewasa. Foto anak kecil, kakak beradik yang mirip, dan wajah menyamping lebih sulit dan belum diukur.
- Yang disimpan hanya letak wajah dan 128 angka per wajah, di indeks milik aplikasi.

Tahap berikutnya adalah aplikasi komputer.

## Susunan

| Folder | Isi |
|---|---|
| `core/` | Inti Rust: indeks SQLite, tanggal, tempat, kumpulan peta, wajah, dan pencarian. Dipakai bersama oleh HP, komputer, dan NAS. |
| `sync/` | Bahasa bersama antara HP, komputer, dan NAS. Aturannya di [`docs/aturan-nas.md`](docs/aturan-nas.md). |
| `nas/` | Layanan kecil untuk NAS yang menerima, mengecek, dan menyimpan foto. [Cara memasangnya di Synology](docs/pasang-di-synology.md). |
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

### Merilis dan memperbarui

Naikkan `versionName` di `android/app/build.gradle.kts`, tulis `alat/catatan-rilis/<versi>.md`, gabungkan ke `main`, lalu jalankan alur **Rilis**. Baris yang diawali `- ` di catatan itu tampil di aplikasi sebagai daftar yang baru.

Setiap rilis membawa `terbaru.json`, daftar versi terbaru yang alamatnya tidak pernah berubah: `releases/latest/download/terbaru.json`. Isinya satu bagian per perangkat, dan bagian perangkat lain ikut dibawa dari rilis sebelumnya:

```json
{"android": {"versi": "0.1.1", "kode": 101, "url": "https://…/Potretku-0.1.1.apk", "ukuran": 16707669, "sha256": "…", "baru": ["…"]}}
```

Aplikasi di HP mengecek daftar itu saat dibuka, paling sering sekali dalam enam jam. File baru dipasang hanya kalau SHA-256-nya cocok dan kunci tanda tangannya sama dengan yang terpasang. Mulai Android 12, pemasangannya tidak bertanya lagi setelah izin memasang diberikan sekali.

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
