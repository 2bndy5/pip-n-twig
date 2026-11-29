//! Carry input from frames to fixed steps without losing or repeating a tap.

use crate::movement::PlayerInput;

/// Collects one player's input between fixed steps.
///
/// Held state follows the latest sample. A press is remembered from the frame it happens
/// until the next [`take`](Self::take), so a tap shorter than a step still acts exactly once.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputLatch {
    state: PlayerInput,
}

impl InputLatch {
    /// Record one frame's input.
    pub fn sample(&mut self, frame: PlayerInput) {
        let s = &mut self.state;
        s.move_x = frame.move_x;
        s.jump_held = frame.jump_held;
        s.jump_pressed |= frame.jump_pressed;
        s.pound_pressed |= frame.pound_pressed;
        s.scoot_pressed |= frame.scoot_pressed;
    }

    /// The input for one fixed step. Presses are handed out once; held state stays.
    pub fn take(&mut self) -> PlayerInput {
        let out = self.state;
        self.state.jump_pressed = false;
        self.state.pound_pressed = false;
        self.state.scoot_pressed = false;
        out
    }

    /// Forget everything, as if no input had ever arrived.
    pub fn clear(&mut self) {
        self.state = PlayerInput::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed() -> PlayerInput {
        PlayerInput {
            jump_pressed: true,
            jump_held: true,
            ..Default::default()
        }
    }

    #[test]
    fn tap_survives_to_one_step() {
        let mut l = InputLatch::default();
        l.sample(pressed());
        l.sample(PlayerInput::default());
        assert!(l.take().jump_pressed);
        assert!(!l.take().jump_pressed);
    }

    #[test]
    fn held_persists() {
        let mut l = InputLatch::default();
        l.sample(PlayerInput {
            jump_held: true,
            move_x: -1.0,
            ..Default::default()
        });
        let first = l.take();
        let second = l.take();
        assert!(first.jump_held && second.jump_held);
        assert_eq!(second.move_x, -1.0);
    }

    #[test]
    fn every_press_kind_latches() {
        let mut l = InputLatch::default();
        l.sample(PlayerInput {
            pound_pressed: true,
            ..Default::default()
        });
        l.sample(PlayerInput {
            scoot_pressed: true,
            ..Default::default()
        });
        let i = l.take();
        assert!(i.pound_pressed && i.scoot_pressed);
    }

    #[test]
    fn clear_drops_everything() {
        let mut l = InputLatch::default();
        l.sample(pressed());
        l.clear();
        assert_eq!(l.take(), PlayerInput::default());
    }
}
