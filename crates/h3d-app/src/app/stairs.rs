//! The Stair tool (lot 9m, journal/D-009): a stair placed by two taps, where it starts and the way it climbs, its
//! shape, its risers and its sizes in the side panel; the stair then drawn in plan and built in 3D by the core, its
//! void in the slab above derived (journal/D-003).

use crate::app::typing::TypedFields as _;
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{Flight, Stair, StairMaterials, StairShape, Turn};
use h3d_core::snap::Snapped;
use h3d_core::units::{Angle, Length};

use super::App;

/// The riser a stair is given by default: as many risers as keep each at most this high (metres), a comfortable step.
const DEFAULT_RISER: f64 = 0.18;

/// What the tool says on a level with no floor above to climb to (the site, its ground at the lowest floor's height).
pub(super) const NO_RISE: &str = "No floor above to climb to";

/// A stair's shape as the tool offers it, its turn and well set apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// One flight.
    Straight,
    /// Two flights at a right angle.
    L,
    /// Two flights side by side.
    U,
}

/// The Stair tool's state: the stair to place, and its start once tapped.
#[derive(Debug)]
pub(super) struct Stairs {
    /// Where the stair starts and on which level, once tapped; `None` until the first tap.
    start: Option<(LevelRef, DVec2)>,
    /// Where it would climb towards, snapped, as the pointer hovers.
    preview: Option<Snapped>,
    kind: Kind,
    turn: Turn,
    /// How many risers, as typed, and on which level: there alone, another level's rise asking its own count; `None`
    /// until then, as many as the level's rise asks of [`DEFAULT_RISER`].
    risers: Option<(LevelRef, u32)>,
    width: Length,
    going: Length,
    /// A U's well.
    gap: Length,
}

impl Default for Stairs {
    fn default() -> Self {
        Self {
            start: None,
            preview: None,
            kind: Kind::Straight,
            turn: Turn::Left,
            risers: None,
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            gap: Length::metres(0.1),
        }
    }
}

impl Stairs {
    /// Forgets the start tapped: the next tap starts afresh.
    pub(super) fn end(&mut self) {
        self.start = None;
        self.preview = None;
    }

    /// Whether a start is tapped, the way up awaited.
    pub(super) fn started(&self) -> bool {
        self.start.is_some()
    }
}

impl App {
    /// The rise of a stair on the level shown, to the floor it reaches, from the floor its start tapped stands on (a
    /// split level's, [`Self::stair_foot_here`]); `None` without one (the site, its ground at the lowest floor's height
    /// or above).
    pub(super) fn stair_rise(&self) -> Option<Length> {
        self.stair_rise_over(self.stair_foot_here(None))
    }

    /// The rise of a stair on the level shown standing on `foot`, above the storey's floor: as `validate`, the stair's
    /// solid and the selection panel reckon it (`floors::stair_foot`, lot 9x).
    fn stair_rise_over(&self, foot: Length) -> Option<Length> {
        let opened = self.opened.as_ref()?;
        Some(opened.bundle.project.stair_rise(opened.level)? - foot)
    }

    /// The floor the stair being placed stands on, above the storey's floor (a split level's, journal/D-005): read as
    /// `floors::stair_foot` reads it once the way it climbs, towards `towards`, is known, else at the start tapped;
    /// before a start is tapped on the level shown, the storey's floor.
    fn stair_foot_here(&self, towards: Option<DVec2>) -> Length {
        let (Some(opened), Some((on, start))) = (&self.opened, self.editing.stairs.start) else {
            return Length::ZERO;
        };
        let Some(level) = (Some(on) == self.shown_level())
            .then(|| opened.bundle.project.levels().nth(opened.level))
            .flatten()
        else {
            return Length::ZERO;
        };
        match towards
            .map(|to| to - start)
            .filter(|way| way.length() > 1e-6)
        {
            Some(way) => {
                h3d_core::floors::foot_at(level, start, Angle::radians(way.y.atan2(way.x)))
            }
            None if h3d_core::floors::is_split(level) => {
                h3d_core::floors::floor_at(level, start).unwrap_or(Length::ZERO)
            }
            None => Length::ZERO,
        }
    }

    /// The level shown, as an edit names it.
    fn shown_level(&self) -> Option<LevelRef> {
        let opened = self.opened.as_ref()?;
        LevelRef::at(&opened.bundle.project, opened.level)
    }

