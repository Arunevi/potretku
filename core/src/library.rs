//! Indeks foto di SQLite.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter, types::Value};

use crate::extra::SmartRule;
use crate::search::{self, Chip, Names, Term, fold};
use crate::{Meta, Result, cluster, dates, geo};

pub const FLAG_VIDEO: u8 = 1;
pub const FLAG_FAVORITE: u8 = 2;
pub const FLAG_MOTION: u8 = 4;
pub const FLAG_GIF: u8 = 8;
/// Masih di antrean kiriman ke NAS.
pub const FLAG_WAITING: u8 = 16;

const SCHEMA: &str = "
CREATE TABLE photo(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  media_id INTEGER UNIQUE,
  owner INTEGER NOT NULL DEFAULT 0,
  name TEXT NOT NULL, path TEXT NOT NULL,
  bucket_id INTEGER NOT NULL, mime TEXT NOT NULL,
  size INTEGER NOT NULL, width INTEGER NOT NULL, height INTEGER NOT NULL,
  duration_ms INTEGER NOT NULL DEFAULT 0,
  taken INTEGER NOT NULL, day INTEGER NOT NULL, month INTEGER NOT NULL,
  taken_guess INTEGER NOT NULL DEFAULT 0,
  modified INTEGER NOT NULL,
  video INTEGER NOT NULL DEFAULT 0,
  favorite INTEGER NOT NULL DEFAULT 0,
  motion INTEGER NOT NULL DEFAULT 0,
  screenshot INTEGER NOT NULL DEFAULT 0,
  trashed INTEGER NOT NULL DEFAULT 0, expires INTEGER NOT NULL DEFAULT 0,
  gone INTEGER NOT NULL DEFAULT 0,
  color INTEGER NOT NULL DEFAULT 0,
  meta_state INTEGER NOT NULL DEFAULT 0,
  lat REAL, lon REAL, place_id INTEGER,
  camera TEXT, lens TEXT, iso INTEGER, f_number REAL, exposure TEXT, focal REAL
);
CREATE INDEX photo_time ON photo(gone, trashed, taken DESC, id DESC);
CREATE INDEX photo_bucket ON photo(bucket_id);
CREATE INDEX photo_place ON photo(place_id) WHERE place_id IS NOT NULL;
CREATE INDEX photo_meta ON photo(taken DESC) WHERE meta_state = 0;
CREATE INDEX photo_gone ON photo(path, name, size) WHERE gone = 1;
CREATE TABLE place(id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  region TEXT NOT NULL, country TEXT NOT NULL, country_en TEXT NOT NULL, lat REAL NOT NULL, lon REAL NOT NULL);
CREATE TABLE folder(bucket_id INTEGER PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL, hidden INTEGER NOT NULL DEFAULT 0);
CREATE TABLE album(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, created INTEGER NOT NULL, cover INTEGER);
CREATE TABLE album_item(album_id INTEGER NOT NULL REFERENCES album(id) ON DELETE CASCADE,
  photo_id INTEGER NOT NULL REFERENCES photo(id) ON DELETE CASCADE, added INTEGER NOT NULL,
  PRIMARY KEY(album_id, photo_id)) WITHOUT ROWID;
