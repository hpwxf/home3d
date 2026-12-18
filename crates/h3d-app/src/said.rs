//! The core's errors and problems in the user's language (journal/D-017): each variant given a message
//! of the packs by a `match` that names every one, so that a variant added to the core does not build here until it
//! has its words. The core's own `Display` stays English, for logs and the command line.

use h3d_core::Id;
use h3d_core::bundle::BundleError;
use h3d_core::edit::EditError;
use h3d_core::library::LibraryIssue;
use h3d_core::model::Problem;
use h3d_core::sheet::SheetError;
use h3d_core::solid::Refused;
use h3d_core::underlay::PlacingError;
use h3d_l10n::t;

/// What [`h3d_core::model::Project::validate`] found wrong.
#[must_use]
pub fn problem(problem: Problem) -> String {
    let key = match problem {
        Problem::IdTwice => "id-twice",
        Problem::LayerUnnamed => "layer-unnamed",
        Problem::NoSuchLayer => "no-such-layer",
        Problem::MaterialOutOfRange => "material-out-of-range",
        Problem::TextureSize => "texture-size",
        Problem::StoreyHeight => "storey-height",
        Problem::NotANumber => "not-a-number",
        Problem::SlabOutline => "slab-outline",
        Problem::SlabThickness => "slab-thickness",
        Problem::RoomThroughSlab => "room-through-slab",
        Problem::RoomOverHeight => "room-over-height",
        Problem::Unclimbable => "unclimbable",
        Problem::HiddenNotHere => "hidden-not-here",
        Problem::LayeredNotHere => "layered-not-here",
        Problem::OutlineNotSimple => "outline-not-simple",
        Problem::PanelFace => "panel-face",
        Problem::ObjectTilt => "object-tilt",
        Problem::ObjectSize => "object-size",
        Problem::MeasurementEnds => "measurement-ends",
        Problem::Opacity => "opacity",
        Problem::UnderlaySize => "underlay-size",
        Problem::PanelLayout => "panel-layout",
        Problem::RoofSides => "roof-sides",
        Problem::RoofWindowSize => "roof-window-size",
        Problem::RoofWindowOutline => "roof-window-outline",
        Problem::StairSize => "stair-size",
        Problem::StairWell => "stair-well",
        Problem::StairFlights => "stair-flights",
        Problem::TextSize => "text-size",
        Problem::TextEmpty => "text-empty",
        Problem::WallTooShort => "wall-too-short",
        Problem::WallThickness => "wall-thickness",
        Problem::WallElsewhere => "wall-elsewhere",
        Problem::OpeningOutline => "opening-outline",
        Problem::OpeningTooLong => "opening-too-long",
        Problem::OpeningBelowFloor => "opening-below-floor",
        Problem::SectionalNotDoor => "sectional-not-door",
        Problem::Leaves => "leaves",
        Problem::OpeningsOverlap => "openings-overlap",
    };
    t!("problem", problem = key)
}

/// Why the generator builds no roof.
#[must_use]
pub fn refused(refused: Refused) -> String {
    let key = match refused {
        Refused::Outline => "outline",
        Refused::Side => "side",
        Refused::NoSlope => "no-slope",
        Refused::Overhangs => "overhangs",
        Refused::InLine => "in-line",
        Refused::NearGable => "near-gable",
        Refused::Unbounded => "unbounded",
        Refused::Open => "open",
        Refused::Segment => "segment",
        Refused::Window => "window",
    };
    t!("roof-refused", why = key)
}

