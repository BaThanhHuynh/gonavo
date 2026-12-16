use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND,
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINE_JOIN_ROUND,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, ID2D1DeviceContext,
    ID2D1Factory, ID2D1LinearGradientBrush, ID2D1PathGeometry, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Apps,
    Folder,
    Bolt,
    Clipboard,
    Globe,
    Calculator,
    Gear,
    Bookmark,
    Magnifier,
    Sync,
    Info,
    Drive,
    Check,
    Copy,
    Download,
    Warning,
}

impl Symbol {
    const fn index(self) -> usize {
        match self {
            Self::Apps => 0,
            Self::Folder => 1,
            Self::Bolt => 2,
            Self::Clipboard => 3,
            Self::Globe => 4,
            Self::Calculator => 5,
            Self::Gear => 6,
            Self::Bookmark => 7,
            Self::Magnifier => 8,
            Self::Sync => 9,
            Self::Info => 10,
            Self::Drive => 11,
            Self::Check => 12,
            Self::Copy => 13,
            Self::Download => 14,
            Self::Warning => 15,
        }
    }
}

const GRID: f32 = 24.0;
const TILE_WEIGHT: f32 = 2.0;

const BOLT: &str = "M13.2 2.8 L5.5 13.2 H11.5 L10.8 21.2 L18.5 10.8 H12.5 Z";
const BOOKMARK: &str =
    "M6.5 5 A2.5 2.5 0 0 1 9 2.5 H15 A2.5 2.5 0 0 1 17.5 5 V20.8 L12 16.6 L6.5 20.8 Z";
const FOLDER: &str = "M3 7.5 A2.5 2.5 0 0 1 5.5 5 H9.3 L11.3 7 H18.5 A2.5 2.5 0 0 1 21 9.5 V16.5 A2.5 2.5 0 0 1 18.5 19 H5.5 A2.5 2.5 0 0 1 3 16.5 Z M3 10.5 H21";
const CLIPBOARD: &str = "M8.5 4.5 H7 A2.5 2.5 0 0 0 4.5 7 V19 A2.5 2.5 0 0 0 7 21.5 H17 A2.5 2.5 0 0 0 19.5 19 V7 A2.5 2.5 0 0 0 17 4.5 H15.5 M8.5 11.5 H15.5 M8.5 15.5 H13";
const GLOBE_LINES: &str =
    "M12 3 A4 9 0 0 1 12 21 A4 9 0 0 1 12 3 Z M3 12 H21 M4.6 7.5 H19.4 M4.6 16.5 H19.4";
const GEAR: &str = "M10.32 5 L10.61 2.7 A9.4 9.4 0 0 1 13.39 2.7 L13.68 5 A7.2 7.2 0 0 1 15.76 5.86 L17.59 4.44 A9.4 9.4 0 0 1 19.56 6.41 L18.14 8.24 A7.2 7.2 0 0 1 19 10.32 L21.3 10.61 A9.4 9.4 0 0 1 21.3 13.39 L19 13.68 A7.2 7.2 0 0 1 18.14 15.76 L19.56 17.59 A9.4 9.4 0 0 1 17.59 19.56 L15.76 18.14 A7.2 7.2 0 0 1 13.68 19 L13.39 21.3 A9.4 9.4 0 0 1 10.61 21.3 L10.32 19 A7.2 7.2 0 0 1 8.24 18.14 L6.41 19.56 A9.4 9.4 0 0 1 4.44 17.59 L5.86 15.76 A7.2 7.2 0 0 1 5 13.68 L2.7 13.39 A9.4 9.4 0 0 1 2.7 10.61 L5 10.32 A7.2 7.2 0 0 1 5.86 8.24 L4.44 6.41 A9.4 9.4 0 0 1 6.41 4.44 L8.24 5.86 A7.2 7.2 0 0 1 10.32 5 Z";
const SYNC: &str = "M5.47 8.96 A7.2 7.2 0 0 1 18.24 8.4 M18.71 5.03 L18.24 8.4 L15.08 7.13 M18.53 15.04 A7.2 7.2 0 0 1 5.76 15.6 M5.29 18.97 L5.76 15.6 L8.92 16.87";
const COPY_BACK: &str =
    "M15.5 8.5 V5.5 A2 2 0 0 0 13.5 3.5 H5.5 A2 2 0 0 0 3.5 5.5 V13.5 A2 2 0 0 0 5.5 15.5 H8.5";
