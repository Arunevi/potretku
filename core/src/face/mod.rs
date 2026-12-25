//! Menemukan wajah di satu foto dan mengubah tiap wajah menjadi 128 angka yang bisa dibandingkan.
//! Semuanya dihitung di perangkat ini.

mod group;
#[doc(hidden)]
pub use group::try_grouping;
mod image;
mod net;

use std::sync::{Arc, OnceLock};

use image::{Picture, Pose};
use net::{Level, Nets};

/// Naik setiap kali model atau caranya berubah, supaya foto lama dipindai ulang.
pub const MODEL: i64 = 1;
/// Panjang sidik wajah.
pub const PRINT: usize = 128;

const MIN_SCORE: f32 = 0.7;
/// Untuk wajah yang ditandai sendiri oleh pengguna.
const LOW_SCORE: f32 = 0.3;
const OVERLAP: f32 = 0.3;

/// Kotak dalam bagian dari lebar dan tinggi foto yang sudah tegak, 0 sampai 1.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct FaceBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl FaceBox {
    pub(crate) fn overlap(&self, o: &FaceBox) -> f32 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        if w <= 0.0 || h <= 0.0 {
            return 0.0;
        }
        w * h / (self.w * self.h + o.w * o.h - w * h)
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FoundFace {
    pub area: FaceBox,
    /// Keyakinan bahwa ini wajah, 0 sampai 1.
    pub score: f32,
    /// Seberapa layak dipakai mengenali orangnya, 0 sampai 1. Rendah kalau kecil, buram, atau menoleh jauh.
    pub quality: f32,
    /// 128 angka bertanda 8 bit.
    pub print: Vec<u8>,
}

/// Wajah dalam piksel, dengan letak mata, hidung, dan ujung bibir.
#[derive(Debug, Clone)]
struct Raw {
    score: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    points: [[f32; 2]; 5],
}

impl Raw {
    fn area(&self, w: f32, h: f32) -> FaceBox {
        let (x0, y0) = ((self.x / w).clamp(0.0, 1.0), (self.y / h).clamp(0.0, 1.0));
        let (x1, y1) = (((self.x + self.w) / w).clamp(0.0, 1.0), ((self.y + self.h) / h).clamp(0.0, 1.0));
        FaceBox { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }

    fn scaled(mut self, k: f32) -> Self {
        [&mut self.x, &mut self.y, &mut self.w, &mut self.h].into_iter().for_each(|v| *v *= k);
        self.points.iter_mut().flatten().for_each(|v| *v *= k);
        self
    }
}

fn nets() -> &'static Nets {
    static NETS: OnceLock<Nets> = OnceLock::new();
    NETS.get_or_init(Nets::load)
}

#[derive(uniffi::Object)]
pub struct FaceFinder;

#[uniffi::export]
impl FaceFinder {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }

    /// `pixels` berisi RGBA dari foto yang sudah tegak. Sisi terpanjang sekitar 1.600 piksel sudah cukup.
    pub fn find(&self, pixels: Vec<u8>, width: u32, height: u32) -> Vec<FoundFace> {
        let Some(p) = Picture::new(pixels, width, height) else { return vec![] };
        let mut found = scan(&p, MIN_SCORE);
        // Wajah yang sangat kecil di keramaian tidak berguna dan memperlambat.
        found.truncate(60);
        found.iter().filter(|r| r.w.min(r.h) >= 18.0).map(|r| read(&p, r)).collect()
    }

    /// Wajah di dalam kotak yang digambar pengguna, atau `None` kalau tidak ada yang mirip wajah di situ.
    pub fn find_in(&self, pixels: Vec<u8>, width: u32, height: u32, area: FaceBox) -> Option<FoundFace> {
        let p = Picture::new(pixels, width, height)?;
        let (w, h) = (width as f32, height as f32);
        // Diberi ruang di sekelilingnya, karena penemu wajah butuh melihat kepalanya juga.
        let part = p.crop(area.x - area.w * 0.6, area.y - area.h * 0.6, area.w * 2.2, area.h * 2.2)?;
        let inside = |r: &Raw| {
            let (cx, cy) = ((r.x + r.w / 2.0 + part.1) / w, (r.y + r.h / 2.0 + part.2) / h);
            cx > area.x && cx < area.x + area.w && cy > area.y && cy < area.y + area.h
        };
        let r = scan(&part.0, LOW_SCORE).into_iter().find(inside)?;
        let mut f = read(&part.0, &r);
        f.area = area;
        Some(f)
    }
}

