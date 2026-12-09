//! Tactile micro-interaction & motion components:
//! [`BloomMenu`], [`WheelPicker`], [`WaveSlider`], [`CardFolder`], [`DownloadButton`],
//! [`HoldToConfirm`], [`RankingChart`], and [`MicroActionBar`].

use std::f32::consts::PI;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Path, Point, Rect, Role, TextAlign, col, el,
    icon, path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::look::mark_in;
use crate::choice::Tone;
use crate::look::{
    Action, Handler, Press, Pressing, expand_spring, gentle, held, held_surface, hover,
    hover_surface, pressable, quick, slip_spring, tone_color, tone_ink, tone_tint,
};
use crate::persona::derive_initials;

// ---------------------------------------------------------------------------
// 1. BloomMenu (Radial Arc Fan-Out Spring Menu)
// ---------------------------------------------------------------------------

/// One petal action inside a [`BloomMenu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BloomPetal {
    /// Action id.
    pub id: String,
    /// Accessible tooltip label.
    pub label: String,
    /// Vector icon glyph.
    pub glyph: Builtin,
}

impl BloomPetal {
    /// Creates a bloom menu petal.
    pub fn new(id: impl Into<String>, label: impl Into<String>, glyph: Builtin) -> BloomPetal {
        BloomPetal {
            id: id.into(),
            label: label.into(),
            glyph,
        }
    }
}

/// Computes `(dx, dy)` radial petal offsets along an upper semicircular fan of radius `r`.
pub fn bloom_petal_offsets(count: usize, radius: f32) -> Vec<(f32, f32)> {
    let n = count.max(1);
    if n == 1 {
        return vec![(0.0, -radius)];
    }
    let start = -PI * 0.85;
    let end = -PI * 0.15;
    (0..n)
        .map(|i| {
            let frac = i as f32 / (n - 1) as f32;
            let angle = start + frac * (end - start);
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

/// Radial arc fan-out spring menu: pressing the central circular trigger blooms
/// orbital icon petals smoothly outward along a semicircular arc.
pub struct BloomMenu<S> {
    key: Key,
    open: bool,
    petals: Vec<BloomPetal>,
    on_toggle: Option<Action<S>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> BloomMenu<S> {
    /// Creates a bloom menu with `open` state and orbital `petals`.
    pub fn new(
        key: impl Into<Key>,
        open: bool,
        petals: impl IntoIterator<Item = BloomPetal>,
    ) -> BloomMenu<S> {
        BloomMenu {
            key: key.into(),
            open,
            petals: petals.into_iter().collect(),
            on_toggle: None,
            on_select: None,
        }
    }

    /// Called when the central trigger button is clicked.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called with the selected petal's id.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the bloom menu element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = 220.0_f32;
        let h = 118.0_f32;
        let cx_p = w * 0.5;
        let cy_p = h - 28.0;
        let offsets = bloom_petal_offsets(self.petals.len(), 66.0);

        let mut stage = el()
            .key(self.key.clone())
            .role(Role::Region)
            .label("Bloom menu")
            .size(w, h)
            .shrink(0.0);

        for (petal, (dx, dy)) in self.petals.into_iter().zip(offsets) {
            let px = if self.open {
                cx_p + dx - 17.0
            } else {
                cx_p - 17.0
            };
            let py = if self.open {
                cy_p + dy - 17.0
            } else {
                cy_p - 17.0
            };
            let mut btn = row()
                .key(format!("{}:p:{}", self.key, petal.id))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(petal.label)
                .absolute()
                .left(px)
                .top(py)
                .size(34.0, 34.0)
                .center()
                .radius(t.radii.pill)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .border(1.0, c.line_strong)
                .opacity(if self.open { 1.0 } else { 0.0 })
                .scale(if self.open { 1.0 } else { 0.55 })
                .animate(expand_spring())
                .child(icon(petal.glyph).size(14.0).color(c.text_strong).into());
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                let id = petal.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            stage = stage.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT));
        }

        let mut trigger = row()
            .key(format!("{}:trig", self.key))
            .role(Role::Button)
            .label(if self.open {
                "Close bloom menu"
            } else {
                "Open bloom menu"
            })
            .expanded(self.open)
            .absolute()
            .left(cx_p - 21.0)
            .top(cy_p - 21.0)
            .size(42.0, 42.0)
            .center()
            .radius(t.radii.pill)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .press(t, Press::Compact)
            .animate(quick(t))
            .child(
                row()
                    .size(16.0, 16.0)
                    .center()
                    .rotate(if self.open { 45.0 } else { 0.0 })
                    .animate(slip_spring())
                    .child(icon(Builtin::Plus).size(16.0).color(c.on_accent).into()),
            );
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press_with(move |s, a| cb(s, a));
        }

        stage.child(pressable(t, trigger, false).focus_ring(c.focus_ring))
    }
}

