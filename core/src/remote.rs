//! Foto yang hanya ada di NAS, ditampilkan di HP bersama foto HP-nya sendiri.
//!
//! Daftarnya disalin ke indeks yang sama, dengan folder yang diawali `nas:/` dan nomor media negatif supaya tidak
//! pernah bertabrakan dengan nomor dari Android. Isinya baru diambil saat dibutuhkan. Foto yang juga ada di HP,
//! termasuk yang sedang di tempat sampah HP, tidak ditampilkan dua kali.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::Ordering::SeqCst;

use potretku_sync::client::{Fault, Nas};
use potretku_sync::wire::NasPhoto;
use rusqlite::{Connection, OptionalExtension, params};

use crate::library::lock;
use crate::sync::{FRESH, now};
use crate::{KnownFile, MediaItem, Meta, MetaRow, PhotoIndex, Result, SyncError};

/// Awalan folder foto yang ada di NAS.
pub const ON_NAS: &str = "nas:/";

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS nas_photo(sha TEXT PRIMARY KEY, media INTEGER NOT NULL UNIQUE, size INTEGER NOT NULL, thumbs INTEGER NOT NULL,
  data TEXT NOT NULL, fresh INTEGER NOT NULL DEFAULT 1) WITHOUT ROWID;
";

/// Foto NAS di HP dikerjakan lewat jalur lain, jadi tidak ikut dibaca, dipindai, atau dikirim seperti foto HP.
pub(crate) const OWN: &str = "p.media_id NOT IN (SELECT media FROM nas_photo)";

const SHOW: &str = "nas.tampil";
/// Nomor urut terakhir yang sudah diterima, didahului nama pustakanya.
const CURSOR: &str = "nas.sampai";
/// Nama NAS yang dipakai sebagai nama folder.
const NAMED: &str = "nas.disusun";

/// Folder yang tampil di Potretku: kunci dan namanya. Susunan tahun dan bulan tidak dijadikan ratusan folder.
pub fn nas_folder(root: &str, path: &str, nas: &str) -> (String, String) {
    let mut d: Vec<&str> = path.split('/').collect();
    d.pop();
    while d.last().is_some_and(|x| x.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))) {
        d.pop();
    }
    let key = format!("{ON_NAS}{root}/{}", d.join("/"));
    let name = d.last().map_or_else(|| if root == "new" { format!("Foto di {nas}") } else { root.to_string() }, |d| d.to_string());
    (key, name)
}

/// Selalu negatif, dan selalu sama untuk teks yang sama.
fn number(text: &str) -> i64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in text.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    -((h >> 2) as i64) - 2
}

/// Nomor media untuk foto NAS, dari 60 bit pertama SHA-256-nya.
fn media_of(sha: &str) -> i64 {
    sha.get(..15).and_then(|s| i64::from_str_radix(s, 16).ok()).map_or_else(|| number(sha), |n| -n - 2)
}

