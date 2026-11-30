//! Replaced elements and form controls as layout leaves: `img` (intrinsic size
//! from the registered image or `width`/`height` attrs), `input` (text,
//! password, search, email, number, checkbox, radio, range), `textarea`
//! (`rows`/`cols`; `data-autosize` grows with content up to max-height),
//! `select`, `progress`.
//!
//! OWNER: inline agent. Called by `layout.rs` (layout agent).

use taffy::{AvailableSpace, Size as TSize};
use weft_base::{Size, TextWrap};
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

use crate::inline::text_style_of;
use crate::{NodeId, Ui};

/// A snapshot of everything the measure function needs about one replaced element.
#[derive(Clone, Debug)]
pub(crate) struct ReplacedInfo {
    /// Preferred content-box size when `width`/`height` are `auto` (excluding padding/border).
    pub natural: Size,
    /// width / height ratio to keep when only one dimension is given (images); `None` for controls.
    pub ratio: Option<f32>,
    /// A textarea whose height follows its text (`data-autosize`): `measure_replaced` re-measures the text.
    pub autosize: bool,
    pub(crate) text: Option<String>,
    pub(crate) style: Option<TextStyle>,
    pub(crate) line_height: f32,
    pub(crate) min_rows: u32,
}

/// Whether the tag is replaced content handled here.
pub(crate) fn is_replaced_tag(tag: &str) -> bool {
    matches!(tag, "img" | "input" | "textarea" | "select" | "progress")
}

fn parse_dimension_attr(s: &str) -> Option<f32> {
    let s = s.trim().trim_end_matches("px").trim();
    s.parse::<f32>().ok().filter(|&v| v >= 0.0)
}

fn parse_u32_attr(s: &str) -> Option<u32> {
    s.trim().parse::<u32>().ok().filter(|&v| v > 0)
}

impl Ui {
    fn element_text_style(&self, node: NodeId) -> TextStyle {
        self.style_of(node)
            .map_or_else(TextStyle::default, text_style_of)
    }

    fn measure_char_width(&mut self, style: &TextStyle) -> f32 {
        let size = self.fonts.measure(
            "0",
            &[TextRun {
                range: 0..1,
                style: style.clone(),
            }],
            &LayoutOptions::default(),
        );
        if size.w > 0.0 {
            size.w
        } else {
            style.size * 0.6
        }
    }

