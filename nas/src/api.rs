//! Alamat-alamat di `docs/aturan-nas.md`.

use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use potretku_sync::wire::*;
use serde::Deserialize;

use crate::files::{self, unhex};
use crate::service::{Nas, Problem, Res, image_type, now_ms, problem};
use crate::store;

type App = State<Arc<Nas>>;

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = match self.code {
            code::BAD_REQUEST => StatusCode::BAD_REQUEST,
            code::UNPAIRED => StatusCode::UNAUTHORIZED,
            code::WRONG_CODE => StatusCode::FORBIDDEN,
            code::NOT_FOUND => StatusCode::NOT_FOUND,
            code::OFFSET => StatusCode::CONFLICT,
            code::MISMATCH => StatusCode::UNPROCESSABLE_ENTITY,
            code::SLOW_DOWN => StatusCode::TOO_MANY_REQUESTS,
            code::LISTING | code::READ_ONLY => StatusCode::SERVICE_UNAVAILABLE,
            code::FULL => StatusCode::INSUFFICIENT_STORAGE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (
            status,
            Json(ErrorBody {
                error: self.code.into(),
                message: self.message,
                offset: self.offset,
            }),
        )
            .into_response()
    }
}

/// Perangkat yang sudah terpasang. Alamat yang memintanya tidak bisa dibuka tanpa kunci.
struct Paired(i64);

impl FromRequestParts<Arc<Nas>> for Paired {
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, nas: &Arc<Nas>) -> Result<Self, Problem> {
        let key = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        let known = match key {
            Some(k) => nas.device(k.trim())?,
            None => None,
        };
        nas.asked_now();
        known.map(Paired).ok_or_else(|| {
            problem(
                code::UNPAIRED,
                "Perangkat ini belum dipasangkan, atau aksesnya sudah dicabut.",
            )
        })
    }
}

/// JSON yang salah dijawab dengan bentuk galat yang sama seperti yang lain.
struct Body_<T>(T);

impl<T: serde::de::DeserializeOwned> FromRequest<Arc<Nas>> for Body_<T> {
    type Rejection = Problem;
    async fn from_request(req: Request, s: &Arc<Nas>) -> Result<Self, Problem> {
        Json::<T>::from_request(req, s)
            .await
            .map(|j| Body_(j.0))
            .map_err(|e| problem(code::BAD_REQUEST, e.body_text()))
    }
}

/// SHA-256 di dalam alamat.
struct Sha([u8; 32]);

impl FromRequestParts<Arc<Nas>> for Sha {
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, s: &Arc<Nas>) -> Result<Self, Problem> {
        #[derive(Deserialize)]
        struct P {
            sha: String,
        }
        let bad = || problem(code::BAD_REQUEST, "SHA-256 tidak sah.");
        let Path(p) = Path::<P>::from_request_parts(parts, s)
            .await
            .map_err(|_| bad())?;
        unhex(&p.sha).map(Sha).ok_or_else(bad)
    }
}

/// SQLite dan disk bisa menahan, jadi dikerjakan di luar utas jaringan.
async fn work<T: Send + 'static>(
    nas: &Arc<Nas>,
    f: impl FnOnce(&Arc<Nas>) -> Res<T> + Send + 'static,
) -> Res<T> {
    let nas = nas.clone();
    tokio::task::spawn_blocking(move || f(&nas))
        .await
        .unwrap_or_else(|e| {
            eprintln!("Pekerjaan berhenti mendadak: {e}");
            Err(problem(
                code::INTERNAL,
                "Layanan di NAS bermasalah. Lihat log-nya.",
            ))
        })
}

pub fn router(nas: Arc<Nas>) -> Router {
    Router::new()
        .route("/", get(|| async { Html(include_str!("depan.html")) }))
        .route(
            "/pasang",
            get(|| async { Html(include_str!("pasang.html")) }),
        )
        .route("/v1/hello", get(hello))
        .route("/v1/pair", post(pair))
        .route("/v1/pair/codes", post(new_code))
        .route("/v1/devices", get(devices))
        .route("/v1/devices/{id}", delete(remove_device))
        .route("/v1/status", get(status))
        .route("/v1/photos/check", post(check))
        .route("/v1/photos", get(photos))
        .route("/v1/photos/{sha}", get(photo))
        .route("/v1/photos/{sha}/file", get(file))
        .route(
            "/v1/photos/{sha}/thumb/{size}",
            get(thumb)
                .put(put_thumb)
                .layer(DefaultBodyLimit::max(THUMB_MAX)),
        )
        .route("/v1/uploads", post(begin))
        .route("/v1/uploads/{sha}", patch(chunk).delete(cancel))
        .route("/v1/uploads/{sha}/finish", post(finish))
        .route("/v1/changes", get(changes).post(put_changes))
        .fallback(|| async { problem(code::NOT_FOUND, "Alamat ini tidak ada.") })
        .layer(axum::middleware::map_response(|mut r: Response| async {
            let h = r.headers_mut();
            h.entry(header::CACHE_CONTROL)
                .or_insert(HeaderValue::from_static("no-store"));
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            r
        }))
        .with_state(nas)
}

