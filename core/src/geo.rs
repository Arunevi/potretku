//! Nama tempat tanpa internet, dari data GeoNames yang ikut di dalam aplikasi.

use std::sync::OnceLock;

static DATA: &[u8] = include_bytes!("../data/tempat.bin");
const ROW: usize = 20;
/// Lebih jauh dari ini, foto dianggap tidak berada di kota mana pun.
const MAX_KM: f64 = 80.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub key: String,
    pub name: String,
    pub region: String,
    pub country: String,
    pub country_en: String,
    pub lat: f64,
    pub lon: f64,
}

struct Index {
    n: usize,
    admins: usize,
    countries: usize,
    text: usize,
    /// Awal tiap petak 1 x 1 derajat, ditambah satu penutup.
    cells: Vec<u32>,
}

fn u32_at(p: usize) -> u32 {
    u32::from_le_bytes(DATA[p..p + 4].try_into().unwrap())
}
fn u16_at(p: usize) -> u16 {
    u16::from_le_bytes(DATA[p..p + 2].try_into().unwrap())
}
fn f32_at(p: usize) -> f64 {
    f32::from_bits(u32_at(p)) as f64
}

fn index() -> &'static Index {
    static I: OnceLock<Index> = OnceLock::new();
    I.get_or_init(|| {
        assert_eq!(&DATA[0..4], b"PTK1");
        let (n, na, nc) = (u32_at(4) as usize, u32_at(8) as usize, u32_at(12) as usize);
        let admins = 20 + n * ROW;
        let countries = admins + na * 4;
        let text = countries + nc * 10;
        let mut cells = vec![0u32; 180 * 360 + 1];
        for i in 0..n {
            let p = 20 + i * ROW;
            cells[cell(f32_at(p), f32_at(p + 4)) + 1] += 1;
        }
        for i in 1..cells.len() {
            cells[i] += cells[i - 1];
        }
        Index {
            n,
            admins,
            countries,
            text,
            cells,
        }
    })
}

fn cell(lat: f64, lon: f64) -> usize {
    let y = ((lat + 90.0) as usize).min(179);
    let x = ((lon + 180.0) as usize).min(359);
    y * 360 + x
}

fn text(ix: &Index, off: u32) -> String {
    let p = ix.text + off as usize;
    let len = DATA[p] as usize;
    String::from_utf8_lossy(&DATA[p + 1..p + 1 + len]).into_owned()
}

pub fn distance_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let dlat = lb - la;
    let dlon = (b.1 - a.1).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + la.cos() * lb.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

/// Kota yang paling mewakili titik ini. Kota besar menarik titik dari jarak lebih jauh
/// daripada desa di sebelahnya, supaya foto tidak terpecah ke nama yang tidak dikenal.
pub fn lookup(lat: f64, lon: f64) -> Option<Place> {
    if !valid(lat, lon) {
        return None;
    }
    let ix = index();
    let reach_y = 1i64;
    let reach_x = (1.0 / lat.to_radians().cos().abs().max(0.05)).ceil() as i64;
    let (cy, cx) = ((lat + 90.0) as i64, (lon + 180.0) as i64);
    let mut best: Option<(f64, usize)> = None;
    for y in (cy - reach_y).max(0)..=(cy + reach_y).min(179) {
        for dx in -reach_x..=reach_x {
            let x = (cx + dx).rem_euclid(360);
            let c = (y * 360 + x) as usize;
            for i in ix.cells[c] as usize..ix.cells[c + 1] as usize {
                let p = 20 + i * ROW;
                let d = distance_km((lat, lon), (f32_at(p), f32_at(p + 4)));
                if d > MAX_KM {
                    continue;
                }
                let pop = f64::from(u32_at(p + 8)).max(300.0);
                let score = (d + 0.6) / pop.powf(0.42);
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, i));
                }
            }
        }
    }
    best.map(|(_, i)| place(ix, i))
}

/// Tempat yang namanya diawali `query`, yang penduduknya terbanyak lebih dulu.
pub fn find(query: &str, limit: usize) -> Vec<Place> {
    let q = crate::search::fold(query);
    if q.is_empty() {
        return vec![];
    }
    let ix = index();
    let mut hit: Vec<(bool, u32, usize)> = (0..ix.n)
        .filter_map(|i| {
            let p = 20 + i * ROW;
            let n = crate::search::fold(&text(ix, u32_at(p + 12)));
            (n.starts_with(&q) || n.contains(&format!(" {q}"))).then(|| (n == q, u32_at(p + 8), i))
        })
        .collect();
    hit.sort_by_key(|h| std::cmp::Reverse((h.0, h.1)));
    hit.into_iter()
        .take(limit)
        .map(|h| place(ix, h.2))
        .collect()
}

fn place(ix: &Index, i: usize) -> Place {
    debug_assert!(i < ix.n);
    let p = 20 + i * ROW;
    let admin = u32_at(ix.admins + u16_at(p + 16) as usize * 4);
    let c = ix.countries + u16_at(p + 18) as usize * 10;
    let cc = String::from_utf8_lossy(&DATA[c..c + 2]).into_owned();
    let name = text(ix, u32_at(p + 12));
    let region = text(ix, admin);
    Place {
        key: format!("{cc}/{region}/{name}"),
        name,
        region,
        country: text(ix, u32_at(c + 2)),
        country_en: text(ix, u32_at(c + 6)),
        lat: f32_at(p),
        lon: f32_at(p + 4),
    }
}

/// Titik 0,0 hampir selalu berarti GPS belum dapat sinyal.
pub fn valid(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && lat.abs() <= 90.0
        && lon.abs() <= 180.0
        && !(lat.abs() < 0.01 && lon.abs() < 0.01)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lat: f64, lon: f64) -> (String, String, String) {
        let p = lookup(lat, lon).unwrap();
        (p.name, p.region, p.country)
    }

    #[test]
    fn kota_terkenal() {
        let cek = |lat, lon, n: &str, r: &str| {
            let g = at(lat, lon);
            assert_eq!((g.0.as_str(), g.1.as_str()), (n, r), "{lat},{lon}");
        };
        cek(-6.1754, 106.8272, "Jakarta", "DKI Jakarta"); // Monas
        cek(-6.9025, 107.6187, "Bandung", "Jawa Barat"); // Gedung Sate
        cek(-7.6079, 110.2038, "Muntilan", "Jawa Tengah"); // Candi Borobudur
        cek(-8.5069, 115.2625, "Ubud", "Bali");
        cek(-6.8168, 107.6170, "Lembang", "Jawa Barat");
        cek(-6.2886, 106.7179, "Tangerang Selatan", "Banten");
        cek(-7.7926, 110.3658, "Yogyakarta", "DI Yogyakarta"); // Malioboro
        cek(-6.4025, 106.7942, "Depok", "Jawa Barat");
        assert_eq!(at(35.6586, 139.7454).2, "Jepang");
        assert_eq!(at(-8.7180, 115.1690).1, "Bali");
    }

    #[test]
    fn titik_kosong() {
        assert!(lookup(0.0, 0.0).is_none());
        assert!(lookup(-30.0, -120.0).is_none()); // Samudra Pasifik
        assert!(lookup(f64::NAN, 1.0).is_none());
        assert!(lookup(89.9, 179.9).is_none());
        lookup(-16.9, 179.99); // dekat garis tanggal, tidak boleh panik
    }
}
