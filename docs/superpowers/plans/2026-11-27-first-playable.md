# First Playable (Dog-Chase Tutorial) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A one-or-two-player tutorial level with a puzzle area, one loop and a dog chase.

**Architecture:** `crates/rules` holds all game rules as plain Rust with no engine, tested directly. `crates/game` runs those rules at a fixed step in Bevy, uses Avian `MoveAndSlide` for collisions, and keeps rendering in a separate plugin. Loops are scripted circular paths in `rules`, with no colliders.

**Tech Stack:** Rust, Bevy 0.20, avian2d 0.8, bevy_math 0.20 (feature `serialize`), serde, ron.

**Spec:** `docs/superpowers/specs/2026-11-27-squirrel-platformer-design.md`

## Global Constraints

- Bevy 0.20 with Avian 0.8; gameplay in 2D (`avian2d`) under 3D visuals.
- Custom kinematic controller using Avian's move-and-slide.
- Fixed simulation step (`TICK = 1.0 / 60.0`), per-player input data, game state separate from rendering.
- Levels are our own text files (RON) of 2D collision outlines, extruded into meshes on load.
- Desktop first, gamepads and keyboard. At most 2 players; 1 player can finish alone.
- The dash move is called **Toot Scoot**: one charge, refills on landing.
- Dog catches either squirrel: both restart at the checkpoint.
- Placeholder characters; only own or CC0 assets; nothing resembling Sega's.
- Not in this plan: rivers, other enemies, hits and nut loss, bosses, remodeled art, races, online.
- Units are metres and seconds. Numbers below are starting values, tuned only in Task 9.

## Review Focus

1. A button tapped between two fixed steps must act exactly once (Task 6).
2. A gamepad unplugged mid-chase must not freeze or restart the other player (Task 6).
3. Pound and Toot Scoot speeds must not pass through thin floors (Task 5).
4. A checkpoint restart must never be an immediate second catch (Task 8).
5. A broken level file must give a readable error, not a panic (Task 1).

## Files

```
Cargo.toml                      workspace
crates/rules/src/{lib,level,mesh,movement,loop_path,input,roster,camera,world,chase}.rs
crates/game/src/{lib,main,level_spawn,controller,devices,objects,chase,view}.rs
crates/game/tests/{common/mod,controller,coop,objects,chase}.rs
assets/levels/tutorial.ron
```

Every task ends with `cargo test --workspace` passing, then a commit.

---

### Task 1: Workspace and level files

**Files:** Create `Cargo.toml`, `crates/rules/{Cargo.toml,src/lib.rs,src/level.rs}`

**Interfaces — Produces:**
- `Area { min: Vec2, max: Vec2 }`, `Loop { center: Vec2, radius: f32 }`, `Switch { at: Area, opens: usize }`
- `Level { spawn: Vec2, kill_y: f32, chase_start_x: f32, goal_x: f32, solids: Vec<Vec<Vec2>>, loops: Vec<Loop>, nuts: Vec<Vec2>, checkpoints: Vec<Vec2>, updrafts: Vec<(Area, f32)>, weak_floors: Vec<Area>, barriers: Vec<Area>, switches: Vec<Switch>, gates: Vec<Area> }` (lists use `#[serde(default)]`)
- `parse(text: &str) -> Result<Level, LevelError>`; outlines are returned counter-clockwise
- `LevelError::{Parse(String), BadOutline { index: usize, reason: &'static str }, NoCheckpoint, BadSwitch { index: usize }}`, implements `Display`

- [ ] **Step 1: Write failing tests** in `level.rs`

```rust
fn src(solids: &str, checkpoints: &str) -> String {
    format!("(spawn:(0.0,1.0),kill_y:-10.0,chase_start_x:20.0,goal_x:50.0,solids:{solids},checkpoints:{checkpoints})")
}
const CW: &str = "[[(0.0,0.0),(10.0,0.0),(10.0,-1.0),(0.0,-1.0)]]";
#[test] fn parses_and_normalises_winding() {
    let l = parse(&src(CW, "[(0.0,1.0)]")).unwrap();
    assert!(signed_area(&l.solids[0]) > 0.0);
}
#[test] fn garbage_is_an_error() { assert!(matches!(parse("nope"), Err(LevelError::Parse(_)))); }
#[test] fn two_point_outline_names_its_index() {
    let r = parse(&src("[[(0.0,0.0),(1.0,0.0)]]", "[(0.0,1.0)]"));
    assert!(matches!(r, Err(LevelError::BadOutline { index: 0, .. })));
}
#[test] fn bowtie_is_rejected() {
    let r = parse(&src("[[(0.0,0.0),(2.0,2.0),(2.0,0.0),(0.0,2.0)]]", "[(0.0,1.0)]"));
    assert!(matches!(r, Err(LevelError::BadOutline { index: 0, .. })));
}
#[test] fn needs_a_checkpoint() { assert!(matches!(parse(&src(CW, "[]")), Err(LevelError::NoCheckpoint))); }
```

