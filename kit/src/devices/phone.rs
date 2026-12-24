//! What is seen on a phone: its bars, lock screen, notices, live pill, apps and controls.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Adjust, Align, Builtin, Cap, Color, ColorExt, Cursor, Cx, DragEvent, DragPhase, El, Icon,
    Join, Justify, Key, KeyEvent, Live, Path, Point, Role, Theme, col, el, icon, path, rich, row,
    span, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{
    Action, Handler, Inset, Press, Pressing, Travel, eased_height, eased_width, expand_spring,
    held, held_surface, hover, hover_surface, ink_on_fill, pop_spring, pressable, quick, scaled,
    solid_danger_fill, stagger_enter, switch_in,
};

// ---------------------------------------------------------------------------
// Status bar and home bar
// ---------------------------------------------------------------------------

/// The names of the signs of a [`PhoneStatusBar`], for assistive tools.
#[derive(Clone, Debug)]
pub struct PhoneStatusLabels {
    /// The signal bars.
    pub signal: String,
    /// The network.
    pub network: String,
    /// The battery.
    pub battery: String,
    /// Said of the battery while it charges.
    pub charging: String,
}

/// The line at the top of a phone: the time, and at the far end the signal, the network and the
/// battery. Not the bar of a window ([`StatusBar`](crate::StatusBar)).
pub struct PhoneStatusBar {
    key: Key,
    time: String,
    labels: PhoneStatusLabels,
    signal: u8,
    network: Option<String>,
    battery: f32,
    charging: bool,
    ink: Option<Color>,
}

impl PhoneStatusBar {
    /// A bar saying `time`, with full signal and battery.
    pub fn new(
        key: impl Into<Key>,
        time: impl Into<String>,
        labels: PhoneStatusLabels,
    ) -> PhoneStatusBar {
        PhoneStatusBar {
            key: key.into(),
            time: time.into(),
            labels,
            signal: 4,
            network: None,
            battery: 1.0,
            charging: false,
            ink: None,
        }
    }

    /// The signal, of 4 bars.
    pub fn signal(mut self, bars: u8) -> Self {
        self.signal = bars.min(4);
        self
    }

    /// The network by name ("5G"), in place of the wireless fan.
    pub fn network(mut self, name: impl Into<String>) -> Self {
        self.network = Some(name.into());
        self
    }

    /// The battery, from 0 to 1.
    pub fn battery(mut self, level: f32) -> Self {
        self.battery = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Marks the battery as charging.
    pub fn charging(mut self, on: bool) -> Self {
        self.charging = on;
        self
    }

    /// The colour of its signs, over a picture or a dark screen.
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Builds the bar.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ink = self.ink.unwrap_or(t.colors.text_strong);
        let faint = ink.with_alpha(0.3);
        let percent = format!("{}%", (self.battery * 100.0).round() as u32);

        let mut bars = row()
            .align(Align::End)
            .gap(1.5)
            .h(11.0)
            .role(Role::Image)
            .label(self.labels.signal)
            .value_text(format!("{}/4", self.signal));
        for i in 0..4u8 {
            bars = bars.child(
                el().size(3.0, 5.0 + 2.0 * f32::from(i))
                    .radius(1.0)
                    .fill(if i < self.signal { ink } else { faint }),
            );
        }

        let network: El<S> = match self.network {
            Some(name) => text(name.clone())
                .font_size(scaled(t, 11.0))
                .weight(t.text.weight.semibold)
                .color(ink)
                .role(Role::Image)
                .label(self.labels.network)
                .value_text(name),
            None => {
                let mut fan = Path::new();
                let base = Point::new(8.0, 10.5);
                for r in [3.4, 7.0, 10.6] {
                    let (from, sweep) = (-2.36, 1.57);
                    fan.move_to(Point::new(
                        base.x + r * f32::cos(from),
                        base.y + r * f32::sin(from),
                    ))
                    .arc(base, r, r, from, sweep);
                }
                path(fan)
                    .view_box(weft::Rect::new(0.0, 0.0, 16.0, 11.0))
                    .size(16.0, 11.0)
                    .path_stroke(ink, 2.0)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
                    .label(self.labels.network)
            }
        };

        let mut cell = el()
            .size(24.0, 12.0)
            .radius(3.5)
            .border(1.0, ink.with_alpha(0.45))
            .child(
                el().absolute()
                    .left(2.0)
                    .top(2.0)
                    .size((20.0 * self.battery).max(0.0), 8.0)
                    .radius(1.5)
                    .fill(if self.charging {
                        t.colors.success
                    } else if self.battery <= 0.2 {
                        t.colors.danger
                    } else {
                        ink
                    }),
            );
        if self.charging {
            cell = cell.child(
                el().absolute()
                    .left(7.0)
                    .top(1.0)
                    .child(icon(Builtin::Zap).size(10.0).color(ink).el()),
            );
        }
        let battery_name = if self.charging {
            format!("{}, {}", self.labels.battery, self.labels.charging)
        } else {
            self.labels.battery
        };
        let battery = row()
            .align(Align::Center)
            .gap(1.0)
            .role(Role::Image)
            .label(battery_name)
            .value_text(percent)
            .child(cell)
            .child(el().size(1.5, 4.0).radius(0.75).fill(ink.with_alpha(0.45)));

        row()
            .key(self.key)
            .w_full()
            .align(Align::Center)
            .pad_xy(22.0, 0.0)
            .gap(6.0)
            .child(
                rich([span(self.time).tabular_nums()])
                    .font_size(scaled(t, 14.0))
                    .weight(t.text.weight.semibold)
                    .color(ink),
            )
            .child(el().grow(1.0))
            .child(bars)
            .child(network)
            .child(battery)
    }
}

