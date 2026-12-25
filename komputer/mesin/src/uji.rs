//! Alur lengkap dengan foto palsu di folder sementara.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use potretku_core::{Photo, ROW_FAVORITE, ROW_SCREENSHOT, read_meta_from};
use potretku_gambar::Gambar;
use serde_json::{Value, json};

use crate::salinan::dengan_exif;
use crate::{Hasil, Luar, Mesin, Sumber};

pub(crate) struct Tanpa;
impl Luar for Tanpa {
    fn panggil(&self, _: &str, _: &Value) -> Option<Hasil<Value>> {
        None
    }
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kosong() -> Photo {
    Photo {
        id: 0,
        media_id: 0,
        name: String::new(),
        path: String::new(),
        folder: String::new(),
        mime: String::new(),
        size: 0,
        width: 0,
        height: 0,
        duration_ms: 0,
        taken_local: 0,
        video: false,
        favorite: false,
        motion: false,
        trashed: false,
        expires: 0,
        lat: None,
        lon: None,
        place: None,
        region: None,
        country: None,
        camera: None,
        lens: None,
        iso: None,
        f_number: None,
        exposure: None,
        focal_mm: None,
        albums: vec![],
        album_ids: vec![],
        archived: false,
        locked: false,
        caption: None,
    }
}

pub(crate) fn jpeg(warna: u8, waktu: i64, lokasi: Option<(f64, f64)>) -> Vec<u8> {
    let g = Gambar { lebar: 600, tinggi: 400, rgb: (0..600 * 400).flat_map(|i| [warna, (i % 600 / 3) as u8, 90]).collect() };
    let p = Photo { taken_local: waktu, lat: lokasi.map(|l| l.0), lon: lokasi.map(|l| l.1), camera: Some("Kamera Uji".into()), ..kosong() };
    dengan_exif(&g.jpeg(80).unwrap(), &p, true)
}

const MEI_2024: i64 = 1_714_558_530; // 1 Mei 2024 10.15.30
const GEDUNG_SATE: (f64, f64) = (-6.9025, 107.6187);

fn siapkan(nama: &str) -> (Temp, PathBuf, Arc<Mesin>) {
    let d = std::env::temp_dir().join(format!("potretku-mesin-{nama}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&d);
    let foto = d.join("foto");
    std::fs::create_dir_all(foto.join("2024").join("05")).unwrap();
    let foto = foto.canonicalize().unwrap();
    let foto = PathBuf::from(foto.to_string_lossy().trim_start_matches(r"\\?\"));
    std::fs::create_dir_all(foto.join("@eaDir")).unwrap();
    let tulis = |p: &Path, b: &[u8]| std::fs::write(p, b).unwrap();
    tulis(&foto.join("2024/05/a.jpg"), &jpeg(200, MEI_2024, Some(GEDUNG_SATE)));
    tulis(&foto.join("2024/05/IMG_20230817_101530.jpg"), &jpeg(20, 0, None));
    tulis(&foto.join("Screenshot 2024-06-01 at 10.00.00.png"), b"bukan png");
    tulis(&foto.join("@eaDir/a.jpg"), &jpeg(9, 5, None));
    tulis(&foto.join("catatan.txt"), b"x");
    std::fs::create_dir_all(d.join("data")).unwrap();
    std::fs::write(d.join("data/sumber.json"), serde_json::to_vec(&vec![Sumber { alamat: foto.to_string_lossy().into_owned() }]).unwrap()).unwrap();
    let m = Mesin::buka(&d.join("data"), Box::new(Tanpa)).unwrap();
    (Temp(d), foto, m)
}

/// Kepala JSON dan jumlah foto dari jawaban `semua`.
pub(crate) fn semua(m: &Mesin) -> (Value, usize, Vec<u8>) {
    let b = m.semua().unwrap();
    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    let k = b[4 + n..].to_vec();
    (serde_json::from_slice(&b[4..4 + n]).unwrap(), i32::from_le_bytes(k[..4].try_into().unwrap()) as usize, k)
}

pub(crate) fn nomor(m: &Mesin, nama: &str) -> i64 {
    m.indeks.labels().unwrap().into_iter().find(|l| l.1 == nama).unwrap_or_else(|| panic!("{nama} tidak ada")).0
}

#[test]
fn memindai_dan_membaca() {
    let (_t, foto, m) = siapkan("pindai");
    m.pindai().unwrap();
    let (k, n, b) = semua(&m);
    assert_eq!(n, 3);
    assert_eq!(b.len(), 4 + 3 * 46);
    let a = m.panggil("foto", json!({"id": nomor(&m, "a.jpg")})).unwrap();
    assert_eq!(a["waktu"], MEI_2024);
    assert_eq!(a["kamera"], "Kamera Uji");
    assert_eq!(a["folder"], "2024/05");
    assert!(k["tempat"].as_array().unwrap().iter().any(|t| t["n"] == "Bandung"));
    // Tanggal di nama file dipakai kalau EXIF-nya tidak ada.
    let c = m.panggil("foto", json!({"id": nomor(&m, "IMG_20230817_101530.jpg")})).unwrap();
    assert_eq!(c["waktu"], 1_692_267_330);

    m.lengkapi_gambar().unwrap();
    let l = m.satu(nomor(&m, "a.jpg")).unwrap();
    let g = Gambar::dari_jpeg(&m.kecil(&l).unwrap()).unwrap();
    assert_eq!((g.lebar, g.tinggi), (600, 400));
    // File yang bukan gambar dicatat, tidak dicoba terus.
    assert!(m.kecil(&m.satu(nomor(&m, "Screenshot 2024-06-01 at 10.00.00.png")).unwrap()).is_err());
    let lembar = Gambar::dari_jpeg(&m.lembar(0).unwrap()).unwrap();
    let i = l.id as u32;
    let di = ((i / 16 * 40 + 20) * 640 + i % 16 * 40 + 5) as usize * 3;
    assert!(lembar.rgb[di].abs_diff(200) < 25, "{}", lembar.rgb[di]);

    // Tanpa perubahan, tidak ada yang dibaca ulang.
    let v = m.keadaan_json(0)["versi"].clone();
    m.pindai().unwrap();
    assert_eq!(m.keadaan_json(0)["versi"], v);
    assert_eq!(m.keadaan_json(0)["perlu"], 0);

    // Folder yang tidak tersambung tidak menghapus catatannya.
    std::fs::rename(&foto, foto.with_extension("x")).unwrap();
    m.pindai().unwrap();
    assert_eq!(semua(&m).1, 3);
    std::fs::rename(foto.with_extension("x"), &foto).unwrap();
    std::fs::remove_file(foto.join("2024/05/a.jpg")).unwrap();
    m.pindai().unwrap();
    assert_eq!(semua(&m).1, 2);
}

#[test]
fn membuang_tidak_menyentuh_file() {
    let (_t, foto, m) = siapkan("buang");
    m.pindai().unwrap();
    let id = nomor(&m, "a.jpg");
    assert!(m.panggil("hapus", json!({"ids": [id]})).is_err());
    m.panggil("buang", json!({"ids": [id], "ya": true})).unwrap();
    assert!(foto.join("2024/05/a.jpg").exists());
    // Tetap di Sampah walau dipindai ulang karena filenya berubah.
    std::fs::write(foto.join("2024/05/a.jpg"), jpeg(1, MEI_2024, None)).unwrap();
    m.pindai().unwrap();
    assert!(m.satu(id).unwrap().trashed);
    // Disk jaringan tidak pernah dihapus isinya.
    if cfg!(target_os = "linux") {
        std::fs::write(foto.join("2024/05/.potretku-jaringan"), "").unwrap();
        let h = m.panggil("hapus", json!({"ids": [id]})).unwrap();
        assert_eq!((&h["hilang"], &h["gagal"], &h["baca"], &h["nas"]), (&json!(0), &json!(0), &json!(1), &json!(0)));
        assert!(foto.join("2024/05/a.jpg").exists());
    }
}

/// Foto lebar dengan satu wajah sungguhan di dalamnya. Gambar astronaut dari NASA, bebas dipakai.
pub(crate) fn foto_wajah(x: usize, waktu: i64) -> Vec<u8> {
    let wajah = include_bytes!("../../../core/tests/data/astronaut.rgb");
    let mut g = Gambar { lebar: 900, tinggi: 600, rgb: vec![120; 900 * 600 * 3] };
    for y in 0..200 {
        let ke = ((y + 200) * 900 + x) * 3;
        g.rgb[ke..ke + 600].copy_from_slice(&wajah[y * 600..][..600]);
    }
    dengan_exif(&g.jpeg(92).unwrap(), &Photo { taken_local: waktu, ..kosong() }, true)
}

#[test]
fn orang_dikenali_dinamai_dan_diurungkan() {
    let (_t, foto, m) = siapkan("orang");
    for (i, x) in [100, 350, 600].into_iter().enumerate() {
        std::fs::write(foto.join(format!("wajah-{i}.jpg")), foto_wajah(x, MEI_2024 + i as i64)).unwrap();
    }
    m.pindai().unwrap();
    m.pindai_wajah().unwrap();
    let orang = || m.panggil("orang", json!(null)).unwrap();
    let o = orang()["orang"][0].clone();
    let mut ids: Vec<i64> = serde_json::from_value(o["ids"].clone()).unwrap();
    let mut mau: Vec<i64> = (0..3).map(|i| nomor(&m, &format!("wajah-{i}.jpg"))).collect();
    ids.sort_unstable();
    mau.sort_unstable();
    assert_eq!((ids, orang()["orang"].as_array().unwrap().len()), (mau.clone(), 1));
    assert_eq!(m.keadaan_json(0)["orang"]["sisa"], json!(0));

    let id = o["id"].as_i64().unwrap();
    let sebelum = m.orang_versi();
    let u = m.panggil("orang_nama", json!({"id": id, "teks": " Naya "})).unwrap()["urung"].clone();
    assert!(m.orang_versi() > sebelum);
    assert_eq!(orang()["orang"][0]["n"], json!("Naya"));
    assert_eq!(m.panggil("wajah", json!({"id": mau[0]})).unwrap()[0]["n"], json!("Naya"));
    m.panggil("orang_urung", json!({ "id": u })).unwrap();
    assert_eq!(orang()["orang"][0]["n"], json!(""));
    assert!(m.panggil("orang_urung", json!({ "id": u })).is_err());

    // "Ini bukan dia" untuk satu foto, lalu wajahnya diberi nama lain.
    m.panggil("orang_nama", json!({"id": id, "teks": "Naya"})).unwrap();
    m.panggil("orang_bukan", json!({"id": id, "ids": [mau[1]]})).unwrap();
    m.pindai_wajah().unwrap();
    let f = m.panggil("wajah", json!({"id": mau[1]})).unwrap()[0].clone();
    assert_eq!(f["o"], Value::Null);
    m.panggil("wajah_orang", json!({"id": f["id"], "teks": "Bima"})).unwrap();
    assert_eq!(m.panggil("wajah", json!({"id": mau[1]})).unwrap()[0]["n"], json!("Bima"));

    // Potretnya persegi, dan yang kedua dibaca dari simpanan.
    let k: [f32; 4] = serde_json::from_value(f["k"].clone()).unwrap();
    let a = potretku_core::FaceBox { x: k[0], y: k[1], w: k[2], h: k[3] };
    let p = m.potret(mau[1], a).unwrap();
    let g = Gambar::dari_jpeg(&p).unwrap();
    assert!(g.lebar == g.tinggi && g.lebar > 100);
    assert_eq!(m.potret(mau[1], a).unwrap(), p);

    // Dimatikan: foto baru tidak dipindai.
    m.panggil("wajah_nyala", json!({"ya": false})).unwrap();
    std::fs::write(foto.join("wajah-9.jpg"), foto_wajah(200, MEI_2024 + 9)).unwrap();
    m.pindai().unwrap();
    m.pindai_wajah().unwrap();
    assert_eq!(m.panggil("wajah", json!({"id": nomor(&m, "wajah-9.jpg")})).unwrap(), json!([]));
}

#[test]
fn album_dan_catatan() {
    let (_t, _, m) = siapkan("album");
    m.pindai().unwrap();
    let a = nomor(&m, "a.jpg");
    let id = m.panggil("album_buat", json!({"nama": "Coba", "ids": [a]})).unwrap();
    m.panggil("album_buat", json!({"nama": "Bandung", "aturan": {"tempat": ["Bandung"]}})).unwrap();
    m.panggil("favorit", json!({"ids": [a], "ya": true})).unwrap();
    m.panggil("keterangan", json!({"id": a, "teks": "Pagi di Dago"})).unwrap();
    m.panggil("lokasi", json!([[a, null, null]])).unwrap();
    m.panggil("setelan", json!({"tema": "gelap"})).unwrap();
    let (k, n, b) = semua(&m);
    // Foto terbaru di urutan pertama, dan tandanya di kolom terakhir.
    let tanda = |i: usize| u16::from_le_bytes(b[4 + n * 44 + i * 2..][..2].try_into().unwrap());
    assert_eq!([tanda(0), tanda(1), tanda(2)], [ROW_SCREENSHOT, ROW_FAVORITE, 0]);
    let al = k["album"].as_array().unwrap();
    assert_eq!(al.iter().find(|x| x["id"] == id).unwrap()["ids"], json!([a]));
    assert_eq!(al.iter().find(|x| x["n"] == "Bandung").unwrap()["aturan"]["tempat"], json!(["Bandung"]));
    assert_eq!(k["setelan"]["tema"], "gelap");
    assert!(k["tempat"].as_array().unwrap().is_empty());
    m.panggil("album_isi", json!({"id": id, "ids": [a], "ya": false})).unwrap();
    m.panggil("album_hapus", json!({"id": id})).unwrap();
    assert_eq!(semua(&m).0["album"].as_array().unwrap().len(), 1);
}

#[test]
fn menyalin_tanpa_lokasi() {
    let (t, foto, m) = siapkan("salin");
    m.pindai().unwrap();
    let id = nomor(&m, "a.jpg");
    let ke = t.0.join("keluar");
    std::fs::create_dir_all(&ke).unwrap();
    let meta = |p: &Path| read_meta_from(std::fs::File::open(p).unwrap(), "image/jpeg");
    let salin = |u: &str, bersih: bool| -> PathBuf {
        let h = m.panggil("salin", json!({"ids": [id], "tujuan": ke, "ukuran": u, "tanpa_lokasi": bersih})).unwrap();
        PathBuf::from(h["jadi"][0].as_str().unwrap())
    };
    let utuh = salin("asli", false);
    assert_eq!(std::fs::read(&utuh).unwrap(), std::fs::read(foto.join("2024/05/a.jpg")).unwrap());
    let bersih = salin("asli", true);
    assert_eq!(bersih.file_name().unwrap(), "a (2).jpg");
    let x = meta(&bersih);
    assert_eq!((x.lat, x.taken_local, x.camera.as_deref()), (None, Some(MEI_2024), Some("Kamera Uji")));
    let sedang = meta(&salin("sedang", false));
    assert!((sedang.lat.unwrap() - GEDUNG_SATE.0).abs() < 1e-5 && (sedang.lon.unwrap() - GEDUNG_SATE.1).abs() < 1e-5);
    assert!(meta(&salin("kecil", true)).lat.is_none());
    // Aslinya tidak ikut berubah.
    assert!(meta(&foto.join("2024/05/a.jpg")).lat.is_some());
}

#[test]
fn hasil_edit_menjadi_foto_baru() {
    let (_t, foto, m) = siapkan("edit");
    m.pindai().unwrap();
    let id = nomor(&m, "a.jpg");
    let lama = std::fs::read(foto.join("2024/05/a.jpg")).unwrap();
    let g = Gambar { lebar: 300, tinggi: 300, rgb: vec![77; 300 * 300 * 3] }.jpeg(90).unwrap();
    let baru = m.simpan_edit(id, &g).unwrap();
    assert_ne!(baru, id);
    let f = m.panggil("foto", json!({"id": baru})).unwrap();
    assert_eq!((f["nama"].as_str().unwrap(), f["waktu"].as_i64().unwrap()), ("a_edit.jpg", MEI_2024));
    assert_eq!(std::fs::read(foto.join("2024/05/a.jpg")).unwrap(), lama);
    m.simpan_edit(id, &g).unwrap();
    assert!(foto.join("2024/05/a_edit (2).jpg").exists());
}
