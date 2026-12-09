//! A surface's material set (lot 9k, journal/D-009, R-new-materials): one surface of one element, its other
//! surfaces and its shape left as they were.

use crate::id::Id;
use crate::model::{Level, MaterialSlot, Project, SheetFace, StairFace, Wall, WallFace};

use super::{EditError, LevelRef, level_of, level_of_mut};

/// The material the surface `slot` of `level` names now, `None` where the front end's palette colours it.
///
/// # Errors
///
/// The level, the element or the roof's side `slot` names is not in the project, or the level has no floor slab.
pub fn material_of(
    project: &Project,
    level: LevelRef,
    slot: MaterialSlot,
) -> Result<Option<Id>, EditError> {
    if let MaterialSlot::Slab(face) = slot {
        let LevelRef::Storey(storey) = level else {
            return Err(EditError::NoFloorSlab);
        };
        let storey = project
            .storeys
            .iter()
            .find(|s| s.id == storey)
            .ok_or(EditError::NoLevel)?;
        let materials = storey
            .floor
            .as_ref()
            .ok_or(EditError::NoFloorSlab)?
            .materials;
        return Ok(match face {
            SheetFace::Top => materials.top,
            SheetFace::Under => materials.under,
            SheetFace::Edge => materials.edge,
        });
    }
    let level = level_of(project, level).ok_or(EditError::NoLevel)?;
    let wall = |id: Id| level.wall(id).ok_or(EditError::NoElement(id));
    match slot {
        MaterialSlot::WallFace { wall: id, face } => {
            let materials = wall(id)?.materials;
            Ok(match face {
                WallFace::Left => materials.left,
                WallFace::Right => materials.right,
            })
        }
        MaterialSlot::WallTop { wall: id } => Ok(wall(id)?.materials.top),
        MaterialSlot::Floor { room } => level
            .rooms
            .iter()
            .find(|r| r.id == room)
            .map(|room| room.floor)
            .ok_or(EditError::NoElement(room)),
        MaterialSlot::RoofSide { roof, side, face } => {
            let materials = level
                .roofs
                .iter()
                .find(|r| r.id == roof)
                .and_then(|r| r.sides.get(side))
                .ok_or(EditError::NoElement(roof))?
                .materials;
            Ok(match face {
                SheetFace::Top => materials.top,
                SheetFace::Under => materials.under,
                SheetFace::Edge => materials.edge,
            })
        }
        MaterialSlot::Stair { stair, face } => {
            let materials = level
                .stairs
                .iter()
                .find(|s| s.id == stair)
                .ok_or(EditError::NoElement(stair))?
                .materials;
            Ok(match face {
                StairFace::Treads => materials.treads,
                StairFace::Risers => materials.risers,
                StairFace::Sides => materials.sides,
            })
        }
        MaterialSlot::Slab(_) => unreachable!("a slab's surface is its storey's, handled above"),
    }
}

/// Sets the material of the surface `slot` of `level`; names what it did.
pub(super) fn set_material(
    project: &mut Project,
    level: LevelRef,
    slot: MaterialSlot,
    material: Option<Id>,
) -> Result<String, EditError> {
    if let Some(id) = material
        && project.material(id).is_none()
    {
        return Err(EditError::NoMaterial(id));
    }
    *held(project, level, slot)? = material;
    let what = match slot {
        MaterialSlot::WallFace { .. } => "a wall face's",
        MaterialSlot::WallTop { .. } => "a wall top's",
        MaterialSlot::Floor { .. } => "a room's floor's",
        MaterialSlot::Slab(_) => "the floor slab's",
        MaterialSlot::RoofSide { .. } => "a roof side's",
        MaterialSlot::Stair { .. } => "a stair's",
    };
    Ok(format!("set {what} material"))
}

