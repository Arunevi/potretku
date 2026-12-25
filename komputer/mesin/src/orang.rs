//! Orang dan wajah di komputer.
//!
//! Mencari dan mengelompokkan wajah dikerjakan inti, sama seperti di HP. Di sini diatur kapan dan dari gambar yang
//! mana: foto di komputer dibaca dari filenya, foto di NAS dari ukuran sedangnya. Foto yang sudah dipindai
//! perangkat lain tidak dipindai lagi, karena hasilnya datang lewat catatan di NAS.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use potretku_core::{FaceBox, FaceFinder, FaceRow, FoundFace, Located, PeopleUndo, Person};
use potretku_gambar::{Batas, Gambar};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Galat, Hasil, Mesin, alamat, kunci, nas, versi_file};

/// Cukup untuk menemukan wajah kecil di foto ramai.
const SISI: Batas = Batas { pendek: 1600, panjang: 1600 };
/// Wajah sebanyak ini dikumpulkan dulu sebelum dikelompokkan lagi.
const SEKALI: usize = 600;
/// Gambar NAS yang boleh menunggu dipindai di memori.
const TITIPAN: usize = 16;
const URUNGAN: usize = 40;
/// Sisi potret yang ditampilkan.
const POTRET: u32 = 320;

pub(crate) struct SisiOrang {
    folder: PathBuf,
    pekerja: rayon::ThreadPool,
    bangun: (Mutex<bool>, Condvar),
    /// Naik setiap kali daftar orangnya berubah.
    versi: AtomicUsize,
    sisa: AtomicI64,
    semua: AtomicI64,
    jalan: AtomicBool,
    /// Wajah yang belum ikut dikelompokkan.
    baru: AtomicUsize,
    /// Gambar yang baru saja diterima dari NAS untuk dibuat gambar kecilnya, supaya tidak perlu diambil dua kali.
    titipan: Mutex<VecDeque<(i64, Gambar)>>,
    /// Kapan wajah lain disesuaikan dengan keputusan terakhir pengguna.
    rapikan: Mutex<Option<Instant>>,
    kelompok: Mutex<()>,
    /// Nomor terakhir, dan yang masih bisa diurungkan.
    urungan: Mutex<(u64, VecDeque<Urungan>)>,
}

type Urungan = (u64, Vec<PeopleUndo>);

impl SisiOrang {
    pub fn buka(folder: &Path) -> Hasil<Self> {
        let inti = std::thread::available_parallelism().map_or(4, |n| n.get());
        let pekerja = rayon::ThreadPoolBuilder::new()
            .num_threads((inti / 2).clamp(1, 4))
            .thread_name(|i| format!("wajah-{i}"))
            .build()
            .map_err(|e| Galat(e.to_string()))?;
        let folder = folder.join("potret");
        std::fs::create_dir_all(&folder)?;
        Ok(Self {
            folder,
            pekerja,
            bangun: Default::default(),
            versi: AtomicUsize::new(1),
            sisa: Default::default(),
            semua: Default::default(),
            jalan: Default::default(),
            baru: Default::default(),
            titipan: Default::default(),
            rapikan: Default::default(),
            kelompok: Default::default(),
            urungan: Default::default(),
        })
    }

    pub fn bangunkan(&self) {
        *kunci(&self.bangun.0) = true;
        self.bangun.1.notify_all();
    }

    pub fn berubah(&self) {
        self.versi.fetch_add(1, Relaxed);
    }

    pub fn json(&self, nyala: bool) -> Value {
        json!({"versi": self.versi.load(Relaxed), "sisa": self.sisa.load(Relaxed), "semua": self.semua.load(Relaxed), "jalan": self.jalan.load(Relaxed), "nyala": nyala})
    }

