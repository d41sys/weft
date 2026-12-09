//! Blocks: whole sections and screens composed from the kit, one page each.

use std::rc::Rc;

use weft::{Builtin, Cx, El, Justify, row};
use weft_kit::{
    AiWorkspaceBlock, AiWorkspaceLabels, ApiKeyEntry, AuthCard, AuthCardLabels, AuthMode,
    AuthProvider, BentoCell, BentoGrid, Brand, CtaBanner, CtaBannerLabels, CtaLayout,
    DashboardBlock, DashboardKpi, DeckSlide, DirectoryItem, FamilyProduct, FooterBlock,
    FooterColumn, HeroSection, HeroStat, LineSeries, OnboardingBlock, OnboardingLabels,
    OnboardingRole, PieSlice, ResourceDirectory, SettingsPageBlock, SettingsTab, ShowcaseStep,
    SlideDeckPreview, SplitShowcase, Testimonial, TestimonialGrid, Tone, UsageQuota,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout, stack};

/// What the block pages keep.
pub struct BlocksState {
    pub hero_copied: bool,
    pub hero_note: String,
    pub cta_email: String,
    pub cta_note: String,
    pub footer_note: String,
    pub tour_step: usize,
    pub dir_cat: String,
    pub dir_items: Vec<DirectoryItem>,
    pub dir_note: String,
    pub slide: usize,
    pub auth_mode: AuthMode,
    pub auth_email: String,
    pub auth_pass: String,
    pub auth_show: bool,
    pub auth_note: String,
    pub dash_range: usize,
    pub onb_ws: String,
    pub onb_role: String,
    pub onb_note: String,
    pub set_tab: SettingsTab,
    pub set_flags: [bool; 3],
    pub set_note: String,
    pub ai_rail: String,
    pub ai_thread: usize,
    pub ai_reason_open: bool,
    pub ai_draft: String,
    pub ai_note: String,
}

impl Default for BlocksState {
    fn default() -> BlocksState {
        BlocksState {
            hero_copied: false,
            hero_note: "Press a call to action".into(),
            cta_email: "team@weft.dev".into(),
            cta_note: "Not joined yet".into(),
            footer_note: "Press a link".into(),
            tour_step: 0,
            dir_cat: "All".into(),
            dir_items: vec![
                DirectoryItem::new(
                    "d1",
                    "Vector icon set",
                    "Icons",
                    "Built-in 1.5 px strokes tuned for Retina.",
                    Builtin::Blocks,
                    Tone::Accent,
                )
                .saved(true),
                DirectoryItem::new(
                    "d2",
                    "Spring physics",
                    "Motion",
                    "Interruptible, critically damped springs.",
                    Builtin::Zap,
                    Tone::Success,
                ),
                DirectoryItem::new(
                    "d3",
                    "Workspace layouts",
                    "Templates",
                    "Hero, dashboard, auth and onboarding.",
                    Builtin::Compass,
                    Tone::Warning,
                ),
                DirectoryItem::new(
                    "d4",
                    "Procedural shaders",
                    "Motion",
                    "GPU backdrops and motion timelines.",
                    Builtin::Camera,
                    Tone::Accent,
                ),
                DirectoryItem::new(
                    "d5",
                    "Modular sections",
                    "Templates",
                    "CTA banners, pricing tables, footers.",
                    Builtin::Globe,
                    Tone::Success,
                ),
                DirectoryItem::new(
                    "d6",
                    "Glyph catalog",
                    "Icons",
                    "Searchable glyphs tinted by tokens.",
                    Builtin::KeyRound,
                    Tone::Warning,
                ),
            ],
            dir_note: "Category: All".into(),
            slide: 0,
            auth_mode: AuthMode::SignIn,
            auth_email: "linh@weft.dev".into(),
            auth_pass: "metal120hz".into(),
            auth_show: false,
            auth_note: "Signing in".into(),
            dash_range: 0,
            onb_ws: "Weft Studio".into(),
            onb_role: "eng".into(),
            onb_note: "Role: eng".into(),
            set_tab: SettingsTab::General,
            set_flags: [true, true, false],
            set_note: "Tab: General".into(),
            ai_rail: "chat".into(),
            ai_thread: 0,
            ai_reason_open: false,
            ai_draft: String::new(),
            ai_note: "Thread 1".into(),
        }
    }
}

fn bl(s: &mut App) -> &mut BlocksState {
    &mut st(s).blocks
}

