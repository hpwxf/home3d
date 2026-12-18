//! The project open in the app: read from a `.h3d` bundle, imported on the fly from a `.lhzd` (journal/D-007), or
//! the sample house. Everything works on bytes: the browser hands over no path (journal/D-002).

use h3d_core::edit::{Edit, EditError, Element as Edited, History, LevelRef};
use h3d_core::model::{FillingKind, HingeEnd, LeafKind, Level, Opening, WallFace};
use h3d_core::{Bundle, Id, Length, Project};
use h3d_l10n::t;
use h3d_lh3d::{Lh3dFile, joins};

use crate::platform::Place;

/// What an element is, as the element list names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElementKind {
    /// A wall.
    Wall,
    /// An opening with a door.
    Door,
    /// An opening with a window.
    Window,
    /// An opening left empty.
    Opening,
    /// A room.
    Room,
    /// A hole in a storey's floor.
    SlabOpening,
    /// A roof.
    Roof,
    /// A window or a glazed bay in a roof.
    RoofWindow,
    /// A piece of furniture, the car…
    Object,
    /// A dimension line.
    Dimension,
    /// A flat panel: a solar panel.
    Panel,
    /// An underlay image.
    Underlay,
    /// A stair (lot 9h; drawn and selected in the plan from 9m).
    Stair,
    /// A free text (lot 9h; drawn and selected in the plan from 9q).
    Text,
    /// A storey's floor slab, under its storey's identifier (journal/D-009, R27).
    FloorSlab,
}

impl ElementKind {
    /// Its key in the packs' messages (`element-kind`, `element-kinds`).
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Wall => "wall",
            Self::Door => "door",
            Self::Window => "window",
            Self::Opening => "opening",
            Self::Room => "room",
            Self::SlabOpening => "slab-opening",
            Self::Roof => "roof",
            Self::RoofWindow => "roof-window",
            Self::Object => "object",
            Self::Dimension => "dimension",
            Self::Panel => "panel",
            Self::Underlay => "underlay",
            Self::Stair => "stair",
            Self::Text => "text",
            Self::FloorSlab => "floor-slab",
        }
    }

    /// Its name in the list, which the search finds too, in the thread's language.
    #[must_use]
    pub fn name(self) -> String {
        t!("element-kind", kind = self.key())
    }

    /// Its name for several of them, in the thread's language.
    #[must_use]
    pub fn plural(self) -> String {
        t!("element-kinds", kind = self.key())
    }
}

/// An element as the element list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// Its identifier.
    pub id: Id,
    /// What it is.
    pub kind: ElementKind,
    /// Its name, possibly empty.
    pub name: String,
}

impl Element {
    /// Whether `query` finds it: in its short or whole identifier, its kind or its name, whatever the case.
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.id.to_string().to_lowercase().contains(&query)
            || self.kind.name().to_lowercase().contains(&query)
            || self.name.to_lowercase().contains(&query)
    }
}

/// A project open in the app, and what the user looks at in it.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The project and its files.
    pub bundle: Bundle,
    /// What an import from LH3D converted and left out; `None` for a bundle or the sample.
    pub report: Option<Vec<String>>,
    /// The level shown: 0 is the site, then the storeys upwards.
    pub level: usize,
    /// The edits made since it opened, to undo and redo them (journal/D-009).
    pub history: History,
    /// Where Save writes it again, natively: the bundle it was read from or last saved to.
    pub place: Option<Place>,
    /// The name the browser keeps it under, once kept (journal/D-002).
    pub kept_as: Option<String>,
    /// Its first keeping in the browser, while under way, and whether edits came meanwhile: they wait for its name.
    pub first_keeping: Option<bool>,
    /// Whether it has changes not saved (natively) or not yet kept (in a browser).
    pub unsaved: bool,
    /// How many changes it had since it opened: a keeping covers those made before it was asked for.
    pub revision: u64,
    /// The revision the last keeping asked for covers.
    pub requested: u64,
    /// How many keepings of it the browser has not answered yet.
    pub in_flight: u32,
    /// Its renaming in the browser, while under way, and whether keepings were asked meanwhile: they wait for its new
    /// name, as for a first keeping's.
    pub renaming: Option<bool>,
    /// Whether its last keeping failed: its changes are not kept until one succeeds.
    pub failed: bool,
    /// The files of the bundle last kept whole, by path: the bundle is kept again when they change.
    pub kept_files: Option<Vec<String>>,
    /// The layer chosen in the Storeys window, what is added going on it (journal/D-013); `None`, the first.
    pub layer: Option<Id>,
}

impl Opened {
    /// The sample house, its site shown.
    #[must_use]
    pub fn sample() -> Self {
        Self::on_site(h3d_core::sample::bundle())
    }

    /// The roof demo (`h3d_core::demo`): a house on a cross plan showing what a roof does, its site shown.
    #[must_use]
    pub fn roof_demo() -> Self {
        Self::on_site(h3d_core::demo::bundle())
    }

