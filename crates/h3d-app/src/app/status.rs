//! The status bar along the window's bottom (lots 4r and 4s, journal/D-010): the news of the last action first
//! (a report, why an edit was refused), then what a tap or a drag does with the tool chosen, and how a gesture under
//! way goes on.

use eframe::egui;
use h3d_core::model::FillingKind;
use h3d_l10n::t;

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
        egui::Window::new(t!("window-message"))
            .id(egui::Id::unique("message"))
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
            return t!("status-no-project");
        }
        if !self.plan_shown() {
            return t!("status-3d");
        }
        if !self.editing.on {
            return t!("status-plan");
        }
        let cuttable = self.cuttable();
        match self.editing.tool() {
            Tool::Select if self.editing.several() => match self.editing.narrowed() {
                Some(_) => t!(
                    "status-select-several-narrowed",
                    kind = self.narrowed_name()
                ),
                None => t!("status-select-several"),
            },
            Tool::Add => t!("status-add"),
            Tool::Select if self.editing.narrowed().is_some() => {
                t!("status-select-narrowed", kind = self.narrowed_name())
            }
            Tool::Select => {
                let then = match cuttable {
                    Some(Cuttable::Wall) if self.storey_under().is_some() => "wall-below",
                    Some(Cuttable::Wall) => "wall",
                    Some(Cuttable::Room) => "room",
                    None if self.object_selected() => "object",
                    None => "none",
                };
                t!("status-select", then = then)
            }
            Tool::Split => match cuttable {
                Some(Cuttable::Wall) => t!("status-split-wall"),
                _ if self.editing.splits.cutting() => t!("status-split-cutting"),
                _ => t!("status-split-room"),
            },
            Tool::Merge if self.editing.splits.forcing.is_some() => t!("status-force-merge"),
            Tool::Merge if cuttable == Some(Cuttable::Wall) => t!("status-merge-wall"),
            Tool::Merge => t!("status-merge-room"),
            Tool::Wall => self.wall_status(),
            Tool::Opening(kind) => match kind {
                FillingKind::Door => t!("status-door"),
                // A window off any wall goes on the roof's slope under the tap (the user's check of 9t).
                FillingKind::Window => t!("status-window"),
                FillingKind::None => t!("status-opening"),
            },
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
                Some(asset) => t!("status-object", object = asset.metadata.label.as_str()),
                None => t!("status-object-none"),
            },
            Tool::Underlay(method) => self.underlay_status(method),
            Tool::Stair if self.stair_rise().is_none() => t!("status-stair-no-rise"),
            Tool::Stair if self.editing.stairs.started() => t!("status-stair-started"),
            Tool::Stair => t!("status-stair"),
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
        let key = match region {
            Region::Room => "room",
            Region::SlabOpening => "slab-opening",
            Region::Floor => "slab",
        };
        let regions = &self.editing.regions;
        if regions.drawing() {
            return t!("status-region-drawing", region = key);
        }
        match region {
            _ if regions.by_corners(region) => t!("status-region-corners", region = key),
            Region::Room => t!("status-room-fill"),
            // The fill follows the storey below's walls too (journal/D-009): said, or the floor's outline surprises.
            Region::Floor | Region::SlabOpening => match self.storey_under() {
                Some(below) => t!("status-slab-fill-below", below = below.name.as_str()),
                None => t!("status-slab-fill"),
            },
        }
    }
}
