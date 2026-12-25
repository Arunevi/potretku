//! Tempat sampah Potretku di NAS: `<tujuan>/.potretku/sampah/<sha256>/<letak asalnya>`.
//!
//! Hanya foto di folder tujuan yang bisa dibuang, satu per satu menurut SHA-256-nya. Folder foto lama tidak pernah
//! disentuh. Isinya baru dihapus selamanya setelah `POTRETKU_SAMPAH_HARI`, dan sebelum itu bisa dikembalikan.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

use potretku_sync::wire::{Kept, TrashList, TrashReply, Trashed, code};

use crate::files::{self, Stamp, hex, unhex};
use crate::service::{NEW, Nas, Res, now, problem};
use crate::store;

const DAY: i64 = 86_400;

/// Semua file di bawah `dir`, sebagai letak yang dihitung dari `dir`.
fn inside(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = vec![];
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d)? {
            let e = e?;
            let t = e.file_type()?;
            if t.is_dir() {
                todo.push(e.path());
            } else if t.is_file()
                && let Ok(p) = e.path().strip_prefix(dir)
            {
                out.push(p.to_path_buf());
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Menghapus folder yang sudah kosong, dari dalam ke luar. Folder yang masih berisi dibiarkan.
fn drop_empty(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            drop_empty(&e.path());
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Memindahkan tanpa menimpa. Kalau namanya sudah dipakai, diberi akhiran. Mengembalikan letak barunya.
fn move_to(from: &Path, to: &Path) -> io::Result<PathBuf> {
    let (dir, name) = (to.parent().unwrap_or(Path::new("/")), to.file_name().unwrap_or_default().to_string_lossy().into_owned());
    fs::create_dir_all(dir)?;
    for n in 1..10_000 {
        let p = dir.join(files::numbered(&name, n));
        match files::place(from, &p) {
            Ok(()) => {
                files::sync_dir(dir);
                return Ok(p);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

impl Nas {
    fn trash_dir(&self) -> PathBuf {
        self.work().join("sampah")
    }

    /// Mengerjakan satu per satu, supaya satu foto yang gagal tidak menahan yang lain.
    fn each(&self, list: &[String], one: impl Fn(&[u8; 32]) -> Res<()>) -> Res<TrashReply> {
        self.target_ready()?;
        let mut out = TrashReply::default();
        for s in list {
            let sha = unhex(s).ok_or_else(|| problem(code::BAD_REQUEST, "SHA-256 tidak sah."))?;
            match one(&sha) {
                Ok(()) => out.done.push(s.clone()),
                Err(p) => out.kept.push(Kept { sha256: s.clone(), why: p.message }),
            }
        }
        Ok(out)
    }

    pub fn trash(&self, list: &[String]) -> Res<TrashReply> {
        self.each(list, |sha| self.trash_one(sha))
    }

    pub fn restore(&self, list: &[String]) -> Res<TrashReply> {
        self.each(list, |sha| {
            let turn = self.upload_lock(sha);
            let _turn = turn.blocking_lock();
            match self.back_from_trash(sha)? {
                Some(_) => Ok(()),
                None => Err(problem(code::NOT_FOUND, "Fotonya tidak ada di tempat sampah NAS.")),
            }
        })
    }

    fn trash_one(&self, sha: &[u8; 32]) -> Res<()> {
        let turn = self.upload_lock(sha);
        let _turn = turn.blocking_lock();
        let _naming = self.naming.lock().unwrap_or_else(|e| e.into_inner());
        let rows = store::files_of(&self.db(), sha)?;
        let mut here = vec![];
        for f in rows {
            let Some(path) = self.root(&f.root).map(|r| r.join(&f.path)) else { continue };
            match Stamp::read(&path) {
                Ok(s) if s == f.stamp && f.root == NEW => here.push((f, path)),
                Ok(s) if s == f.stamp => {
                    return Err(problem(code::READ_ONLY, "Foto ini ada di folder foto lama, yang hanya dibaca Potretku. Hapus sendiri dari NAS kalau memang perlu."));
                }
                // Isinya sudah berganti atau filenya sudah tidak ada, jadi bukan foto yang dimaksud.
                _ => {}
            }
        }
        if here.is_empty() {
            return Err(problem(code::NOT_FOUND, "Fotonya tidak ada di NAS."));
        }
        // Dicatat dulu, baru dipindah: kalau listrik mati di antaranya, isinya tetap bisa dikembalikan.
        store::put_trash(&self.db(), sha, now())?;
        let to = self.trash_dir().join(hex(sha));
        for (f, path) in here {
            move_to(&path, &to.join(&f.path))?;
            if let Some(d) = path.parent() {
                files::sync_dir(d);
            }
            store::forget_file(&self.db(), f.id)?;
        }
        store::mark_gone(&self.db(), sha)?;
        println!("{} dipindah ke tempat sampah", hex(sha));
        Ok(())
    }

    /// Mengembalikan foto ke tempatnya semula. `None` kalau tidak ada di tempat sampah.
    /// Yang memanggil harus sudah memegang `upload_lock` foto itu.
    pub(crate) fn back_from_trash(&self, sha: &[u8; 32]) -> Res<Option<String>> {
        if !store::in_trash(&self.db(), sha)? {
            return Ok(None);
        }
        self.target_ready()?;
        let from = self.trash_dir().join(hex(sha));
        let mut first = None;
        for rel in inside(&from).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(vec![]) } else { Err(e) })? {
            let src = from.join(&rel);
            // Yang dikembalikan harus benar-benar foto itu, bukan file yang rusak di tempat sampah.
            if files::hash(&src, || self.asked_now())? != *sha {
                eprintln!("{} di tempat sampah isinya sudah berbeda, jadi dibiarkan.", src.display());
                continue;
            }
            let _naming = self.naming.lock().unwrap_or_else(|e| e.into_inner());
            let path = move_to(&src, &self.cfg.target.join(&rel))?;
            let stamp = Stamp::read(&path)?;
            let Some(shown) = path.strip_prefix(&self.cfg.target).ok().and_then(Path::to_str).map(str::to_string) else { continue };
            store::unclaim(&self.db(), &shown)?;
            store::claim(&self.db(), &shown, stamp, sha, self.pass.load(Relaxed))?;
            self.remember(sha, &path, stamp, None)?;
            first.get_or_insert(shown);
        }
        drop_empty(&from);
        if !from.exists() {
            store::drop_trash(&self.db(), sha)?;
        }
        Ok(first)
    }

    pub fn trashed(&self) -> Res<TrashList> {
        let c = self.db();
        let days = self.cfg.trash_days;
        let mut photos = vec![];
        for (sha, at) in store::trash(&c)? {
            if let Some(photo) = store::photo(&c, &sha)?.filter(|p| p.gone) {
                photos.push(Trashed { at, until: (days > 0).then(|| at + i64::from(days) * DAY), photo });
            }
        }
        Ok(TrashList { days, photos })
    }

    /// Menghapus selamanya yang sudah lewat waktunya. Hanya menyentuh isi tempat sampah.
    pub fn empty_trash(&self) -> Res<usize> {
        if self.target_ready().is_err() {
            return Ok(0);
        }
        let dir = self.trash_dir();
        let t = now();
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if let Some(sha) = e.file_name().to_str().and_then(unhex) {
                store::find_trash(&self.db(), &sha, t)?;
                // Data layanan pernah dibuat ulang, jadi fotonya belum dikenal.
                if !store::has_photo(&self.db(), &sha)?
                    && let Some(p) = inside(&e.path())?.first().map(|r| e.path().join(r))
                {
                    self.remember(&sha, &p, Stamp::read(&p)?, None)?;
                    store::mark_gone(&self.db(), &sha)?;
                }
            }
        }
        let days = i64::from(self.cfg.trash_days);
        if days == 0 {
            return Ok(0);
        }
        let list = store::trash(&self.db())?;
        let mut n = 0;
        for (sha, at) in list {
            // Jam NAS yang sempat salah tidak boleh membuat foto terhapus lebih cepat.
            if at > t {
                store::put_trash(&self.db(), &sha, t)?;
                continue;
            }
            if t - at < days * DAY {
                continue;
            }
            let turn = self.upload_lock(&sha);
            let _turn = turn.blocking_lock();
            // Bisa jadi sudah dikembalikan, atau dikembalikan lalu dibuang lagi, selama yang lain dikerjakan.
            if !store::trash(&self.db())?.contains(&(sha, at)) {
                continue;
            }
            let old = dir.join(hex(&sha));
            match inside(&old) {
                Ok(list) => {
                    for rel in list {
                        fs::remove_file(old.join(rel))?;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            drop_empty(&old);
            if self.find(&sha)?.is_none() {
                for size in ["small", "medium"] {
                    let _ = fs::remove_file(self.thumb_path(&sha, size));
                }
                store::drop_thumbs(&self.db(), &sha)?;
            }
            store::drop_trash(&self.db(), &sha)?;
            n += 1;
        }
        if n > 0 {
            println!("{n} foto di tempat sampah sudah lebih dari {days} hari, dan dihapus selamanya");
        }
        Ok(n)
    }

    /// Untuk pengujian: menganggap semua yang ada di tempat sampah dibuang `days` hari lebih awal.
    #[doc(hidden)]
    pub fn age_trash(&self, days: i64) -> Res<()> {
        self.db().execute("UPDATE trash SET at = at - ?", [days * DAY])?;
        Ok(())
    }
}
