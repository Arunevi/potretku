//! Mengumpulkan wajah yang mirip menjadi orang.
//!
//! Tiap orang diwakili beberapa inti, bukan satu rata-rata, karena wajah anak umur dua dan delapan tahun bisa
//! jauh berbeda. Penggabungan dimulai dari pasangan yang paling mirip dan memakai rata-rata seluruh anggota,
//! sehingga satu foto yang kebetulan mirip tidak menarik dua orang menjadi satu.

use std::collections::{BinaryHeap, HashMap, HashSet};

use super::{PRINT, net::multiply};

/// Kemiripan rata-rata terkecil untuk dianggap orang yang sama.
pub const SAME: f32 = 0.46;
/// Di antara ini dan `SAME`, pengguna yang ditanya.
pub const MAYBE: f32 = 0.36;
/// Wajah buram atau menoleh jauh hanya boleh ikut kelompok yang sudah ada, dan harus lebih mirip.
const SAME_WEAK: f32 = 0.52;
pub const STRONG: f32 = 0.35;
/// Kalau dua orang bernama hampir sama miripnya, wajahnya dibiarkan tanpa nama.
const MARGIN: f32 = 0.05;
const MAX_CELLS: usize = 40;

pub type Print = [f32; PRINT];

pub struct Item {
    pub print: Print,
    pub photo: i64,
    pub person: Option<i64>,
    pub quality: f32,
    /// Orang yang sudah dijawab "bukan dia" untuk wajah ini.
    pub not: Vec<i64>,
}

pub struct Rules {
    /// Orang yang belum disentuh pengguna, jadi boleh digabung sendiri.
    pub free: HashSet<i64>,
    /// Pasangan yang sudah dijawab "bukan orang yang sama", nomor kecil lebih dulu.
    pub apart: HashSet<(i64, i64)>,
}

impl Rules {
    pub fn split(&self, a: i64, b: i64) -> bool {
        self.apart.contains(&(a.min(b), a.max(b)))
    }
}

#[derive(Default)]
pub struct Outcome {
    /// Nomor urut wajah dan orangnya.
    pub joined: Vec<(usize, i64)>,
    /// Kelompok baru, masing-masing minimal dua wajah.
    pub fresh: Vec<Vec<usize>>,
    /// Orang pertama melebur ke orang kedua.
    pub merged: Vec<(i64, i64)>,
    /// Pasangan orang yang mungkin sama, paling mirip lebih dulu.
    pub hints: Vec<(i64, i64, f32)>,
}

struct Cell {
    sum: Print,
    n: f32,
    person: Option<i64>,
    items: Vec<usize>,
    alive: bool,
}

impl Cell {
    fn new(items: Vec<usize>, person: Option<i64>, all: &[Item]) -> Self {
        let mut sum = [0.0; PRINT];
        items.iter().for_each(|i| add(&mut sum, &all[*i].print));
        Self { sum, n: items.len() as f32, person, items, alive: true }
    }

    fn mean(&self) -> Print {
        self.sum.map(|v| v / self.n)
    }
}

fn add(a: &mut Print, b: &Print) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
}

fn dot(a: &Print, b: &Print) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Pasangan menurut kemiripan, supaya `BinaryHeap` mengeluarkan yang paling mirip dulu.
#[derive(PartialEq)]
struct Edge(f32, usize, usize);
impl Eq for Edge {}
impl PartialOrd for Edge {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Edge {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0).then_with(|| (o.1, o.2).cmp(&(self.1, self.2)))
    }
}

/// Wajah satu orang dipecah menjadi beberapa inti yang masing-masing seragam.
fn cells_of(members: &mut [usize], person: i64, all: &[Item]) -> Vec<Cell> {
    members.sort_by(|a, b| all[*b].quality.total_cmp(&all[*a].quality));
    let mut cells: Vec<Cell> = vec![];
    for &i in members.iter() {
        let best = cells.iter().enumerate().map(|(k, c)| (dot(&c.sum, &all[i].print) / c.n, k)).max_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((s, k)) if s >= SAME || cells.len() >= MAX_CELLS => {
                add(&mut cells[k].sum, &all[i].print);
                cells[k].n += 1.0;
                cells[k].items.push(i);
            }
            _ => cells.push(Cell::new(vec![i], Some(person), all)),
        }
    }
    cells
}

