//! Squirrel movement rules: one fixed step of running, jumping, gliding, pounding and Toot Scoot.

use bevy_math::Vec2;

/// One player's input for one fixed step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayerInput {
    /// Horizontal stick, -1 (left) to 1 (right).
    pub move_x: f32,
    pub jump_held: bool,
    pub jump_pressed: bool,
    pub pound_pressed: bool,
    pub scoot_pressed: bool,
}

/// What the squirrel is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Grounded,
    Airborne,
    Gliding,
    Pounding,
    Scooting { remaining: f32 },
}

/// A squirrel's movement state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Squirrel {
    pub mode: Mode,
    pub vel: Vec2,
    /// 1 for right, -1 for left.
    pub facing: f32,
    /// Whether the one Toot Scoot charge is available.
    pub scoot_ready: bool,
}

impl Default for Squirrel {
    fn default() -> Self {
        Self {
            mode: Mode::Airborne,
            vel: Vec2::ZERO,
            facing: 1.0,
            scoot_ready: true,
        }
    }
}

/// Movement numbers, in metres and seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Ground acceleration toward `max_run`.
    pub accel: f32,
    /// Ground deceleration when pushing against the current direction.
    pub brake: f32,
    /// Ground deceleration with no input.
    pub friction: f32,
    /// Top speed from running alone; faster speed is kept while holding forward.
    pub max_run: f32,
    /// No speed ever exceeds this.
    pub hard_cap: f32,
    pub air_accel: f32,
    pub gravity: f32,
    /// Jump speed, along the ground normal.
    pub jump: f32,
    /// Fastest fall while gliding.
    pub glide_fall: f32,
    /// How fast an updraft brings a glider to its speed.
    pub lift_accel: f32,
    pub pound: f32,
    pub scoot: f32,
    pub scoot_secs: f32,
}

impl Tuning {
    pub const DEFAULT: Self = Self {
        accel: 12.0,
        brake: 30.0,
        friction: 8.0,
        max_run: 14.0,
        hard_cap: 30.0,
        air_accel: 8.0,
        gravity: 30.0,
        jump: 12.0,
        glide_fall: 2.0,
        lift_accel: 30.0,
        pound: 25.0,
        scoot: 22.0,
        scoot_secs: 0.25,
    };
}

