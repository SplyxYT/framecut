use crate::{
    error::{FramecutError, Result},
    overlay::{self, Event, Window, TRAY_MSG},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
const CAPTURE: usize = 1;
const EXIT: usize = 2;
struct Menu(HMENU);
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    hotkey: bool,
}
impl Tray {
    pub fn new(window: &Window, hotkey: bool) -> Result<Self> {
        let instance = unsafe { GetModuleHandleW(None)? }.into();
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window.handle(),
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
            uCallbackMessage: TRAY_MSG,
            hIcon: unsafe { LoadIconW(Some(instance), PCWSTR(101_usize as *const u16))? },
            ..Default::default()
        };
        let tip = if hotkey {
            "Framecut · Ctrl+Shift+4"
        } else {
            "Framecut · Новый снимок"
        };
        for (dst, ch) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = ch
        }
        let mut tray = Self { data, hotkey };
        tray.restore()?;
        Ok(tray)
    }
    pub fn restore(&mut self) -> Result<()> {
        if unsafe { Shell_NotifyIconW(NIM_ADD, &self.data) }.as_bool() {
            Ok(())
        } else {
            Err(FramecutError::Message(
                "Не удалось добавить значок в область уведомлений.",
            ))
        }
    }
    pub fn menu(&self, window: &Window) -> Result<()> {
        let p = window.pointer()?;
        unsafe {
            let menu = Menu(CreatePopupMenu()?);
            AppendMenuW(
                menu.0,
                MF_STRING,
                CAPTURE,
                if self.hotkey {
                    w!("Новый снимок\tCtrl+Shift+4")
                } else {
                    w!("Новый снимок")
                },
            )?;
            AppendMenuW(menu.0, MF_STRING, EXIT, w!("Выход"))?;
            let _ = SetForegroundWindow(window.handle());
            let command = TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                None,
                window.handle(),
                None,
            )
            .0 as usize;
            match command {
                CAPTURE => overlay::push(Event::Capture),
                EXIT => overlay::push(Event::Exit),
                _ => {}
            }
        }
        Ok(())
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}