/// Where the surface `slot` of `level` keeps its material.
fn held(
    project: &mut Project,
    level: LevelRef,
    slot: MaterialSlot,
) -> Result<&mut Option<Id>, EditError> {
    if let MaterialSlot::Slab(face) = slot {
        let LevelRef::Storey(storey) = level else {
            return Err(EditError::NoFloorSlab);
        };
        let storey = project
            .storeys
            .iter_mut()
            .find(|s| s.id == storey)
            .ok_or(EditError::NoLevel)?;
        let materials = &mut storey
            .floor
            .as_mut()
            .ok_or(EditError::NoFloorSlab)?
            .materials;
        return Ok(match face {
            SheetFace::Top => &mut materials.top,
            SheetFace::Under => &mut materials.under,
            SheetFace::Edge => &mut materials.edge,
        });
    }
    let level = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
    match slot {
        MaterialSlot::WallFace { wall, face } => {
            let materials = &mut wall_of(level, wall)?.materials;
            Ok(match face {
                WallFace::Left => &mut materials.left,
                WallFace::Right => &mut materials.right,
            })
        }
        MaterialSlot::WallTop { wall } => Ok(&mut wall_of(level, wall)?.materials.top),
        MaterialSlot::Floor { room } => level
            .rooms
            .iter_mut()
            .find(|r| r.id == room)
            .map(|room| &mut room.floor)
            .ok_or(EditError::NoElement(room)),
        MaterialSlot::RoofSide { roof, side, face } => {
            let materials = &mut level
                .roofs
                .iter_mut()
                .find(|r| r.id == roof)
                .and_then(|r| r.sides.get_mut(side))
                .ok_or(EditError::NoElement(roof))?
                .materials;
            Ok(match face {
                SheetFace::Top => &mut materials.top,
                SheetFace::Under => &mut materials.under,
                SheetFace::Edge => &mut materials.edge,
            })
        }
        MaterialSlot::Stair { stair, face } => {
            let materials = &mut level
                .stairs
                .iter_mut()
                .find(|s| s.id == stair)
                .ok_or(EditError::NoElement(stair))?
                .materials;
            Ok(match face {
                StairFace::Treads => &mut materials.treads,
                StairFace::Risers => &mut materials.risers,
                StairFace::Sides => &mut materials.sides,
            })
        }
        MaterialSlot::Slab(_) => unreachable!("a slab's surface is its storey's, handled above"),
    }
}

/// The wall `id` of `level`.
fn wall_of(level: &mut Level, id: Id) -> Result<&mut Wall, EditError> {
    level
        .walls
        .iter_mut()
        .find(|w| w.id == id)
        .ok_or(EditError::NoElement(id))
}

#[cfg(test)]
mod tests {
    use super::super::tests::ground;
    use super::super::{Edit, EditError, History, LevelRef};
    use super::material_of;
    use crate::id::Id;
    use crate::model::{MaterialSlot, SheetFace, WallFace};
    use crate::sample;
    use glam::DVec2;

