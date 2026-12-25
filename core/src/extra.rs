//! Arsip, terkunci, keterangan, album pintar, perjalanan, kilas balik, dan foto mirip.

use rusqlite::{OptionalExtension, params, types::Value};

use crate::library::{PRESENT, SHOWN, lock, place_row};
use crate::{PhotoIndex, Result, dates, geo};

/// Aturan album pintar. Di dalam satu kelompok cukup salah satu yang cocok, antar kelompok harus semuanya.
#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct SmartRule {
    /// Nama kota, provinsi, atau negara.
    pub places: Vec<String>,
    pub years: Vec<i32>,
    /// `video`, `foto`, `favorit`, `tangkapan`, atau `bergerak`. Semuanya harus cocok.
    pub kinds: Vec<String>,
}

impl SmartRule {
    /// Tiap baris satu syarat, misalnya `tempat=Bandung`.
    pub(crate) fn parse(s: &str) -> Self {
        let mut r = Self::default();
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "tempat" => r.places.push(v.into()),
                "tahun" => r.years.extend(v.parse::<i32>()),
                "jenis" => r.kinds.push(v.into()),
                _ => {}
            }
        }
        r
    }

    fn save(&self) -> String {
        let mut o = String::new();
        self.places
            .iter()
            .for_each(|p| o += &format!("tempat={}\n", p.replace('\n', " ")));
        self.years.iter().for_each(|y| o += &format!("tahun={y}\n"));
        self.kinds
            .iter()
            .for_each(|k| o += &format!("jenis={}\n", k.replace('\n', " ")));
        o
    }

    pub(crate) fn filter(&self) -> (String, Vec<Value>) {
        let mut sql = SHOWN.to_string();
        let mut args: Vec<Value> = vec![];
        if self.places.is_empty() && self.years.is_empty() && self.kinds.is_empty() {
            sql += " AND 0";
        }
        if !self.places.is_empty() {
            let q = vec!["?"; self.places.len()].join(",");
            sql += &format!(
                " AND p.place_id IN (SELECT id FROM place WHERE name IN ({q}) OR region IN ({q}) OR country IN ({q}))"
            );
            for _ in 0..3 {
                args.extend(self.places.iter().cloned().map(Value::from));
            }
        }
        if !self.years.is_empty() {
            let span = |y: &i32| {
                let y = i64::from(*y);
                format!(
                    "p.day BETWEEN {} AND {}",
                    dates::days_from_civil(y, 1, 1),
                    dates::days_from_civil(y, 12, 31)
                )
            };
            sql += &format!(
                " AND ({})",
                self.years.iter().map(span).collect::<Vec<_>>().join(" OR ")
            );
        }
        for k in &self.kinds {
            sql += match k.as_str() {
                "video" => " AND p.video = 1",
                "foto" => " AND p.video = 0",
                "favorit" => " AND p.favorite = 1",
                "tangkapan" => " AND p.screenshot = 1",
                "bergerak" => " AND p.motion = 1",
                _ => "",
            };
        }
        (sql, args)
    }
}

