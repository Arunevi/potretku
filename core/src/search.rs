//! Pencarian bebas: "video jepang 2022", "bandung agustus", "favorit tahun lalu".

use crate::dates::{civil_from_days, days_from_civil, days_in_month};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ChipKind {
    Date,
    Place,
    Type,
    Album,
    Text,
}

/// Bagian pencarian yang dikenali, ditampilkan sebagai kepingan di layar Cari.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Chip {
    pub kind: ChipKind,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    /// Rentang hari, kedua ujung ikut.
    Days(i64, i64),
    /// Bulan yang sama di tahun mana pun.
    Month(u32),
    Video,
    Photo,
    Favorite,
    Screenshot,
    Motion,
    Places(Vec<i64>),
    Album(i64),
    Folder(i64),
    Text(String),
}

/// Nama yang bisa dicari, sudah lewat `fold`.
pub struct Names {
    pub places: Vec<(String, String, Vec<i64>)>,
    pub albums: Vec<(String, String, i64)>,
    pub folders: Vec<(String, String, i64)>,
}

pub const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

fn month(w: &str) -> Option<u32> {
    const EN: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    const SHORT: [(&str, u32); 17] = [
        ("jan", 1),
        ("feb", 2),
        ("mar", 3),
        ("apr", 4),
        ("jun", 6),
        ("jul", 7),
        ("agu", 8),
        ("ags", 8),
        ("agt", 8),
        ("aug", 8),
        ("sep", 9),
        ("sept", 9),
        ("okt", 10),
        ("oct", 10),
        ("nov", 11),
        ("des", 12),
        ("dec", 12),
    ];
    (0..12)
        .find(|&i| MONTHS[i].eq_ignore_ascii_case(w) || EN[i] == w)
        .map(|i| i as u32 + 1)
        .or_else(|| SHORT.iter().find(|s| s.0 == w).map(|s| s.1))
}

/// Huruf kecil tanpa tanda baca dan aksen, supaya "Kyōto" ketemu dengan "kyoto".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let r = match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'ı' => 'i',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ç' | 'ć' | 'č' => 'c',
            'ñ' | 'ń' | 'ň' => 'n',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ğ' => 'g',
            'ł' => 'l',
            'ý' | 'ÿ' => 'y',
            'đ' | 'ḑ' => 'd',
            'ţ' | 'ț' | 'ť' => 't',
            '\'' | '’' | '‘' | 'ʻ' => continue,
            c if c.is_alphanumeric() || c == '_' => c,
            _ => ' ',
        };
        if r != ' ' || !out.ends_with(' ') {
            out.push(r);
        }
    }
    out.trim().to_string()
}

fn show_day(d: i64) -> String {
    let (y, m, day) = civil_from_days(d);
    format!("{day} {} {y}", MONTHS[m as usize - 1])
}

