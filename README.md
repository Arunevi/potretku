# Potretku

Galeri foto pribadi yang cepat. Fotomu tersusun menurut tanggal dan tempat, dan semuanya diproses di HP sendiri.

Yang ada sekarang adalah **Tahap 1, galeri di Android**:

- Lima kerapatan dari Tahun sampai Besar, diganti dengan cubitan.
- Penampil foto, video, dan foto bergerak, lengkap dengan perbesaran tajam dan info foto.
- Peta tempat yang jalan tanpa internet, dan daftar kota.
- Album sendiri, folder HP, favorit, video, tangkapan layar, dan sampah.
- Cari dengan kata biasa, misalnya `video Bandung 2022`.
- Tema terang dan gelap, lima warna, dan pilihan mengurangi gerak.

Potretku tidak meminta izin internet, jadi foto dan lokasinya tidak bisa keluar dari HP lewat aplikasi ini. Membuang dan menghapus foto selalu lewat konfirmasi Android.

Tahap berikutnya adalah sinkron ke NAS, aplikasi komputer, dan pengenalan wajah.

## Susunan

| Folder | Isi |
|---|---|
| `core/` | Inti Rust: indeks SQLite, tanggal, tempat, kumpulan peta, dan pencarian. Dipakai bersama oleh HP, komputer, dan NAS. |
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
