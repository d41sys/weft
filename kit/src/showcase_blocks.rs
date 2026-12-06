//! Curated editorial, conversion, directory, and studio showcase blocks synthesized from
//! `cta.gallery`, `landdding.com`, `modulify.ai`, `wedoflow.com`, `designbookmark.com`,
//! `wonderlist.design`, `theinternetdesigns.com`, `neaticons.com`, `slidshift.com`,
//! `shotreel.app`, `motionin.design`, `scrolltide.co`, and `godly.website`:
//! [`CtaBanner`], [`LogoCloud`], [`TestimonialGrid`], [`FaqAccordion`],
//! [`ResourceDirectory`], [`SplitShowcase`], [`SlideDeckPreview`], and [`FooterBlock`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Color, Cx, El, Family, Join, Key, Path, Point, Rect, Role, TextAlign,
    col, el, icon, path, row, text, text_field, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, collapse_exit, expand_spring, held, held_surface, hover, hover_selected,
    hover_surface, input_font_size, pressable, quick, reveal_slip, selected_fill, tone_color,
    tone_ink, tone_tint,
};
use crate::persona::derive_initials;
use crate::status_dot::{StatusDot, StatusState};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

// ---------------------------------------------------------------------------
// 1. CtaBanner (cta.gallery — Split & Centered Conversion Blocks)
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

/// High-converting Call-to-Action section (`cta.gallery` / `landdding.com` / `modulify.ai`)
/// supporting split or centered layouts, trust checkmarks, optional email waitlist input,
/// and primary/secondary CTAs.
pub struct CtaBanner<S> {
    key: Key,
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
    /// Creates a conversion CTA banner.
    pub fn new(
        key: impl Into<Key>,
        eyebrow: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        primary_cta: impl Into<String>,
    ) -> CtaBanner<S> {
        CtaBanner {
            key: key.into(),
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

        let badge = row()
            .h(20.0)
            .pad_xy(8.0, 0.0)
            .center()
            .radius(t.radii.pill)
            .fill(tone_tint(t, Tone::Accent))
            .child(
                text(self.eyebrow)
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.semibold)
                    .color(tone_ink(t, Tone::Accent)),
            );

        let mut pri = row()
            .key(format!("{}:pri", self.key))
            .role(Role::Button)
            .label(self.primary_cta.clone())
            .h(34.0)
            .pad_xy(14.0, 0.0)
            .gap(6.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                text(self.primary_cta)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        if let Some(cb) = self.on_primary {
            pri = pri.on_press_with(move |s, a| cb(s, a));
        }

        let mut actions = row()
            .align(Align::Center)
            .gap(8.0)
            .child(pressable(t, pri, false).focus_ring(c.focus_ring));

        if let Some(sec_lbl) = self.secondary_cta {
            let mut sec = row()
                .key(format!("{}:sec", self.key))
                .role(Role::Button)
                .label(sec_lbl.clone())
                .h(34.0)
                .pad_xy(12.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(sec_lbl)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(cb) = self.on_secondary {
                sec = sec.on_press_with(move |s, a| cb(s, a));
            }
            actions = actions.child(pressable(t, sec, false).focus_ring(c.focus_ring));
        }

        let action_block: El<S> = if let Some(draft) = self.email_draft {
            let email_key = format!("{}:email", self.key);
            let email_focused = cx.is_focused(&email_key);
            let mut f = text_field(&draft)
                .key(Key::from(email_key))
                .placeholder("work@studio.dev")
                .w(180.0)
                .font_size(input_font_size(t))
                .color(c.text_strong)
                .focus_ring(Color::TRANSPARENT);
            if let Some(cb) = self.on_email {
                f = f.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
            }
            let input_shell = row()
                .h(34.0)
                .pad_xy(10.0, 0.0)
                .align(Align::Center)
                .fill(c.sunken)
                .border(1.0, if email_focused { c.accent } else { c.line })
                .radius(t.radii.small)
                .child(f);
            row()
                .align(Align::Center)
                .gap(8.0)
                .child(input_shell)
                .child(actions)
        } else {
            actions
        };

        let mut bullet_row = wrap_row().gap(10.0);
        for b in self.bullets {
            bullet_row = bullet_row.child(
                row()
                    .align(Align::Center)
                    .gap(4.0)
                    .child(icon(Builtin::Check).size(11.0).color(c.success).into())
                    .child(text(b).font_size(scaled(t, 11.0)).color(c.text_muted)),
            );
        }

        match self.layout {
            CtaLayout::Split => row()
                .key(self.key)
                .role(Role::Region)
                .label("Call to action")
                .w_full()
                .pad(18.0)
                .gap(16.0)
                .align(Align::Center)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.large)
                .child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .align(Align::Start)
                        .gap(6.0)
                        .child(badge)
                        .child(
                            text(self.title)
                                .font_size(scaled(t, 17.0))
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
            CtaLayout::Centered => col()
                .key(self.key)
                .role(Role::Region)
                .label("Call to action")
                .w_full()
                .pad(22.0)
                .gap(10.0)
                .align(Align::Center)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.large)
                .child(badge)
                .child(
                    text(self.title)
                        .font_size(scaled(t, 19.0))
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
        }
    }
}

// ---------------------------------------------------------------------------
// 2. LogoCloud (landdding.com / godly.website Social Proof Brand Strip)
// ---------------------------------------------------------------------------

/// Partner / customer social-proof logo strip (`landdding.com` / `godly.website` / `cta.gallery`).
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
            strip = strip.child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .h(38.0)
                    .gap(7.0)
                    .center()
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(icon(glyph).size(14.0).color(c.text_muted).into())
                    .child(
                        text(name)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_body),
                    ),
            );
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Customer logos")
            .w_full()
            .pad(14.0)
            .gap(10.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                text(self.caption)
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.medium)
                    .color(c.text_faint),
            )
            .child(strip)
    }
}

