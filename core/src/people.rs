//! Orang: kelompok wajah, nama, dan koreksi pengguna.
//!
//! `face` adalah hasil pindai dan boleh dihitung ulang kapan saja. Keputusan pengguna ada di tempat lain dan
//! selalu menang: `person` (nama, sembunyi, sematan, gabungan), `face_mark` (ini dia, ini bukan dia, bukan
//! wajah), dan `person_apart` (dua orang yang berbeda). Ketiganya memakai nomor acak dan waktu perubahan,
//! supaya bisa disamakan antar perangkat menurut docs/aturan-nas.md.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::face::{FaceBox, FoundFace, MODEL, PRINT, group};
use crate::library::{SHOWN, lock};
use crate::remote::OWN;
use crate::{PhotoIndex, Result};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS person(
  id INTEGER PRIMARY KEY AUTOINCREMENT, uid TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
  name TEXT NOT NULL DEFAULT '', hidden INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
  cover INTEGER REFERENCES photo(id) ON DELETE SET NULL,
  merged INTEGER REFERENCES person(id) ON DELETE CASCADE,
  changed INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS face(
  id INTEGER PRIMARY KEY AUTOINCREMENT, photo_id INTEGER NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
  x REAL NOT NULL, y REAL NOT NULL, w REAL NOT NULL, h REAL NOT NULL,
  score REAL NOT NULL, quality REAL NOT NULL, rank REAL NOT NULL, print BLOB,
  person_id INTEGER REFERENCES person(id) ON DELETE SET NULL,
  fixed INTEGER NOT NULL DEFAULT 0, dropped INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS face_photo ON face(photo_id);
CREATE INDEX IF NOT EXISTS face_person ON face(person_id, photo_id) WHERE person_id IS NOT NULL AND dropped = 0;
CREATE TABLE IF NOT EXISTS face_scan(photo_id INTEGER PRIMARY KEY REFERENCES photo(id) ON DELETE CASCADE,
  modified INTEGER NOT NULL, model INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS face_mark(
  uid TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))), photo_id INTEGER NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
  x REAL NOT NULL, y REAL NOT NULL, w REAL NOT NULL, h REAL NOT NULL,
  person_id INTEGER REFERENCES person(id) ON DELETE CASCADE, yes INTEGER NOT NULL,
  void INTEGER NOT NULL DEFAULT 0, changed INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS face_mark_photo ON face_mark(photo_id);
CREATE TABLE IF NOT EXISTS person_apart(a INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
  b INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE, changed INTEGER NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS person_hint(a INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
  b INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE, near REAL NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
";

pub(crate) fn prepare(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(SCHEMA)
}

/// Foto yang isinya boleh muncul di Orang. Arsip ikut, folder terkunci dan folder yang disembunyikan tidak.
fn seen() -> String {
    SHOWN.replace(" AND p.archived = 0", "")
}

/// Yang dipindai: foto diam, bukan tangkapan layar.
fn scannable() -> String {
    format!("{} AND p.video = 0 AND p.screenshot = 0 AND p.mime LIKE 'image/%' AND p.mime NOT IN ('image/gif', 'image/svg+xml')", seen())
}

/// Kelompok tanpa nama yang lebih kecil dari ini biasanya orang lewat.
const MIN_UNNAMED: i64 = 3;

#[derive(Debug, Clone, uniffi::Record)]
pub struct Person {
    pub id: i64,
    /// Nomor yang sama di semua perangkat, dipakai aturan album pintar.
    pub uid: String,
    /// Kosong kalau belum bernama.
    pub name: String,
    pub hidden: bool,
    pub pinned: bool,
    pub count: i64,
    pub face_id: i64,
    pub photo_id: i64,
    pub area: FaceBox,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PhotoFace {
    pub id: i64,
    pub area: FaceBox,
    pub person_id: Option<i64>,
    pub name: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PersonPair {
    pub a: Person,
    pub b: Person,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PendingFace {
    pub id: i64,
    pub media_id: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FaceRow {
    pub photo_id: i64,
    pub faces: Vec<FoundFace>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, uniffi::Record)]
pub struct FaceProgress {
    pub left: i64,
    pub total: i64,
}

type FaceState = (i64, Option<i64>, bool, bool);
type PersonState = (i64, String, bool, bool, Option<i64>, Option<i64>);

/// Keadaan sebelum satu perubahan, untuk Urungkan.
#[derive(uniffi::Object)]
pub struct PeopleUndo {
    faces: Vec<FaceState>,
    people: Vec<PersonState>,
    /// Orang dan wajah yang baru dibuat oleh perubahan itu.
    made: Vec<i64>,
    drawn: Vec<i64>,
    marks: Vec<String>,
    apart: Option<(i64, i64)>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn area(r: &Row, at: usize) -> rusqlite::Result<FaceBox> {
    Ok(FaceBox { x: r.get(at)?, y: r.get(at + 1)?, w: r.get(at + 2)?, h: r.get(at + 3)? })
}

fn unpack(blob: &[u8]) -> Option<group::Print> {
    let mut v: group::Print = [0.0; PRINT];
    if blob.len() != PRINT {
        return None;
    }
    v.iter_mut().zip(blob).for_each(|(a, b)| *a = f32::from(*b as i8));
    let n = v.iter().map(|a| a * a).sum::<f32>().sqrt();
    (n > 0.0).then(|| v.map(|a| a / n))
}

/// Mengumpulkan yang akan berubah, lalu mencatat setiap keputusan.
struct Edit<'a> {
    tx: Transaction<'a>,
    at: i64,
    undo: PeopleUndo,
}

impl<'a> Edit<'a> {
    fn start(c: &'a mut Connection) -> Result<Self> {
        let undo = PeopleUndo { faces: vec![], people: vec![], made: vec![], drawn: vec![], marks: vec![], apart: None };
        Ok(Self { tx: c.transaction()?, at: now(), undo })
    }

    fn done(self) -> Result<PeopleUndo> {
        self.tx.commit()?;
        Ok(self.undo)
    }

    fn keep_face(&mut self, id: i64) -> Result<()> {
        let s = self.tx.query_row("SELECT id, person_id, fixed, dropped FROM face WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        self.undo.faces.push(s);
        Ok(())
    }

    fn keep_person(&mut self, id: i64) -> Result<()> {
        let s = self.tx.query_row("SELECT id, name, hidden, pinned, cover, merged FROM person WHERE id = ?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?;
        self.undo.people.push(s);
        Ok(())
    }

    fn new_person(&mut self, name: &str) -> Result<i64> {
        self.tx.execute("INSERT INTO person(name, changed) VALUES(?, ?)", params![name.trim(), self.at])?;
        let id = self.tx.last_insert_rowid();
        self.undo.made.push(id);
        Ok(id)
    }

    /// Orangnya jadi keputusan pengguna, jadi tidak lagi dilebur sendiri dan ikut disamakan ke perangkat lain.
    fn touch(&self, person: i64) -> Result<()> {
        self.tx.execute("UPDATE person SET changed = ? WHERE id = ?", [self.at, person])?;
        Ok(())
    }

    fn mark(&mut self, face: i64, person: Option<i64>, yes: bool) -> Result<()> {
        let uid = self.tx.query_row(
            "INSERT INTO face_mark(photo_id, x, y, w, h, person_id, yes, changed) SELECT photo_id, x, y, w, h, ?2, ?3, ?4 FROM face WHERE id = ?1 RETURNING uid",
            params![face, person, yes, self.at],
            |r| r.get(0),
        )?;
        self.undo.marks.push(uid);
        Ok(())
    }
}

#[uniffi::export]
impl PhotoIndex {
    // --- Memindai ---

    /// Foto yang wajahnya belum dicari, terbaru lebih dulu.
    pub fn pending_faces(&self, limit: u32) -> Result<Vec<PendingFace>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT p.id, p.media_id FROM photo p LEFT JOIN face_scan s ON s.photo_id = p.id
             WHERE {} AND {OWN} AND (s.photo_id IS NULL OR s.modified <> p.modified OR s.model <> {MODEL}) ORDER BY p.taken DESC, p.id DESC LIMIT ?",
            scannable()
        ))?;
        Ok(s.query_map([limit], |r| Ok(PendingFace { id: r.get(0)?, media_id: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn face_progress(&self) -> Result<FaceProgress> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT TOTAL(s.photo_id IS NULL OR s.modified <> p.modified OR s.model <> {MODEL}), COUNT(*) FROM photo p LEFT JOIN face_scan s ON s.photo_id = p.id WHERE {} AND {OWN}",
            scannable()
        ))?;
        Ok(s.query_row([], |r| Ok(FaceProgress { left: r.get::<_, f64>(0)? as i64, total: r.get(1)? }))?)
    }

    /// Menyimpan hasil pindai. Foto yang gagal dibuka dikirim tanpa wajah, supaya tidak dicoba terus.
    pub fn store_faces(&self, rows: Vec<FaceRow>) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for r in &rows {
            let Some((modified, w, h)) = tx
                .prepare_cached("SELECT modified, width, height FROM photo WHERE id = ?")?
                .query_row([r.photo_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))
                .optional()?
            else {
                continue;
            };
            // Wajah di tempat yang sama tetap milik orang yang sama.
            let old: Vec<(FaceBox, Option<i64>)> = tx
                .prepare_cached("SELECT x, y, w, h, person_id FROM face WHERE photo_id = ?")?
                .query_map([r.photo_id], |r| Ok((area(r, 0)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            tx.prepare_cached("DELETE FROM face WHERE photo_id = ?")?.execute([r.photo_id])?;
            for f in &r.faces {
                let a = f.area;
                let person = old.iter().find(|o| o.0.overlap(&a) > 0.4).and_then(|o| o.1);
                let side = (f64::from(a.w) * w).min(f64::from(a.h) * h).max(1.0);
                let rank = f64::from(f.quality + 0.05) * side.min(600.0).sqrt();
                tx.prepare_cached("INSERT INTO face(photo_id, x, y, w, h, score, quality, rank, print, person_id) VALUES(?,?,?,?,?,?,?,?,?,?)")?
                    .execute(params![r.photo_id, a.x, a.y, a.w, a.h, f.score, f.quality, rank, f.print, person])?;
            }
            apply_marks(&tx, r.photo_id)?;
            tx.prepare_cached("INSERT OR REPLACE INTO face_scan VALUES(?, ?, ?)")?.execute(params![r.photo_id, modified, MODEL])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Mengelompokkan wajah yang belum punya orang. Mengembalikan jumlah wajah yang mendapat tempat.
    pub fn regroup(&self) -> Result<u32> {
        let mut placed = 0;
        // Putaran kedua melihat kelompok yang baru saja dibuat.
        for _ in 0..2 {
            let (ids, items, rules) = self.group_input()?;
            let o = group::group(&items, &rules);
            let mut c = lock(&self.writer);
            let tx = c.transaction()?;
            for (from, to) in &o.merged {
                // Kalau sejak tadi diberi nama atau digabung pengguna, biarkan.
                let still: bool = tx.query_row("SELECT COUNT(*) = 2 FROM person WHERE merged IS NULL AND (id = ?2 OR (id = ?1 AND changed = 0))", [from, to], |r| r.get(0))?;
                if still {
                    tx.execute("UPDATE face SET person_id = ?2 WHERE person_id = ?1", [from, to])?;
                    tx.execute("DELETE FROM person WHERE id = ?", [from])?;
                }
            }
            {
                let mut set = tx.prepare_cached(
                    "UPDATE face SET person_id = ?2 WHERE id = ?1 AND person_id IS NULL AND dropped = 0 AND EXISTS(SELECT 1 FROM person WHERE id = ?2 AND merged IS NULL)",
                )?;
                for (i, p) in &o.joined {
                    placed += set.execute([ids[*i], *p])? as u32;
                }
                for g in &o.fresh {
                    tx.execute("INSERT INTO person DEFAULT VALUES", [])?;
                    let p = tx.last_insert_rowid();
                    for i in g {
                        placed += set.execute([ids[*i], p])? as u32;
                    }
                }
            }
            tx.execute("DELETE FROM person_hint", [])?;
            for (a, b, near) in o.hints.iter().take(200) {
                tx.execute("INSERT OR IGNORE INTO person_hint SELECT ?1, ?2, ?3 WHERE (SELECT COUNT(*) FROM person WHERE id IN (?1, ?2)) = 2", params![a, b, near])?;
            }
            tx.execute(
                "DELETE FROM person WHERE changed = 0 AND NOT EXISTS(SELECT 1 FROM face WHERE person_id = person.id) AND NOT EXISTS(SELECT 1 FROM face_mark WHERE person_id = person.id)",
                [],
            )?;
            tx.commit()?;
            if o.fresh.is_empty() && o.merged.is_empty() {
                break;
            }
        }
        Ok(placed)
    }

    // --- Membaca ---

    /// Yang disematkan dulu, lalu yang bernama, lalu yang fotonya paling banyak.
    pub fn people(&self) -> Result<Vec<Person>> {
        people(&lock(&self.reader), None)
    }

    pub fn person(&self, id: i64) -> Result<Option<Person>> {
        Ok(people(&lock(&self.reader), Some(id))?.pop())
    }

    /// Orang yang sering satu foto dengan `id`.
    pub fn seen_with(&self, id: i64, limit: u32) -> Result<Vec<i64>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT o.person_id FROM face f JOIN face o ON o.photo_id = f.photo_id AND o.person_id <> f.person_id AND o.dropped = 0
             JOIN person q ON q.id = o.person_id AND q.name <> '' AND q.hidden = 0 JOIN photo p ON p.id = f.photo_id
             WHERE f.person_id = ? AND f.dropped = 0 AND {} GROUP BY o.person_id ORDER BY COUNT(DISTINCT f.photo_id) DESC, o.person_id LIMIT ?",
            seen()
        ))?;
        Ok(s.query_map(params![id, limit], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn faces(&self, photo_id: i64) -> Result<Vec<PhotoFace>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT f.id, f.x, f.y, f.w, f.h, f.person_id, IFNULL(q.name, '') FROM face f LEFT JOIN person q ON q.id = f.person_id
             WHERE f.photo_id = ? AND f.dropped = 0 ORDER BY f.x",
        )?;
        let v = s.query_map([photo_id], |r| Ok(PhotoFace { id: r.get(0)?, area: area(r, 1)?, person_id: r.get(5)?, name: r.get(6)? }))?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    /// Pasangan yang mungkin orang yang sama, untuk ditanyakan ke pengguna.
    pub fn person_hints(&self, limit: u32) -> Result<Vec<PersonPair>> {
        let c = lock(&self.reader);
        let all: HashMap<i64, Person> = people(&c, None)?.into_iter().filter(|p| !p.hidden).map(|p| (p.id, p)).collect();
        let mut s = c.prepare_cached("SELECT a, b FROM person_hint ORDER BY near DESC")?;
        let pairs: Vec<(i64, i64)> = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let pairs = pairs.into_iter().filter_map(|(a, b)| Some((all.get(&a)?, all.get(&b)?)));
        // Yang belum bernama ditaruh di depan, karena dialah yang akan melebur.
        Ok(pairs.map(|(a, b)| if a.name.is_empty() { (a, b) } else { (b, a) }).take(limit as usize).map(|(a, b)| PersonPair { a: a.clone(), b: b.clone() }).collect())
    }

    // --- Keputusan pengguna. Semuanya bisa diurungkan lewat `undo_people`. ---

    pub fn name_person(&self, id: i64, name: String) -> Result<PeopleUndo> {
        self.change_person(id, "UPDATE person SET name = ?1 WHERE id = ?2", name.trim())
    }

    pub fn set_person_hidden(&self, id: i64, on: bool) -> Result<PeopleUndo> {
        self.change_person(id, "UPDATE person SET hidden = ?1 WHERE id = ?2", on)
    }

    pub fn set_person_pinned(&self, id: i64, on: bool) -> Result<PeopleUndo> {
        self.change_person(id, "UPDATE person SET pinned = ?1 WHERE id = ?2", on)
    }

    pub fn set_person_cover(&self, id: i64, photo_id: i64) -> Result<PeopleUndo> {
        self.change_person(id, "UPDATE person SET cover = ?1 WHERE id = ?2", photo_id)
    }

    /// Semua wajah `from` jadi milik `to`. Kalau `to` belum bernama, nama `from` yang dipakai.
    pub fn merge_people(&self, from: Vec<i64>, to: i64) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        e.keep_person(to)?;
        for f in from.into_iter().filter(|f| *f != to) {
            e.keep_person(f)?;
            let faces: Vec<FaceState> = e
                .tx
                .prepare_cached("SELECT id, person_id, fixed, dropped FROM face WHERE person_id = ?")?
                .query_map([f], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            e.undo.faces.extend(faces);
            e.tx.execute("UPDATE face SET person_id = ?2 WHERE person_id = ?1", [f, to])?;
            e.tx.execute(
                "UPDATE person SET name = IIF(name = '', (SELECT name FROM person WHERE id = ?1), name), pinned = MAX(pinned, (SELECT pinned FROM person WHERE id = ?1)) WHERE id = ?2",
                [f, to],
            )?;
            e.tx.execute("UPDATE person SET merged = ?2 WHERE id = ?1", [f, to])?;
            e.tx.execute("DELETE FROM person_hint WHERE a = ?1 OR b = ?1", [f])?;
            e.touch(f)?;
        }
        e.touch(to)?;
        e.done()
    }

    /// Jawaban "bukan orang yang sama" untuk satu pasangan.
    pub fn keep_apart(&self, a: i64, b: i64) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        let (a, b) = (a.min(b), a.max(b));
        e.tx.execute("INSERT OR REPLACE INTO person_apart VALUES(?, ?, ?)", [a, b, e.at])?;
        e.tx.execute("DELETE FROM person_hint WHERE a = ? AND b = ?", [a, b])?;
        // Supaya jawabannya tidak hilang, keduanya tidak lagi boleh dilebur atau dihapus sendiri.
        for p in [a, b] {
            e.keep_person(p)?;
            e.touch(p)?;
        }
        e.undo.apart = Some((a, b));
        e.done()
    }

    /// Wajah ini adalah `person`, atau orang baru bernama `name`.
    pub fn set_face_person(&self, face_id: i64, person: Option<i64>, name: String) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        e.keep_face(face_id)?;
        let old = e.undo.faces[0].1;
        let to = match person {
            Some(p) => p,
            None => e.new_person(&name)?,
        };
        if let Some(o) = old.filter(|o| *o != to) {
            e.mark(face_id, Some(o), false)?;
        }
        e.mark(face_id, Some(to), true)?;
        e.tx.execute("UPDATE face SET person_id = ?2, fixed = 1, dropped = 0 WHERE id = ?1", [face_id, to])?;
        e.touch(to)?;
        e.done()
    }

    /// "Ini bukan dia": wajahnya lepas dan tidak akan masuk ke orang itu lagi.
    pub fn reject_face(&self, face_id: i64) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        e.keep_face(face_id)?;
        if let Some(p) = e.undo.faces[0].1 {
            e.mark(face_id, Some(p), false)?;
            e.tx.execute("UPDATE face SET person_id = NULL, fixed = 0 WHERE id = ?", [face_id])?;
        }
        e.done()
    }

    /// Bukan wajah, atau tidak perlu ditandai.
    pub fn drop_face(&self, face_id: i64) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        e.keep_face(face_id)?;
        e.mark(face_id, None, false)?;
        e.tx.execute("UPDATE face SET dropped = 1 WHERE id = ?", [face_id])?;
        e.done()
    }

    /// Wajah yang kotaknya digambar sendiri. `found` ada isinya kalau pengenal wajah juga melihatnya di situ.
    pub fn draw_face(&self, photo_id: i64, area: FaceBox, found: Option<FoundFace>, person: Option<i64>, name: String) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        let to = match person {
            Some(p) => p,
            None => e.new_person(&name)?,
        };
        let (score, quality, print) = found.map_or((0.0, 0.0, None), |f| (f.score, f.quality, Some(f.print)));
        e.tx.execute(
            "INSERT INTO face(photo_id, x, y, w, h, score, quality, rank, print, person_id, fixed) VALUES(?,?,?,?,?,?,?,?,?,?,1)",
            params![photo_id, area.x, area.y, area.w, area.h, score, quality, f64::from(quality) + 0.5, print, to],
        )?;
        let face = e.tx.last_insert_rowid();
        e.undo.drawn.push(face);
        e.mark(face, Some(to), true)?;
        e.touch(to)?;
        e.done()
    }

    pub fn undo_people(&self, undo: &PeopleUndo) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        let at = now();
        for m in &undo.marks {
            tx.execute("UPDATE face_mark SET void = 1, changed = ? WHERE uid = ?", params![at, m])?;
        }
        for f in &undo.drawn {
            tx.execute("DELETE FROM face WHERE id = ?", [f])?;
        }
        for (id, name, hidden, pinned, cover, merged) in &undo.people {
            tx.execute("UPDATE person SET name=?2, hidden=?3, pinned=?4, cover=?5, merged=?6, changed=?7 WHERE id=?1", params![id, name, hidden, pinned, cover, merged, at])?;
        }
        for (id, person, fixed, dropped) in &undo.faces {
            tx.execute("UPDATE face SET person_id = ?2, fixed = ?3, dropped = ?4 WHERE id = ?1", params![id, person, fixed, dropped])?;
        }
        if let Some((a, b)) = undo.apart {
            tx.execute("DELETE FROM person_apart WHERE a = ? AND b = ?", [a, b])?;
        }
        for p in &undo.made {
            tx.execute("DELETE FROM person WHERE id = ?", [p])?;
        }
        tx.commit()?;
        Ok(())
    }
}

/// Dipakai aplikasi komputer, yang memegang semua fotonya di memori.
impl PhotoIndex {
    /// Pasangan nomor orang dan nomor foto, untuk semua orang sekaligus.
    pub fn people_photos(&self) -> Result<Vec<(i64, i64)>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT DISTINCT f.person_id, f.photo_id FROM face f JOIN photo p ON p.id = f.photo_id WHERE f.person_id IS NOT NULL AND f.dropped = 0 AND {} ORDER BY 1",
            seen()
        ))?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// `uid` orang yang sudah digabung, dan `uid` orang yang sekarang mewakilinya.
    pub fn person_aliases(&self) -> Result<Vec<(String, String)>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "WITH RECURSIVE up(uid, at, merged) AS (SELECT uid, id, merged FROM person WHERE merged IS NOT NULL
               UNION SELECT up.uid, q.id, q.merged FROM up JOIN person q ON q.id = up.merged)
             SELECT up.uid, q.uid FROM up JOIN person q ON q.id = up.at WHERE up.merged IS NULL",
        )?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Foto ini perlu dicari wajahnya.
    pub fn needs_faces(&self, photo_id: i64) -> Result<bool> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT 1 FROM photo p LEFT JOIN face_scan s ON s.photo_id = p.id WHERE p.id = ? AND {} AND (s.photo_id IS NULL OR s.modified <> p.modified OR s.model <> {MODEL})",
            scannable()
        ))?;
        Ok(s.exists([photo_id])?)
    }
}