pub fn hero_section(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("hero-section")
        .once_ui("components/pageSections")
        .example(
            Example::new(
                "hero-section-launch",
                "Product launch",
                stack(
                    cx,
                    [
                        HeroSection::new(
                            "hero",
                            "v0.2 release · 120 Hz",
                            "Build desktop apps in pure Rust.",
                            "One token system, accessible components, GPU charts and spring motion.",
                            "Start building",
                        )
                        .secondary_cta("Read the docs")
                        .command("cargo add weft weft-kit", "Copy command", b.hero_copied)
                        .stats([
                            HeroStat::new("120 Hz", "Frame pacing"),
                            HeroStat::new("330+", "Components"),
                            HeroStat::new("0", "Unsafe blocks"),
                            HeroStat::new("AA", "Contrast"),
                        ])
                        .on_primary(|s: &mut App, _| bl(s).hero_note = "Primary: Start building".into())
                        .on_secondary(|s: &mut App, _| bl(s).hero_note = "Secondary: Read the docs".into())
                        .on_copy_command(|s: &mut App, a| {
                            a.copy("cargo add weft weft-kit".to_string());
                            let b = bl(s);
                            b.hero_copied = true;
                            b.hero_note = "Command copied".into();
                        })
                        .build(cx),
                        readout(cx, "hero-note", b.hero_note.as_str()),
                    ],
                ),
            )
            .description("An announcement pill, display type, two calls to action, a command to copy and a strip of figures.")
            .code(
                r#"HeroSection::new(
    "hero",
    "v0.2 release · 120 Hz",
    "Build desktop apps in pure Rust.",
    "One token system, accessible components, GPU charts and spring motion.",
    "Start building",
)
.secondary_cta("Read the docs")
.command("cargo add weft weft-kit", "Copy command", s.copied)
.stats([HeroStat::new("120 Hz", "Frame pacing"), HeroStat::new("330+", "Components")])
.on_primary(|s: &mut App, _| { /* go */ })
.on_copy_command(|s: &mut App, a| {
    a.copy("cargo add weft weft-kit".to_string());
    s.copied = true;
})
.build(cx)"#,
            )
            .note("Every part after the headline and the primary action is optional."),
        )
        .example(
            Example::new(
                "hero-section-minimal",
                "Headline and one action",
                HeroSection::<App>::new(
                    "hero-min",
                    "New",
                    "Welcome back.",
                    "Pick up where you left off.",
                    "Open the last project",
                )
                .build(cx),
            )
            .description("A welcome hero inside an app needs no more than this.")
            .code(r#"HeroSection::new("hero-min", "New", "Welcome back.", "Pick up where you left off.", "Open the last project").build(cx)"#),
        )
        .build(s, cx)
}