/// The short bar at the foot of a phone. With [`HomeBar::on_press`] it is a button home.
pub struct HomeBar<S> {
    key: Key,
    action: Option<(String, Action<S>)>,
    ink: Option<Color>,
}

impl<S: 'static> HomeBar<S> {
    /// A bar, for show.
    pub fn new(key: impl Into<Key>) -> HomeBar<S> {
        HomeBar {
            key: key.into(),
            action: None,
            ink: None,
        }
    }

    /// Makes it a button named `name`.
    pub fn on_press(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.action = Some((name.into(), Rc::new(f)));
        self
    }

    /// Its colour.
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Builds the bar.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ink = self.ink.unwrap_or(t.colors.text_strong);
        let bar = el().size(118.0, 5.0).radius(2.5).fill(ink.with_alpha(0.6));
        let mut hit = row()
            .key(self.key)
            .h(24.0)
            .w(150.0)
            .radius(12.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .shrink(0.0)
            .child(bar);
        if let Some((name, action)) = self.action {
            hit = pressable(t, hit, false)
                .role(Role::Button)
                .label(name)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .press(t, Press::Standard)
                .on_press_with(move |s, a| action(s, a));
        } else {
            hit = hit.a11y_hidden(true);
        }
        hit
    }
}

// ---------------------------------------------------------------------------
// Notices
// ---------------------------------------------------------------------------

/// One notice from an app: of a [`NoticeBanner`] or a [`LockScreen`].
#[derive(Clone, Debug)]
pub struct Notice {
    id: String,
    title: String,
    body: String,
    source: String,
    time: String,
    icon: Icon,
}

impl Notice {
    /// A notice headed `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Notice {
        Notice {
            id: id.into(),
            title: title.into(),
            body: String::new(),
            source: String::new(),
            time: String::new(),
            icon: Builtin::Bell.into(),
        }
    }

    /// What it says, under the title.
    pub fn body(mut self, words: impl Into<String>) -> Self {
        self.body = words.into();
        self
    }

    /// The app it is from.
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.source = name.into();
        self
    }

    /// When it came, in words ("now", "09:12").
    pub fn time(mut self, words: impl Into<String>) -> Self {
        self.time = words.into();
        self
    }

    /// Its glyph.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.icon = glyph.into();
        self
    }

    /// All of it in one line, for assistive tools.
    fn spoken(&self) -> String {
        [&self.source, &self.title, &self.body, &self.time]
            .into_iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn card<S: 'static>(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let small = |words: &str| {
            text(words)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .max_lines(1)
        };
        let mut words = col().grow(1.0).min_w(0.0).gap(1.0);
        if !self.source.is_empty() || !self.time.is_empty() {
            words = words.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(small(&self.source).grow(1.0).min_w(0.0))
                    .child(small(&self.time)),
            );
        }
        words = words.child(
            text(self.title.clone())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                .max_lines(1),
        );
        if !self.body.is_empty() {
            words = words.child(
                text(self.body.clone())
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .max_lines(2),
            );
        }
        row()
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .pad(NOTICE_PAD)
            .radius(t.radii.large)
            .fill(c.raised)
            .border(1.0, c.line)
            .child(
                row()
                    .size(34.0, 34.0)
                    .shrink(0.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .radius(Inset::at(t.radii.large, NOTICE_PAD).radius)
                    .fill(c.accent)
                    .child(
                        icon(self.icon.clone())
                            .size(18.0)
                            .color(c.on_accent)
                            .el()
                            .a11y_hidden(true),
                    ),
            )
            .child(words)
    }
}

/// The room inside a notice's card.
const NOTICE_PAD: f32 = 10.0;

/// Where a [`NoticeBanner`] is held while a person swipes it.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoticeModel {
    dx: f32,
    dy: f32,
    held: bool,
    /// The pointer moved it: the press that ends a swipe is not a press.
    moved: bool,
}

