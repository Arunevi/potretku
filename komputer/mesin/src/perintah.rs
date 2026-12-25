//! Semua yang bisa diminta layar, dengan nama dan isi JSON.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use potretku_core::{Located, Photo, SmartRule, Spot};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{Galat, Hasil, LEMBAR, Mesin, Sumber, alamat, di_jaringan, kunci, nas::{AWALAN, dari_nas}, pindai};

#[derive(Deserialize)]
struct Banyak {
    ids: Vec<i64>,
    #[serde(default)]
    ya: bool,
}
#[derive(Deserialize)]
struct Satu {
    id: i64,
}
#[derive(Deserialize)]
struct SatuTeks {
    id: i64,
    teks: String,
}
#[derive(Deserialize)]
struct Alamat {
    alamat: String,
}
#[derive(Deserialize)]
struct Album {
    #[serde(default)]
    id: i64,
    nama: String,
    #[serde(default)]
    ids: Vec<i64>,
    aturan: Option<Aturan>,
    dibuat: Option<i64>,
    sampul: Option<i64>,
}
#[derive(Deserialize, Default)]
struct Aturan {
    #[serde(default)]
    tempat: Vec<String>,
    #[serde(default)]
    tahun: Vec<i32>,
    #[serde(default)]
    jenis: Vec<String>,
    /// `uid` orangnya, yang sama di semua perangkat.
    #[serde(default)]
    orang: Vec<String>,
    #[serde(default)]
    salah_satu: bool,
}
#[derive(Deserialize)]
struct Salin {
    ids: Vec<i64>,
    tujuan: String,
    ukuran: String,
    tanpa_lokasi: bool,
}

fn isi<T: DeserializeOwned>(v: Value) -> Hasil<T> {
    serde_json::from_value(v).map_err(|e| Galat(format!("Permintaan tidak dikenali: {e}")))
}

fn kini() -> i64 {
    chrono::Utc::now().timestamp()
}

fn hari_ini() -> i32 {
    pindai::lokal(kini()).div_euclid(86_400) as i32
}

impl From<Aturan> for SmartRule {
    fn from(a: Aturan) -> Self {
        SmartRule { places: a.tempat, years: a.tahun, kinds: a.jenis, people: a.orang, any_person: a.salah_satu }
    }
}

