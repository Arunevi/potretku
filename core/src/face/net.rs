//! Dua jaringan kecil dihitung langsung, tanpa mesin AI terpisah: YuNet menemukan wajah, SFace mengenalinya.
//!
//! Isinya hanya konvolusi 1x1 dan 3x3, jadi cukup perkalian matriks. Bobotnya dibuat `alat/buat_model_wajah.py`.

use matrixmultiply::sgemm;

static WEIGHTS: &[u8] = include_bytes!("../../data/wajah.bin");

/// Kanal, lalu baris, lalu kolom.
pub struct Map {
    pub c: usize,
    pub h: usize,
    pub w: usize,
    pub data: Vec<f32>,
}

impl Map {
    pub fn new(c: usize, h: usize, w: usize) -> Self {
        Self { c, h, w, data: vec![0.0; c * h * w] }
    }
}

struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<f32>,
}

struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, n: usize) -> &'static [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }

    fn matrix(&mut self) -> Matrix {
        let int = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let floats = |b: &[u8]| b.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>();
        let head = self.take(12);
        let (small, rows, cols) = (int(head) == 1, int(&head[4..]), int(&head[8..]));
        let data = if small {
            let scale = floats(self.take(rows * 4));
            let raw = self.take(rows * cols);
            raw.chunks_exact(cols).zip(scale).flat_map(|(r, s)| r.iter().map(move |v| f32::from(*v as i8) * s)).collect()
        } else {
            floats(self.take(rows * cols * 4))
        };
        Matrix { rows, cols, data }
    }

    fn conv(&mut self) -> Conv {
        Conv { weight: self.matrix(), bias: self.matrix().data }
    }
}

struct Conv {
    weight: Matrix,
    bias: Vec<f32>,
}

/// `out = a * b` untuk matriks rapat.
pub fn multiply(rows: usize, inner: usize, cols: usize, a: &[f32], b: &[f32], out: &mut [f32]) {
    assert!(a.len() >= rows * inner && b.len() >= inner * cols && out.len() >= rows * cols);
    // Aman: ukuran ketiga matriks baru saja diperiksa.
    unsafe { sgemm(rows, inner, cols, 1.0, a.as_ptr(), inner as isize, 1, b.as_ptr(), cols as isize, 1, 0.0, out.as_mut_ptr(), cols as isize, 1) }
}

impl Conv {
    fn add_bias(&self, m: &mut Map) {
        let n = m.h * m.w;
        for (ch, b) in m.data.chunks_exact_mut(n).zip(&self.bias) {
            ch.iter_mut().for_each(|v| *v += b);
        }
    }

    fn point(&self, x: &Map) -> Map {
        let mut out = Map::new(self.weight.rows, x.h, x.w);
        multiply(self.weight.rows, x.c, x.h * x.w, &self.weight.data, &x.data, &mut out.data);
        self.add_bias(&mut out);
        out
    }

    /// 3x3 penuh, setiap keluaran melihat semua kanal masukan.
    fn full(&self, x: &Map, stride: usize) -> Map {
        let (h, w) = (x.h.div_ceil(stride), x.w.div_ceil(stride));
        let mut cols = vec![0.0; x.c * 9 * h * w];
        for (n, row) in cols.chunks_exact_mut(h * w).enumerate() {
            let (c, dy, dx) = (n / 9, n % 9 / 3, n % 3);
            for (y, line) in row.chunks_exact_mut(w).enumerate() {
                let sy = (y * stride + dy).wrapping_sub(1);
                if sy >= x.h {
                    continue;
                }
                let src = &x.data[(c * x.h + sy) * x.w..][..x.w];
                for (i, v) in line.iter_mut().enumerate() {
                    *v = src.get((i * stride + dx).wrapping_sub(1)).copied().unwrap_or(0.0);
                }
            }
        }
        let mut out = Map::new(self.weight.rows, h, w);
        multiply(self.weight.rows, self.weight.cols, h * w, &self.weight.data, &cols, &mut out.data);
        self.add_bias(&mut out);
        out
    }

