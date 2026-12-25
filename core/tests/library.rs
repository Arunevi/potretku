use std::time::Instant;

use potretku_core::*;

const DAY: i64 = 86_400;

fn item(id: i64, taken: i64) -> MediaItem {
    MediaItem {
        media_id: id,
        name: format!("IMG_{id}.jpg"),
        path: "DCIM/Camera/".into(),
        bucket_id: 1,
        bucket: "Camera".into(),
        mime: "image/jpeg".into(),
        size: 1000 + id,
        width: 4000,
        height: 3000,
        duration_ms: 0,
        taken_local: Some(taken),
        modified_local: taken,
        trashed: false,
        expires: 0,
    }
}

fn located(id: i64, lat: f64, lon: f64) -> MetaRow {
    MetaRow {
        id,
        meta: Meta {
            lat: Some(lat),
            lon: Some(lon),
            ..Meta::default()
        },
        ok: true,
    }
}

struct Temp(std::path::PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn library(name: &str) -> (std::sync::Arc<PhotoIndex>, Temp) {
    let dir = std::env::temp_dir().join(format!("potretku-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    (
        PhotoIndex::open(dir.join("indeks.db").to_string_lossy().into_owned()).unwrap(),
        Temp(dir),
    )
}

fn ids(packed: &[u8]) -> Vec<i64> {
    let n = i32::from_le_bytes(packed[..4].try_into().unwrap()) as usize;
    assert_eq!(packed.len(), 4 + n * 37);
    (0..n)
        .map(|i| i64::from_le_bytes(packed[4 + i * 8..12 + i * 8].try_into().unwrap()))
        .collect()
}

#[test]
fn urutan_dan_perubahan() {
    let (l, _t) = library("urutan");
    assert_eq!(
        l.upsert(vec![
            item(1, 10 * DAY),
            item(2, 30 * DAY),
            item(3, 20 * DAY)
        ])
        .unwrap(),
        3
    );
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![2, 3, 1]);
    // Pindai ulang tanpa perubahan tidak menulis apa pun.
    assert_eq!(
        l.upsert(vec![
            item(1, 10 * DAY),
            item(2, 30 * DAY),
            item(3, 20 * DAY)
        ])
        .unwrap(),
        0
    );
    let mut moved = item(2, 30 * DAY);
    moved.bucket_id = 7;
    moved.bucket = "Liburan".into();
    moved.path = "Pictures/Liburan/".into();
    assert_eq!(l.upsert(vec![moved]).unwrap(), 1);
    assert_eq!(
        l.folders()
            .unwrap()
            .iter()
            .map(|f| (f.name.clone(), f.count))
            .collect::<Vec<_>>(),
        vec![("Liburan".into(), 1), ("Camera".into(), 2)]
    );
    assert_eq!(l.retain(vec![1, 2]).unwrap(), 1);
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![2, 1]);
}

#[test]
fn favorit_dan_album_tetap_ada_saat_nomor_berganti() {
    let (l, _t) = library("nomor");
    l.upsert(vec![item(1, DAY), item(2, 2 * DAY)]).unwrap();
    let a = l.create_album("  Keluarga ".into(), 5).unwrap();
    assert_eq!(l.add_to_album(a, vec![1, 2], 6).unwrap(), 2);
    assert_eq!(l.add_to_album(a, vec![1], 7).unwrap(), 0);
    l.set_favorite(vec![1], true).unwrap();
    // MediaStore dibangun ulang: semua nomor berubah.
    l.retain(vec![]).unwrap();
    assert!(ids(&l.timeline(Source::All).unwrap()).is_empty());
    assert_eq!(l.albums().unwrap()[0].count, 0);
    let mut again = item(1, DAY);
    again.media_id = 900;
    l.upsert(vec![again]).unwrap();
    assert_eq!(ids(&l.timeline(Source::Favorites).unwrap()), vec![1]);
    assert_eq!(l.file_ref(1).unwrap().unwrap().media_id, 900);
    let al = &l.albums().unwrap()[0];
    assert_eq!(
        (al.name.as_str(), al.count, al.cover),
        ("Keluarga", 1, Some(1))
    );
    l.delete_album(a).unwrap();
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![1]);
}

