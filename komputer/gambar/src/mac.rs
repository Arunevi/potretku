//! ImageIO untuk foto dan AVFoundation untuk video. Keduanya memakai perangkat keras Mac kalau bisa.

use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;

use objc2::rc::autoreleasepool;
use objc2_av_foundation::{AVAssetImageGenerator, AVURLAsset};
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFNumber, CFString, CFType, CFURL, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGInterpolationQuality,
};
use objc2_core_media::CMTime;
use objc2_foundation::{NSString, NSURL};
use objc2_image_io::{
    CGImageSource, kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
    kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
    kCGImageSourceShouldCache, kCGImageSourceThumbnailMaxPixelSize,
};

use crate::{Batas, Gambar, Hasil, Terbuka};

pub const UTAMA: bool = true;

pub fn foto(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    autoreleasepool(|_| {
        let url = CFURL::from_file_path(path).ok_or("alamat file tidak dikenali")?;
        unsafe {
            let sumber =
                CGImageSource::with_url(&url, None).ok_or("jenis foto ini tidak dikenali")?;
            let sifat = sumber
                .properties_at_index(0, None)
                .ok_or("isi foto tidak terbaca")?;
            let sifat: &CFDictionary<CFString, CFType> = sifat.cast_unchecked();
            let angka = |k: &CFString| {
                sifat
                    .get(k)
                    .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64))
                    .unwrap_or(0) as u32
            };
            let (w, h) = (
                angka(kCGImagePropertyPixelWidth),
                angka(kCGImagePropertyPixelHeight),
            );
            if w == 0 || h == 0 {
                return Err("ukuran foto tidak terbaca".into());
            }
            let (kw, kh) = batas.pas(w, h);
            let sisi = CFNumber::new_i64(i64::from(kw.max(kh)));
            let ya = CFBoolean::new(true);
            let pilihan = CFDictionary::<CFString, CFType>::from_slices(
                &[
                    kCGImageSourceCreateThumbnailFromImageAlways,
                    kCGImageSourceCreateThumbnailWithTransform,
                    kCGImageSourceThumbnailMaxPixelSize,
                    kCGImageSourceShouldCache,
                ],
                &[
                    ya.as_ref(),
                    ya.as_ref(),
                    sisi.as_ref(),
                    CFBoolean::new(false).as_ref(),
                ],
            );
            let g = sumber
                .thumbnail_at_index(0, Some(pilihan.as_opaque()))
                .ok_or("foto tidak bisa dibuka")?;
            let g = gambar(
                &g,
                CGImage::width(Some(&g)) as u32,
                CGImage::height(Some(&g)) as u32,
            )?;
            Ok(Terbuka::baru(g, w, h))
        }
    })
}

pub fn video(path: &Path, batas: Batas) -> Hasil<Terbuka> {
    autoreleasepool(|_| unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(
            path.to_str().ok_or("alamat file tidak dikenali")?,
        ));
        let aset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let p = AVAssetImageGenerator::assetImageGeneratorWithAsset(&aset);
        p.setAppliesPreferredTrackTransform(true);
        // Sisi pendeknya belum diketahui, jadi minta secukupnya untuk video 21:9.
        let m = f64::from(batas.panjang.min(batas.pendek * 7 / 3 + 1));
        p.setMaximumSize(CGSize::new(m, m));
        #[allow(deprecated)]
        let g = p
            .copyCGImageAtTime_actualTime_error(CMTime::new(0, 600), null_mut())
            .map_err(|e| e.localizedDescription().to_string())?;
        let (aw, ah) = (
            CGImage::width(Some(&g)) as u32,
            CGImage::height(Some(&g)) as u32,
        );
        let (w, h) = batas.pas(aw, ah);
        Ok(Terbuka::baru(gambar(&g, w, h)?, aw, ah))
    })
}

/// Melukis ulang ke kanvas sRGB di atas putih, lalu membuang bagian tembus pandangnya.
fn gambar(g: &CGImage, w: u32, h: u32) -> Hasil<Gambar> {
    let (lw, lh) = (w as usize, h as usize);
    let mut rgba = vec![255u8; lw * lh * 4];
    unsafe {
        let ruang = CGColorSpace::with_name(Some(objc2_core_graphics::kCGColorSpaceSRGB))
            .ok_or("ruang warna tidak ada")?;
        let k = CGBitmapContextCreate(
            rgba.as_mut_ptr().cast::<c_void>(),
            lw,
            lh,
            8,
            lw * 4,
            Some(&ruang),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
        .ok_or("kanvas tidak bisa dibuat")?;
        CGContext::set_interpolation_quality(Some(&k), CGInterpolationQuality::High);
        CGContext::draw_image(
            Some(&k),
            CGRect::new(
                CGPoint::new(0.0, 0.0),
                CGSize::new(f64::from(w), f64::from(h)),
            ),
            Some(g),
        );
    }
    Ok(Gambar {
        lebar: w,
        tinggi: h,
        rgb: rgba
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
    })
}
