//! Mesin komputer bicara dengan layanan NAS sungguhan, dengan foto baru dan foto lama.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use potretku_nas::{config::Config, files::Layout, service::Nas};
use serde_json::{Value, json};

use crate::uji::{Tanpa, foto_wajah, jpeg, nomor, semua};
use crate::{Mesin, Sumber, layanan};

struct Rumah {
    dir: PathBuf,
    nas: Arc<Nas>,
    alamat: String,
    rt: tokio::runtime::Runtime,
}

impl Drop for Rumah {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn tulis(p: PathBuf, b: &[u8]) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, b).unwrap();
}

const SAMA: i64 = 1_700_000_000;

impl Rumah {
    fn baru(nama: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("potretku-komputer-nas-{nama}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data-nas")).unwrap();
        tulis(dir.join("baru/2026/12/IMG_1.jpg"), &jpeg(10, SAMA, Some((-8.65, 115.21))));
        tulis(dir.join("lama/Bali 2019/pantai.jpg"), &jpeg(20, SAMA - 9, None));
        tulis(dir.join("lama/2018/07/keluarga.jpg"), &jpeg(30, SAMA - 99, None));
        tulis(dir.join("lama/2018/07/film.mp4"), &[7; 300_000]);
        let nas = Nas::open(Config {
            target: dir.join("baru"),
            data: dir.join("data-nas"),
            old: vec![("Foto Lama".into(), dir.join("lama"))],
            name: "Rumah".into(),
            address: None,
            layout: Layout::Month,
            reserve: 0,
            port: 0,
            trash_days: 30,
        })
        .unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let l = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let alamat = format!("http://{}", l.local_addr().unwrap());
        let r = Self { dir, nas, alamat, rt };
        r.data_ulang();
        let app = potretku_nas::api::router(r.nas.clone());
        r.rt.spawn(async move { axum::serve(l, app).await.unwrap() });
        r
    }

    fn data_ulang(&self) {
        self.nas.scan().unwrap();
        while self.nas.hash_one().unwrap() {}
    }

    fn komputer(&self, nama: &str) -> Arc<Mesin> {
        let foto = self.dir.join(nama).join("foto");
        std::fs::create_dir_all(&foto).unwrap();
        let data = self.dir.join(nama).join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("sumber.json"), serde_json::to_vec(&vec![Sumber { alamat: foto.to_string_lossy().into_owned() }]).unwrap()).unwrap();
        let m = Mesin::buka(&data, Box::new(Tanpa)).unwrap();
        let k = self.nas.new_code(None).unwrap();
        m.panggil("nas_sambung", json!({"alamat": format!("{}/", self.alamat), "kode": k.to_lowercase()})).unwrap();
        m
    }
}

fn putar(m: &Arc<Mesin>) {
    m.pindai().unwrap();
    m.putaran_nas().unwrap();
}

fn nama(m: &Mesin) -> Vec<String> {
    let mut v: Vec<_> = m.indeks.labels().unwrap().into_iter().map(|l| l.1).collect();
    v.sort();
    v
}

fn semua_file(d: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut v = vec![];
    let mut antre = vec![d.to_path_buf()];
    while let Some(d) = antre.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.file_name() == ".potretku" {
                // Catatan milik layanan NAS sendiri.
            } else if e.path().is_dir() {
                antre.push(e.path());
            } else {
                v.push((e.path(), std::fs::read(e.path()).unwrap(), e.metadata().unwrap().modified().unwrap()));
            }
        }
    }
    v.sort();
    v
}

