//! Foto di NAS, lewat layanan Potretku yang aturannya ada di `docs/aturan-nas.md`.
//!
//! Foto NAS tercatat di indeks yang sama dengan foto di komputer, dengan folder yang diawali `nas:/`. Isinya baru
//! diambil saat dibutuhkan. Foto yang juga ada di komputer ini tidak ditampilkan dua kali.
//! Satu-satunya perintah yang menyingkirkan foto di NAS adalah `buang`, dan itu pun hanya memindahkannya ke tempat
//! sampah Potretku di sana, yang isinya masih bisa dikembalikan selama 30 hari.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use potretku_core::{KnownFile, Located, MediaItem, Meta, MetaRow, nas_folder};
use potretku_gambar::{Batas, Gambar};
use potretku_sync::client::{self, Fault, Nas};
use potretku_sync::wire::{DeviceKind, NasPhoto, Status, code};
use rayon::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::pindai::nomor;
use crate::{Galat, Hasil, KECIL, Mesin, alamat, di_jaringan, kunci};

pub(crate) const AWALAN: &str = potretku_core::ON_NAS;
/// Isi asli yang disimpan sementara di komputer ini, supaya foto yang baru dilihat tidak diambil lagi.
const SIMPAN_PALING: u64 = 4 << 30;
/// Video yang lebih besar dari ini tidak diunduh utuh hanya untuk gambar kecilnya.
const VIDEO_PALING: u64 = 300 << 20;
const SEDANG: Batas = Batas { pendek: 2048, panjang: 2048 };
const JEDA: Duration = Duration::from_secs(60);

#[derive(Clone, Serialize, Deserialize)]
struct Akun {
    alamat: String,
    kunci: String,
    nama: String,
    /// Mengunduh foto yang belum punya gambar kecil di latar belakang.
    #[serde(default = "ya")]
    siapkan: bool,
}

fn ya() -> bool {
    true
}

#[derive(Default)]
struct Kabar {
    status: Option<Status>,
    galat: Option<String>,
    /// Kunci perangkat ini sudah dicabut di NAS.
    dicabut: bool,
    /// Daftar fotonya sedang disusun: yang sudah diterima.
    menyusun: Option<u64>,
}

pub(crate) struct SisiNas {
    folder: PathBuf,
    akun: Mutex<Option<(Akun, Arc<Nas>)>>,
    db: Mutex<Connection>,
    kabar: Mutex<Kabar>,
    /// Nomor media foto NAS yang sedang ditampilkan.
    media: Mutex<HashSet<i64>>,
    bangun: (Mutex<Option<Instant>>, Condvar),
    /// Versi daftar foto yang sudah disamakan dengan NAS.
    beres: AtomicUsize,
    /// SHA-256 yang isinya sedang diunduh.
    diunduh: (Mutex<HashSet<String>>, Condvar),
    /// Dipegang sebentar oleh yang mengubah daftar foto di indeks.
    pub(crate) susun: Mutex<()>,
}

pub(crate) fn dari_nas(l: &Located) -> bool {
    l.path.starts_with(AWALAN)
}

fn terjemah(f: Fault) -> Galat {
    Galat(match f {
        Fault::Offline(_) => "NAS tidak terjangkau. Pastikan Tailscale menyala di komputer ini.".into(),
        Fault::Unpaired => "Komputer ini sudah tidak terpasang ke NAS. Sambungkan lagi di Pengaturan.".into(),
        Fault::Refused { message, .. } => message,
        f => format!("{f}."),
    })
}

fn nama_komputer() -> String {
    let n = if cfg!(target_os = "macos") {
        std::process::Command::new("scutil").args(["--get", "ComputerName"]).output().ok().and_then(|o| String::from_utf8(o.stdout).ok())
    } else {
        std::env::var(if cfg!(windows) { "COMPUTERNAME" } else { "HOSTNAME" }).ok()
    };
    n.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or("Komputer".into())
}

fn sidik_file(p: &Path) -> Option<String> {
    client::hash(&mut File::open(p).ok()?, |_| true).ok().map(|h| h.0)
}

fn jadi_item(p: &NasPhoto, nama_nas: &str) -> Option<(MediaItem, Meta)> {
    let f = p.files.first()?;
    let nama = f.path.rsplit('/').next()?.to_string();
    let (kunci, bucket) = nas_folder(&f.root, &f.path, nama_nas);
    let letak = format!("{}/{}", f.root, f.path);
    let angka = |v: Option<u32>| v.unwrap_or(0).min(1 << 20) as i32;
    let item = MediaItem {
        media_id: nomor(&format!("nas:{}", p.sha256)),
        bucket_id: nomor(&kunci),
        bucket,
        path: format!("{AWALAN}{}", &letak[..letak.len() - nama.len()]),
        name: nama,
        mime: p.mime.clone(),
        size: p.size as i64,
        width: angka(p.width),
        height: angka(p.height),
        duration_ms: p.duration_ms.unwrap_or(0) as i64,
        taken_local: Some(p.taken).filter(|t| *t > 0),
        modified_local: p.modified,
        trashed: false,
        expires: 0,
    };
    let meta = Meta {
        lat: p.lat,
        lon: p.lon,
        taken_local: None,
        camera: p.camera.clone(),
        lens: p.lens.clone(),
        iso: p.iso,
        f_number: p.f_number,
        exposure: p.exposure.clone(),
        focal_mm: p.focal_mm,
        motion: p.motion,
    };
    Some((item, meta))
}

