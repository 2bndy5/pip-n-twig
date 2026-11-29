//! The shared camera: what part of the level is on screen, and who has fallen off it.
//!
//! The simulation always frames a 16:9 rectangle, so every window size sees the same play
//! area and the rules never depend on rendering.

use bevy_math::Vec2;

/// Width over height of the simulated view.
pub const ASPECT: f32 = 16.0 / 9.0;
/// Closest zoom, as half the view's height in metres.
pub const MIN_HALF_HEIGHT: f32 = 7.0;
/// Furthest zoom.
pub const MAX_HALF_HEIGHT: f32 = 12.0;
/// Space kept between a framed squirrel and the view's edge.
pub const MARGIN: f32 = 3.0;
/// How long a squirrel can stay off screen before it rejoins its partner.
pub const REJOIN_SECS: f32 = 1.5;

/// A view rectangle: `center` ± (`half_height` · aspect, `half_height`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub center: Vec2,
    pub half_height: f32,
}

/// Frame every squirrel if possible; otherwise keep the rightmost one on screen.
///
/// The view's left edge never goes left of `trailing_edge`, if one is given.
pub fn frame(players: &[Vec2], aspect: f32, trailing_edge: Option<f32>) -> View {
    let Some(&first) = players.first() else {
        return View {
            center: Vec2::ZERO,
            half_height: MIN_HALF_HEIGHT,
        };
    };
    let (min, max) = players
        .iter()
        .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let (min, max) = (min - Vec2::splat(MARGIN), max + Vec2::splat(MARGIN));
    let half_size = (max - min) / 2.0;
    let half_height = half_size
        .y
        .max(half_size.x / aspect)
        .clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT);
    let half_width = half_height * aspect;
    let mut center = (min + max) / 2.0;

    let leader = players
        .iter()
        .copied()
        .fold(first, |a, b| if b.x > a.x { b } else { a });
    if half_size.x > half_width {
        center.x = leader.x + MARGIN - half_width;
    }
    if half_size.y > half_height {
        center.y = center.y.clamp(
            leader.y + MARGIN - half_height,
            leader.y - MARGIN + half_height,
        );
    }
    if let Some(edge) = trailing_edge {
        center.x = center.x.max(edge + half_width);
    }
    View {
        center,
        half_height,
    }
}

/// Whether `p` is outside the view.
pub fn off_screen(p: Vec2, v: &View, aspect: f32) -> bool {
    let d = (p - v.center).abs();
    d.x > v.half_height * aspect || d.y > v.half_height
}

/// Count time off screen; true (and reset) once it passes [`REJOIN_SECS`].
pub fn tick_rejoin(timer: &mut f32, off: bool, dt: f32) -> bool {
    if !off {
        *timer = 0.0;
        return false;
    }
    *timer += dt;
    if *timer > REJOIN_SECS {
        *timer = 0.0;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: f32 = ASPECT;

    #[test]
    fn frames_both() {
        let ps = [Vec2::new(0.0, 0.0), Vec2::new(20.0, 0.0)];
        let v = frame(&ps, A, None);
        assert!(ps.iter().all(|p| !off_screen(*p, &v, A)));
    }

    #[test]
    fn keeps_leader() {
        let ps = [Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0)];
        let v = frame(&ps, A, None);
        assert!(!off_screen(ps[1], &v, A));
        assert!(off_screen(ps[0], &v, A));
        assert_eq!(v.half_height, MAX_HALF_HEIGHT);
    }

    #[test]
    fn alone_is_closest_zoom() {
        let v = frame(&[Vec2::new(5.0, 2.0)], A, None);
        assert_eq!(v.half_height, MIN_HALF_HEIGHT);
        assert_eq!(v.center, Vec2::new(5.0, 2.0));
    }

    #[test]
    fn leader_keeps_a_margin() {
        let ps = [Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0)];
        let v = frame(&ps, A, None);
        let right_edge = v.center.x + v.half_height * A;
        assert!((right_edge - (100.0 + MARGIN)).abs() < 1e-3);
    }

    #[test]
    fn tall_spread_keeps_leader_vertically() {
        let ps = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 60.0)];
        let v = frame(&ps, A, None);
        assert!(!off_screen(ps[1], &v, A));
    }

    #[test]
    fn trailing_edge_pushes_the_view() {
        let v = frame(&[Vec2::new(10.0, 0.0)], A, Some(8.0));
        assert!(v.center.x - v.half_height * A >= 8.0 - 1e-4);
        assert!(!off_screen(Vec2::new(10.0, 0.0), &v, A));
    }

    #[test]
    fn rejoin_after_delay() {
        let mut t = 0.0;
        assert!(!tick_rejoin(&mut t, true, 1.4));
        assert!(
            tick_rejoin(&mut t, true, 0.2),
            "should fire once past 1.5 s"
        );
        assert_eq!(t, 0.0, "firing resets the timer");
        let mut t = 0.0;
        assert!(
            !tick_rejoin(&mut t, true, 1.5),
            "exactly 1.5 s is not past it"
        );
        assert!(!tick_rejoin(&mut t, false, 0.1));
        assert_eq!(t, 0.0, "back on screen resets the timer");
    }
}
