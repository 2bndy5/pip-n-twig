# Squirrel Platformer: Design (working title)

Approved 2026-11-27. Copy of https://claude.ai/artifact/MfUW78pbEHv5TEAxHd6shK

## Intent

A 3D side-scrolling squirrel platformer in Bevy for couch co-op, half puzzle and half speed run. Items marked *(proposed)* began as Claude's suggestions and are now approved.

The draw is puzzles and speed, with a few enemies between boss fights. The squirrels collect nuts and are strangely unafraid of underground caves and rivers.

### Goals

- Mix puzzle sections with speed-run sections.
- Let players share one screen.
- Start with extruded levels, then move to remodeled 3D scenery.
- Drive speed runs with an antagonist that pushes both players forward.

### Not in the first version

- Online networking, which is welcome later but not a priority.
- Tube-course races in the style of Sonic 2 special stages.
- Porting Surge or SurgeScript.

### What would make it fail *(proposed)*

- One player spends long stretches waiting or being dragged along.
- Precise puzzles interrupt a chase.
- The name, characters, art or music resemble Sega's.

## How it plays

| Move | In puzzles *(proposed)* | In speed runs *(proposed)* |
| --- | --- | --- |
| Run and jump | Reach switches and ledges | Keep momentum over slopes and loops |
| Glide | Ride updrafts, cross wide gaps | Stay high to take shortcuts |
| Ground pound | Hit switches, break weak floors | Drop to a lower route, flatten enemies |
| Toot Scoot | Burst through barriers | Boost speed, skim across rivers |

- Toot Scoot has one charge that refills on landing *(proposed)*.
- Nuts reward the faster or cleverer route *(proposed)*.
- Enemies are sparse, with boss fights between stages.
- A hit knocks loose some nuts, with no health bar *(proposed)*.
- Pits return a squirrel to its partner or the last checkpoint *(proposed)*.
- River currents carry a squirrel along instead of killing it *(proposed)*.

### Co-op

- Couch co-op on one shared screen.
- Two players at first; one player can also finish every level alone *(proposed)*.
- The second player can join or leave at any time *(proposed)*.
- The camera frames both squirrels and zooms out up to a limit *(proposed)*.
- A squirrel left off screen reappears beside its partner after a short delay *(proposed)*.

### Chases

- Speed runs have an antagonist driving both players forward. The tutorial uses a wolf (chosen 2026-11-29; first planned as a dog).
- The wolf threatens from the trailing screen edge. If it catches either squirrel, both restart at the checkpoint *(proposed)*.
- Leaving by any other edge uses the rejoin rule above *(proposed)*.

### Story

- Deforestation is the leading plot idea. Destinations and enemies follow from the plot.
- Bosses are logging machines *(proposed)*.

## Approaches

| Decision | Choice and trade-off | Passed over |
| --- | --- | --- |
| Starting point | Original game: full freedom, more content to design | Porting Surge: conversion work mostly throwaway; reused code stays GPL |
| 3D style | Extruded, then remodeled: playable early; each new model takes work | Free-roaming 3D: by far the most work |
| Multiplayer | Couch co-op: simplest; shared camera limits splitting up | Split-screen racing: weaker teamwork. Online: much more work |
| Movement | Custom kinematic controller using Avian's move-and-slide: full control of feel, most tuning | Dynamic body: momentum and loops harder to control. bevy_tnua: likely awkward for loops |

## Technical choices and assets

- Rust, Bevy, Avian physics.
- Gameplay in 2D with `avian2d` under 3D visuals.
- Bevy 0.20 with Avian 0.8.
- Avian has no built-in character controller, but provides `MoveAndSlide`.
- To ease networking later: fixed simulation step, per-player input data, game state separate from rendering.
- Networking libraries may lag Bevy 0.20 (checked 2026-11-27).
- Levels are our own text files of 2D collision outlines, extruded into meshes on load. Later models sit over the same outlines.
- Desktop first, with gamepads and keyboard.
- Scenery can start from CC0 glTF packs (Quaternius Ultimate Platformer Pack, Kenney Platformer Kit). The wolf is the CC0 Quaternius Wolf (Ultimate Animated Animal Pack); its Fox may suit the wolf's goons. No CC0 squirrel model found yet; use placeholders.

## First playable and beyond

A wolf-chase tutorial:

- A short puzzle area leads into the chase.
- Two squirrels, all three special moves, nuts and checkpoints.
- One loop, to test the hardest movement early.
- Extruded geometry and placeholder characters, with no other enemies.
- Done when two players, or one alone, can finish it using every special move.

Later, in order: remodeled scenery and characters; more levels and the first boss; tube-course races; online play.

### Risks

- Fast slopes and loops need surface-following beyond basic move-and-slide.
- A shared camera may fight the speed, so playtest it early.
- An animated squirrel model needs a source.

### Left to the builder

Movement numbers, camera smoothing, level file layout, code structure and placeholder art.