    /// A project begun from scratch (File > New, lot 9i): the site and one storey, shown.
    #[must_use]
    pub fn new_project() -> Self {
        let mut project = Project::new(&t!("project-new"));
        // Its storey named as a new one is, by its rank: the core names it in English.
        let names: Vec<String> = project
            .storeys
            .iter()
            .map(|storey| rank_name(&project, storey.elevation))
            .collect();
        for (storey, name) in project.storeys.iter_mut().zip(names) {
            storey.name = name;
        }
        let mut opened = Self::on_site(Bundle {
            project,
            files: std::collections::BTreeMap::new(),
        });
        // Begun from scratch, its storey is where the walls go.
        opened.level = 1;
        opened
    }

    /// The file `name`, by its extension: a bundle, or an LH3D project imported now.
    ///
    /// # Errors
    ///
    /// A message for the user when the file is neither, or cannot be read.
    pub fn read(name: &str, bytes: &[u8]) -> Result<Self, String> {
        Self::readable(name)?;
        if extension(name).as_deref() == Some("lhzd") {
            let file =
                Lh3dFile::read(bytes).map_err(|error| refused(name, &crate::said::lh3d(&error)))?;
            let mut imported = h3d_lh3d::import(&file)
                .map_err(|error| refused(name, &crate::said::lh3d(&error)))?;
            let report = report(&imported);
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            stem.clone_into(&mut imported.bundle.project.name);
            let mut opened = Self::on_site(imported.bundle);
            opened.report = Some(report);
            Ok(opened)
        } else {
            let bundle =
                Bundle::read(bytes).map_err(|error| refused(name, &crate::said::bundle(&error)))?;
            Ok(Self::on_site(bundle))
        }
    }

    /// Whether the file `name` may be a project, by its extension alone: a bundle or an LH3D project.
    ///
    /// # Errors
    ///
    /// A message for the user when it is neither.
    pub fn readable(name: &str) -> Result<(), String> {
        match extension(name).as_deref() {
            Some(h3d_core::bundle::EXTENSION | "lhzd") => Ok(()),
            _ => Err(t!(
                "project-not-one",
                file = name,
                extension = h3d_core::bundle::EXTENSION
            )),
        }
    }

    /// A bundle opened on its site, the 3D view showing every level from it.
    fn on_site(bundle: Bundle) -> Self {
        Self {
            bundle,
            report: None,
            level: 0,
            history: History::default(),
            place: None,
            kept_as: None,
            first_keeping: None,
            unsaved: false,
            revision: 0,
            requested: 0,
            in_flight: 0,
            renaming: None,
            failed: false,
            kept_files: None,
            layer: None,
        }
    }

    /// Whether a keeping under way, or one waiting for a name, covers every change made: its changes are not lost
    /// if another project opens meanwhile.
    #[must_use]
    pub fn covered(&self) -> bool {
        (self.in_flight > 0 || self.first_keeping.is_some() || self.renaming == Some(true))
            && self.requested == self.revision
    }

    /// The levels' names, site first, as the storey selector lists them.
    #[must_use]
    pub fn level_names(&self) -> Vec<String> {
        let project = &self.bundle.project;
        let storeys = project
            .storeys
            .iter()
            .map(|storey| storey_name(project, storey));
        std::iter::once(t!("level-site-name"))
            .chain(storeys)
            .collect()
    }

    /// The elements of the level shown, as the element list shows them: their kind, their name (possibly empty)
    /// and their identifier; its storey's floor slab first, named after the storey, then in the level's order, walls
    /// first.
    #[must_use]
    pub fn elements(&self) -> Vec<Element> {
        let storey = self
            .level
            .checked_sub(1)
            .and_then(|index| self.bundle.project.storeys.get(index));
        storey
            .and_then(slab_of)
            .into_iter()
            .chain(elements_of(self.shown()))
            .collect()
    }

    /// The elements of the level `index` (0 the site, then the storeys upwards), as [`Opened::elements`] lists the
    /// level shown's: its storey's floor slab first; none past the last level (lot 9y).
    #[must_use]
    pub fn elements_of_level(&self, index: usize) -> Vec<Element> {
        let project = &self.bundle.project;
        let Some(level) = project.levels().nth(index) else {
            return Vec::new();
        };
        index
            .checked_sub(1)
            .and_then(|storey| project.storeys.get(storey))
            .and_then(slab_of)
            .into_iter()
            .chain(elements_of(level))
            .collect()
    }

    /// The elements of the project's levels, as the element list shows them, each level's in its order: the kinds
    /// of a selection drawn from several levels (lot 9g).
    #[must_use]
    pub fn all_elements(&self) -> Vec<Element> {
        let project = &self.bundle.project;
        project
            .levels()
            .flat_map(elements_of)
            .chain(project.storeys.iter().filter_map(slab_of))
            .collect()
    }

