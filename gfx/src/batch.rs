//! Which draw call an instance goes in.
//!
//! Painter's order is only seen where things overlap: an instance may join an earlier draw of the
//! same pipeline when nothing drawn since touches it. A page of cards (box, text, box, text, ..)
//! is then one draw of boxes and one of text, not one for each.
//!
//! A map of the target in tiles of a few px keeps, for each tile, the last draw that touched it.

use bytemuck::Pod;

use crate::gpu::Pipe;
use crate::plan::{Bind, IRect};

/// The sides of a tile, px, as shifts: 16 by 8, so that the text of one row and the box of the
/// next, which have some padding between them, seldom share one.
const TILE_X: i32 = 4;
const TILE_Y: i32 = 3;
/// How many draws are looked through for one to join.
const LOOK: usize = 24;

pub(crate) struct Draw {
    pub pipe: Pipe,
    pub bind: Bind,
    /// The part of the target it is cut to; `None` when all of it is where it may draw.
    pub scissor: Option<IRect>,
    pub count: u32,
    pub data: Vec<u8>,
}

impl Draw {
    /// A draw of one instance.
    pub fn one<T: Pod>(pipe: Pipe, bind: Bind, scissor: IRect, inst: &T) -> Draw {
        debug_assert_eq!(size_of::<T>(), pipe.stride());
        Draw {
            pipe,
            bind,
            scissor: Some(scissor),
            count: 1,
            data: bytemuck::bytes_of(inst).to_vec(),
        }
    }
}

/// What was drawn into one layer of a sheet, where it has a room of its own: a few boxes, which
/// are sooner looked through than the many tiles a card and its shadow cover.
#[derive(Default)]
pub(crate) struct Room {
    /// The pass it is of.
    pass: u32,
    len: usize,
    drawn: [(IRect, usize); ROOM],
}

const ROOM: usize = 8;

impl Room {
    fn last_under(&self, r: IRect) -> usize {
        let drawn = self.drawn[..self.len].iter();
        let under = drawn.filter(|(b, _)| !b.intersect(&r).is_empty());
        under.map(|&(_, draw)| draw).max().unwrap_or(0)
    }

    fn mark(&mut self, r: IRect, draw: usize) {
        if let Some((b, d)) = self.drawn[..self.len].last_mut()
            && *d == draw
        {
            *b = b.union(&r);
            return;
        }
        if self.len == ROOM {
            // All of it as one box, drawn last.
            let all = self.drawn.iter().copied();
            let one = all.reduce(|(a, d), (b, e)| (a.union(&b), d.max(e)));
            self.drawn[0] = one.unwrap_or_default();
            self.len = 1;
        }
        self.drawn[self.len] = (r, draw);
        self.len += 1;
    }
}

/// The draws of one pass on one target.
#[derive(Default)]
pub(crate) struct Batch {
    draws: Vec<Draw>,
    /// The pixels the tiles are of.
    area: IRect,
    cols: usize,
    /// For each tile one more than the last draw that touched it, counted from `floor`; 0 for none.
    /// Empty until there is a second draw.
    tiles: Vec<u16>,
    /// Draws before this one are not joined any more.
    floor: usize,
    /// What the first draw covers, while there are no tiles.
    first: IRect,
    /// How many passes there were before.
    pass: u32,
}