// ---------------------------------------------------------------------------
// 3. TestimonialGrid (wonderlist.design / modulify.ai Social Proof Cards)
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

/// Multi-column customer testimonials section (`wonderlist.design` / `landdding.com`) with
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
            cards = cards.child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .pad(14.0)
                    .gap(10.0)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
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
                                    .radius(13.0)
                                    .fill(tone_tint(t, item.tone))
                                    .child(
                                        text(derive_initials(&item.author))
                                            .font_size(scaled(t, 11.0))
                                            .weight(t.text.weight.bold)
                                            .color(tone_ink(t, item.tone)),
                                    ),
                            )
                            .child(
                                col()
                                    .gap(1.0)
                                    .child(
                                        text(item.author)
                                            .font_size(scaled(t, 11.5))
                                            .weight(t.text.weight.semibold)
                                            .color(c.text_strong),
                                    )
                                    .child(
                                        text(item.role)
                                            .font_size(scaled(t, 11.0))
                                            .color(c.text_muted),
                                    ),
                            ),
                    ),
            );
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Testimonials")
            .w_full()
            .pad(14.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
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
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_muted),
                    ),
            )
            .child(cards)
    }
}

// ---------------------------------------------------------------------------
// 4. FaqAccordion (landdding.com / wedoflow.com Product Q&A Section)
// ---------------------------------------------------------------------------

/// One question/answer pair in a [`FaqAccordion`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaqItem {
    /// Unique slug id.
    pub id: String,
    /// Question headline.
    pub question: String,
    /// Answer body.
    pub answer: String,
}

impl FaqItem {
    /// Creates an FAQ item.
    pub fn new(
        id: impl Into<String>,
        question: impl Into<String>,
        answer: impl Into<String>,
    ) -> FaqItem {
        FaqItem {
            id: id.into(),
            question: question.into(),
            answer: answer.into(),
        }
    }
}

/// Interactive FAQ accordion section (`landdding.com` / `modulify.ai` / `wedoflow.com`) with
/// smooth spring height transitions and rotating chevron toggles.
pub struct FaqAccordion<S> {
    key: Key,
    items: Vec<FaqItem>,
    open_id: Option<String>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> FaqAccordion<S> {
    /// Creates an FAQ section with `items` and the currently expanded `open_id`.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = FaqItem>,
        open_id: Option<String>,
    ) -> FaqAccordion<S> {
        FaqAccordion {
            key: key.into(),
            items: items.into_iter().collect(),
            open_id,
            on_toggle: None,
        }
    }

    /// Called with the clicked FAQ item's id.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the FAQ accordion element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col()
            .key(self.key.clone())
            .role(Role::Region)
            .label("Frequently asked questions")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .clip();

