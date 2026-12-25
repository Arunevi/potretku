//! Antrean di HP bicara dengan layanan NAS sungguhan. Android-nya diganti folder biasa.

use std::collections::HashMap;
use std::fs;
use std::os::fd::IntoRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use potretku_core::*;
use potretku_nas::config::Config;
use potretku_nas::service::Nas;

struct Phone {
    dir: PathBuf,
    index: Arc<PhotoIndex>,
    nas: Arc<Nas>,
    port: u16,
    _rt: tokio::runtime::Runtime,
    host: Arc<Host>,
}

#[derive(Default)]
struct Host {
    files: Mutex<HashMap<i64, PathBuf>>,
    stop: AtomicBool,
    /// Berhenti setelah mengirim sekian byte dari satu file.
    stop_at: Mutex<Option<u64>>,
    sent: Mutex<Vec<(String, SyncStep)>>,
}

struct Link(Arc<Host>);
impl SyncHost for Link {
    fn open(&self, media_id: i64, _video: bool) -> i32 {
        let p = self.0.files.lock().unwrap().get(&media_id).cloned();
        p.and_then(|p| fs::File::open(p).ok()).map_or(-1, |f| f.into_raw_fd())
    }
    fn stop(&self) -> bool {
        self.0.stop.load(SeqCst)
    }
    fn progress(&self, p: SyncProgress) {
        if p.step == SyncStep::Sending && self.0.stop_at.lock().unwrap().is_some_and(|n| p.done >= n) {
            self.0.stop.store(true, SeqCst);
        }
        let mut s = self.0.sent.lock().unwrap();
        if s.last() != Some(&(p.name.clone(), p.step)) {
            s.push((p.name, p.step));
        }
    }
    fn changed(&self) {}
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const DAY: i64 = 86_400;

impl Phone {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("potretku-hp-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
        for d in ["tujuan", "data", "hp", "lama"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let nas = Nas::open(Config {
            target: dir.join("tujuan"),
            data: dir.join("data"),
            old: vec![("Foto Lama".into(), dir.join("lama"))],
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
        let port = l.local_addr().unwrap().port();
        let app = potretku_nas::api::router(nas.clone());
        rt.spawn(async { axum::serve(l, app).await.unwrap() });
        let index = PhotoIndex::open(dir.join("indeks.db").to_string_lossy().into_owned()).unwrap();
        Phone { dir, index, nas, port, _rt: rt, host: Arc::default() }
    }

    /// Menaruh foto di HP. Mengembalikan isinya.
    fn shoot(&self, id: i64, name: &str, bucket: i64, body: &[u8]) {
        let p = self.dir.join("hp").join(name);
        fs::write(&p, body).unwrap();
        self.host.files.lock().unwrap().insert(id, p);
        let taken = 20_812 * DAY + id;
        self.index
            .upsert(vec![MediaItem {
                media_id: id,
                name: name.into(),
                path: "DCIM/Camera/".into(),
                bucket_id: bucket,
                bucket: if bucket == 1 { "Camera" } else { "WhatsApp Images" }.into(),
                mime: if name.ends_with(".mp4") { "video/mp4" } else { "image/jpeg" }.into(),
                size: body.len() as i64,
                width: 4000,
                height: 3000,
                duration_ms: 0,
                taken_local: Some(taken),
                modified_local: taken + body.len() as i64,
                trashed: false,
                expires: 0,
            }])
            .unwrap();
    }

    fn pair(&self) {
        let code = self.nas.new_code(None).unwrap();
        let name = self.index.sync_pair(format!("http://127.0.0.1:{}", self.port), code, "Poco uji".into()).unwrap();
        assert_eq!(name, "NAS uji");
    }

    fn run(&self) -> SyncEnd {
        self.host.stop.store(false, SeqCst);
        self.index.sync_run(Box::new(Link(self.host.clone())), false).unwrap()
    }

    fn state(&self) -> (i64, i64) {
        let s = self.index.sync_state().unwrap();
        (s.safe, s.queued)
    }

    fn on_nas(&self, path: &str) -> Vec<u8> {
        fs::read(self.dir.join("tujuan").join(path)).unwrap_or_default()
    }
}

impl Phone {
    /// Menaruh foto langsung di NAS, seperti yang sudah ada sebelum Potretku dipasang.
    fn old(&self, path: &str, body: &[u8]) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
        self.nas.scan().unwrap();
        while self.nas.hash_one().unwrap() {}
    }

    /// Nama foto yang tampil di layar Foto, dan benar kalau hanya ada di NAS.
    fn shown(&self) -> Vec<(String, bool)> {
        let mut v: Vec<_> = ids(&self.index.timeline(Source::All).unwrap()).into_iter().map(|i| self.index.photo(i).unwrap().unwrap()).map(|p| (p.name, p.media_id < 0)).collect();
        v.sort();
        v
    }

    fn id(&self, name: &str) -> i64 {
        ids(&self.index.timeline(Source::All).unwrap()).into_iter().find(|i| self.index.photo(*i).unwrap().unwrap().name == name).unwrap()
    }
}

fn ids(b: &[u8]) -> Vec<i64> {
    let n = i32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    b[4..4 + n * 8].chunks(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()
}

fn names(list: &[(&str, bool)]) -> Vec<(String, bool)> {
    list.iter().map(|(n, r)| (n.to_string(), *r)).collect()
}

/// Kunci "satu kiriman saja" berlaku untuk seluruh proses, jadi uji di sini bergiliran.
static ONE: Mutex<()> = Mutex::new(());
fn turn() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn waiting(p: &Phone) -> usize {
    let b = p.index.timeline(Source::All).unwrap();
    let n = i32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    b[b.len() - n..].iter().filter(|f| *f & FLAG_WAITING != 0).count()
}

#[test]
fn dari_memasangkan_sampai_aman() {
    let _t = turn();
    let p = Phone::new();
    for n in 0..60 {
        p.shoot(n, &format!("IMG_{n}.jpg"), 1, format!("foto ke-{n}").as_bytes());
    }
    p.shoot(100, "IMG-WA.jpg", 2, b"dari WhatsApp");
    p.shoot(101, "VID_1.mp4", 1, &vec![7u8; 3 << 20]);
    assert_eq!(p.run(), SyncEnd::Off);
    p.pair();
    // Belum ada yang dikirim sebelum pengguna menekan Mulai.
    assert_eq!((p.run(), p.state(), waiting(&p)), (SyncEnd::Off, (0, 62), 0));
    p.index.set_sync_folder(2, false).unwrap();
    p.index.sync_start().unwrap();
    assert_eq!((p.state(), waiting(&p)), ((0, 61), 61));
    assert_eq!(p.run(), SyncEnd::Done);
    assert_eq!((p.state(), waiting(&p)), ((61, 0), 0));
    assert_eq!(p.on_nas("2026/12/IMG_7.jpg"), b"foto ke-7");
    assert_eq!(p.on_nas("2026/12/VID_1.mp4").len(), 3 << 20);
    assert_eq!(p.on_nas("2026/12/IMG-WA.jpg"), b"");
    let first = &p.host.sent.lock().unwrap().iter().find(|s| s.1 == SyncStep::Sending).unwrap().0.clone();
    assert_eq!(first, "VID_1.mp4", "yang terbaru dikirim lebih dulu");
    let all = p.index.sync_history(100).unwrap();
    assert_eq!((all.len(), all.iter().filter(|e| e.path.starts_with("2026/12/")).count()), (61, 61));
    assert_eq!(p.index.sync_safe_count(all.iter().map(|e| e.photo_id).collect()).unwrap(), 61);
    assert_eq!(p.index.sync_place(all[0].photo_id).unwrap().unwrap(), all[0].path);

    // Foto baru hanya mengirim yang baru. Folder yang dinyalakan lagi ikut menyusul.
    p.host.sent.lock().unwrap().clear();
    p.shoot(200, "IMG_200.jpg", 1, b"baru");
    p.index.set_sync_folder(2, true).unwrap();
    assert_eq!(p.run(), SyncEnd::Done);
    let sent: Vec<_> = p.host.sent.lock().unwrap().iter().filter(|s| s.1 == SyncStep::Sending).map(|s| s.0.clone()).collect();
    assert_eq!(sent, ["IMG_200.jpg", "IMG-WA.jpg"]);
}

#[test]
fn berhenti_di_tengah_lalu_lanjut() {
    let _t = turn();
    let p = Phone::new();
    let big: Vec<u8> = (0..9 << 20).map(|i: u32| (i ^ (i >> 7)) as u8).collect();
    p.shoot(1, "VID_9.mp4", 1, &big);
    p.pair();
    p.index.sync_start().unwrap();
    *p.host.stop_at.lock().unwrap() = Some(2 << 20);
    assert_eq!(p.run(), SyncEnd::Stopped);
    assert_eq!(p.state(), (0, 1));
    *p.host.stop_at.lock().unwrap() = None;
    p.host.sent.lock().unwrap().clear();
    assert_eq!(p.run(), SyncEnd::Done);
    assert!(p.host.sent.lock().unwrap().iter().all(|s| s.1 != SyncStep::Hashing), "SHA-256 yang sudah ada tidak dihitung lagi");
    assert!(p.on_nas("2026/12/VID_9.mp4") == big);
}

#[test]
fn diedit_dihapus_dan_gagal() {
    let _t = turn();
    let p = Phone::new();
    p.shoot(1, "IMG_1.jpg", 1, b"asli");
    p.shoot(2, "IMG_2.jpg", 1, b"kembar");
    p.shoot(3, "IMG_3.jpg", 1, b"kembar");
    p.shoot(4, "IMG_4.jpg", 1, b"rusak");
    fs::remove_file(p.dir.join("hp/IMG_4.jpg")).unwrap();
    p.pair();
    p.index.sync_start().unwrap();
    assert_eq!(p.run(), SyncEnd::Done);
    // Satu yang gagal tidak menahan yang lain, dan dua foto kembar cukup disimpan sekali.
    assert_eq!(p.state(), (3, 1));
    assert_eq!(p.index.sync_troubled(9).unwrap()[0].name, "IMG_4.jpg");
    assert_eq!(fs::read_dir(p.dir.join("tujuan/2026/12")).unwrap().count(), 2);
    // Mulai lagi mencobanya sekarang juga.
    p.shoot(4, "IMG_4.jpg", 1, b"rusak");
    p.index.sync_start().unwrap();
    assert_eq!((p.run(), p.state()), (SyncEnd::Done, (4, 0)));

    // Hasil edit adalah versi baru di samping aslinya.
    p.shoot(1, "IMG_1.jpg", 1, b"asli yang diedit");
    assert_eq!(p.state(), (3, 1));
    assert_eq!(p.run(), SyncEnd::Done);
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"asli");
    assert_eq!(p.on_nas("2026/12/IMG_1 (2).jpg"), b"asli yang diedit");

    // Dihapus di HP: salinan NAS tetap.
    p.index.retain(vec![2, 3, 4]).unwrap();
    assert_eq!((p.run(), p.state()), (SyncEnd::Done, (3, 0)));
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"asli");

    // Dihapus di NAS lewat File Station: ketahuan saat dicocokkan, lalu dikirim lagi.
    fs::remove_file(p.dir.join("tujuan/2026/12/IMG_4.jpg")).unwrap();
    assert_eq!(p.run(), SyncEnd::Done);
    assert_eq!(p.on_nas("2026/12/IMG_4.jpg"), b"", "tidak dicocokkan setiap kali");
    assert_eq!(p.index.sync_run(Box::new(Link(p.host.clone())), true).unwrap(), SyncEnd::Done);
    assert_eq!(p.on_nas("2026/12/IMG_4.jpg"), b"rusak");
    assert_eq!(p.state(), (3, 0));
}

#[test]
fn akses_dicabut_dan_nas_mati() {
    let _t = turn();
    let p = Phone::new();
    p.shoot(1, "IMG_1.jpg", 1, b"satu");
    let wrong = p.index.sync_pair(format!("http://127.0.0.1:{}", p.port), "AAAA-AAAA".into(), "x".into()).unwrap_err();
    assert_eq!(wrong.to_string(), "Kodenya salah, sudah dipakai, atau sudah kedaluwarsa.");
    p.pair();
    p.index.sync_start().unwrap();
    assert_eq!(p.index.nas_info().unwrap().name, "NAS uji");
    let me = p.index.nas_devices().unwrap();
    assert_eq!((me.len(), me[0].this, me[0].name.as_str()), (1, true, "Poco uji"));
    p.index.nas_remove_device(me[0].id).unwrap();
    assert_eq!(p.run(), SyncEnd::Unpaired);
    p.index.sync_unpair().unwrap();
    assert!(!p.index.sync_state().unwrap().paired);
    p.pair();
    p.index.sync_start().unwrap();
    // Port yang tidak ada penghuninya.
    p.index.set_setting("sync.alamat".into(), "http://127.0.0.1:9".into()).unwrap();
    assert_eq!((p.run(), p.state()), (SyncEnd::Offline, (0, 1)));
}

#[test]
fn foto_nas_tampil_di_hp_tanpa_dobel() {
    let _t = turn();
    let p = Phone::new();
    p.old("lama/Bali 2019/pantai.jpg", b"foto pantai yang lama");
    p.old("lama/2018/07/sama.jpg", b"foto yang juga ada di HP");
    p.shoot(1, "IMG_1.jpg", 1, b"baru di HP");
    p.shoot(2, "IMG_2.jpg", 1, b"foto yang juga ada di HP");
    p.pair();
    assert_eq!(p.shown(), names(&[("IMG_1.jpg", false), ("IMG_2.jpg", false)]));
    // Sebelum kiriman dimulai pun foto NAS sudah bisa dilihat, dan belum ada yang terkirim.
    assert!(p.index.nas_pull().unwrap());
    assert!(!p.index.nas_pull().unwrap());
    assert!(p.shown().contains(&("pantai.jpg".into(), true)));
    assert_eq!(p.index.nas_only(vec![p.id("IMG_1.jpg"), p.id("pantai.jpg")]).unwrap(), [p.id("pantai.jpg")]);
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"");
    p.index.sync_start().unwrap();
    assert_eq!(p.run(), SyncEnd::Done);
    let all = names(&[("IMG_1.jpg", false), ("IMG_2.jpg", false), ("pantai.jpg", true)]);
    assert_eq!(p.shown(), all);
    // Foto NAS bukan bagian dari antrean, dan pemindaian galeri HP tidak menghapusnya.
    assert_eq!((p.state(), p.index.sync_folders().unwrap().len()), ((2, 0), 1));
    p.index.retain(vec![1, 2]).unwrap();
    assert_eq!((p.shown(), p.run(), p.shown()), (all.clone(), SyncEnd::Done, all.clone()));
    let far = p.index.photo(p.id("pantai.jpg")).unwrap().unwrap();
    assert_eq!((far.folder.as_str(), far.path.as_str()), ("Bali 2019", "nas:/Foto Lama/Bali 2019/"));
    assert!(p.index.pending_meta(9).unwrap().iter().all(|m| m.media_id >= 0));
    p.index.reset_meta().unwrap();
    assert!(p.index.pending_meta(9).unwrap().iter().all(|m| m.media_id >= 0));
    assert!(p.index.pending_faces(9).unwrap().iter().all(|m| m.media_id >= 0));

