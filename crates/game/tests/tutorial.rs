//! Scripted runs through the tutorial level, section by section, then the whole chase.

mod common;

use bevy::prelude::*;
use common::*;
use game::{ChaseState, LevelProgress};
use rules::level::{Level, parse};
use rules::movement::{Mode, PlayerInput};

fn tutorial() -> Level {
    parse(include_str!("../../../assets/levels/tutorial.ron")).unwrap()
}

fn right() -> PlayerInput {
    PlayerInput {
        move_x: 1.0,
        ..default()
    }
}

/// Tick until `done` holds, at most `n` times; whether it ever held.
fn until(app: &mut App, n: usize, mut done: impl FnMut(&App) -> bool) -> bool {
    for _ in 0..n {
        ticks(app, 1);
        if done(app) {
            return true;
        }
    }
    false
}

#[test]
fn cliff_is_too_high_to_jump() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(29.0, 0.8));
    ticks(&mut app, 10);
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            jump_pressed: true,
            jump_held: true,
            ..default()
        },
    );
    let mut highest = 0.0_f32;
    for _ in 0..120 {
        ticks(&mut app, 1);
        highest = highest.max(pos(&app, e).y);
    }
    assert!(highest < 8.0, "reached y = {highest} without the updraft");
}

#[test]
fn updraft_glide_reaches_the_cliff() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(26.0, 0.8));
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
    assert!(
        until(&mut app, 300, |a| pos(a, e).y > 12.0),
        "the updraft didn't lift high enough"
    );
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            jump_held: true,
            ..default()
        },
    );
    let landed = until(&mut app, 300, |a| sim(a, e).state.mode == Mode::Grounded);
    assert!(
        landed && pos(&app, e).x > 30.0 && pos(&app, e).y > 8.0,
        "ended at {}",
        pos(&app, e)
    );
}

#[test]
fn gate_blocks_until_the_switch_is_pounded() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(45.0, 9.0));
    set_input(&mut app, e, right());
    ticks(&mut app, 120);
    assert!(pos(&app, e).x < 52.0, "walked through the gate");

    let e = spawn_player(&mut app, 1, Vec2::new(41.0, 12.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            pound_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 60);
    set_input(&mut app, e, right());
    assert!(
        until(&mut app, 180, |a| pos(a, e).x > 53.0),
        "the gate stayed shut"
    );
}

#[test]
fn barrier_needs_a_toot_scoot() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(64.0, 0.8));
    set_input(&mut app, e, right());
    ticks(&mut app, 120);
    assert!(pos(&app, e).x < 70.0);
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            scoot_pressed: true,
            ..default()
        },
    );
    assert!(
        until(&mut app, 60, |a| pos(a, e).x > 71.0),
        "couldn't Scoot through"
    );
}

#[test]
fn toot_scoot_clears_the_loop_from_a_standstill() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(178.0, 0.8));
    ticks(&mut app, 30);
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            scoot_pressed: true,
            ..default()
        },
    );
    let mut top = 0.0_f32;
    let past = until(&mut app, 300, |a| {
        top = top.max(pos(a, e).y);
        pos(a, e).x > 195.0
    });
    assert!(past && top > 6.0, "only reached y = {top}");
}

#[test]
fn weak_floor_drops_into_the_tunnel() {
    let mut app = test_app(tutorial());
    let e = spawn_player(&mut app, 0, Vec2::new(217.0, 4.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            pound_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 90);
    assert!(pos(&app, e).y < -4.0, "stopped at y = {}", pos(&app, e).y);
    set_input(&mut app, e, right());
    assert!(
        until(&mut app, 600, |a| pos(a, e).x > 303.0 && pos(a, e).y > -0.5),
        "stuck in the tunnel"
    );
}

/// Run from the pre-chase checkpoint to the goal holding right, Toot Scooting into the loop
/// and pounding into the tunnel.
fn chase_run(players: &[Vec2]) -> (ChaseState, u32) {
    let mut app = test_app(tutorial());
    let es: Vec<Entity> = players
        .iter()
        .enumerate()
        .map(|(i, p)| spawn_player(&mut app, i, *p))
        .collect();
    let mut scooted = vec![false; es.len()];
    let mut pounded = vec![false; es.len()];
    for _ in 0..(60 * 60) {
        for (i, &e) in es.iter().enumerate() {
            let mut input = right();
            let at = pos(&app, e);
            if !scooted[i] && at.x > 178.0 && at.x < 182.0 {
                input.scoot_pressed = true;
                scooted[i] = true;
            }
            // Hop just before the weak floor, then pound once over it.
            if !pounded[i] && at.x > 206.0 && at.x < 208.0 {
                input.jump_pressed = true;
                input.jump_held = true;
            }
            if !pounded[i] && at.x > 215.5 && at.x < 218.5 && at.y > 1.0 {
                input.pound_pressed = true;
                pounded[i] = true;
            }
            set_input(&mut app, e, input);
        }
        ticks(&mut app, 1);
        if app.world().resource::<ChaseState>().finished {
            break;
        }
    }
    (
        *app.world().resource::<ChaseState>(),
        app.world().resource::<LevelProgress>().0.nuts,
    )
}

#[test]
fn solo_chase_reaches_the_goal() {
    let (chase, nuts) = chase_run(&[Vec2::new(80.0, 1.0)]);
    assert!(chase.finished, "didn't reach the goal");
    assert_eq!(chase.catches, 0);
    assert!(nuts >= 6, "only {nuts} nuts: missed the tunnel?");
}

#[test]
fn pair_chase_reaches_the_goal() {
    let (chase, _) = chase_run(&[Vec2::new(80.0, 1.0), Vec2::new(78.0, 1.0)]);
    assert!(chase.finished, "didn't reach the goal");
    assert_eq!(chase.catches, 0);
}