        for (i, item) in self.items.into_iter().enumerate() {
            if i > 0 {
                list = list.child(el().w_full().h(1.0).fill(c.line));
            }
            let open = self.open_id.as_deref() == Some(item.id.as_str());
            let mut hdr = row()
                .key(format!("{}:q:{}", self.key, item.id))
                .role(Role::Button)
                .label(item.question.clone())
                .expanded(open)
                .w_full()
                .pad_xy(14.0, 11.0)
                .gap(10.0)
                .align(Align::Center)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(item.question)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(
                    row()
                        .size(20.0, 20.0)
                        .shrink(0.0)
                        .center()
                        .rotate(if open { 180.0 } else { 0.0 })
                        .animate(quick(t))
                        .child(
                            icon(Builtin::ChevronDown)
                                .size(13.0)
                                .color(c.text_muted)
                                .into(),
                        ),
                );
            if let Some(ref cb) = self.on_toggle {
                let f = Rc::clone(cb);
                let id = item.id;
                hdr = hdr.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            let mut row_box = col().w_full().child(pressable(t, hdr, false));
            if open {
                row_box = row_box.child(
                    col()
                        .w_full()
                        .clip()
                        .enter(reveal_slip(-4.0))
                        .exit(collapse_exit(t))
                        .animate(expand_spring())
                        .pad_edges(weft::Edges {
                            top: 0.0,
                            right: 14.0,
                            bottom: 12.0,
                            left: 14.0,
                        })
                        .child(
                            text(item.answer)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );
            }
            list = list.child(row_box);
        }
        list
    }
}

// ---------------------------------------------------------------------------
// 5. ResourceDirectory (designbookmark.com / wonderlist.design / neaticons.com)
// ---------------------------------------------------------------------------

/// One curated entry inside a [`ResourceDirectory`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryItem {
    /// Unique identifier.
    pub id: String,
    /// Resource title (e.g. `"Solar Linear 1.5px"`).
    pub title: String,
    /// Category tag used for filtering (e.g. `"Icons"`, `"Motion"`, `"Templates"`).
    pub category: String,
    /// Short one-line summary.
    pub summary: String,
    /// Leading Solar icon.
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

/// Curated bookmark & template directory grid (`designbookmark.com/m`, `wonderlist.design`,
/// `theinternetdesigns.com`, `neaticons.com`) with category filter chips, live count badge,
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

        let mut bar = row().w_full().align(Align::Center).gap(6.0);
        for cat in &self.categories {
            let active = cat == &self.active_category;
            let mut chip = row()
                .key(format!("{}:cat:{cat}", self.key))
                .role(Role::Tab)
                .label(cat.clone())
                .selected(active)
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .center()
                .radius(t.radii.pill)
                .fill(if active { c.accent } else { c.sunken })
                .hover_fill(if active {
                    hover_surface(t, c.accent)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(1.0, if active { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    text(cat.clone())
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.medium)
                        .color(if active { c.on_accent } else { c.text_body }),
                );
            if let Some(ref cb) = self.on_category {
                let f = Rc::clone(cb);
                let cat_s = cat.clone();
                chip = chip.on_press_with(move |s, a| f(s, a, cat_s.clone()));
            }
            bar = bar.child(pressable(t, chip, false));
        }
        bar = bar.child(el().grow(1.0)).child(
            text(format!("{} curated", visible.len()))
                .family(Family::Mono)
                .font_size(scaled(t, 11.0))
                .color(c.text_muted),
        );

        let mut grid = col().w_full().gap(8.0);
        for chunk in visible.chunks(3) {
            let mut r = row().w_full().gap(8.0);
            for item in chunk {
                let mut save_btn = row()
                    .key(format!("{}:save:{}", self.key, item.id))
                    .role(Role::Button)
                    .label(if item.saved {
                        "Remove bookmark"
                    } else {
                        "Save bookmark"
                    })
                    .size(24.0, 24.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(if item.saved {
                        tone_tint(t, Tone::Accent)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if item.saved {
                        tone_tint(t, Tone::Accent)
                    } else {
                        hover(t)
                    })
                    .animate(quick(t))
                    .child(
                        icon(Builtin::Pin)
                            .size(12.0)
                            .color(if item.saved {
                                tone_ink(t, Tone::Accent)
                            } else {
                                c.text_muted
                            })
                            .into(),
                    );
                if let Some(ref cb) = self.on_toggle_save {
                    let f = Rc::clone(cb);
                    let id = item.id.clone();
                    save_btn = save_btn.on_press_with(move |s, a| f(s, a, id.clone()));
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
                                        .font_size(scaled(t, 11.0))
                                        .weight(t.text.weight.semibold)
                                        .color(tone_ink(t, item.tone))
                                        .grow(1.0),
                                )
                                .child(pressable(t, save_btn, false)),
                        )
                        .child(
                            text(item.title.clone())
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(item.summary.clone())
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted),
                        ),
                );
            }
            for _ in chunk.len()..3 {
                r = r.child(el().w(0.0).grow(1.0));
            }
            grid = grid.child(r);
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Resource directory")
            .w_full()
            .pad(14.0)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(bar)
            .child(grid)
    }
}

// ---------------------------------------------------------------------------
// 6. SplitShowcase (wonderlist.design / godly.website Interactive Feature Tour)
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
        }
    }
}

