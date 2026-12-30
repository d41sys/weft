//! Pictures of small layers that are kept for the next frame, where a layer that only moved or
//! faded is drawn from the picture it had: cards that slide in, a row that is dragged.

use weft_base::{Point, Rect};

use crate::damage::cmds_equal;
use crate::gpu::Pool;
use crate::{Cmd, DisplayList};

/// The picture of a layer, in a sheet.
#[derive(Clone, Copy)]
pub(crate) struct KeptLayer {
    /// Its commands in the list it was drawn from: those between its `PushLayer` and `PopLayer`.
    pub from: usize,
    pub len: usize,
    /// The sheet, and the picture's place in it.
    pub sheet: usize,
    pub at: (u32, u32),
    pub w: u32,
    pub h: u32,
    /// What of the layer it shows: its corner, in whole pixels of `scale` from the origin of what
    /// the layer is in.
    pub corner: (f32, f32),
    /// What the layer is cut to.
    pub bounds: Rect,
    pub scale: f32,
    pub origin: Point,
}

/// A sheet with such pictures.
pub(crate) struct KeptSheet {
    pub tex: usize,
    pub side: u32,
    pub row: (u32, u32, u32),
    /// The pixels given out in it since it was cleared.
    pub placed: u64,
}

#[derive(Default)]
pub(crate) struct Kept {
    pub sheets: Vec<KeptSheet>,
    /// In the order of the list.
    pub layers: Vec<KeptLayer>,
}

impl Kept {
    pub fn clear(&mut self, pool: &mut Pool, frame: u64) {
        for s in self.sheets.drain(..) {
            pool.free(s.tex, frame);
        }
        self.layers.clear();
    }
}

/// The pictures of the last frame, looked up in the order of the list.
pub(crate) struct Earlier<'a> {
    list: &'a DisplayList,
    layers: Vec<KeptLayer>,
    next: usize,
}

/// How many layers that are gone are passed over to find one.
const LOOK: usize = 8;

impl<'a> Earlier<'a> {
    pub fn new(list: &'a DisplayList, layers: Vec<KeptLayer>) -> Earlier<'a> {
        Earlier {
            list,
            layers,
            next: 0,
        }
    }

    /// The picture that shows `cmds` cut to `bounds` at `scale`, and all of `w` by `h` px from
    /// `corner` on.
    pub fn find(
        &mut self,
        cmds: &[Cmd],
        bounds: Rect,
        corner: (f32, f32),
        w: u32,
        h: u32,
        scale: f32,
    ) -> Option<KeptLayer> {
        let same = |k: &KeptLayer| {
            k.len == cmds.len()
                && k.scale == scale
                && k.bounds == bounds
                && self.list.cmds[k.from..k.from + k.len]
                    .iter()
                    .zip(cmds)
                    .all(|(a, b)| cmds_equal(a, b))
        };
        let ahead = self.layers[self.next..].iter().take(LOOK);
        let i = self.next + ahead.into_iter().position(same)?;
        self.next = i + 1;
        let k = self.layers[i];
        let all = k.corner.0 <= corner.0
            && k.corner.1 <= corner.1
            && k.corner.0 + k.w as f32 >= corner.0 + w as f32
            && k.corner.1 + k.h as f32 >= corner.1 + h as f32;
        all.then_some(k)
    }
}

/// Whether what `cmds` draw is all in them. A picture may be another by the next frame, and a
/// layer in the layer draws from what is around it.
pub(crate) fn can_keep(cmds: &[Cmd]) -> bool {
    cmds.iter().all(|c| {
        matches!(
            c,
            Cmd::Rect { .. }
                | Cmd::Border { .. }
                | Cmd::Shadow { .. }
                | Cmd::Text { .. }
                | Cmd::Path { .. }
                | Cmd::PushClip { .. }
                | Cmd::PopClip
        )
    })
}