/// An edit refused, each issue's element named as `called` names it (its kind, name and level), else by its short
/// identifier.
#[must_use]
pub fn edit_error(error: &EditError, called: &[(Id, String)]) -> String {
    let key = match error {
        EditError::Refused(issues) => {
            let issues: Vec<String> = issues
                .iter()
                .map(|issue| {
                    let element = called
                        .iter()
                        .find(|(id, _)| *id == issue.element)
                        .map_or_else(|| issue.element.short(), |(_, name)| name.clone());
                    t!(
                        "refusal-issue",
                        element = element,
                        problem = problem(issue.problem)
                    )
                })
                .collect();
            return t!("edit-refused", issues = issues.join(&t!("list-separator")));
        }
        EditError::RoofNotBuilt(why) => return t!("edit-roof-not-built", why = refused(*why)),
        EditError::NoElement(id) => return t!("edit-no-element", id = id.short()),
        EditError::NoMaterial(id) => return t!("edit-no-material", id = id.short()),
        EditError::NoLevel => "no-level",
        EditError::CutThroughOpening(_) => "cut-through-opening",
        EditError::CutAtEnd => "cut-at-end",
        EditError::NotACut => "not-a-cut",
        EditError::NotTouching => "not-touching",
        EditError::MergeLeavesHole => "merge-leaves-hole",
        EditError::WallsNotInLine => "walls-not-in-line",
        EditError::ThicknessDiffers => "thickness-differs",
        EditError::TopsDiffer => "tops-differ",
        EditError::MeshWouldTurn => "mesh-would-turn",
        EditError::JointHeld => "joint-held",
        EditError::TooFarToMerge => "too-far-to-merge",
        EditError::NoStoreyBelow => "no-storey-below",
        EditError::NoWallBelow => "no-wall-below",
        EditError::CannotAlign => "cannot-align",
        EditError::RoofWindowAlone(_) => "roof-window-alone",
        EditError::SameWall => "same-wall",
        EditError::SameRoom => "same-room",
        EditError::NoFloorSlab => "no-floor-slab",
        EditError::FloorsDiffer => "floors-differ",
        EditError::NothingToCopy => "nothing-to-copy",
        EditError::NoOuterWalls => "no-outer-walls",
        EditError::EmptyName => "empty-name",
        EditError::LastLayer => "last-layer",
        EditError::NoLayer => "no-layer",
        EditError::LastStorey => "last-storey",
        EditError::StoreysOutOfOrder => "storeys-out-of-order",
        EditError::SameLevel => "same-level",
        EditError::RoofNotGenerated => "roof-not-generated",
        EditError::NoGable => "no-gable",
        EditError::GablesClosed => "gables-closed",
        EditError::GablesUnderFloor => "gables-under-floor",
        EditError::GablesOffFloor => "gables-off-floor",
        EditError::NoRidgeToTurn => "no-ridge-to-turn",
        EditError::GablesOfAnother => "gables-of-another",
    };
    t!("edit-error", error = key)
}

/// Why an underlay was not placed by two points.
#[must_use]
pub fn placing(error: &PlacingError) -> String {
    let key = match error {
        PlacingError::SamePicturePoints => "same-picture-points",
        PlacingError::SamePlanPoints => "same-plan-points",
        PlacingError::NoDistance => "no-distance",
    };
    t!("placing-error", error = key)
}

/// Why a sheet was not made: a view too large for its paper, both sizes in millimetres.
#[must_use]
pub fn sheet(error: &SheetError) -> String {
    /// Millimetres in a metre.
    const MM: f64 = 1000.0;
    match error {
        SheetError::TooLarge {
            scale,
            needed,
            room,
        } => t!(
            "sheet-too-large",
            scale = scale.to_string(),
            needed = format!("{:.0} × {:.0}", needed.x * MM, needed.y * MM),
            room = format!("{:.0} × {:.0}", room.x * MM, room.y * MM)
        ),
    }
}