/// Interactive split-screen feature tour (`wonderlist.design` / `landdding.com` / `godly.website`
/// / `shotreel.app`): selectable feature steps on the left drive a framed desktop device preview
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
                        .radius(11.0)
                        .fill(if active {
                            tone_color(t, st.tone)
                        } else {
                            c.sunken
                        })
                        .child(
                            text(format!("{}", i + 1))
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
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
                                .font_size(scaled(t, 11.0))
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
        let metrics: [(&str, &str); 2] = match self.active % 3 {
            0 => [("Contrast", "WCAG AA"), ("Themes", "3 presets")],
            1 => [("Frame p99", "2.39 ms"), ("Cadence", "120 Hz")],
            _ => [("Blocks", "170+ parts"), ("Unsafe", "0 blocks")],
        };

        let preview = col()
            .w(0.0)
            .grow(1.25)
            .pad(14.0)
            .gap(12.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(icon(Builtin::Blocks).size(14.0).color(accent_col).into())
                    .child(
                        text(p_title)
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        row()
                            .h(22.0)
                            .pad_xy(8.0, 0.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(tone_tint(t, p_tone))
                            .border(1.0, accent_col.with_alpha(0.4))
                            .child(
                                text(p_badge)
                                    .family(Family::Mono)
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, p_tone)),
                            ),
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
                                    .font_size(scaled(t, 11.5))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(
                                row()
                                    .gap(4.0)
                                    .align(Align::Center)
                                    .child(el().size(11.0, 11.0).radius(2.5).fill(c.accent))
                                    .child(el().size(11.0, 11.0).radius(2.5).fill(c.success))
                                    .child(el().size(11.0, 11.0).radius(2.5).fill(c.warning)),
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
            .child(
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
                            .child(text(k).font_size(scaled(t, 11.0)).color(c.text_muted))
                            .child(
                                text(v)
                                    .family(Family::Mono)
                                    .font_size(scaled(t, 12.0))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                    })),
            );

        row()
            .key(self.key)
            .role(Role::Region)
            .label("Split feature showcase")
            .w_full()
            .pad(14.0)
            .gap(14.0)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(left)
            .child(preview)
    }
}

// ---------------------------------------------------------------------------
// 7. SlideDeckPreview (slidshift.com / shotreel.app Studio Slide Deck)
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

