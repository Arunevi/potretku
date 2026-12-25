//! Inti Potretku. Dipakai bersama oleh aplikasi Android, komputer, dan layanan NAS.

mod cluster;
pub mod dates;
mod desktop;
mod extra;
mod geo;
mod library;
pub mod meta;
mod search;
mod share;
mod sync;

use std::fs::File;
use std::mem::ManuallyDrop;

pub use desktop::*;
pub use extra::*;
pub use library::*;
pub use meta::Meta;
pub use search::{Chip, ChipKind};
pub use share::*;
pub use sync::*;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("Indeks foto bermasalah: {reason}")]
    Database { reason: String },
}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        CoreError::Database { reason: e.to_string() }
    }
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

/// File milik pemanggil: tidak ikut ditutup di sini.
#[cfg(unix)]
fn borrow_fd(fd: i32) -> ManuallyDrop<File> {
    use std::os::fd::FromRawFd;
    // Aman selama pemanggil menjaga fd tetap terbuka, dan `ManuallyDrop` mencegah penutupan ganda.
    ManuallyDrop::new(unsafe { File::from_raw_fd(fd) })
}

/// Membaca lokasi dan data kamera dari file yang sudah dibuka pemanggil.
#[cfg(unix)]
#[uniffi::export]
pub fn read_meta(fd: i32, mime: String) -> Meta {
    meta::read(&*borrow_fd(fd), &mime)
}

/// Letak video di dalam motion photo, atau `None` kalau tidak ada.
#[cfg(unix)]
#[uniffi::export]
pub fn motion_video_offset(fd: i32) -> Option<u64> {
    meta::motion_offset(&mut &*borrow_fd(fd))
}
