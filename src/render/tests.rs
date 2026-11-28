use super::*;
use crate::{
    config::SessionSettings,
    editor::{pt, Input, Key, Tool},
    overlay::Environment,
};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

const WIDTH: u32 = 641;
const HEIGHT: u32 = 481;

fn checkerboard(gpu: &Gpu) -> Result<ID3D11ShaderResourceView> {
    let pixels: Vec<u32> = (0..WIDTH * HEIGHT)
        .map(|i| {
            if (i % WIDTH / 4 + i / WIDTH / 4).is_multiple_of(2) {
                0xffffffff
            } else {
                0xff000000
            }
        })
        .collect();
    let desc = texture_desc(
        WIDTH,
        HEIGHT,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        D3D11_BIND_SHADER_RESOURCE.0 as u32,
    );
    let data = D3D11_SUBRESOURCE_DATA {
        pSysMem: pixels.as_ptr().cast(),
        SysMemPitch: WIDTH * 4,
        SysMemSlicePitch: 0,
    };
    let mut texture = None;
    unsafe {
        gpu.device
            .CreateTexture2D(&desc, Some(&data), Some(&mut texture))?
    };
    gpu.view(&required(texture)?)
}

#[test]
#[ignore = "requires a Windows desktop and Direct3D 11"]
fn blur_changes_only_the_dragged_regions() -> Result<()> {
    let _env = Environment::new()?;
    let window = Window::new()?;
    unsafe {
        SetWindowPos(
            window.handle(),
            None,
            0,
            0,
            WIDTH as i32,
            HEIGHT as i32,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )?
    };
    let (gpu, chain) = Gpu::open(&window, WIDTH, HEIGHT)?;
    let source = checkerboard(&gpu)?;
    let mut renderer = Renderer::from_snapshot(&window, 1., gpu, chain, source)?;
    let size = renderer.size();
    let mut editor = Editor::new(size, Rect::new(pt(0., 0.), size), 1.);
    let mut settings = SessionSettings {
        blur_panels: false,
        ..SessionSettings::default()
    };
    let crop = Rect::xy(40., 50., 450., 320.);
    let first = Rect::xy(80., 95., 100., 70.);
    let second = Rect::xy(350., 300., 140., 70.);
    editor.input(Input::Down(crop.a), &mut settings);
    editor.input(Input::Up(crop.b), &mut settings);
    editor.input(Input::Key(Key::Tool(Tool::Line)), &mut settings);
    editor.input(Input::Down(pt(90., 120.)), &mut settings);
    editor.input(Input::Up(pt(160., 120.)), &mut settings);
    let original = renderer.read_selection(&editor, crop, &settings)?;
    editor.input(Input::Key(Key::Tool(Tool::Blur)), &mut settings);
    editor.input(Input::Down(first.b), &mut settings);
    editor.input(Input::Move(first.a), &mut settings);
    let preview = renderer.read_selection(&editor, crop, &settings)?;
    editor.input(Input::Up(first.a), &mut settings);
    editor.input(Input::Down(second.a), &mut settings);
    editor.input(Input::Up(size), &mut settings);
    let blurred = renderer.read_selection(&editor, crop, &settings)?;
    let (before_pixels, _) = original.bytes.as_chunks::<4>();
    let (after_pixels, _) = blurred.bytes.as_chunks::<4>();
    for (i, (before, after)) in before_pixels.iter().zip(after_pixels).enumerate() {
        let p = crop.a
            + pt(
                (i as u32 % original.width) as f32,
                (i as u32 / original.width) as f32,
            );
        if (first.contains(p) || second.contains(p)) && before[0] == before[2] {
            assert!((100..=155).contains(&after[0]), "unblurred pixel at {p:?}");
        } else {
            assert_eq!(before, after, "unexpected change at {p:?}");
        }
    }
    editor.input(Input::Key(Key::Undo), &mut settings);
    assert_eq!(
        renderer.read_selection(&editor, crop, &settings)?.bytes,
        preview.bytes
    );
    editor.input(Input::Down(first.a), &mut settings);
    editor.input(Input::Up(first.a), &mut settings);
    editor.input(Input::Key(Key::Redo), &mut settings);
    assert_eq!(
        renderer.read_selection(&editor, crop, &settings)?.bytes,
        blurred.bytes
    );
    Ok(())
}