    /// What the selection panel says of the floor slab `id` names (its storey's identifier), its area; `None` for any
    /// other.
    fn describe_slab(&self, id: Id) -> Option<(String, Vec<String>)> {
        let floor = self.floor_slab(id)?.floor.as_ref()?;
        Some((
            ElementKind::FloorSlab.name(),
            // Its thickness is its field's (the user's check of 2b).
            vec![t!(
                "describe-area",
                area = h3d_l10n::number(floor.outline.area(), 2)
            )],
        ))
    }

    /// The storey whose floor slab `id` names: a storey's identifier selects its slab (journal/D-009, R27).
    /// `None` for any other identifier, or a storey without a slab.
    #[must_use]
    pub fn floor_slab(&self, id: Id) -> Option<&h3d_core::model::Storey> {
        self.bundle
            .project
            .storeys
            .iter()
            .find(|storey| storey.id == id && storey.floor.is_some())
    }
}

/// The floor slab of `storey`, as the element list shows it, if it has one: under the storey's identifier and name.
fn slab_of(storey: &h3d_core::model::Storey) -> Option<Element> {
    storey.floor.as_ref().map(|_| Element {
        id: storey.id,
        kind: ElementKind::FloorSlab,
        name: storey.name.clone(),
    })
}

/// The elements of `level`, as the element list shows them, in the level's order, walls first.
fn elements_of(level: &Level) -> Vec<Element> {
    let element = |id: Id, kind: ElementKind, name: &str| Element {
        id,
        kind,
        name: name.to_owned(),
    };
    let mut elements: Vec<Element> = level
        .walls
        .iter()
        .map(|w| element(w.id, ElementKind::Wall, ""))
        .collect();
    elements.extend(level.openings.iter().map(|o| {
        let kind = match o.filling.kind {
            FillingKind::Door => ElementKind::Door,
            FillingKind::Window => ElementKind::Window,
            FillingKind::None => ElementKind::Opening,
        };
        element(o.id, kind, &o.filling.name)
    }));
    elements.extend(
        level
            .rooms
            .iter()
            .map(|r| element(r.id, ElementKind::Room, &r.name)),
    );
    elements.extend(
        level
            .slab_openings
            .iter()
            .map(|o| element(o.id, ElementKind::SlabOpening, "")),
    );
    elements.extend(
        level
            .roofs
            .iter()
            .map(|r| element(r.id, ElementKind::Roof, &r.name)),
    );
    elements.extend(
        level
            .roofs
            .iter()
            .flat_map(|r| &r.windows)
            .map(|w| element(w.id, ElementKind::RoofWindow, &w.name)),
    );
    elements.extend(
        level
            .roofs
            .iter()
            .flat_map(h3d_core::model::Roof::slope_windows)
            .map(|w| element(w.id, ElementKind::RoofWindow, &w.name)),
    );
    elements.extend(
        level
            .stairs
            .iter()
            .map(|s| element(s.id, ElementKind::Stair, &s.name)),
    );
    elements.extend(
        level
            .objects
            .iter()
            .map(|o| element(o.id, ElementKind::Object, &o.name)),
    );
    elements.extend(
        level
            .measurements
            .iter()
            .map(|m| element(m.id, ElementKind::Dimension, "")),
    );
    elements.extend(
        level
            .panels
            .iter()
            .map(|p| element(p.id, ElementKind::Panel, &p.name)),
    );
    elements.extend(
        level
            .underlays
            .iter()
            .map(|u| element(u.id, ElementKind::Underlay, &u.name)),
    );
    elements.extend(level.texts.iter().map(|t| {
        let first = t.content.lines().next().unwrap_or_default();
        element(t.id, ElementKind::Text, first)
    }));
    elements
}

impl Opened {
    /// The level shown.
    #[must_use]
    pub fn shown(&self) -> &Level {
        match self.level.checked_sub(1) {
            Some(storey) => self
                .bundle
                .project
                .storeys
                .get(storey)
                .map_or(&self.bundle.project.site, |storey| &storey.level),
            None => &self.bundle.project.site,
        }
    }
}

