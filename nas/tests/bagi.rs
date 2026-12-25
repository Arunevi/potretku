//! Album, favorit, dan catatan lain sama di dua perangkat yang memakai satu NAS.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::Duration;

use potretku_core::*;
use potretku_nas::config::Config;
use potretku_nas::service::Nas;
use potretku_sync::client;
use potretku_sync::wire::DeviceKind;

struct Rumah {
    dir: PathBuf,
    nas: Arc<Nas>,
    alamat: String,
    _rt: tokio::runtime::Runtime,
}

impl Drop for Rumah {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Satu perangkat dengan foto `a` sampai `e`, yang nomornya sengaja berbeda di tiap perangkat.
struct Perangkat {
    x: Arc<PhotoIndex>,
    nas: client::Nas,
    geser: i64,
}

fn sha(huruf: char) -> String {
    huruf.to_string().repeat(64)
}

impl Rumah {
    fn baru() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("potretku-bagi-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
        for d in ["tujuan", "data"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let nas = Nas::open(Config {
            target: dir.join("tujuan"),
            data: dir.join("data"),
            old: vec![],
            name: "NAS uji".into(),
            address: None,
            layout: potretku_nas::files::Layout::Month,
            reserve: 0,
            port: 0,
            trash_days: 30,
        })
        .unwrap();
        nas.scan().unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let l = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let alamat = format!("http://{}", l.local_addr().unwrap());
        let app = potretku_nas::api::router(nas.clone());
        rt.spawn(async move { axum::serve(l, app).await.unwrap() });
        Self { dir, nas, alamat, _rt: rt }
    }

    fn perangkat(&self, nama: &str, geser: i64) -> Perangkat {
        let kode = self.nas.new_code(None).unwrap();
        let p = client::Nas::new(&self.alamat, None).unwrap().pair(&kode, nama, DeviceKind::Computer).unwrap();
        let x = PhotoIndex::open(self.dir.join(format!("{nama}.db")).to_string_lossy().into_owned()).unwrap();
        Perangkat { x, nas: client::Nas::new(&self.alamat, Some(&p.key)).unwrap(), geser }
    }
}

impl Perangkat {
    fn isi(&self, huruf: &str) {
        for h in huruf.chars() {
            let n = h as i64 - 'a' as i64 + 1;
            self.x
                .upsert(vec![MediaItem {
                    media_id: n + self.geser,
                    name: format!("{h}.jpg"),
                    path: "/foto/".into(),
                    bucket_id: 1,
                    bucket: "foto".into(),
                    mime: "image/jpeg".into(),
                    size: 100 + n,
                    width: 4,
                    height: 3,
                    duration_ms: 0,
                    taken_local: Some(1_000_000 + n),
                    modified_local: 5,
                    trashed: false,
                    expires: 0,
                }])
                .unwrap();
            self.x.remember_files(&[KnownFile { photo_id: self.id(h), sha256: sha(h), path: None }]).unwrap();
        }
    }
    fn id(&self, h: char) -> i64 {
        self.x.ids_of(&[h as i64 - 'a' as i64 + 1 + self.geser]).unwrap()[0].unwrap()
    }
    fn ids(&self, h: &str) -> Vec<i64> {
        h.chars().map(|h| self.id(h)).collect()
    }
    fn bagi(&self) -> bool {
        // Catatan memakai milidetik, dan urutan di sini harus jelas.
        std::thread::sleep(Duration::from_millis(3));
        self.x.share(&self.nas, true).unwrap()
    }
    fn foto(&self, h: char) -> Photo {
        self.x.photo(self.id(h)).unwrap().unwrap()
    }
    fn album(&self) -> Vec<(String, String)> {
        let mut v: Vec<_> = self
            .x
            .album_contents()
            .unwrap()
            .into_iter()
            .map(|a| {
                let mut isi: Vec<_> = "abcde".chars().filter(|h| self.x.ids_of(&[*h as i64 - 96 + self.geser]).unwrap()[0].is_some_and(|i| a.photos.contains(&i))).collect();
                isi.sort();
                (a.name, isi.into_iter().collect())
            })
            .collect();
        v.sort();
        v
    }
}

fn satu(nama: &str, isi: &str) -> Vec<(String, String)> {
    vec![(nama.into(), isi.into())]
}

#[test]
fn album_dan_favorit_sama_di_dua_perangkat() {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    hp.isi("abc");
    mac.isi("cbad");
    let bali = hp.x.create_album("Bali".into(), 7).unwrap();
    hp.x.add_to_album(bali, hp.ids("ab"), 8).unwrap();
    hp.x.set_album_cover(bali, hp.id('b')).unwrap();
    hp.x.set_favorite(hp.ids("a"), true).unwrap();
    hp.x.set_caption(hp.id('c'), "Sore di \"Kuta\"".into()).unwrap();
    hp.x.set_taken(hp.ids("b"), vec![86_400 * 400]).unwrap();
    hp.x.set_spots(vec![Spot { id: hp.id('a'), lat: Some(-8.65), lon: Some(115.216_667) }, Spot { id: hp.id('b'), lat: None, lon: None }]).unwrap();
    assert!(!hp.bagi());
    assert!(mac.bagi());
    assert_eq!(mac.album(), satu("Bali", "ab"));
    assert_eq!(mac.x.album_contents().unwrap()[0].cover, Some(mac.id('b')));
    assert!(mac.foto('a').favorite && !mac.foto('b').favorite);
    assert_eq!(mac.foto('c').caption.as_deref(), Some("Sore di \"Kuta\""));
    assert_eq!(mac.foto('b').taken_local, 86_400 * 400);
    assert_eq!(mac.foto('a').place, hp.foto('a').place);
    assert!(mac.foto('a').place.is_some() && mac.foto('b').lat.is_none());
    // Tanpa perubahan, tidak ada yang bergerak.
    assert!(!mac.bagi() && !hp.bagi() && !mac.bagi());

    // Perubahan balik dari komputer.
    let id = mac.x.album_contents().unwrap()[0].id;
    mac.x.remove_from_album(id, mac.ids("a")).unwrap();
    mac.x.add_to_album(id, mac.ids("cd"), 9).unwrap();
    mac.x.rename_album(id, "Liburan Bali".into()).unwrap();
    mac.x.set_favorite(mac.ids("a"), false).unwrap();
    mac.x.set_archived(mac.ids("c"), true).unwrap();
    mac.bagi();
    assert!(hp.bagi());
    assert_eq!(hp.album(), satu("Liburan Bali", "bc"));
    assert!(!hp.foto('a').favorite && hp.foto('c').archived);
    // Foto yang baru sampai di HP langsung masuk albumnya.
    hp.isi("d");
    assert!(hp.bagi());
    assert_eq!(hp.album(), satu("Liburan Bali", "bcd"));

    hp.x.delete_album(bali).unwrap();
    hp.bagi();
    assert!(mac.bagi());
    assert!(mac.album().is_empty());
    assert!(!hp.bagi() && !mac.bagi());
}

#[test]
fn yang_terakhir_diubah_berlaku() {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    hp.isi("ab");
    mac.isi("ab");
    hp.x.set_caption(hp.id('a'), "lama".into()).unwrap();
    hp.bagi();
    mac.bagi();
    hp.x.set_caption(hp.id('a'), "dari HP".into()).unwrap();
    hp.bagi();
    mac.x.set_caption(mac.id('a'), "dari Mac".into()).unwrap();
    mac.bagi();
    hp.bagi();
    assert_eq!((hp.foto('a').caption.as_deref(), mac.foto('a').caption.as_deref()), (Some("dari Mac"), Some("dari Mac")));
}

#[test]
fn album_bernama_sama_disatukan_dan_favorit_lama_tidak_hilang() {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    hp.isi("abc");
    mac.isi("abc");
    let a = hp.x.create_album("Keluarga".into(), 1).unwrap();
    hp.x.add_to_album(a, hp.ids("a"), 1).unwrap();
    let b = mac.x.create_album("Keluarga".into(), 2).unwrap();
    mac.x.add_to_album(b, mac.ids("b"), 1).unwrap();
    mac.x.set_favorite(mac.ids("c"), true).unwrap();
    hp.x.create_smart_album("Video 2024".into(), SmartRule { years: vec![2024], kinds: vec!["video".into()], ..SmartRule::default() }, 3).unwrap();
    hp.bagi();
    mac.bagi();
    hp.bagi();
    let mau = vec![("Keluarga".to_string(), "ab".to_string()), ("Video 2024".to_string(), String::new())];
    assert_eq!((hp.album(), mac.album()), (mau.clone(), mau));
    assert!(hp.foto('c').favorite);
    assert_eq!(mac.x.album_contents().unwrap().iter().filter_map(|a| a.rule.clone()).next().unwrap().years, vec![2024]);
}

#[test]
fn salinan_terkunci_dan_nas_baru() {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    hp.isi("abc");
    mac.isi("abc");
    // File ketiga berisi sama dengan `a`.
    mac.x.remember_files(&[KnownFile { photo_id: mac.id('c'), sha256: sha('a'), path: None }]).unwrap();
    hp.x.set_locked(hp.ids("b"), true).unwrap();
    hp.x.set_favorite(hp.ids("ab"), true).unwrap();
    hp.bagi();
    mac.bagi();
    assert!(mac.foto('a').favorite && mac.foto('c').favorite, "dua salinan ikut");
    assert!(!mac.foto('b').favorite, "yang terkunci tidak dibagikan");
    mac.x.set_favorite(mac.ids("c"), false).unwrap();
    mac.bagi();
    assert!(!mac.foto('a').favorite);
    hp.bagi();
    assert!(!hp.foto('a').favorite);

    // Pindah ke NAS lain: yang sudah ada di sini ikut terkirim.
    hp.x.set_caption(hp.id('a'), "ikut pindah".into()).unwrap();
    hp.bagi();
    let lain = Rumah::baru();
    let k = lain.nas.new_code(None).unwrap();
    let p = client::Nas::new(&lain.alamat, None).unwrap().pair(&k, "hp", DeviceKind::Phone).unwrap();
    hp.x.share(&client::Nas::new(&lain.alamat, Some(&p.key)).unwrap(), true).unwrap();
    let tv = lain.perangkat("tv", 900);
    tv.isi("a");
    tv.bagi();
    assert_eq!(tv.foto('a').caption.as_deref(), Some("ikut pindah"));
}

// --- Orang ---

/// Sidik buatan untuk orang ke-`siapa`, dengan sedikit perbedaan tiap foto.
fn sidik(siapa: u64, foto: u64) -> Vec<u8> {
    let acak = |mut s: u64| {
        std::iter::repeat_with(move || {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((s >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        })
        .skip(4)
        .take(128)
        .collect::<Vec<f32>>()
    };
    let (a, b) = (acak(siapa * 7919 + 1), acak(siapa * 104_729 + foto * 31 + 5));
    a.iter().zip(b).map(|(a, b)| ((a + b * 0.6) * 60.0).clamp(-127.0, 127.0) as i8 as u8).collect()
}

const KIRI: f32 = 0.1;
const KANAN: f32 = 0.6;

fn wajah(siapa: u64, h: char, x: f32) -> FoundFace {
    FoundFace { area: FaceBox { x, y: 0.2, w: 0.1, h: 0.15 }, score: 0.95, quality: 0.9, print: sidik(siapa, h as u64) }
}

impl Perangkat {
    /// Foto yang sudah aman di NAS.
    fn aman(&self, huruf: &str) {
        self.isi(huruf);
        let semua: Vec<_> = huruf.chars().map(|h| KnownFile { photo_id: self.id(h), sha256: sha(h), path: Some(format!("{h}.jpg")) }).collect();
        self.x.remember_files(&semua).unwrap();
    }
    /// Orang 1 di kiri semua foto, orang 2 di kanan foto `cde`.
    fn pindai(&self) {
        let rows: Vec<FaceRow> = self
            .x
            .pending_faces(100)
            .unwrap()
            .into_iter()
            .map(|p| {
                let h = "abcde".chars().find(|h| self.x.ids_of(&[*h as i64 - 96 + self.geser]).unwrap()[0] == Some(p.id)).unwrap();
                let mut faces = vec![wajah(1, h, KIRI)];
                if h >= 'c' {
                    faces.push(wajah(2, h, KANAN));
                }
                FaceRow { photo_id: p.id, faces }
            })
            .collect();
        self.x.store_faces(rows).unwrap();
        self.x.regroup().unwrap();
    }
    fn muka(&self, h: char, x: f32) -> PhotoFace {
        self.x.faces(self.id(h)).unwrap().into_iter().find(|f| (f.area.x - x).abs() < 0.01).unwrap()
    }
    fn siapa(&self, h: char, x: f32) -> i64 {
        self.muka(h, x).person_id.unwrap()
    }
    fn nama(&self, h: char, x: f32) -> String {
        self.muka(h, x).name
    }
    fn orang(&self) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.x.people().unwrap().into_iter().map(|p| (p.name, p.count)).collect();
        v.sort();
        v
    }
}

fn dua() -> (Rumah, Perangkat, Perangkat) {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    hp.aman("abcde");
    mac.aman("edcba");
    (r, hp, mac)
}

fn tenang(a: &Perangkat, b: &Perangkat) {
    // Setelah sama, tidak boleh ada yang terus saling mengubah.
    for _ in 0..2 {
        a.bagi();
        b.bagi();
    }
    assert!(!a.bagi() && !b.bagi() && !a.bagi() && !b.bagi(), "masih saling mengubah");
}

fn berdua(d: i64, b: i64) -> Vec<(String, i64)> {
    vec![("Bima".into(), b), ("Dewi".into(), d)]
}

#[test]
fn foto_cukup_dipindai_satu_perangkat() {
    let (_r, hp, mac) = dua();
    mac.pindai();
    mac.x.name_person(mac.siapa('a', KIRI), "Dewi".into()).unwrap();
    mac.x.name_person(mac.siapa('e', KANAN), "Bima".into()).unwrap();
    mac.bagi();
    assert_eq!(hp.x.face_progress().unwrap().left, 5);
    assert!(hp.bagi());
    assert_eq!(hp.x.face_progress().unwrap(), FaceProgress { left: 0, total: 5 });
    assert_eq!(hp.orang(), berdua(5, 3));
    assert_eq!(hp.x.person(hp.siapa('a', KIRI)).unwrap().unwrap().uid, mac.x.person(mac.siapa('b', KIRI)).unwrap().unwrap().uid);
    tenang(&hp, &mac);
    // Kalau pengenalan wajah dimatikan, hasil pindai tidak keluar dan tidak masuk.
    let (_r, hp, mac) = dua();
    hp.x.set_setting("wajah".into(), "0".into()).unwrap();
    mac.pindai();
    mac.bagi();
    hp.bagi();
    assert_eq!(hp.x.face_progress().unwrap().left, 5);
}

#[test]
fn nama_dan_koreksi_menyusul() {
    let (_r, hp, mac) = dua();
    // Keduanya sudah memindai sendiri, jadi nomor kelompoknya berbeda.
    hp.pindai();
    mac.pindai();
    tenang(&hp, &mac);
    hp.x.name_person(hp.siapa('a', KIRI), "Dewi".into()).unwrap();
    hp.x.set_person_pinned(hp.siapa('a', KIRI), true).unwrap();
    hp.bagi();
    assert!(mac.bagi());
    assert_eq!(mac.nama('e', KIRI), "Dewi");
    let d = mac.x.person(mac.siapa('a', KIRI)).unwrap().unwrap();
    assert!(d.pinned && d.count == 5);
    tenang(&hp, &mac);

    // "Ini bukan dia" di komputer, termasuk untuk wajah yang jadi contoh.
    let undo = mac.x.reject_face(mac.muka('b', KIRI).id).unwrap();
    mac.x.regroup().unwrap();
    mac.bagi();
    assert!(hp.bagi());
    assert_eq!(hp.muka('b', KIRI).person_id, None);
    hp.x.regroup().unwrap();
    assert_eq!(hp.muka('b', KIRI).person_id, None, "tidak masuk lagi sendiri");
    tenang(&hp, &mac);
    mac.x.undo_people(&undo).unwrap();
    mac.bagi();
    hp.bagi();
    assert_eq!(hp.nama('b', KIRI), "Dewi");
    tenang(&hp, &mac);

    // Orang baru untuk satu wajah, bukan wajah, dan wajah yang digambar sendiri.
    hp.x.set_face_person(hp.muka('c', KIRI).id, None, "Naya".into()).unwrap();
    hp.x.drop_face(hp.muka('d', KIRI).id).unwrap();
    hp.x.draw_face(hp.id('a'), FaceBox { x: 0.8, y: 0.7, w: 0.1, h: 0.1 }, None, None, "Eyang".into()).unwrap();
    hp.bagi();
    mac.bagi();
    assert_eq!((mac.nama('c', KIRI), mac.nama('a', 0.8)), ("Naya".into(), "Eyang".into()));
    assert_eq!(mac.x.faces(mac.id('d')).unwrap().len(), 1);
    tenang(&hp, &mac);
    assert_eq!(hp.orang(), mac.orang());
}

#[test]
fn gabung_pisah_dan_hapus_menyusul() {
    let (_r, hp, mac) = dua();
    hp.pindai();
    mac.pindai();
    hp.x.name_person(hp.siapa('a', KIRI), "Dewi".into()).unwrap();
    hp.x.name_person(hp.siapa('e', KANAN), "Bima".into()).unwrap();
    hp.bagi();
    mac.bagi();
    assert_eq!(mac.orang(), berdua(5, 3));
    let undo = mac.x.merge_people(vec![mac.siapa('e', KANAN)], mac.siapa('a', KIRI)).unwrap();
    mac.bagi();
    hp.bagi();
    assert_eq!((hp.nama('e', KANAN), hp.orang()), ("Dewi".into(), vec![("Dewi".into(), 5)]));
    tenang(&hp, &mac);
    mac.x.undo_people(&undo).unwrap();
    mac.bagi();
    hp.bagi();
    assert_eq!(hp.orang(), berdua(5, 3));
    tenang(&hp, &mac);

    let undo = hp.x.keep_apart(hp.siapa('a', KIRI), hp.siapa('e', KANAN)).unwrap();
    hp.bagi();
    mac.bagi();
    hp.x.undo_people(&undo).unwrap();
    tenang(&hp, &mac);

    // Orang yang batal dibuat ikut hilang.
    let undo = hp.x.set_face_person(hp.muka('b', KIRI).id, None, "Salah ketik".into()).unwrap();
    hp.bagi();
    mac.bagi();
    assert_eq!(mac.nama('b', KIRI), "Salah ketik");
    hp.x.undo_people(&undo).unwrap();
    hp.bagi();
    mac.bagi();
    assert_eq!((mac.nama('b', KIRI), mac.orang()), ("Dewi".into(), berdua(5, 3)));
    tenang(&hp, &mac);
}

#[test]
fn nama_yang_sama_di_dua_perangkat_jadi_satu_orang() {
    let (_r, hp, mac) = dua();
    hp.pindai();
    mac.pindai();
    hp.x.name_person(hp.siapa('a', KIRI), "Dewi".into()).unwrap();
    mac.x.name_person(mac.siapa('a', KIRI), "dewi".into()).unwrap();
    mac.x.name_person(mac.siapa('e', KANAN), "Bima".into()).unwrap();
    tenang(&hp, &mac);
    let uid = |p: &Perangkat| p.x.person(p.siapa('a', KIRI)).unwrap().unwrap().uid;
    assert_eq!(uid(&hp), uid(&mac));
    assert_eq!((hp.orang().len(), hp.orang()), (2, mac.orang()));
}

#[test]
fn sampul_dan_orang_tanpa_fotonya_tidak_hilang() {
    let r = Rumah::baru();
    let (hp, mac) = (r.perangkat("hp", 0), r.perangkat("mac", 500));
    // Foto `e` hanya ada di komputer.
    hp.aman("abcd");
    mac.aman("abcde");
    hp.pindai();
    mac.pindai();
    let d = mac.siapa('a', KIRI);
    mac.x.name_person(d, "Dewi".into()).unwrap();
    mac.x.set_person_cover(d, mac.id('a')).unwrap();
    mac.bagi();
    hp.bagi();
    assert_eq!(hp.x.person(hp.siapa('a', KIRI)).unwrap().unwrap().photo_id, hp.id('a'));
    mac.x.set_person_cover(d, mac.id('e')).unwrap();
    mac.x.set_face_person(mac.muka('e', KANAN).id, None, "Hanya di Mac".into()).unwrap();
    tenang(&mac, &hp);
    assert_eq!(mac.x.person(mac.siapa('a', KIRI)).unwrap().unwrap().photo_id, mac.id('e'), "pilihan di komputer tidak ditimpa HP");
    assert_eq!(mac.nama('e', KANAN), "Hanya di Mac");
    // Begitu fotonya sampai di HP, semuanya ikut terpasang.
    hp.aman("e");
    hp.bagi();
    assert_eq!(hp.nama('e', KANAN), "Hanya di Mac");
    assert_eq!(hp.x.person(hp.siapa('a', KIRI)).unwrap().unwrap().photo_id, hp.id('e'));
    tenang(&mac, &hp);
    // Orang yang tidak punya foto lagi di satu perangkat tidak ikut terhapus di perangkat lain.
    hp.x.retain(vec![]).unwrap();
    hp.bagi();
    mac.bagi();
    assert_eq!(mac.nama('a', KIRI), "Dewi");
}