async fn hello(State(nas): App) -> Json<Hello> {
    Json(Hello {
        service: SERVICE.into(),
        protocol: PROTOCOL,
        version: env!("CARGO_PKG_VERSION").into(),
        name: nas.cfg.name.clone(),
    })
}

async fn pair(
    State(nas): App,
    Body_(r): Body_<PairRequest>,
) -> Res<Json<potretku_sync::wire::Paired>> {
    let (device_id, key) = work(&nas, move |n| n.pair(&r.code, &r.device, r.kind)).await?;
    Ok(Json(potretku_sync::wire::Paired {
        device_id,
        key,
        name: nas.cfg.name.clone(),
        owner: 0,
    }))
}

async fn new_code(State(nas): App, _: Paired) -> Res<Json<PairCode>> {
    let code = work(&nas, |n| n.new_code(Some(10))).await?;
    Ok(Json(PairCode {
        code,
        expires_in: 600,
    }))
}

async fn devices(State(nas): App, Paired(me): Paired) -> Res<Json<Devices>> {
    Ok(Json(Devices {
        devices: work(&nas, move |n| Ok(store::devices(&n.db(), me)?)).await?,
    }))
}

async fn remove_device(State(nas): App, _: Paired, Path(id): Path<i64>) -> Res<StatusCode> {
    match work(&nas, move |n| Ok(store::remove_device(&n.db(), id)?)).await? {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(problem(code::NOT_FOUND, "Perangkat itu tidak ada.")),
    }
}

async fn status(State(nas): App, _: Paired) -> Res<Json<Status>> {
    work(&nas, |n| n.status()).await.map(Json)
}

async fn check(State(nas): App, _: Paired, Body_(r): Body_<CheckRequest>) -> Res<Json<CheckReply>> {
    if r.files.len() > CHECK_MAX {
        return Err(problem(
            code::BAD_REQUEST,
            format!("Paling banyak {CHECK_MAX} foto sekali tanya."),
        ));
    }
    Ok(Json(CheckReply {
        present: work(&nas, move |n| n.check(&r.files)).await?,
    }))
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    after: i64,
    limit: Option<u32>,
}

async fn photos(State(nas): App, _: Paired, Query(p): Query<Page>) -> Res<Json<PhotoPage>> {
    let limit = p.limit.unwrap_or(PHOTOS_MAX).clamp(1, PHOTOS_MAX);
    work(&nas, move |n| Ok(store::photos(&n.db(), p.after, limit)?))
        .await
        .map(Json)
}

async fn photo(State(nas): App, _: Paired, Sha(sha): Sha) -> Res<Json<NasPhoto>> {
    let p = work(&nas, move |n| Ok(store::photo(&n.db(), &sha)?)).await?;
    p.map(Json)
        .ok_or_else(|| problem(code::NOT_FOUND, "Fotonya tidak ada di NAS."))
}

// --- Kiriman ---

async fn begin(
    State(nas): App,
    Paired(me): Paired,
    Body_(s): Body_<UploadStart>,
) -> Res<Json<UploadState>> {
    let sha = unhex(&s.sha256).ok_or_else(|| problem(code::BAD_REQUEST, "SHA-256 tidak sah."))?;
    let _turn = nas.upload_lock(&sha).lock_owned().await;
    work(&nas, move |n| n.begin(&sha, &s, me)).await.map(Json)
}

#[derive(Deserialize)]
struct At {
    offset: u64,
}

