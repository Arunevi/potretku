//! Bacaan borongan untuk aplikasi komputer, yang menyimpan seluruh daftar foto di memorinya.

use std::io::{Read, Seek};

use rusqlite::{OptionalExtension, params};

use crate::library::lock;
use crate::{Meta, PhotoIndex, Result, SmartRule, dates, meta};

pub const ROW_VIDEO: u16 = 1;
pub const ROW_FAVORITE: u16 = 2;
pub const ROW_MOTION: u16 = 4;
pub const ROW_GIF: u16 = 8;
pub const ROW_ARCHIVED: u16 = 16;
pub const ROW_LOCKED: u16 = 32;
pub const ROW_TRASHED: u16 = 64;
pub const ROW_SCREENSHOT: u16 = 128;

/// Tempat yang dipakai minimal satu foto.
#[derive(Debug, Clone)]
pub struct PlaceName {
    pub id: i64,
    pub name: String,
    pub region: String,
    pub country: String,
    pub country_en: String,
}

/// Album beserta isinya. Album pintar tidak menyimpan isi, hanya aturannya.
#[derive(Debug, Clone)]
pub struct AlbumContent {
    pub id: i64,
    pub name: String,
    pub cover: Option<i64>,
    pub rule: Option<SmartRule>,
    pub photos: Vec<i64>,
}

/// Letak file sebuah foto, sesuai yang dicatat saat dipindai.
#[derive(Debug, Clone)]
pub struct Located {
    pub id: i64,
    pub media_id: i64,
    pub path: String,
    pub name: String,
    pub mime: String,
    pub modified: i64,
    pub size: i64,
    pub trashed: bool,
}

/// Seperti `read_meta`, untuk apa pun yang bisa dibaca dan digeser posisinya.
pub fn read_meta_from<R: Read + Seek>(src: R, mime: &str) -> Meta {
    meta::read(src, mime)
}

/// Seperti `motion_video_offset`, untuk apa pun yang bisa dibaca dan digeser posisinya.
pub fn motion_offset_in<R: Read + Seek>(src: &mut R) -> Option<u64> {
    meta::motion_offset(src)
}

/// Waktu lokal yang terbaca dari nama file, misalnya `IMG_20220817_101530.jpg`.
pub fn taken_from_name(name: &str) -> Option<i64> {
    dates::from_file_name(name)
}

impl PhotoIndex {
    /// Ukuran sebenarnya, yang baru diketahui setelah gambarnya dibuka.
    pub fn set_dimensions(&self, media_id: i64, width: i32, height: i32) -> Result<()> {
        lock(&self.writer).execute(
            "UPDATE photo SET width = ?, height = ? WHERE media_id = ?",
            params![width, height, media_id],
        )?;
        Ok(())
    }

