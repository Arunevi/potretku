//! Semua yang menyentuh file foto. Tidak ada satu pun yang menimpa atau menghapus file milik pengguna.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::fd::AsFd;
use std::path::Path;
use std::time::{Duration, SystemTime};

use potretku_core::dates;
use sha2::{Digest, Sha256};

/// Folder kerja di dalam folder tujuan, supaya memindahkan file yang selesai tidak menyalinnya lagi.
pub const WORK: &str = ".potretku";

pub fn mime_of(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "jpg" | "jpeg" | "jpe" => "image/jpeg",
        "png" => "image/png",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "dng" => "image/x-adobe-dng",
        "cr2" => "image/x-canon-cr2",
        "nef" => "image/x-nikon-nef",
        "arw" => "image/x-sony-arw",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "3gp" => "video/3gpp",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "mts" | "m2ts" => "video/mp2t",
        "mpg" | "mpeg" => "video/mpeg",
        "wmv" => "video/x-ms-wmv",
        _ => return None,
    })
}

/// Folder dan file milik Synology atau tersembunyi: `@eaDir`, `#recycle`, `.potretku`.
pub fn skipped(name: &str) -> bool {
    name.starts_with(['.', '@', '#'])
}

/// Nama yang aman dipakai di NAS, Mac, dan Windows. Nama biasa tidak berubah.
pub fn safe_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s
        .trim_matches(|c: char| c.is_whitespace())
        .trim_start_matches(['.', '@', '#'])
        .trim_end_matches('.')
        .to_string();
    let (stem, ext) = split_name(&s);
    // Batas nama file Linux 255 byte. Disisakan tempat untuk akhiran seperti " (12)".
    let mut cut = stem.len().min(200_usize.saturating_sub(ext.len()));
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    let (stem, ext) = (
        stem[..cut].to_string(),
        if ext.len() > 20 {
            String::new()
        } else {
            ext.to_string()
        },
    );
    if stem.is_empty() {
        format!("foto{ext}")
    } else {
        stem + &ext
    }
}

/// `IMG_1.jpg` menjadi `IMG_1` dan `.jpg`.
fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// Nama ke-`n` untuk file yang bentrok: `IMG_1.jpg`, `IMG_1 (2).jpg`, `IMG_1 (3).jpg`.
pub fn numbered(name: &str, n: u32) -> String {
    if n < 2 {
        return name.to_string();
    }
    let (stem, ext) = split_name(name);
    format!("{stem} ({n}){ext}")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Layout {
    Year,
    Month,
    Day,
}

impl Layout {
    pub fn folder(self, taken_local: i64) -> String {
        let (y, m, d) = dates::civil_from_days(taken_local.div_euclid(86_400));
        match self {
            Layout::Year => format!("{y:04}"),
            Layout::Month => format!("{y:04}/{m:02}"),
            Layout::Day => format!("{y:04}/{m:02}/{d:02}"),
        }
    }
}

/// Tanda tangan sebuah file di disk. Kalau berubah, SHA-256 yang tersimpan tidak berlaku lagi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stamp {
    pub size: u64,
    pub mtime_ns: i64,
}

impl Stamp {
    pub fn of(m: &fs::Metadata) -> Self {
        let t = m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let ns = match t.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(d) => d.as_nanos() as i64,
            Err(e) => -(e.duration().as_nanos() as i64),
        };
        Stamp {
            size: m.len(),
            mtime_ns: ns,
        }
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let m = fs::symlink_metadata(path)?;
        if m.is_file() {
            Ok(Self::of(&m))
        } else {
            Err(io::ErrorKind::InvalidInput.into())
        }
    }
}

/// Menghitung SHA-256 dari isi yang benar-benar ada di disk, bukan dari sisa di memori.
/// `pause` dipanggil tiap beberapa MB, supaya pekerjaan latar bisa mengalah.
pub fn hash(path: &Path, mut pause: impl FnMut()) -> io::Result<[u8; 32]> {
    use rustix::fs::{Advice, fadvise};
    let mut f = File::open(path)?;
    let _ = fadvise(f.as_fd(), 0, None, Advice::DontNeed);
    let _ = fadvise(f.as_fd(), 0, None, Advice::Sequential);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        h.update(&buf[..n]);
        done += n as u64;
        if done.is_multiple_of(8 << 20) {
            // Foto yang baru dibaca tidak perlu memenuhi memori NAS.
            let _ = fadvise(f.as_fd(), 0, None, Advice::DontNeed);
            pause();
        }
    }
    let _ = fadvise(f.as_fd(), 0, None, Advice::DontNeed);
    Ok(h.finalize().into())
}

/// Memindahkan `from` ke `to` tanpa pernah menimpa. `AlreadyExists` kalau nama itu sudah dipakai.
pub fn place(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Sistem file yang tidak kenal perintah itu. Tautan keras juga menolak nama yang sudah ada.
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            fs::hard_link(from, to)?;
            fs::remove_file(from)
        }
        Err(e) => Err(e.into()),
    }
}

pub fn set_modified(path: &Path, unix: i64) -> io::Result<()> {
    let t = if unix >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_secs(unix as u64)
    } else {
        SystemTime::UNIX_EPOCH
    };
    File::options().write(true).open(path)?.set_modified(t)
}

pub fn sync_dir(path: &Path) {
    if let Ok(d) = File::open(path) {
        let _ = d.sync_all();
    }
}

/// Ruang bebas dan ruang total, dalam byte.
pub fn space(path: &Path) -> io::Result<(u64, u64)> {
    let s = rustix::fs::statvfs(path)?;
    Ok((s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
}

pub fn is_full(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<[u8; 32]> {
    if !potretku_sync::wire::is_sha256(s) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nama_yang_aman() {
        assert_eq!(
            safe_name("IMG_20261225_080000.jpg"),
            "IMG_20261225_080000.jpg"
        );
        assert_eq!(safe_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(safe_name(".trashed-1-a.jpg"), "trashed-1-a.jpg");
        assert_eq!(safe_name("a/b\\c:d.jpg"), "a_b_c_d.jpg");
        assert_eq!(safe_name("  "), "foto");
        assert_eq!(safe_name("@eaDir"), "eaDir");
        let long = safe_name(&format!("{}.jpg", "é".repeat(300)));
        assert!(long.len() <= 204 && long.ends_with(".jpg"));
        assert_eq!(numbered("IMG_1.jpg", 1), "IMG_1.jpg");
        assert_eq!(numbered("IMG_1.jpg", 2), "IMG_1 (2).jpg");
        assert_eq!(numbered("tanpa", 3), "tanpa (3)");
    }

    #[test]
    fn susunan_folder() {
        let t = dates::days_from_civil(2026, 2, 3) * 86_400 + 5;
        assert_eq!(Layout::Year.folder(t), "2026");
        assert_eq!(Layout::Month.folder(t), "2026/02");
        assert_eq!(Layout::Day.folder(t), "2026/02/03");
    }

    #[test]
    fn memindahkan_tidak_pernah_menimpa() {
        let d = std::env::temp_dir().join(format!("potretku-place-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("lama"), "lama").unwrap();
        fs::write(d.join("baru"), "baru").unwrap();
        assert_eq!(
            place(&d.join("baru"), &d.join("lama")).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(d.join("lama")).unwrap(), b"lama");
        assert_eq!(fs::read(d.join("baru")).unwrap(), b"baru");
        place(&d.join("baru"), &d.join("lain")).unwrap();
        assert!(!d.join("baru").exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
