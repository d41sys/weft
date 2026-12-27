//! Where the land of the world is, on a grid of two degrees.

use weft::{Path, Point};

/// Cells along a parallel and along a meridian.
pub(super) const COLS: usize = 180;
pub(super) const ROWS: usize = 90;

/// A row for each two degrees from the north pole down; in a row, a bit for each two degrees
/// from 180° west, the first the highest of the 60 bits in each part. Made from the 1:110m land
/// of Natural Earth (naturalearthdata.com), which is in the public domain.
#[rustfmt::skip]
const LAND: [[u64; 3]; ROWS] = [
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x0000000000007fc, 0x01ffc0000000000, 0x000000000000000],
    [0x00000000001ffff, 0xfffffe000000000, 0x000060000000000],
    [0x00000000063ff1f, 0xfffff0000fc0000, 0x00007c000000000],
    [0x000000070023e1f, 0xfffff0000600000, 0x00000f000000000],
    [0x0000000078afc00, 0x7ffff0000000003, 0x8007ffe001c0000],
    [0x0000000f89b7f00, 0x3fffe000000000c, 0x003fffffc0c0000],
    [0x00180009fc77fe0, 0x3fffe000003800c, 0x1dfffffffffe800],
    [0x00fffffffedd8f0, 0x1fff800003ff800, 0xeffffffffffffff],
    [0xf0ffffffffff87e, 0x1ff8000007ffcbf, 0xfffffffffffffff],
    [0x33fffffffffd9f8, 0x0fc03e001fbf3ff, 0xfffffffffffffff],
    [0x00fffffffff803c, 0x078000007f7ffff, 0xfffffffffffffff],
    [0x01ffffffffe01e0, 0x038000007e7ffff, 0xffffffffffff3f0],
    [0x00780fffffe01f4, 0x000000007e3ffff, 0xffffffffff86200],
    [0x003401fffff80fe, 0x000000182c7ffff, 0xffffffffff00f00],
    [0x000000ffffff9ff, 0x8000003c28fffff, 0xfffffffffc00e00],
    [0x0000007fffff9ff, 0xc000006efffffff, 0xffffffffffc0c00],
    [0x0000003ffffffff, 0xc000001ffffffff, 0xffffffffff40000],
    [0x0000001fffffffc, 0x60000007fffffff, 0xffffffffff40000],
    [0x0000000fffffffc, 0x10000007fffffff, 0xfffffffffe40000],
    [0x0000000fffffffe, 0x00000007f7f97df, 0xfffffffffc00000],
    [0x0000000ffffffe0, 0x0000003f1bf03cf, 0xfffffffff8c0000],
    [0x0000000ffffffc0, 0x0000003e26fffe7, 0xffffffffe080000],
    [0x0000000ffffff80, 0x0000007c00dffe7, 0xfffffff8c080000],
    [0x00000007fffff00, 0x00000038640fff7, 0xfffffffe6300000],
    [0x00000003fffff00, 0x0000001fe000fff, 0xfffffffc4f00000],
    [0x00000001ffffc00, 0x0000003ff001fff, 0xfffffffe1800000],
    [0x00000000ffff800, 0x0000007ffefffff, 0xfffffffe0000000],
    [0x000000007fe0c00, 0x0000007ffffffdf, 0xfffffffe0000000],
    [0x000000005f80400, 0x000001fffffefe7, 0xfffffffc0000000],
    [0x000000002f80000, 0x000003ffffffff4, 0x1ffffffc0000000],
    [0x000000000780400, 0x000003ffffff7ff, 0x0ffffff20000000],
    [0x0000000007c4100, 0x000007ffffffbfe, 0x07fcff400000000],
    [0x0000000003cc060, 0x000003ffffffbfe, 0x03f07e800000000],
    [0x0000000000fc000, 0x000003ffffffdf8, 0x01e07f020000000],
    [0x00000000000f000, 0x000007ffffffdf0, 0x01c01f820000000],
    [0x000000000003000, 0x000003fffffff80, 0x01c01f810000000],
    [0x0000000000010f0, 0x000003fffffff70, 0x00c013018000000],
    [0x000000000000fff, 0x000001fffffffe0, 0x00a012008000000],
    [0x0000000000001ff, 0x800000fffffffe0, 0x002008008000000],
    [0x0000000000001ff, 0xf000006c7ffffc0, 0x00002c180000000],
    [0x0000000000001ff, 0xf80000001ffff80, 0x000014380000000],
    [0x0000000000003ff, 0xf80000001ffff00, 0x00001cfa0000000],
    [0x0000000000003ff, 0xfe0000003fffe00, 0x00000c7a0800000],
    [0x0000000000003ff, 0xffc000001fffc00, 0x000006760f80000],
    [0x0000000000007ff, 0xfff000000fffc00, 0x0000020003e4000],
    [0x0000000000003ff, 0xfff800000fffc00, 0x000001c001f0000],
    [0x0000000000003ff, 0xfff800000fffc00, 0x0000000000d8000],
    [0x0000000000001ff, 0xfff0000007ffc00, 0x000000000000000],
    [0x0000000000000ff, 0xffe000000fffc20, 0x000000001c40000],
    [0x0000000000000ff, 0xffe000000fffc20, 0x00000000fc60000],
    [0x00000000000003f, 0xffc000000fffce0, 0x00000001ffe0000],
    [0x00000000000001f, 0xffc000000fff0e0, 0x00000001fff0000],
    [0x00000000000001f, 0xffc0000007ff0c0, 0x0000000ffff8080],
    [0x00000000000001f, 0xff80000007ff0c0, 0x0000001ffff8000],
    [0x00000000000001f, 0xfc00000007fe080, 0x0000001ffffc000],
    [0x00000000000001f, 0xfc00000003fc000, 0x0000001ffffe000],
    [0x00000000000003f, 0xf800000003fc000, 0x0000001ffffe000],
    [0x00000000000003f, 0xf800000001f8000, 0x0000000ffffe000],
    [0x00000000000003f, 0xf000000001f0000, 0x0000000f07fc000],
    [0x00000000000003f, 0xc00000000000000, 0x0000000801f8000],
    [0x00000000000007f, 0xc00000000000000, 0x0000000000f8004],
    [0x00000000000007e, 0x000000000000000, 0x000000000000006],
    [0x00000000000007e, 0x000000000000000, 0x000000000010008],
    [0x00000000000007c, 0x000000000000000, 0x000000000010018],
    [0x000000000000078, 0x000000000000000, 0x000000000000030],
    [0x0000000000000f8, 0x000000000000000, 0x000000000000000],
    [0x0000000000000f0, 0x000000000000000, 0x080000000000000],
    [0x0000000000000f0, 0x000000000000000, 0x000000000000000],
    [0x000000000000070, 0x000000000000000, 0x000000000000000],
    [0x000000000000038, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000000, 0x000000000000000, 0x000000000000000],
    [0x000000000000002, 0x000000000000000, 0x000000000000000],
    [0x00000000000000c, 0x00000000000001e, 0x00060ffbffe0000],
    [0x00000000000002c, 0x0000000000033ff, 0xf87fffffffff000],
    [0x00000000000003e, 0x00000001fffffff, 0xf3fffffffffffe0],
    [0x0000000003c403f, 0x000003fffffffff, 0xfffffffffffffe0],
    [0x00000ffff7ffffc, 0x000007fffffffff, 0xfffffffffffff80],
    [0x0001fffffffff80, 0x0001fffffffffff, 0xfffffffffffff00],
    [0x004fffffffffe00, 0x070ffffffffffff, 0xfffffffffffff80],
    [0x0001fffffffffe4, 0x080ffffffffffff, 0xffffffffffffc00],
    [0x0007fffffffffff, 0xfffffffffffffff, 0xfffffffffffffc0],
    [0xff81fffffffffff, 0xfffffffffffffff, 0xfffffffffffffff],
    [0xfffffffffffffff, 0xfffffffffffffff, 0xfffffffffffffff],
    [0xfffffffffffffff, 0xfffffffffffffff, 0xfffffffffffffff],
];

