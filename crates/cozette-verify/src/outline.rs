use ttf_parser::OutlineBuilder;

/// The edges of an outline, in font units. Every contour is closed.
#[derive(Default)]
pub struct Outline {
    edges: Vec<[(f32, f32); 2]>,
    start: (f32, f32),
    last: (f32, f32),
    curved: bool,
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.start = (x, y);
        self.last = (x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if self.last != (x, y) {
            self.edges.push([self.last, (x, y)]);
            self.last = (x, y);
        }
    }

    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.curved = true;
        self.line_to(x, y);
    }

    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.curved = true;
        self.line_to(x, y);
    }

    fn close(&mut self) {
        let (x, y) = self.start;
        self.line_to(x, y);
    }
}

impl Outline {
    pub fn is_blank(&self) -> bool {
        self.edges.is_empty()
    }

    /// Why the outline isn't made of whole pixels, if it isn't.
    ///
    /// An outline whose edges all run along pixel boundaries can't cover part of a pixel, so
    /// together with [`Self::ink`] this proves that pixels are either fully covered or untouched.
    pub fn misfit(&self, pixel: u16) -> Option<String> {
        if self.curved {
            return Some("outline has a curve".into());
        }
        let pixel = f32::from(pixel);
        self.edges.iter().find_map(|&[from, to]| {
            if from.0 % pixel != 0.0 || from.1 % pixel != 0.0 {
                Some(format!("outline point {from:?} is off the pixel grid"))
            } else if from.0 != to.0 && from.1 != to.1 {
                Some(format!("outline has a diagonal from {from:?} to {to:?}"))
            } else {
                None
            }
        })
    }

    /// `(left, bottom, right, top)`.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut points = self.edges.iter().map(|&[from, _]| from);
        let (x, y) = points.next()?;
        Some(points.fold((x, y, x, y), |(l, b, r, t), (x, y)| {
            (l.min(x), b.min(y), r.max(x), t.max(y))
        }))
    }

    /// Every pixel whose centre is inside the outline by the nonzero rule, wherever it is.
    pub fn ink(&self, pixel: u16) -> Vec<(i32, i32)> {
        let Some((_, bottom, _, top)) = self.bounds() else {
            return Vec::new();
        };
        let pixel = f64::from(pixel);
        // The first pixel whose centre is at or after a coordinate.
        let first = |at: f64| (at / pixel - 0.5).ceil() as i32;
        let mut ink = Vec::new();
        let mut crossings: Vec<(f64, i32)> = Vec::new();
        for y in first(bottom.into())..first(top.into()) {
            let centre = (f64::from(y) + 0.5) * pixel;
            crossings.clear();
            for &[from, to] in &self.edges {
                let [(x0, y0), (x1, y1)] = [from, to].map(|(x, y)| (f64::from(x), f64::from(y)));
                if (y0 <= centre) != (y1 <= centre) {
                    let x = x0 + (centre - y0) / (y1 - y0) * (x1 - x0);
                    crossings.push((x, if y1 > y0 { 1 } else { -1 }));
                }
            }
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            for pair in crossings.windows(2) {
                winding += pair[0].1;
                if winding != 0 {
                    ink.extend((first(pair[0].0)..first(pair[1].0)).map(|x| (x, y)));
                }
            }
        }
        ink
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(contours: &[&[(i32, i32)]]) -> Outline {
        let mut outline = Outline::default();
        for contour in contours {
            for (index, &(x, y)) in contour.iter().enumerate() {
                if index == 0 {
                    outline.move_to(x as f32, y as f32);
                } else {
                    outline.line_to(x as f32, y as f32);
                }
            }
            outline.close();
        }
        outline
    }

    fn sorted(mut ink: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
        ink.sort();
        ink
    }

    #[test]
    fn winding_decides_what_is_a_hole() {
        let outer = [(0, 0), (0, 30), (30, 30), (30, 0)];
        let hole = [(10, 10), (20, 10), (20, 20), (10, 20)];
        let mut solid = hole;
        solid.reverse();
        let with_hole = outline(&[&outer, &hole]).ink(10);
        assert_eq!(with_hole.len(), 8);
        assert!(!with_hole.contains(&(1, 1)));
        // An even-odd fill would leave a hole here too.
        let overlapping = sorted(outline(&[&outer, &solid]).ink(10));
        assert_eq!(overlapping.len(), 9);
        assert!(overlapping.windows(2).all(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn stray_ink_is_found_far_from_the_cell() {
        let far = [(-500, -900), (-500, -890), (-490, -890), (-490, -900)];
        assert_eq!(outline(&[&far]).ink(10), [(-50, -90)]);
    }

    #[test]
    fn partly_covered_pixels_are_misfits() {
        let whole = outline(&[&[(0, 0), (0, 10), (10, 10), (10, 0)]]);
        assert_eq!(whole.misfit(10), None);
        // Both of these still cover the centre.
        let shrunk = outline(&[&[(0, 0), (0, 10), (9, 10), (9, 0)]]);
        assert_eq!(shrunk.ink(10), whole.ink(10));
        assert!(shrunk.misfit(10).is_some());
        let cut = outline(&[&[(0, 0), (0, 10), (10, 10), (20, 0)]]);
        assert!(cut.misfit(10).is_some());
    }
}
