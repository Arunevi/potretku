//! Mengecilkan foto dan menegakkan wajah menurut letak mata, hidung, dan bibir.

use super::net::Map;

/// Letak lima titik pada wajah 112 kali 112 yang dipakai saat SFace dilatih.
const IDEAL: [[f32; 2]; 5] = [[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]];
const SIDE: usize = 112;

/// Foto RGBA yang sudah tegak.
pub struct Picture {
    pub w: usize,
    pub h: usize,
    data: Vec<u8>,
}

/// Putaran, ukuran, dan geseran dari wajah tegak ke foto: `x = a*u - b*v + c`, `y = b*u + a*v + d`.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
}

impl Pose {
    /// Kuadrat terkecil tanpa pencerminan.
    pub fn fit(points: &[[f32; 2]; 5]) -> Self {
        let mean = |p: &[[f32; 2]; 5]| [p.iter().map(|v| v[0]).sum::<f32>() / 5.0, p.iter().map(|v| v[1]).sum::<f32>() / 5.0];
        let (m, n) = (mean(&IDEAL), mean(points));
        let (mut a, mut b, mut k) = (0.0, 0.0, 0.0);
        for (i, p) in IDEAL.iter().zip(points) {
            let (u, v) = (i[0] - m[0], i[1] - m[1]);
            let (x, y) = (p[0] - n[0], p[1] - n[1]);
            a += u * x + v * y;
            b += u * y - v * x;
            k += u * u + v * v;
        }
        let (a, b) = (a / k, b / k);
        Self { a, b, c: n[0] - a * m[0] + b * m[1], d: n[1] - b * m[0] - a * m[1] }
    }

    fn scale(&self) -> f32 {
        (self.a * self.a + self.b * self.b).sqrt()
    }
}

impl Picture {
    pub fn new(data: Vec<u8>, w: u32, h: u32) -> Option<Self> {
        let (w, h) = (w as usize, h as usize);
        (w > 0 && h > 0 && data.len() == w * h * 4).then_some(Self { w, h, data })
    }

    /// Bagian foto beserta letak sudut kiri atasnya dalam piksel. Masukannya bagian dari lebar dan tinggi.
    pub fn crop(&self, x: f32, y: f32, w: f32, h: f32) -> Option<(Picture, f32, f32)> {
        let at = |v: f32, n: usize| ((v * n as f32).max(0.0) as usize).min(n);
        let (x0, y0, x1, y1) = (at(x, self.w), at(y, self.h), at(x + w, self.w), at(y + h, self.h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let data = (y0..y1).flat_map(|y| self.data[(y * self.w + x0) * 4..(y * self.w + x1) * 4].iter().copied()).collect();
        Some((Picture { w: x1 - x0, h: y1 - y0, data }, x0 as f32, y0 as f32))
    }

    /// Diperkecil `k` kali untuk penemu wajah: BGR, dan sisa di kanan bawah dibiarkan hitam. Ikut dikembalikan
    /// ukuran sebenarnya setelah dibulatkan.
    pub fn shrunk(&self, k: f32) -> (f32, Map) {
        let (w, h) = (((self.w as f32 * k).round() as usize).max(1), ((self.h as f32 * k).round() as usize).max(1));
        let (xs, ys) = (weights(self.w, w), weights(self.h, h));
        // Mendatar dulu, lalu tegak.
        let mut half = vec![0.0f32; w * self.h * 3];
        for (row, line) in self.data.chunks_exact(self.w * 4).zip(half.chunks_exact_mut(w * 3)) {
            for ((from, k), out) in xs.iter().zip(line.as_chunks_mut::<3>().0) {
                let mut s = [0.0f32; 3];
                for (p, k) in row[from * 4..].as_chunks::<4>().0.iter().zip(k) {
                    s[0] += f32::from(p[2]) * k;
                    s[1] += f32::from(p[1]) * k;
                    s[2] += f32::from(p[0]) * k;
                }
                *out = s;
            }
        }
        let mut m = Map::new(3, h.next_multiple_of(32), w.next_multiple_of(32));
        let mut line = vec![0.0f32; w * 3];
        for (y, (from, k)) in ys.iter().enumerate() {
            line.fill(0.0);
            for (src, k) in half[from * w * 3..].chunks_exact(w * 3).zip(k) {
                line.iter_mut().zip(src).for_each(|(v, s)| *v += s * k);
            }
            for c in 0..3 {
                let out = &mut m.data[(c * m.h + y) * m.w..][..w];
                out.iter_mut().zip(line.as_chunks::<3>().0).for_each(|(v, p)| *v = p[c]);
            }
        }
        (w as f32 / self.w as f32, m)
    }

    /// Wajah tegak 112 kali 112, RGB.
    pub fn aligned(&self, p: &Pose) -> Map {
        // Wajah besar dirata-rata beberapa titik per piksel supaya tidak bergerigi.
        let n = (p.scale().round() as usize).clamp(1, 8);
        let part = 1.0 / n as f32;
        let mut m = Map::new(3, SIDE, SIDE);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let mut s = [0.0f32; 3];
                for j in 0..n {
                    for i in 0..n {
                        let u = x as f32 + (i as f32 + 0.5) * part - 0.5;
                        let v = y as f32 + (j as f32 + 0.5) * part - 0.5;
                        self.sample(p.a * u - p.b * v + p.c, p.b * u + p.a * v + p.d, &mut s);
                    }
                }
                for (c, v) in s.iter().enumerate() {
                    m.data[(c * SIDE + y) * SIDE + x] = v * part * part;
                }
            }
        }
        m
    }