/// Whether the cell `col` of the row `row` is land.
fn is_land(row: usize, col: usize) -> bool {
    LAND[row][col / 60] >> (59 - col % 60) & 1 == 1
}

/// The land as boxes on a map of [`COLS`] by [`ROWS`], a box for each run of cells of a row.
pub(super) fn map() -> Path {
    let mut p = Path::new();
    for row in 0..ROWS {
        let mut col = 0;
        while col < COLS {
            let from = col;
            while col < COLS && is_land(row, col) {
                col += 1;
            }
            if col > from {
                let (x0, x1, y0) = (from as f32, col as f32, row as f32);
                p.move_to(Point::new(x0, y0))
                    .line_to(Point::new(x1, y0))
                    .line_to(Point::new(x1, y0 + 1.0))
                    .line_to(Point::new(x0, y0 + 1.0));
                p.close();
            } else {
                col += 1;
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_places_are_on_land_or_at_sea() {
        let at = |lat: f32, lon: f32| {
            is_land(
                ((90.0 - lat) / 2.0) as usize,
                ((lon + 180.0) / 2.0) as usize,
            )
        };
        assert!(at(48.0, 2.0) && at(39.0, -98.0) && at(-25.0, 134.0) && at(-10.0, -55.0));
        assert!(!at(0.0, -150.0) && !at(35.0, -40.0) && !at(-30.0, 80.0));
    }
}
