use crate::{
    config,
    editor::{pt, Input, Key, Rect, TOOLS},
    error::{FramecutError, Result},
    render::{self, Point},
};
use std::{
    cell::{Cell, RefCell},
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    time::Duration,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Com::*, LibraryLoader::GetModuleHandleW, SystemInformation::GetWindowsDirectoryW,
            Threading::CreateMutexW,
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
pub const LAUNCH: u32 = WM_APP + 2;
pub const TRAY_MSG: u32 = WM_APP + 1;
const CLASS: PCWSTR = w!("Framecut.Rust.Capture.1");
thread_local! {static EVENTS:RefCell<Vec<Event>>=const{RefCell::new(Vec::new())};static TASKBAR:Cell<u32>=const{Cell::new(0)};}
pub fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}
pub fn report(e: &FramecutError) {
    let text = wide(OsStr::new(&e.to_string()));
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            w!("Framecut"),
            MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}
pub struct Environment;
impl Environment {
    pub fn new() -> Result<Self> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Environment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> Result<Option<Self>> {
        let handle = unsafe { CreateMutexW(None, false, w!("Local\\Framecut.Rust.Single.1"))? };
        let duplicate = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let instance = Self(handle);
        if duplicate {
            for _ in 0..80 {
                if let Ok(h) = unsafe { FindWindowW(CLASS, None) } {
                    let mut pid = 0;
                    unsafe {
                        GetWindowThreadProcessId(h, Some(&mut pid));
                        let _ = AllowSetForegroundWindow(pid);
                        PostMessageW(Some(h), LAUNCH, WPARAM(0), LPARAM(0))?;
                    }
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            return Err(FramecutError::Message("Первый экземпляр не ответил."));
        }
        Ok(Some(instance))
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
pub enum Event {
    Exit,
    Capture,
    Close,
    DisplayChanged,
    Input(Input),
    Menu,
    RestoreTray,
}
pub(crate) fn push(event: Event) {
    EVENTS.with_borrow_mut(|q| q.push(event))
}
fn key(w: WPARAM) -> Option<Key> {
    let ctrl = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
    match w.0 as u16 {
        x if x == VK_ESCAPE.0 => Some(Key::Escape),
        x if x == VK_RETURN.0 => Some(Key::Copy),
        x if ctrl => match u8::try_from(x).ok()? {
            b'C' => Some(Key::Copy),
            b'S' => Some(Key::Save),
            b'Z' => Some(Key::Undo),
            b'Y' => Some(Key::Redo),
            _ => None,
        },
        x => (x.checked_sub(u16::from(b'1')))
            .and_then(|i| TOOLS.get(usize::from(i)).copied())
            .map(Key::Tool),
    }
}
extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = || {
        pt(
            (l.0 as u16 as i16) as f32,
            ((l.0 >> 16) as u16 as i16) as f32,
        )
    };
    match msg {
        WM_MOUSEMOVE => push(Event::Input(Input::Move(p()))),
        WM_LBUTTONDOWN => push(Event::Input(Input::Down(p()))),
        WM_LBUTTONUP => push(Event::Input(Input::Up(p()))),
        WM_CAPTURECHANGED => push(Event::Input(Input::Lost)),
        WM_KEYDOWN if l.0 & (1 << 30) == 0 => {
            if let Some(k) = key(w) {
                push(Event::Input(Input::Key(k)))
            }
        }
        LAUNCH | WM_HOTKEY => {
            push(Event::Capture);
            return LRESULT(0);
        }
        WM_CLOSE => {
            push(Event::Close);
            return LRESULT(0);
        }
        WM_DISPLAYCHANGE => push(Event::DisplayChanged),
        WM_ERASEBKGND => return LRESULT(1),
        TRAY_MSG => {
            match l.0 as u32 {
                WM_LBUTTONUP => push(Event::Capture),
                WM_RBUTTONUP => push(Event::Menu),
                _ => {}
            }
            return LRESULT(0);
        }
        m if m != 0 && m == TASKBAR.get() => push(Event::RestoreTray),
        _ => {}
    }
    let handled = render::message(hwnd.0 as usize, msg, w.0, l.0);
    if handled != 0 {
        return LRESULT(handled);
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
pub struct Window(HWND);
impl Window {
    pub fn new() -> Result<Self> {
        let instance = unsafe { GetModuleHandleW(None)? }.into();
        let icon = unsafe { LoadIconW(Some(instance), PCWSTR(101_usize as *const u16))? };
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: unsafe { LoadCursorW(None, IDC_CROSS)? },
            hIcon: icon,
            ..Default::default()
        };
        unsafe {
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread().into());
            }
            TASKBAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            Ok(Self(CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                CLASS,
                w!("Framecut"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )?))
        }
    }
    pub fn handle(&self) -> HWND {
        self.0
    }
    pub fn foreground(&self) -> HWND {
        unsafe { GetForegroundWindow() }
    }
    pub fn pointer(&self) -> Result<POINT> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p)? };
        Ok(p)
    }
    pub fn cursor_dpi(&self) -> Result<u32> {
        let p = self.pointer()?;
        let (mut x, mut y) = (0, 0);
        unsafe {
            GetDpiForMonitor(
                MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST),
                MDT_EFFECTIVE_DPI,
                &mut x,
                &mut y,
            )?
        };
        Ok(x)
    }
    pub fn monitor(&self, p: POINT, d: RECT) -> Rect {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let ok =
            unsafe { GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info) };
        let r = if ok.as_bool() { info.rcMonitor } else { d };
        Rect::new(
            pt((r.left - d.left) as f32, (r.top - d.top) as f32),
            pt((r.right - d.left) as f32, (r.bottom - d.top) as f32),
        )
    }
    pub fn monitor_for_editor(&self, p: Option<Point>, d: RECT) -> Rect {
        self.monitor(
            p.map(|p| POINT {
                x: d.left + p.x as i32,
                y: d.top + p.y as i32,
            })
            .or_else(|| self.pointer().ok())
            .unwrap_or_default(),
            d,
        )
    }
    pub fn desktop(&self) -> RECT {
        unsafe {
            let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
            RECT {
                left,
                top,
                right: left + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                bottom: top + GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        }
    }
    pub fn show(&self, d: RECT) -> Result<()> {
        unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                d.left,
                d.top,
                d.right - d.left,
                d.bottom - d.top,
                SWP_SHOWWINDOW,
            )?;
            let _ = SetForegroundWindow(self.0);
            let _ = SetFocus(Some(self.0));
        }
        Ok(())
    }
    pub fn hide(&self, prior: HWND) {
        unsafe {
            let _ = ShowWindow(self.0, SW_HIDE);
            if IsWindow(Some(prior)).as_bool() {
                let _ = SetForegroundWindow(prior);
            }
        }
    }
    pub fn font_bytes(&self) -> Result<Vec<u8>> {
        let mut dir = [0u16; MAX_PATH as usize];
        let n = unsafe { GetWindowsDirectoryW(Some(&mut dir)) } as usize;
        if n == 0 || n >= dir.len() {
            return Err(FramecutError::Message("Не удалось найти каталог Windows."));
        }
        let path = std::path::PathBuf::from(OsString::from_wide(&dir[..n]))
            .join("Fonts")
            .join(config::FONT_FILE);
        std::fs::read(&path).map_err(|source| FramecutError::File {
            operation: "Не удалось прочитать шрифт",
            path,
            source,
        })
    }
    pub fn pump(&self, wait: bool) -> Vec<Event> {
        unsafe {
            if wait && EVENTS.with_borrow(|q| q.is_empty()) {
                let _ = WaitMessage();
            }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    push(Event::Exit);
                    break;
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        EVENTS.with_borrow_mut(std::mem::take)
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
