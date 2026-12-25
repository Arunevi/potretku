//! Data layanan: perangkat, file yang dikenal, foto, dan catatan perubahan.

use std::path::Path;

use potretku_sync::wire::{Change, ChangeIn, ChangePage, Device, DeviceKind, NasFile, NasPhoto, PhotoPage, UploadStart};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::files::{Stamp, hex};

pub type Result<T> = rusqlite::Result<T>;

const SCHEMA: &str = "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE device(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, kind TEXT NOT NULL, owner INTEGER NOT NULL DEFAULT 0,
  key_hash BLOB NOT NULL UNIQUE, added INTEGER NOT NULL, seen INTEGER NOT NULL);
CREATE TABLE code(code TEXT PRIMARY KEY, expires INTEGER) WITHOUT ROWID;
CREATE TABLE file(id INTEGER PRIMARY KEY, root TEXT NOT NULL, path TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  sha BLOB, failed INTEGER NOT NULL DEFAULT 0, pass INTEGER NOT NULL DEFAULT 0, UNIQUE(root, path));
CREATE INDEX file_sha ON file(sha) WHERE sha IS NOT NULL;
CREATE INDEX file_todo ON file(size) WHERE sha IS NULL;
CREATE TABLE photo(sha BLOB PRIMARY KEY, seq INTEGER NOT NULL UNIQUE, owner INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL,
  name TEXT NOT NULL, mime TEXT NOT NULL, taken INTEGER NOT NULL, taken_guess INTEGER NOT NULL, modified INTEGER NOT NULL, added INTEGER NOT NULL,
  width INTEGER, height INTEGER, duration_ms INTEGER, lat REAL, lon REAL, camera TEXT, lens TEXT, iso INTEGER, f_number REAL,
  exposure TEXT, focal_mm REAL, motion INTEGER NOT NULL DEFAULT 0, small INTEGER NOT NULL DEFAULT 0, medium INTEGER NOT NULL DEFAULT 0,
  gone INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE TABLE upload(sha BLOB PRIMARY KEY, start TEXT NOT NULL, device INTEGER NOT NULL, touched INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE change(kind TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL, device INTEGER NOT NULL,
  seq INTEGER NOT NULL UNIQUE, PRIMARY KEY(kind, key)) WITHOUT ROWID;
";

/// Dibuat terpisah dari `SCHEMA`, supaya data dari versi sebelumnya ikut mendapatkannya.
const TRASH: &str = "CREATE TABLE IF NOT EXISTS trash(sha BLOB PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;";

pub fn open(path: &Path) -> Result<Connection> {
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    // Catatan "sudah aman" tidak boleh hilang saat listrik mati.
    c.pragma_update(None, "synchronous", "FULL")?;
    let version: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version == 0 {
        let tx = c.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }
    c.execute_batch(TRASH)?;
    Ok(c)
}

pub fn meta(c: &Connection, key: &str) -> Result<Option<String>> {
    c.query_row("SELECT value FROM meta WHERE key = ?", [key], |r| r.get(0)).optional()
}

pub fn set_meta(c: &Connection, key: &str, value: &str) -> Result<()> {
    c.execute("INSERT INTO meta VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [key, value])?;
    Ok(())
}

// --- Perangkat ---

fn kind_name(k: DeviceKind) -> &'static str {
    match k {
        DeviceKind::Phone => "phone",
        DeviceKind::Computer => "computer",
        DeviceKind::Other => "other",
    }
}

pub fn device_count(c: &Connection) -> Result<i64> {
    c.query_row("SELECT COUNT(*) FROM device", [], |r| r.get(0))
}

pub fn add_device(c: &Connection, name: &str, kind: DeviceKind, key_hash: &[u8], now: i64) -> Result<i64> {
    c.execute(
        "INSERT INTO device(name, kind, key_hash, added, seen) VALUES(?,?,?,?,?)",
        params![name, kind_name(kind), key_hash, now, now],
    )?;
    Ok(c.last_insert_rowid())
}

pub fn device_by_key(c: &Connection, key_hash: &[u8], now: i64) -> Result<Option<i64>> {
    let d: Option<(i64, i64)> =
        c.prepare_cached("SELECT id, seen FROM device WHERE key_hash = ?")?.query_row([key_hash], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let Some((id, seen)) = d
        && now - seen > 60
    {
        c.execute("UPDATE device SET seen = ? WHERE id = ?", [now, id])?;
    }
    Ok(d.map(|d| d.0))
}

pub fn devices(c: &Connection, this: i64) -> Result<Vec<Device>> {
    c.prepare_cached("SELECT id, name, kind, owner, added, seen FROM device ORDER BY added, id")?
        .query_map([], |r| {
            Ok(Device {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: match r.get::<_, String>(2)?.as_str() {
                    "phone" => DeviceKind::Phone,
                    "computer" => DeviceKind::Computer,
                    _ => DeviceKind::Other,
                },
                owner: r.get(3)?,
                added: r.get(4)?,
                seen: r.get(5)?,
                this: r.get::<_, i64>(0)? == this,
            })
        })?
        .collect()
}

pub fn remove_device(c: &Connection, id: i64) -> Result<bool> {
    Ok(c.execute("DELETE FROM device WHERE id = ?", [id])? > 0)
}

pub fn add_code(c: &Connection, code: &str, expires: Option<i64>) -> Result<()> {
    c.execute("INSERT OR REPLACE INTO code VALUES(?,?)", params![code, expires])?;
    Ok(())
}

/// Benar kalau kodenya ada dan masih berlaku. Setelah itu kodenya tidak bisa dipakai lagi.
pub fn use_code(c: &Connection, code: &str, now: i64) -> Result<bool> {
    c.execute("DELETE FROM code WHERE expires < ?", [now])?;
    Ok(c.execute("DELETE FROM code WHERE code = ?", [code])? > 0)
}

pub fn clear_codes(c: &Connection) -> Result<()> {
    c.execute("DELETE FROM code", [])?;
    Ok(())
}

// --- File ---

#[derive(Debug, Clone)]
pub struct FileRow {
    pub id: i64,
    pub root: String,
    pub path: String,
    pub stamp: Stamp,
}

fn file_row(r: &Row) -> Result<FileRow> {
    Ok(FileRow {
        id: r.get(0)?,
        root: r.get(1)?,
        path: r.get(2)?,
        stamp: Stamp { size: r.get::<_, i64>(3)? as u64, mtime_ns: r.get(4)? },
    })
}

const FILE: &str = "SELECT id, root, path, size, mtime FROM file";

pub fn files_of(c: &Connection, sha: &[u8]) -> Result<Vec<FileRow>> {
    c.prepare_cached(&format!("{FILE} WHERE sha = ? ORDER BY root <> 'new', id"))?.query_map([sha], file_row)?.collect()
}

/// File berukuran sama yang SHA-256-nya belum dihitung.
pub fn unhashed_of_size(c: &Connection, size: u64) -> Result<Vec<FileRow>> {
    c.prepare_cached(&format!("{FILE} WHERE sha IS NULL AND size = ? AND failed < 3"))?.query_map([size as i64], file_row)?.collect()
}

/// Yang terbaru lebih dulu.
pub fn next_unhashed(c: &Connection) -> Result<Option<FileRow>> {
    c.prepare_cached(&format!("{FILE} WHERE sha IS NULL AND failed < 3 ORDER BY failed, mtime DESC LIMIT 1"))?.query_row([], file_row).optional()
}

/// Mencatat hasil pendataan. File yang berubah harus dihitung ulang.
pub fn see_files(c: &mut Connection, root: &str, pass: i64, batch: &[(String, Stamp)]) -> Result<()> {
    let tx = c.transaction()?;
    {
        let mut s = tx.prepare_cached(
            "INSERT INTO file(root, path, size, mtime, pass) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(root, path) DO UPDATE SET
               sha = IIF(size = excluded.size AND mtime = excluded.mtime, sha, NULL),
               failed = IIF(size = excluded.size AND mtime = excluded.mtime, failed, 0),
               size = excluded.size, mtime = excluded.mtime, pass = excluded.pass",
        )?;
        for (path, st) in batch {
            s.execute(params![root, path, st.size as i64, st.mtime_ns, pass])?;
        }
    }
    tx.commit()
}

/// Melupakan file yang tidak terlihat lagi pada pendataan `pass`. Hanya catatannya, bukan file.
pub fn forget_unseen(c: &Connection, root: &str, pass: i64) -> Result<usize> {
    c.execute("DELETE FROM file WHERE root = ? AND pass < ?", params![root, pass])
}

pub fn known_in(c: &Connection, root: &str) -> Result<i64> {
    c.query_row("SELECT COUNT(*) FROM file WHERE root = ?", [root], |r| r.get(0))
}

pub fn forget_file(c: &Connection, id: i64) -> Result<()> {
    c.execute("DELETE FROM file WHERE id = ?", [id])?;
    Ok(())
}

pub fn fail_file(c: &Connection, id: i64) -> Result<()> {
    c.execute("UPDATE file SET failed = failed + 1 WHERE id = ?", [id])?;
    Ok(())
}

/// Mengisi SHA-256 kalau file itu belum berubah sejak didata.
pub fn set_sha(c: &Connection, f: &FileRow, sha: &[u8]) -> Result<bool> {
    let n = c.execute(
        "UPDATE file SET sha = ?, failed = 0 WHERE id = ? AND size = ? AND mtime = ?",
        params![sha, f.id, f.stamp.size as i64, f.stamp.mtime_ns],
    )?;
    Ok(n > 0)
}

/// Mendaftarkan nama untuk foto baru sebelum filenya dipindah ke sana. Salah kalau nama itu sudah terpakai.
pub fn claim(c: &Connection, path: &str, st: Stamp, sha: &[u8], pass: i64) -> Result<bool> {
    let n = c.execute(
        "INSERT OR IGNORE INTO file(root, path, size, mtime, sha, pass) VALUES('new',?,?,?,?,?)",
        params![path, st.size as i64, st.mtime_ns, sha, pass],
    )?;
    Ok(n > 0)
}

pub fn unclaim(c: &Connection, path: &str) -> Result<()> {
    c.execute("DELETE FROM file WHERE root = 'new' AND path = ?", [path])?;
    Ok(())
}

pub fn scan_counts(c: &Connection) -> Result<(u64, u64)> {
    c.query_row("SELECT COUNT(sha), COUNT(*) FROM file", [], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)))
}

// --- Foto ---

pub fn has_photo(c: &Connection, sha: &[u8]) -> Result<bool> {
    c.prepare_cached("SELECT 1 FROM photo WHERE sha = ?")?.exists([sha])
}

const NEXT_SEQ: &str = "(SELECT COALESCE(MAX(seq), 0) + 1 FROM photo)";

/// Menambah foto, atau memunculkannya lagi kalau pernah hilang.
pub fn put_photo(c: &Connection, sha: &[u8], p: &NasPhoto) -> Result<()> {
    c.prepare_cached(&format!(
        "INSERT INTO photo(sha, seq, owner, size, name, mime, taken, taken_guess, modified, added, width, height, duration_ms, lat, lon,
           camera, lens, iso, f_number, exposure, focal_mm, motion)
         VALUES(?1,{NEXT_SEQ},?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)
         ON CONFLICT(sha) DO UPDATE SET seq = {NEXT_SEQ}, gone = 0"
    ))?
    .execute(params![
        sha, p.owner, p.size as i64, p.name, p.mime, p.taken, p.taken_guess, p.modified, p.added, p.width, p.height,
        p.duration_ms.map(|d| d as i64), p.lat, p.lon, p.camera, p.lens, p.iso, p.f_number, p.exposure, p.focal_mm, p.motion
    ])?;
    Ok(())
}

