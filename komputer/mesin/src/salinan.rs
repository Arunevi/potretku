//! Menulis file baru: salinan untuk dibagikan dan hasil edit. File yang sudah ada tidak pernah ditimpa.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use chrono::DateTime;
use potretku_core::{Photo, read_meta_from};
use potretku_gambar::Batas;
use serde_json::{Value, json};

use crate::{Galat, Hasil, Mesin, alamat, di_jaringan};

/// `IMG_1.jpg`, lalu `IMG_1 (2).jpg`, dan seterusnya.
fn file_baru(folder: &Path, pokok: &str, akhiran: &str) -> Hasil<(File, PathBuf)> {
    for n in 1..10_000 {
        let p = folder.join(if n == 1 {
            format!("{pokok}.{akhiran}")
        } else {
            format!("{pokok} ({n}).{akhiran}")
        });
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&p)
        {
            Ok(f) => return Ok((f, p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(Galat(format!(
                    "Tidak bisa menulis di {}: {e}",
                    folder.display()
                )));
            }
        }
    }
    Err("Terlalu banyak file bernama sama.".into())
}

fn pisah(nama: &str) -> (&str, &str) {
    nama.rsplit_once('.').unwrap_or((nama, "jpg"))
}

impl Mesin {
    pub(crate) fn salin(
        &self,
        ids: &[i64],
        tujuan: &Path,
        ukuran: &str,
        tanpa_lokasi: bool,
    ) -> Hasil<Value> {
        if !tujuan.is_dir() {
            return Err("Folder tujuannya tidak ditemukan.".into());
        }
        let sisi = match ukuran {
            "asli" => None,
            "sedang" => Some(2048),
            _ => Some(1080),
        };
        let mut jadi: Vec<String> = vec![];
        let mut gagal: Vec<String> = vec![];
        for l in self.indeks.located(ids)? {
            let asal = alamat(&l);
            let (pokok, akhiran) = pisah(&l.name);
            let hasil = match sisi {
                Some(s) if !l.mime.starts_with("video/") => (|| {
                    let g = potretku_gambar::foto(
                        &asal,
                        Batas {
                            pendek: s,
                            panjang: s,
                        },
                    )?
                    .gambar
                    .jpeg(86)?;
                    let p = self
                        .indeks
                        .photo(l.id)?
                        .ok_or("Foto ini sudah tidak tercatat.")?;
                    let (mut f, tuju) = file_baru(tujuan, pokok, "jpg")?;
                    f.write_all(&dengan_exif(&g, &p, !tanpa_lokasi))?;
                    Ok(tuju)
                })(),
                _ => salin_utuh(&asal, tujuan, pokok, akhiran, &l.mime, tanpa_lokasi),
            };
            match hasil {
                Ok(p) => jadi.push(p.to_string_lossy().into_owned()),
                Err(e) => gagal.push(format!("{}: {e}", l.name)),
            }
        }
        if jadi.is_empty() && !gagal.is_empty() {
            return Err(Galat(gagal.swap_remove(0)));
        }
        Ok(json!({ "jadi": jadi, "gagal": gagal }))
    }

    /// Menyimpan hasil edit sebagai file baru di samping aslinya, atau di folder Gambar kalau aslinya baca saja.
    pub(crate) fn simpan_edit(&self, id: i64, jpeg: &[u8]) -> Hasil<i64> {
        if !jpeg.starts_with(&[0xff, 0xd8]) {
            return Err("Hasil edit tidak dikenali.".into());
        }
        let l = self.satu(id)?;
        let p = self
            .indeks
            .photo(id)?
            .ok_or("Foto ini sudah tidak tercatat.")?;
        let mut folder = PathBuf::from(&l.path);
        if di_jaringan(&folder) || !folder.is_dir() {
            folder = self.sumber().iter().map(|s| PathBuf::from(&s.alamat)).find(|s| !di_jaringan(s) && s.is_dir()).ok_or(
                "Folder aslinya hanya bisa dibaca. Tambahkan satu folder di komputer ini di Pengaturan, supaya hasil edit bisa disimpan di sana.",
            )?;
        }
        let (mut f, tuju) = file_baru(&folder, &format!("{}_edit", pisah(&l.name).0), "jpg")?;
        f.write_all(&dengan_exif(jpeg, &p, true))?;
        f.sync_all()?;
        drop(f);
        self.pindai()?;
        let nama = tuju.file_name().unwrap_or_default().to_string_lossy();
        let baru = crate::pindai::nomor(&format!("{}{nama}", crate::pindai::dengan_garis(&folder)));
        let baru =
            self.indeks.ids_of(&[baru])?[0].ok_or("Hasil edit tersimpan, tapi belum terbaca.")?;
        if p.favorite {
            self.indeks.set_favorite(vec![baru], true)?;
        }
        if let Some(k) = p.caption {
            self.indeks.set_caption(baru, k)?;
        }
        self.berubah();
        Ok(baru)
    }
}

