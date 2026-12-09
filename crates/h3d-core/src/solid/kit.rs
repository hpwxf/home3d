//! Doors and windows built from a kit (journal/D-new-asset-library): the parts of one export, each node's role the
//! prefix of its name, assembled for an opening's outline, its count of leaves, sliding or swinging, its hinges and the
//! face it opens to. Derived, as walls are (journal/D-003).
//!
//! Kits are boxes: a part's normals are carried by the mirrors only, not by the stretches. A detailed kit's rounded
//! edges (journal/D-new-asset-library, R1) are a few millimetres wide: their normals tilt a little when a part is
//! stretched, which shading does not show.

use glam::{DVec2, DVec3};

use crate::library::KitSizes;
use crate::model::{Filling, HingeEnd, Opening, WallFace};

use super::glb::Piece;

/// What a kit's part is, from its node's role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// The fixed frame (`jamb`, `head`, `sill`): stretched onto the outline, its width and the sill's height kept.
    Frame,
    /// A sliding window's or door's tracks (`rail`): stretched as the frame, drawn only when its leaves slide.
    Rail,
    /// A leaf or a sash, and its glass (`leaf`, `sash`, `glass`): one per leaf, stretched, its profile kept.
    Leaf,
    /// A handle: one per leaf, at its size, on the leaf's latch side.
    Handle,
}

/// The group of a node named `name`: its role is the name's prefix before its first `_` or `.`. `None` for a role
/// not known, left out.
fn group(name: Option<&str>) -> Option<Group> {
    let role = name?.split(['_', '.']).next()?;
    match role {
        "jamb" | "head" | "sill" => Some(Group::Frame),
        "rail" => Some(Group::Rail),
        "leaf" | "sash" | "glass" => Some(Group::Leaf),
        "handle" => Some(Group::Handle),
        _ => None,
    }
}

/// A stretch along one axis that keeps a band at each end: the kit's `[from.0, from.1]` onto `[to.0, to.1]`, the
/// first `low` and the last `high` metres moved, not scaled, what lies between scaled to fill the rest. Onto a span
/// narrower than both bands, the bands shrink in proportion, so that nothing crosses.
#[derive(Debug, Clone, Copy)]
struct Slice {
    from: (f64, f64),
    to: (f64, f64),
    low: f64,
    high: f64,
}

impl Slice {
    fn at(self, v: f64) -> f64 {
        let (k0, k1) = self.from;
        let (t0, t1) = self.to;
        let bands = self.low + self.high;
        let shrink = if bands > t1 - t0 && bands > 0.0 {
            ((t1 - t0) / bands).max(0.0)
        } else {
            1.0
        };
        let (low, high) = (self.low * shrink, self.high * shrink);
        if v <= k0 + self.low {
            t0 + (v - k0) * shrink
        } else if v >= k1 - self.high {
            t1 - (k1 - v) * shrink
        } else {
            let inner = k1 - k0 - self.low - self.high;
            let target = (t1 - t0 - low - high).max(0.0);
            let scale = if inner > 0.0 { target / inner } else { 1.0 };
            t0 + low + (v - k0 - self.low) * scale
        }
    }
}

/// The bounds of the parts of `kit` in `groups`.
fn bounds(kit: &[(Group, &Piece)], groups: &[Group]) -> Option<(DVec3, DVec3)> {
    kit.iter()
        .filter(|(group, _)| groups.contains(group))
        .flat_map(|(_, piece)| &piece.mesh.positions)
        .fold(None, |bounds, p| {
            Some(bounds.map_or((*p, *p), |(low, high): (DVec3, DVec3)| {
                (low.min(*p), high.max(*p))
            }))
        })
}

/// What the assembly gives: pieces in the opening's frame, mirrored across the wall when it opens to its right
/// face.
struct Built {
    /// `-1` when the kit, modelled opening to its `+y` face, is mirrored across the wall.
    side: f64,
    pieces: Vec<Piece>,
}

