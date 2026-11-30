//! Style sheet parsing: rules, nesting, `@media`, `@supports`, `@layer`,
//! `@keyframes`, `@font-face`. Bad rules and declarations are skipped and reported.

use std::sync::Arc;

use cssparser::{
    AtRuleParser, BasicParseErrorKind, CowRcStr, DeclarationParser, ParseError as CssErr,
    ParseErrorKind, Parser, ParserState, QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser,
    SourceLocation, StyleSheetParser, Token,
};
use weft_base::Easing;

use crate::decl::{Decl, parse_declaration, scan_value};
use crate::media::{MediaList, supports};
use crate::selector::SelectorSet;
use crate::value::{self, PResult};
use crate::{DeclarationBlock, FontFace, FontSource, Keyframe, Keyframes, ParseError};

/// One style rule: a selector list and one run of declarations.
pub(crate) struct StyleRule {
    pub selectors: SelectorSet,
    /// Selector text for inspectors (nested rules show the resolved form).
    pub selector_text: String,
    pub block: DeclarationBlock,
    /// Full dotted layer path, `None` when unlayered.
    pub layer: Option<Arc<str>>,
    /// Every enclosing `@media` must match.
    pub media: Vec<Arc<MediaList>>,
}

/// Everything parsed from one sheet.
#[derive(Default)]
pub(crate) struct SheetData {
    pub rules: Vec<StyleRule>,
    pub keyframes: Vec<Keyframes>,
    pub font_faces: Vec<FontFace>,
    /// Layer paths in order of first appearance (ancestors before descendants).
    pub layers: Vec<String>,
}

type PErr = CssErr<String>;

fn perr(msg: impl Into<String>) -> PErr {
    CssErr::custom(msg.into())
}

fn describe(e: &PErr, slice: &str) -> String {
    match &e.kind {
        ParseErrorKind::Custom(m) => m.clone(),
        ParseErrorKind::Basic(BasicParseErrorKind::AtRuleInvalid) => "invalid at-rule".to_string(),
        ParseErrorKind::Basic(_) => {
            let s: String = slice.trim().chars().take(60).collect();
            format!("invalid syntax near `{s}`")
        }
    }
}

enum AtPrelude {
    Media(MediaList),
    Supports(bool),
    Layer(Vec<String>),
    Keyframes(String),
    FontFace,
}

struct Ctx<'s> {
    sheet: &'s str,
    sheet_id: u32,
    data: SheetData,
    errors: Vec<ParseError>,
    layer: Option<Arc<str>>,
    media: Vec<Arc<MediaList>>,
    anon: u32,
}

/// Parses a whole sheet.
pub(crate) fn parse_sheet(name: &str, sheet_id: u32, css: &str) -> (SheetData, Vec<ParseError>) {
    let mut ctx = Ctx {
        sheet: name,
        sheet_id,
        data: SheetData::default(),
        errors: Vec::new(),
        layer: None,
        media: Vec::new(),
        anon: 0,
    };
    let mut input = Parser::new(css);
    ctx.parse_rules(&mut input);
    (ctx.data, ctx.errors)
}

/// Parses a declaration list (`style=""`); invalid declarations are dropped.
pub(crate) fn parse_declaration_list(css: &str) -> Vec<Decl> {
    let mut input = Parser::new(css);
    let mut p = ListP { decls: Vec::new() };
    for _ in RuleBodyParser::new(&mut input, &mut p) {}
    p.decls
}

