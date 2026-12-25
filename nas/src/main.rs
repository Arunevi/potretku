use std::io::{IsTerminal, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use potretku_nas::api;
use potretku_nas::config::Config;
use potretku_nas::service::Nas;

const HELP: &str = "Layanan Potretku untuk NAS

potretku-nas                  menjalankan layanan
potretku-nas kode             membuat kode untuk memasangkan satu perangkat
potretku-nas terima-tujuan    memakai folder tujuan yang sekarang, setelah sengaja diganti
potretku-nas sehat            memeriksa apakah layanannya menjawab";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let cfg = Config::from_env()?;
    let command = std::env::args().nth(1);
    match command.as_deref() {
        None => serve(cfg),
        Some("sehat") => healthy(cfg.port),
        Some("kode") => {
            let nas = Nas::open(cfg)?;
            show_code(&nas, Some(60))
        }
        Some("terima-tujuan") => {
            let nas = Nas::open(cfg)?;
            nas.accept_target().map_err(|p| p.message)?;
            println!("Folder tujuan diterima.");
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}

fn healthy(port: u16) -> Result<(), String> {
    let ask = || -> std::io::Result<String> {
        let mut s = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            Duration::from_secs(3),
        )?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.write_all(b"GET /v1/hello HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut r = String::new();
        s.read_to_string(&mut r)?;
        Ok(r)
    };
    match ask() {
        Ok(r) if r.starts_with("HTTP/1.1 200") => Ok(()),
        Ok(_) => Err("Layanannya menjawab, tapi tidak sehat.".into()),
        Err(e) => Err(format!("Layanannya tidak menjawab: {e}")),
    }
}

/// Menampilkan kode dan QR-nya di log. QR hanya bisa dibuat kalau alamat NAS sudah diisi.
fn show_code(nas: &Nas, minutes: Option<i64>) -> Result<(), String> {
    let code = nas.new_code(minutes).map_err(|p| p.message)?;
    println!("\nPasangkan perangkat ke {}", nas.cfg.name);
    if let Some(a) = &nas.cfg.address {
        let link = format!("{a}/pasang#{code}");
        if let Ok(q) = qrcode::QrCode::new(&link) {
            let q = q.render::<qrcode::render::unicode::Dense1x2>().build();
            // Di terminal yang latarnya gelap, gambarnya dibuat hitam di atas putih supaya bisa dipindai.
            let (on, off) = if std::io::stdout().is_terminal() {
                ("\x1b[30;107m", "\x1b[0m")
            } else {
                ("", "")
            };
            q.lines().for_each(|l| println!("{on}{l}{off}"));
        }
        println!("Pindai gambar di atas dengan kamera HP, atau buka: {link}");
        println!("Alamat : {a}");
    }
    println!("Kode   : {code}");
    println!("Kode ini untuk satu perangkat saja.\n");
    Ok(())
}

fn serve(cfg: Config) -> Result<(), String> {
    println!("Potretku NAS {}", env!("CARGO_PKG_VERSION"));
    println!(
        "Foto baru disimpan di {}, disisakan {} GB",
        cfg.target.display(),
        cfg.reserve >> 30
    );
    for (n, _) in &cfg.old {
        println!("Foto lama, hanya dibaca: {n}");
    }
    let port = cfg.port;
    let nas = Nas::open(cfg)?;
    if nas.target_ready().is_ok() {
        api::log_space(&nas);
    }
    if nas.no_devices().map_err(|p| p.message)? {
        // Kode dari sebelum layanan dinyalakan ulang tidak berlaku lagi.
        nas.clear_codes().map_err(|p| p.message)?;
        show_code(&nas, None)?;
    }
    let bg = nas.clone();
    std::thread::Builder::new()
        .name("latar".into())
        .spawn(move || background(&bg))
        .map_err(|e| e.to_string())?;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
            .await
            .map_err(|e| format!("Port {port} tidak bisa dipakai: {e}"))?;
        println!("Siap di port {port}");
        axum::serve(l, api::router(nas))
            .with_graceful_shutdown(stop())
            .await
            .map_err(|e| e.to_string())
    })
}

async fn stop() {
    let mut term = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(s) => s,
        Err(_) => return std::future::pending().await,
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    // Kiriman yang sedang jalan boleh menyelesaikan potongannya, tapi tidak ditunggu lama.
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        std::process::exit(0);
    });
}

/// Mendata folder tiap enam jam, dan menghitung SHA-256 foto lama sedikit demi sedikit.
fn background(nas: &Arc<Nas>) {
    let _ = rustix::process::nice(19);
    let mut last: Option<Instant> = None;
    loop {
        if last.is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600)) {
            if let Err(p) = nas.scan().and_then(|()| nas.discard_old()) {
                eprintln!("Pendataan gagal: {}", p.message);
                std::thread::sleep(Duration::from_secs(60));
            }
            last = Some(Instant::now());
        }
        match nas.hash_one() {
            Ok(true) => {}
            Ok(false) => std::thread::sleep(Duration::from_secs(30)),
            Err(p) => {
                eprintln!("Foto lama gagal dihitung: {}", p.message);
                std::thread::sleep(Duration::from_secs(60));
            }
        }
    }
}
