//! Kumpulan foto di peta, dihitung sekali untuk semua tingkat zoom.
//!
//! Tiap kumpulan tahu induknya di tingkat yang lebih jauh, sehingga tampilan bisa
//! menganimasikan kumpulan yang terpecah saat peta didekatkan.

use std::collections::HashMap;

pub const MIN_ZOOM: usize = 0;
pub const MAX_ZOOM: usize = 17;
/// Jarak gabung dalam piksel mandiri, untuk ubin 512.
const RADIUS: f64 = 76.0;

#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub id: i64,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub count: u32,
    pub cover: i64,
    /// Nomor induk di tingkat zoom sebelumnya.
    pub parent: u32,
    /// Awal foto milik kumpulan ini di dalam `Tree::order`.
    pub start: u32,
    children: Vec<u32>,
}

pub struct Tree {
    /// `levels[z - MIN_ZOOM]`.
    pub levels: Vec<Vec<Node>>,
    pub order: Vec<i64>,
}

pub fn project(lat: f64, lon: f64) -> (f64, f64) {
    let s = lat.clamp(-85.05, 85.05).to_radians().sin();
    let y = 0.5 - ((1.0 + s) / (1.0 - s)).ln() / (4.0 * std::f64::consts::PI);
    (lon / 360.0 + 0.5, y)
}

/// Titik harus sudah urut dari yang terbaru, karena yang pertama menjadi sampul.
pub fn build(points: &[Point]) -> Tree {
    let mut cur: Vec<Node> = points
        .iter()
        .map(|p| {
            let (x, y) = project(p.lat, p.lon);
            Node {
                x,
                y,
                count: 1,
                cover: p.id,
                parent: 0,
                start: 0,
                children: vec![],
            }
        })
        .collect();
    let mut rank: Vec<u32> = (0..points.len() as u32).collect();
    let mut levels: Vec<Vec<Node>> = Vec::new();
    let leaves_of = |l: &Vec<Node>| l.len();
    for z in (MIN_ZOOM..=MAX_ZOOM).rev() {
        let r = RADIUS / (512.0 * (1u64 << z) as f64);
        let (next, next_rank) = merge(&mut cur, &rank, r);
        levels.push(std::mem::replace(&mut cur, next));
        rank = next_rank;
    }
    levels.push(cur);
    levels.reverse(); // levels[0] = tingkat terjauh, terakhir = titik asli
    let n = leaves_of(levels.last().unwrap());

    // Beri tiap kumpulan rentang yang berurutan.
    let mut offset = 0;
    for a in levels[0].iter_mut() {
        a.start = offset;
        offset += a.count;
    }
    for z in 0..levels.len() - 1 {
        let (up, down) = levels.split_at_mut(z + 1);
        for a in &up[z] {
            let mut at = a.start;
            for &c in &a.children {
                down[0][c as usize].start = at;
                at += down[0][c as usize].count;
            }
        }
    }
    let mut order = vec![0i64; n];
    for leaf in levels.pop().unwrap() {
        order[leaf.start as usize] = leaf.cover;
    }
    Tree { levels, order }
}

