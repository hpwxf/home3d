//! The history of edits (journal/D-009): undo, redo, a drag recorded as one edit.

use super::{Edit, EditError, LevelRef, Snapshot, apply, levels_of, snapshots_again, snapshots_of};
use crate::model::Project;

/// An edit recorded: its name and the levels it changed, before and after; for an edit of the storeys themselves,
/// every storey (journal/D-009, R22).
#[derive(Debug, Clone)]
struct Entry {
    name: String,
    before: Vec<Snapshot>,
    after: Vec<Snapshot>,
}

/// A drag under way: its last edit, its levels before it began, and after the last of its edits that applied.
#[derive(Debug, Clone)]
struct Drag {
    edit: Edit,
    name: String,
    before: Vec<Snapshot>,
    last: Vec<Snapshot>,
}

/// The edits applied to a project, to undo and redo them (journal/D-009).
#[derive(Debug, Clone, Default)]
pub struct History {
    done: Vec<Entry>,
    undone: Vec<Entry>,
    drag: Option<Drag>,
}

impl History {
    /// The most edits kept: the oldest is forgotten beyond.
    pub const DEPTH: usize = 200;

    /// Applies `edit` to `project` and records it; a new edit drops what could be redone. A drag under way is
    /// recorded first. The levels it changed, for the views to derive again: every level of the project after an edit
    /// of the storeys themselves ([`Edit::whole`]).
    ///
    /// # Errors
    ///
    /// As [`apply`]: nothing is recorded and the project is left as it was.
    pub fn apply(
        &mut self,
        project: &mut Project,
        edit: &Edit,
    ) -> Result<Vec<LevelRef>, EditError> {
        self.end_drag(project);
        let before = snapshots_of(project, edit)?;
        let name = apply(project, edit)?;
        let levels = levels_of(project, &before);
        self.record(project, name, before);
        Ok(levels)
    }

    /// Records an entry from `before` to the project as it is, unless nothing changed; whether it did.
    fn record(&mut self, project: &Project, name: String, before: Vec<Snapshot>) -> bool {
        let Ok(after) = snapshots_again(project, &before) else {
            return false;
        };
        if after == before {
            return false;
        }
        self.done.push(Entry {
            name,
            before,
            after,
        });
        if self.done.len() > Self::DEPTH {
            self.done.remove(0);
        }
        self.undone.clear();
        true
    }

    /// Takes back the last edit; the levels it changed, or `None` when there is nothing to undo. A drag under way is
    /// recorded first, and so taken back.
    pub fn undo(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        self.end_drag(project);
        let entry = self.done.pop()?;
        for snapshot in entry.before.clone() {
            snapshot.put_back(project);
        }
        let levels = levels_of(project, &entry.before);
        self.undone.push(entry);
        Some(levels)
    }

    /// Applies again the last edit undone; the levels it changed, or `None` when there is nothing to redo.
    pub fn redo(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        self.end_drag(project);
        let entry = self.undone.pop()?;
        for snapshot in entry.after.clone() {
            snapshot.put_back(project);
        }
        let levels = levels_of(project, &entry.after);
        self.done.push(entry);
        Some(levels)
    }

    /// What an undo would take back ("move a wall's end"), if anything.
    #[must_use]
    pub fn undo_name(&self) -> Option<&str> {
        self.done.last().map(|entry| entry.name.as_str())
    }

    /// What a redo would apply again, if anything.
    #[must_use]
    pub fn redo_name(&self) -> Option<&str> {
        self.undone.last().map(|entry| entry.name.as_str())
    }

    /// Shows `edit` as a drag's current state: applied from its levels as they were when the drag began, not recorded
    /// until [`History::end_drag`]. An edit of another element, another wall's end or other levels ends the drag under
    /// way first, and begins its own.
    ///
    /// # Errors
    ///
    /// As [`apply`]: the drag's last state that applied stays shown.
    pub fn drag(&mut self, project: &mut Project, edit: &Edit) -> Result<Vec<LevelRef>, EditError> {
        let same = |drag: &Drag| {
            drag.edit.same_gesture(edit)
                && drag.edit.levels() == edit.levels()
                && drag.edit.whole() == edit.whole()
        };
        if self.drag.as_ref().is_some_and(|drag| !same(drag)) {
            self.end_drag(project);
        }
        let drag = if let Some(drag) = self.drag.take() {
            drag
        } else {
            let before = snapshots_of(project, edit)?;
            Drag {
                edit: edit.clone(),
                name: String::new(),
                last: before.clone(),
                before,
            }
        };
        for snapshot in drag.before.clone() {
            snapshot.put_back(project);
        }
        match apply(project, edit) {
            Ok(name) => {
                let last = snapshots_again(project, &drag.before)?;
                let levels = levels_of(project, &drag.before);
                self.drag = Some(Drag {
                    edit: edit.clone(),
                    name,
                    last,
                    ..drag
                });
                Ok(levels)
            }
            Err(error) => {
                for snapshot in drag.last.clone() {
                    snapshot.put_back(project);
                }
                self.drag = Some(drag);
                Err(error)
            }
        }
    }

    /// Records the drag under way as one edit; the levels it changed, or `None` when it changed nothing (no drag, or
    /// every step refused).
    pub fn end_drag(&mut self, project: &Project) -> Option<Vec<LevelRef>> {
        let drag = self.drag.take()?;
        let levels = levels_of(project, &drag.before);
        self.record(project, drag.name, drag.before)
            .then_some(levels)
    }

    /// Drops the drag under way, its levels put back as they were before it; the levels it changed.
    pub fn cancel_drag(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        let drag = self.drag.take()?;
        for snapshot in drag.before.clone() {
            snapshot.put_back(project);
        }
        Some(levels_of(project, &drag.before))
    }

