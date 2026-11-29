//! How the dog looks: a placeholder box, or one of the CC0 Quaternius animal models.
//!
//! Press M to switch between them while playing. A model whose file is missing from
//! `assets/models/` shows as "missing" in the label, and nothing is drawn for it.

use bevy::animation::{AnimationPlayer, graph::AnimationGraph, graph::AnimationGraphHandle};
use bevy::asset::LoadState;
use bevy::gltf::{Gltf, GltfAssetLabel};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::world_serialization::{WorldAssetRoot, WorldInstanceReady};
use std::f32::consts::FRAC_PI_2;

use crate::{ChaseState, Player};

/// The box's size, and the size every model is fitted to.
const DOG_SIZE: Vec3 = Vec3::new(1.6, 1.0, 0.8);

/// One way the dog can look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub name: &'static str,
    /// A glTF file (`.gltf` or `.glb`) under `assets/`, or `None` for the placeholder box.
    pub path: Option<&'static str>,
    /// Uniform scale applied to the model.
    pub scale: f32,
    /// Turn about the vertical axis so the model faces right (+X).
    pub yaw: f32,
    /// How far the model's nose is in front of its origin, before scaling.
    pub nose: f32,
}

/// Every look, in the order M cycles through them. The Quaternius animals face +Z, so a
/// quarter turn points them right.
pub const LOOKS: [Look; 4] = [
    Look {
        name: "Husky",
        path: Some("models/husky.gltf"),
        scale: 0.5,
        yaw: FRAC_PI_2,
        nose: 2.41,
    },
    Look {
        name: "Fox",
        path: Some("models/fox.gltf"),
        scale: 0.42,
        yaw: FRAC_PI_2,
        nose: 2.7,
    },
    Look {
        name: "Wolf",
        path: Some("models/wolf.gltf"),
        scale: 0.5,
        yaw: FRAC_PI_2,
        nose: 2.56,
    },
    Look {
        name: "Box",
        path: None,
        scale: 1.0,
        yaw: 0.0,
        nose: DOG_SIZE.x / 2.0,
    },
];

/// Which look is showing, by index into [`LOOKS`].
#[derive(Resource, Debug)]
pub struct DogLook(pub usize);

impl Default for DogLook {
    /// The first look, or the one named by the `PIP_DOG_LOOK` environment variable.
    fn default() -> Self {
        let wanted = std::env::var("PIP_DOG_LOOK").unwrap_or_default();
        Self(
            LOOKS
                .iter()
                .position(|l| l.name.eq_ignore_ascii_case(&wanted))
                .unwrap_or(0),
        )
    }
}
/// The dog's root: placed at the chase's `dog_x`.
#[derive(Component)]
struct Dog;

/// A child of the dog showing look `0`.
#[derive(Component)]
struct LookPart(usize);

/// The glTF file behind a model look, kept to find its animations once it spawns.
#[derive(Component)]
struct ModelSource(Handle<Gltf>);

#[derive(Component)]
struct LookLabel;

pub struct DogViewPlugin;

impl Plugin for DogViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DogLook>()
            .add_systems(Startup, spawn_dog)
            .add_systems(Update, (switch_look, move_dog, label_look));
    }
}

fn spawn_dog(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    look: Res<DogLook>,
) {
    let dog = commands
        .spawn((Dog, Transform::default(), Visibility::Hidden))
        .id();
    for (index, l) in LOOKS.iter().enumerate() {
        let shown = if index == look.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let part = match l.path {
            None => commands
                .spawn((
                    LookPart(index),
                    Mesh3d(meshes.add(Cuboid::from_size(DOG_SIZE))),
                    MeshMaterial3d(materials.add(Color::srgb(0.35, 0.25, 0.2))),
                    Transform::default(),
                    shown,
                ))
                .id(),
            Some(path) => commands
                .spawn((
                    LookPart(index),
                    ModelSource(assets.load(path)),
                    WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
                    // Feet on the ground, since models stand on their origin, and the nose at
                    // the front of the dog's box.
                    Transform::from_xyz(
                        DOG_SIZE.x / 2.0 - l.nose * l.scale,
                        -DOG_SIZE.y / 2.0,
                        0.0,
                    )
                    .with_rotation(Quat::from_rotation_y(l.yaw))
                    .with_scale(Vec3::splat(l.scale)),
                    shown,
                ))
                .observe(start_running)
                .id(),
        };
        commands.entity(dog).add_child(part);
    }
    commands.spawn((
        LookLabel,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            top: px(14.0),
            right: px(16.0),
            ..default()
        },
    ));
}

/// Once a model has spawned, loop its running animation: the first one named like
/// "Gallop" or "Run", or else its first animation.
fn start_running(
    ready: On<WorldInstanceReady>,
    sources: Query<&ModelSource>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut commands: Commands,
) {
    let Ok(source) = sources.get(ready.entity) else {
        return;
    };
    let Some(gltf) = gltfs.get(&source.0) else {
        return;
    };
    let wanted = ["gallop", "run"];
    let clip = wanted
        .iter()
        .find_map(|w| {
            gltf.named_animations
                .iter()
                .find(|(name, _)| name.to_lowercase().contains(w))
                .map(|(_, clip)| clip.clone())
        })
        .or_else(|| gltf.animations.first().cloned());
    let Some(clip) = clip else { return };
    let (graph, node) = AnimationGraph::from_clip(clip);
    let graph = graphs.add(graph);
    for entity in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(entity) {
            player.play(node).repeat();
            commands
                .entity(entity)
                .insert(AnimationGraphHandle(graph.clone()));
        }
    }
}

fn switch_look(
    keys: Res<ButtonInput<KeyCode>>,
    mut look: ResMut<DogLook>,
    mut parts: Query<(&LookPart, &mut Visibility)>,
) {
    if !keys.just_pressed(KeyCode::KeyM) {
        return;
    }
    look.0 = (look.0 + 1) % LOOKS.len();
    for (part, mut visibility) in &mut parts {
        *visibility = if part.0 == look.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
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
    let feet = nearest.map_or(0.0, |t| t.translation.y - crate::controller::HALF_HEIGHT);
    transform.translation = Vec3::new(c.dog_x - DOG_SIZE.x / 2.0, feet + DOG_SIZE.y / 2.0, 0.0);
    **visibility = Visibility::Visible;
}

fn label_look(
    look: Res<DogLook>,
    assets: Res<AssetServer>,
    sources: Query<(&LookPart, &ModelSource)>,
    mut label: Single<&mut Text, With<LookLabel>>,
) {
    let l = LOOKS[look.0];
    let missing = sources
        .iter()
        .find(|(part, _)| part.0 == look.0)
        .is_some_and(|(_, s)| matches!(assets.load_state(&s.0), LoadState::Failed(_)));
    let text = format!(
        "Dog: {}{} (M to switch)",
        l.name,
        if missing { " - missing" } else { "" }
    );
    if label.0 != text {
        label.0 = text;
    }
}
