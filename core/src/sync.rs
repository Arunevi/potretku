//! Mengirim foto HP ke NAS. Antreannya ada di indeks foto, bahasanya di `docs/aturan-nas.md`.

use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::os::fd::FromRawFd;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant, SystemTime};

use potretku_sync::client::{self, Fault, Nas};
use potretku_sync::wire::{DeviceKind, FileKey, UploadStart, code};
use rusqlite::{Connection, OptionalExtension, params};

use crate::Result;
use crate::library::{PRESENT, PhotoIndex, lock};

/// Dibuat terpisah dari nomor versi indeks, supaya tidak berebut dengan bagian lain.
pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sync_item(photo_id INTEGER PRIMARY KEY REFERENCES photo(id) ON DELETE CASCADE,
  size INTEGER NOT NULL, modified INTEGER NOT NULL, sha TEXT, bytes INTEGER NOT NULL DEFAULT 0, safe INTEGER NOT NULL DEFAULT 0,
  path TEXT, at INTEGER NOT NULL DEFAULT 0, tries INTEGER NOT NULL DEFAULT 0, next_try INTEGER NOT NULL DEFAULT 0, problem TEXT);
CREATE INDEX IF NOT EXISTS sync_safe ON sync_item(at DESC) WHERE safe = 1;
CREATE TABLE IF NOT EXISTS sync_skip(bucket_id INTEGER PRIMARY KEY);
";

/// Baris sync yang masih berlaku: filenya belum berubah sejak dicatat.
pub(crate) const FRESH: &str = "s.photo_id = p.id AND s.size = p.size AND s.modified = p.modified";