const DOWNLOAD: &str = "M12 3.5 V14 M7.5 9.5 L12 14 L16.5 9.5 M4 15 V18 A2.5 2.5 0 0 0 6.5 20.5 H17.5 A2.5 2.5 0 0 0 20 18 V15";
const WARNING: &str = "M13.92 6.62 L19.36 16.32 A2.2 2.2 0 0 1 17.44 19.6 L6.56 19.6 A2.2 2.2 0 0 1 4.64 16.32 L10.08 6.62 A2.2 2.2 0 0 1 13.92 6.62 Z M12 9.6 V13.6";

fn circle(cx: f32, cy: f32, r: f32) -> String {
    let (left, right) = (cx - r, cx + r);
    format!("M{left} {cy} A{r} {r} 0 0 1 {right} {cy} A{r} {r} 0 0 1 {left} {cy} Z")
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (right, bottom) = (x + w, y + h);
    format!(
        "M{} {y} H{} A{r} {r} 0 0 1 {right} {} V{} A{r} {r} 0 0 1 {} {bottom} H{} A{r} {r} 0 0 1 {x} {} V{} A{r} {r} 0 0 1 {} {y} Z",
        x + r,
        right - r,
        y + r,
        bottom - r,
        right - r,
        x + r,
        bottom - r,
        y + r,
        x + r,
    )
}

fn spec(symbol: Symbol) -> (String, String) {
    match symbol {
        Symbol::Apps => (
            [(3.5, 3.5), (13.0, 3.5), (3.5, 13.0), (13.0, 13.0)]
                .iter()
                .map(|&(x, y)| rounded(x, y, 7.5, 7.5, 2.2))
                .collect::<Vec<_>>()
                .join(" "),
            String::new(),
        ),
        Symbol::Folder => (FOLDER.to_owned(), String::new()),
        Symbol::Bolt => (BOLT.to_owned(), BOLT.to_owned()),
        Symbol::Clipboard => (
            format!("{CLIPBOARD} {}", rounded(8.5, 2.5, 7.0, 4.0, 1.6)),
            String::new(),
        ),
        Symbol::Globe => (
            format!("{} {GLOBE_LINES}", circle(12.0, 12.0, 9.0)),
            String::new(),
        ),
        Symbol::Calculator => (
            rounded(5.0, 2.5, 14.0, 19.0, 3.2),
            [
                (8.6, 13.2),
                (12.0, 13.2),
                (15.4, 13.2),
                (8.6, 17.2),
                (12.0, 17.2),
                (15.4, 17.2),
            ]
            .iter()
            .map(|&(x, y)| circle(x, y, 1.15))
            .chain([rounded(8.0, 5.5, 8.0, 3.6, 1.2)])
            .collect::<Vec<_>>()
            .join(" "),
        ),
        Symbol::Gear => (format!("{GEAR} {}", circle(12.0, 12.0, 3.1)), String::new()),
        Symbol::Bookmark => (BOOKMARK.to_owned(), BOOKMARK.to_owned()),
        Symbol::Magnifier => (
            format!("{} M15.2 15.2 L20.5 20.5", circle(10.5, 10.5, 6.5)),
            String::new(),
        ),
        Symbol::Sync => (SYNC.to_owned(), String::new()),
        Symbol::Info => (
            format!("{} M12 10.8 V16.6", circle(12.0, 12.0, 9.0)),
            circle(12.0, 7.6, 1.25),
        ),
        Symbol::Drive => (
            format!("{} M6.5 12 H11", rounded(3.0, 6.5, 18.0, 11.0, 3.0)),
            circle(17.0, 12.0, 1.25),
        ),
        Symbol::Check => ("M5.5 12.5 L10 17 L18.5 7.5".to_owned(), String::new()),
        Symbol::Copy => (
            format!("{} {COPY_BACK}", rounded(8.5, 8.5, 12.0, 12.0, 2.5)),
            String::new(),
        ),
        Symbol::Download => (DOWNLOAD.to_owned(), String::new()),
        Symbol::Warning => (WARNING.to_owned(), circle(12.0, 16.6, 1.15)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Move(f32, f32),
    Line(f32, f32),
    Arc {
        radius: (f32, f32),
        rotation: f32,
        large: bool,
        sweep: bool,
        to: (f32, f32),
    },
    Close,
}

enum Token {
    Command(u8),
    Number(f32),
}

fn tokens(data: &str) -> Option<Vec<Token>> {
    let bytes = data.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte.is_ascii_alphabetic() {
            out.push(Token::Command(byte));
            i += 1;
        } else if byte == b'-' || byte == b'.' || byte.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            out.push(Token::Number(data[start..i].parse().ok()?));
        } else {
            i += 1;
        }
    }
    Some(out)
}

