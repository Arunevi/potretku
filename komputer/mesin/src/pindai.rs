//! Mencari foto di folder yang dipilih. File hanya dibaca, tidak pernah diubah.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Seek};
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

use chrono::{Local, Offset, TimeZone};
use potretku_core::{Located, MediaItem, Meta, MetaRow, read_meta_from, taken_from_name};
use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::{Hasil, Mesin, Sumber, video};

/// Folder yang isinya bukan foto pengguna.
fn dilewati(nama: &str) -> bool {
    let n = nama.to_lowercase();
    n.starts_with('.')
        || matches!(
            n.as_str(),
            "@eadir"
                | "#recycle"
                | "#snapshot"
                | "$recycle.bin"
                | "system volume information"
                | "node_modules"
                | "__macosx"
        )
        || [
            ".photoslibrary",
            ".photolibrary",
            ".aplibrary",
            ".app",
            ".lrdata",
            ".migratedphotolibrary",
        ]
        .iter()
        .any(|a| n.ends_with(a))
}

pub fn jenis(nama: &str) -> Option<&'static str> {
    if nama.starts_with('.') {
        return None;
    }
    Some(match nama.rsplit_once('.')?.1.to_lowercase().as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "heic" | "heif" => "image/heic",
        "avif" => "image/avif",
        "dng" | "cr2" | "cr3" | "nef" | "arw" | "orf" | "rw2" | "raf" => "image/x-raw",
        "mp4" | "m4v" => "video/mp4",
        "mov" | "qt" => "video/quicktime",
        "3gp" | "3g2" => "video/3gpp",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "mts" | "m2ts" => "video/mp2t",
        _ => return None,
    })
}

/// Nomor tetap untuk satu alamat file atau folder.
pub fn nomor(alamat: &str) -> i64 {
    i64::from_be_bytes(Sha256::digest(alamat.as_bytes())[..8].try_into().unwrap()) & (i64::MAX >> 1)
}

pub struct Temuan {
    pub folder: PathBuf,
    pub nama: String,
    pub mime: &'static str,
    pub besar: i64,
    /// Detik Unix saat isinya terakhir diubah.
    pub diubah: i64,
}

/// Semua foto dan video di bawah `akar`. Mengembalikan juga folder yang gagal dibuka.
pub fn telusuri(akar: &Path, tiap: &mut dyn FnMut(Temuan)) -> Vec<PathBuf> {
    let (mut antre, mut gagal) = (vec![akar.to_path_buf()], vec![]);
    while let Some(d) = antre.pop() {
        let Ok(isi) = std::fs::read_dir(&d) else {
            gagal.push(d);
            continue;
        };
        for e in isi.flatten() {
            let Ok(nama) = e.file_name().into_string() else {
                continue;
            };
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                if !dilewati(&nama) {
                    antre.push(e.path());
                }
            } else if t.is_file()
                && let Some(mime) = jenis(&nama)
                && let Ok(m) = e.metadata()
                && m.len() > 0
            {
                let diubah = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs() as i64);
                tiap(Temuan {
                    folder: d.clone(),
                    nama,
                    mime,
                    besar: m.len() as i64,
                    diubah,
                });
            }
        }
    }
    gagal
}

/// Detik Unix menjadi jam dinding di komputer ini.
pub fn lokal(unix: i64) -> i64 {
    unix + i64::from(
        Local
            .timestamp_opt(unix, 0)
            .single()
            .map_or(0, |t| t.offset().fix().local_minus_utc()),
    )
}

/// `2022/12` lebih jelas daripada `12`, jadi folder yang namanya hanya angka membawa nama induknya.
fn nama_folder(akar: &Path, folder: &Path) -> String {
    let nama = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let n = nama(folder).unwrap_or_else(|| folder.to_string_lossy().into_owned());
    if folder != akar
        && n.chars().all(|c| c.is_ascii_digit() || c == '-')
        && let Some(i) = folder
            .parent()
            .filter(|p| p.starts_with(akar))
            .and_then(nama)
    {
        return format!("{i}/{n}");
    }
    n
}

