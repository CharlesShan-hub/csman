//! 把设置里选中的应用图标应用到 Windows 窗口（标题栏 / 任务栏）。
//!
//! GPUI 0.2 没有暴露设置窗口图标的接口，这里取原生 HWND 后直接
//! 发送 `WM_SETICON`，把 PNG 解码成 HICON 换上去。图标只是装饰，
//! 任何一步失败都静默忽略，不影响主流程。

#[cfg(windows)]
pub fn apply(window: &gpui::Window, name: &str) {
    let _ = apply_inner(window, name);
}

#[cfg(not(windows))]
pub fn apply(_window: &gpui::Window, _name: &str) {}

#[cfg(windows)]
fn apply_inner(window: &gpui::Window, name: &str) -> Option<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let bytes = crate::bundled::asset(&format!("logos/png/{name}.png"))?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };
    let hwnd = win32.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            ICON_BIG, ICON_SMALL, SendMessageW, WM_SETICON,
        };
        let icon = create_icon(&image)?;
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon as isize);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon as isize);
    }
    Some(())
}

#[cfg(windows)]
fn create_icon(
    image: &image::RgbaImage,
) -> Option<windows_sys::Win32::UI::WindowsAndMessaging::HICON> {
    use std::ptr;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
        DeleteObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};

    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    // 负高度表示自上而下存储，省得翻转。
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;

    unsafe {
        let mut bits: *mut core::ffi::c_void = ptr::null_mut();
        let color = CreateDIBSection(
            ptr::null_mut(),
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        );
        if color.is_null() || bits.is_null() {
            return None;
        }
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        for (index, pixel) in image.pixels().enumerate() {
            let alpha = pixel[3] as u32;
            let target = &mut pixels[index * 4..index * 4 + 4];
            // Windows 图标使用预乘 alpha。
            target[0] = ((pixel[2] as u32 * alpha) / 255) as u8;
            target[1] = ((pixel[1] as u32 * alpha) / 255) as u8;
            target[2] = ((pixel[0] as u32 * alpha) / 255) as u8;
            target[3] = pixel[3];
        }

        // AND 掩码全 0：颜色位图可见处直接使用颜色值。
        let stride = ((width as usize + 31) / 32) * 4;
        let mask_bits = vec![0u8; stride * height as usize];
        let mask = CreateBitmap(
            width,
            height,
            1,
            1,
            mask_bits.as_ptr() as *const core::ffi::c_void,
        );
        if mask.is_null() {
            DeleteObject(color);
            return None;
        }
        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&icon_info);
        DeleteObject(color);
        DeleteObject(mask);
        (!icon.is_null()).then_some(icon)
    }
}
