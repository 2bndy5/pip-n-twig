mod common;

use bevy::prelude::*;
use common::*;
use game::ChaseState;
use rules::level::Level;
use rules::movement::PlayerInput;

const CHECKPOINT: Vec2 = Vec2::new(0.0, 1.0);

fn chase_level(floor_end: f32) -> Level {
    let mut l = level(
        vec![rect(Vec2::new(-50.0, -1.0), Vec2::new(floor_end, 0.0))],
        vec![],
    );
    l.checkpoints = vec![CHECKPOINT];
    l.chase_start_x = 20.0;
    l.goal_x = 300.0;
    l.kill_y = -10.0;
    l
}

fn chase(app: &App) -> ChaseState {
    *app.world().resource::<ChaseState>()
}

#[test]
fn catch_restarts_both() {
    let mut app = test_app(chase_level(400.0));
    let a = spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    let b = spawn_player(&mut app, 1, Vec2::new(27.0, 0.8));
    let mut caught_at = None;
    for tick in 0..400 {
        ticks(&mut app, 1);
        if chase(&app).catches > 0 {
            caught_at = Some(tick);
            break;
        }
    }
    assert!(
        caught_at.is_some(),
        "the dog never caught the idle squirrels"
    );
    assert_eq!(pos(&app, a), CHECKPOINT);
    assert_eq!(pos(&app, b), CHECKPOINT);
    assert_eq!(sim(&app, a).state.vel, Vec2::ZERO);
    assert_eq!(chase(&app).chase.unwrap().dog_x, CHECKPOINT.x - 10.0);
}

#[test]
fn no_second_catch_for_60_ticks() {
    let mut app = test_app(chase_level(400.0));
    spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    spawn_player(&mut app, 1, Vec2::new(27.0, 0.8));
    while chase(&app).catches == 0 {
        ticks(&mut app, 1);
    }
    for tick in 0..60 {
        ticks(&mut app, 1);
        assert_eq!(chase(&app).catches, 1, "caught again on tick {tick}");
    }
}

#[test]
fn catch_clears_held_input() {
    let mut app = test_app(chase_level(400.0));
    let e = spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    // Running left, into the dog.
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: -1.0,
            ..default()
        },
    );
    while chase(&app).catches == 0 {
        ticks(&mut app, 1);
    }
    let at = pos(&app, e);
    ticks(&mut app, 30);
    assert!(
        (pos(&app, e).x - at.x).abs() < 0.01,
        "kept running after the restart"
    );
}

#[test]
fn return_never_lands_behind_dog() {
    // A lone squirrel runs off the end of the floor into a pit while the dog is well past
    // the checkpoint. Returning to the checkpoint must hold the dog back, not end in a catch.
    let mut app = test_app(chase_level(60.0));
    let e = spawn_player(&mut app, 0, Vec2::new(40.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    let mut returned = false;
    for _ in 0..300 {
        let dog_before = chase(&app).chase.map(|c| c.dog_x);
        ticks(&mut app, 1);
        if pos(&app, e) == CHECKPOINT {
            assert!(
                dog_before.is_some_and(|d| d > CHECKPOINT.x),
                "the dog wasn't ahead of the checkpoint"
            );
            returned = true;
            set_input(&mut app, e, PlayerInput::default());
            break;
        }
    }
    assert!(returned, "never fell into the pit");
    ticks(&mut app, 1);
    // Held back to 10 m behind, then one step of running.
    assert!(chase(&app).chase.unwrap().dog_x < CHECKPOINT.x - 9.0);
    ticks(&mut app, 30);
    assert_eq!(chase(&app).catches, 0);
}

#[test]
fn solo_chase_works() {
    let mut app = test_app(chase_level(400.0));
    let e = spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 300);
    let c = chase(&app);
    assert_eq!(c.catches, 0);
    assert!(c.chase.unwrap().dog_x > 15.0, "the dog never ran");
}

#[test]
fn goal_ends_chase() {
    let mut l = chase_level(400.0);
    l.goal_x = 60.0;
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 300);
    let c = chase(&app);
    assert!(c.finished);
    assert!(c.chase.is_none());
}

#[test]
fn no_chase_before_the_start_line() {
    let mut app = test_app(chase_level(400.0));
    spawn_player(&mut app, 0, Vec2::new(5.0, 0.8));
    ticks(&mut app, 300);
    assert!(chase(&app).chase.is_none());
}

#[test]
fn camera_keeps_the_dog_at_its_left_edge() {
    let mut app = test_app(chase_level(400.0));
    let e = spawn_player(&mut app, 0, Vec2::new(25.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 200);
    let v = app.world().resource::<game::SimView>().0;
    let dog = chase(&app).chase.unwrap().dog_x;
    assert!(v.center.x - v.half_height * rules::camera::ASPECT >= dog - 1.0 - 1e-3);
}
