#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn area(&self) -> f64 {
        self.w * self.h
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
}

/// Worst (largest) aspect ratio in `areas[start..end]` for a row whose total
/// area is `area` laid along `side`. Mirrors `DMWorstRatio` from the macOS app.
fn worst_ratio(areas: &[f64], start: usize, end: usize, area: f64, side: f64) -> f64 {
    let thick = area / side;
    let mut worst = 1.0;
    for &value in &areas[start..end] {
        if value <= 0.0 || !value.is_finite() {
            continue;
        }
        let len = value / thick;
        if len <= 0.0 || !len.is_finite() {
            continue;
        }
        let ratio = if thick > len { thick / len } else { len / thick };
        if ratio > worst {
            worst = ratio;
        }
    }
    worst
}

/// Squarified treemap layout. `areas` are positive relative weights; they should
/// already be sorted descending for the intended reading order. Returns one rect
/// per input area inside `bounds`, or empty rects when totals/bounds are invalid.
pub fn squarify(areas: &[f64], bounds: Rect) -> Vec<Rect> {
    let count = areas.len();
    let mut rects = vec![Rect::default(); count];
    if count == 0 {
        return rects;
    }
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.w.is_finite()
        || !bounds.h.is_finite()
        || bounds.w <= 0.0
        || bounds.h <= 0.0
    {
        return rects;
    }

    // Collect usable weights (finite and positive) and their original indices so
    // invalid/zero entries keep their default empty rect without breaking layout.
    let mut total = 0.0f64;
    for &area in areas {
        if area.is_finite() && area > 0.0 {
            total += area;
        }
    }
    if !total.is_finite() || total <= 0.0 {
        return rects;
    }
    let bounds_area = bounds.w * bounds.h;
    if !bounds_area.is_finite() || bounds_area <= 0.0 {
        return rects;
    }
    let scale = bounds_area / total;
    if !scale.is_finite() || scale <= 0.0 {
        return rects;
    }

    let mut indices: Vec<usize> = Vec::with_capacity(count);
    let mut scaled: Vec<f64> = Vec::with_capacity(count);
    for (index, &area) in areas.iter().enumerate() {
        if area.is_finite() && area > 0.0 {
            let value = area * scale;
            if value.is_finite() && value > 0.0 {
                indices.push(index);
                scaled.push(value);
            }
        }
    }
    let n = scaled.len();
    if n == 0 {
        return rects;
    }

    let mut x = bounds.x;
    let mut y = bounds.y;
    let mut w = bounds.w;
    let mut h = bounds.h;
    let mut i = 0usize;
    while i < n {
        let side = w.min(h);
        if !(side > 0.0001) {
            break;
        }
        let mut j = i + 1;
        let mut row_area = scaled[i];
        let mut best = worst_ratio(&scaled, i, j, row_area, side);
        while j < n {
            let next_area = row_area + scaled[j];
            let ratio = worst_ratio(&scaled, i, j + 1, next_area, side);
            if ratio > best {
                break;
            }
            row_area = next_area;
            best = ratio;
            j += 1;
        }
        let thick = row_area / side;
        if !thick.is_finite() || thick <= 0.0 {
            break;
        }
        let mut offset = 0.0;
        if w >= h {
            for k in i..j {
                let tile_height = scaled[k] / thick;
                rects[indices[k]] = Rect::new(x, y + offset, thick, tile_height);
                offset += tile_height;
            }
            x += thick;
            w -= thick;
        } else {
            for k in i..j {
                let tile_width = scaled[k] / thick;
                rects[indices[k]] = Rect::new(x + offset, y, tile_width, thick);
                offset += tile_width;
            }
            y += thick;
            h -= thick;
        }
        i = j;
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64, tol: f64, what: &str) {
        assert!(
            (actual - expected).abs() <= tol,
            "{what}: expected {expected}, got {actual}"
        );
    }

    fn verify_layout(areas: &[f64], bounds: Rect, rects: &[Rect]) {
        assert_eq!(rects.len(), areas.len());

        let total: f64 = areas.iter().filter(|a| a.is_finite() && **a > 0.0).sum();
        let bounds_area = bounds.area();

        let mut rect_area = 0.0;
        for (index, rect) in rects.iter().enumerate() {
            let expected = if areas[index].is_finite() && areas[index] > 0.0 {
                bounds_area * areas[index] / total
            } else {
                0.0
            };
            assert_close(rect.area(), expected, 1e-6, "rect area");
            if expected == 0.0 {
                assert!(
                    rect.is_empty() || (rect.w == 0.0 && rect.h == 0.0),
                    "invalid area {index} should map to an empty rect, got {rect:?}"
                );
                continue;
            }
            assert!(rect.w > 0.0 && rect.h > 0.0, "rect {index} must be positive: {rect:?}");
            assert!(rect.x >= bounds.x - 1e-6, "rect {index} left out of bounds: {rect:?}");
            assert!(rect.y >= bounds.y - 1e-6, "rect {index} top out of bounds: {rect:?}");
            assert!(
                rect.right() <= bounds.right() + 1e-6,
                "rect {index} right out of bounds: {rect:?}"
            );
            assert!(
                rect.bottom() <= bounds.bottom() + 1e-6,
                "rect {index} bottom out of bounds: {rect:?}"
            );
            rect_area += rect.area();
        }
        assert_close(rect_area, bounds_area, 1e-6, "total tiled area");

        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let a = rects[i];
                let b = rects[j];
                let overlap_w = (a.right().min(b.right()) - a.x.max(b.x)).max(0.0);
                let overlap_h = (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0.0);
                let overlap = overlap_w * overlap_h;
                assert!(
                    overlap <= 1e-9,
                    "rects {i} {a:?} and {j} {b:?} overlap by {overlap}"
                );
            }
        }
    }

    #[test]
    fn mac_vector_fills_bounds_without_overlap() {
        let areas = [0.40, 0.25, 0.20, 0.10, 0.05];
        let bounds = Rect::new(10.0, 20.0, 400.0, 300.0);
        let rects = squarify(&areas, bounds);
        assert_eq!(rects.len(), 5);
        verify_layout(&areas, bounds, &rects);
    }

    #[test]
    fn mac_vector_matches_macos_reference_rects() {
        // Output captured from DMSquarify in src/DMTreemapView.m on macOS.
        let areas = [0.40, 0.25, 0.20, 0.10, 0.05];
        let bounds = Rect::new(10.0, 20.0, 400.0, 300.0);
        let rects = squarify(&areas, bounds);
        let expected = [
            Rect::new(10.0, 20.0, 160.0, 300.0),
            Rect::new(170.0, 20.0, 240.0, 125.0),
            Rect::new(170.0, 145.0, 137.14285714285714, 175.0),
            Rect::new(307.14285714285711, 145.0, 102.85714285714286, 116.66666666666666),
            Rect::new(307.14285714285711, 261.66666666666663, 102.85714285714285, 58.333333333333336),
        ];
        assert_eq!(rects.len(), expected.len());
        for (index, (actual, want)) in rects.iter().zip(expected.iter()).enumerate() {
            assert_close(actual.x, want.x, 1e-9, &format!("rect {index} x"));
            assert_close(actual.y, want.y, 1e-9, &format!("rect {index} y"));
            assert_close(actual.w, want.w, 1e-9, &format!("rect {index} w"));
            assert_close(actual.h, want.h, 1e-9, &format!("rect {index} h"));
        }
    }

    #[test]
    fn empty_areas_return_empty_vec() {
        let rects = squarify(&[], Rect::new(0.0, 0.0, 100.0, 100.0));
        assert!(rects.is_empty());
    }

    #[test]
    fn all_zero_areas_return_empty_rects() {
        let areas = [0.0, 0.0, 0.0];
        let rects = squarify(&areas, Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(rects, vec![Rect::default(); 3]);
    }

    #[test]
    fn invalid_bounds_return_empty_rects() {
        let areas = [1.0, 2.0, 3.0];
        let cases = [
            Rect::new(0.0, 0.0, 0.0, 100.0),
            Rect::new(0.0, 0.0, 100.0, 0.0),
            Rect::new(0.0, 0.0, -10.0, 100.0),
            Rect::new(0.0, 0.0, 100.0, -10.0),
            Rect::new(f64::NAN, 0.0, 100.0, 100.0),
            Rect::new(0.0, 0.0, f64::INFINITY, 100.0),
            Rect::new(0.0, 0.0, f64::NAN, 100.0),
        ];
        for bounds in cases {
            let rects = squarify(&areas, bounds);
            assert_eq!(rects.len(), areas.len());
            assert!(rects.iter().all(|r| *r == Rect::default()), "bounds {bounds:?}");
        }
    }

    #[test]
    fn single_area_fills_bounds() {
        let areas = [42.0];
        let bounds = Rect::new(5.0, 7.0, 120.0, 80.0);
        let rects = squarify(&areas, bounds);
        assert_eq!(rects.len(), 1);
        let r = rects[0];
        assert_close(r.x, 5.0, 1e-9, "x");
        assert_close(r.y, 7.0, 1e-9, "y");
        assert_close(r.w, 120.0, 1e-9, "w");
        assert_close(r.h, 80.0, 1e-9, "h");
    }

    #[test]
    fn zero_and_invalid_areas_mixed_with_positive() {
        let areas = [0.0, 0.5, f64::NAN, 0.25, -1.0, f64::INFINITY, 0.25, 0.0];
        let bounds = Rect::new(10.0, 20.0, 400.0, 300.0);
        let rects = squarify(&areas, bounds);
        assert_eq!(rects.len(), areas.len());
        for index in [0usize, 2, 4, 5, 7] {
            assert_eq!(rects[index], Rect::default(), "index {index}");
        }
        verify_layout(&areas, bounds, &rects);
    }

    #[test]
    fn tall_and_wide_bounds_both_tile() {
        let areas = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
        for bounds in [
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(-50.0, 12.5, 60.0, 300.0),
            Rect::new(3.0, 4.0, 800.0, 50.0),
        ] {
            let rects = squarify(&areas, bounds);
            verify_layout(&areas, bounds, &rects);
        }
    }

    #[test]
    fn rect_helpers_are_consistent() {
        let r = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(r.right(), 40.0);
        assert_eq!(r.bottom(), 60.0);
        assert_eq!(r.area(), 1200.0);
        assert!(!r.is_empty());
        assert!(Rect::default().is_empty());
        assert!(Rect::new(0.0, 0.0, 0.0, 10.0).is_empty());
        assert!(Rect::new(0.0, 0.0, 10.0, -1.0).is_empty());
    }
}
