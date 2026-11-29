//! Helpers for headless game tests: a simulation app with a manual clock.

#![allow(dead_code)]

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use game::{Intent, SimPlugin, SquirrelSim, TICK_HZ, player_bundle};
use rules::level::{Level, Loop};
use rules::movement::PlayerInput;

/// A level with these solids and loops, and nothing else.
pub fn level(solids: Vec<Vec<Vec2>>, loops: Vec<Loop>) -> Level {
    Level {
        spawn: Vec2::new(0.0, 2.0),
        kill_y: -100.0,
        chase_start_x: 1_000.0,
        goal_x: 1_001.0,
        solids,
        loops,
        nuts: vec![],
        checkpoints: vec![Vec2::ZERO],
        updrafts: vec![],
        weak_floors: vec![],
        barriers: vec![],
        switches: vec![],
        gates: vec![],
    }
}

/// An axis-aligned box outline.
pub fn rect(min: Vec2, max: Vec2) -> Vec<Vec2> {
    vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]
}

/// A headless simulation app where each `update` is exactly one fixed step.
pub fn test_app(level: Level) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        SimPlugin { level },
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ,
    )));
    app.finish();
    app.cleanup();
    // The first update starts the clock; the second lets physics register the level.
    app.update();
    app.update();
    app
}

pub fn spawn_player(app: &mut App, slot: usize, pos: Vec2) -> Entity {
    app.world_mut().spawn(player_bundle(slot, pos)).id()
}

pub fn ticks(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}

pub fn sim(app: &App, e: Entity) -> SquirrelSim {
    *app.world().get::<SquirrelSim>(e).unwrap()
}

pub fn pos(app: &App, e: Entity) -> Vec2 {
    app.world().get::<Transform>(e).unwrap().translation.xy()
}

pub fn set_input(app: &mut App, e: Entity, input: PlayerInput) {
    app.world_mut().get_mut::<Intent>(e).unwrap().0 = input;
}

pub fn set_sim(app: &mut App, e: Entity, f: impl FnOnce(&mut SquirrelSim)) {
    f(&mut app.world_mut().get_mut::<SquirrelSim>(e).unwrap());
}

/// Like [`test_app`], with keyboard input and [`game::DevicesPlugin`], and `frames_per_step`
/// frames for each fixed step. The keyboard joins as slot 0 at the level's spawn.
pub fn test_app_with_devices(level: Level, frames_per_step: u32) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        SimPlugin { level },
        game::DevicesPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / TICK_HZ / f64::from(frames_per_step),
    )));
    app.finish();
    app.cleanup();
    app.update();
    app
}

/// Send one key event, as a window would.
pub fn key(app: &mut App, code: KeyCode, pressed: bool) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    app.world_mut().write_message(KeyboardInput {
        key_code: code,
        logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        state: if pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        },
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

/// The squirrel in `slot`, if one is playing.
pub fn slot_entity(app: &mut App, slot: usize) -> Option<Entity> {
    let mut q = app.world_mut().query::<(Entity, &game::Player)>();
    q.iter(app.world())
        .find(|(_, p)| p.slot == slot)
        .map(|(e, _)| e)
}
