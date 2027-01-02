//! Curated editorial, conversion, directory, and studio showcase blocks:
//! [`CtaBanner`], [`LogoCloud`], [`TestimonialGrid`],
//! [`ResourceDirectory`], [`SplitShowcase`], [`SlideDeckPreview`], and [`FooterBlock`] (with the
//! family row of sibling products and a co-brand bar).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Color, Cx, El, Family, Join, Justify, Key, Path, Point, Rect, Role,
    TextAlign, col, el, icon, path, row, text, wrap_row,
};

use crate::breakpoint::{is_under, row_or_col, row_or_wrap, scrolled_if};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::Card;
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::grid::Grid;
use crate::link::{Link, LinkUnderline, LinkVariant};
use crate::logo::{Logo, LogoSize};
use crate::look::{
    Action, Handler, hover, hover_selected, pressable, quick, selected_fill, tone_color, tone_ink,
    tone_tint,
};
use crate::persona::derive_initials;
use crate::segment_track::{Segment, SegmentTrack};
use crate::status_indicator::{StatusIndicator, StatusState};
use crate::tabs::{TabItem, Tabs};
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

// ---------------------------------------------------------------------------
// 1. CtaBanner (Split & Centered Conversion Blocks)
// ---------------------------------------------------------------------------

/// Layout variant for [`CtaBanner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CtaLayout {
    /// Headline & checklist on the left, CTA actions or waitlist signup on the right.
    #[default]
    Split,
    /// Centered high-contrast card CTA with eyebrow badge and dual actions.
    Centered,
}

/// The words a [`CtaBanner`] says besides its pitch, which the app gives (the kit has none of
/// its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CtaBannerLabels {
    /// The banner's name for tools ("Call to action").
    pub name: String,
    /// The waitlist field's name ("Work email").
    pub email: String,
    /// The waitlist field's placeholder ("work@studio.dev").
    pub email_hint: String,
}

/// High-converting Call-to-Action section
/// supporting split or centered layouts, trust checkmarks, optional email waitlist input,
/// and primary/secondary CTAs.
pub struct CtaBanner<S> {
    key: Key,
    labels: CtaBannerLabels,
    layout: CtaLayout,
    eyebrow: String,
    title: String,
    subtitle: String,
    bullets: Vec<String>,
    primary_cta: String,
    secondary_cta: Option<String>,
    email_draft: Option<String>,
    on_email: Option<Handler<S, String>>,
    on_primary: Option<Action<S>>,
    on_secondary: Option<Action<S>>,
}

