//! Mengukur pengelompokan: tiap baris "<orang> <foto> <mutu> <128 angka>". Dicetak nomor kelompok tiap baris.
fn main() {
    let batch: usize = std::env::args().nth(2).map_or(1000, |v| v.parse().unwrap());
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let t = std::time::Instant::now();
    for g in potretku_core::try_grouping(&text, batch) {
        println!("{g}");
    }
    eprintln!("{:.2} dtk", t.elapsed().as_secs_f32());
}