pub fn cta_banner(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("cta-banner")
        .once_ui("components/pageSections")
        .example(
            Example::new(
                "cta-banner-split",
                "Split, with a waitlist",
                stack(
                    cx,
                    [
                        CtaBanner::new(
                            "cta-split",
                            cta_words(),
                            "Release ready",
                            "Ready to build native apps?",
                            "Drop accessible components and whole blocks into your Rust workspace.",
                            "Join the waitlist",
                        )
                        .layout(CtaLayout::Split)
                        .bullets(["No unsafe code", "MIT licensed", "macOS, Linux, web"])
                        .email_input(b.cta_email.as_str())
                        .on_email(|s: &mut App, _, v| bl(s).cta_email = v)
                        .on_primary(|s: &mut App, _| {
                            let b = bl(s);
                            b.cta_note = format!("Joined: {}", b.cta_email);
                        })
                        .build(cx),
                        readout(cx, "cta-note", b.cta_note.as_str()),
                    ],
                ),
            )
            .description("The pitch and its checkmarks on the left, an email field and the action on the right.")
            .code(
                r#"CtaBanner::new("cta-split", labels, "Release ready", "Ready to build native apps?", "Drop accessible components…", "Join the waitlist")
    .layout(CtaLayout::Split)
    .bullets(["No unsafe code", "MIT licensed", "macOS, Linux, web"])
    .email_input(s.email.as_str())
    .on_email(|s: &mut App, _, v| s.email = v)
    .on_primary(|s: &mut App, _| { /* join */ })
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "cta-banner-centered",
                "Centered, two actions",
                CtaBanner::new(
                    "cta-center",
                    cta_words(),
                    "Open source",
                    "Start shipping native interfaces today.",
                    "Browse the gallery, try the themes and compose your own app.",
                    "Start with Weft",
                )
                .layout(CtaLayout::Centered)
                .secondary_cta("View source")
                .bullets(["No runtime bloat", "330+ components", "No unsafe"])
                .on_primary(|s: &mut App, _| bl(s).cta_note = "Centered: Start with Weft".into())
                .on_secondary(|s: &mut App, _| bl(s).cta_note = "Centered: View source".into())
                .build(cx),
            )
            .description("A centered card with an eyebrow, a primary and a secondary action.")
            .code(
                r#"CtaBanner::new("cta-center", labels, "Open source", "Start shipping native interfaces today.", "…", "Start with Weft")
    .layout(CtaLayout::Centered)
    .secondary_cta("View source")
    .bullets(["No runtime bloat", "330+ components", "No unsafe"])
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The call to action's words besides its pitch.
fn cta_words() -> CtaBannerLabels {
    CtaBannerLabels {
        name: "Call to action".into(),
        email: "Work email".into(),
        email_hint: "work@studio.dev".into(),
    }
}

fn footer_columns() -> [FooterColumn; 3] {
    [
        FooterColumn::new(
            "Product",
            ["Components", "Templates", "Themes", "Changelog"],
        ),
        FooterColumn::new(
            "Resources",
            ["Documentation", "Icons", "Benchmarks", "Source"],
        ),
        FooterColumn::new("Community", ["Showcase", "Forum", "Sponsors", "License"]),
    ]
}

pub fn family_footer(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("family-footer")
        .once_ui("components/familyFooter")
        .example(
            Example::new(
                "family-footer-family",
                "A family of products",
                stack(
                    cx,
                    [
                        FooterBlock::new(
                            "footer-family",
                            "Weft Studio",
                            "A native UI engine and component kit.",
                            footer_columns(),
                        )
                        .family(
                            "More from Halden",
                            [
                                FamilyProduct::new("studio", "Weft Studio", "The UI engine", Builtin::Blocks),
                                FamilyProduct::new("charts", "Weft Charts", "GPU charts for dashboards", Builtin::ChartLine),
                                FamilyProduct::new("motion", "Weft Motion", "Springs and timelines", Builtin::Zap),
                                FamilyProduct::new("icons", "Weft Icons", "A vector icon set", Builtin::Compass),
                            ],
                        )
                        .current("studio")
                        .co_brand("A product by", "Halden", "© 2026 Halden Labs")
                        .co_brand_icon(Builtin::Globe)
                        .on_link(|s: &mut App, _, l| bl(s).footer_note = format!("Link: {l}"))
                        .on_product(|s: &mut App, _, id| bl(s).footer_note = format!("Product: {id}"))
                        .build(cx),
                        readout(cx, "footer-note", b.footer_note.as_str()),
                    ],
                ),
            )
            .description("The product's own band and links, a tile for each sibling product, and the co-brand bar of the parent.")
            .code(
                r#"FooterBlock::new("footer-family", "Weft Studio", "A native UI engine and component kit.", [
    FooterColumn::new("Product", ["Components", "Templates", "Themes", "Changelog"]),
    FooterColumn::new("Resources", ["Documentation", "Icons", "Benchmarks", "Source"]),
])
.family("More from Halden", [
    FamilyProduct::new("studio", "Weft Studio", "The UI engine", Builtin::Blocks),
    FamilyProduct::new("charts", "Weft Charts", "GPU charts for dashboards", Builtin::ChartLine),
    FamilyProduct::new("motion", "Weft Motion", "Springs and timelines", Builtin::Zap),
])
.current("studio")
.co_brand("A product by", "Halden", "© 2026 Halden Labs")
.co_brand_icon(Builtin::Globe)
.on_link(|s: &mut App, _, label| { /* route */ })
.on_product(|s: &mut App, _, id| { /* open the sibling */ })
.build(cx)"#,
            )
            .note("current leaves the product the footer is on out of the family row."),
        )
        .example(
            Example::new(
                "family-footer-plain",
                "One product",
                FooterBlock::<App>::new(
                    "footer-plain",
                    "Weft Studio",
                    "A native UI engine and component kit.",
                    footer_columns(),
                )
                .build(cx),
            )
            .description("Without a family, the footer ends with its copyright and a live status line.")
            .code(r#"FooterBlock::new("footer-plain", "Weft Studio", "A native UI engine and component kit.", columns).build(cx)"#),
        )
        .build(s, cx)
}

pub fn testimonial_grid(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("testimonial-grid")
        .once_ui("components/pageSections")
        .example(
            Example::new(
                "testimonial-grid-basic",
                "Three quotes",
                TestimonialGrid::new(
                    "testimonials",
                    "What desktop teams say",
                    [
                        Testimonial::new(
                            "We replaced our webview shell in two weeks. Scroll latency fell from 18 ms to 2.3 ms.",
                            "Nadia Okafor",
                            "Staff engineer, desktop IDE",
                            5,
                            Tone::Accent,
                        ),
                        Testimonial::new(
                            "The tokens, the icons and the even padding look made by hand.",
                            "David Lindholm",
                            "Design systems lead",
                            5,
                            Tone::Success,
                        ),
                        Testimonial::new(
                            "The auth, dashboard and AI blocks saved us months.",
                            "Sora Takahashi",
                            "Founder, Studio Lab",
                            4,
                            Tone::Warning,
                        ),
                    ],
                )
                .build::<App>(cx),
            )
            .description("A summary line over cards of quote, rating, name and role, in columns that wrap.")
            .code(
                r#"TestimonialGrid::new("testimonials", "What desktop teams say", [
    Testimonial::new("We replaced our webview shell in two weeks…", "Nadia Okafor", "Staff engineer, desktop IDE", 5, Tone::Accent),
    Testimonial::new("The tokens, the icons and the even padding…", "David Lindholm", "Design systems lead", 5, Tone::Success),
    Testimonial::new("The auth, dashboard and AI blocks saved us months.", "Sora Takahashi", "Founder, Studio Lab", 4, Tone::Warning),
])
.build(cx)"#,
            )
            .note("The rating is out of five; the tone colours the initials."),
        )
        .build(s, cx)
}