    #[test]
    fn a_stair_s_treads_take_a_material_undone_alone() {
        // Lot 9k's picker on 9m's stairs, at landing.
        use crate::model::{Flight, Stair, StairFace, StairMaterials, StairShape};
        use crate::units::{Angle, Length};
        let mut house = sample::house();
        let level = ground(&house);
        let stair = Id::from_u128(0x5_7a1);
        house.storeys[0].level.stairs.push(Stair {
            id: stair,
            name: String::new(),
            start: DVec2::new(1.0, 3.0),
            direction: Angle::ZERO,
            shape: StairShape::Straight,
            flights: vec![Flight { risers: 15 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        });
        let before = house.clone();
        let oak = house.materials[0].id;
        let treads = MaterialSlot::Stair {
            stair,
            face: StairFace::Treads,
        };
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SetMaterial {
                    level,
                    slot: treads,
                    material: Some(oak),
                },
            )
            .unwrap();
        let materials = house.storeys[0].level.stairs[0].materials;
        assert_eq!((materials.treads, materials.risers), (Some(oak), None));
        assert_eq!(material_of(&house, level, treads), Ok(Some(oak)));
        history.undo(&mut house);
        assert_eq!(house, before);
    }

    #[test]
    fn a_material_set_on_a_wall_face_is_undone_alone() {
        let mut house = sample::house();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let tiles = house.materials[4].id;
        let mut history = History::default();
        // An edit before it, kept by its undo.
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by: DVec2::new(0.0, 0.1),
                },
            )
            .unwrap();
        let moved = house.clone();
        let right = MaterialSlot::WallFace {
            wall,
            face: WallFace::Right,
        };
        let set = Edit::SetMaterial {
            level,
            slot: right,
            material: Some(tiles),
        };
        history.apply(&mut house, &set).unwrap();
        let after = house.storeys[0].level.walls[0].materials;
        assert_eq!(after.right, Some(tiles));
        let before = moved.storeys[0].level.walls[0].materials;
        assert_eq!(
            (after.left, after.top, after.ends),
            (before.left, before.top, before.ends),
            "its other surfaces as they were"
        );
        assert_eq!(material_of(&house, level, right), Ok(Some(tiles)));
        assert_eq!(history.undo_name(), Some("set a wall face's material"));
        history.undo(&mut house);
        assert_eq!(house, moved, "the material alone taken back");
        history.redo(&mut house);
        assert_eq!(house.storeys[0].level.walls[0].materials.right, Some(tiles));
        // Taken off: the palette's again.
        history
            .apply(
                &mut house,
                &Edit::SetMaterial {
                    level,
                    slot: right,
                    material: None,
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.walls[0].materials.right, None);
        // A material the project does not hold, a wall it does not hold: refused, nothing changed.
        let nothing = Id::from_u128(999_999);
        let held = house.clone();
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::SetMaterial {
                    level,
                    slot: right,
                    material: Some(nothing),
                },
            ),
            Err(EditError::NoMaterial(nothing))
        );
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::SetMaterial {
                    level,
                    slot: MaterialSlot::WallTop { wall: nothing },
                    material: Some(tiles),
                },
            ),
            Err(EditError::NoElement(nothing))
        );
        assert_eq!(house, held);
    }

    #[test]
    fn every_kind_of_surface_takes_its_material() {
        let mut house = sample::house();
        let level = ground(&house);
        let ground_floor = &house.storeys[0].level;
        let (wall, floor) = (ground_floor.walls[1].id, ground_floor.rooms[0].id);
        let roof = house.storeys[1].level.roofs[0].id;
        let upper = LevelRef::Storey(house.storeys[1].id);
        let tiles = house.materials[4].id;
        let slots = [
            (level, MaterialSlot::WallTop { wall }),
            (level, MaterialSlot::Floor { room: floor }),
            (level, MaterialSlot::Slab(SheetFace::Top)),
            (level, MaterialSlot::Slab(SheetFace::Under)),
            (level, MaterialSlot::Slab(SheetFace::Edge)),
            (
                upper,
                MaterialSlot::RoofSide {
                    roof,
                    side: 1,
                    face: SheetFace::Edge,
                },
            ),
        ];
        for (level, slot) in slots {
            let mut history = History::default();
            let before = house.clone();
            history
                .apply(
                    &mut house,
                    &Edit::SetMaterial {
                        level,
                        slot,
                        material: Some(tiles),
                    },
                )
                .unwrap();
            assert_eq!(
                material_of(&house, level, slot),
                Ok(Some(tiles)),
                "{slot:?}"
            );
            history.undo(&mut house);
            assert_eq!(house, before, "{slot:?} undone");
        }
        let edge = &house.storeys[1].level.roofs[0].sides;
        let past = MaterialSlot::RoofSide {
            roof,
            side: edge.len(),
            face: SheetFace::Top,
        };
        assert_eq!(
            material_of(&house, upper, past),
            Err(EditError::NoElement(roof))
        );
        assert_eq!(
            material_of(&house, LevelRef::Site, MaterialSlot::Slab(SheetFace::Top)),
            Err(EditError::NoFloorSlab)
        );
    }
}
