//! Layanan NAS dan pengirimnya dijalankan bersama, lalu diganggu dengan cara yang bisa terjadi di rumah.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, SystemTime};

use potretku_nas::api::router;
use potretku_nas::config::Config;
use potretku_nas::files::Layout;
use potretku_nas::service::Nas;
use potretku_sync::client::{self, Fault, Nas as Client};
use potretku_sync::wire::*;
use serde_json::json;

struct Home {
    dir: PathBuf,
    nas: Arc<Nas>,
    port: u16,
    rt: Option<tokio::runtime::Runtime>,
}

impl Drop for Home {
    fn drop(&mut self) {
        self.stop();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn config(dir: &Path, reserve: u64) -> Config {
    Config {
        target: dir.join("tujuan"),
        data: dir.join("data"),
        old: vec![("Lama".into(), dir.join("lama"))],
        name: "NAS uji".into(),
        address: None,
        layout: Layout::Month,
        reserve,
        port: 0,
        trash_days: 30,
    }
}

impl Home {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("potretku-nas-{}-{}", std::process::id(), N.fetch_add(1, SeqCst)));
        for d in ["tujuan", "lama", "data"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let nas = Nas::open(config(&dir, 0)).unwrap();
        let mut h = Home { dir, nas, port: 0, rt: None };
        h.start();
        h
    }

    fn start(&mut self) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let l = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        self.port = l.local_addr().unwrap().port();
        let app = router(self.nas.clone());
        rt.spawn(async { axum::serve(l, app).await.unwrap() });
        self.rt = Some(rt);
    }

    fn stop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_secs(5));
        }
    }

    /// Seperti container yang dinyalakan ulang, boleh dengan pengaturan lain.
    fn restart(&mut self, reserve: u64) {
        self.stop();
        self.nas = Nas::open(config(&self.dir, reserve)).unwrap();
        self.start();
    }

    fn at(&self, port: u16, key: Option<&str>) -> Client {
        Client::new(&format!("http://127.0.0.1:{port}"), key).unwrap()
    }

    fn key(&self) -> String {
        let code = self.nas.new_code(None).unwrap();
        self.at(self.port, None).pair(&code, "Poco uji", DeviceKind::Phone).unwrap().key
    }

    fn put(&self, path: &str, body: &[u8]) {
        let p = self.dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.dir.join("tujuan").join(path)).unwrap()
    }

    fn parts(&self) -> usize {
        fs::read_dir(self.dir.join("tujuan/.potretku")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "part")).count()
    }
}

/// Isi semua file di bawah `dir` beserta waktu ubahnya, untuk memastikan tidak ada yang tersentuh.
fn picture(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).unwrap().flatten() {
            let m = e.metadata().unwrap();
            if m.is_dir() {
                todo.push(e.path());
            } else {
                out.insert(e.path(), (fs::read(e.path()).unwrap(), m.modified().unwrap()));
            }
        }
    }
    out
}

/// Isi acak yang selalu sama untuk `seed` yang sama.
fn body(seed: u64, n: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut v = Vec::with_capacity(n + 8);
    while v.len() < n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.extend(x.to_le_bytes());
    }
    v.truncate(n);
    v
}

/// 25 Desember 2026, 08.00 waktu setempat.
const TAKEN: i64 = 1_798_185_600;

fn start_of(b: &[u8], name: &str) -> UploadStart {
    let (sha256, size) = client::hash(&mut &b[..], |_| true).unwrap();
    UploadStart { sha256, size, name: name.into(), mime: "image/jpeg".into(), taken: TAKEN, modified: 1_700_000_000, ..UploadStart::default() }
}

fn send(c: &Client, b: &[u8], name: &str) -> Result<String, Fault> {
    c.send_file(&mut Cursor::new(b), &start_of(b, name), |_| true)
}

fn key_of(b: &[u8]) -> FileKey {
    let s = start_of(b, "");
    FileKey { sha256: s.sha256, size: s.size }
}

