use crate::{
    error::{FramecutError, Result},
    render::{required, texture_desc, Gpu},
};
use windows::{
    core::Interface,
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, *},
            Gdi::*,
        },
    },
};
const FRAME_WAIT_MS: u32 = 150;
pub(crate) fn grab(gpu: &Gpu, desktop: RECT) -> Result<ID3D11ShaderResourceView> {
    let (w, h) = (
        (desktop.right - desktop.left) as u32,
        (desktop.bottom - desktop.top) as u32,
    );
    let desc = texture_desc(
        w,
        h,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
    );
    let tex = gpu.texture(desc)?;
    if !duplicate(gpu, &tex, desktop)? {
        let gdi = gpu.texture(D3D11_TEXTURE2D_DESC {
            MiscFlags: D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32,
            ..desc
        })?;
        blit(&gdi, desktop)?;
        return gpu.view(&gdi);
    }
    gpu.view(&tex)
}
fn duplicate(gpu: &Gpu, target: &ID3D11Texture2D, desk: RECT) -> Result<bool> {
    let adapter = unsafe { gpu.device.cast::<IDXGIDevice>()?.GetAdapter()? };
    let rt = gpu.target(target)?;
    unsafe { gpu.context.ClearRenderTargetView(&rt, &[0., 0., 0., 1.]) };
    let mut seen = false;
    for index in 0.. {
        let output = match unsafe { adapter.EnumOutputs(index) } {
            Ok(o) => o,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(e.into()),
        };
        let d = unsafe { output.GetDesc()? };
        if !d.AttachedToDesktop.as_bool() {
            continue;
        }
        if d.Rotation != DXGI_MODE_ROTATION_IDENTITY && d.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED
        {
            return Ok(false);
        }
        let dup = match unsafe { output.cast::<IDXGIOutput1>()?.DuplicateOutput(&gpu.device) } {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        if unsafe { dup.AcquireNextFrame(FRAME_WAIT_MS, &mut info, &mut resource) }.is_err() {
            return Ok(false);
        }
        if info.LastPresentTime == 0 {
            unsafe { dup.ReleaseFrame()? };
            return Ok(false);
        }
        let frame =
            required(resource).and_then(|r| r.cast::<ID3D11Texture2D>().map_err(Into::into));
        if let Ok(src) = &frame {
            unsafe {
                gpu.context.CopySubresourceRegion(
                    target,
                    0,
                    (d.DesktopCoordinates.left - desk.left) as u32,
                    (d.DesktopCoordinates.top - desk.top) as u32,
                    0,
                    src,
                    0,
                    None,
                )
            };
        }
        unsafe { dup.ReleaseFrame()? };
        frame?;
        seen = true;
    }
    Ok(seen)
}
fn blit(texture: &ID3D11Texture2D, r: RECT) -> Result<()> {
    let surface: IDXGISurface1 = texture.cast()?;
    unsafe {
        let dst = surface.GetDC(true)?;
        let src = GetDC(None);
        let copied = if src.is_invalid() {
            Err(FramecutError::Message("Рабочий стол недоступен."))
        } else {
            let result = BitBlt(
                dst,
                0,
                0,
                r.right - r.left,
                r.bottom - r.top,
                Some(src),
                r.left,
                r.top,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(None, src);
            result.map_err(Into::into)
        };
        surface.ReleaseDC(None)?;
        copied
    }
}