/// Kenapa kiriman berhenti.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum SyncEnd {
    /// Tidak ada lagi yang perlu dikirim sekarang.
    Done,
    /// Dihentikan pemanggil.
    Stopped,
    /// Belum dipasangkan, atau belum dimulai.
    Off,
    /// NAS tidak menjawab.
    Offline,
    /// Akses perangkat ini sudah dicabut di NAS.
    Unpaired,
    NasFull,
    /// Folder tujuan di NAS tidak bisa ditulis.
    NasReadOnly,
    /// NAS sedang mendata foto yang sudah ada.
    NasBusy,
    /// Versi Potretku di HP dan NAS tidak cocok.
    Version,
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum SyncStep {
    Hashing,
    Asking,
    Sending,
    Verifying,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncProgress {
    pub photo_id: i64,
    pub name: String,
    pub step: SyncStep,
    pub done: u64,
    pub size: u64,
    /// Byte per detik, rata-rata beberapa detik terakhir.
    pub speed: u64,
}

/// Bagian yang hanya bisa dikerjakan Android.
#[uniffi::export(callback_interface)]
pub trait SyncHost: Send + Sync {
    /// Membuka isi asli foto, dengan lokasinya. Kembalikan fd yang sudah dilepas, atau -1.
    fn open(&self, media_id: i64, video: bool) -> i32;
    /// Benar kalau kiriman harus berhenti, misalnya Wi-Fi terputus.
    fn stop(&self) -> bool;
    fn progress(&self, now: SyncProgress);
    /// Ada foto yang baru saja aman, atau antreannya berubah.
    fn changed(&self);
}

#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct SyncState {
    pub paired: bool,
    /// Pengguna sudah menekan Mulai.
    pub started: bool,
    pub nas: String,
    pub address: String,
    pub total: i64,
    pub safe: i64,
    pub queued: i64,
    pub queued_bytes: i64,
    /// Bagian dari `queued` yang gagal dan menunggu dicoba lagi.
    pub troubled: i64,
    /// Terakhir kali antreannya habis, detik Unix. 0 kalau belum pernah.
    pub last_done: i64,
    /// Terakhir kali semua foto dicocokkan dengan NAS.
    pub last_check: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncEntry {
    pub photo_id: i64,
    pub name: String,
    pub path: String,
    pub at: i64,
    pub size: i64,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncFolder {
    pub bucket_id: i64,
    pub name: String,
    pub path: String,
    pub count: i64,
    pub cover: i64,
    pub on: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NasInfo {
    pub name: String,
    pub version: String,
    pub free: u64,
    pub total: u64,
    pub reserve: u64,
    pub writable: bool,
    pub photos: u64,
    pub layout: String,
    /// File lama di NAS yang sudah dikenali, dari semuanya.
    pub known: u64,
    pub files: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NasDevice {
    pub id: i64,
    pub name: String,
    pub computer: bool,
    pub seen: i64,
    pub this: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NasCode {
    pub code: String,
    pub link: String,
    pub expires_in: u32,
}

/// Kegagalan yang langsung ditampilkan ke pengguna.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SyncError {
    #[error("{text}")]
    Shown { text: String },
}

impl From<Fault> for SyncError {
    fn from(f: Fault) -> Self {
        let text = match f {
            Fault::Offline(_) => {
                "NAS tidak terjangkau. Pastikan Tailscale menyala di HP ini dan alamatnya benar."
                    .into()
            }
            Fault::Refused { message, .. } => message,
            other => format!("{other}."),
        };
        SyncError::Shown { text }
    }
}

impl From<crate::CoreError> for SyncError {
    fn from(e: crate::CoreError) -> Self {
        SyncError::Shown {
            text: e.to_string(),
        }
    }
}

const ADDRESS: &str = "sync.alamat";
const KEY: &str = "sync.kunci";
const NAME: &str = "sync.nas";
const STARTED: &str = "sync.mulai";
const VIDEOS: &str = "sync.video";
const LAST_DONE: &str = "sync.selesai";
const LAST_CHECK: &str = "sync.dicek";

/// Satu kiriman saja pada satu waktu, dari layar maupun dari pekerjaan latar.
static RUNNING: AtomicBool = AtomicBool::new(false);

struct Turn;
impl Turn {
    fn take() -> Option<Self> {
        RUNNING
            .compare_exchange(false, true, SeqCst, SeqCst)
            .is_ok()
            .then_some(Turn)
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        RUNNING.store(false, SeqCst);
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn setting(c: &Connection, key: &str) -> Result<Option<String>> {
    Ok(c.prepare_cached("SELECT value FROM setting WHERE key = ?")?
        .query_row([key], |r| r.get(0))
        .optional()?)
}

fn number(c: &Connection, key: &str) -> Result<i64> {
    Ok(setting(c, key)?.and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// Foto yang ikut dikirim: tidak di sampah, tidak terkunci, dan foldernya tidak dimatikan.
fn wanted(c: &Connection) -> Result<String> {
    let videos = if setting(c, VIDEOS)?.as_deref() == Some("0") {
        " AND p.video = 0"
    } else {
        ""
    };
    Ok(format!(
        "{PRESENT}{videos} AND p.media_id IS NOT NULL AND p.bucket_id NOT IN (SELECT bucket_id FROM sync_skip)"
    ))
}

/// Syarat SQL untuk foto yang belum aman di NAS. Selalu salah selama sync belum dimulai.
pub(crate) fn waiting(c: &Connection) -> Result<String> {
    if setting(c, STARTED)?.as_deref() != Some("1") {
        return Ok("0".into());
    }
    Ok(format!(
        "({} AND NOT EXISTS(SELECT 1 FROM sync_item s WHERE {FRESH} AND s.safe = 1))",
        wanted(c)?
    ))
}

struct Item {
    id: i64,
    media_id: i64,
    video: bool,
    name: String,
    mime: String,
    folder: String,
    taken: i64,
    size: i64,
    modified: i64,
    width: i32,
    height: i32,
    duration_ms: i64,
    sha: Option<String>,
    bytes: u64,
}

impl PhotoIndex {
    fn nas(&self) -> Result<Option<Result<Nas, Fault>>> {
        let c = lock(&self.reader);
        let (Some(a), Some(k)) = (setting(&c, ADDRESS)?, setting(&c, KEY)?) else {
            return Ok(None);
        };
        Ok(Some(Nas::new(&a, Some(&k))))
    }

    fn paired(&self) -> std::result::Result<Nas, SyncError> {
        match self.nas()? {
            Some(n) => Ok(n?),
            None => Err(SyncError::Shown {
                text: "HP ini belum dipasangkan ke NAS.".into(),
            }),
        }
    }

    /// Antrean berikutnya, foto terbaru lebih dulu.
    fn next_items(&self, limit: u32) -> Result<Vec<Item>> {
        let c = lock(&self.reader);
        let sql = format!(
            "SELECT p.id, p.media_id, p.video, p.name, p.mime, COALESCE(f.name, ''), p.taken, p.size, p.modified, p.width, p.height, p.duration_ms,
               s.sha, COALESCE(s.bytes, 0)
             FROM photo p LEFT JOIN sync_item s ON {FRESH} LEFT JOIN folder f USING(bucket_id)
             WHERE {} AND COALESCE(s.safe, 0) = 0 AND COALESCE(s.next_try, 0) <= ? ORDER BY p.taken DESC, p.id DESC LIMIT ?",
            wanted(&c)?
        );
        let mut s = c.prepare_cached(&sql)?;
        let v = s.query_map(params![now(), limit], |r| {
            Ok(Item {
                id: r.get(0)?,
                media_id: r.get(1)?,
                video: r.get(2)?,
                name: r.get(3)?,
                mime: r.get(4)?,
                folder: r.get(5)?,
                taken: r.get(6)?,
                size: r.get(7)?,
                modified: r.get(8)?,
                width: r.get(9)?,
                height: r.get(10)?,
                duration_ms: r.get(11)?,
                sha: r.get(12)?,
                bytes: r.get::<_, i64>(13)? as u64,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    fn note(&self, i: &Item, sha: Option<&str>, bytes: u64) -> Result<()> {
        lock(&self.writer)
            .prepare_cached(
                "INSERT INTO sync_item(photo_id, size, modified, sha, bytes) SELECT ?1, ?2, ?3, ?4, ?5 WHERE EXISTS(SELECT 1 FROM photo WHERE id = ?1)
                 ON CONFLICT(photo_id) DO UPDATE SET size = ?2, modified = ?3, sha = ?4, bytes = ?5, safe = 0, path = NULL,
                   tries = IIF(size = ?2 AND modified = ?3, tries, 0), next_try = 0",
            )?
            .execute(params![i.id, i.size, i.modified, sha, bytes as i64])?;
        Ok(())
    }

    fn mark_safe(&self, id: i64, path: &str) -> Result<()> {
        lock(&self.writer)
            .prepare_cached("UPDATE sync_item SET safe = 1, path = ?, at = ?, tries = 0, next_try = 0, problem = NULL WHERE photo_id = ?")?
            .execute(params![path, now(), id])?;
        Ok(())
    }

    /// Menunda satu foto yang gagal, supaya yang lain tidak ikut tertahan.
    fn put_off(&self, i: &Item, why: &str) -> Result<()> {
        self.note(i, None, 0)?;
        lock(&self.writer)
            .prepare_cached(
                "UPDATE sync_item SET tries = tries + 1, problem = ?, next_try = ? + MIN(60 * (1 << MIN(tries, 12)), 86400) WHERE photo_id = ?",
            )?
            .execute(params![why, now(), i.id])?;
        Ok(())
    }

    fn put(&self, key: &str, value: &str) -> Result<()> {
        self.set_setting(key.into(), value.into())
    }

    /// Satu putaran kiriman. `Ok(false)` kalau antreannya sudah habis.
    fn sync_batch(&self, nas: &Nas, host: &dyn SyncHost) -> std::result::Result<bool, Halt> {
        let items = self.next_items(40)?;
        if items.is_empty() {
            return Ok(false);
        }
        let mut ready: Vec<(Item, File)> = vec![];
        let mut known = vec![];
        let mut pace = Pace::new(host);
        for mut i in items {
            if host.stop() {
                return Err(Halt::End(SyncEnd::Stopped));
            }
            if i.sha.is_none() {
                let Some(mut f) = open(host, &i) else {
                    self.put_off(&i, "Filenya tidak bisa dibuka")?;
                    continue;
                };
                let before = stamp(&f);
                pace.on(&i, SyncStep::Hashing, i.size as u64);
                match client::hash(&mut f, |n| pace.go(n)) {
                    Ok((sha, bytes)) if bytes > 0 && stamp(&f) == before => {
                        self.note(&i, Some(&sha), bytes)?;
                        (i.sha, i.bytes) = (Some(sha), bytes);
                    }
                    Ok(_) => {
                        self.put_off(&i, "Filenya masih ditulis")?;
                        continue;
                    }
                    Err(Fault::Stopped) => return Err(Halt::End(SyncEnd::Stopped)),
                    Err(_) => {
                        self.put_off(&i, "Filenya tidak bisa dibaca")?;
                        continue;
                    }
                }
                ready.push((i, f));
                // Terlalu banyak file terbuka sekaligus tidak baik. Yang lain dibuka lagi saat dikirim.
                if ready.len() > 8 {
                    let (i, _) = ready.remove(0);
                    known.push(i);
                }
            } else {
                known.push(i);
            }
        }
        let mut open_ones: std::collections::HashMap<i64, File> = Default::default();
        for (i, f) in ready {
            open_ones.insert(i.id, f);
            known.push(i);
        }
        known.sort_by_key(|i| std::cmp::Reverse((i.taken, i.id)));
        let Some(first) = known.first() else {
            return Ok(true);
        };
        pace.on(first, SyncStep::Asking, first.bytes);
        pace.go(0);
        let keys: Vec<FileKey> = known
            .iter()
            .filter_map(|i| {
                Some(FileKey {
                    sha256: i.sha.clone()?,
                    size: i.bytes,
                })
            })
            .collect();
        let there: std::collections::HashMap<String, String> = nas
            .check(&keys)?
            .into_iter()
            .map(|p| (p.sha256, p.path))
            .collect();
        let mut fresh = false;
        for i in &known {
            if let Some(path) = i.sha.as_ref().and_then(|s| there.get(s)) {
                self.mark_safe(i.id, path)?;
                fresh = true;
            }
        }
        if fresh {
            host.changed();
        }
        for i in known
            .iter()
            .filter(|i| i.sha.as_ref().is_some_and(|s| !there.contains_key(s)))
        {
            if host.stop() {
                return Err(Halt::End(SyncEnd::Stopped));
            }
            self.send_one(nas, host, &mut pace, i, open_ones.remove(&i.id))?;
        }
        Ok(true)
    }

    fn send_one(
        &self,
        nas: &Nas,
        host: &dyn SyncHost,
        pace: &mut Pace,
        i: &Item,
        file: Option<File>,
    ) -> std::result::Result<(), Halt> {
        let Some(mut f) = file.or_else(|| open(host, i)) else {
            self.put_off(i, "Filenya tidak bisa dibuka")?;
            return Ok(());
        };
        let positive = |v: i64| u64::try_from(v).ok().filter(|v| *v > 0);
        let start = UploadStart {
            sha256: i.sha.clone().unwrap_or_default(),
            size: i.bytes,
            name: i.name.clone(),
            mime: i.mime.clone(),
            taken: i.taken,
            modified: stamp(&f).1,
            width: positive(i.width.into()).map(|v| v as u32),
            height: positive(i.height.into()).map(|v| v as u32),
            duration_ms: positive(i.duration_ms),
            folder: Some(i.folder.clone()).filter(|f| !f.is_empty()),
        };
        pace.on(i, SyncStep::Sending, i.bytes);
        match nas.send_file(&mut f, &start, |n| pace.go(n)) {
            Ok(path) => {
                self.mark_safe(i.id, &path)?;
                host.changed();
                Ok(())
            }
            // Filenya berubah atau hilang sejak dihitung. Dihitung ulang nanti.
            Err(Fault::File(_)) => Ok(self.put_off(i, "Filenya tidak bisa dibaca")?),
            Err(e) if e.is(code::MISMATCH) => Ok(self.put_off(i, "Filenya berubah saat dikirim")?),
            Err(e) if e.is(code::BAD_REQUEST) || e.is(code::INTERNAL) || e.is(code::NOT_FOUND) => {
                Ok(self.put_off(i, &e.to_string())?)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Menanyakan ulang semua foto yang sudah aman. Yang ternyata hilang dari NAS masuk antrean lagi.
    fn recheck(&self, nas: &Nas, host: &dyn SyncHost) -> std::result::Result<u32, Halt> {
        let all: Vec<(i64, FileKey)> = {
            let c = lock(&self.reader);
            let mut s = c.prepare(
                "SELECT photo_id, sha, bytes FROM sync_item WHERE safe = 1 AND sha IS NOT NULL",
            )?;
            let v = s.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    FileKey {
                        sha256: r.get(1)?,
                        size: r.get::<_, i64>(2)? as u64,
                    },
                ))
            })?;
            v.collect::<rusqlite::Result<_>>()?
        };
        let mut lost = 0;
        for part in all.chunks(200) {
            if host.stop() {
                return Err(Halt::End(SyncEnd::Stopped));
            }
            let keys: Vec<_> = part.iter().map(|p| p.1.clone()).collect();
            let there: std::collections::HashSet<_> =
                nas.check(&keys)?.into_iter().map(|p| p.sha256).collect();
            for (id, _) in part.iter().filter(|p| !there.contains(&p.1.sha256)) {
                lock(&self.writer).execute(
                    "UPDATE sync_item SET safe = 0, path = NULL WHERE photo_id = ?",
                    [id],
                )?;
                lost += 1;
            }
        }
        self.put(LAST_CHECK, &now().to_string())?;
        if lost > 0 {
            host.changed();
        }
        Ok(lost)
    }
}

/// Alasan satu putaran berhenti di tengah.
enum Halt {
    End(SyncEnd),
    Core(crate::CoreError),
}

impl From<crate::CoreError> for Halt {
    fn from(e: crate::CoreError) -> Self {
        Halt::Core(e)
    }
}

impl From<rusqlite::Error> for Halt {
    fn from(e: rusqlite::Error) -> Self {
        Halt::Core(e.into())
    }
}

impl From<Fault> for Halt {
    fn from(f: Fault) -> Self {
        Halt::End(match &f {
            Fault::Stopped => SyncEnd::Stopped,
            Fault::Unpaired => SyncEnd::Unpaired,
            Fault::Version => SyncEnd::Version,
            f if f.is(code::FULL) => SyncEnd::NasFull,
            f if f.is(code::READ_ONLY) => SyncEnd::NasReadOnly,
            f if f.is(code::LISTING) => SyncEnd::NasBusy,
            _ => SyncEnd::Offline,
        })
    }
}

fn open(host: &dyn SyncHost, i: &Item) -> Option<File> {
    let fd = host.open(i.media_id, i.video);
    // Aman: fd-nya sudah dilepas pemiliknya, jadi hanya ditutup di sini.
    let mut f = (fd >= 0).then(|| unsafe { File::from_raw_fd(fd) })?;
    f.seek(SeekFrom::Start(0)).ok()?;
    Some(f)
}

/// Ukuran dan waktu ubah file saat ini.
fn stamp(f: &File) -> (u64, i64) {
    f.metadata().map_or((0, 0), |m| {
        let t = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
        (m.len(), t.map_or(0, |d| d.as_secs() as i64))
    })
}

/// Melaporkan kemajuan beberapa kali per detik saja, dan menghitung kecepatannya.
struct Pace<'a> {
    host: &'a dyn SyncHost,
    now: SyncProgress,
    told: Option<Instant>,
    mark: (Instant, u64),
    speed: f64,
}

impl<'a> Pace<'a> {
    fn new(host: &'a dyn SyncHost) -> Self {
        let now = SyncProgress {
            photo_id: 0,
            name: String::new(),
            step: SyncStep::Hashing,
            done: 0,
            size: 0,
            speed: 0,
        };
        Self {
            host,
            now,
            told: None,
            mark: (Instant::now(), 0),
            speed: 0.0,
        }
    }

    fn on(&mut self, i: &Item, step: SyncStep, size: u64) {
        (
            self.now.photo_id,
            self.now.step,
            self.now.size,
            self.now.done,
        ) = (i.id, step, size, 0);
        self.now.name.clone_from(&i.name);
        self.told = None;
        self.mark = (Instant::now(), u64::MAX);
    }

    /// Salah kalau harus berhenti.
    fn go(&mut self, done: u64) -> bool {
        let soon = self
            .told
            .is_some_and(|t| t.elapsed() < Duration::from_millis(150));
        if soon && done != self.now.size && done.saturating_sub(self.now.done) < 4 << 20 {
            return !self.host.stop();
        }
        self.told = Some(Instant::now());
        self.now.done = done;
        if self.now.step == SyncStep::Sending {
            if done == self.now.size {
                self.now.step = SyncStep::Verifying;
            }
            if self.mark.1 == u64::MAX {
                self.mark.1 = done;
            }
            let t = self.mark.0.elapsed().as_secs_f64();
            if t > 0.4 {
                let v = done.saturating_sub(self.mark.1) as f64 / t;
                self.speed = if self.speed == 0.0 {
                    v
                } else {
                    self.speed * 0.7 + v * 0.3
                };
                self.mark = (Instant::now(), done);
            }
        }
        self.now.speed = self.speed as u64;
        self.host.progress(self.now.clone());
        !self.host.stop()
    }
}

#[uniffi::export]
impl PhotoIndex {
    /// Memasangkan HP ini. `address` boleh berupa tautan dari kode QR, dan `code` boleh kosong kalau begitu.
    pub fn sync_pair(
        &self,
        address: String,
        code: String,
        device: String,
    ) -> std::result::Result<String, SyncError> {
        let (address, code) = client::read_link(&address).unwrap_or((address, code));
        let nas = Nas::new(&address, None)?;
        let p = nas.pair(&code, &device, DeviceKind::Phone)?;
        // NAS yang lain berarti semuanya perlu ditanyakan lagi.
        lock(&self.writer)
            .execute(
                "UPDATE sync_item SET safe = 0, path = NULL, tries = 0, next_try = 0",
                [],
            )
            .map_err(crate::CoreError::from)?;
        self.put(NAME, &p.name)?;
        self.put(ADDRESS, nas.address())?;
        self.put(KEY, &p.key)?;
        for k in [LAST_DONE, LAST_CHECK, STARTED] {
            self.put(k, "0")?;
        }
        Ok(p.name)
    }

    /// Melepas HP ini. Foto di HP dan di NAS tetap ada.
    pub fn sync_unpair(&self) -> Result<()> {
        if let Some(Ok(nas)) = self.nas()?
            && let Ok(list) = nas.devices()
            && let Some(me) = list.iter().find(|d| d.this)
        {
            let _ = nas.remove_device(me.id);
        }
        let c = lock(&self.writer);
        c.execute(
            "DELETE FROM setting WHERE key IN (?,?,?,?,?,?)",
            [ADDRESS, KEY, NAME, STARTED, LAST_DONE, LAST_CHECK],
        )?;
        c.execute(
            "UPDATE sync_item SET safe = 0, path = NULL, tries = 0, next_try = 0",
            [],
        )?;
        Ok(())
    }

    /// Mengirim sampai antreannya habis atau diminta berhenti. Menunggu lama, jadi jangan di utas tampilan.
    /// `check` meminta semua foto yang sudah aman dicocokkan lagi. Tanpa itu, dicocokkan sendiri sehari sekali.
    pub fn sync_run(&self, host: Box<dyn SyncHost>, check: bool) -> Result<SyncEnd> {
        let Some(_turn) = Turn::take() else {
            return Ok(SyncEnd::Busy);
        };
        if !self.sync_state()?.started {
            return Ok(SyncEnd::Off);
        }
        let nas = match self.nas()? {
            Some(Ok(n)) => n,
            _ => return Ok(SyncEnd::Off),
        };
        let host = host.as_ref();
        let go = || -> std::result::Result<(), Halt> {
            nas.hello()?;
            while self.sync_batch(&nas, host)? {}
            let due = now() - number(&lock(&self.reader), LAST_CHECK)? > 86_400;
            if (check || due) && self.recheck(&nas, host)? > 0 {
                while self.sync_batch(&nas, host)? {}
            }
            Ok(())
        };
        match go() {
            Ok(()) => {
                self.put(LAST_DONE, &now().to_string())?;
                Ok(SyncEnd::Done)
            }
            Err(Halt::End(e)) => Ok(e),
            Err(Halt::Core(e)) => Err(e),
        }
    }

    pub fn sync_state(&self) -> Result<SyncState> {
        let c = lock(&self.reader);
        let mut s = SyncState {
            paired: setting(&c, KEY)?.is_some(),
            started: setting(&c, STARTED)?.as_deref() == Some("1"),
            nas: setting(&c, NAME)?.unwrap_or_default(),
            address: setting(&c, ADDRESS)?.unwrap_or_default(),
            last_done: number(&c, LAST_DONE)?,
            last_check: number(&c, LAST_CHECK)?,
            ..SyncState::default()
        };
        if s.paired {
            let sql = format!(
                "SELECT COUNT(*), COALESCE(SUM(s.safe = 1), 0), COALESCE(SUM(IIF(COALESCE(s.safe, 0) = 0, p.size, 0)), 0), COALESCE(SUM(s.safe = 0 AND s.problem IS NOT NULL), 0)
                 FROM photo p LEFT JOIN sync_item s ON {FRESH} WHERE {}",
                wanted(&c)?
            );
            (s.total, s.safe, s.queued_bytes, s.troubled) = c
                .prepare_cached(&sql)?
                .query_row([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
            s.queued = s.total - s.safe;
        }
        Ok(s)
    }

    /// Setelah ini foto mulai dikirim. Foto yang pernah gagal dicoba lagi sekarang juga.
    pub fn sync_start(&self) -> Result<()> {
        self.put(STARTED, "1")?;
        lock(&self.writer).execute("UPDATE sync_item SET next_try = 0 WHERE next_try > 0", [])?;
        Ok(())
    }

    /// Foto berikutnya di antrean, untuk ditampilkan.
    pub fn sync_queue(&self, limit: u32) -> Result<Vec<i64>> {
        Ok(self.next_items(limit)?.into_iter().map(|i| i.id).collect())
    }

    /// Kiriman terakhir yang selesai.
    pub fn sync_history(&self, limit: u32) -> Result<Vec<SyncEntry>> {
        self.entries("s.safe = 1 ORDER BY s.at DESC, p.id DESC", limit)
    }

    /// Foto yang gagal dan menunggu dicoba lagi.
    pub fn sync_troubled(&self, limit: u32) -> Result<Vec<SyncEntry>> {
        self.entries(
            "s.safe = 0 AND s.problem IS NOT NULL ORDER BY p.taken DESC",
            limit,
        )
    }

    /// `None` kalau foto ini tidak ikut dikirim atau HP belum dipasangkan. Kosong kalau masih di antrean, selain itu letaknya di NAS.
    pub fn sync_place(&self, photo_id: i64) -> Result<Option<String>> {
        let c = lock(&self.reader);
        if setting(&c, KEY)?.is_none() {
            return Ok(None);
        }
        let sql = format!(
            "SELECT IIF(s.safe = 1, s.path, '') FROM photo p LEFT JOIN sync_item s ON {FRESH} WHERE p.id = ? AND ((s.safe = 1) OR ({}))",
            wanted(&c)?
        );
        let r: Option<Option<String>> = c
            .prepare_cached(&sql)?
            .query_row([photo_id], |r| r.get(0))
            .optional()?;
        Ok(r.map(Option::unwrap_or_default))
    }

    /// Berapa dari `ids` yang salinannya sudah aman di NAS.
    pub fn sync_safe_count(&self, ids: Vec<i64>) -> Result<u32> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT 1 FROM photo p JOIN sync_item s ON {FRESH} WHERE p.id = ? AND s.safe = 1"
        ))?;
        let mut n = 0;
        for id in ids {
            n += u32::from(s.exists([id])?);
        }
        Ok(n)
    }

    pub fn sync_folders(&self) -> Result<Vec<SyncFolder>> {
        let off: std::collections::HashSet<i64> = {
            let c = lock(&self.reader);
            let mut s = c.prepare_cached("SELECT bucket_id FROM sync_skip")?;
            let v = s.query_map([], |r| r.get(0))?;
            v.collect::<rusqlite::Result<_>>()?
        };
        let all = self.folders()?;
        Ok(all
            .into_iter()
            .map(|f| SyncFolder {
                on: !off.contains(&f.bucket_id),
                bucket_id: f.bucket_id,
                name: f.name,
                path: f.path,
                count: f.count,
                cover: f.cover,
            })
            .collect())
    }

    pub fn set_sync_folder(&self, bucket_id: i64, on: bool) -> Result<()> {
        let sql = if on {
            "DELETE FROM sync_skip WHERE bucket_id = ?"
        } else {
            "INSERT OR IGNORE INTO sync_skip VALUES(?)"
        };
        lock(&self.writer).execute(sql, [bucket_id])?;
        Ok(())
    }

    // --- Bertanya ke NAS. Semuanya menunggu jaringan. ---

    pub fn nas_info(&self) -> std::result::Result<NasInfo, SyncError> {
        let s = self.paired()?.status()?;
        Ok(NasInfo {
            name: s.name,
            version: s.version,
            free: s.free,
            total: s.total,
            reserve: s.reserve,
            writable: s.writable,
            photos: s.photos,
            layout: s.layout,
            known: s.scan.hashed,
            files: s.scan.files,
        })
    }

    pub fn nas_devices(&self) -> std::result::Result<Vec<NasDevice>, SyncError> {
        let v = self.paired()?.devices()?;
        Ok(v.into_iter()
            .map(|d| NasDevice {
                id: d.id,
                name: d.name,
                computer: d.kind == DeviceKind::Computer,
                seen: d.seen,
                this: d.this,
            })
            .collect())
    }

    pub fn nas_remove_device(&self, id: i64) -> std::result::Result<(), SyncError> {
        Ok(self.paired()?.remove_device(id)?)
    }

    /// Kode untuk memasangkan perangkat lain, misalnya komputer.
    pub fn nas_new_code(&self) -> std::result::Result<NasCode, SyncError> {
        let nas = self.paired()?;
        let c = nas.new_code()?;
        Ok(NasCode {
            link: format!("{}/pasang#{}", nas.address(), c.code),
            code: c.code,
            expires_in: c.expires_in,
        })
    }
}

impl PhotoIndex {
    fn entries(&self, filter: &str, limit: u32) -> Result<Vec<SyncEntry>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT p.id, p.name, COALESCE(s.path, ''), s.at, p.size, s.problem FROM photo p JOIN sync_item s ON {FRESH} WHERE p.gone = 0 AND {filter} LIMIT ?"
        ))?;
        let v = s.query_map([limit], |r| {
            Ok(SyncEntry {
                photo_id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                at: r.get(3)?,
                size: r.get(4)?,
                problem: r.get(5)?,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }
}