/// Perantara yang memutus sambungan setelah sekian byte terkirim, seperti Wi-Fi yang hilang.
fn flaky(to: u16, cuts: &[i64]) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let cuts = cuts.to_vec();
    std::thread::spawn(move || {
        for (n, up) in l.incoming().flatten().enumerate() {
            let left = AtomicI64::new(cuts.get(n).copied().unwrap_or(i64::MAX));
            let down = TcpStream::connect(("127.0.0.1", to)).unwrap();
            let (mut a, mut b) = (up.try_clone().unwrap(), down.try_clone().unwrap());
            std::thread::spawn(move || {
                let mut buf = [0u8; 16 << 10];
                while let Ok(n) = a.read(&mut buf) {
                    if n == 0 || left.fetch_sub(n as i64, SeqCst) < n as i64 || b.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
                let _ = a.shutdown(std::net::Shutdown::Both);
                let _ = b.shutdown(std::net::Shutdown::Both);
            });
            let (mut a, mut b) = (down, up);
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut a, &mut b);
                let _ = b.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    port
}

#[test]
fn memasangkan_dan_mencabut() {
    let h = Home::new();
    let guest = h.at(h.port, None);
    assert_eq!(guest.hello().unwrap().name, "NAS uji");
    assert!(matches!(guest.status(), Err(Fault::Unpaired)));
    assert!(guest.pair("AAAA-AAAA", "x", DeviceKind::Phone).unwrap_err().is(code::WRONG_CODE));
    let code = h.nas.new_code(None).unwrap();
    // Diketik dengan huruf kecil dan tanpa tanda hubung.
    let p = guest.pair(&code.to_lowercase().replace('-', " "), "Poco", DeviceKind::Phone).unwrap();
    assert!(guest.pair(&code, "Orang lain", DeviceKind::Phone).unwrap_err().is(code::WRONG_CODE), "satu kode untuk satu perangkat");
    let phone = h.at(h.port, Some(&p.key));
    assert!(phone.status().unwrap().writable);

    // Komputer dipasangkan dari HP, lalu dicabut dari HP.
    let q = guest.pair(&phone.new_code().unwrap().code, "MacBook", DeviceKind::Computer).unwrap();
    let mac = h.at(h.port, Some(&q.key));
    let names: Vec<_> = mac.devices().unwrap().into_iter().map(|d| (d.name, d.this)).collect();
    assert_eq!(names, [("Poco".into(), false), ("MacBook".into(), true)]);
    phone.remove_device(q.device_id).unwrap();
    assert!(matches!(mac.status(), Err(Fault::Unpaired)));

    let tries: Vec<_> = (0..12).map(|_| guest.pair("AAAA-AAAA", "x", DeviceKind::Phone).unwrap_err()).collect();
    assert!(tries[11].is(code::SLOW_DOWN), "menebak kode harus dibatasi");
}

#[test]
fn foto_tersimpan_utuh() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let b = body(1, 20 << 20);
    let mut steps = vec![];
    let path = c.send_file(&mut Cursor::new(&b), &start_of(&b, "IMG_1.jpg"), |n| {
        steps.push(n);
        true
    });
    assert_eq!(path.unwrap(), "2026/12/IMG_1.jpg");
    assert!(steps.is_sorted() && steps.last() == Some(&(b.len() as u64)));
    assert!(h.read("2026/12/IMG_1.jpg") == b);
    let m = fs::metadata(h.dir.join("tujuan/2026/12/IMG_1.jpg")).unwrap().modified().unwrap();
    assert_eq!(m.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);
    assert_eq!(h.parts(), 0);
    assert_eq!(c.check(&[key_of(&b), key_of(b"lain")]).unwrap(), [Present { sha256: key_of(&b).sha256, path: "2026/12/IMG_1.jpg".into() }]);
    let s = c.status().unwrap();
    assert_eq!((s.photos, s.bytes, s.last_stored.is_some()), (1, b.len() as u64, true));
    // Mengirim ulang tidak membuat salinan.
    assert_eq!(send(&c, &b, "IMG_1.jpg").unwrap(), "2026/12/IMG_1.jpg");
    assert_eq!(send(&c, &b, "nama lain.jpg").unwrap(), "2026/12/IMG_1.jpg");
    assert_eq!(fs::read_dir(h.dir.join("tujuan/2026/12")).unwrap().count(), 1);
}

#[test]
fn sambungan_putus_dilanjutkan() {
    let mut h = Home::new();
    h.nas.scan().unwrap();
    let key = h.key();
    let b = body(2, 12 << 20);
    let s = start_of(&b, "VID_1.mp4");
    // Dua kali putus di tengah jalan, lalu NAS dinyalakan ulang, lalu selesai.
    let port = flaky(h.port, &[3 << 20, 4 << 20]);
    for turn in 0..2 {
        let e = h.at(port, Some(&key)).send_file(&mut Cursor::new(&b), &s, |_| true).unwrap_err();
        assert!(matches!(e, Fault::Offline(_)), "{turn}: {e:?}");
    }
    h.restart(0);
    let mut seen = vec![];
    let path = h.at(h.port, Some(&key)).send_file(&mut Cursor::new(&b), &s, |n| {
        seen.push(n);
        true
    });
    assert_eq!(path.unwrap(), "2026/12/VID_1.mp4");
    // Percobaan pertama saja paling jauh sampai 3 MB. Yang masih di jalan saat putus boleh hilang.
    assert!(seen[0] > 3 << 20, "harus lanjut dari potongan terakhir, bukan dari {}", seen[0]);
    assert!(h.read("2026/12/VID_1.mp4") == b);
}

#[test]
fn dijeda_lalu_dilanjutkan() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let b = body(3, 6 << 20);
    let s = start_of(&b, "IMG_2.jpg");
    assert!(matches!(c.send_file(&mut Cursor::new(&b), &s, |n| n < 3 << 20), Err(Fault::Stopped)));
    assert_eq!(h.parts(), 1);
    assert!(!h.dir.join("tujuan/2026").exists(), "foto yang belum lengkap tidak boleh tampak");
    c.send_file(&mut Cursor::new(&b), &s, |_| true).unwrap();
    assert!(h.read("2026/12/IMG_2.jpg") == b);
}