pub fn parse(query: &str, today: i64, names: &Names) -> Vec<(Term, Chip)> {
    let folded = fold(query);
    let w: Vec<&str> = folded.split(' ').filter(|s| !s.is_empty()).collect();
    let mut out: Vec<(Term, Chip)> = Vec::new();
    let mut text: Vec<&str> = Vec::new();
    let chip = |kind, label: &str| Chip {
        kind,
        label: label.to_string(),
    };
    let (ty, tm, _) = civil_from_days(today);
    let year = |s: &str| {
        s.parse::<i64>()
            .ok()
            .filter(|y| s.len() == 4 && (1970..=2099).contains(y))
    };
    let month_span = |y: i64, m: u32| {
        (
            days_from_civil(y, m, 1),
            days_from_civil(y, m, 1) + i64::from(days_in_month(y, m)) - 1,
        )
    };
    let mut i = 0;
    while i < w.len() {
        let two = (w[i], w.get(i + 1).copied().unwrap_or(""));
        // Rentang relatif.
        let monday = today - (today + 3).rem_euclid(7);
        let prev = if tm == 1 { (ty - 1, 12) } else { (ty, tm - 1) };
        let rel = match two {
            ("hari", "ini") => Some((today, today, "Hari ini", 2)),
            ("kemarin", _) => Some((today - 1, today - 1, "Kemarin", 1)),
            ("minggu", "ini") => Some((monday, monday + 6, "Minggu ini", 2)),
            ("minggu", "lalu" | "kemarin") => Some((monday - 7, monday - 1, "Minggu lalu", 2)),
            ("bulan", "ini") => Some((month_span(ty, tm).0, month_span(ty, tm).1, "Bulan ini", 2)),
            ("bulan", "lalu" | "kemarin") => Some((
                month_span(prev.0, prev.1).0,
                month_span(prev.0, prev.1).1,
                "Bulan lalu",
                2,
            )),
            ("tahun", "ini") => Some((
                days_from_civil(ty, 1, 1),
                days_from_civil(ty, 12, 31),
                "Tahun ini",
                2,
            )),
            ("tahun", "lalu" | "kemarin") => Some((
                days_from_civil(ty - 1, 1, 1),
                days_from_civil(ty - 1, 12, 31),
                "Tahun lalu",
                2,
            )),
            _ => None,
        };
        if let Some((a, b, label, n)) = rel {
            out.push((Term::Days(a, b), chip(ChipKind::Date, label)));
            i += n;
            continue;
        }
        // Tempat, album, dan folder: ambil nama terpanjang yang cocok.
        // Didahulukan dari tanggal kecuali katanya memang nama bulan atau tahun.
        let date_word = month(w[i]).is_some() || year(w[i]).is_some();
        if !date_word && let Some((n, t, c)) = longest(&w[i..], names) {
            out.push((t, c));
            i += n;
            continue;
        }
        // "17 agustus 2022", "agustus 2022", "agustus", "2022".
        let day = w[i]
            .parse::<u32>()
            .ok()
            .filter(|d| (1..=31).contains(d) && w[i].len() <= 2);
        if let (Some(d), Some(m)) = (day, w.get(i + 1).and_then(|s| month(s))) {
            let y = w.get(i + 2).and_then(|s| year(s));
            let guess = y.unwrap_or(if days_from_civil(ty, m, d.min(28)) > today {
                ty - 1
            } else {
                ty
            });
            if d <= days_in_month(guess, m) {
                let at = days_from_civil(guess, m, d);
                out.push((Term::Days(at, at), chip(ChipKind::Date, &show_day(at))));
                i += if y.is_some() { 3 } else { 2 };
                continue;
            }
        }
        if let Some(m) = month(w[i]) {
            if let Some(y) = w.get(i + 1).and_then(|s| year(s)) {
                let (a, b) = month_span(y, m);
                out.push((
                    Term::Days(a, b),
                    chip(ChipKind::Date, &format!("{} {y}", MONTHS[m as usize - 1])),
                ));
                i += 2;
            } else {
                out.push((Term::Month(m), chip(ChipKind::Date, MONTHS[m as usize - 1])));
                i += 1;
            }
            continue;
        }
        if let Some(y) = year(w[i]) {
            out.push((
                Term::Days(days_from_civil(y, 1, 1), days_from_civil(y, 12, 31)),
                chip(ChipKind::Date, w[i]),
            ));
            i += 1;
            continue;
        }
        let kind = match two {
            ("tangkapan", "layar") => Some((Term::Screenshot, "Tangkapan layar", 2)),
            ("foto", "bergerak") => Some((Term::Motion, "Foto bergerak", 2)),
            ("screenshot" | "screenshots" | "ss", _) => {
                Some((Term::Screenshot, "Tangkapan layar", 1))
            }
            ("video" | "videos", _) => Some((Term::Video, "Video", 1)),
            ("foto" | "photo" | "photos" | "gambar", _) => Some((Term::Photo, "Foto", 1)),
            ("favorit" | "favorite" | "favorites" | "suka", _) => {
                Some((Term::Favorite, "Favorit", 1))
            }
            _ => None,
        };
        if let Some((t, label, n)) = kind {
            out.push((t, chip(ChipKind::Type, label)));
            i += n;
            continue;
        }
        if !matches!(
            w[i],
            "di" | "ke"
                | "dari"
                | "pada"
                | "bulan"
                | "tahun"
                | "tanggal"
                | "tgl"
                | "yang"
                | "dan"
                | "saat"
                | "waktu"
        ) {
            text.push(w[i]);
        }
        i += 1;
    }
    for t in text {
        out.push((Term::Text(t.to_string()), chip(ChipKind::Text, t)));
    }
    out
}

