//! The project open in the app: read from a `.h3d` bundle, imported on the fly from a `.lhzd` (journal/D-007), or
//! the sample house. Everything works on bytes: the browser hands over no path (journal/D-002).

use h3d_core::model::{Filling, FillingKind, HingeEnd, Level, WallFace};
use h3d_core::{Bundle, Id, Length};
use h3d_lh3d::{Lh3dFile, joins};

/// A project open in the app, and what the user looks at in it.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The project and its files.
    pub bundle: Bundle,
    /// What an import from LH3D converted and left out; `None` for a bundle or the sample.
    pub report: Option<Vec<String>>,
    /// The level shown: 0 is the site, then the storeys upwards.
    pub level: usize,
}

impl Opened {
    /// The sample house, ground floor shown.
    #[must_use]
    pub fn sample() -> Self {
        Self::showing_ground(h3d_core::sample::bundle())
    }

    /// The file `name`, by its extension: a bundle, or an LH3D project imported now.
    ///
    /// # Errors
    ///
    /// A message for the user when the file is neither, or cannot be read.
    pub fn read(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let extension = name
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase());
        match extension.as_deref() {
            Some(h3d_core::bundle::EXTENSION) => {
                let bundle = Bundle::read(bytes).map_err(|error| refused(name, &error))?;
                Ok(Self::showing_ground(bundle))
            }
            Some("lhzd") => {
                let file = Lh3dFile::read(bytes).map_err(|error| refused(name, &error))?;
                let mut imported =
                    h3d_lh3d::import(&file).map_err(|error| refused(name, &error))?;
                let report = report(&imported);
                let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
                stem.clone_into(&mut imported.bundle.project.name);
                let mut opened = Self::showing_ground(imported.bundle);
                opened.report = Some(report);
                Ok(opened)
            }
            _ => Err(format!(
                "{name}: not a project (a .{} bundle or a Live Home 3D .lhzd)",
                h3d_core::bundle::EXTENSION
            )),
        }
    }

    /// A bundle opened on its lowest storey, or on the site when it has none.
    fn showing_ground(bundle: Bundle) -> Self {
        let level = usize::from(!bundle.project.storeys.is_empty());
        Self {
            bundle,
            report: None,
            level,
        }
    }

    /// The levels' names, site first, as the storey selector lists them.
    #[must_use]
    pub fn level_names(&self) -> Vec<String> {
        let storeys = self
            .bundle
            .project
            .storeys
            .iter()
            .enumerate()
            .map(|(i, storey)| {
                if storey.name.is_empty() {
                    format!("Storey {} ({:+.2} m)", i + 1, storey.elevation.in_metres())
                } else {
                    storey.name.clone()
                }
            });
        std::iter::once("Site".to_owned()).chain(storeys).collect()
    }

    /// The level shown, to change it.
    pub fn shown_mut(&mut self) -> &mut Level {
        let storeys = self.bundle.project.storeys.len();
        match self.level.checked_sub(1) {
            Some(storey) if storey < storeys => &mut self.bundle.project.storeys[storey].level,
            _ => &mut self.bundle.project.site,
        }
    }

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
    /// What the selection panel says of element `id` on the level shown: a title and lines of properties.
    #[must_use]
    pub fn describe(&self, id: Id) -> Option<(String, Vec<String>)> {
        let level = self.shown();
        let metres = |length: Length| format!("{:.2} m", length.in_metres());
        if let Some(wall) = level.walls.iter().find(|w| w.id == id) {
            let height = if wall.height_start == wall.height_end {
                metres(wall.height_start)
            } else {
                format!(
                    "{} to {}",
                    metres(wall.height_start),
                    metres(wall.height_end)
                )
            };
            return Some((
                "Wall".to_owned(),
                vec![
                    format!("Length: {}", metres(wall.length())),
                    format!("Thickness: {}", metres(wall.thickness)),
                    format!("Height: {height}"),
                ],
            ));
        }
        if let Some(opening) = level.openings.iter().find(|o| o.id == id) {
            let title = match opening.filling.kind {
                FillingKind::Door => "Door",
                FillingKind::Window => "Window",
                FillingKind::None => "Opening",
            };
            let mut lines = Vec::new();
            if !opening.filling.name.is_empty() {
                lines.push(opening.filling.name.clone());
            }
            if let Some(extent) = opening.extent() {
                lines.push(format!("Width: {}", metres(extent.width)));
                lines.push(format!("Height: {}", metres(extent.head - extent.sill)));
                lines.push(format!("Sill: {}", metres(extent.sill)));
            }
            let filling = &opening.filling;
            if filling.kind != FillingKind::None {
                lines.push(format!(
                    "Leaves: {}{}",
                    filling.leaves,
                    if filling.sliding { ", sliding" } else { "" }
                ));
            }
            if filling.kind != FillingKind::None && !filling.sliding {
                if filling.leaves == 1 {
                    lines.push(match filling.leaf.hinges {
                        HingeEnd::Start => "Hinges: start side".to_owned(),
                        HingeEnd::End => "Hinges: end side".to_owned(),
                    });
                }
                lines.push(match filling.leaf.opens {
                    WallFace::Left => "Opens to: left face".to_owned(),
                    WallFace::Right => "Opens to: right face".to_owned(),
                });
            }
            return Some((title.to_owned(), lines));
        }
        if let Some(room) = level.rooms.iter().find(|r| r.id == id) {
            let mut lines = Vec::new();
            if !room.name.is_empty() {
                lines.push(room.name.clone());
            }
            lines.push(format!("Area: {:.2} m²", room.area()));
            return Some(("Room".to_owned(), lines));
        }
        if let Some(hole) = level.slab_openings.iter().find(|s| s.id == id) {
            return Some((
                "Slab opening".to_owned(),
                vec![format!("Area: {:.2} m²", hole.outline.area())],
            ));
        }
        if let Some(roof) = level.roofs.iter().find(|r| r.id == id) {
            return Some(("Roof".to_owned(), vec![roof.name.clone()]));
        }
        if let Some(measurement) = level.measurements.iter().find(|m| m.id == id) {
            return Some((
                "Dimension".to_owned(),
                vec![format!("Length: {}", metres(measurement.length()))],
            ));
        }
        let object = level.objects.iter().find(|o| o.id == id)?;
        Some((
            "Object".to_owned(),
            vec![
                object.name.clone(),
                format!(
                    "Size: {:.2} × {:.2} × {:.2} m",
                    object.size.x, object.size.y, object.size.z
                ),
            ],
        ))
    }
}