/// Lokasi yang ditulis pengguna sendiri. Kosong berarti tanpa lokasi.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Spot {
    pub id: i64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FoundPlace {
    pub name: String,
    pub region: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

/// Beberapa hari berturut-turut di satu daerah, jauh dari rumah.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Trip {
    pub name: String,
    pub region: String,
    pub from: i32,
    pub to: i32,
    pub count: i64,
    pub cover: i64,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Memory {
    pub title: String,
    pub label: String,
    pub from: i32,
    pub to: i32,
    pub count: i64,
    pub cover: i64,
}

#[uniffi::export]
impl PhotoIndex {
    pub fn set_archived(&self, ids: Vec<i64>, on: bool) -> Result<()> {
        self.each(&ids, "UPDATE photo SET archived = ?1 WHERE id = ?2", |_| {
            on.into()
        })
    }

    pub fn set_locked(&self, ids: Vec<i64>, on: bool) -> Result<()> {
        self.each(&ids, "UPDATE photo SET locked = ?1 WHERE id = ?2", |_| {
            on.into()
        })
    }

    pub fn set_caption(&self, id: i64, text: String) -> Result<()> {
        let t = text.trim();
        lock(&self.writer).execute(
            "UPDATE photo SET caption = ? WHERE id = ?",
            params![(!t.is_empty()).then_some(t), id],
        )?;
        Ok(())
    }

    /// Waktu lokal baru untuk tiap foto. File aslinya tidak diubah.
    pub fn set_taken(&self, ids: Vec<i64>, taken: Vec<i64>) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for (id, t) in ids.iter().zip(&taken) {
            let day = t.div_euclid(86_400);
            tx.prepare_cached("UPDATE photo SET taken = ?, day = ?, month = ?, taken_guess = 0, taken_set = 1 WHERE id = ?")?
                .execute(params![t, day, dates::civil_from_days(day).1, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// File aslinya tidak diubah.
    pub fn set_spots(&self, spots: Vec<Spot>) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for s in &spots {
            let place = place_row(&tx, s.lat.zip(s.lon).and_then(|(a, b)| geo::lookup(a, b)))?;
            tx.prepare_cached(
                "UPDATE photo SET lat = ?, lon = ?, place_id = ?, place_set = 1 WHERE id = ?",
            )?
            .execute(params![s.lat, s.lon, place, s.id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn find_places(&self, query: String, limit: u32) -> Vec<FoundPlace> {
        geo::find(&query, limit as usize)
            .into_iter()
            .map(|p| FoundPlace {
                name: p.name,
                region: p.region,
                country: p.country,
                lat: p.lat,
                lon: p.lon,
            })
            .collect()
    }

    pub fn create_smart_album(&self, name: String, rule: SmartRule, now: i64) -> Result<i64> {
        let c = lock(&self.writer);
        c.execute(
            "INSERT INTO album(name, created, rule) VALUES(?, ?, ?)",
            params![name.trim(), now, rule.save()],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn set_album_rule(&self, album_id: i64, name: String, rule: SmartRule) -> Result<()> {
        lock(&self.writer).execute(
            "UPDATE album SET name = ?, rule = ? WHERE id = ?",
            params![name.trim(), rule.save(), album_id],
        )?;
        Ok(())
    }

    /// Perjalanan dari yang paling lama. Daerah yang paling sering muncul dianggap rumah.
    pub fn trips(&self) -> Result<Vec<Trip>> {
        struct Row {
            id: i64,
            day: i32,
            lat: f64,
            lon: f64,
            name: String,
            region: String,
            favorite: bool,
            shot: bool,
        }
        let rows: Vec<Row> = {
            let c = lock(&self.reader);
            c.prepare_cached(&format!(
                "SELECT p.id, p.day, p.lat, p.lon, l.name, l.region || '/' || l.country, p.favorite, p.screenshot FROM photo p JOIN place l ON l.id = p.place_id
                 WHERE {SHOWN} AND p.lat IS NOT NULL ORDER BY p.taken, p.id"
            ))?
            .query_map([], |r| {
                Ok(Row { id: r.get(0)?, day: r.get(1)?, lat: r.get(2)?, lon: r.get(3)?, name: r.get(4)?, region: r.get(5)?, favorite: r.get(6)?, shot: r.get(7)? })
            })?
            .collect::<rusqlite::Result<_>>()?
        };
        let mut days: std::collections::HashMap<&str, std::collections::HashSet<i32>> =
            Default::default();
        for r in &rows {
            days.entry(&r.region).or_default().insert(r.day);
        }
        // Kalau hampir selalu di satu daerah saja, perjalanan di dalamnya tetap tidak ditampilkan.
        let home = days
            .iter()
            .max_by_key(|d| (d.1.len(), d.0.len()))
            .map(|d| d.0.to_string())
            .unwrap_or_default();
        let mut out: Vec<Trip> = vec![];
        let mut run: Vec<&Row> = vec![];
        let mut close = |run: &mut Vec<&Row>| {
            if run.len() >= 5 {
                let mut n: std::collections::HashMap<&str, usize> = Default::default();
                run.iter().for_each(|r| *n.entry(&r.name).or_default() += 1);
                let name = n
                    .iter()
                    .max_by_key(|e| (e.1, std::cmp::Reverse(e.0)))
                    .map(|e| e.0.to_string())
                    .unwrap_or_default();
                let best = run
                    .iter()
                    .find(|r| r.favorite)
                    .or(run.iter().find(|r| !r.shot))
                    .unwrap_or(&run[0]);
                let k = run.len() as f64;
                let region = run[0]
                    .region
                    .split('/')
                    .find(|s| !s.is_empty())
                    .unwrap_or_default()
                    .to_string();
                out.push(Trip {
                    region,
                    name,
                    from: run[0].day,
                    to: run[run.len() - 1].day,
                    count: run.len() as i64,
                    cover: best.id,
                    lat: run.iter().map(|r| r.lat).sum::<f64>() / k,
                    lon: run.iter().map(|r| r.lon).sum::<f64>() / k,
                });
            }
            run.clear();
        };
        for r in rows.iter().filter(|r| r.region != home) {
            if run
                .last()
                .is_some_and(|l| l.region != r.region || r.day - l.day > 3)
            {
                close(&mut run);
            }
            run.push(r);
        }
        close(&mut run);
        Ok(out)
    }

    /// Minggu yang sama di tahun-tahun lalu, lalu perjalanan lama yang mendekati ulang tahunnya.
    pub fn memories(&self, today: i32) -> Result<Vec<Memory>> {
        let (y, m, d) = dates::civil_from_days(today.into());
        let ago = |n: i64| {
            if n <= 1 {
                "Setahun lalu".to_string()
            } else {
                format!("{n} tahun lalu")
            }
        };
        let mut out: Vec<Memory> = vec![];
        {
            let c = lock(&self.reader);
            for n in 1..=12i64 {
                let at = dates::days_from_civil(y - n, m, d.min(28)) as i32;
                let found: Option<(i64, Option<i64>, Option<String>)> = c
                    .prepare_cached(&format!(
                        "WITH w AS (SELECT p.* FROM photo p WHERE {SHOWN} AND p.screenshot = 0 AND p.taken BETWEEN ?1 * 86400 AND ?2 * 86400 + 86399)
                         SELECT COUNT(*), (SELECT id FROM w ORDER BY favorite DESC, taken LIMIT 1),
                           (SELECT l.name FROM w JOIN place l ON l.id = w.place_id GROUP BY l.id ORDER BY COUNT(*) DESC LIMIT 1) FROM w"
                    ))?
                    .query_row([at - 3, at + 3], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?;
                if let Some((count, Some(cover), place)) = found
                    && count >= 4
                {
                    let title = place.unwrap_or_else(|| {
                        format!("{} {}", crate::search::MONTHS[m as usize - 1], y - n)
                    });
                    out.push(Memory {
                        title,
                        label: ago(n),
                        from: at - 3,
                        to: at + 3,
                        count,
                        cover,
                    });
                }
            }
        }
        let mut trips: Vec<(f64, Memory)> = self
            .trips()?
            .into_iter()
            .filter(|t| today - t.to > 40 && !out.iter().any(|m| m.from <= t.to && t.from <= m.to))
            .map(|t| {
                let years = f64::from(today - t.from) / 365.25;
                let months = (f64::from(today - t.from) / 30.4).round() as i64;
                let label = if years < 0.9 {
                    format!("{months} bulan lalu")
                } else {
                    ago(years.round() as i64)
                };
                let near = (years - years.round()).abs() + if years < 0.8 { 0.3 } else { 0.0 };
                (
                    near,
                    Memory {
                        title: t.name,
                        label,
                        from: t.from,
                        to: t.to,
                        count: t.count,
                        cover: t.cover,
                    },
                )
            })
            .collect();
        trips.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(trips.into_iter().map(|t| t.1));
        out.truncate(8);
        Ok(out)
    }

    /// Sidik gambar 64 bit, untuk mencari jepretan yang mirip.
    pub fn store_hashes(&self, ids: Vec<i64>, hashes: Vec<i64>) -> Result<()> {
        self.each(&ids, "UPDATE photo SET hash = ?1 WHERE id = ?2", |i| {
            hashes[i]
        })
    }

    /// Foto yang sidiknya belum ada, yang terbaru lebih dulu.
    pub fn pending_hashes(&self) -> Result<Vec<i64>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached("SELECT id FROM photo WHERE hash IS NULL AND trashed = 0 AND gone = 0 ORDER BY taken DESC, id DESC")?;
        Ok(s.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Jepretan yang berdekatan waktunya dan mirip gambarnya, kelompok terbaru lebih dulu.
    pub fn similar(&self) -> Result<Vec<Vec<i64>>> {
        let c = lock(&self.reader);
        let mut s = c.prepare_cached(&format!(
            "SELECT p.id, p.taken, p.hash FROM photo p WHERE {PRESENT} AND p.archived = 0 AND p.video = 0 AND p.screenshot = 0 AND p.hash IS NOT NULL ORDER BY p.taken DESC, p.id DESC"
        ))?;
        let rows: Vec<(i64, i64, i64)> = s
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out: Vec<Vec<i64>> = vec![];
        let mut run: Vec<i64> = vec![];
        for w in rows.windows(2) {
            if w[0].1 - w[1].1 <= 90 && (w[0].2 ^ w[1].2).count_ones() <= 9 {
                if run.is_empty() {
                    run.push(w[0].0);
                }
                run.push(w[1].0);
            } else if !run.is_empty() {
                out.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            out.push(run);
        }
        Ok(out)
    }
}

impl PhotoIndex {
    /// Menulis satu nilai (?1) untuk tiap foto (?2) dalam satu transaksi.
    fn each(&self, ids: &[i64], sql: &str, value: impl Fn(usize) -> i64) -> Result<()> {
        let mut c = lock(&self.writer);
        let tx = c.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.prepare_cached(sql)?.execute([value(i), *id])?;
        }
        tx.commit()?;
        Ok(())
    }
}