/// How far up or aside a banner must be swiped to go.
const SWIPE_UP: f32 = 28.0;
const SWIPE_ASIDE: f32 = 90.0;

impl NoticeModel {
    /// Takes one step of a drag, and says whether it was let go far enough to send it away.
    fn drag(&mut self, ev: DragEvent) -> bool {
        match ev.phase {
            DragPhase::Start => *self = NoticeModel::default(),
            DragPhase::Move => {
                self.moved |= ev.dx.abs() > 4.0 || ev.dy.abs() > 4.0;
                (self.dx, self.dy, self.held) = (ev.dx, ev.dy.min(0.0), true);
            }
            DragPhase::End => {
                (self.dx, self.dy, self.held) = (0.0, 0.0, false);
                return ev.dy < -SWIPE_UP || ev.dx.abs() > SWIPE_ASIDE;
            }
        }
        false
    }
}

/// Where an app keeps a banner's [`NoticeModel`].
type Held<S> = fn(&mut S) -> &mut NoticeModel;

/// A notification that drops in from the top of what holds it, and is swiped away upward or to
/// a side (or with Escape or Delete). Give it `None` to take it away; place it at the top of the
/// screen.
pub struct NoticeBanner<S> {
    key: Key,
    notice: Option<Notice>,
    model: (NoticeModel, Option<Held<S>>),
    dismiss: Option<(String, Handler<S, String>)>,
    open: Option<Handler<S, String>>,
}

impl<S: 'static> NoticeBanner<S> {
    /// A banner showing `notice`.
    pub fn new(key: impl Into<Key>, notice: Option<Notice>) -> NoticeBanner<S> {
        NoticeBanner {
            key: key.into(),
            notice,
            model: (NoticeModel::default(), None),
            dismiss: None,
            open: None,
        }
    }

    /// The model that holds it while it is swiped.
    pub fn bind(mut self, model: &NoticeModel, get: fn(&mut S) -> &mut NoticeModel) -> Self {
        self.model = (*model, Some(get));
        self
    }

    /// Called with the notice's id when it is swiped away; `name` names the act for assistive
    /// tools.
    pub fn on_dismiss(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, String) + 'static,
    ) -> Self {
        self.dismiss = Some((name.into(), Rc::new(f)));
        self
    }

    /// Called with the notice's id when it is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.open = Some(Rc::new(f));
        self
    }

    /// Builds the banner's place, with the banner in it while there is a notice.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let root = col()
            .key(self.key.clone())
            .w_full()
            .pad_xy(8.0, 0.0)
            .role(Role::Status)
            .live(Live::Polite);
        let Some(notice) = self.notice else {
            return root;
        };
        let (model, get) = self.model;
        let id = notice.id.clone();
        let mut card = notice
            .card(cx)
            .key(format!("{}:{}", self.key, id))
            .translate(model.dx, model.dy)
            .enter(Transition::fade(expand_spring()).offset(0.0, -90.0))
            .exit(Transition::fade(quick(t)).offset(0.0, -60.0));
        if !model.held {
            card = card.animate(pop_spring());
        }
        card = pressable(t, card, false)
            .role(Role::Button)
            .label(notice.spoken());
        if let Some(open) = self.open {
            let id = id.clone();
            let base = t.colors.raised;
            card = card
                .hover_fill(hover_surface(t, base))
                .pressed_fill(held_surface(t, base));
            card = card.on_press_with(move |s, a| {
                if get.is_none_or(|get| !std::mem::take(&mut get(s).moved)) {
                    open(s, a, id.clone());
                }
            });
        }
        if let Some((name, dismiss)) = self.dismiss {
            let (by_key, by_tool, by_drag) = (dismiss.clone(), dismiss.clone(), dismiss);
            let (k_id, t_id) = (id.clone(), id.clone());
            card = card
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    // A key press is no end of a swipe.
                    if let Some(get) = get {
                        get(s).moved = false;
                    }
                    if matches!(ev.key.as_str(), "Escape" | "Delete" | "Backspace") {
                        by_key(s, a, k_id.clone());
                        return true;
                    }
                    false
                })
                .a11y_action_with(name, move |s, a| by_tool(s, a, t_id.clone()));
            if let Some(get) = get {
                card = card.on_drag_with(move |s, a, ev| {
                    if get(s).drag(ev) {
                        by_drag(s, a, id.clone());
                    }
                });
            }
        }
        root.child(card)
    }
}

// ---------------------------------------------------------------------------
// Lock screen
// ---------------------------------------------------------------------------

/// One of the two round buttons at the foot of a [`LockScreen`].
#[derive(Clone, Debug)]
pub struct LockButton {
    id: String,
    name: String,
    icon: Icon,
    on: bool,
}

