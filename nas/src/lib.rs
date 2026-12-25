//! Layanan Potretku di NAS. Aturan bicaranya di `docs/aturan-nas.md`, cara memasangnya di `docs/pasang-di-synology.md`.

pub mod api;
pub mod config;
pub mod files;
pub mod service;
mod store;
mod trash;