impl Batch {
    pub fn new(area: IRect) -> Batch {
        Batch {
            area,
            cols: (area.w() as usize).div_ceil(1 << TILE_X),
            ..Batch::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }

    /// Ends the pass: what comes next is drawn after all of it.
    pub fn take(&mut self) -> Vec<Draw> {
        self.tiles.clear();
        self.floor = 0;
        self.pass += 1;
        std::mem::take(&mut self.draws)
    }

    /// Adds instances that draw within `bounds` (px of the target).
    pub fn push<T: Pod>(
        &mut self,
        spare: &mut Vec<Vec<u8>>,
        pipe: Pipe,
        bind: Bind,
        scissor: Option<IRect>,
        bounds: IRect,
        insts: &[T],
    ) {
        debug_assert_eq!(size_of::<T>(), pipe.stride());
        let bounds = bounds.intersect(&self.area);
        if bounds.is_empty() || insts.is_empty() {
            return;
        }
        let joins = |d: &Draw| d.pipe == pipe && d.bind == bind && d.scissor == scissor;
        let i = if self.tiles.is_empty() {
            match self.draws.last() {
                Some(d) if joins(d) => {
                    self.first = self.first.union(&bounds);
                    self.add(self.draws.len() - 1, insts);
                    return;
                }
                None => {
                    self.first = bounds;
                    self.open(spare, pipe, bind, scissor);
                    self.add(0, insts);
                    return;
                }
                Some(_) => {
                    let rows = (self.area.h() as usize).div_ceil(1 << TILE_Y);
                    self.tiles.resize(self.cols * rows, 0);
                    self.mark(self.first, 1);
                    self.last_under(bounds)
                }
            }
        } else {
            self.last_under(bounds)
        };
        let at = match self.find(self.floor + i, joins) {
            Some(at) => at,
            None => {
                if self.draws.len() - self.floor >= usize::from(u16::MAX) {
                    self.floor = self.draws.len();
                    self.tiles.fill(0);
                }
                self.open(spare, pipe, bind, scissor)
            }
        };
        self.mark(bounds, (at - self.floor + 1) as u16);
        self.add(at, insts);
    }

    /// Like `push`, into a layer that has `room` for itself in the target. All that is drawn into
    /// such a target is.
    #[allow(clippy::too_many_arguments)]
    pub fn push_in<T: Pod>(
        &mut self,
        room: &mut Room,
        spare: &mut Vec<Vec<u8>>,
        pipe: Pipe,
        bind: Bind,
        scissor: Option<IRect>,
        bounds: IRect,
        insts: &[T],
    ) {
        debug_assert_eq!(size_of::<T>(), pipe.stride());
        if bounds.is_empty() || insts.is_empty() {
            return;
        }
        if room.pass != self.pass {
            (room.pass, room.len) = (self.pass, 0);
        }
        let joins = |d: &Draw| d.pipe == pipe && d.bind == bind && d.scissor == scissor;
        let at = match self.find(room.last_under(bounds), joins) {
            Some(at) => at,
            None => self.open(spare, pipe, bind, scissor),
        };
        room.mark(bounds, at);
        self.add(at, insts);
    }

    /// A draw to join, from the one at `from` on.
    fn find(&self, from: usize, joins: impl Fn(&Draw) -> bool) -> Option<usize> {
        let some = self.draws[from..].iter().take(LOOK);
        some.into_iter().position(joins).map(|k| from + k)
    }

    fn open(
        &mut self,
        spare: &mut Vec<Vec<u8>>,
        pipe: Pipe,
        bind: Bind,
        scissor: Option<IRect>,
    ) -> usize {
        self.draws.push(Draw {
            pipe,
            bind,
            scissor,
            count: 0,
            data: spare.pop().unwrap_or_default(),
        });
        self.draws.len() - 1
    }

    fn add<T: Pod>(&mut self, i: usize, insts: &[T]) {
        let d = &mut self.draws[i];
        d.count += insts.len() as u32;
        d.data.extend_from_slice(bytemuck::cast_slice(insts));
    }

    /// The tiles `r` (within `area`) touches: the columns, and the rows.
    fn span(&self, r: IRect) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let x = |v: i32| ((v - self.area.x0) >> TILE_X) as usize;
        let y = |v: i32| ((v - self.area.y0) >> TILE_Y) as usize;
        (x(r.x0)..x(r.x1 - 1) + 1, y(r.y0)..y(r.y1 - 1) + 1)
    }

    /// The last draw that touched a tile of `r`, or the first when none did: what an instance
    /// there may join, or any after it.
    fn last_under(&self, r: IRect) -> usize {
        let (cols, rows) = self.span(r);
        let mut last = 0;
        for y in rows {
            for &t in &self.tiles[y * self.cols..][cols.clone()] {
                last = last.max(t);
            }
        }
        usize::from(last).saturating_sub(1)
    }

