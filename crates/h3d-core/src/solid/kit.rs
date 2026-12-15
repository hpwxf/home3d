//! Doors and windows built from a kit (journal/D-011): the parts of one export, each node's role the
//! prefix of its name, assembled for an opening's outline, its count of leaves, sliding or swinging, its hinges and the
//! face it opens to; a sectional door's leaf as sections stacked to its height; a window on a roof's slope to its size
//! (journal/D-011, R2). Derived, as walls are (journal/D-003).
//!
//! Kits are boxes: a part's normals are carried by the mirrors only, not by the stretches. A detailed kit's rounded
//! edges (journal/D-011, R1) are a few millimetres wide: their normals tilt a little when a part is
//! stretched, which shading does not show.

use glam::{DVec2, DVec3};

use crate::library::KitSizes;
use crate::model::{Filling, HingeEnd, LeafKind, Opening, WallFace};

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
    /// A handle: one per leaf, at its size, on the leaf's latch side; a sectional door's, at its size in the leaf's
    /// middle.
    Handle,
    /// A sectional door's section (`section`): one modelled at the leaf's foot, repeated up to its head.
    Section,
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
        "section" => Some(Group::Section),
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
/// face (`Left`), its frame filling the outline's bounds; a sectional leaf is built from its kit's sections
/// ([`sectional`]), on the wall's face `half` metres from its axis. Empty for an opening without an outline or a kit
/// without a frame.
pub(super) fn assemble(kit: &[Piece], sizes: KitSizes, opening: &Opening, half: f64) -> Vec<Piece> {
    let Some(outline) = opening.outline.bounds() else {
        return Vec::new();
    };
    match opening.filling.leaf_kind {
        LeafKind::Rigid => assemble_in(kit, sizes, outline, &opening.filling),
        LeafKind::Sectional => sectional(kit, sizes, outline, opening.filling.leaf.opens, half),
    }
}

/// The kit's parts that have a role, each with its group.
fn roles(kit: &[Piece]) -> Vec<(Group, &Piece)> {
    kit.iter()
        .filter_map(|piece| Some((group(piece.node.as_deref())?, piece)))
        .collect()
}

/// The frame's parts, and the rails when `rails`, stretched onto `outline` (`x` along, `y` up), mirrored across the
/// wall when it opens to its right face; with the stretches, to place the rest; `None` for a kit without a frame.
fn framed(
    parts: &[(Group, &Piece)],
    sizes: KitSizes,
    outline: (DVec2, DVec2),
    opens: WallFace,
    rails: bool,
) -> Option<(Built, Slice, Slice)> {
    let frame_bounds = bounds(parts, &[Group::Frame])?;
    let (along, up) = frame_slices(
        frame_bounds,
        outline,
        sizes.frame.in_metres(),
        sill_height(parts, frame_bounds.0.z),
    );
    let mut built = Built {
        side: if opens == WallFace::Right { -1.0 } else { 1.0 },
        pieces: Vec::new(),
    };
    for (group, piece) in parts {
        if *group == Group::Frame || (*group == Group::Rail && rails) {
            built.add(
                piece,
                &|p| DVec3::new(along.at(p.x), p.y, up.at(p.z)),
                false,
            );
        }
    }
    Some((built, along, up))
}

/// The kit's parts assembled for rigid leaves, `filling`'s, within `outline` (`x` along, `y` up).
fn assemble_in(
    kit: &[Piece],
    sizes: KitSizes,
    outline: (DVec2, DVec2),
    filling: &Filling,
) -> Vec<Piece> {
    let parts = roles(kit);
    // Fixed glazing (journal/D-005, R26): one sash across the opening, which no handle opens, on no rail.
    let fixed = filling.fixed();
    let Some((mut built, along, up)) = framed(
        &parts,
        sizes,
        outline,
        filling.leaf.opens,
        filling.sliding && !fixed,
    ) else {
        return Vec::new();
    };
    let (Some(leaf), Some(frame_bounds)) = (
        bounds(&parts, &[Group::Leaf]),
        bounds(&parts, &[Group::Frame]),
    ) else {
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
            (sashes, !fixed),
        );
    }
    built.pieces
}