impl PhotoIndex {
    fn change_person(&self, id: i64, sql: &str, value: impl rusqlite::ToSql) -> Result<PeopleUndo> {
        let mut c = lock(&self.writer);
        let mut e = Edit::start(&mut c)?;
        e.keep_person(id)?;
        e.tx.execute(sql, params![value, id])?;
        e.touch(id)?;
        e.done()
    }

    fn group_input(&self) -> Result<(Vec<i64>, Vec<group::Item>, group::Rules)> {
        let c = lock(&self.reader);
        let mut no: HashMap<i64, Vec<(FaceBox, i64)>> = HashMap::new();
        let mut s = c.prepare_cached("SELECT photo_id, x, y, w, h, person_id FROM face_mark WHERE yes = 0 AND void = 0 AND person_id IS NOT NULL")?;
        for r in s.query_map([], |r| Ok((r.get::<_, i64>(0)?, area(r, 1)?, r.get::<_, i64>(5)?)))? {
            let (photo, a, p) = r?;
            no.entry(photo).or_default().push((a, p));
        }
        let merged: HashMap<i64, i64> =
            c.prepare_cached("SELECT id, merged FROM person WHERE merged IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let root = |mut p: i64| {
            for _ in 0..64 {
                match merged.get(&p) {
                    Some(q) => p = *q,
                    None => break,
                }
            }
            p
        };
        let mut ids = vec![];
        let mut items = vec![];
        let mut s = c.prepare_cached(
            "SELECT f.id, f.photo_id, f.x, f.y, f.w, f.h, f.quality, f.print, f.person_id FROM face f JOIN photo p ON p.id = f.photo_id
             WHERE f.dropped = 0 AND f.print IS NOT NULL AND p.gone = 0 AND p.trashed = 0 ORDER BY f.id",
        )?;
        let mut rows = s.query([])?;
        while let Some(r) = rows.next()? {
            let Some(print) = unpack(r.get_ref(7)?.as_blob().unwrap_or_default()) else { continue };
            let (photo, a) = (r.get(1)?, area(r, 2)?);
            let not = no.get(&photo).map_or(vec![], |v| v.iter().filter(|m| m.0.overlap(&a) > 0.4).map(|m| root(m.1)).collect());
            ids.push(r.get(0)?);
            items.push(group::Item { print, photo, person: r.get(8)?, quality: r.get(6)?, not });
        }
        let free: HashSet<i64> = c.prepare_cached("SELECT id FROM person WHERE changed = 0")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let apart: HashSet<(i64, i64)> = c
            .prepare_cached("SELECT a, b FROM person_apart")?
            .query_map([], |r| Ok((root(r.get(0)?), root(r.get(1)?))))?
            .map(|r| r.map(|(a, b)| (a.min(b), a.max(b))))
            .collect::<rusqlite::Result<_>>()?;
        Ok((ids, items, group::Rules { free, apart }))
    }
}