    fn sample(&self, x: f32, y: f32, out: &mut [f32; 3]) {
        if x < -1.0 || y < -1.0 || x > self.w as f32 || y > self.h as f32 {
            return;
        }
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        for (dx, dy, k) in [(0.0, 0.0, (1.0 - fx) * (1.0 - fy)), (1.0, 0.0, fx * (1.0 - fy)), (0.0, 1.0, (1.0 - fx) * fy), (1.0, 1.0, fx * fy)] {
            let (px, py) = (x0 + dx, y0 + dy);
            if px >= 0.0 && py >= 0.0 && px < self.w as f32 && py < self.h as f32 {
                let i = (py as usize * self.w + px as usize) * 4;
                out.iter_mut().zip(&self.data[i..i + 3]).for_each(|(v, p)| *v += f32::from(*p) * k);
            }
        }
    }
}

/// Untuk tiap titik keluaran: titik masukan pertama dan bobotnya. Saat mengecilkan, semua piksel ikut dihitung.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let k = from as f32 / to as f32;
    let reach = k.max(1.0);
    (0..to)
        .map(|i| {
            let mid = (i as f32 + 0.5) * k - 0.5;
            let a = ((mid - reach).ceil().max(0.0)) as usize;
            let b = ((mid + reach).floor() as usize).min(from - 1);
            let mut w: Vec<f32> = (a..=b).map(|j| (1.0 - (j as f32 - mid).abs() / reach).max(0.0)).collect();
            let sum: f32 = w.iter().sum();
            w.iter_mut().for_each(|v| *v /= sum.max(1e-6));
            (a, w)
        })
        .collect()
}

/// Simpangan garis tepi di bagian tengah wajah. Di bawah kira-kira 4 berarti buram.
pub fn sharpness(m: &Map) -> f32 {
    let g = |x: usize, y: usize| (0..3).map(|c| m.data[(c * SIDE + y) * SIDE + x]).sum::<f32>() / 3.0;
    let mut v = vec![];
    for y in 30..100 {
        for x in 24..88 {
            v.push(4.0 * g(x, y) - g(x - 1, y) - g(x + 1, y) - g(x, y - 1) - g(x, y + 1));
        }
    }
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    (v.iter().map(|a| (a - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
}