/// One leaf's parts, its kit's bounds `leaf.0` and its height in the opening `leaf.1`, placed on `span`; its handle
/// only when `handled`, a sash's at its middle's height when `sashes`.
fn leaf_parts(
    built: &mut Built,
    parts: &[(Group, &Piece)],
    span: &Span,
    ((low, high), (bottom, top)): ((DVec3, DVec3), (f64, f64)),
    profile: f64,
    (sashes, handled): (bool, bool),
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
            Group::Handle if handled => built.add(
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
            Group::Handle | Group::Frame | Group::Rail | Group::Section => {}
        }
    }
}

/// A sectional door's kit assembled for `outline` (`x` along, `y` up), running up to the face `opens`: its frame
/// stretched as a door's; its leaf, from the kit's section's foot to under the head, across the section's width
/// stretched, cut into the count of sections nearest to the kit's section's height, each the section's parts scaled
/// onto it; its handles at their size, at their height above the leaf's foot, as far from its middle as in the kit.
/// The leaf lies behind the wall's face it runs up to, `half` metres from the wall's axis, its outer face (the
/// kit's `-y`) on it, as the plan draws it (journal/D-007, R10): so it runs up past the lintel. Leaves,
/// sliding and hinges are not read (journal/D-005, R16). Empty for a kit without a frame or a section.
fn sectional(
    kit: &[Piece],
    sizes: KitSizes,
    outline: (DVec2, DVec2),
    opens: WallFace,
    half: f64,
) -> Vec<Piece> {
    let parts = roles(kit);
    let Some((mut built, along, up)) = framed(&parts, sizes, outline, opens, false) else {
        return Vec::new();
    };
    let (Some((frame_low, frame_high)), Some((low, high))) = (
        bounds(&parts, &[Group::Frame]),
        bounds(&parts, &[Group::Section]),
    ) else {
        return built.pieces;
    };
    let pitch = high.z - low.z;
    // The leaf and its grips moved across the wall from the kit's place onto the face.
    let onto_face = half - low.y;
    // The leaf: from the section's foot to under the head, its frame's width kept.
    let foot = up.at(low.z);
    let top = up.at(frame_high.z) - sizes.frame.in_metres().min(frame_high.z - frame_low.z);
    let across = Slice {
        from: (low.x, high.x),
        to: (along.at(low.x), along.at(high.x)),
        low: 0.0,
        high: 0.0,
    };
    let tall = (top - foot).max(0.0);
    let count = if pitch > 0.0 {
        (tall / pitch).round().max(1.0)
    } else {
        1.0
    };
    let each = tall / count;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a door's height over a section's, a few dozen at most, positive"
    )]
    let sections = count as usize;
    for k in 0..sections {
        #[expect(clippy::cast_precision_loss, reason = "a few dozen sections")]
        let bottom = foot + each * k as f64;
        let height = Slice {
            from: (low.z, high.z),
            to: (bottom, bottom + each),
            low: 0.0,
            high: 0.0,
        };
        for (group, piece) in &parts {
            if *group == Group::Section {
                built.add(
                    piece,
                    &|p| DVec3::new(across.at(p.x), p.y + onto_face, height.at(p.z)),
                    false,
                );
            }
        }
    }
    let middle = f64::midpoint(across.to.0, across.to.1) - f64::midpoint(low.x, high.x);
    for (group, piece) in &parts {
        if *group == Group::Handle {
            built.add(
                piece,
                &|p| {
                    DVec3::new(
                        p.x + middle,
                        p.y + onto_face,
                        (foot + (p.z - low.z)).min(top),
                    )
                },
                false,
            );
        }
    }
    built.pieces
}