impl Opened {
    /// What the selection panel says of element `id`, on whichever level holds it (a tap in 3D may find one of a
    /// storey below the one shown): a title and lines of properties.
    #[must_use]
    pub fn describe(&self, id: Id) -> Option<(String, Vec<String>)> {
        // The level that holds it, the shown one or another (a tap in 3D): identifiers are unique in a project.
        let level = self
            .bundle
            .project
            .levels()
            .find(|level| level.ids().any(|element| element == id))
            .unwrap_or_else(|| self.shown());
        let metres = |length: Length| format!("{} m", h3d_l10n::number(length.in_metres(), 2));
        if let Some(wall) = level.walls.iter().find(|w| w.id == id) {
            let height = if let Some(apex) = wall.apex_within() {
                t!(
                    "describe-height-apex",
                    start = metres(wall.height_start),
                    apex = metres(apex.height),
                    end = metres(wall.height_end)
                )
            } else if wall.height_start == wall.height_end {
                metres(wall.height_start)
            } else {
                t!(
                    "describe-height-range",
                    start = metres(wall.height_start),
                    end = metres(wall.height_end)
                )
            };
            return Some((
                ElementKind::Wall.name(),
                vec![
                    t!("describe-length", length = metres(wall.length())),
                    t!("describe-thickness", thickness = metres(wall.thickness)),
                    t!("describe-height", height = height),
                ],
            ));
        }
        if let Some(opening) = level.openings.iter().find(|o| o.id == id) {
            return Some(describe_opening(opening));
        }
        if let Some(room) = level.rooms.iter().find(|r| r.id == id) {
            let mut lines = Vec::new();
            if !room.name.is_empty() {
                lines.push(room.name.clone());
            }
            lines.push(t!("describe-area", area = h3d_l10n::number(room.area(), 2)));
            return Some((ElementKind::Room.name(), lines));
        }
        if let Some(hole) = level.slab_openings.iter().find(|s| s.id == id) {
            return Some((
                ElementKind::SlabOpening.name(),
                vec![t!(
                    "describe-area",
                    area = h3d_l10n::number(hole.outline.area(), 2)
                )],
            ));
        }
        if let Some(stair) = describe_stair(&self.bundle.project, id) {
            return Some(stair);
        }
        if let Some(found) = describe_roof(level, id)
            .or_else(|| self.describe_slab(id))
            .or_else(|| describe_text(level, id))
        {
            return Some(found);
        }
        if let Some(measurement) = level.measurements.iter().find(|m| m.id == id) {
            return Some((
                ElementKind::Dimension.name(),
                vec![t!("describe-length", length = metres(measurement.length()))],
            ));
        }
        if let Some(underlay) = describe_underlay(level, id) {
            return Some(underlay);
        }
        let object = level.objects.iter().find(|o| o.id == id)?;
        Some((
            ElementKind::Object.name(),
            vec![
                object.name.clone(),
                t!(
                    "describe-size-3",
                    x = h3d_l10n::number(object.size.x, 2),
                    y = h3d_l10n::number(object.size.y, 2),
                    z = h3d_l10n::number(object.size.z, 2)
                ),
            ],
        ))
    }
}

/// What a storey of `project` is called: its name, else its technical name by its rank ([`rank_name`]).
#[must_use]
pub fn storey_name(project: &Project, storey: &h3d_core::model::Storey) -> String {
    if storey.name.is_empty() {
        rank_name(project, storey.elevation)
    } else {
        storey.name.clone()
    }
}

/// The technical name of a storey at `elevation` in `project`, by its rank from the ground (R+1, R-1 in French): what a
/// storey without a name is called, and a new storey's name.
#[must_use]
pub fn rank_name(project: &Project, elevation: Length) -> String {
    t!(
        "level-storey-rank",
        rank = format!("{:+}", project.rank_at(elevation))
    )
}

/// What the selection panel says of a door, a window or an empty opening: its title and lines.
fn describe_opening(opening: &Opening) -> (String, Vec<String>) {
    let metres = |length: Length| format!("{} m", h3d_l10n::number(length.in_metres(), 2));
    let title = match opening.filling.kind {
        FillingKind::Door => ElementKind::Door,
        FillingKind::Window => ElementKind::Window,
        FillingKind::None => ElementKind::Opening,
    }
    .name();
    let mut lines = Vec::new();
    if !opening.filling.name.is_empty() {
        lines.push(opening.filling.name.clone());
    }
    if let Some(extent) = opening.extent() {
        lines.push(t!("describe-width", width = metres(extent.width)));
        lines.push(t!(
            "describe-height",
            height = metres(extent.head - extent.sill)
        ));
        lines.push(t!("describe-sill", sill = metres(extent.sill)));
    }
    let filling = &opening.filling;
    let sectional = filling.leaf_kind == LeafKind::Sectional;
    if sectional {
        lines.push(t!("describe-sectional"));
    } else if filling.fixed() {
        lines.push(t!("describe-fixed"));
    } else if filling.kind != FillingKind::None {
        lines.push(t!(
            "describe-leaves",
            count = filling.leaves,
            sliding = if filling.sliding { "yes" } else { "no" }
        ));
    }
    if filling.kind != FillingKind::None && (!filling.sliding || sectional) && !filling.fixed() {
        if filling.leaves == 1 && !sectional {
            lines.push(t!(
                "describe-hinges",
                end = match filling.leaf.hinges {
                    HingeEnd::Start => "start",
                    HingeEnd::End => "end",
                }
            ));
        }
        lines.push(t!(
            "describe-opens",
            face = match filling.leaf.opens {
                WallFace::Left => "left",
                WallFace::Right => "right",
            }
        ));
    }
    (title, lines)
}