Add `switch_without_gate_is_rejected`: a switch with `opens: 0` and no gates gives `BadSwitch { index: 0 }`.

- [ ] **Step 2:** `cargo test -p rules level` — expect compile failure.
- [ ] **Step 3:** Implement the types, `signed_area(&[Vec2]) -> f32` (shoelace) and `parse` (ron, then validation: ≥3 points, non-zero area, no crossing non-adjacent edges).
- [ ] **Step 4:** `cargo test -p rules level` — all pass.
- [ ] **Step 5:** `git init` if needed; commit `feat: level files`.

### Task 2: Extrusion

**Files:** Create `crates/rules/src/mesh.rs`

**Interfaces — Consumes:** counter-clockwise outlines. **Produces:** `MeshData { positions: Vec<[f32;3]>, normals: Vec<[f32;3]>, indices: Vec<u32> }`, `extrude(outline: &[Vec2], depth: f32) -> MeshData`, `DEPTH = 4.0`.

- [ ] **Step 1: Failing tests**

```rust
#[test] fn square_counts() {
    let m = extrude(&[v(0.,0.), v(1.,0.), v(1.,1.), v(0.,1.)], 4.0);
    assert_eq!((m.positions.len(), m.indices.len()), (24, 36));
}
#[test] fn concave_front_face_covers_exact_area() {
    let l = [v(0.,0.), v(2.,0.), v(2.,1.), v(1.,1.), v(1.,2.), v(0.,2.)];
    let m = extrude(&l, 4.0);
    assert!((front_area(&m) - 3.0).abs() < 1e-5);
}
#[test] fn every_triangle_faces_its_normal() { /* for each triangle: cross(b-a, c-a).dot(normal[a]) > 0 */ }
```

`v` is `Vec2::new`; `front_area` sums triangle areas whose normal is `[0,0,1]`.

- [ ] **Step 2:** `cargo test -p rules mesh` — fails.
- [ ] **Step 3:** Implement with ear clipping: front at `z = +depth/2`, back at `-depth/2` reversed, four separate vertices per side edge with outward normals.
- [ ] **Step 4:** Tests pass. **Step 5:** Commit `feat: outline extrusion`.

### Task 3: Squirrel movement

**Files:** Create `crates/rules/src/movement.rs`

**Interfaces — Produces:**
- `PlayerInput { move_x: f32, jump_held: bool, jump_pressed: bool, pound_pressed: bool, scoot_pressed: bool }` (`Default`, `Copy`)
- `Mode::{Grounded, Airborne, Gliding, Pounding, Scooting { remaining: f32 }}`
- `Squirrel { mode: Mode, vel: Vec2, facing: f32, scoot_ready: bool }` (`Default`: Airborne, zero, 1.0, true)
- `Tuning` with `Default`: `accel 12, brake 30, friction 8, max_run 14, hard_cap 30, air_accel 8, gravity 30, jump 12, glide_fall 2, lift_accel 30, pound 25, scoot 22, scoot_secs 0.25`
- `step(s: &Squirrel, input: &PlayerInput, ground: Option<Vec2>, updraft: Option<f32>, t: &Tuning, dt: f32) -> Squirrel` where `ground` is the surface normal

Rules the tests do not fully pin: ground speed lives along the tangent `(n.y, -n.x)` and gains `gravity · tangent`; holding forward above `max_run` keeps speed; gliding lasts while jump is held in the air, with `vel.y = max(vel.y - gravity*dt, -glide_fall)`, or moving toward the updraft speed at `lift_accel` inside one; a Pound lasts until grounded; a Scoot sets `vel = (facing * scoot, 0)` and, if it ends airborne, clamps `|vel.x|` to `max_run`; the charge returns on any grounded step that is not Scooting.