impl Opened {
    /// The filling of the door or window `id` on the level shown, to flip its leaves or count them; `None` for any
    /// other element.
    pub fn filling_mut(&mut self, id: Id) -> Option<&mut Filling> {
        self.shown_mut()
            .openings
            .iter_mut()
            .find(|o| o.id == id && o.filling.kind != FillingKind::None)
            .map(|o| &mut o.filling)
    }
}

/// Why the file `name` was refused, its causes included on one line (`AGENTS.md`, Errors): a library error's
/// message does not repeat its cause.
fn refused(name: &str, error: &dyn std::error::Error) -> String {
    let mut text = format!("{name}: {error}");
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(&next.to_string());
        cause = next.source();
    }
    text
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
            .map(|(why, count)| format!("{count} × {why}: left out")),
    );
    let comparison = joins::compare(
        &imported.bundle.project,
        &imported.corners,
        Length::metres(0.01),
    );
    lines.push(format!(
        "Wall joins: {} of {} corners within 1 cm of LH3D's",
        comparison.within, comparison.corners
    ));
    lines.extend(report.notes.iter().cloned());
    lines
}

#[cfg(test)]
mod tests {
    use super::Opened;

    #[test]
    fn the_sample_opens_on_its_ground_floor() {
        let opened = Opened::sample();
        assert_eq!(opened.level, 1);
        assert_eq!(
            opened.level_names(),
            ["Site", "Ground floor", "First floor"]
        );
        assert_eq!(opened.shown().walls.len(), 5);
    }

    #[test]
    fn a_selection_describes_its_element() {
        let opened = Opened::sample();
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