/// What the selection panel says of an underlay `id` of `level` (lot 9j); `None` for any other element.
fn describe_underlay(level: &Level, id: Id) -> Option<(String, Vec<String>)> {
    let underlay = level.underlays.iter().find(|u| u.id == id)?;
    let mut lines = Vec::new();
    if !underlay.name.is_empty() {
        lines.push(underlay.name.clone());
    }
    lines.push(t!("describe-picture", file = underlay.image.as_str()));
    lines.push(t!(
        "describe-size-2",
        x = h3d_l10n::number(underlay.size.x, 2),
        y = h3d_l10n::number(underlay.size.y, 2)
    ));
    Some((ElementKind::Underlay.name(), lines))
}

/// What `element` is, as a refusal names one not yet in the project.
fn put_kind(element: &Edited) -> &'static str {
    match element {
        Edited::Wall(_) => "wall",
        Edited::Opening(_) => "opening",
        Edited::Room(_) => "room",
        Edited::SlabOpening(_) => "slab-opening",
        Edited::Object(_) => "object",
        Edited::Roof(_) => "roof",
        Edited::Measurement(_) => "dimension",
        Edited::Underlay(_) => "underlay",
        Edited::Stair(_) => "stair",
        Edited::Text(_) => "text",
    }
}

/// An edit refused, as the user reads it (journal/D-017): the core's error, and what the user calls each
/// element its issues name. `Display` says it in the thread's language ([`crate::said::edit_error`]).
#[derive(Debug)]
pub struct Refusal {
    /// The core's error.
    pub error: EditError,
    /// Each element a refusal's issue names, as the user calls it.
    called: Vec<(Id, String)>,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::said::edit_error(&self.error, &self.called))
    }
}

impl std::error::Error for Refusal {}

impl From<EditError> for Refusal {
    /// An error with no issue to name: the core's alone.
    fn from(error: EditError) -> Self {
        Self {
            error,
            called: Vec::new(),
        }
    }
}

/// What the selection panel says of a stair `id` of `project` (lot 9m): its risers flight by flight and how high
/// each climbs to the floor it reaches, which its fields do not say; `None` for any other element. Its shape, way up
/// and sizes are its fields' (the user's check of 2b).
fn describe_stair(project: &h3d_core::model::Project, id: Id) -> Option<(String, Vec<String>)> {
    let (index, stair) = project.levels().enumerate().find_map(|(index, level)| {
        Some((index, level.stairs.iter().find(|stair| stair.id == id)?))
    })?;
    let mut lines = Vec::new();
    if !stair.name.is_empty() {
        lines.push(stair.name.clone());
    }
    let flights: Vec<String> = stair.flights.iter().map(|f| f.risers.to_string()).collect();
    lines.push(t!("describe-risers", flights = flights.join(" + ")));
    if let Some(rise) = project.stair_rise(index).filter(|_| stair.risers() > 0) {
        // From the floor it stands on, a split level's (lot 9x).
        let level = project.levels().nth(index)?;
        let rise = rise - h3d_core::floors::stair_foot(level, stair);
        lines.push(t!(
            "describe-riser-height",
            height = h3d_l10n::number(rise.in_metres() / f64::from(stair.risers()) * 100.0, 1),
            rise = h3d_l10n::number(rise.in_metres(), 2)
        ));
    }
    Some((ElementKind::Stair.name(), lines))
}

/// What the selection panel says of a free text `id` of `level` (lot 9q), its fields saying the rest; `None` for any
/// other element.
fn describe_text(level: &Level, id: Id) -> Option<(String, Vec<String>)> {
    let text = level.texts.iter().find(|t| t.id == id)?;
    Some((
        t!("describe-free-text"),
        vec![t!(
            "describe-letters",
            size = h3d_l10n::number(text.size.in_metres(), 2)
        )],
    ))
}

