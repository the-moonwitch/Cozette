use crate::Glyph;

/// Corners of a closed polygon. The last one connects back to the first.
pub type Contour = Vec<(i16, i16)>;

/// Unit steps, counterclockwise, so that adding one turns left.
const STEPS: [(isize, isize); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const EAST: usize = 0;
const NORTH: usize = 1;
const WEST: usize = 2;
const SOUTH: usize = 3;

/// Outlines a glyph's ink in pixel coordinates, with the ink on the left: outer contours run
/// counterclockwise and holes clockwise.
///
/// Every contour is a simple polygon made of alternating horizontal and vertical edges. Pixels
/// that only touch at a corner end up in contours that share that point and nothing else.
pub fn trace(glyph: &Glyph) -> Vec<Contour> {
    let (width, height) = (usize::from(glyph.width()), glyph.height());
    let bottom = i16::from(glyph.top()) + 1 - height as i16;
    // `y` counts up from the lowest ink row here.
    let ink = |x: usize, y: usize| {
        x < width && y < height && glyph.rows()[height - 1 - y] & (1 << (31 - x)) != 0
    };

    // Which directions the outline leaves each grid point in, as a bit set.
    let stride = width + 1;
    let mut exits = vec![0u8; stride * (height + 1)];
    for y in 0..height {
        for x in (0..width).filter(|&x| ink(x, y)) {
            let at = y * stride + x;
            if y == 0 || !ink(x, y - 1) {
                exits[at] |= 1 << EAST;
            }
            if !ink(x + 1, y) {
                exits[at + 1] |= 1 << NORTH;
            }
            if !ink(x, y + 1) {
                exits[at + stride + 1] |= 1 << WEST;
            }
            if x == 0 || !ink(x - 1, y) {
                exits[at + stride] |= 1 << SOUTH;
            }
        }
    }

    let mut contours = Vec::new();
    for start in 0..exits.len() {
        // The first point still in use is the lower left corner of either ink, which the outline
        // enters going south and leaves going east, or a hole, entered west and left north.
        while exits[start] != 0 {
            let mut corners: Vec<usize> = Vec::new();
            let is_ink = exits[start] & 1 << EAST != 0;
            let (mut at, mut heading) = (start, if is_ink { SOUTH } else { WEST });
            loop {
                // Coming back to a corner closes a loop. Cutting it off right there keeps a ring
                // whose ends touch diagonally from becoming a polygon that touches itself.
                if let Some(first) = corners.iter().position(|&corner| corner == at) {
                    contours.push(
                        corners
                            .drain(first..)
                            .map(|corner| {
                                let (x, y) = ((corner % stride) as i16, (corner / stride) as i16);
                                (i16::from(glyph.left()) + x, bottom + y)
                            })
                            .collect(),
                    );
                    if first == 0 {
                        break;
                    }
                }
                // Turning left first stays on the same pixel where two only share a corner.
                let next = [heading + 1, heading, heading + 3]
                    .map(|direction| direction % 4)
                    .into_iter()
                    .find(|&direction| exits[at] & 1 << direction != 0)
                    .expect("outlines are closed");
                if next != heading {
                    corners.push(at);
                }
                exits[at] &= !(1 << next);
                heading = next;
                let (dx, dy) = STEPS[heading];
                at = at.wrapping_add_signed(dx + dy * stride as isize);
            }
        }
    }
    contours
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::glyph_set::GlyphSet;

    /// Draws a glyph from rows of `#`, with the lower left character at `(left, bottom)`.
    fn glyph(left: i32, bottom: i32, rows: &[&str]) -> Glyph {
        let mut pixels = Vec::new();
        for (y, row) in rows.iter().rev().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|&(_, b)| b == b'#') {
                pixels.push((left + x as i32, bottom + y as i32));
            }
        }
        Glyph::from_pixels(6, &pixels).unwrap()
    }

    fn doubled_area(contour: &Contour) -> i32 {
        let next = contour.iter().cycle().skip(1);
        let cross = |(&(x0, y0), &(x1, y1)): (&(i16, i16), &(i16, i16))| {
            i32::from(x0) * i32::from(y1) - i32::from(x1) * i32::from(y0)
        };
        contour.iter().zip(next).map(cross).sum()
    }

    /// Fills the contours by winding number, checking that each pixel is covered at most once.
    fn fill(contours: &[Contour]) -> BTreeSet<(i32, i32)> {
        const ORIGIN: i16 = 16;
        let mut crossings = [[0; 64]; 32];
        for contour in contours {
            for (a, b) in contour.iter().zip(contour.iter().cycle().skip(1)) {
                for y in a.1.min(b.1)..a.1.max(b.1) {
                    let row = &mut crossings[(y + ORIGIN) as usize];
                    row[(a.0 + ORIGIN) as usize] += if b.1 < a.1 { 1 } else { -1 };
                }
            }
        }
        let mut pixels = BTreeSet::new();
        for (y, row) in (-i32::from(ORIGIN)..).zip(crossings) {
            let mut winding = 0;
            for (x, crossing) in (-i32::from(ORIGIN)..).zip(row) {
                winding += crossing;
                assert!(winding == 0 || winding == 1, "winding {winding}");
                if winding == 1 {
                    pixels.insert((x, y));
                }
            }
        }
        pixels
    }

    fn check(glyph: &Glyph, contours: &[Contour]) {
        assert_eq!(fill(contours), glyph.pixels().collect());
        for contour in contours {
            let distinct: BTreeSet<_> = contour.iter().collect();
            assert_eq!(distinct.len(), contour.len(), "visits a corner twice");
            for (i, a) in contour.iter().enumerate() {
                let b = contour[(i + 1) % contour.len()];
                let c = contour[(i + 2) % contour.len()];
                assert!((a.0 == b.0) != (a.1 == b.1), "slanted or empty edge");
                assert!((a.0 == b.0) != (b.0 == c.0), "collinear point");
            }
        }
    }

    #[test]
    fn a_hole_winds_the_other_way() {
        let ring = glyph(0, 0, &["###", "#.#", "###"]);
        let contours = trace(&ring);
        check(&ring, &contours);
        assert_eq!(contours[0], [(0, 0), (3, 0), (3, 3), (0, 3)]);
        assert_eq!(contours[1], [(1, 1), (1, 2), (2, 2), (2, 1)]);
        let areas: Vec<_> = contours.iter().map(doubled_area).collect();
        assert_eq!(areas, [18, -2]);
    }

    #[test]
    fn pixels_touching_at_a_corner_stay_separate() {
        for rows in [[".#", "#."], ["#.", ".#"]] {
            let pair = glyph(0, 0, &rows);
            let contours = trace(&pair);
            check(&pair, &contours);
            assert_eq!(contours.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4]);
        }
    }

    #[test]
    fn a_ring_closed_only_by_a_corner_has_a_separate_hole() {
        for rows in [
            ["###", "#.#", "##."],
            ["###", "#.#", ".##"],
            ["##.", "#.#", "###"],
            [".##", "#.#", "###"],
        ] {
            let ring = glyph(0, 0, &rows);
            let contours = trace(&ring);
            check(&ring, &contours);
            let mut areas: Vec<_> = contours.iter().map(doubled_area).collect();
            areas.sort();
            assert_eq!(areas, [-2, 16], "{rows:?}");
        }
    }

    #[test]
    fn overhang_keeps_its_negative_coordinates() {
        let tail = glyph(-1, -3, &["#"]);
        assert_eq!(trace(&tail), [[(-1, -3), (0, -3), (0, -2), (-1, -2)]]);
    }

    #[test]
    fn every_baseline_glyph_traces_back_to_its_pixels() {
        let baseline = GlyphSet::parse(include_str!("../../../../review/baseline.txt")).unwrap();
        for glyph in baseline.base.values() {
            check(glyph, &trace(glyph));
            let bold = glyph.emboldened();
            check(&bold, &trace(&bold));
        }
    }
}
