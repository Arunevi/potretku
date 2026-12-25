//! Gambar kecil, disimpan sekali di satu file SQLite. Boleh dihapus kapan saja, nanti dibuat lagi.

use std::path::Path;
use std::sync::Mutex;

use potretku_gambar::Gambar;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{Hasil, kunci};

/// Sisi satu petak di lembar. Gambarnya digepengkan supaya pas, lalu layar menariknya kembali.
pub const PETAK: u32 = 40;
/// Petak per baris dan per kolom di satu lembar.
pub const LEMBAR: u32 = 16;

pub struct Simpanan {
    tulis: Mutex<Connection>,
    baca: Mutex<Connection>,
}

pub enum Isi {
    Ada(Vec<u8>),
    /// Pernah dicoba dan filenya memang tidak bisa dibuka.
    Gagal,
    Belum,
}

impl Simpanan {
    pub fn buka(file: &Path) -> Hasil<Self> {
        let sambung = || -> rusqlite::Result<Connection> {
            let c = Connection::open(file)?;
            c.busy_timeout(std::time::Duration::from_secs(10))?;
            c.pragma_update(None, "journal_mode", "WAL")?;
            c.pragma_update(None, "synchronous", "NORMAL")?;
            c.pragma_update(None, "mmap_size", 256 << 20)?;
            c.execute_batch(
                "CREATE TABLE IF NOT EXISTS gambar(media INTEGER PRIMARY KEY, versi INTEGER NOT NULL, kecil BLOB);
                 CREATE TABLE IF NOT EXISTS mikro(media INTEGER PRIMARY KEY, isi BLOB NOT NULL);",
            )?;
            Ok(c)
        };
        Ok(Self {
            tulis: Mutex::new(sambung()?),
            baca: Mutex::new(sambung()?),
        })
    }

    pub fn kecil(&self, media: i64, versi: i64) -> Hasil<Isi> {
        let r: Option<Option<Vec<u8>>> = kunci(&self.baca)
            .prepare_cached("SELECT kecil FROM gambar WHERE media = ? AND versi = ?")?
            .query_row([media, versi], |r| r.get(0))
            .optional()?;
        Ok(match r {
            Some(Some(b)) => Isi::Ada(b),
            Some(None) => Isi::Gagal,
            None => Isi::Belum,
        })
    }

    /// `None` mencatat bahwa file ini tidak bisa dibuka, supaya tidak dicoba terus.
    pub fn simpan(&self, media: i64, versi: i64, isi: Option<(&[u8], &Gambar)>) -> Hasil<()> {
        let mikro = isi
            .map(|(_, g)| g.ubah_ukuran(PETAK, PETAK).and_then(|m| m.jpeg(72)))
            .transpose()?;
        let mut c = kunci(&self.tulis);
        let tx = c.transaction()?;
        tx.prepare_cached("INSERT OR REPLACE INTO gambar VALUES(?,?,?)")?
            .execute(params![media, versi, isi.map(|i| i.0)])?;
        match mikro {
            Some(m) => tx
                .prepare_cached("INSERT OR REPLACE INTO mikro VALUES(?,?)")?
                .execute(params![media, m])?,
            None => tx
                .prepare_cached("DELETE FROM mikro WHERE media = ?")?
                .execute([media])?,
        };
        tx.commit()?;
        Ok(())
    }

    pub fn versi_semua(&self) -> Hasil<std::collections::HashMap<i64, i64>> {
        let c = kunci(&self.baca);
        let mut s = c.prepare("SELECT media, versi FROM gambar")?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Membuang gambar kecil milik foto yang sudah tidak tercatat.
    pub fn rapikan(&self, ada: &std::collections::HashSet<i64>) -> Hasil<usize> {
        let sisa: Vec<i64> = self
            .versi_semua()?
            .into_keys()
            .filter(|m| !ada.contains(m))
            .collect();
        let mut c = kunci(&self.tulis);
        let tx = c.transaction()?;
        for m in &sisa {
            tx.prepare_cached("DELETE FROM gambar WHERE media = ?")?
                .execute([m])?;
            tx.prepare_cached("DELETE FROM mikro WHERE media = ?")?
                .execute([m])?;
        }
        tx.commit()?;
        Ok(sisa.len())
    }

    /// Satu lembar berisi 256 foto. `media[i]` mengisi petak ke-i.
    pub fn lembar(&self, media: &[Option<i64>]) -> Hasil<Vec<u8>> {
        let sisi = PETAK * LEMBAR;
        let mut g = Gambar {
            lebar: sisi,
            tinggi: sisi,
            rgb: vec![128; (sisi * sisi * 3) as usize],
        };
        let c = kunci(&self.baca);
        let mut s = c.prepare_cached("SELECT isi FROM mikro WHERE media = ?")?;
        for (i, m) in media
            .iter()
            .enumerate()
            .filter_map(|(i, m)| m.map(|m| (i as u32, m)))
        {
            let Some(b) = s.query_row([m], |r| r.get::<_, Vec<u8>>(0)).optional()? else {
                continue;
            };
            let Ok(p) = Gambar::dari_jpeg(&b) else {
                continue;
            };
            let (x, y) = (i % LEMBAR * PETAK, i / LEMBAR * PETAK);
            for r in 0..PETAK.min(p.tinggi) {
                let ke = (((y + r) * sisi + x) * 3) as usize;
                let dari = (r * p.lebar * 3) as usize;
                let n = (PETAK.min(p.lebar) * 3) as usize;
                g.rgb[ke..ke + n].copy_from_slice(&p.rgb[dari..dari + n]);
            }
        }
        drop(s);
        drop(c);
        Ok(g.jpeg(82)?)
    }
}
