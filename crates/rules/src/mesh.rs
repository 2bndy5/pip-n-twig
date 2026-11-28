//! Extrude 2D collision outlines into 3D meshes.

use bevy_math::Vec2;

/// Depth of extruded level geometry, in metres, centred on `z = 0`.
pub const DEPTH: f32 = 4.0;

/// Engine-free mesh data, ready to copy into a Bevy `Mesh`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl MeshData {
    fn push(&mut self, p: Vec2, z: f32, n: [f32; 3]) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push([p.x, p.y, z]);
        self.normals.push(n);
        i
    }
}

/// Extrude a counter-clockwise outline (as returned by `level::parse`).
///
/// The front face is at `z = +depth/2`, the back face at `-depth/2`, and each side edge
/// gets four vertices of its own so its normal points straight out.
pub fn extrude(outline: &[Vec2], depth: f32) -> MeshData {
    let half = depth / 2.0;
    let mut m = MeshData::default();
    let caps = triangulate(outline);

    let front: Vec<u32> = outline
        .iter()
        .map(|&p| m.push(p, half, [0.0, 0.0, 1.0]))
        .collect();
    let back: Vec<u32> = outline
        .iter()
        .map(|&p| m.push(p, -half, [0.0, 0.0, -1.0]))
        .collect();
    for [a, b, c] in &caps {
        m.indices.extend([front[*a], front[*b], front[*c]]);
        m.indices.extend([back[*a], back[*c], back[*b]]);
    }

    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let d = b - a;
        if d == Vec2::ZERO {
            continue;
        }
        let out = Vec2::new(d.y, -d.x).normalize();
        let normal = [out.x, out.y, 0.0];
        let af = m.push(a, half, normal);
        let bf = m.push(b, half, normal);
        let bb = m.push(b, -half, normal);
        let ab = m.push(a, -half, normal);
        m.indices.extend([af, ab, bb, af, bb, bf]);
    }
    m
}

/// Ear-clip a counter-clockwise simple polygon into counter-clockwise triangles.
fn triangulate(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut tris = Vec::with_capacity(outline.len().saturating_sub(2));
    let turn =
        |a: usize, b: usize, c: usize| (outline[b] - outline[a]).perp_dot(outline[c] - outline[a]);

    while left.len() > 3 {
        let k = left.len();
        let ear = (0..k).find(|&i| {
            let (a, b, c) = (left[(i + k - 1) % k], left[i], left[(i + 1) % k]);
            turn(a, b, c) > 0.0
                && left
                    .iter()
                    .filter(|&&p| p != a && p != b && p != c)
                    .all(|&p| !in_triangle(outline[p], outline[a], outline[b], outline[c]))
        });
        match ear {
            Some(i) => {
                tris.push([left[(i + k - 1) % k], left[i], left[(i + 1) % k]]);
                left.remove(i);
            }
            // Only straight (or doubled-back) vertices remain as candidates: drop one without a sliver.
            None => match (0..k)
                .find(|&i| turn(left[(i + k - 1) % k], left[i], left[(i + 1) % k]) <= 0.0)
            {
                Some(i) => {
                    left.remove(i);
                }
                None => break,
            },
        }
    }
    if left.len() == 3 && turn(left[0], left[1], left[2]) > 0.0 {
        tris.push([left[0], left[1], left[2]]);
    }
    tris
}

/// Whether `p` lies inside or on the edge of triangle `abc` (counter-clockwise).
fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    (b - a).perp_dot(p - a) >= 0.0
        && (c - b).perp_dot(p - b) >= 0.0
        && (a - c).perp_dot(p - c) >= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_math::Vec3;

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    fn tris(m: &MeshData) -> impl Iterator<Item = [usize; 3]> + '_ {
        m.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[a, b, c]| [a as usize, b as usize, c as usize])
    }

    fn front_area(m: &MeshData) -> f32 {
        tris(m)
            .filter(|t| m.normals[t[0]] == [0.0, 0.0, 1.0])
            .map(|[a, b, c]| {
                let (a, b, c) = (
                    Vec3::from(m.positions[a]),
                    Vec3::from(m.positions[b]),
                    Vec3::from(m.positions[c]),
                );
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    fn faces_normals(m: &MeshData) -> bool {
        tris(m).all(|[a, b, c]| {
            let (pa, pb, pc) = (
                Vec3::from(m.positions[a]),
                Vec3::from(m.positions[b]),
                Vec3::from(m.positions[c]),
            );
            (pb - pa).cross(pc - pa).dot(Vec3::from(m.normals[a])) > 0.0
        })
    }

    const SQUARE: [Vec2; 4] = [
        Vec2::new(0., 0.),
        Vec2::new(1., 0.),
        Vec2::new(1., 1.),
        Vec2::new(0., 1.),
    ];
    const ELL: [Vec2; 6] = [
        Vec2::new(0., 0.),
        Vec2::new(2., 0.),
        Vec2::new(2., 1.),
        Vec2::new(1., 1.),
        Vec2::new(1., 2.),
        Vec2::new(0., 2.),
    ];

    #[test]
    fn square_counts() {
        let m = extrude(&SQUARE, 4.0);
        assert_eq!((m.positions.len(), m.indices.len()), (24, 36));
        assert_eq!(m.normals.len(), m.positions.len());
    }

    #[test]
    fn concave_front_face_covers_exact_area() {
        let m = extrude(&ELL, 4.0);
        assert!((front_area(&m) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn every_triangle_faces_its_normal() {
        // A comb: several reflex vertices, so ear clipping has to skip non-ears.
        let comb = [
            v(0., 0.),
            v(5., 0.),
            v(5., 3.),
            v(4., 3.),
            v(4., 1.),
            v(3., 1.),
            v(3., 3.),
            v(2., 3.),
            v(2., 1.),
            v(1., 1.),
            v(1., 3.),
            v(0., 3.),
        ];
        for outline in [&SQUARE[..], &ELL[..], &comb[..]] {
            assert!(faces_normals(&extrude(outline, DEPTH)));
        }
        assert!((front_area(&extrude(&comb, DEPTH)) - 11.0).abs() < 1e-5);
    }

    #[test]
    fn faces_sit_at_half_depth() {
        let m = extrude(&SQUARE, 4.0);
        assert!(m.positions.iter().all(|p| p[2] == 2.0 || p[2] == -2.0));
    }

    #[test]
    fn collinear_points_make_no_slivers() {
        let m = extrude(
            &[v(0., 0.), v(1., 0.), v(2., 0.), v(2., 1.), v(0., 1.)],
            4.0,
        );
        assert!(faces_normals(&m));
        assert!((front_area(&m) - 2.0).abs() < 1e-5);
    }
}