fn salin_utuh(
    asal: &Path,
    tujuan: &Path,
    pokok: &str,
    akhiran: &str,
    mime: &str,
    tanpa_lokasi: bool,
) -> Hasil<PathBuf> {
    let mut a = File::open(asal).map_err(|_| Galat("File aslinya tidak ditemukan.".into()))?;
    let (mut f, tuju) = file_baru(tujuan, pokok, akhiran)?;
    let hasil = (|| {
        std::io::copy(&mut a, &mut f)?;
        if tanpa_lokasi && punya_lokasi(&mut f, mime)? {
            hapus_lokasi(&mut f, mime)?;
            // Dibaca ulang. Kalau masih ada, salinannya tidak boleh dianggap bersih.
            if punya_lokasi(&mut f, mime)? {
                return Err("Lokasi di jenis file ini tidak bisa dihapus. Pilih ukuran Sedang supaya dibuat ulang tanpa lokasi.".into());
            }
        }
        if let Ok(t) = a.metadata().and_then(|m| m.modified()) {
            _ = f.set_modified(t);
        }
        f.sync_all()?;
        Ok(tuju.clone())
    })();
    if hasil.is_err() {
        drop(f);
        // File ini baru saja dibuat di atas, bukan milik pengguna.
        _ = std::fs::remove_file(&tuju);
    }
    hasil
}

fn punya_lokasi(f: &mut File, mime: &str) -> Hasil<bool> {
    f.rewind()?;
    if read_meta_from(&mut *f, mime).lat.is_some() {
        return Ok(true);
    }
    if let Some(p) = potretku_core::motion_offset_in(f) {
        // Video di ekor foto bergerak menyimpan lokasinya sendiri.
        let mut ekor = vec![];
        f.seek(SeekFrom::Start(p))?;
        f.read_to_end(&mut ekor)?;
        return Ok(read_meta_from(std::io::Cursor::new(ekor), "video/mp4")
            .lat
            .is_some());
    }
    Ok(false)
}

fn hapus_lokasi(f: &mut File, mime: &str) -> Hasil<()> {
    let panjang = f.seek(SeekFrom::End(0))?;
    if mime.starts_with("video/") {
        // Hanya bagian `moov` yang perlu dibaca, jadi video besar tidak dimuat seluruhnya.
        let mut di = 0;
        while di + 8 <= panjang {
            let mut k = [0u8; 16];
            f.seek(SeekFrom::Start(di))?;
            let n = 16.min(panjang - di) as usize;
            f.read_exact(&mut k[..n])?;
            let besar = match u32::from_be_bytes(k[..4].try_into().unwrap()) {
                1 => u64::from_be_bytes(k[8..].try_into().unwrap()),
                0 => panjang - di,
                b => b.into(),
            };
            if &k[4..8] == b"moov" && besar < 256 << 20 {
                return tambal(f, di, besar.min(panjang - di), bersihkan_video);
            }
            di = di.saturating_add(besar.max(8));
        }
        return Ok(());
    }
    if let Some(p) = potretku_core::motion_offset_in(f) {
        tambal(f, p, panjang - p, bersihkan_video)?;
    }
    // EXIF dan XMP selalu di bagian depan.
    tambal(f, 0, panjang.min(16 << 20), bersihkan_exif)
}

