mod common;

use bevy::prelude::*;
use common::*;
use game::LevelProgress;
use game::objects::{GateIndex, Object};
use rules::level::{Area, Level, Switch};
use rules::movement::{Mode, PlayerInput};
use rules::world::Obstacle;

fn area(min: (f32, f32), max: (f32, f32)) -> Area {
    Area {
        min: Vec2::new(min.0, min.1),
        max: Vec2::new(max.0, max.1),
    }
}

fn floor() -> Vec<Vec2> {
    rect(Vec2::new(-50.0, -1.0), Vec2::new(100.0, 0.0))
}

fn count<C: Component>(app: &mut App) -> usize {
    app.world_mut().query::<&C>().iter(app.world()).count()
}

fn count_obstacle(app: &mut App, o: Obstacle) -> usize {
    app.world_mut()
        .query::<&Object>()
        .iter(app.world())
        .filter(|x| x.0 == o)
        .count()
}

fn progress(app: &App) -> rules::world::Progress {
    app.world().resource::<LevelProgress>().0
}

fn switch_level() -> Level {
    let mut l = level(vec![floor()], vec![]);
    l.switches = vec![Switch {
        at: area((-1.0, 0.0), (1.0, 0.3)),
        opens: 0,
    }];
    l.gates = vec![area((10.0, 0.0), (10.5, 5.0))];
    l
}

#[test]
fn pound_opens_gate() {
    let mut app = test_app(switch_level());
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            pound_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 60);
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);
    assert_eq!(count::<GateIndex>(&mut app), 0);
}

#[test]
fn plain_landing_leaves_gate_shut() {
    let mut app = test_app(switch_level());
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    ticks(&mut app, 60);
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);
    assert_eq!(count::<GateIndex>(&mut app), 1);
}

#[test]
fn pound_breaks_weak_floor() {
    // A weak floor over a gap, with solid ground far below.
    let mut l = level(
        vec![rect(Vec2::new(-20.0, -21.0), Vec2::new(20.0, -20.0))],
        vec![],
    );
    l.weak_floors = vec![area((-3.0, -0.5), (3.0, 0.0))];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            pound_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 120);
    assert_eq!(count_obstacle(&mut app, Obstacle::WeakFloor), 0);
    assert!(pos(&app, e).y < -15.0, "stopped at y = {}", pos(&app, e).y);
}

#[test]
fn landing_does_not_break_weak_floor() {
    let mut l = level(vec![], vec![]);
    l.weak_floors = vec![area((-3.0, -0.5), (3.0, 0.0))];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    ticks(&mut app, 120);
    assert_eq!(count_obstacle(&mut app, Obstacle::WeakFloor), 1);
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);
}

#[test]
fn scoot_through_barrier_keeps_speed() {
    let mut l = level(vec![floor()], vec![]);
    l.barriers = vec![area((5.0, 0.0), (5.5, 3.0))];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(3.0, 0.8));
    ticks(&mut app, 10);
    set_input(
        &mut app,
        e,
        PlayerInput {
            scoot_pressed: true,
            ..default()
        },
    );
    let mut through = None;
    for _ in 0..30 {
        ticks(&mut app, 1);
        if pos(&app, e).x > 5.5 {
            through = Some(sim(&app, e).state.vel.x);
            break;
        }
    }
    let vx = through.expect("never got through");
    assert!(vx > 14.0, "slowed to {vx}");
    assert_eq!(count_obstacle(&mut app, Obstacle::Barrier), 0);
}

#[test]
fn scoot_from_against_barrier_breaks_it() {
    // A tall barrier, like the tutorial's: with a 3 m one this passed even before the fix.
    let mut l = level(vec![floor()], vec![]);
    l.barriers = vec![area((5.0, 0.0), (5.5, 20.0))];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(3.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 60);
    assert!(pos(&app, e).x < 5.0, "not pressed against the barrier");
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            scoot_pressed: true,
            ..default()
        },
    );
    ticks(&mut app, 20);
    assert!(pos(&app, e).x > 5.5, "stuck at x = {}", pos(&app, e).x);
}

