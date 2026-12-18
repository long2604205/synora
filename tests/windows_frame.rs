//! Desktop-only end-to-end smoke test. Delivers messages only to this test's own process.
#![cfg(windows)]
use std::{
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

struct Instance(Child);
impl Drop for Instance {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
unsafe extern "system" fn visible_for_pid(hwnd: HWND, param: isize) -> i32 {
    let state = unsafe { &mut *(param as *mut (u32, HWND)) };
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut id);
    }
    if id == state.0 && unsafe { IsWindowVisible(hwnd) } != 0 {
        state.1 = hwnd;
        return 0;
    }
    1
}
fn until(what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "Timeout checking {what}"
        );
        sleep(Duration::from_millis(60));
    }
}
fn pair(x: i32, y: i32) -> isize {
    ((x as u16 as u32) | ((y as u16 as u32) << 16)) as isize
}
fn size(hwnd: HWND) -> (i32, i32, f32) {
    unsafe {
        let mut bounds = RECT::default();
        assert_ne!(GetClientRect(hwnd, &mut bounds), 0);
        (
            bounds.right,
            bounds.bottom,
            GetDpiForWindow(hwnd) as f32 / 96.,
        )
    }
}
fn hit(hwnd: HWND, x: i32, y: i32) -> u32 {
    unsafe {
        let mut p = POINT { x, y };
        assert_ne!(ClientToScreen(hwnd, &mut p), 0);
        let mut result = 0;
        assert_ne!(
            SendMessageTimeoutW(
                hwnd,
                WM_NCHITTEST,
                0,
                pair(p.x, p.y),
                SMTO_ABORTIFHUNG,
                2000,
                &mut result
            ),
            0
        );
        result as u32
    }
}
fn button(hwnd: HWND, n: i32) {
    let (width, _, scale) = size(hwnd);
    let x = width - ((n as f32 + 0.5) * 39. * scale).round() as i32;
    let y = (16. * scale).round() as i32;
    assert_eq!(hit(hwnd, x, y), HTCLIENT);
    for (msg, keys) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
        assert_ne!(unsafe { PostMessageW(hwnd, msg, keys, pair(x, y)) }, 0);
        sleep(Duration::from_millis(130));
    }
}
#[test]
#[ignore = "requires an interactive Windows desktop with Direct3D"]
fn desktop_controls() {
    let mut app = Instance(Command::new(env!("CARGO_BIN_EXE_synora")).spawn().unwrap());
    let mut state: (u32, HWND) = (app.0.id(), std::ptr::null_mut());
    until("Synora window", || {
        unsafe {
            EnumWindows(
                Some(visible_for_pid),
                (&mut state as *mut (u32, HWND)) as isize,
            );
        }
        !state.1.is_null()
    });
    let hwnd = state.1;
    sleep(Duration::from_millis(900));
    let (w, h, dpi) = size(hwnd);
    let y = (16. * dpi).round() as i32;
    let x = w - (160. * dpi).round() as i32;
    for (x, y, expected) in [
        (x, y, HTCAPTION),
        ((50. * dpi) as i32, y, HTCLIENT),
        (1, 1, HTTOPLEFT),
        (w / 2, 1, HTTOP),
        (w - 2, 1, HTTOPRIGHT),
        (1, h / 2, HTLEFT),
        (w - 2, h / 2, HTRIGHT),
        (1, h - 2, HTBOTTOMLEFT),
        (w / 2, h - 2, HTBOTTOM),
        (w - 2, h - 2, HTBOTTOMRIGHT),
    ] {
        assert_eq!(hit(hwnd, x, y), expected, "Win32 hit at {x}, {y}");
    }
    button(hwnd, 1);
    until("maximize", || unsafe { IsZoomed(hwnd) != 0 });
    sleep(Duration::from_millis(400));
    button(hwnd, 1);
    until("restore", || unsafe { IsZoomed(hwnd) == 0 });
    sleep(Duration::from_millis(400));
    button(hwnd, 2);
    until("minimize", || unsafe { IsIconic(hwnd) != 0 });
    unsafe {
        ShowWindowAsync(hwnd, SW_RESTORE);
    }
    until("restore after minimize", || unsafe { IsIconic(hwnd) == 0 });
    sleep(Duration::from_millis(400));
    button(hwnd, 0);
    until("close", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}