#[test]
fn sampah() {
    let (l, _t) = library("sampah");
    l.upsert(vec![item(1, DAY), item(2, 2 * DAY)]).unwrap();
    l.set_favorite(vec![2], true).unwrap();
    let mut t = item(2, 2 * DAY);
    t.trashed = true;
    t.name = ".trashed-1700000000-IMG_2.jpg".into();
    t.expires = 1_700_000_000;
    l.upsert(vec![t]).unwrap();
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![1]);
    assert_eq!(ids(&l.timeline(Source::Trash).unwrap()), vec![2]);
    assert!(ids(&l.timeline(Source::Favorites).unwrap()).is_empty());
    assert_eq!(l.photo(2).unwrap().unwrap().name, "IMG_2.jpg");
    l.upsert(vec![item(2, 2 * DAY)]).unwrap();
    assert_eq!(ids(&l.timeline(Source::Favorites).unwrap()), vec![2]);
    assert_eq!(l.counts().unwrap().trash, 0);
}

#[test]
fn waktu_dari_nama_file_dan_exif() {
    let (l, _t) = library("waktu");
    let mut wa = item(1, 0);
    wa.name = "IMG-20220817-WA0003.jpg".into();
    wa.taken_local = None;
    wa.modified_local = 20_000 * DAY;
    let mut polos = item(2, 0);
    polos.name = "gambar.jpg".into();
    polos.taken_local = None;
    polos.modified_local = 20_001 * DAY;
    l.upsert(vec![wa.clone(), polos.clone()]).unwrap();
    assert_eq!(
        l.photo(1).unwrap().unwrap().taken_local,
        19_221 * DAY + 12 * 3600
    );
    let exif = 19_000 * DAY + 60;
    l.store_meta(vec![MetaRow {
        id: 2,
        meta: Meta {
            taken_local: Some(exif),
            ..Meta::default()
        },
        ok: true,
    }])
    .unwrap();
    assert_eq!(l.photo(2).unwrap().unwrap().taken_local, exif);
    // Pindai ulang tidak mengembalikan waktu tebakan.
    assert_eq!(l.upsert(vec![wa, polos]).unwrap(), 0);
    assert_eq!(l.photo(2).unwrap().unwrap().taken_local, exif);
}

#[test]
fn tempat_dan_pencarian() {
    let (l, _t) = library("cari");
    let d = |y: i64, k: i64| ((y - 1970) * 365 + (y - 1969) / 4 + k) * DAY; // cukup teliti untuk uji ini
    let mut v = item(3, d(2022, 40));
    v.mime = "video/mp4".into();
    v.name = "VID_3.mp4".into();
    l.upsert(vec![
        item(1, d(2024, 100)),
        item(2, d(2022, 30)),
        v,
        item(4, d(2022, 200)),
    ])
    .unwrap();
    assert_eq!(
        l.pending_meta(10)
            .unwrap()
            .iter()
            .map(|p| p.id)
            .collect::<Vec<_>>(),
        vec![1, 4, 3, 2]
    );
    l.store_meta(vec![
        located(1, -6.9025, 107.6187),
        located(2, 35.6586, 139.7454),
        located(3, 35.6586, 139.7454),
    ])
    .unwrap();
    l.store_meta(vec![MetaRow {
        id: 4,
        meta: Meta::default(),
        ok: false,
    }])
    .unwrap();
    assert!(l.pending_meta(10).unwrap().is_empty());
    let p = l.places().unwrap();
    assert_eq!(
        (p[0].country.as_str(), p[0].count, p[0].cover),
        ("Jepang", 2, 3)
    );
    assert_eq!(
        (p[1].name.as_str(), p[1].region.as_str()),
        ("Bandung", "Jawa Barat")
    );

    let cari = |q: &str| ids(&l.search(q.into(), 20_812).unwrap().photos);
    assert_eq!(cari("video japan 2022"), vec![3]);
    assert_eq!(cari("jepang"), vec![3, 2]);
    assert_eq!(cari("jawa barat"), vec![1]);
    assert_eq!(cari("jepang bandung"), vec![1, 3, 2]);
    assert_eq!(cari("2022"), vec![4, 3, 2]);
    assert_eq!(cari("IMG_4"), vec![4]);
    assert!(cari("bandung 2022").is_empty());
    assert!(cari("").is_empty());
    assert!(cari("'; DROP TABLE photo; --").is_empty());

    l.set_folder_hidden(1, true).unwrap();
    assert!(ids(&l.timeline(Source::All).unwrap()).is_empty());
    assert_eq!(
        ids(&l.timeline(Source::Folder { bucket_id: 1 }).unwrap()).len(),
        4
    );
    assert!(l.places().unwrap().is_empty());
}

