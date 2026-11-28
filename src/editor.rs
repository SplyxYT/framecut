use crate::{
    config::{Rgba, SessionSettings},
    render::{
        ui::{self, Hit},
        Item, Point, Shape,
    },
};
use std::{
    ops::{Add, Mul, Sub},
    time::Instant,
};
pub(crate) fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}
impl Add for Point {
    type Output = Point;
    fn add(self, r: Self) -> Self {
        pt(self.x + r.x, self.y + r.y)
    }
}
impl Sub for Point {
    type Output = Point;
    fn sub(self, r: Self) -> Self {
        pt(self.x - r.x, self.y - r.y)
    }
}
impl Mul<f32> for Point {
    type Output = Point;
    fn mul(self, r: f32) -> Self {
        pt(self.x * r, self.y * r)
    }
}
impl Point {
    fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
}
#[derive(Copy, Clone, Default, Debug)]
pub(crate) struct Rect {
    pub a: Point,
    pub b: Point,
}
impl Rect {
    pub fn new(a: Point, b: Point) -> Self {
        Self {
            a: pt(a.x.min(b.x), a.y.min(b.y)),
            b: pt(a.x.max(b.x), a.y.max(b.y)),
        }
    }
    pub fn xy(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::new(pt(x, y), pt(x + w, y + h))
    }
    pub fn width(self) -> f32 {
        self.b.x - self.a.x
    }
    pub fn height(self) -> f32 {
        self.b.y - self.a.y
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.a.x && p.x < self.b.x && p.y >= self.a.y && p.y < self.b.y
    }
    pub fn clamp(self, p: Point) -> Point {
        pt(p.x.clamp(self.a.x, self.b.x), p.y.clamp(self.a.y, self.b.y))
    }
    pub fn shift(self, d: Point) -> Self {
        Self {
            a: self.a + d,
            b: self.b + d,
        }
    }
    pub fn handles(self) -> [Point; 8] {
        let m = (self.a + self.b) * 0.5;
        [
            self.a,
            pt(m.x, self.a.y),
            pt(self.b.x, self.a.y),
            pt(self.b.x, m.y),
            self.b,
            pt(m.x, self.b.y),
            pt(self.a.x, self.b.y),
            pt(self.a.x, m.y),
        ]
    }
}
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tool {
    #[default]
    Pointer,
    Pen,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Highlight,
    Blur,
}
pub(crate) const TOOLS: [Tool; 8] = [
    Tool::Pointer,
    Tool::Pen,
    Tool::Line,
    Tool::Arrow,
    Tool::Rectangle,
    Tool::Ellipse,
    Tool::Highlight,
    Tool::Blur,
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    Copy,
    Save,
    Cancel,
}
#[derive(Clone, Copy)]
pub(crate) enum Input {
    Move(Point),
    Down(Point),
    Up(Point),
    Lost,
    Key(Key),
}
#[derive(Clone, Copy)]
pub(crate) enum Key {
    Tool(Tool),
    Copy,
    Save,
    Undo,
    Redo,
    Escape,
}
struct Mark {
    tool: Tool,
    points: Vec<Point>,
    color: Rgba,
    width: f32,
}
pub(crate) fn item(kind: Shape, a: Point, b: Point, color: Rgba) -> Item {
    Item {
        kind,
        a,
        b,
        c: Point::default(),
        color: u32::from_le_bytes(color),
        thickness: 1.,
        radius: 0.,
        label: String::new(),
    }
}
fn paint(mark: &Mark, out: &mut Vec<Item>) {
    let (Some(&a), Some(&b)) = (mark.points.first(), mark.points.last()) else {
        return;
    };
    let r = Rect::new(a, b);
    let mut draw = |kind, a, b| {
        let mut it = item(kind, a, b, mark.color);
        it.thickness = mark.width;
        out.push(it);
    };
    match mark.tool {
        Tool::Pointer => {}
        Tool::Pen => {
            for p in mark.points.windows(2) {
                draw(Shape::Line, p[0], p[1]);
            }
            for &p in &mark.points {
                let mut it = item(Shape::Disc, p, p, mark.color);
                it.radius = mark.width / 2.;
                out.push(it);
            }
        }
        Tool::Line => draw(Shape::Line, a, b),
        Tool::Arrow => {
            draw(Shape::Line, a, b);
            let length = (b - a).len();
            if length > 0. {
                let dir = (b - a) * (1. / length);
                let head = (length * 0.6).min(mark.width * 4. + 5.);
                let base = b - dir * head;
                let wing = pt(-dir.y, dir.x) * (head * 0.45);
                let mut it = item(Shape::Triangle, b, base + wing, mark.color);
                it.c = base - wing;
                out.push(it);
            }
        }
        Tool::Rectangle => draw(Shape::Outline, r.a, r.b),
        Tool::Ellipse => draw(Shape::Ellipse, r.a, r.b),
        Tool::Blur => out.push(item(Shape::BlurredImage, r.a, r.b, [255; 4])),
        Tool::Highlight => {
            let mut color = mark.color;
            color[3] = 85;
            out.push(item(Shape::Fill, r.a, r.b, color));
        }
    }
}
enum Drag {
    Idle,
    Select(Point),
    Move(Point),
    Resize(usize),
    Draw(Mark),
}
pub(crate) struct Editor {
    crop: Option<Rect>,
    drag: Drag,
    marks: Vec<Mark>,
    redo: Vec<Mark>,
    pub monitor: Rect,
    pub bounds: Rect,
    pub scale: f32,
    pub tool: Tool,
    pub palette: bool,
    pub mouse: Point,
    pub hover_since: Instant,
    pub animation: f32,
    pub last_frame: Instant,
}
impl Editor {
    pub fn new(size: Point, monitor: Rect, scale: f32) -> Self {
        Self {
            crop: None,
            drag: Drag::Idle,
            marks: vec![],
            redo: vec![],
            monitor,
            bounds: Rect::new(Point::default(), size),
            scale,
            tool: Tool::Pointer,
            palette: false,
            mouse: pt(-1., -1.),
            hover_since: Instant::now(),
            animation: -1.,
            last_frame: Instant::now(),
        }
    }
    pub fn selection(&self) -> Option<Rect> {
        self.crop.filter(|r| r.width() >= 2. && r.height() >= 2.)
    }
    pub fn visible_crop(&self) -> Option<Rect> {
        self.crop
    }
    pub fn anchor(&self) -> Option<Point> {
        self.crop.map(|r| r.b - pt(1., 1.))
    }
    pub fn idle(&self) -> bool {
        matches!(self.drag, Drag::Idle)
    }
    pub fn history(&self) -> (bool, bool) {
        (!self.marks.is_empty(), !self.redo.is_empty())
    }
    pub fn content(&self) -> Vec<Item> {
        let mut items = vec![item(
            Shape::Snapshot,
            self.bounds.a,
            self.bounds.b,
            [255; 4],
        )];
        if let Some(r) = self.selection() {
            items.push(item(Shape::Clip, r.a, r.b, [0; 4]));
            let preview = match &self.drag {
                Drag::Draw(mark) => Some(mark),
                _ => None,
            };
            let marks = self.marks.iter().chain(preview);
            for mark in marks
                .clone()
                .filter(|m| m.tool == Tool::Blur)
                .chain(marks.filter(|m| m.tool != Tool::Blur))
            {
                paint(mark, &mut items);
            }
            items.push(item(Shape::Unclip, r.a, r.b, [0; 4]));
        }
        items
    }
    fn apply(&mut self, hit: Hit, s: &mut SessionSettings) -> Action {
        match hit {
            Hit::Tool(tool) => {
                self.tool = tool;
                self.palette = false
            }
            Hit::Palette => self.palette = !self.palette,
            Hit::Color(color) => s.pen_color = color,
            Hit::Width(width) => s.stroke_width = width,
            Hit::Blur => s.blur_panels = !s.blur_panels,
            Hit::New => {
                self.crop = None;
                self.marks.clear();
                self.redo.clear();
                self.palette = false;
                self.tool = Tool::Pointer
            }
            Hit::Undo => {
                if let Some(m) = self.marks.pop() {
                    self.redo.push(m)
                }
            }
            Hit::Redo => {
                if let Some(m) = self.redo.pop() {
                    self.marks.push(m)
                }
            }
            Hit::Copy => return Action::Copy,
            Hit::Save => return Action::Save,
            Hit::Close => return Action::Cancel,
            Hit::Background => {}
        }
        Action::None
    }
    pub fn input(&mut self, event: Input, settings: &mut SessionSettings) -> Action {
        match event {
            Input::Key(Key::Escape) => {
                if self.palette {
                    self.palette = false
                } else {
                    return Action::Cancel;
                }
            }
            Input::Key(k) if self.idle() && self.selection().is_some() => {
                return self.apply(
                    match k {
                        Key::Tool(t) => Hit::Tool(t),
                        Key::Copy => Hit::Copy,
                        Key::Save => Hit::Save,
                        Key::Undo => Hit::Undo,
                        Key::Redo => Hit::Redo,
                        Key::Escape => Hit::Close,
                    },
                    settings,
                )
            }
            Input::Down(p) => {
                self.mouse = p;
                if self.idle() {
                    if let Some(hit) = ui::hit(self, p) {
                        return self.apply(hit, settings);
                    }
                    if self.palette {
                        self.palette = false
                    } else {
                        self.begin(p, settings);
                    }
                }
            }
            Input::Move(p) => {
                if self.mouse != p {
                    self.hover_since = Instant::now()
                }
                self.mouse = p;
                self.motion(p);
            }
            Input::Up(p) => {
                self.motion(p);
                self.finish();
            }
            Input::Lost => self.finish(),
            _ => {}
        }
        Action::None
    }
    fn begin(&mut self, p: Point, s: &SessionSettings) {
        let p = self.bounds.clamp(p);
        if let Some(r) = self.selection() {
            if self.tool == Tool::Pointer {
                if let Some((i, _)) = r
                    .handles()
                    .iter()
                    .enumerate()
                    .map(|(i, h)| (i, (*h - p).len()))
                    .filter(|(_, d)| *d <= 6. * self.scale)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    self.drag = Drag::Resize(i);
                    return;
                }
                if r.contains(p) {
                    self.drag = Drag::Move(p);
                    return;
                }
            } else {
                if r.contains(p) {
                    self.drag = Drag::Draw(Mark {
                        tool: self.tool,
                        points: vec![p, p],
                        color: s.pen_color,
                        width: s.stroke_width.pixels().into(),
                    });
                }
                return;
            }
        }
        self.crop = Some(Rect::new(p, p));
        self.drag = Drag::Select(p);
        self.marks.clear();
        self.redo.clear();
    }
    fn motion(&mut self, p: Point) {
        let p = self.bounds.clamp(p);
        let Some(r) = self.crop.as_mut() else { return };
        match &mut self.drag {
            Drag::Idle => {}
            Drag::Select(start) => *r = Rect::new(*start, p),
            Drag::Move(last) => {
                let d = p - *last;
                let shift = pt(
                    d.x.clamp(-r.a.x, self.bounds.b.x - r.b.x),
                    d.y.clamp(-r.a.y, self.bounds.b.y - r.b.y),
                );
                *last = *last + shift;
                *r = r.shift(shift);
                for m in self.marks.iter_mut().chain(&mut self.redo) {
                    for p in &mut m.points {
                        *p = *p + shift;
                    }
                }
            }
            Drag::Resize(i) => {
                if matches!(*i, 0 | 6 | 7) {
                    r.a.x = p.x.min(r.b.x - 2.)
                }
                if matches!(*i, 2..=4) {
                    r.b.x = p.x.max(r.a.x + 2.)
                }
                if matches!(*i, 0..=2) {
                    r.a.y = p.y.min(r.b.y - 2.)
                }
                if matches!(*i, 4..=6) {
                    r.b.y = p.y.max(r.a.y + 2.)
                }
            }
            Drag::Draw(m) => {
                let p = r.clamp(p);
                if m.tool == Tool::Pen {
                    if m.points.last() != Some(&p) {
                        m.points.push(p)
                    }
                } else if let Some(last) = m.points.last_mut() {
                    *last = p
                }
            }
        }
    }
    fn finish(&mut self) {
        if let Drag::Draw(m) = std::mem::replace(&mut self.drag, Drag::Idle) {
            if m.tool == Tool::Blur
                && m.points
                    .first()
                    .zip(m.points.last())
                    .is_none_or(|(a, b)| a.x == b.x || a.y == b.y)
            {
                return;
            }
            self.marks.push(m);
            self.redo.clear()
        }
        if self.selection().is_none() {
            self.crop = None
        }
    }
}