    /// Builds the snapshot for `node` (None if it is not a replaced element).
    /// Reads attributes, computed style (font, padding, box-sizing), the image store and the form value.
    pub(crate) fn replaced_info(&mut self, node: NodeId) -> Option<ReplacedInfo> {
        let el = self.dom.element(node)?;
        let tag = el.tag.clone();
        if !is_replaced_tag(&tag) {
            return None;
        }

        match tag.as_str() {
            "img" => {
                let el = self.dom.element(node)?;
                let src = el.attr("src");
                let intrinsic = src.and_then(|s| self.images.intrinsic(s));
                let width_attr = el.attr("width").and_then(parse_dimension_attr);
                let height_attr = el.attr("height").and_then(parse_dimension_attr);

                let natural = if let Some(intr) = intrinsic {
                    intr
                } else if let (Some(w), Some(h)) = (width_attr, height_attr) {
                    Size::new(w, h)
                } else if let Some(w) = width_attr {
                    Size::new(w, 0.0)
                } else if let Some(h) = height_attr {
                    Size::new(0.0, h)
                } else {
                    Size::ZERO
                };

                let ratio = if natural.h > 0.0 && natural.w > 0.0 {
                    Some(natural.w / natural.h)
                } else if let (Some(w), Some(h)) = (width_attr, height_attr) {
                    if h > 0.0 { Some(w / h) } else { None }
                } else {
                    None
                };

                Some(ReplacedInfo {
                    natural,
                    ratio,
                    autosize: false,
                    text: None,
                    style: None,
                    line_height: 0.0,
                    min_rows: 0,
                })
            }
            "input" => {
                let el = self.dom.element(node)?;
                let input_type = el.attr("type").unwrap_or("text").to_ascii_lowercase();
                match input_type.as_str() {
                    "checkbox" | "radio" => Some(ReplacedInfo {
                        natural: Size::new(13.0, 13.0),
                        ratio: None,
                        autosize: false,
                        text: None,
                        style: None,
                        line_height: 13.0,
                        min_rows: 0,
                    }),
                    "range" => Some(ReplacedInfo {
                        natural: Size::new(129.0, 16.0),
                        ratio: None,
                        autosize: false,
                        text: None,
                        style: None,
                        line_height: 16.0,
                        min_rows: 0,
                    }),
                    "hidden" => Some(ReplacedInfo {
                        natural: Size::ZERO,
                        ratio: None,
                        autosize: false,
                        text: None,
                        style: None,
                        line_height: 0.0,
                        min_rows: 0,
                    }),
                    _ => {
                        let size_attr = el.attr("size").and_then(parse_u32_attr).unwrap_or(20);
                        let text_style = self.element_text_style(node);
                        let zero_w = self.measure_char_width(&text_style);
                        let width = size_attr as f32 * zero_w;
                        let line_height = text_style.line_height.unwrap_or(text_style.size * 1.2);
                        Some(ReplacedInfo {
                            natural: Size::new(width, line_height),
                            ratio: None,
                            autosize: false,
                            text: None,
                            style: Some(text_style),
                            line_height,
                            min_rows: 1,
                        })
                    }
                }
            }
            "textarea" => {
                let el = self.dom.element(node)?;
                let cols = el.attr("cols").and_then(parse_u32_attr).unwrap_or(20);
                let rows = el.attr("rows").and_then(parse_u32_attr).unwrap_or(2);
                let autosize = el.attr("data-autosize").is_some();
                let text_style = self.element_text_style(node);
                let zero_w = self.measure_char_width(&text_style);
                let width = cols as f32 * zero_w;
                let line_height = text_style.line_height.unwrap_or(text_style.size * 1.2);
                let height = line_height * rows as f32;
                let text = if autosize {
                    self.form_display_text(node).or_else(|| Some(String::new()))
                } else {
                    None
                };
                Some(ReplacedInfo {
                    natural: Size::new(width, height),
                    ratio: None,
                    autosize,
                    text,
                    style: Some(text_style),
                    line_height,
                    min_rows: rows,
                })
            }
            "select" => {
                let text_style = self.element_text_style(node);
                let line_height = text_style.line_height.unwrap_or(text_style.size * 1.2);
                let mut widest = 0.0f32;
                let children: Vec<NodeId> = self.dom.children(node).to_vec();
                for child in children {
                    if self.dom.tag(child) == Some("option") {
                        let mut label = String::new();
                        for &gc in self.dom.children(child) {
                            if let Some(t) = self.dom.text(gc) {
                                label.push_str(t);
                            }
                        }
                        let trimmed = label.trim();
                        if !trimmed.is_empty() {
                            let w = self
                                .fonts
                                .measure(
                                    trimmed,
                                    &[TextRun {
                                        range: 0..trimmed.len(),
                                        style: text_style.clone(),
                                    }],
                                    &LayoutOptions::default(),
                                )
                                .w;
                            widest = widest.max(w);
                        }
                    }
                }
                let width = widest + 24.0;
                Some(ReplacedInfo {
                    natural: Size::new(width, line_height),
                    ratio: None,
                    autosize: false,
                    text: None,
                    style: Some(text_style),
                    line_height,
                    min_rows: 1,
                })
            }
            "progress" => {
                let el = self.dom.element(node)?;
                let width = el
                    .attr("width")
                    .and_then(parse_dimension_attr)
                    .unwrap_or(160.0);
                let height = el
                    .attr("height")
                    .and_then(parse_dimension_attr)
                    .unwrap_or(8.0);
                Some(ReplacedInfo {
                    natural: Size::new(width, height),
                    ratio: None,
                    autosize: false,
                    text: None,
                    style: None,
                    line_height: height,
                    min_rows: 0,
                })
            }
            _ => None,
        }
    }
}

/// Taffy measure function body: content-box size for the given known size / available space.
pub(crate) fn measure_replaced(
    fonts: &mut FontSystem,
    info: &ReplacedInfo,
    known: TSize<Option<f32>>,
    avail: TSize<AvailableSpace>,
) -> TSize<f32> {
    if info.autosize {
        let width = known.width.unwrap_or(info.natural.w);
        let layout_w = known
            .width
            .or(match avail.width {
                AvailableSpace::Definite(w) => Some(w),
                _ => None,
            })
            .unwrap_or(info.natural.w);

        let height = if let Some(kh) = known.height {
            kh
        } else {
            let text = info.text.as_deref().unwrap_or("");
            let style = info.style.clone().unwrap_or_default();
            let min_h = info.line_height * info.min_rows.max(1) as f32;
            if text.is_empty() {
                min_h
            } else {
                let layout = fonts.layout(
                    text,
                    &[TextRun {
                        range: 0..text.len(),
                        style,
                    }],
                    &LayoutOptions {
                        max_width: Some(layout_w.max(0.0)),
                        wrap: TextWrap::Word,
                        ..Default::default()
                    },
                );
                layout.size.h.max(min_h)
            }
        };
        return TSize { width, height };
    }

    match (known.width, known.height) {
        (Some(kw), Some(kh)) => TSize {
            width: kw,
            height: kh,
        },
        (Some(kw), None) => {
            let height = if let Some(r) = info.ratio {
                if r > 0.0 { kw / r } else { info.natural.h }
            } else {
                info.natural.h
            };
            TSize { width: kw, height }
        }
        (None, Some(kh)) => {
            let width = if let Some(r) = info.ratio {
                if r > 0.0 { kh * r } else { info.natural.w }
            } else {
                info.natural.w
            };
            TSize { width, height: kh }
        }
        (None, None) => TSize {
            width: info.natural.w,
            height: info.natural.h,
        },
    }
}