fn parse(data: &str) -> Option<Vec<Step>> {
    let tokens = tokens(data)?;
    let mut steps = Vec::new();
    let mut index = 0;
    let mut command = b'M';
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);
    let number = |index: &mut usize| -> Option<f32> {
        match tokens.get(*index)? {
            Token::Number(value) => {
                *index += 1;
                Some(*value)
            }
            Token::Command(_) => None,
        }
    };
    while index < tokens.len() {
        if let Token::Command(next) = tokens[index] {
            command = next;
            index += 1;
            if command == b'Z' {
                steps.push(Step::Close);
                (x, y) = start;
                continue;
            }
        }
        match command {
            b'M' => {
                x = number(&mut index)?;
                y = number(&mut index)?;
                start = (x, y);
                steps.push(Step::Move(x, y));
                command = b'L';
            }
            b'L' => {
                x = number(&mut index)?;
                y = number(&mut index)?;
                steps.push(Step::Line(x, y));
            }
            b'H' => {
                x = number(&mut index)?;
                steps.push(Step::Line(x, y));
            }
            b'V' => {
                y = number(&mut index)?;
                steps.push(Step::Line(x, y));
            }
            b'A' => {
                let radius = (number(&mut index)?, number(&mut index)?);
                let rotation = number(&mut index)?;
                let large = number(&mut index)? != 0.0;
                let sweep = number(&mut index)? != 0.0;
                x = number(&mut index)?;
                y = number(&mut index)?;
                steps.push(Step::Arc {
                    radius,
                    rotation,
                    large,
                    sweep,
                    to: (x, y),
                });
            }
            _ => return None,
        }
    }
    Some(steps)
}

fn point((x, y): (f32, f32)) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn geometry(
    factory: &ID2D1Factory,
    data: &str,
    filled: bool,
) -> windows::core::Result<ID2D1PathGeometry> {
    let steps = parse(data).ok_or_else(windows::core::Error::empty)?;
    let geometry = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { geometry.Open() }?;
    let begin = if filled {
        D2D1_FIGURE_BEGIN_FILLED
    } else {
        D2D1_FIGURE_BEGIN_HOLLOW
    };
    let mut open = false;
    for step in steps {
        unsafe {
            match step {
                Step::Move(x, y) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(point((x, y)), begin);
                    open = true;
                }
                Step::Line(x, y) => sink.AddLine(point((x, y))),
                Step::Arc {
                    radius,
                    rotation,
                    large,
                    sweep,
                    to,
                } => sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: point(to),
                    size: D2D_SIZE_F {
                        width: radius.0,
                        height: radius.1,
                    },
                    rotationAngle: rotation,
                    sweepDirection: if sweep {
                        D2D1_SWEEP_DIRECTION_CLOCKWISE
                    } else {
                        D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                    },
                    arcSize: if large {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                }),
                Step::Close => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
        }
    }
    if open {
        unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
    }
    unsafe { sink.Close() }?;
    Ok(geometry)
}

fn squircle(factory: &ID2D1Factory) -> windows::core::Result<ID2D1PathGeometry> {
    let geometry = unsafe { factory.CreatePathGeometry() }?;
    let sink = unsafe { geometry.Open() }?;
    let count = 96;
    for step in 0..count {
        let angle = step as f32 / count as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        let at = point((
            cos.signum() * cos.abs().powf(0.4),
            sin.signum() * sin.abs().powf(0.4),
        ));
        unsafe {
            if step == 0 {
                sink.BeginFigure(at, D2D1_FIGURE_BEGIN_FILLED);
            } else {
                sink.AddLine(at);
            }
        }
    }
    unsafe {
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }
    Ok(geometry)
}

#[derive(Clone, Copy)]
struct Placement {
    center: (f32, f32),
    size: f32,
    weight: f32,
}

