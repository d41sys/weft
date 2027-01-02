//! Turns a display list into an ordered list of GPU steps (render passes and texture copies).
//!
//! Painter's order is the command order. Instances of the same pipeline and bindings merge into one
//! instanced draw where that cannot be seen (see `batch`). Layers render into pooled offscreen textures; a layer's
//! parent clips are applied when it is composited, so a layer's own content starts with no clips.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use weft_base::{BlendMode, Color, Edges, Point, Projective, Radii, Rect, Size, Transform};
use weft_text::{FontSystem, GlyphRasterKey, TextLayout};

use crate::atlas::{Atlas, Images};
use crate::batch::{Batch, Draw, Room};
use crate::damage::text_box;
use crate::drawn::{LayerEffect, LayerPicture};
use crate::filters::{self, ColorMatrix, Step as Fx};
use crate::gpu::{
    ClipSet, CompInst, FxInst, GlyphInst, Gpu, ImageInst, MAX_CLIPS, Pipe, Pool, PrimInst,
    StagingPool,
};
use crate::kept::{Earlier, Kept, KeptLayer, KeptSheet, can_keep};
use crate::masks::Masks;
use crate::path::Path;
use crate::placed::{Key, Placed, PlacedTexts, Stretch};
use crate::raster::{self, PixelRect};
use crate::{
    BorderKind, Cmd, DisplayList, FillRule, GradientStop, ImageData, Layer, Paint, PathFill,
    PathStroke,
};

/// Integer pixel rectangle, half-open.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn w(&self) -> u32 {
        (i64::from(self.x1) - i64::from(self.x0)).clamp(0, i64::from(u32::MAX)) as u32
    }

    pub fn h(&self) -> u32 {
        (i64::from(self.y1) - i64::from(self.y0)).clamp(0, i64::from(u32::MAX)) as u32
    }

    pub fn intersect(&self, o: &IRect) -> IRect {
        IRect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }

    pub fn union(&self, o: &IRect) -> IRect {
        IRect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    pub fn outset(&self, d: i32) -> IRect {
        IRect {
            x0: self.x0.saturating_sub(d),
            y0: self.y0.saturating_sub(d),
            x1: self.x1.saturating_add(d),
            y1: self.y1.saturating_add(d),
        }
    }

    pub fn round_out(r: &Rect) -> IRect {
        if r.x.is_nan() || r.y.is_nan() || r.w.is_nan() || r.h.is_nan() {
            return IRect {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            };
        }
        IRect {
            x0: r.x.floor() as i32,
            y0: r.y.floor() as i32,
            x1: r.right().ceil() as i32,
            y1: r.bottom().ceil() as i32,
        }
    }

    pub fn round(r: &Rect) -> IRect {
        if r.x.is_nan() || r.y.is_nan() || r.w.is_nan() || r.h.is_nan() {
            return IRect {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            };
        }
        IRect {
            x0: r.x.round() as i32,
            y0: r.y.round() as i32,
            x1: r.right().round() as i32,
            y1: r.bottom().round() as i32,
        }
    }

    pub fn to_rect(self) -> Rect {
        Rect::new(
            self.x0 as f32,
            self.y0 as f32,
            (i64::from(self.x1) - i64::from(self.x0)).max(0) as f32,
            (i64::from(self.y1) - i64::from(self.y0)).max(0) as f32,
        )
    }
}

/// Safe texture dimension clamp: guards `NaN` (which `f32::clamp` passes through as `0`) to `1`.
fn clamp_dim(v: f32, max: u32) -> u32 {
    if v.is_nan() {
        1
    } else {
        v.clamp(1.0, max.max(1) as f32) as u32
    }
}

/// Safe integer pixel reach for backdrop filter expansion, bounded by target dimensions.
fn backdrop_reach(outset_logical: f32, scale: f32, pw: u32, ph: u32) -> i32 {
    let max_reach = pw.max(ph).min((i32::MAX / 4) as u32) as i32;
    if !outset_logical.is_finite() || !scale.is_finite() || outset_logical <= 0.0 || scale <= 0.0 {
        return 0;
    }
    let px = f64::from(outset_logical) * f64::from(scale);
    if !px.is_finite() {
        return max_reach;
    }
    px.ceil().clamp(0.0, f64::from(max_reach)) as i32
}

/// Downsample factor, padding, and pre-downsample texture extents for a Gaussian blur,
/// guaranteed overflow-free and bounded by `max_dim`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlurPlan {
    sigma: f32,
    factor: u32,
    pad: u32,
    dims: (u32, u32),
}

fn blur_plan(
    img_w: u32,
    img_h: u32,
    img_ts: f32,
    sigma_l: f32,
    clamp: bool,
    max_dim: u32,
) -> Option<BlurPlan> {
    if !sigma_l.is_finite()
        || !img_ts.is_finite()
        || sigma_l <= 0.0
        || img_ts <= 0.0
        || img_w == 0
        || img_h == 0
        || max_dim == 0
    {
        return None;
    }
    let sigma_src = f64::from(sigma_l) * f64::from(img_ts);
    if !sigma_src.is_finite() || sigma_src < 0.05 {
        return None;
    }
    let mut sigma = sigma_src;
    let mut factor = 1u32;
    while sigma > 4.0 && factor < 32 && factor.saturating_mul(2) <= max_dim {
        sigma *= 0.5;
        factor *= 2;
    }
    // Cap per-pass kernel sigma at downsampled resolution so huge finite sigmas cannot TDR the GPU.
    let sigma = sigma.min(64.0) as f32;
    let f64_u = u64::from(factor);
    let max_aligned = (u64::from(max_dim) / f64_u) * f64_u;
    if max_aligned < f64_u {
        return None;
    }
    let pad = if clamp {
        0u32
    } else {
        let room = max_aligned.saturating_sub(u64::from(img_w.max(img_h)));
        let max_pad = (room / 2 / f64_u) * f64_u;
        let raw = (3.0 * sigma_src).ceil().clamp(0.0, max_pad as f64) as u64;
        let aligned = raw.saturating_add(1).div_ceil(f64_u).saturating_mul(f64_u);
        aligned.min(max_pad) as u32
    };
    let dim = |size: u32| -> u32 {
        let total = u64::from(size).saturating_add(2u64.saturating_mul(u64::from(pad)));
        let aligned = total.div_ceil(f64_u).saturating_mul(f64_u);
        aligned.clamp(f64_u, max_aligned) as u32
    };
    Some(BlurPlan {
        sigma,
        factor,
        pad,
        dims: (dim(img_w), dim(img_h)),
    })
}

/// The group-1 bind group a draw needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Bind {
    None,
    Page(usize),
    Image(u64),
    Tex(usize),
    Adv(usize),
    /// The coverage mask of a path, by its key.
    Mask(u64),
}

pub(crate) enum Step {
    Pass {
        target: usize,
        clear: Option<[f64; 4]>,
        draws: Vec<Draw>,
    },
    Copy {
        src: usize,
        dst: usize,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
    Effect {
        effect: Box<LayerEffect>,
        picture: LayerPicture,
        src: usize,
        dst: usize,
    },
}

/// Buffers kept for the draws of the next frame.
const SPARE: usize = 256;

fn glyph_pipe(color: bool) -> Pipe {
    if color {
        Pipe::GlyphColor
    } else {
        Pipe::GlyphMask
    }
}

/// Per-frame CPU staging, reused across frames.
pub(crate) struct Scratch {
    pub clips: Vec<ClipSet>,
    pub stops: Vec<[f32; 4]>,
    pub steps: Vec<Step>,
    pub adv: Vec<wgpu::BindGroup>,
    pub glyphs: u32,
    /// Room for the instances of draws to come.
    pub spare: Vec<Vec<u8>>,
    /// The glyphs of the text being planned.
    text: Vec<GlyphInst>,
    /// Colours as the shaders take them, by the colour and the space they are for: a page has few,
    /// and one conversion to Display P3 is six powers.
    colors: Vec<Option<(Color, bool, [f32; 4])>>,
}

/// Entries of `Scratch::colors`, a power of two.
const COLORS: usize = 64;

impl Scratch {
    pub fn new() -> Scratch {
        Scratch {
            clips: Vec::new(),
            stops: Vec::new(),
            steps: Vec::new(),
            adv: Vec::new(),
            glyphs: 0,
            spare: Vec::new(),
            text: Vec::new(),
            colors: vec![None; COLORS],
        }
    }

    pub fn reset(&mut self) {
        self.clips.clear();
        self.clips.push(ClipSet::zeroed());
        self.stops.clear();
        self.stops.extend([[0.0; 4]; 2]);
        for step in self.steps.drain(..) {
            if let Step::Pass { draws, .. } = step {
                self.spare.extend(draws.into_iter().map(|mut d| {
                    d.data.clear();
                    d.data
                }));
            }
        }
        self.spare.truncate(SPARE);
        self.adv.clear();
        self.glyphs = 0;
    }

    /// Empties the staging and gives back its room. The bind groups of the last frame go too:
    /// they keep the textures they name alive.
    pub fn release(&mut self) {
        *self = Scratch::new();
    }
}

/// An instance that can be drawn into a part of its target: a layer in a sheet.
trait Inst: Pod {
    /// Puts the target's own (0, 0) at this place (px, under `SHEET_MAX`) of the texture.
    fn set_at(&mut self, at: (u32, u32));
}

impl Inst for PrimInst {
    fn set_at(&mut self, (x, y): (u32, u32)) {
        self.meta[0] |= (x << 8) | (y << 20);
    }
}

impl Inst for GlyphInst {
    fn set_at(&mut self, (x, y): (u32, u32)) {
        self.meta[0] |= x << 16;
        self.meta[1] |= y << 16;
    }
}

impl Inst for ImageInst {
    fn set_at(&mut self, (x, y): (u32, u32)) {
        self.meta[2] = x | (y << 12);
    }
}

impl Inst for CompInst {
    fn set_at(&mut self, (x, y): (u32, u32)) {
        self.meta[0] |= x << 20;
        self.meta[1] |= y << 16;
    }
}

/// Cuts the area a primitive is drawn over to `sc`, which a scissor would do for a draw of its
/// own. The shader makes the area a pixel larger on each side. What is left of it, if anything.
fn cut_quad(inst: &mut PrimInst, sc: IRect) -> Option<IRect> {
    let [x, y, w, h] = inst.quad;
    // One without an end has no corners, and is not drawn.
    if !inst.quad.iter().all(|v| v.is_finite()) {
        return None;
    }
    let (x0, y0, x1, y1) = (x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0);
    let all = IRect::round_out(&Rect::new(x0, y0, x1 - x0, y1 - y0));
    let left = all.intersect(&sc);
    if left.is_empty() {
        return None;
    }
    if left != all {
        let (x0, y0) = (x0.max(sc.x0 as f32), y0.max(sc.y0 as f32));
        let (x1, y1) = (x1.min(sc.x1 as f32), y1.min(sc.y1 as f32));
        inst.quad = [x0 + 1.0, y0 + 1.0, x1 - x0 - 2.0, y1 - y0 - 2.0];
    }
    Some(left)
}

struct ClipEnt {
    rect: Rect,
    radii: [f32; 4],
    round: bool,
    /// Pixel bounds this clip contributes to the scissor.
    sc: IRect,
}

/// A texture small layers share. Each layer with a texture and a pass of its own is what makes a
/// page of many small ones (particles, letters that turn) slow: here they are drawn in one pass,
/// and put down by one draw.
///
/// What is drawn into a sheet waits in `batch` until something reads the sheet. Layers inside one
/// another are in sheets of other depths, since a pass cannot read what it draws to.
struct Sheet {
    tex: usize,
    /// The `frames` under the layers in it.
    depth: usize,
    side: u32,
    /// The row being filled: its top, its height and how far it is taken.
    row: (u32, u32, u32),
    batch: Batch,
    /// Textures the waiting draws sample.
    hold: Vec<usize>,
    clear: Option<[f64; 4]>,
    /// The pixels given out in it, and those of them the next frame may draw from.
    placed: u64,
    live: u64,
}

/// A layer with a longer side than this (px) has a texture of its own.
const SHEET_LAYER: u32 = 256;
/// The sides of the first sheets of a depth; the ones after them are like the last.
const SHEET_SIDES: [u32; 3] = [512, 1024, SHEET_MAX];
/// No sheet has a longer side (an instance has 12 bits for a place in it).
const SHEET_MAX: u32 = 2048;
/// Sheets of one depth; layers that find no room have textures of their own. Those take as much
/// memory and a pass each, so this only ends the search for room in a picture of nothing else.
const SHEETS: usize = 64;
/// Fewer layers than this in a frame are not worth a sheet.
const SHEET_WORTH: usize = 6;

impl Sheet {
    /// Takes room for a layer of `w` by `h` px.
    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let (top, tall, taken) = self.row;
        let (top, tall, taken) = if taken + w > self.side {
            (top + tall, 0, 0)
        } else {
            (top, tall, taken)
        };
        if w > self.side || top + h > self.side {
            return None;
        }
        self.row = (top, tall.max(h), taken + w);
        self.placed += u64::from(w) * u64::from(h);
        Some((taken, top))
    }
}

