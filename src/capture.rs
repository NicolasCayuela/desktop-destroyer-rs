//! One screenshot of a monitor through GDI, kept in memory only.

use crate::gpu::Image;
use windows_sys::Win32::Graphics::Gdi::*;

pub fn monitor(x: i32, y: i32, w: u32, h: u32) -> Result<Image, String> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    // SAFETY: every handle is checked or released below, and `px` holds exactly w * h 32-bit pixels.
    let ok = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w as i32, h as i32);
        let old = SelectObject(dc, bmp);
        let copied = BitBlt(dc, 0, 0, w as i32, h as i32, screen, x, y, SRCCOPY | CAPTUREBLT);
        SelectObject(dc, old);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w as i32;
        info.bmiHeader.biHeight = -(h as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let rows = GetDIBits(dc, bmp, 0, h, px.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        copied != 0 && rows == h as i32
    };
    if !ok {
        return Err("the screen could not be captured".into());
    }
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    Ok(Image { w, h, px })
}
