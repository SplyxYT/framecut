use crate::{
    error::{FramecutError, Result},
    overlay::{wide, Window},
    render::{required, Pixels},
};
use std::{
    ffi::OsString,
    fs::OpenOptions,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{GENERIC_WRITE, HWND},
        Graphics::Imaging::*,
        Storage::FileSystem::*,
        System::{Com::*, SystemInformation::GetLocalTime},
        UI::Controls::Dialogs::*,
    },
};
fn filename() -> String {
    let t = unsafe { GetLocalTime() };
    format!(
        "Framecut-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
fn choose(owner: HWND) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    for (dst, ch) in buffer.iter_mut().zip(filename().encode_utf16()) {
        *dst = ch
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: w!("Изображение PNG\0*.png\0"),
        lpstrDefExt: w!("png"),
        lpstrTitle: w!("Сохранить снимок"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut dialog) }.as_bool() {
        if unsafe { CommDlgExtendedError() }.0 == 0 {
            return Ok(None);
        }
        return Err(FramecutError::Message(
            "Не удалось открыть диалог сохранения.",
        ));
    }
    let n = buffer
        .iter()
        .position(|&c| c == 0)
        .ok_or(FramecutError::Message("Недопустимое имя файла."))?;
    Ok(Some(OsString::from_wide(&buffer[..n]).into()))
}
fn encode(path: &Path, p: &Pixels) -> Result<()> {
    let name = wide(path.as_os_str());
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(PCWSTR(name.as_ptr()), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = required(frame)?;
        frame.Initialize(None)?;
        frame.SetSize(p.width, p.height)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format)?;
        if format != GUID_WICPixelFormat32bppBGRA {
            return Err(FramecutError::Message("Кодек PNG отклонил формат BGRA."));
        }
        frame.WritePixels(p.height, p.width * 4, &p.bytes)?;
        frame.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn temporary(dest: &Path) -> Result<Temporary> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    loop {
        let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let p = dest.with_file_name(format!(".framecut-{}-{seq}.tmp", std::process::id()));
        if p == dest {
            continue;
        }
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(Temporary(p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(source) => {
                return Err(FramecutError::File {
                    operation: "Не удалось создать файл",
                    path: p,
                    source,
                })
            }
        }
    }
}
pub fn save(window: &Window, p: &Pixels) -> Result<bool> {
    let Some(path) = choose(window.handle())? else {
        return Ok(false);
    };
    let tmp = temporary(&path)?;
    encode(&tmp.0, p)?;
    let source = wide(tmp.0.as_os_str());
    let dest = wide(path.as_os_str());
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(dest.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )?;
    }
    Ok(true)
}