    /// The risers the tool gives a stair standing on `foot`: as typed on the level shown, else as many as its rise
    /// asks of [`DEFAULT_RISER`]; two at least, one per flight.
    fn stair_risers(&self, foot: Length) -> u32 {
        let typed = self.editing.stairs.risers;
        let shown = self.shown_level();
        if let Some((_, risers)) = typed.filter(|(level, _)| Some(*level) == shown) {
            return risers;
        }
        let rise = self.stair_rise_over(foot).map_or(0.0, Length::in_metres);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a storey's few metres over a riser's centimetres, clamped"
        )]
        // Less a hair, so that a rise of exactly so many risers (2.7 m, 15 of 18 cm) is not given one more.
        let risers = (rise / DEFAULT_RISER - 1e-9).ceil().clamp(2.0, 60.0) as u32;
        risers
    }

    /// The stair the tool would place from `start` climbing towards `to`, with the identifier `id`; `None` when `to`
    /// is `start`, which gives no way up.
    fn stair_towards(&self, start: DVec2, to: DVec2, id: h3d_core::Id) -> Option<Stair> {
        let tool = &self.editing.stairs;
        let way = to - start;
        if way.length() < 1e-6 {
            return None;
        }
        let risers = self.stair_risers(self.stair_foot_here(Some(to)));
        Some(Stair {
            id,
            name: String::new(),
            start,
            direction: Angle::radians(way.y.atan2(way.x)),
            shape: shape_of(tool.kind, tool.turn, tool.gap),
            flights: flights_of(tool.kind, risers),
            width: tool.width,
            going: tool.going,
            materials: StairMaterials::default(),
        })
    }

    /// The Stair tool's settings in the side panel, every row in its place while the tool is chosen (journal/D-010):
    /// its shape, the way an L or a U turns, its risers, width, going and a U's well, a row greyed where it does not
    /// apply; and the height of each riser on the level shown.
    pub(super) fn stair_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Stair tool");
        let foot = self.stair_foot_here(None);
        let risers = self.stair_risers(foot);
        let rise = self.stair_rise_over(foot);
        let shown = self.shown_level();
        let tool = &mut self.editing.stairs;
        ui.horizontal(|ui| {
            ui.radio_value(&mut tool.kind, Kind::Straight, "Straight");
            ui.radio_value(&mut tool.kind, Kind::L, "L");
            ui.radio_value(&mut tool.kind, Kind::U, "U");
        });
        ui.add_enabled_ui(tool.kind != Kind::Straight, |ui| {
            ui.horizontal(|ui| {
                ui.label("Turns");
                ui.radio_value(&mut tool.turn, Turn::Left, "Left");
                ui.radio_value(&mut tool.turn, Turn::Right, "Right");
            });
        });
        egui::Grid::new("stair tool").show(ui, |ui| {
            let label = ui.label("Risers");
            let mut count = risers;
            if ui
                .add_typed(egui::DragValue::new(&mut count).range(2..=60))
                .labelled_by(label.id)
                .changed()
            {
                tool.risers = shown.map(|level| (level, count));
            }
            ui.end_row();
            for (name, value, enabled) in [
                ("Stair width (m)", &mut tool.width, true),
                ("Going (m)", &mut tool.going, true),
                ("Well (m)", &mut tool.gap, tool.kind == Kind::U),
            ] {
                let label = ui.label(name);
                let mut metres = value.in_metres();
                ui.add_enabled_typed(
                    enabled,
                    egui::DragValue::new(&mut metres)
                        .speed(0.005)
                        .range(if name == "Well (m)" {
                            0.0..=3.0
                        } else {
                            0.05..=3.0
                        })
                        .max_decimals(3),
                )
                .labelled_by(label.id);
                *value = Length::metres(metres);
                ui.end_row();
            }
        });
        // Within the field column: short.
        ui.label(match rise {
            Some(rise) => format!(
                "Riser: {:.1} cm",
                rise.in_metres() / f64::from(risers) * 100.0
            ),
            None => NO_RISE.to_owned(),
        });
    }

    /// The Stair tool's tap at `point`: the first sets where the stair starts, the second the way it climbs, placing
    /// it as one edit, selected; both snapped, the second by steps from the first.
    pub(super) fn stair_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let Some(opened) = &self.opened else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        // Nothing to climb to: said at the first tap, before any stair is drawn.
        if self.stair_rise().is_none() {
            self.editing.stairs.end();
            self.error = Some(format!("{NO_RISE}: show a storey to place a stair on it"));
            return;
        }
        let id = opened.bundle.project.fresh_id();
        match self.editing.stairs.start {
            Some((on, start)) if on == level => {
                let to = self.snap_from(point, reach, Some(start)).point;
                let Some(stair) = self.stair_towards(start, to, id) else {
                    return;
                };
                self.editing.stairs.end();
                let Some(opened) = &mut self.opened else {
                    return;
                };
                match opened.apply(&Edit::Put {
                    level,
                    element: Element::Stair(stair),
                }) {
                    Ok(levels) => {
                        self.changed(ctx, &levels);
                        self.select(Some(id));
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            _ => {
                let start = self.snap_from(point, reach, None).point;
                self.editing.stairs.start = Some((level, start));
                self.editing.stairs.preview = None;
            }
        }
    }

    /// The Stair tool's hover at `point`: where the stair would climb towards, snapped, once its start is tapped;
    /// Escape drops the start tapped, the tool still chosen (the user's check of 2b).
    pub(super) fn stair_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        let start = self.editing.stairs.start.map(|(_, start)| start);
        self.editing.stairs.preview = start
            .zip(point)
            .map(|(start, point)| self.snap_from(point, reach, Some(start)));
        if start.is_some()
            && !ui.ctx().text_edit_focused()
            && !self.taken.keys
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.editing.stairs.end();
        }
    }

    /// The stair being placed: a dot at its start, and what it would cover towards the pointer.
    pub(super) fn paint_stair(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        let Some((_, start)) = self.editing.stairs.start else {
            return;
        };
        let orange = Color32::from_rgb(230, 120, 20);
        painter.circle_filled(to_pos(start), 4.0, orange);
        let Some(stair) = self
            .editing
            .stairs
            .preview
            .and_then(|to| self.stair_towards(start, to.point, h3d_core::Id::from_u128(0)))
        else {
            return;
        };
        for shape in h3d_core::plan::stair_footprint(&stair) {
            let points: Vec<Pos2> = shape.outline.iter().map(|p| to_pos(*p)).collect();
            painter.add(egui::Shape::closed_line(points, Stroke::new(1.5, orange)));
        }
    }
}