impl LockButton {
    /// A button named `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, glyph: impl Into<Icon>) -> Self {
        LockButton {
            id: id.into(),
            name: name.into(),
            icon: glyph.into(),
            on: false,
        }
    }

    /// Whether what it switches is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

/// A locked phone: the date and time over its notices, stacked until pressed, and two buttons.
/// Fill a full-bleed [`PhoneFrame`](crate::PhoneFrame) with it.
pub struct LockScreen<S> {
    key: Key,
    time: String,
    date: String,
    notices: Vec<Notice>,
    expanded: bool,
    stack: Option<(String, String, Handler<S, bool>)>,
    buttons: [Option<LockButton>; 2],
    on_button: Option<Handler<S, String>>,
}

impl<S: 'static> LockScreen<S> {
    /// A lock screen saying `time` and `date`.
    pub fn new(
        key: impl Into<Key>,
        time: impl Into<String>,
        date: impl Into<String>,
    ) -> LockScreen<S> {
        LockScreen {
            key: key.into(),
            time: time.into(),
            date: date.into(),
            notices: Vec::new(),
            expanded: false,
            stack: None,
            buttons: [None, None],
            on_button: None,
        }
    }

    /// The notices, the newest first.
    pub fn notices(mut self, notices: impl IntoIterator<Item = Notice>) -> Self {
        self.notices = notices.into_iter().collect();
        self
    }

    /// Stacks more than one notice behind the first: `more` names the button that spreads them,
    /// `less` the one that stacks them again, and `on_change` gets whether they are to be spread.
    pub fn stacked(
        mut self,
        expanded: bool,
        more: impl Into<String>,
        less: impl Into<String>,
        on_change: impl Fn(&mut S, &mut Act, bool) + 'static,
    ) -> Self {
        self.expanded = expanded;
        self.stack = Some((more.into(), less.into(), Rc::new(on_change)));
        self
    }

    /// The buttons at the two lower corners.
    pub fn buttons(mut self, start: LockButton, end: LockButton) -> Self {
        self.buttons = [Some(start), Some(end)];
        self
    }

    /// Called with a button's id when it is pressed.
    pub fn on_button(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_button = Some(Rc::new(f));
        self
    }

    /// Builds the screen.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.clone();
        let head = col()
            .w_full()
            .align(Align::Center)
            .child(
                text(self.date)
                    .font_size(scaled(t, 16.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_body),
            )
            .child(
                rich([span(self.time).tabular_nums()])
                    .font_size(scaled(t, 72.0))
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );

        let stacks = self.stack.is_some() && self.notices.len() > 1;
        let shut = stacks && !self.expanded;
        let mut list = col()
            .key(format!("{key}:notices"))
            .w_full()
            .gap(8.0)
            .pad_xy(12.0, 0.0);
        for (i, notice) in self.notices.iter().enumerate() {
            if shut && i > 0 {
                break;
            }
            list = list.child(
                notice
                    .card::<S>(cx)
                    .key(format!("{key}:{}", notice.id))
                    .role(Role::Group)
                    .label(notice.spoken())
                    .enter(stagger_enter(t, i)),
            );
        }
        if let Some((more, less, on_change)) = self.stack.filter(|_| stacks) {
            let expanded = self.expanded;
            let toggle = format!("{key}:stack");
            let press = move |s: &mut S, a: &mut Act| on_change(s, a, !expanded);
            let button = if shut {
                // The edges of the notices behind: two slivers, each narrower than the last.
                let r = t.radii.large;
                let sliver = |share: f32| {
                    el().w_frac(share)
                        .h(7.0)
                        .radius_corners([0.0, 0.0, r, r])
                        .fill(c.raised.with_alpha(0.75))
                        .border(1.0, c.line)
                };
                let edges = col()
                    .key(toggle)
                    .w_full()
                    .h(26.0)
                    .align(Align::Center)
                    .radius(r)
                    .margin_edges(weft::Edges {
                        top: -8.0,
                        ..Default::default()
                    })
                    .child(sliver(0.9))
                    .child(sliver(0.78))
                    .label(more);
                pressable(t, edges, false)
                    .role(Role::Button)
                    .expanded(expanded)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Standard)
                    .on_press_with(press)
            } else {
                Button::new(toggle, less)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .expanded(expanded)
                    .on_press(press)
                    .build(cx)
                    .align_self(Align::Center)
            };
            list = list.child(button);
        }

        let mut foot = row().w_full().pad_xy(34.0, 0.0).shrink(0.0);
        let on_button = self.on_button;
        for (i, button) in self.buttons.into_iter().enumerate() {
            if i == 1 {
                foot = foot.child(el().grow(1.0));
            }
            let Some(b) = button else {
                continue;
            };
            let (fill, ink) = if b.on {
                (c.text_strong, c.page)
            } else {
                (c.raised.with_alpha(0.8), c.text_strong)
            };
            let mut round = row()
                .key(format!("{key}:{}", b.id))
                .size(50.0, 50.0)
                .radius(25.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .fill(fill)
                .border(1.0, c.line)
                .child(icon(b.icon).size(22.0).color(ink).el().a11y_hidden(true));
            round = solid_states(pressable(t, round, false), fill, ink)
                .role(Role::Button)
                .label(b.name)
                .checked(b.on)
                .press(t, Press::Compact);
            if let Some(f) = on_button.clone() {
                let id = b.id;
                round = round.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            foot = foot.child(round);
        }

        col()
            .key(self.key)
            .w_full()
            .h_full()
            .gap(18.0)
            .pad_edges(weft::Edges {
                top: 56.0,
                bottom: 30.0,
                ..Default::default()
            })
            .linear_gradient(
                160.0,
                [
                    (0.0, c.page.mix(c.accent, 0.34)),
                    (0.6, c.page.mix(c.accent, 0.12)),
                    (1.0, c.page.mix(c.accent, 0.24)),
                ],
            )
            .child(head)
            .child(list)
            .child(el().grow(1.0))
            .child(foot)
    }
}

