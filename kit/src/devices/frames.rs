//! The frames of things that stand on a desk, hang on a wall or are held.

use weft::{Color, ColorExt, Cx, El, Key, Path, Point, Rect, col, el, path};

use crate::devices::{Finish, bezel, body, clean_scale, framed, part, screen};

/// What is cut out of the top of a phone's screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cutout {
    /// A long rounded slot.
    #[default]
    Pill,
    /// A round hole.
    Round,
    /// Nothing: the screen is whole.
    None,
}

/// The builder methods every frame has.
macro_rules! frame_options {
    ($name:ident) => {
        impl<S: 'static> $name<S> {
            /// How large the frame and all in it are drawn: 1 is the design size (the default);
            /// from 0.1 to 4.
            pub fn scale(mut self, scale: f32) -> Self {
                self.scale = clean_scale(scale);
                self
            }

            /// The colour of the body.
            pub fn finish(mut self, finish: Finish) -> Self {
                self.finish = finish;
                self
            }
        }
    };
}

/// A phone round any element: a screen of 320 by 680 (680 by 320 lying down) in a body with
/// side buttons. A status bar given with [`PhoneFrame::status`] takes the top of the screen and
/// the app the rest; [`PhoneFrame::full_bleed`] lays the bars over the app instead.
pub struct PhoneFrame<S> {
    key: Key,
    content: El<S>,
    status: Option<El<S>>,
    landscape: bool,
    cutout: Cutout,
    buttons: bool,
    home_bar: bool,
    full_bleed: bool,
    scale: f32,
    finish: Finish,
}

frame_options!(PhoneFrame);