/// A render target being recorded.
struct Frame {
    tex: usize,
    /// Where it is in `tex`, when that is a sheet.
    at: Option<(u32, u32)>,
    /// That sheet, as its place in `Planner::sheets`.
    sheet: usize,
    room: Room,
    /// Drawn region (the texture may be larger).
    w: u32,
    h: u32,
    /// Logical point at pixel (0, 0), and pixels per logical unit.
    origin: Point,
    scale: f32,
    base: IRect,
    scissor: IRect,
    clips: Vec<ClipEnt>,
    clip_set: Option<u32>,
    /// What is drawn into it, when it is not a sheet.
    batch: Batch,
    /// Clear colour for the next pass on this target (taken by the first flush).
    clear: Option<[f64; 4]>,
    /// Textures the open draws sample; released when the draws are flushed.
    hold: Vec<usize>,
}

impl Frame {
    fn new(tex: usize, w: u32, h: u32, origin: Point, scale: f32, damage: IRect) -> Frame {
        let base = IRect {
            x0: 0,
            y0: 0,
            x1: w as i32,
            y1: h as i32,
        }
        .intersect(&damage);
        Frame {
            tex,
            at: None,
            sheet: 0,
            room: Room::default(),
            w,
            h,
            origin,
            scale,
            base,
            scissor: base,
            clips: Vec::new(),
            clip_set: None,
            batch: Batch::new(base),
            clear: None,
            hold: Vec::new(),
        }
    }

    fn px(&self, r: &Rect) -> Rect {
        Rect::new(
            (r.x - self.origin.x) * self.scale,
            (r.y - self.origin.y) * self.scale,
            r.w * self.scale,
            r.h * self.scale,
        )
    }
}

enum LayerKind {
    /// Opaque pass-through layer: content draws directly into the parent under a clip.
    Inline,
    /// Offscreen; the index of its `PushLayer`.
    Offscreen(usize),
    /// Offscreen, to be cut by a path's mask when it ends.
    PathClip {
        key: u64,
        /// The pixels the mask covers, in the pixels of the target the clip is in.
        mask: IRect,
        /// Where the layer is, in the same pixels.
        region: IRect,
        invert: bool,
    },
    /// Draws straight into the parent: an inverted clip by a path that covers nothing here.
    Nothing,
}

/// An offscreen image: texel (0, 0) sits at logical `origin`, `ts` texels per logical unit.
#[derive(Clone, Copy)]
struct LayerImage {
    tex: usize,
    /// Where it is in `tex`, when that is a sheet.
    at: Option<(u32, u32)>,
    origin: Point,
    ts: f32,
    w: u32,
    h: u32,
}

fn rect4(r: &Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}

/// A colour as the shaders take it, straight alpha, in the space the frame is drawn in: a colour
/// beyond sRGB is held to what the space has, and in Display P3 every colour has its numbers
/// converted.
fn shader_color(c: &Color, wide: bool) -> [f32; 4] {
    let c = if wide { c.to_display_p3() } else { *c };
    let c = c.clamped();
    [c.r, c.g, c.b, c.a]
}

/// Edges rounded to the pixel grid, as browsers snap boxes.
fn snap(r: &Rect) -> Rect {
    let x0 = r.x.round();
    let y0 = r.y.round();
    Rect::new(x0, y0, r.right().round() - x0, r.bottom().round() - y0)
}

fn radii_arr(r: &Radii) -> [f32; 4] {
    [r.tl, r.tr, r.br, r.bl]
}

/// Pixel radii of a box: CSS-clamped in logical px, scaled, clamped again to the snapped box.
fn radii_px(scale: f32, radii: &Radii, logical: &Rect, px: &Rect) -> Radii {
    let r = radii.clamp_to(logical.size());
    Radii {
        tl: r.tl * scale,
        tr: r.tr * scale,
        br: r.br * scale,
        bl: r.bl * scale,
    }
    .clamp_to(Size::new(px.w, px.h))
}

/// Radii grown (or shrunk) by `d`; square corners stay square.
fn grow_radii(r: &Radii, d: f32) -> Radii {
    let g = |v: f32| if v > 0.0 { (v + d).max(0.0) } else { 0.0 };
    Radii {
        tl: g(r.tl),
        tr: g(r.tr),
        br: g(r.br),
        bl: g(r.bl),
    }
}

fn build_set(out: &mut Vec<ClipSet>, clips: &[ClipEnt], extra: Option<&ClipEnt>) -> u32 {
    let rounded: Vec<&ClipEnt> = clips.iter().chain(extra).filter(|c| c.round).collect();
    if rounded.is_empty() {
        return 0;
    }
    let skip = rounded.len().saturating_sub(MAX_CLIPS);
    let mut set = ClipSet::zeroed();
    for (k, c) in rounded.iter().skip(skip).enumerate() {
        set.rect[k] = [c.rect.x, c.rect.y, c.rect.right(), c.rect.bottom()];
        set.radii[k] = c.radii;
    }
    set.n[0] = (rounded.len() - skip) as u32;
    out.push(set);
    (out.len() - 1) as u32
}

pub(crate) struct Planner<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub gpu: &'a Gpu,
    pub fonts: &'a mut FontSystem,
    pub atlas: &'a mut Atlas,
    pub images: &'a mut Images,
    pub masks: &'a mut Masks,
    pub pool: &'a mut Pool,
    pub staging: &'a mut StagingPool,
    pub s: &'a mut Scratch,
    pub frame: u64,
    pub list: &'a DisplayList,
    /// Colours are converted to Display P3 (see `OutputSpace`).
    wide: bool,
    frames: Vec<Frame>,
    kinds: Vec<LayerKind>,
    sheets: Vec<Sheet>,
    /// Whether the frame has so many layers that small ones share textures.
    pub share: bool,
    /// The texts of the list that were drawn without some of their glyphs.
    pub unfinished: Vec<usize>,
    /// Whether the next frame may draw from the pictures of this one's layers (see `kept`).
    keep: bool,
    /// Those of the last frame.
    earlier: Option<Earlier<'a>>,
    kept: Vec<KeptLayer>,
}

impl<'a> Planner<'a> {
    /// `c` as the shaders take it (straight alpha).
    fn col4(&mut self, c: &Color) -> [f32; 4] {
        let mut h = 0u32;
        for v in [c.r, c.g, c.b, c.a] {
            h = (h ^ v.to_bits()).wrapping_mul(0x9e37_79b1).rotate_left(13);
        }
        let slot = &mut self.s.colors[(h >> 8) as usize & (COLORS - 1)];
        match slot {
            Some((of, wide, made)) if of == c && *wide == self.wide => *made,
            _ => {
                let made = shader_color(c, self.wide);
                *slot = Some((*c, self.wide, made));
                made
            }
        }
    }