// ---------------------------------------------------------------------------
// The live pill
// ---------------------------------------------------------------------------

/// Builds the two ends of the small pill of a [`DynamicIsland`].
type Ends<'a, S> = Box<dyn FnOnce(&Cx) -> (El<S>, El<S>) + 'a>;
/// Builds its panel.
type Panel<'a, S> = Box<dyn FnOnce(&Cx) -> El<S> + 'a>;

/// A small black pill for something going on (a ride, a timer, a call) that grows into a panel
/// when pressed. What is in it is the app's, built under the dark colours, so that its text shows
/// on the black.
pub struct DynamicIsland<'a, S> {
    key: Key,
    name: String,
    open: bool,
    compact: Option<Ends<'a, S>>,
    panel: Option<Panel<'a, S>>,
    on_change: Option<Handler<S, bool>>,
}

impl<'a, S: 'static> DynamicIsland<'a, S> {
    /// A pill named `name`, grown into its panel while `open`.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, open: bool) -> DynamicIsland<'a, S> {
        DynamicIsland {
            key: key.into(),
            name: name.into(),
            open,
            compact: None,
            panel: None,
            on_change: None,
        }
    }

    /// What the small pill shows at its two ends.
    pub fn compact(mut self, build: impl FnOnce(&Cx) -> (El<S>, El<S>) + 'a) -> Self {
        self.compact = Some(Box::new(build));
        self
    }

    /// What the grown panel shows.
    pub fn panel(mut self, build: impl FnOnce(&Cx) -> El<S> + 'a) -> Self {
        self.panel = Some(Box::new(build));
        self
    }

    /// Called with whether it is to be grown: a press changes it, Escape shuts it.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the pill.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let open = self.open && self.panel.is_some();
        let key = self.key.clone();
        let dark = (!t.scheme.is_dark()).then(|| {
            let mut dark = t.clone();
            let base = Theme::dark();
            (dark.colors, dark.scheme) = (base.colors, base.scheme);
            Rc::new(dark)
        });
        let under = |build: Panel<'_, S>| match &dark {
            Some(dark) => cx.themed(dark, build),
            None => build(cx),
        };
        let content = match self.panel.filter(|_| open) {
            Some(panel) => switch_in(
                format!("{key}:panel"),
                Travel::Zoom,
                t,
                col().w(290.0).pad(16.0).child(under(panel)),
            ),
            None => {
                let mut pill = row()
                    .w(190.0)
                    .h(34.0)
                    .align(Align::Center)
                    .pad_xy(12.0, 0.0);
                if let Some(compact) = self.compact {
                    pill = pill.child(under(Box::new(move |cx: &Cx| {
                        let (leading, trailing) = compact(cx);
                        row()
                            .w_full()
                            .align(Align::Center)
                            .child(leading)
                            .child(el().grow(1.0))
                            .child(trailing)
                    })));
                }
                switch_in(format!("{key}:pill"), Travel::Zoom, t, pill)
            }
        };
        let mut island = eased_width(eased_height(
            col()
                .key(self.key)
                .align(Align::Center)
                .shrink(0.0)
                .radius(if open { 30.0 } else { 17.0 })
                .clip()
                .fill(Color::BLACK)
                .border(1.0, Color::WHITE.with_alpha(0.14))
                .hover_border(Color::WHITE.with_alpha(if open { 0.14 } else { 0.4 })),
        ))
        .child(content)
        .label(self.name)
        .expanded(open)
        .role(if open { Role::Group } else { Role::Button });
        if let Some(f) = self.on_change {
            let by_key = f.clone();
            island = pressable(t, island, false)
                .on_press_with(move |s, a| f(s, a, !open))
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if open && ev.key == "Escape" {
                        by_key(s, a, false);
                        a.focus(key.clone());
                        return true;
                    }
                    false
                });
        }
        island
    }
}

