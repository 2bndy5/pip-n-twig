//! Turn the level's outlines into static colliders.

use avian2d::prelude::*;
use bevy::prelude::*;

use crate::LevelData;

/// A solid outline from the level, by its index in `Level::solids`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Solid(pub usize);

/// Spawn one static, closed polyline collider per solid outline.
pub fn spawn_level(mut commands: Commands, level: Res<LevelData>) {
    for (index, outline) in level.0.solids.iter().enumerate() {
        commands.spawn((
            Solid(index),
            RigidBody::Static,
            closed_polyline(outline),
            Transform::default(),
        ));
    }
}

/// A polyline collider that runs around the whole outline and back to its start.
pub fn closed_polyline(outline: &[Vec2]) -> Collider {
    let n = outline.len() as u32;
    let indices = (0..n).map(|i| [i, (i + 1) % n]).collect();
    Collider::polyline(outline.to_vec(), Some(indices))
}
