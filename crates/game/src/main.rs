use bevy::prelude::*;
use game::{DevicesPlugin, SimPlugin, ViewPlugin};

const LEVEL: &str = include_str!("../../../assets/levels/playground.ron");

fn main() {
    let level = match rules::level::parse(LEVEL) {
        Ok(level) => level,
        Err(err) => {
            eprintln!("assets/levels/playground.ron: {err}");
            std::process::exit(1);
        }
    };

    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Pip 'n Twig".into(),
                    ..default()
                }),
                ..default()
            }),
            SimPlugin { level },
            DevicesPlugin,
            ViewPlugin,
        ))
        .run();
}
