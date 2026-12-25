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
    hp.x.create_smart_album("Video 2024".into(), SmartRule { places: vec![], years: vec![2024], kinds: vec!["video".into()], ..Default::default() }, 3).unwrap();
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