/// What the selection panel says of a roof, a roof window or a panel `id` of `level`; `None` for any other element.
fn describe_roof(level: &Level, id: Id) -> Option<(String, Vec<String>)> {
    if let Some(roof) = level.roofs.iter().find(|r| r.id == id) {
        let mut lines = vec![roof.name.clone()];
        // Whether its faces are LH3D's, and why the generator builds none (lot 9l): it would draw nothing.
        if !roof.imported_faces.is_empty() {
            lines.push(t!("describe-lh3d-shape"));
        } else if let Err(refused) = h3d_core::solid::generates(roof) {
            lines.push(t!(
                "describe-not-built",
                refused = crate::said::refused(refused)
            ));
        }
        return Some((ElementKind::Roof.name(), lines));
    }
    if let Some(window) = level
        .roofs
        .iter()
        .flat_map(h3d_core::model::Roof::slope_windows)
        .find(|w| w.id == id)
    {
        return Some((
            ElementKind::RoofWindow.name(),
            vec![
                window.name.clone(),
                t!(
                    "describe-on-slope",
                    width = h3d_l10n::number(window.size.x, 2),
                    length = h3d_l10n::number(window.size.y, 2)
                ),
            ],
        ));
    }
    if let Some(window) = level
        .roofs
        .iter()
        .flat_map(|roof| &roof.windows)
        .find(|w| w.id == id)
    {
        // One of ours (the user's check of 9t): its size, as a window on a slope's.
        let size = match (h3d_core::roofing::is_ours(window), &window.outline[..]) {
            (true, [first, second, _, fourth]) => vec![t!(
                "describe-on-slope",
                width = h3d_l10n::number(first.distance(*second), 2),
                length = h3d_l10n::number(first.distance(*fourth), 2)
            )],
            _ => Vec::new(),
        };
        return Some((
            ElementKind::RoofWindow.name(),
            [vec![window.name.clone()], size].concat(),
        ));
    }
    let panel = level.panels.iter().find(|p| p.id == id)?;
    Some((
        ElementKind::Panel.name(),
        vec![
            panel.name.clone(),
            t!(
                "describe-thickness",
                thickness = format!("{} m", h3d_l10n::number(panel.thickness.in_metres(), 3))
            ),
        ],
    ))
}

impl Opened {
    /// The door or window `id`, on whichever level holds it (a tap in 3D may select one of a storey below the one
    /// shown), to change its leaves through an edit; `None` for any other element.
    #[must_use]
    pub fn door_or_window(&self, id: Id) -> Option<&Opening> {
        self.bundle
            .project
            .levels()
            .flat_map(|level| &level.openings)
            .find(|o| o.id == id && o.filling.kind != FillingKind::None)
    }

    /// Puts `opening` in place of the one with its identifier, on the level holding it, as an edit of the history.
    ///
    /// # Errors
    ///
    /// The edit refused, the project left as it was (journal/D-009).
    pub fn put_opening(&mut self, opening: Opening) -> Result<Vec<LevelRef>, Refusal> {
        let level = LevelRef::holding(&self.bundle.project, opening.id)
            .ok_or(EditError::NoElement(opening.id))?;
        self.apply(&Edit::Put {
            level,
            element: Edited::Opening(opening),
        })
    }

    /// Applies `edit` and records it in the history; the levels it changed.
    ///
    /// # Errors
    ///
    /// The edit refused, the project left as it was (journal/D-009).
    pub fn apply(&mut self, edit: &Edit) -> Result<Vec<LevelRef>, Refusal> {
        let edit = self.on_layer(edit);
        self.keeping_the_level(|history, project| history.apply(project, &edit))
            .map_err(|error| self.told(error, edit.inner()))
    }

    /// `edit`, which copies the element `source` of `level`, its copy going on `source`'s layer rather than on the
    /// layer chosen (journal/D-013): a Duplicate.
    #[must_use]
    pub fn copy_of(&self, level: LevelRef, source: Id, edit: Edit) -> Edit {
        let project = &self.bundle.project;
        let on = self
            .index_of(level)
            .and_then(|index| project.levels().nth(index))
            .and_then(|level| project.layer_of(level, source));
        match on {
            Some(layer) => Edit::OnLayer {
                layer,
                edit: Box::new(edit),
            },
            None => edit,
        }
    }

    /// The layer chosen, if the project still has it; else the first (journal/D-013).
    #[must_use]
    pub fn layer_chosen(&self) -> Option<Id> {
        let layers = &self.bundle.project.layers;
        self.layer
            .filter(|chosen| layers.iter().any(|layer| layer.id == *chosen))
            .or_else(|| layers.first().map(|layer| layer.id))
    }

    /// `edit`, what it adds going on the layer chosen: wrapped in [`Edit::OnLayer`] while that is not the first, as
    /// it is.
    #[must_use]
    pub fn on_layer(&self, edit: &Edit) -> Edit {
        let first = self.bundle.project.layers.first().map(|layer| layer.id);
        match self.layer_chosen() {
            Some(layer) if Some(layer) != first && !matches!(edit, Edit::OnLayer { .. }) => {
                Edit::OnLayer {
                    layer,
                    edit: Box::new(edit.clone()),
                }
            }
            _ => edit.clone(),
        }
    }

    /// `error` as the user reads it: each issue of a refusal naming its element by what it is, its name and its
    /// level ("the stair \"Cellar\" on Ground floor"), its identifier alone saying nothing with the identifiers'
    /// family hidden.
    fn told(&self, error: EditError, edit: &Edit) -> Refusal {
        let called = match &error {
            EditError::Refused(issues) => issues
                .iter()
                .map(|issue| (issue.element, self.called(issue.element, edit)))
                .collect(),
            _ => Vec::new(),
        };
        Refusal { error, called }
    }