impl Mesin {
    pub(crate) fn panggil(self: &Arc<Self>, nama: &str, v: Value) -> Hasil<Value> {
        if let Some(h) = self.luar.panggil(nama, &v) {
            return h;
        }
        if let Some(h) = self.perintah_nas(nama, &v) {
            return h;
        }
        if let Some(h) = self.perintah_orang(nama, &v) {
            return h;
        }
        let x = &self.indeks;
        let mut ubah = true;
        let h = match nama {
            "keadaan" => {
                ubah = false;
                self.keadaan_json(v.get("lembar").and_then(Value::as_u64).unwrap_or(0) as usize)
            }
            "pindai" => {
                ubah = false;
                self.pindai_nanti();
                Value::Null
            }
            "sumber_tambah" => {
                ubah = false;
                self.tambah_sumber(&isi::<Alamat>(v)?.alamat)?
            }
            "sumber_lepas" => {
                let a = isi::<Alamat>(v)?.alamat;
                let mut s = self.sumber();
                s.retain(|s| s.alamat != a);
                self.simpan_sumber(s)?;
                self.pindai_nanti();
                Value::Null
            }
            "favorit" => {
                let b: Banyak = isi(v)?;
                x.set_favorite(b.ids, b.ya)?;
                Value::Null
            }
            "arsip" => {
                let b: Banyak = isi(v)?;
                x.set_archived(b.ids, b.ya)?;
                Value::Null
            }
            "kunci" => {
                let b: Banyak = isi(v)?;
                x.set_locked(b.ids, b.ya)?;
                Value::Null
            }
            // Hanya tanda di indeks. File aslinya tetap di foldernya.
            "buang" => {
                let b: Banyak = isi(v)?;
                x.set_trashed(&b.ids, b.ya)?;
                Value::Null
            }
            "hapus" => self.hapus(&isi::<Banyak>(v)?.ids)?,
            "keterangan" => {
                let s: SatuTeks = isi(v)?;
                x.set_caption(s.id, s.teks)?;
                Value::Null
            }
            "tanggal" => {
                #[derive(Deserialize)]
                struct T {
                    ids: Vec<i64>,
                    waktu: Vec<i64>,
                }
                let t: T = isi(v)?;
                x.set_taken(t.ids, t.waktu)?;
                Value::Null
            }
            "lokasi" => {
                let s: Vec<(i64, Option<f64>, Option<f64>)> = isi(v)?;
                x.set_spots(s.into_iter().map(|(id, lat, lon)| Spot { id, lat, lon }).collect())?;
                Value::Null
            }
            "cari_tempat" => {
                ubah = false;
                let q = v.get("q").and_then(Value::as_str).unwrap_or_default().to_string();
                x.find_places(q, 12).into_iter().map(|p| json!({"n": p.name, "d": p.region, "g": p.country, "lat": p.lat, "lng": p.lon})).collect()
            }
            "folder_sembunyi" => {
                #[derive(Deserialize)]
                struct F {
                    id: String,
                    ya: bool,
                }
                let f: F = isi(v)?;
                x.set_folder_hidden(f.id.parse().map_err(|_| Galat("Folder tidak dikenali.".into()))?, f.ya)?;
                Value::Null
            }
            "album_buat" => {
                let a: Album = isi(v)?;
                let t = a.dibuat.unwrap_or_else(kini);
                let id = match a.aturan {
                    Some(r) => x.create_smart_album(a.nama, r.into(), t)?,
                    None => x.create_album(a.nama, t)?,
                };
                x.add_to_album(id, a.ids, t)?;
                if let Some(s) = a.sampul {
                    x.set_album_cover(id, s)?;
                }
                json!(id)
            }
            "album_ubah" => {
                let a: Album = isi(v)?;
                match a.aturan {
                    Some(r) => x.set_album_rule(a.id, a.nama, r.into())?,
                    None => x.rename_album(a.id, a.nama)?,
                }
                Value::Null
            }
            // Hanya albumnya. Foto di dalamnya tetap ada.
            "album_hapus" => {
                x.delete_album(isi::<Satu>(v)?.id)?;
                Value::Null
            }
            "album_isi" => {
                let id = isi::<Satu>(v.clone())?.id;
                let b: Banyak = isi(v)?;
                if b.ya {
                    x.add_to_album(id, b.ids, kini())?;
                } else {
                    x.remove_from_album(id, b.ids)?;
                }
                Value::Null
            }
            "album_sampul" => {
                let id = isi::<Satu>(v.clone())?.id;
                x.set_album_cover(id, isi::<Banyak>(v)?.ids.first().copied().unwrap_or(0))?;
                Value::Null
            }
            "foto" => {
                ubah = false;
                let id = isi::<Satu>(v)?.id;
                self.rincian(x.photo(id)?.ok_or("Foto ini sudah tidak tercatat.")?)?
            }
            "nama" => {
                ubah = false;
                x.labels()?.into_iter().map(|(id, n, k)| json!([id, n, k])).collect()
            }
            "mirip" => {
                ubah = false;
                json!(x.similar()?)
            }
            "perjalanan" => {
                ubah = false;
                x.trips()?.into_iter().map(|t| json!({"n": t.name, "dari": t.from, "sampai": t.to, "jml": t.count, "sampul": t.cover, "lat": t.lat, "lng": t.lon})).collect()
            }
            "setelan" => {
                ubah = false;
                x.set_setting("layar_komputer".into(), v.to_string())?;
                Value::Null
            }
            "salin" => {
                ubah = false;
                let s: Salin = isi(v)?;
                self.salin(&s.ids, Path::new(&s.tujuan), &s.ukuran, s.tanpa_lokasi)?
            }
            "jalur" => {
                ubah = false;
                x.located(&isi::<Banyak>(v)?.ids)?.iter().filter(|l| !dari_nas(l)).map(|l| alamat(l).to_string_lossy().into_owned()).collect()
            }
            _ => return Err(Galat(format!("Perintah {nama} tidak ada."))),
        };
        if ubah {
            self.berubah();
            // Ditunggu sebentar, supaya beberapa perubahan beruntun dikirim sekaligus.
            self.nas.bangunkan(std::time::Duration::from_secs(3));
        }
        Ok(h)
    }