async fn chunk(
    State(nas): App,
    _: Paired,
    Sha(sha): Sha,
    Query(at): Query<At>,
    body: Body,
) -> Res<Json<Offset>> {
    let _turn = nas.upload_lock(&sha).lock_owned().await;
    let (mut file, size) = work(&nas, move |n| n.open_part(&sha, at.offset)).await?;
    let room = (size - at.offset).min(u64::from(CHUNK));
    let mut stream = body.into_data_stream();
    let mut done = 0u64;
    let mut wait: Vec<Bytes> = vec![];
    let mut held = 0usize;
    loop {
        let next = stream.next().await;
        let (over, cut) = match next {
            Some(Ok(b)) => {
                held += b.len();
                wait.push(b);
                (done + held as u64 > room, None)
            }
            Some(Err(e)) => (false, Some(Some(e))),
            None => (false, Some(None)),
        };
        if over {
            return Err(problem(
                code::BAD_REQUEST,
                "Potongannya lebih besar dari yang boleh.",
            ));
        }
        if held >= 512 << 10 || cut.is_some() {
            let list = std::mem::take(&mut wait);
            let start = at.offset + done;
            file = work(&nas, move |_| {
                file.seek(SeekFrom::Start(start))?;
                for b in &list {
                    file.write_all(b)?;
                }
                Ok(file)
            })
            .await?;
            done += held as u64;
            held = 0;
        }
        match cut {
            None => {}
            Some(None) => {
                return Ok(Json(Offset {
                    offset: at.offset + done,
                }));
            }
            // Yang sudah sampai tetap disimpan, kiriman berikutnya melanjutkan dari sana.
            Some(Some(_)) => return Err(problem(code::BAD_REQUEST, "Kiriman terputus.")),
        }
    }
}

async fn finish(State(nas): App, _: Paired, Sha(sha): Sha) -> Res<Json<UploadState>> {
    let _turn = nas.upload_lock(&sha).lock_owned().await;
    work(&nas, move |n| n.finish(&sha, Duration::from_secs(10)))
        .await
        .map(Json)
}

async fn cancel(State(nas): App, _: Paired, Sha(sha): Sha) -> Res<StatusCode> {
    let _turn = nas.upload_lock(&sha).lock_owned().await;
    work(&nas, move |n| n.discard(&sha))
        .await
        .map(|()| StatusCode::NO_CONTENT)
}

// --- Isi foto ---

async fn file(
    State(nas): App,
    _: Paired,
    Sha(sha): Sha,
    method: Method,
    headers: HeaderMap,
) -> Res<Response> {
    let (mut f, mime, len) = work(&nas, move |n| {
        let (_, path) = n
            .find(&sha)?
            .ok_or_else(|| problem(code::NOT_FOUND, "Fotonya tidak ada di NAS."))?;
        let mime = store::photo(&n.db(), &sha)?
            .map(|p| p.mime)
            .unwrap_or_default();
        let f = std::fs::File::open(path)?;
        let len = f.metadata()?.len();
        Ok((f, mime, len))
    })
    .await?;
    let part = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|v| range(v, len));
    let (start, end, status) = match part {
        None | Some(Range::Ignore) => (0, len, StatusCode::OK),
        Some(Range::Part(a, b)) => (a, b, StatusCode::PARTIAL_CONTENT),
        Some(Range::Outside) => {
            return Ok((
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{len}"))],
            )
                .into_response());
        }
    };
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        f = work(&nas, move |_| {
            f.seek(SeekFrom::Start(start))?;
            Ok(f)
        })
        .await?;
        use tokio::io::AsyncReadExt;
        Body::from_stream(tokio_util::io::ReaderStream::with_capacity(
            tokio::fs::File::from_std(f).take(end - start),
            256 << 10,
        ))
    };
    let mut r = (status, body).into_response();
    let h = r.headers_mut();
    let mime = HeaderValue::from_str(&mime)
        .ok()
        .filter(|m| !m.is_empty())
        .unwrap_or(HeaderValue::from_static("application/octet-stream"));
    h.insert(header::CONTENT_TYPE, mime);
    h.insert(header::CONTENT_LENGTH, (end - start).into());
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    // Isi sebuah SHA-256 tidak pernah berubah.
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    if status == StatusCode::PARTIAL_CONTENT
        && let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{}/{len}", end - 1))
    {
        h.insert(header::CONTENT_RANGE, v);
    }
    Ok(r)
}

#[derive(Debug, PartialEq)]
enum Range {
    /// Awal dan akhir, akhirnya tidak termasuk.
    Part(u64, u64),
    Outside,
    /// Bentuk yang tidak didukung boleh dijawab dengan seluruh isinya.
    Ignore,
}