/// Menandai foto yang semua filenya hilang, dan yang filenya kembali. Mengembalikan jumlah yang baru hilang.
pub fn settle_gone(c: &mut Connection) -> Result<usize> {
    let tx: Transaction = c.transaction()?;
    let mut lost = 0;
    for (gone, sql) in [
        (true, "SELECT sha FROM photo p WHERE gone = 0 AND NOT EXISTS(SELECT 1 FROM file f WHERE f.sha = p.sha)"),
        (false, "SELECT sha FROM photo p WHERE gone = 1 AND EXISTS(SELECT 1 FROM file f WHERE f.sha = p.sha)"),
    ] {
        let list: Vec<Vec<u8>> = tx.prepare(sql)?.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
        for sha in &list {
            tx.prepare_cached(&format!("UPDATE photo SET gone = ?, seq = {NEXT_SEQ} WHERE sha = ?"))?.execute(params![gone, sha])?;
        }
        if gone {
            lost = list.len();
        }
    }
    tx.commit()?;
    Ok(lost)
}

/// Menandai satu foto hilang, kalau memang tidak ada lagi filenya yang tercatat.
pub fn mark_gone(c: &Connection, sha: &[u8]) -> Result<()> {
    c.prepare_cached(&format!(
        "UPDATE photo SET gone = 1, seq = {NEXT_SEQ} WHERE sha = ?1 AND gone = 0 AND NOT EXISTS(SELECT 1 FROM file WHERE sha = ?1)"
    ))?
    .execute([sha])?;
    Ok(())
}

