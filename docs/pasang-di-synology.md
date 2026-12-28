# Memasang Potretku di Synology

Untuk DSM 7.2 ke atas. Yang dipasang satu container kecil (gambarnya sekitar 8 MB, untuk prosesor Intel, AMD, dan ARM). DSM, Synology Photos, dan foto yang sudah ada tidak diubah.

## Yang perlu ada

- **Container Manager** dari Package Center.
- **Tailscale** di NAS dan di HP, masuk ke akun yang sama.
- **MagicDNS dan HTTPS Certificates** menyala di [pengaturan DNS Tailscale](https://login.tailscale.com/admin/dns). Setelah HTTPS menyala, nama NAS ikut tercatat di daftar sertifikat publik. Isinya tetap hanya bisa dibuka dari tailnet-mu.
- SSH ke NAS, untuk dua perintah di bawah.

Periksa dulu sisa ruang di volume tujuan. Potretku berhenti menerima foto kalau sisanya kurang dari `POTRETKU_SISA_GB`.

## 1. Siapkan foldernya

Buat folder `/volume1/docker/potretku/data` lewat File Station. Tentukan juga folder tujuan foto baru. Kalau folder itu sudah berisi foto tahun dan bulan, foto baru masuk ke susunan yang sama, dan file lama tidak ditimpa.

**Folder tujuan menentukan foto mana yang bisa dihapus dari Potretku.** Semua foto di folder tujuan bisa dibuang dari HP dan komputer, termasuk yang sudah ada di sana sebelum Potretku dipasang, lalu dihapus selamanya setelah `POTRETKU_SAMPAH_HARI`. Dua pilihan yang aman untuk foto lama:

- **Folder baru untuk Potretku**, dan folder foto lama dipasang ke `/lama/...` dengan `:ro`. Semuanya tetap tampil bersama di aplikasi, tapi foto lama tidak bisa dibuang dari sana.
- **Folder foto lama sebagai tujuan**, dengan `POTRETKU_SAMPAH_HARI: "0"`. Foto yang dibuang tetap tersimpan di `.potretku/sampah` sampai kamu sendiri yang menghapusnya.

Folder `data` juga menyimpan gambar kecil, jadi taruh di volume yang masih lega kalau fotonya puluhan ribu.

Lewat SSH, lihat nomor akunmu:

```sh
id
```

Misalnya `uid=1026(nama) gid=100(users)` berarti `user: "1026:100"`. Akun itu harus boleh menulis di folder tujuan dan di folder `data`.

## 2. Jalankan container-nya

Di Container Manager, buka **Project**, lalu **Create**. Pilih folder `/volume1/docker/potretku`, dan tempel isi [`nas/docker-compose.yml`](../nas/docker-compose.yml). Ubah empat hal:

- `user`, dari langkah 1.
- `POTRETKU_ALAMAT`, alamat NAS di Tailscale. Bisa dilihat dengan `tailscale status --json | grep DNSName`, tanpa titik di belakangnya.
- Folder yang dipasang ke `/tujuan`.
- Folder foto lama yang dipasang ke `/lama/...`. Tetap pakai `:ro`. Folder Synology Photos pribadi biasanya `/volume1/homes/NAMA/Photos`. Baris ini boleh dihapus kalau tidak ada.

Jangan memasang satu folder yang sama ke `/tujuan` dan `/lama`.

## 3. Buka lewat Tailscale

Lewat SSH, sekali saja:

```sh
sudo tailscale serve --bg --https=443 localhost:8470
```

Pengaturan ini tetap ada setelah NAS dinyalakan ulang. Kalau perintah `tailscale` tidak ditemukan, pakai `/var/packages/Tailscale/target/bin/tailscale`. Kalau port 443 sudah dipakai layanan lain di `tailscale serve`, ganti menjadi `--https=8443` dan tambahkan `:8443` di `POTRETKU_ALAMAT`.

Coba buka `https://NAMA-NAS.NAMA-TAILNET.ts.net` di HP. Kalau muncul "Potretku berjalan di sini", sambungannya sudah benar.

## 4. Pasangkan HP

Buka log container `potretku` di Container Manager. Di sana ada kode QR dan kode delapan huruf. Pindai QR-nya dengan kamera HP, atau di Potretku buka **Pengaturan**, **Sync ke NAS**, lalu ketik alamat dan kodenya.

Belum ada foto yang dikirim sampai kamu memilih folder dan menekan **Mulai kirim**.

Perangkat berikutnya dipasangkan dari HP. Kalau semua perangkat hilang, buat kode baru dari terminal container dengan `potretku-nas kode`.

## Foto yang dihapus

Foto NAS yang dihapus dari Potretku pindah dulu ke `.potretku/sampah` di folder tujuan, dan dihapus selamanya setelah 30 hari. Sebelum itu bisa dikembalikan: di komputer lewat **Pengaturan**, **NAS**, **Tempat sampah NAS**, dan di HP lewat **Sync ke NAS**, **Foto di NAS**. Lamanya diatur dengan `POTRETKU_SAMPAH_HARI`, dan `0` berarti tidak pernah dihapus sendiri. Foto di folder lama tidak bisa dihapus dari Potretku.

Kalau fotonya masih ada di HP yang tersambung, HP itu mengembalikannya ke NAS. Hapus juga di HP kalau memang tidak mau disimpan.

## Memperbarui

Di Container Manager, buka **Image**, pilih `ghcr.io/arunevi/potretku-nas`, tekan **Update**, lalu bangun ulang project-nya. Indeks dan daftar perangkat ada di folder `data`, jadi tidak ikut hilang.

Menghapus foto NAS dari HP atau komputer butuh layanan versi 0.2.0 ke atas. Versinya tertulis di baris pertama log container.

## Melepas

Hapus project-nya, lalu jalankan `sudo tailscale serve --https=443 off`. Semua foto tetap ada sebagai file biasa. Yang tersisa hanya folder `data` dan folder tersembunyi `.potretku` di folder tujuan.

## Kalau ada masalah

| Yang terlihat | Artinya |
|---|---|
| Container Manager: "denied" atau "unauthorized" saat mengunduh | Paket `potretku-nas` di GitHub masih privat. Pemilik repo mengubahnya sekali di **Package settings**, **Change visibility** |
| Log: "Folder tujuan tidak bisa ditulis" | Nomor di `user` salah, atau akun itu tidak punya izin tulis |
| Log: "bukan folder yang dipakai sebelumnya" | Disk belum terpasang, atau foldernya diganti. Kalau memang diganti, jalankan `potretku-nas terima-tujuan` di terminal container |
| HP: "NAS sedang mendata foto yang sudah ada" | Hanya di awal. Puluhan ribu file butuh beberapa menit |
| HP: "NAS tidak terjangkau" | Tailscale di HP atau NAS mati |

NAS tanpa RAID dan tanpa cadangan tetap berisiko: kalau disknya rusak, foto yang hanya ada di sana hilang. Potretku tidak menggantikan cadangan kedua.
