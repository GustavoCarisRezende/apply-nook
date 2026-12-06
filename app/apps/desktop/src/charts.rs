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

#[cfg(test)]
mod tests {
    use super::*;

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