    fn mark(&mut self, r: IRect, draw: u16) {
        let (cols, rows) = self.span(r);
        for y in rows {
            // Most are a few tiles wide, for which a call to fill them is the slower way.
            for t in &mut self.tiles[y * self.cols..][cols.clone()] {
                *t = draw;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bytemuck::Zeroable;

    use super::*;
    use crate::gpu::{GlyphInst, PrimInst};

    const AREA: IRect = IRect {
        x0: 0,
        y0: 0,
        x1: 400,
        y1: 400,
    };

    fn at(x: i32, y: i32, w: i32, h: i32) -> IRect {
        IRect {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        }
    }

    /// The pipelines and counts of what boxes (`true`) and texts drawn in this order become.
    fn plan(items: &[(bool, IRect)]) -> Vec<(Pipe, u32)> {
        let mut b = Batch::new(AREA);
        let mut spare = Vec::new();
        for &(boxed, r) in items {
            if boxed {
                b.push(
                    &mut spare,
                    Pipe::Prim,
                    Bind::None,
                    None,
                    r,
                    &[PrimInst::zeroed()],
                );
            } else {
                let glyphs = [GlyphInst::zeroed(); 3];
                b.push(&mut spare, Pipe::GlyphMask, Bind::Page(0), None, r, &glyphs);
            }
        }
        b.take().iter().map(|d| (d.pipe, d.count)).collect()
    }

    #[test]
    fn cards_apart_are_two_draws() {
        let cards = (0..10).flat_map(|i| {
            let y = i * 40;
            [(true, at(0, y, 300, 40)), (false, at(10, y + 9, 200, 18))]
        });
        assert_eq!(
            plan(&cards.collect::<Vec<_>>()),
            [(Pipe::Prim, 10), (Pipe::GlyphMask, 30)]
        );
    }

    #[test]
    fn a_box_over_a_text_is_drawn_after_it() {
        let got = plan(&[
            (true, at(0, 0, 100, 100)),
            (false, at(10, 10, 50, 20)),
            (true, at(40, 0, 100, 100)),
            (false, at(60, 10, 50, 20)),
            // Apart from all of them.
            (true, at(300, 300, 50, 50)),
        ]);
        assert_eq!(
            got,
            [
                (Pipe::Prim, 2),
                (Pipe::GlyphMask, 3),
                (Pipe::Prim, 1),
                (Pipe::GlyphMask, 3)
            ]
        );
    }

    #[test]
    fn what_is_out_of_the_area_is_left_out() {
        assert!(plan(&[(true, at(500, 0, 10, 10)), (false, at(0, -20, 10, 20))]).is_empty());
    }

    /// Layers with a room each: one draws box, text, box over the text. Each is in its order, and
    /// the boxes and texts of all of them are drawn together.
    #[test]
    fn layers_of_a_sheet_share_draws() {
        let mut b = Batch::new(AREA);
        let mut spare = Vec::new();
        for i in 0..4 {
            let mut room = Room::default();
            let area = at(i * 100, 0, 100, 100);
            for pipe in [Pipe::Prim, Pipe::GlyphMask, Pipe::Prim] {
                if pipe == Pipe::Prim {
                    let one = [PrimInst::zeroed()];
                    b.push_in(&mut room, &mut spare, pipe, Bind::None, None, area, &one);
                } else {
                    let one = [GlyphInst::zeroed()];
                    b.push_in(&mut room, &mut spare, pipe, Bind::Page(0), None, area, &one);
                }
            }
        }
        let got: Vec<_> = b.take().iter().map(|d| (d.pipe, d.count)).collect();
        assert_eq!(
            got,
            [(Pipe::Prim, 4), (Pipe::GlyphMask, 4), (Pipe::Prim, 4)]
        );
    }

    #[test]
    fn a_room_with_much_in_it_keeps_its_order() {
        let mut room = Room::default();
        for i in 0..20 {
            room.mark(at(i as i32 * 10, 0, 10, 10), i);
        }
        assert_eq!(room.last_under(at(195, 0, 1, 1)), 19);
        // What was drawn first is taken for as late as what it was put together with.
        assert!(room.last_under(at(0, 0, 1, 1)) >= 1);
        assert_eq!(room.last_under(at(0, 50, 10, 10)), 0);
    }

    #[test]
    fn a_pass_that_ended_is_not_joined() {
        let mut b = Batch::new(AREA);
        let mut spare = Vec::new();
        let mut push = |b: &mut Batch| {
            b.push(
                &mut spare,
                Pipe::Prim,
                Bind::None,
                None,
                AREA,
                &[PrimInst::zeroed()],
            );
        };
        push(&mut b);
        assert_eq!(b.take().len(), 1);
        assert!(b.is_empty());
        push(&mut b);
        assert_eq!(b.take()[0].count, 1);
    }
}
