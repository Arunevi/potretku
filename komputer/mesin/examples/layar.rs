//! Menjalankan layar tanpa jendela, untuk dibuka di peramban saat mengembangkan.
//! Pakai: cargo run --example layar -- <folder data> <folder ui> [folder foto...]

use std::path::PathBuf;
use std::sync::Arc;

use potretku_mesin::{Hasil, Luar, Mesin, Sumber, layanan};
use serde_json::{Value, json};

/// Peta dan huruf dipakai bersama dengan aplikasi Android.
const BERBAGI: [&str; 2] = [
    "../../android/ui/src/main/assets",
    "../../android/app/src/main/res/font",
];

struct Tiruan;
impl Luar for Tiruan {
    fn panggil(&self, nama: &str, isi: &Value) -> Option<Hasil<Value>> {
        Some(Ok(match nama {
            "versi" => json!({"versi": "0.0.0", "sistem": "uji"}),
            "folder_lazim" => json!([]),
            "pilih_folder" => json!(std::env::var("PILIH").ok()),
            "tema_jendela" | "seret" | "tunjukkan" | "buka" | "salin_gambar" => {
                println!("luar {nama} {isi}");
                Value::Null
            }
            "pembaruan" | "pembaruan_pasang" => json!(
                serde_json::from_str::<Value>(
                    &std::env::var("BARU").unwrap_or("{\"tahap\":\"terbaru\"}".into())
                )
                .unwrap()
            ),
            _ => return None,
        }))
    }
}

#[tokio::main]
async fn main() {
    let mut a = std::env::args().skip(1).map(PathBuf::from);
    let (data, ui) = (a.next().expect("folder data"), a.next().expect("folder ui"));
    std::fs::create_dir_all(&data).unwrap();
    let foto: Vec<Sumber> = a
        .map(|p| Sumber {
            alamat: p.canonicalize().unwrap().to_string_lossy().into_owned(),
        })
        .collect();
    if !foto.is_empty() {
        std::fs::write(data.join("sumber.json"), serde_json::to_vec(&foto).unwrap()).unwrap();
    }
    let m = Mesin::buka(&data, Box::new(Tiruan)).unwrap();
    m.jalankan();
    let l = layanan::nyalakan(
        m,
        Arc::new(move |n: &str| {
            BERBAGI
                .iter()
                .map(|b| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(b))
                .chain([ui.clone()])
                .find_map(|f| std::fs::read(f.join(n)).ok())
        }),
    )
    .await
    .unwrap();
    println!("{}", l.alamat);
    std::future::pending::<()>().await;
}