    /// 3x3 per kanal.
    fn depth(&self, x: &Map, stride: usize) -> Map {
        let (h, w) = (x.h.div_ceil(stride), x.w.div_ceil(stride));
        let mut out = Map::new(x.c, h, w);
        let pw = x.w + 2;
        let mut pad = vec![0.0f32; (x.h + 2) * pw];
        for c in 0..x.c {
            for y in 0..x.h {
                pad[(y + 1) * pw + 1..][..x.w].copy_from_slice(&x.data[(c * x.h + y) * x.w..][..x.w]);
            }
            let k: &[f32; 9] = self.weight.data[c * 9..][..9].try_into().unwrap();
            let b = self.bias[c];
            for (y, line) in out.data[c * h * w..][..h * w].chunks_exact_mut(w).enumerate() {
                let r = |n: usize| &pad[(y * stride + n) * pw..][..pw];
                let (r0, r1, r2) = (r(0), r(1), r(2));
                if stride == 1 {
                    // Sembilan irisan sama panjang, supaya prosesor menghitung beberapa titik sekaligus.
                    let s: [&[f32]; 9] = std::array::from_fn(|n| &[r0, r1, r2][n / 3][n % 3..][..w]);
                    let line = &mut line[..w];
                    for i in 0..w {
                        line[i] = s[0][i] * k[0] + s[1][i] * k[1] + s[2][i] * k[2] + s[3][i] * k[3] + s[4][i] * k[4] + s[5][i] * k[5] + s[6][i] * k[6] + s[7][i] * k[7] + s[8][i] * k[8] + b;
                    }
                } else {
                    let sum = |r: &[f32], i: usize, k: &[f32]| r[i] * k[0] + r[i + 1] * k[1] + r[i + 2] * k[2];
                    for (i, v) in line.iter_mut().enumerate() {
                        let i = i * stride;
                        *v = sum(r0, i, k) + sum(r1, i, &k[3..]) + sum(r2, i, &k[6..]) + b;
                    }
                }
            }
        }
        out
    }
}

fn relu(mut m: Map) -> Map {
    m.data.iter_mut().for_each(|v| *v = v.max(0.0));
    m
}

fn prelu(mut m: Map, slope: &[f32]) -> Map {
    let n = m.h * m.w;
    for (ch, s) in m.data.chunks_exact_mut(n).zip(slope) {
        ch.iter_mut().for_each(|v| *v = v.max(0.0) + v.min(0.0) * s);
    }
    m
}

fn halve(x: &Map) -> Map {
    let mut out = Map::new(x.c, x.h / 2, x.w / 2);
    let (h, w) = (out.h, out.w);
    for (n, line) in out.data.chunks_exact_mut(w).enumerate() {
        let (c, y) = (n / h, n % h);
        let (a, b) = x.data[(c * x.h + y * 2) * x.w..][..x.w * 2].split_at(x.w);
        for ((v, a), b) in line.iter_mut().zip(a.as_chunks::<2>().0).zip(b.as_chunks::<2>().0) {
            *v = a[0].max(a[1]).max(b[0].max(b[1]));
        }
    }
    out
}

/// `a` ditambah `b` yang dibesarkan dua kali.
fn add_doubled(a: &Map, b: &Map) -> Map {
    let mut out = Map::new(a.c, a.h, a.w);
    for (n, line) in out.data.chunks_exact_mut(a.w).enumerate() {
        let (c, y) = (n / a.h, n % a.h);
        let big = &a.data[n * a.w..][..a.w];
        let small = &b.data[(c * b.h + y / 2) * b.w..][..b.w];
        for (i, (v, x)) in line.iter_mut().zip(big).enumerate() {
            *v = x + small[i / 2];
        }
    }
    out
}

/// Hasil satu tingkat: tiap sel mewakili `stride` piksel.
pub struct Level {
    pub stride: usize,
    pub class: Map,
    pub object: Map,
    pub frame: Map,
    pub points: Map,
}

struct Detector {
    first: Conv,
    /// Pasangan 1x1 lalu 3x3 per kanal.
    pairs: Vec<[Conv; 2]>,
}

impl Detector {
    fn run(&self, x: &Map) -> Vec<Level> {
        let unit = |n: usize, x: &Map| {
            let [p, d] = &self.pairs[n];
            d.depth(&p.point(x), 1)
        };
        let body = |n: usize, x: &Map| relu(unit(n, x));
        let x = body(0, &relu(self.first.full(x, 2)));
        let x = body(2, &body(1, &halve(&x)));
        let x = body(4, &body(3, &x));
        let near = body(6, &body(5, &halve(&x)));
        let mid = body(8, &body(7, &halve(&near)));
        let far = body(10, &body(9, &halve(&mid)));
        let far = body(11, &far);
        let mid = body(12, &add_doubled(&mid, &far));
        let near = body(13, &add_doubled(&near, &mid));
        [near, mid, far]
            .iter()
            .enumerate()
            .map(|(i, x)| Level { stride: 8 << i, class: unit(14 + i, x), frame: unit(17 + i, x), object: unit(20 + i, x), points: unit(23 + i, x) })
            .collect()
    }
}