#[derive(Clone)]
struct Glyph {
    stroke: ID2D1PathGeometry,
    fill: Option<ID2D1PathGeometry>,
}

struct FactoryCache {
    factory_key: usize,
    squircle: ID2D1PathGeometry,
    round: ID2D1StrokeStyle,
    glyphs: [Option<Glyph>; 16],
}

struct TileBrushCache {
    device_key: usize,
    generation: u64,
    sheen: ID2D1LinearGradientBrush,
    rim: ID2D1LinearGradientBrush,
    bodies: HashMap<[u32; 4], ID2D1LinearGradientBrush>,
}

thread_local! {
    static FACTORY_CACHE: RefCell<Option<FactoryCache>> = const { RefCell::new(None) };
    static TILE_BRUSHES: RefCell<Option<TileBrushCache>> = const { RefCell::new(None) };
    static DEVICE_GEN: Cell<u64> = const { Cell::new(0) };
}

pub fn release_device_cache() {
    DEVICE_GEN.with(|slot| slot.set(slot.get().wrapping_add(1)));
    TILE_BRUSHES.with(|slot| slot.replace(None));
}

pub fn release_cache() {
    release_device_cache();
    FACTORY_CACHE.with(|slot| slot.replace(None));
}

fn cached_glyph_and_round(
    factory: &ID2D1Factory,
    symbol: Symbol,
) -> windows::core::Result<(Glyph, ID2D1StrokeStyle)> {
    let key = factory.as_raw() as usize;
    FACTORY_CACHE.with(|slot| {
        let mut cache = slot.borrow_mut();
        if cache.as_ref().is_none_or(|c| c.factory_key != key) {
            *cache = Some(FactoryCache {
                factory_key: key,
                squircle: squircle(factory)?,
                round: round_caps(factory)?,
                glyphs: std::array::from_fn(|_| None),
            });
        }
        let cache = cache.as_mut().unwrap();
        let idx = symbol.index();
        if cache.glyphs[idx].is_none() {
            cache.glyphs[idx] = Some(glyph(factory, symbol)?);
        }
        Ok((cache.glyphs[idx].clone().unwrap(), cache.round.clone()))
    })
}

fn cached_tile_geometry(
    factory: &ID2D1Factory,
    symbol: Symbol,
) -> windows::core::Result<(ID2D1PathGeometry, Glyph, ID2D1StrokeStyle)> {
    let key = factory.as_raw() as usize;
    FACTORY_CACHE.with(|slot| {
        let mut cache = slot.borrow_mut();
        if cache.as_ref().is_none_or(|c| c.factory_key != key) {
            *cache = Some(FactoryCache {
                factory_key: key,
                squircle: squircle(factory)?,
                round: round_caps(factory)?,
                glyphs: std::array::from_fn(|_| None),
            });
        }
        let cache = cache.as_mut().unwrap();
        let idx = symbol.index();
        if cache.glyphs[idx].is_none() {
            cache.glyphs[idx] = Some(glyph(factory, symbol)?);
        }
        Ok((
            cache.squircle.clone(),
            cache.glyphs[idx].clone().unwrap(),
            cache.round.clone(),
        ))
    })
}

fn cached_tile_brushes(
    target: &ID2D1RenderTarget,
    tint: D2D1_COLOR_F,
) -> windows::core::Result<(
    ID2D1LinearGradientBrush,
    ID2D1LinearGradientBrush,
    ID2D1LinearGradientBrush,
)> {
    let white = |a| color(1.0, 1.0, 1.0, a);
    let make_body = || {
        gradient(
            target,
            &[(0.0, blend(tint, 1.0, 0.22)), (1.0, blend(tint, 0.0, 0.10))],
        )
    };
    let device_key = target
        .cast::<ID2D1DeviceContext>()
        .ok()
        .and_then(|context| unsafe { context.GetDevice() }.ok())
        .map(|device| device.as_raw() as usize);
    let Some(device_key) = device_key else {
        let body = make_body()?;
        let sheen = gradient(target, &[(0.0, white(0.30)), (0.55, white(0.0))])?;
        let rim = gradient(
            target,
            &[(0.0, white(0.62)), (0.5, white(0.08)), (1.0, white(0.26))],
        )?;
        return Ok((body, sheen, rim));
    };
    let generation = DEVICE_GEN.with(Cell::get);
    let tint_key = [
        tint.r.to_bits(),
        tint.g.to_bits(),
        tint.b.to_bits(),
        tint.a.to_bits(),
    ];
    TILE_BRUSHES.with(|slot| {
        let mut cache = slot.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|c| c.device_key != device_key || c.generation != generation)
        {
            *cache = Some(TileBrushCache {
                device_key,
                generation,
                sheen: gradient(target, &[(0.0, white(0.30)), (0.55, white(0.0))])?,
                rim: gradient(
                    target,
                    &[(0.0, white(0.62)), (0.5, white(0.08)), (1.0, white(0.26))],
                )?,
                bodies: HashMap::new(),
            });
        }
        let cache = cache.as_mut().unwrap();
        let body = if let Some(existing) = cache.bodies.get(&tint_key) {
            existing.clone()
        } else {
            if cache.bodies.len() >= 32 {
                cache.bodies.clear();
            }
            let created = make_body()?;
            cache.bodies.insert(tint_key, created.clone());
            created
        };
        Ok((body, cache.sheen.clone(), cache.rim.clone()))
    })
}

