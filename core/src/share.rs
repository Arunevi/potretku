//! Favorit, album, keterangan, tanggal, dan lokasi yang sama di semua perangkat, lewat catatan perubahan di NAS.
//!
//! `share_note` menyimpan keadaan yang terakhir disepakati. Yang di indeks berbeda dari situ berarti baru diubah
//! di perangkat ini. Foto dikenali dari SHA-256-nya di `sync_item`.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use potretku_sync::client::Nas;
use potretku_sync::wire::ChangeIn;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};

use crate::extra::Spot;
use crate::library::lock;
use crate::sync::FRESH;
use crate::{PhotoIndex, Result, SyncError, share_people};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS share_note(kind TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL,
  sent INTEGER NOT NULL, PRIMARY KEY(kind, key)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS share_unsent ON share_note(kind, key) WHERE sent = 0;
CREATE TABLE IF NOT EXISTS share_photo(photo_id INTEGER PRIMARY KEY REFERENCES photo(id) ON DELETE CASCADE, sha TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS share_album(album_id INTEGER PRIMARY KEY, uid TEXT NOT NULL UNIQUE);
";

const CURSOR: &str = "bagi.sampai";
/// Ada wajah yang menunggu dikelompokkan ulang.
const LOOSE: &str = "bagi.kelompok";
const PHOTO_KINDS: [&str; 5] = ["favorite", "archived", "caption", "taken", "spot"];

/// Yang sudah diketahui tentang satu file, untuk aplikasi yang menghitung SHA-256-nya sendiri.
#[derive(Debug, Clone)]
pub struct KnownFile {
    pub photo_id: i64,
    pub sha256: String,
    /// Letaknya di NAS, kalau ada di sana.
    pub path: Option<String>,
}

pub(crate) type Key = (String, String);
pub(crate) type Notes = HashMap<Key, (Value, i64)>;

pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

pub(crate) fn key(kind: &str, k: impl Into<String>) -> Key {
    (kind.into(), k.into())
}

/// Lokasi melewati teks JSON, jadi selisih yang sangat kecil dianggap sama.
fn same(a: &Value, b: &Value) -> bool {
    a == b
        || ["lat", "lon"].iter().all(|k| match (a[k].as_f64(), b[k].as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-7,
            _ => false,
        })
}

pub(crate) struct Local {
    pub id: i64,
    pub sha: String,
    joined: bool,
    values: [Value; 5],
}

fn photos(c: &Connection) -> Result<Vec<Local>> {
    let mut s = c.prepare_cached(&format!(
        "SELECT p.id, s.sha, EXISTS(SELECT 1 FROM share_photo h WHERE h.photo_id = p.id AND h.sha = s.sha),
           p.favorite, p.archived, p.caption, IIF(p.taken_set, p.taken, NULL), p.place_set, p.lat, p.lon
         FROM photo p JOIN sync_item s ON {FRESH} WHERE p.gone = 0 AND p.locked = 0 AND s.sha IS NOT NULL ORDER BY p.id"
    ))?;
    let v = s.query_map([], |r| {
        let on = |b: bool| if b { Value::Bool(true) } else { Value::Null };
        let spot = match (r.get(7)?, r.get::<_, Option<f64>>(8)?, r.get::<_, Option<f64>>(9)?) {
            (false, ..) => Value::Null,
            (true, Some(lat), Some(lon)) => json!({"lat": lat, "lon": lon}),
            _ => Value::Bool(false),
        };
        Ok(Local {
            id: r.get(0)?,
            sha: r.get(1)?,
            joined: r.get(2)?,
            values: [on(r.get(3)?), on(r.get(4)?), r.get::<_, Option<String>>(5)?.into(), r.get::<_, Option<i64>>(6)?.into(), spot],
        })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

fn notes(c: &Connection) -> Result<Notes> {
    let mut s = c.prepare_cached("SELECT kind, key, value, at FROM share_note")?;
    let v = s.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), (r.get::<_, String>(2)?, r.get(3)?))))?;
    let mut out = Notes::new();
    for r in v {
        let (k, (value, at)) = r?;
        out.insert(k, (serde_json::from_str(&value).unwrap_or(Value::Null), at));
    }
    Ok(out)
}

pub(crate) fn write(tx: &Transaction, k: &Key, value: &Value, at: i64, sent: bool) -> Result<()> {
    tx.prepare_cached("INSERT OR REPLACE INTO share_note VALUES(?,?,?,?,?)")?.execute(params![k.0, k.1, value.to_string(), at, sent])?;
    Ok(())
}

fn albums(c: &Connection) -> Result<HashMap<String, i64>> {
    let mut s = c.prepare_cached("SELECT uid, album_id FROM share_album")?;
    Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Menuliskan satu nilai foto ke indeks, untuk semua salinannya.
fn set_photo(tx: &Transaction, kind: &str, ids: &[i64], v: &Value) -> Result<()> {
    for id in ids {
        match (kind, v) {
            ("favorite", _) => _ = tx.prepare_cached("UPDATE photo SET favorite = ? WHERE id = ?")?.execute(params![v == true, id])?,
            ("archived", _) => _ = tx.prepare_cached("UPDATE photo SET archived = ? WHERE id = ?")?.execute(params![v == true, id])?,
            ("caption", _) => _ = tx.prepare_cached("UPDATE photo SET caption = ? WHERE id = ?")?.execute(params![v.as_str(), id])?,
            ("taken", _) => match v.as_i64() {
                Some(t) => PhotoIndex::write_taken(tx, *id, t)?,
                None => _ = tx.prepare_cached("UPDATE photo SET taken_set = 0 WHERE id = ?")?.execute([id])?,
            },
            ("spot", Value::Null) => _ = tx.prepare_cached("UPDATE photo SET place_set = 0 WHERE id = ?")?.execute([id])?,
            ("spot", _) => PhotoIndex::write_spot(tx, &Spot { id: *id, lat: v["lat"].as_f64(), lon: v["lon"].as_f64() })?,
            _ => {}
        }
    }
    Ok(())
}

pub(crate) struct Side {
    pub photos: Vec<Local>,
    /// Foto menurut SHA-256. Isi yang sama bisa ada di beberapa file.
    pub ids: HashMap<String, Vec<i64>>,
}

impl Side {
    fn read(c: &Connection) -> Result<Self> {
        let photos = photos(c)?;
        let mut ids: HashMap<String, Vec<i64>> = HashMap::new();
        for p in &photos {
            ids.entry(p.sha.clone()).or_default().push(p.id);
        }
        Ok(Self { photos, ids })
    }
}

/// Mencatat yang diubah di perangkat ini. Dengan `all`, foto dan album yang belum pernah dibagikan ikut dicocokkan.
fn note_local(tx: &Transaction, all: bool) -> Result<bool> {
    let (side, old, at) = (Side::read(tx)?, notes(tx)?, now_ms());
    let none = Value::Null;
    let was = |k: &Key| old.get(k).map_or(&none, |n| &n.0);
    let mut fresh: HashMap<Key, Value> = HashMap::new();
    let mut applied = false;
    for p in &side.photos {
        for (kind, v) in PHOTO_KINDS.iter().zip(&p.values) {
            let k = key(kind, &*p.sha);
            if p.joined && !same(v, was(&k)) || !p.joined && all && !v.is_null() && !old.contains_key(&k) {
                fresh.insert(k, v.clone());
            }
        }
    }
    // Salinan lain dari foto yang sama, dan foto yang baru dikenal, mengikuti yang disepakati.
    for p in side.photos.iter().filter(|p| p.joined || all) {
        for (kind, v) in PHOTO_KINDS.iter().zip(&p.values) {
            let k = key(kind, &*p.sha);
            let want = fresh.get(&k).or_else(|| old.get(&k).map(|n| &n.0));
            if let Some(w) = want.filter(|w| !same(w, v)) {
                set_photo(tx, kind, &[p.id], w)?;
                applied = true;
            }
        }
    }

    // --- Album ---
    let mut uid = albums(tx)?;
    if all {
        tx.execute("INSERT OR IGNORE INTO share_album SELECT id, lower(hex(randomblob(16))) FROM album WHERE id NOT IN (SELECT album_id FROM share_album)", [])?;
        uid = albums(tx)?;
    }
    let sha_of: HashMap<i64, &Local> = side.photos.iter().map(|p| (p.id, p)).collect();
    for (u, id) in &uid {
        type Row = (String, i64, Option<i64>, Option<String>);
        let row: Option<Row> =
            tx.prepare_cached("SELECT name, created, cover, rule FROM album WHERE id = ?")?.query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?;
        let k = key("album", &**u);
        let Some((name, created, cover, rule)) = row else {
            tx.execute("DELETE FROM share_album WHERE album_id = ?", [id])?;
            fresh.insert(k, Value::Null);
            continue;
        };
        // Sampul yang fotonya belum ada di NAS dibiarkan seperti yang disepakati.
        let cover = match cover {
            Some(c) => sha_of.get(&c).map_or_else(|| was(&k)["cover"].clone(), |p| p.sha.clone().into()),
            None => {
                let agreed = was(&k)["cover"].clone();
                if let Some(ids) = agreed.as_str().and_then(|s| side.ids.get(s)) {
                    tx.execute("UPDATE album SET cover = ? WHERE id = ?", [ids[0], *id])?;
                }
                agreed
            }
        };
        let v = json!({"name": name, "created": created, "cover": cover, "rule": rule});
        if v != *was(&k) {
            fresh.insert(k, v);
        }
        if rule.is_some() {
            continue;
        }
        let items: Vec<(i64, i64)> = tx
            .prepare_cached("SELECT photo_id, added FROM album_item WHERE album_id = ?")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut inside = HashSet::new();
        for (p, added) in items {
            let Some(p) = sha_of.get(&p) else { continue };
            inside.insert(&*p.sha);
            let k = key("album_item", format!("{u}/{}", p.sha));
            if (p.joined || all) && was(&k).is_null() && (p.joined || !old.contains_key(&k)) {
                fresh.insert(k, added.into());
            }
        }
        for p in &side.photos {
            let k = key("album_item", format!("{u}/{}", p.sha));
            let note = was(&k);
            if note.is_null() || inside.contains(&*p.sha) || fresh.contains_key(&k) {
                continue;
            }
            if p.joined {
                fresh.insert(k, Value::Null);
            } else if all {
                applied |= put_item(tx, *id, p.id, note)?;
                inside.insert(&*p.sha);
            }
        }
    }
    for (k, v) in &fresh {
        write(tx, k, v, at.max(old.get(k).map_or(0, |n| n.1 + 1)), false)?;
    }
    share_people::note(tx, &side, &old)?;
    if all {
        for p in side.photos.iter().filter(|p| !p.joined) {
            tx.prepare_cached("INSERT OR REPLACE INTO share_photo VALUES(?,?)")?.execute(params![p.id, p.sha])?;
        }
    }
    Ok(applied)
}

fn put_item(tx: &Transaction, album: i64, photo: i64, added: &Value) -> Result<bool> {
    let n = tx.prepare_cached("INSERT OR IGNORE INTO album_item VALUES(?,?,?)")?.execute(params![album, photo, added.as_i64().unwrap_or(0)])?;
    Ok(n > 0)
}

/// Memasang keputusan tentang orang dan wajah, termasuk untuk foto yang baru dikenal.
fn settle_people(tx: &Transaction) -> Result<bool> {
    let side = Side::read(tx)?;
    let any = share_people::apply(tx, &side, &notes(tx)?)?;
    if any {
        // Dua orang bernama sama yang baru disatukan ikut dicatat.
        share_people::note(tx, &side, &notes(tx)?)?;
        loosened(tx)?;
    }
    Ok(any)
}

/// Menerapkan catatan dari perangkat lain. Mengembalikan benar kalau ada yang berubah di indeks.
fn accept(tx: &Transaction, side: &Side, list: Vec<ChangeIn>) -> Result<bool> {
    let mut uid = albums(tx)?;
    let (mut any, mut people) = (false, false);
    for c in list {
        if c.kind == share_people::SCAN {
            any |= share_people::accept_scan(tx, &c)?;
            continue;
        }
        let k = (c.kind, c.key);
        let person = share_people::PEOPLE_KINDS.contains(&&*k.0);
        if !person && !PHOTO_KINDS.contains(&&*k.0) && k.0 != "album" && k.0 != "album_item" {
            continue;
        }
        let mine: Option<(String, i64, bool)> = tx
            .prepare_cached("SELECT value, at, sent FROM share_note WHERE kind = ? AND key = ?")?
            .query_row([&k.0, &k.1], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?;
        // Yang baru diubah di sini dan belum terkirim, menang kalau memang lebih baru.
        if mine.as_ref().is_some_and(|m| !m.2 && m.1 > c.at) {
            continue;
        }
        write(tx, &k, &c.value, c.at, true)?;
        let text = c.value.to_string();
        if mine.is_some_and(|m| m.0 == text) {
            continue;
        }
        any = true;
        if person {
            people = true;
            continue;
        }
        match &*k.0 {
            "album" => match (uid.get(&k.1).copied(), c.value.as_object()) {
                (Some(id), None) => {
                    tx.execute("DELETE FROM album WHERE id = ?", [id])?;
                    tx.execute("DELETE FROM share_album WHERE album_id = ?", [id])?;
                    uid.remove(&k.1);
                }
                (None, None) => {}
                (known, Some(v)) => {
                    let name = v.get("name").and_then(Value::as_str).unwrap_or("Album");
                    let rule = v.get("rule").and_then(Value::as_str);
                    let cover = v.get("cover").and_then(Value::as_str).and_then(|s| side.ids.get(s)?.first());
                    let created = v.get("created").and_then(Value::as_i64).unwrap_or(0);
                    // Album bernama sama yang dibuat terpisah di dua perangkat disatukan.
                    let twin = || {
                        tx.prepare_cached("SELECT id FROM album WHERE name = ? AND rule IS ? AND id NOT IN (SELECT album_id FROM share_album)")?
                            .query_row(params![name, rule], |r| r.get::<_, i64>(0))
                            .optional()
                    };
                    let id = match known {
                        Some(id) => id,
                        None => {
                            let id = match twin()? {
                                Some(id) => id,
                                None => {
                                    tx.execute("INSERT INTO album(name, created) VALUES(?, ?)", params![name, created])?;
                                    tx.last_insert_rowid()
                                }
                            };
                            tx.execute("INSERT INTO share_album VALUES(?, ?)", params![id, k.1])?;
                            uid.insert(k.1.clone(), id);
                            // Isinya bisa datang lebih dulu daripada albumnya.
                            let have: Vec<(String, String)> = tx
                                .prepare_cached("SELECT key, value FROM share_note WHERE kind = 'album_item' AND key >= ?1 || '/' AND key < ?1 || '0' AND value <> 'null'")?
                                .query_map([&k.1], |r| Ok((r.get(0)?, r.get(1)?)))?
                                .collect::<rusqlite::Result<_>>()?;
                            for (i, added) in have {
                                if let Some(p) = i.split_once('/').and_then(|(_, s)| side.ids.get(s)) {
                                    put_item(tx, id, p[0], &serde_json::from_str(&added).unwrap_or_default())?;
                                }
                            }
                            id
                        }
                    };
                    tx.execute("UPDATE album SET name = ?, created = ?, cover = ?, rule = ? WHERE id = ?", params![name, created, cover, rule, id])?;
                }
            },
            "album_item" => {
                let Some((u, sha)) = k.1.split_once('/') else { continue };
                let (Some(id), Some(ids)) = (uid.get(u), side.ids.get(sha)) else { continue };
                if c.value.is_null() {
                    for p in ids {
                        tx.prepare_cached("DELETE FROM album_item WHERE album_id = ? AND photo_id = ?")?.execute([id, p])?;
                    }
                } else {
                    put_item(tx, *id, ids[0], &c.value)?;
                }
            }
            kind => {
                if let Some(ids) = side.ids.get(&k.1) {
                    set_photo(tx, kind, ids, &c.value)?;
                }
            }
        }
    }
    if people {
        // Dalam transaksi yang sama. Kalau tidak, yang belum terpasang bisa dikira baru diubah di sini.
        if share_people::apply(tx, side, &notes(tx)?)? {
            loosened(tx)?;
        }
    }
    Ok(any)
}

/// Ada wajah yang lepas dari kelompoknya. Dicatat dalam transaksi yang sama, supaya pengelompokan ulangnya
/// tidak terlewat walau aplikasinya ditutup di tengah jalan.
fn loosened(tx: &Transaction) -> Result<()> {
    tx.execute("INSERT OR REPLACE INTO setting VALUES(?, '1')", [LOOSE])?;
    Ok(())
}

impl PhotoIndex {
    /// Mencatat SHA-256 file yang dihitung atau diketahui dari luar.
    pub fn remember_files(&self, files: &[KnownFile]) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for f in files {
            tx.prepare_cached(
                "INSERT OR REPLACE INTO sync_item(photo_id, size, modified, sha, safe, path) SELECT id, size, modified, ?2, ?3 IS NOT NULL, ?3 FROM photo WHERE id = ?1",
            )?
            .execute(params![f.photo_id, f.sha256, f.path])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// SHA-256 yang masih berlaku untuk semua foto yang ada, menurut nomor foto.
    pub fn known_files(&self) -> Result<HashMap<i64, String>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!("SELECT p.id, s.sha FROM photo p JOIN sync_item s ON {FRESH} WHERE p.gone = 0 AND s.sha IS NOT NULL"))?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Letak salinan foto ini di NAS, menurut `remember_files`.
    pub fn known_path(&self, photo_id: i64) -> Result<Option<String>> {
        let c = lock(&self.reader);
        let r = c.prepare_cached(&format!("SELECT s.path FROM photo p JOIN sync_item s ON {FRESH} WHERE p.id = ? AND s.safe = 1"))?.query_row([photo_id], |r| r.get(0));
        Ok(r.optional()?.flatten())
    }

    /// Menyamakan catatan dengan perangkat lain lewat NAS. Mengembalikan benar kalau ada yang berubah di sini.
    /// `edited` boleh salah kalau pemanggil yakin tidak ada yang berubah di sini sejak panggilan terakhir yang berhasil.
    pub fn share(&self, nas: &Nas, edited: bool) -> Result<bool, SyncError> {
        let library = nas.status()?.library;
        let mut any = edited && self.within(|tx| note_local(tx, false))?;
        let (known, mut after) = {
            let c = lock(&self.reader);
            let s: Option<String> = c.prepare_cached("SELECT value FROM setting WHERE key = ?").map_err(crate::CoreError::from)?.query_row([CURSOR], |r| r.get(0)).optional().map_err(crate::CoreError::from)?;
            s.and_then(|s| s.split_once(' ').map(|(l, n)| (l.to_string(), n.parse().unwrap_or(0)))).unwrap_or_default()
        };
        if known != library {
            // NAS lain, atau datanya dibuat ulang: semua yang diketahui di sini dikirim lagi.
            after = 0;
            self.within(|tx| Ok(tx.execute_batch("UPDATE share_note SET sent = 0; UPDATE share_faces SET sent = 0;")?))?;
        }
        let mut news = known != library;
        loop {
            let page = nas.changes(after)?;
            news |= !page.changes.is_empty();
            let more = page.more && page.next > after;
            after = page.next;
            let list: Vec<ChangeIn> = page.changes.into_iter().map(|c| c.change).collect();
            any |= self.within(|tx| {
                let r = if list.is_empty() { false } else { accept(tx, &Side::read(tx)?, list)? };
                tx.execute("INSERT OR REPLACE INTO setting VALUES(?, ?)", params![CURSOR, format!("{library} {after}")])?;
                Ok(r)
            })?;
            if !more {
                break;
            }
        }
        if !edited && !news {
            return Ok(false);
        }
        any |= self.within(|tx| note_local(tx, true))?;
        any |= self.share_people()?;
        let out: Vec<ChangeIn> = {
            let c = lock(&self.reader);
            let read = || -> rusqlite::Result<Vec<ChangeIn>> {
                c.prepare_cached("SELECT kind, key, value, at FROM share_note WHERE sent = 0 ORDER BY kind, at")?
                    .query_map([], |r| Ok(ChangeIn { kind: r.get(0)?, key: r.get(1)?, value: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(), at: r.get(3)? }))?
                    .collect()
            };
            read().map_err(crate::CoreError::from)?
        };
        for part in out.chunks(potretku_sync::wire::CHANGES_MAX) {
            nas.put_changes(part.to_vec())?;
            self.within(|tx| {
                for c in part {
                    // Yang diubah lagi selama pengiriman tetap harus dikirim.
                    tx.prepare_cached("UPDATE share_note SET sent = 1 WHERE kind = ? AND key = ? AND at = ?")?.execute(params![c.kind, c.key, c.at])?;
                }
                Ok(())
            })?;
        }
        if self.faces_on()? {
            self.send_scans(nas)?;
        }
        Ok(any)
    }

    /// Memakai hasil pindai dan keputusan tentang orang yang sudah diterima, lalu mengelompokkan ulang.
    fn share_people(&self) -> Result<bool> {
        let scans = if self.faces_on()? { self.use_scans()? } else { 0 };
        let any = self.within(settle_people)?;
        if scans > 0 || self.setting(LOOSE.into())?.is_some() {
            self.regroup()?;
            self.within(|tx| Ok(tx.execute("DELETE FROM setting WHERE key = ?", [LOOSE])?))?;
        }
        Ok(any || scans > 0)
    }

    /// Melupakan apa yang pernah disepakati, saat NAS dilepas. Album dan favorit di sini tetap ada.
    pub fn stop_sharing(&self) -> Result<()> {
        self.within(|tx| {
            tx.execute_batch("DELETE FROM share_note; DELETE FROM share_photo; DELETE FROM share_album; DELETE FROM share_known; UPDATE share_faces SET sent = 0;")?;
            tx.execute("DELETE FROM setting WHERE key = ?", [CURSOR])?;
            Ok(())
        })
    }

    pub(crate) fn within<T>(&self, f: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        let r = f(&tx)?;
        tx.commit()?;
        Ok(r)
    }
}