pub fn split_showcase(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("split-showcase")
        .example(
            Example::new(
                "split-showcase-basic",
                "Feature tour",
                SplitShowcase::new(
                    "tour",
                    [
                        ShowcaseStep::new("Design tokens", "Switch systems, accents and radii in one frame.", "tokens.rs", "AA contrast", Tone::Accent),
                        ShowcaseStep::new("Spring physics", "Interruptible springs at 120 Hz.", "motion.weft", "2.39 ms p99", Tone::Success),
                        ShowcaseStep::new("Composed blocks", "Charts, AI, auth and dashboards in one pass.", "blocks.rs", "330+ components", Tone::Warning),
                    ],
                    b.tour_step,
                )
                .on_select(|s: &mut App, _, idx| bl(s).tour_step = idx)
                .build(cx),
            )
            .description("Steps on one side; the preview on the other follows the chosen step.")
            .code(
                r#"SplitShowcase::new(
    "tour",
    [
        ShowcaseStep::new("Design tokens", "Switch systems, accents and radii…", "tokens.rs", "AA contrast", Tone::Accent),
        ShowcaseStep::new("Spring physics", "Interruptible springs at 120 Hz.", "motion.weft", "2.39 ms p99", Tone::Success),
        ShowcaseStep::new("Composed blocks", "Charts, AI, auth and dashboards…", "blocks.rs", "330+ components", Tone::Warning),
    ],
    s.step,
)
.on_select(|s: &mut App, _, idx| s.step = idx)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn resource_directory(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("resource-directory")
        .example(
            Example::new(
                "resource-directory-basic",
                "Filter and bookmark",
                stack(
                    cx,
                    [
                        ResourceDirectory::new(
                            "directory",
                            ["All", "Icons", "Motion", "Templates"],
                            b.dir_cat.as_str(),
                            b.dir_items.clone(),
                        )
                        .on_category(|s: &mut App, _, cat| {
                            let b = bl(s);
                            b.dir_note = format!("Category: {cat}");
                            b.dir_cat = cat;
                        })
                        .on_toggle_save(|s: &mut App, _, id| {
                            let b = bl(s);
                            if let Some(it) = b.dir_items.iter_mut().find(|i| i.id == id) {
                                it.saved = !it.saved;
                                b.dir_note = format!(
                                    "{} {}",
                                    if it.saved { "Saved" } else { "Removed" },
                                    it.title
                                );
                            }
                        })
                        .build(cx),
                        readout(cx, "directory-note", b.dir_note.as_str()),
                    ],
                ),
            )
            .description("Category chips over a grid of resources, each with a bookmark.")
            .code(
                r#"ResourceDirectory::new("directory", ["All", "Icons", "Motion", "Templates"], s.category.as_str(), s.items.clone())
    .on_category(|s: &mut App, _, cat| s.category = cat)
    .on_toggle_save(|s: &mut App, _, id| { /* flip that item's saved */ })
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn slide_deck_preview(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("slide-deck-preview")
        .example(
            Example::new(
                "slide-deck-preview-basic",
                "Storyboard",
                SlideDeckPreview::new(
                    "deck",
                    [
                        DeckSlide::new(
                            "Weft design system",
                            "Native GPU UI with light and dark tokens.",
                            Tone::Accent,
                        ),
                        DeckSlide::new(
                            "Motion",
                            "Spring transitions under 150 ms, reduced motion respected.",
                            Tone::Success,
                        ),
                        DeckSlide::new(
                            "Ship desktop apps",
                            "No browser shell, no unsafe code, instant start.",
                            Tone::Warning,
                        ),
                    ],
                    b.slide,
                )
                .on_select(|s: &mut App, _, idx| bl(s).slide = idx)
                .build(cx),
            )
            .description(
                "A thumbnail rail and the chosen slide on the stage, with previous and next.",
            )
            .code(
                r#"SlideDeckPreview::new(
    "deck",
    [
        DeckSlide::new("Weft design system", "Native GPU UI…", Tone::Accent),
        DeckSlide::new("Motion", "Spring transitions under 150 ms…", Tone::Success),
        DeckSlide::new("Ship desktop apps", "No browser shell…", Tone::Warning),
    ],
    s.slide,
)
.on_select(|s: &mut App, _, idx| s.slide = idx)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn bento_grid(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("bento-grid")
        .example(
            Example::new(
                "bento-grid-basic",
                "Weighted rows",
                BentoGrid::<App>::new("bento")
                    .row([
                        BentoCell::new("RENDERER", "120 Hz instancing", "Rounded rects, curves and text on the GPU.", Builtin::Zap, Tone::Accent)
                            .metric("2.39 ms p99")
                            .span(2.0),
                        BentoCell::new("SAFETY", "No unsafe Rust", "Every crate forbids unsafe code.", Builtin::Shield, Tone::Success)
                            .metric("0 unsafe"),
                    ])
                    .row([
                        BentoCell::new("A11Y", "A screen-reader tree", "AA contrast and keyboard focus.", Builtin::CircleCheck, Tone::Success),
                        BentoCell::new("ECOSYSTEM", "330+ parts", "Tokens, charts, AI views and whole pages.", Builtin::Blocks, Tone::Warning)
                            .span(2.0),
                    ])
                    .build(cx),
            )
            .description("Rows of tiles whose span weights share the width, so each row can be laid out differently.")
            .code(
                r#"BentoGrid::new("bento")
    .row([
        BentoCell::new("RENDERER", "120 Hz instancing", "Rounded rects…", Builtin::Zap, Tone::Accent)
            .metric("2.39 ms p99")
            .span(2.0),
        BentoCell::new("SAFETY", "No unsafe Rust", "Every crate…", Builtin::Shield, Tone::Success)
            .metric("0 unsafe"),
    ])
    .row([
        BentoCell::new("A11Y", "A screen-reader tree", "AA contrast…", Builtin::CircleCheck, Tone::Success),
        BentoCell::new("ECOSYSTEM", "330+ parts", "Tokens, charts…", Builtin::Blocks, Tone::Warning).span(2.0),
    ])
    .build(cx)"#,
            )
            .note("A cell can hold a visual element in place of the metric: BentoCell::visual."),
        )
        .build(s, cx)
}

/// The sign-in card's words.
fn auth_words() -> AuthCardLabels {
    AuthCardLabels {
        name: "Authentication".into(),
        title: "Welcome back".into(),
        subtitle: "Sign in to the weft workspace.".into(),
        mode: "Authentication mode".into(),
        sign_in: "Sign in".into(),
        sign_up: "Create account".into(),
        divider: "or continue with email".into(),
        email: "Email".into(),
        email_hint: "you@company.dev".into(),
        password: "Password".into(),
        submit_sign_in: "Sign in".into(),
        submit_sign_up: "Create account".into(),
        continue_with: Rc::new(|p| format!("Continue with {p}")),
    }
}

pub fn auth_card(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    // A sign-in card stands alone, centred, at the width it is used at.
    let centred = |card: El<App>| row().w_full().justify(Justify::Center).child(card.w(380.0));
    DocPage::of("auth-card")
        .example(
            Example::new(
                "auth-card-basic",
                "Sign in or create an account",
                stack(
                    cx,
                    [
                        centred(
                            AuthCard::new("auth", auth_words(), b.auth_mode, b.auth_email.as_str(), b.auth_pass.as_str())
                                .providers([
                                    AuthProvider::new("google", "Google", Brand::Google),
                                    AuthProvider::new("github", "GitHub", Brand::GitHub),
                                ])
                                .show_password(b.auth_show)
                                .on_mode(|s: &mut App, _, m| {
                                    let b = bl(s);
                                    b.auth_mode = m;
                                    b.auth_note = match m {
                                        AuthMode::SignIn => "Signing in".into(),
                                        AuthMode::SignUp => "Creating an account".into(),
                                    };
                                })
                                .on_email(|s: &mut App, _, v| bl(s).auth_email = v)
                                .on_password(|s: &mut App, _, v| bl(s).auth_pass = v)
                                .on_toggle_password(|s: &mut App, _| {
                                    let b = bl(s);
                                    b.auth_show = !b.auth_show;
                                })
                                .on_provider(|s: &mut App, _, id| bl(s).auth_note = format!("Provider: {id}"))
                                .on_submit(|s: &mut App, _| {
                                    let b = bl(s);
                                    b.auth_note = format!("Submitted {}", b.auth_email);
                                })
                                .build(cx),
                        ),
                        readout(cx, "auth-note", b.auth_note.as_str()),
                    ],
                ),
            )
            .description("A heading, the two modes, the app's providers with their brand marks, the email and the masked password, and the submit button.")
            .code(
                r#"AuthCard::new("auth", labels, s.mode, s.email.as_str(), s.password.as_str())
    .providers([
        AuthProvider::new("google", "Google", Brand::Google),
        AuthProvider::new("github", "GitHub", Brand::GitHub),
    ])
    .show_password(s.show)
    .on_mode(|s: &mut App, _, m| s.mode = m)
    .on_email(|s: &mut App, _, v| s.email = v)
    .on_password(|s: &mut App, _, v| s.password = v)
    .on_toggle_password(|s: &mut App, _| s.show = !s.show)
    .on_provider(|s: &mut App, _, id| { /* start OAuth with `id` */ })
    .on_submit(|s: &mut App, _| { /* sign in */ })
    .build(cx)"#,
            )
            .note("The card holds no state: the mode, the fields and the reveal are the app's.")
            .note("The password is masked until the eye reveals it; Enter in either field submits."),
        )
        .example(
            Example::new(
                "auth-card-providers",
                "Passkey, single sign-on and brands",
                centred(
                    AuthCard::new(
                        "auth-sso",
                        AuthCardLabels { title: String::new(), subtitle: String::new(), ..auth_words() },
                        AuthMode::SignIn,
                        "",
                        "",
                    )
                    .providers([
                        AuthProvider::new("apple", "Apple", Brand::Apple),
                        AuthProvider::new("google", "Google", Brand::Google),
                        AuthProvider::new("passkey", "Passkey", Builtin::KeyRound),
                        AuthProvider::new("sso", "SAML SSO", Builtin::Shield),
                    ])
                    .build(cx),
                ),
            )
            .description("Any number of providers, two to a row; a provider's picture is a brand mark or any icon. No title shows no heading.")
            .code(
                r#"AuthCard::new("auth-sso", labels, AuthMode::SignIn, "", "")
    .providers([
        AuthProvider::new("apple", "Apple", Brand::Apple),
        AuthProvider::new("google", "Google", Brand::Google),
        AuthProvider::new("passkey", "Passkey", Builtin::KeyRound),
        AuthProvider::new("sso", "SAML SSO", Builtin::Shield),
    ])
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn dashboard_block(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    let c = &cx.theme().colors;
    let (req, gpu) = match b.dash_range {
        0 => (
            vec![62.0, 70.0, 68.0, 79.0, 86.0, 92.0, 96.0],
            vec![32.0, 35.0, 38.0, 41.0, 44.0, 49.0, 52.0],
        ),
        1 => (
            vec![48.0, 56.0, 64.0, 71.0, 82.0, 94.0, 98.0],
            vec![22.0, 29.0, 31.0, 36.0, 40.0, 46.0, 51.0],
        ),
        _ => (
            vec![35.0, 49.0, 58.0, 66.0, 77.0, 96.0, 99.0],
            vec![18.0, 24.0, 28.0, 33.0, 39.0, 45.0, 50.0],
        ),
    };
    DocPage::of("dashboard-block")
        .example(
            Example::new(
                "dashboard-block-basic",
                "Analytics",
                DashboardBlock::new(
                    "dashboard",
                    "Cloud telemetry",
                    b.dash_range,
                    [
                        DashboardKpi::new("Active seats", "14,280", "+18.4%", Tone::Success),
                        DashboardKpi::new("Frame p99", "2.39 ms", "-11.2%", Tone::Success),
                        DashboardKpi::new("Builds / day", "4,912", "+6.1%", Tone::Accent),
                        DashboardKpi::new("Crash rate", "0.01%", "Within SLO", Tone::Neutral),
                    ],
                    [
                        LineSeries::new("Requests (k)", req).color(c.accent).area(true),
                        LineSeries::new("GPU hits (k)", gpu).color(c.success).area(true),
                    ],
                    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                    [
                        PieSlice::new("macOS", 58.0, Tone::Accent),
                        PieSlice::new("Linux", 27.0, Tone::Success),
                        PieSlice::new("Windows", 15.0, Tone::Warning),
                    ],
                )
                .on_range(|s: &mut App, _, idx| bl(s).dash_range = idx)
                .build(cx),
            )
            .description("A header with a live dot and a 7d / 30d / 90d switch, four KPI cards, a line chart and a pie.")
            .code(
                r#"DashboardBlock::new(
    "dashboard",
    "Cloud telemetry",
    s.range,
    [
        DashboardKpi::new("Active seats", "14,280", "+18.4%", Tone::Success),
        DashboardKpi::new("Frame p99", "2.39 ms", "-11.2%", Tone::Success),
        DashboardKpi::new("Builds / day", "4,912", "+6.1%", Tone::Accent),
        DashboardKpi::new("Crash rate", "0.01%", "Within SLO", Tone::Neutral),
    ],
    [
        LineSeries::new("Requests (k)", requests).color(c.accent).area(true),
        LineSeries::new("GPU hits (k)", gpu).color(c.success).area(true),
    ],
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    [PieSlice::new("macOS", 58.0, Tone::Accent), PieSlice::new("Linux", 27.0, Tone::Success)],
)
.on_range(|s: &mut App, _, idx| s.range = idx)
.build(cx)"#,
            )
            .note("The range is an index; the app supplies the series for it."),
        )
        .build(s, cx)
}

pub fn onboarding_block(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("onboarding-block")
        .example(
            Example::new(
                "onboarding-block-basic",
                "Workspace setup",
                stack(
                    cx,
                    [
                        OnboardingBlock::new(
                            "onboarding",
                            OnboardingLabels { workspace: "Workspace name".into() },
                            b.onb_ws.as_str(),
                            [
                                OnboardingRole::new("eng", "Product engineering", "Fast native apps", Builtin::CodeXml),
                                OnboardingRole::new("design", "Design systems", "Tokens, motion, themes", Builtin::Blocks),
                                OnboardingRole::new("ai", "AI agents", "Reasoning and tools", Builtin::Brain),
                            ],
                            b.onb_role.as_str(),
                        )
                        .on_workspace(|s: &mut App, _, v| bl(s).onb_ws = v)
                        .on_role(|s: &mut App, _, id| {
                            let b = bl(s);
                            b.onb_note = format!("Role: {id}");
                            b.onb_role = id;
                        })
                        .on_launch(|s: &mut App, _| {
                            let b = bl(s);
                            b.onb_note = format!("Launched {}", b.onb_ws);
                        })
                        .build(cx),
                        readout(cx, "onboarding-note", b.onb_note.as_str()),
                    ],
                ),
            )
            .description("Step indicators, a workspace name, role cards to pick from, and the launch action.")
            .code(
                r#"OnboardingBlock::new(
    "onboarding",
    OnboardingLabels { workspace: "Workspace name".into() },
    s.workspace.as_str(),
    [
        OnboardingRole::new("eng", "Product engineering", "Fast native apps", Builtin::CodeXml),
        OnboardingRole::new("design", "Design systems", "Tokens, motion, themes", Builtin::Blocks),
        OnboardingRole::new("ai", "AI agents", "Reasoning and tools", Builtin::Brain),
    ],
    s.role.as_str(),
)
.on_workspace(|s: &mut App, _, v| s.workspace = v)
.on_role(|s: &mut App, _, id| s.role = id)
.on_launch(|s: &mut App, _| { /* create it */ })
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn settings_page_block(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("settings-page-block")
        .example(
            Example::new(
                "settings-page-block-basic",
                "Preferences",
                stack(
                    cx,
                    [
                        SettingsPageBlock::new(
                            "prefs",
                            b.set_tab,
                            b.set_flags[0],
                            b.set_flags[1],
                            b.set_flags[2],
                            vec![
                                ApiKeyEntry::new(
                                    "k1",
                                    "Production CI",
                                    "wft_live_8392ab199a3f",
                                    "read/write",
                                    "2m ago",
                                ),
                                ApiKeyEntry::new(
                                    "k2",
                                    "Telemetry ingest",
                                    "wft_live_4410de00c81b",
                                    "read-only",
                                    "3h ago",
                                ),
                            ],
                            [
                                UsageQuota::new("AI tokens", 4.2, 10.0, "M"),
                                UsageQuota::new("Cloud sync", 18.5, 25.0, "GB"),
                            ],
                        )
                        .on_tab(|s: &mut App, _, tab| {
                            let b = bl(s);
                            b.set_tab = tab;
                            b.set_note = format!("Tab: {tab:?}");
                        })
                        .on_toggle_setting(|s: &mut App, _, slug| {
                            let b = bl(s);
                            let i = match slug {
                                "gpu" => 0,
                                "update" => 1,
                                "telemetry" => 2,
                                _ => return,
                            };
                            b.set_flags[i] = !b.set_flags[i];
                            b.set_note = format!("Toggled {slug}");
                        })
                        .build(cx),
                        readout(cx, "prefs-note", b.set_note.as_str()),
                    ],
                ),
            )
            .description(
                "A category sidebar switching between general switches, API keys and usage.",
            )
            .code(
                r#"SettingsPageBlock::new(
    "prefs",
    s.tab,
    s.gpu,
    s.auto_update,
    s.telemetry,
    s.keys.clone(),
    [UsageQuota::new("AI tokens", 4.2, 10.0, "M"), UsageQuota::new("Cloud sync", 18.5, 25.0, "GB")],
)
.on_tab(|s: &mut App, _, tab| s.tab = tab)
.on_toggle_setting(|s: &mut App, _, slug| { /* flip "gpu", "update" or "telemetry" */ })
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn ai_workspace_block(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.blocks;
    DocPage::of("ai-workspace-block")
        .example(
            Example::new(
                "ai-workspace-block-basic",
                "AI desktop client",
                stack(
                    cx,
                    [
                        AiWorkspaceBlock::new(
                            "ai-ws",
                            AiWorkspaceLabels {
                                prompt: "Ask Weft Agent anything…".into(),
                                send: "Send prompt".into(),
                            },
                            b.ai_rail.as_str(),
                            b.ai_thread,
                            b.ai_reason_open,
                            b.ai_draft.as_str(),
                        )
                        .on_rail(|s: &mut App, _, id| bl(s).ai_rail = id)
                        .on_thread(|s: &mut App, _, idx| {
                            let b = bl(s);
                            b.ai_thread = idx;
                            b.ai_note = format!("Thread {}", idx + 1);
                        })
                        .on_toggle_reasoning(|s: &mut App, _| {
                            let b = bl(s);
                            b.ai_reason_open = !b.ai_reason_open;
                        })
                        .on_draft(|s: &mut App, _, v| bl(s).ai_draft = v)
                        .on_send(|s: &mut App, _| {
                            let b = bl(s);
                            b.ai_note = format!("Sent: {}", b.ai_draft);
                            b.ai_draft.clear();
                        })
                        .build(cx),
                        readout(cx, "ai-ws-note", b.ai_note.as_str()),
                    ],
                ),
            )
            .description("A navigation rail, the thread list, a conversation with reasoning and a tool call, and the composer.")
            .code(
                r#"AiWorkspaceBlock::new(
    "ai-ws",
    AiWorkspaceLabels { prompt: "Ask Weft Agent anything…".into(), send: "Send prompt".into() },
    s.rail.as_str(),
    s.thread,
    s.reasoning_open,
    s.draft.as_str(),
)
.on_rail(|s: &mut App, _, id| s.rail = id)
.on_thread(|s: &mut App, _, idx| s.thread = idx)
.on_toggle_reasoning(|s: &mut App, _| s.reasoning_open = !s.reasoning_open)
.on_draft(|s: &mut App, _, v| s.draft = v)
.on_send(|s: &mut App, _| { /* send s.draft */ s.draft.clear(); })
.build(cx)"#,
            )
            .note("The block is a layout of kit modules; it does not use the Workspace panel."),
        )
        .build(s, cx)
}