impl Built {
    /// `piece` carried by `place`, mirrored along the wall when `mirrored`, its normals and winding following.
    fn add(&mut self, piece: &Piece, place: &dyn Fn(DVec3) -> DVec3, mirrored: bool) {
        let mut piece = piece.clone();
        for p in &mut piece.mesh.positions {
            let q = place(*p);
            *p = DVec3::new(q.x, q.y * self.side, q.z);
        }
        let flip = if mirrored { -1.0 } else { 1.0 };
        for n in &mut piece.mesh.normals {
            *n = DVec3::new(n.x * flip, n.y * self.side, n.z);
        }
        // One mirror turns the triangles inside out; two put them back.
        if flip * self.side < 0.0 {
            piece.mesh.indices = super::mesh::reversed(&piece.mesh.indices);
        }
        self.pieces.push(piece);
    }
}

/// One leaf's place: from `start` to `end` along the wall, its depth across it from `back` to `front` (a sliding
/// sash's track within the frame's depth; the kit's own for a swinging one), hung from its far end (its handle near
/// `start`) when `hinged_at_end`.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: f64,
    end: f64,
    back: f64,
    front: f64,
    hinged_at_end: bool,
}

/// Where each of `filling`'s leaves lies within `[start, end]`: side by side when they swing; when they slide,
/// overlapping by `overlap`, each on its own track, the `depth` (the frame's) shared between them. `own` is a leaf's
/// depth in the kit.
fn spans(
    filling: &Filling,
    (start, end): (f64, f64),
    overlap: f64,
    depth: (f64, f64),
    own: (f64, f64),
) -> Vec<Span> {
    let count = filling.leaves.clamp(1, crate::model::MAX_LEAVES);
    let leaves = f64::from(count);
    let span = end - start;
    let track = (depth.1 - depth.0) / leaves;
    (0..count)
        .map(|i| {
            let index = f64::from(i);
            let (first, last, back, front) = if filling.sliding && count > 1 {
                let width = (span + (leaves - 1.0) * overlap) / leaves;
                let first = start + index * (width - overlap);
                let back = depth.0 + index * track;
                (first, first + width, back, back + track)
            } else {
                let width = span / leaves;
                (
                    start + index * width,
                    start + (index + 1.0) * width,
                    own.0,
                    own.1,
                )
            };
            // The second of two swinging leaves hangs from its far end (they meet in the middle); of three, the last,
            // and the middle one as the leaf says; a single leaf as it says. Sliding sashes keep their handle on
            // their outer edge, away from the overlap: the first half's at its start.
            let hinged_at_end = if filling.sliding && count > 1 {
                2 * i + 1 < count
            } else {
                match count {
                    1 => filling.leaf.hinges == HingeEnd::End,
                    2 => i == 1,
                    _ => i == 2 || (i == 1 && filling.leaf.hinges == HingeEnd::End),
                }
            };
            Span {
                start: first,
                end: last,
                back,
                front,
                hinged_at_end,
            }
        })
        .collect()
}

