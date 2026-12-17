//! Never treat a process label from a connection as a filesystem path.
use std::collections::HashMap;

thread_local! {
    static ICONS: std::cell::RefCell<HashMap<String,Option<String>>> = Default::default();
}

pub fn lookup(name: &str) -> Option<String> {
    ICONS.with_borrow_mut(|cache| {
        if cache.len() >= 256 {
            cache.clear();
        }
        cache
            .entry(name.to_owned())
            .or_insert_with(|| icon(name).map(|png| super::data_url("image/png", &png)))
            .clone()
    })
}

#[cfg(target_os = "linux")]
fn icon(name: &str) -> Option<Vec<u8>> {
    use gtk::prelude::IconThemeExt;
    if name.contains('/') {
        return None;
    }
    let theme = gtk::IconTheme::default()?;
    let image = theme
        .load_icon(name, 24, gtk::IconLookupFlags::FORCE_SIZE)
        .ok()??;
    image.save_to_bufferv("png", &[]).ok()
}

#[cfg(windows)]
fn icon(name: &str) -> Option<Vec<u8>> {
    use windows::Win32::{
        Graphics::Gdi::*,
        UI::{Shell::ExtractIconExW, WindowsAndMessaging::*},
    };
    let path = bliss_core::image_path(name)?;
    if !matches!(path.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..]) {
        return None;
    }
    let path = windows::core::HSTRING::from(path);
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: 32,
        biHeight: -32,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut pixels = [0u8; 4096];
    // SAFETY: a top-down 32x32 BGRA bitmap has 4096 bytes. Copy the
    // pixels before restoring the previous object and freeing the bitmap.
    unsafe {
        let mut handle = HICON::default();
        if ExtractIconExW(&path, 0, Some(&mut handle), None, 1) != 1 || handle.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        if !dc.is_invalid() {
            if let Ok(bitmap) =
                CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                let old = SelectObject(dc, bitmap.into());
                if !old.is_invalid() && !bits.is_null() {
                    bits.cast::<u8>().write_bytes(0, pixels.len());
                    if DrawIconEx(dc, 0, 0, handle, 32, 32, 0, None, DI_NORMAL).is_ok() {
                        let _ = GdiFlush();
                        std::ptr::copy_nonoverlapping(
                            bits.cast::<u8>(),
                            pixels.as_mut_ptr(),
                            pixels.len(),
                        );
                    }
                    SelectObject(dc, old);
                }
                let _ = DeleteObject(bitmap.into());
            }
            let _ = DeleteDC(dc);
        }
        let _ = DestroyIcon(handle);
    }
    if !pixels.chunks_exact(4).any(|p| p[3] != 0) {
        return None;
    }
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    use image::ImageEncoder;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&pixels, 32, 32, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}