fn photo_row(r: &Row) -> Result<(Vec<u8>, NasPhoto)> {
    let sha: Vec<u8> = r.get("sha")?;
    let mut thumbs = vec![];
    for t in ["small", "medium"] {
        if r.get::<_, bool>(t)? {
            thumbs.push(t.to_string());
        }
    }
    let p = NasPhoto {
        seq: r.get("seq")?,
        sha256: hex(&sha),
        owner: r.get("owner")?,
        size: r.get::<_, i64>("size")? as u64,
        name: r.get("name")?,
        mime: r.get("mime")?,
        taken: r.get("taken")?,
        taken_guess: r.get("taken_guess")?,
        modified: r.get("modified")?,
        added: r.get("added")?,
        width: r.get("width")?,
        height: r.get("height")?,
        duration_ms: r.get::<_, Option<i64>>("duration_ms")?.map(|d| d as u64),
        lat: r.get("lat")?,
        lon: r.get("lon")?,
        camera: r.get("camera")?,
        lens: r.get("lens")?,
        iso: r.get("iso")?,
        f_number: r.get("f_number")?,
        exposure: r.get("exposure")?,
        focal_mm: r.get("focal_mm")?,
        motion: r.get("motion")?,
        files: vec![],
        thumbs,
        gone: r.get("gone")?,
    };
    Ok((sha, p))
}

