//! Ukuran, lama, dan waktu pengambilan video MP4 dan MOV, dibaca dari kepalanya saja.

use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Info {
    pub lebar: u32,
    pub tinggi: u32,
    pub lama_ms: i64,
    /// Detik Unix. HP menulisnya dalam UTC.
    pub dibuat: Option<i64>,
    /// Detik lokal, kalau kameranya menulis zona waktunya juga.
    pub dibuat_lokal: Option<i64>,
}

struct Kotak {
    jenis: [u8; 4],
    awal: u64,
    akhir: u64,
}

fn kotak<R: Read + Seek>(r: &mut R, mut di: u64, akhir: u64) -> Vec<Kotak> {
    let mut v = vec![];
    while di + 8 <= akhir && v.len() < 1000 {
        let mut k = [0u8; 16];
        if r.seek(SeekFrom::Start(di)).is_err() || r.read_exact(&mut k[..8]).is_err() {
            break;
        }
        let mut besar = u64::from(u32::from_be_bytes(k[..4].try_into().unwrap()));
        let mut kepala = 8;
        if besar == 1 {
            if r.read_exact(&mut k[8..]).is_err() {
                break;
            }
            besar = u64::from_be_bytes(k[8..].try_into().unwrap());
            kepala = 16;
        } else if besar == 0 {
            besar = akhir - di;
        }
        let Some(ujung) = di
            .checked_add(besar)
            .filter(|u| besar >= kepala && *u <= akhir)
        else {
            break;
        };
        v.push(Kotak {
            jenis: k[4..8].try_into().unwrap(),
            awal: di + kepala,
            akhir: ujung,
        });
        di = ujung;
    }
    v
}

fn isi<R: Read + Seek>(r: &mut R, k: &Kotak, maks: u64) -> Vec<u8> {
    let mut v = vec![];
    if r.seek(SeekFrom::Start(k.awal)).is_ok() {
        _ = r.take((k.akhir - k.awal).min(maks)).read_to_end(&mut v);
    }
    v
}

fn u32_di(b: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(p..p + 4)?.try_into().ok()?))
}
fn u64_di(b: &[u8], p: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(p..p + 8)?.try_into().ok()?))
}

pub fn baca<R: Read + Seek>(r: &mut R) -> Info {
    let mut o = Info::default();
    let Ok(panjang) = r.seek(SeekFrom::End(0)) else {
        return o;
    };
    let Some(moov) = kotak(r, 0, panjang)
        .into_iter()
        .find(|k| &k.jenis == b"moov")
    else {
        return o;
    };
    for k in kotak(r, moov.awal, moov.akhir) {
        match &k.jenis {
            b"mvhd" => _ = kepala(&isi(r, &k, 120), &mut o),
            b"trak" if o.lebar == 0 => {
                if let Some(t) = kotak(r, k.awal, k.akhir)
                    .iter()
                    .find(|t| &t.jenis == b"tkhd")
                {
                    _ = jalur(&isi(r, t, 120), &mut o);
                }
            }
            b"meta" => {
                let b = isi(r, &k, 64 * 1024);
                o.dibuat_lokal = o.dibuat_lokal.or_else(|| tanggal_apple(&b));
            }
            _ => {}
        }
    }
    o
}

fn kepala(b: &[u8], o: &mut Info) -> Option<()> {
    let (dibuat, skala, lama) = if *b.first()? == 1 {
        (u64_di(b, 4)?, u32_di(b, 20)?, u64_di(b, 24)?)
    } else {
        (u32_di(b, 4)?.into(), u32_di(b, 12)?, u32_di(b, 16)?.into())
    };
    if skala > 0 {
        o.lama_ms = i64::try_from(lama.saturating_mul(1000) / u64::from(skala)).ok()?;
    }
    // Dihitung dari 1904. Kamera yang tidak tahu waktunya menulis nol atau tepat 1970.
    const SELISIH: i64 = 2_082_844_800;
    let t = i64::try_from(dibuat).ok()? - SELISIH;
    o.dibuat = (631_152_000..4_102_444_800).contains(&t).then_some(t);
    Some(())
}

fn jalur(b: &[u8], o: &mut Info) -> Option<()> {
    let m = if *b.first()? == 1 { 52 } else { 40 };
    let (w, h) = (u32_di(b, m + 36)? >> 16, u32_di(b, m + 40)? >> 16);
    if w > 0 && h > 0 {
        // Matriks yang memutar 90 derajat punya nol di pojok pertamanya.
        (o.lebar, o.tinggi) = if u32_di(b, m)? == 0 { (h, w) } else { (w, h) };
    }
    Some(())
}

/// Contoh: `2024-05-01T10:15:30+0700`.
fn tanggal_apple(b: &[u8]) -> Option<i64> {
    b.windows(19).find_map(|w| {
        let s = std::str::from_utf8(w).ok()?;
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S")
            .ok()
            .map(|t| t.and_utc().timestamp())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn buat(jenis: &[u8; 4], isi: &[u8]) -> Vec<u8> {
        [
            &((isi.len() + 8) as u32).to_be_bytes(),
            jenis.as_slice(),
            isi,
        ]
        .concat()
    }

    #[test]
    fn video_tegak_dari_hp() {
        let mut m = vec![0u8; 100];
        m[4..8].copy_from_slice(&(1_700_000_000u32 + 2_082_844_800).to_be_bytes());
        m[12..16].copy_from_slice(&600u32.to_be_bytes());
        m[16..20].copy_from_slice(&7500u32.to_be_bytes());
        let mut t = vec![0u8; 84];
        t[44..48].copy_from_slice(&0x10000u32.to_be_bytes());
        t[76..80].copy_from_slice(&(1920u32 << 16).to_be_bytes());
        t[80..84].copy_from_slice(&(1080u32 << 16).to_be_bytes());
        let meta = buat(b"meta", b"....creationdate....2023-11-15T05:13:20+0700");
        let f = [
            buat(b"ftyp", b"isom"),
            buat(b"mdat", &[7; 50]),
            buat(
                b"moov",
                &[buat(b"mvhd", &m), buat(b"trak", &buat(b"tkhd", &t)), meta].concat(),
            ),
        ]
        .concat();
        let i = baca(&mut Cursor::new(f));
        assert_eq!(
            i,
            Info {
                lebar: 1080,
                tinggi: 1920,
                lama_ms: 12_500,
                dibuat: Some(1_700_000_000),
                dibuat_lokal: Some(1_700_025_200)
            }
        );
    }

    #[test]
    fn isi_rusak_tidak_panik() {
        for n in 0..300usize {
            let mut b = buat(
                b"moov",
                &(0..n).map(|i| (i * 37 + n) as u8).collect::<Vec<_>>(),
            );
            baca(&mut Cursor::new(b.clone()));
            b.truncate(n);
            baca(&mut Cursor::new(b));
        }
        for n in 0..90 {
            baca(&mut Cursor::new(buat(
                b"moov",
                &[
                    buat(b"mvhd", &vec![1; n]),
                    buat(b"trak", &buat(b"tkhd", &vec![1; n])),
                ]
                .concat(),
            )));
        }
    }
}
