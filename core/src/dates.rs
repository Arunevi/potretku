//! Hitungan tanggal sederhana (kalender Gregorian, tanpa zona waktu).

/// Jumlah hari sejak 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn days_in_month(y: i64, m: u32) -> u32 {
    let next = if m == 12 {
        days_from_civil(y + 1, 1, 1)
    } else {
        days_from_civil(y, m + 1, 1)
    };
    (next - days_from_civil(y, m, 1)) as u32
}

fn valid(y: i64, m: u32, d: u32) -> bool {
    (1990..=2099).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)
}

/// Menebak waktu lokal dari nama file, misalnya `IMG_20220817_101530.jpg`,
/// `IMG-20220817-WA0001.jpg`, atau `Screenshot_2022-08-17-10-15-30.png`.
pub fn from_file_name(name: &str) -> Option<i64> {
    let b = name.as_bytes();
    let mut runs: Vec<(usize, &str)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            runs.push((s, &name[s..i]));
        } else {
            i += 1;
        }
    }
    let num = |s: &str| s.parse::<i64>().unwrap_or(-1);
    let clock = |rest: &[(usize, &str)]| -> i64 {
        let digits: String = rest.iter().take(3).map(|r| r.1).collect();
        if digits.len() < 6
            || !rest
                .first()
                .is_some_and(|r| r.1.len() == 2 || r.1.len() >= 6)
        {
            return 12 * 3600;
        }
        let (h, m, s) = (num(&digits[0..2]), num(&digits[2..4]), num(&digits[4..6]));
        if h < 24 && m < 60 && s < 60 {
            h * 3600 + m * 60 + s
        } else {
            12 * 3600
        }
    };
    for (k, (_, r)) in runs.iter().enumerate() {
        if r.len() == 8 || r.len() == 14 {
            let (y, m, d) = (num(&r[0..4]), num(&r[4..6]) as u32, num(&r[6..8]) as u32);
            if valid(y, m, d) {
                let t = if r.len() == 14 {
                    clock(&[(0, &r[8..14])])
                } else {
                    clock(&runs[k + 1..])
                };
                return Some(days_from_civil(y, m, d) * 86_400 + t);
            }
        }
        if r.len() == 4
            && k + 2 < runs.len()
            && runs[k + 1].1.len() == 2
            && runs[k + 2].1.len() == 2
        {
            let (y, m, d) = (num(r), num(runs[k + 1].1) as u32, num(runs[k + 2].1) as u32);
            if valid(y, m, d) {
                return Some(days_from_civil(y, m, d) * 86_400 + clock(&runs[k + 3..]));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bolak_balik() {
        for z in (-200_000..200_000).step_by(17) {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
    }

    #[test]
    fn nama_file() {
        let at = |y, m, d, h: i64, i: i64, s: i64| {
            Some(days_from_civil(y, m, d) * 86_400 + h * 3600 + i * 60 + s)
        };
        assert_eq!(
            from_file_name("IMG_20220817_101530.jpg"),
            at(2022, 8, 17, 10, 15, 30)
        );
        assert_eq!(
            from_file_name("IMG_20220817_101530123_HDR.jpg"),
            at(2022, 8, 17, 10, 15, 30)
        );
        assert_eq!(
            from_file_name("IMG-20220817-WA0001.jpg"),
            at(2022, 8, 17, 12, 0, 0)
        );
        assert_eq!(
            from_file_name("Screenshot_2022-08-17-10-15-30-123_com.app.png"),
            at(2022, 8, 17, 10, 15, 30)
        );
        assert_eq!(
            from_file_name("VID20220817101530.mp4"),
            at(2022, 8, 17, 10, 15, 30)
        );
        assert_eq!(from_file_name("1660706130000.jpg"), None);
        assert_eq!(from_file_name("liburan.jpg"), None);
        assert_eq!(from_file_name("IMG_20221399.jpg"), None);
    }
}
