# Potretku

Galeri foto pribadi yang cepat. Fotomu tersusun menurut tanggal dan tempat, dan semuanya diproses di HP sendiri.

Yang ada sekarang adalah **Tahap 1, galeri di Android**:

- Lima kerapatan dari Tahun sampai Besar, diganti dengan cubitan, dan lompat ke bulan mana pun.
- Kilas balik dari perjalanan dan hari yang sama di tahun lalu, diputar sebagai cerita.
- Penampil foto, video, dan foto bergerak, lengkap dengan perbesaran tajam, keterangan, tanggal, dan lokasi yang bisa diubah.
- Editor: cahaya dan warna, filter, potong, putar, dan luruskan. Hasilnya disimpan sebagai foto baru.
- Bagikan dalam ukuran asli atau lebih kecil, dengan lokasi dibuang dari salinannya.
- Album sendiri, album pintar yang terisi menurut aturan, arsip, folder terkunci, favorit, tangkapan layar, dan sampah.
- Peta tempat yang jalan tanpa internet, dengan rentang waktu, jejak, dan pemutar perjalanan.
- Foto mirip, untuk memilih yang terbaik dari jepretan beruntun.
- Cari dengan kata biasa, misalnya `video Bandung 2022`.
- Tema terang dan gelap, lima warna, dan pilihan mengurangi gerak.

Tanggal, lokasi, dan keterangan yang diubah hanya dicatat di Potretku, file fotonya tetap. Folder terkunci menyembunyikan foto di dalam Potretku saja: filenya tidak dienkripsi, jadi aplikasi galeri lain masih bisa melihatnya.

Potretku tidak meminta izin internet, jadi foto dan lokasinya tidak bisa keluar dari HP lewat aplikasi ini. Membuang dan menghapus foto selalu lewat konfirmasi Android.

Tahap berikutnya adalah sinkron ke NAS, aplikasi komputer, dan pengenalan wajah.

## Susunan

| Folder | Isi |
|---|---|
| `core/` | Inti Rust: indeks SQLite, tanggal, tempat, kumpulan peta, dan pencarian. Dipakai bersama oleh HP, komputer, dan NAS. |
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

APK ada di `android/app/build/outputs/apk/release/`. Setiap push juga dibangun di GitHub Actions, lalu dicoba di emulator dengan 6.000 foto palsu.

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