impl Ctx<'_> {
    fn report(&mut self, e: &PErr, slice: &str, loc: SourceLocation) {
        let message = describe(e, slice);
        self.report_msg(message, loc);
    }

    fn report_msg(&mut self, message: String, loc: SourceLocation) {
        self.errors.push(ParseError {
            sheet: self.sheet.to_string(),
            line: loc.line + 1,
            column: loc.column,
            message,
        });
    }

    fn parse_rules(&mut self, input: &mut Parser<'_>) {
        let mut it = StyleSheetParser::new(input, self);
        while let Some(r) = it.next() {
            if let Err((e, slice, loc)) = r {
                it.parser.report(&e, slice, loc);
            }
        }
    }

    /// Registers a layer (and its ancestors) and returns its full path.
    fn declare_layer(&mut self, rel: &str) -> Arc<str> {
        let full = match &self.layer {
            Some(cur) => format!("{cur}.{rel}"),
            None => rel.to_string(),
        };
        let mut acc = String::new();
        for (i, part) in full.split('.').enumerate() {
            if i > 0 {
                acc.push('.');
            }
            acc.push_str(part);
            if !self.data.layers.contains(&acc) {
                self.data.layers.push(acc.clone());
            }
        }
        full.into()
    }

    fn parse_keyframes(&mut self, name: String, input: &mut Parser<'_>) {
        let mut kp = KfP {
            frames: Vec::new(),
            errors: Vec::new(),
        };
        {
            let mut it = StyleSheetParser::new(input, &mut kp);
            while let Some(r) = it.next() {
                if let Err((e, slice, loc)) = r {
                    let msg = describe(&e, slice);
                    it.parser.errors.push((msg, loc));
                }
            }
        }
        for (msg, loc) in kp.errors {
            self.report_msg(msg, loc);
        }
        let mut frames = kp.frames;
        frames.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        self.data.keyframes.push(Keyframes { name, frames });
    }

    fn parse_font_face(&mut self, input: &mut Parser<'_>, loc: SourceLocation) {
        let mut fp = FaceP {
            family: None,
            src: Vec::new(),
            weight: (400, 400),
            italic: false,
        };
        {
            let it = RuleBodyParser::new(input, &mut fp);
            for r in it {
                if let Err((e, slice, l)) = r {
                    self.report(&e, slice, l);
                }
            }
        }
        match fp.family {
            Some(family) if !fp.src.is_empty() => self.data.font_faces.push(FontFace {
                family,
                src: fp.src,
                weight: fp.weight,
                italic: fp.italic,
            }),
            _ => self.report_msg("@font-face needs font-family and src".into(), loc),
        }
    }

    fn style_rule_body(&mut self, sel: SelectorSet, text: String, input: &mut Parser<'_>) {
        let mut body = BodyP {
            ctx: self,
            sel,
            text,
            segment: Vec::new(),
        };
        body.run(input);
        body.flush();
    }
}

fn parse_layer_names(p: &mut Parser<'_>) -> PResult<Vec<String>> {
    p.skip_whitespace();
    if p.is_exhausted() {
        return Ok(Vec::new());
    }
    p.parse_comma_separated(|p| {
        let mut name = p.expect_ident()?.to_string();
        loop {
            let st = p.state();
            match p.next_including_whitespace() {
                Ok(Token::Delim('.')) => match p.next_including_whitespace()?.clone() {
                    Token::Ident(part) => {
                        name.push('.');
                        name.push_str(&part);
                    }
                    _ => return value::err(),
                },
                _ => {
                    p.reset(&st);
                    break;
                }
            }
        }
        Ok(name)
    })
}

fn parse_at_prelude(name: &str, input: &mut Parser<'_>, nested: bool) -> Result<AtPrelude, PErr> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "media" => MediaList::parse(input)
            .map(AtPrelude::Media)
            .map_err(|_| perr("invalid @media query")),
        "supports" => supports(input)
            .map(AtPrelude::Supports)
            .map_err(|_| perr("invalid @supports condition")),
        _ if nested => Err(perr(format!("@{lower} is not allowed inside a style rule"))),
        "layer" => parse_layer_names(input)
            .map(AtPrelude::Layer)
            .map_err(|_| perr("invalid @layer name")),
        "keyframes" | "-webkit-keyframes" => {
            let n = value::ident_or_string(input).map_err(|_| perr("invalid @keyframes name"))?;
            Ok(AtPrelude::Keyframes(n))
        }
        "font-face" => Ok(AtPrelude::FontFace),
        "import" => Err(perr("@import is not supported")),
        _ => Err(perr(format!("unsupported at-rule @{lower}"))),
    }
}

fn skip_all(input: &mut Parser<'_>) {
    while input.next().is_ok() {}
}