fn merge(nodes: &mut [Node], rank: &[u32], r: f64) -> (Vec<Node>, Vec<u32>) {
    let mut grid: HashMap<(i64, i64), Vec<u32>> = HashMap::with_capacity(nodes.len());
    let key = |x: f64, y: f64| ((x / r) as i64, (y / r) as i64);
    for (i, n) in nodes.iter().enumerate() {
        grid.entry(key(n.x, n.y)).or_default().push(i as u32);
    }
    let mut seq: Vec<u32> = (0..nodes.len() as u32).collect();
    // Kumpulan terbesar lebih dulu, supaya pusatnya stabil.
    seq.sort_by_key(|&i| (std::cmp::Reverse(nodes[i as usize].count), rank[i as usize]));
    let mut taken = vec![false; nodes.len()];
    let (mut out, mut out_rank) = (Vec::new(), Vec::new());
    for i in seq {
        if taken[i as usize] {
            continue;
        }
        taken[i as usize] = true;
        let c = nodes[i as usize].clone();
        let (kx, ky) = key(c.x, c.y);
        let mut kids = vec![i];
        for gx in kx - 1..=kx + 1 {
            for gy in ky - 1..=ky + 1 {
                for &j in grid.get(&(gx, gy)).map_or(&[][..], |v| v) {
                    let b = &nodes[j as usize];
                    if !taken[j as usize] && (b.x - c.x).powi(2) + (b.y - c.y).powi(2) <= r * r {
                        taken[j as usize] = true;
                        kids.push(j);
                    }
                }
            }
        }
        let parent = out.len() as u32;
        let count: u32 = kids.iter().map(|&k| nodes[k as usize].count).sum();
        let w = |f: fn(&Node) -> f64| {
            kids.iter()
                .map(|&k| f(&nodes[k as usize]) * f64::from(nodes[k as usize].count))
                .sum::<f64>()
                / f64::from(count)
        };
        let newest = *kids.iter().min_by_key(|&&k| rank[k as usize]).unwrap();
        out.push(Node {
            x: w(|n| n.x),
            y: w(|n| n.y),
            count,
            cover: nodes[newest as usize].cover,
            parent: 0,
            start: 0,
            children: kids.clone(),
        });
        out_rank.push(rank[newest as usize]);
        for k in kids {
            nodes[k as usize].parent = parent;
        }
    }
    (out, out_rank)
}

impl Tree {
    /// i32 jumlah tingkat, lalu per tingkat: i32 n dan n kali
    /// (f64 x, f64 y, i64 sampul, i32 jumlah, i32 induk, i32 awal, i32 kosong),
    /// ditutup i32 jumlah foto dan daftar i64 id foto.
    pub fn pack(&self) -> Vec<u8> {
        let nodes: usize = self.levels.iter().map(Vec::len).sum();
        let mut b = Vec::with_capacity(16 + nodes * 40 + self.order.len() * 8);
        b.extend((self.levels.len() as i32).to_le_bytes());
        for l in &self.levels {
            b.extend((l.len() as i32).to_le_bytes());
            for n in l {
                b.extend(n.x.to_le_bytes());
                b.extend(n.y.to_le_bytes());
                b.extend(n.cover.to_le_bytes());
                for v in [n.count, n.parent, n.start, 0] {
                    b.extend(v.to_le_bytes());
                }
            }
        }
        b.extend((self.order.len() as i32).to_le_bytes());
        for id in &self.order {
            b.extend(id.to_le_bytes());
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(n: usize) -> Vec<Point> {
        (0..n)
            .map(|i| {
                let k = (i * 2654435761) % 1000;
                let (la, lo) = [(-6.2, 106.8), (-6.9, 107.6), (35.6, 139.7), (-8.7, 115.2)][i % 4];
                Point {
                    id: i as i64 + 1,
                    lat: la + k as f64 / 9000.0,
                    lon: lo + ((k * 7) % 1000) as f64 / 9000.0,
                }
            })
            .collect()
    }

    #[test]
    fn jumlah_utuh_di_semua_tingkat() {
        let p = sample(5000);
        let t = build(&p);
        assert_eq!(t.levels.len(), MAX_ZOOM - MIN_ZOOM + 1);
        for (z, l) in t.levels.iter().enumerate() {
            assert_eq!(l.iter().map(|n| n.count).sum::<u32>(), 5000, "zoom {z}");
        }
        let mut o = t.order.clone();
        o.sort();
        assert_eq!(o, (1..=5000).collect::<Vec<i64>>());
        for z in 1..t.levels.len() {
            for n in &t.levels[z] {
                let a = &t.levels[z - 1][n.parent as usize];
                assert!(n.start >= a.start && n.start + n.count <= a.start + a.count);
            }
        }
        // Dari jauh, Jepang dan Indonesia tetap terpisah.
        assert!(t.levels[2].len() >= 2);
        // Sampulnya foto terbaru di dalam rentangnya sendiri.
        for n in &t.levels[4] {
            let r = &t.order[n.start as usize..(n.start + n.count) as usize];
            assert_eq!(*r.iter().min().unwrap(), n.cover);
        }
    }

    #[test]
    fn kosong() {
        let t = build(&[]);
        assert!(t.order.is_empty() && t.levels.iter().all(Vec::is_empty));
        assert_eq!(t.pack().len(), 4 + 18 * 4 + 4);
    }
}