    // Isinya diambil utuh, dan bisa dibaca sepotong-sepotong.
    let to = p.dir.join("hasil.jpg");
    p.index.nas_fetch(far.media_id, to.to_string_lossy().into_owned()).unwrap();
    assert_eq!(fs::read(&to).unwrap(), b"foto pantai yang lama");
    assert_eq!(fs::read_dir(&p.dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("hasil")).count(), 1);
    let r = p.index.nas_open(far.media_id).unwrap();
    assert_eq!((r.size(), r.read(5, 6).unwrap(), r.read(12, 99).unwrap(), r.read(0, 4).unwrap(), r.read(21, 4).unwrap()), (21, b"pantai".to_vec(), b"yang lama".to_vec(), b"foto".to_vec(), vec![]));

    // Dihapus di HP: yang di NAS muncul menggantikannya, tapi tidak selama masih di tempat sampah HP.
    p.index.set_trashed(&[p.id("IMG_1.jpg")], true).unwrap();
    assert!(!p.index.nas_arrange().unwrap());
    assert_eq!(p.shown(), names(&[("IMG_2.jpg", false), ("pantai.jpg", true)]));
    p.index.retain(vec![2]).unwrap();
    assert_eq!(p.run(), SyncEnd::Done);
    assert_eq!(p.shown(), names(&[("IMG_1.jpg", true), ("IMG_2.jpg", false), ("pantai.jpg", true)]));

