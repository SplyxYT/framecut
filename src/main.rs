#![windows_subsystem = "windows"]
mod capture;
mod clipboard;
mod config;
mod editor;
mod error;
mod export;
mod hotkey;
mod overlay;
mod render;
mod tray;
use error::Result;
use overlay::{Event, Window};
use render::Renderer;

struct Session {
    editor: editor::Editor,
    render: Renderer,
    desktop: windows::Win32::Foundation::RECT,
    prior: windows::Win32::Foundation::HWND,
}
impl Session {
    fn start(window: &Window) -> Result<Self> {
        let prior = window.foreground();
        let desktop = window.desktop();
        let monitor = window.monitor(window.pointer()?, desktop);
        let scale = config::ui_scale(window.cursor_dpi()?);
        let renderer = Renderer::new(window, desktop, scale)?;
        window.show(desktop)?;
        Ok(Self {
            editor: editor::Editor::new(renderer.size(), monitor, scale),
            render: renderer,
            desktop,
            prior,
        })
    }
}
fn app() -> Result<()> {
    let _environment = overlay::Environment::new()?;
    let Some(_instance) = overlay::Instance::acquire()? else {
        return Ok(());
    };
    let window = Window::new()?;
    let _hotkey = hotkey::Hotkey::register(&window);
    let mut tray = tray::Tray::new(&window, _hotkey.is_some())?;
    let mut settings = config::SessionSettings::default();
    let mut session = Some(Session::start(&window)?);
    loop {
        let events = window.pump(session.is_none());
        let mut action = editor::Action::None;
        for event in events {
            match event {
                Event::Exit => return Ok(()),
                Event::Capture if session.is_none() => match Session::start(&window) {
                    Ok(s) => session = Some(s),
                    Err(e) => overlay::report(&e),
                },
                Event::Menu => tray.menu(&window)?,
                Event::RestoreTray => tray.restore()?,
                Event::Close if session.is_none() => return Ok(()),
                Event::Close | Event::DisplayChanged => action = editor::Action::Cancel,
                Event::Input(input) => {
                    if let Some(s) = session.as_mut() {
                        s.editor.monitor = window.monitor_for_editor(s.editor.anchor(), s.desktop);
                        let result = s.editor.input(input, &mut settings);
                        if result != editor::Action::None {
                            action = result;
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(s) = session.as_mut() {
            let done = match action {
                editor::Action::Cancel => true,
                editor::Action::Save | editor::Action::Copy => {
                    match do_export(&window, s, action, &settings) {
                        Ok(done) => done,
                        Err(e) => {
                            overlay::report(&e);
                            false
                        }
                    }
                }
                editor::Action::None => false,
            };
            if done {
                window.hide(s.prior);
                session = None;
                continue;
            }
            if let Err(e) = s.render.frame(&mut s.editor, &settings) {
                window.hide(s.prior);
                session = None;
                overlay::report(&e);
            }
        }
    }
}
fn do_export(
    window: &Window,
    s: &mut Session,
    action: editor::Action,
    settings: &config::SessionSettings,
) -> Result<bool> {
    let Some(crop) = s.editor.selection() else {
        return Ok(false);
    };
    let pixels = s.render.read_selection(&s.editor, crop, settings)?;
    if action == editor::Action::Copy {
        clipboard::copy(window, &pixels)?;
        Ok(true)
    } else {
        export::save(window, &pixels)
    }
}
fn main() {
    if let Err(error) = app() {
        overlay::report(&error);
    }
}
