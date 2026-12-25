//! Layanan HTTP kecil untuk layar aplikasi ini saja.
//!
//! Hanya mendengar di 127.0.0.1, dan setiap alamat diawali kode acak yang berganti setiap aplikasi dibuka.
//! Program lain di komputer ini tidak bisa membaca foto tanpa kode itu.

use std::io::SeekFrom;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, Response, StatusCode, header};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::{Galat, Hasil, Mesin, alamat, nas::dari_nas};
use potretku_core::{FaceBox, Located};

/// Mengambil file halaman web menurut namanya, misalnya `js/app.js`.
pub type Halaman = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

#[derive(Clone)]
struct Isi {
    mesin: Arc<Mesin>,
    halaman: Halaman,
    kode: Arc<str>,
    /// Batas gambar yang dibuat sekaligus karena diminta layar.
    giliran: Arc<tokio::sync::Semaphore>,
}

pub struct Layanan {
    pub alamat: String,
}

/// Menyalakan layanan dan mengembalikan alamat halaman utamanya.
pub async fn nyalakan(mesin: Arc<Mesin>, halaman: Halaman) -> Hasil<Layanan> {
    let kode: String = {
        use rand::Rng;
        let mut r = rand::rng();
        (0..32).map(|_| char::from_digit(r.random_range(0..16), 16).unwrap()).collect()
    };
    let l = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await?;
    let alamat = format!("http://{}/{kode}/", l.local_addr()?);
    let isi = Isi { mesin, halaman, kode: kode.into(), giliran: Arc::new(tokio::sync::Semaphore::new(4)) };
    let r = Router::new()
        .route("/{kode}/", get(utama))
        .route("/{kode}/h/{*nama}", get(berkas))
        .route("/{kode}/api/{nama}", post(api))
        .route("/{kode}/semua", get(semua))
        .route("/{kode}/kecil/{id}", get(kecil))
        .route("/{kode}/besar/{id}", get(besar))
        .route("/{kode}/potret/{id}/{letak}", get(potret))
        .route("/{kode}/file/{id}", get(file))
        .route("/{kode}/gerak/{id}", get(gerak))
        .route("/{kode}/lembar/{n}", get(lembar))
        .route("/{kode}/edit/{id}", post(edit))
        .layer(DefaultBodyLimit::max(200 << 20))
        .with_state(isi);
    tokio::spawn(async move { axum::serve(l, r).await });
    Ok(Layanan { alamat })
}

type Jawab = Response<Body>;

fn tolak(s: StatusCode, pesan: &str) -> Jawab {
    let mut r = Response::new(Body::from(json!({ "galat": pesan }).to_string()));
    *r.status_mut() = s;
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    r
}

fn kirim(jenis: &str, b: impl Into<Body>, simpan: bool) -> Jawab {
    let mut r = Response::new(b.into());
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(jenis).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(if simpan { "private, max-age=31536000, immutable" } else { "no-store" }));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    r
}

impl Isi {
    fn sah(&self, kode: &str) -> Result<(), Jawab> {
        if kode.len() == self.kode.len() && kode.bytes().zip(self.kode.bytes()).fold(0, |a, (x, y)| a | (x ^ y)) == 0 {
            Ok(())
        } else {
            Err(tolak(StatusCode::NOT_FOUND, "Tidak ada."))
        }
    }

    async fn kerjakan<T: Send + 'static>(&self, f: impl FnOnce(&Arc<Mesin>) -> Hasil<T> + Send + 'static) -> Result<T, Jawab> {
        let m = self.mesin.clone();
        match tokio::task::spawn_blocking(move || f(&m)).await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(tolak(StatusCode::UNPROCESSABLE_ENTITY, &e.0)),
            Err(_) => Err(tolak(StatusCode::INTERNAL_SERVER_ERROR, "Ada kesalahan di Potretku.")),
        }
    }
}

fn satukan(r: Result<Jawab, Jawab>) -> Jawab {
    r.unwrap_or_else(|e| e)
}

async fn utama(State(s): State<Isi>, Path(kode): Path<String>) -> Jawab {
    satukan(s.sah(&kode).map(|_| {
        let b = (s.halaman)("index.html").unwrap_or_default();
        let mut r = kirim("text/html; charset=utf-8", b, false);
        r.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
        );
        r.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
        r
    }))
}

async fn berkas(State(s): State<Isi>, Path((kode, nama)): Path<(String, String)>) -> Jawab {
    satukan(s.sah(&kode).and_then(|_| {
        let b = (s.halaman)(&nama).ok_or_else(|| tolak(StatusCode::NOT_FOUND, "Tidak ada."))?;
        let j = match nama.rsplit('.').next().unwrap_or_default() {
            "js" => "text/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            "ttf" => "font/ttf",
            "bin" => "application/octet-stream",
            _ => "text/plain; charset=utf-8",
        };
        Ok(kirim(j, b, false))
    }))
}