/// The kit's parts assembled for `opening`, in its frame: `x` along the wall from its position, `y` towards the wall's
/// left face, `z` up from the level's floor. The kit is modelled hinged at its `-x` end (`Start`), opening to its `+y`
/// face (`Left`), its frame filling the outline's bounds. Empty for an opening without an outline or a kit without a
/// frame.
pub(super) fn assemble(kit: &[Piece], sizes: KitSizes, opening: &Opening) -> Vec<Piece> {
    let Some(outline) = opening.outline.bounds() else {
        return Vec::new();
    };
    let parts: Vec<(Group, &Piece)> = kit
        .iter()
        .filter_map(|piece| Some((group(piece.node.as_deref())?, piece)))
        .collect();
    let Some(frame_bounds) = bounds(&parts, &[Group::Frame]) else {
        return Vec::new();
    };
    let filling = &opening.filling;
    let (along, up) = frame_slices(
        frame_bounds,
        outline,
        sizes.frame.in_metres(),
        sill_height(&parts, frame_bounds.0.z),
    );
    let mut built = Built {
        side: if filling.leaf.opens == WallFace::Right {
            -1.0
        } else {
            1.0
        },
        pieces: Vec::new(),
    };
    for (group, piece) in &parts {
        if *group == Group::Frame || (*group == Group::Rail && filling.sliding) {
            built.add(
                piece,
                &|p| DVec3::new(along.at(p.x), p.y, up.at(p.z)),
                false,
            );
        }
    }
    let Some(leaf) = bounds(&parts, &[Group::Leaf]) else {
        return built.pieces;
    };
    let profile = sizes.profile.in_metres();
    // Sliding leaves overlap by a sash's profile; plain leaves, which have none, by the frame's width.
    let overlap = if profile > 0.0 {
        profile
    } else {
        sizes.frame.in_metres()
    };
    let spans = spans(
        filling,
        (along.at(leaf.0.x), along.at(leaf.1.x)),
        overlap,
        (frame_bounds.0.y, frame_bounds.1.y),
        (leaf.0.y, leaf.1.y),
    );
    // A sash's handle stays at its middle's height, as the kit has it; a door's at its height above the leaf's foot.
    let sashes = parts.iter().any(|(_, piece)| {
        piece
            .node
            .as_deref()
            .is_some_and(|name| name.starts_with("sash"))
    });
    for span in &spans {
        leaf_parts(
            &mut built,
            &parts,
            span,
            (leaf, (up.at(leaf.0.z), up.at(leaf.1.z))),
            profile,
            sashes,
        );
    }
    built.pieces
}

/// One leaf's parts, its kit's bounds `leaf.0` and its height in the opening `leaf.1`, placed on `span`.
fn leaf_parts(
    built: &mut Built,
    parts: &[(Group, &Piece)],
    span: &Span,
    ((low, high), (bottom, top)): ((DVec3, DVec3), (f64, f64)),
    profile: f64,
    sashes: bool,
) {
    let across = Slice {
        from: (low.x, high.x),
        to: (span.start, span.end),
        low: profile,
        high: profile,
    };
    let height = Slice {
        from: (low.z, high.z),
        to: (bottom, top),
        low: profile,
        high: profile,
    };
    // The kit's leaf depth onto the span's, scaled; a handle moved with the leaf's middle, at its size.
    let depth = high.y - low.y;
    let scale = if depth > 0.0 {
        (span.front - span.back) / depth
    } else {
        1.0
    };
    let deep = |y: f64| span.back + (y - low.y) * scale;
    let middle = f64::midpoint(span.back, span.front) - f64::midpoint(low.y, high.y);
    let mirror = |x: f64| {
        if span.hinged_at_end {
            span.start + span.end - x
        } else {
            x
        }
    };
    let handle_z = |z: f64| {
        if sashes {
            f64::midpoint(bottom, top) + (z - f64::midpoint(low.z, high.z))
        } else {
            (bottom + (z - low.z)).min(top)
        }
    };
    for (group, piece) in parts {
        match group {
            Group::Leaf => built.add(
                piece,
                &|p| DVec3::new(mirror(across.at(p.x)), deep(p.y), height.at(p.z)),
                span.hinged_at_end,
            ),
            // At its size, as far from the leaf's latch edge as in the kit.
            Group::Handle => built.add(
                piece,
                &|p| {
                    DVec3::new(
                        mirror(span.end + (p.x - high.x)),
                        p.y + middle,
                        handle_z(p.z),
                    )
                },
                span.hinged_at_end,
            ),
            Group::Frame | Group::Rail => {}
        }
    }
}

/// How the frame's bounds, the kit's `frame` corners, stretch onto the outline's `bounds` (`x` along the wall, `y` up):
/// along the wall keeping the jambs' width `frame`, up keeping the sill's height `sill` and the head's `frame`.
fn frame_slices(
    (low, high): (DVec3, DVec3),
    (min, max): (DVec2, DVec2),
    frame: f64,
    sill: f64,
) -> (Slice, Slice) {
    (
        Slice {
            from: (low.x, high.x),
            to: (min.x, max.x),
            low: frame,
            high: frame,
        },
        Slice {
            from: (low.z, high.z),
            to: (min.y, max.y),
            low: sill,
            high: frame,
        },
    )
}

