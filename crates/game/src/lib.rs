//! Bevy plugins that run the Pip 'n Twig rules ([`SimPlugin`]) and draw them ([`ViewPlugin`]).
//!
//! The simulation runs at a fixed 60 Hz step in `FixedUpdate`, so it never depends on the
//! frame rate or on rendering.

use avian2d::prelude::*;
use bevy::prelude::*;
use rules::level::Level;
use rules::movement::Tuning;

pub mod controller;
pub mod level_spawn;
pub mod view;

pub use controller::{Intent, Player, SquirrelSim, player_bundle};
pub use view::ViewPlugin;

/// Simulation steps per second.
pub const TICK_HZ: f64 = 60.0;

/// The level being played.
#[derive(Resource, Debug, Clone)]
pub struct LevelData(pub Level);

/// Movement numbers used by every squirrel.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct MoveTuning(pub Tuning);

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
            .insert_resource(controller::PlayerShape::default())
            .configure_sets(
                FixedUpdate,
                (SimSet::Input, SimSet::Move, SimSet::World, SimSet::Camera).chain(),
            )
            .add_systems(Startup, level_spawn::spawn_level)
            .add_systems(FixedUpdate, controller::move_players.in_set(SimSet::Move));
    }
}