impl<S: 'static> CtaBanner<S> {
    /// Creates a conversion CTA banner saying `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: CtaBannerLabels,
        eyebrow: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        primary_cta: impl Into<String>,
    ) -> CtaBanner<S> {
        CtaBanner {
            key: key.into(),
            labels,
            layout: CtaLayout::Split,
            eyebrow: eyebrow.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            bullets: Vec::new(),
            primary_cta: primary_cta.into(),
            secondary_cta: None,
            email_draft: None,
            on_email: None,
            on_primary: None,
            on_secondary: None,
        }
    }

    /// Switches between [`CtaLayout::Split`] and [`CtaLayout::Centered`].
    pub fn layout(mut self, layout: CtaLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Adds compact trust bullets beneath the subtitle.
    pub fn bullets(mut self, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.bullets = items.into_iter().map(Into::into).collect();
        self
    }

    /// Adds a secondary outline CTA next to the primary action.
    pub fn secondary_cta(mut self, label: impl Into<String>) -> Self {
        self.secondary_cta = Some(label.into());
        self
    }

    /// Embeds an inline email waitlist input paired with the primary CTA button.
    pub fn email_input(mut self, draft: impl Into<String>) -> Self {
        self.email_draft = Some(draft.into());
        self
    }

    /// Called when typing into the embedded waitlist email field.
    pub fn on_email(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_email = Some(Rc::new(f));
        self
    }

    /// Called when the primary CTA is pressed.
    pub fn on_primary(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_primary = Some(Rc::new(f));
        self
    }

    /// Called when the secondary CTA is pressed.
    pub fn on_secondary(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_secondary = Some(Rc::new(f));
        self
    }

    /// Builds the CTA banner element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let l = self.labels;

        let badge = Tag::new(self.eyebrow).tone(Tone::Accent).build(cx);
        // The pitch, a field and a button stand side by side: more than a phone needs.
        let narrow = is_under(cx, 620.0);
        // What goes on to a second line there is centred as the words over it are.
        let lines = if narrow && !matches!(self.layout, CtaLayout::Split) {
            Justify::Center
        } else {
            Justify::Start
        };

        let mut pri = Button::new(format!("{}:pri", self.key), self.primary_cta)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Medium);
        if let Some(cb) = self.on_primary {
            pri = pri.on_press(move |s, a| cb(s, a));
        }

        let mut actions = row_or_wrap(narrow)
            .align(Align::Center)
            .justify(lines)
            .gap(8.0)
            .child(pri.build(cx));

        if let Some(sec_lbl) = self.secondary_cta {
            let mut sec = Button::new(format!("{}:sec", self.key), sec_lbl)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Medium);
            if let Some(cb) = self.on_secondary {
                sec = sec.on_press(move |s, a| cb(s, a));
            }
            actions = actions.child(sec.build(cx));
        }

        let action_block: El<S> = if let Some(draft) = self.email_draft {
            let mut f = TextInput::new(format!("{}:email", self.key), l.email, draft)
                .placeholder(l.email_hint)
                .leading_icon(Builtin::Mail);
            if let Some(cb) = self.on_email {
                f = f.on_change(move |s, a, v| cb(s, a, v));
            }
            let input_shell = f.build(cx);
            if narrow {
                col()
                    .w_full()
                    .gap(8.0)
                    .child(input_shell.w_full())
                    .child(actions)
            } else {
                row()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(input_shell.w(220.0))
                    .child(actions)
            }
        } else {
            actions
        };

        let mut bullet_row = wrap_row().gap(10.0).justify(lines);
        for b in self.bullets {
            bullet_row = bullet_row.child(
                row()
                    .align(Align::Center)
                    .gap(4.0)
                    .child(icon(Builtin::Check).size(11.0).color(c.success).into())
                    .child(text(b).font_size(t.text.xs.size).color(c.text_muted)),
            );
        }

        match self.layout {
            CtaLayout::Split => card_frame(
                t,
                CardStyle::Raised,
                row_or_col(narrow)
                    .key(self.key)
                    .role(Role::Region)
                    .label(l.name)
                    .w_full()
                    .pad(18.0)
                    .gap(16.0)
                    .align(if narrow { Align::Start } else { Align::Center })
                    .child(
                        if narrow {
                            col().w_full()
                        } else {
                            col().w(0.0).grow(1.0)
                        }
                        .align(Align::Start)
                        .gap(6.0)
                        // A Tag centres itself on the cross axis; the split pitch reads from the start.
                        .child(badge.align_self(Align::Start))
                        .child(
                            text(self.title)
                                .font_size(t.text.lg.size)
                                .weight(t.text.weight.bold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(self.subtitle)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        )
                        .child(bullet_row),
                    )
                    .child(action_block),
            ),
            CtaLayout::Centered => card_frame(
                t,
                CardStyle::Raised,
                col()
                    .key(self.key)
                    .role(Role::Region)
                    .label(l.name)
                    .w_full()
                    .pad(22.0)
                    .gap(10.0)
                    .align(Align::Center)
                    .child(badge)
                    .child(
                        text(self.title)
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.bold)
                            .text_align(TextAlign::Center)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.subtitle)
                            .max_w(480.0)
                            .font_size(t.text.xs.size)
                            .text_align(TextAlign::Center)
                            .color(c.text_muted),
                    )
                    .child(action_block)
                    .child(bullet_row),
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// 2. LogoCloud (Social Proof Brand Strip)
// ---------------------------------------------------------------------------

/// Partner / customer social-proof logo strip.
pub struct LogoCloud {
    key: Key,
    caption: String,
    brands: Vec<(Builtin, String)>,
}

impl LogoCloud {
    /// Creates a logo cloud strip with `caption` and `(icon, name)` brand pairs.
    pub fn new(
        key: impl Into<Key>,
        caption: impl Into<String>,
        brands: impl IntoIterator<Item = (Builtin, impl Into<String>)>,
    ) -> LogoCloud {
        LogoCloud {
            key: key.into(),
            caption: caption.into(),
            brands: brands.into_iter().map(|(g, s)| (g, s.into())).collect(),
        }
    }

    /// Builds the logo cloud element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut strip = row().w_full().gap(8.0);
        for (glyph, name) in self.brands {
            strip = strip.child(card_frame(
                t,
                CardStyle::Sunken,
                row()
                    .w(0.0)
                    .grow(1.0)
                    .h(38.0)
                    .gap(7.0)
                    .center()
                    .child(icon(glyph).size(14.0).color(c.text_muted).into())
                    .child(
                        text(name)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_body),
                    ),
            ));
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label(self.caption.clone())
                .w_full()
                .pad(14.0)
                .gap(10.0)
                .align(Align::Center)
                .child(
                    text(self.caption)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(strip),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. TestimonialGrid (Social Proof Cards)
// ---------------------------------------------------------------------------

/// One quote card inside a [`TestimonialGrid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Testimonial {
    /// Quote body.
    pub quote: String,
    /// Reviewer display name.
    pub author: String,
    /// Role / company subtitle.
    pub role: String,
    /// Rating out of 5 (`1..=5`).
    pub stars: u8,
    /// Avatar accent tone.
    pub tone: Tone,
}

impl Testimonial {
    /// Creates a testimonial entry.
    pub fn new(
        quote: impl Into<String>,
        author: impl Into<String>,
        role: impl Into<String>,
        stars: u8,
        tone: Tone,
    ) -> Testimonial {
        Testimonial {
            quote: quote.into(),
            author: author.into(),
            role: role.into(),
            stars: stars.clamp(1, 5),
            tone,
        }
    }
}

/// Multi-column customer testimonials section with
/// star ratings, quote cards, initials avatars, and aggregate rating summary.
pub struct TestimonialGrid {
    key: Key,
    summary: String,
    items: Vec<Testimonial>,
}

impl TestimonialGrid {
    /// Creates a testimonial grid with aggregate `summary` (e.g. `"4.9 / 5 · 240+ teams"`).
    pub fn new(
        key: impl Into<Key>,
        summary: impl Into<String>,
        items: impl IntoIterator<Item = Testimonial>,
    ) -> TestimonialGrid {
        TestimonialGrid {
            key: key.into(),
            summary: summary.into(),
            items: items.into_iter().collect(),
        }
    }

    /// Builds the testimonial grid element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut cards = row().w_full().gap(10.0);
        let star_view = Rect::new(0.0, 0.0, 24.0, 24.0);
        for item in self.items {
            let mut stars_row = row().align(Align::Center).gap(2.0);
            for _ in 0..item.stars {
                stars_row = stars_row.child(
                    path(crate::showcase::star_path())
                        .view_box(star_view)
                        .size(13.0, 13.0)
                        .path_fill(c.warning)
                        .path_stroke(c.warning, 1.0)
                        .stroke_join(Join::Round),
                );
            }
            cards = cards.child(card_frame(
                t,
                CardStyle::Sunken,
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(14.0)
                    .gap(10.0)
                    .child(stars_row)
                    .child(
                        text(format!("\"{}\"", item.quote))
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .grow(1.0),
                    )
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                row()
                                    .size(26.0, 26.0)
                                    .shrink(0.0)
                                    .center()
                                    .radius(t.radii.pill)
                                    .fill(tone_tint(t, item.tone))
                                    .child(
                                        text(derive_initials(&item.author))
                                            .font_size(t.text.xs.size)
                                            .weight(t.text.weight.bold)
                                            .color(tone_ink(t, item.tone)),
                                    ),
                            )
                            .child(
                                col()
                                    .gap(1.0)
                                    .child(
                                        text(item.author)
                                            .font_size(t.text.xs.size)
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(
                                        text(item.role)
                                            .font_size(t.text.xs.size)
                                            .color(c.text_muted),
                                    ),
                            ),
                    ),
            ));
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Testimonials")
                .w_full()
                .pad(14.0)
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .child(
                            text("Loved by product & systems teams")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(
                            text(self.summary)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                )
                .child(cards),
        )
    }
}

// ---------------------------------------------------------------------------
// 4. ResourceDirectory (Curated Resource Grid)
// ---------------------------------------------------------------------------

/// One curated entry inside a [`ResourceDirectory`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryItem {
    /// Unique identifier.
    pub id: String,
    /// Resource title (e.g. `"Vector Icons 1.5px"`).
    pub title: String,
    /// Category tag used for filtering (e.g. `"Icons"`, `"Motion"`, `"Templates"`).
    pub category: String,
    /// Short one-line summary.
    pub summary: String,
    /// Leading vector icon.
    pub glyph: Builtin,
    /// Accent tone for the visual preview header.
    pub tone: Tone,
    /// Whether the user has bookmarked this resource.
    pub saved: bool,
}