/// Memanggil `f` untuk tiap pasangan yang kemiripannya minimal `min`.
fn pairs(cells: &[Cell], min: f32, mut f: impl FnMut(usize, usize, f32)) {
    const BLOCK: usize = 512;
    let n = cells.len();
    let rows: Vec<f32> = cells.iter().flat_map(Cell::mean).collect();
    let mut turned = vec![0.0; n * PRINT];
    for i in 0..n {
        for k in 0..PRINT {
            turned[k * n + i] = rows[i * PRINT + k];
        }
    }
    let mut out = vec![0.0; BLOCK * n];
    for start in (0..n).step_by(BLOCK) {
        let m = BLOCK.min(n - start);
        multiply(m, PRINT, n, &rows[start * PRINT..], &turned, &mut out);
        for i in 0..m {
            let row = &out[i * n..(i + 1) * n];
            for (j, s) in row.iter().enumerate().skip(start + i + 1) {
                if *s >= min {
                    f(start + i, j, *s);
                }
            }
        }
    }
}

pub fn group(all: &[Item], rules: &Rules) -> Outcome {
    let mut people: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut photos: HashMap<i64, HashSet<i64>> = HashMap::new();
    let mut cells: Vec<Cell> = vec![];
    let mut weak = vec![];
    for (i, f) in all.iter().enumerate() {
        match f.person {
            Some(p) => {
                people.entry(p).or_default().push(i);
                photos.entry(p).or_default().insert(f.photo);
            }
            None if f.quality >= STRONG => cells.push(Cell::new(vec![i], None, all)),
            None => weak.push(i),
        }
    }
    let mut order: Vec<_> = people.into_iter().collect();
    order.sort_unstable_by_key(|p| p.0);
    for (p, mut members) in order {
        cells.extend(cells_of(&mut members, p, all));
    }

    let mut near: Vec<HashMap<usize, f32>> = (0..cells.len()).map(|_| HashMap::new()).collect();
    let mut heap = BinaryHeap::new();
    pairs(&cells, SAME, |i, j, s| {
        if cells[i].person.is_none() || cells[i].person != cells[j].person {
            near[i].insert(j, s);
            near[j].insert(i, s);
            heap.push(Edge(s, i, j));
        }
    });

    let mut out = Outcome::default();
    let mut into: HashMap<i64, i64> = HashMap::new();
    let follow = |into: &HashMap<i64, i64>, mut p: i64| {
        while let Some(q) = into.get(&p) {
            p = *q;
        }
        p
    };
    while let Some(Edge(s, i, j)) = heap.pop() {
        if !cells[i].alive || !cells[j].alive {
            continue;
        }
        let who = |k: usize| cells[k].person.map(|p| follow(&into, p));
        let person = match (who(i), who(j)) {
            (Some(a), Some(b)) if a == b => continue,
            (Some(a), Some(b)) => {
                // Dua orang hanya dilebur kalau minimal satu belum pernah disentuh pengguna.
                let (from, to) = if rules.free.contains(&a) { (a, b) } else { (b, a) };
                let crowded = cells[i].n.min(cells[j].n) < 2.0;
                if !rules.free.contains(&a) && !rules.free.contains(&b) || crowded || rules.split(a, b) || !photos[&a].is_disjoint(&photos[&b]) {
                    continue;
                }
                let moved = photos.remove(&from).unwrap_or_default();
                photos.entry(to).or_default().extend(moved);
                into.insert(from, to);
                out.merged.push((from, to));
                continue;
            }
            (Some(p), None) | (None, Some(p)) => {
                let new = if cells[i].person.is_none() { i } else { j };
                let seen = &photos[&p];
                if cells[new].items.iter().any(|k| seen.contains(&all[*k].photo) || all[*k].not.contains(&p)) {
                    continue;
                }
                let rival = near[new].iter().filter(|(k, _)| cells[**k].alive).filter_map(|(k, v)| who(*k).map(|q| (q, *v))).any(|(q, v)| q != p && v > s - MARGIN);
                if rival && !rules.free.contains(&p) {
                    continue;
                }
                Some(p)
            }
            (None, None) => {
                let have: HashSet<i64> = cells[i].items.iter().map(|k| all[*k].photo).collect();
                if cells[j].items.iter().any(|k| have.contains(&all[*k].photo)) {
                    continue;
                }
                None
            }
        };
        let k = cells.len();
        let (a, b) = (std::mem::take(&mut near[i]), std::mem::take(&mut near[j]));
        let mut c = Cell { sum: cells[i].sum, n: cells[i].n + cells[j].n, person, items: std::mem::take(&mut cells[i].items), alive: true };
        add(&mut c.sum, &cells[j].sum);
        c.items.extend(std::mem::take(&mut cells[j].items));
        if let Some(p) = person {
            photos.entry(p).or_default().extend(c.items.iter().map(|k| all[*k].photo));
        }
        cells[i].alive = false;
        cells[j].alive = false;
        let mean = c.mean();
        cells.push(c);
        near.push(HashMap::new());
        let others: HashSet<usize> = a.into_keys().chain(b.into_keys()).collect();
        for x in others {
            near[x].remove(&i);
            near[x].remove(&j);
            if !cells[x].alive || (person.is_some() && cells[x].person == person) {
                continue;
            }
            let s = dot(&mean, &cells[x].sum) / cells[x].n;
            if s >= SAME {
                near[x].insert(k, s);
                near[k].insert(x, s);
                heap.push(Edge(s, x, k));
            }
        }
    }

    cells.retain(|c| c.alive && (c.person.is_some() || c.items.len() > 1));
    for i in weak {
        let f = &all[i];
        let best = cells.iter().enumerate().map(|(k, c)| (dot(&c.sum, &f.print) / c.n, k)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((s, k)) = best
            && s >= SAME_WEAK
        {
            let c = &mut cells[k];
            let p = c.person.map(|p| follow(&into, p));
            let taken = match p {
                Some(p) => photos[&p].contains(&f.photo) || f.not.contains(&p),
                None => c.items.iter().any(|k| all[*k].photo == f.photo),
            };
            if !taken {
                c.items.push(i);
                if let Some(p) = p {
                    photos.entry(p).or_default().insert(f.photo);
                }
            }
        }
    }
    for c in &cells {
        match c.person {
            Some(p) => out.joined.extend(c.items.iter().filter(|i| all[**i].person.is_none()).map(|i| (*i, follow(&into, p)))),
            None => out.fresh.push(c.items.clone()),
        }
    }

    // Yang tidak cukup yakin digabung sendiri ditanyakan ke pengguna.
    let known: Vec<Cell> = cells.into_iter().filter(|c| c.person.is_some() && c.n >= 2.0).collect();
    let mut best: HashMap<(i64, i64), f32> = HashMap::new();
    pairs(&known, MAYBE, |i, j, s| {
        let (Some(a), Some(b)) = (known[i].person, known[j].person) else { return };
        let (a, b) = (follow(&into, a), follow(&into, b));
        if a != b && !rules.split(a, b) && photos[&a].is_disjoint(&photos[&b]) {
            let e = best.entry((a.min(b), a.max(b))).or_default();
            *e = e.max(s);
        }
    });
    out.hints = best.into_iter().map(|((a, b), s)| (a, b, s)).collect();
    out.hints.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
    out
}

/// Hanya untuk `examples/kelompok.rs`: wajah datang bertahap seperti saat HP memindai.
#[doc(hidden)]
pub fn try_grouping(text: &str, batch: usize) -> Vec<i64> {
    let mut all: Vec<Item> = text
        .lines()
        .map(|l| {
            let v: Vec<f32> = l.split_whitespace().skip(1).map(|s| s.parse().unwrap()).collect();
            let mut print: Print = v[2..].try_into().unwrap();
            let n = dot(&print, &print).sqrt();
            print.iter_mut().for_each(|a| *a /= n);
            Item { print, photo: v[0] as i64, person: None, quality: v[1], not: vec![] }
        })
        .collect();
    let mut rules = Rules { free: HashSet::new(), apart: HashSet::new() };
    let mut next = 1;
    let mut end = 0;
    while end < all.len() {
        end = (end + batch).min(all.len());
        let o = group(&all[..end], &rules);
        for (from, to) in o.merged {
            all.iter_mut().filter(|f| f.person == Some(from)).for_each(|f| f.person = Some(to));
        }
        o.joined.iter().for_each(|(i, p)| all[*i].person = Some(*p));
        for g in o.fresh {
            g.iter().for_each(|i| all[*i].person = Some(next));
            rules.free.insert(next);
            next += 1;
        }
        if end == all.len() {
            eprintln!("{} usulan", o.hints.len());
        }
    }
    all.iter().map(|f| f.person.unwrap_or(0)).collect()
}