fn with_files(c: &Connection, (sha, mut p): (Vec<u8>, NasPhoto)) -> Result<NasPhoto> {
    p.files = files_of(c, &sha)?.into_iter().map(|f| NasFile { root: f.root, path: f.path }).collect();
    Ok(p)
}

pub fn photo(c: &Connection, sha: &[u8]) -> Result<Option<NasPhoto>> {
    let p = c.prepare_cached("SELECT * FROM photo WHERE sha = ?")?.query_row([sha], photo_row).optional()?;
    p.map(|p| with_files(c, p)).transpose()
}

pub fn photos(c: &Connection, after: i64, limit: u32) -> Result<PhotoPage> {
    let mut v: Vec<_> = c
        .prepare_cached("SELECT * FROM photo WHERE seq > ? ORDER BY seq LIMIT ?")?
        .query_map(params![after, limit + 1], photo_row)?
        .collect::<Result<_>>()?;
    let more = v.len() > limit as usize;
    v.truncate(limit as usize);
    let next = v.last().map_or(after, |p| p.1.seq);
    Ok(PhotoPage { photos: v.into_iter().map(|p| with_files(c, p)).collect::<Result<_>>()?, next, more })
}

pub fn photo_totals(c: &Connection) -> Result<(u64, u64)> {
    c.query_row("SELECT COUNT(*), COALESCE(SUM(size), 0) FROM photo WHERE gone = 0", [], |r| {
        Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64))
    })
}

/// `column` hanya `small` atau `medium`.
pub fn set_thumb(c: &Connection, sha: &[u8], column: &str) -> Result<()> {
    c.execute(&format!("UPDATE photo SET {column} = 1, seq = {NEXT_SEQ} WHERE sha = ? AND {column} = 0"), [sha])?;
    Ok(())
}

// --- Tempat sampah ---

pub fn put_trash(c: &Connection, sha: &[u8], at: i64) -> Result<()> {
    c.execute("INSERT INTO trash VALUES(?,?) ON CONFLICT(sha) DO UPDATE SET at = excluded.at", params![sha, at])?;
    Ok(())
}

/// Mencatat isi tempat sampah yang belum tercatat, misalnya karena data layanan dibuat ulang.
pub fn find_trash(c: &Connection, sha: &[u8], at: i64) -> Result<()> {
    c.execute("INSERT OR IGNORE INTO trash VALUES(?,?)", params![sha, at])?;
    Ok(())
}

