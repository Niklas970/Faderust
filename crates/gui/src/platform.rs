//! Window handling that needs the Windows API, and small helpers of `main`.

use super::*;

/// A running time as `1:05` or `1:02:03`.
pub(crate) fn clock(t: std::time::Duration) -> String {
    let s = t.as_secs();
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `Music\Faderust` in the user's folder.
pub(crate) fn recordings_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map_or_else(std::env::temp_dir, PathBuf::from);
    home.join("Music").join("Faderust")
}

/// `Faderust <output> <date and time>.wav` in [`recordings_dir`].
pub(crate) fn recording_path(output: &str) -> PathBuf {
    let name: String = output
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    recordings_dir().join(format!(
        "Faderust {name} {}.wav",
        record::now_for_file_name()
    ))
}

pub(crate) fn mute_style(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    // Follows the chosen button look and the theme: red when muted.
    style::key(if on { Look::Danger } else { Look::Secondary })
}

pub(crate) fn save_png(path: &str, shot: &window::Screenshot) {
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        shot.size.width,
        shot.size.height,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(&shot.rgba)
        .expect("png data");
}

pub(crate) fn theme(_: &App) -> Theme {
    Theme::custom(
        "Faderust".to_string(),
        iced::theme::Palette {
            background: bg(),
            text: text_color(),
            primary: accent(),
            success: signal(),
            warning: amber(),
            danger: danger(),
        },
    )
}

/// Set by `main` when this is the running instance.
pub(crate) static INSTANCE: Mutex<Option<Receiver<()>>> = Mutex::new(None);

#[cfg(windows)]
pub(crate) fn tray_icon() -> Option<shell::tray::Tray> {
    let decoder = png::Decoder::new(std::io::Cursor::new(LOGO));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    (info.width == info.height && info.color_type == png::ColorType::Rgba)
        .then(|| shell::tray::Tray::new(buf, info.width))
        .flatten()
}

/// The main window's rect in physical pixels, unless it is minimised or maximised.
#[cfg(windows)]
pub(crate) fn win_rect(h: u64) -> Option<[i32; 4]> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::*;
    if h == 0 {
        return None;
    }
    let hwnd = HWND(h as usize as *mut std::ffi::c_void);
    let mut r = RECT::default();
    // SAFETY: a plain query on the handle iced gave us; failure is handled.
    unsafe {
        if IsIconic(hwnd).as_bool()
            || IsZoomed(hwnd).as_bool()
            || GetWindowRect(hwnd, &mut r).is_err()
        {
            return None;
        }
    }
    let rect = [r.left, r.top, r.right - r.left, r.bottom - r.top];
    (rect[2] >= 200 && rect[3] >= 200).then_some(rect)
}

/// Whether the main window is maximised.
#[cfg(windows)]
pub(crate) fn win_maximized(h: u64) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsZoomed;
    // SAFETY: a plain query on the handle iced gave us.
    h != 0 && unsafe { IsZoomed(HWND(h as usize as *mut std::ffi::c_void)).as_bool() }
}

#[cfg(not(windows))]
pub(crate) fn win_maximized(_: u64) -> bool {
    false
}

/// The work area (physical px) of the screen the window is on.
#[cfg(windows)]
pub(crate) fn win_screen(h: u64) -> Option<[i32; 4]> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    if h == 0 {
        return None;
    }
    let hwnd = HWND(h as usize as *mut std::ffi::c_void);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: plain queries on our own window; `info` has its size set.
    unsafe {
        if IsIconic(hwnd).as_bool()
            || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info)
                .as_bool()
        {
            return None;
        }
    }
    let r = info.rcWork;
    Some([r.left, r.top, r.right - r.left, r.bottom - r.top])
}

#[cfg(not(windows))]
pub(crate) fn win_screen(_: u64) -> Option<[i32; 4]> {
    None
}

/// The screen to open maximised on, while it is still there.
pub(crate) fn max_screen(prefs: &shell::Prefs) -> Option<[i32; 4]> {
    prefs
        .win_max_px
        .filter(|s| prefs.win_max && px_on_screen(*s))
}

