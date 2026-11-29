//! Puzzle objects, nuts, checkpoints: which moves break what, and how far the players got.

use bevy_math::Vec2;

use crate::movement::Mode;

/// A solid level object that a move might break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// Breaks under a ground pound.
    WeakFloor,
    /// Breaks under a Toot Scoot.
    Barrier,
    /// A pad that opens the gate at this index when pounded. It never breaks.
    Switch(usize),
    /// Opens only from its switch.
    Gate,
}

/// Whether a squirrel moving in `mode` breaks `o` on contact.
pub fn breaks(mode: Mode, o: Obstacle) -> bool {
    match o {
        Obstacle::WeakFloor => mode == Mode::Pounding,
        Obstacle::Barrier => matches!(mode, Mode::Scooting { .. }),
        Obstacle::Switch(_) | Obstacle::Gate => false,
    }
}

/// Shared progress through a level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Nuts collected by either squirrel.
    pub nuts: u32,
    /// Index of the checkpoint a restart returns to.
    pub checkpoint: usize,
}

/// The furthest checkpoint any squirrel has reached, never earlier than `current`.
pub fn pass_checkpoints(checkpoints: &[Vec2], current: usize, xs: &[f32]) -> usize {
    let lead = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut best = current;
    for (i, cp) in checkpoints.iter().enumerate() {
        if lead >= cp.x && cp.x > checkpoints.get(best).map_or(f32::NEG_INFINITY, |b| b.x) {
            best = i;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Area;
    use bevy_math::Vec2;

    const MODES: [Mode; 5] = [
        Mode::Grounded,
        Mode::Airborne,
        Mode::Gliding,
        Mode::Pounding,
        Mode::Scooting { remaining: 0.1 },
    ];

    #[test]
    fn only_pound_breaks_floor() {
        for m in MODES {
            assert_eq!(breaks(m, Obstacle::WeakFloor), m == Mode::Pounding, "{m:?}");
        }
    }

    #[test]
    fn only_scoot_breaks_barrier() {
        for m in MODES {
            assert_eq!(
                breaks(m, Obstacle::Barrier),
                matches!(m, Mode::Scooting { .. }),
                "{m:?}"
            );
        }
    }

    #[test]
    fn nothing_breaks_switches_or_gates() {
        for m in MODES {
            assert!(!breaks(m, Obstacle::Switch(0)));
            assert!(!breaks(m, Obstacle::Gate));
        }
    }

    #[test]
    fn checkpoints_save_the_furthest_passed() {
        let cps = [
            Vec2::new(0.0, 1.0),
            Vec2::new(30.0, 1.0),
            Vec2::new(60.0, 1.0),
        ];
        assert_eq!(pass_checkpoints(&cps, 0, &[10.0]), 0);
        assert_eq!(pass_checkpoints(&cps, 0, &[10.0, 31.0]), 1);
        assert_eq!(pass_checkpoints(&cps, 0, &[61.0]), 2);
    }

    #[test]
    fn checkpoints_never_go_back() {
        let cps = [Vec2::new(0.0, 1.0), Vec2::new(30.0, 1.0)];
        assert_eq!(pass_checkpoints(&cps, 1, &[5.0]), 1);
    }

    #[test]
    fn area_contains_its_inside_only() {
        let a = Area {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(2.0, 4.0),
        };
        assert!(a.contains(Vec2::new(1.0, 3.9)));
        assert!(!a.contains(Vec2::new(2.1, 1.0)));
        assert_eq!(
            (a.center(), a.size()),
            (Vec2::new(1.0, 2.0), Vec2::new(2.0, 4.0))
        );
    }
}