fn item(p: &NasPhoto, media: i64, nas: &str) -> Option<(MediaItem, Meta)> {
    let f = p.files.first()?;
    let name = f.path.rsplit('/').next()?.to_string();
    let (key, bucket) = nas_folder(&f.root, &f.path, nas);
    let whole = format!("{}/{}", f.root, f.path);
    let side = |v: Option<u32>| v.unwrap_or(0).min(1 << 20) as i32;
    let item = MediaItem {
        media_id: media,
        bucket_id: number(&key),
        bucket,
        path: format!("{ON_NAS}{}", &whole[..whole.len() - name.len()]),
        name,
        mime: p.mime.clone(),
        size: p.size as i64,
        width: side(p.width),
        height: side(p.height),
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

/// Yang perlu diketahui HP untuk membuka satu foto NAS.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NasRef {
    pub sha: String,
    pub name: String,
    pub mime: String,
    pub size: i64,
    /// Sudah ada perangkat yang membuat gambar kecilnya.
    pub thumbs: bool,
}

#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct NasDropped {
    pub done: u32,
    /// Alasan untuk yang tidak dikerjakan, tanpa yang berulang.
    pub kept: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NasTrashed {
    pub sha: String,
    pub name: String,
    pub size: i64,
    /// Detik Unix.
    pub at: i64,
    /// Kapan dihapus selamanya. `None` kalau disimpan terus.
    pub until: Option<i64>,
}

fn dropped(r: potretku_sync::wire::TrashReply) -> NasDropped {
    let mut kept: Vec<String> = r.kept.into_iter().map(|k| k.why).collect();
    kept.sort();
    kept.dedup();
    NasDropped { done: r.done.len() as u32, kept }
}

fn row(c: &Connection, media: i64) -> Result<Option<(String, bool, NasPhoto)>> {
    let r: Option<(String, bool, String)> =
        c.prepare_cached("SELECT sha, thumbs, data FROM nas_photo WHERE media = ?")?.query_row([media], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    Ok(r.and_then(|(sha, thumbs, data)| Some((sha, thumbs, serde_json::from_str(&data).ok()?))))
}

fn missing() -> SyncError {
    SyncError::Shown { text: "Foto ini sudah tidak ada di NAS.".into() }
}

impl PhotoIndex {
    /// Menerima daftar foto yang berubah di NAS sejak terakhir. Benar kalau ada yang baru.
    pub(crate) fn receive(&self, nas: &Nas) -> std::result::Result<bool, SyncError> {
        let _one = self.listing.lock().unwrap_or_else(|e| e.into_inner());
        let library = nas.status()?.library;
        let known = self.setting(CURSOR.into())?.unwrap_or_default();
        let mut after: i64 = known.split_once(' ').filter(|k| k.0 == library).and_then(|k| k.1.parse().ok()).unwrap_or(0);
        if after == 0 {
            // NAS lain atau datanya dibuat ulang, jadi nomor urut yang lama tidak berlaku.
            self.within(|tx| Ok(tx.execute_batch("DELETE FROM nas_photo")?))?;
        }
        let mut any = false;
        loop {
            let page = nas.photos(after)?;
            any |= !page.photos.is_empty();
            let more = page.more && page.next > after;
            after = page.next;
            self.within(|tx| {
                for p in &page.photos {
                    if p.gone || p.files.is_empty() {
                        tx.prepare_cached("DELETE FROM nas_photo WHERE sha = ?")?.execute([&p.sha256])?;
                        // Dibuang atau hilang dari NAS, jadi yang masih ada di HP tidak boleh lagi disebut aman.
                        tx.prepare_cached("UPDATE sync_item SET safe = 0, path = NULL WHERE sha = ? AND safe = 1")?.execute([&p.sha256])?;
                    } else {
                        let data = serde_json::to_string(p).unwrap_or_default();
                        tx.prepare_cached("INSERT OR REPLACE INTO nas_photo(sha, media, size, thumbs, data) VALUES(?,?,?,?,?)")?
                            .execute(params![p.sha256, media_of(&p.sha256), p.size as i64, p.thumbs.len() >= 2, data])?;
                    }
                }
                tx.execute("INSERT OR REPLACE INTO setting VALUES(?, ?)", params![CURSOR, format!("{library} {after}")])?;
                Ok(())
            })?;
            if !more {
                return Ok(any);
            }
        }
    }

    /// Menyamakan indeks dengan daftar foto NAS, tanpa foto yang juga ada di HP ini. Benar kalau ada yang berubah.
    pub(crate) fn arrange(&self) -> Result<bool> {
        let _one = self.listing.lock().unwrap_or_else(|e| e.into_inner());
        let name = self.setting("sync.nas".into())?.unwrap_or_default();
        let show = self.nas_shown()?;
        let renamed = self.setting(NAMED.into())?.as_deref() != Some(&*name);
        type Row = (String, i64, i64, bool);
        let (all, here): (Vec<Row>, HashSet<i64>) = {
            let c = lock(&self.reader);
            let mut mine: HashSet<String> = HashSet::new();
            let mut unread: HashSet<i64> = HashSet::new();
            let mut s = c.prepare_cached(&format!("SELECT s.sha, p.size FROM photo p LEFT JOIN sync_item s ON {FRESH} WHERE p.media_id >= 0 AND p.gone = 0"))?;
            for r in s.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?)))? {
                match r? {
                    (Some(sha), _) => _ = mine.insert(sha),
                    // Belum dihitung. Yang ukurannya persis sama hampir pasti foto yang sama.
                    (None, size) => _ = unread.insert(size),
                }
            }
            let mut s = c.prepare_cached("SELECT sha, media, size, fresh FROM nas_photo")?;
            let all = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<Row>>>()?;
            let all = all.into_iter().filter(|r| show && !mine.contains(&r.0) && !unread.contains(&r.2)).collect();
            let mut s = c.prepare_cached("SELECT media_id FROM photo WHERE media_id < 0 AND gone = 0")?;
            (all, s.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
        };
        let want: HashSet<i64> = all.iter().map(|r| r.1).collect();
        let mut any = false;
        if here.iter().any(|m| !want.contains(m)) {
            let keep = here.intersection(&want).copied().collect();
            any |= self.forget(keep, "media_id < 0")? > 0;
        }
        let new: Vec<&Row> = all.iter().filter(|r| r.3 || renamed || !here.contains(&r.1)).collect();
        for part in new.chunks(500) {
            let mut items = vec![];
            let mut metas = vec![];
            let mut known = vec![];
            {
                let c = lock(&self.reader);
                for r in part {
                    if let Some((sha, _, p)) = row(&c, r.1)?
                        && let Some((i, m)) = item(&p, r.1, &name)
                    {
                        known.push((sha, p.files.first().map(|f| f.path.clone())));
                        items.push(i);
                        metas.push(m);
                    }
                }
            }
            let media: Vec<i64> = items.iter().map(|i| i.media_id).collect();
            any |= self.upsert(items)? > 0;
            let ids = self.ids_of(&media)?;
            self.store_meta(ids.iter().zip(metas).filter_map(|(id, meta)| Some(MetaRow { id: (*id)?, meta, ok: true })).collect())?;
            // SHA-256 menghubungkan foto ini dengan album, favorit, dan wajah dari perangkat lain.
            let known: Vec<KnownFile> = ids.iter().zip(known).filter_map(|(id, (sha256, path))| Some(KnownFile { photo_id: (*id)?, sha256, path })).collect();
            self.remember_files(&known)?;
            self.within(|tx| {
                for r in part {
                    tx.prepare_cached("UPDATE nas_photo SET fresh = 0 WHERE media = ?")?.execute([r.1])?;
                }
                Ok(())
            })?;
        }
        if renamed {
            self.set_setting(NAMED.into(), name)?;
        }
        Ok(any)
    }

    /// Melupakan semua foto NAS, saat NAS dilepas.
    pub(crate) fn drop_remote(&self) -> Result<()> {
        self.within(|tx| {
            tx.execute_batch("DELETE FROM nas_photo")?;
            tx.execute("DELETE FROM setting WHERE key IN (?, ?)", [CURSOR, NAMED])?;
            Ok(())
        })?;
        self.forget(vec![], "media_id < 0")?;
        Ok(())
    }

    /// Selama NAS diketahui tidak terjangkau, permintaan langsung ditolak, supaya layar tidak ikut menunggu.
    fn ready(&self) -> std::result::Result<std::sync::Arc<Nas>, SyncError> {
        if now() < self.away.load(SeqCst) {
            return Err(Fault::Offline(String::new()).into());
        }
        self.paired()
    }

    fn ask<T>(&self, r: std::result::Result<T, Fault>) -> std::result::Result<T, SyncError> {
        if let Err(Fault::Offline(_)) = &r {
            self.away.store(now() + 10, SeqCst);
        }
        Ok(r?)
    }

    fn sha_of(&self, media_id: i64) -> std::result::Result<(String, NasPhoto), SyncError> {
        row(&lock(&self.reader), media_id)?.map(|r| (r.0, r.2)).ok_or_else(missing)
    }
}