- [ ] **Step 1: Failing tests** (`T = Tuning::default()`, `DT = 1.0/60.0`, `UP = Vec2::Y`)

| Test | Start and input | Assert |
| --- | --- | --- |
| `jump` | grounded, `jump_pressed` | `Airborne`, `vel.y == 12` |
| `momentum_kept` | grounded vel (20,0), `move_x 1` | `vel.x == 20` |
| `friction` | grounded vel (20,0), no input | `vel.x < 20` |
| `run_cap` | rest, `move_x 1`, 600 steps | `vel.x == 14` |
| `slides_downhill` | rest, normal (-0.707,0.707), 30 steps | `vel.x < 0` |
| `glide` | air vel (5,-10), `jump_held` | `Gliding`, `vel.y == -2` |
| `updraft_lifts_glider` | gliding, `jump_held`, updraft 6, 60 steps | `vel.y == 6` |
| `updraft_ignores_faller` | air, updraft 6 | `vel.y < 0` |
| `pound` | air, `pound_pressed` | `Pounding`, `vel == (0,-25)` |
| `scoot_once_per_air` | air, `scoot_pressed`, wait 30 steps, press again | first `vel == (22,0)`; second stays not Scooting |
| `landing_refills` | `scoot_ready false`, grounded | `scoot_ready` |
| `hard_cap` | grounded vel (100,0) | `vel.length() <= 30` |

- [ ] **Step 2:** `cargo test -p rules movement` — fails. **Step 3:** Implement `step`.
- [ ] **Step 4:** Tests pass. **Step 5:** Commit `feat: squirrel movement rules`.

### Task 4: The loop

**Files:** Create `crates/rules/src/loop_path.rs`

**Interfaces — Consumes:** `Loop`, `Tuning`. **Produces:**
- `Ride { index: usize, angle: f32, speed: f32 }`; angle 0 is the bottom, counter-clockwise
- `try_enter(index: usize, l: &Loop, prev: Vec2, now: Vec2, vel: Vec2) -> Option<Ride>`: rightward crossing of `center.x`, within 1.0 of the bottom
- `position(l: &Loop, angle: f32) -> Vec2` = `center + radius * (sin a, -cos a)`; this is the squirrel's centre, so a loop's bottom sits 0.7 above its floor
- `advance(r: Ride, l: &Loop, jump: bool, t: &Tuning, dt: f32) -> RideStep`
- `RideStep::{On(Ride), Exit { pos: Vec2, vel: Vec2 }}`

Algorithm: `speed -= gravity*sin(angle)*dt; angle += speed*dt/radius`. Exit when `angle >= TAU` or `angle <= 0` (at the bottom, vel `(speed,0)`); when `cos(angle) < 0 && speed² < -gravity*radius*cos(angle)` (vel along tangent `(cos a, sin a)`); or on jump (tangent velocity plus `jump` toward the centre).

- [ ] **Step 1: Failing tests**, radius 3, helper `run(speed) -> (max_angle, exit_vel)`:
  - `scoot_speed_completes`: `run(22.0)` reaches `>= TAU - 0.2`, exit `vel.x > 20`
  - `run_speed_falls_off`: `run(14.0)` max angle in `(PI/2, PI)`
  - `slow_rolls_back`: `run(10.0)` max angle `< PI/2`, exit `vel.x < 0`
  - `leftward_does_not_enter`: `try_enter` with vel (-22,0) is `None`
  - `exit_does_not_reenter`: `prev.x == center.x` gives `None`
- [ ] **Step 2:** Fails. **Step 3:** Implement. **Step 4:** Passes. **Step 5:** Commit `feat: loop riding`.

### Task 5: One squirrel in Bevy

**Files:** Create `crates/game/{Cargo.toml,src/lib.rs,main.rs,level_spawn.rs,controller.rs,view.rs}`, `tests/common/mod.rs`, `tests/controller.rs`