pub fn dengan_garis(p: &Path) -> String {
    let mut s = p.to_string_lossy().into_owned();
    if !s.ends_with(MAIN_SEPARATOR) {
        s.push(MAIN_SEPARATOR);
    }
    s
}

struct Dibaca {
    item: MediaItem,
    meta: Meta,
    ok: bool,
}

/// Membuka kepala file: ukuran, tanggal, lokasi, dan kamera.
fn baca(akar: &Path, t: Temuan, media: i64, dibuang: bool) -> Dibaca {
    let alamat = t.folder.join(&t.nama);
    let (mut w, mut h, mut lama) = (0, 0, 0);
    let mut waktu = None;
    let mut meta = Meta::default();
    let mut ok = false;
    if let Ok(f) = File::open(&alamat) {
        ok = true;
        let mut r = BufReader::with_capacity(32 * 1024, f);
        if t.mime.starts_with("video/") {
            let i = video::baca(&mut r);
            (w, h, lama) = (i.lebar, i.tinggi, i.lama_ms);
            waktu = i.dibuat_lokal.or(i.dibuat.map(lokal));
            meta = read_meta_from(&mut r, t.mime);
        } else {
            meta = read_meta_from(&mut r, t.mime);
            waktu = meta.taken_local.filter(|t| *t > 0);
            if t.mime != "image/x-raw" {
                (w, h) = potretku_gambar::ukuran(&alamat).unwrap_or_default();
            }
            // Ukuran HEIC sudah memperhitungkan putarannya sendiri.
            if t.mime != "image/heic" && r.rewind().is_ok() && miring(&mut r) {
                (w, h) = (h, w);
            }
        }
    }
    let waktu = match waktu {
        Some(w) => Some(w),
        None if taken_from_name(&t.nama).is_some() => None,
        None => Some(lokal(t.diubah)),
    };
    let path = dengan_garis(&t.folder);
    let item = MediaItem {
        media_id: media,
        bucket_id: nomor(&path),
        bucket: nama_folder(akar, &t.folder),
        name: t.nama,
        path,
        mime: t.mime.into(),
        size: t.besar,
        width: w.min(1 << 20) as i32,
        height: h.min(1 << 20) as i32,
        duration_ms: lama,
        taken_local: waktu,
        modified_local: t.diubah,
        trashed: dibuang,
        expires: 0,
    };
    Dibaca { item, meta, ok }
}

fn miring<R: std::io::BufRead + Seek>(r: &mut R) -> bool {
    let mut p = exif::Reader::new();
    p.continue_on_error(true);
    let e = match p.read_from_container(r) {
        Ok(e) => e,
        Err(exif::Error::PartialResult(p)) => p.into_inner().0,
        Err(_) => return false,
    };
    e.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .is_some_and(|o| (5..=8).contains(&o))
}

impl Mesin {
    /// Mencocokkan indeks dengan isi semua folder. Folder yang sedang tidak tersambung dibiarkan seperti terakhir.
    pub fn pindai(&self) -> Hasil<()> {
        let Ok(_satu) = self.sedang_pindai.try_lock() else {
            self.pindai_lagi.store(true, Relaxed);
            return Ok(());
        };
        loop {
            self.pindai_lagi.store(false, Relaxed);
            self.keadaan.memindai.store(true, Relaxed);
            let h = self.pindai_sekali();
            self.keadaan.memindai.store(false, Relaxed);
            h?;
            if !self.pindai_lagi.load(Relaxed) || self.berhenti.load(Relaxed) {
                return Ok(());
            }
        }
    }