#[test]
fn foto_lama_dikenali_dan_tidak_disentuh() {
    let h = Home::new();
    let (old, tidy, other) = (body(4, 300_000), body(5, 300_000), body(6, 300_000));
    h.put("lama/Synology/a.jpg", &old);
    h.put("tujuan/2022/12/Japan Nov 2022/b.jpg", &tidy);
    h.put("tujuan/2026/12/IMG_1.jpg", &other);
    h.put("lama/#recycle/buangan.jpg", b"di tempat sampah");
    h.put("lama/@eaDir/a.jpg/kecil.jpg", b"gambar kecil Synology");
    let before = (picture(&h.dir.join("lama")), picture(&h.dir.join("tujuan")));

    let c = h.at(h.port, Some(&h.key()));
    assert!(c.check(&[key_of(&old)]).unwrap_err().is(code::LISTING));
    h.nas.scan().unwrap();
    // Belum ada satu pun yang dihitung, tapi yang ukurannya sama langsung dihitung saat ditanya.
    let found = c.check(&[key_of(&old), key_of(&tidy), key_of(b"di tempat sampah")]).unwrap();
    assert_eq!(found.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["Lama/Synology/a.jpg", "2022/12/Japan Nov 2022/b.jpg"]);

    // Nama sama, isi berbeda: yang lama tetap, yang baru mendapat nomor.
    assert_eq!(send(&c, &body(7, 300_000), "IMG_1.jpg").unwrap(), "2026/12/IMG_1 (2).jpg");
    // Nama yang muncul di NAS setelah didata juga tidak boleh tertimpa.
    h.put("tujuan/2026/12/IMG_1 (3).jpg", b"ditaruh lewat File Station");
    assert_eq!(send(&c, &body(8, 300_000), "IMG_1.jpg").unwrap(), "2026/12/IMG_1 (4).jpg");
    assert_eq!(h.read("2026/12/IMG_1 (3).jpg"), b"ditaruh lewat File Station");

    while h.nas.hash_one().unwrap() {}
    assert_eq!(picture(&h.dir.join("lama")), before.0);
    let after = picture(&h.dir.join("tujuan"));
    assert!(before.1.iter().all(|(k, v)| after.get(k) == Some(v)), "isi lama folder tujuan berubah");
}