/// How high a kit's sill stands above the frame's bottom, kept when the frame stretches; none without one.
fn sill_height(parts: &[(Group, &Piece)], bottom: f64) -> f64 {
    parts
        .iter()
        .filter(|(group, piece)| {
            *group == Group::Frame
                && piece
                    .node
                    .as_deref()
                    .is_some_and(|name| name.starts_with("sill"))
        })
        .flat_map(|(_, piece)| &piece.mesh.positions)
        .map(|p| p.z - bottom)
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::{DVec2, DVec3};

    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::library::Library;
    use crate::model::{
        Colour, FillingKind, HingeEnd, Leaf, Level, Opening, Wall, WallFace, WallMaterials,
    };
    use crate::solid::{self, Part};
    use crate::testing::boxes_glb;
    use crate::units::Length;

    const FRAME: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    const LEAF: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const HANDLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    const GLASS: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
    const RAIL: [f32; 4] = [1.0, 1.0, 0.0, 1.0];

    /// The kits a library embeds, drawn by hand: a door 1 m by 2.1 m, its frame 6 cm, a plain leaf, a handle at its
    /// `+x` end (its hinges at `-x`, the kit's `Start`); a window 1 m by 1.2 m, a sill 5 cm high, one sash of a 5 cm
    /// profile, its glass, its handle.
    fn kits() -> Library {
        let door = boxes_glb(
            r#"{"home3d":{"kind":"kit","label":"Door","frame":0.06,"profile":0}}"#,
            &[
                ("jamb_left", [-0.5, -0.05, 0.0], [-0.44, 0.05, 2.1], FRAME),
                ("jamb_right", [0.44, -0.05, 0.0], [0.5, 0.05, 2.1], FRAME),
                ("head", [-0.44, -0.05, 2.04], [0.44, 0.05, 2.1], FRAME),
                ("leaf", [-0.435, -0.02, 0.005], [0.435, 0.02, 2.035], LEAF),
                ("handle_lever", [0.3, -0.06, 1.0], [0.4, 0.06, 1.05], HANDLE),
            ],
        );
        let window = boxes_glb(
            r#"{"home3d":{"kind":"kit","label":"Window","frame":0.06,"profile":0.05}}"#,
            &[
                ("jamb_left", [-0.5, -0.05, 0.0], [-0.44, 0.05, 1.2], FRAME),
                ("jamb_right", [0.44, -0.05, 0.0], [0.5, 0.05, 1.2], FRAME),
                ("head", [-0.44, -0.05, 1.14], [0.44, 0.05, 1.2], FRAME),
                ("sill", [-0.44, -0.05, 0.0], [0.44, 0.05, 0.05], FRAME),
                ("sash", [-0.44, -0.03, 0.05], [0.44, 0.03, 1.14], LEAF),
                ("glass", [-0.39, -0.005, 0.1], [0.39, 0.005, 1.09], GLASS),
                ("handle", [0.36, 0.03, 0.55], [0.39, 0.06, 0.65], HANDLE),
                (
                    "rail_bottom",
                    [-0.44, -0.04, 0.05],
                    [0.44, 0.04, 0.06],
                    RAIL,
                ),
            ],
        );
        Library::read([
            ("openings/door-kit.glb".to_owned(), door),
            ("openings/window-kit.glb".to_owned(), window),
        ])
        .0
    }

    /// The parts of an opening of `kind` with no mesh, from 1 m along a wall running along `x`, its outline `width`
    /// by `height` from `sill`, its leaves set by `set`.
    fn built(
        kind: FillingKind,
        (width, sill, height): (f64, f64, f64),
        set: impl Fn(&mut crate::model::Filling),
    ) -> Vec<Part> {
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(5.0, 0.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
        };
        let mut opening = Opening::new(Id::from_u128(2), &wall, kind, Length::metres(2.0));
        opening.position = Length::metres(1.0);
        opening.outline = Polygon::rectangle(DVec2::new(0.0, sill), DVec2::new(width, height));
        set(&mut opening.filling);
        let level = Level {
            walls: vec![wall],
            openings: vec![opening],
            ..Level::default()
        };
        solid::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &kits())
            .of(Id::from_u128(2))
            .cloned()
            .collect()
    }

    /// The bounds of the parts coloured `colour`, each.
    fn of(parts: &[Part], colour: [f32; 4]) -> Vec<(DVec3, DVec3)> {
        let colour = Colour::linear(colour);
        parts
            .iter()
            .filter(|part| part.colour == Some(colour))
            .map(|part| part.mesh.bounds().expect("triangles"))
            .collect()
    }

    /// The bounds of every part.
    fn all(parts: &[Part]) -> (DVec3, DVec3) {
        parts
            .iter()
            .filter_map(|part| part.mesh.bounds())
            .fold((DVec3::MAX, DVec3::MIN), |(low, high), (l, h)| {
                (low.min(l), high.max(h))
            })
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_door_is_built_for_its_outline() {
        let parts = built(FillingKind::Door, (1.2, 0.0, 2.3), |_| {});
        assert!(
            !parts.is_empty(),
            "a door with no mesh is built from its kit"
        );
        let (low, high) = all(&parts);
        assert!(near(low.x, 1.0) && near(high.x, 2.2), "{low} {high}");
        assert!(near(low.z, 0.0) && near(high.z, 2.3), "{low} {high}");
        // The frame keeps its width: the leaf fills what lies inside it.
        let [(leaf_low, leaf_high)] = of(&parts, LEAF)[..] else {
            panic!("one leaf");
        };
        assert!(leaf_low.x > 1.06 - 1e-9 && leaf_high.x < 2.14 + 1e-9);
        assert!(leaf_high.x - leaf_low.x > 1.05);
        assert!(leaf_high.z < 2.24 + 1e-9 && leaf_high.z > 2.2);
        // The handle keeps its size.
        let [(handle_low, handle_high)] = of(&parts, HANDLE)[..] else {
            panic!("one handle");
        };
        assert!(near(handle_high.x - handle_low.x, 0.1));
        assert!(parts.iter().all(|part| part.mesh.normals_agree()));
    }

    #[test]
    fn two_leaves_split_the_width() {
        let parts = built(FillingKind::Door, (1.6, 0.0, 2.1), |filling| {
            filling.leaves = 2;
        });
        let mut leaves = of(&parts, LEAF);
        leaves.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let [(a_low, a_high), (b_low, b_high)] = leaves[..] else {
            panic!("two leaves: {leaves:?}");
        };
        assert!(near(a_high.x - a_low.x, b_high.x - b_low.x), "as wide");
        assert!(a_high.x <= b_low.x + 1e-9, "side by side");
        assert!(
            near(f64::midpoint(a_high.x, b_low.x), 1.8),
            "meeting in the middle"
        );
        // Each its handle, where they meet.
        let handles = of(&parts, HANDLE);
        assert_eq!(handles.len(), 2);
        assert!(
            handles
                .iter()
                .all(|(low, high)| (f64::midpoint(low.x, high.x) - 1.8).abs() < 0.2)
        );
    }

    #[test]
    fn a_sliding_window_s_sashes_overlap_on_their_rails() {
        let parts = built(FillingKind::Window, (1.6, 0.9, 1.2), |filling| {
            filling.leaves = 2;
            filling.sliding = true;
        });
        let mut sashes = of(&parts, LEAF);
        sashes.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let [(a_low, a_high), (b_low, b_high)] = sashes[..] else {
            panic!("two sashes: {sashes:?}");
        };
        assert!(near(a_high.x - b_low.x, 0.05), "overlapping by a profile");
        assert!(
            a_high.y <= b_low.y + 1e-9 || b_high.y <= a_low.y + 1e-9,
            "on two tracks"
        );
        assert!(
            [a_low.y, b_low.y].iter().all(|y| *y > -0.05 - 1e-9)
                && [a_high.y, b_high.y].iter().all(|y| *y < 0.05 + 1e-9),
            "within the frame's depth"
        );
        assert_eq!(of(&parts, GLASS).len(), 2);
        assert_eq!(of(&parts, RAIL).len(), 1, "its rail");
        // Each handle on its sash's outer edge, away from the overlap.
        let mut handles = of(&parts, HANDLE);
        handles.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        assert!(handles[0].1.x < a_low.x + 0.1, "the first's at its start");
        assert!(handles[1].0.x > b_high.x - 0.1, "the second's at its end");
        // Swinging, no rail.
        let swinging = built(FillingKind::Window, (1.6, 0.9, 1.2), |filling| {
            filling.leaves = 2;
        });
        assert_eq!(of(&swinging, RAIL), Vec::new());
        let (low, high) = all(&parts);
        assert!(
            near(low.z, 0.9) && near(high.z, 2.1),
            "on its sill: {low} {high}"
        );
    }

    #[test]
    fn flipping_hinges_moves_the_handle() {
        let handle_x = |hinges| {
            let parts = built(FillingKind::Door, (1.0, 0.0, 2.1), |filling| {
                filling.leaf = Leaf {
                    hinges,
                    opens: WallFace::Left,
                };
            });
            let [(low, high)] = of(&parts, HANDLE)[..] else {
                panic!("one handle");
            };
            f64::midpoint(low.x, high.x)
        };
        // Hinged at the wall's start, the handle at the far end; hinged at the end, near the start.
        assert!(handle_x(HingeEnd::Start) > 1.7);
        assert!(handle_x(HingeEnd::End) < 1.3);
    }

    #[test]
    fn mirrored_parts_face_outwards() {
        for (hinges, opens) in [
            (HingeEnd::End, WallFace::Left),
            (HingeEnd::Start, WallFace::Right),
            (HingeEnd::End, WallFace::Right),
        ] {
            let parts = built(FillingKind::Door, (1.0, 0.0, 2.1), |filling| {
                filling.leaf = Leaf { hinges, opens };
            });
            for part in &parts {
                assert!(part.mesh.normals_agree(), "{hinges:?} {opens:?}");
                assert!(part.mesh.volume() > 0.0, "{hinges:?} {opens:?}: faces in");
            }
        }
    }

    #[test]
    fn a_window_s_handle_stays_at_its_sash_s_middle() {
        // A French window 2.15 m tall: the handle near its middle, not 0.5 m above its sill.
        let parts = built(FillingKind::Window, (1.0, 0.0, 2.15), |_| {});
        let [(low, high)] = of(&parts, HANDLE)[..] else {
            panic!("one handle");
        };
        assert!(
            (f64::midpoint(low.z, high.z) - 1.1).abs() < 0.1,
            "{low} {high}"
        );
        assert!(near(high.z - low.z, 0.1), "at its size");
    }

    #[test]
    fn a_narrow_opening_keeps_every_part_within_it() {
        // The frame and the leaf, squeezed; the handle keeps its size.
        let parts: Vec<Part> = built(FillingKind::Door, (0.08, 0.0, 2.1), |_| {})
            .into_iter()
            .filter(|part| part.colour != Some(Colour::linear(HANDLE)))
            .collect();
        let (low, high) = all(&parts);
        assert!(low.x > 1.0 - 1e-9 && high.x < 1.08 + 1e-9, "{low} {high}");
    }

    #[test]
    fn the_face_it_opens_to_mirrors_it_across_the_wall() {
        let handle_y = |opens| {
            let parts = built(FillingKind::Window, (1.0, 0.9, 1.2), |filling| {
                filling.leaf = Leaf {
                    hinges: HingeEnd::Start,
                    opens,
                };
            });
            let [(low, high)] = of(&parts, HANDLE)[..] else {
                panic!("one handle");
            };
            assert!(
                parts
                    .iter()
                    .all(|part| part.mesh.normals_agree() && part.mesh.volume() > 0.0)
            );
            f64::midpoint(low.y, high.y)
        };
        assert!(near(handle_y(WallFace::Left), -handle_y(WallFace::Right)));
        assert!(handle_y(WallFace::Left).abs() > 0.01);
    }
}
