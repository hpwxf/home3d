//! The corners LH3D computed where walls meet (`wallConnect0/1`), read for diagnosis only: our joins are derived
//! (journal/D-005, D-007), and measured against these on a real project.

use glam::DVec2;
use h3d_core::model::Project;
use h3d_core::plan::{Footprint, WallEnd, footprints, untangle};
use h3d_core::{Id, Length};

/// The corners LH3D gives a wall's ends, in plan; `None` at an end it joined to nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallCorners {
    /// The wall.
    pub wall: Id,
    /// At its start.
    pub start: Option<EndCorners>,
    /// At its end.
    pub end: Option<EndCorners>,
}

/// Two corners of a wall's end. Left and right are the wall's sides seen from its start towards its end, as in
/// [`h3d_core::plan::WallEnd`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndCorners {
    /// On the wall's left side.
    pub left: DVec2,
    /// On the wall's right side.
    pub right: DVec2,
}

/// How far our corners lie from LH3D's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// The corners compared: two per wall end that LH3D joined.
    pub corners: usize,
    /// Those within the tolerance.
    pub within: usize,
    /// Those beyond it, farthest first.
    pub outliers: Vec<Outlier>,
}

/// A corner of ours away from LH3D's.
#[derive(Debug, Clone, PartialEq)]
pub struct Outlier {
    /// The wall.
    pub wall: Id,
    /// Which corner: `start` or `end`, then `left` or `right`.
    pub corner: &'static str,
    /// Ours.
    pub ours: DVec2,
    /// LH3D's.
    pub lh3d: DVec2,
}

impl Outlier {
    /// The distance between the two corners.
    #[must_use]
    pub fn distance(&self) -> Length {
        Length::metres(self.ours.distance(self.lh3d))
    }
}

impl Comparison {
    /// The share of corners within the tolerance, 1 when there is none to compare.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        if self.corners == 0 {
            1.0
        } else {
            f64::from(u32::try_from(self.within).unwrap_or(u32::MAX))
                / f64::from(u32::try_from(self.corners).unwrap_or(u32::MAX))
        }
    }
}

/// Our joins on every level of `project` against LH3D's `corners`, a corner counting as matched within `tolerance`.
/// A side LH3D leaves crossed (its two corners past each other) is untangled first, as ours are. A wall the import
/// cut since (closing a roof's gables) keeps its start and its identifier, its end now at the cut: that end is not
/// compared.
#[must_use]
pub fn compare(project: &Project, corners: &[WallCorners], tolerance: Length) -> Comparison {
    let walls: Vec<_> = project.levels().flat_map(|level| &level.walls).collect();
    let cut: std::collections::HashSet<h3d_core::Id> = walls
        .iter()
        .filter_map(|wall| {
            let from = wall.closes?.raised?.from;
            (from != wall.id).then_some(from)
        })
        .collect();
    let ours: Vec<Footprint> = project
        .levels()
        .flat_map(|level| footprints(&level.walls))
        .collect();
    let mut comparison = Comparison::default();
    for lh3d in corners {
        let Some(footprint) = ours.iter().find(|f| f.wall == lh3d.wall) else {
            continue;
        };
        let lh3d = &untangled(lh3d, walls.iter().find(|w| w.id == lh3d.wall));
        let ends = [
            (["start left", "start right"], lh3d.start, footprint.start),
            (
                ["end left", "end right"],
                lh3d.end.filter(|_| !cut.contains(&lh3d.wall)),
                footprint.end,
            ),
        ];
        for (names, theirs, ours) in ends {
            let Some(theirs) = theirs else { continue };
            let pairs = [
                (names[0], ours.left, theirs.left),
                (names[1], ours.right, theirs.right),
            ];
            for (corner, ours, lh3d_corner) in pairs {
                comparison.corners += 1;
                if ours.distance(lh3d_corner) <= tolerance.in_metres() {
                    comparison.within += 1;
                } else {
                    comparison.outliers.push(Outlier {
                        wall: lh3d.wall,
                        corner,
                        ours,
                        lh3d: lh3d_corner,
                    });
                }
            }
        }
    }
    comparison.outliers.sort_by(|a, b| {
        b.distance()
            .in_metres()
            .total_cmp(&a.distance().in_metres())
    });
    comparison
}

/// LH3D's corners of a wall with a crossed side cut square, as [`untangle`] does ours; as they are otherwise.
fn untangled(corners: &WallCorners, wall: Option<&&h3d_core::model::Wall>) -> WallCorners {
    let (Some(wall), Some(start), Some(end)) = (wall, corners.start, corners.end) else {
        return *corners;
    };
    let end_of = |c: EndCorners| WallEnd {
        left: c.left,
        right: c.right,
        centre: None,
    };
    let mut footprint = Footprint {
        wall: wall.id,
        start: end_of(start),
        end: end_of(end),
    };
    untangle(wall, &mut footprint);
    let corners_of = |e: WallEnd| EndCorners {
        left: e.left,
        right: e.right,
    };
    WallCorners {
        wall: wall.id,
        start: Some(corners_of(footprint.start)),
        end: Some(corners_of(footprint.end)),
    }
}