#[test]
fn running_into_barrier_stops() {
    let mut l = level(vec![floor()], vec![]);
    l.barriers = vec![area((5.0, 0.0), (5.5, 3.0))];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(3.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 90);
    assert!(pos(&app, e).x < 5.0);
    assert_eq!(count_obstacle(&mut app, Obstacle::Barrier), 1);
}

#[test]
fn nut_counted_once() {
    let mut l = level(vec![floor()], vec![]);
    l.nuts = vec![Vec2::new(0.0, 0.7)];
    let mut app = test_app(l);
    spawn_player(&mut app, 0, Vec2::new(0.0, 0.75));
    spawn_player(&mut app, 1, Vec2::new(0.1, 0.75));
    ticks(&mut app, 10);
    assert_eq!(progress(&app).nuts, 1);
    assert_eq!(count::<game::objects::Nut>(&mut app), 0);
}

#[test]
fn checkpoint_saved_when_passed() {
    let mut l = level(vec![floor()], vec![]);
    l.checkpoints = vec![Vec2::new(0.0, 1.0), Vec2::new(10.0, 1.0)];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 0.8));
    set_input(
        &mut app,
        e,
        PlayerInput {
            move_x: 1.0,
            ..default()
        },
    );
    ticks(&mut app, 30);
    assert_eq!(progress(&app).checkpoint, 0);
    ticks(&mut app, 120);
    assert_eq!(progress(&app).checkpoint, 1);
}

#[test]
fn solo_pit_returns_to_checkpoint() {
    let mut l = level(vec![], vec![]);
    l.kill_y = -10.0;
    l.checkpoints = vec![Vec2::new(5.0, 3.0)];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 0.0));
    let mut returned = false;
    for _ in 0..120 {
        ticks(&mut app, 1);
        returned |= pos(&app, e) == Vec2::new(5.0, 3.0);
    }
    assert!(returned);
}

#[test]
fn pair_pit_returns_to_partner() {
    let mut l = level(
        vec![rect(Vec2::new(20.0, -1.0), Vec2::new(40.0, 0.0))],
        vec![],
    );
    l.kill_y = -10.0;
    l.checkpoints = vec![Vec2::new(-30.0, 3.0)];
    let mut app = test_app(l);
    let faller = spawn_player(&mut app, 0, Vec2::new(0.0, 0.0));
    let partner = spawn_player(&mut app, 1, Vec2::new(30.0, 0.8));
    let mut landed_beside = false;
    for _ in 0..120 {
        ticks(&mut app, 1);
        landed_beside |= (pos(&app, faller).x - pos(&app, partner).x).abs() < 0.01;
        assert!(
            pos(&app, faller).x > -29.0,
            "went to the checkpoint instead"
        );
    }
    assert!(landed_beside);
}

#[test]
fn both_in_the_pit_go_to_the_checkpoint() {
    let mut l = level(vec![], vec![]);
    l.kill_y = -10.0;
    l.checkpoints = vec![Vec2::new(5.0, 3.0)];
    let mut app = test_app(l);
    let a = spawn_player(&mut app, 0, Vec2::new(0.0, 0.0));
    let b = spawn_player(&mut app, 1, Vec2::new(1.0, 0.0));
    let mut both = false;
    for _ in 0..120 {
        ticks(&mut app, 1);
        both |= pos(&app, a) == Vec2::new(5.0, 3.0) && pos(&app, b) == Vec2::new(5.0, 3.0);
    }
    assert!(both);
}

#[test]
fn updraft_lifts_a_glider() {
    let mut l = level(vec![floor()], vec![]);
    l.updrafts = vec![(area((-2.0, 0.0), (2.0, 30.0)), 6.0)];
    let mut app = test_app(l);
    let e = spawn_player(&mut app, 0, Vec2::new(0.0, 5.0));
    set_input(
        &mut app,
        e,
        PlayerInput {
            jump_held: true,
            ..default()
        },
    );
    ticks(&mut app, 120);
    assert!(pos(&app, e).y > 8.0, "only reached y = {}", pos(&app, e).y);
}
