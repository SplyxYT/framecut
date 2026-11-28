#[cxx::bridge(namespace = "fc")]
pub(super) mod ffi {
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Point {
        x: f32,
        y: f32,
    }
    #[derive(Clone, Copy)]
    enum Shape {
        Snapshot,
        BlurredImage,
        Fill,
        Outline,
        Line,
        Ellipse,
        Disc,
        Triangle,
        Text,
        Clip,
        Unclip,
    }
    struct Item {
        kind: Shape,
        a: Point,
        b: Point,
        c: Point,
        color: u32,
        thickness: f32,
        radius: f32,
        label: String,
    }
    unsafe extern "C++" {
        include!("native/bridge.hpp");
        type Canvas;
        fn new_canvas(
            hwnd: usize,
            device: usize,
            context: usize,
            font: &[u8],
            ranges: &[u16],
            pixels: f32,
            tolerance: f32,
        ) -> Result<UniquePtr<Canvas>>;
        fn paint(
            self: Pin<&mut Canvas>,
            scene: &[Item],
            snapshot: usize,
            blur: usize,
            width: f32,
            height: f32,
        );
        fn measure(self: &Canvas, text: &str) -> Point;
        fn forward_message(hwnd: usize, msg: u32, w: usize, l: isize) -> isize;
    }
}