#[test]
fn ruang_habis() {
    let mut h = Home::new();
    h.nas.scan().unwrap();
    let key = h.key();
    let b = body(9, 3 << 20);
    let c = h.at(h.port, Some(&key));
    assert!(matches!(c.send_file(&mut Cursor::new(&b), &start_of(&b, "IMG_3.jpg"), |n| n < 1 << 20), Err(Fault::Stopped)));
    h.restart(u64::MAX / 2);
    let e = send(&h.at(h.port, Some(&key)), &b, "IMG_3.jpg").unwrap_err();
    assert!(e.is(code::FULL), "{e:?}");
    // Setelah ada ruang lagi, kirimannya lanjut.
    h.restart(0);
    assert_eq!(send(&h.at(h.port, Some(&key)), &b, "IMG_3.jpg").unwrap(), "2026/12/IMG_3.jpg");
}

#[test]
fn file_berubah_saat_dikirim() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let b = body(10, 2 << 20);
    let s = start_of(&b, "IMG_4.jpg");
    let mut edited = b.clone();
    edited[1 << 20] ^= 1;
    assert!(c.send_file(&mut Cursor::new(&edited), &s, |_| true).unwrap_err().is(code::MISMATCH));
    assert_eq!(h.parts(), 0, "potongan yang salah harus dibuang");
    assert!(c.check(&[key_of(&b), key_of(&edited)]).unwrap().is_empty());
    assert!(matches!(c.send_file(&mut Cursor::new(&b[..1_500_000]), &s, |_| true), Err(Fault::File(_))));
    assert_eq!(send(&c, &b, "IMG_4.jpg").unwrap(), "2026/12/IMG_4.jpg");
}

#[test]
fn disk_tujuan_tidak_terpasang() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let (a, b) = (body(11, 100_000), body(12, 100_000));
    send(&c, &a, "a.jpg").unwrap();
    // Docker membuat folder kosong kalau disknya belum terpasang.
    let (real, away) = (h.dir.join("tujuan"), h.dir.join("dilepas"));
    fs::rename(&real, &away).unwrap();
    fs::create_dir(&real).unwrap();
    assert!(send(&c, &b, "b.jpg").unwrap_err().is(code::READ_ONLY));
    assert!(!c.status().unwrap().writable);
    h.nas.scan().unwrap();
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0, "tidak boleh menulis ke folder yang salah");
    fs::remove_dir(&real).unwrap();
    fs::rename(&away, &real).unwrap();
    assert_eq!(c.check(&[key_of(&a)]).unwrap().len(), 1, "catatannya tidak ikut hilang");
    assert_eq!(send(&c, &b, "b.jpg").unwrap(), "2026/12/b.jpg");
}

