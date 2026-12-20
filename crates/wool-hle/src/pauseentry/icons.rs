//! The pause menu rows' icons as outlines the title's vector shapes fill:
//! each icon is one closed outline, its parts joined by zero-width bridges
//! (a line out to a part and back along itself, which encloses nothing), so
//! one path and one fill draw it. Holes run the other way round from what
//! holds them, so the outline fills the same under either fill rule.
//!
//! The geometry is that of the drawings beside this file, in their 32 x 32
//! box (y down): `settings.svg` (a screen on a stand with a cog in it; its
//! strokes of 1.8 widened into their areas) and `exit.svg` (a power symbol,
//! strokes of 2). Round stroke ends are half circles.

use std::f32::consts::PI;

/// The drawings' box.
pub(super) const BOX: f32 = 32.0;

type Point = (f32, f32);

/// The points of an arc of radius `r` about `c` from `from` to `to`
/// (degrees, y down: increasing runs clockwise on screen), both ends
/// included, about every `step` degrees.
fn arc(c: Point, r: f32, from: f32, to: f32, step: f32) -> Vec<Point> {
    let n = (((to - from).abs() / step).ceil() as usize).max(1);
    (0..=n)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / n as f32) * PI / 180.0;
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

/// A rounded rectangle clockwise on screen, from the middle of its bottom
/// side going left (that point first, not repeated at the end).
fn rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<Point> {
    let mut p = vec![((x0 + x1) / 2.0, y1)];
    p.extend(arc((x0 + r, y1 - r), r, 90.0, 180.0, 15.0));
    p.extend(arc((x0 + r, y0 + r), r, 180.0, 270.0, 15.0));
    p.extend(arc((x1 - r, y0 + r), r, 270.0, 360.0, 15.0));
    p.extend(arc((x1 - r, y1 - r), r, 0.0, 90.0, 15.0));
    p
}

/// The same loop the other way round, from the same first point.
fn reversed(loop_: &[Point]) -> Vec<Point> {
    let mut p = vec![loop_[0]];
    p.extend(loop_[1..].iter().rev());
    p
}

/// `settings.svg`. Its parts: the screen's frame (the rectangle x 2.5, y 3.5,
/// 27 x 20, corners 2, stroked 1.8: a ring), the stand (the lines 16,23.5 to
/// 16,28.5 and 10,28.5 to 22,28.5, one T from the frame's outer edge down), and
/// the cog (its path's points, with the hole of radius 3 about 16,13.7).
pub(super) fn settings() -> Vec<Point> {
    let half = 0.9;
    let anchor = (16.0, 3.5 + 20.0 + half);
    // The stand, clockwise from the frame's bottom edge.
    let mut stand = vec![anchor, (16.0 + half, anchor.1), (16.0 + half, 28.5 - half)];
    stand.extend(arc((22.0, 28.5), half, -90.0, 90.0, 30.0));
    stand.extend(arc((10.0, 28.5), half, 90.0, 270.0, 30.0));
    stand.extend([(16.0 - half, 28.5 - half), (16.0 - half, anchor.1)]);
    // The frame: its outer edge clockwise, its inner edge the other way.
    let outer = rounded_rect(2.5 - half, 3.5 - half, 29.5 + half, 23.5 + half, 2.0 + half);
    let inner = reversed(&rounded_rect(2.5 + half, 3.5 + half, 29.5 - half, 23.5 - half, 2.0 - half));
    // The cog's points as its path draws them (clockwise), from the middle
    // of its bottom edge, and its hole the other way.
    let cog_path: [Point; 24] = [
        (14.5, 6.5), (17.5, 6.5), (18.0, 8.6), (19.4, 9.4), (21.4, 8.8), (22.9, 11.4),
        (21.4, 12.9), (21.4, 14.5), (22.9, 16.0), (21.4, 18.6), (19.4, 18.0), (18.0, 18.8),
        (17.5, 20.9), (14.5, 20.9), (14.0, 18.8), (12.6, 18.0), (10.6, 18.6), (9.1, 16.0),
        (10.6, 14.5), (10.6, 12.9), (9.1, 11.4), (10.6, 8.8), (12.6, 9.4), (14.0, 8.6),
    ];
    let cog_anchor = (16.0, 20.9);
    let mut cog = vec![cog_anchor];
    cog.extend(cog_path[13..].iter().chain(&cog_path[..13]));
    let hole = arc((16.0, 13.7), 3.0, 90.0, -270.0, 15.0);

    let mut path = stand;
    for part in [&outer, &inner, &cog, &hole[..hole.len() - 1].to_vec()] {
        // Out along the bridge to the part's first point, round it, back to it.
        path.extend(part.iter());
        path.push(part[0]);
    }
    // Back down the bridges to the first point (the path closes there).
    path.extend([cog_anchor, inner[0]]);
    path
}

