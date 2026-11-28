use super::{required, texture_desc, Gpu};
use crate::{
    config::*,
    error::{FramecutError, Result},
};
use windows::{
    core::{s, PCSTR},
    Win32::Graphics::{
        Direct3D::{Fxc::D3DCompile, ID3DBlob},
        Direct3D11::*,
        Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
    },
};
const GROUP: u32 = 8;
fn bytecode(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}
fn shader(
    gpu: &Gpu,
    entry: &'static str,
    entry_c: PCSTR,
    horizontal: bool,
) -> Result<ID3D11ComputeShader> {
    let hlsl=format!("#define RADIUS {BLUR_RADIUS_TEXELS}\n#define SIGMA {BLUR_SIGMA_TEXELS:.2}\n#define DOWNSAMPLE {BLUR_DOWNSAMPLE}\n#define HORIZONTAL {}\n{}",u8::from(horizontal),include_str!("../../shaders/blur.hlsl"));
    let (mut code, mut log) = (None, None);
    unsafe {
        D3DCompile(
            hlsl.as_ptr().cast(),
            hlsl.len(),
            PCSTR::null(),
            None,
            None,
            entry_c,
            s!("cs_5_0"),
            0,
            0,
            &mut code,
            Some(&mut log),
        )
    }
    .map_err(|source| FramecutError::Shader {
        entry_point: entry,
        source,
        diagnostic: log
            .as_ref()
            .map(bytecode)
            .map(String::from_utf8_lossy)
            .map(|s| s.trim_end_matches('\0').to_owned())
            .unwrap_or_default(),
    })?;
    let mut shader = None;
    unsafe {
        gpu.device
            .CreateComputeShader(bytecode(&required(code)?), None, Some(&mut shader))?
    };
    required(shader)
}
fn pass(
    gpu: &Gpu,
    src: &ID3D11ShaderResourceView,
    shader: &ID3D11ComputeShader,
    w: u32,
    h: u32,
) -> Result<ID3D11ShaderResourceView> {
    let tex = gpu.texture(texture_desc(
        w,
        h,
        DXGI_FORMAT_R8G8B8A8_UNORM,
        (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_UNORDERED_ACCESS).0 as u32,
    ))?;
    let mut out = None;
    unsafe {
        gpu.device
            .CreateUnorderedAccessView(&tex, None, Some(&mut out))?;
        gpu.context.CSSetShader(shader, None);
        gpu.context
            .CSSetShaderResources(0, Some(&[Some(src.clone())]));
        gpu.context
            .CSSetUnorderedAccessViews(0, 1, Some(&out), None);
        gpu.context
            .Dispatch(w.div_ceil(GROUP), h.div_ceil(GROUP), 1);
        gpu.context.CSSetShaderResources(0, Some(&[None]));
        gpu.context
            .CSSetUnorderedAccessViews(0, 1, Some(&None), None);
        gpu.context.CSSetShader(None, None);
    }
    gpu.view(&tex)
}
pub(super) fn prepare(
    gpu: &Gpu,
    src: &ID3D11ShaderResourceView,
    w: u32,
    h: u32,
) -> Result<(ID3D11ShaderResourceView, ID3D11ShaderResourceView)> {
    let snapshot = pass(gpu, src, &shader(gpu, "opaque", s!("opaque"), false)?, w, h)?;
    let (w, h) = (w.div_ceil(BLUR_DOWNSAMPLE), h.div_ceil(BLUR_DOWNSAMPLE));
    let x = pass(
        gpu,
        &snapshot,
        &shader(gpu, "gaussian", s!("gaussian"), true)?,
        w,
        h,
    )?;
    let y = pass(
        gpu,
        &x,
        &shader(gpu, "gaussian", s!("gaussian"), false)?,
        w,
        h,
    )?;
    Ok((snapshot, y))
}