    // Bisa disembunyikan, dan ikut hilang saat NAS dilepas.
    assert!(p.index.set_nas_shown(false).unwrap());
    assert_eq!(p.shown(), names(&[("IMG_2.jpg", false)]));
    assert!(p.index.set_nas_shown(true).unwrap());
    assert_eq!(p.shown().len(), 3);
    p.index.sync_unpair().unwrap();
    assert_eq!(p.shown(), names(&[("IMG_2.jpg", false)]));
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"baru di HP");
}

#[test]
fn hapus_di_nas_dari_hp() {
    let _t = turn();
    let p = Phone::new();
    p.old("lama/2018/07/tua.jpg", b"foto tua");
    p.shoot(1, "IMG_1.jpg", 1, b"satu");
    p.shoot(2, "IMG_2.jpg", 1, b"dua");
    p.pair();
    p.index.sync_start().unwrap();
    p.run();
    // Yang masih ada di HP tidak bisa dihapus dari NAS lewat sini.
    assert_eq!(p.index.nas_trash(vec![p.id("IMG_1.jpg")]).unwrap().done, 0);
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"satu");
    p.index.retain(vec![2]).unwrap();
    p.run();
    let r = p.index.nas_trash(vec![p.id("IMG_1.jpg"), p.id("tua.jpg")]).unwrap();
    assert_eq!((r.done, r.kept.len()), (1, 1));
    assert_eq!(p.shown(), names(&[("IMG_2.jpg", false), ("tua.jpg", true)]));
    let t = p.index.nas_trashed().unwrap();
    assert_eq!((t.len(), t[0].name.as_str()), (1, "IMG_1.jpg"));
    assert_eq!(p.index.nas_restore(vec![t[0].sha.clone()]).unwrap().done, 1);
    assert_eq!(p.shown(), names(&[("IMG_1.jpg", true), ("IMG_2.jpg", false), ("tua.jpg", true)]));
    assert_eq!(p.on_nas("2026/12/IMG_1.jpg"), b"satu");

    // Dibuang dari perangkat lain padahal masih ada di HP: tidak lagi disebut aman, lalu kembali dari tempat sampah.
    let key = p.index.setting("sync.kunci".into()).unwrap().unwrap();
    let c = potretku_sync::client::Nas::new(&format!("http://127.0.0.1:{}", p.port), Some(&key)).unwrap();
    let sha = p.index.known_files().unwrap()[&p.id("IMG_2.jpg")].clone();
    assert_eq!(c.trash(&[sha]).unwrap().done.len(), 1);
    assert_eq!(p.on_nas("2026/12/IMG_2.jpg"), b"");
    assert_eq!((p.run(), p.state()), (SyncEnd::Done, (1, 0)));
    assert_eq!(p.on_nas("2026/12/IMG_2.jpg"), b"dua");
    assert!(c.trashed().unwrap().photos.is_empty());
}

#[test]
fn gambar_kecil_menyusul_ke_nas() {
    let _t = turn();
    let p = Phone::new();
    p.shoot(1, "IMG_1.jpg", 1, b"satu");
    p.pair();
    p.index.sync_start().unwrap();
    p.run();
    p.run();
    let want = p.index.nas_thumbs_wanted(9).unwrap();
    assert_eq!(want.keys().copied().collect::<Vec<_>>(), [p.id("IMG_1.jpg")]);
    let jpeg = [&[0xff, 0xd8, 0xff, 0xe0][..], &[7; 100]].concat();
    p.index.nas_put_thumbs(want.values().next().unwrap().clone(), jpeg.clone(), jpeg.clone()).unwrap();
    assert!(p.index.nas_thumbs_wanted(9).unwrap().is_empty());
    p.index.retain(vec![]).unwrap();
    p.run();
    let far = p.index.photo(p.id("IMG_1.jpg")).unwrap().unwrap();
    let r = p.index.nas_ref(far.media_id).unwrap().unwrap();
    assert_eq!((r.name.as_str(), r.thumbs, p.index.nas_thumb(far.media_id, "small".into()).unwrap()), ("IMG_1.jpg", true, Some(jpeg)));
}