struct Recognizer {
    first: (Conv, Vec<f32>),
    blocks: Vec<(Conv, Vec<f32>, Conv, Vec<f32>)>,
    scale: Vec<f32>,
    shift: Vec<f32>,
    last: Conv,
}

const STRIDES: [usize; 13] = [1, 2, 1, 2, 1, 2, 1, 1, 1, 1, 1, 2, 1];

impl Recognizer {
    fn run(&self, x: &Map) -> Vec<f32> {
        let mut x = prelu(self.first.0.full(x, 1), &self.first.1);
        for ((depth, a, point, b), stride) in self.blocks.iter().zip(STRIDES) {
            x = prelu(depth.depth(&x, stride), a);
            x = prelu(point.point(&x), b);
        }
        let n = x.h * x.w;
        for ((ch, k), s) in x.data.chunks_exact_mut(n).zip(&self.scale).zip(&self.shift) {
            ch.iter_mut().for_each(|v| *v = *v * k + s);
        }
        let mut out = vec![0.0; self.last.weight.rows];
        multiply(self.last.weight.rows, self.last.weight.cols, 1, &self.last.weight.data, &x.data, &mut out);
        out.iter_mut().zip(&self.last.bias).for_each(|(v, b)| *v += b);
        out
    }
}

pub struct Nets {
    detector: Detector,
    recognizer: Recognizer,
}

impl Nets {
    pub fn load() -> Self {
        let mut r = Reader(WEIGHTS);
        assert_eq!(r.take(8), b"WAJAH1\0\0");
        let detector = Detector { first: r.conv(), pairs: (0..26).map(|_| [r.conv(), r.conv()]).collect() };
        let mut unit = || (r.conv(), r.matrix().data);
        let first = unit();
        let blocks = STRIDES
            .iter()
            .map(|_| {
                let (d, a) = unit();
                let (p, b) = unit();
                (d, a, p, b)
            })
            .collect();
        let recognizer = Recognizer { first, blocks, scale: r.matrix().data, shift: r.matrix().data, last: r.conv() };
        assert!(r.0.is_empty());
        Self { detector, recognizer }
    }

    /// Masukan BGR 0 sampai 255, kedua sisinya kelipatan 32.
    pub fn detect(&self, x: &Map) -> Vec<Level> {
        debug_assert!(x.c == 3 && x.h.is_multiple_of(32) && x.w.is_multiple_of(32));
        self.detector.run(x)
    }

    /// Masukan RGB 112 kali 112, 0 sampai 255. Keluarannya 128 angka yang panjangnya sudah dijadikan 1.
    pub fn describe(&self, mut x: Map) -> Vec<f32> {
        x.data.iter_mut().for_each(|v| *v = (*v - 127.5) / 128.0);
        let mut v = self.recognizer.run(&x);
        let n = v.iter().map(|a| a * a).sum::<f32>().sqrt().max(1e-9);
        v.iter_mut().for_each(|a| *a /= n);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3), "{a:?}");
    }

    /// Angka acuannya dari ONNX Runtime dengan masukan yang sama.
    #[test]
    fn sama_dengan_onnx_runtime() {
        let nets = Nets::load();
        let mut x = Map::new(3, 112, 112);
        for (i, v) in x.data.iter_mut().enumerate() {
            *v = ((i % 112 * 3 + i / 112 % 112 * 5 + i / 12_544 * 40) % 256) as f32;
        }
        let e = nets.describe(x);
        assert_eq!(e.len(), 128);
        close(&e[..12], &[0.0938, 0.1717, 0.0247, 0.0086, -0.1339, 0.0061, -0.0788, 0.0240, 0.1013, -0.0725, -0.0474, -0.0428]);

        let mut x = Map::new(3, 160, 160);
        for (i, v) in x.data.iter_mut().enumerate() {
            let (x, y) = (i % 160, i / 160 % 160);
            *v = ([x * 2 + y, x + y * 3, x * y / 7][i / 25_600] % 256) as f32;
        }
        let l = nets.detect(&x);
        let sigmoid = |v: f32| 1.0 / (1.0 + (-v).exp());
        close(&[0, 7, 150, 399].map(|i| sigmoid(l[0].object.data[i])), &[0.0000, 0.0000, 0.0000, 0.0000]);
        close(&[0, 3, 9].map(|c| l[1].points.data[c * 100 + 55]), &[0.2628, 0.3421, 0.9280]);
        close(&[0, 1, 2, 3].map(|c| l[2].frame.data[c * 25 + 12]), &[0.6474, 0.6999, 0.6607, 0.7436]);
    }
}