#[test]
fn buka_lagi() {
    let dir = std::env::temp_dir().join(format!("potretku-buka-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let _t = Temp(dir.clone());
    let path = dir.join("i.db").to_string_lossy().into_owned();
    {
        let l = PhotoIndex::open(path.clone()).unwrap();
        l.upsert(vec![item(1, DAY)]).unwrap();
        l.set_setting("tema".into(), "gelap".into()).unwrap();
    }
    let l = PhotoIndex::open(path).unwrap();
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![1]);
    assert_eq!(l.setting("tema".into()).unwrap().as_deref(), Some("gelap"));
}

/// Seukuran koleksi sungguhan. Batasnya longgar supaya tidak rapuh di mesin CI.
#[test]
fn lima_puluh_ribu_foto() {
    let (l, _t) = library("besar");
    let n = 50_000i64;
    let all: Vec<_> = (0..n)
        .map(|i| item(i + 1, 15_000 * DAY + i * 7_000))
        .collect();
    let mut log = vec![];
    let mut time = |what: &str, max_ms: u128, f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        let ms = t.elapsed().as_millis();
        log.push(format!("{what}: {ms} ms"));
        assert!(
            !cfg!(not(debug_assertions)) || ms <= max_ms,
            "{what} butuh {ms} ms"
        );
    };
    time("indeks awal", 6_000, &mut || {
        assert_eq!(l.upsert(all.clone()).unwrap(), n as u32)
    });
    time("pindai ulang", 3_000, &mut || {
        assert_eq!(l.upsert(all.clone()).unwrap(), 0)
    });
    let meta: Vec<_> = (1..=n)
        .map(|i| {
            located(
                i,
                -6.9 + (i % 997) as f64 / 300.0,
                107.6 + (i % 1009) as f64 / 300.0,
            )
        })
        .collect();
    time("lokasi", 20_000, &mut || {
        meta.chunks(500)
            .for_each(|c| l.store_meta(c.to_vec()).unwrap())
    });
    time("lini masa", 600, &mut || {
        assert_eq!(ids(&l.timeline(Source::All).unwrap()).len(), n as usize)
    });
    time("peta", 1_500, &mut || {
        assert!(l.map_tree(i32::MIN, i32::MAX).unwrap().len() > n as usize * 8)
    });
    time("cari", 600, &mut || {
        assert!(!ids(&l.search("jawa barat 2013".into(), 20_812).unwrap().photos).is_empty())
    });
    time("tempat", 600, &mut || {
        assert!(!l.places().unwrap().is_empty())
    });
    time("hitung", 600, &mut || {
        assert_eq!(l.counts().unwrap().all, n)
    });
    println!("{}", log.join("\n"));
}

#[test]
fn arsip_terkunci_dan_ubahan_sendiri() {
    let (l, _t) = library("ubahan");
    l.upsert((1..=6).map(|i| item(i, i * 10 * DAY)).collect())
        .unwrap();
    l.set_archived(vec![1], true).unwrap();
    l.set_locked(vec![2], true).unwrap();
    assert_eq!(ids(&l.timeline(Source::All).unwrap()), vec![6, 5, 4, 3]);
    assert_eq!(ids(&l.timeline(Source::Archive).unwrap()), vec![1]);
    assert_eq!(ids(&l.timeline(Source::Locked).unwrap()), vec![2]);
    let c = l.counts().unwrap();
    assert_eq!((c.all, c.archived, c.locked), (4, 1, 1));

    l.set_caption(3, " Ulang tahun Naya ".into()).unwrap();
    assert_eq!(
        l.photo(3).unwrap().unwrap().caption.as_deref(),
        Some("Ulang tahun Naya")
    );
    assert_eq!(
        ids(&l.search("naya".into(), 20_000).unwrap().photos),
        vec![3]
    );

    // Tanggal dan lokasi yang diubah sendiri tidak tertimpa pemindaian atau isi file.
    l.set_taken(vec![3], vec![100 * DAY]).unwrap();
    assert_eq!(ids(&l.timeline(Source::All).unwrap())[0], 3);
    let mut again = item(3, 30 * DAY);
    again.size += 5;
    l.upsert(vec![again]).unwrap();
    l.set_spots(vec![Spot {
        id: 3,
        lat: Some(-6.9),
        lon: Some(107.6),
    }])
    .unwrap();
    l.store_meta(vec![located(3, 35.68, 139.76)]).unwrap();
    let p = l.photo(3).unwrap().unwrap();
    assert_eq!(
        (p.taken_local, p.place.as_deref()),
        (100 * DAY, Some("Bandung"))
    );
    assert_eq!(
        ids(&l.timeline(Source::Days { from: 50, to: 60 }).unwrap()),
        vec![6, 5]
    );
    // Nomor MediaStore hilang, tapi keterangannya diingat.
    l.retain(vec![1, 2, 4, 5, 6]).unwrap();
    let mut back = item(3, 30 * DAY);
    back.media_id = 90;
    back.size += 5;
    l.upsert(vec![back]).unwrap();
    assert_eq!(
        l.photo(3).unwrap().unwrap().caption.as_deref(),
        Some("Ulang tahun Naya")
    );
}