// ---------------------------------------------------------------------------
// Apps
// ---------------------------------------------------------------------------

/// Where an arrow, Home or End goes from item `at` of `count` laid out in `columns`, or `None`
/// for another key or a step off the grid. A step down into a short last row lands on its end.
pub fn tile_step(at: usize, count: usize, columns: usize, key: &str, rtl: bool) -> Option<usize> {
    if at >= count {
        return None;
    }
    let columns = columns.max(1);
    let (back, forward) = if rtl {
        ("ArrowRight", "ArrowLeft")
    } else {
        ("ArrowLeft", "ArrowRight")
    };
    match key {
        k if k == back => at.checked_sub(1),
        k if k == forward => (at + 1 < count).then_some(at + 1),
        "ArrowUp" => at.checked_sub(columns),
        "ArrowDown" => {
            (at / columns < (count - 1) / columns).then(|| (at + columns).min(count - 1))
        }
        "Home" => Some(0),
        "End" => Some(count - 1),
        _ => None,
    }
}

/// One app of an [`AppGrid`].
#[derive(Clone, Debug)]
pub struct AppItem {
    id: String,
    name: String,
    icon: Icon,
    color: Option<Color>,
    badge: u32,
}

impl AppItem {
    /// An app named `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, glyph: impl Into<Icon>) -> Self {
        AppItem {
            id: id.into(),
            name: name.into(),
            icon: glyph.into(),
            color: None,
            badge: 0,
        }
    }

    /// The colour of its tile.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// How many things wait in it; 0 shows no badge.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = count;
        self
    }
}

/// The home screen of a phone: apps in a grid with a dock under them.
pub struct AppGrid<S> {
    key: Key,
    name: String,
    apps: Vec<AppItem>,
    dock: Vec<AppItem>,
    columns: usize,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> AppGrid<S> {
    /// A grid named `name` of `apps`, four to a row.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        apps: impl IntoIterator<Item = AppItem>,
    ) -> AppGrid<S> {
        AppGrid {
            key: key.into(),
            name: name.into(),
            apps: apps.into_iter().collect(),
            dock: Vec::new(),
            columns: 4,
            on_open: None,
        }
    }

    /// The apps of the dock, in one row without names.
    pub fn dock(mut self, apps: impl IntoIterator<Item = AppItem>) -> Self {
        self.dock = apps.into_iter().collect();
        self
    }