async fn api(State(s): State<Isi>, Path((kode, nama)): Path<(String, String)>, isi: Bytes) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let v: Value = if isi.is_empty() { Value::Null } else { serde_json::from_slice(&isi).map_err(|_| tolak(StatusCode::BAD_REQUEST, "Isi permintaan tidak dikenali."))? };
        let h = s.kerjakan(move |m| m.panggil(&nama, v)).await?;
        Ok(kirim("application/json", h.to_string(), false))
    };
    satukan(r.await)
}

async fn semua(State(s): State<Isi>, Path(kode): Path<String>) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        Ok(kirim("application/octet-stream", s.kerjakan(|m| m.semua()).await?, false))
    };
    satukan(r.await)
}

async fn kecil(State(s): State<Isi>, Path((kode, id)): Path<(String, i64)>) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let _g = s.giliran.acquire().await;
        Ok(kirim("image/jpeg", s.kerjakan(move |m| m.kecil(&m.satu(id)?)).await?, true))
    };
    satukan(r.await)
}

async fn lembar(State(s): State<Isi>, Path((kode, n)): Path<(String, i64)>) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let b = s.kerjakan(move |m| m.lembar(n)).await?;
        Ok(kirim("image/jpeg", b.as_ref().clone(), true))
    };
    satukan(r.await)
}

/// Satu wajah. Letaknya empat angka per 4.096 sisi foto, dipisah garis bawah.
async fn potret(State(s): State<Isi>, Path((kode, id, letak)): Path<(String, i64, String)>) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let k: Vec<f32> = letak.split('_').filter_map(|a| a.parse::<i32>().ok()).map(|a| a as f32 / 4096.0).collect();
        let [x, y, w, h] = k[..] else { return Err(tolak(StatusCode::BAD_REQUEST, "Letaknya tidak dikenali.")) };
        let _g = s.giliran.acquire().await;
        Ok(kirim("image/jpeg", s.kerjakan(move |m| m.potret(id, FaceBox { x, y, w, h })).await?, true))
    };
    satukan(r.await)
}

/// Bisa dibuka langsung oleh WebKit dan Chromium.
fn dikenal_web(mime: &str) -> bool {
    matches!(mime, "image/jpeg" | "image/png" | "image/webp" | "image/gif" | "image/bmp")
}

async fn besar(State(s): State<Isi>, Path((kode, id)): Path<(String, i64)>, h: HeaderMap) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let l = s.kerjakan(move |m| m.satu(id)).await?;
        if dikenal_web(&l.mime) {
            let mime = l.mime.clone();
            let p = s.kerjakan(move |m| m.asal(&l)).await?;
            return sebagian(p, 0, &mime, &h).await;
        }
        let _g = s.giliran.acquire().await;
        let b = s.kerjakan(move |m| m.besar(&l)).await?;
        Ok(kirim("image/jpeg", b.as_ref().clone(), true))
    };
    satukan(r.await)
}

async fn file(State(s): State<Isi>, Path((kode, id)): Path<(String, i64)>, h: HeaderMap) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let (l, p) = s
            .kerjakan(move |m| {
                let l = m.satu(id)?;
                // Video di NAS langsung diputar sambil diambil, tanpa menunggu semuanya.
                let p = if dari_nas(&l) { m.nas.tersimpan(&l) } else { Some(alamat(&l)) };
                Ok((l, p))
            })
            .await?;
        // Chromium menolak video/quicktime, padahal isinya sama dengan MP4.
        let mime = if l.mime == "video/quicktime" { "video/mp4" } else { &l.mime };
        match p {
            Some(p) => sebagian(p, 0, mime, &h).await,
            None => {
                let mime = mime.to_string();
                dari_jauh(&s, l, &mime, &h).await
            }
        }
    };
    satukan(r.await)
}

/// Video pendek di ekor foto bergerak.
async fn gerak(State(s): State<Isi>, Path((kode, id)): Path<(String, i64)>, h: HeaderMap) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let (p, awal) = s
            .kerjakan(move |m| {
                let p = m.asal(&m.satu(id)?)?;
                let awal = potretku_core::motion_offset_in(&mut std::fs::File::open(&p)?).ok_or(Galat("Foto ini tidak punya video.".into()))?;
                Ok((p, awal))
            })
            .await?;
        sebagian(p, awal, "video/mp4", &h).await
    };
    satukan(r.await)
}