#[test]
fn foto_yang_hilang_dari_nas_ketahuan() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let (a, b) = (body(13, 100_000), body(14, 100_000));
    send(&c, &a, "a.jpg").unwrap();
    send(&c, &b, "b.jpg").unwrap();
    let page = c.photos(0).unwrap();
    assert_eq!((page.photos.len(), page.more), (2, false));
    fs::remove_file(h.dir.join("tujuan/2026/12/a.jpg")).unwrap();
    // Isi yang diam-diam berubah juga bukan foto yang sama lagi.
    fs::write(h.dir.join("tujuan/2026/12/b.jpg"), body(15, 100_000)).unwrap();
    assert!(c.check(&[key_of(&a), key_of(&b)]).unwrap().is_empty());
    h.nas.scan().unwrap();
    while h.nas.hash_one().unwrap() {}
    let news = c.photos(page.next).unwrap().photos;
    let gone: Vec<_> = news.iter().filter(|p| p.gone).map(|p| p.name.as_str()).collect();
    assert_eq!(gone, ["a.jpg", "b.jpg"]);
    // Kirim ulang memunculkannya lagi, di samping file yang berubah tadi.
    assert_eq!(send(&c, &b, "b.jpg").unwrap(), "2026/12/b (2).jpg");
    let p = c.photos(page.next).unwrap().photos.into_iter().find(|p| p.sha256 == key_of(&b).sha256).unwrap();
    assert!(!p.gone);
}

#[test]
fn membaca_foto_dan_gambar_kecil() {
    let h = Home::new();
    let b = body(16, 700_000);
    h.put("lama/2019/IMG_20190504_101530.jpg", &b);
    h.put("lama/lain/salinan.jpg", &b);
    h.nas.scan().unwrap();
    while h.nas.hash_one().unwrap() {}
    let c = h.at(h.port, Some(&h.key()));
    let p = c.photos(0).unwrap().photos;
    assert_eq!(p.len(), 1, "isi yang sama adalah satu foto");
    assert_eq!(p[0].files.len(), 2);
    let sha = &p[0].sha256;
    let mut all = vec![];
    c.open_file(sha, 0).unwrap().read_to_end(&mut all).unwrap();
    assert!(all == b);
    all.clear();
    c.open_file(sha, 600_000).unwrap().read_to_end(&mut all).unwrap();
    assert!(all == b[600_000..]);
    assert!(c.open_file(&"0".repeat(64), 0).is_err());

    assert_eq!(c.thumb(sha, "small").unwrap(), None);
    assert!(c.put_thumb(sha, "small", b"bukan gambar").unwrap_err().is(code::BAD_REQUEST));
    let jpeg = [&[0xff, 0xd8, 0xff, 0xe0][..], &b[..2000]].concat();
    c.put_thumb(sha, "small", &jpeg).unwrap();
    assert_eq!(c.thumb(sha, "small").unwrap(), Some(jpeg));
    assert_eq!(c.photos(p[0].seq).unwrap().photos[0].thumbs, ["small"]);
}

#[test]
fn dibuang_lalu_dikembalikan() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let (a, b) = (body(31, 300_000), body(32, 5_000));
    let path = send(&c, &a, "IMG_1.jpg").unwrap();
    send(&c, &b, "IMG_2.jpg").unwrap();
    let sha = client::hash(&mut Cursor::new(&a), |_| true).unwrap().0;
    let next = c.photos(0).unwrap().next;
    let before = picture(&h.dir.join("tujuan/2026"));

    let r = c.trash(&[sha.clone(), "0".repeat(64)]).unwrap();
    assert_eq!((r.done, r.kept.len()), (vec![sha.clone()], 1));
    assert!(!h.dir.join("tujuan").join(&path).exists());
    let p = c.photos(next).unwrap().photos;
    assert_eq!((p.len(), &p[0].sha256, p[0].gone), (1, &sha, true), "yang lain tidak ikut berubah");
    assert!(c.check(&[key_of(&a)]).unwrap().is_empty(), "yang di tempat sampah tidak disebut aman");
    assert_eq!(c.check(&[key_of(&b)]).unwrap().len(), 1);
    let t = c.trashed().unwrap();
    assert_eq!((t.days, t.photos.len(), &t.photos[0].photo.sha256), (30, 1, &sha));
    assert_eq!(t.photos[0].until, Some(t.photos[0].at + 30 * 86_400));

    // Pendataan ulang dan pembersihan harian tidak menghapus yang belum waktunya.
    h.nas.scan().unwrap();
    h.nas.age_trash(29).unwrap();
    assert_eq!(h.nas.empty_trash().unwrap(), 0);
    assert_eq!(c.trashed().unwrap().photos.len(), 1);

    assert_eq!(c.restore(std::slice::from_ref(&sha)).unwrap().done, std::slice::from_ref(&sha));
    assert_eq!(picture(&h.dir.join("tujuan/2026")), before, "kembali ke tempat, isi, dan waktu yang sama");
    assert!(c.trashed().unwrap().photos.is_empty());
    assert_eq!(c.check(&[key_of(&a)]).unwrap()[0].path, path);
    assert!(!c.photos(0).unwrap().photos.iter().any(|p| p.gone));
    assert_eq!(c.restore(&[sha]).unwrap().kept.len(), 1);
}

