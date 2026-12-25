//! Membaca lokasi dan data kamera langsung dari isi file.

use std::io::{BufReader, Read, Seek, SeekFrom};

use crate::geo;

#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct Meta {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// Waktu lokal saat foto diambil, detik sejak 1970 seolah-olah UTC.
    pub taken_local: Option<i64>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub f_number: Option<f32>,
    pub exposure: Option<String>,
    pub focal_mm: Option<f32>,
    pub motion: bool,
}

pub fn read<R: Read + Seek>(mut src: R, mime: &str) -> Meta {
    if mime.starts_with("video/") {
        return video(&mut src).unwrap_or_default();
    }
    let motion = if mime == "image/jpeg" || mime == "image/heic" {
        is_motion(&mut src)
    } else {
        false
    };
    let mut m = if src.seek(SeekFrom::Start(0)).is_ok() {
        image(src)
    } else {
        Meta::default()
    };
    m.motion = motion;
    m
}

/// Ukuran gambar atau video setelah ditegakkan, dan panjang videonya.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shape {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
}

pub fn shape<R: Read + Seek>(mut src: R, mime: &str) -> Shape {
    if mime.starts_with("video/") {
        return video_shape(&mut src).unwrap_or_default();
    }
    let turned = src.seek(SeekFrom::Start(0)).is_ok() && {
        let mut reader = exif::Reader::new();
        reader.continue_on_error(true);
        let ex = match reader.read_from_container(&mut BufReader::new(&mut src)) {
            Ok(e) => Some(e),
            Err(exif::Error::PartialResult(p)) => Some(p.into_inner().0),
            Err(_) => None,
        };
        ex.and_then(|e| {
            e.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
                .value
                .get_uint(0)
        })
        .is_some_and(|o| (5..=8).contains(&o))
    };
    if src.seek(SeekFrom::Start(0)).is_err() {
        return Shape::default();
    }
    let Ok(s) = imagesize::reader_size(BufReader::new(src)) else {
        return Shape::default();
    };
    let (w, h) = if turned {
        (s.height, s.width)
    } else {
        (s.width, s.height)
    };
    Shape {
        width: u32::try_from(w).ok(),
        height: u32::try_from(h).ok(),
        duration_ms: None,
    }
}