impl App {
    /// The selected stair's shape, turn, risers, way up and sizes, each set as an edit (the user's check of 2b: the
    /// side panel's fields set what is selected); its flights shared again as the tool shares them. Shown while the
    /// Stair tool is not chosen, whose own rows set the next stair: its shape and sizes then only said.
    pub(super) fn stair_values(&mut self, ui: &mut egui::Ui, id: h3d_core::Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::holding(project, id) else {
            return;
        };
        let Some(stair) = project
            .levels()
            .flat_map(|level| &level.stairs)
            .find(|stair| stair.id == id)
            .cloned()
        else {
            return;
        };
        if self.editing.on && self.editing.tool() == super::editing::Tool::Stair {
            said(ui, &stair);
            return;
        }
        // Each row drawn, whichever changed: the last one touched wins. A radio is set at once, as a value typed.
        let typed = super::Touched {
            index: 0,
            value: 0.0,
            dragging: false,
            stopped: false,
        };
        let shaped = shape_rows(ui, &stair).map(|stair| (stair, typed));
        let counted = count_rows(ui, &stair);
        let sized = size_rows(ui, &stair);
        let Some((stair, touched)) = sized.or(counted).or(shaped) else {
            return;
        };
        let edit = Edit::Put {
            level,
            element: Element::Stair(stair),
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }
}

/// The selected `stair`'s shape and sizes, said, not set: named apart from the Stair tool's rows shown beside them.
fn said(ui: &mut egui::Ui, stair: &Stair) {
    let turning = |turn: Turn| match turn {
        Turn::Left => "left",
        Turn::Right => "right",
    };
    ui.label(match stair.shape {
        StairShape::Straight => "Shape: straight".to_owned(),
        StairShape::L { turn } => format!("Shape: L, turning {}", turning(turn)),
        StairShape::U { turn, gap } => format!(
            "Shape: U, turning {}, a well of {:.2} m",
            turning(turn),
            gap.in_metres()
        ),
    });
    ui.label(format!(
        "Width: {:.2} m, going: {:.2} m",
        stair.width.in_metres(),
        stair.going.in_metres()
    ));
}

/// A stair's shape, as the tool offers it, its turn and a U's well (the tool's for the others, should it become one).
fn shape_parts(stair: &Stair) -> (Kind, Turn, Length) {
    let well = Stairs::default().gap;
    match stair.shape {
        StairShape::Straight => (Kind::Straight, Turn::Left, well),
        StairShape::L { turn } => (Kind::L, turn, well),
        StairShape::U { turn, gap } => (Kind::U, turn, gap),
    }
}

/// The selected `stair`'s shape and turn, as radio buttons: the stair changed, if either was, its risers shared again.
fn shape_rows(ui: &mut egui::Ui, stair: &Stair) -> Option<Stair> {
    let (kind, turn, gap) = shape_parts(stair);
    let (mut new_kind, mut new_turn) = (kind, turn);
    ui.horizontal(|ui| {
        ui.radio_value(&mut new_kind, Kind::Straight, "Straight");
        ui.radio_value(&mut new_kind, Kind::L, "L");
        ui.radio_value(&mut new_kind, Kind::U, "U");
    });
    ui.add_enabled_ui(kind != Kind::Straight, |ui| {
        ui.horizontal(|ui| {
            ui.label("Turns");
            ui.radio_value(&mut new_turn, Turn::Left, "Left");
            ui.radio_value(&mut new_turn, Turn::Right, "Right");
        });
    });
    (new_kind != kind || new_turn != turn).then(|| Stair {
        shape: shape_of(new_kind, new_turn, gap),
        flights: flights_of(new_kind, stair.risers()),
        ..stair.clone()
    })
}

/// The selected `stair`'s risers and the way it climbs (degrees), typed or dragged: the stair changed and how, if
/// either was; typed, applied once on Enter, dragged, one edit (journal/D-009).
fn count_rows(ui: &mut egui::Ui, stair: &Stair) -> Option<(Stair, super::Touched)> {
    let (kind, ..) = shape_parts(stair);
    let mut risers = stair.risers();
    let mut degrees = stair.direction.in_degrees();
    let mut changed = None;
    egui::Grid::new(("stair values", stair.id)).show(ui, |ui| {
        let label = ui.label("Risers");
        let response = ui
            .push_id(("stair risers", stair.id), |ui| {
                ui.add_typed(
                    egui::DragValue::new(&mut risers)
                        .range(2..=60)
                        .clamp_existing_to_range(false)
                        .update_while_editing(false),
                )
            })
            .inner
            .labelled_by(label.id);
        if risers != stair.risers() || response.drag_stopped() {
            changed = Some((
                Stair {
                    flights: flights_of(kind, risers),
                    ..stair.clone()
                },
                touched(&response),
            ));
        }
        ui.end_row();
        let label = ui.label("Way up (°)");
        let response = ui
            .push_id(("stair way up", stair.id), |ui| {
                ui.add_typed(
                    egui::DragValue::new(&mut degrees)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(1),
                )
            })
            .inner
            .labelled_by(label.id);
        if (degrees - stair.direction.in_degrees()).abs() > 1e-9 || response.drag_stopped() {
            changed = Some((
                Stair {
                    direction: Angle::degrees(degrees),
                    ..stair.clone()
                },
                touched(&response),
            ));
        }
        ui.end_row();
    });
    changed
}

/// How a field of [`count_rows`] was touched, for [`App::field_edit`]: its drag, under way or ended.
fn touched(response: &egui::Response) -> super::Touched {
    super::Touched {
        index: 0,
        value: 0.0,
        dragging: response.dragged(),
        stopped: response.drag_stopped(),
    }
}

/// The selected `stair`'s width, going and a U's well (greyed for the others), metres: the stair changed and how, if
/// one was.
fn size_rows(ui: &mut egui::Ui, stair: &Stair) -> Option<(Stair, super::Touched)> {
    let (kind, turn, gap) = shape_parts(stair);
    let names = ["Stair width (m)", "Going (m)"];
    let values = [stair.width, stair.going].map(Length::in_metres);
    let mut changed = super::length_fields(ui, ("stair sizes", stair.id), &names, &values, 0.05)
        .map(|touched| {
            let value = Length::metres(touched.value);
            let sized = if touched.index == 0 {
                Stair {
                    width: value,
                    ..stair.clone()
                }
            } else {
                Stair {
                    going: value,
                    ..stair.clone()
                }
            };
            (sized, touched)
        });
    ui.add_enabled_ui(kind == Kind::U, |ui| {
        let well = super::length_fields(
            ui,
            ("stair well", stair.id),
            &["Well (m)"],
            &[gap.in_metres()],
            0.0,
        );
        if let Some(touched) = well {
            let shape = shape_of(kind, turn, Length::metres(touched.value));
            changed = Some((
                Stair {
                    shape,
                    ..stair.clone()
                },
                touched,
            ));
        }
    });
    changed
}

/// The shape a stair of `kind` takes, turning `turn`, a U's well `gap`.
fn shape_of(kind: Kind, turn: Turn, gap: Length) -> StairShape {
    match kind {
        Kind::Straight => StairShape::Straight,
        Kind::L => StairShape::L { turn },
        Kind::U => StairShape::U { turn, gap },
    }
}

/// The flights of a stair of `kind` climbing `risers`: one, or two sharing them ([`halves`]).
fn flights_of(kind: Kind, risers: u32) -> Vec<Flight> {
    match kind {
        Kind::Straight => vec![Flight { risers }],
        Kind::L | Kind::U => halves(risers)
            .into_iter()
            .map(|risers| Flight { risers })
            .collect(),
    }
}

/// `risers` shared between two flights, the first the smaller by one at most.
fn halves(risers: u32) -> Vec<u32> {
    let first = risers / 2;
    vec![first, risers - first]
}
