//! WIC untuk HEIC dan RAW, dan gambar kecil buatan Explorer untuk video.
//! HEIC butuh ekstensi HEIF dan HEVC dari Microsoft Store, yang ikut di sebagian besar Windows 11.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{GENERIC_READ, SIZE};
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HGDIOBJ, ReleaseDC,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeHighQualityCubic,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY,
};
use windows::core::PCWSTR;

use crate::{Batas, Gambar, Hasil, Terbuka};

pub const UTAMA: bool = false;

fn siap() {
    // Aman dipanggil berkali-kali. Kalau utas ini sudah disiapkan dengan cara lain, itu juga cukup.
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn lebar(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub fn foto(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    siap();
    let p = lebar(path);
    (|| unsafe {
        let f: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let d = f.CreateDecoderFromFilename(
            PCWSTR(p.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let b = d.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        b.GetSize(&mut w, &mut h)?;
        let (aw, ah) = (w, h);
        let (w, h) = batas.pas(w, h);
        let s = f.CreateBitmapScaler()?;
        s.Initialize(&b, w, h, WICBitmapInterpolationModeHighQualityCubic)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(
            &s,
            &GUID_WICPixelFormat24bppRGB,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        c.CopyPixels(std::ptr::null(), w * 3, &mut rgb)?;
        windows::core::Result::Ok(Terbuka::baru(
            Gambar {
                lebar: w,
                tinggi: h,
                rgb,
            },
            aw,
            ah,
        ))
    })()
    .map_err(|e| e.message())
}

pub fn video(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    siap();
    let p = lebar(path);
    let g = (|| unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(p.as_ptr()), None)?;
        let sisi = batas.panjang.min(batas.pendek * 16 / 9 + 1) as i32;
        let bmp = f.GetImage(
            SIZE { cx: sisi, cy: sisi },
            SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
        )?;
        let mut i = BITMAP::default();
        GetObjectW(
            HGDIOBJ(bmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut i).cast()),
        );
        let (w, h) = (i.bmWidth, i.bmHeight.abs());
        let mut kepala = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut isi = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let baris = GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(isi.as_mut_ptr().cast()),
            &mut kepala,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        _ = DeleteObject(HGDIOBJ(bmp.0));
        if baris == 0 {
            return Err(windows::core::Error::from_thread());
        }
        windows::core::Result::Ok(Gambar {
            lebar: w as u32,
            tinggi: h as u32,
            rgb: isi
                .chunks_exact(4)
                .flat_map(|t| [t[2], t[1], t[0]])
                .collect(),
        })
    })()
    .map_err(|e| e.message())?;
    let (w, h) = batas.pas(g.lebar, g.tinggi);
    Ok(Terbuka::baru(g.ubah_ukuran(w, h)?, g.lebar, g.tinggi))
}