#[test]
fn foto_nas_tampil_sekali_dan_tidak_pernah_diubah() {
    let r = Rumah::baru("tampil");
    let sebelum = (semua_file(&r.dir.join("baru")), semua_file(&r.dir.join("lama")));
    let m = r.komputer("mac");
    // Satu foto lama juga ada di komputer ini, dan satu foto hanya ada di sini.
    tulis(r.dir.join("mac/foto/salinan pantai.jpg"), &jpeg(20, SAMA - 9, None));
    tulis(r.dir.join("mac/foto/sendiri.jpg"), &jpeg(40, SAMA, None));
    putar(&m);
    assert_eq!(nama(&m), ["IMG_1.jpg", "film.mp4", "keluarga.jpg", "salinan pantai.jpg", "sendiri.jpg"]);
    let (k, ..) = semua(&m);
    let mut f: Vec<_> = k["folder"].as_array().unwrap().iter().map(|f| f["n"].as_str().unwrap().to_string()).collect();
    f.sort();
    assert_eq!(f, ["Foto Lama", "Foto di Rumah", "foto"]);
    assert_eq!((&k["nas"]["nama"], &k["nas"]["ada"]), (&json!("Rumah"), &json!(true)));

    // Rincian dan gambar kecil, yang lalu dibagikan ke perangkat lain.
    let baru = nomor(&m, "IMG_1.jpg");
    let p = m.indeks.photo(baru).unwrap().unwrap();
    assert_eq!((p.camera.as_deref(), p.taken_local), (Some("Kamera Uji"), SAMA));
    assert!(p.place.is_some());
    let i = m.panggil("foto", json!({"id": baru})).unwrap();
    assert_eq!((&i["nas"], &i["di_nas"], &i["baca"]), (&json!(true), &json!("2026/12/IMG_1.jpg"), &json!(true)));
    let i = m.panggil("foto", json!({"id": nomor(&m, "salinan pantai.jpg")})).unwrap();
    assert_eq!((&i["nas"], &i["di_nas"]), (&json!(false), &json!("Bali 2019/pantai.jpg")));
    m.lengkapi_gambar().unwrap();
    assert!(m.kecil(&m.satu(baru).unwrap()).unwrap().starts_with(&[0xff, 0xd8]));
    let lain = r.komputer("windows");
    putar(&lain);
    let l = lain.satu(nomor(&lain, "keluarga.jpg")).unwrap();
    lain.kecil(&l).unwrap();
    assert!(lain.nas.tersimpan(&l).is_none(), "gambar kecilnya sudah ada di NAS, jadi file aslinya tidak diunduh");

    // Salinan keluar sama persis dengan aslinya, dan membuang hanya memberi tanda di sini.
    let ke = r.dir.join("keluar");
    std::fs::create_dir(&ke).unwrap();
    m.panggil("salin", json!({"ids": [baru], "tujuan": ke, "ukuran": "asli", "tanpa_lokasi": false})).unwrap();
    assert_eq!(std::fs::read(ke.join("IMG_1.jpg")).unwrap(), std::fs::read(r.dir.join("baru/2026/12/IMG_1.jpg")).unwrap());
    m.panggil("buang", json!({"ids": [baru], "ya": true})).unwrap();
    putar(&m);
    assert!(m.satu(baru).unwrap().trashed, "tetap di Sampah setelah disusun ulang");
    assert!((semua_file(&r.dir.join("baru")), semua_file(&r.dir.join("lama"))) == sebelum, "isi NAS tidak boleh berubah");
}

#[test]
fn hapus_di_nas_lewat_tempat_sampah() {
    let r = Rumah::baru("sampah");
    let sebelum = (semua_file(&r.dir.join("baru")), semua_file(&r.dir.join("lama")));
    let (m, lain) = (r.komputer("mac"), r.komputer("windows"));
    putar(&m);
    putar(&lain);
    let semula = nama(&m);
    let (baru, lama) = (nomor(&m, "IMG_1.jpg"), nomor(&m, "keluarga.jpg"));
    assert!(m.panggil("hapus", json!({"ids": [baru]})).is_err(), "harus dibuang dulu");
    m.panggil("buang", json!({"ids": [baru, lama], "ya": true})).unwrap();
    let h = m.panggil("hapus", json!({"ids": [baru, lama]})).unwrap();
    assert_eq!((&h["nas"], &h["tolak"], &h["hilang"]), (&json!(1), &json!(1), &json!(0)));
    assert!(h["alasan"][0].as_str().unwrap().contains("hanya dibaca"));
    assert!(!nama(&m).contains(&"IMG_1.jpg".to_string()) && nama(&m).contains(&"keluarga.jpg".to_string()));
    assert!(semua_file(&r.dir.join("lama")) == sebelum.1, "foto lama tidak pernah disentuh");
    putar(&lain);
    assert!(!nama(&lain).contains(&"IMG_1.jpg".to_string()));

    let s = lain.panggil("nas_sampah", Value::Null).unwrap();
    assert_eq!((&s["hari"], s["isi"].as_array().unwrap().len(), &s["isi"][0]["nama"]), (&json!(30), 1, &json!("IMG_1.jpg")));
    assert_eq!(lain.panggil("nas_pulih", json!({"sha": [s["isi"][0]["sha"]]})).unwrap()["pulih"], json!(1));
    assert!(semua_file(&r.dir.join("baru")) == sebelum.0, "kembali persis seperti semula");
    putar(&m);
    putar(&lain);
    assert_eq!((nama(&m), nama(&lain)), (semula.clone(), semula));
    assert!(!m.satu(nomor(&m, "IMG_1.jpg")).unwrap().trashed, "tidak kembali ke Sampah");
}

