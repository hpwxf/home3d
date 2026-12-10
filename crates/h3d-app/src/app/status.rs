//! The status bar along the window's bottom (lots 4r and 4s, journal/D-010): the news of the last action first
//! (a report, why an edit was refused), then what a tap or a drag does with the tool chosen, and how a gesture under
//! way goes on.

use eframe::egui;
use h3d_core::model::FillingKind;

use super::App;
use super::editing::Tool;
use super::regions::Region;
use super::splits::Cuttable;

impl App {
    /// The status bar: one line, the news first, then what to do next. Either cut short where the window is narrow,
    /// the news taking at most three fifths of it; tapped, the news shows whole in a window ([`App::news_window`]), a
    /// finger having no hover to read it.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let news: Vec<(String, bool)> = self
                .error
                .iter()
                .map(|error| (error.clone(), true))
                .chain(
                    self.editing
                        .regions
                        .leak_news()
                        .map(|news| (news.to_owned(), true)),
                )
                .chain(
                    self.saving
                        .notice
                        .iter()
                        .map(|notice| (notice.clone(), false)),
                )
                .collect();
            if !news.is_empty() {
                let room = ui.available_width() * 0.6;
                ui.scope(|ui| {
                    ui.set_max_width(room);
                    for (index, (text, error)) in news.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        let mut text = egui::RichText::new(text);
                        if *error {
                            text = text.color(ui.visuals().error_fg_color);
                        }
                        if ui
                            .add(
                                egui::Label::new(text)
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            )
                            .clicked()
                        {
                            self.saving.news_open = true;
                        }
                    }
                });
                ui.separator();
            }
            ui.add(egui::Label::new(self.status()).truncate());
        });
    }

    /// The news whole, wrapped, in a window over the status bar's start, after a tap on it; gone with the news.
    pub(super) fn news_window(&mut self, ctx: &egui::Context) {
        let leak = self.editing.regions.leak_news().map(str::to_owned);
        if self.error.is_none() && leak.is_none() && self.saving.notice.is_none() {
            self.saving.news_open = false;
        }
        let mut open = self.saving.news_open;
        egui::Window::new("Message")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .max_width(420.0)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .default_pos(ctx.content_rect().left_bottom() + egui::vec2(8.0, -32.0))
            .show(ctx, |ui| {
                for error in self.error.iter().chain(&leak) {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                if let Some(notice) = &self.saving.notice {
                    ui.label(notice.as_str());
                }
            });
        self.saving.news_open = open;
    }

    /// What a tap or a drag does now: with no project, in the views, or with the edit mode's tool and its gesture
    /// under way.
    fn status(&self) -> String {
        if self.opened.is_none() {
            return "Open a project from the File menu, or the sample house".to_owned();
        }
        if !self.plan_shown() {
            return "3D view: drag to turn, two fingers or a right drag to pan, pinch or scroll to zoom; tap to select"
                .to_owned();
        }
        if !self.editing.on {
            return "In the plan, tap to select, drag to pan, pinch or scroll to zoom; Edit mode to change it"
                .to_owned();
        }
        let cuttable = self.cuttable();
        match self.editing.tool() {
            Tool::Select if self.editing.several() => {
                let base = "Select several: tap an element to add it to the selection or take it out, drag a \
                    rectangle to add what it holds, tap nothing to clear; Delete removes them all";
                match self.editing.narrowed() {
                    Some(_) => format!("{base}; only {}, the rest passed by", self.narrowed_name()),
                    None => base.to_owned(),
                }
            }
            Tool::Add => "Add: choose what to add, among the kinds under Add and Select".to_owned(),
            Tool::Select if self.editing.narrowed().is_some() => format!(
                "Select: tap {} to select it, the rest passed by; tap its kind again to select any element",
                self.narrowed_name()
            ),
            Tool::Select => {
                let base = "Select: tap an element to select it, tap Select again to select several; drag a wall, \
                    an opening, an object or a handle to move it";
                match cuttable {
                    Some(Cuttable::Wall) if self.storey_under().is_some() => format!(
                        "{base}; Split, Merge with… and Align with below act on the wall selected"
                    ),
                    Some(Cuttable::Wall) => {
                        format!("{base}; Split and Merge with… act on the wall selected")
                    }
                    Some(Cuttable::Room) => {
                        format!("{base}; Split and Merge with… act on the room selected")
                    }
                    None if self.object_selected() => {
                        format!("{base}; drag the object's handle to turn it, by 15°")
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
            Tool::Merge if self.editing.splits.forcing.is_some() => "Force merge: tap it to merge the walls \
                anyway, straight from the far end of one to the other's; a tap in the plan tries another wall"
                .to_owned(),
            Tool::Merge if cuttable == Some(Cuttable::Wall) => "Merge with…: tap a wall in line with the selected one, \
                end to end, to merge it in; Select or Escape to stop"
                .to_owned(),
            Tool::Merge => "Merge with…: tap a room touching the selected one to merge it in; Select or Escape to \
                stop"
                .to_owned(),
            Tool::Wall => self.wall_status(),
            Tool::Opening(kind) => {
                let (name, one) = match kind {
                    FillingKind::Door => ("Door", "a door"),
                    FillingKind::Window => ("Window", "a window"),
                    FillingKind::None => ("Opening", "an opening"),
                };
                // A window off any wall goes on the roof's slope under the tap (the user's check of 9t).
                if kind == FillingKind::Window {
                    format!("{name}: tap a wall, or a roof's slope, to place {one} there")
                } else {
                    format!("{name}: tap a wall to place {one} there")
                }
            }
            Tool::Region(region) => self.region_status(region),
            Tool::Roof => self.roof_status(),
            Tool::Measure => self.annotation_status(true),
            Tool::Text => self.annotation_status(false),
            Tool::Object => match self
                .catalogue
                .chosen
                .as_ref()
                .and_then(|name| self.library.get(name))
            {
                Some(asset) => format!("Object: tap where the {} goes", asset.metadata.label),
                None => "Object: choose one in the catalogue".to_owned(),
            },
            Tool::Underlay(method) => self.underlay_status(method),
            Tool::Stair if self.stair_rise().is_none() => {
                format!("Stair: {}", super::stairs::NO_RISE.to_lowercase())
            }
            Tool::Stair if self.editing.stairs.started() => {
                "Stair: tap the way it climbs; its shape and risers are in the side panel".to_owned()
            }
            Tool::Stair => "Stair: tap where it starts, the middle of its first riser".to_owned(),
        }
    }

    /// Whether the selection is an object of the level shown, or of the site drawn under it.
    fn object_selected(&self) -> bool {
        // Shown on a family the plan shows: only then has it a handle.
        let Some(id) = self.shown_selection() else {
            return false;
        };
        self.holding_level(id)
            .is_some_and(|(level, _)| level.objects.iter().any(|object| object.id == id))
    }

    /// What a region tool does: fill from the walls, or draw corner by corner.
    fn region_status(&self, region: Region) -> String {
        let name = match region {
            Region::Room => "Room",
            Region::SlabOpening => "Slab opening",
            Region::Floor => "Slab",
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
            // The fill follows the storey below's walls too (journal/D-009): said, or the floor's outline surprises.
            Region::Floor | Region::SlabOpening => match self.storey_under() {
                Some(below) => format!(
                    "Slab: tap inside the walls to lay the storey's floor slab under the outer faces of its walls \
                     and of those below on {}, on which it rests (a room gives the floor seen); drag its corners to \
                     move them",
                    below.name
                ),
                None => "Slab: tap inside the walls to lay the storey's floor slab under their outer faces (a room \
                    gives the floor seen); drag its corners to move them"
                    .to_owned(),
            },
        }
    }
}
