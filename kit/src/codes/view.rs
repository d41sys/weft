//! [`QrCode`] and [`MatrixCode`]: the two-dimensional codes on the screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use weft::{Color, Cx, El, FillRule, Key, Path, Rect, Role, TextAlign, col, el, path, text};

use super::draw::{self, Look, cached, colors};
use super::{
    CodeError, DataMatrixShape, Ecc, Matrix, Pdf417, aztec, data_matrix, micro_qr, pdf417, qr,
};

/// The shape of the dark modules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModuleStyle {
    /// Square, edge to edge.
    #[default]
    Square,
    /// Squares whose free corners are round.
    Rounded,
    /// Round dots.
    Dots,
}

/// The shape of the three finder patterns of a QR symbol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FinderStyle {
    /// Square rings.
    #[default]
    Square,
    /// Rings with round corners.
    Rounded,
    /// Circles.
    Circle,
}

/// The side of a two-dimensional code an app gives no other size for.
const SIDE: f32 = 168.0;
/// The most a side may be asked to be.
const MOST: f32 = 4096.0;

fn side_or(px: f32, or: f32) -> f32 {
    if px.is_finite() && px > 0.0 {
        px.min(MOST)
    } else {
        or
    }
}

/// An encoded symbol, ready to draw.
struct Drawn {
    path: Arc<Path>,
    /// Units of the symbol without its quiet zone.
    width: f32,
    height: f32,
}

type Made = Result<Arc<Drawn>, CodeError>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Spec {
    value: String,
    kind: Kind,
    look: (ModuleStyle, FinderStyle),
    picture: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Qr(Ecc),
    Matrix(MatrixKind),
}

thread_local! {
    static KEPT: RefCell<HashMap<Spec, Made>> = RefCell::default();
}

/// The side, in modules, of the square a centre picture takes in a symbol `n` modules wide: odd,
/// and at most 0.24 of the side, under 6 % of the modules where level H restores 30 %.
fn hole(n: usize) -> usize {
    (n * 6 / 25).saturating_sub(1) | 1
}

fn encode(spec: &Spec) -> Made {
    let (modules, finder) = spec.look;
    let (matrix, finders, row): (Matrix, _, _) = match spec.kind {
        Kind::Qr(level) => {
            let m = if spec.picture {
                // A picture needs the room of version 4 or above.
                super::qr::symbol(spec.value.as_bytes(), Ecc::H, 4)?
            } else {
                qr(&spec.value, level)?
            };
            (m, Some(finder), 1)
        }
        Kind::Matrix(MatrixKind::DataMatrix(shape)) => (data_matrix(&spec.value, shape)?, None, 1),
        Kind::Matrix(MatrixKind::MicroQr(level)) => (micro_qr(&spec.value, level)?, None, 1),
        Kind::Matrix(MatrixKind::Aztec) => (aztec(&spec.value)?, None, 1),
        Kind::Matrix(MatrixKind::Pdf417(how)) => (pdf417(&spec.value, how)?, None, 3),
    };
    if spec.value.is_empty() {
        return Err(CodeError::Length);
    }
    let look = Look {
        modules,
        finders,
        hole: if spec.picture {
            hole(matrix.width())
        } else {
            0
        },
        row,
    };
    Ok(Arc::new(Drawn {
        path: Arc::new(draw::modules(&matrix, look)),
        width: matrix.width() as f32,
        height: (matrix.height() * row) as f32,
    }))
}

/// The paper with its quiet zone and the modules on it, `width` px across.
struct Symbol<S> {
    key: Key,
    name: String,
    drawn: Arc<Drawn>,
    quiet: f32,
    width: f32,
    ink: Color,
    paper: Color,
    reveal: bool,
    picture: Option<El<S>>,
}