/// Keputusan lama dipasang lagi pada hasil pindai yang baru. Yang terakhir berlaku.
pub(crate) fn apply_marks(tx: &Transaction, photo: i64) -> Result<()> {
    let faces: Vec<(i64, FaceBox)> =
        tx.prepare_cached("SELECT id, x, y, w, h FROM face WHERE photo_id = ?")?.query_map([photo], |r| Ok((r.get(0)?, area(r, 1)?)))?.collect::<rusqlite::Result<_>>()?;
    let marks: Vec<(FaceBox, Option<i64>, bool)> = tx
        .prepare_cached("SELECT x, y, w, h, person_id, yes FROM face_mark WHERE photo_id = ? AND void = 0 ORDER BY changed, rowid")?
        .query_map([photo], |r| Ok((area(r, 0)?, r.get(4)?, r.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (a, person, yes) in marks {
        let person = match person {
            Some(p) => Some(tx.query_row(
                "WITH RECURSIVE up(id, merged) AS (SELECT id, merged FROM person WHERE id = ? UNION SELECT p.id, p.merged FROM person p JOIN up ON p.id = up.merged)
                 SELECT id FROM up WHERE merged IS NULL",
                [p],
                |r| r.get::<_, i64>(0),
            )?),
            None => None,
        };
        let hit = faces.iter().map(|f| (f.1.overlap(&a), f.0)).filter(|f| f.0 > 0.4).max_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1);
        match (hit, person) {
            (Some(f), Some(p)) if yes => tx.execute("UPDATE face SET person_id = ?2, fixed = 1, dropped = 0 WHERE id = ?1", [f, p])?,
            (Some(f), Some(p)) => tx.execute("UPDATE face SET person_id = NULL, fixed = 0 WHERE id = ?1 AND person_id = ?2", [f, p])?,
            (Some(f), None) => tx.execute("UPDATE face SET dropped = 1 WHERE id = ?", [f])?,
            (None, Some(p)) if yes => tx.execute(
                "INSERT INTO face(photo_id, x, y, w, h, score, quality, rank, person_id, fixed) VALUES(?,?,?,?,?,0,0,0.5,?,1)",
                params![photo, a.x, a.y, a.w, a.h, p],
            )?,
            _ => 0,
        };
    }
    Ok(())
}

fn people(c: &Connection, only: Option<i64>) -> Result<Vec<Person>> {
    // SQLite mengambil kolom wajah dari baris yang sama dengan MAX().
    let mut s = c.prepare_cached(&format!(
        "SELECT q.id, q.name, q.hidden, q.pinned, COUNT(DISTINCT f.photo_id) AS n, f.id, f.photo_id, f.x, f.y, f.w, f.h, MAX(f.rank + IIF(q.cover = f.photo_id, 1000000, 0)), q.uid
         FROM person q JOIN face f ON f.person_id = q.id AND f.dropped = 0 JOIN photo p ON p.id = f.photo_id
         WHERE {} AND (?1 IS NULL OR q.id = ?1) GROUP BY q.id
         HAVING ?1 IS NOT NULL OR n >= {MIN_UNNAMED} OR q.name <> '' OR q.pinned = 1 OR q.hidden = 1
         ORDER BY q.pinned DESC, q.name <> '' DESC, n DESC, q.id",
        seen()
    ))?;
    let v = s.query_map([only], |r| {
        Ok(Person {
            id: r.get(0)?,
            name: r.get(1)?,
            hidden: r.get(2)?,
            pinned: r.get(3)?,
            count: r.get(4)?,
            face_id: r.get(5)?,
            photo_id: r.get(6)?,
            area: area(r, 7)?,
            uid: r.get(12)?,
        })
    })?;
    Ok(v.collect::<rusqlite::Result<_>>()?)
}

/// Syarat untuk foto yang memuat orang ini.
pub(crate) fn with_person(id: i64) -> String {
    format!("{} AND p.id IN (SELECT photo_id FROM face WHERE person_id = {id} AND dropped = 0)", seen())
}

/// Sama, tapi menurut `uid` yang diisi lewat `?`. Orang yang sudah digabung diikuti ke tujuannya.
pub(crate) const WITH_UID: &str = "p.id IN (SELECT photo_id FROM face WHERE dropped = 0 AND person_id = (WITH RECURSIVE up(id, merged) AS (
   SELECT id, merged FROM person WHERE uid = ? UNION SELECT q.id, q.merged FROM person q JOIN up ON q.id = up.merged) SELECT id FROM up WHERE merged IS NULL))";