impl DirectoryItem {
    /// Creates a directory resource entry.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        category: impl Into<String>,
        summary: impl Into<String>,
        glyph: Builtin,
        tone: Tone,
    ) -> DirectoryItem {
        DirectoryItem {
            id: id.into(),
            title: title.into(),
            category: category.into(),
            summary: summary.into(),
            glyph,
            tone,
            saved: false,
        }
    }

    /// Marks the item as bookmarked.
    pub fn saved(mut self, on: bool) -> Self {
        self.saved = on;
        self
    }
}

/// Filters directory items by category (`"All"` returns every entry).
pub fn filter_directory<'a>(items: &'a [DirectoryItem], category: &str) -> Vec<&'a DirectoryItem> {
    if category == "All" || category.is_empty() {
        items.iter().collect()
    } else {
        items
            .iter()
            .filter(|it| it.category.eq_ignore_ascii_case(category))
            .collect()
    }
}

/// Curated bookmark & template directory grid with category filter chips, live count badge,
/// and interactive bookmark toggles.
pub struct ResourceDirectory<S> {
    key: Key,
    categories: Vec<String>,
    active_category: String,
    items: Vec<DirectoryItem>,
    on_category: Option<Handler<S, String>>,
    on_toggle_save: Option<Handler<S, String>>,
}