impl<'i> AtRuleParser<'i> for Ctx<'_> {
    type Prelude = (AtPrelude, SourceLocation);
    type AtRule = ();
    type Error = String;

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, PErr> {
        let loc = input.current_source_location();
        Ok((parse_at_prelude(&name, input, false)?, loc))
    }

    fn rule_without_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
    ) -> Result<(), ()> {
        match prelude.0 {
            AtPrelude::Layer(names) if !names.is_empty() => {
                for n in names {
                    self.declare_layer(&n);
                }
                Ok(())
            }
            _ => Err(()),
        }
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), PErr> {
        let (prelude, loc) = prelude;
        match prelude {
            AtPrelude::Media(list) => {
                self.media.push(Arc::new(list));
                self.parse_rules(input);
                self.media.pop();
            }
            AtPrelude::Supports(true) => self.parse_rules(input),
            AtPrelude::Supports(false) => skip_all(input),
            AtPrelude::Layer(names) => {
                let rel = match names.len() {
                    0 => {
                        self.anon += 1;
                        format!("\u{1}anon{}_{}", self.sheet_id, self.anon)
                    }
                    1 => names.into_iter().next().unwrap_or_default(),
                    _ => {
                        skip_all(input);
                        return Err(perr("a @layer block takes at most one name"));
                    }
                };
                let full = self.declare_layer(&rel);
                let saved = self.layer.replace(full);
                self.parse_rules(input);
                self.layer = saved;
            }
            AtPrelude::Keyframes(name) => self.parse_keyframes(name, input),
            AtPrelude::FontFace => self.parse_font_face(input, loc),
        }
        Ok(())
    }
}

