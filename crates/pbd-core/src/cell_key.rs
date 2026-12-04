//! A cell's key: its lattice address, packed, so no two cells share one.
//!
//! A fine cell is a vertex of the subdivided icosahedron, addressed as the
//! lattice point `(i, j)` of face `f` at level `L`, with `i + j <= 2^L`
//! (`planet_lattice.rs`). Its saved identity used to be [`old_hash`], a mix of
//! that address into 32 bits. About one finest cell in two hundred shares its
//! hash with another cell elsewhere on the planet, so an edit to one was also
//! an edit to the other (`openspec/changes/exact-cell-keys`).
//!
//! [`key`] packs the address instead, which cannot collide:
//!
//! ```text
//! bit 31    30..26    25..24       23..12   11..0
//!   0       face      level - 8    i        j
//! ```
//!
//! A level-12 world (`intro-cutscene` design 23x: Sequoia and Metropoline)
//! keys its finest cells in the numbers that layout leaves unused: bit 23 is
//! `i`'s bit 11, which no point of levels 8 to 10 sets, so a level field of
//! 0 to 2 with bit 23 set is no level-8 to 10 key. Those three prefixes hold
//! 23 bits each, and a level-12 point is `i * 4097 + j` among them:
//!
//! ```text
//! bit 31    30..26    25..24          23   22..0
//!   0       face      index >> 23     1    index & 0x7f_ffff
//! ```
//!
//! A key of levels 8 to 11 is the same bits it always was.
//!
//! A point on a face's edge lies on two faces, and a corner of the
//! icosahedron on five, so it has more than one address. [`canonical`] picks
//! one: the lowest-numbered face the point lies on. The key is a pure
//! function of the point, whichever face's triangle met it first.
//!
//! The old hash stays the seed the shaders roll clutter and texture from, so
//! the ground looks exactly as it did. Only what an edit is saved and found
//! by changes.

pub mod region;

use crate::topology::{ICOSAHEDRON_FACES, icosahedron, midpoint};
use glam::Vec3;

/// The coarsest level that carries a key: a level-11 world's first fine
/// level.
pub const FIRST_LEVEL: u8 = 8;
/// The finest level a key can carry: a level-12 world's finest. Which
/// level a player edits is the world's (`TerrainConfig::finest_level`).
pub const MAX_LEVEL: u8 = 12;
/// A level-12 point's index, `i * 4097 + j`, runs below this.
const LEVEL_12_STRIDE: u32 = (1 << 12) + 1;
/// Bit 23: `i`'s top bit at levels 8 to 11, set by level 11's corners only.
const LEVEL_12_MARK: u32 = 1 << 23;

/// A lattice point by address. The same point has one address per face it
/// lies on; [`canonical`] picks the one its key is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Address {
    pub face: u8,
    pub level: u8,
    pub i: u32,
    pub j: u32,
}

impl Address {
    /// The lattice's side at this level: `i + j` never exceeds it.
    pub fn side(self) -> u32 {
        1 << self.level
    }

    /// Whether the address names a point of its face.
    pub fn is_valid(self) -> bool {
        (self.face as usize) < ICOSAHEDRON_FACES.len()
            && self.level <= 30
            && self
                .i
                .checked_add(self.j)
                .is_some_and(|sum| sum <= self.side())
    }

    /// The point's weight on each of its face's three corners: how many
    /// lattice steps it is from the opposite side. A corner it does not
    /// lean on at all has weight nought, which is what places it on an edge.
    fn weights(self) -> [u32; 3] {
        [self.side() - self.i - self.j, self.i, self.j]
    }
}

/// `point_id`'s mix of an address, as the LOD records carried it before
/// exact keys. It stays the seed the shaders roll clutter and texture
/// variation from, and the migration reads it to find what an old save's
/// edit meant. It collides: never save by it.
pub fn old_hash(a: Address) -> u32 {
    let mut h = (a.face as u32).wrapping_mul(0x9e37_79b9)
        ^ a.i.wrapping_mul(0x85eb_ca6b)
        ^ a.j.wrapping_mul(0xc2b2_ae35)
        ^ (a.level as u32) << 27;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 12)
}

