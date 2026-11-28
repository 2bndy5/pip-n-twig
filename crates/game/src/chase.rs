//! The dog chase: it starts when a squirrel passes the level's `chase_start_x`, ends at
//! `goal_x`, and restarts both squirrels at the checkpoint if it catches either one.

use bevy::prelude::*;
use rules::chase::{Chase, HEAD_START, WAIT_SECS};
use rules::movement::Mode;

use crate::devices::Latches;
use crate::{Intent, LevelData, LevelProgress, Player, RejoinTimer, Returned, SquirrelSim};

/// The chase, if one is running, and how it has gone so far.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct ChaseState {
    pub chase: Option<Chase>,
    /// Someone reached `goal_x`.
    pub finished: bool,
    /// How many times the dog has caught a squirrel.
    pub catches: u32,
}

impl ChaseState {
    /// The x the camera must keep its left edge right of, while the dog runs.
    pub fn trailing_edge(&self) -> Option<f32> {
        self.chase.map(|c| c.dog_x - 1.0)
    }
}

/// Start, run and finish the chase.
pub fn run_chase(
    mut state: ResMut<ChaseState>,
    mut returned: MessageReader<Returned>,
    mut players: Query<
        (
            &mut Transform,
            &mut SquirrelSim,
            &mut Intent,
            &mut RejoinTimer,
        ),
        With<Player>,
    >,
    level: Res<LevelData>,
    progress: Res<LevelProgress>,
    latches: Option<ResMut<Latches>>,
    time: Res<Time>,
) {
    let l = &level.0;
    let returns: Vec<Vec2> = returned.read().map(|r| r.to).collect();
    if state.finished {
        return;
    }
    let xs: Vec<f32> = players.iter().map(|(t, ..)| t.translation.x).collect();
    let lead = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let last = xs.iter().copied().fold(f32::INFINITY, f32::min);

    if lead >= l.goal_x {
        state.finished = true;
        state.chase = None;
        return;
    }
    if state.chase.is_none() && lead >= l.chase_start_x {
        let dog_x = l.chase_start_x.min(last) - HEAD_START;
        state.chase = Some(Chase {
            dog_x,
            wait: WAIT_SECS,
        });
    }
    let Some(chase) = state.chase.as_mut() else {
        return;
    };
    for to in returns {
        chase.hold_back(to.x);
    }
    chase.advance(lead, time.delta_secs());
    if !chase.catches(&xs) {
        return;
    }

    let checkpoint = l.checkpoints[progress.0.checkpoint];
    for (mut transform, mut sim, mut intent, mut timer) in &mut players {
        transform.translation = checkpoint.extend(0.0);
        sim.ride = None;
        sim.state.vel = Vec2::ZERO;
        sim.state.mode = Mode::Airborne;
        sim.safe_pos = checkpoint;
        intent.0 = default();
        timer.0 = 0.0;
    }
    if let Some(mut latches) = latches {
        latches.0.iter_mut().for_each(|l| l.clear());
    }
    *chase = Chase::at_checkpoint(checkpoint.x);
    state.catches += 1;
}