impl<S: 'static> Symbol<S> {
    fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let d = &self.drawn;
        let across = d.width + 2.0 * self.quiet;
        let module = self.width / across;
        let (w, h) = (self.width, (d.height + 2.0 * self.quiet) * module);
        let mut modules = path(Arc::clone(&d.path))
            .view_box(Rect::new(0.0, 0.0, d.width, d.height))
            .size(d.width * module, d.height * module)
            .path_fill(self.ink)
            .fill_rule(FillRule::EvenOdd)
            .key(format!("{}:modules", self.key))
            .absolute()
            .left(self.quiet * module)
            .top(self.quiet * module);
        if self.reveal {
            modules = draw::reveal(modules);
        }
        // A quiet zone is bare paper, so the corners may round within it.
        let radius = t.radii.small.min(self.quiet * module);
        let mut root = el()
            .key(self.key)
            .role(Role::Image)
            .label(self.name)
            .size(w, h)
            .shrink(0.0)
            .fill(self.paper)
            .radius(radius)
            .child(modules);
        if let Some(picture) = self.picture {
            let n = d.width as usize;
            let hole = hole(n);
            let side = (hole as f32 - 1.0).max(1.0) * module;
            let at = self.quiet * module + ((n - hole) / 2) as f32 * module + module * 0.5;
            root = root.child(
                el().absolute()
                    .left(at)
                    .top(at)
                    .size(side, side)
                    .center()
                    .clip()
                    .child(picture),
            );
        }
        root
    }
}

/// A QR code of a value.
///
/// ```
/// use weft::{Cx, El};
/// use weft_kit::QrCode;
///
/// fn ticket(cx: &Cx) -> El<()> {
///     QrCode::new("ticket", "Ticket 4821", "TICKET-4821").build(cx)
/// }
/// ```
pub struct QrCode<S> {
    key: Key,
    name: String,
    value: String,
    level: Ecc,
    quiet: u8,
    size: f32,
    colors: Option<(Color, Color)>,
    modules: ModuleStyle,
    finders: FinderStyle,
    picture: Option<El<S>>,
    caption: Option<String>,
    reveal: bool,
    fallback: Option<Box<dyn FnOnce(CodeError) -> El<S>>>,
}

impl<S: 'static> QrCode<S> {
    /// A code of `value`; `name` is what assistive tools call it.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, value: impl Into<String>) -> Self {
        QrCode {
            key: key.into(),
            name: name.into(),
            value: value.into(),
            level: Ecc::M,
            quiet: 4,
            size: SIDE,
            colors: None,
            modules: ModuleStyle::Square,
            finders: FinderStyle::Square,
            picture: None,
            caption: None,
            reveal: false,
            fallback: None,
        }
    }

    /// How much of the symbol may be lost; M by default.
    pub fn level(mut self, level: Ecc) -> Self {
        self.level = level;
        self
    }

    /// The bare modules around the symbol; 4 by default, what the standard asks for.
    pub fn quiet_zone(mut self, modules: u8) -> Self {
        self.quiet = modules.min(16);
        self
    }

    /// The width and height in px, quiet zone included.
    pub fn size(mut self, px: f32) -> Self {
        self.size = side_or(px, SIDE);
        self
    }

    /// The colour of the modules and of the paper. Colours a camera could not tell apart, or
    /// light on dark, are refused and the code stays black on white.
    pub fn colors(mut self, ink: Color, paper: Color) -> Self {
        self.colors = Some((ink, paper));
        self
    }

    /// The shape of the modules.
    pub fn module_style(mut self, style: ModuleStyle) -> Self {
        self.modules = style;
        self
    }

    /// The shape of the three finder patterns.
    pub fn finder_style(mut self, style: FinderStyle) -> Self {
        self.finders = style;
        self
    }

    /// A small picture in the middle. It raises the level to H and takes under 6 % of the
    /// modules.
    pub fn picture(mut self, picture: El<S>) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Words under the code.
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// The modules fade in from the middle, once, when the code first appears.
    pub fn reveal(mut self, on: bool) -> Self {
        self.reveal = on;
        self
    }

    /// What stands in the code's place when the value cannot be encoded.
    pub fn fallback(mut self, f: impl FnOnce(CodeError) -> El<S> + 'static) -> Self {
        self.fallback = Some(Box::new(f));
        self
    }

    /// Builds the code.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let spec = Spec {
            value: self.value,
            kind: Kind::Qr(self.level),
            look: (self.modules, self.finders),
            picture: self.picture.is_some(),
        };
        let (ink, paper) = colors(self.colors);
        let code = match cached(&KEPT, spec, encode) {
            Ok(drawn) => Symbol {
                key: self.key.clone(),
                name: self.name,
                drawn,
                quiet: f32::from(self.quiet),
                width: self.size,
                ink,
                paper,
                reveal: self.reveal,
                picture: self.picture,
            }
            .build(cx),
            Err(e) => draw::failed(cx, &self.name, e, self.fallback, (self.size, self.size))
                .key(self.key.clone()),
        };
        match self.caption {
            Some(caption) => col()
                .key(format!("{}:captioned", self.key))
                .gap(t.spacing.s1)
                .align(weft::Align::Center)
                .shrink(0.0)
                .child(code)
                .child(
                    text(caption)
                        .key(format!("{}:caption", self.key))
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted)
                        .max_w(self.size)
                        .text_align(TextAlign::Center),
                ),
            None => code,
        }
    }
}

