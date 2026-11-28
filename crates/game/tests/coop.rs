mod common;

use bevy::prelude::*;
use common::*;
use game::SimView;
use rules::camera::{ASPECT, off_screen};
use rules::movement::PlayerInput;

fn floor() -> Vec<Vec2> {
    rect(Vec2::new(-50.0, -1.0), Vec2::new(300.0, 0.0))
}

fn view(app: &App) -> rules::camera::View {
    app.world().resource::<SimView>().0
}

#[test]
fn view_frames_both_players() {
    let mut app = test_app(level(vec![floor()], vec![]));
    let a = spawn_player(&mut app, 0, Vec2::new(0.0, 0.8));
    let b = spawn_player(&mut app, 1, Vec2::new(15.0, 0.8));
    ticks(&mut app, 5);
    let v = view(&app);
    assert!(!off_screen(pos(&app, a), &v, ASPECT));
    assert!(!off_screen(pos(&app, b), &v, ASPECT));
}

#[test]
fn rejoins_partner_safe_pos() {
    let mut app = test_app(level(vec![floor()], vec![]));
    let behind = spawn_player(&mut app, 0, Vec2::new(0.0, 0.8));
    let leader = spawn_player(&mut app, 1, Vec2::new(100.0, 0.8));
    // Off screen from the first step, but not yet past the 1.5 s delay.
    ticks(&mut app, 80);
    assert!(pos(&app, behind).x < 1.0, "rejoined too early");
    let target = sim(&app, leader).safe_pos;
    let mut rejoined_at = None;
    for _ in 0..40 {
        ticks(&mut app, 1);
        if pos(&app, behind).x > 50.0 {
            rejoined_at = Some(pos(&app, behind));
            break;
        }
    }
    let at = rejoined_at.expect("never rejoined");
    assert!(
        at.distance(target) < 0.1,
        "rejoined at {at}, partner safe at {target}"
    );
    assert_eq!(sim(&app, behind).state.vel, Vec2::ZERO);
}

#[test]
fn disconnect_leaves_partner_running() {
    let make = || {
        let mut app = test_app(level(vec![floor()], vec![]));
        let p0 = spawn_player(&mut app, 0, Vec2::new(0.0, 0.8));
        let p1 = spawn_player(&mut app, 1, Vec2::new(2.0, 0.8));
        set_input(
            &mut app,
            p0,
            PlayerInput {
                move_x: 1.0,
                ..default()
            },
        );
        (app, p0, p1)
    };
    let (mut kept, k0, _) = make();
    let (mut dropped, d0, d1) = make();

    for tick in 0..90 {
        if tick == 10 {
            dropped.world_mut().despawn(d1);
        }
        if tick == 30 {
            for (app, e) in [(&mut kept, k0), (&mut dropped, d0)] {
                set_input(
                    app,
                    e,
                    PlayerInput {
                        move_x: 1.0,
                        jump_pressed: true,
                        jump_held: true,
                        ..default()
                    },
                );
            }
        }
        ticks(&mut kept, 1);
        ticks(&mut dropped, 1);
        assert_eq!(
            pos(&kept, k0),
            pos(&dropped, d0),
            "position differs on tick {tick}"
        );
        assert_eq!(
            sim(&kept, k0).state,
            sim(&dropped, d0).state,
            "state differs on tick {tick}"
        );
    }
}

#[test]
fn nobody_playing_pauses_without_panicking() {
    let mut app = test_app(level(vec![floor()], vec![]));
    let before = view(&app);
    ticks(&mut app, 30);
    assert_eq!(view(&app), before);
}