impl<S: 'static> PhoneFrame<S> {
    /// The short side of the screen, in design px.
    pub const SHORT: f32 = 320.0;
    /// The long side of the screen.
    pub const LONG: f32 = 680.0;
    /// The room the status bar and the cutout take at the top of an upright phone.
    pub const TOP: f32 = 44.0;
    /// The room the home bar takes at the bottom.
    pub const BOTTOM: f32 = 22.0;
    const BEZEL: f32 = 12.0;
    const SIDE: f32 = 3.0;

    /// An upright phone showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> PhoneFrame<S> {
        PhoneFrame {
            key: key.into(),
            content,
            status: None,
            landscape: false,
            cutout: Cutout::Pill,
            buttons: true,
            home_bar: true,
            full_bleed: false,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// The status bar ([`PhoneStatusBar`](crate::PhoneStatusBar)) at the top of the screen.
    pub fn status(mut self, bar: El<S>) -> Self {
        self.status = Some(bar);
        self
    }

    /// Lies the phone on its side.
    pub fn landscape(mut self, on: bool) -> Self {
        self.landscape = on;
        self
    }

    /// The shape cut out of the screen.
    pub fn cutout(mut self, cutout: Cutout) -> Self {
        self.cutout = cutout;
        self
    }

    /// Draws the buttons on the sides (on by default).
    pub fn buttons(mut self, on: bool) -> Self {
        self.buttons = on;
        self
    }

    /// Draws the home bar at the bottom (on by default).
    pub fn home_bar(mut self, on: bool) -> Self {
        self.home_bar = on;
        self
    }

    /// The app fills the whole screen and the bars lie over it (a lock screen, a picture).
    pub fn full_bleed(mut self, on: bool) -> Self {
        self.full_bleed = on;
        self
    }

    /// The width and height of the whole frame at scale 1.
    pub fn outer(landscape: bool) -> (f32, f32) {
        let short = Self::SHORT + 2.0 * (Self::BEZEL + Self::SIDE);
        let long = Self::LONG + 2.0 * Self::BEZEL;
        if landscape {
            (long, short)
        } else {
            (short, long)
        }
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let land = self.landscape;
        let (ow, oh) = Self::outer(land);
        let (bz, side) = (Self::BEZEL, Self::SIDE);
        let (sw, sh) = if land {
            (Self::LONG, Self::SHORT)
        } else {
            (Self::SHORT, Self::LONG)
        };
        // Where the body starts: the side buttons stick out of the long sides.
        let (bx, by) = if land { (0.0, side) } else { (side, 0.0) };
        let mut root = el();
        if self.buttons {
            // (along the long side, length, on the far long side)
            for (at, len, far) in [
                (130.0, 30.0, false),
                (182.0, 56.0, false),
                (248.0, 56.0, false),
                (196.0, 84.0, true),
            ] {
                let thick = side + 3.0;
                let across = if far {
                    Self::outer(false).0 - thick
                } else {
                    0.0
                };
                let button = if land {
                    // Turned a quarter to the left: the left side is now below.
                    part(at, oh - across - thick, len, thick)
                } else {
                    part(across, at, thick, len)
                };
                root = root.child(button.radius(2.0).fill(self.finish.color(t)));
            }
        }
        root = root.child(body(
            t,
            self.finish,
            bx,
            by,
            sw + 2.0 * bz,
            sh + 2.0 * bz,
            54.0,
        ));
        root = root.child(
            part(bx + 4.0, by + 4.0, sw + 2.0 * bz - 8.0, sh + 2.0 * bz - 8.0)
                .radius(50.0)
                .fill(bezel()),
        );

        let mut inside = col().w_full().h_full();
        let top = self.status.map(|bar| {
            col()
                .w_full()
                .h(if land { 30.0 } else { Self::TOP })
                .justify(weft::Justify::Center)
                .pad_xy(if land { 40.0 } else { 0.0 }, 0.0)
                .shrink(0.0)
                .child(bar)
        });
        let mut over = None;
        if let Some(top) = top {
            if self.full_bleed {
                over = Some(top.absolute().left(0.0).top(0.0));
            } else {
                inside = inside.child(top);
            }
        }
        // Lying down, the cutout takes a side of the screen: the app keeps clear of it, and of
        // the other side the same, so it stays centred.
        let clear = if land && !self.full_bleed && self.cutout != Cutout::None {
            40.0
        } else {
            0.0
        };
        inside = inside.child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pad_xy(clear, 0.0)
                .clip()
                .child(self.content),
        );
        if let Some(over) = over {
            inside = inside.child(over);
        }
        if self.home_bar {
            let bar = el()
                .absolute()
                .left((sw - 118.0) / 2.0)
                .bottom(8.0)
                .size(118.0, 5.0)
                .radius(2.5)
                .fill(t.colors.text_strong.with_alpha(0.55))
                .a11y_hidden(true)
                .ignore_pointer();
            if !self.full_bleed {
                inside = inside.child(el().w_full().h(Self::BOTTOM).shrink(0.0));
            }
            inside = inside.child(bar);
        }
        let (sx, sy) = (bx + bz, by + bz);
        root = root.child(screen(t, sx, sy, sw, sh, 42.0, inside));
        let hole = match (self.cutout, land) {
            (Cutout::Pill, false) => Some(part(sx + (sw - 92.0) / 2.0, sy + 9.0, 92.0, 27.0)),
            (Cutout::Pill, true) => Some(part(sx + 9.0, sy + (sh - 92.0) / 2.0, 27.0, 92.0)),
            (Cutout::Round, false) => Some(part(sx + (sw - 15.0) / 2.0, sy + 12.0, 15.0, 15.0)),
            (Cutout::Round, true) => Some(part(sx + 12.0, sy + (sh - 15.0) / 2.0, 15.0, 15.0)),
            (Cutout::None, _) => None,
        };
        if let Some(hole) = hole {
            root = root.child(hole.radius(14.0).fill(Color::BLACK).ignore_pointer());
        }
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// A tablet round any element: a screen of 600 by 800 (800 by 600 lying down).
pub struct TabletFrame<S> {
    key: Key,
    content: El<S>,
    landscape: bool,
    scale: f32,
    finish: Finish,
}

frame_options!(TabletFrame);

impl<S: 'static> TabletFrame<S> {
    /// An upright tablet showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> TabletFrame<S> {
        TabletFrame {
            key: key.into(),
            content,
            landscape: false,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// Lies the tablet on its side.
    pub fn landscape(mut self, on: bool) -> Self {
        self.landscape = on;
        self
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh) = if self.landscape {
            (800.0, 600.0)
        } else {
            (600.0, 800.0)
        };
        let bz = 26.0;
        let (ow, oh) = (sw + 2.0 * bz, sh + 2.0 * bz);
        let camera = if self.landscape {
            part(ow / 2.0 - 4.0, 11.0, 8.0, 8.0)
        } else {
            part(11.0, oh / 2.0 - 4.0, 8.0, 8.0)
        };
        let root = el()
            .child(body(t, self.finish, 0.0, 0.0, ow, oh, 44.0))
            .child(
                part(4.0, 4.0, ow - 8.0, oh - 8.0)
                    .radius(40.0)
                    .fill(bezel()),
            )
            .child(
                camera
                    .radius(4.0)
                    .fill(Color::BLACK.mix(Color::WHITE, 0.18)),
            )
            .child(screen(
                t,
                bz,
                bz,
                sw,
                sh,
                16.0,
                col().w_full().h_full().child(self.content),
            ));
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// An open laptop round any element: a screen of 960 by 600 over its base.
pub struct LaptopFrame<S> {
    key: Key,
    content: El<S>,
    scale: f32,
    finish: Finish,
}

frame_options!(LaptopFrame);

impl<S: 'static> LaptopFrame<S> {
    /// The width of the whole frame at scale 1.
    pub const WIDTH: f32 = 1100.0;
    /// The height of the whole frame.
    pub const HEIGHT: f32 = 652.0;

    /// A laptop showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> LaptopFrame<S> {
        LaptopFrame {
            key: key.into(),
            content,
            scale: 1.0,
            finish: Finish::Silver,
        }
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh) = (960.0, 600.0);
        let lid = (sw + 28.0, sh + 32.0);
        let x = (Self::WIDTH - lid.0) / 2.0;
        let metal = self.finish.color(t);
        let root = el()
            .child(body(t, self.finish, x, 0.0, lid.0, lid.1, 22.0))
            .child(
                part(x + 3.0, 3.0, lid.0 - 6.0, lid.1 - 6.0)
                    .radius(19.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                x + 14.0,
                14.0,
                sw,
                sh,
                8.0,
                col().w_full().h_full().child(self.content),
            ))
            .child(
                part(0.0, lid.1 - 2.0, Self::WIDTH, 22.0)
                    .radius_corners([3.0, 3.0, 16.0, 16.0])
                    .linear_gradient(
                        180.0,
                        [
                            (0.0, metal.mix(Color::WHITE, 0.22)),
                            (0.55, metal),
                            (1.0, metal.mix(Color::BLACK, 0.28)),
                        ],
                    ),
            )
            .child(
                part(Self::WIDTH / 2.0 - 80.0, lid.1 - 2.0, 160.0, 9.0)
                    .radius_corners([0.0, 0.0, 9.0, 9.0])
                    .fill(metal.mix(Color::BLACK, 0.2)),
            );
        framed(self.key, Self::WIDTH, Self::HEIGHT, self.scale, root)
    }
}

