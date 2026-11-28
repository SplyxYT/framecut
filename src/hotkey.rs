use crate::overlay::Window;
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};
const CAPTURE: i32 = 1;
pub struct Hotkey(HWND);
impl Hotkey {
    pub fn register(window: &Window) -> Option<Self> {
        let h = window.handle();
        unsafe {
            RegisterHotKey(
                Some(h),
                CAPTURE,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(b'4'),
            )
        }
        .ok()
        .map(|()| Self(h))
    }
}
impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.0), CAPTURE);
        }
    }
}
