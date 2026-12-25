//! Foto dan video menjadi gambar kecil.
//!
//! macOS dan Windows punya pembaca sendiri untuk HEIC, RAW, dan video, jadi itu yang dipakai.
//! Sisanya dibaca dengan pustaka Rust, yang hasilnya sama di semua sistem.

use std::path::Path;

use fast_image_resize as fr;
use image::{DynamicImage, ImageDecoder, ImageReader};

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod sistem;
#[cfg(windows)]
#[path = "windows.rs"]
mod sistem;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "lain.rs"]
mod sistem;

pub type Hasil<T> = Result<T, String>;

/// Tiga byte per titik, sudah tegak.
#[derive(Clone)]
pub struct Gambar {
    pub lebar: u32,
    pub tinggi: u32,
    pub rgb: Vec<u8>,
}

/// Hasil membuka file: gambarnya, dan ukuran file aslinya setelah ditegakkan.
pub struct Terbuka {
    pub gambar: Gambar,
    pub asli: (u32, u32),
}

impl Terbuka {
    /// `w` dan `h` boleh masih rebah, bentuk gambarnya yang menentukan.
    fn baru(gambar: Gambar, w: u32, h: u32) -> Self {
        let rebah = (w > h) != (gambar.lebar > gambar.tinggi) && gambar.lebar != gambar.tinggi;
        Self { asli: if rebah { (h, w) } else { (w, h) }, gambar }
    }
}

/// Batas ukuran: gambar diperkecil sampai sisi pendeknya `pendek`, kecuali sisi panjangnya jadi melebihi `panjang`.
#[derive(Clone, Copy)]
pub struct Batas {
    pub pendek: u32,
    pub panjang: u32,
}

impl Batas {
    /// Gambar tidak pernah diperbesar.
    pub fn pas(self, w: u32, h: u32) -> (u32, u32) {
        let (w, h) = (w.max(1), h.max(1));
        let k = (f64::from(self.pendek) / f64::from(w.min(h))).min(f64::from(self.panjang) / f64::from(w.max(h))).min(1.0);
        let s = |v: u32| ((f64::from(v) * k).round() as u32).max(1);
        (s(w), s(h))
    }
}

/// Foto yang sudah diperkecil dan ditegakkan.
pub fn foto(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    if sistem::UTAMA {
        sistem::foto(path, batas).or_else(|e| pustaka(path, batas).map_err(|_| e))
    } else {
        pustaka(path, batas).or_else(|e| sistem::foto(path, batas).map_err(|_| e))
    }
}

/// Satu bingkai dari awal video.
pub fn video(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    sistem::video(path, batas)
}

/// Lebar dan tinggi menurut kepala file, sebelum ditegakkan.
pub fn ukuran(path: &Path) -> Option<(u32, u32)> {
    let s = imagesize::size(path).ok()?;
    (s.width > 0 && s.height > 0).then_some((s.width as u32, s.height as u32))
}

fn pustaka(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    let teks = |e: image::ImageError| e.to_string();
    let mut r = ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let mut batas_memori = image::Limits::default();
    batas_memori.max_alloc = Some(2 << 30);
    r.limits(batas_memori);
    let mut d = r.into_decoder().map_err(teks)?;
    let arah = d.orientation().map_err(teks)?;
    let g = DynamicImage::from_decoder(d).map_err(teks)?;
    let asli = (g.width(), g.height());
    let (w, h) = batas.pas(asli.0, asli.1);
    let kecil = Gambar::dari(g).ubah_ukuran(w, h)?;
    let mut d = DynamicImage::ImageRgb8(image::RgbImage::from_raw(kecil.lebar, kecil.tinggi, kecil.rgb).ok_or("ukuran tidak cocok")?);
    d.apply_orientation(arah);
    Ok(Terbuka::baru(Gambar::dari(d), asli.0, asli.1))
}