impl<S: 'static> ResourceDirectory<S> {
    /// Creates a filterable resource directory.
    pub fn new(
        key: impl Into<Key>,
        categories: impl IntoIterator<Item = impl Into<String>>,
        active_category: impl Into<String>,
        items: impl IntoIterator<Item = DirectoryItem>,
    ) -> ResourceDirectory<S> {
        ResourceDirectory {
            key: key.into(),
            categories: categories.into_iter().map(Into::into).collect(),
            active_category: active_category.into(),
            items: items.into_iter().collect(),
            on_category: None,
            on_toggle_save: None,
        }
    }

    /// Called when a category filter pill is selected.
    pub fn on_category(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_category = Some(Rc::new(f));
        self
    }

    /// Called when bookmarking / unbookmarking an item id.
    pub fn on_toggle_save(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_save = Some(Rc::new(f));
        self
    }

    /// Builds the resource directory element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let visible = filter_directory(&self.items, &self.active_category);

        let mut track = SegmentTrack::new(format!("{}:cats", self.key), "Category")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(
                self.categories
                    .iter()
                    .position(|cat| cat == &self.active_category),
            );
        for cat in &self.categories {
            track = track.segment(Segment::new(cat.clone()));
        }
        let tabs = track.build_with(cx, |i, cell| {
            let cat = &self.categories[i];
            let mut cell = cell
                .key(format!("{}:cat:{cat}", self.key))
                .role(Role::Tab)
                .label(cat.clone())
                .selected(cat == &self.active_category)
                .focusable();
            if let Some(cb) = &self.on_category {
                let f = Rc::clone(cb);
                let cat_s = cat.clone();
                cell = cell.on_press_with(move |s, a| f(s, a, cat_s.clone()));
            }
            cell
        });
        // Three cards on a line need more than a phone does.
        let narrow = is_under(cx, 580.0);
        let bar = if narrow {
            col()
                .w_full()
                .align(Align::Start)
                .gap(8.0)
                .child(scrolled_if(
                    narrow,
                    format!("{}:cats-strip", self.key),
                    tabs,
                ))
        } else {
            row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .child(tabs)
                .child(el().grow(1.0))
        };
        let bar = bar.child(
            text(format!("{} curated", visible.len()))
                .tabular_nums()
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        );

        let mut grid = col().w_full().gap(8.0);
        let per_line = if narrow { 1 } else { 3 };
        for chunk in visible.chunks(per_line) {
            let mut r = row().w_full().gap(8.0);
            for item in chunk {
                let mut save_btn = IconButton::new(
                    format!("{}:save:{}", self.key, item.id),
                    if item.saved {
                        "Remove bookmark"
                    } else {
                        "Save bookmark"
                    },
                    Builtin::Pin,
                )
                .size(ButtonSize::XSmall)
                .tone(Tone::Neutral)
                .selected(item.saved);
                if let Some(cb) = &self.on_toggle_save {
                    let f = Rc::clone(cb);
                    let id = item.id.clone();
                    save_btn = save_btn.on_press(move |s, a| f(s, a, id.clone()));
                }

                r = r.child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .pad(12.0)
                        .gap(8.0)
                        .fill(c.sunken)
                        .border(1.0, c.line)
                        .hover_border(c.line_strong)
                        .radius(t.radii.medium)
                        .animate(quick(t))
                        .child(
                            row()
                                .w_full()
                                .align(Align::Center)
                                .gap(8.0)
                                .child(
                                    row()
                                        .size(26.0, 26.0)
                                        .shrink(0.0)
                                        .center()
                                        .radius(t.radii.small)
                                        .fill(tone_tint(t, item.tone))
                                        .child(
                                            icon(item.glyph)
                                                .size(13.0)
                                                .color(tone_ink(t, item.tone))
                                                .into(),
                                        ),
                                )
                                .child(
                                    text(item.category.clone())
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.semibold)
                                        .color(tone_ink(t, item.tone))
                                        .grow(1.0),
                                )
                                .child(save_btn.build(cx)),
                        )
                        .child(
                            text(item.title.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(item.summary.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            }
            for _ in chunk.len()..per_line {
                r = r.child(el().w(0.0).grow(1.0));
            }
            grid = grid.child(r);
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Resource directory")
                .w_full()
                .pad(14.0)
                .gap(12.0)
                .child(bar)
                .child(grid),
        )
    }
}

// ---------------------------------------------------------------------------
// 6. SplitShowcase (Interactive Feature Tour)
// ---------------------------------------------------------------------------

/// One interactive step in a [`SplitShowcase`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowcaseStep {
    /// Step title.
    pub title: String,
    /// Short explanation shown when exploring this step.
    pub detail: String,
    /// Preview window title shown on the right-hand device mockup.
    pub preview_title: String,
    /// Preview metric or highlight shown inside the live mockup stage.
    pub preview_badge: String,
    /// Accent tone for this step's mockup stage.
    pub tone: Tone,
    /// Facts under the preview, each a name and its value.
    pub metrics: Vec<(String, String)>,
}

impl ShowcaseStep {
    /// Creates a split-showcase feature step.
    pub fn new(
        title: impl Into<String>,
        detail: impl Into<String>,
        preview_title: impl Into<String>,
        preview_badge: impl Into<String>,
        tone: Tone,
    ) -> ShowcaseStep {
        ShowcaseStep {
            title: title.into(),
            detail: detail.into(),
            preview_title: preview_title.into(),
            preview_badge: preview_badge.into(),
            tone,
            metrics: Vec::new(),
        }
    }

    /// Adds a fact under the preview ("Cadence", "120 Hz").
    pub fn metric(mut self, name: impl Into<String>, value: impl Into<String>) -> ShowcaseStep {
        self.metrics.push((name.into(), value.into()));
        self
    }
}