/// A screen on a stand round any element: 960 by 540.
pub struct MonitorFrame<S> {
    key: Key,
    content: El<S>,
    scale: f32,
    finish: Finish,
}

frame_options!(MonitorFrame);

impl<S: 'static> MonitorFrame<S> {
    /// A monitor showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> MonitorFrame<S> {
        MonitorFrame {
            key: key.into(),
            content,
            scale: 1.0,
            finish: Finish::Silver,
        }
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh) = (960.0, 540.0);
        let (ow, top) = (sw + 28.0, sh + 46.0);
        let oh = top + 116.0;
        let metal = self.finish.color(t);
        let mut neck = Path::new();
        neck.move_to(Point::new(22.0, 0.0))
            .line_to(Point::new(138.0, 0.0))
            .line_to(Point::new(160.0, 104.0))
            .line_to(Point::new(0.0, 104.0))
            .close();
        let root = el()
            .child(
                path(neck)
                    .path_fill(metal.mix(Color::BLACK, 0.14))
                    .absolute()
                    .left((ow - 160.0) / 2.0)
                    .top(top - 1.0)
                    .a11y_hidden(true),
            )
            .child(
                part((ow - 300.0) / 2.0, oh - 14.0, 300.0, 14.0)
                    .radius_corners([9.0, 9.0, 3.0, 3.0])
                    .fill(metal),
            )
            .child(body(t, self.finish, 0.0, 0.0, ow, top, 16.0))
            .child(
                part(3.0, 3.0, ow - 6.0, sh + 22.0)
                    .radius(13.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                14.0,
                14.0,
                sw,
                sh,
                4.0,
                col().w_full().h_full().child(self.content),
            ));
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// The shape of a watch's case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchShape {
    /// A round face of 220 across.
    #[default]
    Round,
    /// A face of 200 by 240 with round corners.
    Square,
}

/// A watch round any element, with its band and crown.
pub struct WatchFrame<S> {
    key: Key,
    content: El<S>,
    shape: WatchShape,
    scale: f32,
    finish: Finish,
}

frame_options!(WatchFrame);

