//! Jendela aplikasi Potretku untuk Mac dan Windows.
//!
//! Layarnya halaman biasa yang dilayani mesin di 127.0.0.1. Yang dikerjakan di sini hanya hal yang butuh
//! sistemnya: dialog, seret keluar dan masuk, papan klip, menu, dan pembaruan.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pembaruan;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock, Weak};

use include_dir::{Dir, include_dir};
use potretku_mesin::{Galat, Hasil, Luar, Mesin, layanan};
use serde_json::{Value, json};
use tauri::{
    AppHandle, DragDropEvent, Manager, RunEvent, Theme, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, webview::PageLoadEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

static LAYAR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../ui");
/// Peta dan huruf dipakai bersama dengan aplikasi Android.
macro_rules! android {
    ($f:literal) => {
        include_bytes!(concat!("../../../android/", $f)).as_slice()
    };
}
static BERBAGI: [(&str, &[u8]); 5] = [
    ("peta.bin", android!("ui/src/main/assets/peta.bin")),
    (
        "jakarta_500.ttf",
        android!("app/src/main/res/font/jakarta_500.ttf"),
    ),
    (
        "jakarta_600.ttf",
        android!("app/src/main/res/font/jakarta_600.ttf"),
    ),
    (
        "jakarta_700.ttf",
        android!("app/src/main/res/font/jakarta_700.ttf"),
    ),
    (
        "jakarta_800.ttf",
        android!("app/src/main/res/font/jakarta_800.ttf"),
    ),
];

/// Terpasang selama foto kita sendiri yang diseret, supaya tidak dikira folder baru.
static SEDANG_SERET: AtomicBool = AtomicBool::new(false);

pub(crate) struct Pusat {
    app: AppHandle,
    mesin: OnceLock<Weak<Mesin>>,
    baru: pembaruan::Pembaruan,
}

impl Pusat {
    fn mesin(&self) -> Hasil<Arc<Mesin>> {
        self.mesin
            .get()
            .and_then(Weak::upgrade)
            .ok_or_else(|| Galat("Potretku sedang ditutup.".into()))
    }

    fn matikan(&self) {
        if let Ok(m) = self.mesin() {
            m.matikan();
        }
    }

    fn jendela(&self) -> Hasil<WebviewWindow> {
        self.app
            .get_webview_window("utama")
            .ok_or_else(|| Galat("Jendelanya sudah ditutup.".into()))
    }

    fn berkas(&self, v: &Value) -> Hasil<Vec<PathBuf>> {
        if let Some(j) = v["jalur"].as_str() {
            return Ok(vec![j.into()]);
        }
        self.mesin()?.berkas(&nomor(v))
    }

    fn seret(&self, v: &Value) -> Hasil<()> {
        let (berkas, ids) = (self.berkas(v)?, nomor(v));
        // Tanpa gambar pun tetap bisa diseret.
        let gambar = ids
            .first()
            .and_then(|id| self.mesin().ok()?.gambar_seret(*id).ok())
            .unwrap_or_else(|| include_bytes!("../icons/icon.png").to_vec());
        let j = self.jendela()?;
        SEDANG_SERET.store(true, Relaxed);
        self.app
            .run_on_main_thread(move || {
                #[cfg(target_os = "linux")]
                let Ok(j) = j.gtk_window() else { return };
                let selesai = |_, _| SEDANG_SERET.store(false, Relaxed);
                if let Err(e) = drag::start_drag(
                    &j,
                    drag::DragItem::Files(berkas),
                    drag::Image::Raw(gambar),
                    selesai,
                    drag::Options::default(),
                ) {
                    SEDANG_SERET.store(false, Relaxed);
                    eprintln!("seret: {e}");
                }
            })
            .map_err(galat)
    }

    fn jalankan(self: &Arc<Self>, nama: &str, v: &Value) -> Option<Hasil<Value>> {
        let r = match nama {
            "versi" => Ok(
                json!({"versi": self.app.package_info().version.to_string(), "sistem": std::env::consts::OS}),
            ),
            "folder_lazim" => Ok(self
                .app
                .path()
                .picture_dir()
                .into_iter()
                .filter(|p| p.is_dir())
                .map(|p| p.to_string_lossy().into_owned())
                .collect()),
            "pilih_folder" => self.jendela().map(|j| {
                let d = self
                    .app
                    .dialog()
                    .file()
                    .set_parent(&j)
                    .set_title(v["judul"].as_str().unwrap_or("Pilih folder"));
                d.blocking_pick_folder()
                    .and_then(|p| p.into_path().ok())
                    .map_or(Value::Null, |p| json!(p.to_string_lossy()))
            }),
            "seret" => self.seret(v).map(|_| Value::Null),
            "tunjukkan" => self
                .berkas(v)
                .and_then(|b| self.app.opener().reveal_items_in_dir(b).map_err(galat))
                .map(|_| Value::Null),
            "buka" => self
                .berkas(v)
                .and_then(|b| {
                    b.into_iter().try_for_each(|p| {
                        self.app
                            .opener()
                            .open_path(p.to_string_lossy(), None::<&str>)
                            .map_err(galat)
                    })
                })
                .map(|_| Value::Null),
            "salin_gambar" => self
                .berkas(v)
                .and_then(|b| {
                    arboard::Clipboard::new()
                        .and_then(|mut c| c.set().file_list(&b))
                        .map_err(|_| Galat("Belum bisa disalin. Coba lagi.".into()))
                })
                .map(|_| Value::Null),
            // Bilah judul mengikuti tema yang dipilih di Pengaturan.
            "tema_jendela" => self.jendela().map(|j| {
                _ = j.set_theme(match v["tema"].as_str() {
                    Some("gelap") => Some(Theme::Dark),
                    Some("terang") => Some(Theme::Light),
                    _ => None,
                });
                Value::Null
            }),
            "pembaruan" => {
                if v["periksa"] == true {
                    pembaruan::periksa(self);
                }
                Ok(self.baru.json())
            }
            "pembaruan_pasang" => pembaruan::pasang(self).map(|_| Value::Null),
            #[cfg(feature = "uji")]
            "uji_hasil" => {
                std::fs::write(std::env::var("POTRETKU_HASIL").unwrap(), v.to_string()).unwrap();
                if v["tutup"] != false {
                    self.app.exit(0);
                }
                Ok(Value::Null)
            }
            _ => return None,
        };
        Some(r)
    }
}

struct Pintu(Arc<Pusat>);
impl Luar for Pintu {
    fn panggil(&self, nama: &str, isi: &Value) -> Option<Hasil<Value>> {
        self.0.jalankan(nama, isi)
    }
}

pub(crate) fn galat(e: impl std::fmt::Display) -> Galat {
    Galat(e.to_string())
}

fn nomor(v: &Value) -> Vec<i64> {
    v["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect()
}

fn layar(app: &AppHandle, kode: &str) {
    if let Some(j) = app.get_webview_window("utama") {
        _ = j.eval(format!("self.POTRETKU?.Jendela.{kode}"));
    }
}

fn halaman(nama: &str) -> Option<Vec<u8>> {
    #[cfg(debug_assertions)]
    if let Ok(b) =
        std::fs::read(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../ui")).join(nama))
    {
        return Some(b);
    }
    BERBAGI
        .iter()
        .find(|(n, _)| *n == nama)
        .map(|(_, b)| b.to_vec())
        .or_else(|| LAYAR.get_file(nama).map(|f| f.contents().to_vec()))
}

fn siapkan(app: &AppHandle) -> Hasil<()> {
    let folder = app.path().app_data_dir().map_err(galat)?;
    #[cfg(feature = "uji")]
    let folder = std::env::var_os("POTRETKU_DATA").map_or(folder, PathBuf::from);

    let pusat = Arc::new(Pusat {
        app: app.clone(),
        mesin: OnceLock::new(),
        baru: Default::default(),
    });
    let mesin = Mesin::buka(&folder, Box::new(Pintu(pusat.clone())))?;
    _ = pusat.mesin.set(Arc::downgrade(&mesin));
    app.manage(pusat);
    app.manage(mesin.clone());
    mesin.jalankan();
    let alamat =
        tauri::async_runtime::block_on(layanan::nyalakan(mesin, Arc::new(halaman)))?.alamat;

    let url: tauri::Url = alamat.parse().map_err(galat)?;
    let (asal, a) = (url.origin(), app.clone());
    let b = WebviewWindowBuilder::new(app, "utama", WebviewUrl::External(url))
        .title("Potretku")
        .inner_size(1280.0, 820.0)
        .min_inner_size(780.0, 560.0)
        .visible(false)
        .browser_accelerator_keys(cfg!(debug_assertions))
        .on_navigation(move |u| u.origin() == asal)
        .on_page_load(move |j, p| {
            if p.event() == PageLoadEvent::Finished {
                _ = j.show();
                _ = j.set_focus();
            }
        });
    #[cfg(feature = "uji")]
    let b = match std::env::var("POTRETKU_SKRIP") {
        Ok(s) => b.initialization_script(std::fs::read_to_string(s)?),
        _ => b,
    };
    let j = b.build().map_err(galat)?;
    j.on_window_event(move |e| {
        let WindowEvent::DragDrop(e) = e else { return };
        if SEDANG_SERET.load(Relaxed) {
            return;
        }
        match e {
            DragDropEvent::Enter { .. } => layar(&a, "tarik(true)"),
            DragDropEvent::Leave => layar(&a, "tarik(false)"),
            DragDropEvent::Drop { paths, .. } => layar(
                &a,
                &format!(
                    "jatuh({})",
                    json!(
                        paths
                            .iter()
                            .map(|p| p.to_string_lossy())
                            .collect::<Vec<_>>()
                    )
                ),
            ),
            _ => {}
        }
    });
    Ok(())
}

#[cfg(target_os = "macos")]
fn menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, MenuBuilder, MenuItem, SubmenuBuilder};
    let tentang = AboutMetadata {
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    MenuBuilder::new(app)
        .item(
            &SubmenuBuilder::new(app, "Potretku")
                .about_with_text("Tentang Potretku", Some(tentang))
                .separator()
                .item(&MenuItem::with_id(
                    app,
                    "pengaturan",
                    "Pengaturan…",
                    true,
                    Some("Cmd+,"),
                )?)
                .separator()
                .hide_with_text("Sembunyikan Potretku")
                .hide_others_with_text("Sembunyikan Lainnya")
                .show_all_with_text("Tampilkan Semua")
                .separator()
                .quit_with_text("Keluar dari Potretku")
                .build()?,
        )
        .item(
            // Tanpa menu ini, salin dan tempel di kotak teks tidak jalan.
            &SubmenuBuilder::new(app, "Edit")
                .undo_with_text("Urungkan")
                .redo_with_text("Ulangi")
                .separator()
                .cut_with_text("Potong")
                .copy_with_text("Salin")
                .paste_with_text("Tempel")
                .select_all_with_text("Pilih Semua")
                .build()?,
        )
        .item(
            &SubmenuBuilder::new(app, "Jendela")
                .minimize_with_text("Kecilkan")
                .maximize_with_text("Perbesar")
                .fullscreen_with_text("Layar Penuh")
                .separator()
                .close_window_with_text("Tutup")
                .build()?,
        )
        .build()
}

fn main() {
    let b = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(j) = app.get_webview_window("utama") {
                _ = j.unminimize();
                _ = j.show();
                _ = j.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    StateFlags::SIZE
                        | StateFlags::POSITION
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        );
    #[cfg(target_os = "macos")]
    let b = b.menu(menu).on_menu_event(|app, e| {
        if e.id() == "pengaturan" {
            layar(app, "pengaturan()");
        }
    });
    b.setup(|app| {
        if let Err(e) = siapkan(app.handle()) {
            eprintln!("{e}");
            app.dialog()
                .message(format!("Potretku tidak bisa dibuka.\n\n{e}"))
                .title("Potretku")
                .kind(MessageDialogKind::Error)
                .blocking_show();
            std::process::exit(1);
        }
        Ok(())
    })
    .build(tauri::generate_context!())
    .expect("jendela Potretku")
    .run(|app, e| {
        if let RunEvent::Exit = e
            && let Some(p) = app.try_state::<Arc<Pusat>>()
        {
            p.matikan();
        }
    });
}