    /// `c` as the shaders take it, premultiplied.
    fn premul(&mut self, c: &Color) -> [f32; 4] {
        let [r, g, b, a] = self.col4(c);
        [r * a, g * a, b * a, a]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        gpu: &'a Gpu,
        fonts: &'a mut FontSystem,
        atlas: &'a mut Atlas,
        images: &'a mut Images,
        masks: &'a mut Masks,
        pool: &'a mut Pool,
        staging: &'a mut StagingPool,
        s: &'a mut Scratch,
        frame: u64,
        list: &'a DisplayList,
        wide: bool,
    ) -> Planner<'a> {
        Planner {
            device,
            queue,
            gpu,
            fonts,
            atlas,
            images,
            masks,
            pool,
            staging,
            s,
            frame,
            list,
            wide,
            frames: Vec::new(),
            kinds: Vec::new(),
            sheets: Vec::new(),
            share: list
                .cmds
                .iter()
                .filter(|c| matches!(c, Cmd::PushLayer(_) | Cmd::PushPathClip { .. }))
                .nth(SHEET_WORTH - 1)
                .is_some(),
            unfinished: Vec::new(),
            keep: false,
            earlier: None,
            kept: Vec::new(),
        }
    }

    /// Draws from the pictures `kept` of the list `prev`, and keeps this frame's: `run` gives
    /// them back.
    pub fn keep(&mut self, prev: Option<&'a DisplayList>, kept: Kept) {
        self.keep = true;
        self.sheets.extend(kept.sheets.into_iter().map(|s| Sheet {
            tex: s.tex,
            depth: 1,
            side: s.side,
            row: s.row,
            batch: Batch::new(Self::full_scissor(s.side, s.side)),
            hold: Vec::new(),
            clear: None,
            placed: s.placed,
            live: 0,
        }));
        self.earlier = prev.map(|list| Earlier::new(list, kept.layers));
    }

    /// Records the whole list onto texture `root` (`w`×`h` px). `full` clears the target first;
    /// otherwise only `damage` is cleared to the list's background and redrawn.
    pub fn run(&mut self, root: usize, w: u32, h: u32, damage: IRect, full: bool) -> Kept {
        let list = self.list;
        let [r, g, b, a] = self.premul(&list.clear);
        let mut f = Frame::new(root, w, h, Point::ZERO, list.scale, damage);
        let occ = Self::find_opaque_occluder(&list.cmds, &f);
        if full {
            f.clear = Some([r as f64, g as f64, b as f64, a as f64]);
        } else if occ.is_none() {
            let rect = f.base.to_rect();
            let mut inst = PrimInst::zeroed();
            inst.quad = rect4(&rect);
            inst.rect = inst.quad;
            inst.p[0] = self.col4(&list.clear);
            let area = cut_quad(&mut inst, f.base).unwrap_or_default();
            let spare = &mut self.s.spare;
            f.batch
                .push(spare, Pipe::Fill, Bind::None, None, area, &[inst]);
        }
        self.frames.push(f);

        let n = list.cmds.len();
        let mut i = occ.unwrap_or(0);
        while i < n {
            match &list.cmds[i] {
                Cmd::Rect { rect, radii, paint } => self.rect(rect, radii, paint),
                Cmd::Border {
                    rect,
                    radii,
                    widths,
                    colors,
                    kind,
                } => self.border(rect, radii, widths, colors, *kind),
                Cmd::Shadow {
                    rect,
                    radii,
                    offset,
                    blur,
                    spread,
                    color,
                    inset,
                } => self.shadow(rect, radii, *offset, *blur, *spread, color, *inset),
                Cmd::Text {
                    origin,
                    layout,
                    colors,
                } => {
                    self.text(origin, layout, colors);
                    if self.atlas.take_left_out() {
                        self.unfinished.push(i);
                    }
                }
                Cmd::Image {
                    rect,
                    radii,
                    image,
                    opacity,
                    tint,
                    exact,
                } => self.image(rect, radii, image, *opacity, tint.as_ref(), *exact),
                Cmd::Path {
                    path,
                    transform,
                    fill,
                    stroke,
                } => self.path(path, transform, fill.as_ref(), stroke.as_ref()),
                Cmd::PushClip { rect, radii } => {
                    let f = self.frames.last().expect("frame stack");
                    let ent = Self::clip_ent(f, rect, radii);
                    let next = f.scissor.intersect(&ent.sc);
                    if next.is_empty()
                        && let Some(end) = Self::matching_pop_clip(&list.cmds, i)
                    {
                        i = end;
                    } else {
                        let f = self.frames.last_mut().expect("frame stack");
                        f.clips.push(ent);
                        f.scissor = next;
                        f.clip_set = None;
                    }
                }
                Cmd::PopClip => self.pop_clip(),
                Cmd::PushPathClip {
                    path,
                    transform,
                    rule,
                    invert,
                } => {
                    if !self.push_path_clip(path, transform, *rule, *invert) {
                        i = Self::matching_pop(&list.cmds, i);
                    }
                }
                Cmd::PushLayer(l) => {
                    if !self.push_layer(i, l) {
                        i = Self::matching_pop(&list.cmds, i);
                    }
                }
                Cmd::PopLayer | Cmd::PopPathClip => self.pop_layer(),
            }
            i += 1;
        }
        while !self.kinds.is_empty() {
            self.pop_layer();
        }
        self.flush_top();
        if self.keep {
            // Also those no draw of this frame read: the next takes their pictures as drawn.
            self.draw_sheets(1);
        }
        self.frames.clear();
        self.end_sheets()
    }

    /// Lets go of the sheets, but those with pictures for the next frame.
    fn end_sheets(&mut self) -> Kept {
        let mut kept = Kept::default();
        let mut places = Vec::with_capacity(self.sheets.len());
        for sheet in self.sheets.drain(..) {
            for t in sheet.hold {
                self.pool.free(t, self.frame);
            }
            // One that is mostly pictures of no use any more is not filled up: what is in use is
            // drawn again, in another.
            if sheet.live > 0 && sheet.live * 2 >= sheet.placed {
                places.push(Some(kept.sheets.len()));
                kept.sheets.push(KeptSheet {
                    tex: sheet.tex,
                    side: sheet.side,
                    row: sheet.row,
                    placed: sheet.placed,
                });
            } else {
                places.push(None);
                self.pool.free(sheet.tex, self.frame);
            }
        }
        kept.layers = std::mem::take(&mut self.kept);
        kept.layers.retain_mut(|k| {
            let place = places[k.sheet];
            k.sheet = place.unwrap_or_default();
            place.is_some()
        });
        kept
    }

    /// Has the next frame draw from the picture `k`.
    fn note_kept(&mut self, k: KeptLayer) {
        self.sheets[k.sheet].live += u64::from(k.w) * u64::from(k.h);
        self.kept.push(k);
    }

    /// Index of the `PopLayer` or `PopPathClip` closing the `PushLayer` or `PushPathClip` at `i`
    /// (the list length if unbalanced).
    fn matching_pop(cmds: &[Cmd], i: usize) -> usize {
        let mut depth = 0usize;
        for (j, c) in cmds.iter().enumerate().skip(i) {
            match c {
                Cmd::PushLayer(_) | Cmd::PushPathClip { .. } => depth += 1,
                Cmd::PopLayer | Cmd::PopPathClip => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                _ => {}
            }
        }
        cmds.len()
    }

    /// Index of the `PopClip` closing the `PushClip` at `i` when the clipped subtree has an empty
    /// scissor. Tracks nested layers/path clips so skipping matches normal `matching_pop` flow;
    /// returns `None` on any interleaved enclosing `PopLayer`/`PopPathClip` or unbalanced EOF.
    fn matching_pop_clip(cmds: &[Cmd], i: usize) -> Option<usize> {
        let mut clip_depth = 0usize;
        let mut layer_depth = 0usize;
        for (j, c) in cmds.iter().enumerate().skip(i) {
            match c {
                Cmd::PushClip { .. } if layer_depth == 0 => clip_depth += 1,
                Cmd::PopClip if layer_depth == 0 => {
                    clip_depth = clip_depth.checked_sub(1)?;
                    if clip_depth == 0 {
                        return Some(j);
                    }
                }
                Cmd::PushLayer(_) | Cmd::PushPathClip { .. } => layer_depth += 1,
                Cmd::PopLayer | Cmd::PopPathClip => {
                    layer_depth = layer_depth.checked_sub(1)?;
                }
                _ => {}
            }
        }
        None
    }

    /// Highest depth-0 `Cmd::Rect` index whose opaque solid interior conservatively covers
    /// `f.base`, unless a later layer uses a backdrop filter or the clip/layer stack is
    /// unbalanced.
    fn find_opaque_occluder(cmds: &[Cmd], f: &Frame) -> Option<usize> {
        if f.base.is_empty() || !f.scale.is_finite() || f.scale <= 0.0 {
            return None;
        }
        let mut clip_depth = 0usize;
        let mut layer_clips: Vec<usize> = Vec::new();
        let mut last_occ: Option<usize> = None;
        let mut last_backdrop: Option<usize> = None;

        for (j, cmd) in cmds.iter().enumerate() {
            match cmd {
                Cmd::PushClip { .. } => clip_depth += 1,
                Cmd::PopClip => {
                    let min_clip = layer_clips.last().copied().unwrap_or(0);
                    if clip_depth <= min_clip {
                        return None;
                    }
                    clip_depth -= 1;
                }
                Cmd::PushLayer(l) => {
                    if !l.backdrop.is_empty() {
                        last_backdrop = Some(j);
                    }
                    layer_clips.push(clip_depth);
                }
                Cmd::PushPathClip { .. } => {
                    layer_clips.push(clip_depth);
                }
                Cmd::PopLayer | Cmd::PopPathClip => {
                    if layer_clips.pop() != Some(clip_depth) {
                        return None;
                    }
                }
                Cmd::Rect { rect, radii, paint }
                    if clip_depth == 0
                        && layer_clips.is_empty()
                        && Self::rect_covers_base(f, rect, radii, paint) =>
                {
                    last_occ = Some(j);
                }
                _ => {}
            }
        }

        let occ = last_occ?;
        if last_backdrop.is_some_and(|b| b > occ) {
            return None;
        }
        Some(occ)
    }

    /// True when a depth-0 solid rect overwrites every pixel of `f.base` with `alpha == 1.0`
    /// and `cov == 1.0`.
    fn rect_covers_base(f: &Frame, rect: &Rect, radii: &Radii, paint: &Paint) -> bool {
        // Keep snapped coordinates within exact half-integer f32 range so shader SDF edge math
        // never loses 0.5 px precision on extreme coordinates.
        const MAX_COORD: f32 = 1_048_576.0;
        let Paint::Solid(c) = paint else {
            return false;
        };
        if !c.r.is_finite() || !c.g.is_finite() || !c.b.is_finite() || !c.a.is_finite() || c.a < 1.0
        {
            return false;
        }
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.w.is_finite()
            || !rect.h.is_finite()
            || rect.w <= 0.0
            || rect.h <= 0.0
            || !radii.tl.is_finite()
            || !radii.tr.is_finite()
            || !radii.br.is_finite()
            || !radii.bl.is_finite()
        {
            return false;
        }
        let px = f.px(rect);
        if !px.x.is_finite()
            || !px.y.is_finite()
            || !px.w.is_finite()
            || !px.h.is_finite()
            || px.w <= 0.0
            || px.h <= 0.0
        {
            return false;
        }
        let r = snap(&px);
        if !r.x.is_finite()
            || !r.y.is_finite()
            || !r.w.is_finite()
            || !r.h.is_finite()
            || r.is_empty()
            || r.x.abs() > MAX_COORD
            || r.y.abs() > MAX_COORD
            || r.w > MAX_COORD
            || r.h > MAX_COORD
        {
            return false;
        }
        let rr = radii_px(f.scale, radii, rect, &r);
        let max_r = rr.tl.max(rr.tr).max(rr.br).max(rr.bl);
        if !max_r.is_finite() || max_r < 0.0 {
            return false;
        }
        let inset = if max_r > 0.0 {
            f64::from(max_r.ceil()) + 1.0
        } else {
            0.0
        };
        let x0 = f64::from(r.x).max(f64::from(px.x).ceil()) + inset;
        let y0 = f64::from(r.y).max(f64::from(px.y).ceil()) + inset;
        let x1 = (f64::from(r.x) + f64::from(r.w)).min((f64::from(px.x) + f64::from(px.w)).floor())
            - inset;
        let y1 = (f64::from(r.y) + f64::from(r.h)).min((f64::from(px.y) + f64::from(px.h)).floor())
            - inset;
        x0 <= f64::from(f.base.x0)
            && y0 <= f64::from(f.base.y0)
            && x1 >= f64::from(f.base.x1)
            && y1 >= f64::from(f.base.y1)
    }

    fn top(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("frame stack")
    }

    fn visible(&self, r: &Rect) -> bool {
        let f = self.frames.last().expect("frame stack");
        !IRect::round_out(r).intersect(&f.scissor).is_empty()
    }

    fn clip_set(&mut self) -> u32 {
        let f = self.frames.last_mut().expect("frame stack");
        if let Some(i) = f.clip_set {
            return i;
        }
        let idx = build_set(&mut self.s.clips, &f.clips, None);
        f.clip_set = Some(idx);
        idx
    }

    /// Draws `insts` into the current target, within `bounds` and cut to `scissor`, if any.
    fn emit<T: Inst>(
        &mut self,
        pipe: Pipe,
        bind: Bind,
        scissor: Option<IRect>,
        bounds: IRect,
        insts: &mut [T],
    ) {
        let f = self.frames.last_mut().expect("frame stack");
        let Some(at) = f.at else {
            f.batch
                .push(&mut self.s.spare, pipe, bind, scissor, bounds, insts);
            return;
        };
        for i in insts.iter_mut() {
            i.set_at(at);
        }
        let moved = |r: IRect| IRect {
            x0: r.x0 + at.0 as i32,
            y0: r.y0 + at.1 as i32,
            x1: r.x1 + at.0 as i32,
            y1: r.y1 + at.1 as i32,
        };
        let batch = &mut self.sheets[f.sheet].batch;
        batch.push_in(
            &mut f.room,
            &mut self.s.spare,
            pipe,
            bind,
            scissor.map(moved),
            moved(bounds),
            insts,
        );
    }

    /// Draws a primitive in what the current clips leave.
    fn emit_prim(&mut self, pipe: Pipe, bind: Bind, inst: PrimInst) {
        let sc = self.top().scissor;
        self.emit_cut(pipe, bind, sc, inst);
    }

    fn emit_cut(&mut self, pipe: Pipe, bind: Bind, sc: IRect, mut inst: PrimInst) {
        if let Some(area) = cut_quad(&mut inst, sc) {
            self.emit(pipe, bind, None, area, &mut [inst]);
        }
    }

    /// Draws an instance that covers `area` in what `sc` leaves of it.
    fn emit_in<T: Inst>(&mut self, pipe: Pipe, bind: Bind, sc: IRect, area: IRect, mut inst: T) {
        let left = area.intersect(&sc);
        if !left.is_empty() {
            let cut = (left != area).then_some(sc);
            self.emit(pipe, bind, cut, left, std::slice::from_mut(&mut inst));
        }
    }

    /// Ends the open pass on `f`: a step, or, for a layer in a sheet, nothing yet: its draws wait
    /// for the sheet to be read.
    fn flush(&mut self, f: &mut Frame) {
        if f.at.is_some() {
            self.sheets[f.sheet].hold.append(&mut f.hold);
            return;
        }
        let draws = f.batch.take();
        self.read_sheets(&draws);
        if !draws.is_empty() || f.clear.is_some() {
            self.s.steps.push(Step::Pass {
                target: f.tex,
                clear: f.clear.take(),
                draws,
            });
        }
        for t in f.hold.drain(..) {
            self.pool.free(t, self.frame);
        }
    }

    /// Ends the open pass on the current target, all of it, before it is copied from.
    fn flush_top(&mut self) {
        let mut f = self.frames.pop().expect("frame stack");
        self.flush(&mut f);
        if f.at.is_some() {
            self.draw_sheets(self.sheets[f.sheet].depth);
        }
        self.frames.push(f);
    }

    // ---- sheets ------------------------------------------------------------------------------

    /// Draws the sheets that `draws` read, with the ones those read.
    fn read_sheets(&mut self, draws: &[Draw]) {
        let depth = draws
            .iter()
            .filter_map(|d| match d.bind {
                Bind::Tex(t) => self.sheets.iter().find(|s| s.tex == t).map(|s| s.depth),
                _ => None,
            })
            .min();
        if let Some(depth) = depth {
            self.draw_sheets(depth);
        }
    }

    /// Draws what waits in the sheets of `depth` and deeper. The deepest first: a sheet is read by
    /// the layers one less deep.
    fn draw_sheets(&mut self, depth: usize) {
        let mut order: Vec<usize> = (0..self.sheets.len())
            .filter(|&i| self.sheets[i].depth >= depth)
            .collect();
        order.sort_by_key(|&i| std::cmp::Reverse(self.sheets[i].depth));
        for i in order {
            let sheet = &mut self.sheets[i];
            // One that is still to be cleared is drawn even with nothing in it.
            if sheet.batch.is_empty() && sheet.clear.is_none() {
                continue;
            }
            self.s.steps.push(Step::Pass {
                target: sheet.tex,
                clear: sheet.clear.take(),
                draws: sheet.batch.take(),
            });
            for t in sheet.hold.drain(..) {
                self.pool.free(t, self.frame);
            }
        }
    }

    /// A cleared target of `w` by `h` px: room in a sheet for a small one that `may_share`, else a
    /// texture of its own.
    fn target(&mut self, w: u32, h: u32, origin: Point, scale: f32, may_share: bool) -> Frame {
        let full = Self::full_scissor(w, h);
        if may_share && self.share && w.max(h) <= SHEET_LAYER {
            let depth = self.frames.len();
            let mut of_depth = 0;
            for (i, sheet) in self.sheets.iter_mut().enumerate() {
                if sheet.depth != depth {
                    continue;
                }
                of_depth += 1;
                if let Some(at) = sheet.place(w, h) {
                    let mut frame = Frame::new(sheet.tex, w, h, origin, scale, full);
                    frame.at = Some(at);
                    frame.sheet = i;
                    return frame;
                }
            }
            if of_depth < SHEETS {
                let side = SHEET_SIDES[of_depth.min(SHEET_SIDES.len() - 1)].min(self.gpu.max_dim);
                let tex = self
                    .pool
                    .alloc(self.device, self.gpu, side, side, self.frame);
                let mut sheet = Sheet {
                    tex,
                    depth,
                    side,
                    row: (0, 0, 0),
                    batch: Batch::new(Self::full_scissor(side, side)),
                    hold: Vec::new(),
                    clear: Some([0.0; 4]),
                    placed: 0,
                    live: 0,
                };
                let at = sheet.place(w, h);
                self.sheets.push(sheet);
                let mut frame = Frame::new(tex, w, h, origin, scale, full);
                frame.at = at;
                frame.sheet = self.sheets.len() - 1;
                return frame;
            }
        }
        let tex = self.pool.alloc(self.device, self.gpu, w, h, self.frame);
        let mut frame = Frame::new(tex, w, h, origin, scale, full);
        frame.clear = Some([0.0; 4]);
        frame
    }

    /// Lets go of a layer's picture; the sheets are let go when the frame is planned.
    fn free(&mut self, img: &LayerImage) {
        if img.at.is_none() {
            self.pool.free(img.tex, self.frame);
        }
    }

    fn hold(&mut self, tex: usize) {
        self.top().hold.push(tex);
    }

    // ---- clips -------------------------------------------------------------------------------

    fn clip_ent(f: &Frame, rect: &Rect, radii: &Radii) -> ClipEnt {
        let r = f.px(rect);
        let rr = radii_px(f.scale, radii, rect, &r);
        let round = !rr.is_zero();
        let sc = if round {
            IRect::round_out(&r)
        } else {
            IRect::round(&r)
        };
        ClipEnt {
            rect: r,
            radii: radii_arr(&rr),
            round,
            sc,
        }
    }

    fn push_clip(&mut self, rect: &Rect, radii: &Radii) {
        let f = self.frames.last_mut().expect("frame stack");
        let ent = Self::clip_ent(f, rect, radii);
        let sc = ent.sc;
        f.clips.push(ent);
        f.scissor = f.scissor.intersect(&sc);
        f.clip_set = None;
    }

    fn pop_clip(&mut self) {
        let f = self.frames.last_mut().expect("frame stack");
        if f.clips.pop().is_some() {
            f.scissor = f.clips.iter().fold(f.base, |s, c| s.intersect(&c.sc));
            f.clip_set = None;
        }
    }

    // ---- primitives --------------------------------------------------------------------------

    fn push_stops(&mut self, stops: &[GradientStop]) -> (u32, u32, f32, f32) {
        let base = self.s.stops.len() as u32;
        let mut prev = f32::MIN;
        let mut first = 0.0;
        for (i, st) in stops.iter().enumerate() {
            let o = st.offset.max(prev);
            if i == 0 {
                first = o;
            }
            prev = o;
            let premul = self.premul(&st.color);
            self.s.stops.push(premul);
            self.s.stops.push([o, 0.0, 0.0, 0.0]);
        }
        (base, stops.len() as u32, first, prev)
    }

    fn rect(&mut self, rect: &Rect, radii: &Radii, paint: &Paint) {
        let f = self.frames.last().expect("frame stack");
        let scale = f.scale;
        let r = snap(&f.px(rect));
        if r.is_empty() || !self.visible(&r) {
            return;
        }
        let rr = radii_px(scale, radii, rect, &r);
        let clip = self.clip_set();
        let mut inst = PrimInst::zeroed();
        inst.quad = rect4(&r);
        inst.rect = inst.quad;
        inst.radii = radii_arr(&rr);
        if !self.paint_inst(&mut inst, paint, clip) {
            return;
        }
        self.emit_prim(Pipe::Prim, Bind::None, inst);
    }

    /// Fills in the paint of `inst` (solid colour, or the kind and the stops of a gradient), in
    /// the pixels of the target; false when it paints nothing.
    fn paint_inst(&mut self, inst: &mut PrimInst, paint: &Paint, clip: u32) -> bool {
        let f = self.frames.last().expect("frame stack");
        let (scale, fo) = (f.scale, f.origin);
        let to_px = |p: Point| Point::new((p.x - fo.x) * scale, (p.y - fo.y) * scale);
        match paint {
            Paint::Solid(c) => {
                if c.a <= 0.0 {
                    return false;
                }
                inst.p[0] = self.col4(c);
                inst.meta = [0, clip, 0, 0];
            }
            Paint::Linear {
                start,
                end,
                stops,
                repeat,
            } => {
                let (s0, e0) = (to_px(*start), to_px(*end));
                let (dx, dy) = (e0.x - s0.x, e0.y - s0.y);
                let len2 = dx * dx + dy * dy;
                match stops.len() {
                    0 => return false,
                    1 => self.solid_stop(inst, &stops[0], clip),
                    _ if len2 < 1e-6 => self.solid_stop(inst, stops.last().expect("stops"), clip),
                    _ => {
                        let (base, count, first, last) = self.push_stops(stops);
                        inst.p[0] = [s0.x, s0.y, dx / len2, dy / len2];
                        inst.p[1] = [if *repeat { 1.0 } else { 0.0 }, first, last, 0.0];
                        inst.meta = [1, clip, base, count];
                    }
                }
            }
            Paint::Radial {
                center,
                radius,
                stops,
                repeat,
            } => {
                let c = to_px(*center);
                let (rx, ry) = (radius.w * scale, radius.h * scale);
                match stops.len() {
                    0 => return false,
                    1 => self.solid_stop(inst, &stops[0], clip),
                    _ if rx <= 0.0 || ry <= 0.0 => {
                        self.solid_stop(inst, stops.last().expect("stops"), clip)
                    }
                    _ => {
                        let (base, count, first, last) = self.push_stops(stops);
                        inst.p[0] = [c.x, c.y, 1.0 / rx, 1.0 / ry];
                        inst.p[1] = [if *repeat { 1.0 } else { 0.0 }, first, last, 0.0];
                        inst.meta = [2, clip, base, count];
                    }
                }
            }
            Paint::Conic {
                center,
                start,
                stops,
                repeat,
            } => {
                let c = to_px(*center);
                match stops.len() {
                    0 => return false,
                    1 => self.solid_stop(inst, &stops[0], clip),
                    _ => {
                        let (base, count, first, last) = self.push_stops(stops);
                        inst.p[0] = [c.x, c.y, *start, 0.0];
                        inst.p[1] = [if *repeat { 1.0 } else { 0.0 }, first, last, 0.0];
                        inst.meta = [5, clip, base, count];
                    }
                }
            }
        }
        !(inst.meta[0] == 0 && inst.p[0][3] <= 0.0)
    }

    fn solid_stop(&mut self, inst: &mut PrimInst, stop: &GradientStop, clip: u32) {
        inst.p[0] = self.col4(&stop.color);
        inst.meta = [0, clip, 0, 0];
    }

    fn border(
        &mut self,
        rect: &Rect,
        radii: &Radii,
        widths: &Edges<f32>,
        colors: &Edges<Color>,
        kind: BorderKind,
    ) {
        let f = self.frames.last().expect("frame stack");
        let scale = f.scale;
        let r = snap(&f.px(rect));
        if r.is_empty() || !self.visible(&r) {
            return;
        }
        let wp = |w: f32| {
            if w > 0.0 {
                (w * scale).round().max(1.0)
            } else {
                0.0
            }
        };
        let (t, rt, b, l) = (
            wp(widths.top),
            wp(widths.right),
            wp(widths.bottom),
            wp(widths.left),
        );
        if t + rt + b + l <= 0.0
            || [colors.top, colors.right, colors.bottom, colors.left]
                .iter()
                .all(|c| c.a <= 0.0)
        {
            return;
        }
        let rr = radii_px(scale, radii, rect, &r);
        let inner = rr.shrink(Edges::new(t, rt, b, l));
        let clip = self.clip_set();
        let mut inst = PrimInst::zeroed();
        inst.quad = rect4(&r);
        inst.rect = inst.quad;
        inst.radii = radii_arr(&rr);
        inst.p[0] = [t, rt, b, l];
        inst.p[1] = pack_color_pair(self.col4(&colors.top), self.col4(&colors.right));
        inst.p[2] = pack_color_pair(self.col4(&colors.bottom), self.col4(&colors.left));
        inst.p[3] = radii_arr(&inner);
        let dash = match kind {
            BorderKind::Solid => 0,
            BorderKind::Dashed => 1,
            BorderKind::Dotted => 2,
        };
        inst.meta = [3, clip, dash, 0];
        self.emit_prim(Pipe::Prim, Bind::None, inst);
    }

    #[allow(clippy::too_many_arguments)]
    fn shadow(
        &mut self,
        rect: &Rect,
        radii: &Radii,
        offset: Point,
        blur: f32,
        spread: f32,
        color: &Color,
        inset: bool,
    ) {
        if color.a <= 0.0 {
            return;
        }
        let color = self.col4(color);
        let f = self.frames.last().expect("frame stack");
        let scale = f.scale;
        let sigma = (blur.max(0.0) * 0.5) * scale;
        let el = snap(&f.px(rect));
        if el.is_empty() {
            return;
        }
        let el_radii = radii_px(scale, radii, rect, &el);
        let mut inst = PrimInst::zeroed();
        inst.p[0] = color;
        inst.p[2] = rect4(&el);
        inst.p[3] = radii_arr(&el_radii);
        inst.p[1] = [sigma, if inset { 1.0 } else { 0.0 }, 0.0, 0.0];
        if inset {
            // The hole the shadow is cast around: the box moved by the offset and shrunk by the spread.
            let hole = rect.translate(offset).inset(Edges::all(spread));
            let hp = f.px(&hole);
            let hr = radii_px(
                scale,
                &grow_radii(&radii.clamp_to(rect.size()), -spread),
                &hole,
                &hp,
            );
            inst.quad = rect4(&el);
            inst.rect = if hole.is_empty() {
                [hp.x, hp.y, 0.0, 0.0]
            } else {
                rect4(&hp)
            };
            inst.radii = radii_arr(&hr);
        } else {
            let bx = rect.translate(offset).outset(spread);
            if bx.is_empty() {
                return;
            }
            let bp = f.px(&bx);
            let br = radii_px(
                scale,
                &grow_radii(&radii.clamp_to(rect.size()), spread),
                &bx,
                &bp,
            );
            inst.quad = rect4(&bp.outset(3.0 * sigma + 1.0));
            inst.rect = rect4(&bp);
            inst.radii = radii_arr(&br);
        }
        let quad = Rect::new(inst.quad[0], inst.quad[1], inst.quad[2], inst.quad[3]);
        if !self.visible(&quad.outset(1.0)) {
            return;
        }
        inst.meta = [4, self.clip_set(), 0, 0];
        self.emit_prim(Pipe::Prim, Bind::None, inst);
    }

    fn text(&mut self, origin: &Point, layout: &Arc<TextLayout>, colors: &[Color]) {
        if colors.is_empty() || layout.glyphs.is_empty() {
            return;
        }
        let f = self.frames.last().expect("frame stack");
        let (o, s, scissor) = (f.origin, f.scale, f.scissor);
        let em = layout.em;
        let area = f.px(&text_box(origin, layout)).outset((2.0 + 0.3 * em) * s);
        if !self.visible(&area) {
            return;
        }
        let clip = self.clip_set();
        let key =
            PlacedTexts::suits(layout.glyphs.len()).then(|| Key::new(layout, origin.x, o.x, s));
        if let Some(key) = &key
            && let Some(placed) = self.atlas.placed.get(key, self.frame)
        {
            let at = |y: f32| ((origin.y + y - o.y) * s).round() as i32;
            if self.text_again(&placed, at, colors, clip) {
                return;
            }
        }
        let mut place = key
            .filter(|k| self.atlas.placed.takes(k, layout.glyphs.len()))
            .map(|k| (k, Placed::default()));
        // A glyph out of view is not looked up. Judged by its own place, since the marks stacked on
        // a letter stand far out of the line, and with room for a font whose glyphs reach out of
        // their size.
        let over = 3.0 * em + 2.0 / s;
        let top = scissor.y0 as f32 / s + o.y - origin.y - over;
        let bottom = scissor.y1 as f32 / s + o.y - origin.y + over;
        // The glyphs go in runs of the same atlas page.
        let mut run = std::mem::take(&mut self.s.text);
        let mut open: Option<(Pipe, usize)> = None;
        let mut bounds = IRect::default();
        // The colour of the run the glyphs are in, as the shaders take it.
        let mut ink: Option<(u16, Option<[f32; 4]>)> = None;
        for g in &layout.glyphs {
            if g.y < top || g.y > bottom {
                place = None;
                continue;
            }
            let color = match ink {
                Some((run, color)) if run == g.run => color,
                _ => {
                    let c = &colors[(g.run as usize).min(colors.len() - 1)];
                    let color = (c.a > 0.0).then(|| self.col4(c));
                    ink = Some((g.run, color));
                    color
                }
            };
            let Some(color) = color else {
                place = None;
                continue;
            };
            let phys_px = g.size * s;
            // Large or strongly zoomed monochrome glyphs use scale-independent GPU SDF entries so
            // edges remain sharp at any scale without re-rasterizing or churning the atlas.
            if phys_px >= 96.0
                && let Some(e) = self.atlas.get_sdf(
                    self.device,
                    self.gpu,
                    self.staging,
                    &mut *self.fonts,
                    (g.font, g.id),
                    self.frame,
                )
            {
                // Placed on its own each time, in view or not.
                place = None;
                let ratio = phys_px / crate::atlas::SDF_REF_PX;
                let gx = (origin.x + g.x - o.x) * s + e.left as f32 * ratio;
                let gy = (origin.y + g.y - o.y) * s - e.top as f32 * ratio;
                let gw = e.w as f32 * ratio;
                let gh = e.h as f32 * ratio;
                let gr = IRect {
                    x0: gx.floor() as i32,
                    y0: gy.floor() as i32,
                    x1: (gx + gw).ceil() as i32,
                    y1: (gy + gh).ceil() as i32,
                };
                if gr.intersect(&scissor).is_empty() {
                    continue;
                }
                let inst = GlyphInst {
                    pos: [gx, gy, gw, gh],
                    color,
                    meta: [e.x, e.y, clip, (e.w << 16) | (e.h & 0xffff)],
                };
                // Those before it in the text are under it.
                if let Some((pipe, page)) = open.take() {
                    self.emit(pipe, Bind::Page(page), None, bounds, &mut run);
                    run.clear();
                }
                self.emit_in(Pipe::GlyphMask, Bind::Page(e.page), scissor, gr, inst);
                continue;
            }
            // Quarter-pixel horizontal phase; the baseline snaps to whole pixels.
            let q = (((origin.x + g.x - o.x) * s) * 4.0).round() as i32;
            let (ix, sub) = (q.div_euclid(4), q.rem_euclid(4) as u8);
            let iy = ((origin.y + g.y - o.y) * s).round() as i32;
            let key = GlyphRasterKey {
                font: g.font,
                id: g.id,
                size_64: (phys_px * 64.0).round().max(1.0) as u32,
                subpixel: sub,
            };
            let Some(e) = self.atlas.get(
                self.device,
                self.gpu,
                self.staging,
                &mut *self.fonts,
                key,
                self.frame,
            ) else {
                continue;
            };
            // `top` is the distance from the baseline up to the bitmap's first row.
            let (x, y) = (ix + e.left, iy - e.top);
            let gr = IRect {
                x0: x,
                y0: y,
                x1: x + e.w as i32,
                y1: y + e.h as i32,
            };
            // The part in view: its pixels are the bitmap's, one for one.
            let part = gr.intersect(&scissor);
            let is_color = self.atlas.pages[e.page].is_color();
            if part != gr {
                place = None;
            } else if let Some((_, place)) = &mut place {
                let bounds = IRect {
                    y0: -e.top,
                    y1: e.h as i32 - e.top,
                    ..gr
                };
                let glyph = GlyphInst {
                    pos: [x as f32, -e.top as f32, e.w as f32, e.h as f32],
                    color: [0.0; 4],
                    meta: [e.x, e.y, 0, 0],
                };
                let stretch = Stretch {
                    y: g.y,
                    run: g.run,
                    color: is_color,
                    page: e.page,
                    end: 0,
                    bounds,
                };
                place.push(stretch, glyph);
            }
            if part.is_empty() {
                continue;
            }
            let inst = GlyphInst {
                pos: [
                    part.x0 as f32,
                    part.y0 as f32,
                    part.w() as f32,
                    part.h() as f32,
                ],
                color,
                meta: [
                    e.x + (part.x0 - x) as u32,
                    e.y + (part.y0 - y) as u32,
                    clip,
                    0,
                ],
            };
            let pipe = glyph_pipe(is_color);
            if open != Some((pipe, e.page)) {
                if let Some((pipe, page)) = open {
                    self.emit(pipe, Bind::Page(page), None, bounds, &mut run);
                    run.clear();
                }
                (open, bounds) = (Some((pipe, e.page)), part);
            }
            bounds = bounds.union(&part);
            run.push(inst);
            self.s.glyphs += 1;
        }
        if let Some((pipe, page)) = open {
            self.emit(pipe, Bind::Page(page), None, bounds, &mut run);
        }
        run.clear();
        self.s.text = run;
        if let Some((key, place)) = place
            && !self.atlas.left_out()
        {
            self.atlas.placed.insert(key, layout, place, self.frame);
        }
    }

    /// Draws a text as it was drawn before, each baseline where `at` puts it. False, and nothing
    /// drawn, when some of it is out of view now.
    fn text_again(
        &mut self,
        placed: &Placed,
        at: impl Fn(f32) -> i32,
        colors: &[Color],
        clip: u32,
    ) -> bool {
        let scissor = self.frames.last().expect("frame stack").scissor;
        let moved = |s: &Stretch| IRect {
            y0: s.bounds.y0.saturating_add(at(s.y)),
            y1: s.bounds.y1.saturating_add(at(s.y)),
            ..s.bounds
        };
        let inside = |r: IRect| r.intersect(&scissor) == r;
        if !placed.stretches.iter().all(|s| inside(moved(s))) {
            return false;
        }
        let mut run = std::mem::take(&mut self.s.text);
        let mut open: Option<(Pipe, usize)> = None;
        let mut bounds = IRect::default();
        let mut start = 0;
        for s in &placed.stretches {
            let glyphs = &placed.glyphs[start..s.end];
            start = s.end;
            self.atlas.pages[s.page].last_used = self.frame;
            let c = &colors[(s.run as usize).min(colors.len() - 1)];
            let Some(color) = (c.a > 0.0).then(|| self.col4(c)) else {
                continue;
            };
            let pipe = glyph_pipe(s.color);
            let area = moved(s);
            if open != Some((pipe, s.page)) {
                if let Some((pipe, page)) = open {
                    self.emit(pipe, Bind::Page(page), None, bounds, &mut run);
                    run.clear();
                }
                (open, bounds) = (Some((pipe, s.page)), area);
            }
            bounds = bounds.union(&area);
            let down = at(s.y) as f32;
            run.extend(glyphs.iter().map(|g| GlyphInst {
                pos: [g.pos[0], g.pos[1] + down, g.pos[2], g.pos[3]],
                color,
                meta: [g.meta[0], g.meta[1], clip, 0],
            }));
            self.s.glyphs += glyphs.len() as u32;
        }
        if let Some((pipe, page)) = open {
            self.emit(pipe, Bind::Page(page), None, bounds, &mut run);
        }
        run.clear();
        self.s.text = run;
        true
    }

    fn image(
        &mut self,
        rect: &Rect,
        radii: &Radii,
        image: &Arc<ImageData>,
        opacity: f32,
        tint: Option<&Color>,
        exact: bool,
    ) {
        if opacity <= 0.0 {
            return;
        }
        let f = self.frames.last().expect("frame stack");
        let scale = f.scale;
        let r = snap(&f.px(rect));
        if r.is_empty() || !self.visible(&r) {
            return;
        }
        if !self.images.ensure(
            self.device,
            self.queue,
            self.gpu,
            self.staging,
            image,
            self.frame,
        ) {
            return;
        }
        let rr = radii_px(scale, radii, rect, &r);
        // Texel for texel only when the snapped box is the image's own size.
        let exact = exact && r.w == image.width as f32 && r.h == image.height as f32;
        let mode = u32::from(tint.is_some()) | (u32::from(exact) << 1);
        let sc = f.scissor;
        let inst = ImageInst {
            rect: rect4(&r),
            radii: radii_arr(&rr),
            params: [opacity.min(1.0), 0.0, 0.0, 0.0],
            tint: tint.map_or([0.0; 4], |c| self.col4(c)),
            meta: [self.clip_set(), mode, 0, 0],
        };
        let area = IRect::round_out(&r.outset(1.0));
        self.emit_in(Pipe::Image, Bind::Image(image.slot()), sc, area, inst);
    }

    // ---- paths -------------------------------------------------------------------------------

    /// The coverage mask of `key`: held already, or made by `build` (polygons in the pixels of
    /// the target) and the rule, within `clip`. The pixels it covers; `None` if it covers none.
    fn mask(
        &mut self,
        key: u64,
        rule: FillRule,
        clip: IRect,
        build: impl FnOnce() -> Vec<Vec<Point>>,
    ) -> Option<IRect> {
        if let Some(r) = self.masks.get(key, self.frame) {
            return r;
        }
        let cov = raster::rasterize(
            &build(),
            rule,
            PixelRect {
                x0: clip.x0,
                y0: clip.y0,
                x1: clip.x1,
                y1: clip.y1,
            },
        );
        self.masks.insert(
            self.device,
            self.queue,
            self.gpu,
            key,
            cov.as_ref(),
            self.frame,
        )
    }

    /// Translation-invariant mask key for `path` rasterized with linear/scale matrix `m[0..4]`
    /// and quantized 1/16-px subpixel offset `(qx, qy)` in local space (independent of integer
    /// scroll translation and viewport clip).
    fn local_mask_key(tag: u8, path: &Path, px: &Transform, qx: u8, qy: u8) -> DefaultHasher {
        let mut h = DefaultHasher::new();
        tag.hash(&mut h);
        path.hash_into(&mut h);
        for v in &px.m[..4] {
            v.to_bits().hash(&mut h);
        }
        (qx, qy).hash(&mut h);
        h
    }

    /// What a path's mask depends on, besides what the caller adds: the path, how it is moved to
    /// pixels, and `region`, the pixels the mask is made over.
    fn mask_key(&self, tag: u8, path: &Path, xf: &Transform, region: IRect) -> DefaultHasher {
        let f = self.frames.last().expect("frame stack");
        let mut h = DefaultHasher::new();
        tag.hash(&mut h);
        path.hash_into(&mut h);
        for v in xf.m {
            v.to_bits().hash(&mut h);
        }
        f.origin.x.to_bits().hash(&mut h);
        f.origin.y.to_bits().hash(&mut h);
        f.scale.to_bits().hash(&mut h);
        (region.x0, region.y0, region.x1, region.y1).hash(&mut h);
        h
    }

    /// Takes the points of a path's space to the pixels of the target.
    fn to_px(&self, xf: &Transform) -> Transform {
        let f = self.frames.last().expect("frame stack");
        xf.then(&Transform::translate(-f.origin.x, -f.origin.y))
            .then(&Transform::scale(f.scale, f.scale))
    }

    /// How fine a path's curves are flattened, in the path's own units: a tenth of a pixel.
    fn tolerance(&self, xf: &Transform) -> f32 {
        let f = self.frames.last().expect("frame stack");
        let [a, b, c, d, ..] = xf.m;
        let k = a.hypot(b).max(c.hypot(d)).max(1e-6) * f.scale;
        0.1 / k
    }

    fn path(
        &mut self,
        path: &Path,
        xf: &Transform,
        fill: Option<&PathFill>,
        stroke: Option<&PathStroke>,
    ) {
        if path.is_empty() {
            return;
        }
        let f = self.frames.last().expect("frame stack");
        let scissor = f.scissor;
        let reach = stroke.map_or(0.0, |s| {
            let miter = if s.stroke.join == crate::Join::Miter {
                s.stroke.miter_limit.max(1.5)
            } else {
                1.5
            };
            s.stroke.width * 0.5 * miter
        });
        let [a, b, c, d, ..] = xf.m;
        let k = a.hypot(b).max(c.hypot(d));
        let area = f
            .px(&xf.map_rect(&path.bounds()))
            .outset(reach * k * f.scale + 1.0);
        if scissor.is_empty() || !self.visible(&area) {
            return;
        }
        let tol = self.tolerance(xf);
        let px = self.to_px(xf);
        // Split pixel translation into integer pixels + quantized 1/16 subpixel phase so that
        // scrolling or integer repositioning reuses the exact same cached GPU coverage mask
        // without CPU re-rasterization or texture uploads.
        let mut ix = px.m[4].floor() as i32;
        let mut iy = px.m[5].floor() as i32;
        let mut qx = ((px.m[4] - ix as f32) * 16.0).round() as i32;
        let mut qy = ((px.m[5] - iy as f32) * 16.0).round() as i32;
        if qx >= 16 {
            ix += 1;
            qx = 0;
        }
        if qy >= 16 {
            iy += 1;
            qy = 0;
        }
        let local_px = Transform {
            m: [
                px.m[0],
                px.m[1],
                px.m[2],
                px.m[3],
                qx as f32 / 16.0,
                qy as f32 / 16.0,
            ],
        };
        let local_area = local_px
            .map_rect(&path.bounds())
            .outset(reach * k * f.scale + 2.0);
        let max_cached = (self.gpu.max_dim as f32).min(4096.0);
        let cache_local = local_area.w.is_finite()
            && local_area.h.is_finite()
            && local_area.w > 0.0
            && local_area.h > 0.0
            && local_area.w <= max_cached
            && local_area.h <= max_cached;
        if cache_local {
            let local_clip = IRect {
                x0: local_area.x.floor() as i32,
                y0: local_area.y.floor() as i32,
                x1: local_area.right().ceil() as i32,
                y1: local_area.bottom().ceil() as i32,
            };
            if let Some(fill) = fill {
                let mut h = Self::local_mask_key(10, path, &local_px, qx as u8, qy as u8);
                fill.rule.hash(&mut h);
                let key = h.finish();
                let polys = || {
                    path.fill_polys(tol)
                        .into_iter()
                        .map(|p| p.into_iter().map(|q| local_px.apply(q)).collect())
                        .collect()
                };
                if let Some(local_rect) = self.mask(key, fill.rule, local_clip, polys) {
                    let rect = IRect {
                        x0: local_rect.x0 + ix,
                        y0: local_rect.y0 + iy,
                        x1: local_rect.x1 + ix,
                        y1: local_rect.y1 + iy,
                    };
                    self.paint_mask(key, rect, &fill.paint);
                }
            }
            if let Some(st) = stroke {
                let mut h = Self::local_mask_key(11, path, &local_px, qx as u8, qy as u8);
                st.stroke.hash_into(&mut h);
                let key = h.finish();
                let polys = || {
                    path.stroke_polys(&st.stroke, tol)
                        .into_iter()
                        .map(|p| p.into_iter().map(|q| local_px.apply(q)).collect())
                        .collect()
                };
                if let Some(local_rect) = self.mask(key, FillRule::NonZero, local_clip, polys) {
                    let rect = IRect {
                        x0: local_rect.x0 + ix,
                        y0: local_rect.y0 + iy,
                        x1: local_rect.x1 + ix,
                        y1: local_rect.y1 + iy,
                    };
                    self.paint_mask(key, rect, &st.paint);
                }
            }
            return;
        }
        // Fallback for oversized paths (> 4096 px): clip directly in screen space.
        let region = f
            .clips
            .iter()
            .fold(Self::full_scissor(f.w, f.h), |s, c| s.intersect(&c.sc));
        if let Some(fill) = fill {
            let mut h = self.mask_key(0, path, xf, region);
            fill.rule.hash(&mut h);
            let key = h.finish();
            let polys = || {
                path.fill_polys(tol)
                    .into_iter()
                    .map(|p| p.into_iter().map(|q| px.apply(q)).collect())
                    .collect()
            };
            if let Some(rect) = self.mask(key, fill.rule, region, polys) {
                self.paint_mask(key, rect, &fill.paint);
            }
        }
        if let Some(st) = stroke {
            let mut h = self.mask_key(1, path, xf, region);
            st.stroke.hash_into(&mut h);
            let key = h.finish();
            let polys = || {
                path.stroke_polys(&st.stroke, tol)
                    .into_iter()
                    .map(|p| p.into_iter().map(|q| px.apply(q)).collect())
                    .collect()
            };
            if let Some(rect) = self.mask(key, FillRule::NonZero, region, polys) {
                self.paint_mask(key, rect, &st.paint);
            }
        }
    }

    /// Paints the pixels of mask `key`, which covers `rect`.
    fn paint_mask(&mut self, key: u64, rect: IRect, paint: &Paint) {
        let clip = self.clip_set();
        let mut inst = PrimInst::zeroed();
        inst.quad = rect4(&rect.to_rect());
        inst.rect = inst.quad;
        if self.paint_inst(&mut inst, paint, clip) {
            self.emit_prim(Pipe::PathFill, Bind::Mask(key), inst);
        }
    }

    /// Starts a clip by a path: what follows draws into a layer that is cut by the path's mask
    /// when the clip ends. False when nothing can be seen through it here (the commands up to its
    /// end are skipped).
    fn push_path_clip(
        &mut self,
        path: &Path,
        xf: &Transform,
        rule: FillRule,
        invert: bool,
    ) -> bool {
        let f = self.frames.last().expect("frame stack");
        let (origin, s, scissor) = (f.origin, f.scale, f.scissor);
        if scissor.is_empty() {
            return false;
        }
        let tol = self.tolerance(xf);
        let px = self.to_px(xf);
        let mut h = self.mask_key(2, path, xf, scissor);
        rule.hash(&mut h);
        let key = h.finish();
        let polys = || {
            path.fill_polys(tol)
                .into_iter()
                .map(|p| p.into_iter().map(|q| px.apply(q)).collect())
                .collect()
        };
        let covered = self.mask(key, rule, scissor, polys);
        let (region, mask) = match (covered, invert) {
            (None, false) => return false,
            (None, true) => {
                self.kinds.push(LayerKind::Nothing);
                return true;
            }
            (Some(m), false) => (m, m),
            (Some(m), true) => (scissor, m),
        };
        let max = self.gpu.max_dim as i32;
        let (w, h) = (
            region.w().min(max as u32).max(1),
            region.h().min(max as u32).max(1),
        );
        let lorigin = Point::new(
            origin.x + region.x0 as f32 / s,
            origin.y + region.y0 as f32 / s,
        );
        let frame = self.target(w, h, lorigin, s, true);
        self.frames.push(frame);
        self.kinds.push(LayerKind::PathClip {
            key,
            mask,
            region,
            invert,
        });
        true
    }

    fn pop_path_clip(&mut self, key: u64, mask: IRect, region: IRect, invert: bool) {
        let f = self.frames.pop().expect("path clip frame");
        // The layer's pixels are multiplied by the mask, which sits where it does in the target.
        let (w, h) = (f.w, f.h);
        let mut inst = PrimInst::zeroed();
        inst.quad = [0.0, 0.0, w as f32, h as f32];
        inst.rect = [
            (i64::from(mask.x0) - i64::from(region.x0)) as f32,
            (i64::from(mask.y0) - i64::from(region.y0)) as f32,
            mask.w() as f32,
            mask.h() as f32,
        ];
        inst.p[0] = [if invert { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
        self.frames.push(f);
        self.emit_cut(
            Pipe::MaskIn,
            Bind::Mask(key),
            Self::full_scissor(w, h),
            inst,
        );
        let mut f = self.frames.pop().expect("path clip frame");
        self.flush(&mut f);
        let img = LayerImage {
            tex: f.tex,
            at: f.at,
            origin: f.origin,
            ts: f.scale,
            w,
            h,
        };
        let plain = Layer {
            id: 0,
            bounds: Rect::ZERO,
            radii: Radii::ZERO,
            opacity: 1.0,
            transform: Projective::IDENTITY,
            blend: BlendMode::Normal,
            filters: Vec::new(),
            effect: None,
            backdrop: Vec::new(),
        };
        self.composite_layer(&plain, img, None);
    }

    // ---- layers ------------------------------------------------------------------------------

    /// Starts a layer; false when its commands are skipped: it draws nothing in the damaged area,
    /// or was drawn from the picture of the last frame.
    fn push_layer(&mut self, idx: usize, l: &Layer) -> bool {
        let f = self.frames.last().expect("frame stack");
        let (origin, s, scissor) = (f.origin, f.scale, f.scissor);
        if l.opacity <= 0.0 || l.bounds.is_empty() || scissor.is_empty() {
            return false;
        }
        let identity = l.transform.is_identity();
        let k = if identity {
            1.0
        } else {
            l.transform.max_scale_on(&l.bounds).clamp(1.0, 2.0)
        };
        let rs = s * k;
        if l.opacity >= 1.0
            && l.blend == BlendMode::Normal
            && l.filters.is_empty()
            && l.effect.is_none()
            && l.backdrop.is_empty()
            && identity
        {
            self.push_clip(&l.bounds, &Radii::ZERO);
            self.kinds.push(LayerKind::Inline);
            return true;
        }
        // The part of the layer that can reach the damaged area, in its own (pre-transform) space.
        let sc_l = Rect::new(
            scissor.x0 as f32 / s + origin.x,
            scissor.y0 as f32 / s + origin.y,
            scissor.w() as f32 / s,
            scissor.h() as f32 / s,
        );
        let filter_out = filters::outset(&l.filters);
        let pre = if identity {
            sc_l
        } else {
            let Some(proj) = l.transform.try_map_rect(&l.bounds.outset(filter_out)) else {
                return false;
            };
            let hit_sc = sc_l.intersect(&proj);
            if hit_sc.is_empty() {
                return false;
            }
            match l.transform.invert() {
                // The edge of the picture fades where the layer is drawn: one that is a cut and
                // not an edge of the layer is out of the damaged area.
                Some(inv) => inv
                    .try_map_rect(&hit_sc)
                    .map_or(l.bounds, |r| r.outset(2.0 / rs)),
                None => return false,
            }
        };
        // An effect reads its picture anywhere: it is drawn whole.
        let vis = match l.effect {
            Some(_) => l.bounds,
            None => l.bounds.intersect(&pre.outset(filter_out)),
        };
        if vis.is_empty() {
            return false;
        }
        if !l.backdrop.is_empty() {
            self.backdrop(l);
        }
        let lo_x = ((vis.x - origin.x) * rs).floor();
        let lo_y = ((vis.y - origin.y) * rs).floor();
        let w = clamp_dim(
            ((vis.right() - origin.x) * rs).ceil() - lo_x,
            self.gpu.max_dim,
        );
        let h = clamp_dim(
            ((vis.bottom() - origin.y) * rs).ceil() - lo_y,
            self.gpu.max_dim,
        );
        let lorigin = Point::new(origin.x + lo_x / rs, origin.y + lo_y / rs);
        // Filters, shaders and blending that reads what is behind take a layer's texture whole.
        let plain = l.effect.is_none()
            && matches!(filters::plan(&l.filters)[..], [] | [Fx::Matrix(_)])
            && matches!(
                l.blend,
                BlendMode::Normal
                    | BlendMode::Plus
                    | BlendMode::DestinationIn
                    | BlendMode::DestinationOut
            );
        let list = self.list;
        let inner = if self.keep && plain && self.frames.len() == 1 {
            let end = Self::matching_pop(&list.cmds, idx);
            Some(&list.cmds[idx + 1..end]).filter(|cmds| can_keep(cmds))
        } else {
            None
        };
        if let Some(cmds) = inner
            && let Some(earlier) = &mut self.earlier
            && let Some(k) = earlier.find(cmds, l.bounds, (lo_x, lo_y), w, h, rs)
        {
            self.note_kept(KeptLayer { from: idx + 1, ..k });
            let img = LayerImage {
                tex: self.sheets[k.sheet].tex,
                at: Some(k.at),
                origin: k.origin,
                ts: k.scale,
                w: k.w,
                h: k.h,
            };
            let plan = filters::plan(&l.filters);
            let (img, tail) = self.apply_filters(img, &plan, false);
            self.composite_layer(l, img, tail.as_ref());
            return false;
        }
        let frame = self.target(w, h, lorigin, rs, plain);
        if let Some(cmds) = inner
            && let Some(at) = frame.at
        {
            self.note_kept(KeptLayer {
                from: idx + 1,
                len: cmds.len(),
                sheet: frame.sheet,
                at,
                w,
                h,
                corner: (lo_x, lo_y),
                bounds: l.bounds,
                scale: rs,
                origin: lorigin,
            });
        }
        self.frames.push(frame);
        self.kinds.push(LayerKind::Offscreen(idx));
        true
    }

    fn pop_layer(&mut self) {
        match self.kinds.pop() {
            None | Some(LayerKind::Nothing) => {}
            Some(LayerKind::Inline) => self.pop_clip(),
            Some(LayerKind::PathClip {
                key,
                mask,
                region,
                invert,
            }) => self.pop_path_clip(key, mask, region, invert),
            Some(LayerKind::Offscreen(idx)) => {
                let list = self.list;
                let Cmd::PushLayer(l) = &list.cmds[idx] else {
                    return;
                };
                let mut f = self.frames.pop().expect("layer frame");
                self.flush(&mut f);
                let img = LayerImage {
                    tex: f.tex,
                    at: f.at,
                    origin: f.origin,
                    ts: f.scale,
                    w: f.w,
                    h: f.h,
                };
                let img = match &l.effect {
                    Some(e) => self.effect_pass(img, e),
                    None => img,
                };
                let plan = filters::plan(&l.filters);
                let (img, tail) = self.apply_filters(img, &plan, false);
                self.composite_layer(l, img, tail.as_ref());
            }
        }
    }

    /// Maps image texels to the pixels of a target at (`dest_origin`, `dest_scale`) through `t`
    /// (logical space): returns a 3×3 homography `[A B C D E F Gx Gy W]`.
    fn img_matrix(
        img: &LayerImage,
        t: &Projective,
        dest_origin: Point,
        dest_scale: f32,
    ) -> [f32; 9] {
        let from_texel = Projective::scale(1.0 / img.ts, 1.0 / img.ts)
            .then(&Projective::translate(img.origin.x, img.origin.y));
        let to_dest = Projective::translate(-dest_origin.x, -dest_origin.y)
            .then(&Projective::scale(dest_scale, dest_scale));
        from_texel.then(t).then(&to_dest).m
    }

    #[allow(clippy::too_many_arguments)]
    fn comp_inst(
        &self,
        img: &LayerImage,
        m: [f32; 9],
        opacity: f32,
        clip: u32,
        cm: Option<&ColorMatrix>,
        edge_aa: bool,
        blend_id: u32,
        dest: (i32, i32),
    ) -> CompInst {
        let t = self.pool.get(img.tex);
        let dest = img.at.map_or(dest, |(x, y)| (x as i32, y as i32));
        CompInst {
            m0: [m[0], m[1], m[2], m[3]],
            m1: [m[4], m[5], m[6], m[7]],
            tex: [m[8], opacity, dest.0 as f32, dest.1 as f32],
            cm: cm.map_or([[0.0; 4]; 4], |c| c.columns()),
            off: cm.map_or([0.0; 4], |c| c.off),
            meta: [
                clip,
                u32::from(cm.is_some())
                    | (u32::from(edge_aa) << 1)
                    | (u32::from(img.at.is_some()) << 2)
                    | (blend_id << 8),
                (t.w & 0xffff) | ((t.h & 0xffff) << 16),
                (img.w & 0xffff) | ((img.h & 0xffff) << 16),
            ],
        }
    }

    /// Runs the filter steps; a trailing colour matrix is returned for the composite to apply.
    fn apply_filters(
        &mut self,
        mut img: LayerImage,
        plan: &[Fx],
        clamp: bool,
    ) -> (LayerImage, Option<ColorMatrix>) {
        let n = plan.len();
        for (i, st) in plan.iter().enumerate() {
            match *st {
                Fx::Matrix(m) => {
                    if i + 1 == n {
                        return (img, Some(m));
                    }
                    img = self.cm_pass(img, &m);
                }
                Fx::Blur(sigma) => {
                    if let Some(b) = self.blur_image(&img, sigma, clamp) {
                        self.pool.free(img.tex, self.frame);
                        img = b;
                    }
                }
                Fx::Shadow { x, y, sigma, color } => {
                    img = self.shadow_image(img, x, y, sigma, color)
                }
            }
        }
        (img, None)
    }

    fn full_scissor(w: u32, h: u32) -> IRect {
        IRect {
            x0: 0,
            y0: 0,
            x1: w as i32,
            y1: h as i32,
        }
    }

    fn effect_pass(&mut self, img: LayerImage, effect: &LayerEffect) -> LayerImage {
        let dst = self
            .pool
            .alloc(self.device, self.gpu, img.w, img.h, self.frame);
        self.s.steps.push(Step::Effect {
            effect: Box::new(effect.clone()),
            picture: LayerPicture {
                origin: img.origin,
                scale: img.ts,
                size: (img.w, img.h),
                wide: self.wide,
            },
            src: img.tex,
            dst,
        });
        self.pool.free(img.tex, self.frame);
        LayerImage { tex: dst, ..img }
    }

    fn cm_pass(&mut self, img: LayerImage, m: &ColorMatrix) -> LayerImage {
        let dst = self
            .pool
            .alloc(self.device, self.gpu, img.w, img.h, self.frame);
        let inst = self.comp_inst(
            &img,
            Projective::IDENTITY.m,
            1.0,
            0,
            Some(m),
            false,
            0,
            (0, 0),
        );
        let draws = vec![Draw::one(
            Pipe::Replace,
            Bind::Tex(img.tex),
            Self::full_scissor(img.w, img.h),
            &inst,
        )];
        self.s.steps.push(Step::Pass {
            target: dst,
            clear: Some([0.0; 4]),
            draws,
        });
        self.pool.free(img.tex, self.frame);
        LayerImage { tex: dst, ..img }
    }

    #[allow(clippy::too_many_arguments)]
    fn fx_pass(
        &mut self,
        dst: usize,
        dims: (u32, u32),
        pipe: Pipe,
        src: usize,
        off: u32,
        valid: (u32, u32),
        sigma: f32,
        dir: (f32, f32),
        clamp: bool,
    ) {
        let inst = FxInst {
            quad: [0.0, 0.0, dims.0 as f32, dims.1 as f32],
            a: [off as f32, off as f32, valid.0 as f32, valid.1 as f32],
            b: [sigma, dir.0, dir.1, if clamp { 1.0 } else { 0.0 }],
        };
        let draws = vec![Draw::one(
            pipe,
            Bind::Tex(src),
            Self::full_scissor(dims.0, dims.1),
            &inst,
        )];
        self.s.steps.push(Step::Pass {
            target: dst,
            clear: Some([0.0; 4]),
            draws,
        });
    }

    /// Gaussian blur with downsampling for large sigma: halve until sigma is small, blur
    /// horizontally then vertically at that size. `clamp` replicates edge texels (backdrops);
    /// otherwise the image is padded by 3σ of transparent texels so the blur can spread.
    /// Returns `None` when the blur is negligible. The source texture is left to the caller.
    fn blur_image(&mut self, img: &LayerImage, sigma_l: f32, clamp: bool) -> Option<LayerImage> {
        let plan = blur_plan(img.w, img.h, img.ts, sigma_l, clamp, self.gpu.max_dim)?;
        let (sigma, f, pad) = (plan.sigma, plan.factor, plan.pad);
        let mut dims = plan.dims;
        let (mut src, mut owned, mut valid, mut off, mut k) =
            (img.tex, false, (img.w, img.h), pad, f);
        while k > 1 {
            dims = (dims.0 / 2, dims.1 / 2);
            let dst = self
                .pool
                .alloc(self.device, self.gpu, dims.0, dims.1, self.frame);
            self.fx_pass(
                dst,
                dims,
                Pipe::Down,
                src,
                off,
                valid,
                0.0,
                (0.0, 0.0),
                clamp,
            );
            if owned {
                self.pool.free(src, self.frame);
            }
            (src, owned, valid, off, k) = (dst, true, dims, 0, k / 2);
        }
        let t1 = self
            .pool
            .alloc(self.device, self.gpu, dims.0, dims.1, self.frame);
        self.fx_pass(
            t1,
            dims,
            Pipe::Blur,
            src,
            off,
            valid,
            sigma,
            (1.0, 0.0),
            clamp,
        );
        if owned {
            self.pool.free(src, self.frame);
        }
        let t2 = self
            .pool
            .alloc(self.device, self.gpu, dims.0, dims.1, self.frame);
        self.fx_pass(t2, dims, Pipe::Blur, t1, 0, dims, sigma, (0.0, 1.0), clamp);
        self.pool.free(t1, self.frame);
        Some(LayerImage {
            tex: t2,
            at: None,
            origin: Point::new(
                img.origin.x - pad as f32 / img.ts,
                img.origin.y - pad as f32 / img.ts,
            ),
            ts: img.ts / f as f32,
            w: dims.0,
            h: dims.1,
        })
    }

    /// A blurred, tinted, offset copy of the alpha under the content.
    fn shadow_image(
        &mut self,
        img: LayerImage,
        x: f32,
        y: f32,
        sigma: f32,
        color: Color,
    ) -> LayerImage {
        let blurred = self.blur_image(&img, sigma, false);
        let sh = blurred.unwrap_or(img);
        let extent = |i: &LayerImage| {
            Rect::new(i.origin.x, i.origin.y, i.w as f32 / i.ts, i.h as f32 / i.ts)
        };
        let u = extent(&img).union(&extent(&sh).translate(Point::new(x, y)));
        let ts = img.ts;
        let lo_x = ((u.x - img.origin.x) * ts).floor();
        let lo_y = ((u.y - img.origin.y) * ts).floor();
        let w = clamp_dim(
            ((u.right() - img.origin.x) * ts).ceil() - lo_x,
            self.gpu.max_dim,
        );
        let h = clamp_dim(
            ((u.bottom() - img.origin.y) * ts).ceil() - lo_y,
            self.gpu.max_dim,
        );
        let origin = Point::new(img.origin.x + lo_x / ts, img.origin.y + lo_y / ts);
        let out = self.pool.alloc(self.device, self.gpu, w, h, self.frame);
        let sc = Self::full_scissor(w, h);
        let [r, g, b, a] = self.col4(&color);
        let tint = ColorMatrix::tint(Color::new(r, g, b, a));
        let m = Self::img_matrix(&sh, &Projective::translate(x, y), origin, ts);
        let inst = self.comp_inst(&sh, m, 1.0, 0, Some(&tint), false, 0, (0, 0));
        let under = Draw::one(Pipe::Normal, Bind::Tex(sh.tex), sc, &inst);
        let m = Self::img_matrix(&img, &Projective::IDENTITY, origin, ts);
        let inst = self.comp_inst(&img, m, 1.0, 0, None, false, 0, (0, 0));
        let over = Draw::one(Pipe::Normal, Bind::Tex(img.tex), sc, &inst);
        self.s.steps.push(Step::Pass {
            target: out,
            clear: Some([0.0; 4]),
            draws: vec![under, over],
        });
        if blurred.is_some() {
            self.pool.free(sh.tex, self.frame);
        }
        self.pool.free(img.tex, self.frame);
        LayerImage {
            tex: out,
            at: None,
            origin,
            ts,
            w,
            h,
        }
    }

    /// Draws a finished layer image into the current target.
    fn composite_layer(&mut self, l: &Layer, img: LayerImage, tail: Option<&ColorMatrix>) {
        let f = self.frames.last().expect("frame stack");
        let (porigin, ps, scissor, ptex) = (f.origin, f.scale, f.scissor, f.tex);
        let (ax, ay) = f.at.unwrap_or_default();
        let m = Self::img_matrix(&img, &l.transform, porigin, ps);
        let identity = l.transform.is_identity();
        let (w, h) = (img.w as f32, img.h as f32);
        let grow = if identity { 0.0 } else { 1.0 };
        let corner = |qx: f32, qy: f32| -> Option<Point> {
            let hw = m[6] * qx + m[7] * qy + m[8];
            if !hw.is_finite() || hw <= 1e-3 {
                return None;
            }
            let x = (m[0] * qx + m[2] * qy + m[4]) / hw;
            let y = (m[1] * qx + m[3] * qy + m[5]) / hw;
            (x.is_finite() && y.is_finite()).then_some(Point::new(x, y))
        };
        let (Some(p0), Some(p1), Some(p2), Some(p3)) = (
            corner(-grow, -grow),
            corner(w + grow, -grow),
            corner(-grow, h + grow),
            corner(w + grow, h + grow),
        ) else {
            self.free(&img);
            return;
        };
        let pts = [p0, p1, p2, p3];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let area = IRect::round_out(&Rect::new(x0 - 1.0, y0 - 1.0, x1 - x0 + 2.0, y1 - y0 + 2.0));
        let bi = area.intersect(&scissor);
        if bi.is_empty() {
            self.free(&img);
            return;
        }
        let (pipe, blend_id) = match l.blend {
            BlendMode::Normal => (Pipe::Normal, 0),
            BlendMode::Plus => (Pipe::Plus, 0),
            BlendMode::DestinationIn => (Pipe::DstIn, 0),
            BlendMode::DestinationOut => (Pipe::DstOut, 0),
            BlendMode::Multiply => (Pipe::Adv, 1),
            BlendMode::Screen => (Pipe::Adv, 2),
            BlendMode::Overlay => (Pipe::Adv, 3),
            BlendMode::Darken => (Pipe::Adv, 4),
            BlendMode::Lighten => (Pipe::Adv, 5),
        };
        let clip = self.clip_set();
        let mut bind = Bind::Tex(img.tex);
        let mut dest = (0, 0);
        if pipe == Pipe::Adv {
            // Separable blend modes read the destination: end the pass and snapshot the area.
            self.flush_top();
            let d = self
                .pool
                .alloc(self.device, self.gpu, bi.w(), bi.h(), self.frame);
            self.s.steps.push(Step::Copy {
                src: ptex,
                dst: d,
                x: bi.x0 as u32 + ax,
                y: bi.y0 as u32 + ay,
                w: bi.w(),
                h: bi.h(),
            });
            let bg = self.gpu.adv_bind(
                self.device,
                &self.pool.get(img.tex).view,
                &self.pool.get(d).view,
            );
            self.s.adv.push(bg);
            bind = Bind::Adv(self.s.adv.len() - 1);
            dest = (bi.x0, bi.y0);
            self.hold(d);
        }
        let inst = self.comp_inst(
            &img,
            m,
            l.opacity.clamp(0.0, 1.0),
            clip,
            tail,
            !identity,
            blend_id,
            dest,
        );
        self.emit_in(pipe, bind, scissor, area, inst);
        if img.at.is_none() {
            self.hold(img.tex);
        }
    }

    /// Backdrop filters: copy what is behind the layer (plus the filter reach), filter it, and
    /// draw it back inside the layer's rounded box, replacing what was there.
    fn backdrop(&mut self, l: &Layer) {
        let f = self.frames.last().expect("frame stack");
        let (porigin, ps, scissor, pw, ph, ptex) = (f.origin, f.scale, f.scissor, f.w, f.h, f.tex);
        let (ax, ay) = f.at.unwrap_or_default();
        let bpx = f.px(&l.transform.map_rect(&l.bounds));
        let bi = IRect::round_out(&bpx).intersect(&scissor);
        if bi.is_empty() {
            return;
        }
        let reach = backdrop_reach(filters::outset(&l.backdrop), ps, pw, ph);
        let r = bi.outset(reach).intersect(&Self::full_scissor(pw, ph));
        if r.is_empty() {
            return;
        }
        self.flush_top();
        let tex = self
            .pool
            .alloc(self.device, self.gpu, r.w(), r.h(), self.frame);
        self.s.steps.push(Step::Copy {
            src: ptex,
            dst: tex,
            x: r.x0 as u32 + ax,
            y: r.y0 as u32 + ay,
            w: r.w(),
            h: r.h(),
        });
        let img = LayerImage {
            tex,
            at: None,
            origin: Point::new(porigin.x + r.x0 as f32 / ps, porigin.y + r.y0 as f32 / ps),
            ts: ps,
            w: r.w(),
            h: r.h(),
        };
        let plan = filters::plan(&l.backdrop);
        let (img, tail) = self.apply_filters(img, &plan, true);

        let xs = l.transform.max_scale_on(&l.bounds);
        let shape = snap(&bpx);
        let rr = radii_px(
            ps,
            &Radii {
                tl: l.radii.tl * xs,
                tr: l.radii.tr * xs,
                br: l.radii.br * xs,
                bl: l.radii.bl * xs,
            },
            &Rect::new(0.0, 0.0, bpx.w / ps, bpx.h / ps),
            &shape,
        );
        let clip = self.clip_set();
        let mut erase = PrimInst::zeroed();
        erase.quad = rect4(&shape);
        erase.rect = erase.quad;
        erase.radii = radii_arr(&rr);
        erase.p[0] = [1.0; 4];
        erase.meta = [0, clip, 0, 0];
        self.emit_cut(Pipe::Erase, Bind::None, bi, erase);

        let extra = ClipEnt {
            rect: shape,
            radii: radii_arr(&rr),
            round: !rr.is_zero(),
            sc: bi,
        };
        let set = if extra.round {
            let f = self.frames.last().expect("frame stack");
            build_set(&mut self.s.clips, &f.clips, Some(&extra))
        } else {
            clip
        };
        let m = Self::img_matrix(&img, &Projective::IDENTITY, porigin, ps);
        let inst = self.comp_inst(&img, m, 1.0, set, tail.as_ref(), false, 0, (0, 0));
        let sc = bi.intersect(&IRect::round(&shape));
        // A blurred picture may be larger than what it is of.
        self.emit(Pipe::Plus, Bind::Tex(img.tex), Some(sc), sc, &mut [inst]);
        self.hold(img.tex);
    }
}

/// Converts a finite `f32` to IEEE-754 binary16 (round-to-nearest-even), clamping overflow to
/// `±65504.0` so packed pairs can never form an `f32` Inf/NaN bit pattern.
fn f32_to_f16(v: f32) -> u16 {
    if !v.is_finite() {
        return if v.is_sign_negative() { 0xfbff } else { 0x7bff };
    }
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x007f_ffff;
    let e = exp - 127 + 15;
    if e >= 31 {
        return sign | 0x7bff;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = (mant | 0x0080_0000) >> (1 - e);
        let rounded = (m + 0x1000 + ((m >> 13) & 1)) >> 13;
        return sign | (rounded as u16);
    }
    let rounded = mant + 0x1000 + ((mant >> 13) & 1);
    if rounded >= 0x0080_0000 {
        let e2 = e + 1;
        if e2 >= 31 {
            return sign | 0x7bff;
        }
        return sign | ((e2 as u16) << 10);
    }
    sign | ((e as u16) << 10) | ((rounded >> 13) as u16)
}

fn pack_2xf16(a: f32, b: f32) -> f32 {
    let u = u32::from(f32_to_f16(a)) | (u32::from(f32_to_f16(b)) << 16);
    f32::from_bits(u)
}

fn pack_color_pair(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        pack_2xf16(a[0], a[1]),
        pack_2xf16(a[2], a[3]),
        pack_2xf16(b[0], b[1]),
        pack_2xf16(b[2], b[3]),
    ]
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    fn f16_to_f32(h: u16) -> f32 {
        let sign = u32::from(h & 0x8000) << 16;
        let exp = u32::from((h >> 10) & 0x1f);
        let mant = u32::from(h & 0x03ff);
        let bits = if exp == 0 {
            if mant == 0 {
                sign
            } else {
                let mut m = mant;
                let mut e = 127 - 14;
                while (m & 0x0400) == 0 {
                    m <<= 1;
                    e -= 1;
                }
                sign | (e << 23) | ((m & 0x03ff) << 13)
            }
        } else {
            sign | ((exp + 127 - 15) << 23) | (mant << 13)
        };
        f32::from_bits(bits)
    }

    #[test]
    fn packed_f16_colors_preserve_srgb_and_p3_without_forming_f32_nan() {
        for &v in &[-0.45f32, -0.01, 0.0, 0.004, 0.5, 0.996, 1.0, 1.35] {
            let h = f32_to_f16(v);
            let rt = f16_to_f32(h);
            assert!((rt - v).abs() < 0.0015, "v={v} rt={rt}");
            let packed = pack_2xf16(v, v);
            assert!(packed.is_finite(), "packed {v} produced non-finite f32");
        }
        // Check every finite f16 upper half-word never forms f32 exponent 0xff.
        for hi in 0..=0x7bffu16 {
            assert!(!f32::from_bits((u32::from(hi) << 16) | 0xffff).is_nan());
            assert!(!f32::from_bits((u32::from(hi | 0x8000) << 16) | 0xffff).is_nan());
        }
    }

    #[test]
    fn irect_extreme_coords_and_outset_never_overflow() {
        let huge = IRect::round_out(&Rect::new(-1e12, 0.0, 2e12, 100.0));
        assert_eq!(huge.w(), u32::MAX);
        assert_eq!(huge.h(), 100);
        let r = huge.to_rect();
        assert!(r.w.is_finite() && r.w > 0.0, "{r:?}");
        assert_eq!(r.h, 100.0);

        let full_range = IRect {
            x0: i32::MIN,
            y0: i32::MIN,
            x1: i32::MAX,
            y1: i32::MAX,
        };
        assert_eq!(full_range.w(), u32::MAX);
        assert_eq!(full_range.h(), u32::MAX);
        assert!(full_range.to_rect().w > 0.0);

        let bi = IRect {
            x0: 10,
            y0: 20,
            x1: 110,
            y1: 220,
        };
        let out = bi.outset(i32::MAX);
        assert_eq!(out.x0, i32::MIN + 11);
        assert_eq!(out.y0, i32::MIN + 21);
        assert_eq!(out.x1, i32::MAX);
        assert_eq!(out.y1, i32::MAX);
        assert_eq!(out.w(), u32::MAX - 11);

        // NaN rect rounds to empty rather than fabricating a negative-to-zero span.
        assert!(IRect::round_out(&Rect::new(-10.0, 0.0, f32::NAN, 100.0)).is_empty());
        assert!(IRect::round(&Rect::new(-10.0, 0.0, f32::NAN, 100.0)).is_empty());
    }

    #[test]
    fn matching_pop_clip_tracks_nested_layers_and_aborts_on_interleaving() {
        let clip = || Cmd::PushClip {
            rect: Rect::ZERO,
            radii: Radii::ZERO,
        };
        let layer = || {
            Cmd::PushLayer(Layer {
                id: 1,
                bounds: Rect::new(0.0, 0.0, 10.0, 10.0),
                radii: Radii::ZERO,
                opacity: 0.5,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            })
        };
        let path_clip = || Cmd::PushPathClip {
            path: Arc::new(Path::new()),
            transform: Transform::IDENTITY,
            rule: FillRule::NonZero,
            invert: false,
        };
        let rect = || Cmd::Rect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(Color::WHITE),
        };

        // Balanced nested clip + layer + path clip.
        let nested = vec![
            clip(),
            layer(),
            clip(),
            path_clip(),
            rect(),
            Cmd::PopPathClip,
            Cmd::PopClip,
            Cmd::PopLayer,
            Cmd::PopClip,
        ];
        assert_eq!(Planner::matching_pop_clip(&nested, 0), Some(8));

        // Interleaved enclosing PopLayer inside clip must abort.
        let interleaved = vec![layer(), clip(), Cmd::PopLayer, Cmd::PopClip];
        assert_eq!(Planner::matching_pop_clip(&interleaved, 1), None);

        // Interleaved PopClip inside an unclosed PushLayer before EOF must abort.
        let cross = vec![clip(), layer(), Cmd::PopClip, Cmd::PopLayer];
        assert_eq!(Planner::matching_pop_clip(&cross, 0), None);

        // Unclosed PushClip reaches EOF and aborts.
        let unclosed = vec![clip(), rect()];
        assert_eq!(Planner::matching_pop_clip(&unclosed, 0), None);

        // Unclosed PushClip inside a nested layer (which matching_pop skips) closes at index 4.
        let inner_unclosed = vec![
            clip(),
            layer(),
            clip(),
            Cmd::PopLayer,
            Cmd::PopClip,
            rect(),
            Cmd::PopClip,
        ];
        assert_eq!(Planner::matching_pop_clip(&inner_unclosed, 0), Some(4));
    }

    #[test]
    fn find_opaque_occluder_respects_depth_radii_backdrop_and_non_finite() {
        let full = IRect {
            x0: 0,
            y0: 0,
            x1: 100,
            y1: 100,
        };
        let f_full = Frame::new(0, 100, 100, Point::ZERO, 1.0, full);
        let solid = |rect, radii, color| Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(color),
        };
        let opaque_full = solid(Rect::new(0.0, 0.0, 100.0, 100.0), Radii::ZERO, Color::BLACK);

        // Picks highest depth-0 full-coverage solid rect.
        let basic = vec![
            solid(Rect::new(0.0, 0.0, 50.0, 50.0), Radii::ZERO, Color::WHITE),
            opaque_full.clone(),
            solid(Rect::new(10.0, 10.0, 20.0, 20.0), Radii::ZERO, Color::WHITE),
        ];
        assert_eq!(Planner::find_opaque_occluder(&basic, &f_full), Some(1));

        // Forward scan rejects a full rect after an unclosed PushClip.
        let unclosed_clip = vec![
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 40.0, 40.0),
                radii: Radii::ZERO,
            },
            opaque_full.clone(),
        ];
        assert_eq!(Planner::find_opaque_occluder(&unclosed_clip, &f_full), None);

        // Interleaved PushClip/PushLayer/PopClip/PopLayer bails conservatively.
        let interleaved = vec![
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 40.0, 40.0),
                radii: Radii::ZERO,
            },
            Cmd::PushLayer(Layer {
                id: 1,
                bounds: Rect::new(0.0, 0.0, 40.0, 40.0),
                radii: Radii::ZERO,
                opacity: 0.5,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }),
            Cmd::PopClip,
            Cmd::PopLayer,
            opaque_full.clone(),
        ];
        assert_eq!(Planner::find_opaque_occluder(&interleaved, &f_full), None);

        // Rounded corners on viewport-sized rect must NOT qualify for full viewport.
        let rounded_full = vec![solid(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Radii::all(16.0),
            Color::BLACK,
        )];
        assert_eq!(Planner::find_opaque_occluder(&rounded_full, &f_full), None);

        // Interior partial-damage rect strictly inside the rounded inset (17 px) DOES qualify.
        let f_inner = Frame::new(
            0,
            100,
            100,
            Point::ZERO,
            1.0,
            IRect {
                x0: 20,
                y0: 20,
                x1: 80,
                y1: 80,
            },
        );
        assert_eq!(
            Planner::find_opaque_occluder(&rounded_full, &f_inner),
            Some(0)
        );
        // Partial-damage rect touching a corner does NOT qualify.
        let f_corner = Frame::new(
            0,
            100,
            100,
            Point::ZERO,
            1.0,
            IRect {
                x0: 0,
                y0: 0,
                x1: 20,
                y1: 20,
            },
        );
        assert_eq!(
            Planner::find_opaque_occluder(&rounded_full, &f_corner),
            None
        );

        // Alpha < 1.0, NaN, INFINITY, or > MAX_COORD must be rejected.
        for bad in [
            solid(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                Radii::ZERO,
                Color::new(0.0, 0.0, 0.0, 0.99),
            ),
            solid(
                Rect::new(0.0, 0.0, f32::NAN, 100.0),
                Radii::ZERO,
                Color::BLACK,
            ),
            solid(
                Rect::new(0.0, 0.0, f32::INFINITY, 100.0),
                Radii::ZERO,
                Color::BLACK,
            ),
            solid(
                Rect::new(0.0, 0.0, 2_000_000.0, 100.0),
                Radii::ZERO,
                Color::BLACK,
            ),
            solid(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                Radii::all(f32::NAN),
                Color::BLACK,
            ),
        ] {
            assert_eq!(Planner::find_opaque_occluder(&[bad], &f_full), None);
        }

        // Foreground backdrop layer disables occluder culling; earlier backdrop before occluder
        // does not.
        let backdrop_layer = Cmd::PushLayer(Layer {
            id: 2,
            bounds: Rect::new(10.0, 10.0, 40.0, 40.0),
            radii: Radii::ZERO,
            opacity: 0.9,
            transform: Projective::IDENTITY,
            blend: BlendMode::Normal,
            filters: Vec::new(),
            effect: None,
            backdrop: vec![weft_base::Filter::Blur(8.0)],
        });
        let with_fg_backdrop = vec![opaque_full.clone(), backdrop_layer.clone(), Cmd::PopLayer];
        assert_eq!(
            Planner::find_opaque_occluder(&with_fg_backdrop, &f_full),
            None
        );
        let with_bg_backdrop = vec![backdrop_layer, Cmd::PopLayer, opaque_full];
        assert_eq!(
            Planner::find_opaque_occluder(&with_bg_backdrop, &f_full),
            Some(2)
        );
    }

    #[test]
    fn backdrop_reach_clamps_extreme_and_non_finite_outsets() {
        let bi = IRect {
            x0: 40,
            y0: 50,
            x1: 200,
            y1: 300,
        };
        let full = IRect {
            x0: 0,
            y0: 0,
            x1: 1920,
            y1: 1080,
        };
        for &blur in &[f32::INFINITY, f32::NAN, f32::NEG_INFINITY, 1e9, 5000.0] {
            let outset = filters::outset(&[weft_base::Filter::Blur(blur)]);
            let reach = backdrop_reach(outset, 2.0, 1920, 1080);
            assert!((0..=1920).contains(&reach), "blur={blur} reach={reach}");
            let r = bi.outset(reach).intersect(&full);
            assert!(!r.is_empty() && r.w() <= 1920 && r.h() <= 1080, "{r:?}");
        }
        assert_eq!(backdrop_reach(f32::INFINITY, 2.0, 1920, 1080), 0);
        assert_eq!(backdrop_reach(f32::NAN, 2.0, 1920, 1080), 0);
        assert_eq!(backdrop_reach(1e9, 2.0, 1920, 1080), 1920);
    }

    #[test]
    fn blur_plan_guards_non_finite_overflow_and_caps_to_max_dim() {
        let max_dim = 8192;
        for &sigma in &[f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 0.0, -5.0] {
            assert_eq!(
                blur_plan(64, 64, 1.0, sigma, false, max_dim),
                None,
                "sigma={sigma}"
            );
        }

        // Exact repros from #308: 1e9 (u32::MAX + 1 / 2 * pad overflow) and 5000.0 (30,064px OOM).
        for &sigma in &[1e9f32, 5000.0, f32::MAX] {
            let p = blur_plan(64, 64, 1.0, sigma, false, max_dim).expect("valid large blur");
            assert!(p.dims.0 <= max_dim && p.dims.1 <= max_dim, "{p:?}");
            assert!(p.dims.0 >= p.factor && p.dims.1 >= p.factor, "{p:?}");
            assert_eq!(p.dims.0 % p.factor, 0, "{p:?}");
            assert_eq!(p.dims.1 % p.factor, 0, "{p:?}");
            assert!(
                p.sigma.is_finite() && p.sigma > 0.0 && p.sigma <= 64.0,
                "{p:?}"
            );
            // Verify every downsample step stays in 1..=max_dim.
            let (mut w, mut h, mut k) = (p.dims.0, p.dims.1, p.factor);
            while k > 1 {
                w /= 2;
                h /= 2;
                assert!((1..=max_dim).contains(&w) && (1..=max_dim).contains(&h));
                k /= 2;
            }
            assert!((1..=max_dim).contains(&w) && (1..=max_dim).contains(&h));
        }

        // Ordinary blur keeps exact layout.
        let p = blur_plan(100, 100, 1.0, 8.0, false, max_dim).unwrap();
        assert_eq!(p.factor, 2);
        assert_eq!(p.pad, 26);
        assert_eq!(p.dims, (152, 152));
        assert_eq!(p.sigma, 4.0);

        // clamp_dim never produces 0 on NaN.
        assert_eq!(clamp_dim(f32::NAN, max_dim), 1);
        assert_eq!(clamp_dim(f32::INFINITY, max_dim), max_dim);
        assert_eq!(clamp_dim(f32::NEG_INFINITY, max_dim), 1);
    }
}