/// `exit.svg`: a power symbol. The ring (radius 10 about 16,17.5, stroked 2,
/// open 60 degrees at the top, round ends) and the bar (16,5 to 16,16).
pub(super) fn exit() -> Vec<Point> {
    let (c, r, half) = ((16.0f32, 17.5f32), 10.0f32, 1.0f32);
    let (a0, a1) = (-60.0f32, 240.0f32);
    let at = |a: f32, rr: f32| {
        let t = a * PI / 180.0;
        (c.0 + rr * t.cos(), c.1 + rr * t.sin())
    };
    // From the inner edge's bottom, clockwise: the inner edge back to the
    // open end at the right, its round end, the outer edge round to the other
    // end, its round end, and the inner edge back to the bottom.
    let mut ring = arc(c, r - half, 90.0, a0, 10.0);
    let end0 = at(a0, r);
    ring.extend(arc(end0, half, a0 + 180.0, a0 + 360.0, 30.0).into_iter().skip(1));
    ring.extend(arc(c, r + half, a0, a1, 10.0).into_iter().skip(1));
    let end1 = at(a1, r);
    ring.extend(arc(end1, half, a1, a1 + 180.0, 30.0).into_iter().skip(1));
    ring.extend(arc(c, r - half, a1, 90.0, 10.0).into_iter().skip(1));
    ring.pop();
    // The bar, clockwise from its bottom.
    let mut bar = arc((16.0, 16.0), half, 90.0, 180.0, 30.0);
    bar.extend(arc((16.0, 5.0), half, 180.0, 360.0, 30.0));
    bar.extend(arc((16.0, 16.0), half, 0.0, 90.0, 30.0));
    bar.pop();
    let mut path = ring.clone();
    path.push(ring[0]);
    path.extend(bar.iter());
    path.push(bar[0]);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area a closed outline encloses, positive when it runs clockwise
    /// on screen (y down).
    fn area(p: &[Point]) -> f32 {
        let n = p.len();
        (0..n).map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1).sum::<f32>() / 2.0
    }

    fn rounded_area(w: f32, h: f32, r: f32) -> f32 {
        w * h - (4.0 - PI) * r * r
    }

    fn inside_the_box(p: &[Point]) {
        assert!(p.iter().all(|&(x, y)| (0.0..=BOX).contains(&x) && (0.0..=BOX).contains(&y)), "{p:?}");
    }

    /// The outline encloses what the drawing paints: the frame's ring, the
    /// stand and the cog less its hole, and nothing twice (a part run the
    /// wrong way round would add its area instead).
    #[test]
    fn the_settings_icon_encloses_the_drawing() {
        let p = settings();
        inside_the_box(&p);
        let frame = rounded_area(28.8, 21.8, 2.9) - rounded_area(25.2, 18.2, 1.1);
        let stand = 1.8 * (27.6 - 24.4) + 12.0 * 1.8 + PI * 0.9 * 0.9;
        let cog_path: Vec<Point> = vec![
            (14.5, 6.5), (17.5, 6.5), (18.0, 8.6), (19.4, 9.4), (21.4, 8.8), (22.9, 11.4),
            (21.4, 12.9), (21.4, 14.5), (22.9, 16.0), (21.4, 18.6), (19.4, 18.0), (18.0, 18.8),
            (17.5, 20.9), (14.5, 20.9), (14.0, 18.8), (12.6, 18.0), (10.6, 18.6), (9.1, 16.0),
            (10.6, 14.5), (10.6, 12.9), (9.1, 11.4), (10.6, 8.8), (12.6, 9.4), (14.0, 8.6),
        ];
        let cog = area(&cog_path) - PI * 9.0;
        let want = frame + stand + cog;
        let got = area(&p);
        assert!(got > 0.0, "clockwise");
        assert!((got - want).abs() / want < 0.01, "{got} against {want}");
    }

    #[test]
    fn the_exit_icon_encloses_the_drawing() {
        let p = exit();
        inside_the_box(&p);
        let ring = 300.0 / 360.0 * PI * (11.0 * 11.0 - 9.0 * 9.0) + PI;
        let bar = 2.0 * 11.0 + PI;
        let want = ring + bar;
        let got = area(&p);
        assert!(got > 0.0, "clockwise");
        assert!((got - want).abs() / want < 0.01, "{got} against {want}");
    }

    /// Each icon is one outline that comes back to where it starts through
    /// its bridges: every bridge is run once each way.
    #[test]
    fn the_bridges_come_back() {
        for p in [settings(), exit()] {
            let near = |a: Point, b: Point| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4;
            // No point twice in a row, and the last is not the first (the path closes itself).
            assert!(p.windows(2).all(|w| !near(w[0], w[1])), "{p:?}");
            assert!(!near(p[0], p[p.len() - 1]));
            assert!(p.len() < 400);
        }
    }
}