impl Default for Tuning {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Advance one squirrel by `dt`.
///
/// `ground` is the normal of the surface under the squirrel, if it is standing on one.
/// `updraft` is the upward speed of an updraft it is inside, if any.
pub fn step(
    s: &Squirrel,
    input: &PlayerInput,
    ground: Option<Vec2>,
    updraft: Option<f32>,
    t: &Tuning,
    dt: f32,
) -> Squirrel {
    let mut n = *s;
    if input.move_x != 0.0 && !matches!(s.mode, Mode::Scooting { .. }) {
        n.facing = input.move_x.signum();
    }

    match s.mode {
        Mode::Scooting { remaining } => {
            let remaining = remaining - dt;
            n.vel = Vec2::new(n.facing * t.scoot, 0.0);
            if remaining > 0.0 {
                n.mode = Mode::Scooting { remaining };
            } else if ground.is_some() {
                n.mode = Mode::Grounded;
            } else {
                n.mode = Mode::Airborne;
                n.vel.x = n.vel.x.clamp(-t.max_run, t.max_run);
            }
            return n;
        }
        Mode::Pounding if ground.is_none() => {
            n.vel = Vec2::new(0.0, -t.pound);
            return n;
        }
        _ => {}
    }

    if input.scoot_pressed && s.scoot_ready {
        n.mode = Mode::Scooting {
            remaining: t.scoot_secs,
        };
        n.vel = Vec2::new(n.facing * t.scoot, 0.0);
        n.scoot_ready = false;
        return n;
    }

    match ground {
        Some(normal) => grounded(&mut n, input, normal, t, dt),
        None if input.pound_pressed => {
            n.mode = Mode::Pounding;
            n.vel = Vec2::new(0.0, -t.pound);
            return n;
        }
        None => airborne(&mut n, s.mode, input, updraft, t, dt),
    }
    n.vel = n.vel.clamp_length_max(t.hard_cap);
    n
}

fn grounded(n: &mut Squirrel, input: &PlayerInput, normal: Vec2, t: &Tuning, dt: f32) {
    let tangent = Vec2::new(normal.y, -normal.x);
    let mut speed = n.vel.dot(tangent);
    n.scoot_ready = true;

    if input.jump_pressed {
        n.mode = Mode::Airborne;
        n.vel = speed * tangent + t.jump * normal;
        return;
    }

    speed -= t.gravity * tangent.y * dt;
    let push = input.move_x;
    if push != 0.0 {
        if speed * push < 0.0 {
            speed += push * t.brake * dt;
        } else if speed.abs() < t.max_run {
            speed = (speed + push * t.accel * dt).clamp(-t.max_run, t.max_run);
        }
    } else {
        speed = toward(speed, 0.0, t.friction * dt);
    }

    n.mode = Mode::Grounded;
    n.vel = speed * tangent;
}

fn airborne(
    n: &mut Squirrel,
    was: Mode,
    input: &PlayerInput,
    updraft: Option<f32>,
    t: &Tuning,
    dt: f32,
) {
    let push = input.move_x;
    if push != 0.0 && n.vel.x * push < t.max_run {
        let limit = t.max_run * push.signum();
        n.vel.x += push * t.air_accel * dt;
        if n.vel.x * push > t.max_run {
            n.vel.x = limit;
        }
    }

    let gliding = input.jump_held && (was == Mode::Gliding || n.vel.y <= 0.0);
    if gliding {
        n.mode = Mode::Gliding;
        n.vel.y = match updraft {
            Some(lift) => toward(n.vel.y, lift, t.lift_accel * dt),
            None => (n.vel.y - t.gravity * dt).max(-t.glide_fall),
        };
    } else {
        n.mode = Mode::Airborne;
        n.vel.y -= t.gravity * dt;
    }
}

/// Move `from` toward `to` by at most `by`.
fn toward(from: f32, to: f32, by: f32) -> f32 {
    if (to - from).abs() <= by {
        to
    } else {
        from + by * (to - from).signum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Tuning = Tuning::DEFAULT;
    const DT: f32 = 1.0 / 60.0;
    const UP: Vec2 = Vec2::Y;

    fn sq(mode: Mode, vel: Vec2) -> Squirrel {
        Squirrel {
            mode,
            vel,
            ..Squirrel::default()
        }
    }
    fn right() -> PlayerInput {
        PlayerInput {
            move_x: 1.0,
            ..PlayerInput::default()
        }
    }
    fn none() -> PlayerInput {
        PlayerInput::default()
    }
    fn run(
        mut s: Squirrel,
        input: &PlayerInput,
        ground: Option<Vec2>,
        updraft: Option<f32>,
        n: usize,
    ) -> Squirrel {
        for _ in 0..n {
            s = step(&s, input, ground, updraft, &T, DT);
        }
        s
    }

    #[test]
    fn jump() {
        let i = PlayerInput {
            jump_pressed: true,
            jump_held: true,
            ..none()
        };
        let s = step(&sq(Mode::Grounded, Vec2::ZERO), &i, Some(UP), None, &T, DT);
        assert_eq!(s.mode, Mode::Airborne);
        assert_eq!(s.vel.y, 12.0);
    }

    #[test]
    fn momentum_kept() {
        let s = step(
            &sq(Mode::Grounded, Vec2::new(20.0, 0.0)),
            &right(),
            Some(UP),
            None,
            &T,
            DT,
        );
        assert_eq!(s.vel.x, 20.0);
    }

    #[test]
    fn friction() {
        let s = step(
            &sq(Mode::Grounded, Vec2::new(20.0, 0.0)),
            &none(),
            Some(UP),
            None,
            &T,
            DT,
        );
        assert!(s.vel.x < 20.0);
    }

    #[test]
    fn run_cap() {
        let s = run(
            sq(Mode::Grounded, Vec2::ZERO),
            &right(),
            Some(UP),
            None,
            600,
        );
        assert_eq!(s.vel.x, 14.0);
    }

    #[test]
    fn slides_downhill() {
        let n = Vec2::new(-0.707, 0.707);
        let s = run(sq(Mode::Grounded, Vec2::ZERO), &none(), Some(n), None, 30);
        assert!(s.vel.x < 0.0);
    }

    #[test]
    fn glide() {
        let i = PlayerInput {
            jump_held: true,
            ..none()
        };
        let s = step(
            &sq(Mode::Airborne, Vec2::new(5.0, -10.0)),
            &i,
            None,
            None,
            &T,
            DT,
        );
        assert_eq!(s.mode, Mode::Gliding);
        assert_eq!(s.vel.y, -2.0);
    }

    #[test]
    fn updraft_lifts_glider() {
        let i = PlayerInput {
            jump_held: true,
            ..none()
        };
        let s = run(
            sq(Mode::Gliding, Vec2::new(0.0, -2.0)),
            &i,
            None,
            Some(6.0),
            60,
        );
        assert_eq!(s.vel.y, 6.0);
    }

    #[test]
    fn updraft_ignores_faller() {
        let s = step(
            &sq(Mode::Airborne, Vec2::ZERO),
            &none(),
            None,
            Some(6.0),
            &T,
            DT,
        );
        assert!(s.vel.y < 0.0);
    }

    #[test]
    fn pound() {
        let i = PlayerInput {
            pound_pressed: true,
            ..none()
        };
        let s = step(
            &sq(Mode::Airborne, Vec2::new(5.0, 3.0)),
            &i,
            None,
            None,
            &T,
            DT,
        );
        assert_eq!(s.mode, Mode::Pounding);
        assert_eq!(s.vel, Vec2::new(0.0, -25.0));
    }

    #[test]
    fn scoot_once_per_air() {
        let press = PlayerInput {
            scoot_pressed: true,
            ..none()
        };
        let s = step(&sq(Mode::Airborne, Vec2::ZERO), &press, None, None, &T, DT);
        assert_eq!(s.vel, Vec2::new(22.0, 0.0));
        let s = run(s, &none(), None, None, 30);
        let s = step(&s, &press, None, None, &T, DT);
        assert!(!matches!(s.mode, Mode::Scooting { .. }));
    }

    #[test]
    fn landing_refills() {
        let s = Squirrel {
            scoot_ready: false,
            ..Squirrel::default()
        };
        let s = step(&s, &none(), Some(UP), None, &T, DT);
        assert!(s.scoot_ready);
    }

    #[test]
    fn hard_cap() {
        let s = step(
            &sq(Mode::Grounded, Vec2::new(100.0, 0.0)),
            &none(),
            Some(UP),
            None,
            &T,
            DT,
        );
        assert!(s.vel.length() <= 30.0);
    }

    // Beyond the plan's table.

    #[test]
    fn no_glide_while_rising() {
        let i = PlayerInput {
            jump_held: true,
            ..none()
        };
        let s = step(
            &sq(Mode::Airborne, Vec2::new(0.0, 12.0)),
            &i,
            None,
            None,
            &T,
            DT,
        );
        assert_eq!(s.mode, Mode::Airborne);
    }

    #[test]
    fn pound_needs_air() {
        let i = PlayerInput {
            pound_pressed: true,
            ..none()
        };
        let s = step(&sq(Mode::Grounded, Vec2::ZERO), &i, Some(UP), None, &T, DT);
        assert_eq!(s.mode, Mode::Grounded);
    }

    #[test]
    fn pound_lasts_until_grounded() {
        let s = sq(Mode::Pounding, Vec2::new(0.0, -25.0));
        let s = run(s, &none(), None, None, 30);
        assert_eq!((s.mode, s.vel), (Mode::Pounding, Vec2::new(0.0, -25.0)));
        let s = step(&s, &none(), Some(UP), None, &T, DT);
        assert_eq!(s.mode, Mode::Grounded);
    }

    #[test]
    fn scoot_follows_facing() {
        let left = PlayerInput {
            move_x: -1.0,
            ..none()
        };
        let s = step(&sq(Mode::Airborne, Vec2::ZERO), &left, None, None, &T, DT);
        let s = step(
            &s,
            &PlayerInput {
                scoot_pressed: true,
                ..none()
            },
            None,
            None,
            &T,
            DT,
        );
        assert_eq!(s.vel, Vec2::new(-22.0, 0.0));
    }

    #[test]
    fn air_scoot_ends_at_run_speed() {
        let s = step(
            &sq(Mode::Airborne, Vec2::ZERO),
            &PlayerInput {
                scoot_pressed: true,
                ..none()
            },
            None,
            None,
            &T,
            DT,
        );
        let s = run(s, &right(), None, None, 20);
        assert_eq!(s.mode, Mode::Airborne);
        assert!(s.vel.x <= 14.0);
    }

    #[test]
    fn ground_scoot_keeps_speed_when_held() {
        let s = step(
            &sq(Mode::Grounded, Vec2::ZERO),
            &PlayerInput {
                scoot_pressed: true,
                ..none()
            },
            Some(UP),
            None,
            &T,
            DT,
        );
        let s = run(s, &right(), Some(UP), None, 30);
        assert_eq!(s.mode, Mode::Grounded);
        assert_eq!(s.vel.x, 22.0);
    }
}
