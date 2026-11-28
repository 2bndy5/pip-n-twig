use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Pip 'n Twig".into(),
                ..default()
            }),
            ..default()
        }))
        .run();
}
