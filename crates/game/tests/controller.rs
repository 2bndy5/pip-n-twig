mod common;

use bevy::prelude::*;
use common::*;
use rules::level::Loop;
use rules::movement::{Mode, PlayerInput};

fn floor() -> Vec<Vec2> {
    rect(Vec2::new(-50.0, -1.0), Vec2::new(200.0, 0.0))
}

#[test]
fn one_update_is_one_fixed_step() {
    let mut app = test_app(level(vec![], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 50.0));
    ticks(&mut app, 1);
    // One free-fall step from rest moves by gravity · dt².
    let dy = 50.0 - pos(&app, e).y;
    assert!((dy - 30.0 / 3600.0).abs() < 1e-4, "fell {dy}");
}

#[test]
fn lands_on_floor() {
    let mut app = test_app(level(vec![floor()], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    ticks(&mut app, 120);
    let s = sim(&app, e);
    assert_eq!(s.state.mode, Mode::Grounded);
    assert!((pos(&app, e).y - 0.7).abs() < 0.1, "y = {}", pos(&app, e).y);
}

#[test]
fn sticks_to_downslope() {
    run_down_slope(14.0);
}

#[test]
fn sticks_to_downslope_near_top_speed() {
    // 28 m/s drops 0.27 m per tick over a 30° edge, past the 0.2 m base reach.
    run_down_slope(28.0);
}

fn run_down_slope(speed: f32) {
    // Flat ground, then a 30° slope down to the right.
    let drop = 20.0 * 30f32.to_radians().tan();
    let ground = vec![
        Vec2::new(-20.0, 0.0),
        Vec2::new(0.0, 0.0),
        Vec2::new(20.0, -drop),
        Vec2::new(60.0, -drop),
        Vec2::new(60.0, -30.0),
        Vec2::new(-20.0, -30.0),
    ];
    let mut app = test_app(level(vec![ground], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(-2.0, 1.0));
    ticks(&mut app, 30);
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);
    // Arrive at the top of the slope at full running speed.
    set_sim(&mut app, e, |s| s.state.vel = Vec2::new(speed, 0.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    let mut on_slope = 0;
    for tick in 0..40 {
        ticks(&mut app, 1);
        assert_eq!(
            sim(&app, e).state.mode,
            Mode::Grounded,
            "left the ground on tick {tick}"
        );
        if pos(&app, e).x > 0.5 && pos(&app, e).x < 19.5 {
            on_slope += 1;
        }
    }
    assert!(on_slope > 5, "only {on_slope} ticks on the slope");
}

#[test]
fn pound_hits_thin_floor() {
    let thin = rect(Vec2::new(-10.0, -0.1), Vec2::new(10.0, 0.0));
    let mut app = test_app(level(vec![thin], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 20.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            pound_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 1);
    assert_eq!(sim(&app, e).state.mode, Mode::Pounding);
    ticks(&mut app, 120);
    assert!(
        pos(&app, e).y > 0.0,
        "fell through to y = {}",
        pos(&app, e).y
    );
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);
}

#[test]
fn scoot_hits_thin_wall() {
    let wall_x = 5.0;
    let wall = rect(Vec2::new(wall_x, 0.0), Vec2::new(wall_x + 0.1, 10.0));
    let mut app = test_app(level(vec![floor(), wall], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(wall_x - 1.0, 0.8));
    ticks(&mut app, 10);
    set_input(
        &mut app,
        e,
        PlayerInput {
            scoot_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 30);
    assert!(
        pos(&app, e).x < wall_x,
        "went through to x = {}",
        pos(&app, e).x
    );
}

#[test]
fn loop_carries_player() {
    let l = Loop {
        center: Vec2::new(20.0, 3.7),
        radius: 3.0,
    };
    let mut app = test_app(level(vec![floor()], vec![l]));
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 0.75));
    ticks(&mut app, 10);
    set_sim(&mut app, e, |s| s.state.vel = Vec2::new(22.0, 0.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    let mut max_y = 0.0_f32;
    let mut rode = false;
    for _ in 0..240 {
        ticks(&mut app, 1);
        max_y = max_y.max(pos(&app, e).y);
        rode |= sim(&app, e).ride.is_some();
    }
    assert!(rode, "never entered the loop");
    assert!(max_y > 5.0, "only reached y = {max_y}");
    assert!(
        pos(&app, e).x > l.center.x,
        "ended at x = {}",
        pos(&app, e).x
    );
    assert!(sim(&app, e).ride.is_none());
}

#[test]
fn jump_leaves_the_ground() {
    let mut app = test_app(level(vec![floor()], vec![]));
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 0.8));
    ticks(&mut app, 10);
    set_input(
        &mut app,
        e,
        PlayerInput {
            jump_pressed: true,
            jump_held: true,
            ..default()
        },
    );
    ticks(&mut app, 10);
    assert!(pos(&app, e).y > 2.0, "y = {}", pos(&app, e).y);
    assert_ne!(sim(&app, e).state.mode, Mode::Grounded);
}
