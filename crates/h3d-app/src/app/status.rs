//! The status bar along the window's bottom (lot 4r, journal/D-new-menus): what a tap or a drag does with the tool
//! chosen, and how a gesture under way goes on.

use eframe::egui;
use h3d_core::model::FillingKind;

use super::App;
use super::editing::Tool;
use super::regions::Region;
use super::splits::Cuttable;

impl App {
    /// The status bar: one line saying what to do next.
    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        ui.add(egui::Label::new(self.status()).truncate());
    }

    /// What a tap or a drag does now: with no project, in the views, or with the edit mode's tool and its gesture
    /// under way.
    fn status(&self) -> String {
        if self.opened.is_none() {
            return "Open a project from the File menu, or the sample house".to_owned();
        }
        if !self.editing.on {
            return "In the plan, tap to select, drag to pan, pinch or scroll to zoom; Edit mode to change it"
                .to_owned();
        }
        let cuttable = self.cuttable();
        match self.editing.tool() {
            Tool::Select => {
                let base = "Select: tap an element to select it; drag a wall, an opening, an object or a handle to \
                    move it";
                match cuttable {
                    Some(Cuttable::Wall) => format!("{base}; Split acts on the wall selected"),
                    Some(Cuttable::Room) => {
                        format!("{base}; Split and Merge with… act on the room selected")
                    }
                    None => format!("{base}; select a wall or a room to Split it"),
                }
            }
            Tool::Split => match cuttable {
                Some(Cuttable::Wall) => {
                    "Split: tap the selected wall where to cut it; Select or Escape to stop".to_owned()
                }
                _ if self.editing.splits.cutting() => "Split: tap inside the room to bend the cut, on its edge to \
                    end it; Backspace takes back a point, Escape ends it"
                    .to_owned(),
                _ => "Split: tap the room's edge where the cut begins; Select or Escape to stop".to_owned(),
            },
            Tool::Merge => "Merge with…: tap a room touching the selected one to merge it in; Select or Escape to \
                stop"
                .to_owned(),
            Tool::Wall if self.editing.chaining() => "Wall: tap where it ends, or type its length then Enter; tap \
                the last point to stop, the first to close"
                .to_owned(),
            Tool::Wall => "Wall: tap where the wall starts".to_owned(),
            Tool::Opening(kind) => {
                let (name, one) = match kind {
                    FillingKind::Door => ("Door", "a door"),
                    FillingKind::Window => ("Window", "a window"),
                    FillingKind::None => ("Opening", "an opening"),
                };
                format!("{name}: tap a wall to place {one} there")
            }
            Tool::Region(region) => self.region_status(region),
        }
    }

    /// What a region tool does: fill from the walls, or draw corner by corner.
    fn region_status(&self, region: Region) -> String {
        let name = match region {
            Region::Room => "Room",
            Region::SlabOpening => "Slab opening",
            Region::Floor => "Floor",
        };
        let regions = &self.editing.regions;
        if regions.drawing() {
            return format!(
                "{name}: tap the next corner; the first closes the outline, the last ends it; Backspace takes one \
                 back"
            );
        }
        match region {
            _ if regions.by_corners(region) => format!("{name}: tap its corners one by one"),
            Region::Room => "Room: tap in a space walls enclose to fill a room there".to_owned(),
            Region::Floor | Region::SlabOpening => {
                "Floor: tap inside the walls to fill the storey's floor; drag \
                its corners to move them"
                    .to_owned()
            }
        }
    }
}
