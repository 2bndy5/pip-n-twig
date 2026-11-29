//! The kinematic squirrel controller: rules from `rules::movement`, collisions from Avian's
//! move-and-slide.

use avian2d::prelude::*;
use bevy::prelude::*;
use rules::loop_path::{self, Ride, RideStep};
use rules::movement::{self, Mode, PlayerInput, Squirrel};

use crate::{LevelData, MoveTuning};

/// Capsule radius, in metres.
pub const RADIUS: f32 = 0.4;
/// Length of the capsule's straight middle section.
pub const LENGTH: f32 = 0.6;
/// Distance from the squirrel's centre to its feet.
pub const HALF_HEIGHT: f32 = RADIUS + LENGTH / 2.0;

/// Ground counts as ground only if its normal points at least this far up (60° slopes).
const MIN_GROUND_NORMAL_Y: f32 = 0.5;
/// How far to look for ground when the squirrel was in the air last step.
const LANDING_REACH: f32 = 0.05;
/// How far to look for ground when it was grounded last step, so it follows downslopes.
const SNAP_REACH: f32 = 0.2;

/// Which player a squirrel belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    pub slot: usize,
}

/// A squirrel's simulation state.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SquirrelSim {
    pub state: Squirrel,
    /// Set while riding a loop; position then comes from the loop, not from collisions.
    pub ride: Option<Ride>,
    /// The last place this squirrel stood on the ground.
    pub safe_pos: Vec2,
}

/// This step's input for one squirrel. The `*_pressed` flags are cleared once used.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct Intent(pub PlayerInput);

/// Seconds this squirrel has spent off screen.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct RejoinTimer(pub f32);

/// The collision shape every squirrel moves with.
#[derive(Resource, Debug, Clone)]
pub struct PlayerShape(pub Collider);

impl Default for PlayerShape {
    fn default() -> Self {
        Self(Collider::capsule(RADIUS, LENGTH))
    }
}

/// Components for a new squirrel at `pos`.
pub fn player_bundle(slot: usize, pos: Vec2) -> impl Bundle {
    (
        Player { slot },
        SquirrelSim {
            state: Squirrel::default(),
            ride: None,
            safe_pos: pos,
        },
        Intent::default(),
        RejoinTimer::default(),
        Transform::from_translation(pos.extend(0.0)),
    )
}

/// Move every squirrel by one fixed step.
pub fn move_players(
    mut players: Query<(&mut Transform, &mut SquirrelSim, &mut Intent)>,
    mover: MoveAndSlide,
    level: Res<LevelData>,
    tuning: Res<MoveTuning>,
    shape: Res<PlayerShape>,
    time: Res<Time>,
) {
    let t = &tuning.0;
    let dt = time.delta_secs();
    let config = MoveAndSlideConfig::default();
    // Squirrels have no colliders of their own, so nothing needs excluding.
    let filter = SpatialQueryFilter::default();

    for (mut transform, mut sim, mut intent) in &mut players {
        let input = intent.0;
        intent.0.jump_pressed = false;
        intent.0.pound_pressed = false;
        intent.0.scoot_pressed = false;

        let mut pos = transform.translation.xy();

        if let Some(ride) = sim.ride {
            let l = &level.0.loops[ride.index];
            match loop_path::advance(ride, l, input.jump_pressed, t, dt) {
                RideStep::On(r) => {
                    sim.ride = Some(r);
                    pos = loop_path::position(l, r.angle);
                    sim.state.vel = r.speed * Vec2::new(r.angle.cos(), r.angle.sin());
                }
                RideStep::Exit { pos: p, vel } => {
                    sim.ride = None;
                    pos = p;
                    sim.state.vel = vel;
                    sim.state.mode = Mode::Airborne;
                }
            }
            transform.translation = pos.extend(0.0);
            continue;
        }

        let was_grounded = sim.state.mode == Mode::Grounded;
        let rising = !was_grounded && sim.state.vel.y > 0.0;
        let ground = if rising {
            None
        } else {
            let reach = if was_grounded {
                SNAP_REACH
            } else {
                LANDING_REACH
            };
            mover
                .cast_move(
                    &shape.0,
                    pos,
                    0.0,
                    Vec2::NEG_Y * reach,
                    config.skin_width,
                    &filter,
                )
                .filter(|hit| hit.normal1.y >= MIN_GROUND_NORMAL_Y)
                .map(|hit| {
                    if was_grounded {
                        pos.y -= hit.distance;
                    }
                    hit.normal1.normalize()
                })
        };

        sim.state = movement::step(&sim.state, &input, ground, None, t, dt);

        let out = mover.move_and_slide(
            &shape.0,
            pos,
            0.0,
            sim.state.vel,
            time.delta(),
            &config,
            &filter,
            |_| MoveAndSlideHitResponse::Accept,
        );
        let mut new = out.position;
        sim.state.vel = out.projected_velocity;

        for (index, l) in level.0.loops.iter().enumerate() {
            if let Some(ride) = loop_path::try_enter(index, l, pos, new, sim.state.vel) {
                sim.ride = Some(ride);
                new = loop_path::position(l, ride.angle);
                break;
            }
        }

        if sim.state.mode == Mode::Grounded {
            sim.safe_pos = new;
        }
        transform.translation = new.extend(0.0);
    }
}