/// The address a point's key is made from: its own where it lies inside a
/// face, and otherwise the lowest-numbered face that holds every corner it
/// leans on. A point on an edge leans on that edge's two corners, and a
/// corner of the icosahedron on itself.
pub fn canonical(a: Address) -> Address {
    debug_assert!(a.is_valid(), "not a lattice point: {a:?}");
    let corners = ICOSAHEDRON_FACES[a.face as usize];
    let weights = a.weights();
    if weights.iter().all(|&w| w > 0) {
        return a;
    }
    let weight_of = |vertex: usize| {
        corners
            .iter()
            .position(|&c| c == vertex)
            .map_or(0, |k| weights[k])
    };
    let leans: Vec<usize> = (0..3)
        .filter(|&k| weights[k] > 0)
        .map(|k| corners[k])
        .collect();
    let face = ICOSAHEDRON_FACES
        .iter()
        .position(|f| leans.iter().all(|v| f.contains(v)))
        .expect("the point's own face holds its corners");
    let [_, b, c] = ICOSAHEDRON_FACES[face];
    Address {
        face: face as u8,
        level: a.level,
        i: weight_of(b),
        j: weight_of(c),
    }
}

/// Every address of the point `a` names: one, or two on an edge, or five at
/// a corner of the icosahedron. In face order, so the list is the same
/// whichever address it was asked from.
pub fn addresses(a: Address) -> Vec<Address> {
    let corners = ICOSAHEDRON_FACES[a.face as usize];
    let weights = a.weights();
    if weights.iter().all(|&w| w > 0) {
        return vec![a];
    }
    let leaning: Vec<(usize, u32)> = (0..3)
        .filter(|&k| weights[k] > 0)
        .map(|k| (corners[k], weights[k]))
        .collect();
    ICOSAHEDRON_FACES
        .iter()
        .enumerate()
        .filter(|(_, f)| leaning.iter().all(|(v, _)| f.contains(v)))
        .map(|(face, f)| {
            let weight_of = |vertex: usize| {
                leaning
                    .iter()
                    .find(|(v, _)| *v == vertex)
                    .map_or(0, |&(_, w)| w)
            };
            Address {
                face: face as u8,
                level: a.level,
                i: weight_of(f[1]),
                j: weight_of(f[2]),
            }
        })
        .collect()
}

/// The key of the point `a` names: its canonical address, packed. `None` for
/// a level outside the fine levels, which carry no key.
pub fn key(a: Address) -> Option<u32> {
    if !(FIRST_LEVEL..=MAX_LEVEL).contains(&a.level) || !a.is_valid() {
        return None;
    }
    let c = canonical(a);
    if c.level == 12 {
        let index = c.i * LEVEL_12_STRIDE + c.j;
        return Some(
            (c.face as u32) << 26 | (index >> 23) << 24 | LEVEL_12_MARK | index & 0x7f_ffff,
        );
    }
    Some((c.face as u32) << 26 | ((c.level - FIRST_LEVEL) as u32) << 24 | c.i << 12 | c.j)
}

/// The canonical address a key was packed from, or `None` for a number no
/// cell has: bit 31 set, a face past twenty, a point off its face, or an
/// address that is not its point's canonical one.
pub fn unpack(key: u32) -> Option<Address> {
    if key >> 31 != 0 {
        return None;
    }
    let field = (key >> 24) & 0b11;
    let a = if key & LEVEL_12_MARK != 0 && field < 3 {
        let index = field << 23 | key & 0x7f_ffff;
        Address {
            face: (key >> 26) as u8,
            level: 12,
            i: index / LEVEL_12_STRIDE,
            j: index % LEVEL_12_STRIDE,
        }
    } else {
        Address {
            face: (key >> 26) as u8,
            level: field as u8 + FIRST_LEVEL,
            i: (key >> 12) & 0xfff,
            j: key & 0xfff,
        }
    };
    (a.is_valid() && canonical(a) == a).then_some(a)
}

/// Every lattice point of `level` once, by its canonical address, in face
/// order and then `(i, j)` order: the enumeration the collision test, the
/// migration's reverse table and the pair finder share.
pub fn each_point(level: u8, mut visit: impl FnMut(Address)) {
    let n = 1u32 << level;
    for face in 0..ICOSAHEDRON_FACES.len() as u8 {
        for i in 0..=n {
            for j in 0..=n - i {
                let a = Address { face, level, i, j };
                // Interior points are always canonical; only an edge or a
                // corner needs the check that this face is the one it keeps.
                if (i > 0 && j > 0 && i + j < n) || canonical(a) == a {
                    visit(a);
                }
            }
        }
    }
}