// ---------------------------------------------------------------------------
// 2. WheelPicker (Cylindrical 3-Slot Drum Picker)
// ---------------------------------------------------------------------------

/// Cylindrical 3-slot vertical wheel picker showing faded previous/next drum
/// neighbors above and below a highlighted active selection rail with smooth stepping.
pub struct WheelPicker<S> {
    key: Key,
    label: String,
    items: Vec<String>,
    selected: usize,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> WheelPicker<S> {
    /// Creates a drum wheel picker from `items` with `selected` index.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> WheelPicker<S> {
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        let selected = if items.is_empty() {
            0
        } else {
            selected.min(items.len() - 1)
        };
        WheelPicker {
            key: key.into(),
            label: label.into(),
            items,
            selected,
            on_select: None,
        }
    }

    /// Called when stepping to a new index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the wheel picker element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let n = self.items.len();
        let prev_idx = if n == 0 {
            0
        } else {
            (self.selected + n - 1) % n
        };
        let next_idx = if n == 0 { 0 } else { (self.selected + 1) % n };

        let slot = |k: String, idx: usize, lbl: &str, active: bool| {
            let mut r = row()
                .key(k)
                .role(Role::Option)
                .label(lbl)
                .selected(active)
                .w_full()
                .h(if active { 32.0 } else { 26.0 })
                .pad_xy(12.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .border(
                    1.0,
                    if active {
                        c.line_strong
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .animate(quick(t))
                .child(
                    text(lbl)
                        .font_size(if active {
                            t.text.sm.size
                        } else {
                            t.text.xs.size
                        })
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if !active && let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                r = r.on_press_with(move |s, a| f(s, a, idx));
            }
            pressable(t, r, false).focus_ring(Color::TRANSPARENT)
        };

        let prev_txt = self.items.get(prev_idx).map(String::as_str).unwrap_or("");
        let cur_txt = self
            .items
            .get(self.selected)
            .map(String::as_str)
            .unwrap_or("");
        let next_txt = self.items.get(next_idx).map(String::as_str).unwrap_or("");

        card_frame(
            t,
            CardStyle::Sunken,
            col()
                .key(self.key.clone())
                .role(Role::ListBox)
                .label(self.label)
                .w_full()
                .pad(6.0)
                .gap(2.0)
                .child(slot(
                    format!("{}:prev", self.key),
                    prev_idx,
                    prev_txt,
                    false,
                ))
                .child(slot(
                    format!("{}:cur", self.key),
                    self.selected,
                    cur_txt,
                    true,
                ))
                .child(slot(
                    format!("{}:next", self.key),
                    next_idx,
                    next_txt,
                    false,
                )),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. WaveSlider (GPU Vector Sine-Wave Active Track Slider)
// ---------------------------------------------------------------------------

/// Generates GPU path vertices for a sine-wave active segment from `0.0..active_x`.
pub fn wave_track_points(active_x: f32, mid_y: f32, amplitude: f32, steps: usize) -> Vec<Point> {
    let steps = steps.max(4);
    let active_x = active_x.max(0.0);
    (0..=steps)
        .map(|i| {
            let u = i as f32 / steps as f32;
            let x = u * active_x;
            let env = (u * PI).sin().powf(0.45);
            let y = mid_y + (x * 0.19).sin() * amplitude * env;
            Point::new(x, y)
        })
        .collect()
}

/// Tactile wave slider whose active track ripples as a smooth GPU vector sine
/// curve while the remaining track stays crisp and flat, with clickable detent steps.
pub struct WaveSlider<S> {
    key: Key,
    label: String,
    value: f32,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> WaveSlider<S> {
    /// Creates a wave slider with normalized `value` (`0.0..=1.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f32) -> WaveSlider<S> {
        WaveSlider {
            key: key.into(),
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            on_change: None,
        }
    }

    /// Called with the new normalized value (`0.0..=1.0`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the wave slider element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = 260.0_f32;
        let h = 28.0_f32;
        let mid_y = h * 0.5;
        let active_x = (self.value * (w - 16.0) + 8.0).clamp(8.0, w - 8.0);

        let wave_pts = wave_track_points(active_x, mid_y, 5.2, 36);
        let mut wave_path = Path::new();
        if let Some(&first) = wave_pts.first() {
            wave_path.move_to(first);
            for &pt in &wave_pts[1..] {
                wave_path.line_to(pt);
            }
        }
        let mut flat_path = Path::new();
        flat_path.move_to(Point::new(active_x, mid_y));
        flat_path.line_to(Point::new(w, mid_y));

        let view = Rect::new(0.0, 0.0, w, h);
        let mut hit_strip = row().absolute().left(0.0).top(0.0).size(w, h);
        for i in 0..=10 {
            let v = i as f32 / 10.0;
            let mut seg = el()
                .key(format!("{}:s{i}", self.key))
                .grow(1.0)
                .h_full()
                .fill(Color::TRANSPARENT);
            if let Some(ref cb) = self.on_change {
                let f = Rc::clone(cb);
                seg = seg.on_press_with(move |s, a| f(s, a, v));
            }
            hit_strip = hit_strip.child(pressable(t, seg, false).focus_ring(Color::TRANSPARENT));
        }

        let track = el()
            .size(w, h)
            .shrink(0.0)
            .child(
                path(flat_path)
                    .view_box(view)
                    .path_stroke(c.line_strong, 2.5)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(wave_path)
                    .view_box(view)
                    .path_stroke(c.accent, 2.5)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                el().absolute()
                    .left(active_x - 7.0)
                    .top(mid_y - 7.0)
                    .size(14.0, 14.0)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .border(2.0, c.accent)
                    .animate(slip_spring()),
            )
            .child(hit_strip);

        col()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label.clone())
            .range((self.value * 100.0) as f64, 0.0, 100.0, 10.0)
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(self.label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{}%", (self.value * 100.0).round() as u32))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.accent),
                    ),
            )
            .child(row().w_full().center().child(track))
    }
}

// ---------------------------------------------------------------------------
// 4. CardFolder (Expanding Fanned-Card Folder Pocket)
// ---------------------------------------------------------------------------

/// Interactive expanding card folder: clicking opens the folder pocket and fans
/// three layered document cards upward with spring rotation and offset.
pub struct CardFolder<S> {
    key: Key,
    title: String,
    count_label: String,
    open: bool,
    tone: Tone,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> CardFolder<S> {
    /// Creates an interactive card folder pocket.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        count_label: impl Into<String>,
        open: bool,
    ) -> CardFolder<S> {
        CardFolder {
            key: key.into(),
            title: title.into(),
            count_label: count_label.into(),
            open,
            tone: Tone::Accent,
            on_toggle: None,
        }
    }

    /// Sets the semantic accent tone for the folder pocket.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Called when clicking the folder to open or close its fanned cards.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the card folder element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let colr = tone_color(t, self.tone);

        let mini_card = |left: f32, top: f32, rot: f32, lbl: &str| {
            col()
                .absolute()
                .left(left)
                .top(top)
                .size(58.0, 44.0)
                .pad_xy(6.0, 5.0)
                .gap(3.0)
                .fill(c.raised)
                .border(1.0, c.line_strong)
                .radius(t.radii.small)
                .rotate(rot)
                .animate(expand_spring())
                .child(
                    text(lbl)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .wrap(false),
                )
                .child(el().w(30.0).h(3.0).radius(t.radii.pill).fill(c.line_strong))
                .child(el().w(20.0).h(3.0).radius(t.radii.pill).fill(c.line))
        };

        let (c1, c2, c3) = if self.open {
            (
                mini_card(8.0, 12.0, -10.0, "ui.rs"),
                mini_card(71.0, 4.0, 0.0, "kit.rs"),
                mini_card(134.0, 12.0, 10.0, "gpu.rs"),
            )
        } else {
            (
                mini_card(10.0, 29.0, -3.0, "ui.rs"),
                mini_card(71.0, 24.0, 0.0, "kit.rs"),
                mini_card(132.0, 29.0, 3.0, "gpu.rs"),
            )
        };

        let mut root = el()
            .key(self.key)
            .role(Role::Button)
            .press(t, Press::Standard)
            .label(format!("{} folder", self.title))
            .expanded(self.open)
            .size(200.0, 118.0)
            .shrink(0.0)
            // Back folder tab
            .child(
                el().absolute()
                    .left(12.0)
                    .top(26.0)
                    .size(56.0, 18.0)
                    .radius_corners([6.0, 6.0, 0.0, 0.0])
                    .fill(tone_tint(t, self.tone))
                    .border(1.0, colr.with_alpha(0.45)),
            )
            // Back body
            .child(
                el().absolute()
                    .left(12.0)
                    .top(38.0)
                    .size(176.0, 70.0)
                    .radius(t.radii.medium)
                    .fill(tone_tint(t, self.tone))
                    .border(1.0, colr.with_alpha(0.45)),
            )
            // 3 fanned cards
            .child(c1)
            .child(c2)
            .child(c3)
            // Front pocket sleeve
            .child(
                col()
                    .absolute()
                    .left(12.0)
                    .top(if self.open { 56.0 } else { 50.0 })
                    .size(176.0, if self.open { 52.0 } else { 58.0 })
                    .pad(10.0)
                    .gap(2.0)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .border(1.0, if self.open { colr } else { c.line_strong })
                    .radius(t.radii.medium)
                    .animate(expand_spring())
                    .child(el().grow(1.0))
                    .child(
                        text(self.title)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.count_label)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        if let Some(cb) = self.on_toggle {
            root = root.on_press_with(move |s, a| cb(s, a));
        }
        pressable(t, root, false).focus_ring(c.focus_ring)
    }
}

// ---------------------------------------------------------------------------
// 5. DownloadButton (3-State Morphing Download Button)
// ---------------------------------------------------------------------------

/// State of a [`DownloadButton`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DownloadState {
    /// Ready to download.
    #[default]
    Idle,
    /// In progress (`0.0..=1.0`).
    Downloading(f32),
    /// Finished with checkmark.
    Complete,
}

/// Morphing 3-state download button transitioning smoothly from
/// `Idle -> Downloading(pct) -> Complete` with inline progress sweep.
pub struct DownloadButton<S> {
    key: Key,
    label: String,
    size_label: String,
    state: DownloadState,
    on_press: Option<Action<S>>,
}

impl<S: 'static> DownloadButton<S> {
    /// Creates a morphing download button.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        size_label: impl Into<String>,
        state: DownloadState,
    ) -> DownloadButton<S> {
        DownloadButton {
            key: key.into(),
            label: label.into(),
            size_label: size_label.into(),
            state,
            on_press: None,
        }
    }

    /// Called when the button is clicked.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the download button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let (glyph, title, bg, fg, brd, prog) = match self.state {
            DownloadState::Idle => (
                Builtin::ArrowDown,
                format!("{} · {}", self.label, self.size_label),
                c.accent,
                c.on_accent,
                c.accent,
                0.0,
            ),
            DownloadState::Downloading(p) => (
                Builtin::Clock,
                format!(
                    "Downloading {}%",
                    (p.clamp(0.0, 1.0) * 100.0).round() as u32
                ),
                c.sunken,
                c.text_strong,
                c.line_strong,
                p.clamp(0.0, 1.0),
            ),
            DownloadState::Complete => (
                Builtin::Check,
                "Downloaded".into(),
                tone_tint(t, Tone::Success),
                tone_ink(t, Tone::Success),
                c.success,
                1.0,
            ),
        };

        let mut btn = el()
            .key(self.key)
            .role(Role::Button)
            .label(title.clone())
            .h(34.0)
            .min_w(168.0)
            .fill(bg)
            .hover_fill(hover_surface(t, bg))
            .press(t, Press::Standard)
            .border(1.0, brd)
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t));

        if matches!(self.state, DownloadState::Downloading(_)) {
            btn = btn.child(
                row()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .child(
                        el().w(0.0)
                            .grow(prog.max(0.001))
                            .h_full()
                            .fill(c.accent.with_alpha(0.22))
                            .animate(gentle(t)),
                    )
                    .child(el().w(0.0).grow((1.0 - prog).max(0.0001))),
            );
        }

        btn = btn.child(
            row()
                .w_full()
                .h_full()
                .pad_xy(12.0, 0.0)
                .gap(7.0)
                .center()
                .child(icon(glyph).size(13.0).color(fg).into())
                .child(
                    text(title)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(fg),
                ),
        );
        if let Some(cb) = self.on_press {
            btn = btn.on_press_with(move |s, a| cb(s, a));
        }
        pressable(t, btn, false).focus_ring(c.focus_ring)
    }
}

