//! Showcase & CTA gallery page: curated conversion, directory, editorial, and studio blocks
//! synthesized from cta.gallery, landdding.com, modulify.ai, wedoflow.com, designbookmark.com,
//! wonderlist.design, theinternetdesigns.com, neaticons.com, slidshift.com, shotreel.app,
//! motionin.design, scrolltide.co, and godly.website.

use weft::{Builtin, Cx, El, Role, col, text};
use weft_kit::{
    CtaBanner, CtaLayout, DeckSlide, FaqAccordion, FaqItem, FooterBlock, FooterColumn, LogoCloud,
    ResourceDirectory, ShowcaseStep, SlideDeckPreview, SplitShowcase, Testimonial, TestimonialGrid,
    Tone,
};

use super::readout;
use crate::Kit;

/// Builds the Showcase & CTA gallery page.
pub fn showcase_blocks(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .gap(8.0)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    let split_cta = section(
        "CtaBanner: Split Conversion & Waitlist (cta.gallery)",
        "High-contrast conversion block with trust checkmarks, inline email capture, and primary CTA.",
        CtaBanner::new(
            "sc-cta-split",
            "Release ready",
            "Ready to build native 120 Hz apps?",
            "Drop 170+ accessible components and full-page blocks straight into your Rust workspace.",
            "Join waitlist",
        )
        .layout(CtaLayout::Split)
        .bullets(["Zero unsafe code", "MIT licensed", "macOS, Linux, Web"])
        .email_input(&s.sc_cta_email)
        .on_email(|k: &mut Kit, _, v| k.sc_cta_email = v)
        .on_primary(|k: &mut Kit, _| {
            k.sc_note = format!("Joined waitlist: {}", k.sc_cta_email);
        })
        .build(cx),
    );

    let logos = LogoCloud::new(
        "sc-logos",
        "Designed for native desktop design systems",
        [
            (Builtin::Blocks, "Modulify"),
            (Builtin::Zap, "Motionin"),
            (Builtin::Camera, "Shotreel"),
            (Builtin::Globe, "Godly"),
            (Builtin::Compass, "Landdding"),
        ],
    )
    .build(cx);

    let split_tour = section(
        "SplitShowcase (wonderlist.design / shotreel.app / godly.website)",
        "Selectable feature tour steps driving a live frameless native token preview.",
        SplitShowcase::new(
            "sc-tour",
            [
                ShowcaseStep::new(
                    "Design Tokens",
                    "Switch Zinc, Penta, Classic, accents, and corner radii in one frame.",
                    "weft-tokens.rs",
                    "100% WCAG AA",
                    Tone::Accent,
                ),
                ShowcaseStep::new(
                    "Spring Physics",
                    "Interruptible critically-damped springs at 120 Hz Metal pacing.",
                    "motion-studio.weft",
                    "2.39 ms p99",
                    Tone::Success,
                ),
                ShowcaseStep::new(
                    "Composed Blocks",
                    "Combine charts, AI CoT, auth, dashboards, and CTA sections in one pass.",
                    "templates.rs",
                    "170+ Components",
                    Tone::Warning,
                ),
            ],
            s.sc_tour_step,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.sc_tour_step = idx;
            k.sc_note = format!("Tour step {}", idx + 1);
        })
        .build(cx),
    );

    let directory = section(
        "ResourceDirectory (designbookmark.com / neaticons.com / theinternetdesigns.com)",
        "Filterable curated resource directory with instant category chips and bookmark toggles.",
        ResourceDirectory::new(
            "sc-dir",
            ["All", "Icons", "Motion", "Templates"],
            &s.sc_dir_cat,
            s.sc_dir_items.clone(),
        )
        .on_category(|k: &mut Kit, _, cat| {
            k.sc_dir_cat = cat.clone();
            k.sc_note = format!("Category: {cat}");
        })
        .on_toggle_save(|k: &mut Kit, _, id| {
            if let Some(it) = k.sc_dir_items.iter_mut().find(|i| i.id == id) {
                it.saved = !it.saved;
                k.sc_note = format!(
                    "{} {}",
                    if it.saved { "Saved" } else { "Removed" },
                    it.title
                );
            }
        })
        .build(cx),
    );

    let deck = section(
        "SlideDeckPreview (slidshift.com / shotreel.app)",
        "Global token-synced presentation storyboard with thumbnail rail and previous/next stage.",
        SlideDeckPreview::new(
            "sc-deck",
            [
                DeckSlide::new(
                    "Weft Design System",
                    "Native Rust GPU UI with unified light & dark Zinc tokens.",
                    Tone::Accent,
                ),
                DeckSlide::new(
                    "Motion & Micro-Interactions",
                    "Sub-150 ms spring transitions with reduced-motion accessibility.",
                    Tone::Success,
                ),
                DeckSlide::new(
                    "Ship Full Desktop Apps",
                    "Zero Electron overhead, zero unsafe code, instant startup.",
                    Tone::Warning,
                ),
            ],
            s.sc_slide,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.sc_slide = idx;
            k.sc_note = format!("Slide {}", idx + 1);
        })
        .build(cx),
    );

    let testimonials = TestimonialGrid::new(
        "sc-test",
        "Verified by desktop product teams",
        [
            Testimonial::new(
                "Replaced our Electron shell in two weeks. Scroll latency dropped from 18 ms to 2.3 ms.",
                "Nadia Okafor",
                "Staff Engineer, Desktop IDE",
                5,
                Tone::Accent,
            ),
            Testimonial::new(
                "The Zinc tokens, Solar icons, and 4-way symmetric padding look hand-crafted out of the box.",
                "David Lindholm",
                "Design Systems Lead",
                5,
                Tone::Success,
            ),
            Testimonial::new(
                "Having composed Auth, Dashboard, AI Workspace, and CTA blocks saved us months.",
                "Sora Takahashi",
                "Founder, Studio Lab",
                5,
                Tone::Warning,
            ),
        ],
    )
    .build(cx);

    let faq = section(
        "FaqAccordion (landdding.com / wedoflow.com / modulify.ai)",
        "Smooth spring-animated Q&A section with rotating chevron indicators.",
        FaqAccordion::new(
            "sc-faq",
            [
                FaqItem::new(
                    "native",
                    "Is weft-kit a native Rust UI framework or a webview wrapper?",
                    "100% native Rust rendered directly on GPU (Metal on macOS, wgpu on Linux/Windows) with zero HTML, CSS, or Chromium runtime.",
                ),
                FaqItem::new(
                    "themes",
                    "Do all composed blocks adapt automatically to Zinc, Penta, and Classic themes?",
                    "Yes. Every color, border, radius, typography step, and motion curve is read live from Cx::theme() so dark/light and accent changes propagate immediately.",
                ),
                FaqItem::new(
                    "a11y",
                    "Are keyboard navigation and screen readers built in?",
                    "Every interactive part exposes semantic roles, labels, states, focus rings, and roving keyboard navigation tested in headless integration tests.",
                ),
            ],
            s.sc_faq_open.clone(),
        )
        .on_toggle(|k: &mut Kit, _, id| {
            if k.sc_faq_open.as_deref() == Some(id.as_str()) {
                k.sc_faq_open = None;
            } else {
                k.sc_faq_open = Some(id.clone());
            }
            k.sc_note = format!("FAQ toggled: {id}");
        })
        .build(cx),
    );

    let centered_cta = CtaBanner::new(
        "sc-cta-center",
        "Open source",
        "Start shipping native Rust interfaces today.",
        "Explore all 31 gallery pages, test live themes, and compose your own desktop app.",
        "Start with Weft",
    )
    .layout(CtaLayout::Centered)
    .secondary_cta("View GitHub")
    .bullets(["No runtime bloat", "170+ components", "Zero unsafe"])
    .on_primary(|k: &mut Kit, _| k.sc_note = "Centered CTA: Get started".into())
    .on_secondary(|k: &mut Kit, _| k.sc_note = "Centered CTA: View GitHub".into())
    .build(cx);

    let footer = FooterBlock::new(
        "sc-footer",
        "Weft Studio",
        "Pure-Rust 120 Hz native UI engine and component kit.",
        [
            FooterColumn::new(
                "Product",
                ["Components", "Templates", "Themes", "Changelog"],
            ),
            FooterColumn::new(
                "Resources",
                ["Documentation", "Icons", "Benchmarks", "GitHub"],
            ),
            FooterColumn::new("Community", ["Showcase", "Discord", "Sponsors", "License"]),
        ],
    )
    .on_link(|k: &mut Kit, _, lbl| k.sc_note = format!("Footer link: {lbl}"))
    .build(cx);

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(split_cta)
        .child(logos)
        .child(split_tour)
        .child(directory)
        .child(deck)
        .child(testimonials)
        .child(faq)
        .child(centered_cta)
        .child(footer)
        .child(readout(
            t,
            "sc-note",
            if s.sc_note.is_empty() {
                "Interact with any showcase, directory, slide deck, FAQ, or CTA block above".into()
            } else {
                s.sc_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