    /// What the user calls the element or storey `id`: its kind, its name and its level; the element `edit` puts, if
    /// not in the project, "the {kind} placed".
    fn called(&self, id: Id, edit: &Edit) -> String {
        let project = &self.bundle.project;
        for (index, level) in project.levels().enumerate() {
            if let Some(element) = elements_of(level).into_iter().find(|e| e.id == id) {
                let on = match index.checked_sub(1).and_then(|i| project.storeys.get(i)) {
                    None => t!("level-site"),
                    Some(storey) => storey_name(project, storey),
                };
                let kind = element.kind.key();
                return if element.name.is_empty() {
                    t!("called-element", kind = kind, level = on)
                } else {
                    t!(
                        "called-element-named",
                        kind = kind,
                        name = element.name.as_str(),
                        level = on
                    )
                };
            }
        }
        if let Some(storey) = project.storeys.iter().find(|storey| storey.id == id) {
            return t!("called-storey", name = storey_name(project, storey));
        }
        match edit {
            Edit::Put { element, .. } if element.id() == id => {
                t!("called-placed", kind = put_kind(element))
            }
            _ => t!("called-unknown"),
        }
    }

    /// Takes back the last edit; the levels it changed, or `None` when there was none.
    pub fn undo(&mut self) -> Option<Vec<LevelRef>> {
        self.keeping_the_level(History::undo)
    }

    /// Applies again the last edit taken back; the levels it changed, or `None` when there was none.
    pub fn redo(&mut self) -> Option<Vec<LevelRef>> {
        self.keeping_the_level(History::redo)
    }

    /// Runs `change` on the history and the project, the level shown kept by what it is rather than its place, which
    /// a storey added or removed below it moves (lot 9i): a storey brought back (an undone removal, a redone
    /// addition) is shown; a storey shown that is gone gives way to the one below it, else to the one that took its
    /// place.
    fn keeping_the_level<T>(&mut self, change: impl FnOnce(&mut History, &mut Project) -> T) -> T {
        let shown = LevelRef::at(&self.bundle.project, self.level);
        let before: Vec<Id> = self.bundle.project.storeys.iter().map(|s| s.id).collect();
        let result = change(&mut self.history, &mut self.bundle.project);
        let storeys = &self.bundle.project.storeys;
        let back: Vec<usize> = (0..storeys.len())
            .filter(|&index| !before.contains(&storeys[index].id))
            .collect();
        let count = storeys.len();
        self.level = match (
            back.as_slice(),
            shown.and_then(|level| self.index_of(level)),
        ) {
            (&[index], _) => index + 1,
            (_, Some(index)) => index,
            _ if self.level > 1 => self.level - 1,
            _ => self.level.min(count),
        };
        result
    }

    /// The index of `level` among the project's levels (0 the site), if it is there.
    #[must_use]
    pub fn index_of(&self, level: LevelRef) -> Option<usize> {
        match level {
            LevelRef::Site => Some(0),
            LevelRef::Storey(id) => self
                .bundle
                .project
                .storeys
                .iter()
                .position(|storey| storey.id == id)
                .map(|index| index + 1),
        }
    }

    /// The name its file takes when saved: the project's name with the bundle's extension.
    #[must_use]
    pub fn file_name(&self) -> String {
        let name = &self.bundle.project.name;
        let fallback = t!("project-file-stem");
        let stem = if name.trim().is_empty() {
            fallback.as_str()
        } else {
            name.as_str()
        };
        format!("{stem}.{}", h3d_core::bundle::EXTENSION)
    }

    /// The bundle opened from what the browser kept under `name`, named so.
    #[must_use]
    pub fn kept(name: String, mut bundle: Bundle) -> Self {
        // The name kept under is the project's (journal/D-002): renamed in the browser, its model may say another.
        name.clone_into(&mut bundle.project.name);
        let mut opened = Self::on_site(bundle);
        opened.kept_as = Some(name);
        opened
    }

    /// Whether the project holds the element `id`, on any level, or the floor slab `id` names.
    #[must_use]
    pub fn holds(&self, id: Id) -> bool {
        LevelRef::holding(&self.bundle.project, id).is_some() || self.floor_slab(id).is_some()
    }
}

/// Why the file `name` was refused: `why`, said with its causes (`crate::said`).
fn refused(name: &str, why: &str) -> String {
    t!("file-why", file = name, why = why)
}

/// An import's report as lines for the user: counts converted and skipped, notes, and how our wall joins compare
/// with LH3D's.
fn report(imported: &h3d_lh3d::Import) -> Vec<String> {
    let report = &imported.report;
    let mut lines = Vec::new();
    lines.extend(
        report
            .converted
            .iter()
            .map(|(what, count)| format!("{count} × {what}")),
    );
    lines.extend(
        report
            .skipped
            .iter()
            .map(|(why, count)| t!("report-left-out", count = *count, why = why.as_str())),
    );
    let comparison = joins::compare(
        &imported.bundle.project,
        &imported.corners,
        Length::metres(0.01),
    );
    lines.push(t!(
        "report-wall-joins",
        within = comparison.within,
        corners = comparison.corners
    ));
    lines.extend(report.notes.iter().cloned());
    lines
}