    fn pindai_sekali(&self) -> Hasil<()> {
        let sumber: Vec<Sumber> = self.sumber();
        let mut ada: HashSet<i64> = HashSet::new();
        self.keadaan.ditemukan.store(0, Relaxed);
        self.keadaan.dibaca.store(0, Relaxed);
        self.keadaan.perlu_dibaca.store(0, Relaxed);
        for s in &sumber {
            let akar = PathBuf::from(&s.alamat);
            let lama: HashMap<i64, Located> = self
                .indeks
                .located_under(&dengan_garis(&akar))?
                .into_iter()
                .map(|l| (l.media_id, l))
                .collect();
            if std::fs::read_dir(&akar).is_err() {
                ada.extend(lama.keys());
                continue;
            }
            let mut baru: Vec<(Temuan, i64, bool)> = vec![];
            let gagal = telusuri(&akar, &mut |t| {
                self.keadaan.ditemukan.fetch_add(1, Relaxed);
                let id = nomor(&format!("{}{}", dengan_garis(&t.folder), t.nama));
                if !ada.insert(id) {
                    return;
                }
                let kenal = lama.get(&id);
                if kenal.is_none_or(|k| (k.modified, k.size) != (t.diubah, t.besar)) {
                    baru.push((t, id, kenal.is_some_and(|k| k.trashed)));
                }
            });
            // Folder yang tidak bisa dibuka bukan berarti fotonya sudah tidak ada.
            for g in gagal {
                let g = dengan_garis(&g);
                ada.extend(
                    lama.iter()
                        .filter(|(_, l)| l.path.starts_with(&g))
                        .map(|(id, _)| *id),
                );
            }
            self.keadaan.perlu_dibaca.fetch_add(baru.len(), Relaxed);
            // Yang terbaru dibaca lebih dulu, supaya layar cepat terisi.
            baru.sort_by_key(|b| std::cmp::Reverse(b.0.diubah));
            let mut sisa = baru.into_iter();
            loop {
                let kelompok: Vec<_> = sisa.by_ref().take(256).collect();
                if kelompok.is_empty() || self.berhenti.load(Relaxed) {
                    break;
                }
                let n = kelompok.len();
                let hasil: Vec<Dibaca> = self.pekerja.install(|| {
                    kelompok
                        .into_par_iter()
                        .map(|(t, id, b)| baca(&akar, t, id, b))
                        .collect()
                });
                let media: Vec<i64> = hasil.iter().map(|h| h.item.media_id).collect();
                let (item, meta): (Vec<_>, Vec<_>) =
                    hasil.into_iter().map(|h| (h.item, (h.meta, h.ok))).unzip();
                self.indeks.upsert(item)?;
                let id = self.indeks.ids_of(&media)?;
                self.indeks.store_meta(
                    id.into_iter()
                        .zip(meta)
                        .filter_map(|(id, (meta, ok))| Some(MetaRow { id: id?, meta, ok }))
                        .collect(),
                )?;
                self.keadaan.dibaca.fetch_add(n, Relaxed);
                self.berubah();
            }
            if self.berhenti.load(Relaxed) {
                return Ok(());
            }
        }
        if self.indeks.retain(ada.iter().copied().collect())? > 0 {
            self.berubah();
        }
        self.keadaan
            .terakhir
            .store(chrono::Utc::now().timestamp(), Relaxed);
        self.simpanan.rapikan(&ada)?;
        self.bangunkan();
        Ok(())
    }
}

/// Disk jaringan, misalnya NAS yang dibuka lewat Finder atau Explorer.
#[cfg(target_os = "macos")]
pub fn di_jaringan(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        libc::statfs(c.as_ptr(), &mut s) == 0 && s.f_flags & libc::MNT_LOCAL as u32 == 0
    }
}

#[cfg(windows)]
pub fn di_jaringan(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::HSTRING};
    match p.components().next() {
        Some(Component::Prefix(x)) => match x.kind() {
            Prefix::UNC(..) | Prefix::VerbatimUNC(..) => true,
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => unsafe {
                GetDriveTypeW(&HSTRING::from(format!("{}:\\", d as char))) == 4
            },
            _ => false,
        },
        _ => false,
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn di_jaringan(p: &Path) -> bool {
    // Di Linux hanya untuk menguji sisi yang tidak boleh menulis.
    p.join(".potretku-jaringan").exists()
}