#[test]
fn nama_yang_sudah_terisi_tidak_ditimpa_saat_dikembalikan() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let (a, b) = (body(33, 9_000), body(34, 9_000));
    let path = send(&c, &a, "IMG_1.jpg").unwrap();
    c.trash(&[key_of(&a).sha256]).unwrap();
    assert_eq!(send(&c, &b, "IMG_1.jpg").unwrap(), path, "namanya sudah kosong");
    assert_eq!(c.restore(&[key_of(&a).sha256]).unwrap().done.len(), 1);
    assert!(h.read(&path) == b);
    let there = c.check(&[key_of(&a)]).unwrap();
    assert!(there[0].path.ends_with("IMG_1 (2).jpg") && h.read(&there[0].path) == a);
}

#[test]
fn sampah_dihapus_setelah_waktunya() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let (a, b) = (body(35, 9_000), body(36, 9_000));
    let path = send(&c, &a, "IMG_1.jpg").unwrap();
    let keep = send(&c, &b, "IMG_2.jpg").unwrap();
    c.trash(&[key_of(&a).sha256]).unwrap();
    let there = h.dir.join("tujuan/.potretku/sampah").join(key_of(&a).sha256);
    assert!(fs::read(there.join(&path)).unwrap() == a, "letak asalnya terbaca dari foldernya");
    h.nas.age_trash(31).unwrap();
    assert_eq!(h.nas.empty_trash().unwrap(), 1);
    assert!(!there.exists() && c.trashed().unwrap().photos.is_empty());
    assert!(h.read(&keep) == b);
    // Kalau masih ada di HP, fotonya dikirim lagi seperti foto baru.
    assert_eq!(send(&c, &a, "IMG_1.jpg").unwrap(), path);
    assert!(h.read(&path) == a);
}

#[test]
fn foto_lama_tidak_bisa_dibuang() {
    let h = Home::new();
    let (a, b) = (body(37, 9_000), body(38, 9_000));
    h.put("lama/2019/a.jpg", &a);
    h.put("lama/2019/b.jpg", &b);
    h.put("tujuan/2019/b.jpg", &b);
    h.nas.scan().unwrap();
    while h.nas.hash_one().unwrap() {}
    let before = (picture(&h.dir.join("lama")), picture(&h.dir.join("tujuan/2019")));
    let c = h.at(h.port, Some(&h.key()));
    let r = c.trash(&[key_of(&a).sha256, key_of(&b).sha256]).unwrap();
    assert_eq!((r.done.len(), r.kept.len()), (0, 2));
    assert!(r.kept[0].why.contains("hanya dibaca"));
    assert_eq!((picture(&h.dir.join("lama")), picture(&h.dir.join("tujuan/2019"))), before);
    assert_eq!(c.check(&[key_of(&a), key_of(&b)]).unwrap().len(), 2);
}