/// The not-maximised window on `screen`: where it was if that is on this
/// screen, else in its middle.
pub(crate) fn rect_on_screen(normal: Option<[i32; 4]>, screen: [i32; 4]) -> [i32; 4] {
    let [sx, sy, sw, sh] = screen;
    if let Some([x, y, w, h]) = normal {
        let (cx, cy) = (x + w / 2, y + h / 2);
        if (sx..sx + sw).contains(&cx) && (sy..sy + sh).contains(&cy) {
            return [x, y, w, h];
        }
    }
    let (w, h) = normal.map_or((sw * 3 / 4, sh * 3 / 4), |r| (r[2].min(sw), r[3].min(sh)));
    [sx + (sw - w) / 2, sy + (sh - h) / 2, w, h]
}

/// Moves the dialog window to the middle of the main window, in physical
/// pixels.
#[cfg(windows)]
pub(crate) fn center_over(main: u64, dialog: u64) {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::*;
    if main == 0 || dialog == 0 {
        return;
    }
    let m = HWND(main as usize as *mut std::ffi::c_void);
    let d = HWND(dialog as usize as *mut std::ffi::c_void);
    let (mut rm, mut rd) = (RECT::default(), RECT::default());
    // SAFETY: plain queries and a move of our own windows; failures are ignored.
    unsafe {
        if IsIconic(m).as_bool()
            || GetWindowRect(m, &mut rm).is_err()
            || GetWindowRect(d, &mut rd).is_err()
        {
            return;
        }
        let (dw, dh) = (rd.right - rd.left, rd.bottom - rd.top);
        let x = rm.left + ((rm.right - rm.left) - dw) / 2;
        let y = rm.top + ((rm.bottom - rm.top) - dh) / 2;
        let _ = SetWindowPos(
            d,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn center_over(_: u64, _: u64) {}

#[cfg(windows)]
pub(crate) fn set_win_rect(h: u64, r: [i32; 4]) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::*;
    if h == 0 {
        return;
    }
    let hwnd = HWND(h as usize as *mut std::ffi::c_void);
    // SAFETY: moves our own window; the result only matters for the log.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            r[0],
            r[1],
            r[2],
            r[3],
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(windows)]
pub(crate) fn px_on_screen(r: [i32; 4]) -> bool {
    window_on_screen([r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32])
}

#[cfg(not(windows))]
pub(crate) fn win_rect(_: u64) -> Option<[i32; 4]> {
    None
}

#[cfg(not(windows))]
pub(crate) fn set_win_rect(_: u64, _: [i32; 4]) {}

#[cfg(not(windows))]
pub(crate) fn px_on_screen(_: [i32; 4]) -> bool {
    false
}

/// Whether the saved window still lies on a screen (a monitor may be gone).
#[cfg(windows)]
pub(crate) fn window_on_screen(w: [f32; 4]) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // SAFETY: plain system metric queries.
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_YVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32,
        )
    };
    let [x, y, width, height] = w;
    width >= 200.0
        && height >= 200.0
        && x + width > vx + 100.0
        && y + height > vy + 60.0
        && x < vx + vw - 100.0
        && y < vy + vh - 60.0
}

#[cfg(not(windows))]
pub(crate) fn window_on_screen(w: [f32; 4]) -> bool {
    w[2] >= 200.0 && w[3] >= 200.0 && w[0] > -10000.0 && w[1] > -10000.0
}

/// The main window. The title bar is drawn by the app; closing goes to the tray.
pub(crate) fn main_window(saved: Option<[f32; 4]>, maximized: bool) -> window::Settings {
    let minimized = std::env::args().any(|a| a == shell::MINIMIZED_ARG);
    let kept = saved.filter(|w| window_on_screen(*w));
    if saved.is_some() && kept.is_none() {
        faderust_core::log::write(
            "Gemerktes Fenster liegt auf keinem Bildschirm, Standardposition",
        );
    }
    let saved = kept;
    window::Settings {
        size: saved.map_or(Size::new(1400.0, 860.0), |w| Size::new(w[2], w[3])),
        position: saved.map_or(window::Position::Default, |w| {
            window::Position::Specific(Point::new(w[0], w[1]))
        }),
        min_size: Some(Size::new(480.0, 420.0)),
        icon: window::icon::from_file_data(LOGO, None).ok(),
        decorations: false,
        maximized,
        visible: !minimized,
        exit_on_close_request: false,
        ..window::Settings::default()
    }
}
