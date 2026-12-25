// Tidak semua uji memakai semuanya.
#![allow(dead_code)]

use potretku_core::*;

pub fn item(id: i64, taken: i64) -> MediaItem {
    MediaItem {
        media_id: id,
        name: format!("IMG_{id}.jpg"),
        path: "DCIM/Camera/".into(),
        bucket_id: 1,
        bucket: "Camera".into(),
        mime: "image/jpeg".into(),
        size: 1000 + id,
        width: 4000,
        height: 3000,
        duration_ms: 0,
        taken_local: Some(taken),
        modified_local: taken,
        trashed: false,
        expires: 0,
    }
}

pub struct Temp(pub std::path::PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn library(name: &str) -> (std::sync::Arc<PhotoIndex>, Temp) {
    let dir = std::env::temp_dir().join(format!("potretku-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    (PhotoIndex::open(dir.join("indeks.db").to_string_lossy().into_owned()).unwrap(), Temp(dir))
}

pub fn ids(packed: &[u8]) -> Vec<i64> {
    let n = i32::from_le_bytes(packed[..4].try_into().unwrap()) as usize;
    assert_eq!(packed.len(), 4 + n * 37);
    (0..n).map(|i| i64::from_le_bytes(packed[4 + i * 8..12 + i * 8].try_into().unwrap())).collect()
}