// ---------------------------------------------------------------------------
// 6. HoldToConfirm (Progressive Destructive Confirmation Button)
// ---------------------------------------------------------------------------

/// Tactile multi-step / hold confirmation button for destructive or high-stakes
/// actions, filling progressively across clicks/holds before locking in confirmation.
pub struct HoldToConfirm<S> {
    key: Key,
    label: String,
    confirmed_label: String,
    progress: f32,
    on_step: Option<Action<S>>,
}

impl<S: 'static> HoldToConfirm<S> {
    /// Creates a progressive confirmation button with `progress` (`0.0..=1.0`).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        confirmed_label: impl Into<String>,
        progress: f32,
    ) -> HoldToConfirm<S> {
        HoldToConfirm {
            key: key.into(),
            label: label.into(),
            confirmed_label: confirmed_label.into(),
            progress: progress.clamp(0.0, 1.0),
            on_step: None,
        }
    }

    /// Called when pressing to advance confirmation progress (or reset once complete).
    pub fn on_step(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_step = Some(Rc::new(f));
        self
    }

    /// Builds the hold-to-confirm element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let done = self.progress >= 0.99;
        let display = if done {
            self.confirmed_label
        } else if self.progress > 0.01 {
            format!("Confirming… {}%", (self.progress * 100.0).round() as u32)
        } else {
            self.label
        };

        let mut btn = el()
            .key(self.key)
            .role(Role::Button)
            .label(display.clone())
            .h(34.0)
            .min_w(168.0)
            .fill(if done {
                tone_tint(t, Tone::Danger)
            } else {
                c.sunken
            })
            .hover_fill(if done {
                tone_tint(t, Tone::Danger)
            } else {
                hover_surface(t, c.sunken)
            })
            .press(t, Press::Standard)
            .border(
                1.0,
                if self.progress > 0.01 {
                    c.danger
                } else {
                    c.line_strong
                },
            )
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(
                row()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .child(
                        el().w(0.0)
                            .grow(self.progress.max(0.0001))
                            .h_full()
                            .fill(c.danger.with_alpha(if done { 0.25 } else { 0.18 }))
                            .animate(gentle(t)),
                    )
                    .child(el().w(0.0).grow((1.0 - self.progress).max(0.0001))),
            )
            .child(
                row()
                    .w_full()
                    .h_full()
                    .pad_xy(12.0, 0.0)
                    .gap(7.0)
                    .center()
                    .child(
                        icon(if done { Builtin::Check } else { Builtin::Trash })
                            .size(13.0)
                            .color(if self.progress > 0.01 {
                                tone_ink(t, Tone::Danger)
                            } else {
                                c.text_strong
                            })
                            .into(),
                    )
                    .child(
                        text(display)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(if self.progress > 0.01 {
                                tone_ink(t, Tone::Danger)
                            } else {
                                c.text_strong
                            }),
                    ),
            );
        if let Some(cb) = self.on_step {
            btn = btn.on_press_with(move |s, a| cb(s, a));
        }
        pressable(t, btn, false).focus_ring(c.focus_ring)
    }
}