/// The other two-dimensional codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatrixKind {
    /// Data Matrix, square or rectangular.
    DataMatrix(DataMatrixShape),
    /// Micro QR at a level.
    MicroQr(Ecc),
    /// Aztec.
    Aztec,
    /// PDF417, laid out as said.
    Pdf417(Pdf417),
}

impl Default for MatrixKind {
    fn default() -> Self {
        MatrixKind::DataMatrix(DataMatrixShape::Square)
    }
}

impl MatrixKind {
    /// The quiet zone each standard asks for, in modules (Aztec needs none; one is left).
    fn quiet(self) -> u8 {
        match self {
            MatrixKind::DataMatrix(_) | MatrixKind::Aztec => 1,
            MatrixKind::MicroQr(_) | MatrixKind::Pdf417(_) => 2,
        }
    }
}

/// A Data Matrix, Micro QR, Aztec or PDF417 code of a value.
pub struct MatrixCode<S> {
    key: Key,
    name: String,
    value: String,
    kind: MatrixKind,
    quiet: Option<u8>,
    size: Option<f32>,
    colors: Option<(Color, Color)>,
    modules: ModuleStyle,
    reveal: bool,
    fallback: Option<Box<dyn FnOnce(CodeError) -> El<S>>>,
}

impl<S: 'static> MatrixCode<S> {
    /// A code of `value`; `name` is what assistive tools call it.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, value: impl Into<String>) -> Self {
        MatrixCode {
            key: key.into(),
            name: name.into(),
            value: value.into(),
            kind: MatrixKind::default(),
            quiet: None,
            size: None,
            colors: None,
            modules: ModuleStyle::Square,
            reveal: false,
            fallback: None,
        }
    }

    /// Which code; a square Data Matrix by default.
    pub fn kind(mut self, kind: MatrixKind) -> Self {
        self.kind = kind;
        self
    }

    /// The bare modules around the symbol, by default what its standard asks for.
    pub fn quiet_zone(mut self, modules: u8) -> Self {
        self.quiet = Some(modules.min(16));
        self
    }

    /// The width in px, quiet zone included; the height follows the symbol's shape.
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(px);
        self
    }

    /// The colour of the modules and of the paper, refused like [`QrCode::colors`].
    pub fn colors(mut self, ink: Color, paper: Color) -> Self {
        self.colors = Some((ink, paper));
        self
    }

    /// The shape of the modules. Data Matrix and PDF417 read most surely square.
    pub fn module_style(mut self, style: ModuleStyle) -> Self {
        self.modules = style;
        self
    }

    /// The modules fade in from the middle, once, when the code first appears.
    pub fn reveal(mut self, on: bool) -> Self {
        self.reveal = on;
        self
    }

    /// What stands in the code's place when the value cannot be encoded.
    pub fn fallback(mut self, f: impl FnOnce(CodeError) -> El<S> + 'static) -> Self {
        self.fallback = Some(Box::new(f));
        self
    }

    /// Builds the code.
    pub fn build(self, cx: &Cx) -> El<S> {
        let wide = matches!(
            self.kind,
            MatrixKind::Pdf417(_) | MatrixKind::DataMatrix(DataMatrixShape::Rectangle)
        );
        let usual = if wide { SIDE * 2.0 } else { SIDE };
        let size = side_or(self.size.unwrap_or(usual), usual);
        let spec = Spec {
            value: self.value,
            kind: Kind::Matrix(self.kind),
            look: (self.modules, FinderStyle::Square),
            picture: false,
        };
        let (ink, paper) = colors(self.colors);
        match cached(&KEPT, spec, encode) {
            Ok(drawn) => Symbol {
                key: self.key,
                name: self.name,
                drawn,
                quiet: f32::from(self.quiet.unwrap_or(self.kind.quiet())),
                width: size,
                ink,
                paper,
                reveal: self.reveal,
                picture: None,
            }
            .build(cx),
            Err(e) => {
                let h = if wide { size / 3.0 } else { size };
                draw::failed(cx, &self.name, e, self.fallback, (size, h)).key(self.key)
            }
        }
    }
}
