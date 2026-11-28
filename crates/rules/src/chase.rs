//! The chase: a dog that runs in from the left and restarts both squirrels if it catches one.

/// How fast the dog runs, in metres per second.
pub const SPEED: f32 = 9.0;
/// The dog never falls further behind the leading squirrel than this.
pub const MAX_LAG: f32 = 24.0;
/// How far behind a restart point the dog starts or is held back to.
pub const HEAD_START: f32 = 10.0;
/// How long the dog waits after a restart before running.
pub const WAIT_SECS: f32 = 1.0;

/// The dog, by the x of its front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chase {
    pub dog_x: f32,
    /// Seconds left before the dog starts running.
    pub wait: f32,
}

impl Chase {
    /// A fresh chase for squirrels restarting at `x`.
    pub fn at_checkpoint(x: f32) -> Self {
        Self {
            dog_x: x - HEAD_START,
            wait: WAIT_SECS,
        }
    }

    /// Run toward the squirrels, never falling more than [`MAX_LAG`] behind the leader.
    pub fn advance(&mut self, leader_x: f32, dt: f32) {
        let mut run = dt;
        if self.wait > 0.0 {
            self.wait -= dt;
            if self.wait > 0.0 {
                return;
            }
            run = -self.wait;
            self.wait = 0.0;
        }
        self.dog_x = (self.dog_x + SPEED * run).max(leader_x - MAX_LAG);
    }

    /// Whether the dog has reached any squirrel.
    pub fn catches(&self, xs: &[f32]) -> bool {
        xs.iter().any(|&x| x <= self.dog_x)
    }

    /// A squirrel was put back at `x`: make sure the dog is at least [`HEAD_START`] behind it.
    pub fn hold_back(&mut self, x: f32) {
        self.dog_x = self.dog_x.min(x - HEAD_START);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn waits_then_runs() {
        let mut c = Chase::at_checkpoint(30.0);
        let start = c.dog_x;
        for _ in 0..59 {
            c.advance(start, DT);
        }
        assert_eq!(c.dog_x, start, "moved during the wait");
        for _ in 0..61 {
            c.advance(start, DT);
        }
        assert!(
            (c.dog_x - (start + SPEED)).abs() < 0.2,
            "dog at {}",
            c.dog_x
        );
    }

    #[test]
    fn keeps_up() {
        let mut c = Chase {
            dog_x: 0.0,
            wait: 0.0,
        };
        c.advance(100.0, DT);
        assert_eq!(c.dog_x, 76.0);
    }

    #[test]
    fn catches_either() {
        let c = Chase {
            dog_x: 10.0,
            wait: 0.0,
        };
        assert!(c.catches(&[50.0, 9.5]));
        assert!(c.catches(&[9.5, 50.0]));
        assert!(!c.catches(&[50.0, 10.5]));
    }

    #[test]
    fn restart_is_safe() {
        assert!(!Chase::at_checkpoint(30.0).catches(&[30.0, 29.0]));
    }

    #[test]
    fn hold_back_only_moves_the_dog_back() {
        let mut c = Chase {
            dog_x: 50.0,
            wait: 0.0,
        };
        c.hold_back(55.0);
        assert_eq!(c.dog_x, 45.0);
        c.hold_back(90.0);
        assert_eq!(c.dog_x, 45.0);
    }

    #[test]
    fn nobody_is_never_caught() {
        assert!(
            !Chase {
                dog_x: 10.0,
                wait: 0.0
            }
            .catches(&[])
        );
    }
}