/// Interactive split-screen feature tour: selectable feature steps on the left drive a framed desktop device preview
/// on the right.
pub struct SplitShowcase<S> {
    key: Key,
    steps: Vec<ShowcaseStep>,
    active: usize,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> SplitShowcase<S> {
    /// Creates a split feature showcase with `steps` and `active` index.
    pub fn new(
        key: impl Into<Key>,
        steps: impl IntoIterator<Item = ShowcaseStep>,
        active: usize,
    ) -> SplitShowcase<S> {
        let steps: Vec<_> = steps.into_iter().collect();
        let active = if steps.is_empty() {
            0
        } else {
            active.min(steps.len() - 1)
        };
        SplitShowcase {
            key: key.into(),
            steps,
            active,
            on_select: None,
        }
    }

    /// Called when the user selects a feature step.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the split showcase element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut left = col().w(0.0).grow(1.0).gap(6.0);
        for (i, st) in self.steps.iter().enumerate() {
            let active = i == self.active;
            let mut card = row()
                .key(format!("{}:step:{i}", self.key))
                .role(Role::Tab)
                .label(st.title.clone())
                .selected(active)
                .w_full()
                .pad(10.0)
                .gap(10.0)
                .align(Align::Start)
                .radius(t.radii.medium)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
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
                    row()
                        .size(22.0, 22.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.pill)
                        .fill(if active {
                            tone_color(t, st.tone)
                        } else {
                            c.sunken
                        })
                        .child(
                            text(format!("{}", i + 1))
                                .tabular_nums()
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.bold)
                                .color(if active { c.on_accent } else { c.text_muted }),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(st.title.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(st.detail.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                card = card.on_press_with(move |s, a| f(s, a, i));
            }
            left = left.child(pressable(t, card, false));
        }

        let cur = self.steps.get(self.active);
        let (p_title, p_badge, p_tone, p_step_title) = cur
            .map(|s| {
                (
                    s.preview_title.clone(),
                    s.preview_badge.clone(),
                    s.tone,
                    s.title.clone(),
                )
            })
            .unwrap_or_else(|| {
                (
                    "Preview".into(),
                    "Ready".into(),
                    Tone::Accent,
                    "Overview".into(),
                )
            });

        // Clean frameless native token & vector UI preview (zero fake window chrome or blank boxes)
        let accent_col = tone_color(t, p_tone);
        let mut spark = Path::new();
        let samples: &[f32] = match self.active % 3 {
            0 => &[0.42, 0.56, 0.52, 0.68, 0.74, 0.88, 0.94],
            1 => &[0.22, 0.86, 0.78, 0.95, 0.92, 0.97, 0.96],
            _ => &[0.34, 0.48, 0.64, 0.72, 0.81, 0.89, 0.96],
        };
        let (sw, sh) = (212.0_f32, 34.0_f32);
        for (idx, &v) in samples.iter().enumerate() {
            let x = 4.0 + (idx as f32 / (samples.len() - 1) as f32) * (sw - 8.0);
            let y = sh - 4.0 - v * (sh - 8.0);
            if idx == 0 {
                spark.move_to(Point::new(x, y));
            } else {
                spark.line_to(Point::new(x, y));
            }
        }
        let metrics = cur.map(|s| s.metrics.clone()).unwrap_or_default();

        let preview = card_frame(
            t,
            CardStyle::Sunken,
            col()
                .w(0.0)
                .grow(1.25)
                .pad(14.0)
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(icon(Builtin::Blocks).size(14.0).color(accent_col).into())
                        .child(
                            text(p_title)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(
                            Tag::new(p_badge)
                                .tone(p_tone)
                                .size(TagSize::Medium)
                                .build(cx),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .pad(10.0)
                        .gap(6.0)
                        .fill(c.raised)
                        .border(1.0, c.line)
                        .radius(t.radii.small)
                        .child(
                            row()
                                .w_full()
                                .align(Align::Center)
                                .child(
                                    text(p_step_title)
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong)
                                        .grow(1.0),
                                )
                                .child(
                                    row()
                                        .gap(4.0)
                                        .align(Align::Center)
                                        .child(
                                            el().size(11.0, 11.0)
                                                .radius(t.radii.small)
                                                .fill(c.accent),
                                        )
                                        .child(
                                            el().size(11.0, 11.0)
                                                .radius(t.radii.small)
                                                .fill(c.success),
                                        )
                                        .child(
                                            el().size(11.0, 11.0)
                                                .radius(t.radii.small)
                                                .fill(c.warning),
                                        ),
                                ),
                        )
                        .child(
                            path(spark)
                                .view_box(Rect::new(0.0, 0.0, sw, sh))
                                .w_full()
                                .h(sh)
                                .path_stroke(accent_col, 2.0)
                                .stroke_cap(Cap::Round)
                                .stroke_join(Join::Round),
                        ),
                )
                .children((!metrics.is_empty()).then(|| {
                    row()
                        .w_full()
                        .gap(8.0)
                        .children(metrics.into_iter().map(|(k, v)| {
                            col()
                                .w(0.0)
                                .grow(1.0)
                                .pad_xy(10.0, 8.0)
                                .gap(2.0)
                                .fill(c.raised)
                                .border(1.0, c.line)
                                .radius(t.radii.small)
                                .child(text(k).font_size(t.text.xs.size).color(c.text_muted))
                                .child(
                                    text(v)
                                        .tabular_nums()
                                        .font_size(t.text.sm.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong),
                                )
                        }))
                })),
        );

        card_frame(
            t,
            CardStyle::Raised,
            row()
                .key(self.key)
                .role(Role::Region)
                .label("Split feature showcase")
                .w_full()
                .pad(14.0)
                .gap(14.0)
                .align(Align::Center)
                .child(left)
                .child(preview),
        )
    }
}

// ---------------------------------------------------------------------------
// 7. SlideDeckPreview (Studio Slide Deck)
// ---------------------------------------------------------------------------

/// One slide inside a [`SlideDeckPreview`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckSlide {
    /// Slide headline.
    pub title: String,
    /// Subtitle / deck note.
    pub subtitle: String,
    /// Accent tone for the slide badge.
    pub tone: Tone,
}