#[uniffi::export]
impl PhotoIndex {
    /// Foto NAS ikut ditampilkan di HP ini.
    pub fn nas_shown(&self) -> Result<bool> {
        Ok(self.setting(SHOW.into())?.as_deref() != Some("0"))
    }

    /// Benar kalau ada yang berubah di layar.
    pub fn set_nas_shown(&self, on: bool) -> Result<bool> {
        self.set_setting(SHOW.into(), if on { "1" } else { "0" }.into())?;
        self.arrange()
    }

    /// Menyusun ulang tanpa bertanya ke NAS, misalnya setelah ada foto HP yang dihapus.
    pub fn nas_arrange(&self) -> Result<bool> {
        self.arrange()
    }

    /// Membaca daftar foto NAS tanpa mengirim apa pun. Benar kalau ada yang berubah di layar.
    pub fn nas_pull(&self) -> std::result::Result<bool, SyncError> {
        let nas = self.ready()?;
        self.ask(nas.hello())?;
        let got = self.receive(&nas);
        // Yang sempat diterima tetap ditampilkan walau sambungannya putus di tengah.
        let any = self.arrange()?;
        got?;
        Ok(any)
    }

    /// Dari `ids`, foto yang hanya ada di NAS.
    pub fn nas_only(&self, ids: Vec<i64>) -> Result<Vec<i64>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached("SELECT 1 FROM photo p JOIN nas_photo n ON n.media = p.media_id WHERE p.id = ?")?;
        let mut out = vec![];
        for id in ids {
            if s.exists([id])? {
                out.push(id);
            }
        }
        Ok(out)
    }

    pub fn nas_ref(&self, media_id: i64) -> Result<Option<NasRef>> {
        let r = row(&lock(&self.files), media_id)?;
        Ok(r.map(|(sha, thumbs, p)| {
            let name = p.files.first().and_then(|f| f.path.rsplit('/').next()).unwrap_or(&p.name).to_string();
            NasRef { sha, name, mime: p.mime, size: p.size as i64, thumbs }
        }))
    }

    /// Gambar kecil dari NAS, `small` atau `medium`. `None` kalau belum ada yang membuatnya.
    pub fn nas_thumb(&self, media_id: i64, size: String) -> std::result::Result<Option<Vec<u8>>, SyncError> {
        let (sha, _) = self.sha_of(media_id)?;
        self.ask(self.ready()?.thumb(&sha, &size))
    }

    /// Menyimpan gambar kecil ke NAS, supaya perangkat lain tidak perlu mengunduh file aslinya.
    pub fn nas_put_thumbs(&self, sha: String, medium: Vec<u8>, small: Vec<u8>) -> std::result::Result<(), SyncError> {
        let nas = self.ready()?;
        self.ask(nas.put_thumb(&sha, "medium", &medium))?;
        self.ask(nas.put_thumb(&sha, "small", &small))?;
        self.within(|tx| Ok(tx.execute("UPDATE nas_photo SET thumbs = 1 WHERE sha = ?", [&sha])?))?;
        Ok(())
    }

    /// Foto di HP ini yang sudah aman di NAS, tapi belum punya gambar kecil di sana. Nomor foto dan SHA-256-nya.
    pub fn nas_thumbs_wanted(&self, limit: u32) -> Result<HashMap<i64, String>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT p.id, s.sha FROM nas_photo n JOIN sync_item s ON s.sha = n.sha JOIN photo p ON {FRESH}
             WHERE n.thumbs = 0 AND s.safe = 1 AND p.media_id >= 0 AND p.gone = 0 AND p.trashed = 0 AND p.locked = 0 GROUP BY s.sha ORDER BY p.taken DESC LIMIT ?"
        ))?;
        Ok(s.query_map([limit], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Mengambil isi asli ke `path`. File itu baru muncul setelah SHA-256-nya cocok.
    pub fn nas_fetch(&self, media_id: i64, path: String) -> std::result::Result<(), SyncError> {
        let (sha, _) = self.sha_of(media_id)?;
        let mut from = self.ask(self.ready()?.open_file(&sha, 0))?;
        let shown = |text: &str| SyncError::Shown { text: text.into() };
        let part = format!("{path}.{:x}", now_ns());
        let mut copy = || -> std::result::Result<(), SyncError> {
            let mut out = File::create(&part).map_err(|_| shown("Penyimpanan HP penuh atau tidak bisa ditulis."))?;
            let mut tee = Tee { from: &mut from, out: &mut out, full: false };
            let got = potretku_sync::client::hash(&mut tee, |_| true);
            if tee.full {
                return Err(shown("Penyimpanan HP penuh atau tidak bisa ditulis."));
            }
            match got {
                Ok((h, _)) if h == sha => Ok(()),
                Ok(_) => Err(shown("Isi yang diterima dari NAS tidak utuh. Coba lagi.")),
                Err(_) => Err(shown("Sambungan ke NAS terputus. Coba lagi.")),
            }
        };
        let r = copy().and_then(|()| std::fs::rename(&part, Path::new(&path)).map_err(|_| shown("Penyimpanan HP penuh atau tidak bisa ditulis.")));
        if r.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        r
    }

    /// Membuka isi foto NAS untuk dibaca sebagian demi sebagian, misalnya video yang sedang diputar.
    pub fn nas_open(&self, media_id: i64) -> std::result::Result<std::sync::Arc<NasReader>, SyncError> {
        let (sha, p) = self.sha_of(media_id)?;
        Ok(std::sync::Arc::new(NasReader { nas: self.ready()?, sha, size: p.size, at: Mutex::new(None) }))
    }

    /// Memindahkan foto ke tempat sampah NAS, untuk foto yang hanya ada di NAS. Fotonya langsung hilang dari layar.
    pub fn nas_trash(&self, ids: Vec<i64>) -> std::result::Result<NasDropped, SyncError> {
        let mut shas = vec![];
        {
            let c = lock(&self.reader);
            let mut s = c.prepare_cached("SELECT n.sha FROM photo p JOIN nas_photo n ON n.media = p.media_id WHERE p.id = ?").map_err(crate::CoreError::from)?;
            for id in ids {
                shas.extend(s.query_row([id], |r| r.get::<_, String>(0)).optional().map_err(crate::CoreError::from)?);
            }
        }
        if shas.is_empty() {
            return Ok(NasDropped::default());
        }
        let r = self.ask(self.ready()?.trash(&shas))?;
        self.within(|tx| {
            for s in &r.done {
                tx.prepare_cached("DELETE FROM nas_photo WHERE sha = ?")?.execute([s])?;
            }
            Ok(())
        })?;
        self.arrange()?;
        Ok(dropped(r))
    }

    /// Gambar kecil foto di tempat sampah NAS.
    pub fn nas_trashed_thumb(&self, sha: String) -> std::result::Result<Option<Vec<u8>>, SyncError> {
        self.ask(self.ready()?.thumb(&sha, "small"))
    }

    /// Isi tempat sampah di NAS, yang terakhir dibuang lebih dulu.
    pub fn nas_trashed(&self) -> std::result::Result<Vec<NasTrashed>, SyncError> {
        let t = self.ask(self.ready()?.trashed())?;
        Ok(t.photos.into_iter().map(|t| NasTrashed { sha: t.photo.sha256, name: t.photo.name, size: t.photo.size as i64, at: t.at, until: t.until }).collect())
    }

    pub fn nas_restore(&self, shas: Vec<String>) -> std::result::Result<NasDropped, SyncError> {
        let nas = self.ready()?;
        let r = self.ask(nas.restore(&shas))?;
        self.receive(&nas)?;
        self.arrange()?;
        Ok(dropped(r))
    }
}

fn now_ns() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// Menyalin sambil dibaca.
struct Tee<'a, R> {
    from: &'a mut R,
    out: &'a mut File,
    full: bool,
}

