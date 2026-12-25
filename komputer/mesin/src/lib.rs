//! Isi aplikasi komputer Potretku, tanpa jendelanya.
//!
//! Layarnya halaman web yang bicara dengan [`layanan`] di komputer yang sama. Jendela, dialog, dan
//! pembaruan dititipkan lewat [`Luar`], jadi semua yang di sini bisa diuji tanpa layar.

pub mod layanan;
mod nas;
mod orang;
mod perintah;
mod pindai;
mod salinan;
mod simpanan;
#[cfg(test)]
mod uji;
#[cfg(all(test, target_os = "linux"))]
mod uji_nas;
mod video;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use potretku_core::{Located, PhotoIndex};
use potretku_gambar::{Batas, Terbuka};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use pindai::di_jaringan;
pub use simpanan::{LEMBAR, PETAK};

/// Kalimat yang boleh dibaca pengguna.
#[derive(Debug, Clone, PartialEq)]
pub struct Galat(pub String);
pub type Hasil<T> = Result<T, Galat>;

impl std::fmt::Display for Galat {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
macro_rules! dari {
    ($($t:ty),*) => {$(impl From<$t> for Galat { fn from(e: $t) -> Self { Galat(e.to_string()) } })*};
}
dari!(String, &str, std::io::Error, rusqlite::Error, serde_json::Error, potretku_core::CoreError);

pub(crate) fn kunci<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Hal yang hanya bisa dilakukan jendelanya: dialog, seret keluar, dan pembaruan.
pub trait Luar: Send + Sync {
    /// `None` kalau perintahnya tidak dikenal.
    fn panggil(&self, nama: &str, isi: &Value) -> Option<Hasil<Value>>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sumber {
    pub alamat: String,
}

/// Dibaca layar beberapa kali per detik, jadi hanya angka.
#[derive(Default)]
struct Keadaan {
    memindai: AtomicBool,
    ditemukan: AtomicUsize,
    dibaca: AtomicUsize,
    perlu_dibaca: AtomicUsize,
    gambar_selesai: AtomicUsize,
    gambar_semua: AtomicUsize,
    terakhir: AtomicI64,
    /// Naik setiap kali daftar foto berubah.
    versi: AtomicUsize,
}

type Terakhir = VecDeque<(i64, i64, Arc<Vec<u8>>)>;

/// Lembar mana yang isinya berubah, dan kapan.
#[derive(Default)]
struct Lembaran {
    ke: usize,
    berubah: HashMap<i64, usize>,
    siap: VecDeque<(i64, usize, Arc<Vec<u8>>)>,
}

pub struct Mesin {
    indeks: Arc<PhotoIndex>,
    simpanan: simpanan::Simpanan,
    pengaturan: PathBuf,
    sumber: Mutex<Vec<Sumber>>,
    keadaan: Keadaan,
    sedang_pindai: Mutex<()>,
    pindai_lagi: AtomicBool,
    berhenti: AtomicBool,
    pekerja: rayon::ThreadPool,
    /// Media yang gambar kecilnya sedang dibuat.
    dibuat: (Mutex<HashSet<i64>>, Condvar),
    bangun: (Mutex<bool>, Condvar),
    lembaran: Mutex<Lembaran>,
    /// Nomor foto, versi filenya, dan hasil ubahannya.
    besar: Mutex<Terakhir>,
    luar: Box<dyn Luar>,
    nas: nas::SisiNas,
    orang: orang::SisiOrang,
}

const KECIL: Batas = Batas { pendek: 400, panjang: 1280 };
const BESAR: Batas = Batas { pendek: 4096, panjang: 4096 };

pub(crate) fn alamat(l: &Located) -> PathBuf {
    PathBuf::from(format!("{}{}", l.path, l.name))
}

fn versi_file(l: &Located) -> i64 {
    l.modified.wrapping_mul(1_000_003) ^ l.size
}

impl Mesin {
    /// `folder` menyimpan indeks, gambar kecil, dan pengaturan aplikasi ini.
    pub fn buka(folder: &Path, luar: Box<dyn Luar>) -> Hasil<Arc<Self>> {
        std::fs::create_dir_all(folder)?;
        let pengaturan = folder.join("sumber.json");
        let sumber = match std::fs::read(&pengaturan) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(_) => vec![],
        };
        let inti = std::thread::available_parallelism().map_or(4, |n| n.get());
        let pekerja = rayon::ThreadPoolBuilder::new()
            .num_threads(inti.saturating_sub(1).clamp(2, 8))
            .thread_name(|i| format!("gambar-{i}"))
            .build()
            .map_err(|e| Galat(e.to_string()))?;
        let indeks = PhotoIndex::open(folder.join("indeks.db").to_string_lossy().into_owned())?;
        let dikenal = indeks.located_under(nas::AWALAN)?.into_iter().map(|l| l.media_id).collect();
        let m = Arc::new(Self {
            nas: nas::SisiNas::buka(folder, dikenal)?,
            orang: orang::SisiOrang::buka(folder)?,
            indeks,
            simpanan: simpanan::Simpanan::buka(&folder.join("gambar.db"))?,
            pengaturan,
            sumber: Mutex::new(sumber),
            keadaan: Keadaan::default(),
            sedang_pindai: Mutex::new(()),
            pindai_lagi: AtomicBool::new(false),
            berhenti: AtomicBool::new(false),
            pekerja,
            dibuat: Default::default(),
            bangun: Default::default(),
            lembaran: Default::default(),
            besar: Default::default(),
            luar,
        });
        m.keadaan.versi.store(1, Relaxed);
        Ok(m)
    }