// ---------------------------------------------------------------------------
// 7. RankingChart (Animated Leaderboard / Ranking Bar Chart)
// ---------------------------------------------------------------------------

/// One ranked entry inside a [`RankingChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct RankingEntry {
    /// Competitor / crate / team name.
    pub name: String,
    /// Numeric score.
    pub score: f64,
    /// Formatted value readout (e.g. `"120 FPS"`).
    pub readout: String,
    /// Semantic accent tone.
    pub tone: Tone,
}

impl RankingEntry {
    /// Creates a ranking chart entry.
    pub fn new(
        name: impl Into<String>,
        score: f64,
        readout: impl Into<String>,
        tone: Tone,
    ) -> RankingEntry {
        RankingEntry {
            name: name.into(),
            score: score.max(0.0),
            readout: readout.into(),
            tone,
        }
    }
}

/// Ranked horizontal leaderboard: a rank numeral, an initials avatar, the name over a bar
/// measured against the leader, and a right-aligned readout. Rows are keyed by name, so when
/// the order changes between frames each row slides to its new place.
pub struct RankingChart {
    key: Key,
    label: String,
    entries: Vec<RankingEntry>,
}

impl RankingChart {
    /// Creates a ranking chart named `label` from ordered `entries`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        entries: impl IntoIterator<Item = RankingEntry>,
    ) -> RankingChart {
        RankingChart {
            key: key.into(),
            label: label.into(),
            entries: entries.into_iter().collect(),
        }
    }

    /// Builds the ranking chart element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let max_s = self
            .entries
            .iter()
            .map(|e| e.score)
            .fold(0.0_f64, f64::max)
            .max(1e-6);

        let mut list = col().w_full().gap(10.0);
        for (i, entry) in self.entries.into_iter().enumerate() {
            let ratio = (entry.score / max_s).clamp(0.02, 1.0) as f32;
            let lead = i == 0;
            list = list.child(
                row()
                    .key(format!("{k}:row:{}", entry.name))
                    .role(Role::ListItem)
                    .label(format!("{}. {}: {}", i + 1, entry.name, entry.readout))
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .animate(gentle(t))
                    .child(
                        text(format!("{:02}", i + 1))
                            .w(20.0)
                            .shrink(0.0)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(if lead {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.medium
                            })
                            .color(if lead { c.text_strong } else { c.text_muted }),
                    )
                    .child(
                        row()
                            .size(28.0, 28.0)
                            .shrink(0.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .child(
                                text(derive_initials(&entry.name))
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_body),
                            ),
                    )
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .gap(6.0)
                            .child(
                                text(entry.name)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong)
                                    .wrap(false),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .h(6.0)
                                    .radius(t.radii.pill)
                                    .fill(c.sunken)
                                    .clip()
                                    .child(
                                        el().w(0.0)
                                            .grow(ratio)
                                            .h_full()
                                            .radius(t.radii.pill)
                                            .fill(tone_color(t, entry.tone))
                                            .animate(gentle(t))
                                            .enter(mark_in(t, i, -12.0, 0.0)),
                                    )
                                    .child(el().w(0.0).grow((1.0 - ratio).max(0.0001))),
                            ),
                    )
                    .child(
                        text(entry.readout)
                            .w(72.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .family(Family::Mono)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .wrap(false),
                    ),
            );
        }

        card_frame(
            t,
            CardStyle::Panel,
            col()
                .key(self.key)
                .role(Role::List)
                .label(self.label)
                .w_full()
                .pad(t.spacing.s4)
                .child(list),
        )
    }
}

