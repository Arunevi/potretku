//! Linux hanya dipakai untuk pengembangan. Video dibaca lewat ffmpeg kalau ada.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::{Batas, Gambar, Hasil, Terbuka};

pub const UTAMA: bool = false;

pub fn foto(_: &Path, _: Batas) -> Hasil<Terbuka> {
    Err("jenis foto ini belum bisa dibaca di sistem ini".into())
}

pub fn video(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    let k = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-c:v",
            "mjpeg",
            "-q:v",
            "2",
            "-",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let g = Gambar::dari_jpeg(&k.stdout)?;
    let (w, h) = batas.pas(g.lebar, g.tinggi);
    Ok(Terbuka::baru(g.ubah_ukuran(w, h)?, g.lebar, g.tinggi))
}