impl DeckSlide {
    /// Creates a slide entry.
    pub fn new(title: impl Into<String>, subtitle: impl Into<String>, tone: Tone) -> DeckSlide {
        DeckSlide {
            title: title.into(),
            subtitle: subtitle.into(),
            tone,
        }
    }
}

/// Interactive slide deck & storyboard studio with
/// thumbnail selector rail, 16:9 presentation stage, and previous/next controls.
pub struct SlideDeckPreview<S> {
    key: Key,
    slides: Vec<DeckSlide>,
    active: usize,
    note: String,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> SlideDeckPreview<S> {
    /// Creates a slide deck preview studio.
    pub fn new(
        key: impl Into<Key>,
        slides: impl IntoIterator<Item = DeckSlide>,
        active: usize,
    ) -> SlideDeckPreview<S> {
        let slides: Vec<_> = slides.into_iter().collect();
        let active = if slides.is_empty() {
            0
        } else {
            active.min(slides.len() - 1)
        };
        SlideDeckPreview {
            key: key.into(),
            slides,
            active,
            note: String::new(),
            on_select: None,
        }
    }

    /// A line on the deck under the stage (its format, when it was saved).
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = words.into();
        self
    }

    /// Called when selecting a slide index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the slide deck preview element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let total = self.slides.len().max(1);
        let cur = self.slides.get(self.active);

        let mut thumbs = Tabs::new(
            format!("{}:s", self.key),
            "Slides",
            self.slides.iter().enumerate().map(|(i, sl)| {
                TabItem::new(format!("{:02}  {}", i + 1, sl.title)).id(i.to_string())
            }),
        )
        .pill()
        .vertical(true)
        .selected(self.active);
        if let Some(cb) = &self.on_select {
            let f = Rc::clone(cb);
            thumbs = thumbs.on_select(move |s, a, i| f(s, a, i));
        }
        let thumbs = thumbs
            .build(cx)
            .w(184.0)
            .shrink(0.0)
            .align_self(Align::Start);

        let (s_title, s_sub, s_tone) = cur
            .map(|s| (s.title.clone(), s.subtitle.clone(), s.tone))
            .unwrap_or_else(|| ("Slide".into(), String::new(), Tone::Accent));

        let nav_btn = |k: String, lbl: &str, glyph: Builtin, target: usize| {
            let mut b = IconButton::new(k, lbl, glyph)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::XSmall);
            if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                b = b.on_press(move |s, a| f(s, a, target));
            }
            b.build(cx)
        };

        let prev_i = self.active.saturating_sub(1);
        let next_i = (self.active + 1).min(total - 1);

        let stage = col()
            .w(0.0)
            .grow(1.0)
            .gap(8.0)
            .child(card_frame(
                t,
                CardStyle::Sunken,
                col()
                    .w_full()
                    .h(148.0)
                    .center()
                    .pad(18.0)
                    .gap(8.0)
                    .child(
                        Tag::new(format!("Slide {:02} / {:02}", self.active + 1, total))
                            .tone(s_tone)
                            .build(cx),
                    )
                    .child(
                        text(s_title)
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.bold)
                            .text_align(TextAlign::Center)
                            .color(c.text_strong),
                    )
                    .child(
                        text(s_sub)
                            .font_size(t.text.xs.size)
                            .text_align(TextAlign::Center)
                            .color(c.text_muted),
                    ),
            ))
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        text(self.note)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .grow(1.0),
                    )
                    .child(nav_btn(
                        format!("{}:prev", self.key),
                        "Previous slide",
                        Builtin::ChevronLeft,
                        prev_i,
                    ))
                    .child(nav_btn(
                        format!("{}:next", self.key),
                        "Next slide",
                        Builtin::ChevronRight,
                        next_i,
                    )),
            );

        card_frame(
            t,
            CardStyle::Raised,
            row()
                .key(self.key)
                .role(Role::Region)
                .label("Slide deck preview")
                .w_full()
                .pad(14.0)
                .gap(12.0)
                .align(Align::Start)
                .child(thumbs)
                .child(stage),
        )
    }
}

// ---------------------------------------------------------------------------
// 8. FooterBlock (Multi-Column Product Footer)
// ---------------------------------------------------------------------------

/// One link group column inside a [`FooterBlock`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FooterColumn {
    /// Column heading (e.g. `"Product"`).
    pub heading: String,
    /// Link labels.
    pub links: Vec<String>,
}

impl FooterColumn {
    /// Creates a footer link column.
    pub fn new(
        heading: impl Into<String>,
        links: impl IntoIterator<Item = impl Into<String>>,
    ) -> FooterColumn {
        FooterColumn {
            heading: heading.into(),
            links: links.into_iter().map(Into::into).collect(),
        }
    }
}