impl<S: 'static> WatchFrame<S> {
    /// A round watch showing `content`. A round face cuts the corners of what it shows, so keep
    /// that to the middle.
    pub fn new(key: impl Into<Key>, content: El<S>) -> WatchFrame<S> {
        WatchFrame {
            key: key.into(),
            content,
            shape: WatchShape::Round,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// The shape of the case.
    pub fn shape(mut self, shape: WatchShape) -> Self {
        self.shape = shape;
        self
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh, inner_r, outer_r) = match self.shape {
            WatchShape::Round => (220.0, 220.0, 110.0, 126.0),
            WatchShape::Square => (200.0, 240.0, 44.0, 60.0),
        };
        let bz = 16.0;
        let (cw, ch) = (sw + 2.0 * bz, sh + 2.0 * bz);
        let band = 70.0;
        let (ow, oh) = (cw + 10.0, ch + 2.0 * band);
        let strap = self.finish.color(t).mix(Color::BLACK, 0.3);
        let root = el()
            .child(
                part((cw - 150.0) / 2.0, 0.0, 150.0, band + 40.0)
                    .radius_corners([22.0, 22.0, 0.0, 0.0])
                    .fill(strap),
            )
            .child(
                part((cw - 150.0) / 2.0, oh - band - 40.0, 150.0, band + 40.0)
                    .radius_corners([0.0, 0.0, 22.0, 22.0])
                    .fill(strap),
            )
            .child(
                part(cw - 4.0, band + ch / 2.0 - 24.0, 14.0, 48.0)
                    .radius(6.0)
                    .fill(self.finish.color(t))
                    .border(1.0, self.finish.rim(t)),
            )
            .child(body(t, self.finish, 0.0, band, cw, ch, outer_r))
            .child(
                part(5.0, band + 5.0, cw - 10.0, ch - 10.0)
                    .radius(outer_r - 5.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                bz,
                band + bz,
                sw,
                sh,
                inner_r,
                col().w_full().h_full().child(self.content),
            ));
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// A television round any element: a thin edge round 960 by 540, on two feet.
pub struct TvFrame<S> {
    key: Key,
    content: El<S>,
    scale: f32,
    finish: Finish,
}

frame_options!(TvFrame);

impl<S: 'static> TvFrame<S> {
    /// A television showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> TvFrame<S> {
        TvFrame {
            key: key.into(),
            content,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh) = (960.0, 540.0);
        let (ow, top) = (sw + 14.0, sh + 14.0);
        let oh = top + 34.0;
        let metal = self.finish.color(t);
        // The two feet lean away from each other, each the other's mirror.
        let foot = |x: f32, mirrored: bool| {
            let at = |x: f32, y: f32| Point::new(if mirrored { 44.0 - x } else { x }, y);
            let mut p = Path::new();
            p.move_to(at(14.0, 0.0))
                .line_to(at(30.0, 0.0))
                .line_to(at(8.0, 34.0))
                .line_to(at(0.0, 34.0))
                .close();
            path(p)
                .view_box(Rect::new(0.0, 0.0, 44.0, 34.0))
                .size(44.0, 34.0)
                .path_fill(metal)
                .absolute()
                .left(x)
                .top(top - 1.0)
                .a11y_hidden(true)
        };
        let root = el()
            .child(foot(110.0, false))
            .child(foot(ow - 154.0, true))
            .child(body(t, self.finish, 0.0, 0.0, ow, top, 10.0))
            .child(
                part(2.0, 2.0, ow - 4.0, top - 4.0)
                    .radius(8.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                7.0,
                7.0,
                sw,
                sh,
                3.0,
                col().w_full().h_full().child(self.content),
            ));
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// A folding phone round any element: open, one screen of 660 by 700 with a crease down the
/// middle; shut, the narrow outer screen of 300 by 700.
pub struct FoldFrame<S> {
    key: Key,
    content: El<S>,
    open: bool,
    scale: f32,
    finish: Finish,
}

frame_options!(FoldFrame);

impl<S: 'static> FoldFrame<S> {
    /// An open folding phone showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> FoldFrame<S> {
        FoldFrame {
            key: key.into(),
            content,
            open: true,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// Opens or shuts it.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (sw, sh) = (if self.open { 660.0 } else { 300.0 }, 700.0);
        let bz = 12.0;
        // Shut, the hinge shows as a spine past the body.
        let spine = if self.open { 0.0 } else { 10.0 };
        let (bw, oh) = (sw + 2.0 * bz, sh + 2.0 * bz);
        let ow = bw + spine;
        let mut root = el();
        if !self.open {
            root = root.child(
                part(0.0, 24.0, 30.0, oh - 48.0)
                    .radius(8.0)
                    .fill(self.finish.color(t).mix(Color::BLACK, 0.25))
                    .border(1.0, self.finish.rim(t)),
            );
        }
        root = root
            .child(body(t, self.finish, spine, 0.0, bw, oh, 36.0))
            .child(
                part(spine + 4.0, 4.0, bw - 8.0, oh - 8.0)
                    .radius(32.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                spine + bz,
                bz,
                sw,
                sh,
                24.0,
                col().w_full().h_full().child(self.content),
            ));
        if self.open {
            let shade = Color::BLACK.with_alpha(if t.scheme.is_dark() { 0.3 } else { 0.1 });
            let clear = Color::BLACK.with_alpha(0.0);
            root = root.child(
                part(bw / 2.0 - 14.0, bz, 28.0, sh)
                    .linear_gradient(90.0, [(0.0, clear), (0.5, shade), (1.0, clear)])
                    .ignore_pointer(),
            );
        }
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// A handheld console round any element: a wide screen of 560 by 340 between two grips with
/// their pad, sticks and buttons, all for show.
pub struct HandheldFrame<S> {
    key: Key,
    content: El<S>,
    scale: f32,
    finish: Finish,
}

frame_options!(HandheldFrame);

impl<S: 'static> HandheldFrame<S> {
    /// A handheld showing `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> HandheldFrame<S> {
        HandheldFrame {
            key: key.into(),
            content,
            scale: 1.0,
            finish: Finish::default(),
        }
    }

    /// Builds the frame.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (ow, oh) = (900.0, 400.0);
        let (sw, sh) = (560.0, 340.0);
        let base = self.finish.color(t);
        // A control is a shade off the body, toward the other end of the greys.
        let key = if base.luminance() > 0.4 {
            base.mix(Color::BLACK, 0.55)
        } else {
            base.mix(Color::BLACK, 0.5)
        };
        let dot = |cx: f32, cy: f32, r: f32| {
            part(cx - r, cy - r, 2.0 * r, 2.0 * r)
                .radius(r)
                .fill(key)
                .border(1.0, self.finish.rim(t))
        };
        let mut root = el()
            .child(body(t, self.finish, 0.0, 0.0, ow, oh, 96.0))
            .child(
                part((ow - sw) / 2.0 - 12.0, 18.0, sw + 24.0, sh + 24.0)
                    .radius(18.0)
                    .fill(bezel()),
            )
            .child(screen(
                t,
                (ow - sw) / 2.0,
                30.0,
                sw,
                sh,
                8.0,
                col().w_full().h_full().child(self.content),
            ))
            // The pad: two bars crossed.
            .child(part(48.0, 115.0, 74.0, 26.0).radius(5.0).fill(key))
            .child(part(72.0, 91.0, 26.0, 74.0).radius(5.0).fill(key))
            .child(dot(85.0, 262.0, 34.0))
            .child(dot(ow - 85.0, 262.0, 34.0));
        for (x, y) in [(0.0, -30.0), (30.0, 0.0), (0.0, 30.0), (-30.0, 0.0)] {
            root = root.child(dot(ow - 85.0 + x, 128.0 + y, 15.0));
        }
        framed(self.key, ow, oh, self.scale, root)
    }
}