impl<'i> QualifiedRuleParser<'i> for Ctx<'_> {
    type Prelude = (SelectorSet, String);
    type QualifiedRule = ();
    type Error = String;

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<Self::Prelude, PErr> {
        let start = input.position();
        let set = SelectorSet::parse(input, None).map_err(perr)?;
        let text = input.slice_from(start).trim().to_string();
        Ok((set, text))
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), PErr> {
        self.style_rule_body(prelude.0, prelude.1, input);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Style rule bodies (declarations + nested rules)

struct BodyP<'a, 'c> {
    ctx: &'a mut Ctx<'c>,
    sel: SelectorSet,
    text: String,
    segment: Vec<Decl>,
}

impl BodyP<'_, '_> {
    fn run(&mut self, input: &mut Parser<'_>) {
        let mut it = RuleBodyParser::new(input, self);
        while let Some(r) = it.next() {
            if let Err((e, slice, loc)) = r {
                it.parser.ctx.report(&e, slice, loc);
            }
        }
    }

    /// Emits the declarations gathered so far as one rule.
    fn flush(&mut self) {
        if self.segment.is_empty() {
            return;
        }
        let decls = std::mem::take(&mut self.segment);
        self.ctx.data.rules.push(StyleRule {
            selectors: self.sel.clone(),
            selector_text: self.text.clone(),
            block: DeclarationBlock {
                decls: Arc::new(decls),
            },
            layer: self.ctx.layer.clone(),
            media: self.ctx.media.clone(),
        });
    }
}

/// Selector text of a nested rule with `&` replaced by its parent.
fn nested_text(parent: &str, child: &str) -> String {
    if child.contains('&') {
        child.replace('&', &format!(":is({parent})"))
    } else {
        format!("{parent} {child}")
    }
}

impl<'i> DeclarationParser<'i> for BodyP<'_, '_> {
    type Declaration = ();
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<(), PErr> {
        let d = parse_declaration(&name, input).map_err(perr)?;
        self.segment.push(d);
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for BodyP<'_, '_> {
    type Prelude = AtPrelude;
    type AtRule = ();
    type Error = String;

    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<AtPrelude, PErr> {
        parse_at_prelude(&name, input, true)
    }

    fn parse_block(
        &mut self,
        prelude: AtPrelude,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), PErr> {
        let (media, run) = match prelude {
            AtPrelude::Media(list) => (Some(Arc::new(list)), true),
            AtPrelude::Supports(ok) => (None, ok),
            _ => (None, false),
        };
        if !run {
            skip_all(input);
            return Ok(());
        }
        self.flush();
        let pushed = media.is_some();
        if let Some(m) = media {
            self.ctx.media.push(m);
        }
        let mut inner = BodyP {
            ctx: &mut *self.ctx,
            sel: self.sel.clone(),
            text: self.text.clone(),
            segment: Vec::new(),
        };
        inner.run(input);
        inner.flush();
        if pushed {
            self.ctx.media.pop();
        }
        Ok(())
    }
}

impl<'i> QualifiedRuleParser<'i> for BodyP<'_, '_> {
    type Prelude = (SelectorSet, String);
    type QualifiedRule = ();
    type Error = String;

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<Self::Prelude, PErr> {
        let start = input.position();
        let set = SelectorSet::parse(input, Some(&self.sel)).map_err(perr)?;
        let text = nested_text(&self.text, input.slice_from(start).trim());
        Ok((set, text))
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), PErr> {
        self.flush();
        self.ctx.style_rule_body(prelude.0, prelude.1, input);
        Ok(())
    }
}

impl<'i> RuleBodyItemParser<'i, (), String> for BodyP<'_, '_> {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------
// Declaration lists without rules (`style=""`)

struct ListP {
    decls: Vec<Decl>,
}

impl<'i> DeclarationParser<'i> for ListP {
    type Declaration = ();
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<(), PErr> {
        let d = parse_declaration(&name, input).map_err(perr)?;
        self.decls.push(d);
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for ListP {
    type Prelude = ();
    type AtRule = ();
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for ListP {
    type Prelude = ();
    type QualifiedRule = ();
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, (), String> for ListP {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// @keyframes

struct KfP {
    frames: Vec<Keyframe>,
    errors: Vec<(String, SourceLocation)>,
}

impl<'i> AtRuleParser<'i> for KfP {
    type Prelude = ();
    type AtRule = ();
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for KfP {
    type Prelude = Vec<f32>;
    type QualifiedRule = ();
    type Error = String;

    fn parse_prelude(&mut self, input: &mut Parser<'i>) -> Result<Vec<f32>, PErr> {
        input
            .parse_comma_separated(|p| match p.next()?.clone() {
                Token::Ident(id) if id.eq_ignore_ascii_case("from") => Ok(0.0),
                Token::Ident(id) if id.eq_ignore_ascii_case("to") => Ok(1.0),
                Token::Percentage { unit_value, .. } if (0.0..=1.0).contains(&unit_value) => {
                    Ok(unit_value)
                }
                _ => value::err(),
            })
            .map_err(|_| perr("invalid keyframe selector"))
    }

    fn parse_block(
        &mut self,
        offsets: Vec<f32>,
        _start: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<(), PErr> {
        let mut kd = KfDecl {
            decls: Vec::new(),
            easing: None,
        };
        {
            let it = RuleBodyParser::new(input, &mut kd);
            for r in it {
                if let Err((e, slice, loc)) = r {
                    self.errors.push((describe(&e, slice), loc));
                }
            }
        }
        let block = DeclarationBlock {
            decls: Arc::new(kd.decls),
        };
        for offset in offsets {
            self.frames.push(Keyframe {
                offset,
                easing: kd.easing,
                block: block.clone(),
            });
        }
        Ok(())
    }
}

struct KfDecl {
    decls: Vec<Decl>,
    easing: Option<Easing>,
}

impl<'i> DeclarationParser<'i> for KfDecl {
    type Declaration = ();
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<(), PErr> {
        if name.eq_ignore_ascii_case("animation-timing-function") {
            let (text, _, _) = scan_value(input);
            let mut p = Parser::new(&text);
            let e = value::easing(&mut p)
                .map_err(|_| perr(format!("invalid timing function `{text}`")))?;
            self.easing = Some(e);
            return Ok(());
        }
        let d = parse_declaration(&name, input).map_err(perr)?;
        // `!important` declarations in keyframes are ignored (CSS Animations).
        if !d.important {
            self.decls.push(d);
        }
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for KfDecl {
    type Prelude = ();
    type AtRule = ();
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for KfDecl {
    type Prelude = ();
    type QualifiedRule = ();
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, (), String> for KfDecl {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// @font-face

struct FaceP {
    family: Option<String>,
    src: Vec<FontSource>,
    weight: (u16, u16),
    italic: bool,
}

fn font_weight_value(p: &mut Parser<'_>) -> PResult<u16> {
    let t = p.next()?.clone();
    match t {
        Token::Number { value, .. } if (1.0..=1000.0).contains(&value) => Ok(value.round() as u16),
        Token::Ident(id) if id.eq_ignore_ascii_case("normal") => Ok(400),
        Token::Ident(id) if id.eq_ignore_ascii_case("bold") => Ok(700),
        _ => value::err(),
    }
}

fn font_source(p: &mut Parser<'_>) -> PResult<FontSource> {
    let t = p.next()?.clone();
    let src = match t {
        Token::UnquotedUrl(u) => FontSource::Url(u.to_string()),
        Token::Function(name) if name.eq_ignore_ascii_case("url") => FontSource::Url(
            p.parse_nested_block(|p| Ok::<_, CssErr<()>>(p.expect_string()?.to_string()))?,
        ),
        Token::Function(name) if name.eq_ignore_ascii_case("local") => {
            FontSource::Local(p.parse_nested_block(|p| {
                let mut parts: Vec<String> = Vec::new();
                while let Ok(t) = p.next().cloned() {
                    match t {
                        Token::QuotedString(s) | Token::Ident(s) => parts.push(s.to_string()),
                        _ => return value::err(),
                    }
                }
                if parts.is_empty() {
                    value::err()
                } else {
                    Ok(parts.join(" "))
                }
            })?)
        }
        _ => return value::err(),
    };
    // `format(...)` and `tech(...)` hints are ignored.
    while let Ok(t) = p.next().cloned() {
        match t {
            Token::Function(_) => {
                p.parse_nested_block(|p| {
                    skip_all(p);
                    Ok::<_, CssErr<()>>(())
                })?;
            }
            _ => return value::err(),
        }
    }
    Ok(src)
}

impl<'i> DeclarationParser<'i> for FaceP {
    type Declaration = ();
    type Error = String;

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _start: &ParserState,
    ) -> Result<(), PErr> {
        let bad = |what: &str| perr(format!("invalid {what} in @font-face"));
        match name.to_ascii_lowercase().as_str() {
            "font-family" => {
                let mut parts: Vec<String> = Vec::new();
                while let Ok(t) = input.next().cloned() {
                    match t {
                        Token::QuotedString(s) | Token::Ident(s) => parts.push(s.to_string()),
                        _ => return Err(bad("font-family")),
                    }
                }
                if parts.is_empty() {
                    return Err(bad("font-family"));
                }
                self.family = Some(parts.join(" "));
            }
            "src" => {
                let list = input
                    .parse_comma_separated(|p| {
                        let s = font_source(p)?;
                        Ok::<_, CssErr<()>>(s)
                    })
                    .map_err(|_| bad("src"))?;
                self.src = list;
            }
            "font-weight" => {
                let lo = font_weight_value(input).map_err(|_| bad("font-weight"))?;
                let hi = input.try_parse(font_weight_value).unwrap_or(lo);
                self.weight = (lo.min(hi), lo.max(hi));
            }
            "font-style" => {
                let id = input
                    .expect_ident()
                    .map_err(|_| bad("font-style"))?
                    .to_ascii_lowercase();
                self.italic = match id.as_str() {
                    "normal" => false,
                    "italic" | "oblique" => true,
                    _ => return Err(bad("font-style")),
                };
                skip_all(input);
            }
            _ => skip_all(input),
        }
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for FaceP {
    type Prelude = ();
    type AtRule = ();
    type Error = String;
}

impl<'i> QualifiedRuleParser<'i> for FaceP {
    type Prelude = ();
    type QualifiedRule = ();
    type Error = String;
}

impl<'i> RuleBodyItemParser<'i, (), String> for FaceP {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}
