//! Orang, koreksi wajah, dan hasil pindai yang sama di semua perangkat, lewat catatan perubahan di NAS.
//!
//! Tiap perangkat mengelompokkan wajahnya sendiri, jadi nomor kelompoknya berbeda-beda. Yang dibagikan adalah
//! keputusan pengguna (`person`, `face_mark`, `person_apart`), beberapa wajah contoh untuk tiap orang (`person_faces`), dan
//! hasil pindai tiap foto (`faces`), supaya foto yang sama cukup dipindai satu perangkat.

use std::collections::{HashMap, HashSet};

use potretku_sync::client::Nas;
use potretku_sync::wire::ChangeIn;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};

use crate::face::{FaceBox, FoundFace, MODEL, PRINT};
use crate::library::lock;
use crate::search::fold;
use crate::share::{Key, Notes, Side, key, now_ms, write};
use crate::sync::FRESH;
use crate::{FaceRow, PhotoIndex, Result, SyncError};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS share_known(kind TEXT NOT NULL, key TEXT NOT NULL, PRIMARY KEY(kind, key)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS share_faces(sha TEXT PRIMARY KEY, model INTEGER NOT NULL, data TEXT NOT NULL, at INTEGER NOT NULL, sent INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS share_faces_unsent ON share_faces(sha) WHERE sent = 0;
";

pub(crate) const SCAN: &str = "faces";
pub(crate) const PEOPLE_KINDS: [&str; 4] = ["person", "person_faces", "face_mark", "person_apart"];
/// Wajah contoh per orang, dan per masa sekitar tiga bulan. Wajah anak kecil berubah dari tahun ke tahun.
const SAMPLES: usize = 80;
const SAMPLES_EACH: usize = 4;
const PERIOD: i64 = 90 * 86_400;
/// Kotak yang tumpang tindihnya lebih dari ini dianggap wajah yang sama.
const SAME_SPOT: f32 = 0.4;

struct PersonRow {
    id: i64,
    uid: String,
    name: String,
    hidden: bool,
    pinned: bool,
    cover: Option<i64>,
    merged: Option<i64>,
    changed: i64,
}

fn persons(c: &Connection) -> Result<Vec<PersonRow>> {
    let mut s = c.prepare_cached("SELECT id, uid, name, hidden, pinned, cover, merged, changed FROM person")?;
    let v = s.query_map([], |r| {
        Ok(PersonRow {
            id: r.get(0)?,
            uid: r.get(1)?,
            name: r.get(2)?,
            hidden: r.get(3)?,
            pinned: r.get(4)?,
            cover: r.get(5)?,
            merged: r.get(6)?,
            changed: r.get(7)?,
        })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

fn known(c: &Connection, kind: &str) -> Result<HashSet<String>> {
    let mut s = c.prepare_cached("SELECT key FROM share_known WHERE kind = ?")?;
    Ok(s.query_map([kind], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

fn know(tx: &Transaction, kind: &str, k: &str, on: bool) -> Result<()> {
    let sql = if on { "INSERT OR IGNORE INTO share_known VALUES(?,?)" } else { "DELETE FROM share_known WHERE kind = ? AND key = ?" };
    tx.prepare_cached(sql)?.execute([kind, k])?;
    Ok(())
}

/// Kotak dari kolom `x`, `y`, `w`, `h`, atau dari empat angka berurutan.
fn area_of(v: &Value) -> Option<FaceBox> {
    let n = |i: usize| if v.is_array() { v.get(i) } else { v.get(["x", "y", "w", "h"][i]) }.and_then(Value::as_f64).map(|v| v as f32).filter(|v| v.is_finite());
    Some(FaceBox { x: n(0)?, y: n(1)?, w: n(2)?, h: n(3)? })
}

/// Empat angka di belakang koma sudah lebih teliti daripada satu piksel.
fn short(v: f32) -> f64 {
    (f64::from(v) * 1e4).round() / 1e4
}

fn area_json(a: &FaceBox) -> [f64; 4] {
    [a.x, a.y, a.w, a.h].map(short)
}

/// Menambahkan letak kotaknya ke `v`.
fn with_area(mut v: Value, a: &FaceBox) -> Value {
    for (k, n) in ["x", "y", "w", "h"].into_iter().zip(area_json(a)) {
        v[k] = n.into();
    }
    v
}

/// Wajah contoh: SHA-256 fotonya, letaknya, dan masanya.
struct Sample {
    sha: String,
    area: FaceBox,
    period: i64,
}

fn samples(v: &Value) -> Vec<Sample> {
    let one = |s: &Value| Some(Sample { sha: s.get(0)?.as_str()?.to_string(), area: area_of(s.get(1)?)?, period: s.get(2)?.as_i64()? });
    v.as_array().into_iter().flatten().filter_map(one).collect()
}

struct LocalFace {
    id: i64,
    area: FaceBox,
    person: Option<i64>,
    fixed: bool,
    dropped: bool,
}

fn faces_in(c: &Connection, photo: i64) -> Result<Vec<LocalFace>> {
    let mut s = c.prepare_cached("SELECT id, x, y, w, h, person_id, fixed, dropped FROM face WHERE photo_id = ?")?;
    let v = s.query_map([photo], |r| {
        Ok(LocalFace {
            id: r.get(0)?,
            area: FaceBox { x: r.get(1)?, y: r.get(2)?, w: r.get(3)?, h: r.get(4)? },
            person: r.get(5)?,
            fixed: r.get(6)?,
            dropped: r.get(7)?,
        })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

fn at_spot<'a>(faces: &'a [LocalFace], a: &FaceBox) -> Option<&'a LocalFace> {
    faces.iter().map(|f| (f.area.overlap(a), f)).filter(|f| f.0 > SAME_SPOT).max_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1)
}

/// Orang di ujung rantai penggabungan.
fn root(merged: &HashMap<i64, i64>, mut p: i64) -> i64 {
    for _ in 0..64 {
        match merged.get(&p) {
            Some(q) => p = *q,
            None => break,
        }
    }
    p
}

/// Mencatat keputusan yang dibuat di perangkat ini.
pub(crate) fn note(tx: &Transaction, side: &Side, old: &Notes) -> Result<()> {
    let none = Value::Null;
    let was = |k: &Key| old.get(k).map_or(&none, |n| &n.0);
    let mut fresh: HashMap<Key, Value> = HashMap::new();
    let all = persons(tx)?;
    let uid: HashMap<i64, &str> = all.iter().map(|p| (p.id, &*p.uid)).collect();
    let sha: HashMap<i64, &str> = side.photos.iter().map(|p| (p.id, &*p.sha)).collect();

    let here: HashSet<&str> = all.iter().map(|p| &*p.uid).collect();

    // --- Orang yang pernah disentuh pengguna ---
    for p in all.iter().filter(|p| p.changed != 0) {
        let k = key("person", &*p.uid);
        // Sampul yang fotonya belum ada di NAS dibiarkan seperti yang disepakati.
        let cover = p.cover.and_then(|c| sha.get(&c)).map_or_else(|| was(&k)["cover"].clone(), |s| (*s).into());
        // Begitu juga tujuan penggabungan yang orangnya belum sampai ke sini.
        let merged = match p.merged {
            Some(m) => uid.get(&m).copied(),
            None => was(&k)["into"].as_str().filter(|u| !here.contains(u)),
        };
        let v = json!({"name": p.name, "hidden": p.hidden, "pinned": p.pinned, "cover": cover, "into": merged});
        if v != *was(&k) {
            fresh.insert(k, v);
        }
        know(tx, "person", &p.uid, true)?;
    }
    for u in known(tx, "person")?.iter().filter(|u| !here.contains(&***u)) {
        // Orang yang baru dibuat lalu diurungkan.
        for kind in ["person", "person_faces"] {
            let k = key(kind, &**u);
            if !was(&k).is_null() {
                fresh.insert(k, Value::Null);
            }
        }
        know(tx, "person", u, false)?;
    }

    // --- Koreksi. Tidak pernah berubah, hanya bisa dibatalkan. ---
    {
        let mut s = tx.prepare_cached("SELECT uid, photo_id, x, y, w, h, person_id, yes, void, changed FROM face_mark")?;
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            let k = key("face_mark", r.get::<_, String>(0)?);
            if r.get(8)? {
                if !was(&k).is_null() {
                    fresh.insert(k, Value::Null);
                }
                continue;
            }
            let person: Option<i64> = r.get(6)?;
            if old.contains_key(&k) || person.is_some_and(|p| !uid.contains_key(&p)) {
                continue;
            }
            let Some(photo) = sha.get(&r.get(1)?) else { continue };
            let a = FaceBox { x: r.get(2)?, y: r.get(3)?, w: r.get(4)?, h: r.get(5)? };
            let v = json!({"photo": photo, "person": person.map(|p| uid[&p]), "yes": r.get::<_, bool>(7)?, "at": r.get::<_, i64>(9)?});
            fresh.insert(k, with_area(v, &a));
        }
    }

    // --- Pasangan yang memang dua orang berbeda ---
    let mut apart = HashSet::new();
    for r in tx.prepare_cached("SELECT a, b FROM person_apart")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (a, b) = r?;
        let (Some(a), Some(b)) = (uid.get(&a), uid.get(&b)) else { continue };
        let k = format!("{}/{}", a.min(b), a.max(b));
        if was(&key("person_apart", &*k)).is_null() {
            fresh.insert(key("person_apart", &*k), true.into());
        }
        know(tx, "person_apart", &k, true)?;
        apart.insert(k);
    }
    for k in known(tx, "person_apart")?.into_iter().filter(|k| !apart.contains(k)) {
        if !was(&key("person_apart", &*k)).is_null() {
            fresh.insert(key("person_apart", &*k), Value::Null);
        }
        know(tx, "person_apart", &k, false)?;
    }

    note_samples(tx, &all, &sha, old, &mut fresh)?;
    let at = now_ms();
    for (k, v) in &fresh {
        write(tx, k, v, at.max(old.get(k).map_or(0, |n| n.1 + 1)), false)?;
    }
    Ok(())
}

/// Melengkapi wajah contoh. Yang sudah disepakati tidak diganti, supaya dua perangkat tidak saling mengubah terus.
fn note_samples(tx: &Transaction, all: &[PersonRow], sha: &HashMap<i64, &str>, old: &Notes, fresh: &mut HashMap<Key, Value>) -> Result<()> {
    for p in all.iter().filter(|p| p.changed != 0 && p.merged.is_none()) {
        let k = key("person_faces", &*p.uid);
        let mut list = old.get(&k).map(|n| samples(&n.0)).unwrap_or_default();
        let agreed = list.len();
        let mut wrong: Vec<(&str, FaceBox)> = vec![];
        {
            let mut s = tx.prepare_cached("SELECT photo_id, x, y, w, h FROM face_mark WHERE person_id = ? AND yes = 0 AND void = 0")?;
            let mut rows = s.query([p.id])?;
            while let Some(r) = rows.next()? {
                if let Some(s) = sha.get(&r.get(0)?) {
                    wrong.push((s, FaceBox { x: r.get(1)?, y: r.get(2)?, w: r.get(3)?, h: r.get(4)? }));
                }
            }
        }
        let rejected = |s: &str, a: &FaceBox| wrong.iter().any(|w| w.0 == s && w.1.overlap(a) > SAME_SPOT);
        // Yang kemudian ditandai "ini dia" lagi punya koreksinya sendiri, jadi tidak perlu jadi contoh.
        list.retain(|s| !rejected(&s.sha, &s.area));
        let cut = list.len() < agreed;
        let kept = list.len();
        let mut count: HashMap<i64, usize> = HashMap::new();
        list.iter().for_each(|s| *count.entry(s.period).or_default() += 1);
        let mut inside: HashSet<String> = list.iter().map(|s| s.sha.clone()).collect();
        let mut s = tx.prepare_cached(
            "SELECT f.photo_id, f.x, f.y, f.w, f.h, p.taken FROM face f JOIN photo p ON p.id = f.photo_id
             WHERE f.person_id = ? AND f.dropped = 0 AND f.print IS NOT NULL ORDER BY f.rank DESC, f.id",
        )?;
        let mut rows = s.query([p.id])?;
        while let Some(r) = rows.next()? {
            if list.len() >= SAMPLES {
                break;
            }
            let period = r.get::<_, i64>(5)?.div_euclid(PERIOD);
            let n = count.entry(period).or_default();
            let Some(s) = sha.get(&r.get(0)?).filter(|s| *n < SAMPLES_EACH && !inside.contains(**s)) else { continue };
            let area = FaceBox { x: r.get(1)?, y: r.get(2)?, w: r.get(3)?, h: r.get(4)? };
            if !rejected(s, &area) {
                *n += 1;
                inside.insert(s.to_string());
                list.push(Sample { sha: s.to_string(), area, period });
            }
        }
        if cut || list.len() > kept {
            let v = list.iter().map(|s| json!([s.sha, area_json(&s.area), s.period])).collect::<Vec<_>>();
            fresh.insert(k, v.into());
        }
    }
    Ok(())
}

/// Memasang keputusan yang sudah disepakati ke indeks ini. Boleh dipanggil berulang kali.
/// Mengembalikan benar kalau ada yang berubah.
pub(crate) fn apply(tx: &Transaction, side: &Side, notes: &Notes) -> Result<bool> {
    let mut any = false;
    let of = |kind: &'static str| notes.iter().filter(move |(k, _)| k.0 == kind).map(|(k, v)| (&*k.1, &v.0, v.1));

    // --- Orang ---
    let mut id: HashMap<String, PersonRow> = persons(tx)?.into_iter().map(|p| (p.uid.clone(), p)).collect();
    let joined = known(tx, "person")?;
    for (u, v, at) in of("person") {
        if v.is_null() {
            if let Some(p) = id.remove(u) {
                tx.execute("DELETE FROM person WHERE id = ?", [p.id])?;
                know(tx, "person", u, false)?;
                any = true;
            }
            continue;
        }
        if !id.contains_key(u) {
            if joined.contains(u) {
                // Dihapus di sini, dan sebentar lagi dicatat.
                continue;
            }
            tx.prepare_cached("INSERT INTO person(uid, changed) VALUES(?, ?)")?.execute(params![u, at.max(1)])?;
            let p = PersonRow { id: tx.last_insert_rowid(), uid: u.into(), name: String::new(), hidden: false, pinned: false, cover: None, merged: None, changed: at.max(1) };
            id.insert(u.into(), p);
            any = true;
        }
        know(tx, "person", u, true)?;
    }
    let ids: HashMap<&str, i64> = id.iter().map(|(u, p)| (&**u, p.id)).collect();
    let sha: HashMap<i64, &str> = side.photos.iter().map(|p| (p.id, &*p.sha)).collect();
    let mut loose: Vec<i64> = vec![];
    for (u, v, at) in of("person").filter(|p| !p.1.is_null()) {
        let Some(p) = id.get(u) else { continue };
        let name = v["name"].as_str().unwrap_or_default();
        let (hidden, pinned) = (v["hidden"] == true, v["pinned"] == true);
        let mine = p.cover.map(|c| (c, sha.get(&c)));
        let cover = match (v["cover"].as_str(), mine) {
            // Baru dipilih di sini, tapi fotonya belum dikenal NAS.
            (_, Some((c, None))) => Some(c),
            (Some(s), Some((c, Some(m)))) if s == *m => Some(c),
            // Sampulnya foto yang tidak ada di perangkat ini.
            (Some(s), _) => side.ids.get(s).map(|i| i[0]),
            (None, m) => m.map(|m| m.0),
        };
        // Tujuan yang belum sampai dianggap belum digabung, dan dipasang di putaran berikutnya.
        let merged = v["into"].as_str().and_then(|m| ids.get(m)).copied().filter(|m| *m != p.id);
        if (&*p.name, p.hidden, p.pinned, p.merged) != (name, hidden, pinned, merged) || p.cover != cover {
            tx.prepare_cached("UPDATE person SET name = ?, hidden = ?, pinned = ?, cover = ?, merged = ?, changed = MAX(changed, ?) WHERE id = ?")?
                .execute(params![name, hidden, pinned, cover, merged, at.max(1), p.id])?;
            any = true;
        }
        match (p.merged, merged) {
            (None, Some(_)) => _ = tx.execute("DELETE FROM person_hint WHERE a = ?1 OR b = ?1", [p.id])?,
            // Penggabungan diurungkan: wajah keduanya dibagi ulang menurut contoh dan kemiripannya.
            (Some(t), None) => loose.extend([t, p.id]),
            _ => {}
        }
    }
    for p in loose {
        tx.execute("UPDATE face SET person_id = NULL WHERE person_id = ? AND fixed = 0", [p])?;
    }
    let merged: HashMap<i64, i64> =
        tx.prepare_cached("SELECT id, merged FROM person WHERE merged IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for p in merged.keys() {
        any |= tx.prepare_cached("UPDATE face SET person_id = ?2 WHERE person_id = ?1")?.execute([*p, root(&merged, *p)])? > 0;
    }

    // --- Pasangan yang berbeda ---
    let apart = known(tx, "person_apart")?;
    for (k, v, at) in of("person_apart") {
        let Some((Some(a), Some(b))) = k.split_once('/').map(|(a, b)| (ids.get(a), ids.get(b))) else { continue };
        let (a, b) = (a.min(b), a.max(b));
        if v.is_null() {
            any |= tx.execute("DELETE FROM person_apart WHERE a = ? AND b = ?", [a, b])? > 0;
            know(tx, "person_apart", k, false)?;
        } else if !apart.contains(k) {
            any |= tx.execute("INSERT OR IGNORE INTO person_apart VALUES(?, ?, ?)", [a, b, &at])? > 0;
            tx.execute("DELETE FROM person_hint WHERE a = ? AND b = ?", [a, b])?;
            know(tx, "person_apart", k, true)?;
        }
    }

    // --- Wajah contoh, lalu koreksi, karena koreksi selalu menang ---
    let free: HashSet<i64> = tx.prepare_cached("SELECT id FROM person WHERE changed = 0")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    any |= apply_samples(tx, side, notes, &ids, &merged, &free)?;
    let mut touched: HashSet<i64> = HashSet::new();
    for (u, v, _) in of("face_mark") {
        if v.is_null() {
            let photo: Option<i64> = tx
                .prepare_cached("UPDATE face_mark SET void = 1 WHERE uid = ? AND void = 0 RETURNING photo_id")?
                .query_row([u], |r| r.get(0))
                .optional()?;
            if let Some(p) = photo {
                // Yang tadinya dipasang koreksi ini dilepas, lalu koreksi yang tersisa dipasang lagi.
                tx.execute("UPDATE face SET fixed = 0, dropped = 0, person_id = IIF(fixed, NULL, person_id) WHERE photo_id = ?", [p])?;
                touched.insert(p);
            }
            continue;
        }
        let Some(photos) = v["photo"].as_str().and_then(|s| side.ids.get(s)) else { continue };
        let Some(a) = area_of(v) else { continue };
        let person = match v["person"].as_str() {
            Some(p) => match ids.get(p) {
                Some(p) => Some(*p),
                None => continue,
            },
            None => None,
        };
        let n = tx
            .prepare_cached("INSERT OR IGNORE INTO face_mark(uid, photo_id, x, y, w, h, person_id, yes, changed) VALUES(?,?,?,?,?,?,?,?,?)")?
            .execute(params![u, photos[0], a.x, a.y, a.w, a.h, person, v["yes"] == true, v["at"].as_i64().unwrap_or(0)])?;
        if n > 0 {
            touched.insert(photos[0]);
        }
    }
    any |= !touched.is_empty();
    for p in touched {
        crate::people::apply_marks(tx, p)?;
    }
    Ok(any)
}

fn apply_samples(tx: &Transaction, side: &Side, notes: &Notes, ids: &HashMap<&str, i64>, merged: &HashMap<i64, i64>, free: &HashSet<i64>) -> Result<bool> {
    let mut any = false;
    let names: HashMap<i64, String> =
        tx.prepare_cached("SELECT id, name FROM person WHERE name <> '' AND merged IS NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut list: Vec<(&str, &Value)> = notes.iter().filter(|(k, _)| k.0 == "person_faces").map(|(k, v)| (&*k.1, &v.0)).collect();
    list.sort_unstable_by_key(|p| p.0);
    let mut gone: HashSet<i64> = HashSet::new();
    let mut opened: HashSet<i64> = HashSet::new();
    for (u, v) in list {
        let Some(p) = ids.get(u).map(|p| root(merged, *p)).filter(|p| !gone.contains(p)) else { continue };
        let mut twins: HashMap<i64, usize> = HashMap::new();
        for s in samples(v) {
            for photo in side.ids.get(&s.sha).into_iter().flatten() {
                let all = faces_in(tx, *photo)?;
                let Some(f) = at_spot(&all, &s.area).filter(|f| !f.dropped && !f.fixed && f.person != Some(p)) else { continue };
                let no: bool = tx
                    .prepare_cached("SELECT x, y, w, h FROM face_mark WHERE photo_id = ? AND person_id = ? AND yes = 0 AND void = 0")?
                    .query_map([*photo, p], |r| Ok(FaceBox { x: r.get(0)?, y: r.get(1)?, w: r.get(2)?, h: r.get(3)? }))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
                    .iter()
                    .any(|m| m.overlap(&f.area) > SAME_SPOT);
                match f.person {
                    _ if no => {}
                    Some(o) if !free.contains(&o) => *twins.entry(o).or_default() += 1,
                    o => {
                        tx.prepare_cached("UPDATE face SET person_id = ? WHERE id = ?")?.execute([p, f.id])?;
                        opened.extend(o);
                        any = true;
                    }
                }
            }
        }
        // Orang yang sama diberi nama yang sama di dua perangkat sebelum keduanya tersambung. Nomor yang
        // lebih kecil dipertahankan, supaya semua perangkat memilih yang sama.
        let same = |o: &i64| names.get(o).zip(names.get(&p)).is_some_and(|(a, b)| fold(a) == fold(b));
        if let Some(o) = twins.into_iter().filter(|t| same(&t.0)).max_by_key(|t| (t.1, t.0)).map(|t| t.0) {
            let split: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM person_apart WHERE a = ? AND b = ?)", [p.min(o), p.max(o)], |r| r.get(0))?;
            if split {
                continue;
            }
            let first: i64 = tx.query_row("SELECT id FROM person WHERE id IN (?, ?) ORDER BY uid LIMIT 1", [p, o], |r| r.get(0))?;
            let from = if first == p { o } else { p };
            tx.execute("UPDATE face SET person_id = ? WHERE person_id = ?", [first, from])?;
            tx.execute("UPDATE person SET pinned = MAX(pinned, (SELECT pinned FROM person WHERE id = ?2)), changed = ?3 WHERE id = ?1", [first, from, now_ms()])?;
            tx.execute("UPDATE person SET merged = ?, changed = ? WHERE id = ?", [first, now_ms(), from])?;
            gone.insert(from);
            any = true;
        }
    }
    // Kelompok yang ternyata orang itu dibuka, supaya wajah yang bukan contoh dicocokkan lagi dan tidak tertinggal.
    for o in opened {
        tx.prepare_cached("UPDATE face SET person_id = NULL WHERE person_id = ? AND fixed = 0")?.execute([o])?;
    }
    Ok(any)
}

// --- Hasil pindai ---

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn to_text(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            s.push(if i <= c.len() { LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn from_text(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        n = n << 6 | LETTERS.iter().position(|l| *l == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn scan_json(faces: &[FoundFace]) -> Value {
    let one = |f: &FoundFace| with_area(json!({"score": short(f.score), "quality": short(f.quality), "print": to_text(&f.print)}), &f.area);
    json!({"model": MODEL, "faces": faces.iter().map(one).collect::<Vec<_>>()})
}

/// `None` kalau hasilnya dari model lain atau bentuknya tidak dikenal.
fn scan_read(data: &str) -> Option<Vec<FoundFace>> {
    let v: Value = serde_json::from_str(data).ok()?;
    if v["model"] != MODEL {
        return None;
    }
    let one = |f: &Value| {
        let print = from_text(f["print"].as_str()?).filter(|p| p.len() == PRINT)?;
        Some(FoundFace { area: area_of(f)?, score: f["score"].as_f64()? as f32, quality: f["quality"].as_f64()? as f32, print })
    };
    v["faces"].as_array()?.iter().map(one).collect()
}

/// Menyimpan hasil pindai dari perangkat lain. Dipasang ke fotonya oleh `use_scans`.
pub(crate) fn accept_scan(tx: &Transaction, c: &ChangeIn) -> Result<bool> {
    if c.value.is_null() {
        return Ok(false);
    }
    // Hasil model yang lebih baru tidak diganti hasil model lama dari perangkat yang belum diperbarui.
    let n = tx
        .prepare_cached(
            "INSERT INTO share_faces VALUES(?1, ?2, ?3, ?4, 1) ON CONFLICT(sha) DO UPDATE SET model = ?2, data = ?3, at = ?4, sent = 1 WHERE ?2 >= model AND data <> ?3",
        )?
        .execute(params![c.key, c.value["model"].as_i64().unwrap_or(0), c.value.to_string(), c.at])?;
    Ok(n > 0)
}

impl PhotoIndex {
    pub(crate) fn faces_on(&self) -> Result<bool> {
        Ok(self.setting("wajah".into())?.as_deref() != Some("0"))
    }

    /// Memakai hasil pindai yang sudah ada, untuk foto yang belum dipindai di sini. Mengembalikan jumlah fotonya.
    pub(crate) fn use_scans(&self) -> Result<usize> {
        let (mut n, mut from) = (0, String::new());
        loop {
            let ready: Vec<(i64, String, String)> = {
                let c = lock(&self.reader);
                let mut s = c.prepare_cached(&format!(
                    "SELECT p.id, h.data, h.sha FROM share_faces h JOIN sync_item s ON s.sha = h.sha JOIN photo p ON {FRESH}
                     LEFT JOIN face_scan k ON k.photo_id = p.id
                     WHERE h.sha > ? AND h.model = {MODEL} AND p.gone = 0 AND p.locked = 0
                       AND (k.photo_id IS NULL OR k.modified <> p.modified OR k.model <> {MODEL}) ORDER BY h.sha LIMIT 300"
                ))?;
                s.query_map([&from], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
            };
            let Some(last) = ready.last() else { return Ok(n) };
            from.clone_from(&last.2);
            let rows: Vec<FaceRow> = ready.iter().filter_map(|(id, d, _)| Some(FaceRow { photo_id: *id, faces: scan_read(d)? })).collect();
            n += rows.len();
            self.store_faces(rows)?;
        }
    }

    /// Mengirim hasil pindai foto yang sudah ada di NAS.
    pub(crate) fn send_scans(&self, nas: &Nas) -> Result<(), SyncError> {
        let core = crate::CoreError::from;
        loop {
            let batch: Vec<(String, Vec<FoundFace>)> = {
                let c = lock(&self.reader);
                let read = || -> rusqlite::Result<Vec<(String, Vec<FoundFace>)>> {
                    let list: Vec<(i64, String)> = c
                        .prepare_cached(&format!(
                            "SELECT p.id, s.sha FROM photo p JOIN sync_item s ON {FRESH} JOIN face_scan k ON k.photo_id = p.id AND k.modified = p.modified AND k.model = {MODEL}
                             WHERE p.gone = 0 AND p.locked = 0 AND s.safe = 1 AND s.sha IS NOT NULL AND NOT EXISTS(SELECT 1 FROM share_faces h WHERE h.sha = s.sha AND h.model >= {MODEL})
                             GROUP BY s.sha LIMIT 200"
                        ))?
                        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                        .collect::<rusqlite::Result<_>>()?;
                    let mut s = c.prepare_cached("SELECT x, y, w, h, score, quality, print FROM face WHERE photo_id = ? AND print IS NOT NULL ORDER BY id")?;
                    list.into_iter()
                        .map(|(id, sha)| {
                            let f = s.query_map([id], |r| {
                                Ok(FoundFace {
                                    area: FaceBox { x: r.get(0)?, y: r.get(1)?, w: r.get(2)?, h: r.get(3)? },
                                    score: r.get(4)?,
                                    quality: r.get(5)?,
                                    print: r.get(6)?,
                                })
                            })?;
                            Ok((sha, f.collect::<rusqlite::Result<_>>()?))
                        })
                        .collect()
                };
                read().map_err(core)?
            };
            if batch.is_empty() {
                break;
            }
            let at = now_ms();
            self.within(|tx| {
                for (sha, f) in &batch {
                    tx.prepare_cached("INSERT OR REPLACE INTO share_faces VALUES(?, ?, ?, ?, 0)")?.execute(params![sha, MODEL, scan_json(f).to_string(), at])?;
                }
                Ok(())
            })?;
        }
        loop {
            let mut part: Vec<ChangeIn> = vec![];
            {
                let c = lock(&self.reader);
                let mut fill = || -> rusqlite::Result<()> {
                    let mut s = c.prepare_cached("SELECT sha, data, at FROM share_faces WHERE sent = 0 LIMIT 500")?;
                    let mut rows = s.query([])?;
                    let mut size = 0;
                    while let Some(r) = rows.next()? {
                        let data: String = r.get(1)?;
                        size += data.len() + 150;
                        // NAS menolak permintaan yang lebih besar dari 2 MB.
                        if size > 1 << 20 && !part.is_empty() {
                            break;
                        }
                        part.push(ChangeIn { kind: SCAN.into(), key: r.get(0)?, value: serde_json::from_str(&data).unwrap_or_default(), at: r.get(2)? });
                    }
                    Ok(())
                };
                fill().map_err(core)?;
            }
            if part.is_empty() {
                return Ok(());
            }
            let sent: Vec<String> = part.iter().map(|p| p.key.clone()).collect();
            nas.put_changes(part)?;
            self.within(|tx| {
                for s in &sent {
                    tx.prepare_cached("UPDATE share_faces SET sent = 1 WHERE sha = ?")?.execute([s])?;
                }
                Ok(())
            })?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teks_bolak_balik() {
        for n in [0usize, 1, 2, 3, 127, 128] {
            let b: Vec<u8> = (0..n).map(|i| (i * 37 + 5) as u8).collect();
            assert_eq!(from_text(&to_text(&b)).unwrap(), b);
        }
        assert_eq!(to_text(b"Man"), "TWFu");
        assert_eq!(to_text(b"Ma"), "TWE=");
        assert!(from_text("*").is_none());
    }

    #[test]
    fn hasil_pindai_bolak_balik() {
        let f = FoundFace { area: FaceBox { x: 0.1, y: 0.2, w: 0.3, h: 0.25 }, score: 0.95, quality: 0.5, print: (0..PRINT as u8).collect() };
        let v = scan_json(std::slice::from_ref(&f)).to_string();
        let back = scan_read(&v).unwrap();
        assert_eq!((back.len(), back[0].area, &back[0].print), (1, f.area, &f.print));
        assert!(scan_read(&v.replace("\"model\":1", "\"model\":999")).is_none());
        assert!(scan_read(&v.replace("0.1", "\"salah\"")).is_none());
        assert_eq!(scan_read(r#"{"model":1,"faces":[]}"#).unwrap().len(), 0);
    }
}
