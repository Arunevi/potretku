//! Pekerjaan layanan: mendata folder, menghitung SHA-256, dan menerima foto.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use potretku_core::{dates, meta};
use potretku_sync::wire::{
    CHUNK, FileKey, NasPhoto, Present, Scan, Status, UploadStart, UploadState, code,
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::files::{self, Stamp, WORK, hex, unhex};
use crate::store::{self, FileRow};

pub const NEW: &str = "new";

#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub code: &'static str,
    pub message: String,
    pub offset: Option<u64>,
}

pub type Res<T> = Result<T, Problem>;

pub fn problem(code: &'static str, message: impl Into<String>) -> Problem {
    Problem {
        code,
        message: message.into(),
        offset: None,
    }
}

impl From<rusqlite::Error> for Problem {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("Data layanan bermasalah: {e}");
        problem(
            code::INTERNAL,
            "Data layanan di NAS bermasalah. Lihat log-nya.",
        )
    }
}

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Self {
        if files::is_full(&e) {
            return problem(code::FULL, "Ruang di NAS habis.");
        }
        eprintln!("File di NAS bermasalah: {e}");
        match e.kind() {
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => read_only(),
            _ => problem(
                code::INTERNAL,
                "File di NAS tidak bisa dibaca atau ditulis. Lihat log layanannya.",
            ),
        }
    }
}

fn read_only() -> Problem {
    problem(
        code::READ_ONLY,
        "Folder tujuan di NAS tidak bisa ditulis. Periksa disk dan izin foldernya.",
    )
}