#[test]
fn album_ikut_ke_komputer_lain_dan_ke_salinannya() {
    let r = Rumah::baru("album");
    let (a, b) = (r.komputer("mac"), r.komputer("windows"));
    putar(&a);
    putar(&b);
    let (pantai, keluarga) = (nomor(&a, "pantai.jpg"), nomor(&a, "keluarga.jpg"));
    a.panggil("album_buat", json!({"nama": "Lama", "ids": [pantai, keluarga]})).unwrap();
    a.panggil("favorit", json!({"ids": [pantai], "ya": true})).unwrap();
    putar(&a);
    putar(&b);
    let isi = |m: &Mesin| -> Vec<Vec<String>> {
        let n = m.indeks.labels().unwrap();
        let mut v: Vec<Vec<String>> = m.indeks.album_contents().unwrap().iter().map(|a| a.photos.iter().filter_map(|p| Some(n.iter().find(|l| l.0 == *p)?.1.clone())).collect()).collect();
        v.iter_mut().for_each(|v| v.sort());
        v
    };
    assert_eq!(isi(&b), [["keluarga.jpg", "pantai.jpg"]]);
    // Foto yang disalin ke komputer menggantikan yang di NAS, tanpa kehilangan album dan favoritnya.
    tulis(r.dir.join("windows/foto/di sini.jpg"), &jpeg(20, SAMA - 9, None));
    putar(&b);
    putar(&b);
    assert_eq!(isi(&b), [["di sini.jpg", "keluarga.jpg"]]);
    assert!(b.indeks.photo(nomor(&b, "di sini.jpg")).unwrap().unwrap().favorite);
    std::fs::remove_file(r.dir.join("windows/foto/di sini.jpg")).unwrap();
    putar(&b);
    putar(&b);
    assert_eq!(isi(&b), [["keluarga.jpg", "pantai.jpg"]]);
    assert_eq!(isi(&a), [["keluarga.jpg", "pantai.jpg"]]);
}