pub fn rgb(value: u32) -> D2D1_COLOR_F {
    let channel = |shift: u32| ((value >> shift) & 0xFF) as f32 / 255.0;
    color(channel(16), channel(8), channel(0), 1.0)
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn blend(base: D2D1_COLOR_F, toward: f32, amount: f32) -> D2D1_COLOR_F {
    let mix = |channel: f32| channel + (toward - channel) * amount;
    color(mix(base.r), mix(base.g), mix(base.b), base.a)
}

fn glyph(factory: &ID2D1Factory, symbol: Symbol) -> windows::core::Result<Glyph> {
    let (stroke, fill) = spec(symbol);
    Ok(Glyph {
        stroke: geometry(factory, &stroke, false)?,
        fill: if fill.is_empty() {
            None
        } else {
            Some(geometry(factory, &fill, true)?)
        },
    })
}

fn round_caps(factory: &ID2D1Factory) -> windows::core::Result<ID2D1StrokeStyle> {
    unsafe {
        factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            },
            None,
        )
    }
}

fn paint(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    glyph: &Glyph,
    round: &ID2D1StrokeStyle,
    placement: Placement,
    tint: D2D1_COLOR_F,
) {
    let scale = placement.size / GRID;
    let mut previous = Matrix3x2::identity();
    unsafe { target.GetTransform(&mut previous) };
    let local = Matrix3x2::translation(-GRID / 2.0, -GRID / 2.0)
        * Matrix3x2::scale(scale, scale)
        * Matrix3x2::translation(placement.center.0, placement.center.1)
        * previous;
    unsafe {
        brush.SetColor(&tint);
        target.SetTransform(&local);
        if let Some(fill) = &glyph.fill {
            target.FillGeometry(fill, brush, None);
        }
        target.DrawGeometry(&glyph.stroke, brush, placement.weight, round);
        target.SetTransform(&previous);
    }
}

fn gradient(
    target: &ID2D1RenderTarget,
    stops: &[(f32, D2D1_COLOR_F)],
) -> windows::core::Result<ID2D1LinearGradientBrush> {
    let stops: Vec<D2D1_GRADIENT_STOP> = stops
        .iter()
        .map(|&(position, color)| D2D1_GRADIENT_STOP { position, color })
        .collect();
    let collection = unsafe {
        target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
    }?;
    unsafe {
        target.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: point((0.0, -1.0)),
                endPoint: point((0.0, 1.0)),
            },
            None,
            &collection,
        )
    }
}

pub fn draw(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    symbol: Symbol,
    center: (f32, f32),
    size: f32,
    tint: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let factory = unsafe { target.GetFactory() }?;
    let (glyph, round) = cached_glyph_and_round(&factory, symbol)?;
    let placement = Placement {
        center,
        size,
        weight: 1.7,
    };
    paint(target, brush, &glyph, &round, placement, tint);
    Ok(())
}