#[test]
fn dikirim_lagi_dari_tempat_sampah() {
    let h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let a = body(39, 9_000);
    let path = send(&c, &a, "IMG_1.jpg").unwrap();
    c.trash(&[key_of(&a).sha256]).unwrap();
    // HP yang masih punya fotonya mengirim lagi: cukup dikembalikan.
    assert_eq!(c.send_file(&mut Cursor::new(Vec::new()), &start_of(&a, "IMG_1.jpg"), |_| true).unwrap(), path);
    assert!(h.read(&path) == a && c.trashed().unwrap().photos.is_empty());
}

#[test]
fn sampah_dikenali_lagi_setelah_data_dibuat_ulang() {
    let mut h = Home::new();
    h.nas.scan().unwrap();
    let c = h.at(h.port, Some(&h.key()));
    let a = body(40, 9_000);
    let path = send(&c, &a, "IMG_1.jpg").unwrap();
    c.trash(&[key_of(&a).sha256]).unwrap();
    h.stop();
    fs::remove_dir_all(h.dir.join("data")).unwrap();
    fs::remove_file(h.dir.join("tujuan/.potretku/pustaka")).unwrap();
    h.restart(0);
    h.nas.target_ready().unwrap();
    h.nas.scan().unwrap();
    assert_eq!(h.nas.empty_trash().unwrap(), 0);
    let c = h.at(h.port, Some(&h.key()));
    assert_eq!(c.trashed().unwrap().photos.len(), 1);
    assert_eq!(c.restore(&[key_of(&a).sha256]).unwrap().done.len(), 1);
    assert!(h.read(&path) == a);
}

#[test]
fn catatan_yang_terakhir_berlaku() {
    let h = Home::new();
    let (a, b) = (h.at(h.port, Some(&h.key())), h.at(h.port, Some(&h.key())));
    let note = |key: &str, value, at| ChangeIn { kind: "favorite".into(), key: key.into(), value, at };
    a.put_changes(vec![note("x", json!(true), 10), note("y", json!(true), 10)]).unwrap();
    let seen = b.changes(0).unwrap();
    assert_eq!(seen.changes.len(), 2);
    b.put_changes(vec![note("x", json!(null), 5)]).unwrap();
    assert!(a.changes(seen.next).unwrap().changes.is_empty(), "yang lebih lama tidak berlaku");
    // Ditegaskan lagi belakangan, jadi perubahan yang waktunya di antaranya kalah.
    a.put_changes(vec![note("x", json!(true), 20)]).unwrap();
    b.put_changes(vec![note("x", json!(null), 15)]).unwrap();
    assert!(a.changes(seen.next).unwrap().changes.is_empty());
    b.put_changes(vec![note("x", json!(null), i64::MAX)]).unwrap();
    a.put_changes(vec![note("x", json!(true), i64::MAX)]).unwrap();
    let c = a.changes(seen.next).unwrap().changes;
    assert_eq!((c.len(), &c[0].change.value), (1, &json!(true)), "jam yang terlalu maju tidak menang selamanya");
}

#[test]
fn alamat_aneh_tidak_membuka_apa_pun() {
    let h = Home::new();
    let key = h.key();
    let ask = |line: &str| {
        let mut s = TcpStream::connect(("127.0.0.1", h.port)).unwrap();
        write!(s, "{line} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {key}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).unwrap();
        r[9..12].to_string()
    };
    assert_eq!(ask("GET /v1/photos/..%2F..%2Fdata%2Fnas.db/file"), "400");
    assert_eq!(ask("GET /v1/photos/../../data/nas.db"), "404");
    assert_eq!(ask("PATCH /v1/uploads/..%2Fx?offset=0"), "400");
    assert_eq!(ask("POST /v1/uploads"), "400");
    assert_eq!(ask("GET /v1/photos?after=0"), "200");
}