/// A sibling product in the family row of a [`FooterBlock`]: its mark, its name and a line of a
/// few words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyProduct {
    /// What the app knows the product by (told to [`FooterBlock::on_product`]).
    pub id: String,
    /// The product's name.
    pub name: String,
    /// What it is, in four to six words.
    pub line: String,
    /// Its mark.
    pub icon: Builtin,
}

impl FamilyProduct {
    /// A sibling product.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        line: impl Into<String>,
        icon: Builtin,
    ) -> FamilyProduct {
        FamilyProduct {
            id: id.into(),
            name: name.into(),
            line: line.into(),
            icon,
        }
    }
}

/// The products of a family a footer shows: all of them but the one it is on.
pub fn family_siblings<'a>(
    products: &'a [FamilyProduct],
    current: Option<&str>,
) -> Vec<&'a FamilyProduct> {
    products
        .iter()
        .filter(|p| Some(p.id.as_str()) != current)
        .collect()
}

/// The bar at the foot of a family footer: "A product by" and the parent's mark, the legal line,
/// and what else the app puts there (a language switch, a theme switch, social links).
struct CoBrand<S> {
    words: String,
    parent: String,
    icon: Option<Builtin>,
    legal: String,
    extras: Vec<El<S>>,
}

/// Complete multi-column product footer
/// with brand column and structured link groups, and at its foot the app's legal line
/// ([`FooterBlock::legal`]) and [`StatusIndicator`] ([`FooterBlock::status`]).
///
/// For a family of products it adds the family row ([`FooterBlock::family`]): a tile for each
/// sibling product (the product the footer is on is left out, [`FooterBlock::current`]), and
/// the co-brand bar ([`FooterBlock::co_brand`]) in place of those two. Both sit on neutral
/// surfaces so the products read as one family.
pub struct FooterBlock<S> {
    key: Key,
    brand: String,
    tagline: String,
    columns: Vec<FooterColumn>,
    on_link: Option<Handler<S, String>>,
    family: Option<(String, Vec<FamilyProduct>)>,
    current: Option<String>,
    on_product: Option<Handler<S, String>>,
    co_brand: Option<CoBrand<S>>,
    legal: Option<String>,
    status: Option<(StatusState, String)>,
}

