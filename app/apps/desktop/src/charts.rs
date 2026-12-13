//! Pure chart geometry (no Slint types besides the plain values), tested with `cargo test`.

/// Pie slices from counts: (start, sweep) in degrees, clockwise from 12 o'clock.
pub fn pie_angles(counts: &[i32]) -> Vec<(f32, f32)> {
    let total: i32 = counts.iter().sum();
    let mut start = 0.0f32;
    counts
        .iter()
        .map(|&c| {
            let sweep = if total > 0 { c as f32 / total as f32 * 360.0 } else { 0.0 };
            let s = (start, sweep);
            start += sweep;
            s
        })
        .collect()
}

/// Rounded percentages ("19%") that add up to exactly 100 (largest remainder).
pub fn percentages(counts: &[i32]) -> Vec<i32> {
    let total: i32 = counts.iter().sum();
    if total == 0 {
        return vec![0; counts.len()];
    }
    let raw: Vec<f64> = counts.iter().map(|&c| c as f64 * 100.0 / total as f64).collect();
    let mut out: Vec<i32> = raw.iter().map(|r| r.floor() as i32).collect();
    let mut rest = 100 - out.iter().sum::<i32>();
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|&a, &b| (raw[b] - raw[b].floor()).total_cmp(&(raw[a] - raw[a].floor())));
    for i in order {
        if rest == 0 {
            break;
        }
        if counts[i] > 0 {
            out[i] += 1;
            rest -= 1;
        }
    }
    out
}

/// Polar hit test: index of the slice containing `angle` (degrees, clockwise from
/// 12 o'clock, 0..360) given each slice's cumulative end angle. Empty slices are skipped.
pub fn slice_at(ends: &[f32], angle: f32) -> i32 {
    if ends.is_empty() {
        return -1;
    }
    let mut prev = 0.0f32;
    for (i, &e) in ends.iter().enumerate() {
        if e > prev && angle >= prev && angle < e {
            return i as i32;
        }
        prev = e;
    }
    // angle == 360 or rounding: last non-empty slice
    let mut prev = 0.0;
    let mut last = -1;
    for (i, &e) in ends.iter().enumerate() {
        if e > prev {
            last = i as i32;
        }
        prev = e;
    }
    last
}

/// Line chart insets, same geometry as the canvas: 14px on the sides, 10px top/bottom.
pub const LINE_INSET_X: f32 = 14.0;
pub const LINE_INSET_Y: f32 = 10.0;

/// SVG path "M x y L x y ..." of a series fitted in `w` x `h` px.
pub fn line_path(values: &[i32], y_max: i32, w: f32, h: f32) -> String {
    if values.is_empty() {
        return String::new();
    }
    let n = values.len();
    let step = if n > 1 { (w - 2.0 * LINE_INSET_X) / (n - 1) as f32 } else { 0.0 };
    let y_max = y_max.max(1) as f32;
    let mut p = String::new();
    for (i, v) in values.iter().enumerate() {
        let x = LINE_INSET_X + i as f32 * step;
        let y = h - LINE_INSET_Y - *v as f32 / y_max * (h - 2.0 * LINE_INSET_Y);
        if i > 0 {
            p.push(' ');
        }
        p += &format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" });
    }
    p
}

/// Point at distance `s` along a rounded rectangle, clockwise from the end of the top-left
/// corner. Half a pixel inside, so a 1 px stroke is not clipped.
fn outline_point(s: f32, w: f32, h: f32, r: f32) -> (f32, f32) {
    use std::f32::consts::FRAC_PI_2;
    let (right, bottom) = (w - 0.5, h - 0.5);
    let (sx, sy, arc) = (w - 1.0 - 2.0 * r, h - 1.0 - 2.0 * r, r * FRAC_PI_2);
    // (length, start of the side, direction, centre of the corner after it, start angle)
    let sides = [
        (sx, (0.5 + r, 0.5), (1.0, 0.0), (right - r, 0.5 + r), -FRAC_PI_2),
        (sy, (right, 0.5 + r), (0.0, 1.0), (right - r, bottom - r), 0.0),
        (sx, (right - r, bottom), (-1.0, 0.0), (0.5 + r, bottom - r), FRAC_PI_2),
        (sy, (0.5, bottom - r), (0.0, -1.0), (0.5 + r, 0.5 + r), 2.0 * FRAC_PI_2),
    ];
    let mut s = s.rem_euclid(2.0 * (sx + sy) + 4.0 * arc);
    for (len, start, dir, centre, angle) in sides {
        if s <= len {
            return (start.0 + dir.0 * s, start.1 + dir.1 * s);
        }
        s -= len;
        if s <= arc && r > 0.0 {
            let a = angle + s / r;
            return (centre.0 + r * a.cos(), centre.1 + r * a.sin());
        }
        s -= arc;
    }
    (0.5 + r, 0.5)
}

