use super::{Item, Point, Shape};
use crate::{
    config::*,
    editor::{item, pt, Editor, Rect, Tool, TOOLS},
};
use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Hit {
    Tool(Tool),
    Palette,
    New,
    Undo,
    Redo,
    Copy,
    Save,
    Close,
    Color(Rgba),
    Width(StrokeWidth),
    Blur,
    Background,
}
const ACTIONS: [Hit; 6] = [
    Hit::New,
    Hit::Undo,
    Hit::Redo,
    Hit::Copy,
    Hit::Save,
    Hit::Close,
];
const POP_WIDTH: f32 = 224.;
const POP_HEIGHT: f32 = 108.;
const HOVER_DELAY: Duration = Duration::from_millis(360);
fn place(m: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::xy(
        x.clamp(m.a.x, (m.b.x - w).max(m.a.x)),
        y.clamp(m.a.y, (m.b.y - h).max(m.a.y)),
        w,
        h,
    )
}
struct Layout {
    panels: Vec<Rect>,
    buttons: Vec<(Rect, Hit)>,
}
fn layout(e: &Editor) -> Layout {
    let mut out = Layout {
        panels: vec![],
        buttons: vec![],
    };
    let Some(r) = e.selection() else { return out };
    let m = e.monitor;
    let s = e.scale;
    let p = PANEL_PADDING_DIP * s;
    let g = PANEL_GAP_DIP * s;
    let c = TOOL_CELL_DIP * s;
    let t = c + 2. * p;
    let sx = if r.b.x + g + t <= m.b.x {
        r.b.x + g
    } else if r.a.x - g - t >= m.a.x {
        r.a.x - g - t
    } else {
        r.b.x - g - t
    };
    let side_height = (TOOLS.len() + 1) as f32 * c + 2. * p;
    let side = place(m, sx, r.b.y - side_height, t, side_height);
    let by = if r.b.y + g + t <= m.b.y {
        r.b.y + g
    } else if r.a.y - g - t >= m.a.y {
        r.a.y - g - t
    } else {
        r.b.y - g - t
    };
    let bar_width = ACTIONS.len() as f32 * c + 2. * p;
    let mut bar = place(m, r.b.x - bar_width, by, bar_width, t);
    if bar.b.x > side.a.x && bar.a.x < side.b.x && bar.a.y < side.b.y && bar.b.y > side.a.y {
        if side.a.y >= m.a.y + t + g {
            bar = place(m, bar.a.x, side.a.y - t - g, bar.width(), t)
        } else {
            bar = place(m, bar.a.x, side.b.y + g, bar.width(), t)
        }
    }
    out.panels.extend([side, bar]);
    for (i, hit) in TOOLS
        .into_iter()
        .map(Hit::Tool)
        .chain([Hit::Palette])
        .enumerate()
    {
        out.buttons.push((
            Rect::xy(side.a.x + p, side.a.y + p + i as f32 * c, c, c),
            hit,
        ));
    }
    for (i, hit) in ACTIONS.into_iter().enumerate() {
        out.buttons
            .push((Rect::xy(bar.a.x + p + i as f32 * c, bar.a.y + p, c, c), hit));
    }
    if e.palette {
        let width = POP_WIDTH * s;
        let x = if side.b.x + g + width <= m.b.x {
            side.b.x + g
        } else {
            side.a.x - g - width
        };
        let popup = place(m, x, side.b.y - POP_HEIGHT * s, width, POP_HEIGHT * s);
        out.panels.push(popup);
        out.buttons.push((popup, Hit::Background));
        let origin = popup.a + pt(8. * s, 8. * s);
        for (i, color) in PALETTE.into_iter().enumerate() {
            out.buttons.push((
                Rect::xy(origin.x + i as f32 * 35. * s, origin.y, 31. * s, 23. * s),
                Hit::Color(color),
            ))
        }
        for (i, width) in StrokeWidth::ALL.into_iter().enumerate() {
            out.buttons.push((
                Rect::xy(
                    origin.x + i as f32 * 70. * s,
                    origin.y + 30. * s,
                    64. * s,
                    24. * s,
                ),
                Hit::Width(width),
            ))
        }
        out.buttons.push((
            Rect::xy(origin.x, origin.y + 62. * s, 208. * s, 27. * s),
            Hit::Blur,
        ));
    }
    out
}
pub(crate) fn hit(e: &Editor, p: Point) -> Option<Hit> {
    let l = layout(e);
    l.buttons
        .iter()
        .rev()
        .find(|(r, _)| r.contains(p))
        .map(|(_, h)| *h)
        .or_else(|| {
            l.panels
                .iter()
                .any(|r| r.contains(p))
                .then_some(Hit::Background)
        })
}
fn rect(scene: &mut Vec<Item>, kind: Shape, r: Rect, color: Rgba, radius: f32) {
    let mut i = item(kind, r.a, r.b, color);
    i.radius = radius;
    scene.push(i);
}
fn label(scene: &mut Vec<Item>, at: Point, text: &str, color: Rgba) {
    let mut i = item(Shape::Text, at, at, color);
    i.label = text.into();
    scene.push(i);
}
fn panel(scene: &mut Vec<Item>, r: Rect, s: f32, blur: bool) {
    let round = PANEL_RADIUS_DIP * s;
    if blur {
        rect(scene, Shape::BlurredImage, r, [255; 4], round)
    }
    rect(
        scene,
        Shape::Fill,
        r,
        if blur {
            BLURRED_PANEL_TINT
        } else {
            SOLID_PANEL
        },
        round,
    );
    rect(scene, Shape::Outline, r, PANEL_BORDER, round);
}
fn hint(h: Hit) -> &'static str {
    match h {
        Hit::Tool(t) => match t {
            Tool::Pointer => "Указатель · 1",
            Tool::Pen => "Карандаш · 2",
            Tool::Line => "Линия · 3",
            Tool::Arrow => "Стрелка · 4",
            Tool::Rectangle => "Прямоугольник · 5",
            Tool::Ellipse => "Эллипс · 6",
            Tool::Highlight => "Маркер · 7",
            Tool::Blur => "Размыть область · 8",
        },
        Hit::New => "Выделить заново",
        Hit::Undo => "Отменить · Ctrl+Z",
        Hit::Redo => "Повторить · Ctrl+Y",
        Hit::Copy => "Копировать · Ctrl+C",
        Hit::Save => "Сохранить PNG · Ctrl+S",
        Hit::Close => "Закрыть · Esc",
        Hit::Palette => "Цвет и толщина",
        _ => "",
    }
}
fn icon(scene: &mut Vec<Item>, h: Hit, r: Rect, s: f32, col: Rgba) {
    let mid = (r.a + r.b) * 0.5;
    let pos = |x: f32, y: f32| mid + pt(x * s, y * s);
    let paths: &[&[(i8, i8)]] = match h {
        Hit::Tool(Tool::Pointer) => &[&[
            (-5, -7),
            (-4, 6),
            (-1, 2),
            (3, 7),
            (5, 5),
            (1, 0),
            (6, -1),
            (-5, -7),
        ]],
        Hit::Tool(Tool::Pen) => &[
            &[(-6, 6), (-4, 1), (4, -7), (7, -4), (-1, 4), (-6, 6)],
            &[(2, -5), (5, -2)],
        ],
        Hit::Tool(Tool::Line) => &[&[(-6, 6), (6, -6)]],
        Hit::Tool(Tool::Arrow) => &[&[(-6, 6), (6, -6), (6, 0)], &[(6, -6), (0, -6)]],
        Hit::Tool(Tool::Rectangle) => &[&[(-7, -5), (7, -5), (7, 5), (-7, 5), (-7, -5)]],
        Hit::Tool(Tool::Highlight) => &[
            &[(-5, 1), (2, -6), (6, -2), (-1, 5), (-5, 1)],
            &[(-6, 7), (7, 7)],
        ],
        Hit::New => &[
            &[(-7, -3), (-7, -7), (-3, -7)],
            &[(3, -7), (7, -7), (7, -3)],
            &[(7, 3), (7, 7), (3, 7)],
            &[(-3, 7), (-7, 7), (-7, 3)],
            &[(-3, 0), (3, 0)],
            &[(0, -3), (0, 3)],
        ],
        Hit::Undo => &[
            &[(-2, -6), (-6, -2), (-2, 2)],
            &[(-6, -2), (2, -2), (6, 1), (5, 5), (1, 6)],
        ],
        Hit::Redo => &[
            &[(2, -6), (6, -2), (2, 2)],
            &[(6, -2), (-2, -2), (-6, 1), (-5, 5), (-1, 6)],
        ],
        Hit::Copy => &[
            &[(-3, -3), (6, -3), (6, 7), (-3, 7), (-3, -3)],
            &[(-6, 3), (-6, -6), (3, -6)],
        ],
        Hit::Save => &[
            &[(-6, -7), (4, -7), (7, -4), (7, 7), (-6, 7), (-6, -7)],
            &[(-3, -7), (-3, -2), (3, -2), (3, -7)],
            &[(-3, 7), (-3, 2), (4, 2), (4, 7)],
        ],
        Hit::Close => &[&[(-5, -5), (5, 5)], &[(5, -5), (-5, 5)]],
        _ => &[],
    };
    for path in paths {
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut it = item(
                Shape::Line,
                pos(a.0.into(), a.1.into()),
                pos(b.0.into(), b.1.into()),
                col,
            );
            it.thickness = 1.6 * s;
            scene.push(it);
        }
    }
    if h == Hit::Tool(Tool::Ellipse) {
        let mut it = item(Shape::Ellipse, pos(-7., -5.), pos(7., 5.), col);
        it.thickness = 1.6 * s;
        scene.push(it)
    }
    if h == Hit::Tool(Tool::Blur) {
        for (x, radius) in [(-5., 2.1), (0., 1.5), (5., 0.9)] {
            for y in [-5., 0., 5.] {
                let center = pos(x, y);
                let mut dot = item(Shape::Disc, center, center, col);
                dot.radius = radius * s;
                scene.push(dot);
            }
        }
    }
    if h == Hit::Palette {
        let mut it = item(Shape::Disc, mid, mid, INK);
        it.radius = 7. * s;
        scene.push(it);
        let mut it = item(Shape::Disc, mid, mid, col);
        it.radius = 5.5 * s;
        scene.push(it)
    }
}
fn pill(scene: &mut Vec<Item>, r: Rect, text: &str, s: f32, glass: bool) {
    panel(scene, r, s, glass);
    label(scene, r.a + pt(7. * s, 4. * s), text, INK);
}
pub(crate) fn chrome(
    scene: &mut Vec<Item>,
    e: &mut Editor,
    settings: &SessionSettings,
    measure: impl Fn(&str) -> Point,
) {
    let s = e.scale;
    let m = e.monitor;
    let screen = e.bounds;
    let glass = settings.blur_panels;
    let target = if glass { 1. } else { 0. };
    let step = e.last_frame.elapsed().as_secs_f32() / CHECKBOX_TRANSITION.as_secs_f32();
    e.last_frame = Instant::now();
    if e.animation < 0. {
        e.animation = target
    } else {
        e.animation += (target - e.animation).clamp(-step, step)
    }
    let Some(r) = e.visible_crop() else {
        rect(scene, Shape::Fill, screen, [8, 12, 17, 89], 0.);
        let text = "Выделите область мышью     ·     Esc — отмена";
        let size = measure(text) + pt(14. * s, 8. * s);
        pill(
            scene,
            place(
                m,
                (m.a.x + m.b.x - size.x) / 2.,
                m.a.y + 24. * s,
                size.x,
                size.y,
            ),
            text,
            s,
            glass,
        );
        return;
    };
    for area in [
        Rect::new(screen.a, pt(screen.b.x, r.a.y)),
        Rect::new(pt(0., r.b.y), screen.b),
        Rect::new(pt(0., r.a.y), pt(r.a.x, r.b.y)),
        Rect::new(pt(r.b.x, r.a.y), pt(screen.b.x, r.b.y)),
    ] {
        rect(scene, Shape::Fill, area, [8, 12, 17, 153], 0.)
    }
    rect(scene, Shape::Outline, r, [240, 247, 247, 240], 0.);
    if e.tool == Tool::Pointer {
        for p in r.handles() {
            rect(
                scene,
                Shape::Fill,
                Rect::new(p - pt(2., 2.) * s, p + pt(2., 2.) * s),
                INK,
                0.,
            );
        }
    }
    let dim = format!("{} × {}", r.width() as u32, r.height() as u32);
    let size = measure(&dim) + pt(14., 8.) * s;
    pill(
        scene,
        place(m, r.a.x, r.a.y - size.y - 2. * s, size.x, size.y),
        &dim,
        s,
        glass,
    );
    if !e.idle() {
        return;
    }
    let l = layout(e);
    for r in l.panels.iter().take(2) {
        panel(scene, *r, s, glass)
    }
    for (r, h) in l.buttons {
        let hovered = r.contains(e.mouse);
        let active = matches!(h,Hit::Tool(t) if t==e.tool) || matches!(h,Hit::Palette if e.palette);
        if h == Hit::Background {
            panel(scene, r, s, glass);
            continue;
        }
        if active || hovered {
            rect(
                scene,
                Shape::Fill,
                r,
                if active {
                    [55, 76, 76, 255]
                } else {
                    [62, 67, 75, 255]
                },
                4. * s,
            )
        }
        let col = match h {
            Hit::Undo if !e.history().0 => [101, 107, 118, 255],
            Hit::Redo if !e.history().1 => [101, 107, 118, 255],
            Hit::Palette => settings.pen_color,
            Hit::Copy => ACCENT,
            _ if active => ACCENT,
            _ => INK,
        };
        match h {
            Hit::Color(c) => {
                rect(scene, Shape::Fill, r, c, 4. * s);
                if c == settings.pen_color {
                    rect(scene, Shape::Outline, r, ACCENT, 4. * s)
                }
            }
            Hit::Width(w) => {
                if w == settings.stroke_width {
                    rect(scene, Shape::Outline, r, ACCENT, 4. * s)
                }
                label(
                    scene,
                    r.a + pt(9., 3.) * s,
                    &format!("{} px", w.pixels()),
                    INK,
                )
            }
            Hit::Blur => {
                let b = Rect::new(r.a + pt(2., 5.) * s, r.a + pt(19., 22.) * s);
                let t = e.animation;
                let mut bg = SOLID_PANEL;
                for i in 0..3 {
                    bg[i] = (bg[i] as f32 + (ACCENT[i] as f32 - bg[i] as f32) * t) as u8
                }
                rect(scene, Shape::Fill, b, bg, CHECKBOX_RADIUS_DIP * s);
                rect(scene, Shape::Outline, b, ACCENT, CHECKBOX_RADIUS_DIP * s);
                if t > 0. {
                    let p = b.a + pt(4., 9.) * s;
                    let q = b.a + pt(7., 12.) * s;
                    let end = b.a + pt(14., 5.) * s;
                    let mut col = [26, 37, 39, 255];
                    col[3] = (255. * t) as u8;
                    scene.push(item(Shape::Line, p, q, col));
                    scene.push(item(Shape::Line, q, q + (end - q) * t, col));
                }
                label(scene, r.a + pt(26., 4.) * s, "Размывать фон панелей", INK);
            }
            _ => icon(scene, h, r, s, col),
        }
    }
    if e.hover_since.elapsed() >= HOVER_DELAY {
        if let Some(h) = hit(e, e.mouse) {
            let text = hint(h);
            if !text.is_empty() {
                let sz = measure(text) + pt(14., 8.) * s;
                pill(
                    scene,
                    place(m, e.mouse.x + 12. * s, e.mouse.y + 18. * s, sz.x, sz.y),
                    text,
                    s,
                    glass,
                )
            }
        }
    }
}