fn longest(w: &[&str], names: &Names) -> Option<(usize, Term, Chip)> {
    for n in (1..=w.len().min(5)).rev() {
        let s = w[..n].join(" ");
        if let Some(p) = names.places.iter().find(|p| p.0 == s) {
            return Some((
                n,
                Term::Places(p.2.clone()),
                Chip {
                    kind: ChipKind::Place,
                    label: p.1.clone(),
                },
            ));
        }
        if let Some(a) = names.albums.iter().find(|a| a.0 == s) {
            return Some((
                n,
                Term::Album(a.2),
                Chip {
                    kind: ChipKind::Album,
                    label: a.1.clone(),
                },
            ));
        }
        if let Some(f) = names
            .folders
            .iter()
            .find(|f| f.0 == s && !matches!(s.as_str(), "video" | "screenshots" | "screenshot"))
        {
            return Some((
                n,
                Term::Folder(f.2),
                Chip {
                    kind: ChipKind::Album,
                    label: f.1.clone(),
                },
            ));
        }
    }
    // Kata terakhir boleh belum selesai diketik.
    if w.len() == 1 && w[0].chars().count() >= 3 && month(w[0]).is_none() {
        let hit: Vec<_> = names
            .places
            .iter()
            .filter(|p| p.0.starts_with(w[0]))
            .collect();
        if let Some(first) = hit.first() {
            let mut ids: Vec<i64> = hit.iter().flat_map(|p| p.2.iter().copied()).collect();
            ids.sort_unstable();
            ids.dedup();
            let label = if hit.len() == 1 {
                first.1.clone()
            } else {
                format!("{} dan {} lagi", first.1, hit.len() - 1)
            };
            return Some((
                1,
                Term::Places(ids),
                Chip {
                    kind: ChipKind::Place,
                    label,
                },
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let p = |a: &str, b: &str, v: &[i64]| (a.to_string(), b.to_string(), v.to_vec());
        Names {
            places: vec![
                p("bandung", "Bandung", &[1]),
                p("jepang", "Jepang", &[2, 3]),
                p("japan", "Jepang", &[2, 3]),
                p("jawa barat", "Jawa Barat", &[1]),
            ],
            albums: vec![("liburan bali".into(), "Liburan Bali".into(), 9)],
            folders: vec![("whatsapp images".into(), "WhatsApp Images".into(), 77)],
        }
    }
    const NOW: i64 = 20_812; // 25 Desember 2026

    fn run(q: &str) -> Vec<Term> {
        parse(q, NOW, &names()).into_iter().map(|t| t.0).collect()
    }
    fn span(y: i64, m: u32, d: u32, y2: i64, m2: u32, d2: u32) -> Term {
        Term::Days(days_from_civil(y, m, d), days_from_civil(y2, m2, d2))
    }

    #[test]
    fn gabungan() {
        assert_eq!(civil_from_days(NOW), (2026, 12, 25));
        assert_eq!(
            run("video Japan 2022"),
            vec![
                Term::Video,
                Term::Places(vec![2, 3]),
                span(2022, 1, 1, 2022, 12, 31)
            ]
        );
        assert_eq!(
            run("foto di Bandung, agustus"),
            vec![Term::Photo, Term::Places(vec![1]), Term::Month(8)]
        );
        assert_eq!(run("17 agustus 2022"), vec![span(2022, 8, 17, 2022, 8, 17)]);
        assert_eq!(
            run("jawa barat bulan lalu"),
            vec![Term::Places(vec![1]), span(2026, 11, 1, 2026, 11, 30)]
        );
        assert_eq!(run("liburan bali"), vec![Term::Album(9)]);
        assert_eq!(
            run("whatsapp images favorit"),
            vec![Term::Folder(77), Term::Favorite]
        );
        assert_eq!(
            run("tangkapan layar minggu ini"),
            vec![Term::Screenshot, span(2026, 12, 21, 2026, 12, 27)]
        );
        assert_eq!(run("IMG_2022"), vec![Term::Text("img_2022".into())]);
        assert_eq!(run("band"), vec![Term::Places(vec![1])]);
        assert_eq!(
            run("31 februari"),
            vec![Term::Month(2), Term::Text("31".into())]
        );
        assert!(run("   ").is_empty());
    }

    #[test]
    fn aksen() {
        assert_eq!(fold("  Kyōto–Shi "), "kyoto shi");
        assert_eq!(fold("Ma'rang"), "marang");
    }
}
