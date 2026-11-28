//! Drawing: extruded level meshes, placeholder squirrels, a light and a following camera.
//!
//! Also reads the keyboard for player 0 until Task 6 adds proper devices.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rules::mesh::{DEPTH, MeshData, extrude};

use crate::controller::{LENGTH, RADIUS};
use crate::level_spawn::Solid;
use crate::{Intent, LevelData, Player};

/// How quickly the camera catches up with the player, per second.
const CAMERA_FOLLOW: f32 = 6.0;
/// Camera distance in front of the play plane.
const CAMERA_DISTANCE: f32 = 22.0;

/// Rendering and keyboard input. Add after [`crate::SimPlugin`].
pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_scene).add_systems(
            Update,
            (draw_solids, draw_players, follow_camera, read_keyboard),
        );
    }
}

fn setup_scene(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 3.0, CAMERA_DISTANCE)
            .looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-4.0, 10.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn to_mesh(data: MeshData) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_indices(Indices::U32(data.indices))
}

fn draw_solids(
    mut commands: Commands,
    solids: Query<(Entity, &Solid), Added<Solid>>,
    level: Res<LevelData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, solid) in &solids {
        let mesh = meshes.add(to_mesh(extrude(&level.0.solids[solid.0], DEPTH)));
        let material = materials.add(Color::srgb(0.45, 0.36, 0.25));
        commands
            .entity(entity)
            .insert((Mesh3d(mesh), MeshMaterial3d(material)));
    }
}

fn draw_players(
    mut commands: Commands,
    players: Query<(Entity, &Player), Added<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, player) in &players {
        // Pip is chestnut, Twig is grey.
        let color = if player.slot == 0 {
            Color::srgb(0.75, 0.4, 0.15)
        } else {
            Color::srgb(0.55, 0.55, 0.6)
        };
        let mesh = meshes.add(Capsule3d::new(RADIUS, LENGTH));
        commands
            .entity(entity)
            .insert((Mesh3d(mesh), MeshMaterial3d(materials.add(color))));
    }
}

fn follow_camera(
    players: Query<(&Player, &Transform), Without<Camera3d>>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    time: Res<Time>,
) {
    let Some((_, target)) = players.iter().find(|(p, _)| p.slot == 0) else {
        return;
    };
    let goal = Vec3::new(
        target.translation.x,
        target.translation.y + 1.0,
        CAMERA_DISTANCE,
    );
    let blend = 1.0 - (-CAMERA_FOLLOW * time.delta_secs()).exp();
    camera.translation = camera.translation.lerp(goal, blend);
}

/// A/D move, Space jumps (hold to glide), S pounds, K Toot Scoots.
fn read_keyboard(keys: Res<ButtonInput<KeyCode>>, mut players: Query<(&Player, &mut Intent)>) {
    for (player, mut intent) in &mut players {
        if player.slot != 0 {
            continue;
        }
        let i = &mut intent.0;
        i.move_x = f32::from(keys.pressed(KeyCode::KeyD)) - f32::from(keys.pressed(KeyCode::KeyA));
        i.jump_held = keys.pressed(KeyCode::Space);
        // Latch presses until the next fixed step uses them.
        i.jump_pressed |= keys.just_pressed(KeyCode::Space);
        i.pound_pressed |= keys.just_pressed(KeyCode::KeyS);
        i.scoot_pressed |= keys.just_pressed(KeyCode::KeyK);
    }
}
