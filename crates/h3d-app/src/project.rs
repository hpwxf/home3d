//! The project open in the app: read from a `.h3d` bundle, imported on the fly from a `.lhzd` (journal/D-007), or
//! the sample house. Everything works on bytes: the browser hands over no path (journal/D-002).

use h3d_core::model::Level;
use h3d_core::{Bundle, Length};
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