    pub(crate) fn keadaan_json(&self, sejak: usize) -> Value {
        let k = &self.keadaan;
        let (ke, lembar) = {
            let s = kunci(&self.lembaran);
            (s.ke, s.berubah.iter().filter(|(_, k)| **k > sejak).map(|(n, k)| [*n, *k as i64]).collect::<Vec<_>>())
        };
        json!({
            "versi": k.versi.load(Relaxed), "memindai": k.memindai.load(Relaxed), "ditemukan": k.ditemukan.load(Relaxed),
            "dibaca": k.dibaca.load(Relaxed), "perlu": k.perlu_dibaca.load(Relaxed),
            "gambar": [k.gambar_selesai.load(Relaxed), k.gambar_semua.load(Relaxed)],
            "terakhir": k.terakhir.load(Relaxed), "lembar_ke": ke, "lembar": lembar, "nas": self.nas_json(), "orang": self.orang.json(self.wajah_nyala()),
        })
    }

    /// Kepala JSON berisi folder, tempat, dan album, disusul kolom semua foto. Bentuk kolomnya ada di `everything`.
    pub(crate) fn semua(&self) -> Hasil<Vec<u8>> {
        // Dibaca paling awal, supaya perubahan di tengah jalan memicu muat ulang.
        let versi = self.keadaan.versi.load(Relaxed);
        let x = &self.indeks;
        let folder = x.folders()?;
        let id: Vec<i64> = folder.iter().map(|f| f.bucket_id).collect();
        let kolom = x.everything(&id)?;
        let kepala = json!({
            "versi": versi,
            "lembar": LEMBAR * LEMBAR,
            // Nomor folder terlalu besar untuk angka JavaScript.
            "folder": folder.iter().map(|f| json!({"id": f.bucket_id.to_string(), "n": f.name, "jalur": f.path, "sembunyi": f.hidden})).collect::<Vec<_>>(),
            "tempat": x.place_names()?.into_iter().map(|p| json!({"id": p.id, "n": p.name, "d": p.region, "g": p.country, "e": p.country_en})).collect::<Vec<_>>(),
            "album": x.album_contents()?.into_iter().map(|a| json!({
                "id": a.id, "n": a.name, "s": a.cover, "ids": if a.rule.is_none() { json!(a.photos) } else { Value::Null },
                "aturan": a.rule.map(|r| json!({"tempat": r.places, "tahun": r.years, "jenis": r.kinds, "orang": r.people, "salah_satu": r.any_person})),
            })).collect::<Vec<_>>(),
            "kenangan": x.memories(hari_ini())?.into_iter().map(|m| json!({"n": m.title, "w": m.label, "dari": m.from, "sampai": m.to, "sampul": m.cover})).collect::<Vec<_>>(),
            "sumber": self.sumber().iter().map(|s| {
                let p = Path::new(&s.alamat);
                json!({"alamat": s.alamat, "ada": p.is_dir(), "baca": di_jaringan(p)})
            }).collect::<Vec<_>>(),
            "nas": self.nas_json(),
            "setelan": x.setting("layar_komputer".into())?.and_then(|s| serde_json::from_str::<Value>(&s).ok()),
        })
        .to_string();
        let mut b = Vec::with_capacity(8 + kepala.len() + kolom.len());
        b.extend((kepala.len() as u32).to_le_bytes());
        b.extend(kepala.as_bytes());
        b.extend(kolom);
        Ok(b)
    }