/// A file name's extension, lower case.
fn extension(name: &str) -> Option<String> {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::Opened;

    #[test]
    fn the_search_finds_a_name_a_kind_or_an_identifier_whatever_the_case() {
        let element = super::Element {
            id: h3d_core::Id::from_u128(0xabcd_ef12_0000_0000_0000_0000_0000_0000),
            kind: super::ElementKind::RoofWindow,
            name: "Velux bathroom".to_owned(),
        };
        for query in ["", "  ", "velux", "BATH", "roof win", "abcdef", "ABCD"] {
            assert!(element.matches(query), "{query:?}");
        }
        for query in ["door", "kitchen", "0000ffff"] {
            assert!(!element.matches(query), "{query:?}");
        }
    }

    #[test]
    fn the_list_holds_stairs_texts_and_windows_on_a_slope() {
        // Schema 7's (lot 9h): a bundle holding them lists them, to be selected and removed before their tools come.
        use glam::DVec2;
        use h3d_core::model::{Flight, SlopeWindow, Stair, StairMaterials, StairShape, Text};
        use h3d_core::{Angle, Id, Length};
        let mut level = h3d_core::sample::house().storeys[1].level.clone();
        level.stairs.push(Stair {
            id: Id::from_u128(0x7001),
            name: "Cellar stair".to_owned(),
            start: DVec2::new(5.0, 4.0),
            direction: Angle::ZERO,
            shape: StairShape::Straight,
            flights: vec![Flight { risers: 15 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        });
        level.texts.push(Text {
            id: Id::from_u128(0x7002),
            content: "Attic\nfloored".to_owned(),
            position: DVec2::new(2.0, 2.0),
            size: Length::metres(0.3),
            rotation: Angle::ZERO,
        });
        level.roofs[0].sides[0].windows.push(SlopeWindow {
            id: Id::from_u128(0x7003),
            name: "Velux".to_owned(),
            offset: DVec2::new(2.0, 1.0),
            size: DVec2::new(0.78, 1.18),
            asset: None,
        });
        let listed = super::elements_of(&level);
        let find = |id: u128| listed.iter().find(|e| e.id == Id::from_u128(id)).cloned();
        let (stair, text, window) = (find(0x7001), find(0x7002), find(0x7003));
        assert_eq!(
            stair.map(|e| (e.kind, e.name)),
            Some((super::ElementKind::Stair, "Cellar stair".to_owned()))
        );
        assert_eq!(
            text.map(|e| (e.kind, e.name)),
            Some((super::ElementKind::Text, "Attic".to_owned()))
        );
        assert_eq!(window.map(|e| e.kind), Some(super::ElementKind::RoofWindow));
    }

    #[test]
    fn a_project_opens_on_its_site_a_new_one_on_its_storey() {
        let opened = Opened::sample();
        assert_eq!(opened.level, 0);
        assert_eq!(
            opened.level_names(),
            ["Site", "Ground floor", "First floor"]
        );
        let bytes = opened.bundle.write().unwrap();
        assert_eq!(Opened::read("house.h3d", &bytes).unwrap().level, 0);
        let kept = Opened::kept("house".to_owned(), opened.bundle.clone());
        assert_eq!(kept.level, 0);
        // Begun from scratch, its storey is where the walls go.
        assert_eq!(Opened::new_project().level, 1);
    }

    #[test]
    fn a_selection_describes_its_element() {
        let mut opened = Opened::sample();
        opened.level = 1;
        let ground = opened.shown();
        let (title, lines) = opened.describe(ground.walls[0].id).unwrap();
        assert_eq!(title, "Wall");
        assert!(lines.contains(&"Length: 9.00 m".to_owned()), "{lines:?}");
        let (title, lines) = opened.describe(ground.rooms[0].id).unwrap();
        assert_eq!((title.as_str(), lines[0].as_str()), ("Room", "Living room"));
        let (title, _) = opened.describe(ground.openings[0].id).unwrap();
        assert_eq!(title, "Door");
        assert!(
            opened
                .describe(h3d_core::Id::from_u128(u128::MAX))
                .is_none()
        );
    }

    #[test]
    fn a_bundle_reads_back() {
        let bytes = Opened::sample().bundle.write().unwrap();
        let opened = Opened::read("house.H3D", &bytes).unwrap();
        assert_eq!(opened.bundle.project.name, "Sample house");
        assert!(opened.report.is_none());
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        let error = Opened::read("notes.txt", b"hello").unwrap_err();
        assert!(error.contains("not a project"), "{error}");
        let error = Opened::read("broken.h3d", b"hello").unwrap_err();
        assert!(error.starts_with("broken.h3d: "), "{error}");
        // The cause follows the library's message.
        assert!(error.matches(": ").count() >= 2, "{error}");
    }
}