    /// Menyalakan pemindai dan pembuat gambar kecil di latar belakang.
    pub fn jalankan(self: &Arc<Self>) {
        let m = Arc::downgrade(self);
        std::thread::spawn(move || {
            loop {
                let Some(m) = m.upgrade() else { return };
                {
                    let g = kunci(&m.bangun.0);
                    let (mut g, _) = m.bangun.1.wait_timeout_while(g, std::time::Duration::from_secs(5), |b| !*b).unwrap_or_else(|e| e.into_inner());
                    if m.berhenti.load(Relaxed) {
                        return;
                    }
                    if !std::mem::take(&mut *g) {
                        continue;
                    }
                }
                if let Err(e) = m.lengkapi_gambar() {
                    eprintln!("gambar kecil: {e}");
                }
            }
        });
        self.pindai_nanti();
        self.jaga_nas();
        self.jaga_orang();
    }

    pub fn pindai_nanti(self: &Arc<Self>) {
        let m = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = m.pindai() {
                eprintln!("memindai: {e}");
            }
        });
    }

    pub fn matikan(&self) {
        self.berhenti.store(true, Relaxed);
        self.bangunkan();
    }

    fn bangunkan(&self) {
        *kunci(&self.bangun.0) = true;
        self.bangun.1.notify_all();
        self.orang.bangunkan();
    }

    fn berubah(&self) {
        self.keadaan.versi.fetch_add(1, Relaxed);
    }

    /// File asli foto-foto ini, untuk diseret, disalin, atau dibuka aplikasi lain.
    pub fn berkas(self: &Arc<Self>, ids: &[i64]) -> Hasil<Vec<PathBuf>> {
        let l = self.indeks.located(ids)?.iter().map(|l| self.asal(l)).collect::<Hasil<Vec<_>>>()?;
        if l.is_empty() || l.iter().any(|a| !a.exists()) {
            return Err("File aslinya sedang tidak terjangkau.".into());
        }
        Ok(l)
    }

    /// Berapa dari foto ini yang isinya masih harus diambil dari NAS.
    pub fn perlu_diambil(&self, ids: &[i64]) -> Hasil<usize> {
        Ok(self.indeks.located(ids)?.iter().filter(|l| nas::dari_nas(l) && self.nas.tersimpan(l).is_none()).count())
    }

    /// Gambar yang menempel di penunjuk selama foto diseret keluar.
    pub fn gambar_seret(self: &Arc<Self>, id: i64) -> Hasil<Vec<u8>> {
        let g = potretku_gambar::Gambar::dari_jpeg(&self.kecil(&self.satu(id)?)?)?;
        let s = 120.0 / g.lebar.max(g.tinggi) as f64;
        g.ubah_ukuran((g.lebar as f64 * s) as u32, (g.tinggi as f64 * s) as u32)?.jpeg(85).map_err(Into::into)
    }

    pub fn sumber(&self) -> Vec<Sumber> {
        kunci(&self.sumber).clone()
    }

    fn simpan_sumber(&self, s: Vec<Sumber>) -> Hasil<()> {
        let sementara = self.pengaturan.with_extension("baru");
        std::fs::write(&sementara, serde_json::to_vec_pretty(&s)?)?;
        std::fs::rename(sementara, &self.pengaturan)?;
        *kunci(&self.sumber) = s;
        Ok(())
    }

    fn satu(&self, id: i64) -> Hasil<Located> {
        self.indeks.located(&[id])?.pop().ok_or_else(|| Galat("Foto ini sudah tidak tercatat.".into()))
    }

    // --- Gambar kecil ---

    fn lengkapi_gambar(&self) -> Hasil<()> {
        let versi = self.simpanan.versi_semua()?;
        let mut kurang: Vec<Located> = self.indeks.located_under("")?.into_iter().filter(|l| versi.get(&l.media_id) != Some(&versi_file(l))).collect();
        // Foto baru lebih mungkin dilihat dulu.
        kurang.sort_by_key(|l| std::cmp::Reverse(l.modified));
        let (jauh, kurang): (Vec<_>, Vec<_>) = kurang.into_iter().partition(nas::dari_nas);
        self.keadaan.gambar_selesai.store(0, Relaxed);
        self.keadaan.gambar_semua.store(kurang.len(), Relaxed);
        for k in kurang.chunks(64) {
            if self.berhenti.load(Relaxed) {
                break;
            }
            self.pekerja.install(|| k.par_iter().for_each(|l| _ = self.kecil(l)));
            self.keadaan.gambar_selesai.fetch_add(k.len(), Relaxed);
        }
        self.keadaan.gambar_selesai.store(0, Relaxed);
        let h = self.lengkapi_gambar_nas(jauh);
        self.keadaan.gambar_semua.store(0, Relaxed);
        self.keadaan.gambar_selesai.store(0, Relaxed);
        h
    }

    /// JPEG kecil milik satu foto. Dibuat dulu kalau belum ada.
    pub(crate) fn kecil(&self, l: &Located) -> Hasil<Vec<u8>> {
        use simpanan::Isi::*;
        const TIDAK_BISA: &str = "Jenis file ini belum bisa dibuka di komputer ini.";
        let v = versi_file(l);
        {
            // Dua permintaan untuk foto yang sama cukup dikerjakan sekali.
            let mut d = kunci(&self.dibuat.0);
            loop {
                match self.simpanan.kecil(l.media_id, v)? {
                    Ada(b) => return Ok(b),
                    Gagal => return Err(TIDAK_BISA.into()),
                    Belum => {}
                }
                if d.insert(l.media_id) {
                    break;
                }
                d = self.dibuat.1.wait(d).unwrap_or_else(|e| e.into_inner());
            }
        }
        let hasil = self.buat_kecil(l, v);
        kunci(&self.dibuat.0).remove(&l.media_id);
        self.dibuat.1.notify_all();
        hasil?.ok_or_else(|| TIDAK_BISA.into())
    }

    fn buat_kecil(&self, l: &Located, v: i64) -> Hasil<Option<Vec<u8>>> {
        if nas::dari_nas(l) {
            return match self.nas.kecil(l)? {
                Some((g, asli, sedang)) => {
                    let b = self.simpan_kecil(l, v, &g, asli)?;
                    if let Some(g) = sedang {
                        self.titip_wajah(l.id, g);
                    }
                    Ok(Some(b))
                }
                None => {
                    self.simpanan.simpan(l.media_id, v, None)?;
                    Ok(None)
                }
            };
        }
        let p = alamat(l);
        // Pembaca gambar bisa panik karena file rusak, dan satu file tidak boleh menghentikan semuanya.
        let buka = std::panic::catch_unwind(|| if l.mime.starts_with("video/") { potretku_gambar::video(&p, KECIL) } else { potretku_gambar::foto(&p, KECIL) });
        let Ok(Ok(Terbuka { gambar, asli })) = buka else {
            // Disk yang baru saja dicabut bukan berarti fotonya rusak.
            if p.exists() {
                self.simpanan.simpan(l.media_id, v, None)?;
            }
            return Ok(None);
        };
        self.simpan_kecil(l, v, &gambar, asli).map(Some)
    }

    fn simpan_kecil(&self, l: &Located, v: i64, gambar: &potretku_gambar::Gambar, asli: (u32, u32)) -> Hasil<Vec<u8>> {
        let j = gambar.jpeg(82)?;
        self.simpanan.simpan(l.media_id, v, Some((&j, gambar)))?;
        self.indeks.store_colors(vec![l.id], vec![gambar.warna() as i32])?;
        if !l.mime.starts_with("video/") {
            self.indeks.store_hashes(vec![l.id], vec![gambar.sidik()?])?;
        }
        if let Some(p) = self.indeks.photo(l.id)? {
            let (w, h) = (asli.0 as i32, asli.1 as i32);
            if p.width <= 0 || p.height <= 0 || ((p.width > p.height) != (w > h) && w != h) {
                self.indeks.set_dimensions(l.media_id, w, h)?;
                self.berubah();
            }
        }
        let mut s = kunci(&self.lembaran);
        s.ke += 1;
        let ke = s.ke;
        s.berubah.insert(l.id / i64::from(LEMBAR * LEMBAR), ke);
        Ok(j)
    }

    /// Satu lembar berisi 256 gambar mungil, dipakai grid sebelum gambar kecilnya datang.
    pub(crate) fn lembar(&self, n: i64) -> Hasil<Arc<Vec<u8>>> {
        let ke = {
            let mut s = kunci(&self.lembaran);
            let ke = s.berubah.get(&n).copied().unwrap_or(0);
            if let Some(i) = s.siap.iter().position(|(m, k, _)| (*m, *k) == (n, ke)) {
                let x = s.siap.remove(i).unwrap();
                s.siap.push_back(x.clone());
                return Ok(x.2);
            }
            ke
        };
        let isi = i64::from(LEMBAR * LEMBAR);
        let id: Vec<i64> = (n * isi..(n + 1) * isi).collect();
        let mut media = vec![None; id.len()];
        for l in self.indeks.located(&id)? {
            media[(l.id - n * isi) as usize] = Some(l.media_id);
        }
        let b = Arc::new(self.simpanan.lembar(&media)?);
        let mut s = kunci(&self.lembaran);
        s.siap.retain(|x| x.0 != n);
        s.siap.push_back((n, ke, b.clone()));
        while s.siap.len() > 96 {
            s.siap.pop_front();
        }
        Ok(b)
    }

    /// Versi yang bisa dibuka halaman web, untuk HEIC, RAW, dan sejenisnya.
    pub(crate) fn besar(&self, l: &Located) -> Hasil<Arc<Vec<u8>>> {
        let v = versi_file(l);
        if let Some(x) = kunci(&self.besar).iter().find(|x| (x.0, x.1) == (l.id, v)) {
            return Ok(x.2.clone());
        }
        let b = Arc::new(potretku_gambar::foto(&self.asal(l)?, BESAR)?.gambar.jpeg(90)?);
        let mut s = kunci(&self.besar);
        s.push_back((l.id, v, b.clone()));
        while s.len() > 8 {
            s.pop_front();
        }
        Ok(b)
    }
}
