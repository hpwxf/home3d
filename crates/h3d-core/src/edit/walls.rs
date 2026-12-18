//! Edits of walls (journal/D-009): an end or a whole wall moved with what is joined to it, a wall cut in two,
//! two walls merged.

use glam::DVec2;

use super::{AxisEnd, EditError};
use crate::id::Id;
use crate::model::{Level, Opening, Wall};
use crate::plan::joins::{self, Which};
use crate::units::{Angle, Length};

/// The walls an edit moving the wall `wall` of `level` moves: itself, and what is joined to the end `end` that moves,
/// or to both when it moves whole (`None`): the walls' ends at those nodes, and those standing on it. Snapping leaves
/// them all out, as they move with it (journal/D-009).
#[must_use]
pub fn carried(level: &Level, wall: Id, end: Option<AxisEnd>) -> Vec<Id> {
    let Some(index) = level.walls.iter().position(|w| w.id == wall) else {
        return Vec::new();
    };
    let joined = joins::joined(&level.walls, index);
    let at = |which: Option<AxisEnd>| match which {
        None => [&joined.at_start[..], &joined.at_end[..]].concat(),
        Some(AxisEnd::Start) => joined.at_start.clone(),
        Some(AxisEnd::End) => joined.at_end.clone(),
    };
    let mut ids: Vec<Id> = std::iter::once(index)
        .chain(at(end).into_iter().map(|(other, _)| other))
        .chain(joined.standing.iter().map(|&(other, _)| other))
        .map(|index| level.walls[index].id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Moves the wall `level.walls[index]`'s start by `start` and its end by `end`, carrying what is joined to it: the
/// other walls' ends at each of its ends' nodes by as much as that end, those standing on it as the point of its
/// axis they stand at. Every wall moved keeps its openings' distances from the end that does not move.
pub(super) fn move_wall(level: &mut Level, index: usize, start: DVec2, end: DVec2) {
    let joined = joins::joined(&level.walls, index);
    let wall = level.walls[index].clone();
    let length = wall.length().in_metres();
    let mut moves: Vec<(usize, Which, DVec2)> =
        vec![(index, Which::Start, start), (index, Which::End, end)];
    moves.extend(
        joined
            .at_start
            .iter()
            .map(|&(other, which)| (other, which, start)),
    );
    moves.extend(
        joined
            .at_end
            .iter()
            .map(|&(other, which)| (other, which, end)),
    );
    for &(other, which) in &joined.standing {
        let point = end_point(&level.walls[other], which);
        let along = if length > 0.0 {
            ((point - wall.start).dot(wall.direction()) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        moves.push((other, which, start * (1.0 - along) + end * along));
    }
    // Each wall's two moves first, then its openings: an end's move alone tells which end stays.
    let mut walls: Vec<(usize, DVec2, DVec2)> = Vec::new();
    for (wall, which, by) in moves {
        let slot = if let Some(slot) = walls.iter_mut().find(|(w, _, _)| *w == wall) {
            slot
        } else {
            walls.push((wall, DVec2::ZERO, DVec2::ZERO));
            walls.last_mut().expect("just pushed")
        };
        match which {
            Which::Start => slot.1 = by,
            Which::End => slot.2 = by,
        }
    }
    for (wall, start, end) in walls {
        move_ends(level, wall, start, end);
    }
}

fn end_point(wall: &Wall, which: Which) -> DVec2 {
    match which {
        Which::Start => wall.start,
        Which::End => wall.end,
    }
}

/// Moves the start of `level.walls[index]` by `start` and its end by `end`. Its openings and its apex keep their
/// distance from its end when its start alone moves; from its start otherwise: when its end alone moves, and when both
/// do, as a wall moved whole carries them.
fn move_ends(level: &mut Level, index: usize, start: DVec2, end: DVec2) {
    let wall = &mut level.walls[index];
    let before = wall.length();
    wall.start += start;
    wall.end += end;
    if start != DVec2::ZERO && end == DVec2::ZERO {
        let grown = wall.length() - before;
        if let Some(apex) = &mut wall.apex {
            apex.along = apex.along + grown;
        }
        let id = wall.id;
        for opening in level.openings.iter_mut().filter(|o| o.wall == id) {
            opening.position = opening.position + grown;
        }
    }
}

/// What a wall Close the gables raised keeps of its top as it was ([`crate::model::Closing`]), for each of its parts when
/// cut `at` along its axis, the second part `new`: that top cut at the same place, each part keeping its own, the apex
/// with the part it lies in; the second part a wall of its own when the gables open (Close the gables, cutting again,
/// gives it back to the first wall).
fn closing_cut(
    wall: &Wall,
    at: Length,
    new: Id,
) -> (Option<crate::model::Closing>, Option<crate::model::Closing>) {
    const SLACK: f64 = 1e-9;
    let cut = at.in_metres();
    let before = wall
        .closes
        .and_then(|closing| closing.raised)
        .map(|raised| {
            let was = Wall {
                height_start: raised.height_start,
                height_end: raised.height_end,
                apex: raised.apex,
                ..wall.clone()
            };
            (raised, was.top_at(at), was.apex_within())
        });
    let part = |second: bool| {
        wall.closes.map(|closing| crate::model::Closing {
            raised: before.map(|(raised, at_cut, apex)| crate::model::Raised {
                height_start: if second { at_cut } else { raised.height_start },
                height_end: if second { raised.height_end } else { at_cut },
                apex: if second {
                    apex.filter(|apex| apex.along.in_metres() > cut + SLACK)
                        .map(|apex| crate::model::Apex {
                            along: apex.along - at,
                            ..apex
                        })
                } else {
                    apex.filter(|apex| apex.along.in_metres() < cut - SLACK)
                },
                // A cut the user makes stays when the gables open: the second part a wall of its own then.
                from: if second { new } else { raised.from },
                roof: raised.roof,
            }),
            ..closing
        })
    };
    (part(false), part(true))
}

/// How near, in metres, a cut must come to an opening's side to be taken onto it: a cut a millimetre into a door
/// would leave a sliver of it in each part.
pub(super) const ONTO_SIDE: f64 = 1e-3;

/// Cuts the wall `wall` of `level` at `at` along its axis: it runs from its start to the cut, the new wall `new` from
/// the cut to its end, with the same thickness and materials, their heights taken along the top, the apex with the
/// part it lies in;
/// each opening goes with the part it lies in, a dimension bound to the end with the second, a hidden mark to both.
pub(super) fn split_wall(
    level: &mut Level,
    wall: Id,
    at: Length,
    new: Id,
) -> Result<String, EditError> {
    const SLACK: f64 = 1e-9;
    let index = level
        .walls
        .iter()
        .position(|w| w.id == wall)
        .ok_or(EditError::NoElement(wall))?;
    let first = level.walls[index].clone();
    let length = first.length().in_metres();
    // A cut within a millimetre of an opening's side is taken onto it: a joint a hair from a side would leave the
    // wall's solid open (the bands' booleans), or refuse a tap meant at the side.
    let sides: Vec<f64> = level
        .openings
        .iter()
        .filter(|o| o.wall == wall)
        .filter_map(Opening::extent)
        .flat_map(|extent| {
            [
                extent.start.in_metres(),
                (extent.start + extent.width).in_metres(),
            ]
        })
        .collect();
    let cut = sides
        .iter()
        .copied()
        .filter(|side| (side - at.in_metres()).abs() < ONTO_SIDE)
        .min_by(|a, b| {
            (a - at.in_metres())
                .abs()
                .total_cmp(&(b - at.in_metres()).abs())
        })
        .unwrap_or(at.in_metres());
    let at = Length::metres(cut);
    let tolerance = crate::plan::joins::NODE_TOLERANCE;
    if !(tolerance..=length - tolerance).contains(&cut) {
        return Err(EditError::CutAtEnd);
    }
    for opening in level.openings.iter().filter(|o| o.wall == wall) {
        let Some(extent) = opening.extent() else {
            continue;
        };
        let (start, end) = (
            extent.start.in_metres(),
            (extent.start + extent.width).in_metres(),
        );
        if start < cut - SLACK && end > cut + SLACK {
            return Err(EditError::CutThroughOpening(opening.id));
        }
    }
    let point = first.start + first.direction() * cut;
    let height = first.top_at(at);
    let (closes_first, closes_second) = closing_cut(&first, at, new);
    // The apex goes with the part it lies in; at the cut, the cut is the turn of both tops, and neither keeps it.
    let apex = first.apex_within();
    let second = Wall {
        id: new,
        start: point,
        end: first.end,
        height_start: height,
        apex: apex
            .filter(|apex| apex.along.in_metres() > cut + SLACK)
            .map(|apex| crate::model::Apex {
                along: apex.along - at,
                ..apex
            }),
        closes: closes_second,
        ..first.clone()
    };
    level.walls[index].end = point;
    level.walls[index].height_end = height;
    level.walls[index].apex = apex.filter(|apex| apex.along.in_metres() < cut - SLACK);
    level.walls[index].closes = closes_first;
    level.walls.insert(index + 1, second);
    for opening in level.openings.iter_mut().filter(|o| o.wall == wall) {
        let after = opening
            .extent()
            .is_some_and(|extent| extent.start.in_metres() >= cut - SLACK);
        if after {
            opening.wall = new;
            opening.position = opening.position - at;
        }
    }
    // A dimension's end bound to the wall goes with the part it lies on: LH3D's point index says nothing sure of where.
    for measurement in &mut level.measurements {
        let ends = [measurement.start, measurement.end];
        for (end, binding) in ends.iter().zip(measurement.bindings.iter_mut()) {
            if let Some(binding) = binding
                && binding.element == wall
                && (end.truncate() - first.start).dot(first.direction()) > cut
            {
                binding.element = new;
            }
        }
    }
    if level.hidden.contains(&wall) {
        level.hidden.insert(new);
    }
    // The new half on its source's layer (journal/D-013).
    if let Some(&on) = level.layer_of.get(&wall) {
        level.layer_of.insert(new, on);
    }
    Ok("cut a wall".to_owned())
}

/// The openings of the walls `were`, as they were, moved onto `merged`, where they are in plan, turned where their
/// wall changed way.
fn rehome(level: &mut Level, were: &[Wall], merged: &Wall) {
    let along = merged.direction();
    for opening in &mut level.openings {
        let Some(was) = were.iter().find(|wall| wall.id == opening.wall) else {
            continue;
        };
        opening.wall = merged.id;
        // Unmoved where its wall's start and way did not change: no rounding of what stays.
        if was.start == merged.start && was.direction() == along {
            continue;
        }
        let at = was.start + was.direction() * opening.position.in_metres();
        opening.position = Length::metres((at - merged.start).dot(along));
        if was.direction().dot(along) < 0.0 {
            crate::cleanup::turn(opening);
        }
    }
}

/// How far apart the nearest ends of two walls may be for a forced merge to join them.
pub const FORCED_MERGE_REACH: Length = Length::metres(1.0);

/// How far the second wall of a forced merge may turn from the first's way, going on from their joint: a quarter
/// turn's half.
pub const FORCED_MERGE_TURN: Angle = Angle::radians(std::f64::consts::FRAC_PI_4);

/// Whether `second` goes on from `first` in line, end to end, within `slack` (metres) across and along, and a degree.
fn runs_on(first: &Wall, second: &Wall, slack: f64) -> bool {
    let direction = first.direction();
    let across = |point: DVec2| (point - first.start).perp_dot(direction).abs();
    let along = |point: DVec2| (point - first.start).dot(direction);
    let (low, high) = (
        along(second.start).min(along(second.end)),
        along(second.start).max(along(second.end)),
    );
    direction.perp_dot(second.direction()).abs() <= 1f64.to_radians().sin()
        && across(second.start) <= slack
        && across(second.end) <= slack
        && ((low - first.length().in_metres()).abs() <= slack || high.abs() <= slack)
}

/// Whether either wall's top turns at an apex: merged, its top would run straight between the ends, the apex gone.
fn turns(first: &Wall, second: &Wall) -> bool {
    first.apex_within().is_some() || second.apex_within().is_some()
}

/// Merges the wall `other` of `level` into `keep` ([`super::Edit::MergeWalls`]): checked unless `force`d. The merged wall
/// runs from the outer end of one to the outer end of the other, `keep`'s way unless only `other` holds doors or
/// windows drawn by meshes (turned round with a wall, they would turn round in 3D); each opening of both where it was
/// in plan, turned when its wall changed way; a dimension's end bound to `other` unbound, as when a wall is removed;
/// `keep`'s thickness and materials; a top turning at an apex refused unforced ([`turns`]), its apex gone forced.
pub(super) fn merge_walls(
    level: &mut Level,
    keep: Id,
    other: Id,
    force: bool,
) -> Result<String, EditError> {
    // In line and end to end, within a centimetre; one thickness, within a millimetre; tops meeting within a
    // centimetre.
    const IN_LINE: f64 = 0.01;
    const SAME_THICKNESS: f64 = 1e-3;
    let find = |id: Id| {
        level
            .walls
            .iter()
            .position(|w| w.id == id)
            .ok_or(EditError::NoElement(id))
    };
    let (kept, merged) = (find(keep)?, find(other)?);
    if kept == merged {
        return Err(EditError::SameWall);
    }
    let (first, second) = (level.walls[kept].clone(), level.walls[merged].clone());
    let direction = first.direction();
    // In line whichever is measured from: a short wall's own line, slightly turned, says little.
    let in_line = runs_on(&first, &second, IN_LINE) || runs_on(&second, &first, IN_LINE);
    // The joint: the nearest of their ends.
    let ends = |wall: &Wall| [(wall.start, wall.height_start), (wall.end, wall.height_end)];
    let (near_first, near_second) = [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .min_by(|&(a, i), &(b, j)| {
            let gap = |k: usize, l: usize| ends(&first)[k].0.distance(ends(&second)[l].0);
            gap(a, i).total_cmp(&gap(b, j))
        })
        .expect("four pairs of ends");
    let (joint_first, joint_second) = (ends(&first)[near_first], ends(&second)[near_second]);
    if force {
        // Going on from the joint: the second's way out of it within the turn of the first's way into it, so that
        // neither a wall folding back nor a piece within the first is merged.
        let into = joint_first.0 - ends(&first)[1 - near_first].0;
        let out = ends(&second)[1 - near_second].0 - joint_second.0;
        let turn = into.normalize_or_zero().dot(out.normalize_or_zero());
        if joint_first.0.distance(joint_second.0) > FORCED_MERGE_REACH.in_metres()
            || turn < FORCED_MERGE_TURN.in_radians().cos()
        {
            return Err(EditError::TooFarToMerge);
        }
        // Out of line, a wall standing at their joint would be left apart from the merged wall.
        let joint = [joint_first.0, joint_second.0];
        let held = level.walls.iter().any(|wall| {
            wall.id != keep
                && wall.id != other
                && [wall.start, wall.end].iter().any(|end| {
                    joint
                        .iter()
                        .any(|at| end.distance(*at) <= crate::plan::joins::NODE_TOLERANCE * 10.0)
                })
        });
        if !in_line && held {
            return Err(EditError::JointHeld);
        }
    } else {
        if !in_line {
            return Err(EditError::WallsNotInLine);
        }
        if (first.thickness - second.thickness).in_metres().abs() > SAME_THICKNESS {
            return Err(EditError::ThicknessDiffers);
        }
        if (joint_first.1 - joint_second.1).in_metres().abs() > IN_LINE || turns(&first, &second) {
            return Err(EditError::TopsDiffer);
        }
    }
    let meshed = |wall: Id| {
        level
            .openings
            .iter()
            .any(|o| o.wall == wall && o.filling.asset.is_some())
    };
    let reversed = second.direction().dot(direction) < 0.0;
    if reversed && meshed(keep) && meshed(other) {
        return Err(EditError::MeshWouldTurn);
    }
    // The outer ends: in line, the extremes along the kept wall (a wall within the other lengthens nothing); forced,
    // the other's far end for the kept wall's end at the joint.
    let (mut start, mut end) = (ends(&first)[0], ends(&first)[1]);
    let along = |point: DVec2| (point - first.start).dot(direction);
    if in_line {
        for end_of_second in ends(&second) {
            let at = along(end_of_second.0);
            if at > along(end.0) {
                end = end_of_second;
            } else if at < along(start.0) {
                start = end_of_second;
            }
        }
    } else {
        let far = ends(&second)[1 - near_second];
        if near_first == 1 {
            end = far;
        } else {
            start = far;
        }
    }
    // `keep`'s way, unless only the other wall has meshes and runs the other way.
    if reversed && meshed(other) {
        (start, end) = (end, start);
    }
    let wall = &mut level.walls[kept];
    (wall.start, wall.height_start) = start;
    (wall.end, wall.height_end) = end;
    wall.apex = None;
    // Merged by the user, it closes no gable Close the gables would give back.
    wall.closes = None;
    let merged_wall = wall.clone();
    rehome(level, &[first, second], &merged_wall);
    crate::cleanup::unbind(level, other);
    level.walls.remove(merged);
    Ok("merge walls".to_owned())
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use crate::edit::tests::ground;
    use crate::edit::{AxisEnd, Edit, EditError, Element, History, LevelRef};
    use crate::id::Id;
    use crate::model::Project;
    use crate::sample;
    use crate::units::Length;

    #[test]
    fn the_first_floor_s_walls_line_up_on_the_ground_floor_s_in_one_undoable_edit() {
        let mut house = sample::house();
        // The first floor's east wall 2 cm off the ground floor's, as LH3D leaves walls.
        let east = house.storeys[1].level.walls[1].id;
        let upper = LevelRef::Storey(house.storeys[1].id);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level: upper,
                    id: east,
                    by: DVec2::new(0.02, 0.0),
                },
            )
            .unwrap();
        let moved = house.clone();
        let align = Edit::AlignWithBelow {
            storey: house.storeys[1].id,
        };
        assert_eq!(align.levels(), vec![upper]);
        history.apply(&mut house, &align).unwrap();
        let wall = house.storeys[1].level.wall(east).unwrap();
        assert!((wall.start.x - 9.0).abs() < 1e-9 && (wall.end.x - 9.0).abs() < 1e-9);
        history.undo(&mut house);
        assert_eq!(house, moved);
        // The ground floor has none below it.
        let ground = Edit::AlignWithBelow {
            storey: house.storeys[0].id,
        };
        assert_eq!(
            history.apply(&mut house, &ground),
            Err(EditError::NoStoreyBelow)
        );
    }

    #[test]
    fn a_wall_chosen_lines_up_on_the_storey_below_in_one_undoable_edit() {
        let mut house = sample::house();
        let storey = house.storeys[1].id;
        // The first floor's east wall moved 20 cm inside the ground floor's, its neighbours with it: beyond the
        // storey's reach.
        let east = house.storeys[1].level.walls[1].id;
        let mut history = History::default();
        let level = LevelRef::Storey(storey);
        let by = DVec2::new(-0.2, 0.0);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: east,
                    by,
                },
            )
            .unwrap();
        let off = house.clone();
        let align = Edit::AlignWallWithBelow { storey, wall: east };
        assert_eq!(align.levels(), vec![LevelRef::Storey(storey)]);
        history.apply(&mut house, &align).unwrap();
        let wall = house.storeys[1].level.wall(east).unwrap();
        assert!((wall.start.x - 9.0).abs() < 1e-9 && (wall.end.x - 9.0).abs() < 1e-9);
        history.undo(&mut house);
        assert_eq!(house, off);
        // Farther than a chosen wall's reach, nothing below to line up on.
        let wall = house.storeys[1].level.walls[1].clone();
        house.storeys[1].level.walls[1] = crate::model::Wall {
            start: wall.start - DVec2::new(0.3, 0.0),
            end: wall.end - DVec2::new(0.3, 0.0),
            ..wall
        };
        assert_eq!(
            history.apply(&mut house, &align),
            Err(EditError::NoWallBelow)
        );
        let ground = Edit::AlignWallWithBelow {
            storey: house.storeys[0].id,
            wall: house.storeys[0].level.walls[0].id,
        };
        assert_eq!(
            history.apply(&mut house, &ground),
            Err(EditError::NoStoreyBelow)
        );
    }

    #[test]
    fn a_wall_chosen_that_would_overlap_another_or_is_missing_is_refused() {
        let mut house = sample::house();
        let storey = house.storeys[1].id;
        // A 6 cm lining against the first floor's south wall's inner face (y = 0.125): over the ground floor's south
        // wall's axis, within reach, it would lie inside the wall it lines.
        let mut lining = house.storeys[1].level.walls[0].clone();
        (lining.id, lining.start, lining.end) = (
            house.fresh_id(),
            DVec2::new(2.0, 0.155),
            DVec2::new(6.0, 0.155),
        );
        lining.thickness = Length::metres(0.06);
        let wall = lining.id;
        house.storeys[1].level.walls.push(lining);
        let before = house.clone();
        let mut history = History::default();
        assert_eq!(
            history.apply(&mut house, &Edit::AlignWallWithBelow { storey, wall }),
            Err(EditError::CannotAlign)
        );
        assert_eq!(house, before);
        let missing = Id::from_u128(u128::MAX);
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::AlignWallWithBelow {
                    storey,
                    wall: missing
                }
            ),
            Err(EditError::NoElement(missing))
        );
    }

    #[test]
    fn a_wall_split_keeps_its_openings_on_their_sides() {
        // The south wall, 9 m, its door from 1.0 to 1.93; cut at 4 m.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].clone();
        let door = house.storeys[0].level.openings[0].id;
        let new = Id::from_u128(0xc0_0001);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let ground_level = &house.storeys[0].level;
        let first = ground_level.wall(south.id).unwrap();
        let second = ground_level.wall(new).unwrap();
        assert_eq!(
            (first.start, first.end),
            (south.start, DVec2::new(4.0, 0.0))
        );
        assert_eq!(
            (second.start, second.end),
            (DVec2::new(4.0, 0.0), south.end)
        );
        assert_eq!(
            (second.thickness, second.materials),
            (south.thickness, south.materials)
        );
        // The door on the first, where it was; a window after the cut goes to the second, from its start.
        let held = ground_level.openings.iter().find(|o| o.id == door).unwrap();
        assert_eq!(held.wall, south.id);
        let mut house = sample::house();
        let mut window = house.storeys[0].level.openings[1].clone();
        window.id = Id::from_u128(0xc0_0002);
        window.wall = south.id;
        window.position = Length::metres(6.0);
        house.storeys[0].level.openings.push(window.clone());
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let moved = house.storeys[0]
            .level
            .openings
            .iter()
            .find(|o| o.id == window.id)
            .unwrap();
        assert_eq!((moved.wall, moved.position), (new, Length::metres(2.0)));
        // Its end's dimension binding follows the end, onto the second wall.
        let bound = &house.storeys[0].level.measurements[0].bindings;
        assert_eq!(bound[1].map(|b| (b.element, b.point)), Some((new, 1)));
        assert_eq!(house.validate(), Vec::new());
        // Undone whole.
        let mut house = sample::house();
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        history.undo(&mut house);
        assert_eq!(house, sample::house());
    }

    /// A gable's wall 6 m long along `x`, from 0.5 m at its ends up to 2.5 m at its middle, its apex.
    fn gable() -> crate::model::Wall {
        crate::model::Wall {
            id: Id::from_u128(0xa9e),
            start: DVec2::ZERO,
            end: DVec2::new(6.0, 0.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(0.5),
            height_end: Length::metres(0.5),
            materials: crate::model::WallMaterials::default(),
            apex: Some(crate::model::Apex {
                along: Length::metres(3.0),
                height: Length::metres(2.5),
            }),
            closes: None,
            roof: None,
        }
    }

    #[test]
    fn a_wall_s_apex_goes_with_its_part_keeps_its_place_and_is_no_merge() {
        let level = |walls: Vec<crate::model::Wall>| crate::model::Level {
            walls,
            ..crate::model::Level::default()
        };
        let new = Id::from_u128(0xa9f);
        // Cut after it: the first part keeps it, the cut on the fall from it.
        let mut cut = level(vec![gable()]);
        super::split_wall(&mut cut, gable().id, Length::metres(4.0), new).unwrap();
        let (first, second) = (cut.wall(gable().id).unwrap(), cut.wall(new).unwrap());
        assert_eq!(first.apex, gable().apex);
        assert_eq!(second.apex, None);
        assert!((first.height_end.in_metres() - (2.5 - 2.0 / 3.0)).abs() < 1e-12);
        assert_eq!(second.height_start, first.height_end);
        // Cut before it: the second part takes it, measured from its own start.
        let mut cut = level(vec![gable()]);
        super::split_wall(&mut cut, gable().id, Length::metres(2.0), new).unwrap();
        assert_eq!(cut.wall(gable().id).unwrap().apex, None);
        let second = cut.wall(new).unwrap();
        assert_eq!(
            second.apex.map(|apex| apex.along),
            Some(Length::metres(1.0))
        );
        // Cut at it: neither keeps it, both tops meeting there.
        let mut cut = level(vec![gable()]);
        super::split_wall(&mut cut, gable().id, Length::metres(3.0), new).unwrap();
        assert!(cut.walls.iter().all(|w| w.apex.is_none()));
        assert!(cut.walls.iter().all(|w| w.tops().1 == Length::metres(2.5)));
        // Its start moved back a metre: the apex stays where it is in plan, 4 m from the new start.
        let mut moved = level(vec![gable()]);
        super::move_wall(&mut moved, 0, DVec2::new(-1.0, 0.0), DVec2::ZERO);
        assert_eq!(
            moved.walls[0].apex.map(|apex| apex.along),
            Some(Length::metres(4.0))
        );
        // Its ends placed by the cleanup: the same.
        let mut placed = level(vec![gable()]);
        crate::cleanup::place(&mut placed, 0, DVec2::new(1.0, 0.0), DVec2::new(6.0, 0.0));
        assert_eq!(
            placed.walls[0].apex.map(|apex| apex.along),
            Some(Length::metres(2.0))
        );
        // A wall in line beyond it: not merged unforced, its top turning; forced, the apex goes.
        let beyond = crate::model::Wall {
            id: new,
            start: DVec2::new(6.0, 0.0),
            end: DVec2::new(8.0, 0.0),
            apex: None,
            ..gable()
        };
        let closing = crate::model::Wall {
            closes: Some(crate::model::Closing {
                roof: Id::from_u128(0x500),
                raised: None,
            }),
            ..gable()
        };
        let mut pair = level(vec![closing, beyond]);
        assert_eq!(
            super::merge_walls(&mut pair, gable().id, new, false),
            Err(EditError::TopsDiffer)
        );
        super::merge_walls(&mut pair, gable().id, new, true).unwrap();
        assert_eq!(pair.walls.len(), 1);
        assert_eq!(pair.walls[0].apex, None);
        assert_eq!(
            pair.walls[0].closes, None,
            "merged by the user: no longer the closing's"
        );
    }

    #[test]
    fn a_wall_split_takes_its_heights_along_a_slope_and_keeps_its_marks() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let new = Id::from_u128(0xc0_0001);
        // A top sloping from 2.0 m to 2.9 m over its 9 m; hidden.
        let wall = &mut house.storeys[0].level.walls[0];
        (wall.height_start, wall.height_end) = (Length::metres(2.0), Length::metres(2.9));
        house.storeys[0].level.hidden.insert(south);
        // An opening ending exactly at the cut stays on the first part.
        let door = house.storeys[0].level.openings[0].extent().unwrap();
        let at = door.start + door.width;
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at,
                    new,
                },
            )
            .unwrap();
        let ground_level = &house.storeys[0].level;
        let (first, second) = (
            ground_level.wall(south).unwrap(),
            ground_level.wall(new).unwrap(),
        );
        let height = 2.0 + 0.9 * at.in_metres() / 9.0;
        assert!((first.height_end.in_metres() - height).abs() < 1e-12);
        assert!((second.height_start.in_metres() - height).abs() < 1e-12);
        assert_eq!(second.height_end, Length::metres(2.9));
        assert!(ground_level.hidden.contains(&new), "hidden as the wall was");
        assert_eq!(ground_level.openings[0].wall, south);
        // An opening beginning exactly at the cut goes to the second part, from its start.
        let mut house = sample::house();
        let door = house.storeys[0].level.openings[0].extent().unwrap();
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: door.start,
                    new,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert_eq!(moved.wall, new);
        assert!(moved.extent().unwrap().start.in_metres().abs() < 1e-12);
        // A cut at an end, or past it: refused.
        for at in [0.0, 9.0, -0.1, 9.1] {
            let mut house = sample::house();
            let edit = Edit::SplitWall {
                level,
                wall: south,
                at: Length::metres(at),
                new,
            };
            assert_eq!(
                History::default().apply(&mut house, &edit),
                Err(EditError::CutAtEnd),
                "at {at}"
            );
        }
    }

    #[test]
    fn a_cut_through_an_opening_is_refused() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let door = house.storeys[0].level.openings[0].id;
        let new = Id::from_u128(0xc0_0001);
        assert_eq!(
            History::default().apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(1.5),
                    new
                }
            ),
            Err(EditError::CutThroughOpening(door))
        );
        assert_eq!(house, sample::house());
    }

    #[test]
    fn two_walls_in_line_merge_into_one() {
        // The north wall, from (9, 7) to (0, 7), cut at x = 4, then merged back: the level as it was.
        let mut house = sample::house();
        let level = ground(&house);
        let before = house.storeys[0].level.clone();
        let north = before.walls[2].id;
        let new = Id::from_u128(0xd1_0001);
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: north,
            at: Length::metres(5.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: north,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level, before);
        // Merged the other way round: one wall over both, the second part's identifier kept, the openings where they
        // were in plan.
        let mut house = sample::house();
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: new,
                    other: north,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        assert_eq!(after.walls.len(), before.walls.len());
        let merged = after.wall(new).unwrap();
        let original = before.wall(north).unwrap();
        assert!(
            merged.start.distance(original.start) < 1e-9
                && merged.end.distance(original.end) < 1e-9,
            "{merged:?}"
        );
        let place = |level: &crate::model::Level, opening: &crate::model::Opening| {
            let wall = level.wall(opening.wall).unwrap();
            wall.start + wall.direction() * opening.position.in_metres()
        };
        for opening in before.openings.iter().filter(|o| o.wall == north) {
            let moved = after.openings.iter().find(|o| o.id == opening.id).unwrap();
            assert_eq!(moved.wall, new);
            assert!(place(after, moved).distance(place(&before, opening)) < 1e-9);
        }
    }

    #[test]
    fn a_wall_running_the_other_way_merges_with_its_doors_turned() {
        use crate::model::{FillingKind, Opening};
        // The south wall, from (0, 0) to (9, 0), cut at 4 m; its eastern part drawn again from (9, 0) back to (4, 0),
        // a door on it 1.5 m from (9, 0).
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0003), Id::from_u128(0xd1_0004));
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: south,
            at: Length::metres(4.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        let level_now = &house.storeys[0].level;
        assert!(
            level_now.openings.iter().all(|o| o.wall != new),
            "no opening east of x = 4"
        );
        let mut back = level_now.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        (back.height_start, back.height_end) = (back.height_end, back.height_start);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(back.clone())),
                },
            )
            .unwrap();
        let placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let merged = after.wall(south).unwrap();
        assert!(
            merged.end.distance(glam::DVec2::new(9.0, 0.0)) < 1e-9,
            "{merged:?}"
        );
        let moved = after.openings.iter().find(|o| o.id == door).unwrap();
        let middle = |wall: &crate::model::Wall, opening: &Opening| {
            let extent = opening.extent().unwrap();
            wall.start + wall.direction() * (extent.start + extent.width / 2.0).in_metres()
        };
        assert!(middle(merged, moved).distance(glam::DVec2::new(7.5, 0.0)) < 1e-9);
        assert_ne!(
            moved.filling.leaf.hinges, placed.filling.leaf.hinges,
            "turned with its wall"
        );
    }

    #[test]
    fn a_merge_keeps_every_opening_where_it_is_in_plan() {
        use crate::model::Opening;
        // The south wall, from (0, 0) to (9, 0), with its door, cut at 4 m; the eastern part kept, the western one
        // merged into it: the kept wall's start goes back 4 m, the door stays where it was in plan.
        let mut house = sample::house();
        let level = ground(&house);
        let before = house.storeys[0].level.clone();
        let south = before.walls[0].id;
        let new = Id::from_u128(0xd1_0005);
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: south,
            at: Length::metres(4.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: new,
                    other: south,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let place = |level: &crate::model::Level, opening: &Opening| {
            let wall = level.wall(opening.wall).unwrap();
            wall.start + wall.direction() * opening.position.in_metres()
        };
        let doors: Vec<&Opening> = before.openings.iter().filter(|o| o.wall == south).collect();
        assert!(!doors.is_empty(), "the south wall holds the door");
        for opening in doors {
            let moved = after.openings.iter().find(|o| o.id == opening.id).unwrap();
            assert_eq!(moved.wall, new);
            assert!(place(after, moved).distance(place(&before, opening)) < 1e-9);
            assert_eq!(moved.filling, opening.filling, "not turned");
        }
    }

    #[test]
    fn a_door_with_a_mesh_keeps_its_way_when_its_wall_is_merged() {
        use crate::model::{AssetRef, FillingKind, Opening};
        // As `a_wall_running_the_other_way_merges_with_its_doors_turned`, the door drawn by a mesh: the merged wall
        // runs the door's wall's way, the door not turned; the kept wall's door, meshless, turned instead.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0006), Id::from_u128(0xd1_0007));
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut back = house.storeys[0].level.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(back.clone())),
                },
            )
            .unwrap();
        let mut placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        placed.filling.asset = Some(AssetRef::Library("door".to_owned()));
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let merged = after.wall(south).unwrap();
        assert!(
            merged.start.distance(glam::DVec2::new(9.0, 0.0)) < 1e-9,
            "{merged:?}"
        );
        let moved = after.openings.iter().find(|o| o.id == door).unwrap();
        assert_eq!(moved.filling, placed.filling, "the meshed door not turned");
    }

    #[test]
    fn walls_with_meshes_running_opposite_ways_are_not_merged() {
        use crate::model::{AssetRef, FillingKind, Opening};
        // The south wall cut at 4 m, its eastern part drawn back, a door with a mesh on each part.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0006), Id::from_u128(0xd1_0007));
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut back = house.storeys[0].level.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        let mut placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        placed.filling.asset = Some(AssetRef::Library("door".to_owned()));
        for opening in &mut house.storeys[0].level.openings {
            if opening.wall == south {
                opening.filling.asset = Some(AssetRef::Library("door".to_owned()));
            }
        }
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(back.clone())),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: true
                }
            ),
            Err(EditError::MeshWouldTurn)
        );
    }

    #[test]
    fn a_forced_merge_neither_folds_nor_shortens_nor_leaves_a_wall_apart() {
        use crate::model::Wall;
        let house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].clone();
        let piece = |start: [f64; 2], end: [f64; 2]| Wall {
            id: Id::from_u128(0xd4_0001),
            start: DVec2::from(start),
            end: DVec2::from(end),
            ..south.clone()
        };
        let forced = |other: Wall| {
            let mut house = sample::house();
            house.storeys[0].level.walls.push(other);
            History::default().apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south.id,
                    other: Id::from_u128(0xd4_0001),
                    force: true,
                },
            )
        };
        // The south wall runs from (0, 0) to (9, 0): a piece within it, a wall folding back, a V of 40°.
        for other in [
            piece([7.0, 0.05], [8.5, 0.05]),
            piece([9.0, 0.0], [5.0, 0.5]),
            piece([9.0, 0.0], [6.70, -1.93]),
        ] {
            assert_eq!(
                forced(other.clone()),
                Err(EditError::TooFarToMerge),
                "{other:?}"
            );
        }
        // Cut at 4 m, its eastern part 5 cm off: merged, forced; with a partition standing at the joint, refused.
        let mut house = sample::house();
        let mut history = History::default();
        let new = Id::from_u128(0xd4_0002);
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut part = house.storeys[0].level.wall(new).unwrap().clone();
        part.start.y += 0.05;
        part.end.y += 0.05;
        part.thickness = Length::metres(0.3);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(part)),
                },
            )
            .unwrap();
        let merge = Edit::MergeWalls {
            level,
            keep: south.id,
            other: new,
            force: true,
        };
        let mut free = house.clone();
        History::default().apply(&mut free, &merge).unwrap();
        let merged = free.storeys[0].level.wall(south.id).unwrap();
        assert_eq!(
            merged.thickness, south.thickness,
            "the kept wall's thickness"
        );
        assert!(
            merged.end.distance(DVec2::new(9.0, 0.05)) < 1e-9,
            "{merged:?}"
        );
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(Wall {
                        id: Id::from_u128(0xd4_0003),
                        start: DVec2::new(4.0, 0.0),
                        end: DVec2::new(4.0, 3.0),
                        ..south.clone()
                    })),
                },
            )
            .unwrap();
        assert_eq!(
            History::default().apply(&mut house, &merge),
            Err(EditError::JointHeld)
        );
    }

    #[test]
    fn walls_out_of_line_merge_only_when_forced() {
        use crate::model::Wall;
        let mut house = sample::house();
        let level = ground(&house);
        let north = house.storeys[0].level.walls[2].id;
        let new = Id::from_u128(0xd1_0008);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: north,
                    at: Length::metres(5.0),
                    new,
                },
            )
            .unwrap();
        // The western part's far end 5 cm off the line.
        let part = house.storeys[0].level.wall(new).unwrap().clone();
        let skewed = Wall {
            end: part.end + glam::DVec2::new(0.0, 0.05),
            ..part.clone()
        };
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(skewed.clone())),
                },
            )
            .unwrap();
        let merge = |house: &mut Project, keep: Id, other: Id, force: bool| {
            History::default().apply(
                house,
                &Edit::MergeWalls {
                    level,
                    keep,
                    other,
                    force,
                },
            )
        };
        assert_eq!(
            merge(&mut house.clone(), north, new, false),
            Err(EditError::WallsNotInLine)
        );
        let mut forced = house.clone();
        merge(&mut forced, north, new, true).unwrap();
        let merged = forced.storeys[0].level.wall(north).unwrap();
        assert!(merged.end.distance(skewed.end) < 1e-9, "{merged:?}");
        // In line, but its top lower where they meet: refused, unless forced.
        let low = Wall {
            height_start: Length::metres(2.0),
            ..part
        };
        let mut stepped = house.clone();
        History::default()
            .apply(
                &mut stepped,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(low)),
                },
            )
            .unwrap();
        assert_eq!(
            merge(&mut stepped.clone(), north, new, false),
            Err(EditError::TopsDiffer)
        );
        merge(&mut stepped, north, new, true).unwrap();
        // Forced or not, the south wall with the north one (7 m apart), or with the east one (a quarter turn): no.
        let walls: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        assert_eq!(
            merge(&mut house.clone(), walls[0], north, true),
            Err(EditError::TooFarToMerge)
        );
        assert_eq!(
            merge(&mut house.clone(), walls[0], walls[1], true),
            Err(EditError::TooFarToMerge)
        );
    }

    #[test]
    fn walls_in_line_merge_whichever_is_kept() {
        use crate::model::{Wall, WallMaterials};
        // A short wall turned half a degree, then a long one on from it along its end's line: in line measured from
        // the long one, though not from the short one's.
        let wall = |n: u128, start: [f64; 2], end: [f64; 2]| Wall {
            id: Id::from_u128(n),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: Length::metres(0.1),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        };
        let tilt = 0.5 * 0.5f64.to_radians().tan();
        let (short, long) = (0xd2_0001, 0xd2_0002);
        for (keep, other) in [(short, long), (long, short)] {
            let mut house = sample::house();
            let level = ground(&house);
            let walls = &mut house.storeys[0].level.walls;
            walls.push(wall(short, [2.0, -2.0], [2.5, -2.0 + tilt]));
            walls.push(wall(long, [2.5, -2.0 + tilt], [12.5, -2.0 + tilt]));
            let edit = Edit::MergeWalls {
                level,
                keep: Id::from_u128(keep),
                other: Id::from_u128(other),
                force: false,
            };
            History::default().apply(&mut house, &edit).unwrap();
            let merged = house.storeys[0]
                .level
                .wall(Id::from_u128(keep))
                .unwrap()
                .clone();
            let ends = [merged.start, merged.end];
            let expected = [DVec2::new(2.0, -2.0), DVec2::new(12.5, -2.0 + tilt)];
            assert!(
                expected
                    .iter()
                    .all(|e| ends.iter().any(|end| end.distance(*e) < 1e-9)),
                "{merged:?}"
            );
        }
    }

    #[test]
    fn walls_not_in_line_end_to_end_or_alike_are_not_merged() {
        let mut house = sample::house();
        let level = ground(&house);
        let walls: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        let merge = |house: &mut Project, keep: Id, other: Id| {
            History::default().apply(
                house,
                &Edit::MergeWalls {
                    level,
                    keep,
                    other,
                    force: false,
                },
            )
        };
        // The south and east walls meet at a corner; the south and north ones are parallel, 7 m apart.
        assert_eq!(
            merge(&mut house, walls[0], walls[1]),
            Err(EditError::WallsNotInLine)
        );
        assert_eq!(
            merge(&mut house, walls[0], walls[2]),
            Err(EditError::WallsNotInLine)
        );
        assert_eq!(
            merge(&mut house, walls[0], walls[0]),
            Err(EditError::SameWall)
        );
        // Cut, then one part thickened: refused.
        let new = Id::from_u128(0xd1_0002);
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: walls[0],
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut thick = house.storeys[0].level.wall(new).unwrap().clone();
        thick.thickness = Length::metres(0.3);
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(thick)),
                },
            )
            .unwrap();
        assert_eq!(
            merge(&mut house, walls[0], new),
            Err(EditError::ThicknessDiffers)
        );
    }

    #[test]
    fn a_wall_moved_carries_its_openings() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let by = DVec2::new(0.3, -0.2);
        History::default()
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.wall,
                    by,
                },
            )
            .unwrap();
        // Along its wall where it was, the wall having moved: in plan, moved with it.
        let moved = &house.storeys[0].level.openings[0];
        assert_eq!((moved.wall, moved.position), (door.wall, door.position));
        let wall = house.storeys[0].level.wall(door.wall).unwrap();
        let before = sample::house().storeys[0]
            .level
            .wall(door.wall)
            .unwrap()
            .start;
        assert!((wall.start - before - by).length() < 1e-12);
    }

    #[test]
    fn a_moved_end_carries_the_walls_joined_to_it() {
        // The sample's ground floor: four outer walls in a ring, south first, and a partition standing on the south
        // and north walls (a T at each end).
        let mut house = sample::house();
        let level = ground(&house);
        let walls = house.storeys[0].level.walls.clone();
        let (south, east, partition) = (&walls[0], &walls[1], &walls[4]);
        let window = house.storeys[0].level.openings[1].clone();
        assert_eq!(window.wall, east.id);
        let by = DVec2::new(0.5, 0.2);
        let edit = Edit::MoveWallEnd {
            level,
            wall: south.id,
            end: AxisEnd::End,
            to: south.end + by,
        };
        History::default().apply(&mut house, &edit).unwrap();
        let after = &house.storeys[0].level.walls;
        // The east wall's start, at the moved end's node, moves with it: the corner holds.
        assert_eq!(after[1].start, east.start + by);
        assert_eq!(after[1].end, east.end);
        // The partition's start, standing on the south wall at 5.7 m of its 9, moves as that point of its axis does.
        let along =
            (partition.start - south.start).dot(south.direction()) / south.length().in_metres();
        assert!((after[4].start - (partition.start + by * along)).length() < 1e-12);
        assert_eq!(after[4].end, partition.end);
        // The west and north walls are not joined to the end moved.
        assert_eq!(after[2], walls[2]);
        assert_eq!(after[3], walls[3]);
        // The east wall's window keeps its distance from the east wall's end, which stayed.
        let grown = after[1].length() - east.length();
        let moved = &house.storeys[0].level.openings[1];
        assert!((moved.position - window.position - grown).in_metres().abs() < 1e-12);
        // Every wall still joined: each has its footprint, the ring closed.
        assert_eq!(crate::plan::footprints(after).len(), after.len());
        // A wall moved whole carries both of its nodes and what stands on it.
        let mut house = sample::house();
        let by = DVec2::new(0.0, -0.4);
        let edit = Edit::Move {
            level,
            id: south.id,
            by,
        };
        History::default().apply(&mut house, &edit).unwrap();
        let after = &house.storeys[0].level.walls;
        assert_eq!(after[0].start, south.start + by);
        assert_eq!(after[1].start, east.start + by);
        assert_eq!(after[3].end, walls[3].end + by);
        assert_eq!(after[4].start, partition.start + by);
        assert_eq!(after[2], walls[2]);
        // The south wall's door moves with it, where it was along it; the east wall's window keeps its distance
        // from the east wall's end, which stayed.
        let door = &house.storeys[0].level.openings[0];
        assert_eq!(door.wall, south.id);
        assert_eq!(
            door.position,
            sample::house().storeys[0].level.openings[0].position
        );
        let grown = house.storeys[0].level.walls[1].length() - east.length();
        let moved = &house.storeys[0].level.openings[1];
        assert!((moved.position - window.position - grown).in_metres().abs() < 1e-12);
    }

    #[test]
    fn a_wall_s_openings_keep_their_distance_from_the_end_that_stays() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        // The start pulled back by a metre: the door stays where it was in plan.
        let to = wall.start - wall.direction();
        let edit = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::Start,
            to,
        };
        history.apply(&mut house, &edit).unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(1.0))
                .in_metres()
                .abs()
                < 1e-12
        );
        // The end pushed on: nothing moves.
        let to = wall.end + wall.direction();
        let edit = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to,
        };
        let before = house.storeys[0].level.openings[0].position;
        history.apply(&mut house, &edit).unwrap();
        assert_eq!(house.storeys[0].level.openings[0].position, before);
    }
}