/// Interactive slide deck & storyboard studio (`slidshift.com` / `shotreel.app`) with
/// thumbnail selector rail, 16:9 presentation stage, and previous/next controls.
pub struct SlideDeckPreview<S> {
    key: Key,
    slides: Vec<DeckSlide>,
    active: usize,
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
            on_select: None,
        }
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

        let mut thumbs = col().w(136.0).shrink(0.0).gap(6.0);
        for (i, sl) in self.slides.iter().enumerate() {
            let active = i == self.active;
            let mut th = row()
                .key(format!("{}:s:{i}", self.key))
                .role(Role::Tab)
                .label(sl.title.clone())
                .selected(active)
                .w_full()
                .pad_xy(8.0, 7.0)
                .gap(7.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(if active { c.sunken } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.sunken)
                } else {
                    hover(t)
                })
                .border(1.0, if active { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    text(format!("{:02}", i + 1))
                        .family(Family::Mono)
                        .font_size(scaled(t, 11.0))
                        .color(if active { c.accent } else { c.text_faint }),
                )
                .child(
                    text(sl.title.clone())
                        .font_size(scaled(t, 11.0))
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(c.text_strong),
                );
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                th = th.on_press_with(move |s, a| f(s, a, i));
            }
            thumbs = thumbs.child(pressable(t, th, false));
        }

        let (s_title, s_sub, s_tone) = cur
            .map(|s| (s.title.clone(), s.subtitle.clone(), s.tone))
            .unwrap_or_else(|| ("Slide".into(), String::new(), Tone::Accent));

        let nav_btn = |k: String, lbl: &str, glyph: Builtin, target: usize| {
            let mut b = row()
                .key(k)
                .role(Role::Button)
                .label(lbl)
                .size(26.0, 26.0)
                .center()
                .radius(t.radii.small)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(icon(glyph).size(12.0).color(c.text_strong).into());
            if let Some(ref cb) = self.on_select {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, target));
            }
            pressable(t, b, false)
        };

        let prev_i = self.active.saturating_sub(1);
        let next_i = (self.active + 1).min(total - 1);

        let stage = col()
            .w(0.0)
            .grow(1.0)
            .gap(8.0)
            .child(
                col()
                    .w_full()
                    .h(148.0)
                    .center()
                    .pad(18.0)
                    .gap(8.0)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.medium)
                    .child(
                        row()
                            .h(20.0)
                            .pad_xy(8.0, 0.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(tone_tint(t, s_tone))
                            .child(
                                text(format!("Slide {:02} / {:02}", self.active + 1, total))
                                    .family(Family::Mono)
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, s_tone)),
                            ),
                    )
                    .child(
                        text(s_title)
                            .font_size(scaled(t, 19.0))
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
            )
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        text("16:9 · Global design tokens synced")
                            .font_size(scaled(t, 11.0))
                            .color(c.text_faint)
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

        row()
            .key(self.key)
            .role(Role::Region)
            .label("Slide deck preview")
            .w_full()
            .pad(14.0)
            .gap(12.0)
            .align(Align::Start)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(thumbs)
            .child(stage)
    }
}

// ---------------------------------------------------------------------------
// 8. FooterBlock (modulify.ai / wedoflow.com Multi-Column Product Footer)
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

/// Complete multi-column product footer (`modulify.ai` / `wedoflow.com` / `landdding.com`)
/// with brand column, structured link groups, copyright notice, and live [`StatusDot`].
pub struct FooterBlock<S> {
    key: Key,
    brand: String,
    tagline: String,
    columns: Vec<FooterColumn>,
    on_link: Option<Handler<S, String>>,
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
        }
    }

    /// Called with the label of any clicked footer link.
    pub fn on_link(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// Builds the footer block element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut top = row().w_full().align(Align::Start).gap(16.0).child(
            col()
                .w(0.0)
                .grow(1.4)
                .gap(6.0)
                .child(
                    text(self.brand.clone())
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_strong),
                )
                .child(
                    text(self.tagline)
                        .font_size(scaled(t, 11.0))
                        .color(c.text_muted),
                ),
        );

        for col_spec in self.columns {
            let mut g = col().w(0.0).grow(1.0).gap(5.0).child(
                text(col_spec.heading)
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
            for link_lbl in col_spec.links {
                let mut lnk = row()
                    .key(format!("{}:l:{link_lbl}", self.key))
                    .role(Role::Link)
                    .label(link_lbl.clone())
                    .h(20.0)
                    .align(Align::Center)
                    .radius(4.0)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .animate(quick(t))
                    .child(
                        text(link_lbl.clone())
                            .font_size(scaled(t, 11.0))
                            .color(c.text_muted),
                    );
                if let Some(ref cb) = self.on_link {
                    let f = Rc::clone(cb);
                    let lbl = link_lbl;
                    lnk = lnk.on_press_with(move |s, a| f(s, a, lbl.clone()));
                }
                g = g.child(pressable(t, lnk, false));
            }
            top = top.child(g);
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Footer")
            .w_full()
            .pad(16.0)
            .gap(14.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(top)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(format!("© 2026 {} · MIT License", self.brand))
                            .font_size(scaled(t, 11.0))
                            .color(c.text_faint)
                            .grow(1.0),
                    )
                    .child(
                        StatusDot::state(StatusState::Online)
                            .pulse(false)
                            .label("All systems operational")
                            .build(cx),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_directory_returns_all_or_matching_category() {
        let items = vec![
            DirectoryItem::new(
                "1",
                "NeatIcons",
                "Icons",
                "Vector pack",
                Builtin::Blocks,
                Tone::Accent,
            ),
            DirectoryItem::new(
                "2",
                "Motionin",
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