    fn rincian(&self, p: Photo) -> Hasil<Value> {
        let utuh = format!("{}{}", p.path, p.name);
        let a = Path::new(&utuh);
        let jauh = p.path.starts_with(AWALAN);
        // Untuk foto di komputer ini, letak salinannya di NAS kalau ada.
        let di_nas = if jauh { Some(utuh[AWALAN.len()..].trim_start_matches("new/").to_string()) } else { self.indeks.known_path(p.id)? };
        Ok(json!({
            "id": p.id, "nama": p.name, "jalur": p.path, "folder": p.folder, "mime": p.mime, "besar": p.size, "waktu": p.taken_local,
            "keterangan": p.caption, "kamera": p.camera, "lensa": p.lens, "iso": p.iso, "f": p.f_number, "s": p.exposure, "mm": p.focal_mm,
            "ada": jauh || a.exists(), "baca": jauh || di_jaringan(a), "nas": jauh, "di_nas": di_nas,
        }))
    }

    fn tambah_sumber(self: &Arc<Self>, a: &str) -> Hasil<Value> {
        let p = std::fs::canonicalize(a).map_err(|_| Galat("Folder itu tidak ditemukan.".into()))?;
        // Windows menulis alamat kanonik sebagai `\\?\C:\...`, yang tidak dikenali Explorer.
        let teks = p.to_string_lossy().into_owned();
        let teks = teks.strip_prefix(r"\\?\UNC\").map(|t| format!(r"\\{t}")).unwrap_or_else(|| teks.strip_prefix(r"\\?\").unwrap_or(&teks).to_string());
        let p = Path::new(&teks);
        if !p.is_dir() {
            return Err("Pilih foldernya, bukan fotonya.".into());
        }
        let mut s = self.sumber();
        if let Some(l) = s.iter().find(|s| p.starts_with(&s.alamat)) {
            return Err(Galat(format!("Folder ini sudah tercakup di {}.", l.alamat)));
        }
        // Folder yang lebih luas menggantikan anak-anaknya.
        s.retain(|s| !Path::new(&s.alamat).starts_with(p));
        s.push(Sumber { alamat: teks.clone() });
        self.simpan_sumber(s)?;
        self.berubah();
        self.pindai_nanti();
        Ok(json!(teks))
    }

    /// Memindahkan file ke Tong Sampah komputer, dan foto NAS ke tempat sampah Potretku di NAS. Disk jaringan
    /// tidak punya tong sampah, jadi ditolak.
    fn hapus(&self, ids: &[i64]) -> Hasil<Value> {
        let l = self.indeks.located(ids)?;
        if l.iter().any(|l| !l.trashed) {
            return Err("Hanya foto yang sudah ada di Sampah yang bisa dihapus.".into());
        }
        let (jauh, l): (Vec<Located>, Vec<Located>) = l.into_iter().partition(dari_nas);
        let (tetap, boleh): (Vec<Located>, Vec<Located>) = l.into_iter().partition(|l| di_jaringan(Path::new(&l.path)));
        let mut gagal = 0;
        let mut hilang = std::collections::HashSet::new();
        for l in &boleh {
            let p = alamat(l);
            if (!p.exists() && p.parent().is_some_and(Path::exists)) || buang_ke_sistem(&p).is_ok() {
                hilang.insert(l.media_id);
            } else {
                gagal += 1;
            }
        }
        let lokal = hilang.len();
        let (mut di_nas, mut alasan) = (0, vec![]);
        if !jauh.is_empty() {
            match self.nas.buang(&jauh) {
                Ok((h, a)) => {
                    di_nas = h.len();
                    alasan = a;
                    hilang.extend(h);
                }
                Err(e) => alasan = vec![e.0; jauh.len()],
            }
        }
        let tolak = alasan.len();
        alasan.sort();
        alasan.dedup();
        if !hilang.is_empty() {
            let sisa = self.indeks.located_under("")?.into_iter().map(|l| l.media_id).filter(|m| !hilang.contains(m)).collect();
            self.indeks.retain(sisa)?;
        }
        Ok(json!({ "hilang": lokal, "gagal": gagal, "baca": tetap.len(), "nas": di_nas, "tolak": tolak, "alasan": alasan }))
    }
}

fn buang_ke_sistem(p: &Path) -> Result<(), trash::Error> {
    #[allow(unused_mut)]
    let mut t = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // Cara lainnya lewat Finder, yang meminta izin mengendalikan aplikasi lain.
        t.set_delete_method(DeleteMethod::NsFileManager);
    }
    t.delete(p)
}