    /// How many to a row, from 1 to 8.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 8);
        self
    }

    /// Called with an app's id when it is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let columns = self.columns;
        let (in_grid, in_dock) = (self.apps.len(), self.dock.len());
        let keys: Rc<[String]> = self
            .apps
            .iter()
            .chain(&self.dock)
            .map(|a| format!("{}:{}", self.key, a.id))
            .collect();

        let tile = |i: usize, app: AppItem, named: bool| -> El<S> {
            let fill = app.color.unwrap_or(c.accent);
            let mut face = row()
                .size(56.0, 56.0)
                .radius(15.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .fill(fill)
                .child(
                    icon(app.icon)
                        .size(28.0)
                        // White, as icons are drawn, unless the tile is too pale for it.
                        .color(if fill.luminance() > 0.45 {
                            Color::BLACK
                        } else {
                            Color::WHITE
                        })
                        .el()
                        .a11y_hidden(true),
                );
            if app.badge > 0 {
                let count = if app.badge > 99 {
                    "99+".to_string()
                } else {
                    app.badge.to_string()
                };
                face = face.child(
                    row()
                        .key(format!("{}:badge:{count}", keys[i]))
                        .absolute()
                        .top(-6.0)
                        .end(-6.0)
                        .h(scaled(t, 19.0))
                        .min_w(scaled(t, 19.0))
                        .pad_xy(5.0, 0.0)
                        .radius(t.radii.pill)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .fill(solid_danger_fill(t))
                        .a11y_hidden(true)
                        .enter(Transition::fade(pop_spring()).scale(0.4))
                        .child(
                            rich([span(count).tabular_nums()])
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.semibold)
                                .color(ink_on_fill(solid_danger_fill(t))),
                        ),
                );
            }
            let mut item = col()
                .key(keys[i].clone())
                .align(Align::Center)
                .gap(5.0)
                .w(68.0)
                .radius(16.0)
                .child(face);
            if named {
                item = item.child(
                    text(app.name.clone())
                        .font_size(scaled(t, 11.0))
                        .color(c.text_strong)
                        .max_lines(1),
                );
            }
            item = pressable(t, item, false)
                .role(Role::Button)
                .label(app.name)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .press(t, Press::Compact);
            if app.badge > 0 {
                item = item.value_text(app.badge.to_string());
            }
            if let Some(open) = self.on_open.clone() {
                let id = app.id;
                item = item.on_press_with(move |s, a| open(s, a, id.clone()));
            }
            let keys = keys.clone();
            item.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let key = ev.key.as_str();
                let to = if i < in_grid {
                    tile_step(i, in_grid, columns, key, a.rtl()).or_else(|| {
                        (key == "ArrowDown" && in_dock > 0)
                            .then(|| in_grid + (i % columns).min(in_dock - 1))
                    })
                } else {
                    let at = i - in_grid;
                    tile_step(at, in_dock, in_dock, key, a.rtl())
                        .map(|to| in_grid + to)
                        .or_else(|| {
                            (key == "ArrowUp" && in_grid > 0).then(|| {
                                let row = (in_grid - 1) / columns * columns;
                                (row + at).min(in_grid - 1)
                            })
                        })
                };
                match to {
                    Some(to) => {
                        a.focus(keys[to].clone());
                        true
                    }
                    None => false,
                }
            })
        };

        let mut grid = col().w_full().gap(16.0);
        let mut apps = self.apps.into_iter().enumerate().peekable();
        while apps.peek().is_some() {
            let mut line = row().w_full().pad_xy(8.0, 0.0);
            for (i, app) in apps.by_ref().take(columns) {
                line = line.child(
                    col()
                        .w_frac(1.0 / columns as f32)
                        .align(Align::Center)
                        .child(tile(i, app, true)),
                );
            }
            grid = grid.child(line);
        }
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .h_full()
            .role(Role::Group)
            .label(self.name)
            .pad_edges(weft::Edges {
                top: 16.0,
                bottom: 6.0,
                ..Default::default()
            })
            .child(grid)
            .child(el().grow(1.0));
        if in_dock > 0 {
            let mut dock = row()
                .w_full()
                .justify(Justify::Center)
                .gap(8.0)
                .pad_xy(8.0, 12.0)
                .radius(28.0)
                .fill(c.raised.with_alpha(0.85))
                .border(1.0, c.line);
            for (at, app) in self.dock.into_iter().enumerate() {
                dock = dock.child(tile(in_grid + at, app, false));
            }
            root = root.child(col().w_full().pad_xy(10.0, 0.0).child(dock));
        }
        root
    }
}

// ---------------------------------------------------------------------------
// Control tiles
// ---------------------------------------------------------------------------

/// A switch of [`ControlTiles`].
#[derive(Clone, Debug)]
pub struct ControlToggle {
    id: String,
    name: String,
    icon: Icon,
    on: bool,
}

impl ControlToggle {
    /// A switch named `name`, on or off.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        glyph: impl Into<Icon>,
        on: bool,
    ) -> Self {
        ControlToggle {
            id: id.into(),
            name: name.into(),
            icon: glyph.into(),
            on,
        }
    }
}

/// An upright slider of [`ControlTiles`].
#[derive(Clone, Debug)]
pub struct ControlLevel {
    id: String,
    name: String,
    icon: Icon,
    value: f32,
}

impl ControlLevel {
    /// A slider named `name` at `value`, from 0 to 1.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        glyph: impl Into<Icon>,
        value: f32,
    ) -> Self {
        ControlLevel {
            id: id.into(),
            name: name.into(),
            icon: glyph.into(),
            value: if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    }
}

/// The quick controls of a phone: square switches beside upright sliders.
pub struct ControlTiles<S> {
    key: Key,
    name: String,
    toggles: Vec<ControlToggle>,
    levels: Vec<ControlLevel>,
    on_toggle: Option<Handler<S, (String, bool)>>,
    on_level: Option<Handler<S, (String, f32)>>,
}

/// The height of a slider of [`ControlTiles`]: two tiles and the gap between them.
const TRACK: f32 = 138.0;

