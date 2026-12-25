//! Bicara dengan layanan NAS dari HP atau komputer. Semua fungsi di sini menunggu, jadi jangan dipanggil dari utas tampilan.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use ureq::http::{Response, StatusCode};
use ureq::{Agent, Body, SendBody};

use crate::wire::*;

#[derive(Debug, thiserror::Error)]
pub enum Fault {
    /// NAS tidak menjawab: mati, Tailscale terputus, atau tidak ada jaringan.
    #[error("NAS tidak terjangkau: {0}")]
    Offline(String),
    #[error("Alamat harus diawali https://")]
    Insecure,
    #[error("Alamat itu bukan layanan Potretku")]
    NotPotretku,
    #[error("Potretku di NAS dan di sini berbeda versi, jadi perlu diperbarui")]
    Version,
    /// Kunci sudah dicabut dari NAS.
    #[error("Perangkat ini sudah tidak terpasang ke NAS")]
    Unpaired,
    /// Dihentikan oleh pemanggil.
    #[error("Dihentikan")]
    Stopped,
    /// File sumbernya tidak bisa dibaca, atau berubah saat dikirim.
    #[error("File tidak bisa dibaca: {0}")]
    File(io::Error),
    /// Jawaban galat dari NAS, dengan kode di [`code`].
    #[error("{message}")]
    Refused {
        code: String,
        message: String,
        offset: Option<u64>,
    },
}

impl Fault {
    pub fn is(&self, want: &str) -> bool {
        matches!(self, Fault::Refused { code, .. } if code == want)
    }
}

pub type Result<T, E = Fault> = std::result::Result<T, E>;

/// Dibungkus di dalam `io::Error` supaya bisa dikenali lagi setelah melewati pustaka HTTP.
#[derive(Debug, thiserror::Error)]
enum Inner {
    #[error("dihentikan")]
    Stopped,
    #[error("{0}")]
    File(io::Error),
}

impl From<ureq::Error> for Fault {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::Io(e) if e.get_ref().is_some_and(|i| i.is::<Inner>()) => match e
                .into_inner()
                .and_then(|i| i.downcast::<Inner>().ok())
                .map(|b| *b)
            {
                Some(Inner::File(e)) => Fault::File(e),
                _ => Fault::Stopped,
            },
            e => Fault::Offline(e.to_string()),
        }
    }
}

/// Merapikan alamat yang diketik: `nas.contoh.ts.net/` menjadi `https://nas.contoh.ts.net`.
pub fn clean_address(typed: &str) -> Result<String> {
    let t = typed.trim().trim_end_matches('/');
    let (scheme, rest) = t.split_once("://").unwrap_or(("https", t));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains(|c: char| c.is_whitespace() || c == '@') {
        return Err(Fault::NotPotretku);
    }
    let host = authority
        .rsplit_once(':')
        .filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit()))
        .map_or(authority, |(h, _)| h);
    match scheme.to_ascii_lowercase().as_str() {
        "https" => Ok(format!("https://{}", authority.to_ascii_lowercase())),
        // Hanya untuk pengujian: kunci dan foto tidak keluar dari perangkat ini.
        "http" if matches!(host, "127.0.0.1" | "localhost" | "[::1]") => {
            Ok(format!("http://{authority}"))
        }
        _ => Err(Fault::Insecure),
    }
}

/// Alamat dan kode dari tautan QR, `https://nas/pasang#KODE` atau `potretku://pasang?alamat=...&kode=...`.
pub fn read_link(link: &str) -> Option<(String, String)> {
    let link = link.trim();
    if let Some(q) = link.strip_prefix("potretku://pasang?") {
        let part = |k: &str| {
            q.split('&')
                .find_map(|p| p.strip_prefix(k)?.strip_prefix('='))
                .map(unescape)
        };
        return Some((part("alamat")?, part("kode")?));
    }
    let (url, code) = link.split_once('#')?;
    let base = url.strip_suffix("/pasang")?;
    (!code.is_empty()).then(|| (base.to_string(), code.to_string()))
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// SHA-256 dari `src`, sampai habis. `go` dipanggil dengan jumlah byte yang sudah dibaca, dan menghentikannya kalau salah.
pub fn hash(src: &mut impl Read, mut go: impl FnMut(u64) -> bool) -> Result<(String, u64)> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 << 10];
    let mut size = 0u64;
    loop {
        if !go(size) {
            return Err(Fault::Stopped);
        }
        match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                h.update(&buf[..n]);
                size += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Fault::File(e)),
        }
    }
    Ok((
        h.finalize().iter().map(|b| format!("{b:02x}")).collect(),
        size,
    ))
}