impl<R: Read> Read for Tee<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(buf)?;
        self.out.write_all(&buf[..n]).inspect_err(|_| self.full = true)?;
        Ok(n)
    }
}

type Source = Box<dyn Read + Send>;

/// Isi satu foto atau video di NAS.
#[derive(uniffi::Object)]
pub struct NasReader {
    nas: std::sync::Arc<Nas>,
    sha: String,
    size: u64,
    /// Bacaan yang sedang jalan, dan posisinya.
    at: Mutex<Option<(u64, Source)>>,
}

#[uniffi::export]
impl NasReader {
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Paling banyak `len` byte mulai dari `offset`. Kosong kalau sudah di ujung.
    pub fn read(&self, offset: u64, len: u32) -> std::result::Result<Vec<u8>, SyncError> {
        let want = u64::from(len).min(self.size.saturating_sub(offset)) as usize;
        let mut out = vec![0; want];
        let mut at = self.at.lock().unwrap_or_else(|e| e.into_inner());
        let mut done = 0;
        let mut tries = 0;
        while done < want {
            let here = offset + done as u64;
            // Lompatan kecil ke depan lebih murah dibaca lewat daripada membuka sambungan baru.
            let mut ready: Option<Source> = None;
            if let Some((p, mut r)) = at.take().filter(|a| a.0 <= here && here - a.0 <= 512 << 10)
                && std::io::copy(&mut (&mut r).take(here - p), &mut std::io::sink()).is_ok_and(|n| n == here - p)
            {
                ready = Some(r);
            }
            let mut open = match ready {
                Some(r) => r,
                None => Box::new(self.nas.open_file(&self.sha, here)?),
            };
            match open.read(&mut out[done..]) {
                Ok(n) if n > 0 => {
                    done += n;
                    *at = Some((here + n as u64, open));
                }
                _ => {
                    tries += 1;
                    if tries > 2 {
                        return Err(Fault::Offline(String::new()).into());
                    }
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomor_dan_folder() {
        let (a, b) = (media_of(&"a".repeat(64)), media_of(&"0".repeat(64)));
        assert!(a < 0 && b < 0 && a != b && media_of(&"f".repeat(64)) < 0);
        assert!(number("nas:/new/") < 0 && number("a") != number("b"));
        assert_eq!(nas_folder("new", "2026/12/IMG_1.jpg", "Rumah"), ("nas:/new/".into(), "Foto di Rumah".into()));
        assert_eq!(nas_folder("Foto Lama", "Bali 2019/a.jpg", "Rumah").1, "Bali 2019");
        assert_eq!(nas_folder("Foto Lama", "2019/08/a.jpg", "Rumah").1, "Foto Lama");
    }
}