pub fn drop_trash(c: &Connection, sha: &[u8]) -> Result<()> {
    c.execute("DELETE FROM trash WHERE sha = ?", [sha])?;
    Ok(())
}

pub fn in_trash(c: &Connection, sha: &[u8]) -> Result<bool> {
    c.prepare_cached("SELECT 1 FROM trash WHERE sha = ?")?.exists([sha])
}

/// Yang terakhir dibuang lebih dulu.
pub fn trash(c: &Connection) -> Result<Vec<([u8; 32], i64)>> {
    c.prepare_cached("SELECT sha, at FROM trash ORDER BY at DESC, sha")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}

pub fn drop_thumbs(c: &Connection, sha: &[u8]) -> Result<()> {
    c.execute("UPDATE photo SET small = 0, medium = 0 WHERE sha = ?", [sha])?;
    Ok(())
}

// --- Kiriman ---

pub fn put_upload(c: &Connection, sha: &[u8], start: &UploadStart, device: i64, now: i64) -> Result<()> {
    let json = serde_json::to_string(start).unwrap_or_default();
    c.execute("INSERT OR REPLACE INTO upload VALUES(?,?,?,?)", params![sha, json, device, now])?;
    Ok(())
}

pub fn upload(c: &Connection, sha: &[u8]) -> Result<Option<UploadStart>> {
    let j: Option<String> = c.prepare_cached("SELECT start FROM upload WHERE sha = ?")?.query_row([sha], |r| r.get(0)).optional()?;
    Ok(j.and_then(|j| serde_json::from_str(&j).ok()))
}

pub fn drop_upload(c: &Connection, sha: &[u8]) -> Result<()> {
    c.execute("DELETE FROM upload WHERE sha = ?", [sha])?;
    Ok(())
}

pub fn old_uploads(c: &Connection, before: i64) -> Result<Vec<Vec<u8>>> {
    c.prepare("SELECT sha FROM upload WHERE touched < ?")?.query_map([before], |r| r.get(0))?.collect()
}

pub fn touch_upload(c: &Connection, sha: &[u8], now: i64) -> Result<()> {
    c.prepare_cached("UPDATE upload SET touched = ? WHERE sha = ? AND touched < ? - 60")?.execute(params![now, sha, now])?;
    Ok(())
}

// --- Catatan perubahan ---

pub fn apply_changes(c: &mut Connection, device: i64, list: &[ChangeIn], now_ms: i64) -> Result<i64> {
    let tx = c.transaction()?;
    for x in list {
        // Jam perangkat yang terlalu maju tidak boleh menang selamanya.
        let at = x.at.min(now_ms);
        tx.prepare_cached(
            "INSERT INTO change(kind, key, value, at, device, seq) VALUES(?1,?2,?3,?4,?5,(SELECT COALESCE(MAX(seq),0)+1 FROM change))
             ON CONFLICT(kind, key) DO UPDATE SET value = excluded.value, at = excluded.at, device = excluded.device,
               seq = IIF(excluded.value = value, seq, excluded.seq)
             WHERE excluded.at >= at",
        )?
        .execute(params![x.kind, x.key, x.value.to_string(), at, device])?;
    }
    let next = tx.query_row("SELECT COALESCE(MAX(seq),0) FROM change", [], |r| r.get(0))?;
    tx.commit()?;
    Ok(next)
}

pub fn changes(c: &Connection, after: i64, limit: u32) -> Result<ChangePage> {
    let mut v: Vec<Change> = c
        .prepare_cached("SELECT seq, device, kind, key, value, at FROM change WHERE seq > ? ORDER BY seq LIMIT ?")?
        .query_map(params![after, limit + 1], |r| {
            Ok(Change {
                seq: r.get(0)?,
                device_id: r.get(1)?,
                change: ChangeIn {
                    kind: r.get(2)?,
                    key: r.get(3)?,
                    value: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                    at: r.get(5)?,
                },
            })
        })?
        .collect::<Result<_>>()?;
    let more = v.len() > limit as usize;
    v.truncate(limit as usize);
    Ok(ChangePage { next: v.last().map_or(after, |c| c.seq), changes: v, more })
}