fn image<R: Read + Seek>(src: R) -> Meta {
    use exif::{In, Tag, Value};
    let mut m = Meta::default();
    let mut reader = exif::Reader::new();
    reader.continue_on_error(true);
    let ex = match reader.read_from_container(&mut BufReader::new(src)) {
        Ok(e) => e,
        Err(exif::Error::PartialResult(p)) => p.into_inner().0,
        Err(_) => return m,
    };
    let field = |t| ex.get_field(t, In::PRIMARY).map(|f| &f.value);
    let coord = |t: Tag, r: Tag, neg: u8| -> Option<f64> {
        let Value::Rational(v) = field(t)? else {
            return None;
        };
        if v.is_empty() || v.iter().any(|x| x.denom == 0) {
            return None;
        }
        let deg: f64 = v
            .iter()
            .take(3)
            .zip([1.0, 60.0, 3600.0])
            .map(|(x, k)| x.to_f64() / k)
            .sum();
        let sign = match field(r) {
            Some(Value::Ascii(a)) => a
                .first()
                .and_then(|s| s.first())
                .is_some_and(|c| c.eq_ignore_ascii_case(&neg)),
            _ => false,
        };
        Some(if sign { -deg } else { deg })
    };
    if let (Some(lat), Some(lon)) = (
        coord(Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S'),
        coord(Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W'),
    ) && geo::valid(lat, lon)
    {
        m.lat = Some(lat);
        m.lon = Some(lon);
    }
    let ascii = |t| match field(t) {
        Some(Value::Ascii(a)) => a.first().map(|s| clean(s)).filter(|s| !s.is_empty()),
        _ => None,
    };
    m.taken_local = ascii(Tag::DateTimeOriginal)
        .or_else(|| ascii(Tag::DateTime))
        .and_then(|s| {
            let d = exif::DateTime::from_ascii(s.as_bytes()).ok()?;
            if !(1970..=2099).contains(&d.year)
                || !(1..=12).contains(&d.month)
                || !(1..=31).contains(&d.day)
            {
                return None;
            }
            Some(
                crate::dates::days_from_civil(d.year.into(), d.month.into(), d.day.into()) * 86_400
                    + i64::from(d.hour) * 3600
                    + i64::from(d.minute) * 60
                    + i64::from(d.second),
            )
        });
    let (make, model) = (ascii(Tag::Make), ascii(Tag::Model));
    m.camera = match (make, model) {
        (Some(a), Some(b)) if b.to_lowercase().starts_with(&a.to_lowercase()) => Some(b),
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => b.or(a),
    };
    m.lens = ascii(Tag::LensModel);
    m.iso = field(Tag::PhotographicSensitivity).and_then(|v| v.get_uint(0));
    let rational = |t| match field(t) {
        Some(Value::Rational(v)) => v.first().filter(|r| r.denom != 0).copied(),
        _ => None,
    };
    m.f_number = rational(Tag::FNumber).map(|r| r.to_f32());
    m.focal_mm = rational(Tag::FocalLength).map(|r| r.to_f32());
    m.exposure = rational(Tag::ExposureTime).filter(|r| r.num != 0).map(|r| {
        let s = r.to_f64();
        if s >= 0.4 {
            format!("{} dtk", (s * 10.0).round() / 10.0)
        } else {
            format!("1/{} dtk", (1.0 / s).round())
        }
    });
    m
}

fn clean(s: &[u8]) -> String {
    String::from_utf8_lossy(s)
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

/// Motion photo menyimpan video di ekor file dan menandainya di XMP bagian depan.
fn is_motion<R: Read + Seek>(src: &mut R) -> bool {
    let mut head = Vec::with_capacity(128 * 1024);
    if src.seek(SeekFrom::Start(0)).is_err() || src.take(128 * 1024).read_to_end(&mut head).is_err()
    {
        return false;
    }
    let has = |needle: &[u8]| head.windows(needle.len()).any(|w| w == needle);
    let flagged = |name: &[u8]| {
        head.windows(name.len())
            .position(|w| w == name)
            .is_some_and(|p| {
                let tail = &head[p + name.len()..(p + name.len() + 4).min(head.len())];
                tail.contains(&b'1')
            })
    };
    has(b"http://ns.adobe.com/xap/") && (flagged(b"MotionPhoto") || flagged(b"MicroVideo"))
}

/// Panjang video di ekor motion photo: posisi awal kotak `ftyp` milik MP4 yang menempel.
pub fn motion_offset<R: Read + Seek>(src: &mut R) -> Option<u64> {
    let len = src.seek(SeekFrom::End(0)).ok()?;
    const CHUNK: u64 = 1 << 20;
    let mut end = len;
    let mut buf = Vec::new();
    // Cari dari belakang, paling jauh 40 MB.
    while end > 0 && len - end < 40 * CHUNK {
        let start = end.saturating_sub(CHUNK);
        buf.clear();
        src.seek(SeekFrom::Start(start)).ok()?;
        src.by_ref()
            .take(end - start + 12)
            .read_to_end(&mut buf)
            .ok()?;
        for p in (4..buf.len().saturating_sub(4)).rev() {
            if &buf[p..p + 4] == b"ftyp" {
                let size = u32::from_be_bytes(buf[p - 4..p].try_into().unwrap());
                let at = start + p as u64 - 4;
                let brand = buf.get(p + 4..p + 8).unwrap_or_default();
                if at > 0
                    && (8..=256).contains(&size)
                    && [b"mp4", b"iso", b"M4V", b"3gp", b"avc"]
                        .iter()
                        .any(|b| brand.starts_with(*b))
                {
                    return Some(at);
                }
            }
        }
        end = start;
    }
    None
}

// --- Video MP4 dan MOV ---

struct Atom {
    kind: [u8; 4],
    body: u64,
    end: u64,
}

fn atoms<R: Read + Seek>(src: &mut R, mut at: u64, end: u64) -> Vec<Atom> {
    let mut out = Vec::new();
    while at + 8 <= end && out.len() < 4096 {
        let mut h = [0u8; 16];
        if src.seek(SeekFrom::Start(at)).is_err() || src.read_exact(&mut h[..8]).is_err() {
            break;
        }
        let mut size = u64::from(u32::from_be_bytes(h[..4].try_into().unwrap()));
        let mut head = 8;
        if size == 1 {
            if src.read_exact(&mut h[8..]).is_err() {
                break;
            }
            size = u64::from_be_bytes(h[8..].try_into().unwrap());
            head = 16;
        } else if size == 0 {
            size = end - at;
        }
        let Some(stop) = at.checked_add(size) else {
            break;
        };
        if size < head || stop > end {
            break;
        }
        out.push(Atom {
            kind: h[4..8].try_into().unwrap(),
            body: at + head,
            end: stop,
        });
        at = stop;
    }
    out
}

fn body<R: Read + Seek>(src: &mut R, a: &Atom, max: u64) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    src.seek(SeekFrom::Start(a.body)).ok()?;
    src.take((a.end - a.body).min(max))
        .read_to_end(&mut v)
        .ok()?;
    Some(v)
}

fn video<R: Read + Seek>(src: &mut R) -> Option<Meta> {
    let len = src.seek(SeekFrom::End(0)).ok()?;
    let mut m = Meta::default();
    let top = atoms(src, 0, len);
    let moov = top.iter().find(|a| &a.kind == b"moov")?;
    let inner = atoms(src, moov.body, moov.end);
    let mut spot = None;
    for a in &inner {
        match &a.kind {
            b"udta" => {
                for u in atoms(src, a.body, a.end) {
                    if &u.kind == b"\xa9xyz" {
                        let b = body(src, &u, 256)?;
                        spot = spot.or_else(|| b.get(4..).and_then(|t| iso6709(&clean(t))));
                    }
                }
            }
            b"meta" => {
                // Gaya Apple: daftar nilai teks. Cukup cari teks ISO 6709 di dalamnya.
                let b = body(src, a, 64 * 1024)?;
                if b.windows(8).any(|w| w == b"ISO6709\0") || b.windows(7).any(|w| w == b"ISO6709")
                {
                    spot = spot.or_else(|| scan_iso6709(&b));
                }
            }
            _ => {}
        }
    }
    if let Some((lat, lon)) = spot.filter(|p| geo::valid(p.0, p.1)) {
        m.lat = Some(lat);
        m.lon = Some(lon);
    }
    Some(m)
}

fn video_shape<R: Read + Seek>(src: &mut R) -> Option<Shape> {
    let len = src.seek(SeekFrom::End(0)).ok()?;
    let moov = atoms(src, 0, len)
        .into_iter()
        .find(|a| &a.kind == b"moov")?;
    let mut out = Shape::default();
    let u32_at =
        |b: &[u8], at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    for a in atoms(src, moov.body, moov.end) {
        match &a.kind {
            b"mvhd" => {
                let b = body(src, &a, 128)?;
                let (scale, long) = if b.first() == Some(&1) {
                    (
                        u32_at(&b, 20),
                        u32_at(&b, 24)
                            .zip(u32_at(&b, 28))
                            .map(|(h, l)| u64::from(h) << 32 | u64::from(l)),
                    )
                } else {
                    (u32_at(&b, 12), u32_at(&b, 16).map(u64::from))
                };
                out.duration_ms = long
                    .zip(scale.filter(|s| *s > 0))
                    .map(|(d, s)| (u128::from(d) * 1000 / u128::from(s)) as u64);
            }
            b"trak" => {
                let Some(t) = atoms(src, a.body, a.end)
                    .into_iter()
                    .find(|t| &t.kind == b"tkhd")
                else {
                    continue;
                };
                let b = body(src, &t, 128)?;
                let at = if b.first() == Some(&1) { 52 } else { 40 };
                // Matriks 3x3, lalu lebar dan tinggi. Jalur suara berukuran nol.
                let turned = u32_at(&b, at) == Some(0) && u32_at(&b, at + 4) != Some(0);
                if let (Some(w), Some(h)) = (u32_at(&b, at + 36), u32_at(&b, at + 40))
                    && w >> 16 > 0
                    && h >> 16 > 0
                {
                    let (w, h) = if turned { (h, w) } else { (w, h) };
                    (out.width, out.height) = (Some(w >> 16), Some(h >> 16));
                }
            }
            _ => {}
        }
    }
    Some(out)
}

fn scan_iso6709(b: &[u8]) -> Option<(f64, f64)> {
    let mut i = 0;
    while i < b.len() {
        if (b[i] == b'+' || b[i] == b'-') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            let stop = b[i..]
                .iter()
                .position(|c| !matches!(c, b'+' | b'-' | b'.' | b'0'..=b'9'))
                .map_or(b.len(), |p| i + p);
            if let Some(p) = std::str::from_utf8(&b[i..stop]).ok().and_then(iso6709) {
                return Some(p);
            }
            i = stop;
        } else {
            i += 1;
        }
    }
    None
}

/// Contoh: `-06.9025+107.6187/` atau `+35.6586+139.7454+035.000/`.
fn iso6709(s: &str) -> Option<(f64, f64)> {
    let s = s.trim_end_matches('/');
    let cut = s
        .char_indices()
        .skip(1)
        .find(|(_, c)| *c == '+' || *c == '-')?
        .0;
    let rest = &s[cut..];
    let stop = rest
        .char_indices()
        .skip(1)
        .find(|(_, c)| *c == '+' || *c == '-')
        .map_or(rest.len(), |x| x.0);
    if !s.starts_with(['+', '-']) || !s[..cut].contains('.') {
        return None;
    }
    Some((s[..cut].parse().ok()?, rest[..stop].parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend(kind);
        v.extend(body);
        v
    }

    #[test]
    fn lokasi_video_android() {
        let mut xyz = vec![0, 18, 0x15, 0xc7];
        xyz.extend(b"-06.9025+107.6187/");
        let f = [
            atom(b"ftyp", b"isom"),
            atom(b"mdat", &[0; 99]),
            atom(b"moov", &atom(b"udta", &atom(b"\xa9xyz", &xyz))),
        ]
        .concat();
        let m = read(Cursor::new(f), "video/mp4");
        assert_eq!((m.lat, m.lon), (Some(-6.9025), Some(107.6187)));
    }

    #[test]
    fn lokasi_video_apple() {
        let mut b = b"....com.apple.quicktime.location.ISO6709....data....".to_vec();
        b.extend(b"+35.6586+139.7454+035.000/\0\0");
        let f = [atom(b"ftyp", b"qt  "), atom(b"moov", &atom(b"meta", &b))].concat();
        let m = read(Cursor::new(f), "video/quicktime");
        assert_eq!((m.lat, m.lon), (Some(35.6586), Some(139.7454)));
    }

    #[test]
    fn ukuran_dan_panjang_video() {
        let be = |v: &[u32]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let mvhd = be(&[0, 0, 0, 600, 7500, 0]);
        // Direkam tegak: matriksnya memutar 90 derajat.
        let tkhd = be(&[
            0,
            0,
            0,
            1,
            0,
            7500,
            0,
            0,
            0,
            0,
            0,
            0x10000,
            0,
            0xffff0000,
            0,
            0,
            0,
            0,
            0x40000000,
            1920 << 16,
            1080 << 16,
        ]);
        let f = [
            atom(b"ftyp", b"isom"),
            atom(
                b"moov",
                &[atom(b"mvhd", &mvhd), atom(b"trak", &atom(b"tkhd", &tkhd))].concat(),
            ),
        ]
        .concat();
        let s = shape(Cursor::new(f), "video/mp4");
        assert_eq!(
            s,
            Shape {
                width: Some(1080),
                height: Some(1920),
                duration_ms: Some(12_500)
            }
        );
    }

    #[test]
    fn isi_rusak_tidak_panik() {
        for n in 0..400usize {
            let b: Vec<u8> = (0..n).map(|i| (i * 31 + n * 7) as u8).collect();
            for mime in ["image/jpeg", "image/heic", "video/mp4", "image/png"] {
                read(Cursor::new(b.clone()), mime);
                shape(Cursor::new(b.clone()), mime);
            }
            motion_offset(&mut Cursor::new(b));
        }
    }

    #[test]
    fn ekor_motion_photo() {
        let mut f = vec![0xffu8; 5000];
        let at = f.len() as u64;
        f.extend(atom(b"ftyp", b"mp42\0\0\0\0isom"));
        f.extend(atom(b"mdat", &[1; 2_000_000]));
        assert_eq!(motion_offset(&mut Cursor::new(f)), Some(at));
        assert_eq!(motion_offset(&mut Cursor::new(vec![0u8; 5000])), None);
    }
}