impl Gambar {
    /// Bagian yang tembus pandang menjadi putih.
    fn dari(g: DynamicImage) -> Self {
        let (lebar, tinggi) = (g.width(), g.height());
        let rgb = if g.color().has_alpha() {
            let a = g.into_rgba8();
            a.pixels().flat_map(|p| [0, 1, 2].map(|i| ((u32::from(p[i]) * u32::from(p[3]) + 255 * (255 - u32::from(p[3]))) / 255) as u8)).collect()
        } else {
            g.into_rgb8().into_raw()
        };
        Self { lebar, tinggi, rgb }
    }

    pub fn dari_jpeg(b: &[u8]) -> Hasil<Self> {
        image::load_from_memory_with_format(b, image::ImageFormat::Jpeg).map(Self::dari).map_err(|e| e.to_string())
    }

    /// JPEG, PNG, atau WebP dari memori.
    pub fn dari_isi(b: &[u8]) -> Hasil<Self> {
        image::load_from_memory(b).map(Self::dari).map_err(|e| e.to_string())
    }

    pub fn batasi(&self, b: Batas) -> Hasil<Self> {
        let (w, h) = b.pas(self.lebar, self.tinggi);
        self.ubah_ukuran(w, h)
    }

    /// Mengecilkan persis ke `w` x `h`, walau bentuknya jadi gepeng.
    pub fn ubah_ukuran(&self, w: u32, h: u32) -> Hasil<Self> {
        if (w, h) == (self.lebar, self.tinggi) {
            return Ok(self.clone());
        }
        let e = |e: &dyn std::fmt::Display| e.to_string();
        let asal = fr::images::ImageRef::new(self.lebar, self.tinggi, &self.rgb, fr::PixelType::U8x3).map_err(|x| e(&x))?;
        let mut hasil = fr::images::Image::new(w, h, fr::PixelType::U8x3);
        let cara = fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom));
        fr::Resizer::new().resize(&asal, &mut hasil, &cara).map_err(|x| e(&x))?;
        Ok(Self { lebar: w, tinggi: h, rgb: hasil.into_vec() })
    }

    /// Bagian yang dimulai dari `x`, `y`. Yang keluar dari tepi dipangkas.
    pub fn potong(&self, x: u32, y: u32, w: u32, h: u32) -> Self {
        let (x, y) = (x.min(self.lebar - 1), y.min(self.tinggi - 1));
        let (w, h) = (w.clamp(1, self.lebar - x), h.clamp(1, self.tinggi - y));
        let rgb = (y..y + h).flat_map(|b| &self.rgb[((b * self.lebar + x) * 3) as usize..][..(w * 3) as usize]).copied().collect();
        Self { lebar: w, tinggi: h, rgb }
    }

    /// Empat byte per titik, untuk pengenal wajah.
    pub fn rgba(&self) -> Vec<u8> {
        self.rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()
    }

    pub fn jpeg(&self, mutu: u8) -> Hasil<Vec<u8>> {
        let mut b = Vec::with_capacity(self.rgb.len() / 8);
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, mutu)
            .encode(&self.rgb, self.lebar, self.tinggi, image::ExtendedColorType::Rgb8)
            .map_err(|e| e.to_string())?;
        Ok(b)
    }

    /// Warna rata-rata, 0xRRGGBB.
    pub fn warna(&self) -> u32 {
        let n = (self.rgb.len() / 3).max(1) as u64;
        let mut s = [0u64; 3];
        for p in self.rgb.as_chunks::<3>().0 {
            (0..3).for_each(|i| s[i] += u64::from(p[i]));
        }
        s.iter().fold(0, |a, v| a << 8 | (v / n) as u32)
    }

    /// Sidik 64 bit dari beda terang antar titik, untuk mencari jepretan yang mirip.
    pub fn sidik(&self) -> Hasil<i64> {
        let k = self.ubah_ukuran(9, 8)?;
        let terang: Vec<u32> = k.rgb.as_chunks::<3>().0.iter().map(|p| u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114).collect();
        let mut b = 0u64;
        for y in 0..8 {
            for x in 0..8 {
                b = b << 1 | u64::from(terang[y * 9 + x] < terang[y * 9 + x + 1]);
            }
        }
        Ok(b as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batas_ukuran() {
        let b = Batas { pendek: 400, panjang: 1600 };
        assert_eq!(b.pas(4000, 3000), (533, 400));
        assert_eq!(b.pas(3000, 4000), (400, 533));
        assert_eq!(b.pas(300, 200), (300, 200));
        assert_eq!(b.pas(10_000, 1000), (1600, 160));
    }

    #[test]
    fn memotong() {
        let g = Gambar { lebar: 4, tinggi: 3, rgb: (0..36).collect() };
        let p = g.potong(1, 1, 2, 9);
        assert_eq!((p.lebar, p.tinggi, p.rgb), (2, 2, vec![15, 16, 17, 18, 19, 20, 27, 28, 29, 30, 31, 32]));
        assert_eq!(g.potong(9, 9, 1, 1).rgb, [33, 34, 35]);
        assert_eq!(g.potong(0, 0, 1, 1).rgba(), [0, 1, 2, 255]);
    }

    #[test]
    fn jpeg_bolak_balik() {
        let g = Gambar { lebar: 64, tinggi: 48, rgb: [200, 40, 10].repeat(64 * 48) };
        let b = Gambar::dari_jpeg(&g.jpeg(90).unwrap()).unwrap();
        assert_eq!((b.lebar, b.tinggi), (64, 48));
        assert!((b.warna() >> 16).abs_diff(200) < 4);
    }

    /// Dijalankan di macOS dan Windows juga, jadi pembaca milik sistem ikut teruji.
    #[test]
    fn foto_miring_ditegakkan() {
        let d = std::env::temp_dir().join(format!("potretku-gambar-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("miring.jpg");
        // Kiri merah, kanan biru, lalu ditandai harus diputar 90 derajat searah jarum jam.
        let mut g = Gambar { lebar: 800, tinggi: 400, rgb: vec![0; 800 * 400 * 3] };
        for (i, t) in g.rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            t.copy_from_slice(if i % 800 < 400 { &[230, 20, 20] } else { &[20, 20, 230] });
        }
        let j = g.jpeg(95).unwrap();
        let tiff = [b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".as_slice()].concat();
        let mut b = j[..2].to_vec();
        b.extend([0xff, 0xe1]);
        b.extend(((tiff.len() + 8) as u16).to_be_bytes());
        b.extend(b"Exif\0\0");
        b.extend(&tiff);
        b.extend(&j[2..]);
        std::fs::write(&p, b).unwrap();
        let t = foto(&p, Batas { pendek: 100, panjang: 1000 }).unwrap();
        assert_eq!(t.asli, (400, 800));
        let k = t.gambar;
        assert_eq!((k.lebar, k.tinggi), (100, 200));
        let atas = &k.rgb[(20 * 100 + 50) * 3..][..3];
        let bawah = &k.rgb[(180 * 100 + 50) * 3..][..3];
        assert!(atas[0] > 180 && atas[2] < 80, "atas {atas:?}");
        assert!(bawah[2] > 180 && bawah[0] < 80, "bawah {bawah:?}");
        assert_eq!(ukuran(&p), Some((800, 400)));
        assert!(foto(&d.join("tidak-ada.jpg"), Batas { pendek: 9, panjang: 9 }).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sidik_mirip_dan_beda() {
        let buat = |f: &dyn Fn(u32, u32) -> u8| {
            let rgb = (0..90 * 80).flat_map(|i| [f(i % 90, i / 90); 3]).collect();
            Gambar { lebar: 90, tinggi: 80, rgb }.sidik().unwrap()
        };
        let a = buat(&|x, y| (x * 2 + y) as u8);
        let b = buat(&|x, y| (x * 2 + y + 6) as u8);
        let c = buat(&|x, y| 255 - (x * 2 + y / 2) as u8);
        assert!((a ^ b).count_ones() < 6);
        assert!((a ^ c).count_ones() > 30);
    }
}
