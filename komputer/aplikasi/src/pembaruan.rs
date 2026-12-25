//! Memeriksa, mengunduh, dan memasang versi baru dari daftar versi yang juga dibaca aplikasi Android.
//! Berkasnya baru dipasang kalau tanda tangannya cocok dengan kunci di `tauri.conf.json`.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use potretku_mesin::{Galat, Hasil};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri_plugin_updater::UpdaterExt;

use crate::{Pusat, galat};

const DAFTAR: &str = "https://github.com/Arunevi/potretku/releases/latest/download/terbaru.json";
const BAGIAN: &str = if cfg!(target_os = "macos") {
    "mac"
} else {
    "windows"
};

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tahap {
    #[default]
    Terbaru,
    Memeriksa,
    Ada,
    Mengunduh,
    Memasang,
    Galat,
}

#[derive(Clone, Deserialize)]
struct Rilis {
    versi: String,
    url: String,
    tanda: String,
    ukuran: u64,
    #[serde(default)]
    baru: Vec<String>,
}

#[derive(Default)]
struct Isi {
    tahap: Tahap,
    rilis: Option<Rilis>,
    maju: f64,
    galat: Option<String>,
}

#[derive(Default)]
pub struct Pembaruan(Mutex<Isi>);

impl Pembaruan {
    fn isi(&self) -> MutexGuard<'_, Isi> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn gagal(&self, e: Galat) {
        let mut i = self.isi();
        i.tahap = Tahap::Galat;
        i.galat = Some(e.0);
    }

    pub fn json(&self) -> Value {
        let i = self.isi();
        let r = i.rilis.as_ref();
        json!({"tahap": i.tahap, "maju": i.maju, "galat": i.galat, "versi": r.map(|r| &r.versi), "ukuran": r.map(|r| r.ukuran), "baru": r.map(|r| &r.baru)})
    }
}

fn alamat_daftar() -> String {
    #[cfg(feature = "uji")]
    if let Ok(a) = std::env::var("POTRETKU_DAFTAR") {
        return a;
    }
    DAFTAR.into()
}

/// `None` kalau daftarnya belum punya versi yang lebih baru untuk komputer ini.
fn baca(kini: &Version) -> Hasil<Option<Rilis>> {
    let agen: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut j = agen.get(alamat_daftar()).call().map_err(|e| {
        Galat(match e {
            ureq::Error::StatusCode(_) => {
                "Daftar versi sedang tidak bisa dibuka. Coba lagi nanti.".into()
            }
            _ => "Belum bisa tersambung ke internet.".into(),
        })
    })?;
    let salah = |_| Galat("Daftar versi tidak bisa dibaca. Coba lagi nanti.".into());
    let d: Value = serde_json::from_str(
        &j.body_mut()
            .read_to_string()
            .map_err(|_| Galat("Sambungan internetnya terputus.".into()))?,
    )
    .map_err(salah)?;
    let Some(b) = d.get(BAGIAN) else {
        return Ok(None);
    };
    let r: Rilis = serde_json::from_value(b.clone()).map_err(salah)?;
    let v = Version::parse(&r.versi)
        .map_err(|_| Galat("Daftar versi tidak bisa dibaca. Coba lagi nanti.".into()))?;
    Ok((v > *kini).then_some(r))
}

pub fn periksa(p: &Arc<Pusat>) {
    {
        let mut i = p.baru.isi();
        if matches!(
            i.tahap,
            Tahap::Memeriksa | Tahap::Mengunduh | Tahap::Memasang
        ) {
            return;
        }
        *i = Isi {
            tahap: Tahap::Memeriksa,
            ..Default::default()
        };
    }
    let p = p.clone();
    std::thread::spawn(move || match baca(&p.app.package_info().version) {
        Ok(r) => {
            let mut i = p.baru.isi();
            i.tahap = if r.is_some() {
                Tahap::Ada
            } else {
                Tahap::Terbaru
            };
            i.rilis = r;
        }
        Err(e) => p.baru.gagal(e),
    });
}

/// Aplikasi yang masih di dalam file DMG tidak bisa mengganti dirinya.
fn bisa_diganti() -> bool {
    std::env::current_exe().is_ok_and(|a| {
        !a.starts_with("/Volumes") && !a.to_string_lossy().contains("/AppTranslocation/")
    })
}

pub fn pasang(p: &Arc<Pusat>) -> Hasil<()> {
    let r = {
        let mut i = p.baru.isi();
        if matches!(i.tahap, Tahap::Mengunduh | Tahap::Memasang) {
            return Ok(());
        }
        let r = i
            .rilis
            .clone()
            .ok_or_else(|| Galat("Belum ada versi baru.".into()))?;
        if cfg!(target_os = "macos") && !bisa_diganti() {
            return Err(
                "Pindahkan Potretku ke folder Applications dulu, lalu buka dari sana.".into(),
            );
        }
        (i.tahap, i.maju, i.galat) = (Tahap::Mengunduh, 0.0, None);
        r
    };
    let p = p.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = ganti(&p, r).await {
            p.baru.gagal(e);
        }
    });
    Ok(())
}

async fn ganti(p: &Arc<Pusat>, r: Rilis) -> Hasil<()> {
    let mut b = p.app.updater_builder();
    #[cfg(feature = "uji")]
    if let Ok(k) = std::env::var("POTRETKU_KUNCI") {
        b = b.pubkey(k);
    }
    let q = p.clone();
    b = b.on_before_exit(move || q.matikan());
    let u = b
        .build()
        .and_then(|u| {
            u.restore_update(json!({"version": r.versi, "url": r.url, "signature": r.tanda}))
        })
        .map_err(galat)?
        .ok_or_else(|| Galat("Belum ada versi baru.".into()))?;
    let mut dapat = 0;
    let isi = u
        .download(
            |n, semua| {
                dapat += n as u64;
                p.baru.isi().maju =
                    (dapat as f64 / semua.unwrap_or(r.ukuran).max(1) as f64).min(1.0);
            },
            || p.baru.isi().tahap = Tahap::Memasang,
        )
        .await
        .map_err(|e| {
            eprintln!("pembaruan: {e}");
            use tauri_plugin_updater::Error as E;
            Galat(match e {
                E::Reqwest(_) | E::Network(_) => "Unduhannya terputus. Coba lagi.".into(),
                _ => "Berkas versi baru rusak, jadi tidak dipasang. Coba lagi nanti.".into(),
            })
        })?;
    // Di Windows, pemasangnya menutup lalu membuka lagi aplikasi ini.
    u.install(isi)
        .map_err(|e| Galat(format!("Versi baru gagal dipasang: {e}")))?;
    p.matikan();
    p.app.request_restart();
    Ok(())
}
