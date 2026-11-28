mod blur;
mod bridge;
pub(crate) mod ui;
use crate::{
    capture, config,
    editor::{Editor, Rect},
    error::{FramecutError, Result},
    overlay::Window,
};
use bridge::ffi;
pub(crate) use ffi::{Item, Point, Shape};
use windows::{
    core::Interface,
    Win32::{
        Foundation::{HMODULE, RECT},
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
};
pub(crate) struct Pixels {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}
pub(crate) struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}
pub(crate) fn required<T>(value: Option<T>) -> Result<T> {
    value.ok_or(FramecutError::Message(
        "Windows вернула пустой графический ресурс.",
    ))
}
impl Gpu {
    fn open(window: &Window, w: u32, h: u32) -> Result<(Self, IDXGISwapChain)> {
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: window.handle(),
            Windowed: true.into(),
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            ..Default::default()
        };
        let create = |driver| {
            let (mut dev, mut ctx, mut chain) = (None, None, None);
            unsafe {
                D3D11CreateDeviceAndSwapChain(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&[D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(&desc),
                    Some(&mut chain),
                    Some(&mut dev),
                    None,
                    Some(&mut ctx),
                )?;
            }
            Ok((
                Self {
                    device: required(dev)?,
                    context: required(ctx)?,
                },
                required(chain)?,
            ))
        };
        create(D3D_DRIVER_TYPE_HARDWARE).or_else(|_: FramecutError| create(D3D_DRIVER_TYPE_WARP))
    }
    pub fn texture(&self, desc: D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
        let mut out = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut out))? };
        required(out)
    }
    pub fn view(&self, texture: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        let mut out = None;
        unsafe {
            self.device
                .CreateShaderResourceView(texture, None, Some(&mut out))?
        };
        required(out)
    }
    pub(crate) fn target(&self, tex: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        let mut out = None;
        unsafe {
            self.device
                .CreateRenderTargetView(tex, None, Some(&mut out))?
        };
        required(out)
    }
    fn bind(&self, rt: &ID3D11RenderTargetView) {
        unsafe {
            self.context
                .OMSetRenderTargets(Some(&[Some(rt.clone())]), None);
            self.context.ClearRenderTargetView(rt, &[0., 0., 0., 1.]);
        }
    }
    fn read(&self, source: &ID3D11Texture2D, crop: Rect) -> Result<Pixels> {
        let (w, h) = (crop.width() as u32, crop.height() as u32);
        let mut desc = texture_desc(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 0);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let staging = self.texture(desc)?;
        let region = D3D11_BOX {
            left: crop.a.x as u32,
            top: crop.a.y as u32,
            front: 0,
            right: crop.b.x as u32,
            bottom: crop.b.y as u32,
            back: 1,
        };
        let row = w as usize * 4;
        let mut bytes = vec![0; row * h as usize];
        unsafe {
            self.context
                .CopySubresourceRegion(&staging, 0, 0, 0, 0, source, 0, Some(&region));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for (y, dst) in bytes.chunks_exact_mut(row).enumerate() {
                let src = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                dst.copy_from_slice(std::slice::from_raw_parts(src, row));
            }
            self.context.Unmap(&staging, 0);
        }
        Ok(Pixels {
            width: w,
            height: h,
            bytes,
        })
    }
}
pub(crate) fn texture_desc(w: u32, h: u32, format: DXGI_FORMAT, bind: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind,
        ..Default::default()
    }
}
pub(crate) fn message(hwnd: usize, msg: u32, w: usize, l: isize) -> isize {
    ffi::forward_message(hwnd, msg, w, l)
}
pub(crate) struct Renderer {
    canvas: cxx::UniquePtr<ffi::Canvas>,
    gpu: Gpu,
    chain: IDXGISwapChain,
    back: ID3D11Texture2D,
    rt: ID3D11RenderTargetView,
    snapshot: ID3D11ShaderResourceView,
    blur: ID3D11ShaderResourceView,
    size: Point,
}
impl Renderer {
    pub fn new(window: &Window, desktop: RECT, scale: f32) -> Result<Self> {
        let w = (desktop.right - desktop.left) as u32;
        let h = (desktop.bottom - desktop.top) as u32;
        let (gpu, chain) = Gpu::open(window, w, h)?;
        let raw = capture::grab(&gpu, desktop)?;
        Self::from_snapshot(window, scale, gpu, chain, raw)
    }

    fn from_snapshot(
        window: &Window,
        scale: f32,
        gpu: Gpu,
        chain: IDXGISwapChain,
        raw: ID3D11ShaderResourceView,
    ) -> Result<Self> {
        let back = unsafe { chain.GetBuffer::<ID3D11Texture2D>(0)? };
        let rt = gpu.target(&back)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { back.GetDesc(&mut desc) };
        let (w, h) = (desc.Width, desc.Height);
        let (snapshot, blur) = blur::prepare(&gpu, &raw, w, h)?;
        let font = window.font_bytes()?;
        let canvas = ffi::new_canvas(
            window.handle().0 as usize,
            gpu.device.as_raw() as usize,
            gpu.context.as_raw() as usize,
            &font,
            config::FONT_GLYPH_RANGES,
            config::FONT_SIZE_DIP * scale,
            config::CIRCLE_TESSELLATION_MAX_ERROR_PX,
        )
        .map_err(|e| FramecutError::File {
            operation: "Инициализация интерфейса",
            path: config::FONT_FILE.into(),
            source: std::io::Error::other(e.to_string()),
        })?;
        Ok(Self {
            canvas,
            gpu,
            chain,
            back,
            rt,
            snapshot,
            blur,
            size: Point {
                x: w as f32,
                y: h as f32,
            },
        })
    }
    pub fn size(&self) -> Point {
        self.size
    }
    fn draw(&mut self, scene: &[Item]) {
        self.gpu.bind(&self.rt);
        self.canvas.pin_mut().paint(
            scene,
            self.snapshot.as_raw() as usize,
            self.blur.as_raw() as usize,
            self.size.x,
            self.size.y,
        );
    }
    pub fn frame(&mut self, e: &mut Editor, s: &config::SessionSettings) -> Result<()> {
        let mut scene = e.content();
        let canvas = required(self.canvas.as_ref())?;
        ui::chrome(&mut scene, e, s, |text| canvas.measure(text));
        self.draw(&scene);
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)).ok()? };
        Ok(())
    }
    pub fn read_selection(
        &mut self,
        e: &Editor,
        crop: Rect,
        _s: &config::SessionSettings,
    ) -> Result<Pixels> {
        self.draw(&e.content());
        self.gpu.read(&self.back, crop)
    }
}

#[cfg(test)]
mod tests;