pub fn now() -> i64 {
    now_ms() / 1000
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Hasil pemeriksaan akhir satu kiriman.
type Verdict = Arc<Mutex<Option<Res<String>>>>;

pub struct Nas {
    pub cfg: Config,
    db: Mutex<Connection>,
    pub library: String,
    /// Daftar file pertama sudah selesai dibuat.
    listed: AtomicBool,
    /// Kapan perangkat terakhir bertanya. Pekerjaan latar mengalah selama itu.
    asked: AtomicI64,
    pass: AtomicI64,
    /// Satu kiriman hanya dikerjakan satu permintaan pada satu waktu.
    locks: Mutex<HashMap<[u8; 32], Arc<tokio::sync::Mutex<()>>>>,
    checking: Mutex<HashMap<[u8; 32], Verdict>>,
    /// Memilih nama untuk foto baru dikerjakan satu per satu.
    naming: Mutex<()>,
    /// Percobaan kode yang salah: kapan mulai dihitung, dan berapa kali.
    wrong: Mutex<(i64, u32)>,
}

impl Nas {
    pub fn open(cfg: Config) -> Result<Arc<Self>, String> {
        fs::create_dir_all(&cfg.data)
            .map_err(|e| format!("Folder data {} tidak bisa dibuat: {e}", cfg.data.display()))?;
        let db = store::open(&cfg.data.join("nas.db"))
            .map_err(|e| format!("Data di {} tidak bisa dibuka: {e}", cfg.data.display()))?;
        let fail = |e: rusqlite::Error| e.to_string();
        let library = match store::meta(&db, "library").map_err(fail)? {
            Some(l) => l,
            None => {
                let l = random_hex(8);
                store::set_meta(&db, "library", &l).map_err(fail)?;
                l
            }
        };
        let roots = roots_key(&cfg);
        let listed = store::meta(&db, "listed").map_err(fail)?.as_deref() == Some(&roots);
        let pass = store::meta(&db, "pass")
            .map_err(fail)?
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        Ok(Arc::new(Self {
            db: Mutex::new(db),
            library,
            listed: AtomicBool::new(listed),
            asked: AtomicI64::new(0),
            pass: AtomicI64::new(pass),
            locks: Mutex::default(),
            checking: Mutex::default(),
            naming: Mutex::default(),
            wrong: Mutex::default(),
            cfg,
        }))
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn asked_now(&self) {
        self.asked.store(now(), Relaxed);
    }

    fn root(&self, name: &str) -> Option<&Path> {
        if name == NEW {
            Some(&self.cfg.target)
        } else {
            self.cfg
                .old
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, p)| p.as_path())
        }
    }

    fn work(&self) -> PathBuf {
        self.cfg.target.join(WORK)
    }

    fn part(&self, sha: &[u8; 32]) -> PathBuf {
        self.work().join(format!("{}.part", hex(sha)))
    }

    /// Folder tujuan memang folder yang sama seperti saat dipasang, bukan folder kosong karena disknya tidak terpasang.
    pub fn target_ready(&self) -> Res<()> {
        let mark = self.work().join("pustaka");
        let known = store::meta(&self.db(), "target")?;
        match (fs::read_to_string(&mark), known) {
            (Ok(m), Some(_)) if m.trim() == self.library => Ok(()),
            (Ok(_) | Err(_), None) => {
                fs::create_dir_all(self.work())
                    .and_then(|()| fs::write(&mark, &self.library))
                    .map_err(|e| {
                        eprintln!(
                            "Folder tujuan {} tidak bisa ditulis: {e}",
                            self.cfg.target.display()
                        );
                        read_only()
                    })?;
                store::set_meta(&self.db(), "target", "1")?;
                Ok(())
            }
            _ => {
                eprintln!(
                    "Folder tujuan {} bukan folder yang dipakai sebelumnya, atau disknya belum terpasang. \
                     Kalau memang sengaja diganti, jalankan: potretku-nas terima-tujuan",
                    self.cfg.target.display()
                );
                Err(read_only())
            }
        }
    }

    /// Dipakai saat pengguna sengaja mengganti folder tujuan.
    pub fn accept_target(&self) -> Res<()> {
        self.db()
            .execute("DELETE FROM meta WHERE key = 'target'", [])?;
        self.target_ready()
    }

    // --- Kode dan kunci ---

    pub fn no_devices(&self) -> Res<bool> {
        Ok(store::device_count(&self.db())? == 0)
    }

    pub fn clear_codes(&self) -> Res<()> {
        Ok(store::clear_codes(&self.db())?)
    }

    /// Kode untuk memasangkan satu perangkat. Tanpa `minutes`, berlaku sampai dipakai.
    pub fn new_code(&self, minutes: Option<i64>) -> Res<String> {
        const LETTERS: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        let code: String = random::<8>()
            .iter()
            .map(|b| LETTERS[usize::from(*b) % LETTERS.len()] as char)
            .collect();
        store::add_code(&self.db(), &code, minutes.map(|m| now() + m * 60))?;
        Ok(format!("{}-{}", &code[..4], &code[4..]))
    }

    /// Mengembalikan nomor perangkat dan kuncinya.
    pub fn pair(
        &self,
        typed: &str,
        name: &str,
        kind: potretku_sync::wire::DeviceKind,
    ) -> Res<(i64, String)> {
        let code: String = typed
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let t = now();
        {
            let mut w = self.wrong.lock().unwrap_or_else(|e| e.into_inner());
            if t - w.0 >= 60 {
                *w = (t, 0);
            }
            if w.1 >= 10 {
                return Err(problem(
                    code::SLOW_DOWN,
                    "Terlalu banyak kode yang salah. Tunggu satu menit.",
                ));
            }
            if !store::use_code(&self.db(), &code, t)? {
                w.1 += 1;
                return Err(problem(
                    code::WRONG_CODE,
                    "Kodenya salah, sudah dipakai, atau sudah kedaluwarsa.",
                ));
            }
        }
        let key = random_hex(32);
        let name: String = name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect();
        let name = if name.is_empty() {
            "Perangkat".to_string()
        } else {
            name
        };
        let id = store::add_device(&self.db(), &name, kind, &Sha256::digest(&key), t)?;
        println!("Perangkat baru terpasang: {name}");
        Ok((id, key))
    }

    pub fn device(&self, key: &str) -> Res<Option<i64>> {
        Ok(store::device_by_key(
            &self.db(),
            &Sha256::digest(key),
            now(),
        )?)
    }

    pub fn status(&self) -> Res<Status> {
        let ready = self.target_ready().is_ok();
        let (free, total) = files::space(&self.cfg.target).unwrap_or_default();
        let c = self.db();
        let (photos, bytes) = store::photo_totals(&c)?;
        let (hashed, files) = store::scan_counts(&c)?;
        Ok(Status {
            name: self.cfg.name.clone(),
            version: env!("CARGO_PKG_VERSION").into(),
            library: self.library.clone(),
            photos,
            bytes,
            free,
            total,
            reserve: self.cfg.reserve,
            writable: ready,
            scan: Scan {
                listed: self.listed.load(Relaxed),
                hashed,
                files,
            },
            last_stored: store::meta(&c, "last_stored")?.and_then(|v| v.parse().ok()),
            layout: self.cfg.layout.folder(now()),
        })
    }

    // --- Mendata folder ---

    /// Mendata semua folder. File tidak dibuka, hanya nama, ukuran, dan waktu ubahnya.
    pub fn scan(&self) -> Res<()> {
        let pass = self.pass.fetch_add(1, Relaxed) + 1;
        store::set_meta(&self.db(), "pass", &pass.to_string())?;
        let mut roots = vec![(NEW.to_string(), self.cfg.target.clone())];
        roots.extend(self.cfg.old.iter().cloned());
        for (name, dir) in &roots {
            let start = Instant::now();
            let mut batch = Vec::with_capacity(500);
            let mut seen = 0usize;
            let complete = walk(dir, dir, 0, &mut |path, st| {
                batch.push((path, st));
                if batch.len() == 500 {
                    seen += batch.len();
                    store::see_files(&mut self.db(), name, pass, &batch)?;
                    batch.clear();
                }
                Ok(())
            })?;
            seen += batch.len();
            store::see_files(&mut self.db(), name, pass, &batch)?;
            let known = store::known_in(&self.db(), name)?;
            if !complete {
                eprintln!(
                    "Sebagian isi {name} tidak bisa dibaca, jadi catatan lamanya dipertahankan."
                );
            } else if seen == 0 && known > 0 {
                // Lebih mungkin disknya belum terpasang daripada semua foto dihapus sekaligus.
                eprintln!(
                    "{name} tampak kosong padahal tadinya berisi {known} file. Dianggap belum terpasang."
                );
            } else {
                store::forget_unseen(&self.db(), name, pass)?;
            }
            println!(
                "{name}: {seen} file didata dalam {} detik",
                start.elapsed().as_secs()
            );
        }
        // Folder lama yang sudah tidak dipasang lagi.
        let names: Vec<String> = self
            .db()
            .prepare("SELECT DISTINCT root FROM file")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for n in names.iter().filter(|n| self.root(n).is_none()) {
            store::forget_unseen(&self.db(), n, i64::MAX)?;
        }
        store::set_meta(&self.db(), "listed", &roots_key(&self.cfg))?;
        self.listed.store(true, Relaxed);
        let lost = store::settle_gone(&mut self.db())?;
        if lost > 0 {
            println!("{lost} foto tidak ada lagi di NAS");
        }
        Ok(())
    }

    /// Menghitung satu file yang belum pernah dihitung. Salah kalau tidak ada lagi.
    pub fn hash_one(&self) -> Res<bool> {
        let Some(f) = store::next_unhashed(&self.db())? else {
            return Ok(false);
        };
        let began = Instant::now();
        self.learn(&f, || {
            // HP yang sedang mengirim lebih penting.
            if now() - self.asked.load(Relaxed) < 5 {
                std::thread::sleep(Duration::from_millis(400));
            }
        })?;
        // Disk NAS tetap punya waktu untuk pekerjaan lain.
        std::thread::sleep((began.elapsed() / 4).min(Duration::from_secs(1)));
        Ok(true)
    }

    /// Membuka file, menghitung SHA-256-nya, dan mencatat fotonya.
    fn learn(&self, f: &FileRow, pause: impl FnMut()) -> Res<Option<[u8; 32]>> {
        let Some(path) = self.root(&f.root).map(|r| r.join(&f.path)) else {
            store::forget_file(&self.db(), f.id)?;
            return Ok(None);
        };
        let read = Stamp::read(&path).and_then(|before| {
            let sha = files::hash(&path, pause)?;
            Ok((before, sha, Stamp::read(&path)?))
        });
        let (before, sha, after) = match read {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{} tidak bisa dibaca: {e}", path.display());
                store::fail_file(&self.db(), f.id)?;
                return Ok(None);
            }
        };
        if before != f.stamp || after != f.stamp {
            // Berubah sejak didata. Dicatat ulang, dan dihitung lagi nanti.
            store::see_files(
                &mut self.db(),
                &f.root,
                self.pass.load(Relaxed),
                &[(f.path.clone(), after)],
            )?;
            if before != after {
                store::fail_file(&self.db(), f.id)?;
            }
            return Ok(None);
        }
        if !store::set_sha(&self.db(), f, &sha)? {
            return Ok(None);
        }
        self.remember(&sha, &path, f.stamp, None)?;
        Ok(Some(sha))
    }

    /// Mencatat foto beserta tanggal, lokasi, dan ukurannya.
    fn remember(
        &self,
        sha: &[u8; 32],
        path: &Path,
        st: Stamp,
        sent: Option<&UploadStart>,
    ) -> Res<()> {
        let name = sent
            .map(|s| s.name.clone())
            .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let mime = sent
            .map(|s| s.mime.clone())
            .filter(|m| m.contains('/'))
            .or_else(|| files::mime_of(&name).map(Into::into))
            .unwrap_or_default();
        let known = store::has_photo(&self.db(), sha)?;
        let mut p = NasPhoto {
            name,
            mime,
            size: st.size,
            modified: st.mtime_ns.div_euclid(1_000_000_000),
            added: now(),
            ..NasPhoto::default()
        };
        if !known {
            let (m, s) = match File::open(path) {
                Ok(f) => (meta::read(&f, &p.mime), meta::shape(&f, &p.mime)),
                Err(_) => Default::default(),
            };
            let own = m.taken_local.or_else(|| dates::from_file_name(&p.name));
            p.taken_guess = m.taken_local.is_none() && sent.is_none();
            p.taken = sent.map(|s| s.taken).or(own).unwrap_or(p.modified);
            p.width = s.width.or(sent.and_then(|s| s.width));
            p.height = s.height.or(sent.and_then(|s| s.height));
            p.duration_ms = s.duration_ms.or(sent.and_then(|s| s.duration_ms));
            (p.lat, p.lon, p.camera, p.lens, p.iso) = (m.lat, m.lon, m.camera, m.lens, m.iso);
            (p.f_number, p.exposure, p.focal_mm, p.motion) =
                (m.f_number, m.exposure, m.focal_mm, m.motion);
        }
        store::put_photo(&self.db(), sha, &p)?;
        Ok(())
    }

    // --- Mencari foto yang sudah ada ---

    /// File yang isinya `sha`, dan saat ini memang masih ada di disk dalam keadaan yang sama.
    pub fn find(&self, sha: &[u8; 32]) -> Res<Option<(FileRow, PathBuf)>> {
        let rows = store::files_of(&self.db(), sha)?;
        for f in rows {
            let Some(path) = self.root(&f.root).map(|r| r.join(&f.path)) else {
                continue;
            };
            if Stamp::read(&path).is_ok_and(|s| s == f.stamp) {
                return Ok(Some((f, path)));
            }
        }
        Ok(None)
    }

    fn shown(f: &FileRow) -> String {
        if f.root == NEW {
            f.path.clone()
        } else {
            format!("{}/{}", f.root, f.path)
        }
    }

    /// Mencari `sha`, kalau perlu dengan menghitung dulu file lama yang ukurannya sama.
    fn find_or_hash(&self, sha: &[u8; 32], size: u64) -> Res<Option<String>> {
        if let Some((f, _)) = self.find(sha)? {
            return Ok(Some(Self::shown(&f)));
        }
        let same = store::unhashed_of_size(&self.db(), size)?;
        for f in same {
            if self.learn(&f, || self.asked_now())? == Some(*sha) {
                return Ok(Some(Self::shown(&f)));
            }
        }
        Ok(None)
    }

    pub fn check(&self, list: &[FileKey]) -> Res<Vec<Present>> {
        self.must_be_listed()?;
        let mut out = vec![];
        for k in list {
            let sha =
                unhex(&k.sha256).ok_or_else(|| problem(code::BAD_REQUEST, "SHA-256 tidak sah."))?;
            if let Some(path) = self.find_or_hash(&sha, k.size)? {
                out.push(Present {
                    sha256: k.sha256.clone(),
                    path,
                });
            }
        }
        Ok(out)
    }

    fn must_be_listed(&self) -> Res<()> {
        if self.listed.load(Relaxed) {
            Ok(())
        } else {
            Err(problem(
                code::LISTING,
                "NAS sedang mendata foto yang sudah ada.",
            ))
        }
    }

    // --- Menerima foto ---

    pub fn upload_lock(&self, sha: &[u8; 32]) -> Arc<tokio::sync::Mutex<()>> {
        let mut l = self.locks.lock().unwrap_or_else(|e| e.into_inner());
        l.retain(|_, v| Arc::strong_count(v) > 1);
        l.entry(*sha).or_default().clone()
    }

    fn received(&self, sha: &[u8; 32]) -> u64 {
        fs::metadata(self.part(sha)).map_or(0, |m| m.len())
    }

    pub fn begin(&self, sha: &[u8; 32], s: &UploadStart, device: i64) -> Res<UploadState> {
        self.must_be_listed()?;
        if s.size == 0 || s.size > i64::MAX as u64 {
            return Err(problem(code::BAD_REQUEST, "File kosong tidak dikirim."));
        }
        if let Some(path) = self.find_or_hash(sha, s.size)? {
            self.discard(sha)?;
            return Ok(UploadState::Stored { path });
        }
        {
            let mut jobs = self.checking.lock().unwrap_or_else(|e| e.into_inner());
            match jobs
                .get(sha)
                .map(|v| v.lock().unwrap_or_else(|e| e.into_inner()).is_some())
            {
                Some(false) => return Ok(UploadState::Checking),
                // Hasil lama yang tidak pernah ditanyakan lagi.
                Some(true) => drop(jobs.remove(sha)),
                None => {}
            }
        }
        self.target_ready()?;
        let mut offset = self.received(sha);
        if offset > s.size {
            fs::remove_file(self.part(sha))?;
            offset = 0;
        }
        self.need_room(s.size - offset)?;
        store::put_upload(&self.db(), sha, s, device, now())?;
        Ok(UploadState::Partial {
            offset,
            chunk: CHUNK,
        })
    }

    fn need_room(&self, more: u64) -> Res<()> {
        let (free, _) = files::space(&self.cfg.target)?;
        if free < more.saturating_add(self.cfg.reserve) {
            return Err(problem(
                code::FULL,
                format!(
                    "Ruang NAS tinggal {} GB, dan {} GB sengaja disisakan.",
                    free >> 30,
                    self.cfg.reserve >> 30
                ),
            ));
        }
        Ok(())
    }

    /// Membuka potongan untuk ditulis mulai dari `offset`. Mengembalikan juga ukuran akhirnya.
    pub fn open_part(&self, sha: &[u8; 32], offset: u64) -> Res<(File, u64)> {
        let s = store::upload(&self.db(), sha)?
            .ok_or_else(|| problem(code::NOT_FOUND, "Kiriman ini belum dimulai."))?;
        let have = self.received(sha);
        if have != offset {
            return Err(Problem {
                offset: Some(have),
                ..problem(code::OFFSET, "Potongannya tidak bersambung.")
            });
        }
        self.target_ready()?;
        store::touch_upload(&self.db(), sha, now())?;
        let f = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(self.part(sha))?;
        Ok((f, s.size))
    }

    /// Memeriksa kiriman yang sudah lengkap. Pemeriksaannya jalan terus walaupun yang bertanya sudah pergi.
    pub fn finish(self: &Arc<Self>, sha: &[u8; 32], wait: Duration) -> Res<UploadState> {
        let verdict = {
            let mut jobs = self.checking.lock().unwrap_or_else(|e| e.into_inner());
            match jobs.get(sha) {
                Some(v) => v.clone(),
                None => {
                    let Some(start) = store::upload(&self.db(), sha)? else {
                        // Sudah selesai sebelumnya, atau tidak pernah dimulai.
                        return match self.find(sha)? {
                            Some((f, _)) => Ok(UploadState::Stored {
                                path: Self::shown(&f),
                            }),
                            None => Err(problem(code::NOT_FOUND, "Kiriman ini belum dimulai.")),
                        };
                    };
                    let have = self.received(sha);
                    if have != start.size {
                        return Err(Problem {
                            offset: Some(have),
                            ..problem(code::OFFSET, "Belum semua potongan sampai.")
                        });
                    }
                    let v = Verdict::default();
                    jobs.insert(*sha, v.clone());
                    let (nas, sha, out) = (self.clone(), *sha, v.clone());
                    std::thread::spawn(move || {
                        let r = nas.settle(&sha, &start);
                        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                    });
                    v
                }
            }
        };
        let until = Instant::now() + wait;
        loop {
            let done = verdict.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(r) = done {
                self.checking
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(sha);
                return r.map(|path| UploadState::Stored { path });
            }
            if Instant::now() >= until {
                return Ok(UploadState::Checking);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Membaca ulang potongan dari disk, lalu memindahkannya ke folder tahun dan bulan.
    fn settle(&self, sha: &[u8; 32], s: &UploadStart) -> Res<String> {
        let part = self.part(sha);
        files::set_modified(&part, s.modified)?;
        File::open(&part)?.sync_all()?;
        if files::hash(&part, || self.asked_now())? != *sha {
            self.discard(sha)?;
            return Err(problem(
                code::MISMATCH,
                "Isi yang diterima berbeda dari yang dijanjikan. Fotonya perlu dikirim ulang.",
            ));
        }
        let stamp = Stamp::read(&part)?;
        let folder = self.cfg.layout.folder(s.taken.clamp(0, 4_102_444_799));
        let dir = self.cfg.target.join(&folder);
        fs::create_dir_all(&dir)?;
        let name = files::safe_name(&s.name);
        let _turn = self.naming.lock().unwrap_or_else(|e| e.into_inner());
        for n in 1..10_000 {
            let file = files::numbered(&name, n);
            let path = format!("{folder}/{file}");
            // Catatan file yang sudah dihapus dari NAS tidak perlu menahan namanya.
            if fs::symlink_metadata(dir.join(&file))
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                store::unclaim(&self.db(), &path)?;
            }
            // Dicatat dulu, baru dipindah: kalau listrik mati di antaranya, fotonya tetap dikenali.
            if !store::claim(&self.db(), &path, stamp, sha, self.pass.load(Relaxed))? {
                continue;
            }
            match files::place(&part, &dir.join(&file)) {
                Ok(()) => {
                    files::sync_dir(&dir);
                    self.remember(sha, &dir.join(&file), stamp, Some(s))?;
                    let c = self.db();
                    store::drop_upload(&c, sha)?;
                    store::set_meta(&c, "last_stored", &now().to_string())?;
                    return Ok(path);
                }
                Err(e) => {
                    store::unclaim(&self.db(), &path)?;
                    if e.kind() != io::ErrorKind::AlreadyExists {
                        return Err(e.into());
                    }
                }
            }
        }
        Err(problem(
            code::INTERNAL,
            "Terlalu banyak file dengan nama yang sama.",
        ))
    }

    /// Membuang potongan kiriman. Foto yang sudah tersimpan tidak tersentuh.
    pub fn discard(&self, sha: &[u8; 32]) -> Res<()> {
        store::drop_upload(&self.db(), sha)?;
        match fs::remove_file(self.part(sha)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    pub fn discard_old(&self) -> Res<()> {
        let old = store::old_uploads(&self.db(), now() - 7 * 86_400)?;
        for sha in old {
            if let Ok(sha) = <[u8; 32]>::try_from(sha) {
                self.discard(&sha)?;
            }
        }
        Ok(())
    }

    pub fn thumb_path(&self, sha: &[u8; 32], size: &str) -> PathBuf {
        let h = hex(sha);
        self.cfg
            .data
            .join("gambar")
            .join(&h[..2])
            .join(format!("{h}-{size}"))
    }

    pub fn put_thumb(&self, sha: &[u8; 32], size: &str, body: &[u8]) -> Res<()> {
        if image_type(body).is_none() {
            return Err(problem(
                code::BAD_REQUEST,
                "Gambar kecil harus JPEG atau WebP.",
            ));
        }
        if !store::has_photo(&self.db(), sha)? {
            return Err(problem(code::NOT_FOUND, "Fotonya tidak ada di NAS."));
        }
        let path = self.thumb_path(sha, size);
        fs::create_dir_all(path.parent().unwrap_or(&self.cfg.data))?;
        let tmp = path.with_extension(random_hex(4));
        fs::write(&tmp, body)?;
        fs::rename(&tmp, &path)?;
        store::set_thumb(&self.db(), sha, size)?;
        Ok(())
    }
}

pub fn image_type(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

fn roots_key(cfg: &Config) -> String {
    cfg.old
        .iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join("/")
}

/// Mengunjungi semua foto dan video di bawah `dir`. Salah kalau ada folder yang tidak bisa dibaca.
fn walk(
    root: &Path,
    dir: &Path,
    depth: u32,
    visit: &mut impl FnMut(String, Stamp) -> Res<()>,
) -> Res<bool> {
    let list = match fs::read_dir(dir) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{} tidak bisa dibaca: {e}", dir.display());
            return Ok(false);
        }
    };
    let mut complete = true;
    for e in list {
        let Ok(e) = e else {
            complete = false;
            continue;
        };
        let Ok(name) = e.file_name().into_string() else {
            eprintln!("Nama file di {} bukan UTF-8, dilewati.", dir.display());
            continue;
        };
        if files::skipped(&name) {
            continue;
        }
        // Tautan simbolis tidak diikuti, supaya tidak keluar dari foldernya.
        let Ok(m) = e.metadata() else {
            complete = false;
            continue;
        };
        if m.is_dir() && depth < 32 {
            complete &= walk(root, &e.path(), depth + 1, visit)?;
        } else if m.is_file()
            && m.len() > 0
            && files::mime_of(&name).is_some()
            && let Some(rel) = e.path().strip_prefix(root).ok().and_then(Path::to_str)
        {
            visit(rel.to_string(), Stamp::of(&m))?;
        }
    }
    Ok(complete)
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("sistem tidak punya sumber acak");
    b
}

fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("sistem tidak punya sumber acak");
    hex(&b)
}