**Interfaces — Consumes:** Tasks 1–4. **Produces:**
- `SimPlugin { level: Level }` (physics and rules, no rendering), `ViewPlugin`
- Components `Player { slot: usize }`, `SquirrelSim { state: Squirrel, ride: Option<Ride>, safe_pos: Vec2 }`, `Intent(PlayerInput)`
- Resource `LevelData(Level)`; `SystemSet` `SimSet::{Input, Move, World, Camera}` chained in `FixedUpdate`
- Test helpers `test_app(level: Level) -> App`, `spawn_player(&mut App, slot, pos) -> Entity`, `ticks(&mut App, n)` using `TimeUpdateStrategy::ManualDuration`; call `app.finish()` and `app.cleanup()` first

Controller: collider `Collider::capsule(0.4, 0.6)`; solids as closed `Collider::polyline`. Each step: probe ground with `MoveAndSlide::cast_move` downward (0.2 when grounded last step, else 0.05; ground if normal `y >= 0.5`; no snap while rising from a jump), run `step`, then `move_and_slide`; write `output.position` to the transform and `output.projected_velocity` to `state.vel`. The filter excludes all players. While `ride` is set, position comes from `loop_path` instead. `safe_pos` updates when grounded.

- [ ] **Step 1: Failing tests**
  - `lands_on_floor`: drop from y=5 onto flat floor top y=0; after 120 ticks `Grounded`, `|y - 0.7| < 0.1`
  - `sticks_to_downslope`: run right down a 30° slope for 60 ticks; grounded on every tick after the first contact
  - `pound_hits_thin_floor`: floor 0.1 thick, pound from y=20; ends above it
  - `scoot_hits_thin_wall`: wall 0.1 thick, Scoot at it from 1 m; `x < wall_x`
  - `loop_carries_player`: enter radius-3 loop at 22; player `y > 5.0` at some tick and finishes right of the centre
- [ ] **Step 2:** `cargo test -p game --test controller` — fails. **Step 3:** Implement plugins, spawning and controller.
- [ ] **Step 4:** Passes. **Step 5:** `ViewPlugin`: extruded meshes, capsule placeholder, light, camera following slot 0; keys A/D, Space, S, K. `cargo run -p game` shows a playable squirrel. Commit `feat: playable squirrel`.

### Task 6: Two players and the shared camera

**Files:** Create `rules/src/{input,roster,camera}.rs`, `game/src/devices.rs`, `tests/coop.rs`; modify `view.rs`

**Interfaces — Produces:**
- `InputLatch::sample(&mut self, f: PlayerInput)`, `take(&mut self) -> PlayerInput`
- `Device::{Keyboard, Gamepad(u64)}`; `Roster::{join, leave, disconnect}(&mut self, Device) -> Option<usize>`; 2 slots; `leave` refuses the last player, `disconnect` does not
- `View { center: Vec2, half_height: f32 }`; `frame(players: &[Vec2], aspect: f32, trailing_edge: Option<f32>) -> View`; limits half height 7 to 12, margin 3; `off_screen(p: Vec2, v: &View, aspect: f32) -> bool`
- `tick_rejoin(timer: &mut f32, off: bool, dt: f32) -> bool`, fires at 1.5 s

Decisions: the simulation always frames at 16:9 and the render camera fits that whole rectangle in any window. When both cannot fit, the rightmost player stays visible. Rejoining and joining place the player at the partner's `safe_pos` (the level spawn if alone). With no players, the rules pause. Devices sample into an `InputLatch` each frame, and `SimSet::Input` takes it into `Intent`. Keys as in Task 5, Enter joins, Backspace leaves. Gamepad: left stick, South jump, East pound, West Scoot, Start joins, Select leaves.

- [ ] **Step 1: Failing tests**
  - `tap_survives_to_one_step`: sample pressed, then released, then `take` twice: first `jump_pressed`, second not
  - `held_persists`: `jump_held` true in both takes
  - `third_player_refused`, `same_device_cannot_join_twice`, `last_cannot_leave`, `disconnect_frees_slot`: assert the `Option` returned
  - `frames_both`: players x=0 and 20, neither off screen
  - `keeps_leader`: x=0 and 100: x=100 on screen, x=0 off, `half_height == 12`
  - `rejoin_after_delay`: false at 1.4 s, true once past 1.5 s, timer resets when back on screen
  - in `coop.rs`, `rejoins_partner_safe_pos`, and `disconnect_leaves_partner_running`: removing slot 1 leaves slot 0's position and velocity unchanged
