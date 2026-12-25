use potretku_core::*;

mod common;
use common::{item, library};

/// Wajah astronaut Eileen Collins, foto resmi NASA (domain publik), 200 kali 200 RGB.
const ASTRONAUT: &[u8] = include_bytes!("data/astronaut.rgb");
/// Sidik wajah yang sama menurut OpenCV, dikali 254.
const REFERENCE: [i32; 128] = [
    -2, -38, 27, 32, 11, -3, 30, 13, 7, 21, -16, 16, -16, 0, 1, -2, 27, 12, -16, -21, 11, -6, -9, 12, -18, 8, -32, -9, 7, 30, 11, 8,
    4, 16, 10, 16, -27, 33, 16, 18, 3, -42, -81, -38, -9, -3, 32, 28, 5, 29, 1, -34, -27, 4, -59, -4, -38, -6, -11, 28, -7, 11, -68,
    10, 7, -1, 8, -3, 34, -8, 51, -23, 20, -37, 14, -47, 14, 9, -14, -7, -25, 15, -26, 18, -2, -48, 23, -11, -21, -8, -29, 4, 0, -5,
    13, 5, 3, -10, -7, 9, -3, -4, 10, 9, -6, -45, 6, 8, 9, -32, -7, 8, -31, -3, 6, 3, -8, 10, -4, -7, 39, -27, -6, 16, 36, -20, -31, 3
];

fn rgba(x0: usize, y0: usize, w: usize, h: usize) -> Vec<u8> {
    let mut v = vec![90u8; w * h * 4];
    for y in 0..200 {
        for x in 0..200 {
            let i = ((y + y0) * w + x + x0) * 4;
            v[i..i + 3].copy_from_slice(&ASTRONAUT[(y * 200 + x) * 3..][..3]);
        }
    }
    v
}

fn near(a: &[u8], b: &[i32]) -> f32 {
    let a: Vec<f32> = a.iter().map(|v| f32::from(*v as i8)).collect();
    let b: Vec<f32> = b.iter().map(|v| *v as f32).collect();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    dot(&a, &b) / (dot(&a, &a) * dot(&b, &b)).sqrt()
}

#[test]
fn hasilnya_sama_dengan_opencv() {
    let f = FaceFinder::new();
    let found = f.find(rgba(0, 0, 200, 200), 200, 200);
    assert_eq!(found.len(), 1);
    let s = near(&found[0].print, &REFERENCE);
    assert!(s > 0.92, "{s}");
    // Foto yang sama di tempat lain dalam bingkai lebar.
    let wide = f.find(rgba(700, 300, 1200, 800), 1200, 800);
    assert_eq!(wide.len(), 1);
    assert!(near(&wide[0].print, &REFERENCE) > 0.9);
    let a = wide[0].area;
    assert!((a.x + a.w / 2.0 - 0.665).abs() < 0.03 && (a.y + a.h / 2.0 - 0.5).abs() < 0.06, "{a:?}");
    assert!(f.find(vec![120; 640 * 480 * 4], 640, 480).is_empty());
    assert!(f.find(vec![0; 10], 640, 480).is_empty());
    // Kotak yang digambar kasar tetap menemukan wajah di dalamnya.
    let drawn = FaceBox { x: a.x - 0.02, y: a.y - 0.02, w: a.w + 0.04, h: a.h + 0.04 };
    let one = f.find_in(rgba(700, 300, 1200, 800), 1200, 800, drawn).unwrap();
    assert_eq!(one.area, drawn);
    assert!(near(&one.print, &REFERENCE) > 0.9);
    assert!(f.find_in(rgba(700, 300, 1200, 800), 1200, 800, FaceBox { x: 0.0, y: 0.0, w: 0.2, h: 0.2 }).is_none());
}

