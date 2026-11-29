//! Drawing: extruded level meshes, placeholder squirrels, a light and a following camera.
//!

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::text::FontSize;
use rules::mesh::{DEPTH, MeshData, extrude};

use crate::controller::{LENGTH, RADIUS};
use crate::level_spawn::Solid;
use crate::objects::{Nut, Object};
use crate::{ChaseState, LevelData, LevelProgress, Player, SimView};
use rules::camera::ASPECT;
use rules::world::Obstacle;

/// How quickly the camera catches up with the player, per second.
const CAMERA_FOLLOW: f32 = 6.0;

/// Rendering. Add after [`crate::SimPlugin`].
pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (setup_scene, draw_markers, spawn_dog, spawn_hud))
            .add_systems(
                Update,
                (
                    draw_solids,
                    draw_objects,
                    draw_nuts,
                    draw_players,
                    move_dog,
                    update_hud,
                    follow_camera,
                ),
            );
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

/// Placeholder colours, one per kind of object. Final art replaces all of these.
fn object_color(o: Obstacle) -> Color {
    match o {
        Obstacle::WeakFloor => Color::srgb(0.62, 0.52, 0.38),
        Obstacle::Barrier => Color::srgb(0.7, 0.25, 0.2),
        Obstacle::Switch(_) => Color::srgb(0.95, 0.8, 0.2),
        Obstacle::Gate => Color::srgb(0.4, 0.42, 0.48),
    }
}

/// Boxes for weak floors, barriers, switches and gates, as deep as the level.
fn draw_objects(
    mut commands: Commands,
    objects: Query<(Entity, &Object, &avian2d::prelude::Collider), Added<Object>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, object, collider) in &objects {
        let Some(cuboid) = collider.shape().as_cuboid() else {
            continue;
        };
        let half = cuboid.half_extents;
        let mesh = meshes.add(Cuboid::new(half.x * 2.0, half.y * 2.0, DEPTH * 0.9));
        let material = materials.add(object_color(object.0));
        commands
            .entity(entity)
            .insert((Mesh3d(mesh), MeshMaterial3d(material)));
    }
}

fn draw_nuts(
    mut commands: Commands,
    nuts: Query<Entity, Added<Nut>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for entity in &nuts {
        let mesh = meshes.add(Sphere::new(0.3));
        let material = materials.add(Color::srgb(0.55, 0.33, 0.12));
        commands
            .entity(entity)
            .insert((Mesh3d(mesh), MeshMaterial3d(material)));
    }
}

/// See-through columns for updrafts and thin posts for checkpoints. They have no physics.
fn draw_markers(
    mut commands: Commands,
    level: Res<LevelData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let air = materials.add(StandardMaterial {
        base_color: Color::srgba(0.6, 0.85, 1.0, 0.25),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for (area, _) in &level.0.updrafts {
        let size = area.size();
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, DEPTH * 0.5))),
            MeshMaterial3d(air.clone()),
            Transform::from_translation(area.center().extend(0.0)),
        ));
    }
    let post = materials.add(Color::srgb(0.2, 0.6, 0.3));
    for cp in &level.0.checkpoints {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.15, 2.5, 0.15))),
            MeshMaterial3d(post.clone()),
            Transform::from_xyz(cp.x, cp.y + 0.55, -DEPTH * 0.25),
        ));
    }
}

/// The dog's placeholder body.
#[derive(Component)]
struct Dog;

const DOG_SIZE: Vec3 = Vec3::new(1.6, 1.0, 0.8);

fn spawn_dog(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Dog,
        Mesh3d(meshes.add(Cuboid::from_size(DOG_SIZE))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.25, 0.2))),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Show the dog while it runs, with its nose at the chase's `dog_x`, level with the
/// squirrel nearest to it.
fn move_dog(
    chase: Res<ChaseState>,
    players: Query<&Transform, (With<Player>, Without<Dog>)>,
    mut dog: Single<(&mut Transform, &mut Visibility), With<Dog>>,
) {
    let (transform, visibility) = &mut *dog;
    let Some(c) = chase.chase else {
        **visibility = Visibility::Hidden;
        return;
    };
    let nearest = players
        .iter()
        .min_by(|a, b| a.translation.x.total_cmp(&b.translation.x));
    let y = nearest.map_or(0.0, |t| t.translation.y - crate::controller::HALF_HEIGHT)
        + DOG_SIZE.y / 2.0;
    transform.translation = Vec3::new(c.dog_x - DOG_SIZE.x / 2.0, y, 0.0);
    **visibility = Visibility::Visible;
}

/// The nut count, in the top-left corner.
#[derive(Component)]
struct NutCounter;

/// A message across the middle of the screen, shown once the goal is reached.
#[derive(Component)]
struct Banner;

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        NutCounter,
        Text::new("Nuts: 0"),
        TextFont {
            font_size: FontSize::Px(28.0),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            top: px(12.0),
            left: px(16.0),
            ..default()
        },
    ));
    commands.spawn((
        Text::new("Enter / Start: join    Backspace / Select: leave"),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(10.0),
            left: px(16.0),
            ..default()
        },
    ));
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100.0),
            top: percent(40.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((
            Banner,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(56.0),
                ..default()
            },
        ));
}

fn update_hud(
    progress: Res<LevelProgress>,
    chase: Res<ChaseState>,
    mut counter: Single<&mut Text, (With<NutCounter>, Without<Banner>)>,
    mut banner: Single<&mut Text, (With<Banner>, Without<NutCounter>)>,
) {
    let nuts = format!("Nuts: {}", progress.0.nuts);
    if counter.0 != nuts {
        counter.0 = nuts;
    }
    let message = if chase.finished { "Finished!" } else { "" };
    if banner.0 != message {
        banner.0 = message.to_string();
    }
}