pub fn tile(
    target: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    symbol: Symbol,
    area: D2D_RECT_F,
    tint: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let factory = unsafe { target.GetFactory() }?;
    let (shape, glyph, round) = cached_tile_geometry(&factory, symbol)?;
    let half = (area.right - area.left) / 2.0;
    let center = (
        (area.left + area.right) / 2.0,
        (area.top + area.bottom) / 2.0,
    );
    let white = |a| color(1.0, 1.0, 1.0, a);
    let (body, sheen, rim) = cached_tile_brushes(target, tint)?;
    let mut previous = Matrix3x2::identity();
    unsafe { target.GetTransform(&mut previous) };
    let place = |scale: f32| {
        Matrix3x2::scale(scale, scale) * Matrix3x2::translation(center.0, center.1) * previous
    };
    let inset = (half - 0.45).max(1.0);
    unsafe {
        target.SetTransform(&place(half));
        target.FillGeometry(&shape, &body, None);
        target.FillGeometry(&shape, &sheen, None);
        target.SetTransform(&place(inset));
        target.DrawGeometry(&shape, &rim, 0.9 / inset, None);
        target.SetTransform(&previous);
    }
    let placement = Placement {
        center,
        size: half * 2.0 * 0.70,
        weight: TILE_WEIGHT,
    };
    let shadow = Placement {
        center: (center.0, center.1 + 0.6),
        ..placement
    };
    paint(
        target,
        brush,
        &glyph,
        &round,
        shadow,
        color(0.0, 0.0, 0.0, 0.18),
    );
    paint(target, brush, &glyph, &round, placement, white(1.0));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct2D::{
        D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory,
    };

    const ALL: [Symbol; 16] = [
        Symbol::Apps,
        Symbol::Folder,
        Symbol::Bolt,
        Symbol::Clipboard,
        Symbol::Globe,
        Symbol::Calculator,
        Symbol::Gear,
        Symbol::Bookmark,
        Symbol::Magnifier,
        Symbol::Sync,
        Symbol::Info,
        Symbol::Drive,
        Symbol::Check,
        Symbol::Copy,
        Symbol::Download,
        Symbol::Warning,
    ];

    #[test]
    fn every_symbol_parses_inside_the_grid() {
        for symbol in ALL {
            let (stroke, fill) = spec(symbol);
            let steps = parse(&stroke).unwrap();
            assert!(matches!(steps.first(), Some(Step::Move(..))), "{symbol:?}");
            if !fill.is_empty() {
                assert!(parse(&fill).is_some(), "{symbol:?}");
            }
            for step in steps {
                let (x, y) = match step {
                    Step::Move(x, y) | Step::Line(x, y) => (x, y),
                    Step::Arc { to, .. } => to,
                    Step::Close => continue,
                };
                assert!((1.0..=23.0).contains(&x), "{symbol:?} x {x}");
                assert!((1.0..=23.0).contains(&y), "{symbol:?} y {y}");
            }
        }
    }

    #[test]
    fn malformed_paths_are_rejected() {
        assert!(parse("M1 2 Q3 4 5 6").is_none());
        assert!(parse("M1").is_none());
        assert!(parse("L1 2 A1 1 0 0").is_none());
    }

    #[test]
    fn every_symbol_builds_a_geometry_inside_the_grid() {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
        let round = round_caps(&factory).unwrap();
        for symbol in ALL {
            let glyph = glyph(&factory, symbol).unwrap();
            let bounds = unsafe {
                glyph
                    .stroke
                    .GetWidenedBounds(TILE_WEIGHT, &round, None, 0.25)
            }
            .unwrap();
            assert!(
                bounds.left >= 0.0 && bounds.top >= 0.0,
                "{symbol:?} {bounds:?}"
            );
            assert!(
                bounds.right <= GRID && bounds.bottom <= GRID,
                "{symbol:?} {bounds:?}"
            );
            assert!(bounds.right - bounds.left > 8.0, "{symbol:?} {bounds:?}");
        }
        let shape = squircle(&factory).unwrap();
        let bounds = unsafe { shape.GetBounds(None) }.unwrap();
        assert!((bounds.right - 1.0).abs() < 0.01 && (bounds.top + 1.0).abs() < 0.01);
        for symbol in ALL {
            let (g1, r1) = cached_glyph_and_round(&factory, symbol).unwrap();
            let (g2, r2) = cached_glyph_and_round(&factory, symbol).unwrap();
            assert_eq!(g1.stroke.as_raw(), g2.stroke.as_raw());
            assert_eq!(r1.as_raw(), r2.as_raw());
        }
        release_cache();
    }
}
