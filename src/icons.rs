use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

#[derive(Clone, Copy)]
struct Rgba(u8, u8, u8, u8);

fn point_in_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let d1 = (px - b.0) * (a.1 - b.1) - (a.0 - b.0) * (py - b.1);
    let d2 = (px - c.0) * (b.1 - c.1) - (b.0 - c.0) * (py - c.1);
    let d3 = (px - a.0) * (c.1 - a.1) - (c.0 - a.0) * (py - a.1);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
}

fn point_in_poly(px: f32, py: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        let intersect = ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn build_icon_from_sampler<F: Fn(f32, f32) -> Rgba>(sampler: F) -> HICON {
    const SIZE: usize = 32;
    const SS: usize = 4; // 4x4 supersampling for smooth anti-aliasing

    let mut bgra = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut r_acc = 0.0f32;
            let mut g_acc = 0.0f32;
            let mut b_acc = 0.0f32;
            let mut a_acc = 0.0f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let c = sampler(fx, fy);
                    let a = c.3 as f32 / 255.0;
                    r_acc += c.0 as f32 * a;
                    g_acc += c.1 as f32 * a;
                    b_acc += c.2 as f32 * a;
                    a_acc += a;
                }
            }

            let samples = (SS * SS) as f32;
            let a_avg = a_acc / samples;
            let idx = (y * SIZE + x) * 4;
            if a_avg > 0.001 {
                bgra[idx] = (b_acc / a_acc).clamp(0.0, 255.0) as u8;
                bgra[idx + 1] = (g_acc / a_acc).clamp(0.0, 255.0) as u8;
                bgra[idx + 2] = (r_acc / a_acc).clamp(0.0, 255.0) as u8;
                bgra[idx + 3] = (a_avg * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }

    unsafe {
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = SIZE as i32;
        bi.bmiHeader.biHeight = -(SIZE as i32); // top-down DIB
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;

        let hdc = GetDC(null_mut());
        let mut bits: *mut core::ffi::c_void = null_mut();
        let hbm_color = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), hdc);

        if !hbm_color.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        }

        let mask_bytes = vec![0u8; (SIZE / 8) * SIZE];
        let hbm_mask = CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, mask_bytes.as_ptr() as *const _);

        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);

        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        hicon
    }
}

pub fn create_cinema_icon() -> HICON {
    // High-visibility filled Amber/Gold circle (#F59E0B) with crisp dark play triangle (#16161A)
    build_icon_from_sampler(|x, y| {
        let dx = x - 16.0;
        let dy = y - 16.0;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > 15.2 {
            return Rgba(0, 0, 0, 0);
        }
        if point_in_triangle(x, y, (12.0, 8.2), (24.0, 16.0), (12.0, 23.8)) {
            return Rgba(22, 22, 26, 255);
        }
        if dist >= 13.4 {
            return Rgba(255, 214, 102, 255);
        }
        Rgba(245, 158, 11, 255)
    })
}

pub fn create_ultimate_icon() -> HICON {
    // Subtle dark-gray badge (#282A2E) with soft silver-gray border and bolt (#9CA3AF)
    let bolt = [
        (18.0, 6.0),
        (10.0, 17.0),
        (16.0, 17.0),
        (14.0, 26.0),
        (22.0, 14.0),
        (16.0, 14.0),
    ];
    build_icon_from_sampler(|x, y| {
        let dx = x - 16.0;
        let dy = y - 16.0;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > 14.6 {
            return Rgba(0, 0, 0, 0);
        }
        if dist >= 12.4 || point_in_poly(x, y, &bolt) {
            return Rgba(156, 163, 175, 255);
        }
        Rgba(40, 42, 46, 255)
    })
}

pub fn create_other_icon() -> HICON {
    build_icon_from_sampler(|x, y| {
        let dx = x - 16.0;
        let dy = y - 16.0;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > 14.6 {
            return Rgba(0, 0, 0, 0);
        }
        if dist >= 12.4 || dist <= 5.5 {
            return Rgba(115, 122, 134, 255);
        }
        Rgba(34, 36, 40, 255)
    })
}
