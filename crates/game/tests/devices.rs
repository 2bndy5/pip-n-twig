mod common;

use bevy::prelude::*;
use common::*;
use rules::movement::Mode;

const FRAMES_PER_STEP: u32 = 4;

fn floor() -> Vec<Vec2> {
    rect(Vec2::new(-50.0, -1.0), Vec2::new(50.0, 0.0))
}

fn frames(app: &mut App, n: u32) {
    for _ in 0..n {
        app.update();
    }
}

#[test]
fn keyboard_joins_at_start() {
    let mut app = test_app_with_devices(level(vec![floor()], vec![]), FRAMES_PER_STEP);
    frames(&mut app, 1);
    assert!(slot_entity(&mut app, 0).is_some());
    assert!(slot_entity(&mut app, 1).is_none());
}

#[test]
fn one_frame_tap_between_steps_still_jumps() {
    let mut app = test_app_with_devices(level(vec![floor()], vec![]), FRAMES_PER_STEP);
    frames(&mut app, 60 * FRAMES_PER_STEP);
    let e = slot_entity(&mut app, 0).unwrap();
    assert_eq!(sim(&app, e).state.mode, Mode::Grounded);

    // Press and release inside one frame of a four-frame step.
    key(&mut app, KeyCode::Space, true);
    frames(&mut app, 1);
    key(&mut app, KeyCode::Space, false);
    let mut rose = false;
    for _ in 0..(10 * FRAMES_PER_STEP) {
        frames(&mut app, 1);
        rose |= pos(&app, e).y > 1.5;
    }
    assert!(rose, "the tap was lost");
}

#[test]
fn backspace_cannot_remove_the_last_player() {
    let mut app = test_app_with_devices(level(vec![floor()], vec![]), FRAMES_PER_STEP);
    frames(&mut app, 2);
    key(&mut app, KeyCode::Backspace, true);
    frames(&mut app, 2);
    assert!(slot_entity(&mut app, 0).is_some());
}