impl<S: 'static> FooterBlock<S> {
    /// Creates a multi-column footer block.
    pub fn new(
        key: impl Into<Key>,
        brand: impl Into<String>,
        tagline: impl Into<String>,
        columns: impl IntoIterator<Item = FooterColumn>,
    ) -> FooterBlock<S> {
        FooterBlock {
            key: key.into(),
            brand: brand.into(),
            tagline: tagline.into(),
            columns: columns.into_iter().collect(),
            on_link: None,
            family: None,
            current: None,
            on_product: None,
            co_brand: None,
            legal: None,
            status: None,
        }
    }

    /// The legal line at the foot: the year, the legal entity, the licence.
    pub fn legal(mut self, words: impl Into<String>) -> Self {
        self.legal = Some(words.into());
        self
    }

    /// The state of the service and its words, at the end of the foot.
    pub fn status(mut self, state: StatusState, words: impl Into<String>) -> Self {
        self.status = Some((state, words.into()));
        self
    }

    /// Called with the label of any clicked footer link.
    pub fn on_link(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// Adds the family row headed `heading` ("More from Halden") with a tile for each of
    /// `products`.
    pub fn family(
        mut self,
        heading: impl Into<String>,
        products: impl IntoIterator<Item = FamilyProduct>,
    ) -> Self {
        self.family = Some((heading.into(), products.into_iter().collect()));
        self
    }

    /// The id of the product the footer is on, left out of the family row.
    pub fn current(mut self, id: impl Into<String>) -> Self {
        self.current = Some(id.into());
        self
    }

    /// Called with the id of a sibling product whose tile is pressed.
    pub fn on_product(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_product = Some(Rc::new(f));
        self
    }

    /// Puts the co-brand bar at the foot: `words` ("A product by") and the `parent`'s name and
    /// mark, then `legal` (the year and the legal entity).
    pub fn co_brand(
        mut self,
        words: impl Into<String>,
        parent: impl Into<String>,
        legal: impl Into<String>,
    ) -> Self {
        self.co_brand = Some(CoBrand {
            words: words.into(),
            parent: parent.into(),
            icon: None,
            legal: legal.into(),
            extras: Vec::new(),
        });
        self
    }

    /// The parent's mark in the co-brand bar.
    pub fn co_brand_icon(mut self, glyph: Builtin) -> Self {
        if let Some(cb) = &mut self.co_brand {
            cb.icon = Some(glyph);
        }
        self
    }

    /// Appends something to the end of the co-brand bar (a language or theme switch, social
    /// links).
    pub fn co_brand_extra(mut self, extra: El<S>) -> Self {
        if let Some(cb) = &mut self.co_brand {
            cb.extras.push(extra);
        }
        self
    }

    /// Builds the footer block element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        // Where the columns no longer fit side by side they wrap: a word is never cut.
        let mut top = wrap_row()
            .w_full()
            .align(Align::Start)
            .gap(t.spacing.s4)
            .child(
                col()
                    .w(crate::look::scaled(t, 180.0))
                    .grow(1.4)
                    .gap(t.spacing.s2)
                    .child(
                        text(self.brand)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.bold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.tagline)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );

        for col_spec in self.columns {
            let mut g = col()
                .w(crate::look::scaled(t, 104.0))
                .grow(1.0)
                .gap(t.spacing.s1)
                .child(
                    // In by the room a link keeps for its ring, so it starts over their words.
                    text(col_spec.heading)
                        .pad_start(2.0)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            for link_lbl in col_spec.links {
                let mut lnk = Link::new(format!("{}:l:{link_lbl}", self.key), link_lbl.clone())
                    .variant(LinkVariant::Muted)
                    .underline(LinkUnderline::Hover)
                    .size(TypeSize::Xs);
                if let Some(cb) = &self.on_link {
                    let f = Rc::clone(cb);
                    let lbl = link_lbl;
                    lnk = lnk.on_press(move |s, a| f(s, a, lbl.clone()));
                }
                g = g.child(lnk.build(cx));
            }
            top = top.child(g);
        }

        let k = self.key.as_str().to_owned();
        let bottom = match self.co_brand {
            Some(cb) => {
                let mut parent = Logo::new(format!("{k}:parent"), cb.parent).size(LogoSize::Xs);
                if let Some(glyph) = cb.icon {
                    parent = parent.icon(glyph);
                }
                let bar = wrap_row()
                    .key(format!("{k}:cobrand"))
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Text::new(cb.words)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
                    .child(parent.build(cx))
                    .child(
                        Text::new(cb.legal)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx)
                            .grow(1.0),
                    )
                    .children(cb.extras);
                Some(bar)
            }
            None if self.legal.is_none() && self.status.is_none() => None,
            None => {
                let mut bar = wrap_row()
                    .w_full()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        text(self.legal.unwrap_or_default())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .grow(1.0),
                    );
                if let Some((state, words)) = self.status {
                    bar = bar.child(
                        StatusIndicator::state(state)
                            .pulse(false)
                            .label(words)
                            .build(cx),
                    );
                }
                Some(bar)
            }
        };
        let mut body = col()
            .key(self.key)
            .role(Role::Region)
            .label("Footer")
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s4)
            .child(top);
        if let Some((heading, products)) = self.family {
            let siblings = family_siblings(&products, self.current.as_deref());
            let n = siblings.len().clamp(1, 4);
            let mut grid = Grid::new()
                .key(format!("{k}:family"))
                .role(Role::List)
                .label(heading.clone())
                .columns(n)
                .columns_at(crate::breakpoint::Breakpoint::M, n.min(2))
                .columns_at(crate::breakpoint::Breakpoint::Xs, 1);
            for p in siblings {
                let mut card = Card::new()
                    .key(format!("{k}:product:{}", p.id))
                    .style(CardStyle::Sunken)
                    .pad(t.spacing.s3)
                    .child(
                        Logo::new(format!("{k}:product:{}:logo", p.id), p.name.clone())
                            .icon(p.icon)
                            .size(LogoSize::S)
                            .build(cx),
                    )
                    .child(
                        Text::new(p.line.clone())
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    );
                if let Some(f) = &self.on_product {
                    let (f, id) = (Rc::clone(f), p.id.clone());
                    card = card.on_press(p.name.clone(), move |s, a| f(s, a, id.clone()));
                }
                grid = grid.child(card.build(cx).role(Role::ListItem));
            }
            body = body.child(Divider::horizontal().build(cx)).child(
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Text::new(heading)
                            .size(TypeSize::Xs)
                            .weight(TypeWeight::Semibold)
                            .ink(TextInk::Strong)
                            .build(cx),
                    )
                    .child(grid.build(cx)),
            );
        }
        card_frame(
            t,
            CardStyle::Raised,
            match bottom {
                Some(bar) => body.child(Divider::horizontal().build(cx)).child(bar),
                None => body,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_family_row_leaves_out_the_product_it_is_on() {
        let family = [
            FamilyProduct::new("a", "Chirio", "Users, understood", Builtin::Bot),
            FamilyProduct::new("b", "Ember", "Tables and specials", Builtin::Leaf),
        ];
        let names: Vec<_> = family_siblings(&family, Some("a"))
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(names, ["Ember"]);
        assert_eq!(family_siblings(&family, None).len(), 2);
    }

    #[test]
    fn filter_directory_returns_all_or_matching_category() {
        let items = vec![
            DirectoryItem::new(
                "1",
                "Vector Icons",
                "Icons",
                "Vector pack",
                Builtin::Blocks,
                Tone::Accent,
            ),
            DirectoryItem::new(
                "2",
                "Spring Kit",
                "Motion",
                "Spring physics",
                Builtin::Zap,
                Tone::Success,
            ),
        ];
        assert_eq!(filter_directory(&items, "All").len(), 2);
        assert_eq!(filter_directory(&items, "Motion").len(), 1);
        assert_eq!(filter_directory(&items, "Motion")[0].id, "2");
    }

    #[test]
    fn testimonial_clamps_star_rating_to_one_through_five() {
        let low = Testimonial::new("Great", "Ada", "CTO", 0, Tone::Accent);
        let high = Testimonial::new("Great", "Ada", "CTO", 9, Tone::Accent);
        assert_eq!(low.stars, 1);
        assert_eq!(high.stars, 5);
    }
}
