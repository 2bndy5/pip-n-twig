//! Puzzle objects, nuts, checkpoints and pits.
//!
//! Weak floors, barriers, switches and gates are static boxes. Breaking one, or opening a
//! gate, despawns it for good, so restarts never bring them back. Nuts are collected by
//! distance and shared between both squirrels.

use avian2d::prelude::*;
use bevy::prelude::*;
use rules::level::Area;
use rules::movement::Mode;
use rules::world::{self, Obstacle, Progress};

use crate::{LevelData, Player, Returned, SquirrelSim};

/// A nut is collected within this distance of a squirrel's centre.
pub const NUT_RADIUS: f32 = 0.8;

/// A solid object from the level that moves can interact with.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object(pub Obstacle);

/// Which gate this is, by its index in `Level::gates`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateIndex(pub usize);

/// A nut waiting to be collected.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nut;

/// Nuts collected and the checkpoint to restart from.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LevelProgress(pub Progress);

fn solid_box(area: &Area) -> impl Bundle {
    (
        RigidBody::Static,
        Collider::rectangle(area.size().x, area.size().y),
        Transform::from_translation(area.center().extend(0.0)),
    )
}

/// Spawn every object and nut in the level.
pub fn spawn_objects(mut commands: Commands, level: Res<LevelData>) {
    let l = &level.0;
    for area in &l.weak_floors {
        commands.spawn((Object(Obstacle::WeakFloor), solid_box(area)));
    }
    for area in &l.barriers {
        commands.spawn((Object(Obstacle::Barrier), solid_box(area)));
    }
    for switch in &l.switches {
        commands.spawn((
            Object(Obstacle::Switch(switch.opens)),
            solid_box(&switch.at),
        ));
    }
    for (index, area) in l.gates.iter().enumerate() {
        commands.spawn((Object(Obstacle::Gate), GateIndex(index), solid_box(area)));
    }
    for nut in &l.nuts {
        commands.spawn((Nut, Transform::from_translation(nut.extend(0.0))));
    }
}

/// Collect nuts. Each nut counts once, however many squirrels touch it.
pub fn collect_nuts(
    mut commands: Commands,
    players: Query<&Transform, With<Player>>,
    nuts: Query<(Entity, &Transform), With<Nut>>,
    mut progress: ResMut<LevelProgress>,
) {
    for (nut, at) in &nuts {
        let at = at.translation.xy();
        if players
            .iter()
            .any(|p| p.translation.xy().distance(at) < NUT_RADIUS)
        {
            commands.entity(nut).despawn();
            progress.0.nuts += 1;
        }
    }
}

/// Save checkpoints as squirrels pass them, and bring back squirrels that fell into a pit:
/// to a partner still on solid ground, or else to the checkpoint.
pub fn checkpoints_and_pits(
    mut players: Query<(&Player, &mut Transform, &mut SquirrelSim)>,
    level: Res<LevelData>,
    mut progress: ResMut<LevelProgress>,
    mut returned: MessageWriter<Returned>,
) {
    let l = &level.0;
    let xs: Vec<f32> = players.iter().map(|(_, t, _)| t.translation.x).collect();
    progress.0.checkpoint = world::pass_checkpoints(&l.checkpoints, progress.0.checkpoint, &xs);

    let standing: Vec<(usize, Vec2)> = players
        .iter()
        .filter(|(_, t, _)| t.translation.y >= l.kill_y)
        .map(|(p, _, s)| (p.slot, s.safe_pos))
        .collect();
    let checkpoint = l.checkpoints[progress.0.checkpoint];
    for (player, mut transform, mut sim) in &mut players {
        if transform.translation.y >= l.kill_y {
            continue;
        }
        let target = standing
            .iter()
            .find(|(slot, _)| *slot != player.slot)
            .map_or(checkpoint, |(_, safe)| *safe);
        sim.ride = None;
        sim.state.vel = Vec2::ZERO;
        sim.state.mode = Mode::Airborne;
        sim.safe_pos = target;
        transform.translation = target.extend(0.0);
        returned.write(Returned { to: target });
    }
}
