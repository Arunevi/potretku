//! Bentuk data di `docs/aturan-nas.md`. Satu-satunya tempat bentuk ini ditulis.

use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 1;
/// Penanda bahwa yang menjawab memang layanan Potretku.
pub const SERVICE: &str = "potretku";
/// Paling banyak foto dalam satu `photos/check`.
pub const CHECK_MAX: usize = 500;
pub const PHOTOS_MAX: u32 = 2_000;
pub const CHANGES_MAX: usize = 1_000;
/// Potongan kiriman terbesar yang diterima NAS.
pub const CHUNK: u32 = 8 << 20;
pub const THUMB_MAX: usize = 4 << 20;
/// Paling banyak foto dalam satu permintaan ke tempat sampah.
pub const TRASH_MAX: usize = 500;

pub mod code {
    pub const BAD_REQUEST: &str = "bad_request";
    pub const UNPAIRED: &str = "unpaired";
    pub const WRONG_CODE: &str = "wrong_code";
    pub const NOT_FOUND: &str = "not_found";
    pub const OFFSET: &str = "offset";
    pub const MISMATCH: &str = "mismatch";
    pub const SLOW_DOWN: &str = "slow_down";
    pub const LISTING: &str = "listing";
    pub const READ_ONLY: &str = "read_only";
    pub const FULL: &str = "full";
    pub const INTERNAL: &str = "internal";
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: String,
    pub message: String,
    /// Hanya ada pada `offset`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    /// Selalu [`SERVICE`].
    pub service: String,
    pub protocol: u32,
    pub version: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Phone,
    Computer,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRequest {
    pub code: String,
    /// Nama yang tampil di daftar perangkat, misalnya "Poco F6".
    pub device: String,
    pub kind: DeviceKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paired {
    pub device_id: i64,
    /// Rahasia. Hanya dikirim sekali ini.
    pub key: String,
    /// Nama NAS.
    pub name: String,
    pub owner: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairCode {
    pub code: String,
    /// Sisa umur kode, detik.
    pub expires_in: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub kind: DeviceKind,
    pub owner: i64,
    pub added: i64,
    pub seen: i64,
    /// Perangkat yang sedang bertanya.
    pub this: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Devices {
    pub devices: Vec<Device>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileKey {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckRequest {
    pub files: Vec<FileKey>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Present {
    pub sha256: String,
    pub path: String,
}

/// Hanya yang ada di NAS. Yang tidak disebut berarti belum ada.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckReply {
    pub present: Vec<Present>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UploadStart {
    pub sha256: String,
    pub size: u64,
    pub name: String,
    pub mime: String,
    /// Detik lokal. Menentukan folder tahun dan bulan.
    pub taken: i64,
    /// Detik Unix. Dipasang sebagai waktu ubah file di NAS.
    pub modified: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Nama folder di perangkat asalnya, misalnya "Camera".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UploadState {
    /// Kirim lanjutannya mulai dari `offset`.
    Partial { offset: u64, chunk: u32 },
    /// Semua sudah diterima, sedang dibaca ulang dari disk.
    Checking,
    /// Aman di NAS. `path` dihitung dari folder tujuan atau folder lamanya.
    Stored { path: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Offset {
    pub offset: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scan {
    /// Daftar file sudah lengkap. Selama belum, `check` menjawab `listing`.
    pub listed: bool,
    /// File yang SHA-256-nya sudah dihitung, dari `files`.
    pub hashed: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Status {
    pub name: String,
    pub version: String,
    /// Berganti kalau data NAS dibuat ulang. Setelah itu `after` yang lama tidak berlaku.
    pub library: String,
    /// Foto berbeda yang dikenal, dan jumlah byte-nya.
    pub photos: u64,
    pub bytes: u64,
    /// Ruang di disk folder tujuan.
    pub free: u64,
    pub total: u64,
    /// Ruang yang sengaja disisakan. Kiriman ditolak kalau `free` akan turun di bawah ini.
    pub reserve: u64,
    pub writable: bool,
    pub scan: Scan,
    /// Kiriman terakhir yang selesai, detik Unix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_stored: Option<i64>,
    /// Contoh susunan folder tujuan, misalnya "2026/12".
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NasFile {
    /// `new` untuk folder tujuan, selain itu nama folder lamanya.
    pub root: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NasPhoto {
    pub seq: i64,
    pub sha256: String,
    pub owner: i64,
    pub size: u64,
    pub name: String,
    pub mime: String,
    /// Detik lokal. Kalau `taken_guess` benar, ini tebakan dari nama atau waktu ubah file.
    pub taken: i64,
    pub taken_guess: bool,
    pub modified: i64,
    pub added: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f_number: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal_mm: Option<f32>,
    pub motion: bool,
    pub files: Vec<NasFile>,
    /// Gambar kecil yang sudah ada: `small`, `medium`.
    pub thumbs: Vec<String>,
    /// Semua filenya sudah tidak ada di NAS.
    pub gone: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhotoPage {
    pub photos: Vec<NasPhoto>,
    pub next: i64,
    pub more: bool,
}

/// Foto yang dibuang ke tempat sampah NAS, atau dikembalikan dari sana.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrashRequest {
    pub photos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub sha256: String,
    /// Kalimat untuk pengguna.
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrashReply {
    pub done: Vec<String>,
    /// Yang tidak dikerjakan, dan alasannya.
    pub kept: Vec<Kept>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Trashed {
    /// Kapan dibuang, detik Unix.
    pub at: i64,
    /// Kapan dihapus selamanya, detik Unix. Tidak ada kalau disimpan terus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    pub photo: NasPhoto,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrashList {
    /// Lama disimpan di tempat sampah, hari. 0 kalau disimpan terus.
    pub days: u32,
    pub photos: Vec<Trashed>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeIn {
    pub kind: String,
    pub key: String,
    /// `null` berarti dihapus.
    pub value: serde_json::Value,
    /// Milidetik Unix.
    pub at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChangeBatch {
    pub changes: Vec<ChangeIn>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub seq: i64,
    pub device_id: i64,
    #[serde(flatten)]
    pub change: ChangeIn,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChangePage {
    pub changes: Vec<Change>,
    pub next: i64,
    pub more: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Next {
    pub next: i64,
}

/// SHA-256 dalam 64 huruf hex kecil.
pub fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Bentuk JSON-nya sudah dipakai HP dan komputer yang terpasang, jadi tidak boleh berubah tanpa sengaja.
    #[test]
    fn bentuk_json_tetap() {
        let to = |v: UploadState| serde_json::to_value(v).unwrap();
        assert_eq!(to(UploadState::Partial { offset: 5, chunk: 8 }), json!({"state": "partial", "offset": 5, "chunk": 8}));
        assert_eq!(to(UploadState::Checking), json!({"state": "checking"}));
        assert_eq!(to(UploadState::Stored { path: "2026/12/a.jpg".into() }), json!({"state": "stored", "path": "2026/12/a.jpg"}));
        let c = Change { seq: 9, device_id: 2, change: ChangeIn { kind: "favorite".into(), key: "ab".into(), value: json!(true), at: 7 } };
        assert_eq!(serde_json::to_value(&c).unwrap(), json!({"seq": 9, "device_id": 2, "kind": "favorite", "key": "ab", "value": true, "at": 7}));
    }

    #[test]
    fn kolom_baru_dan_kosong_diterima() {
        let p: NasPhoto = serde_json::from_value(json!({"seq": 1, "sha256": "aa", "kolom_baru": [1]})).unwrap();
        assert_eq!((p.seq, p.lat, p.gone), (1, None, false));
        let k: DeviceKind = serde_json::from_value(json!("kulkas")).unwrap();
        assert_eq!(k, DeviceKind::Other);
    }

    #[test]
    fn sha256_yang_sah() {
        assert!(is_sha256(&"0a".repeat(32)));
        assert!(!is_sha256(&"0A".repeat(32)));
        assert!(!is_sha256("../../etc"));
    }
}
