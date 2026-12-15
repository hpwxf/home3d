//! LH3D's roofs generated (lot 11c, journal/D-005, R-new-generated): a roof read with LH3D's faces is generated from
//! its outline and sides, and compared with them; alike, the faces are dropped and the roof is ours, its windows on a
//! slope placed by the slope's frame, those upright put in the walls closing its gables. Pure functions on the
//! model; `convert.rs` decides and reports.

use glam::{DVec2, DVec3};
use h3d_core::model::{Level, Roof, RoofSideKind, RoofWindow, SlopeWindow, Wall};
use h3d_core::{Id, Polygon};

/// How far, metres, LH3D's faces and windows may lie off ours and still be the same roof: a centimetre, what the 3D
/// view shows at a house's scale; LH3D writes its points to a tenth of a millimetre or better, and the user's roofs
/// came within that of ours (lot 11c's measurement).
pub(crate) const ALIKE: f64 = 0.01;

/// How far towards its middle a face's point is taken to be compared, a fraction of the way: off the face's edge,
/// where our roof may end (its eaves) or a neighbouring face begin, its height on the face's plane unchanged.
const INSIDE: f64 = 1e-3;

/// A roof generated in place of LH3D's faces: its windows on a slope moved onto its sides.
#[derive(Debug)]
pub(crate) struct Generated {
    /// The roof, LH3D's faces and windows dropped.
    pub(crate) roof: Roof,
    /// Its windows upright, for the walls closing its gables, as LH3D placed them.
    pub(crate) upright: Vec<RoofWindow>,
}

/// `roof`, read with LH3D's faces and windows, generated from its outline and sides, `tops` LH3D's top faces of its
/// sloped sides, each with its side: alike when each top face's points lie within [`ALIKE`] of that side's top in ours,
/// and each side's top covers in plan what LH3D's faces of it cover, within a strip [`ALIKE`] wide round them (ours no
/// larger: its eaves no farther out, 11c's review), and each window lies on a slope's middle (as LH3D places one, half the roof's thickness under its top) or upright;
/// else why not, in words for the import's report.
pub(crate) fn generated(roof: &Roof, tops: &[(usize, Vec<DVec3>)]) -> Result<Generated, String> {
    let mut ours = Roof {
        imported_faces: Vec::new(),
        windows: Vec::new(),
        ..roof.clone()
    };
    h3d_core::solid::generates(&ours)
        .map_err(|refused| format!("the generator refuses it: {refused}"))?;
    for (side, face) in tops {
        #[expect(clippy::cast_precision_loss, reason = "a face's few points")]
        let middle = face.iter().sum::<DVec3>() / face.len() as f64;
        let mut worst: f64 = 0.0;
        for &point in face {
            let point = point + (middle - point) * INSIDE;
            let Some(slope) = h3d_core::solid::slope_at(&ours, point.truncate()) else {
                return Err(format!("side {side}'s top reaches past the generated roof"));
            };
            if h3d_core::solid::roof_side_at(&ours, point.truncate()) != Some(*side) {
                return Err(format!(
                    "side {side}'s top lies over another side of the generated roof"
                ));
            }
            worst = worst.max((slope.height.in_metres() - point.z).abs());
        }
        if worst > ALIKE {
            return Err(format!(
                "side {side}'s top lies {worst:.3} m off the generated one"
            ));
        }
    }
    for (side, covered) in tops_in_plan(&ours).into_iter().enumerate() {
        let theirs: Vec<&Vec<DVec3>> = tops
            .iter()
            .filter(|(of, _)| *of == side)
            .map(|(_, face)| face)
            .collect();
        let (area, perimeter) = theirs.iter().fold((0.0, 0.0), |(area, perimeter), face| {
            let (a, p) = in_plan(face);
            (area + a, perimeter + p)
        });
        if (covered - area).abs() > ALIKE * perimeter.max(ALIKE) {
            return Err(format!(
                "side {side}'s top covers {covered:.3} m² in plan, LH3D's {area:.3} m²"
            ));
        }
    }
    let mut upright = Vec::new();
    for window in &roof.windows {
        if let Some((side, placed)) = on_slope(&ours, window) {
            ours.sides[side].windows.push(placed);
        } else if is_upright(window) {
            upright.push(window.clone());
        } else {
            return Err(format!(
                "window {} lies neither on a slope nor upright",
                window.id
            ));
        }
    }
    // Its windows' holes cut: still a roof (a window over two sides in line would not be).
    h3d_core::solid::generates(&ours)
        .map_err(|refused| format!("its windows on the slopes refused: {refused}"))?;
    Ok(Generated {
        roof: ours,
        upright,
    })
}