    /// Menandai sebagai dibuang di indeks saja. File aslinya tidak disentuh.
    pub fn set_trashed(&self, ids: &[i64], on: bool) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for id in ids {
            tx.prepare_cached("UPDATE photo SET trashed = ? WHERE id = ?")?
                .execute(params![on, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Semua foto yang masih ada, terbaru lebih dulu, termasuk yang diarsipkan, dikunci, dan dibuang.
    /// Bentuk kolom, byte kecil dulu: i32 n, lalu n x f64 waktu, i32 id, i32 folder, i32 durasi ms, i32 warna,
    /// i32 tempat, i32 lebar, i32 tinggi, f32 lintang, f32 bujur (NaN kalau kosong), u16 tanda.
    /// `folder` adalah urutan di dalam `folder_ids`.
    pub fn everything(&self, folder_ids: &[i64]) -> Result<Vec<u8>> {
        struct Row {
            taken: f64,
            ints: [i32; 7],
            spot: [f32; 2],
            flags: u16,
        }
        let place: std::collections::HashMap<i64, i32> = folder_ids
            .iter()
            .enumerate()
            .map(|(i, b)| (*b, i as i32))
            .collect();
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT id, taken, bucket_id, duration_ms, color, place_id, width, height, lat, lon,
               video + favorite * 2 + motion * 4 + (mime = 'image/gif') * 8 + archived * 16 + locked * 32 + trashed * 64 + screenshot * 128
             FROM photo WHERE gone = 0 ORDER BY taken DESC, id DESC",
        )?;
        let int = |v: i64| v.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        let rows: Vec<Row> = s
            .query_map([], |r| {
                Ok(Row {
                    taken: r.get::<_, i64>(1)? as f64,
                    ints: [
                        int(r.get(0)?),
                        place.get(&r.get::<_, i64>(2)?).copied().unwrap_or(-1),
                        int(r.get(3)?),
                        r.get::<_, i64>(4)? as i32,
                        r.get::<_, Option<i32>>(5)?.unwrap_or(0),
                        r.get(6)?,
                        r.get(7)?,
                    ],
                    spot: [8, 9].map(|i| {
                        r.get::<_, Option<f64>>(i)
                            .ok()
                            .flatten()
                            .map_or(f32::NAN, |v| v as f32)
                    }),
                    flags: r.get(10)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut b = Vec::with_capacity(4 + rows.len() * 46);
        b.extend((rows.len() as i32).to_le_bytes());
        rows.iter().for_each(|r| b.extend(r.taken.to_le_bytes()));
        for k in 0..7 {
            rows.iter().for_each(|r| b.extend(r.ints[k].to_le_bytes()));
        }
        for k in 0..2 {
            rows.iter().for_each(|r| b.extend(r.spot[k].to_le_bytes()));
        }
        rows.iter().for_each(|r| b.extend(r.flags.to_le_bytes()));
        Ok(b)
    }

    /// Nama file dan keterangan semua foto, untuk dicari sambil mengetik.
    pub fn labels(&self) -> Result<Vec<(i64, String, Option<String>)>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached("SELECT id, name, caption FROM photo WHERE gone = 0")?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn place_names(&self) -> Result<Vec<PlaceName>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT id, name, region, country, country_en FROM place WHERE id IN (SELECT place_id FROM photo WHERE gone = 0)",
        )?;
        let v = s.query_map([], |r| {
            Ok(PlaceName {
                id: r.get(0)?,
                name: r.get(1)?,
                region: r.get(2)?,
                country: r.get(3)?,
                country_en: r.get(4)?,
            })
        })?;
        Ok(v.collect::<rusqlite::Result<_>>()?)
    }

    pub fn album_contents(&self) -> Result<Vec<AlbumContent>> {
        let c = lock(&self.reader);
        let mut out: Vec<AlbumContent> = c
            .prepare_cached(
                "SELECT id, name, cover, rule FROM album ORDER BY created DESC, id DESC",
            )?
            .query_map([], |r| {
                let rule: Option<String> = r.get(3)?;
                Ok(AlbumContent {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    cover: r.get(2)?,
                    rule: rule.map(|r| SmartRule::parse(&r)),
                    photos: vec![],
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for a in out.iter_mut().filter(|a| a.rule.is_none()) {
            a.photos = c
                .prepare_cached("SELECT photo_id FROM album_item WHERE album_id = ?")?
                .query_map([a.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(out)
    }

    pub fn located(&self, ids: &[i64]) -> Result<Vec<Located>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT id, media_id, path, name, mime, modified, size, trashed FROM photo WHERE id = ? AND media_id IS NOT NULL",
        )?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.extend(s.query_row([id], located_row).optional()?);
        }
        Ok(out)
    }

    /// Semua yang tercatat di folder mana pun yang diawali `prefix`.
    pub fn located_under(&self, prefix: &str) -> Result<Vec<Located>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(
            "SELECT id, media_id, path, name, mime, modified, size, trashed FROM photo WHERE media_id IS NOT NULL AND substr(path, 1, length(?1)) = ?1",
        )?;
        Ok(s.query_map([prefix], located_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Nomor foto untuk tiap nomor media, urutannya sama.
    pub fn ids_of(&self, media_ids: &[i64]) -> Result<Vec<Option<i64>>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached("SELECT id FROM photo WHERE media_id = ?")?;
        media_ids
            .iter()
            .map(|m| Ok(s.query_row([m], |r| r.get(0)).optional()?))
            .collect()
    }
}

fn located_row(r: &rusqlite::Row) -> rusqlite::Result<Located> {
    Ok(Located {
        id: r.get(0)?,
        media_id: r.get(1)?,
        path: r.get(2)?,
        name: r.get(3)?,
        mime: r.get(4)?,
        modified: r.get(5)?,
        size: r.get(6)?,
        trashed: r.get(7)?,
    })
}
