//! Pengaturan dari variabel lingkungan, lihat `docs/pasang-di-synology.md`.

use std::path::{Path, PathBuf};

use crate::files::Layout;

#[derive(Debug, Clone)]
pub struct Config {
    /// Tempat foto baru disimpan.
    pub target: PathBuf,
    /// Indeks, daftar perangkat, dan gambar kecil.
    pub data: PathBuf,
    /// Folder foto lama yang hanya dibaca, dengan namanya.
    pub old: Vec<(String, PathBuf)>,
    pub name: String,
    /// Alamat https layanan ini di tailnet, untuk kode QR.
    pub address: Option<String>,
    pub layout: Layout,
    /// Ruang yang selalu disisakan di disk, byte.
    pub reserve: u64,
    pub port: u16,
    /// Lama foto disimpan di tempat sampah, hari. 0 berarti tidak pernah dihapus sendiri.
    pub trash_days: u32,
}

fn var(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let old = PathBuf::from(var("POTRETKU_LAMA").unwrap_or("/lama".into()));
        let layout = match var("POTRETKU_SUSUNAN").as_deref() {
            None | Some("bulan") => Layout::Month,
            Some("tahun") => Layout::Year,
            Some("hari") => Layout::Day,
            Some(x) => return Err(format!("POTRETKU_SUSUNAN harus tahun, bulan, atau hari, bukan {x:?}")),
        };
        let number = |key: &str, or: u64| match var(key) {
            None => Ok(or),
            Some(v) => v.parse::<u64>().map_err(|_| format!("{key} harus angka, bukan {v:?}")),
        };
        let address = var("POTRETKU_ALAMAT").map(|a| a.trim_end_matches('/').to_string());
        if let Some(a) = &address
            && !a.starts_with("https://")
        {
            return Err(format!("POTRETKU_ALAMAT harus diawali https://, bukan {a:?}"));
        }
        Ok(Config {
            target: var("POTRETKU_TUJUAN").unwrap_or("/tujuan".into()).into(),
            data: var("POTRETKU_DATA").unwrap_or("/data".into()).into(),
            old: old_roots(&old),
            name: var("POTRETKU_NAMA").unwrap_or("NAS".into()),
            address,
            layout,
            reserve: number("POTRETKU_SISA_GB", 20)? << 30,
            port: u16::try_from(number("POTRETKU_PORT", 8470)?).map_err(|_| "POTRETKU_PORT terlalu besar")?,
            trash_days: u32::try_from(number("POTRETKU_SAMPAH_HARI", 30)?).map_err(|_| "POTRETKU_SAMPAH_HARI terlalu besar")?,
        })
    }
}

/// Setiap folder langsung di dalam `/lama` adalah satu sumber foto lama.
fn old_roots(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| !crate::files::skipped(n) && n != "new")
        .collect();
    v.sort();
    v
}
