//! Riding a loop: a scripted circular path instead of colliders.
//!
//! Angle 0 is the bottom of the loop and angles grow counter-clockwise, so a squirrel
//! running right goes up the right-hand side first.

use std::f32::consts::TAU;

use bevy_math::Vec2;

pub use crate::level::Loop;
use crate::movement::Tuning;

/// How far above or below the bottom of a loop a squirrel can be and still enter it.
const ENTRY_REACH: f32 = 1.0;

/// A squirrel riding loop `index`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ride {
    pub index: usize,
    pub angle: f32,
    /// Speed along the loop; positive is counter-clockwise.
    pub speed: f32,
}

/// The result of one step on a loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RideStep {
    On(Ride),
    /// The squirrel has let go, at `pos` with `vel`.
    Exit {
        pos: Vec2,
        vel: Vec2,
    },
}

/// Start riding if this step crossed the loop's centre line going right, near its bottom.
pub fn try_enter(index: usize, l: &Loop, prev: Vec2, now: Vec2, vel: Vec2) -> Option<Ride> {
    let bottom = l.center.y - l.radius;
    let crossed = prev.x < l.center.x && now.x >= l.center.x;
    (crossed && vel.x > 0.0 && (now.y - bottom).abs() <= ENTRY_REACH).then_some(Ride {
        index,
        angle: 0.0,
        speed: vel.x,
    })
}

/// The squirrel's centre at `angle` on the loop.
pub fn position(l: &Loop, angle: f32) -> Vec2 {
    l.center + l.radius * Vec2::new(angle.sin(), -angle.cos())
}

/// Unit direction of travel at `angle` for positive speed.
fn tangent(angle: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// Advance one step along the loop, or let go.
pub fn advance(r: Ride, l: &Loop, jump: bool, t: &Tuning, dt: f32) -> RideStep {
    if jump {
        let inward = Vec2::new(-r.angle.sin(), r.angle.cos());
        return RideStep::Exit {
            pos: position(l, r.angle),
            vel: r.speed * tangent(r.angle) + t.jump * inward,
        };
    }

    let speed = r.speed - t.gravity * r.angle.sin() * dt;
    let angle = r.angle + speed * dt / l.radius;

    if angle >= TAU || angle <= 0.0 {
        return RideStep::Exit {
            pos: position(l, 0.0),
            vel: Vec2::new(speed, 0.0),
        };
    }
    let cos = angle.cos();
    if cos < 0.0 && speed * speed < -t.gravity * l.radius * cos {
        return RideStep::Exit {
            pos: position(l, angle),
            vel: speed * tangent(angle),
        };
    }
    RideStep::On(Ride { angle, speed, ..r })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    const T: Tuning = Tuning::DEFAULT;
    const DT: f32 = 1.0 / 60.0;
    const L: Loop = Loop {
        center: Vec2::new(0.0, 3.7),
        radius: 3.0,
    };

    /// Ride the loop from the bottom at `speed` until it lets go: (max angle, exit velocity).
    fn run(speed: f32) -> (f32, Vec2) {
        let mut ride = Ride {
            index: 0,
            angle: 0.0,
            speed,
        };
        let mut max_angle = 0.0_f32;
        for _ in 0..10_000 {
            match advance(ride, &L, false, &T, DT) {
                RideStep::On(r) => {
                    max_angle = max_angle.max(r.angle);
                    ride = r;
                }
                RideStep::Exit { vel, .. } => return (max_angle, vel),
            }
        }
        panic!("never left the loop");
    }

    #[test]
    fn scoot_speed_completes() {
        let (max, vel) = run(22.0);
        assert!(max >= TAU - 0.2, "max angle {max}");
        assert!(vel.x > 20.0, "exit {vel}");
    }

    #[test]
    fn run_speed_falls_off() {
        let (max, _) = run(14.0);
        assert!(max > FRAC_PI_2 && max < PI, "max angle {max}");
    }

    #[test]
    fn slow_rolls_back() {
        let (max, vel) = run(10.0);
        assert!(max < FRAC_PI_2, "max angle {max}");
        assert!(vel.x < 0.0, "exit {vel}");
    }

    #[test]
    fn leftward_does_not_enter() {
        let r = try_enter(
            0,
            &L,
            Vec2::new(-0.2, 0.7),
            Vec2::new(0.2, 0.7),
            Vec2::new(-22.0, 0.0),
        );
        assert!(r.is_none());
    }

    #[test]
    fn exit_does_not_reenter() {
        let r = try_enter(
            0,
            &L,
            Vec2::new(0.0, 0.7),
            Vec2::new(0.4, 0.7),
            Vec2::new(22.0, 0.0),
        );
        assert!(r.is_none());
    }

    // Beyond the plan.

    #[test]
    fn rightward_crossing_at_the_bottom_enters() {
        let r = try_enter(
            3,
            &L,
            Vec2::new(-0.2, 0.7),
            Vec2::new(0.2, 0.7),
            Vec2::new(22.0, 0.0),
        );
        assert_eq!(r.map(|r| (r.index, r.speed)), Some((3, 22.0)));
    }

    #[test]
    fn crossing_far_above_the_bottom_does_not_enter() {
        let r = try_enter(
            0,
            &L,
            Vec2::new(-0.2, 2.0),
            Vec2::new(0.2, 2.0),
            Vec2::new(22.0, 0.0),
        );
        assert!(r.is_none());
    }

    #[test]
    fn position_bottom_and_right_side() {
        assert!((position(&L, 0.0) - Vec2::new(0.0, 0.7)).length() < 1e-5);
        assert!((position(&L, FRAC_PI_2) - Vec2::new(3.0, 3.7)).length() < 1e-5);
    }

    #[test]
    fn jump_pushes_toward_center() {
        // On the right side, the centre is to the left.
        let ride = Ride {
            index: 0,
            angle: FRAC_PI_2,
            speed: 15.0,
        };
        match advance(ride, &L, true, &T, DT) {
            RideStep::Exit { vel, .. } => assert!(vel.x < 0.0 && vel.y > 0.0, "exit {vel}"),
            RideStep::On(_) => panic!("jump should leave the loop"),
        }
    }

    #[test]
    fn falling_off_keeps_tangent_velocity() {
        let ride = Ride {
            index: 0,
            angle: 2.0,
            speed: 1.0,
        };
        match advance(ride, &L, false, &T, DT) {
            RideStep::Exit { pos, vel } => {
                let a = 2.0 + 1.0 * DT / 3.0;
                assert!(pos.distance(position(&L, a)) < 0.1);
                assert!(vel.normalize().dot(Vec2::new(a.cos(), a.sin())) > 0.99);
            }
            RideStep::On(_) => panic!("too slow to stay on"),
        }
    }
}