/// SVG path of a dashed rounded rectangle. The gap stretches a little so that a whole number
/// of dashes closes the outline.
pub fn dashed_path(w: f32, h: f32, radius: f32, dash: f32, gap: f32) -> String {
    if w < 2.0 || h < 2.0 || dash <= 0.0 || gap < 0.0 {
        return String::new();
    }
    let r = radius.clamp(0.0, (w.min(h) - 1.0) / 2.0);
    let total = 2.0 * (w - 1.0 - 2.0 * r + h - 1.0 - 2.0 * r) + 2.0 * std::f32::consts::PI * r;
    let count = (total / (dash + gap)).round().max(1.0);
    let mut p = String::new();
    for i in 0..count as u32 {
        let start = i as f32 * total / count;
        for k in 0..=4 {
            let (x, y) = outline_point(start + dash * k as f32 / 4.0, w, h, r);
            p += &format!("{}{x:.2} {y:.2} ", if k == 0 { "M" } else { "L" });
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_follow_the_rounded_outline() {
        let (w, h, r) = (160.0_f32, 36.0_f32, 17.5_f32);
        let path = dashed_path(w, h, 18.0, 5.0, 4.0);
        let points: Vec<(f32, f32)> = path
            .split(['M', 'L'])
            .filter_map(|p| p.trim().split_once(' ').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())))
            .collect();
        assert!(points.len() > 100);
        // Every point is on the pill: top/bottom edges or the half circles at the ends.
        for (x, y) in &points {
            let cx = x.clamp(0.5 + r, w - 0.5 - r);
            assert!((((x - cx).powi(2) + (y - h / 2.0).powi(2)).sqrt() - r).abs() < 0.05, "{x} {y}");
        }
        // The ends are drawn too (they were missing before).
        assert!(points.iter().any(|p| p.0 < 2.0) && points.iter().any(|p| p.0 > w - 2.0));
        assert_eq!(dashed_path(0.0, 36.0, 8.0, 5.0, 4.0), "");
    }

    #[test]
    fn angles_cover_the_circle() {
        let a = pie_angles(&[5, 5, 7, 6, 3]);
        assert_eq!(a[0].0, 0.0);
        let end = a.last().map(|(s, w)| s + w).unwrap();
        assert!((end - 360.0).abs() < 0.01);
        assert!(pie_angles(&[0, 0]).iter().all(|&(_, w)| w == 0.0));
    }

    #[test]
    fn percentages_add_to_100() {
        let p = percentages(&[5, 5, 7, 6, 3]);
        assert_eq!(p.iter().sum::<i32>(), 100);
        assert_eq!(percentages(&[1, 1, 1]).iter().sum::<i32>(), 100);
        assert_eq!(percentages(&[0, 0]), vec![0, 0]);
    }

    #[test]
    fn hit_test() {
        let ends = [90.0, 90.0, 270.0, 360.0]; // second slice empty
        assert_eq!(slice_at(&ends, 0.0), 0);
        assert_eq!(slice_at(&ends, 89.9), 0);
        assert_eq!(slice_at(&ends, 90.0), 2);
        assert_eq!(slice_at(&ends, 300.0), 3);
        assert_eq!(slice_at(&ends, 360.0), 3);
        assert_eq!(slice_at(&[], 10.0), -1);
    }

    #[test]
    fn path() {
        assert_eq!(line_path(&[0, 2], 2, 128.0, 120.0), "M14.0 110.0 L114.0 10.0");
        assert_eq!(line_path(&[], 2, 100.0, 100.0), "");
        assert_eq!(line_path(&[1], 0, 100.0, 100.0), "M14.0 10.0");
    }
}
