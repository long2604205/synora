// The optional native player is loaded only on request. Editions of Windows
// without Media Features can still start Synora and use a default application.
use anyhow::{Context, Result, ensure};
use gpui::{Bounds, EntityId, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, ffi::c_void, os::windows::ffi::OsStrExt, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HINSTANCE, HWND},
    Media::Multimedia::*,
    System::LibraryLoader::{
        GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    },
    UI::WindowsAndMessaging::*,
};

type Create = unsafe extern "C" fn(HWND, HINSTANCE, u32, *const u16) -> HWND;
struct Library(*mut c_void);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
pub struct Player {
    pub doc: EntityId,
    child: HWND,
    _library: Library,
    cache: Option<PathBuf>,
    rect: Cell<Option<[i32; 4]>>,
}
impl Player {
    pub fn new(doc: EntityId, path: PathBuf, local: bool, w: &Window) -> Result<Self> {
        let RawWindowHandle::Win32(h) = HasWindowHandle::window_handle(w)
            .map_err(|_| anyhow::anyhow!("No desktop window"))?
            .as_raw()
        else {
            anyhow::bail!("Windows only")
        };
        let path16: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: resolve MCIWndCreateW from the OS library using its vfw.h ABI.
        // The library and path outlive creation. All HWND operations stay on the owning UI thread.
        unsafe {
            let dll = LoadLibraryExW(
                windows_sys::w!("msvfw32.dll"),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            ensure!(!dll.is_null(), "Media Features missing");
            let library = Library(dll);
            let proc = GetProcAddress(dll, c"MCIWndCreateW".as_ptr().cast())
                .context("Media control unavailable")?;
            let create: Create = std::mem::transmute(proc);
            let style = WS_CHILD
                | WS_CLIPSIBLINGS
                | MCIWNDF_NOOPEN
                | MCIWNDF_NOMENU
                | MCIWNDF_NOERRORDLG
                | MCIWNDF_NOAUTOSIZEWINDOW;
            let child = create(
                h.hwnd.get() as HWND,
                GetModuleHandleW(std::ptr::null()),
                style,
                path16.as_ptr(),
            );
            ensure!(!child.is_null(), "Player could not open this format");
            let player = Self {
                doc,
                child,
                _library: library,
                cache: (!local).then_some(path),
                rect: Cell::new(None),
            };
            ensure!(
                SendMessageW(child, MCIWNDM_GETDEVICEID, 0, 0) > 0,
                "No compatible Windows codec"
            );
            SendMessageW(child, MCI_PLAY, 0, 0);
            Ok(player)
        }
    }
    pub fn hide(&self) {
        if self.rect.take().is_some() {
            unsafe {
                ShowWindow(self.child, SW_HIDE);
            }
        }
    }
    pub fn place(&self, b: Bounds<Pixels>, scale: f32) {
        let rect = [b.origin.x, b.origin.y, b.size.width, b.size.height]
            .map(|p| (f32::from(p) * scale).round() as i32);
        if self.rect.replace(Some(rect)) != Some(rect) {
            let [x, y, w, h] = rect;
            unsafe {
                SetWindowPos(
                    self.child,
                    HWND_TOP,
                    x,
                    y,
                    w,
                    h,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
            }
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.child) != 0 {
                DestroyWindow(self.child);
            }
        }
        if let Some(path) = self.cache.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}