// ---------------------------------------------------------------------------
// 8. MicroActionBar (Tactile Pill Action Cluster)
// ---------------------------------------------------------------------------

/// One tactile pill action inside a [`MicroActionBar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicroAction {
    /// Stable action identifier (used for key `{bar_key}:{id}` and `on_press` callback).
    pub id: String,
    /// Accessible label for screen readers.
    pub label: String,
    /// Short visible text or counter rendered beside the icon.
    pub text: String,
    /// Leading vector icon.
    pub icon: Builtin,
    /// Whether the action is currently active / toggled on.
    pub active: bool,
    /// Semantic accent tone used when `active` is true.
    pub tone: Tone,
}

impl MicroAction {
    /// Creates a micro-action pill item.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        text: impl Into<String>,
        icon: Builtin,
    ) -> MicroAction {
        MicroAction {
            id: id.into(),
            label: label.into(),
            text: text.into(),
            icon,
            active: false,
            tone: Tone::Accent,
        }
    }

    /// Sets whether this action is currently active/selected.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets the semantic accent tone used when `active` is true.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// Tactile micro-interaction pill cluster rendering caller-supplied [`MicroAction`] items
/// with uniform 4-way symmetric padding and spring press feedback.
pub struct MicroActionBar<S> {
    key: Key,
    label: String,
    actions: Vec<MicroAction>,
    on_press: Option<Handler<S, String>>,
}

