//! Keyboard and gamepads: joining, leaving, unplugging, and turning presses into [`Intent`].
//!
//! Each frame samples every joined device into its slot's [`InputLatch`]; each fixed step
//! takes the latch into the squirrel's [`Intent`], so a quick tap acts exactly once.

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;
use rules::input::InputLatch;
use rules::movement::PlayerInput;
use rules::roster::{Device, Roster, SLOTS};

use crate::{Intent, LevelData, Player, SimSet, SquirrelSim, join_position, player_bundle};

/// Who is playing, with which device.
#[derive(Resource, Debug, Default)]
pub struct Players(pub Roster);

/// Input waiting for the next fixed step, by slot.
#[derive(Resource, Debug, Default)]
pub struct Latches(pub [InputLatch; SLOTS]);

/// Reads devices. Add after [`crate::SimPlugin`].
///
/// The keyboard joins at start. Enter joins with the keyboard and Backspace leaves;
/// a gamepad joins with Start and leaves with Select. Unplugging a gamepad removes its
/// squirrel without touching anyone else.
pub struct DevicesPlugin;

impl Plugin for DevicesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Players>()
            .init_resource::<Latches>()
            .add_systems(
                Startup,
                |mut players: ResMut<Players>, mut commands: Commands, level: Res<LevelData>| {
                    if let Some(slot) = players.0.join(Device::Keyboard) {
                        commands.spawn(player_bundle(slot, level.0.spawn));
                    }
                },
            )
            .add_systems(
                Update,
                (drop_unplugged, join_and_leave, sample_devices).chain(),
            )
            .add_systems(FixedUpdate, take_latches.in_set(SimSet::Input));
    }
}

fn gamepad_device(entity: Entity) -> Device {
    Device::Gamepad(entity.to_bits())
}

fn despawn_slot(
    commands: &mut Commands,
    squirrels: &Query<(Entity, &Player, &SquirrelSim)>,
    slot: usize,
) {
    for (entity, player, _) in squirrels {
        if player.slot == slot {
            commands.entity(entity).despawn();
        }
    }
}

/// Free the slot of any gamepad that is no longer connected.
fn drop_unplugged(
    mut commands: Commands,
    mut players: ResMut<Players>,
    mut latches: ResMut<Latches>,
    gamepads: Query<Entity, With<Gamepad>>,
    squirrels: Query<(Entity, &Player, &SquirrelSim)>,
) {
    let gone: Vec<Device> = players
        .0
        .devices()
        .map(|(_, d)| d)
        .filter(|d| {
            matches!(d, Device::Gamepad(_)) && !gamepads.iter().any(|e| gamepad_device(e) == *d)
        })
        .collect();
    for device in gone {
        if let Some(slot) = players.0.disconnect(device) {
            latches.0[slot].clear();
            despawn_slot(&mut commands, &squirrels, slot);
        }
    }
}

fn join_and_leave(
    mut commands: Commands,
    mut players: ResMut<Players>,
    mut latches: ResMut<Latches>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<(Entity, &Gamepad)>,
    squirrels: Query<(Entity, &Player, &SquirrelSim)>,
    level: Res<LevelData>,
) {
    let mut joins = vec![];
    let mut leaves = vec![];
    if keys.just_pressed(KeyCode::Enter) {
        joins.push(Device::Keyboard);
    }
    if keys.just_pressed(KeyCode::Backspace) {
        leaves.push(Device::Keyboard);
    }
    for (entity, pad) in &gamepads {
        if pad.just_pressed(GamepadButton::Start) {
            joins.push(gamepad_device(entity));
        }
        if pad.just_pressed(GamepadButton::Select) {
            leaves.push(gamepad_device(entity));
        }
    }

    for device in leaves {
        if let Some(slot) = players.0.leave(device) {
            latches.0[slot].clear();
            despawn_slot(&mut commands, &squirrels, slot);
        }
    }
    for device in joins {
        if let Some(slot) = players.0.join(device) {
            latches.0[slot].clear();
            let pos = join_position(squirrels.iter().map(|(_, _, s)| s), &level.0);
            commands.spawn(player_bundle(slot, pos));
        }
    }
}

fn keyboard_input(keys: &ButtonInput<KeyCode>) -> PlayerInput {
    PlayerInput {
        move_x: f32::from(keys.pressed(KeyCode::KeyD)) - f32::from(keys.pressed(KeyCode::KeyA)),
        jump_held: keys.pressed(KeyCode::Space),
        jump_pressed: keys.just_pressed(KeyCode::Space),
        pound_pressed: keys.just_pressed(KeyCode::KeyS),
        scoot_pressed: keys.just_pressed(KeyCode::KeyK),
    }
}

fn gamepad_input(pad: &Gamepad) -> PlayerInput {
    let stick = pad.left_stick().x + pad.dpad().x;
    PlayerInput {
        move_x: stick.clamp(-1.0, 1.0),
        jump_held: pad.pressed(GamepadButton::South),
        jump_pressed: pad.just_pressed(GamepadButton::South),
        pound_pressed: pad.just_pressed(GamepadButton::East),
        scoot_pressed: pad.just_pressed(GamepadButton::West),
    }
}

fn sample_devices(
    players: Res<Players>,
    mut latches: ResMut<Latches>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<(Entity, &Gamepad)>,
) {
    for (slot, device) in players.0.devices() {
        let input = match device {
            Device::Keyboard => keyboard_input(&keys),
            Device::Gamepad(_) => match gamepads.iter().find(|(e, _)| gamepad_device(*e) == device)
            {
                Some((_, pad)) => gamepad_input(pad),
                None => continue,
            },
        };
        latches.0[slot].sample(input);
    }
}

fn take_latches(mut latches: ResMut<Latches>, mut squirrels: Query<(&Player, &mut Intent)>) {
    for (player, mut intent) in &mut squirrels {
        intent.0 = latches.0[player.slot].take();
    }
}
