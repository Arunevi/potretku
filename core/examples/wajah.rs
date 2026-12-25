//! Mengukur pengenal wajah: `wajah <file>`, isinya u32 lebar, u32 tinggi, lalu RGBA, berulang.
use std::{io::Read, time::Instant};

fn main() {
    let mut f = std::fs::File::open(std::env::args().nth(1).expect("nama file")).unwrap();
    let finder = potretku_core::FaceFinder::new();
    let mut head = [0u8; 8];
    let mut n = 0;
    while f.read_exact(&mut head).is_ok() {
        let int = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
        let (w, h) = (int(0), int(4));
        let mut px = vec![0u8; (w * h * 4) as usize];
        f.read_exact(&mut px).unwrap();
        let t = Instant::now();
        let v = finder.find(px, w, h);
        eprintln!("{n} {w}x{h} {} wajah {:.0} ms", v.len(), t.elapsed().as_secs_f32() * 1e3);
        for x in v {
            let a = x.area;
            let print: Vec<String> = x.print.iter().map(|b| (*b as i8).to_string()).collect();
            println!("{n} {} {} {} {} {} {} {}", a.x, a.y, a.w, a.h, x.score, x.quality, print.join(" "));
        }
        n += 1;
    }
}