/// The area, square metres, each of `roof`'s sides' generated top covers in plan, by side; 0 for a gable.
fn tops_in_plan(roof: &Roof) -> Vec<f64> {
    let level = Level {
        roofs: vec![roof.clone()],
        ..Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        &h3d_core::library::Library::default(),
    );
    let mut areas = vec![0.0; roof.sides.len()];
    for part in &solids.parts {
        if let Some(h3d_core::model::MaterialSlot::RoofSide {
            side,
            face: h3d_core::model::SheetFace::Top,
            ..
        }) = part.slot
        {
            areas[side] += part
                .mesh
                .corners()
                .map(|[a, b, c]| (b - a).truncate().perp_dot((c - a).truncate()).abs() / 2.0)
                .sum::<f64>();
        }
    }
    areas
}

/// The area, square metres, and the perimeter, metres, of the polygon `face` seen from above.
fn in_plan(face: &[DVec3]) -> (f64, f64) {
    let n = face.len();
    let (twice, perimeter) = (0..n).fold((0.0, 0.0), |(twice, perimeter), k| {
        let (a, b) = (face[k].truncate(), face[(k + 1) % n].truncate());
        (twice + a.perp_dot(b), perimeter + a.distance(b))
    });
    (twice.abs() / 2.0, perimeter)
}

/// `window`, as LH3D placed it in `roof`, placed on the slope whose middle it lies on, within [`ALIKE`], by the slope's
/// frame: its corners where the hole square to the slope through its outline comes out on the top face; `None` where
/// it lies on none, or is no rectangle along the slope's edge.
fn on_slope(roof: &Roof, window: &RoofWindow) -> Option<(usize, SlopeWindow)> {
    (0..roof.sides.len()).find_map(|side| {
        let RoofSideKind::Slope { pitch } = roof.sides[side].kind else {
            return None;
        };
        let frame = h3d_core::roofing::frame(roof, side)?;
        let thickness = roof.sides[side].thickness.in_metres();
        let depth = thickness / pitch.in_radians().cos();
        let middle = |point: DVec3| frame.at(frame.on_slope(point.truncate())).z - depth / 2.0;
        if window
            .outline
            .iter()
            .any(|&point| (point.z - middle(point)).abs() > ALIKE)
        {
            return None;
        }
        let corners: Vec<DVec2> = window
            .outline
            .iter()
            .map(|&point| frame.on_slope((point + frame.out * (thickness / 2.0)).truncate()))
            .collect();
        let low = corners.iter().copied().fold(DVec2::INFINITY, DVec2::min);
        let high = corners
            .iter()
            .copied()
            .fold(DVec2::NEG_INFINITY, DVec2::max);
        let square = corners.len() == 4
            && corners.iter().all(|corner| {
                let off = (*corner - low).min(high - *corner).abs();
                off.x <= ALIKE && off.y <= ALIKE
            });
        square.then(|| {
            (
                side,
                SlopeWindow {
                    id: window.id,
                    name: window.name.clone(),
                    offset: low,
                    size: high - low,
                    asset: None,
                },
            )
        })
    })
}

/// Whether `window` stands upright: its outline seen from above a line, within [`ALIKE`].
fn is_upright(window: &RoofWindow) -> bool {
    let Some((first, last)) = span(window) else {
        return false;
    };
    let direction = (last - first).normalize_or_zero();
    direction != DVec2::ZERO
        && window
            .outline
            .iter()
            .all(|point| (point.truncate() - first).perp_dot(direction).abs() <= ALIKE)
}

