//! Level files: RON text holding 2D collision outlines and the things placed on them.

use std::fmt;

use bevy_math::Vec2;
use serde::Deserialize;

/// An axis-aligned rectangle in level space.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Area {
    pub min: Vec2,
    pub max: Vec2,
}

impl Area {
    pub fn center(&self) -> Vec2 {
        (self.min + self.max) / 2.0
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
}

/// A loop the squirrels can run around, as a circle in level space.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Loop {
    pub center: Vec2,
    pub radius: f32,
}

/// A switch that opens the gate at index `opens` when pounded.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Switch {
    pub at: Area,
    pub opens: usize,
}

/// A parsed and validated level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Level {
    pub spawn: Vec2,
    pub kill_y: f32,
    pub chase_start_x: f32,
    pub goal_x: f32,
    /// Closed outlines of solid ground, counter-clockwise after [`parse`].
    #[serde(default)]
    pub solids: Vec<Vec<Vec2>>,
    #[serde(default)]
    pub loops: Vec<Loop>,
    #[serde(default)]
    pub nuts: Vec<Vec2>,
    #[serde(default)]
    pub checkpoints: Vec<Vec2>,
    /// Updraft areas with their upward speed.
    #[serde(default)]
    pub updrafts: Vec<(Area, f32)>,
    #[serde(default)]
    pub weak_floors: Vec<Area>,
    #[serde(default)]
    pub barriers: Vec<Area>,
    #[serde(default)]
    pub switches: Vec<Switch>,
    #[serde(default)]
    pub gates: Vec<Area>,
}

/// Why a level file was rejected.
#[derive(Debug, Clone, PartialEq)]
pub enum LevelError {
    /// The text is not valid level RON.
    Parse(String),
    /// The solid outline at `index` cannot be used.
    BadOutline { index: usize, reason: &'static str },
    /// The level has no checkpoint to restart from.
    NoCheckpoint,
    /// The switch at `index` opens a gate that does not exist.
    BadSwitch { index: usize },
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "level file could not be read: {msg}"),
            Self::BadOutline { index, reason } => write!(f, "solid outline {index}: {reason}"),
            Self::NoCheckpoint => write!(f, "level needs at least one checkpoint"),
            Self::BadSwitch { index } => {
                write!(f, "switch {index} opens a gate that does not exist")
            }
        }
    }
}

impl std::error::Error for LevelError {}

/// Signed area by the shoelace formula: positive for counter-clockwise outlines.
pub fn signed_area(points: &[Vec2]) -> f32 {
    let n = points.len();
    let twice: f32 = (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum();
    twice / 2.0
}

/// Parse and validate a level. Outlines come back counter-clockwise.
pub fn parse(text: &str) -> Result<Level, LevelError> {
    let mut level: Level = ron::from_str(text).map_err(|e| LevelError::Parse(e.to_string()))?;
    for (index, outline) in level.solids.iter_mut().enumerate() {
        check_outline(outline).map_err(|reason| LevelError::BadOutline { index, reason })?;
        if signed_area(outline) < 0.0 {
            outline.reverse();
        }
    }
    if level.checkpoints.is_empty() {
        return Err(LevelError::NoCheckpoint);
    }
    if let Some(index) = level
        .switches
        .iter()
        .position(|s| s.opens >= level.gates.len())
    {
        return Err(LevelError::BadSwitch { index });
    }
    Ok(level)
}

fn check_outline(points: &[Vec2]) -> Result<(), &'static str> {
    if points.len() < 3 {
        return Err("needs at least 3 points");
    }
    if points.iter().any(|p| !p.is_finite()) {
        return Err("has a point that is not a finite number");
    }
    let n = points.len();
    for i in 0..n {
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j == n - 1);
            if !adjacent
                && segments_touch(
                    points[i],
                    points[(i + 1) % n],
                    points[j],
                    points[(j + 1) % n],
                )
            {
                return Err("has edges that cross");
            }
        }
    }
    if signed_area(points).abs() <= f32::EPSILON {
        return Err("has zero area");
    }
    Ok(())
}