/// What the library found wrong with one of its files.
#[must_use]
pub fn library_issue(issue: &LibraryIssue) -> String {
    match issue {
        LibraryIssue::BadName { path } => t!("library-bad-name", path = path.as_str()),
        LibraryIssue::NotGltf { path, source } => with_causes(
            t!("library-not-gltf", path = path.as_str()),
            Some(source as &(dyn std::error::Error + 'static)),
        ),
        LibraryIssue::BadMetadata { path, source } => with_causes(
            t!("library-bad-metadata", path = path.as_str()),
            Some(source as &(dyn std::error::Error + 'static)),
        ),
        LibraryIssue::Taken { name, path, first } => t!(
            "library-taken",
            path = path.as_str(),
            name = name.as_str(),
            first = first.as_str()
        ),
    }
}

/// Why a bundle does not open; its causes (the zip's, the system's, the JSON reader's) said after it, in their own
/// words.
#[must_use]
pub fn bundle(error: &BundleError) -> String {
    let said = match error {
        BundleError::Zip(_) => t!("bundle-zip"),
        BundleError::Io(_) => t!("bundle-io"),
        BundleError::Model(_) => t!("bundle-model"),
        BundleError::NotAProject => t!("bundle-not-a-project"),
        BundleError::NewerVersion(schema) => t!(
            "bundle-newer",
            schema = *schema,
            reads = h3d_core::bundle::SCHEMA_VERSION
        ),
        BundleError::OlderVersion(schema) => t!(
            "bundle-older",
            schema = *schema,
            since = h3d_core::bundle::KEPT_SINCE
        ),
        BundleError::BadPath(path) => t!("bundle-bad-path", path = path.as_str()),
        BundleError::MissingFile(path) => t!("bundle-missing-file", path = path.as_str()),
    };
    with_causes(said, std::error::Error::source(error))
}

/// Why a Live Home 3D project does not open; its causes after it, in their own words.
#[must_use]
pub fn lh3d(error: &h3d_lh3d::Error) -> String {
    let said = match error {
        h3d_lh3d::Error::Zip(_) => t!("lh3d-zip"),
        h3d_lh3d::Error::Io(_) => t!("lh3d-io"),
        h3d_lh3d::Error::NoProject => t!("lh3d-no-project"),
        h3d_lh3d::Error::NotUtf8 => t!("lh3d-not-utf8"),
        h3d_lh3d::Error::Xml(_) => t!("lh3d-xml"),
        h3d_lh3d::Error::Unexpected(what) => t!("lh3d-unexpected", what = what.as_str()),
    };
    with_causes(said, std::error::Error::source(error))
}

/// `said`, then each cause of the chain from `cause`, as the core's errors are written (`AGENTS.md`, Errors).
fn with_causes(mut said: String, mut cause: Option<&(dyn std::error::Error + 'static)>) -> String {
    while let Some(next) = cause {
        said.push_str(": ");
        said.push_str(&next.to_string());
        cause = next.source();
    }
    said
}

#[cfg(test)]
mod tests {
    use h3d_core::edit::EditError;
    use h3d_core::model::{Issue, Problem};

    use super::edit_error;

    #[test]
    fn every_problem_and_refusal_reads_in_english_as_the_core_writes_it() {
        use h3d_core::solid::Refused;
        for problem in Problem::ALL {
            assert_eq!(super::problem(problem), problem.to_string(), "{problem:?}");
        }
        for refused in [
            Refused::Outline,
            Refused::Side,
            Refused::NoSlope,
            Refused::Overhangs,
            Refused::InLine,
            Refused::NearGable,
            Refused::Unbounded,
            Refused::Open,
            Refused::Segment,
            Refused::Window,
        ] {
            assert_eq!(super::refused(refused), refused.to_string(), "{refused:?}");
        }
        let id = h3d_core::Id::from_u128(1);
        for error in [
            EditError::NoLevel,
            EditError::CutThroughOpening(id),
            EditError::CutAtEnd,
            EditError::NotACut,
            EditError::NotTouching,
            EditError::MergeLeavesHole,
            EditError::WallsNotInLine,
            EditError::ThicknessDiffers,
            EditError::TopsDiffer,
            EditError::MeshWouldTurn,
            EditError::JointHeld,
            EditError::TooFarToMerge,
            EditError::NoStoreyBelow,
            EditError::NoWallBelow,
            EditError::CannotAlign,
            EditError::RoofWindowAlone(id),
            EditError::SameWall,
            EditError::SameRoom,
            EditError::NoFloorSlab,
            EditError::FloorsDiffer,
            EditError::NothingToCopy,
            EditError::NoOuterWalls,
            EditError::EmptyName,
            EditError::LastLayer,
            EditError::NoLayer,
            EditError::LastStorey,
            EditError::StoreysOutOfOrder,
            EditError::SameLevel,
            EditError::RoofNotGenerated,
            EditError::NoGable,
            EditError::GablesClosed,
            EditError::GablesUnderFloor,
            EditError::GablesOffFloor,
            EditError::NoRidgeToTurn,
            EditError::GablesOfAnother,
        ] {
            assert_eq!(edit_error(&error, &[]), error.to_string(), "{error:?}");
        }
    }

    #[test]
    fn an_edit_refused_reads_in_english_as_the_core_writes_it_and_in_french() {
        let error = EditError::CutAtEnd;
        assert_eq!(edit_error(&error, &[]), error.to_string());
        let id = h3d_core::Id::from_u128(7);
        let refused = EditError::Refused(vec![Issue {
            element: id,
            problem: Problem::OpeningsOverlap,
        }]);
        let called = [(id, "the door on Ground floor".to_owned())];
        assert_eq!(
            edit_error(&refused, &called),
            "the edit would break the model: the door on Ground floor: it overlaps another opening of its wall"
        );
        let catalogue = h3d_l10n::Catalogue::built_in();
        h3d_l10n::install(catalogue.localizer(&["fr".parse().unwrap()]));
        assert_eq!(
            edit_error(&error, &[]),
            "une coupe doit être à l'intérieur du mur, loin de ses extrémités"
        );
        h3d_l10n::install(catalogue.localizer(&[]));
    }
}