impl<S: 'static> MicroActionBar<S> {
    /// Creates a micro-action pill cluster from `actions`.
    pub fn new(
        key: impl Into<Key>,
        actions: impl IntoIterator<Item = MicroAction>,
    ) -> MicroActionBar<S> {
        MicroActionBar {
            key: key.into(),
            label: "Micro actions".into(),
            actions: actions.into_iter().collect(),
            on_press: None,
        }
    }

    /// Sets the accessible toolbar label (default `"Micro actions"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Called with [`MicroAction::id`] when any pill button is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the micro-action bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Toolbar)
            .label(self.label)
            .pad(4.0)
            .gap(4.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.pill);

        for item in self.actions {
            let item_id = item.id.clone();
            let active = item.active;
            let tone = item.tone;
            let mut btn = row()
                .key(format!("{}:{}", self.key, item.id))
                .role(Role::Button)
                .label(item.label)
                .selected(active)
                .h(30.0)
                .pad_xy(10.0, 0.0)
                .gap(5.0)
                .center()
                .radius(t.radii.pill)
                .fill(if active {
                    tone_tint(t, tone)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { tone_tint(t, tone) } else { hover(t) })
                .pressed_fill(held(t))
                .press(t, Press::Compact)
                .animate(quick(t))
                .child(
                    icon(item.icon)
                        .size(13.0)
                        .color(if active {
                            tone_ink(t, tone)
                        } else {
                            c.text_muted
                        })
                        .into(),
                )
                .child(
                    text(item.text)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if active {
                            tone_ink(t, tone)
                        } else {
                            c.text_body
                        }),
                );
            if let Some(cb) = self.on_press.clone() {
                btn = btn.on_press_with(move |s, a| cb(s, a, item_id.clone()));
            }
            bar = bar.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT));
        }

        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_petal_offsets_fan_above_origin() {
        let pts = bloom_petal_offsets(4, 60.0);
        assert_eq!(pts.len(), 4);
        assert!(pts.iter().all(|&(_, dy)| dy < 0.0));
        assert!(pts[0].0 < pts[3].0);
    }

    #[test]
    fn wave_track_points_span_from_zero_to_active_x() {
        let pts = wave_track_points(180.0, 14.0, 5.0, 20);
        assert_eq!(pts.len(), 21);
        assert!((pts[0].x - 0.0).abs() < 1e-3);
        assert!((pts[20].x - 180.0).abs() < 1e-3);
    }
}