CREATE INDEX album_photo ON album_item(photo_id);
CREATE TABLE setting(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
";

/// Versi 2: arsip, terkunci, keterangan, tanggal dan lokasi yang diubah sendiri, album pintar, dan sidik gambar.
const SCHEMA_2: &str = "
ALTER TABLE photo ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
ALTER TABLE photo ADD COLUMN locked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE photo ADD COLUMN caption TEXT;
ALTER TABLE photo ADD COLUMN taken_set INTEGER NOT NULL DEFAULT 0;
ALTER TABLE photo ADD COLUMN place_set INTEGER NOT NULL DEFAULT 0;
ALTER TABLE photo ADD COLUMN hash INTEGER;
ALTER TABLE album ADD COLUMN rule TEXT;
CREATE INDEX photo_locked ON photo(locked) WHERE locked = 1;
CREATE INDEX photo_archived ON photo(archived) WHERE archived = 1;
";

/// Satu baris dari MediaStore.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MediaItem {
    pub media_id: i64,
    pub name: String,
    pub path: String,
    pub bucket_id: i64,
    pub bucket: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    pub duration_ms: i64,
    /// Waktu lokal pengambilan, detik. `None` kalau Android tidak tahu.
    pub taken_local: Option<i64>,
    pub modified_local: i64,
    pub trashed: bool,
    pub expires: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PendingMeta {
    pub id: i64,
    pub media_id: i64,
    pub mime: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MetaRow {
    pub id: i64,
    pub meta: Meta,
    /// Salah kalau isi file tidak bisa dibuka. Baris tetap ditandai selesai.
    pub ok: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Photo {
    pub id: i64,
    pub media_id: i64,
    pub name: String,
    pub path: String,
    pub folder: String,
    pub mime: String,
    pub size: i64,
    pub width: i32,
    pub height: i32,
    pub duration_ms: i64,
    pub taken_local: i64,
    pub video: bool,
    pub favorite: bool,
    pub motion: bool,
    pub trashed: bool,
    pub expires: i64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub place: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub f_number: Option<f32>,
    pub exposure: Option<String>,
    pub focal_mm: Option<f32>,
    pub albums: Vec<String>,
    pub album_ids: Vec<i64>,
    pub archived: bool,
    pub locked: bool,
    pub caption: Option<String>,
}

/// Cukup untuk membuka file aslinya.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FileRef {
    pub media_id: i64,
    pub video: bool,
    pub modified: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Folder {
    pub bucket_id: i64,
    pub name: String,
    pub path: String,
    pub count: i64,
    pub cover: i64,
    pub hidden: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Album {
    pub id: i64,
    pub name: String,
    pub count: i64,
    pub cover: Option<i64>,
    /// Dua gambar lain untuk sampul bertiga.
    pub more: Vec<i64>,
    /// Ada isinya kalau ini album pintar.
    pub rule: Option<SmartRule>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PlaceGroup {
    pub id: i64,
    pub name: String,
    pub region: String,
    pub country: String,
    pub count: i64,
    pub cover: i64,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct Counts {
    pub all: i64,
    pub videos: i64,
    pub favorites: i64,
    pub screenshots: i64,
    pub motion: i64,
    pub trash: i64,
    pub archived: i64,
    pub locked: i64,
    pub located: i64,
    pub meta_pending: i64,
    pub cover_favorite: Option<i64>,
    pub cover_video: Option<i64>,
    pub cover_screenshot: Option<i64>,
    pub cover_motion: Option<i64>,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum Source {
    All,
    Favorites,
    Videos,
    Screenshots,
    Motion,
    Trash,
    Archive,
    Locked,
    /// Semua foto dalam rentang hari, termasuk kedua ujungnya.
    Days {
        from: i32,
        to: i32,
    },
    Smart {
        rule: SmartRule,
    },
    Folder {
        bucket_id: i64,
    },
    Album {
        album_id: i64,
    },
    Place {
        place_id: i64,
    },
    Photos {
        ids: Vec<i64>,
    },
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchResult {
    pub chips: Vec<Chip>,
    /// Format sama dengan `timeline`.
    pub photos: Vec<u8>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Suggestion {
    pub label: String,
    pub query: String,
    pub cover: i64,
    pub count: i64,
}

#[derive(uniffi::Object)]
pub struct PhotoIndex {
    pub(crate) writer: Mutex<Connection>,
    /// Koneksi baca terpisah, supaya layar tidak menunggu pemindaian.
    pub(crate) reader: Mutex<Connection>,
    /// Khusus pemuat gambar, supaya tidak menunggu kueri layar.
    files: Mutex<Connection>,
}

pub(crate) fn lock(m: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn connect(path: &str) -> Result<Connection> {
    let c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    c.pragma_update(None, "foreign_keys", true)?;
    c.pragma_update(None, "cache_size", -16_000)?;
    c.pragma_update(None, "temp_store", "MEMORY")?;
    Ok(c)
}

/// Yang tampil di Foto, Tempat, dan Cari.
pub(crate) const SHOWN: &str = "p.gone = 0 AND p.trashed = 0 AND p.locked = 0 AND p.archived = 0 AND p.bucket_id NOT IN (SELECT bucket_id FROM folder WHERE hidden = 1)";
/// Yang masih ada di HP dan tidak dikunci.
pub(crate) const PRESENT: &str = "p.gone = 0 AND p.trashed = 0 AND p.locked = 0";

#[uniffi::export]
impl PhotoIndex {
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>> {
        let mut c = connect(&path)?;
        let version: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version == 0 {
            let tx = c.transaction()?;
            tx.execute_batch(SCHEMA)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = c.transaction()?;
            tx.execute_batch(SCHEMA_2)?;
            tx.pragma_update(None, "user_version", 2)?;
            tx.commit()?;
        }
        c.execute_batch(crate::sync::SCHEMA)?;
        Ok(Arc::new(Self {
            reader: Mutex::new(connect(&path)?),
            files: Mutex::new(connect(&path)?),
            writer: Mutex::new(c),
        }))
    }

    /// Menambah atau memperbarui foto dari MediaStore. Mengembalikan jumlah yang benar-benar berubah.
    pub fn upsert(&self, items: Vec<MediaItem>) -> Result<u32> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        let mut changed = 0;
        {
            let mut old = tx.prepare_cached(
                "SELECT id, modified, size, trashed, path || name, gone, bucket_id, taken, taken_guess, width, height, taken_set FROM photo WHERE media_id = ?",
            )?;
            // Foto yang sempat hilang lalu muncul lagi dengan nomor baru tetap memakai baris lamanya,
            // sehingga favorit dan albumnya tidak ikut hilang.
            let mut lost = tx.prepare_cached(
                "SELECT id FROM photo WHERE gone = 1 AND path = ? AND name = ? AND size = ?",
            )?;
            let mut insert = tx.prepare_cached(
                "INSERT INTO photo(media_id, name, path, bucket_id, mime, size, width, height, duration_ms, taken, day, month,
                   taken_guess, modified, video, screenshot, trashed, expires)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
            )?;
            let mut update = tx.prepare_cached(
                "UPDATE photo SET media_id=?1, name=?2, path=?3, bucket_id=?4, mime=?5, size=?6, width=?7, height=?8, duration_ms=?9,
                   taken=?10, day=?11, month=?12, taken_guess=?13, modified=?14, video=?15, screenshot=?16, trashed=?17, expires=?18,
                   gone=0, meta_state = CASE WHEN ?20 THEN 0 ELSE meta_state END, hash = CASE WHEN ?20 THEN NULL ELSE hash END WHERE id=?19",
            )?;
            let mut folder = tx.prepare_cached(
                "INSERT INTO folder(bucket_id, name, path) VALUES(?,?,?) ON CONFLICT(bucket_id) DO UPDATE SET name=excluded.name, path=excluded.path
                 WHERE name <> excluded.name OR path <> excluded.path",
            )?;
            for m in &items {
                // Di tempat sampah, Android menamai ulang file. Nama aslinya ada di belakang.
                let name = clean_trash_name(&m.name);
                let known = m.taken_local.filter(|t| *t > 0);
                let guess = known.is_none();
                let taken = known
                    .or_else(|| dates::from_file_name(name))
                    .unwrap_or(m.modified_local);
                type Old = (
                    i64,
                    i64,
                    i64,
                    bool,
                    String,
                    bool,
                    i64,
                    i64,
                    bool,
                    i32,
                    i32,
                    bool,
                );
                let prev: Option<Old> = old
                    .query_row([m.media_id], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                            r.get(8)?,
                            r.get(9)?,
                            r.get(10)?,
                            r.get(11)?,
                        ))
                    })
                    .optional()?;
                // Waktu dari EXIF lebih tepat daripada tebakan.
                let taken = match &prev {
                    Some(p) if p.11 || (guess && !p.8) => p.7,
                    _ => taken,
                };
                if let Some(p) = &prev
                    && (p.1, p.2, p.3, p.5, p.6, p.7, p.9, p.10)
                        == (
                            m.modified_local,
                            m.size,
                            m.trashed,
                            false,
                            m.bucket_id,
                            taken,
                            m.width,
                            m.height,
                        )
                    && p.4.len() == m.path.len() + name.len()
                    && p.4.starts_with(&m.path)
                    && p.4.ends_with(name)
                {
                    continue;
                }
                let guess = guess && prev.as_ref().is_none_or(|p| p.8 && !p.11);
                folder.execute(params![m.bucket_id, m.bucket, m.path])?;
                let day = taken.div_euclid(86_400);
                let month = dates::civil_from_days(day).1;
                let shot = is_screenshot(&m.path, name);
                let row = match &prev {
                    Some(p) => Some((p.0, p.1 != m.modified_local || p.2 != m.size)),
                    None => lost
                        .query_row(params![m.path, name, m.size], |r| Ok((r.get(0)?, false)))
                        .optional()?,
                };
                let video = m.mime.starts_with("video/");
                match row {
                    Some((id, reread)) => update.execute(params![
                        m.media_id,
                        name,
                        m.path,
                        m.bucket_id,
                        m.mime,
                        m.size,
                        m.width,
                        m.height,
                        m.duration_ms,
                        taken,
                        day,
                        month,
                        guess,
                        m.modified_local,
                        video,
                        shot,
                        m.trashed,
                        m.expires,
                        id,
                        reread
                    ])?,
                    None => insert.execute(params![
                        m.media_id,
                        name,
                        m.path,
                        m.bucket_id,
                        m.mime,
                        m.size,
                        m.width,
                        m.height,
                        m.duration_ms,
                        taken,
                        day,
                        month,
                        guess,
                        m.modified_local,
                        video,
                        shot,
                        m.trashed,
                        m.expires
                    ])?,
                };
                changed += 1;
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Menghapus dari indeks semua foto yang nomornya tidak ada lagi di MediaStore.
    /// File di HP tidak disentuh. Foto yang masuk album atau favorit diingat dulu.
    pub fn retain(&self, media_ids: Vec<i64>) -> Result<u32> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        tx.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS seen(id INTEGER PRIMARY KEY); DELETE FROM seen;",
        )?;
        {
            let mut s = tx.prepare_cached("INSERT OR IGNORE INTO seen VALUES(?)")?;
            for id in media_ids {
                s.execute([id])?;
            }
        }
        const MISSING: &str = "gone = 0 AND media_id NOT IN (SELECT id FROM seen)";
        let kept = tx.execute(
            &format!("UPDATE photo SET gone = 1, media_id = NULL WHERE {MISSING} AND (favorite = 1 OR archived = 1 OR locked = 1 OR caption IS NOT NULL
                   OR taken_set = 1 OR place_set = 1 OR id IN (SELECT photo_id FROM album_item))"),
            [],
        )?;
        let dropped = tx.execute(&format!("DELETE FROM photo WHERE {MISSING}"), [])?;
        tx.execute("DELETE FROM folder WHERE hidden = 0 AND bucket_id NOT IN (SELECT bucket_id FROM photo)", [])?;
        tx.commit()?;
        Ok((kept + dropped) as u32)
    }

    /// Foto yang isi filenya belum dibaca, terbaru lebih dulu.
    pub fn pending_meta(&self, limit: u32) -> Result<Vec<PendingMeta>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT id, media_id, mime FROM photo WHERE meta_state = 0 AND gone = 0 AND trashed = 0 ORDER BY taken DESC LIMIT ?",
        )?;
        let v = s.query_map([limit], |r| {
            Ok(PendingMeta {
                id: r.get(0)?,
                media_id: r.get(1)?,
                mime: r.get(2)?,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    pub fn store_meta(&self, rows: Vec<MetaRow>) -> Result<()> {
        // Cari nama tempat sebelum mengunci database.
        let places: Vec<_> = rows
            .iter()
            .map(|r| {
                r.meta
                    .lat
                    .zip(r.meta.lon)
                    .and_then(|(a, b)| geo::lookup(a, b))
            })
            .collect();
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for (r, p) in rows.iter().zip(places) {
            let place_id = place_row(&tx, p)?;
            let m = &r.meta;
            tx.prepare_cached(
                "UPDATE photo SET meta_state=?2, lat=IIF(place_set, lat, ?3), lon=IIF(place_set, lon, ?4), place_id=IIF(place_set, place_id, ?5), camera=?6, lens=?7, iso=?8, f_number=?9, exposure=?10,
                   focal=?11, motion=?12 WHERE id=?1",
            )?
            .execute(params![
                r.id, if r.ok { 1 } else { 2 }, m.lat, m.lon, place_id, m.camera, m.lens, m.iso, m.f_number, m.exposure, m.focal_mm, m.motion
            ])?;
            if let Some(t) = m.taken_local.filter(|t| *t > 0) {
                let day = t.div_euclid(86_400);
                tx.prepare_cached("UPDATE photo SET taken=?2, day=?3, month=?4, taken_guess=0 WHERE id=?1 AND taken_guess=1")?
                    .execute(params![r.id, t, day, dates::civil_from_days(day).1])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Baca ulang semua isi file, misalnya setelah izin lokasi diberikan.
    pub fn reset_meta(&self) -> Result<()> {
        lock(&self.writer).execute("UPDATE photo SET meta_state = 0", [])?;
        Ok(())
    }

    /// Warna rata-rata tiap foto, dipakai sebagai latar sebelum gambarnya siap.
    pub fn store_colors(&self, ids: Vec<i64>, colors: Vec<i32>) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        {
            let mut s = tx.prepare_cached("UPDATE photo SET color = ? WHERE id = ?")?;
            for (id, color) in ids.iter().zip(&colors) {
                s.execute(params![color, id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Daftar foto dalam bentuk kolom, terbaru lebih dulu, urutan byte kecil dulu:
    /// i32 n, lalu n x i64 id, i64 media_id, i32 hari, i32 durasi ms, i32 warna, i32 tempat, f32 lebar/tinggi, u8 tanda.
    pub fn timeline(&self, source: Source) -> Result<Vec<u8>> {
        let c = lock(&self.reader);
        let (sql, args): (String, Vec<Value>) = match source {
            Source::All => (SHOWN.into(), vec![]),
            Source::Favorites => (format!("{PRESENT} AND p.favorite = 1"), vec![]),
            Source::Videos => (format!("{SHOWN} AND p.video = 1"), vec![]),
            Source::Screenshots => (format!("{PRESENT} AND p.screenshot = 1"), vec![]),
            Source::Motion => (format!("{SHOWN} AND p.motion = 1"), vec![]),
            Source::Trash => ("p.gone = 0 AND p.trashed = 1".into(), vec![]),
            Source::Archive => (format!("{PRESENT} AND p.archived = 1"), vec![]),
            Source::Locked => (
                "p.gone = 0 AND p.trashed = 0 AND p.locked = 1".into(),
                vec![],
            ),
            Source::Days { from, to } => {
                (format!("{SHOWN} AND p.day BETWEEN {from} AND {to}"), vec![])
            }
            Source::Smart { rule } => rule.filter(),
            Source::Folder { bucket_id } => (
                format!("{PRESENT} AND p.bucket_id = ?"),
                vec![bucket_id.into()],
            ),
            Source::Album { album_id } if rule_of(&c, album_id)?.is_some() => {
                rule_of(&c, album_id)?.unwrap_or_default().filter()
            }
            Source::Album { album_id } => (
                format!(
                    "{PRESENT} AND p.id IN (SELECT photo_id FROM album_item WHERE album_id = ?)"
                ),
                vec![album_id.into()],
            ),
            Source::Place { place_id } => {
                (format!("{SHOWN} AND p.place_id = ?"), vec![place_id.into()])
            }
            Source::Photos { ids } => {
                let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                (format!("{PRESENT} AND p.id IN ({list})"), vec![])
            }
        };
        pack(&c, &sql, args)
    }

    pub fn photo(&self, id: i64) -> Result<Option<Photo>> {
        let c = lock(&self.reader);
        let p = c
            .prepare_cached(
                "SELECT p.*, f.name AS folder, l.name AS lname, l.region, l.country FROM photo p
                 LEFT JOIN folder f USING(bucket_id) LEFT JOIN place l ON l.id = p.place_id WHERE p.id = ? AND p.gone = 0",
            )?
            .query_row([id], photo_row)
            .optional()?;
        let Some(mut p) = p else { return Ok(None) };
        (p.album_ids, p.albums) = c
            .prepare_cached("SELECT a.id, a.name FROM album a JOIN album_item i ON i.album_id = a.id WHERE i.photo_id = ? ORDER BY a.name")?
            .query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(p))
    }

    /// Dipanggil sangat sering oleh pemuat gambar, jadi sengaja sekecil mungkin.
    pub fn file_ref(&self, id: i64) -> Result<Option<FileRef>> {
        let c = lock(&self.files);
        let r = c
            .prepare_cached(
                "SELECT media_id, video, modified FROM photo WHERE id = ? AND media_id IS NOT NULL",
            )?
            .query_row([id], |r| {
                Ok(FileRef {
                    media_id: r.get(0)?,
                    video: r.get(1)?,
                    modified: r.get(2)?,
                })
            })
            .optional()?;
        Ok(r)
    }

    pub fn set_favorite(&self, ids: Vec<i64>, on: bool) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for id in ids {
            tx.prepare_cached("UPDATE photo SET favorite = ? WHERE id = ?")?
                .execute(params![on, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn counts(&self) -> Result<Counts> {
        let c = lock(&self.reader);
        let mut n = c.query_row(
            &format!(
                "SELECT COUNT(*), TOTAL(video), TOTAL(motion), TOTAL(lat IS NOT NULL) FROM photo p WHERE {SHOWN}"
            ),
            [],
            |r| {
                Ok(Counts {
                    all: r.get(0)?,
                    videos: r.get::<_, f64>(1)? as i64,
                    motion: r.get::<_, f64>(2)? as i64,
                    located: r.get::<_, f64>(3)? as i64,
                    ..Counts::default()
                })
            },
        )?;
        let one = |w: &str| {
            c.query_row(
                &format!("SELECT COUNT(*) FROM photo p WHERE {w}"),
                [],
                |r| r.get::<_, i64>(0),
            )
        };
        n.favorites = one(&format!("{PRESENT} AND p.favorite = 1"))?;
        n.screenshots = one(&format!("{PRESENT} AND p.screenshot = 1"))?;
        n.trash = one("p.gone = 0 AND p.trashed = 1")?;
        n.archived = one(&format!("{PRESENT} AND p.archived = 1"))?;
        n.locked = one("p.gone = 0 AND p.trashed = 0 AND p.locked = 1")?;
        n.meta_pending = one(&format!("{PRESENT} AND p.meta_state = 0"))?;
        let cover = |w: &str| {
            c.query_row(
                &format!("SELECT id FROM photo p WHERE {w} ORDER BY taken DESC, id DESC LIMIT 1"),
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()
        };
        n.cover_favorite = cover(&format!("{PRESENT} AND p.favorite = 1"))?;
        n.cover_video = cover(&format!("{SHOWN} AND p.video = 1"))?;
        n.cover_screenshot = cover(&format!("{PRESENT} AND p.screenshot = 1"))?;
        n.cover_motion = cover(&format!("{SHOWN} AND p.motion = 1"))?;
        Ok(n)
    }

    /// Folder di HP, yang paling baru terisi lebih dulu.
    pub fn folders(&self) -> Result<Vec<Folder>> {
        let c = lock(&self.reader);
        // SQLite mengambil `p.id` dari baris yang sama dengan MAX().
        let mut s = c.prepare_cached(&format!(
            "SELECT f.bucket_id, f.name, f.path, COUNT(*), p.id, f.hidden, MAX(p.taken) FROM photo p JOIN folder f USING(bucket_id)
             WHERE {PRESENT} GROUP BY f.bucket_id ORDER BY MAX(p.taken) DESC"
        ))?;
        let v = s.query_map([], |r| {
            Ok(Folder {
                bucket_id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                count: r.get(3)?,
                cover: r.get(4)?,
                hidden: r.get(5)?,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_folder_hidden(&self, bucket_id: i64, hidden: bool) -> Result<()> {
        lock(&self.writer).execute(
            "UPDATE folder SET hidden = ? WHERE bucket_id = ?",
            params![hidden, bucket_id],
        )?;
        Ok(())
    }

    pub fn albums(&self) -> Result<Vec<Album>> {
        let c = lock(&self.reader);
        let rows: Vec<(i64, String, Option<i64>, Option<String>)> = c
            .prepare_cached(
                "SELECT id, name, cover, rule FROM album ORDER BY created DESC, id DESC",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (id, name, chosen, rule) in rows {
            let rule = rule.map(|r| SmartRule::parse(&r));
            let (filter, args) = match &rule {
                Some(r) => r.filter(),
                None => (
                    format!(
                        "{PRESENT} AND p.id IN (SELECT photo_id FROM album_item WHERE album_id = ?)"
                    ),
                    vec![id.into()],
                ),
            };
            let mut all: Vec<i64> = c
                .prepare_cached(&format!(
                    "SELECT p.id FROM photo p WHERE {filter} ORDER BY p.taken DESC, p.id DESC"
                ))?
                .query_map(params_from_iter(args), |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let count = all.len() as i64;
            let cover = chosen.filter(|c| all.contains(c)).or(all.first().copied());
            all.retain(|i| Some(*i) != cover);
            let more = if all.len() > 1 {
                vec![all[all.len() / 3], all[all.len() * 2 / 3]]
            } else {
                vec![]
            };
            out.push(Album {
                id,
                name,
                count,
                cover,
                more,
                rule,
            });
        }
        Ok(out)
    }

    pub fn create_album(&self, name: String, now: i64) -> Result<i64> {
        let c = lock(&self.writer);
        c.execute(
            "INSERT INTO album(name, created) VALUES(?, ?)",
            params![name.trim(), now],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn rename_album(&self, album_id: i64, name: String) -> Result<()> {
        lock(&self.writer).execute(
            "UPDATE album SET name = ? WHERE id = ?",
            params![name.trim(), album_id],
        )?;
        Ok(())
    }

    /// Hanya menghapus albumnya. Foto di dalamnya tetap ada.
    pub fn delete_album(&self, album_id: i64) -> Result<()> {
        lock(&self.writer).execute("DELETE FROM album WHERE id = ?", [album_id])?;
        Ok(())
    }

    pub fn set_album_cover(&self, album_id: i64, photo_id: i64) -> Result<()> {
        lock(&self.writer).execute(
            "UPDATE album SET cover = ? WHERE id = ?",
            params![photo_id, album_id],
        )?;
        Ok(())
    }

    /// Mengembalikan jumlah foto yang memang baru masuk album.
    pub fn add_to_album(&self, album_id: i64, ids: Vec<i64>, now: i64) -> Result<u32> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        let mut n = 0;
        for id in ids {
            n += tx
                .prepare_cached("INSERT OR IGNORE INTO album_item VALUES(?,?,?)")?
                .execute(params![album_id, id, now])?;
        }
        tx.commit()?;
        Ok(n as u32)
    }

    pub fn remove_from_album(&self, album_id: i64, ids: Vec<i64>) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for id in ids {
            tx.prepare_cached("DELETE FROM album_item WHERE album_id = ? AND photo_id = ?")?
                .execute(params![album_id, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Kota yang punya foto, terbanyak lebih dulu.
    pub fn places(&self) -> Result<Vec<PlaceGroup>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT l.id, l.name, l.region, l.country, COUNT(*) AS n, p.id, AVG(p.lat), AVG(p.lon), MAX(p.taken)
             FROM photo p JOIN place l ON l.id = p.place_id WHERE {SHOWN} GROUP BY l.id ORDER BY n DESC, MAX(p.taken) DESC"
        ))?;
        let v = s.query_map([], |r| {
            Ok(PlaceGroup {
                id: r.get(0)?,
                name: r.get(1)?,
                region: r.get(2)?,
                country: r.get(3)?,
                count: r.get(4)?,
                cover: r.get(5)?,
                lat: r.get(6)?,
                lon: r.get(7)?,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    /// Kumpulan foto di peta untuk semua tingkat zoom. Bentuknya dijelaskan di `cluster::Tree::pack`.
    /// `from` dan `to` membatasi hari pengambilannya.
    pub fn map_tree(&self, from: i32, to: i32) -> Result<Vec<u8>> {
        let points = {
            let c = lock(&self.reader);
            let mut s = c.prepare_cached(&format!(
                "SELECT p.id, p.lat, p.lon FROM photo p WHERE {SHOWN} AND p.lat IS NOT NULL AND p.day BETWEEN {from} AND {to} ORDER BY p.taken DESC, p.id DESC"
            ))?;
            let v = s.query_map([], |r| {
                Ok(cluster::Point {
                    id: r.get(0)?,
                    lat: r.get(1)?,
                    lon: r.get(2)?,
                })
            })?;
            v.collect::<rusqlite::Result<Vec<_>>>()?
        };
        Ok(cluster::build(&points).pack())
    }

    /// `today` adalah hari lokal, dihitung dari 1970-01-01.
    pub fn search(&self, query: String, today: i64) -> Result<SearchResult> {
        let c = lock(&self.reader);
        let terms = search::parse(&query, today, &names(&c)?);
        if terms.is_empty() {
            return Ok(SearchResult {
                chips: vec![],
                photos: pack_rows(vec![]),
            });
        }
        let mut sql = SHOWN.to_string();
        let mut args: Vec<Value> = vec![];
        let join = |v: &[i64]| v.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        // Dua tempat atau dua tanggal berarti salah satunya, selain itu semuanya harus cocok.
        let mut days = vec![];
        let mut places = vec![];
        let mut kinds = vec![];
        for (t, _) in &terms {
            match t {
                Term::Days(a, b) => days.push(format!("p.day BETWEEN {a} AND {b}")),
                Term::Month(m) => days.push(format!("p.month = {m}")),
                Term::Places(v) => places.push(format!("p.place_id IN ({})", join(v))),
                Term::Video => kinds.push("p.video = 1".to_string()),
                Term::Photo => kinds.push("p.video = 0".to_string()),
                Term::Screenshot => kinds.push("p.screenshot = 1".to_string()),
                Term::Motion => kinds.push("p.motion = 1".to_string()),
                Term::Favorite => sql += " AND p.favorite = 1",
                Term::Album(a) => match rule_of(&c, *a)? {
                    Some(r) => {
                        let (f, v) = r.filter();
                        sql += &format!(" AND {f}");
                        args.extend(v);
                    }
                    None => {
                        sql += &format!(
                            " AND p.id IN (SELECT photo_id FROM album_item WHERE album_id = {a})"
                        )
                    }
                },
                Term::Folder(f) => sql += &format!(" AND p.bucket_id = {f}"),
                Term::Text(w) => {
                    sql += " AND (p.name LIKE ? ESCAPE '\\' OR p.path LIKE ? ESCAPE '\\' OR p.camera LIKE ? ESCAPE '\\' OR p.caption LIKE ? ESCAPE '\\')";
                    let like = format!(
                        "%{}%",
                        w.replace('\\', "\\\\")
                            .replace('%', "\\%")
                            .replace('_', "\\_")
                    );
                    args.extend([
                        like.clone().into(),
                        like.clone().into(),
                        like.clone().into(),
                        like.into(),
                    ]);
                }
            }
        }
        // "agustus 2022 bandung": bulan tanpa tahun digabung dengan rentang tahun yang disebut.
        let months: Vec<_> = days
            .iter()
            .filter(|d| d.starts_with("p.month"))
            .cloned()
            .collect();
        let spans: Vec<_> = days
            .iter()
            .filter(|d| !d.starts_with("p.month"))
            .cloned()
            .collect();
        for group in [months, spans, places, kinds] {
            if !group.is_empty() {
                sql += &format!(" AND ({})", group.join(" OR "));
            }
        }
        Ok(SearchResult {
            photos: pack(&c, &sql, args)?,
            chips: terms.into_iter().map(|t| t.1).collect(),
        })
    }

    /// Bahan layar Cari sebelum mengetik: tempat dan tahun yang paling banyak fotonya.
    pub fn suggestions(&self) -> Result<Vec<Suggestion>> {
        let mut out: Vec<Suggestion> = self
            .places()?
            .into_iter()
            .take(8)
            .map(|p| Suggestion {
                label: p.name.clone(),
                query: p.name,
                cover: p.cover,
                count: p.count,
            })
            .collect();
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT CAST(strftime('%Y', p.taken, 'unixepoch') AS TEXT) AS y, COUNT(*), p.id, MAX(p.taken) FROM photo p WHERE {SHOWN} GROUP BY y ORDER BY y DESC LIMIT 12"
        ))?;
        let years = s.query_map([], |r| {
            let y: String = r.get(0)?;
            Ok(Suggestion {
                label: y.clone(),
                query: y,
                count: r.get(1)?,
                cover: r.get(2)?,
            })
        })?;
        for y in years {
            out.push(y?);
        }
        Ok(out)
    }

    pub fn setting(&self, key: String) -> Result<Option<String>> {
        let c = lock(&self.reader);
        Ok(
            c.query_row("SELECT value FROM setting WHERE key = ?", [key], |r| {
                r.get(0)
            })
            .optional()?,
        )
    }

    pub fn set_setting(&self, key: String, value: String) -> Result<()> {
        lock(&self.writer).execute(
            "INSERT INTO setting VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

pub(crate) fn place_row(c: &Connection, p: Option<geo::Place>) -> Result<Option<i64>> {
    let Some(p) = p else { return Ok(None) };
    c.prepare_cached("INSERT OR IGNORE INTO place(key,name,region,country,country_en,lat,lon) VALUES(?,?,?,?,?,?,?)")?
        .execute(params![p.key, p.name, p.region, p.country, p.country_en, p.lat, p.lon])?;
    Ok(Some(
        c.prepare_cached("SELECT id FROM place WHERE key = ?")?
            .query_row([p.key], |r| r.get(0))?,
    ))
}

fn rule_of(c: &Connection, album_id: i64) -> Result<Option<SmartRule>> {
    let r: Option<Option<String>> = c
        .prepare_cached("SELECT rule FROM album WHERE id = ?")?
        .query_row([album_id], |r| r.get(0))
        .optional()?;
    Ok(r.flatten().map(|r| SmartRule::parse(&r)))
}

/// Nama buatan Android, Windows, dan macOS, dalam bahasa Inggris atau Indonesia.
fn is_screenshot(path: &str, name: &str) -> bool {
    let (path, name) = (path.to_lowercase(), name.to_lowercase());
    path.contains("screenshot")
        || [
            "screenshot",
            "screen shot",
            "tangkapan layar",
            "cuplikan layar",
        ]
        .iter()
        .any(|p| name.starts_with(p))
}

/// `.trashed-1700000000-IMG_1.jpg` menjadi `IMG_1.jpg`.
fn clean_trash_name(name: &str) -> &str {
    name.strip_prefix(".trashed-")
        .and_then(|r| r.split_once('-'))
        .map_or(name, |r| r.1)
}

struct Packed {
    id: i64,
    media_id: i64,
    day: i32,
    duration: i32,
    color: i32,
    place: i32,
    ratio: f32,
    flags: u8,
}

fn pack(c: &Connection, filter: &str, args: Vec<Value>) -> Result<Vec<u8>> {
    let waiting = crate::sync::waiting(c)?;
    let mut s = c.prepare(&format!(
        "SELECT p.id, p.media_id, p.day, p.duration_ms, p.color, p.width, p.height, p.video, p.favorite, p.motion, p.mime = 'image/gif', p.place_id, {waiting}
         FROM photo p WHERE {filter} ORDER BY p.taken DESC, p.id DESC"
    ))?;
    let rows = s.query_map(params_from_iter(args), |r| {
        let (w, h): (i32, i32) = (r.get(5)?, r.get(6)?);
        let flag = |i, f: u8| r.get::<_, bool>(i).map(|b| if b { f } else { 0 });
        Ok(Packed {
            id: r.get(0)?,
            media_id: r.get(1)?,
            day: r.get(2)?,
            duration: r.get::<_, i64>(3)?.min(i32::MAX.into()) as i32,
            color: r.get::<_, i64>(4)? as i32,
            place: r.get::<_, Option<i32>>(11)?.unwrap_or(0),
            ratio: if w > 0 && h > 0 {
                w as f32 / h as f32
            } else {
                1.0
            },
            flags: flag(7, FLAG_VIDEO)?
                | flag(8, FLAG_FAVORITE)?
                | flag(9, FLAG_MOTION)?
                | flag(10, FLAG_GIF)?
                | flag(12, FLAG_WAITING)?,
        })
    })?;
    Ok(pack_rows(rows.collect::<rusqlite::Result<_>>()?))
}

fn pack_rows(v: Vec<Packed>) -> Vec<u8> {
    let mut b = Vec::with_capacity(4 + v.len() * 37);
    b.extend((v.len() as i32).to_le_bytes());
    v.iter().for_each(|p| b.extend(p.id.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.media_id.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.day.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.duration.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.color.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.place.to_le_bytes()));
    v.iter().for_each(|p| b.extend(p.ratio.to_le_bytes()));
    b.extend(v.iter().map(|p| p.flags));
    b
}

fn photo_row(r: &Row) -> rusqlite::Result<Photo> {
    Ok(Photo {
        id: r.get("id")?,
        media_id: r.get("media_id")?,
        name: r.get("name")?,
        path: r.get("path")?,
        folder: r.get::<_, Option<String>>("folder")?.unwrap_or_default(),
        mime: r.get("mime")?,
        size: r.get("size")?,
        width: r.get("width")?,
        height: r.get("height")?,
        duration_ms: r.get("duration_ms")?,
        taken_local: r.get("taken")?,
        video: r.get("video")?,
        favorite: r.get("favorite")?,
        motion: r.get("motion")?,
        trashed: r.get("trashed")?,
        expires: r.get("expires")?,
        lat: r.get("lat")?,
        lon: r.get("lon")?,
        place: r.get("lname")?,
        region: r.get("region")?,
        country: r.get("country")?,
        camera: r.get("camera")?,
        lens: r.get("lens")?,
        iso: r.get("iso")?,
        f_number: r.get::<_, Option<f64>>("f_number")?.map(|v| v as f32),
        exposure: r.get("exposure")?,
        focal_mm: r.get::<_, Option<f64>>("focal")?.map(|v| v as f32),
        albums: vec![],
        album_ids: vec![],
        archived: r.get("archived")?,
        locked: r.get("locked")?,
        caption: r.get("caption")?,
    })
}

fn names(c: &Connection) -> Result<Names> {
    let mut by: HashMap<String, (String, Vec<i64>)> = HashMap::new();
    let mut add = |label: &str, shown: &str, id: i64| {
        let k = fold(label);
        if !k.is_empty() {
            let e = by.entry(k).or_insert_with(|| (shown.to_string(), vec![]));
            if !e.1.contains(&id) {
                e.1.push(id);
            }
        }
    };
    let mut s = c.prepare_cached("SELECT id, name, region, country, country_en FROM place WHERE id IN (SELECT place_id FROM photo)")?;
    let mut rows = s.query([])?;
    while let Some(r) = rows.next()? {
        let (id, n, g, k, e): (i64, String, String, String, String) =
            (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        add(&n, &n, id);
        add(&g, &g, id);
        add(&k, &k, id);
        add(&e, &k, id);
        // "Jogja" dan "Jakarta" lebih sering diketik daripada nama resminya.
        match n.as_str() {
            "Yogyakarta" => ["jogja", "yogya", "jogjakarta"]
                .iter()
                .for_each(|a| add(a, &n, id)),
            "Jakarta" => add("jkt", &n, id),
            _ => {}
        }
    }
    let mut places: Vec<_> = by.into_iter().map(|(k, (l, v))| (k, l, v)).collect();
    places.sort();
    let list = |sql: &str| -> Result<Vec<(String, String, i64)>> {
        let mut s = c.prepare_cached(sql)?;
        let v = s.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let v: Vec<_> = v.collect::<rusqlite::Result<_>>()?;
        Ok(v.into_iter().map(|(id, n)| (fold(&n), n, id)).collect())
    };
    Ok(Names {
        places,
        albums: list("SELECT id, name FROM album")?,
        folders: list("SELECT bucket_id, name FROM folder WHERE hidden = 0")?,
    })
}