/// Sambungan ke satu NAS.
pub struct Nas {
    agent: Agent,
    base: String,
    key: Option<String>,
}

/// Membaca sepotong file sambil melaporkan kemajuannya.
struct Piece<'a, R> {
    src: &'a mut R,
    left: u64,
    at: u64,
    go: &'a mut dyn FnMut(u64) -> bool,
}

impl<R: Read> Read for Piece<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Ok(0);
        }
        if !(self.go)(self.at) {
            return Err(io::Error::other(Inner::Stopped));
        }
        let want = buf.len().min(self.left as usize).min(128 << 10);
        let n = self
            .src
            .read(&mut buf[..want])
            .map_err(|e| io::Error::other(Inner::File(e)))?;
        if n == 0 {
            // Filenya memendek sejak dihitung.
            return Err(io::Error::other(Inner::File(
                io::ErrorKind::UnexpectedEof.into(),
            )));
        }
        self.left -= n as u64;
        self.at += n as u64;
        Ok(n)
    }
}

const PATIENT: Duration = Duration::from_secs(600);
const NORMAL: Duration = Duration::from_secs(60);

impl Nas {
    /// `address` boleh persis seperti yang diketik pengguna.
    pub fn new(address: &str, key: Option<&str>) -> Result<Self> {
        let base = clean_address(address)?;
        // Sambungannya sudah di dalam WireGuard milik Tailscale, jadi TLS biasa cukup.
        #[allow(deprecated)]
        let ring = rustls::crypto::ring::default_provider();
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::new(ring))
            .root_certs(ureq::tls::RootCerts::WebPki)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .https_only(base.starts_with("https://"))
            .http_status_as_error(false)
            // Kunci tidak boleh ikut terbawa ke alamat lain.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .proxy(None)
            .user_agent(concat!("Potretku/", env!("CARGO_PKG_VERSION")))
            .timeout_resolve(Some(Duration::from_secs(10)))
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_write(Some(Duration::from_secs(30)))
            .max_idle_age(Duration::from_secs(30))
            .build()
            .into();
        Ok(Self {
            agent,
            base,
            key: key.map(|k| format!("Bearer {k}")),
        })
    }

    pub fn address(&self) -> &str {
        &self.base
    }

    fn url(&self, path: &str) -> String {
        format!("{}/v1/{path}", self.base)
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        kind: &str,
        size: Option<u64>,
        body: SendBody,
        wait: Duration,
    ) -> Result<Response<Body>> {
        let mut r = ureq::http::Request::builder()
            .method(method)
            .uri(self.url(path));
        if let Some(k) = &self.key {
            r = r.header("authorization", k);
        }
        if let Some(n) = size {
            r = r.header("content-type", kind).header("content-length", n);
        }
        let r = r.body(body).map_err(|_| Fault::NotPotretku)?;
        let r = self
            .agent
            .configure_request(r)
            .timeout_recv_response(Some(wait))
            .timeout_per_read(Some(NORMAL))
            .build();
        let mut r = self.agent.run(r)?;
        if r.status().is_success() {
            return Ok(r);
        }
        if r.status() == StatusCode::UNAUTHORIZED {
            return Err(Fault::Unpaired);
        }
        let text = r
            .body_mut()
            .with_config()
            .limit(64 << 10)
            .read_to_string()
            .unwrap_or_default();
        match serde_json::from_str::<ErrorBody>(&text) {
            Ok(e) => Err(Fault::Refused {
                code: e.error,
                message: e.message,
                offset: e.offset,
            }),
            // Jawaban dari sesuatu di depan layanan, misalnya Tailscale saat container-nya mati.
            Err(_) if r.status().is_server_error() => {
                Err(Fault::Offline(format!("NAS menjawab {}", r.status())))
            }
            Err(_) => Err(Fault::NotPotretku),
        }
    }

    fn json<T: DeserializeOwned>(mut r: Response<Body>) -> Result<T> {
        let text = r.body_mut().with_config().limit(64 << 20).read_to_vec()?;
        serde_json::from_slice(&text).map_err(|_| Fault::NotPotretku)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send("GET", path, "", None, SendBody::none(), NORMAL)
            .and_then(Self::json)
    }

    fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
        wait: Duration,
    ) -> Result<T> {
        let b = serde_json::to_vec(body).map_err(|_| Fault::NotPotretku)?;
        let n = b.len() as u64;
        self.send(
            "POST",
            path,
            "application/json",
            Some(n),
            SendBody::from_reader(&mut b.as_slice()),
            wait,
        )
        .and_then(Self::json)
    }

    // --- Pasangan ---

    /// Memastikan yang menjawab memang Potretku dengan versi aturan yang sama.
    pub fn hello(&self) -> Result<Hello> {
        let h: Hello = self.get("hello")?;
        match (h.service.as_str(), h.protocol) {
            (SERVICE, PROTOCOL) => Ok(h),
            (SERVICE, _) => Err(Fault::Version),
            _ => Err(Fault::NotPotretku),
        }
    }

    /// Menukar kode dengan kunci. Kuncinya harus disimpan, karena tidak bisa diminta lagi.
    pub fn pair(&self, code: &str, device: &str, kind: DeviceKind) -> Result<Paired> {
        self.hello()?;
        self.post(
            "pair",
            &PairRequest {
                code: code.trim().into(),
                device: device.into(),
                kind,
            },
            NORMAL,
        )
    }

    pub fn new_code(&self) -> Result<PairCode> {
        self.post("pair/codes", &(), NORMAL)
    }

    pub fn devices(&self) -> Result<Vec<Device>> {
        self.get::<Devices>("devices").map(|d| d.devices)
    }

    pub fn remove_device(&self, id: i64) -> Result<()> {
        self.send(
            "DELETE",
            &format!("devices/{id}"),
            "",
            None,
            SendBody::none(),
            NORMAL,
        )
        .map(drop)
    }

    pub fn status(&self) -> Result<Status> {
        self.get("status")
    }

    // --- Kiriman ---

    /// Mana dari `files` yang sudah ada di NAS. Boleh lebih dari 500.
    pub fn check(&self, files: &[FileKey]) -> Result<Vec<Present>> {
        let mut out = vec![];
        for part in files.chunks(CHECK_MAX) {
            out.extend(
                self.post::<CheckReply>(
                    "photos/check",
                    &CheckRequest {
                        files: part.to_vec(),
                    },
                    PATIENT,
                )?
                .present,
            );
        }
        Ok(out)
    }

    /// Mengirim satu file sampai NAS memastikan isinya. Melanjutkan kiriman yang pernah terputus.
    /// `go` dipanggil dengan jumlah byte yang sudah sampai, dan menghentikan kiriman kalau salah.
    /// Mengembalikan letaknya di NAS.
    pub fn send_file<R: Read + Seek>(
        &self,
        src: &mut R,
        start: &UploadStart,
        mut go: impl FnMut(u64) -> bool,
    ) -> Result<String> {
        let (mut at, mut most) = match self.post("uploads", start, PATIENT)? {
            UploadState::Stored { path } => return Ok(path),
            UploadState::Checking => (start.size, CHUNK),
            UploadState::Partial { offset, chunk } => (offset, chunk.max(1)),
        };
        most = most.min(CHUNK);
        // Mulai kecil supaya jaringan lambat tetap maju, lalu membesar menurut kecepatannya.
        let mut size = u64::from(most.min(1 << 20));
        let mut turns = 0;
        loop {
            while at < start.size {
                let n = size.min(start.size - at);
                src.seek(SeekFrom::Start(at)).map_err(Fault::File)?;
                let began = Instant::now();
                let mut piece = Piece {
                    src,
                    left: n,
                    at,
                    go: &mut go,
                };
                let path = format!("uploads/{}?offset={at}", start.sha256);
                let sent = self.send(
                    "PATCH",
                    &path,
                    "application/octet-stream",
                    Some(n),
                    SendBody::from_reader(&mut piece),
                    NORMAL,
                );
                match sent.and_then(Self::json::<Offset>) {
                    Ok(o) if o.offset > at => at = o.offset,
                    Ok(_) => return Err(Fault::NotPotretku),
                    Err(Fault::Refused {
                        code,
                        offset: Some(real),
                        ..
                    }) if code == code::OFFSET && turns < 5 => {
                        turns += 1;
                        at = real;
                        continue;
                    }
                    Err(e) => return Err(e),
                }
                let speed = n as f64 / began.elapsed().as_secs_f64().max(0.001);
                size = ((speed * 6.0) as u64)
                    .clamp(256 << 10, u64::from(most).max(256 << 10))
                    .min(u64::from(most));
            }
            if !go(at) {
                return Err(Fault::Stopped);
            }
            match self.post(&format!("uploads/{}/finish", start.sha256), &(), NORMAL) {
                Ok(UploadState::Stored { path }) => return Ok(path),
                Ok(UploadState::Checking) => std::thread::sleep(Duration::from_millis(300)),
                Ok(UploadState::Partial { offset, .. }) if turns < 5 => {
                    (turns, at) = (turns + 1, offset)
                }
                Err(Fault::Refused {
                    code,
                    offset: Some(real),
                    ..
                }) if code == code::OFFSET && turns < 5 => (turns, at) = (turns + 1, real),
                Ok(_) => return Err(Fault::NotPotretku),
                Err(e) => return Err(e),
            }
        }
    }

    // --- Membaca pustaka ---

    pub fn photos(&self, after: i64) -> Result<PhotoPage> {
        self.get(&format!("photos?after={after}&limit={PHOTOS_MAX}"))
    }

    /// Isi asli mulai dari `from`.
    pub fn open_file(&self, sha256: &str, from: u64) -> Result<impl Read + Send + 'static> {
        let mut r = ureq::http::Request::builder().uri(self.url(&format!("photos/{sha256}/file")));
        if let Some(k) = &self.key {
            r = r.header("authorization", k);
        }
        if from > 0 {
            r = r.header("range", format!("bytes={from}-"));
        }
        let r = r.body(()).map_err(|_| Fault::NotPotretku)?;
        let r = self
            .agent
            .configure_request(r)
            .timeout_recv_response(Some(NORMAL))
            .timeout_per_read(Some(NORMAL))
            .build();
        let r = self.agent.run(r)?;
        match r.status() {
            StatusCode::OK if from == 0 => Ok(r.into_body().into_reader()),
            StatusCode::PARTIAL_CONTENT => Ok(r.into_body().into_reader()),
            StatusCode::UNAUTHORIZED => Err(Fault::Unpaired),
            s => Err(Fault::Refused {
                code: code::NOT_FOUND.into(),
                message: format!("NAS menjawab {s}"),
                offset: None,
            }),
        }
    }

    /// `size` adalah `small` atau `medium`. `None` kalau belum ada yang membuatnya.
    pub fn thumb(&self, sha256: &str, size: &str) -> Result<Option<Vec<u8>>> {
        match self.send(
            "GET",
            &format!("photos/{sha256}/thumb/{size}"),
            "",
            None,
            SendBody::none(),
            NORMAL,
        ) {
            Ok(mut r) => Ok(Some(
                r.body_mut()
                    .with_config()
                    .limit(THUMB_MAX as u64)
                    .read_to_vec()?,
            )),
            Err(e) if e.is(code::NOT_FOUND) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn put_thumb(&self, sha256: &str, size: &str, image: &[u8]) -> Result<()> {
        let (path, n) = (format!("photos/{sha256}/thumb/{size}"), image.len() as u64);
        self.send(
            "PUT",
            &path,
            "application/octet-stream",
            Some(n),
            SendBody::from_reader(&mut { image }),
            NORMAL,
        )
        .map(drop)
    }

    // --- Catatan perubahan ---

    pub fn changes(&self, after: i64) -> Result<ChangePage> {
        self.get(&format!("changes?after={after}&limit={CHANGES_MAX}"))
    }

    pub fn put_changes(&self, list: Vec<ChangeIn>) -> Result<i64> {
        let mut next = 0;
        for part in list.chunks(CHANGES_MAX) {
            next = self
                .post::<Next>(
                    "changes",
                    &ChangeBatch {
                        changes: part.to_vec(),
                    },
                    NORMAL,
                )?
                .next;
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alamat_yang_diketik() {
        let ok = |s: &str| clean_address(s).unwrap();
        assert_eq!(ok("NAS.contoh.ts.net/"), "https://nas.contoh.ts.net");
        assert_eq!(
            ok(" https://nas.contoh.ts.net:8443/pasang#AB "),
            "https://nas.contoh.ts.net:8443"
        );
        assert_eq!(ok("http://127.0.0.1:8470"), "http://127.0.0.1:8470");
        assert!(matches!(
            clean_address("http://nas.contoh.ts.net"),
            Err(Fault::Insecure)
        ));
        assert!(matches!(
            clean_address("http://127.0.0.1.jahat.com"),
            Err(Fault::Insecure)
        ));
        assert!(matches!(
            clean_address("http://127.0.0.1@jahat.com"),
            Err(Fault::NotPotretku)
        ));
        assert!(matches!(clean_address("  "), Err(Fault::NotPotretku)));
    }

    #[test]
    fn tautan_qr() {
        let want = Some((
            "https://nas.contoh.ts.net".to_string(),
            "ABCD-2345".to_string(),
        ));
        assert_eq!(
            read_link("https://nas.contoh.ts.net/pasang#ABCD-2345"),
            want
        );
        assert_eq!(
            read_link("potretku://pasang?alamat=https%3A%2F%2Fnas.contoh.ts.net&kode=ABCD-2345"),
            want
        );
        assert_eq!(read_link("https://contoh.com/"), None);
        assert_eq!(unescape("%zz%4"), "%zz%4");
        assert_eq!(unescape("é%C3%A9"), "éé");
    }
}