fn tambal(f: &mut File, di: u64, n: u64, ubah: fn(&mut [u8])) -> Hasil<()> {
    let mut b = vec![0u8; n as usize];
    f.seek(SeekFrom::Start(di))?;
    f.read_exact(&mut b)?;
    ubah(&mut b);
    f.seek(SeekFrom::Start(di))?;
    f.write_all(&b)?;
    Ok(())
}

fn cari(b: &[u8], c: &[u8], dari: usize) -> Option<usize> {
    b.get(dari..)?
        .windows(c.len())
        .position(|w| w == c)
        .map(|p| p + dari)
}

/// Panjangnya tidak berubah, jadi bagian lain file tetap di tempatnya.
fn bersihkan_video(b: &mut [u8]) {
    let mut di = 0;
    while let Some(p) = cari(b, b"\xa9xyz", di) {
        di = p + 4;
        if p < 4 {
            continue;
        }
        let n = u32::from_be_bytes(b[p - 4..p].try_into().unwrap()) as usize;
        if (12..=256).contains(&n) && p - 4 + n <= b.len() {
            b[p..p + 4].copy_from_slice(b"free");
            b[p + 4..p - 4 + n].fill(0);
        }
    }
    if cari(b, b"ISO6709", 0).is_none() {
        return;
    }
    // Gaya Apple menyimpannya sebagai teks, misalnya `+35.6586+139.7454+035.000/`.
    let mut i = 0;
    while i < b.len() {
        if !matches!(b[i], b'+' | b'-') {
            i += 1;
            continue;
        }
        let n = b[i..]
            .iter()
            .take_while(|c| matches!(c, b'+' | b'-' | b'.' | b'0'..=b'9'))
            .count();
        let s = &b[i..i + n];
        if n >= 10
            && s.iter().filter(|c| matches!(c, b'+' | b'-')).count() >= 2
            && s.contains(&b'.')
        {
            b[i..i + n].fill(b' ');
        }
        i += n.max(1);
    }
}

fn bersihkan_exif(b: &mut [u8]) {
    let mut di = 0;
    while let Some(p) = cari(b, b"Exif\0\0", di) {
        di = p + 6;
        _ = kosongkan_gps(&mut b[p + 6..]);
    }
    // PNG dan sebagian HEIC menaruh TIFF tanpa kata Exif di depannya, dan XMP menulis lokasinya sebagai teks.
    for tanda in [b"exif:GPS".as_slice(), b"GPSLatitude", b"GPSLongitude"] {
        let mut di = 0;
        while let Some(p) = cari(b, tanda, di) {
            di = p + tanda.len();
            let ujung = (di + 160).min(b.len());
            for c in &mut b[di..ujung] {
                if matches!(*c, b'<' | b'>') {
                    break;
                }
                if c.is_ascii_digit() {
                    *c = b'0';
                }
            }
        }
    }
}

/// Mengosongkan daftar GPS di dalam TIFF. Daftar lainnya tidak tersentuh.
fn kosongkan_gps(t: &mut [u8]) -> Option<()> {
    let kecil = match t.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_di = |t: &[u8], p: usize| {
        t.get(p..p + 2).map(|b| {
            if kecil {
                u16::from_le_bytes([b[0], b[1]])
            } else {
                u16::from_be_bytes([b[0], b[1]])
            }
        })
    };
    let u32_di = |t: &[u8], p: usize| {
        t.get(p..p + 4).map(|b| {
            let b: [u8; 4] = b.try_into().unwrap();
            if kecil {
                u32::from_le_bytes(b)
            } else {
                u32::from_be_bytes(b)
            }
        })
    };
    let awal = u32_di(t, 4)? as usize;
    for i in 0..u16_di(t, awal)? as usize {
        let e = awal + 2 + i * 12;
        if u16_di(t, e)? != 0x8825 {
            continue;
        }
        let gps = u32_di(t, e + 8)? as usize;
        let n = u16_di(t, gps)? as usize;
        for k in 0..n.min(64) {
            let e = gps + 2 + k * 12;
            let (jenis, jumlah) = (u16_di(t, e + 2)?, u32_di(t, e + 4)? as usize);
            let besar = jumlah.saturating_mul(
                [0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8]
                    .get(jenis as usize)
                    .copied()
                    .unwrap_or(0),
            );
            if besar > 4 {
                let p = u32_di(t, e + 8)? as usize;
                if let Some(d) = p.checked_add(besar).and_then(|u| t.get_mut(p..u)) {
                    d.fill(0);
                }
            }
            t.get_mut(e..e + 12)?.fill(0);
        }
        t.get_mut(gps..gps + 2)?.fill(0);
    }
    Some(())
}

