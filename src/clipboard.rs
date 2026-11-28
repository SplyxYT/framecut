use crate::{
    error::{FramecutError, Result},
    overlay::Window,
    render::Pixels,
};
use std::{ptr, time::Duration};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL},
    Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB},
    System::{DataExchange::*, Memory::*, Ole::CF_DIB},
};
const RETRIES: usize = 6;
struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            let _ = GlobalFree(Some(self.0));
        }
    }
}
struct Open;
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
pub fn copy(window: &Window, p: &Pixels) -> Result<()> {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: p.width as i32,
        biHeight: p.height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: p.bytes.len() as u32,
        ..Default::default()
    };
    let row = p.width as usize * 4;
    let block = unsafe {
        Block(GlobalAlloc(
            GMEM_MOVEABLE,
            size_of_val(&header) + p.bytes.len(),
        )?)
    };
    unsafe {
        let address = GlobalLock(block.0).cast::<u8>();
        if address.is_null() {
            return Err(windows::core::Error::from_thread().into());
        }
        ptr::write(address.cast(), header);
        let bits = address.add(size_of_val(&header));
        for (y, src) in p.bytes.rchunks_exact(row).enumerate() {
            ptr::copy_nonoverlapping(src.as_ptr(), bits.add(y * row), row);
        }
        let _ = GlobalUnlock(block.0);
    }
    for _ in 0..RETRIES {
        if unsafe { OpenClipboard(Some(window.handle())) }.is_ok() {
            let _open = Open;
            unsafe {
                EmptyClipboard()?;
                SetClipboardData(u32::from(CF_DIB.0), Some(HANDLE(block.0 .0)))?;
            }
            std::mem::forget(block);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Err(FramecutError::Message(
        "Буфер обмена занят. Повторите копирование.",
    ))
}