/// Dua ukuran: yang besar untuk wajah kecil, yang kecil untuk swafoto yang memenuhi layar.
fn scan(p: &Picture, min: f32) -> Vec<Raw> {
    let long = p.w.max(p.h) as f32;
    let mut all = vec![];
    for side in [960.0f32, 320.0] {
        let k = (side / long).min(if side > 900.0 { 1.5 } else { 1.0 });
        let (real, input) = p.shrunk(k);
        all.extend(decode(&nets().detect(&input), min).into_iter().map(|r| r.scaled(1.0 / real)));
    }
    all.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut keep: Vec<Raw> = vec![];
    for r in all {
        let a = FaceBox { x: r.x, y: r.y, w: r.w, h: r.h };
        if keep.iter().all(|k| a.overlap(&FaceBox { x: k.x, y: k.y, w: k.w, h: k.h }) < OVERLAP) {
            keep.push(r);
        }
    }
    keep.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    keep
}

fn decode(levels: &[Level], min: f32) -> Vec<Raw> {
    let sigmoid = |v: f32| 1.0 / (1.0 + (-v).exp());
    let mut out = vec![];
    for l in levels {
        let (n, s) = (l.class.h * l.class.w, l.stride as f32);
        for i in 0..n {
            let score = (sigmoid(l.class.data[i]) * sigmoid(l.object.data[i])).sqrt();
            if score < min {
                continue;
            }
            let (col, row) = ((i % l.class.w) as f32, (i / l.class.w) as f32);
            let f = |c: usize| l.frame.data[c * n + i];
            let (w, h) = (f(2).min(8.0).exp() * s, f(3).min(8.0).exp() * s);
            let (cx, cy) = ((col + f(0)) * s, (row + f(1)) * s);
            let p = |c: usize| l.points.data[c * n + i];
            let points = std::array::from_fn(|k| [(col + p(k * 2)) * s, (row + p(k * 2 + 1)) * s]);
            out.push(Raw { score, x: cx - w / 2.0, y: cy - h / 2.0, w, h, points });
        }
    }
    out
}

fn read(p: &Picture, r: &Raw) -> FoundFace {
    let pose = Pose::fit(&r.points);
    let face = p.aligned(&pose);
    let quality = quality(r, &face);
    let print = nets().describe(face).iter().map(|v| (v * 254.0).round().clamp(-127.0, 127.0) as i8 as u8).collect();
    FoundFace { area: r.area(p.w as f32, p.h as f32), score: r.score, quality, print }
}

fn quality(r: &Raw, face: &net::Map) -> f32 {
    let size = ((r.w.min(r.h) - 20.0) / 60.0).clamp(0.0, 1.0);
    // Hidung tepat di antara kedua mata berarti menghadap kamera.
    let [a, b, nose, ..] = r.points;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let eyes = (dx * dx + dy * dy).max(1.0);
    let along = ((nose[0] - a[0]) * dx + (nose[1] - a[1]) * dy) / eyes;
    let front = (1.25 - (along - 0.5).abs() * 1.7).clamp(0.0, 1.0);
    let sharp = (image::sharpness(face) / 9.0).clamp(0.15, 1.0);
    (size.sqrt() * front * sharp.sqrt() * ((r.score - 0.5) * 2.5).clamp(0.2, 1.0)).clamp(0.0, 1.0)
}