/// The two points of `window`'s outline seen from above farthest apart; `None` for an outline without points.
fn span(window: &RoofWindow) -> Option<(DVec2, DVec2)> {
    let points: Vec<DVec2> = window
        .outline
        .iter()
        .map(|point| point.truncate())
        .collect();
    let first = *points.first()?;
    let far = |from: DVec2| {
        points
            .iter()
            .copied()
            .max_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
            .unwrap_or(from)
    };
    let one = far(first);
    Some((one, far(one)))
}

/// The wall of `level` closing a gable of the roof `roof` that holds the upright `window`: bound to the roof, the
/// window's ends seen from above within its length and its thickness; `None` where none does.
pub(crate) fn host<'l>(level: &'l Level, roof: Id, window: &RoofWindow) -> Option<&'l Wall> {
    let (first, last) = span(window)?;
    level.walls.iter().find(|wall| {
        let (direction, length) = (wall.direction(), wall.length().in_metres());
        let half = wall.thickness.in_metres() / 2.0;
        wall.roof == Some(roof)
            && [first, last].iter().all(|&point| {
                let from = point - wall.start;
                (-ALIKE..=length + ALIKE).contains(&from.dot(direction))
                    && from.perp_dot(direction).abs() <= half + ALIKE
            })
    })
}

/// Where the upright `window` lies in `wall`'s frame: its outline's origin, metres along the wall from its start, and
/// its outline from there (`x` along the wall, `y` up from the level's floor), counter-clockwise.
pub(crate) fn in_wall(wall: &Wall, window: &RoofWindow) -> (f64, Polygon) {
    let direction = wall.direction();
    let along = |point: &DVec3| (point.truncate() - wall.start).dot(direction);
    let position = window
        .outline
        .iter()
        .map(along)
        .fold(f64::INFINITY, f64::min);
    let mut points: Vec<DVec2> = window
        .outline
        .iter()
        .map(|point| DVec2::new(along(point) - position, point.z))
        .collect();
    if Polygon::new(points.clone()).signed_area() < 0.0 {
        points.reverse();
    }
    (position, Polygon::new(points))
}

/// `mesh`, in the level's frame, carried into the frame of an opening of `wall` whose origin lies `position` along it,
/// its normals turned with it ([`into_opening`]).
pub(crate) fn carry_into_opening(mesh: &mut crate::ogre::Mesh, wall: &Wall, position: f64) {
    for part in &mut mesh.parts {
        for p in &mut part.positions {
            let local = into_opening(wall, position, DVec3::from(p.map(f64::from)));
            #[expect(
                clippy::cast_possible_truncation,
                reason = "back to the mesh's own precision"
            )]
            {
                *p = local.to_array().map(|c| c as f32);
            }
        }
        for n in part.normals.iter_mut().flatten() {
            let local = turned_into_opening(wall, DVec3::from(n.map(f64::from)));
            #[expect(
                clippy::cast_possible_truncation,
                reason = "back to the mesh's own precision"
            )]
            {
                *n = local.to_array().map(|c| c as f32);
            }
        }
    }
}

/// `point`, in the level's frame (plan `x`, `y`, height above its floor), in the frame of an opening of `wall` whose
/// origin lies `position` along it: along the wall, across it (towards its left), and up.
fn into_opening(wall: &Wall, position: f64, point: DVec3) -> DVec3 {
    let direction = wall.direction();
    let from = point.truncate() - (wall.start + direction * position);
    DVec3::new(from.dot(direction), from.dot(direction.perp()), point.z)
}

/// `normal`, in the level's frame, in the frame of an opening of `wall`, as [`into_opening`] carries a point.
fn turned_into_opening(wall: &Wall, normal: DVec3) -> DVec3 {
    let direction = wall.direction();
    DVec3::new(
        normal.truncate().dot(direction),
        normal.truncate().dot(direction.perp()),
        normal.z,
    )
}