/// Sidik buatan: orang ke-`who` dengan sedikit perbedaan tiap foto.
fn print(who: u64, photo: u64, spread: f32) -> Vec<u8> {
    let noise = |mut s: u64| {
        std::iter::repeat_with(move || {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((s >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        })
        .skip(4)
        .take(128)
        .collect::<Vec<f32>>()
    };
    let (a, b) = (noise(who * 7919 + 1), noise(who * 104_729 + photo * 31 + 5));
    a.iter().zip(b).map(|(a, b)| ((a + b * spread) * 60.0).clamp(-127.0, 127.0) as i8 as u8).collect()
}

fn face(who: u64, photo: i64, x: f32) -> FoundFace {
    FoundFace { area: FaceBox { x, y: 0.2, w: 0.1, h: 0.15 }, score: 0.95, quality: 0.9, print: print(who, photo as u64, 0.6) }
}

/// Foto 1 sampai 6 berisi orang 1, foto 4 sampai 9 juga berisi orang 2, foto 10 orang lewat.
fn filled(name: &str) -> (std::sync::Arc<PhotoIndex>, common::Temp) {
    let (l, t) = library(name);
    l.upsert((1..=10).map(|i| item(i, i * 86_400)).collect()).unwrap();
    assert_eq!(l.face_progress().unwrap(), FaceProgress { left: 10, total: 10 });
    let rows = l.pending_faces(100).unwrap();
    assert_eq!((rows.len(), rows[0].id), (10, 10));
    let faces = |id: i64| {
        let mut v = vec![];
        if id <= 6 {
            v.push(face(1, id, 0.1));
        }
        if (4..=9).contains(&id) {
            v.push(face(2, id, 0.6));
        }
        if id == 10 {
            v.push(face(3, id, 0.4));
        }
        v
    };
    l.store_faces(rows.iter().map(|r| FaceRow { photo_id: r.id, faces: faces(r.id) }).collect()).unwrap();
    assert_eq!(l.face_progress().unwrap().left, 0);
    assert_eq!(l.regroup().unwrap(), 12);
    assert_eq!(l.regroup().unwrap(), 0);
    (l, t)
}

fn owner(l: &PhotoIndex, photo: i64, x: f32) -> Option<i64> {
    l.faces(photo).unwrap().iter().find(|f| (f.area.x - x).abs() < 0.01).and_then(|f| f.person_id)
}

fn at(l: &PhotoIndex, photo: i64, x: f32) -> i64 {
    l.faces(photo).unwrap().iter().find(|f| (f.area.x - x).abs() < 0.01).unwrap().id
}

#[test]
fn berkumpul_dan_bernama() {
    let (l, _t) = filled("kumpul");
    let all = l.people().unwrap();
    assert_eq!(all.iter().map(|p| p.count).collect::<Vec<_>>(), vec![6, 6]);
    let (a, b) = (owner(&l, 1, 0.1).unwrap(), owner(&l, 9, 0.6).unwrap());
    assert_ne!(a, b);
    assert_eq!(owner(&l, 10, 0.4), None);
    l.name_person(a, " Kak Dewi ".into()).unwrap();
    l.name_person(b, "Bima".into()).unwrap();
    let cari = |q: &str, any| common::ids(&l.search(q.into(), 20_812, any).unwrap().photos);
    assert_eq!(cari("kak dewi", false), vec![6, 5, 4, 3, 2, 1]);
    assert_eq!(cari("kak dewi dan bima", false), vec![6, 5, 4]);
    assert_eq!(cari("kak dewi bima", true).len(), 9);
    assert_eq!(l.seen_with(a, 5).unwrap(), vec![b]);
    assert_eq!(common::ids(&l.timeline(Source::Person { person_id: b }).unwrap()), vec![9, 8, 7, 6, 5, 4]);
    // Album pintar tetap benar walau orangnya digabung.
    let uid = |id| l.person(id).unwrap().unwrap().uid;
    let rule = SmartRule { people: vec![uid(a), uid(b)], ..SmartRule::default() };
    let album = l.create_smart_album("Berdua".into(), rule.clone(), 1).unwrap();
    assert_eq!(common::ids(&l.timeline(Source::Album { album_id: album }).unwrap()), vec![6, 5, 4]);
    assert_eq!(l.albums().unwrap()[0].rule, Some(rule));
    // Foto terkunci tidak bocor lewat Orang.
    l.set_locked(vec![1, 2, 3], true).unwrap();
    assert_eq!(l.person(a).unwrap().unwrap().count, 3);
    l.set_person_cover(a, 5).unwrap();
    assert_eq!(l.person(a).unwrap().unwrap().photo_id, 5);
}

#[test]
fn bukan_dia_diingat() {
    let (l, _t) = filled("bukan");
    let a = owner(&l, 1, 0.1).unwrap();
    let f = at(&l, 3, 0.1);
    let undo = l.reject_face(f).unwrap();
    l.regroup().unwrap();
    assert_eq!(owner(&l, 3, 0.1), None);
    l.undo_people(&undo).unwrap();
    assert_eq!(owner(&l, 3, 0.1), Some(a));
    l.reject_face(f).unwrap();
    // Dipindai ulang karena fotonya diedit: jawabannya tetap berlaku.
    l.store_faces(vec![FaceRow { photo_id: 3, faces: vec![face(1, 3, 0.102)] }]).unwrap();
    l.regroup().unwrap();
    assert_eq!(owner(&l, 3, 0.1), None);
    // Ditandai sebagai orang baru, lalu dipindai ulang.
    l.set_face_person(at(&l, 3, 0.1), None, "Naya".into()).unwrap();
    let n = owner(&l, 3, 0.1).unwrap();
    l.store_faces(vec![FaceRow { photo_id: 3, faces: vec![face(1, 3, 0.1)] }]).unwrap();
    l.regroup().unwrap();
    assert_eq!(owner(&l, 3, 0.1), Some(n));
    assert_eq!(l.person(n).unwrap().unwrap().name, "Naya");
    // Bukan wajah.
    let undo = l.drop_face(at(&l, 1, 0.1)).unwrap();
    assert!(l.faces(1).unwrap().is_empty());
    l.undo_people(&undo).unwrap();
    assert_eq!(l.faces(1).unwrap().len(), 1);
    // Wajah yang digambar sendiri tidak hilang saat dipindai ulang.
    l.draw_face(10, FaceBox { x: 0.7, y: 0.5, w: 0.1, h: 0.1 }, None, Some(n), String::new()).unwrap();
    l.store_faces(vec![FaceRow { photo_id: 10, faces: vec![face(3, 10, 0.4)] }]).unwrap();
    assert_eq!(owner(&l, 10, 0.7), Some(n));
}

#[test]
fn gabung_dan_urungkan() {
    let (l, _t) = filled("gabung");
    let (a, b) = (owner(&l, 1, 0.1).unwrap(), owner(&l, 9, 0.6).unwrap());
    l.name_person(a, "Dewi".into()).unwrap();
    let undo = l.merge_people(vec![a], b).unwrap();
    let p = l.person(b).unwrap().unwrap();
    assert_eq!((p.name.as_str(), p.count), ("Dewi", 9));
    assert!(l.person(a).unwrap().is_none());
    // Keputusan lama tentang orang yang sudah melebur mengikuti ke tujuannya.
    l.reject_face(at(&l, 2, 0.1)).unwrap();
    l.store_faces(vec![FaceRow { photo_id: 2, faces: vec![face(1, 2, 0.1)] }]).unwrap();
    l.regroup().unwrap();
    assert_eq!(owner(&l, 2, 0.1), None);
    l.undo_people(&undo).unwrap();
    assert_eq!(l.person(a).unwrap().unwrap().name, "Dewi");
    assert_eq!(l.person(b).unwrap().unwrap().name, "");
    assert_eq!(l.person(b).unwrap().unwrap().count, 6);
}

#[test]
fn pertanyaan_dan_jawabannya() {
    let (l, _t) = library("tanya");
    l.upsert((1..=8).map(|i| item(i, i * 86_400)).collect()).unwrap();
    // Orang yang sama di dua masa: cukup mirip untuk ditanyakan, belum cukup untuk digabung sendiri.
    let mix = |old: bool, photo: i64| {
        let (a, b, c) = (print(1, photo as u64, 0.3), print(if old { 8 } else { 9 }, 0, 0.0), 1.2);
        let v = a.iter().zip(&b).map(|(a, b)| (f32::from(*a as i8) + f32::from(*b as i8) * c).clamp(-127.0, 127.0) as i8 as u8).collect();
        FoundFace { print: v, ..face(1, photo, 0.3) }
    };
    l.store_faces((1..=8).map(|i| FaceRow { photo_id: i, faces: vec![mix(i <= 4, i)] }).collect()).unwrap();
    l.regroup().unwrap();
    let (a, b) = (owner(&l, 1, 0.3).unwrap(), owner(&l, 8, 0.3).unwrap());
    assert_ne!(a, b);
    let h = l.person_hints(10).unwrap();
    assert_eq!(h.len(), 1);
    let undo = l.keep_apart(a, b).unwrap();
    l.regroup().unwrap();
    assert!(l.person_hints(10).unwrap().is_empty());
    l.undo_people(&undo).unwrap();
    l.regroup().unwrap();
    assert_eq!(l.person_hints(10).unwrap().len(), 1);
    l.merge_people(vec![a], b).unwrap();
    l.regroup().unwrap();
    assert!(l.person_hints(10).unwrap().is_empty());
    assert_eq!(l.person(b).unwrap().unwrap().count, 8);
}

#[test]
fn cepat_untuk_puluhan_ribu_wajah() {
    let (l, _t) = library("banyak");
    l.upsert((1..=20_000).map(|i| item(i, i * 3_600)).collect()).unwrap();
    let mut slow = 0.0f32;
    for part in (1..=20_000i64).collect::<Vec<_>>().chunks(1_000) {
        l.store_faces(part.iter().map(|i| FaceRow { photo_id: *i, faces: vec![face((*i as u64 % 3).pow(2) * 50 + *i as u64 % 97, *i, 0.1), face(1_000 + *i as u64, *i, 0.5)] }).collect()).unwrap();
        let t = std::time::Instant::now();
        l.regroup().unwrap();
        slow = slow.max(t.elapsed().as_secs_f32());
    }
    let t = std::time::Instant::now();
    let n = l.people().unwrap().len();
    eprintln!("40.000 wajah: {n} orang, kelompok paling lambat {slow:.2} dtk, daftar {:.0} ms", t.elapsed().as_secs_f32() * 1e3);
    assert!(n > 90);
    if !cfg!(debug_assertions) {
        assert!(slow < 20.0, "{slow}");
    }
}