- [ ] **Step 2:** Fails. **Step 3:** Implement. **Step 4:** Passes.
- [ ] **Step 5:** Play with keyboard plus one gamepad; unplug it mid-play. Commit `feat: couch co-op`.

### Task 7: Puzzle objects, nuts, checkpoints, pits

**Files:** Create `rules/src/world.rs`, `game/src/objects.rs`, `tests/objects.rs`; modify `controller.rs`

**Interfaces — Produces:** `Obstacle::{WeakFloor, Barrier, Switch(usize), Gate}`; `breaks(mode: Mode, o: Obstacle) -> bool`; resource `Progress { nuts: u32, checkpoint: usize }`.

Decisions: before moving, `cast_move` ahead; if the hit breaks, despawn it and exclude it from that step's filter so speed is kept. Landing a pound on a switch opens its gate. Updraft areas pass their speed to `step`. Nut radius 0.8, shared count. Passing a checkpoint's x saves it. Below `kill_y`: go to partner's `safe_pos`; alone, or both falling, go to the checkpoint. Broken things, open gates and collected nuts stay that way after any restart.

- [ ] **Step 1: Failing tests:** `only_pound_breaks_floor`, `only_scoot_breaks_barrier` (assert `breaks` for every `Mode`); in `objects.rs`: `pound_opens_gate`, `plain_landing_leaves_gate_shut`, `scoot_through_barrier_keeps_speed` (`vel.x > 14` just after), `nut_counted_once`, `solo_pit_returns_to_checkpoint`, `pair_pit_returns_to_partner`.
- [ ] **Step 2:** Fails. **Step 3:** Implement. **Step 4:** Passes. **Step 5:** Commit `feat: puzzle objects`.

### Task 8: The dog

**Files:** Create `rules/src/chase.rs`, `game/src/chase.rs`, `tests/chase.rs`

**Interfaces — Produces:** `Chase { dog_x: f32, wait: f32 }`; `Chase::at_checkpoint(x: f32) -> Chase` (`dog_x = x - 10`, `wait = 1.0`); `advance(&mut self, leader_x: f32, dt: f32)`; `catches(&self, xs: &[f32]) -> bool`. Speed 9; never more than 24 behind the leader.

The chase starts when any player passes `chase_start_x` and ends at `goal_x`. Pass `dog_x - 1` as `trailing_edge`. A catch moves all players to the checkpoint, clears rides, velocities and latched input, and makes a new `Chase`. A rejoin or pit return sets `dog_x = min(dog_x, target.x - 10)`.

- [ ] **Step 1: Failing tests:** `waits_then_runs` (no movement for 1.0 s, then 9 per second); `keeps_up` (with `wait = 0`, leader 100 gives `dog_x == 76`); `catches_either`; `restart_is_safe` (`!at_checkpoint(30.).catches(&[30., 29.])`); in `chase.rs`: `catch_restarts_both`, `no_second_catch_for_60_ticks`, `rejoin_never_lands_behind_dog`, `solo_chase_works`, `goal_ends_chase`.
- [ ] **Step 2:** Fails. **Step 3:** Implement, with a box placeholder dog. **Step 4:** Passes. **Step 5:** Commit `feat: dog chase`.

### Task 9: Tutorial level and playtest

**Files:** Create `assets/levels/tutorial.ron`; test in `rules/src/level.rs`; modify `main.rs`

Layout, left to right: updraft to a ledge 8 m up (needs glide); switch and gate (needs pound); barrier (needs Scoot); checkpoint; chase with slopes, one radius-3 loop after a flat run-up, a weak-floor shortcut with extra nuts, a second checkpoint, goal. No precise puzzle after `chase_start_x`. Failing the loop must leave a way to run back and retry before the dog arrives, or tune until it does.

- [ ] **Step 1: Failing test** `tutorial_is_complete`: parses the file; at least 1 updraft, switch, gate, barrier, loop and weak floor; 2+ checkpoints; every switch, barrier and updraft has `x < chase_start_x < goal_x`.
- [ ] **Step 2:** Fails. **Step 3:** Build the level; load it in `main.rs`; show the nut count and a "finished" message.
- [ ] **Step 4:** Tests pass.
- [ ] **Step 5:** Play it solo and with two people. Check: finishable both ways; each move needed; being caught restarts cleanly; camera feels fair at speed. Record tuning changes, rerun tests, commit `feat: tutorial level`.
