//! The kinematic squirrel controller: rules from `rules::movement`, collisions from Avian's
//! move-and-slide.

use avian2d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rules::loop_path::{self, Ride, RideStep};
use rules::movement::{self, Mode, PlayerInput, Squirrel};
use rules::world::{self, Obstacle};

use crate::objects::{GateIndex, Object};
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
/// Most objects one squirrel can break in a single step.
const MAX_BREAKS_PER_STEP: usize = 3;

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

/// The level objects a squirrel can break or open while moving.
#[derive(SystemParam)]
pub struct LevelObjects<'w, 's> {
    objects: Query<'w, 's, &'static Object>,
    gates: Query<'w, 's, (Entity, &'static GateIndex)>,
    commands: Commands<'w, 's>,
}

/// Move every squirrel by one fixed step.
pub fn move_players(
    mut players: Query<(&mut Transform, &mut SquirrelSim, &mut Intent)>,
    mover: MoveAndSlide,
    level: Res<LevelData>,
    tuning: Res<MoveTuning>,
    shape: Res<PlayerShape>,
    time: Res<Time>,
    mut things: LevelObjects,
) {
    let t = &tuning.0;
    let dt = time.delta_secs();
    let config = MoveAndSlideConfig::default();
    // Squirrels have no colliders of their own. Objects broken or opened this step are
    // excluded until the physics step removes them.
    let mut filter = SpatialQueryFilter::default();
    let mut remove = |filter: &mut SpatialQueryFilter, entity: Entity| {
        filter.excluded_entities.insert(entity);
        things.commands.entity(entity).despawn();
    };
    // The first thing a move would hit, if moving in `mode` breaks it.
    let first_breakable = |pos: Vec2, ahead: Vec2, mode: Mode, filter: &SpatialQueryFilter| {
        let hit = mover.cast_move(&shape.0, pos, 0.0, ahead, config.skin_width, filter)?;
        let Object(o) = things.objects.get(hit.entity).ok()?;
        world::breaks(mode, *o).then_some(hit.entity)
    };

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

        // Break whatever this move would hit first, so the squirrel keeps its speed. This
        // runs before looking for ground, so a pound breaks the floor it is about to land on,
        // and again after the rules set this step's velocity, so a Toot Scoot started while
        // pressed against a barrier breaks it.
        let mut ahead = sim.state.vel * dt;
        if sim.state.mode == Mode::Pounding {
            ahead += Vec2::NEG_Y * LANDING_REACH;
        }
        for _ in 0..MAX_BREAKS_PER_STEP {
            match first_breakable(pos, ahead, sim.state.mode, &filter) {
                Some(entity) => remove(&mut filter, entity),
                None => break,
            }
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
                    (hit.entity, hit.normal1.normalize())
                })
        };

        // Landing a pound on a switch opens its gate.
        if sim.state.mode == Mode::Pounding
            && let Some((entity, _)) = ground
            && let Ok(Object(Obstacle::Switch(gate))) = things.objects.get(entity)
        {
            for (g, index) in &things.gates {
                if index.0 == *gate && !filter.excluded_entities.contains(&g) {
                    remove(&mut filter, g);
                }
            }
        }

        let updraft = level
            .0
            .updrafts
            .iter()
            .find(|(area, _)| area.contains(pos))
            .map(|(_, lift)| *lift);
        let normal = ground.map(|(_, n)| n);
        sim.state = movement::step(&sim.state, &input, normal, updraft, t, dt);
        for _ in 0..MAX_BREAKS_PER_STEP {
            match first_breakable(pos, sim.state.vel * dt, sim.state.mode, &filter) {
                Some(entity) => remove(&mut filter, entity),
                None => break,
            }
        }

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