#[test]
fn album_pintar() {
    let (l, _t) = library("pintar");
    l.upsert((1..=4).map(|i| item(i, i * 400 * DAY)).collect())
        .unwrap();
    l.store_meta(vec![
        located(1, -6.9, 107.6),
        located(2, -6.9, 107.6),
        located(3, 35.68, 139.76),
    ])
    .unwrap();
    let rule = SmartRule {
        places: vec!["Jawa Barat".into()],
        years: vec![1972],
        kinds: vec![],
    };
    let a = l
        .create_smart_album("Bandung lama".into(), rule.clone(), 1)
        .unwrap();
    assert_eq!(
        ids(&l.timeline(Source::Album { album_id: a }).unwrap()),
        vec![2]
    );
    let all = l.albums().unwrap();
    assert_eq!(
        (all[0].count, all[0].cover, all[0].rule.clone()),
        (1, Some(2), Some(rule))
    );
    assert!(
        ids(&l
            .timeline(Source::Smart {
                rule: SmartRule::default()
            })
            .unwrap())
        .is_empty()
    );
    assert_eq!(l.find_places("bandu".into(), 5)[0].name, "Bandung");
}

#[test]
fn perjalanan_dan_kilas_balik() {
    let (l, _t) = library("perjalanan");
    let today = 20_812i32; // 25 Desember 2026
    let mut items = vec![];
    let mut meta = vec![];
    let mut add = |day: i32, lat: f64, lon: f64| {
        let id = items.len() as i64 + 1;
        items.push(item(id, i64::from(day) * DAY + id));
        meta.push(located(id, lat, lon));
    };
    (0..60).for_each(|i| add(today - 5 - i * 3, -6.9, 107.6)); // rumah
    (0..8).for_each(|i| add(today - 400 + i / 3, -8.65, 115.22)); // Bali
    (0..6).for_each(|i| add(today - 730 + i / 3, 35.68, 139.76)); // Tokyo, hampir tepat dua tahun lalu
    l.upsert(items).unwrap();
    l.store_meta(meta).unwrap();
    let t = l.trips().unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].from, t[0].count, t[1].count), (today - 730, 6, 8));
    let m = l.memories(today).unwrap();
    assert_eq!(m[0].label, "2 tahun lalu");
    assert_eq!(m.len(), 2);
    assert_eq!(
        ids(&l
            .timeline(Source::Days {
                from: m[0].from,
                to: m[0].to
            })
            .unwrap())
        .len(),
        6
    );
}

#[test]
fn foto_mirip() {
    let (l, _t) = library("mirip");
    l.upsert(
        (1..=5)
            .map(|i| item(i, 1000 + if i > 3 { 500 } else { 0 } + i))
            .collect(),
    )
    .unwrap();
    assert!(l.pending_hashes().unwrap().starts_with(&[5, 4]));
    l.store_hashes(vec![1, 2, 3, 4, 5], vec![0b1111, 0b1110, 0x7fff_ffff, 5, 5])
        .unwrap();
    assert_eq!(l.similar().unwrap(), vec![vec![5, 4], vec![2, 1]]);
    assert!(l.pending_hashes().unwrap().iter().all(|i| *i > 5));
}
