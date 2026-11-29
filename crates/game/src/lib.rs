//! Bevy plugins that run the Pip 'n Twig rules ([`SimPlugin`]) and draw them ([`ViewPlugin`]).
//!
//! The simulation runs at a fixed 60 Hz step in `FixedUpdate`, so it never depends on the
//! frame rate or on rendering.

use avian2d::prelude::*;
use bevy::prelude::*;
use rules::camera::{self, ASPECT, View};
use rules::level::Level;
use rules::movement::Tuning;

pub mod chase;
pub mod controller;
pub mod devices;
pub mod dog_view;
pub mod level_spawn;
pub mod objects;
pub mod view;

pub use chase::ChaseState;
pub use controller::{Intent, Player, RejoinTimer, SquirrelSim, player_bundle};
pub use devices::DevicesPlugin;
pub use objects::LevelProgress;
pub use view::ViewPlugin;

/// Simulation steps per second.
pub const TICK_HZ: f64 = 60.0;

/// The level being played.
#[derive(Resource, Debug, Clone)]
pub struct LevelData(pub Level);

/// Movement numbers used by every squirrel.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct MoveTuning(pub Tuning);

/// The part of the level the shared camera shows, always at [`ASPECT`].
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SimView(pub View);

impl Default for SimView {
    fn default() -> Self {
        Self(camera::frame(&[], ASPECT, None))
    }
}

/// A squirrel was put back in play at `to`, by a rejoin or a pit.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Returned {
    pub to: Vec2,
}

/// The order of simulation work inside each fixed step.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SimSet {
    Input,
    Move,
    World,
    Camera,
}

/// Physics and game rules, with no rendering.
pub struct SimPlugin {
    pub level: Level,
}

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
            .insert_resource(LevelData(self.level.clone()))
            .init_resource::<MoveTuning>()
            .init_resource::<SimView>()
            .init_resource::<LevelProgress>()
            .init_resource::<ChaseState>()
            .add_message::<Returned>()
            .insert_resource(controller::PlayerShape::default())
            .configure_sets(
                FixedUpdate,
                (SimSet::Input, SimSet::Move, SimSet::World, SimSet::Camera)
                    .chain()
                    // With nobody playing, the rules pause.
                    .run_if(any_with_component::<Player>),
            )
            .add_systems(Startup, (level_spawn::spawn_level, objects::spawn_objects))
            .add_systems(
                FixedUpdate,
                (
                    controller::move_players.in_set(SimSet::Move),
                    (
                        objects::collect_nuts,
                        objects::checkpoints_and_pits,
                        chase::run_chase,
                    )
                        .chain()
                        .in_set(SimSet::World),
                    frame_and_rejoin.in_set(SimSet::Camera),
                ),
            );
    }
}

/// Where a joining or rejoining squirrel appears: beside a partner if there is one.
pub fn join_position<'a>(
    partners: impl IntoIterator<Item = &'a SquirrelSim>,
    level: &Level,
) -> Vec2 {
    partners
        .into_iter()
        .next()
        .map_or(level.spawn, |p| p.safe_pos)
}

/// Frame the squirrels, then bring back any that have been off screen too long.
fn frame_and_rejoin(
    mut players: Query<(&Player, &mut Transform, &mut SquirrelSim, &mut RejoinTimer)>,
    mut view: ResMut<SimView>,
    level: Res<LevelData>,
    chase: Res<ChaseState>,
    mut returned: MessageWriter<Returned>,
    time: Res<Time>,
) {
    let positions: Vec<Vec2> = players
        .iter()
        .map(|(_, t, _, _)| t.translation.xy())
        .collect();
    view.0 = camera::frame(&positions, ASPECT, chase.trailing_edge());

    let sims: Vec<(usize, SquirrelSim)> = players.iter().map(|(p, _, s, _)| (p.slot, *s)).collect();
    for (player, mut transform, mut sim, mut timer) in &mut players {
        let off = camera::off_screen(transform.translation.xy(), &view.0, ASPECT);
        if !camera::tick_rejoin(&mut timer.0, off, time.delta_secs()) {
            continue;
        }
        let partners = sims
            .iter()
            .filter(|(slot, _)| *slot != player.slot)
            .map(|(_, s)| s);
        let target = join_position(partners, &level.0);
        sim.ride = None;
        sim.state.vel = Vec2::ZERO;
        sim.state.mode = rules::movement::Mode::Airborne;
        sim.safe_pos = target;
        transform.translation = target.extend(0.0);
        returned.write(Returned { to: target });
    }
}