struct Baris {
    sha: String,
    media: i64,
    ukuran: i64,
    letak: String,
    /// Belum disusun ke indeks sejak terakhir diterima.
    baru: bool,
}

impl SisiNas {
    /// `media` adalah foto NAS yang sudah tercatat di indeks sejak terakhir dibuka.
    pub fn buka(folder: &Path, media: HashSet<i64>) -> Hasil<Self> {
        let db = Connection::open(folder.join("nas.db"))?;
        db.busy_timeout(Duration::from_secs(10))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS foto(sha TEXT PRIMARY KEY, media INTEGER NOT NULL UNIQUE, ukuran INTEGER NOT NULL, letak TEXT NOT NULL, isi TEXT NOT NULL,
               baru INTEGER NOT NULL DEFAULT 1) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS sidik(media INTEGER PRIMARY KEY, ukuran INTEGER NOT NULL, diubah INTEGER NOT NULL, sha TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS setelan(kunci TEXT PRIMARY KEY, nilai TEXT NOT NULL) WITHOUT ROWID;",
        )?;
        let akun = fs::read(folder.join("nas.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Akun>(&b).ok())
            .and_then(|a| Some((a.clone(), Arc::new(Nas::new(&a.alamat, Some(&a.kunci)).ok()?))));
        Ok(Self {
            folder: folder.to_path_buf(),
            akun: Mutex::new(akun),
            db: Mutex::new(db),
            kabar: Default::default(),
            media: Mutex::new(media),
            bangun: Default::default(),
            beres: Default::default(),
            diunduh: Default::default(),
            susun: Default::default(),
        })
    }

    fn akun(&self) -> Option<(Akun, Arc<Nas>)> {
        kunci(&self.akun).clone()
    }

    fn nas(&self) -> Hasil<Arc<Nas>> {
        self.akun().map(|a| a.1).ok_or_else(|| Galat("NAS belum disambungkan.".into()))
    }

    /// Selama NAS diketahui tidak terjangkau, permintaan langsung ditolak. Tanpa ini, setiap petak menunggu
    /// belasan detik dan ikut menahan foto yang ada di komputer ini.
    fn siap(&self) -> Hasil<Arc<Nas>> {
        let nas = self.nas()?;
        if kunci(&self.kabar).galat.is_some() {
            self.bangunkan(Duration::from_secs(5));
            return Err(terjemah(Fault::Offline(String::new())));
        }
        Ok(nas)
    }

    /// Menerjemahkan galat, dan mengingatnya kalau NAS-nya memang tidak terjangkau.
    fn putus(&self, f: Fault) -> Galat {
        if matches!(f, Fault::Offline(_) | Fault::Unpaired) {
            self.catat_kabar(Err(&f));
        }
        terjemah(f)
    }

    fn simpan_akun(&self, a: &Akun) -> Hasil<()> {
        let p = self.folder.join("nas.json");
        let b = p.with_extension("baru");
        let mut o = fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&b)?;
        f.write_all(&serde_json::to_vec(a)?)?;
        f.sync_all()?;
        fs::rename(b, p)?;
        Ok(())
    }

    /// Nomor media yang tidak boleh dianggap hilang oleh pemindaian folder.
    pub fn media(&self) -> HashSet<i64> {
        kunci(&self.media).clone()
    }

    /// Menyambung ke NAS lagi setelah `jeda`, misalnya karena ada album yang berubah.
    pub fn bangunkan(&self, jeda: Duration) {
        let mut g = kunci(&self.bangun.0);
        let pada = Instant::now() + jeda;
        if g.is_none_or(|l| l > pada) {
            *g = Some(pada);
            self.bangun.1.notify_all();
        }
    }

    fn setelan(&self, k: &str) -> Hasil<Option<String>> {
        Ok(kunci(&self.db).query_row("SELECT nilai FROM setelan WHERE kunci = ?", [k], |r| r.get(0)).optional()?)
    }

    fn atur(&self, k: &str, v: &str) -> Hasil<()> {
        kunci(&self.db).execute("INSERT OR REPLACE INTO setelan VALUES(?,?)", [k, v])?;
        Ok(())
    }

    fn foto(&self, media: i64) -> Hasil<NasPhoto> {
        let s: Option<String> = kunci(&self.db).prepare_cached("SELECT isi FROM foto WHERE media = ?")?.query_row([media], |r| r.get(0)).optional()?;
        Ok(serde_json::from_str(&s.ok_or("Foto ini sudah tidak ada di NAS.")?)?)
    }

    fn baris(&self) -> Hasil<Vec<Baris>> {
        let c = kunci(&self.db);
        let mut s = c.prepare_cached("SELECT sha, media, ukuran, letak, baru FROM foto")?;
        Ok(s.query_map([], |r| Ok(Baris { sha: r.get(0)?, media: r.get(1)?, ukuran: r.get(2)?, letak: r.get(3)?, baru: r.get(4)? }))?.collect::<rusqlite::Result<_>>()?)
    }

    fn catat_kabar(&self, r: Result<Status, &Fault>) {
        let mut k = kunci(&self.kabar);
        match r {
            Ok(s) => *k = Kabar { status: Some(s), menyusun: k.menyusun, ..Default::default() },
            Err(f) => {
                k.dicabut = matches!(f, Fault::Unpaired);
                k.galat = Some(match f {
                    Fault::Offline(_) => "Tidak terjangkau".into(),
                    Fault::Unpaired => "Akses komputer ini sudah dicabut".into(),
                    f => f.to_string(),
                });
            }
        }
    }

    /// Menerima daftar foto yang berubah sejak terakhir. Mengembalikan benar kalau ada yang baru.
    fn terima(&self, nas: &Nas, library: &str) -> Hasil<bool> {
        if self.setelan("pustaka")?.as_deref() != Some(library) {
            // NAS lain atau datanya dibuat ulang, jadi nomor urut yang lama tidak berlaku.
            kunci(&self.db).execute_batch("DELETE FROM foto; DELETE FROM setelan WHERE kunci = 'sampai';")?;
            self.atur("pustaka", library)?;
        }
        let mut sampai: i64 = self.setelan("sampai")?.and_then(|s| s.parse().ok()).unwrap_or(0);
        let (mut ada, mut jumlah) = (false, 0);
        loop {
            let h = nas.photos(sampai).map_err(terjemah)?;
            jumlah += h.photos.len() as u64;
            ada |= !h.photos.is_empty();
            {
                let mut c = kunci(&self.db);
                let tx = c.transaction()?;
                for p in &h.photos {
                    match p.files.first().filter(|_| !p.gone) {
                        Some(f) => {
                            let m = nomor(&format!("nas:{}", p.sha256));
                            tx.prepare_cached("INSERT OR REPLACE INTO foto(sha, media, ukuran, letak, isi) VALUES(?,?,?,?,?)")?
                                .execute(params![p.sha256, m, p.size as i64, f.path, serde_json::to_string(p)?])?
                        }
                        None => tx.prepare_cached("DELETE FROM foto WHERE sha = ?")?.execute([&p.sha256])?,
                    };
                }
                tx.execute("INSERT OR REPLACE INTO setelan VALUES('sampai',?)", [h.next.to_string()])?;
                tx.commit()?;
            }
            let habis = !h.more || h.next <= sampai;
            sampai = h.next;
            if habis {
                break;
            }
            kunci(&self.kabar).menyusun = Some(jumlah);
        }
        kunci(&self.kabar).menyusun = None;
        Ok(ada)
    }

    // --- Tempat sampah di NAS ---

    /// Memindahkan foto ke tempat sampah NAS. Mengembalikan yang berhasil, dan alasan untuk yang tidak.
    pub fn buang(&self, l: &[Located]) -> Hasil<(HashSet<i64>, Vec<String>)> {
        let mut sha = HashMap::new();
        for l in l {
            sha.insert(self.foto(l.media_id)?.sha256, l.media_id);
        }
        let r = self.siap()?.trash(&sha.keys().cloned().collect::<Vec<_>>()).map_err(|f| self.putus(f))?;
        let hilang: HashSet<i64> = r.done.iter().filter_map(|s| sha.get(s).copied()).collect();
        let mut c = kunci(&self.db);
        let tx = c.transaction()?;
        for m in &hilang {
            tx.execute("DELETE FROM foto WHERE media = ?", [m])?;
        }
        tx.commit()?;
        kunci(&self.media).retain(|m| !hilang.contains(m));
        Ok((hilang, r.kept.into_iter().map(|k| k.why).collect()))
    }

    fn sampah(&self) -> Hasil<Value> {
        let t = self.siap()?.trashed().map_err(|f| self.putus(f))?;
        let isi: Vec<Value> = t.photos.into_iter().map(|t| json!({"sha": t.photo.sha256, "nama": t.photo.name, "besar": t.photo.size, "dibuang": t.at, "sampai": t.until})).collect();
        Ok(json!({"hari": t.days, "isi": isi}))
    }

    fn pulihkan(&self, sha: &[String]) -> Hasil<Value> {
        let r = self.siap()?.restore(sha).map_err(|f| self.putus(f))?;
        self.bangunkan(Duration::ZERO);
        Ok(json!({"pulih": r.done.len(), "tetap": r.kept.into_iter().map(|k| k.why).collect::<Vec<_>>()}))
    }

    // --- Isi file ---

    fn letak_simpanan(&self, p: &NasPhoto, nama: &str) -> PathBuf {
        self.folder.join("nas-berkas").join(&p.sha256).join(nama)
    }

    /// File aslinya kalau sudah pernah diambil.
    pub fn tersimpan(&self, l: &Located) -> Option<PathBuf> {
        let p = self.letak_simpanan(&self.foto(l.media_id).ok()?, &l.name);
        (p.metadata().ok()?.len() == l.size as u64).then_some(p)
    }

    /// Mengambil isi aslinya ke komputer ini, sekali saja walau diminta bersamaan.
    pub fn ambil(&self, l: &Located) -> Hasil<PathBuf> {
        let f = self.foto(l.media_id)?;
        let tuju = self.letak_simpanan(&f, &l.name);
        {
            let mut d = kunci(&self.diunduh.0);
            loop {
                if tuju.metadata().is_ok_and(|m| m.len() == f.size) {
                    // Waktu ubah dipakai untuk mengetahui mana yang sudah lama tidak dibuka.
                    _ = File::options().append(true).open(&tuju).and_then(|f| f.set_modified(std::time::SystemTime::now()));
                    return Ok(tuju);
                }
                if d.insert(f.sha256.clone()) {
                    break;
                }
                d = self.diunduh.1.wait(d).unwrap_or_else(|e| e.into_inner());
            }
        }
        let h = self.unduh(&f, &tuju);
        kunci(&self.diunduh.0).remove(&f.sha256);
        self.diunduh.1.notify_all();
        h?;
        self.rapikan_simpanan(&tuju);
        Ok(tuju)
    }

    fn unduh(&self, f: &NasPhoto, tuju: &Path) -> Hasil<()> {
        let nas = self.siap()?;
        fs::create_dir_all(tuju.parent().unwrap())?;
        let sementara = tuju.with_file_name(".unduhan");
        let hasil = (|| {
            let mut isi = nas.open_file(&f.sha256, 0).map_err(|f| self.putus(f))?;
            let mut o = File::create(&sementara)?;
            let mut h = Penghitung::default();
            let mut b = vec![0; 256 << 10];
            loop {
                let n = isi.read(&mut b).map_err(|_| Galat("Sambungan ke NAS terputus. Coba lagi.".into()))?;
                if n == 0 {
                    break;
                }
                h.tambah(&b[..n]);
                o.write_all(&b[..n])?;
            }
            if h.selesai() != f.sha256 {
                return Err("Isi yang diterima dari NAS tidak utuh. Coba lagi.".into());
            }
            fs::rename(&sementara, tuju)?;
            Ok(())
        })();
        if hasil.is_err() {
            _ = fs::remove_file(&sementara);
        }
        hasil
    }

    /// Hanya menyentuh salinan sementara di folder aplikasi ini.
    fn rapikan_simpanan(&self, baru: &Path) {
        let mut l: Vec<_> = fs::read_dir(self.folder.join("nas-berkas"))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
            .filter_map(|e| e.metadata().ok().map(|m| (m.modified().ok(), m.len(), e.path())))
            .collect();
        let mut n: u64 = l.iter().map(|x| x.1).sum();
        l.sort();
        for (_, besar, p) in l {
            if n <= SIMPAN_PALING {
                break;
            }
            if p != baru && fs::remove_file(&p).is_ok() {
                _ = fs::remove_dir(p.parent().unwrap());
                n -= besar;
            }
        }
    }

    /// Isi file mulai dari `awal`, langsung dari NAS tanpa disimpan.
    pub fn alirkan(&self, l: &Located, awal: u64) -> Hasil<impl Read + Send + use<>> {
        let f = self.foto(l.media_id)?;
        self.siap()?.open_file(&f.sha256, awal).map_err(|f| self.putus(f))
    }

    /// Ukuran sedang, untuk dicari wajahnya. `None` kalau belum ada yang membuatnya.
    pub fn sedang(&self, l: &Located) -> Hasil<Option<Gambar>> {
        if let Some(p) = self.tersimpan(l)
            && let Ok(Ok(t)) = std::panic::catch_unwind(|| potretku_gambar::foto(&p, SEDANG))
        {
            return Ok(Some(t.gambar));
        }
        let f = self.foto(l.media_id)?;
        if !f.thumbs.iter().any(|t| t == "medium") {
            return Ok(None);
        }
        Ok(self.siap()?.thumb(&f.sha256, "medium").map_err(|f| self.putus(f))?.and_then(|b| Gambar::dari_isi(&b).ok()))
    }

    /// `None` kalau filenya memang tidak bisa dibuka.
    pub fn kecil(&self, l: &Located) -> Hasil<Option<Terbuka>> {
        let (f, nas) = (self.foto(l.media_id)?, self.siap()?);
        let asli = |g: &Gambar| f.width.zip(f.height).filter(|u| u.0 > 0 && u.1 > 0).unwrap_or((g.lebar, g.tinggi));
        for u in ["medium", "small"] {
            if f.thumbs.iter().any(|t| t == u)
                && let Some(b) = nas.thumb(&f.sha256, u).map_err(|f| self.putus(f))?
                && let Ok(g) = Gambar::dari_isi(&b)
            {
                let k = g.batasi(KECIL)?;
                let a = asli(&k);
                return Ok(Some((k, a, (u == "medium").then_some(g))));
            }
        }
        let video = l.mime.starts_with("video/");
        if video && f.size > VIDEO_PALING && self.tersimpan(l).is_none() {
            return Err("Video ini terlalu besar untuk disiapkan gambarnya.".into());
        }
        let p = self.ambil(l)?;
        let buka = std::panic::catch_unwind(|| if video { potretku_gambar::video(&p, SEDANG) } else { potretku_gambar::foto(&p, SEDANG) });
        let Ok(Ok(t)) = buka else { return Ok(None) };
        // Perangkat lain tidak perlu mengunduh file aslinya lagi. Gagal mengirim tidak menghalangi apa pun.
        let kirim = || -> Hasil<()> {
            nas.put_thumb(&f.sha256, "medium", &t.gambar.jpeg(82)?).map_err(|f| self.putus(f))?;
            nas.put_thumb(&f.sha256, "small", &t.gambar.batasi(Batas { pendek: 512, panjang: 512 })?.jpeg(80)?).map_err(terjemah)
        };
        _ = kirim();
        Ok(Some((t.gambar.batasi(KECIL)?, t.asli, Some(t.gambar))))
    }
}

/// Gambar kecil, ukuran aslinya, dan ukuran sedangnya kalau ikut terbaca.
type Terbuka = (Gambar, (u32, u32), Option<Gambar>);

#[derive(Default)]
struct Penghitung(sha2::Sha256);
impl Penghitung {
    fn tambah(&mut self, b: &[u8]) {
        sha2::Digest::update(&mut self.0, b);
    }
    fn selesai(self) -> String {
        sha2::Digest::finalize(self.0).iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl Mesin {
    /// File aslinya di komputer ini. Foto NAS diambil dulu.
    pub(crate) fn asal(&self, l: &Located) -> Hasil<PathBuf> {
        if dari_nas(l) { self.nas.ambil(l) } else { Ok(alamat(l)) }
    }

    pub(crate) fn jaga_nas(self: &Arc<Self>) {
        let m = Arc::downgrade(self);
        std::thread::spawn(move || {
            // Yang sudah dikenal dari kemarin langsung tampil, walau NAS-nya sedang mati.
            if let Some(m) = m.upgrade()
                && m.nas.akun().is_some()
                && let Err(e) = m.susun_nas()
            {
                eprintln!("nas: {e}");
            }
            loop {
                {
                    let Some(m) = m.upgrade() else { return };
                    if m.berhenti.load(Relaxed) {
                        return;
                    }
                    if m.nas.akun().is_some()
                        && let Err(e) = m.putaran_nas()
                    {
                        eprintln!("nas: {e}");
                    }
                }
                let mulai = Instant::now();
                // Selama terputus, dicoba lebih sering supaya cepat tersambung lagi.
                let jeda = m.upgrade().filter(|m| kunci(&m.nas.kabar).galat.is_some()).map_or(JEDA, |_| JEDA / 5);
                loop {
                    // Ditunggu sebentar-sebentar, supaya mesinnya bisa dilepas saat aplikasi ditutup.
                    let Some(m) = m.upgrade() else { return };
                    let g = kunci(&m.nas.bangun.0);
                    let batas = g.unwrap_or(mulai + jeda).min(mulai + jeda);
                    let sisa = batas.saturating_duration_since(Instant::now()).min(Duration::from_secs(2));
                    let (mut g, _) = m.nas.bangun.1.wait_timeout(g, sisa).unwrap_or_else(|e| e.into_inner());
                    if m.berhenti.load(Relaxed) {
                        return;
                    }
                    if g.unwrap_or(mulai + jeda).min(mulai + jeda) <= Instant::now() {
                        *g = None;
                        break;
                    }
                }
            }
        });
    }

    /// Menerima foto dan album yang berubah di NAS, lalu mengirim yang berubah di sini.
    pub(crate) fn putaran_nas(&self) -> Hasil<()> {
        let nas = self.nas.nas()?;
        let status = match nas.hello().and_then(|_| nas.status()) {
            Ok(s) => s,
            Err(f) => {
                self.nas.catat_kabar(Err(&f));
                return Ok(());
            }
        };
        let pustaka = status.library.clone();
        let pulih = kunci(&self.nas.kabar).galat.is_some();
        self.nas.catat_kabar(Ok(status));
        let versi = self.keadaan.versi.load(Relaxed);
        // Kebanyakan putaran tidak menemukan apa pun, jadi tidak perlu memeriksa semuanya lagi.
        let ada = self.nas.terima(&nas, &pustaka)? || self.nas.beres.load(Relaxed) != versi;
        if ada {
            self.susun_nas()?;
        }
        let bagi = self.indeks.share(&nas, ada);
        match &bagi {
            Ok(true) => {
                self.berubah();
                self.orang.berubah();
            }
            Ok(false) => {}
            Err(e) => eprintln!("nas: album: {e}"),
        }
        if ada || pulih {
            self.bangunkan();
        }
        if bagi.is_ok() && self.keadaan.versi.load(Relaxed) == versi {
            self.nas.beres.store(versi, Relaxed);
        }
        Ok(())
    }

    /// Menyamakan indeks dengan daftar foto NAS, tanpa foto yang juga ada di komputer ini.
    fn susun_nas(&self) -> Hasil<()> {
        let Some((akun, _)) = self.nas.akun() else { return Ok(()) };
        let semua = self.nas.baris()?;
        let lokal: Vec<Located> = self.indeks.located_under("")?.into_iter().filter(|l| !dari_nas(l)).collect();
        let sama = self.cocokkan(&semua, &lokal)?;
        let di_sini: HashSet<&str> = sama.values().map(|s| s.as_str()).collect();

        let _satu = kunci(&self.nas.susun);
        if self.nas.akun().is_none() {
            // Dilepas selagi menunggu.
            return Ok(());
        }
        let tercatat: HashMap<i64, Located> = self.indeks.located_under(AWALAN)?.into_iter().map(|l| (l.media_id, l)).collect();
        let tampil: Vec<&Baris> = semua.iter().filter(|b| !di_sini.contains(&*b.sha)).collect();
        let media: HashSet<i64> = tampil.iter().map(|b| b.media).collect();
        let mut ubah = tercatat.keys().any(|m| !media.contains(m));
        // Nama NAS dipakai sebagai nama folder.
        let ganti = self.nas.setelan("disusun")?.as_deref() != Some(&*akun.nama);
        let baru: Vec<&&Baris> = tampil.iter().filter(|b| ganti || b.baru || !tercatat.contains_key(&b.media)).collect();
        for k in baru.chunks(1000) {
            let mut item = vec![];
            let mut meta = vec![];
            for b in k {
                if let Some((mut i, m)) = jadi_item(&self.nas.foto(b.media)?, &akun.nama) {
                    // Tanda dibuang hanya dicatat di komputer ini.
                    i.trashed = tercatat.get(&i.media_id).is_some_and(|l| l.trashed);
                    item.push(i);
                    meta.push(m);
                }
            }
            let nomor: Vec<i64> = item.iter().map(|i| i.media_id).collect();
            ubah |= self.indeks.upsert(item)? > 0;
            let ids = self.indeks.ids_of(&nomor)?;
            self.indeks.store_meta(ids.into_iter().zip(meta).filter_map(|(id, meta)| Some(MetaRow { id: id?, meta, ok: true })).collect())?;
            kunci(&self.nas.media).extend(nomor);
            self.berubah();
        }
        *kunci(&self.nas.media) = media.clone();
        let mut ada: HashSet<i64> = self.indeks.located_under("")?.into_iter().filter(|l| !dari_nas(l)).map(|l| l.media_id).collect();
        ada.extend(&media);
        ubah |= self.indeks.retain(ada.into_iter().collect())? > 0;
        self.nas.atur("disusun", &akun.nama)?;
        kunci(&self.nas.db).execute("UPDATE foto SET baru = 0 WHERE baru = 1", [])?;

        // SHA-256 menghubungkan foto di sini dengan album dan favorit di perangkat lain.
        let letak: HashMap<&str, &str> = semua.iter().map(|b| (&*b.sha, &*b.letak)).collect();
        let kenal = self.indeks.known_files()?;
        let mut mau: Vec<(i64, &str)> = tampil.iter().map(|b| (b.media, &*b.sha)).collect();
        mau.extend(sama.iter().map(|(m, s)| (*m, &**s)));
        let ids = self.indeks.ids_of(&mau.iter().map(|m| m.0).collect::<Vec<_>>())?;
        let catat: Vec<KnownFile> = ids
            .into_iter()
            .zip(mau)
            .filter_map(|(id, (_, sha))| Some((id?, sha)))
            .filter(|(id, sha)| kenal.get(id).map(|s| &**s) != Some(sha))
            .map(|(photo_id, sha)| KnownFile { photo_id, sha256: sha.into(), path: letak.get(sha).map(|l| l.to_string()) })
            .collect();
        self.indeks.remember_files(&catat)?;
        if ubah {
            self.berubah();
            self.bangunkan();
        }
        Ok(())
    }

    /// Foto di komputer ini yang isinya sama dengan foto di NAS, menurut nomor medianya.
    fn cocokkan(&self, nas: &[Baris], lokal: &[Located]) -> Hasil<HashMap<i64, String>> {
        let mut ukuran: HashMap<i64, Vec<&Baris>> = HashMap::new();
        for b in nas {
            ukuran.entry(b.ukuran).or_default().push(b);
        }
        let dikenal: HashMap<i64, (i64, i64, String)> = {
            let c = kunci(&self.nas.db);
            let mut s = c.prepare_cached("SELECT media, ukuran, diubah, sha FROM sidik")?;
            s.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?.collect::<rusqlite::Result<_>>()?
        };
        let calon: Vec<(&Located, &Vec<&Baris>)> = lokal.iter().filter_map(|l| Some((l, ukuran.get(&l.size)?))).collect();
        let jaringan: HashMap<&str, bool> = calon.iter().map(|(l, _)| (&*l.path, ())).collect::<HashMap<_, _>>().into_keys().map(|p| (p, di_jaringan(Path::new(p)))).collect();
        let (mut hasil, mut baru) = (HashMap::new(), vec![]);
        for (l, b) in calon {
            if let Some(k) = dikenal.get(&l.media_id).filter(|k| (k.0, k.1) == (l.size, l.modified)) {
                hasil.insert(l.media_id, k.2.clone());
            } else if jaringan[&*l.path] {
                // Membaca ulang seluruh NAS lewat jaringan terlalu lama. Nama folder, nama file, dan ukurannya sudah cukup.
                let p = alamat(l).to_string_lossy().replace('\\', "/");
                if let Some(b) = b.iter().find(|b| p.ends_with(&format!("/{}", b.letak))) {
                    hasil.insert(l.media_id, b.sha.clone());
                }
            } else {
                baru.push(l);
            }
        }
        for k in baru.chunks(64) {
            if self.berhenti.load(Relaxed) {
                break;
            }
            let h: Vec<(&Located, String)> = self.pekerja.install(|| k.par_iter().filter_map(|l| Some((*l, sidik_file(&alamat(l))?))).collect());
            let mut c = kunci(&self.nas.db);
            let tx = c.transaction()?;
            for (l, sha) in h {
                tx.prepare_cached("INSERT OR REPLACE INTO sidik VALUES(?,?,?,?)")?.execute(params![l.media_id, l.size, l.modified, sha])?;
                hasil.insert(l.media_id, sha);
            }
            tx.commit()?;
        }
        let ada: HashSet<&str> = nas.iter().map(|b| &*b.sha).collect();
        hasil.retain(|_, s| ada.contains(&**s));
        Ok(hasil)
    }

    /// Gambar kecil untuk foto NAS, dari yang terbaru. Beberapa sekaligus saja, supaya jaringannya tidak penuh.
    pub(crate) fn lengkapi_gambar_nas(&self, mut kurang: Vec<Located>) -> Hasil<()> {
        let Some((akun, _)) = self.nas.akun() else { return Ok(()) };
        let siap: HashSet<i64> = if akun.siapkan {
            Default::default()
        } else {
            let c = kunci(&self.nas.db);
            let mut s = c.prepare("SELECT media FROM foto WHERE isi NOT LIKE '%\"thumbs\":[]%'")?;
            s.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        kurang.retain(|l| akun.siapkan && (l.size <= VIDEO_PALING as i64 || !l.mime.starts_with("video/")) || siap.contains(&l.media_id));
        self.keadaan.gambar_semua.store(kurang.len(), Relaxed);
        let antre = Mutex::new(kurang.into_iter());
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    loop {
                        let berubah = self.nas.akun().is_none_or(|a| a.0.siapkan != akun.siapkan);
                        if self.berhenti.load(Relaxed) || berubah {
                            return;
                        }
                        let Some(l) = kunci(&antre).next() else { return };
                        // Dilanjutkan sendiri setelah NAS-nya terjangkau lagi.
                        if self.kecil(&l).is_err() && self.nas.siap().is_err() {
                            return;
                        }
                        self.keadaan.gambar_selesai.fetch_add(1, Relaxed);
                    }
                });
            }
        });
        Ok(())
    }

    // --- Perintah dari layar ---

    pub(crate) fn nas_json(&self) -> Value {
        let Some((a, _)) = self.nas.akun() else { return Value::Null };
        let k = kunci(&self.nas.kabar);
        json!({
            "nama": a.nama, "alamat": a.alamat, "siapkan": a.siapkan, "ada": k.status.is_some() && k.galat.is_none(), "galat": k.galat, "dicabut": k.dicabut,
            "menyusun": k.menyusun,
            "status": k.status.as_ref().map(|s| json!({
                "foto": s.photos, "sisa": s.free, "semua": s.total, "versi": s.version, "tulis": s.writable, "dikenal": s.scan.hashed, "file": s.scan.files,
            })),
        })
    }

    pub(crate) fn perintah_nas(self: &Arc<Self>, nama: &str, v: &Value) -> Option<Hasil<Value>> {
        let teks = |k: &str| v[k].as_str().unwrap_or_default().trim().to_string();
        Some(match nama {
            "nas" => Ok(self.nas_json()),
            "nas_sambung" => self.sambungkan(&teks("alamat"), &teks("kode")),
            "nas_lepas" => self.lepaskan(),
            "nas_segarkan" => {
                self.nas.bangunkan(Duration::ZERO);
                Ok(Value::Null)
            }
            "nas_siapkan" => (|| {
                let mut g = kunci(&self.nas.akun);
                let a = g.as_mut().ok_or("NAS belum disambungkan.")?;
                a.0.siapkan = v["ya"] == true;
                self.nas.simpan_akun(&a.0)?;
                drop(g);
                self.bangunkan();
                Ok(Value::Null)
            })(),
            "nas_perangkat" => self.nas.nas().and_then(|n| {
                let d = n.devices().map_err(terjemah)?;
                Ok(d.into_iter().map(|d| json!({"id": d.id, "nama": d.name, "komputer": d.kind == DeviceKind::Computer, "terlihat": d.seen, "ini": d.this})).collect())
            }),
            "nas_cabut" => self.nas.nas().and_then(|n| n.remove_device(v["id"].as_i64().unwrap_or(0)).map(|_| Value::Null).map_err(terjemah)),
            "nas_kode" => self.nas.nas().and_then(|n| {
                let k = n.new_code().map_err(terjemah)?;
                Ok(json!({"kode": k.code, "tautan": format!("{}/pasang#{}", n.address(), k.code), "detik": k.expires_in}))
            }),
            "nas_sampah" => self.nas.sampah(),
            "nas_pulih" => {
                let sha: Vec<String> = v["sha"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(Into::into)).collect();
                self.nas.pulihkan(&sha)
            }
            // Diseret keluar jendela harus langsung ada filenya, jadi diambil sejak mulai diseret.
            "nas_ambil" => (|| {
                let ids: Vec<i64> = v["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
                for l in self.indeks.located(&ids)?.iter().filter(|l| dari_nas(l)) {
                    self.nas.ambil(l)?;
                }
                Ok(Value::Null)
            })(),
            _ => return None,
        })
    }

    fn sambungkan(self: &Arc<Self>, alamat: &str, kode: &str) -> Hasil<Value> {
        let (alamat, kode) = client::read_link(alamat).unwrap_or((alamat.into(), kode.into()));
        if kode.is_empty() {
            return Err("Isi kodenya juga. Kodenya dibuat di Potretku di HP, lewat Pasangkan perangkat lain.".into());
        }
        let salah = |f: Fault| match f {
            Fault::Refused { code: c, .. } if c == code::WRONG_CODE => Galat("Kodenya salah atau sudah dipakai. Buat kode baru lalu coba lagi.".into()),
            Fault::Insecure | Fault::NotPotretku => Galat("Itu bukan alamat Potretku di NAS. Bentuknya seperti https://nas.contoh.ts.net.".into()),
            f => terjemah(f),
        };
        let n = Nas::new(&alamat, None).map_err(salah)?;
        let p = n.pair(&kode, &nama_komputer(), DeviceKind::Computer).map_err(salah)?;
        let a = Akun { alamat: n.address().into(), kunci: p.key, nama: p.name, siapkan: true };
        let nas = Arc::new(Nas::new(&a.alamat, Some(&a.kunci)).map_err(salah)?);
        self.nas.simpan_akun(&a)?;
        *kunci(&self.nas.kabar) = Default::default();
        *kunci(&self.nas.akun) = Some((a, nas));
        self.nas.bangunkan(Duration::ZERO);
        self.berubah();
        Ok(self.nas_json())
    }

    /// Hanya memutus komputer ini. Foto di NAS tidak tersentuh.
    fn lepaskan(&self) -> Hasil<Value> {
        let Some((_, nas)) = kunci(&self.nas.akun).take() else { return Ok(Value::Null) };
        if let Ok(d) = nas.devices()
            && let Some(d) = d.iter().find(|d| d.this)
        {
            _ = nas.remove_device(d.id);
        }
        _ = fs::remove_file(self.nas.folder.join("nas.json"));
        _ = fs::remove_dir_all(self.nas.folder.join("nas-berkas"));
        let _satu = kunci(&self.nas.susun);
        kunci(&self.nas.db).execute_batch("DELETE FROM foto; DELETE FROM setelan;")?;
        kunci(&self.nas.media).clear();
        let sisa = self.indeks.located_under("")?.into_iter().filter(|l| !dari_nas(l)).map(|l| l.media_id).collect();
        self.indeks.retain(sisa)?;
        self.indeks.stop_sharing()?;
        self.berubah();
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use potretku_core::nas_folder;

    #[test]
    fn folder_tahun_dan_bulan_disatukan() {
        let f = |a, l| nas_folder(a, l, "NAS").1;
        assert_eq!(f("new", "2026/12/IMG_1.jpg"), "Foto di NAS");
        assert_eq!(f("Foto Lama", "2019/08/a.jpg"), "Foto Lama");
        assert_eq!(f("Foto Lama", "Bali 2019/a.jpg"), "Bali 2019");
        assert_eq!(f("Foto Lama", "Keluarga/2019-08/a.jpg"), "Keluarga");
        assert_eq!(nas_folder("new", "2025/01/a.jpg", "NAS").0, nas_folder("new", "2026/12/b.jpg", "NAS").0);
    }
}