impl<S: 'static> ControlTiles<S> {
    /// A panel named `name`.
    pub fn new(key: impl Into<Key>, name: impl Into<String>) -> ControlTiles<S> {
        ControlTiles {
            key: key.into(),
            name: name.into(),
            toggles: Vec::new(),
            levels: Vec::new(),
            on_toggle: None,
            on_level: None,
        }
    }

    /// Adds a switch.
    pub fn toggle(mut self, toggle: ControlToggle) -> Self {
        self.toggles.push(toggle);
        self
    }

    /// Adds a slider.
    pub fn level(mut self, level: ControlLevel) -> Self {
        self.levels.push(level);
        self
    }

    /// Called with a switch's id and what it is to be.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, (String, bool)) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called with a slider's id and its new value.
    pub fn on_level(mut self, f: impl Fn(&mut S, &mut Act, (String, f32)) + 'static) -> Self {
        self.on_level = Some(Rc::new(f));
        self
    }

    /// Builds the panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.clone();
        let mut panel = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.name)
            .gap(10.0)
            .pad(12.0)
            .radius(34.0)
            .align_self(Align::Start)
            .fill(c.sunken)
            .border(1.0, c.line);
        if !self.toggles.is_empty() {
            let mut squares = col().gap(10.0);
            let mut items = self.toggles.into_iter().peekable();
            while items.peek().is_some() {
                let mut line = row().gap(10.0);
                for item in items.by_ref().take(2) {
                    let (fill, ink) = if item.on {
                        (c.accent, c.on_accent)
                    } else {
                        (c.raised, c.text_strong)
                    };
                    let on = item.on;
                    let mut square = row()
                        .key(format!("{key}:{}", item.id))
                        .size(64.0, 64.0)
                        .radius(22.0)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .fill(fill)
                        .child(icon(item.icon).size(24.0).color(ink).el().a11y_hidden(true));
                    square = solid_states(pressable(t, square, false), fill, ink)
                        .role(Role::Switch)
                        .label(item.name)
                        .checked(on)
                        .press(t, Press::Compact);
                    if let Some(f) = self.on_toggle.clone() {
                        let id = item.id;
                        square = square.on_press_with(move |s, a| f(s, a, (id.clone(), !on)));
                    }
                    line = line.child(square);
                }
                squares = squares.child(line);
            }
            panel = panel.child(squares);
        }
        for level in self.levels {
            let value = level.value;
            let height = TRACK * value;
            let ink = if height > 34.0 {
                c.on_accent
            } else {
                c.text_strong
            };
            let mut track = el()
                .key(format!("{key}:{}", level.id))
                .size(64.0, TRACK)
                .radius(22.0)
                .clip()
                .fill(c.raised)
                .child(
                    el().absolute()
                        .left(0.0)
                        .bottom(0.0)
                        .size(64.0, height)
                        .fill(c.accent),
                )
                .child(
                    row()
                        .absolute()
                        .left(0.0)
                        .bottom(14.0)
                        .w(64.0)
                        .justify(Justify::Center)
                        .ignore_pointer()
                        .child(
                            icon(level.icon)
                                .size(22.0)
                                .color(ink)
                                .el()
                                .a11y_hidden(true),
                        ),
                );
            track = pressable(t, track, false)
                .cursor(Cursor::Grab)
                .role(Role::Slider)
                .label(level.name)
                .range(f64::from(value), 0.0, 1.0, 0.1)
                .value_text(format!("{}%", (value * 100.0).round() as u32));
            if let Some(f) = self.on_level.clone() {
                let (by_key, by_tool, by_drag) = (f.clone(), f.clone(), f);
                let (k_id, t_id, d_id) = (level.id.clone(), level.id.clone(), level.id);
                track = track
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                            return false;
                        }
                        let to: f32 = match ev.key.as_str() {
                            "ArrowUp" | "ArrowRight" => value + 0.1,
                            "ArrowDown" | "ArrowLeft" => value - 0.1,
                            "PageUp" => value + 0.25,
                            "PageDown" => value - 0.25,
                            "Home" => 0.0,
                            "End" => 1.0,
                            _ => return false,
                        };
                        by_key(s, a, (k_id.clone(), to.clamp(0.0, 1.0)));
                        true
                    })
                    .on_adjust_with(move |s, a, adjust| {
                        let to = match adjust {
                            Adjust::Increment => value + 0.1,
                            Adjust::Decrement => value - 0.1,
                            Adjust::Set(v) if v.is_finite() => v as f32,
                            Adjust::Set(_) => return,
                        };
                        by_tool(s, a, (t_id.clone(), to.clamp(0.0, 1.0)));
                    })
                    .on_drag_with(move |s, a, ev: DragEvent| {
                        if ev.size.h > 0.0 {
                            let to = (1.0 - ev.at.y / ev.size.h).clamp(0.0, 1.0);
                            by_drag(s, a, (d_id.clone(), to));
                        }
                    });
            }
            panel = panel.child(track);
        }
        panel
    }
}

/// The hover and held fills of a round or square key filled with `fill` and drawn on in `ink`:
/// a step of the fill toward its ink, which shows on a dark fill as on a light one.
pub(super) fn solid_states<S>(e: El<S>, fill: Color, ink: Color) -> El<S> {
    e.hover_fill(fill.mix(ink, 0.12))
        .pressed_fill(fill.mix(ink, 0.22))
}

/// The fill of a round or square key while it is held, over `base`.
pub(super) fn key_held(t: &Theme, base: Color) -> Color {
    if base.a < 1.0 {
        held(t)
    } else {
        held_surface(t, base)
    }
}
