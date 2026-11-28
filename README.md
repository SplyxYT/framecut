# Framecut

Framecut is a screenshot editor for Windows. Drag a rectangle on the desktop, mark it up, then copy the selection to the clipboard or save it as a PNG. After each capture, Framecut stays in the system tray.

The editor is written in Rust and uses Dear ImGui with Direct3D 11. The interface is in Russian.

## Build

Install Rust and the Visual Studio C++ Build Tools with the Windows SDK. From the repository root, run:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --release --locked
```

The executable is written to `target\x86_64-pc-windows-msvc\release\framecut.exe`. A prebuilt Windows x64 executable is available in [Releases](https://github.com/SplyxYT/framecut/releases).

## Quick start

1. Run `framecut.exe` and drag to select part of the screen.
2. Pick a tool from the vertical toolbar. The colored circle opens the palette and stroke widths.
3. Press **Ctrl+C** to copy the selection with its annotations, or **Ctrl+S** to save a PNG.
4. Press **Ctrl+Shift+4** for another capture. Clicking the tray icon or launching the executable again also starts a capture.

With the pointer selected, drag inside the selection to move it or drag a handle to resize it. Right-click the tray icon and select **Выход** to quit.

To blur part of the screenshot, press **8** and drag a rectangle inside the capture. Drag again to blur another area. Each rectangle can be undone separately. Arrows, highlights and other annotations stay visible over the blurred image.

| Key | Action |
| --- | --- |
| 1 | Pointer |
| 2, 3, 4 | Pen, line, arrow |
| 5, 6, 7 | Rectangle, ellipse, highlighter |
| 8 | Blur a region |
| Ctrl+Z / Ctrl+Y | Undo / redo an annotation |
| Enter or Ctrl+C | Copy |
| Ctrl+S | Save PNG |
| Esc | Close the palette or cancel the capture |

## Display support

Framecut targets Windows 10 version 1703 and later, including Windows 11, on x64. It uses Direct3D feature level 11.0 and takes the interface scale from the monitor under the cursor when capture starts.

The capture surface spans the virtual desktop, including monitors to the left of or above the primary display. The current renderer uses one graphics adapter and one texture for the desktop. Cross-adapter composition, tiled overlays and explicit rotation of individual outputs are unsupported.

## Development checks

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For display or input changes, check the [manual test cases](docs/testing.md). Dear ImGui 1.91.9b is bundled under its [MIT license](vendor/imgui/LICENSE.txt).