/// A laptop with a phone standing in front of it: one view at two sizes. The app gives the view
/// twice, once for each screen, and may give its parts different keys.
pub struct DeviceShowcase<S> {
    key: Key,
    wide: El<S>,
    narrow: El<S>,
    status: Option<El<S>>,
    scale: f32,
}

impl<S: 'static> DeviceShowcase<S> {
    /// `wide` on the laptop, `narrow` on the phone.
    pub fn new(key: impl Into<Key>, wide: El<S>, narrow: El<S>) -> DeviceShowcase<S> {
        DeviceShowcase {
            key: key.into(),
            wide,
            narrow,
            status: None,
            scale: 1.0,
        }
    }

    /// The phone's status bar.
    pub fn status(mut self, bar: El<S>) -> Self {
        self.status = Some(bar);
        self
    }

    /// How large the pair is drawn.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = clean_scale(scale);
        self
    }

    /// The width and height of the pair at scale 1.
    pub fn outer() -> (f32, f32) {
        (
            LaptopFrame::<S>::WIDTH + 70.0,
            LaptopFrame::<S>::HEIGHT + 24.0,
        )
    }

    /// Builds the pair.
    pub fn build(self, cx: &Cx) -> El<S> {
        const PHONE: f32 = 0.64;
        let (ow, oh) = Self::outer();
        let (pw, ph) = PhoneFrame::<S>::outer(false);
        let mut phone = PhoneFrame::new(format!("{}:phone", self.key), self.narrow).scale(PHONE);
        if let Some(bar) = self.status {
            phone = phone.status(bar);
        }
        let root = el()
            .child(
                LaptopFrame::new(format!("{}:laptop", self.key), self.wide)
                    .build(cx)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                phone
                    .build(cx)
                    .absolute()
                    .left(ow - pw * PHONE)
                    .top(oh - ph * PHONE),
            );
        framed(self.key, ow, oh, self.scale, root)
    }
}
