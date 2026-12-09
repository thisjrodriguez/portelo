//! The unread badge drawn over the taskbar button on Windows.
//!
//! The tray icon shows the count as text; the taskbar button instead gets an
//! overlay icon: a sea-green circle with the count, the same colour language
//! as the in-app badges.

use std::sync::Mutex;

use tauri::{Runtime, Window};

use windows::Win32::{
    Foundation::{COLORREF, HWND, RECT, TRUE},
    Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC,
        DeleteObject, DrawTextW, Ellipse, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
        ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE,
        DT_VCENTER, FF_ROMAN, FW_BOLD, HBITMAP, HDC, OUT_TT_PRECIS, TRANSPARENT,
    },
    System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    },
    UI::Shell::{ITaskbarList3, TaskbarList},
    UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO},
};

/// The text inside the badge circle; empty clears the overlay.
pub fn badge_text(unread: u32) -> String {
    match unread {
        0 => String::new(),
        n if n > 99 => "99+".to_string(),
        n => n.to_string(),
    }
}

/// #19a47f, the colour of the in-app badges, as 0x00BBGGRR.
const SEA: u32 = 0x007F_A419;

const SIZE: i32 = 32;

/// The icon currently on the taskbar, so the previous one can be destroyed.
static SHOWN: Mutex<Option<isize>> = Mutex::new(None);

/// Puts (or clears) the overlay badge of the window on the taskbar button.
pub fn apply<R: Runtime>(window: &Window<R>, unread: u32, description: &str) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if let Err(e) = unsafe { set_overlay(hwnd, unread, description) } {
        log::warn!("cannot update the taskbar badge: {e}");
    }
}

unsafe fn set_overlay(hwnd: HWND, unread: u32, description: &str) -> windows_core::Result<()> {
    // COM must be initialised on this thread; when it already is, this only
    // reports the existing apartment.
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
    let icon = if unread == 0 {
        HICON::default()
    } else {
        build_icon(&badge_text(unread))?
    };
    let result = taskbar.SetOverlayIcon(hwnd, icon, &windows_core::HSTRING::from(description));
    let mut shown = SHOWN.lock().expect("badge lock");
    let previous = shown.replace(icon.0 as isize);
    drop(shown);
    if let Some(previous) = previous.filter(|pointer| *pointer != 0) {
        let _ = DestroyIcon(HICON(previous as *mut std::ffi::c_void));
    }
    result
}

/// Draws the badge and turns the pixels into an icon: a sea-green circle with
/// the count in bold white, transparent outside the circle.
unsafe fn build_icon(text: &str) -> windows_core::Result<HICON> {
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));

    // Top-down 32-bit colour buffer: row 0 is the top row.
    let color_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE,
            biHeight: -SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut color_bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let color = CreateDIBSection(
        Some(screen),
        &color_info,
        DIB_RGB_COLORS,
        &mut color_bits,
        None,
        0,
    )?;

    let mask_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE,
            biHeight: -SIZE,
            biPlanes: 1,
            biBitCount: 1,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut mask_bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let mask = CreateDIBSection(
        Some(screen),
        &mask_info,
        DIB_RGB_COLORS,
        &mut mask_bits,
        None,
        0,
    )?;

    let icon = draw(dc, color, color_bits, mask, mask_bits, text);

    let _ = DeleteDC(dc);
    let _ = ReleaseDC(None, screen);
    let _ = DeleteObject(color.into());
    let _ = DeleteObject(mask.into());
    icon
}