/// Isi file mulai dari `awal`, dengan dukungan `Range` supaya video bisa digeser.
async fn sebagian(p: PathBuf, awal: u64, mime: &str, h: &HeaderMap) -> Result<Jawab, Jawab> {
    let hilang = |_| tolak(StatusCode::NOT_FOUND, "File aslinya tidak ditemukan. Mungkin disknya sedang tidak tersambung.");
    let mut f = tokio::fs::File::open(&p).await.map_err(hilang)?;
    let panjang = f.metadata().await.map_err(hilang)?.len().saturating_sub(awal);
    let (minta, a, b) = diminta(h, panjang)?;
    f.seek(SeekFrom::Start(awal + a)).await.map_err(hilang)?;
    let aliran = tokio_util::io::ReaderStream::with_capacity(f.take(b - a), 128 * 1024);
    Ok(potongan(mime, Body::from_stream(aliran), minta, a, b, panjang))
}

/// Isi file di NAS, diteruskan sambil diterima.
async fn dari_jauh(s: &Isi, l: Located, mime: &str, h: &HeaderMap) -> Result<Jawab, Jawab> {
    let panjang = l.size as u64;
    let (minta, a, b) = diminta(h, panjang)?;
    let isi = s.kerjakan(move |m| m.nas.alirkan(&l, a)).await?;
    let (kirim, mut terima) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut isi = isi.take(b - a);
        loop {
            let mut p = vec![0; 128 * 1024];
            let h = match isi.read(&mut p) {
                Ok(0) => return,
                Ok(n) => {
                    p.truncate(n);
                    Ok(p.into())
                }
                Err(e) => Err(e),
            };
            // Berhenti begitu pemutarnya ditutup.
            if kirim.blocking_send(h).is_err() {
                return;
            }
        }
    });
    let aliran = futures_util::stream::poll_fn(move |c| terima.poll_recv(c));
    Ok(potongan(mime, Body::from_stream(aliran), minta, a, b, panjang))
}

/// Apakah sebagian saja yang diminta, dan rentangnya.
fn diminta(h: &HeaderMap, panjang: u64) -> Result<(bool, u64, u64), Jawab> {
    match h.get(header::RANGE).and_then(|r| r.to_str().ok()).and_then(|r| rentang(r, panjang)) {
        Some(Err(())) => {
            let mut r = tolak(StatusCode::RANGE_NOT_SATISFIABLE, "Di luar isi file.");
            r.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes */{panjang}")).unwrap());
            Err(r)
        }
        Some(Ok((a, b))) => Ok((true, a, b)),
        None => Ok((false, 0, panjang)),
    }
}

fn potongan(mime: &str, isi: Body, minta: bool, a: u64, b: u64, panjang: u64) -> Jawab {
    let mut r = kirim(mime, isi, true);
    let k = r.headers_mut();
    k.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    k.insert(header::CONTENT_LENGTH, HeaderValue::from(b - a));
    if minta {
        k.insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes {a}-{}/{panjang}", b - 1)).unwrap());
        *r.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    r
}

/// `bytes=a-b` menjadi rentang setengah terbuka. Bentuk lain diabaikan.
fn rentang(r: &str, n: u64) -> Option<Result<(u64, u64), ()>> {
    let (a, b) = r.strip_prefix("bytes=")?.split_once('-')?;
    let (a, b) = match (a.trim(), b.trim()) {
        ("", b) => (n.saturating_sub(b.parse().ok()?), n),
        (a, "") => (a.parse().ok()?, n),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.saturating_add(1).min(n)),
    };
    Some(if a < b { Ok((a, b)) } else { Err(()) })
}

async fn edit(State(s): State<Isi>, Path((kode, id)): Path<(String, i64)>, isi: Bytes) -> Jawab {
    let r = async {
        s.sah(&kode)?;
        let id = s.kerjakan(move |m| m.simpan_edit(id, &isi)).await?;
        Ok(kirim("application/json", id.to_string(), false))
    };
    satukan(r.await)
}

#[cfg(test)]
mod tests {
    use super::rentang;

    #[test]
    fn rentang_file() {
        assert_eq!(rentang("bytes=0-", 10), Some(Ok((0, 10))));
        assert_eq!(rentang("bytes=2-4", 10), Some(Ok((2, 5))));
        assert_eq!(rentang("bytes=-3", 10), Some(Ok((7, 10))));
        assert_eq!(rentang("bytes=5-99", 10), Some(Ok((5, 10))));
        assert_eq!(rentang("bytes=10-", 10), Some(Err(())));
        assert_eq!(rentang("baris=1-2", 10), None);
    }
}