/// JPEG dengan tanggal, kamera, dan kalau diminta juga lokasi, menurut indeks.
pub(crate) fn dengan_exif(jpeg: &[u8], p: &Photo, lokasi: bool) -> Vec<u8> {
    let teks = |s: &str| [s.as_bytes(), b"\0"].concat();
    let waktu = DateTime::from_timestamp(p.taken_local, 0)
        .unwrap_or_default()
        .format("%Y:%m:%d %H:%M:%S")
        .to_string();
    let derajat = |v: f64| {
        let v = v.abs();
        let (d, m) = (v.floor(), (v * 60.0) % 60.0);
        let s = ((v * 3600.0) % 60.0 * 10_000.0).round();
        [(d as u32, 1u32), (m.floor() as u32, 1), (s as u32, 10_000)]
            .iter()
            .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
            .collect::<Vec<u8>>()
    };
    // (tanda, jenis, jumlah, isi)
    type Baris = (u16, u16, u32, Vec<u8>);
    let ascii = |t: u16, s: &str| -> Baris { (t, 2, s.len() as u32 + 1, teks(s)) };
    let mut utama: Vec<Baris> = vec![(0x0112, 3, 1, vec![1, 0])];
    if let Some(k) = &p.camera {
        utama.insert(0, ascii(0x0110, k));
    }
    let rinci: Vec<Baris> = vec![ascii(0x9003, &waktu)];
    let mut gps: Vec<Baris> = vec![];
    if let (true, Some(a), Some(b)) = (lokasi, p.lat, p.lon) {
        gps = vec![
            ascii(1, if a < 0.0 { "S" } else { "N" }),
            (2, 5, 3, derajat(a)),
            ascii(3, if b < 0.0 { "W" } else { "E" }),
            (4, 5, 3, derajat(b)),
        ];
    }
    // Letak tiap daftar dihitung dulu, karena yang utama menunjuk ke dua lainnya.
    let besar = |d: &[Baris], n: usize| {
        2 + (d.len() + n) * 12
            + 4
            + d.iter()
                .filter(|b| b.3.len() > 4)
                .map(|b| b.3.len().next_multiple_of(2))
                .sum::<usize>()
    };
    let tunjuk = 1 + usize::from(!gps.is_empty());
    let di_rinci = 8 + besar(&utama, tunjuk);
    let di_gps = di_rinci + besar(&rinci, 0);
    utama.push((0x8769, 4, 1, (di_rinci as u32).to_le_bytes().to_vec()));
    if !gps.is_empty() {
        utama.push((0x8825, 4, 1, (di_gps as u32).to_le_bytes().to_vec()));
    }
    let mut t = b"II*\0\x08\0\0\0".to_vec();
    for d in [&utama, &rinci, &gps] {
        if d.is_empty() {
            continue;
        }
        let mut isi = t.len() + 2 + d.len() * 12 + 4;
        let mut ekor = vec![];
        t.extend((d.len() as u16).to_le_bytes());
        for (tanda, jenis, jumlah, b) in d {
            t.extend(tanda.to_le_bytes());
            t.extend(jenis.to_le_bytes());
            t.extend(jumlah.to_le_bytes());
            if b.len() > 4 {
                t.extend((isi as u32).to_le_bytes());
                ekor.extend(b);
                if b.len() % 2 == 1 {
                    ekor.push(0);
                }
                isi += b.len().next_multiple_of(2);
            } else {
                t.extend(b);
                t.extend(vec![0; 4 - b.len()]);
            }
        }
        t.extend([0; 4]);
        t.extend(ekor);
    }
    let mut o = Vec::with_capacity(jpeg.len() + t.len() + 12);
    o.extend(&jpeg[..2]);
    o.extend([0xff, 0xe1]);
    o.extend(((t.len() + 8) as u16).to_be_bytes());
    o.extend(b"Exif\0\0");
    o.extend(t);
    o.extend(&jpeg[2..]);
    o
}