    /// Whether a drag is under way.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use crate::edit::tests::ground;
    use crate::edit::{AxisEnd, Edit, History};
    use crate::sample;
    use crate::units::Length;

    #[test]
    fn redo_gives_back_what_undo_took() {
        let mut house = sample::house();
        let mut history = History::default();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let edit = Edit::Move {
            level,
            id: wall,
            by: DVec2::new(0.0, 0.5),
        };
        history.apply(&mut house, &edit).unwrap();
        let moved = house.clone();
        history.undo(&mut house);
        assert_eq!(history.redo_name(), Some("move a wall"));
        assert_eq!(history.redo(&mut house), Some(vec![level]));
        assert_eq!(house, moved);
        assert_eq!(history.redo(&mut house), None);
    }

    #[test]
    fn an_edit_after_an_undo_drops_the_redo() {
        let mut house = sample::house();
        let mut history = History::default();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let by = DVec2::new(0.0, 0.5);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by,
                },
            )
            .unwrap();
        history.undo(&mut house);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by: -by,
                },
            )
            .unwrap();
        assert_eq!(history.redo_name(), None);
        assert_eq!(history.redo(&mut house), None);
    }

    #[test]
    fn a_drag_is_recorded_as_one_edit() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        for step in 1..=3 {
            let by = DVec2::new(0.0, 0.1 * f64::from(step));
            history
                .drag(
                    &mut house,
                    &Edit::Move {
                        level,
                        id: wall,
                        by,
                    },
                )
                .unwrap();
            assert!(history.dragging());
        }
        // Each step is applied from where the drag began, not on top of the last.
        let y =
            house.storeys[0].level.walls[0].start.y - original.storeys[0].level.walls[0].start.y;
        assert!((y - 0.3).abs() < 1e-12);
        assert_eq!(history.end_drag(&house), Some(vec![level]));
        assert_eq!(history.undo_name(), Some("move a wall"));
        history.undo(&mut house);
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn a_drag_refused_keeps_its_last_step_that_applied_and_a_cancel_drops_it() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        let end_to = |to| Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to,
        };
        history
            .drag(&mut house, &end_to(wall.end + wall.direction() * 0.2))
            .unwrap();
        let shown = house.clone();
        // The wall shortened past its door: refused, the last step stays.
        let far = end_to(wall.start + wall.direction() * 0.05);
        assert!(history.drag(&mut house, &far).is_err());
        assert_eq!(house, shown);
        assert_eq!(history.cancel_drag(&mut house), Some(vec![level]));
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn a_drag_of_another_element_ends_the_one_under_way() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let along = house.storeys[0].level.wall(door.wall).unwrap().direction();
        let partition = house.storeys[0].level.walls[4].id;
        let mut history = History::default();
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.id,
                    by: along * 0.2,
                },
            )
            .unwrap();
        // The partition dragged next, on the same level, without the first drag ended: the door stays moved.
        let by = DVec2::new(0.3, 0.0);
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: partition,
                    by,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(0.2))
                .in_metres()
                .abs()
                < 1e-12
        );
        assert_eq!(history.end_drag(&house), Some(vec![level]));
        assert_eq!(history.undo_name(), Some("move a wall"));
        history.undo(&mut house);
        assert_eq!(history.undo_name(), Some("move an opening"));
    }

    #[test]
    fn a_drag_whose_every_step_was_refused_records_nothing() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        // The wall shortened past its door.
        let far = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to: wall.start + wall.direction() * 0.05,
        };
        assert!(history.drag(&mut house, &far).is_err());
        assert_eq!(house, original);
        assert_eq!(history.end_drag(&house), None);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn an_undo_during_a_drag_takes_it_back() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by: DVec2::new(0.0, 0.2),
                },
            )
            .unwrap();
        let dragged = house.clone();
        assert_eq!(history.undo(&mut house), Some(vec![level]));
        assert!(!history.dragging());
        assert_eq!(house, original);
        history.redo(&mut house);
        assert_eq!(house, dragged);
    }

    #[test]
    fn the_history_keeps_its_last_edits() {
        let mut house = sample::house();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        for _ in 0..=History::DEPTH {
            let edit = Edit::Move {
                level,
                id: wall,
                by: DVec2::new(0.0, 0.001),
            };
            history.apply(&mut house, &edit).unwrap();
        }
        let mut undone = 0;
        while history.undo(&mut house).is_some() {
            undone += 1;
        }
        assert_eq!(undone, History::DEPTH);
    }

    #[test]
    fn an_opening_slid_then_put_on_another_wall_is_one_drag() {
        // Dragged along its wall, then onto another by a put (journal/D-009, R-new-fitting): one edit, undone at once.
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let window = house.storeys[0].level.openings[1].clone();
        let along = house.storeys[0]
            .level
            .wall(window.wall)
            .unwrap()
            .direction();
        let north = house.storeys[0].level.walls[2].id;
        let mut history = History::default();
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: window.id,
                    by: along * 0.2,
                },
            )
            .unwrap();
        let onto = crate::model::Opening {
            wall: north,
            position: Length::metres(4.4),
            ..window.clone()
        };
        history
            .drag(
                &mut house,
                &Edit::Put {
                    level,
                    element: crate::edit::Element::Opening(onto.clone()),
                },
            )
            .unwrap();
        assert_eq!(history.end_drag(&house), Some(vec![level]));
        assert_eq!(house.storeys[0].level.openings[1], onto);
        assert_eq!(history.undo_name(), Some("move an opening"));
        history.undo(&mut house);
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
    }
}