/// Where the point `a` names lies: a unit vector in the planet's frame.
///
/// The same construction as `planet_lattice`'s and `dual_sphere`'s: a point
/// of level `L` is the normalised midpoint of the level `L - 1` edge it
/// bisects. This descends from the face's triangle, keeping the child that
/// holds the point, so it costs a few midpoints per level and no table.
pub fn direction(a: Address) -> Vec3 {
    let (vertices, faces) = icosahedron();
    let face = faces[a.face as usize % faces.len()];
    let mut corners = [vertices[face[0]], vertices[face[1]], vertices[face[2]]];
    // The point's weight on each corner, in lattice steps of this triangle.
    let mut w = a.weights();
    let mut side = a.side();
    loop {
        if let Some(k) = (0..3).find(|&k| w[k] == side) {
            return corners[k];
        }
        if side <= 1 {
            return corners[0];
        }
        let half = side / 2;
        let (m01, m12, m20) = (
            midpoint(corners[0], corners[1]),
            midpoint(corners[1], corners[2]),
            midpoint(corners[2], corners[0]),
        );
        if w[0] >= half {
            corners = [corners[0], m01, m20];
            w[0] -= half;
        } else if w[1] >= half {
            corners = [m01, corners[1], m12];
            w[1] -= half;
        } else if w[2] >= half {
            corners = [m20, m12, corners[2]];
            w[2] -= half;
        } else {
            // The middle child, turned over: its corner opposite each side
            // of the parent is that side's midpoint.
            corners = [m12, m20, m01];
            w = [half - w[0], half - w[1], half - w[2]];
        }
        side = half;
    }
}