/// Renders the circle and the text into the two bitmaps and builds the icon.
unsafe fn draw(
    dc: HDC,
    color: HBITMAP,
    color_bits: *mut std::ffi::c_void,
    mask: HBITMAP,
    mask_bits: *mut std::ffi::c_void,
    text: &str,
) -> windows_core::Result<HICON> {
    // Start from a fully transparent buffer.
    std::ptr::write_bytes(color_bits, 0, (SIZE * SIZE * 4) as usize);

    let old_bitmap = SelectObject(dc, color.into());

    let brush = CreateSolidBrush(COLORREF(SEA));
    let old_brush = SelectObject(dc, brush.into());
    let _ = Ellipse(dc, 1, 1, SIZE - 2, SIZE - 2);
    SelectObject(dc, old_brush);
    let _ = DeleteObject(brush.into());

    let face: Vec<u16> = "Segoe UI"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let font = CreateFontW(
        -15,
        0,
        0,
        0,
        FW_BOLD.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_TT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        DEFAULT_PITCH.0 as u32 | FF_ROMAN.0 as u32,
        windows_core::PWSTR(face.as_ptr() as *mut u16),
    );
    let old_font = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0x00FF_FFFF));
    let mut label: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: SIZE,
        bottom: SIZE,
    };
    DrawTextW(
        dc,
        label.as_mut_slice(),
        &mut bounds,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old_font);
    let _ = DeleteObject(font.into());
    SelectObject(dc, old_bitmap);

    // GDI leaves the alpha channel untouched and the taskbar renders it:
    // every drawn pixel becomes fully opaque. The icon mask is 1 bit per
    // pixel and 1 means "show through"; the leftmost pixel of a byte is its
    // most significant bit.
    let pixels = color_bits as *mut u8;
    let mask_pixels = mask_bits as *mut u8;
    std::ptr::write_bytes(mask_pixels, 0xFF, ((SIZE * SIZE) / 8) as usize);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let offset = ((row * SIZE + column) * 4) as usize;
            let drawn = *pixels.add(offset) != 0
                || *pixels.add(offset + 1) != 0
                || *pixels.add(offset + 2) != 0;
            if drawn {
                *pixels.add(offset + 3) = 0xFF;
                let byte = (row * (SIZE / 8) + column / 8) as usize;
                *mask_pixels.add(byte) &= !(1u8 << (7 - (column % 8)));
            }
        }
    }

    let info = ICONINFO {
        fIcon: TRUE,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    CreateIconIndirect(&info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_the_badge_text() {
        assert_eq!(badge_text(0), "");
        assert_eq!(badge_text(1), "1");
        assert_eq!(badge_text(42), "42");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
        assert_eq!(badge_text(5000), "99+");
    }

    #[test]
    fn the_badge_is_opaque_and_coloured() {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));

            let color_info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SIZE,
                    biHeight: -SIZE,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut color_bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let color = CreateDIBSection(
                Some(screen),
                &color_info,
                DIB_RGB_COLORS,
                &mut color_bits,
                None,
                0,
            )
            .unwrap();

            let mask_info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SIZE,
                    biHeight: -SIZE,
                    biPlanes: 1,
                    biBitCount: 1,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut mask_bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let mask = CreateDIBSection(
                Some(screen),
                &mask_info,
                DIB_RGB_COLORS,
                &mut mask_bits,
                None,
                0,
            )
            .unwrap();

            let icon = draw(dc, color, color_bits, mask, mask_bits, "42").unwrap();
            let _ = DestroyIcon(icon);

            let raw = color_bits as *const u8;
            // A 32-bit DIB stores its pixels as blue, green, red, alpha.
            let pixel = |row: i32, column: i32| {
                let offset = ((row * SIZE + column) * 4) as usize;
                (
                    *raw.add(offset),
                    *raw.add(offset + 1),
                    *raw.add(offset + 2),
                    *raw.add(offset + 3),
                )
            };
            let mask_pixels = mask_bits as *const u8;
            let bit = |row: i32, column: i32| {
                let byte = *mask_pixels.add(((row * (SIZE / 8)) + column / 8) as usize);
                (byte >> (7 - (column % 8))) & 1
            };

            assert_eq!(pixel(0, 0), (0, 0, 0, 0), "corner stays transparent");
            assert_eq!(bit(0, 0), 1, "corner shows through");

            let (blue, green, red, alpha) = pixel(10, 16);
            assert!((red as i32 - 0x19).abs() <= 8, "circle red: {red}");
            assert!((green as i32 - 0xA4).abs() <= 8, "circle green: {green}");
            assert!((blue as i32 - 0x7F).abs() <= 8, "circle blue: {blue}");
            assert_eq!(alpha, 255, "circle alpha");
            assert_eq!(bit(10, 16), 0, "circle is opaque");

            for row in 5..27 {
                for column in 5..27 {
                    let dr = row - 16;
                    let dc = column - 16;
                    if dr * dr + dc * dc < 144 {
                        assert_eq!(
                            bit(row, column),
                            0,
                            "hole inside the circle at {row},{column}"
                        );
                    }
                }
            }

            let mut white = 0;
            for row in 8..24 {
                for column in 4..28 {
                    let (blue, green, red, alpha) = pixel(row, column);
                    if red > 192 && green > 192 && blue > 192 && alpha == 255 {
                        white += 1;
                    }
                }
            }
            assert!(white > 10, "white text pixels: {white}");

            let _ = DeleteDC(dc);
            let _ = ReleaseDC(None, screen);
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
        }
    }
}