fn range(v: &str, len: u64) -> Range {
    let Some((a, b)) = v.strip_prefix("bytes=").and_then(|r| r.split_once('-')) else {
        return Range::Ignore;
    };
    let (a, b) = (a.trim(), b.trim());
    let part = match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) if a <= b => (a, b.saturating_add(1).min(len)),
        (Ok(a), Err(_)) if b.is_empty() => (a, len),
        (Err(_), Ok(n)) if a.is_empty() && n > 0 => (len.saturating_sub(n), len),
        _ => return Range::Ignore,
    };
    if part.0 < part.1 {
        Range::Part(part.0, part.1)
    } else {
        Range::Outside
    }
}

#[derive(Deserialize)]
struct ThumbPath {
    size: String,
}

fn thumb_size(s: &str) -> Res<&'static str> {
    match s {
        "small" => Ok("small"),
        "medium" => Ok("medium"),
        _ => Err(problem(
            code::NOT_FOUND,
            "Ukuran gambarnya hanya small atau medium.",
        )),
    }
}

async fn thumb(
    State(nas): App,
    _: Paired,
    Sha(sha): Sha,
    Path(p): Path<ThumbPath>,
) -> Res<Response> {
    let size = thumb_size(&p.size)?;
    let body = work(&nas, move |n| {
        let mut b = vec![];
        match std::fs::File::open(n.thumb_path(&sha, size)) {
            Ok(mut f) => f.read_to_end(&mut b)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(problem(code::NOT_FOUND, "Gambar kecilnya belum dibuat."));
            }
            Err(e) => return Err(e.into()),
        };
        Ok(b)
    })
    .await?;
    let kind = image_type(&body).unwrap_or("application/octet-stream");
    Ok((
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "private, max-age=604800"),
        ],
        body,
    )
        .into_response())
}

async fn put_thumb(
    State(nas): App,
    _: Paired,
    Sha(sha): Sha,
    Path(p): Path<ThumbPath>,
    body: Bytes,
) -> Res<StatusCode> {
    let size = thumb_size(&p.size)?;
    work(&nas, move |n| n.put_thumb(&sha, size, &body))
        .await
        .map(|()| StatusCode::NO_CONTENT)
}

// --- Catatan perubahan ---

async fn changes(State(nas): App, _: Paired, Query(p): Query<Page>) -> Res<Json<ChangePage>> {
    let limit = p
        .limit
        .unwrap_or(CHANGES_MAX as u32)
        .clamp(1, CHANGES_MAX as u32);
    work(&nas, move |n| Ok(store::changes(&n.db(), p.after, limit)?))
        .await
        .map(Json)
}

async fn put_changes(
    State(nas): App,
    Paired(me): Paired,
    Body_(b): Body_<ChangeBatch>,
) -> Res<Json<Next>> {
    let long = |c: &ChangeIn| {
        c.kind.is_empty() || c.kind.len() > 40 || c.key.is_empty() || c.key.len() > 200
    };
    if b.changes.len() > CHANGES_MAX || b.changes.iter().any(long) {
        return Err(problem(
            code::BAD_REQUEST,
            "Catatan perubahannya terlalu banyak, atau kuncinya tidak sah.",
        ));
    }
    Ok(Json(Next {
        next: work(&nas, move |n| {
            Ok(store::apply_changes(&mut n.db(), me, &b.changes, now_ms())?)
        })
        .await?,
    }))
}

/// Dipakai `main` dan pengujian.
pub fn log_space(nas: &Nas) {
    if let Ok((free, total)) = files::space(&nas.cfg.target) {
        println!(
            "Ruang bebas di folder tujuan: {} dari {} GB",
            free >> 30,
            total >> 30
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn membaca_range() {
        assert_eq!(range("bytes=0-99", 1000), Range::Part(0, 100));
        assert_eq!(range("bytes=900-", 1000), Range::Part(900, 1000));
        assert_eq!(range("bytes=-100", 1000), Range::Part(900, 1000));
        assert_eq!(range("bytes=0-9999", 1000), Range::Part(0, 1000));
        assert_eq!(range("bytes=1000-", 1000), Range::Outside);
        assert_eq!(range("bytes=0-1,5-6", 1000), Range::Ignore);
        assert_eq!(range("bytes=5-1", 1000), Range::Ignore);
        assert_eq!(range("baris=1-2", 1000), Range::Ignore);
    }
}