/// A window on a roof's slope built from the roof window kit, `size` its outline's (`x` along the side's edge, `y` up
/// the slope, metres), in the window's frame: `x` and `y` from its lowest corner nearest the edge's first point, `z`
/// out of the roof's top face, the kit's `+y` (journal/D-011, R2). The kit is modelled as a window is, in
/// its `x`-`z` plane, its `z` up the slope, its `y` out of the roof (`0` the top face), one sash; its frame stretched
/// onto the size, its widths kept. Empty for a kit without a frame.
pub(super) fn on_slope(kit: &[Piece], sizes: KitSizes, size: DVec2) -> Vec<Piece> {
    let filling = Filling {
        kind: crate::model::FillingKind::Window,
        name: String::new(),
        asset: None,
        leaf: crate::model::Leaf::default(),
        leaves: 1,
        sliding: false,
        fitted: None,
        mesh_hanging: None,
        leaf_kind: LeafKind::Rigid,
    };
    let mut pieces = assemble_in(kit, sizes, (DVec2::ZERO, size), &filling);
    // The kit's (x, y, z) to the slope's (x, z, y): a mirror, which turns the triangles inside out.
    for piece in &mut pieces {
        for p in piece
            .mesh
            .positions
            .iter_mut()
            .chain(piece.mesh.normals.iter_mut())
        {
            *p = DVec3::new(p.x, p.z, p.y);
        }
        piece.mesh.indices = super::mesh::reversed(&piece.mesh.indices);
    }
    pieces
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
        AssetRef, Colour, FillingKind, HingeEnd, Leaf, LeafKind, Level, Opening, SlopeWindow, Wall,
        WallFace, WallMaterials,
    };
    use crate::solid::{self, Part};
    use crate::testing::boxes_glb;
    use crate::units::Length;

    const FRAME: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    const LEAF: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const HANDLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    const GLASS: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
    const RAIL: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
    const SECTION: [f32; 4] = [0.0, 1.0, 1.0, 1.0];

    /// The kits a library embeds, drawn by hand: a door 1 m by 2.1 m, its frame 6 cm, a plain leaf, a handle at its
    /// `+x` end (its hinges at `-x`, the kit's `Start`); a window 1 m by 1.2 m, a sill 5 cm high, one sash of a 5 cm
    /// profile, its glass, its handle; a sectional door 2.4 m by 2 m, its frame 5 cm, one section 0.5 m high at its
    /// foot, a grip outside (`-y`, away from the face it opens to); a roof window 0.8 m by 1.2 m, a sill as high as
    /// its frame, one sash, its glass.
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
        let sectional = boxes_glb(
            r#"{"home3d":{"kind":"kit","label":"Sectional door","frame":0.05,"profile":0}}"#,
            &[
                ("jamb_left", [-1.2, -0.05, 0.0], [-1.15, 0.05, 2.0], FRAME),
                ("jamb_right", [1.15, -0.05, 0.0], [1.2, 0.05, 2.0], FRAME),
                ("head", [-1.15, -0.05, 1.95], [1.15, 0.05, 2.0], FRAME),
                ("section", [-1.15, -0.02, 0.0], [1.15, 0.02, 0.5], SECTION),
                (
                    "handle_grip",
                    [-0.1, -0.05, 0.3],
                    [0.1, -0.02, 0.35],
                    HANDLE,
                ),
            ],
        );
        let roof_window = boxes_glb(
            r#"{"home3d":{"kind":"kit","label":"Roof window","frame":0.06,"profile":0.05}}"#,
            &[
                ("jamb_left", [-0.4, -0.12, 0.0], [-0.34, 0.04, 1.2], FRAME),
                ("jamb_right", [0.34, -0.12, 0.0], [0.4, 0.04, 1.2], FRAME),
                ("head", [-0.34, -0.12, 1.14], [0.34, 0.04, 1.2], FRAME),
                ("sill", [-0.34, -0.12, 0.0], [0.34, 0.04, 0.06], FRAME),
                ("sash", [-0.34, -0.03, 0.06], [0.34, 0.03, 1.14], LEAF),
                ("glass", [-0.29, -0.005, 0.11], [0.29, 0.005, 1.09], GLASS),
            ],
        );
        Library::read([
            ("openings/door-kit.glb".to_owned(), door),
            ("openings/window-kit.glb".to_owned(), window),
            ("openings/sectional-door-kit.glb".to_owned(), sectional),
            ("openings/roof-window-kit.glb".to_owned(), roof_window),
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
            apex: None,
            closes: None,
            roof: None,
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
    fn a_fixed_window_is_its_frame_and_one_glazed_sash_without_a_handle() {
        // Sliding not read: no rail.
        let parts = built(FillingKind::Window, (1.6, 0.9, 1.2), |filling| {
            filling.leaves = 0;
            filling.sliding = true;
        });
        let [(low, high)] = of(&parts, LEAF)[..] else {
            panic!("one sash: {:?}", of(&parts, LEAF));
        };
        assert!(high.x - low.x > 1.4, "across the opening: {low} {high}");
        assert_eq!(of(&parts, GLASS).len(), 1);
        assert_eq!(of(&parts, HANDLE), Vec::new());
        assert_eq!(of(&parts, RAIL), Vec::new());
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

    #[test]
    fn a_sectional_door_s_leaf_follows_its_opening() {
        // A garage door 3 m wide, 2.25 m high: its frame on the outline, sections of the kit's height or near it
        // stacked from the floor to under the head, across the frame's inside, whatever its leaves and sliding say.
        let parts = built(FillingKind::Door, (3.0, 0.0, 2.25), |filling| {
            filling.leaf_kind = LeafKind::Sectional;
            filling.leaves = 2;
            filling.sliding = true;
        });
        let (low, high) = all(&parts);
        assert!(near(low.x, 1.0) && near(high.x, 4.0), "{low} {high}");
        assert!(near(low.z, 0.0) && near(high.z, 2.25), "{low} {high}");
        assert_eq!(of(&parts, LEAF), Vec::new(), "no rigid leaf");
        assert_eq!(of(&parts, RAIL), Vec::new(), "no rail");
        let mut sections = of(&parts, SECTION);
        sections.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
        // 2.2 m under the head: four sections of 0.55 m, the nearest count to the kit's 0.5 m.
        assert_eq!(sections.len(), 4, "{sections:?}");
        assert!(near(sections[0].0.z, 0.0), "from the floor");
        assert!(near(sections[3].1.z, 2.2), "to under the head");
        for pair in sections.windows(2) {
            assert!(near(pair[0].1.z, pair[1].0.z), "one on the next: {pair:?}");
        }
        for (low, high) in &sections {
            assert!(near(high.z - low.z, 0.55), "as high as each other");
            assert!(
                near(low.x, 1.05) && near(high.x, 3.95),
                "across the frame's inside"
            );
        }
        // The grip at its size, at its height above the foot, in the middle, outside.
        let [(grip_low, grip_high)] = of(&parts, HANDLE)[..] else {
            panic!("one grip");
        };
        assert!(near(grip_high.x - grip_low.x, 0.2) && near(grip_high.z - grip_low.z, 0.05));
        assert!(near(f64::midpoint(grip_low.x, grip_high.x), 2.5));
        assert!(near(grip_low.z, 0.3));
        // The leaf behind the wall's left face (0.1 m from its axis), its grip outside, in the opening.
        for (low, high) in &sections {
            assert!(near(low.y, 0.1) && near(high.y, 0.14), "{low} {high}");
        }
        assert!(
            grip_high.y <= 0.1 + 1e-9,
            "outside, away from the face it opens to"
        );
        assert!(
            parts
                .iter()
                .all(|part| part.mesh.normals_agree() && part.mesh.volume() > 0.0)
        );
        // Lower, fewer sections; running up to the right face, mirrored across the wall.
        let low_door = built(FillingKind::Door, (2.4, 0.0, 1.0), |filling| {
            filling.leaf_kind = LeafKind::Sectional;
            filling.leaf.opens = WallFace::Right;
        });
        let sections = of(&low_door, SECTION);
        assert_eq!(sections.len(), 2);
        assert!(
            sections
                .iter()
                .all(|(low, high)| near(high.y, -0.1) && near(low.y, -0.14))
        );
        let [(grip_low, _)] = of(&low_door, HANDLE)[..] else {
            panic!("one grip");
        };
        assert!(
            grip_low.y >= -0.1 - 1e-9,
            "the grip towards the left face, now outside"
        );
        assert!(
            low_door
                .iter()
                .all(|part| part.mesh.normals_agree() && part.mesh.volume() > 0.0)
        );
    }

    #[test]
    fn a_roof_window_s_kit_fills_its_size_on_the_slope() {
        let window = SlopeWindow {
            id: Id::from_u128(3),
            name: String::new(),
            offset: DVec2::new(1.0, 0.5),
            size: DVec2::new(0.66, 0.98),
            asset: None,
        };
        let pieces =
            super::super::meshes::slope_window_kit(&window, &kits()).expect("built from the kit");
        let bounds = |pieces: &[super::Piece]| {
            pieces
                .iter()
                .filter_map(|piece| piece.mesh.bounds())
                .fold((DVec3::MAX, DVec3::MIN), |(low, high), (l, h)| {
                    (low.min(l), high.max(h))
                })
        };
        // In the window's frame: `x` along the edge, `y` up the slope, both from its corner; `z` out of the roof.
        let (low, high) = bounds(&pieces);
        assert!(near(low.x, 0.0) && near(high.x, 0.66), "{low} {high}");
        assert!(near(low.y, 0.0) && near(high.y, 0.98), "{low} {high}");
        assert!(
            near(low.z, -0.12) && near(high.z, 0.04),
            "the kit's depth: {low} {high}"
        );
        // Its glass flat on the slope, within its sash's profile.
        let glass: Vec<_> = pieces
            .iter()
            .filter(|piece| piece.colour == Some(Colour::linear(GLASS)))
            .collect();
        let [glass] = glass[..] else {
            panic!("one pane");
        };
        let (glass_low, glass_high) = glass.mesh.bounds().expect("triangles");
        assert!(near(glass_high.z - glass_low.z, 0.01));
        assert!(
            near(glass_low.x, 0.11) && near(glass_high.y, 0.98 - 0.11),
            "{glass_low} {glass_high}"
        );
        assert!(
            pieces
                .iter()
                .all(|piece| piece.mesh.normals_agree() && piece.mesh.volume() > 0.0)
        );
        // A window naming a mesh is drawn by it, not by the kit.
        let named = SlopeWindow {
            asset: Some(AssetRef::Bundle("meshes/skylight.glb".to_owned())),
            ..window
        };
        assert_eq!(
            super::super::meshes::slope_window_kit(&named, &kits()),
            None
        );
    }

    #[test]
    fn a_sectional_leaf_lies_where_the_plan_draws_it() {
        // A wall 25 cm thick, a garage door 2.4 m by 2 m running up to either face: in 3D its leaf's outer face on the
        // wall's face where the plan draws its leaf.
        for opens in [WallFace::Left, WallFace::Right] {
            let wall = Wall {
                id: Id::from_u128(1),
                start: DVec2::ZERO,
                end: DVec2::new(5.0, 0.0),
                thickness: Length::metres(0.25),
                height_start: Length::metres(2.5),
                height_end: Length::metres(2.5),
                materials: WallMaterials::default(),
                apex: None,
                closes: None,
                roof: None,
            };
            let mut door = Opening::new(
                Id::from_u128(2),
                &wall,
                FillingKind::Door,
                Length::metres(2.0),
            );
            door.position = Length::metres(1.0);
            door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(2.4, 2.0));
            door.filling.leaf_kind = LeafKind::Sectional;
            door.filling.leaf.opens = opens;
            let level = Level {
                walls: vec![wall],
                openings: vec![door],
                ..Level::default()
            };
            let parts: Vec<Part> =
                solid::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &kits())
                    .of(Id::from_u128(2))
                    .cloned()
                    .collect();
            let sections = of(&parts, SECTION);
            assert_ne!(sections, Vec::new());
            // The plan's leaf: its one solid line along the wall, across it at `y`.
            let drawing = crate::plan::drawing(&level, crate::plan::Symbols::French);
            let leaf: Vec<f64> = drawing
                .items
                .iter()
                .filter_map(|item| match &item.primitive {
                    crate::plan::Primitive::Line {
                        points,
                        dashed: false,
                        ..
                    } if item.element == Some(Id::from_u128(2))
                        && points.len() == 2
                        && near(points[0].y, points[1].y) =>
                    {
                        Some(points[0].y)
                    }
                    _ => None,
                })
                .collect();
            let [plan_y] = leaf[..] else {
                panic!("{opens:?}: one leaf in plan: {leaf:?}");
            };
            let outer = |(low, high): &(DVec3, DVec3)| match opens {
                WallFace::Left => low.y,
                WallFace::Right => high.y,
            };
            for section in &sections {
                assert!(
                    near(outer(section), plan_y),
                    "{opens:?}: {section:?} against {plan_y}"
                );
            }
            assert!(near(plan_y.abs(), 0.125), "{opens:?}: on the face");
        }
    }
}
