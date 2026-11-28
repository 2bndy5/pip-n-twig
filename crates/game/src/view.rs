//! Drawing: extruded level meshes, placeholder squirrels, a light and a following camera.
//!

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rules::mesh::{DEPTH, MeshData, extrude};

use crate::controller::{LENGTH, RADIUS};
use crate::level_spawn::Solid;
use crate::{LevelData, Player, SimView};
use rules::camera::ASPECT;

/// How quickly the camera catches up with the player, per second.
const CAMERA_FOLLOW: f32 = 6.0;

/// Rendering. Add after [`crate::SimPlugin`].
pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_scene)
            .add_systems(Update, (draw_solids, draw_players, follow_camera));
    }
}

fn setup_scene(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // Looks straight down -Z at the play plane; `follow_camera` sets the distance.
        Transform::from_xyz(0.0, 2.0, 20.0),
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

/// Ease the render camera toward the simulated view, fitting all of it in any window shape.
fn follow_camera(
    view: Res<SimView>,
    window: Query<&Window>,
    mut camera: Single<(&mut Transform, &Projection), With<Camera3d>>,
    time: Res<Time>,
) {
    let aspect = window
        .iter()
        .map(|w| w.width() / w.height())
        .find(|a| a.is_finite() && *a > 0.0)
        .unwrap_or(ASPECT);
    let fov = match camera.1 {
        Projection::Perspective(p) => p.fov,
        _ => std::f32::consts::FRAC_PI_4,
    };
    // A window narrower than 16:9 needs more height to show the whole width.
    let half_height = view.0.half_height * (ASPECT / aspect).max(1.0);
    let distance = half_height / (fov / 2.0).tan();
    let goal = view.0.center.extend(distance);
    let blend = 1.0 - (-CAMERA_FOLLOW * time.delta_secs()).exp();
    camera.0.translation = camera.0.translation.lerp(goal, blend);
}