    /// Potret yang lama tidak dibuka dibuang. Isinya bisa dipotong lagi kapan saja.
    fn rapikan_potret(&self) {
        let batas = std::time::SystemTime::now() - Duration::from_secs(90 * 86_400);
        for e in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            if e.metadata().and_then(|m| m.modified()).is_ok_and(|m| m < batas) {
                _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Mencari wajah. Satu gambar yang aneh tidak boleh menghentikan semuanya.
fn cari(g: &Gambar) -> Vec<FoundFace> {
    std::panic::catch_unwind(|| match g.batasi(SISI) {
        Ok(g) => FaceFinder::new().find(g.rgba(), g.lebar, g.tinggi),
        Err(_) => vec![],
    })
    .unwrap_or_default()
}

fn kotak(a: &FaceBox) -> Value {
    json!([a.x, a.y, a.w, a.h])
}

/// Potongan persegi di sekitar wajah: letak dan sisinya dalam piksel.
fn bingkai(a: &FaceBox, lebar: u32, tinggi: u32) -> (u32, u32, u32) {
    let (w, h) = (lebar as f32, tinggi as f32);
    let sisi = ((a.w * w).max(a.h * h) * 1.7).min(w).min(h).max(1.0);
    let x = ((a.x + a.w / 2.0) * w - sisi / 2.0).clamp(0.0, w - sisi);
    // Sedikit ke atas, supaya rambutnya ikut.
    let y = ((a.y + a.h * 0.46) * h - sisi / 2.0).clamp(0.0, h - sisi);
    (x as u32, y as u32, sisi as u32)
}

#[derive(Deserialize)]
struct Minta {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    ids: Vec<i64>,
    #[serde(default)]
    teks: String,
    #[serde(default)]
    ya: bool,
    /// Nomor orangnya. Kosong berarti orang baru bernama `teks`.
    orang: Option<i64>,
    kotak: Option<[f32; 4]>,
}

impl Mesin {
    pub(crate) fn wajah_nyala(&self) -> bool {
        self.indeks.setting("wajah".into()).ok().flatten().as_deref() != Some("0")
    }

    /// Menyalakan pemindai wajah di latar belakang.
    pub(crate) fn jaga_orang(self: &Arc<Self>) {
        let m = Arc::downgrade(self);
        std::thread::spawn(move || {
            if let Some(m) = m.upgrade() {
                m.orang.rapikan_potret();
            }
            loop {
                let Some(m) = m.upgrade() else { return };
                let bangun = {
                    let g = kunci(&m.orang.bangun.0);
                    let (mut g, _) = m.orang.bangun.1.wait_timeout_while(g, Duration::from_secs(1), |b| !*b).unwrap_or_else(|e| e.into_inner());
                    std::mem::take(&mut *g)
                };
                if m.berhenti.load(Relaxed) {
                    return;
                }
                let rapi = kunci(&m.orang.rapikan).take_if(|t| *t <= Instant::now()).is_some();
                let h = if bangun {
                    m.orang.jalan.store(true, Relaxed);
                    m.pindai_wajah()
                } else if rapi {
                    m.kelompokkan()
                } else {
                    Ok(())
                };
                m.orang.jalan.store(false, Relaxed);
                if let Err(e) = h {
                    eprintln!("wajah: {e}");
                }
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn orang_versi(&self) -> usize {
        self.orang.versi.load(Relaxed)
    }

    fn hitung_wajah(&self) -> Hasil<()> {
        let p = self.indeks.face_progress()?;
        self.orang.sisa.store(p.left, Relaxed);
        self.orang.semua.store(p.total, Relaxed);
        Ok(())
    }

    /// Mencari wajah di semua foto yang belum pernah dipindai, dari yang terbaru.
    pub(crate) fn pindai_wajah(&self) -> Hasil<()> {
        if !self.wajah_nyala() {
            return Ok(());
        }
        self.hitung_wajah()?;
        let mut antre: VecDeque<i64> = self.indeks.pending_faces(u32::MAX)?.into_iter().map(|p| p.id).collect();
        let mut sudah: HashSet<i64> = HashSet::new();
        while !self.berhenti.load(Relaxed) && self.wajah_nyala() {
            // Yang dititipkan selalu didahulukan, karena memakan memori.
            let titip: Vec<(i64, Gambar)> = kunci(&self.orang.titipan).drain(..).collect();
            let rows: Vec<FaceRow> = if titip.is_empty() {
                let k: Vec<i64> = antre.drain(..antre.len().min(32)).filter(|i| !sudah.contains(i)).collect();
                if k.is_empty() && antre.is_empty() {
                    break;
                }
                // Hasil dari perangkat lain bisa datang selagi yang di sini berjalan.
                let l: Vec<Located> = self.indeks.located(&k)?.into_iter().filter(|l| self.indeks.needs_faces(l.id).unwrap_or(false)).collect();
                self.orang.pekerja.install(|| l.par_iter().filter_map(|l| Some(FaceRow { photo_id: l.id, faces: self.isi_wajah(l)?.as_ref().map(cari).unwrap_or_default() })).collect())
            } else {
                sudah.extend(titip.iter().map(|t| t.0));
                self.orang.pekerja.install(|| titip.par_iter().map(|(id, g)| FaceRow { photo_id: *id, faces: cari(g) }).collect())
            };
            if rows.is_empty() {
                continue;
            }
            let n = rows.iter().map(|r| r.faces.len()).sum();
            self.indeks.store_faces(rows)?;
            self.hitung_wajah()?;
            if self.orang.baru.fetch_add(n, Relaxed) + n >= SEKALI {
                self.kelompokkan()?;
            }
        }
        if self.orang.baru.load(Relaxed) > 0 { self.kelompokkan() } else { Ok(()) }
    }

    fn kelompokkan(&self) -> Hasil<()> {
        let _satu = kunci(&self.orang.kelompok);
        self.orang.baru.store(0, Relaxed);
        self.indeks.regroup()?;
        self.orang.berubah();
        // Hasil pindainya ikut dikirim ke perangkat lain.
        self.berubah();
        self.nas.bangunkan(Duration::from_secs(3));
        Ok(())
    }

    /// Gambar untuk dicari wajahnya. `None` kalau belum bisa diambil sekarang, `Some(None)` kalau memang rusak.
    fn isi_wajah(&self, l: &Located) -> Option<Option<Gambar>> {
        if nas::dari_nas(l) {
            // Yang belum punya ukuran sedang akan dititipkan begitu gambarnya disiapkan.
            return self.nas.sedang(l).ok().flatten().map(Some);
        }
        let p = alamat(l);
        match std::panic::catch_unwind(|| potretku_gambar::foto(&p, SISI)) {
            Ok(Ok(t)) => Some(Some(t.gambar)),
            // Disk yang baru saja dicabut bukan berarti fotonya rusak.
            _ => p.exists().then_some(None),
        }
    }

    /// Menitipkan gambar yang kebetulan sedang terbuka.
    pub(crate) fn titip_wajah(&self, id: i64, g: Gambar) {
        if !self.wajah_nyala() || !self.indeks.needs_faces(id).unwrap_or(false) {
            return;
        }
        let Ok(g) = g.batasi(SISI) else { return };
        let mut t = kunci(&self.orang.titipan);
        if t.len() < TITIPAN && !t.iter().any(|x| x.0 == id) {
            t.push_back((id, g));
            drop(t);
            self.orang.bangunkan();
        }
    }

    // --- Potret ---

    /// JPEG persegi berisi satu wajah. `a` adalah letak wajahnya di foto itu.
    pub(crate) fn potret(&self, id: i64, a: FaceBox) -> Hasil<Vec<u8>> {
        let l = self.satu(id)?;
        let letak = [a.x, a.y, a.w, a.h].map(|v| ((v * 4096.0) as i32).to_string()).join("-");
        let file = self.orang.folder.join(format!("{id}-{:x}-{letak}.jpg", versi_file(&l)));
        if let Ok(b) = std::fs::read(&file) {
            return Ok(b);
        }
        let potong = |g: &Gambar| -> Hasil<Vec<u8>> {
            let (x, y, s) = bingkai(&a, g.lebar, g.tinggi);
            Ok(g.potong(x, y, s, s).batasi(Batas { pendek: POTRET, panjang: POTRET })?.jpeg(86)?)
        };
        // Gambar kecilnya sudah cukup kalau wajahnya memenuhi foto.
        let kecil = self.kecil(&l).ok().and_then(|b| Gambar::dari_jpeg(&b).ok());
        let b = match kecil {
            Some(g) if bingkai(&a, g.lebar, g.tinggi).2 >= POTRET * 3 / 4 => potong(&g)?,
            k => match self.isi_wajah(&l).flatten().or(k) {
                Some(g) => potong(&g)?,
                None => return Err("Fotonya sedang tidak terjangkau.".into()),
            },
        };
        _ = std::fs::write(&file, &b);
        Ok(b)
    }

    // --- Perintah layar ---

    pub(crate) fn perintah_orang(self: &Arc<Self>, nama: &str, v: &Value) -> Option<Hasil<Value>> {
        let jalan: fn(&Arc<Self>, Minta) -> Hasil<Value> = match nama {
            "orang" => |m, _| m.orang_json(),
            "wajah" => |m, q| {
                Ok(m.indeks.faces(q.id)?.into_iter().map(|f| json!({"id": f.id, "k": kotak(&f.area), "o": f.person_id, "n": f.name})).collect())
            },
            "wajah_nyala" => |m, q| {
                m.indeks.set_setting("wajah".into(), if q.ya { "1" } else { "0" }.into())?;
                m.orang.berubah();
                m.orang.bangunkan();
                Ok(Value::Null)
            },
            "orang_nama" => |m, q| m.catat(vec![m.indeks.name_person(q.id, q.teks)?]),
            "orang_sembunyi" => |m, q| m.catat(vec![m.indeks.set_person_hidden(q.id, q.ya)?]),
            "orang_semat" => |m, q| m.catat(vec![m.indeks.set_person_pinned(q.id, q.ya)?]),
            "orang_sampul" => |m, q| m.catat(vec![m.indeks.set_person_cover(q.id, q.ids.first().copied().ok_or("Pilih fotonya dulu.")?)?]),
            "orang_gabung" => |m, q| m.catat(vec![m.indeks.merge_people(q.ids, q.id)?]),
            "orang_beda" => |m, q| m.catat(vec![m.indeks.keep_apart(q.id, q.orang.ok_or("Pasangannya tidak dikenali.")?)?]),
            // Semua wajah orang ini di foto-foto itu.
            "orang_bukan" => |m, q| {
                let mut u = vec![];
                for foto in q.ids {
                    for f in m.indeks.faces(foto)?.into_iter().filter(|f| f.person_id == Some(q.id)) {
                        u.push(m.indeks.reject_face(f.id)?);
                    }
                }
                m.catat(u)
            },
            "wajah_orang" => |m, q| m.catat(vec![m.indeks.set_face_person(q.id, q.orang, q.teks)?]),
            "wajah_bukan" => |m, q| m.catat(vec![m.indeks.reject_face(q.id)?]),
            "wajah_buang" => |m, q| m.catat(vec![m.indeks.drop_face(q.id)?]),
            "wajah_gambar" => |m, q| {
                let [x, y, w, h] = q.kotak.filter(|k| k.iter().all(|v| v.is_finite()) && k[2] > 0.0 && k[3] > 0.0).ok_or("Kotaknya tidak dikenali.")?;
                let area = FaceBox { x, y, w, h };
                // Kalau di situ memang terbaca wajah, sidiknya ikut dipakai mengenali foto lain.
                let dapat = m.isi_wajah(&m.satu(q.id)?).flatten().and_then(|g| std::panic::catch_unwind(|| FaceFinder::new().find_in(g.rgba(), g.lebar, g.tinggi, area)).ok().flatten());
                m.catat(vec![m.indeks.draw_face(q.id, area, dapat, q.orang, q.teks)?])
            },
            "orang_urung" => |m, q| {
                let u = {
                    let mut s = kunci(&m.orang.urungan);
                    s.1.iter().position(|u| u.0 as i64 == q.id).and_then(|i| s.1.remove(i)).ok_or("Ini sudah tidak bisa diurungkan.")?
                };
                for u in u.1.iter().rev() {
                    m.indeks.undo_people(u)?;
                }
                m.sesudah_ubah();
                Ok(Value::Null)
            },
            _ => return None,
        };
        let q = if v.is_null() { json!({}) } else { v.clone() };
        Some(serde_json::from_value(q).map_err(|e| Galat(format!("Permintaan tidak dikenali: {e}"))).and_then(|q| jalan(self, q)))
    }

    /// Mengingat keadaan sebelumnya, dan mengembalikan nomor untuk Urungkan.
    fn catat(&self, u: Vec<PeopleUndo>) -> Hasil<Value> {
        let n = {
            let mut s = kunci(&self.orang.urungan);
            s.0 += 1;
            let n = s.0;
            s.1.push_back((n, u));
            while s.1.len() > URUNGAN {
                s.1.pop_front();
            }
            n
        };
        self.sesudah_ubah();
        Ok(json!({ "urung": n }))
    }

    fn sesudah_ubah(&self) {
        self.orang.berubah();
        self.berubah();
        // Wajah lain yang mirip ikut menyesuaikan sebentar lagi.
        *kunci(&self.orang.rapikan) = Some(Instant::now() + Duration::from_millis(2500));
        self.nas.bangunkan(Duration::from_secs(4));
    }

    fn orang_json(&self) -> Hasil<Value> {
        // Dibaca paling awal, supaya perubahan di tengah jalan memicu muat ulang.
        let versi = self.orang.versi.load(Relaxed);
        let mut foto: HashMap<i64, Vec<i64>> = HashMap::new();
        for (o, f) in self.indeks.people_photos()? {
            foto.entry(o).or_default().push(f);
        }
        let satu = |p: &Person| json!({"id": p.id, "uid": p.uid, "n": p.name, "sembunyi": p.hidden, "semat": p.pinned, "foto": p.photo_id, "k": kotak(&p.area)});
        let orang: Vec<Value> = self
            .indeks
            .people()?
            .iter()
            .map(|p| {
                let mut o = satu(p);
                o["ids"] = json!(foto.remove(&p.id).unwrap_or_default());
                o
            })
            .collect();
        let tanya: Vec<Value> = self.indeks.person_hints(40)?.iter().map(|p| json!([p.a.id, p.b.id])).collect();
        Ok(json!({"versi": versi, "orang": orang, "tanya": tanya, "ganti": self.indeks.person_aliases()?.into_iter().collect::<HashMap<_, _>>()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bingkai_selalu_di_dalam_foto() {
        for a in [[0.0, 0.0, 0.1, 0.1], [0.9, 0.9, 0.1, 0.1], [0.4, 0.3, 0.2, 0.3], [0.0, 0.0, 1.0, 1.0]] {
            let (x, y, s) = bingkai(&FaceBox { x: a[0], y: a[1], w: a[2], h: a[3] }, 1200, 800);
            assert!(s > 0 && x + s <= 1200 && y + s <= 800, "{a:?}: {x} {y} {s}");
        }
    }
}