#[test]
fn nas_mati_lalu_dilepas() {
    let r = Rumah::baru("mati");
    let m = r.komputer("mac");
    tulis(r.dir.join("mac/foto/sendiri.jpg"), &jpeg(40, SAMA, None));
    putar(&m);
    let l = m.satu(nomor(&m, "film.mp4")).unwrap();

    // Video diputar langsung dari NAS, sebagian demi sebagian.
    let alamat = r.rt.block_on(layanan::nyalakan(m.clone(), Arc::new(|_: &str| None))).unwrap().alamat;
    let minta = |rentang: &str| {
        let mut j = ureq::get(format!("{alamat}file/{}", l.id)).header("range", rentang).call().unwrap();
        let k = j.headers()["content-range"].to_str().unwrap().to_string();
        (j.status().as_u16(), k, j.body_mut().read_to_vec().unwrap().len())
    };
    assert_eq!(minta("bytes=0-99"), (206, "bytes 0-99/300000".into(), 100));
    assert_eq!(minta("bytes=250000-"), (206, "bytes 250000-299999/300000".into(), 50_000));
    assert!(m.nas.tersimpan(&l).is_none());

    // Foto yang dihapus di NAS hilang, dan yang baru muncul.
    std::fs::remove_file(r.dir.join("lama/2018/07/keluarga.jpg")).unwrap();
    tulis(r.dir.join("baru/2026/12/IMG_2.jpg"), &jpeg(50, SAMA + 60, None));
    r.data_ulang();
    putar(&m);
    let ada = ["IMG_1.jpg", "IMG_2.jpg", "film.mp4", "pantai.jpg", "sendiri.jpg"];
    assert_eq!(nama(&m), ada);

    // Selama NAS tidak terjangkau, daftarnya tetap.
    let akun = std::fs::read_to_string(r.dir.join("mac/data/nas.json")).unwrap();
    let mut mati: Value = serde_json::from_str(&akun).unwrap();
    mati["alamat"] = json!("http://127.0.0.1:9");
    drop(m);
    std::fs::write(r.dir.join("mac/data/nas.json"), mati.to_string()).unwrap();
    let m = Mesin::buka(&r.dir.join("mac/data"), Box::new(Tanpa)).unwrap();
    putar(&m);
    assert_eq!(nama(&m), ada);
    assert_eq!((&m.nas_json()["ada"], &m.nas_json()["galat"]), (&json!(false), &json!("Tidak terjangkau")));
    let e = m.kecil(&m.satu(nomor(&m, "IMG_2.jpg")).unwrap()).unwrap_err();
    assert!(e.0.contains("tidak terjangkau"), "{e}");
    drop(m);

    std::fs::write(r.dir.join("mac/data/nas.json"), akun).unwrap();
    let m = Mesin::buka(&r.dir.join("mac/data"), Box::new(Tanpa)).unwrap();
    assert!(m.kecil(&m.satu(nomor(&m, "IMG_2.jpg")).unwrap()).is_ok(), "yang gagal karena NAS mati dicoba lagi");
    m.panggil("nas_lepas", Value::Null).unwrap();
    putar_tanpa_nas(&m);
    assert_eq!(nama(&m), ["sendiri.jpg"]);
    assert!(!r.dir.join("mac/data/nas.json").exists());
    assert!(r.nas.no_devices().unwrap(), "aksesnya ikut dicabut di NAS");
}

fn putar_tanpa_nas(m: &Arc<Mesin>) {
    m.pindai().unwrap();
    assert!(m.putaran_nas().is_err());
}

#[test]
fn wajah_di_foto_nas_cukup_dipindai_sekali() {
    let r = Rumah::baru("wajah");
    for (i, x) in [50, 350, 650].into_iter().enumerate() {
        tulis(r.dir.join(format!("lama/2015/wajah-{i}.jpg")), &foto_wajah(x, SAMA + i as i64));
    }
    r.data_ulang();
    let (a, b) = (r.komputer("mac"), r.komputer("windows"));
    putar(&a);
    let foto: Vec<i64> = (0..3).map(|i| nomor(&a, &format!("wajah-{i}.jpg"))).collect();
    // Belum ada ukuran sedangnya, jadi menunggu gambarnya disiapkan.
    a.pindai_wajah().unwrap();
    assert_eq!(a.panggil("orang", Value::Null).unwrap()["orang"], json!([]));
    for f in &foto {
        a.kecil(&a.satu(*f).unwrap()).unwrap();
    }
    a.pindai_wajah().unwrap();
    let o = a.panggil("orang", Value::Null).unwrap()["orang"][0].clone();
    assert_eq!(o["ids"].as_array().unwrap().len(), 3);
    a.panggil("orang_nama", json!({"id": o["id"], "teks": "Naya"})).unwrap();
    putar(&a);
    putar(&b);
    putar(&b);
    let lain = b.panggil("orang", Value::Null).unwrap()["orang"].clone();
    assert_eq!((lain[0]["n"].clone(), lain[0]["uid"].clone(), lain[0]["ids"].as_array().unwrap().len()), (json!("Naya"), o["uid"].clone(), 3));
    let sisa = b.indeks.pending_faces(99).unwrap().iter().filter(|p| foto_ini(&b, p.id).starts_with("wajah")).count();
    assert_eq!(sisa, 0, "hasil pindai komputer pertama dipakai");
}

fn foto_ini(m: &Mesin, id: i64) -> String {
    m.satu(id).unwrap().name
}