/// The cell `direction` falls in at `level` (`intro-cutscene` design 42):
/// the lattice point nearest it, found by walking down the same
/// subdivision [`direction`] climbs, into the child triangle that holds it
/// at each level, then taking the nearest of the last triangle's corners.
/// The point a column is generated at, so what is asked of it is what the
/// game draws there.
pub fn nearest(direction: Vec3, level: u8) -> Address {
    let (vertices, faces) = icosahedron();
    let d = direction.normalize_or(Vec3::Y).as_dvec3();
    // how far inside a triangle `d` is: the least of its three side tests,
    // signed so a triangle's inside is positive whichever way it winds (in
    // f64: a finest triangle's sides are a few f32 ulps of its corners)
    let inside = |c: [Vec3; 3]| {
        let c = c.map(|v| v.as_dvec3());
        let wind = c[0].dot(c[1].cross(c[2])).signum();
        (0..3)
            .map(|k| wind * d.dot(c[k].cross(c[(k + 1) % 3])))
            .fold(f64::MAX, f64::min)
    };
    let (face, _) = faces
        .iter()
        .enumerate()
        .map(|(f, t)| (f, inside([vertices[t[0]], vertices[t[1]], vertices[t[2]]])))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("twenty faces");
    let t = faces[face];
    let side = 1u32 << level;
    let mut corners = [vertices[t[0]], vertices[t[1]], vertices[t[2]]];
    // each corner's lattice weights on the face's corners
    let mut w = [[side, 0, 0], [0, side, 0], [0, 0, side]];
    let mid = |a: [u32; 3], b: [u32; 3]| [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
    for _ in 0..level {
        let (m01, m12, m20) = (
            midpoint(corners[0], corners[1]),
            midpoint(corners[1], corners[2]),
            midpoint(corners[2], corners[0]),
        );
        let (w01, w12, w20) = (mid(w[0], w[1]), mid(w[1], w[2]), mid(w[2], w[0]));
        let children = [
            ([corners[0], m01, m20], [w[0], w01, w20]),
            ([m01, corners[1], m12], [w01, w[1], w12]),
            ([m20, m12, corners[2]], [w20, w12, w[2]]),
            ([m12, m20, m01], [w12, w20, w01]),
        ];
        let best = children
            .into_iter()
            .max_by(|a, b| inside(a.0).total_cmp(&inside(b.0)))
            .expect("four children");
        (corners, w) = best;
    }
    // nearest by the gap, not the dot: a finest cell's corners differ in
    // their dot with `d` by less than an f32 corner's own rounding
    let gap = |k: usize| (corners[k].as_dvec3().normalize() - d).length_squared();
    let k = (0..3)
        .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
        .expect("three corners");
    Address {
        face: face as u8,
        level,
        i: w[k][1],
        j: w[k][2],
    }
}

/// Where the cell with this key lies, or `None` for a number no cell has.
pub fn key_direction(key: u32) -> Option<Vec3> {
    unpack(key).map(direction)
}

/// How many points the lattice has at `level`: `10 * 4^level + 2`.
pub fn point_count(level: u8) -> u64 {
    10 * (1u64 << (2 * level as u64)) + 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many values repeat an earlier one: the length less the distinct.
    fn repeats(mut values: Vec<u32>) -> usize {
        values.sort_unstable();
        values.windows(2).filter(|w| w[0] == w[1]).count()
    }

    /// The measurement that found the bug (`exact-cell-keys`, the proposal):
    /// over every interior finest cell, 202,571 repeat another's hash. It is
    /// pinned so the hash this module keeps as the seed is provably the one
    /// the saves were written with.
    #[test]
    fn the_old_hash_collides_as_measured() {
        let level = 11;
        let n = 1u32 << level;
        let mut hashes = Vec::with_capacity(20 * ((n - 1) * (n - 2) / 2) as usize);
        for face in 0..20u8 {
            for i in 1..n {
                for j in 1..n - i {
                    hashes.push(old_hash(Address { face, level, i, j }));
                }
            }
        }
        assert_eq!(hashes.len(), 41_881_620);
        assert_eq!(repeats(hashes), 202_571);
    }

    /// Every finest point, from every one of its addresses, gets one key, and
    /// no other point has it: the distinct keys are exactly the points.
    #[test]
    fn every_finest_key_is_its_own() {
        let level = 11;
        let n = 1u32 << level;
        let mut keys = Vec::with_capacity(point_count(level) as usize + 64_000);
        for face in 0..20u8 {
            for i in 0..=n {
                for j in 0..=n - i {
                    keys.push(key(Address { face, level, i, j }).expect("a fine level"));
                }
            }
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len() as u64, point_count(level));
    }

    #[test]
    fn every_point_is_enumerated_once_and_unpacks_to_itself() {
        for level in FIRST_LEVEL..=MAX_LEVEL {
            let mut count = 0u64;
            let mut last = None;
            each_point(level, |a| {
                count += 1;
                let k = key(a).expect("a fine level");
                assert_eq!(unpack(k), Some(a), "{a:?}");
                assert!(last < Some(k), "keys rise in enumeration order");
                last = Some(k);
            });
            assert_eq!(count, point_count(level), "level {level}");
        }
    }

    /// Both faces of every edge of the icosahedron agree on every point along
    /// it, so a cell on a seam gets one key from anchors on either side.
    #[test]
    fn every_edge_point_gets_one_key_from_either_side() {
        for level in [11, MAX_LEVEL] {
            edge_points_agree(level);
        }
    }

    fn edge_points_agree(level: u8) {
        let n = 1u32 << level;
        let mut edges = 0;
        for (fa, a) in ICOSAHEDRON_FACES.iter().enumerate() {
            for (fb, b) in ICOSAHEDRON_FACES.iter().enumerate().skip(fa + 1) {
                let shared: Vec<usize> = a.iter().copied().filter(|v| b.contains(v)).collect();
                if shared.len() != 2 {
                    continue;
                }
                edges += 1;
                let (u, v) = (shared[0], shared[1]);
                for t in 0..=n {
                    // The point t steps from u toward v, on each face.
                    let on = |face: usize, corners: &[usize; 3]| {
                        let weight = |c: usize| {
                            if c == u {
                                n - t
                            } else if c == v {
                                t
                            } else {
                                0
                            }
                        };
                        Address {
                            face: face as u8,
                            level,
                            i: weight(corners[1]),
                            j: weight(corners[2]),
                        }
                    };
                    let (p, q) = (on(fa, a), on(fb, b));
                    assert_eq!(key(p), key(q), "edge {u}-{v} step {t}");
                    assert_eq!(canonical(p), canonical(q));
                    assert!(addresses(p).contains(&q) && addresses(q).contains(&p));
                }
            }
        }
        assert_eq!(edges, 30);
    }

    #[test]
    fn a_corner_of_the_icosahedron_has_five_addresses_and_one_key() {
        let level = 9;
        let corner = Address {
            face: 0,
            level,
            i: 0,
            j: 0,
        };
        let all = addresses(corner);
        assert_eq!(all.len(), 5);
        let keys: Vec<_> = all.iter().map(|&a| key(a)).collect();
        assert!(keys.windows(2).all(|w| w[0] == w[1]));
    }

    #[test]
    fn numbers_no_cell_has_do_not_unpack() {
        assert_eq!(unpack(1 << 31), None);
        assert_eq!(unpack(20 << 26), None, "no face twenty");
        // i + j past the side at level 8.
        assert_eq!(unpack(200 << 12 | 100), None);
        // Face 1's (0, 0) is vertex 0, which face 0 keeps.
        assert_eq!(unpack(1 << 26), None);
        assert!(unpack(0).is_some(), "face 0's corner is canonical");
    }

    #[test]
    fn only_the_fine_levels_carry_a_key() {
        let a = |level| Address {
            face: 3,
            level,
            i: 1,
            j: 1,
        };
        assert_eq!(key(a(7)), None);
        assert!(key(a(8)).is_some());
        assert!(key(a(11)).is_some());
        assert!(key(a(12)).is_some());
        assert_eq!(key(a(13)), None);
    }

    /// A level-12 world's finest keys (`intro-cutscene` 23x): every point
    /// one key, none shared with another point, none a key of levels 8 to
    /// 11, and none with bit 31, which `NO_KEY` has.
    #[test]
    fn every_level_12_key_is_its_own_and_no_coarser_levels() {
        let mut keys = Vec::with_capacity(point_count(12) as usize);
        each_point(12, |a| {
            let k = key(a).expect("a fine level");
            assert_eq!(k >> 31, 0);
            keys.push(k);
        });
        let total = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), total, "no two level-12 points share a key");
        assert_eq!(keys.len() as u64, point_count(12));
        for level in FIRST_LEVEL..=11 {
            each_point(level, |a| {
                let k = key(a).expect("a fine level");
                assert!(
                    keys.binary_search(&k).is_err(),
                    "{a:?} shares a level-12 key"
                );
            });
        }
    }

    /// A key's direction is the lattice's point: a face's corners are the
    /// icosahedron's, an edge's middle is their midpoint, every edge address
    /// of a point gives the same place, and neighbours are a tile apart.
    #[test]
    fn a_keys_direction_is_its_lattice_point() {
        let (vertices, faces) = icosahedron();
        let n = 1u32 << 11;
        let at = |face: u8, i: u32, j: u32| {
            direction(Address {
                face,
                level: 11,
                i,
                j,
            })
        };
        for (f, face) in faces.iter().enumerate() {
            let f = f as u8;
            assert_eq!(at(f, 0, 0), vertices[face[0]]);
            assert_eq!(at(f, n, 0), vertices[face[1]]);
            assert_eq!(at(f, 0, n), vertices[face[2]]);
            assert_eq!(
                at(f, n / 2, 0),
                midpoint(vertices[face[0]], vertices[face[1]])
            );
            assert_eq!(
                at(f, n / 2, n / 2),
                midpoint(vertices[face[1]], vertices[face[2]])
            );
        }
        // Every address of an edge point lands on the same place.
        let edge = Address {
            face: 0,
            level: 11,
            i: 700,
            j: 0,
        };
        let places: Vec<Vec3> = addresses(edge).into_iter().map(direction).collect();
        assert!(places.len() >= 2);
        assert!(places.iter().all(|p| p.distance(places[0]) < 1e-6));
        // Neighbouring points are about a finest tile apart on the planet.
        let step = at(3, 900, 300).distance(at(3, 901, 300)) * 4800.0;
        assert!((2.0..4.0).contains(&step), "{step} m between neighbours");
        let keyed = key(Address {
            face: 3,
            level: 11,
            i: 900,
            j: 300,
        })
        .unwrap();
        assert_eq!(key_direction(keyed), Some(at(3, 900, 300)));
    }

    /// The cell a direction falls in (design 42) is the lattice point it
    /// came from, a little off it, and never more than a cell's width from
    /// any direction.
    #[test]
    fn nearest_finds_the_cell_a_direction_falls_in() {
        for level in [11u8, 12] {
            let side = 1u32 << level;
            let mut seed = 7u32;
            let mut next = |m: u32| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) % m
            };
            for _ in 0..300 {
                let face = next(20) as u8;
                let i = next(side + 1);
                let j = next(side + 1 - i);
                let a = Address { face, level, i, j };
                let c = direction(a);
                let off = c.any_orthonormal_vector() * (0.2 / side as f32);
                let found = nearest((c + off).normalize(), level);
                assert_eq!(
                    key(canonical(found)),
                    key(canonical(a)),
                    "{a:?} found {found:?}"
                );
                // a direction anywhere is within a cell of its cell's centre
                let e = c.cross(Vec3::Y).normalize_or(Vec3::X);
                let d = (c + e * (0.37 / side as f32)).normalize();
                let near = nearest(d, level);
                let gap = |p: Address| (direction(p).as_dvec3() - d.as_dvec3()).length();
                assert!(gap(near) * f64::from(side) < 0.8, "{near:?} off");
                // and no lattice neighbour on its face is nearer
                for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
                    let (i, j) = (near.i as i64 + di, near.j as i64 + dj);
                    if i < 0 || j < 0 || i + j > i64::from(side) {
                        continue;
                    }
                    let n = Address {
                        i: i as u32,
                        j: j as u32,
                        ..near
                    };
                    assert!(gap(near) <= gap(n) + 1e-9, "{n:?} nearer than {near:?}");
                }
            }
        }
    }
}