/// Whether segments `ab` and `cd` share any point.
fn segments_touch(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let on = |p: Vec2, q: Vec2, r: Vec2| r.cmpge(p.min(q)).all() && r.cmple(p.max(q)).all();
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    (d1 == 0.0 && on(c, d, a))
        || (d2 == 0.0 && on(c, d, b))
        || (d3 == 0.0 && on(a, b, c))
        || (d4 == 0.0 && on(a, b, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(solids: &str, checkpoints: &str) -> String {
        format!(
            "(spawn:(0.0,1.0),kill_y:-10.0,chase_start_x:20.0,goal_x:50.0,solids:{solids},checkpoints:{checkpoints})"
        )
    }
    const CW: &str = "[[(0.0,0.0),(10.0,0.0),(10.0,-1.0),(0.0,-1.0)]]";

    #[test]
    fn parses_and_normalises_winding() {
        let l = parse(&src(CW, "[(0.0,1.0)]")).unwrap();
        assert!(signed_area(&l.solids[0]) > 0.0);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(matches!(parse("nope"), Err(LevelError::Parse(_))));
    }

    #[test]
    fn two_point_outline_names_its_index() {
        let r = parse(&src("[[(0.0,0.0),(1.0,0.0)]]", "[(0.0,1.0)]"));
        assert!(matches!(r, Err(LevelError::BadOutline { index: 0, .. })));
    }

    #[test]
    fn bowtie_is_rejected() {
        let r = parse(&src(
            "[[(0.0,0.0),(2.0,2.0),(2.0,0.0),(0.0,2.0)]]",
            "[(0.0,1.0)]",
        ));
        assert!(matches!(r, Err(LevelError::BadOutline { index: 0, .. })));
    }

    #[test]
    fn needs_a_checkpoint() {
        assert!(matches!(
            parse(&src(CW, "[]")),
            Err(LevelError::NoCheckpoint)
        ));
    }

    #[test]
    fn switch_without_gate_is_rejected() {
        let text = "(spawn:(0.0,1.0),kill_y:-10.0,chase_start_x:20.0,goal_x:50.0,\
            checkpoints:[(0.0,1.0)],switches:[(at:(min:(1.0,0.0),max:(2.0,0.5)),opens:0)])";
        assert!(matches!(
            parse(text),
            Err(LevelError::BadSwitch { index: 0 })
        ));
    }

    #[test]
    fn second_outline_error_names_index_one() {
        let solids = "[[(0.0,0.0),(1.0,0.0),(1.0,1.0)],[(0.0,0.0),(1.0,0.0),(2.0,0.0)]]";
        let r = parse(&src(solids, "[(0.0,1.0)]"));
        assert!(matches!(r, Err(LevelError::BadOutline { index: 1, .. })));
    }

    #[test]
    fn errors_are_readable() {
        let e = parse(&src("[[(0.0,0.0),(1.0,0.0)]]", "[(0.0,1.0)]")).unwrap_err();
        assert_eq!(e.to_string(), "solid outline 0: needs at least 3 points");
    }

    #[test]
    fn full_level_parses() {
        let text = "(spawn:(0.0,1.0),kill_y:-10.0,chase_start_x:20.0,goal_x:50.0,\
            solids:[[(0.0,0.0),(10.0,0.0),(10.0,-1.0),(0.0,-1.0)]],\
            loops:[(center:(30.0,3.7),radius:3.0)],nuts:[(1.0,2.0)],checkpoints:[(0.0,1.0)],\
            updrafts:[((min:(2.0,0.0),max:(3.0,8.0)),6.0)],weak_floors:[(min:(4.0,-1.0),max:(5.0,0.0))],\
            barriers:[(min:(6.0,0.0),max:(6.5,2.0))],gates:[(min:(7.0,0.0),max:(7.5,3.0))],\
            switches:[(at:(min:(1.0,0.0),max:(2.0,0.5)),opens:0)])";
        let l = parse(text).unwrap();
        assert_eq!(l.loops[0].radius, 3.0);
        assert_eq!(l.updrafts[0].1, 6.0);
        assert_eq!(l.switches[0].opens, 0);
    }

    #[test]
    fn tutorial_is_complete() {
        let l = parse(include_str!("../../../assets/levels/tutorial.ron")).unwrap();
        assert!(!l.updrafts.is_empty() && !l.switches.is_empty() && !l.gates.is_empty());
        assert!(!l.barriers.is_empty() && !l.loops.is_empty() && !l.weak_floors.is_empty());
        assert!(l.checkpoints.len() >= 2);
        assert!(l.chase_start_x < l.goal_x);
        // No precise puzzle once the dog is running.
        let xs = l
            .switches
            .iter()
            .map(|s| s.at.max.x)
            .chain(l.barriers.iter().map(|b| b.max.x))
            .chain(l.updrafts.iter().map(|(a, _)| a.max.x));
        for x in xs {
            assert!(x < l.chase_start_x, "puzzle at x {x} is inside the chase");
        }
        // A checkpoint waits just before the chase, so a catch restarts the chase, not the puzzles.
        assert!(
            l.checkpoints
                .iter()
                .any(|c| c.x < l.chase_start_x && c.x > l.chase_start_x - 15.0)
        );
    }

    #[test]
    fn playground_parses() {
        parse(include_str!("../../../assets/levels/playground.ron")).unwrap();
    }
}
