//! From `project.xml` to the model (journal/D-005): the building's structure. What is not converted is counted in the
//! report, with the reason, so nothing is dropped silently.

use std::collections::{BTreeMap, HashMap};

use glam::{DVec2, DVec3};
use h3d_core::bundle::Bundle;
use h3d_core::model::{
    AssetRef, Binding, Filling, FillingKind, FloorSlab, HingeEnd, Leaf, LeafKind, Level,
    Measurement, Object, Opening, Project, Roof, RoofSegment, RoofSide, RoofSideKind,
    RoofSideMaterials, Room, SlabOpening, Storey, Underlay, Wall, WallFace,
};
use h3d_core::{Angle, Id, Length, Polygon};
use roxmltree::Node;

use crate::archive::{Error, Lh3dFile};
use crate::joins::{EndCorners, WallCorners};
use crate::xml::{Place, child, child_objects, class, contour, guid, number, numbers, point3};

/// What an import produced: the bundle, and an account of what was read, left out and noticed.
#[derive(Debug, Clone)]
pub struct Import {
    /// The project and its files.
    pub bundle: Bundle,
    /// What happened.
    pub report: Report,
    /// The corners LH3D computed where walls meet, to measure our joins against (diagnosis only, journal/D-007).
    pub corners: Vec<WallCorners>,
}

/// An account of an import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// How many objects of each kind became model elements.
    pub converted: BTreeMap<String, usize>,
    /// How many were left out, by reason.
    pub skipped: BTreeMap<String, usize>,
    /// Anything noticed on the way that the user may want to check.
    pub notes: Vec<String>,
}

impl Report {
    fn converted(&mut self, what: &str) {
        *self.converted.entry(what.to_owned()).or_default() += 1;
    }

    fn skipped(&mut self, why: &str) {
        *self.skipped.entry(why.to_owned()).or_default() += 1;
    }

    fn note(&mut self, note: String) {
        self.notes.push(note);
    }
}

/// How a level's local coordinates reach the plan: a rotation then a move, composed down the containers.
#[derive(Debug, Clone, Copy)]
struct Frame {
    origin: DVec2,
    rotation: f64,
}

impl Frame {
    const IDENTITY: Self = Self {
        origin: DVec2::ZERO,
        rotation: 0.0,
    };

    fn apply(self, local: DVec2) -> DVec2 {
        DVec2::from_angle(self.rotation).rotate(local) + self.origin
    }

    /// The frame of a child placed by `place` in this one.
    fn then(self, place: &Place) -> Self {
        Self {
            origin: self.apply(place.location.truncate()),
            rotation: self.rotation + place.rotation.in_radians(),
        }
    }
}

/// Imports a project.
///
/// # Errors
/// `project.xml` is not well-formed, or an object misses what its kind requires.
pub fn import(file: &Lh3dFile) -> Result<Import, Error> {
    let document = roxmltree::Document::parse(file.xml())?;
    let project_node = child(document.root_element(), "Project").ok_or(Error::NoProject)?;
    let site_node =
        child(project_node, "Site").ok_or_else(|| Error::Unexpected("no Site".to_owned()))?;
    let (materials, pictures, notes) = crate::materials::read(file);
    let mut importer = Importer {
        file,
        report: Report::default(),
        files: pictures,
        corners: Vec::new(),
        materials,
        variants: HashMap::new(),
        hangings_unread: 0,
        generating: Vec::new(),
    };
    for note in notes {
        importer.report.note(note);
    }
    for _ in &importer.materials {
        importer.report.converted("Material");
    }
    importer.dress_slots(&document);
    let site_frame = Frame::IDENTITY.then(&Place::of(site_node)?);
    let mut project = Project {
        north: north(project_node),
        ..Project::default()
    };

    for node in child_objects(site_node) {
        match class(node) {
            "Building" => {
                let frame = site_frame.then(&Place::of(node)?);
                let elevation = Place::of(node)?.location.z;
                project.storeys = importer.building(node, frame, elevation)?;
            }
            "Wall" => {
                let wall = importer.wall(node, site_frame)?;
                project.site.walls.push(wall);
            }
            "Image" => {
                if let Some(underlay) = importer.underlay(node, site_frame)? {
                    project.site.underlays.push(underlay);
                }
            }
            "Compass" => importer.report.converted("Compass (north)"),
            "Furniture" => {
                let object = importer.object(node, site_frame)?;
                project.site.objects.push(object);
            }
            "Sprite" => {
                let tree = importer.tree(node, site_frame)?;
                project.site.objects.push(tree);
            }
            other => importer.skip(other),
        }
    }
    project.materials.clone_from(&importer.materials);
    for generating in std::mem::take(&mut importer.generating) {
        importer.generate(&mut project, generating);
    }
    // One layer, Main, every element on it (journal/D-013).
    let project = project.with_layers();
    if importer.hangings_unread > 0 {
        importer.report.note(format!(
            "doors and windows whose hanging was not read: {} (a window's symbol shows none, a door's may lack \
             its rectangle); their hinges and the face they open to taken as the default, their meshes drawn as LH3D \
             hangs them until the app is told which hanging they show",
            importer.hangings_unread
        ));
    }
    for issue in project.validate() {
        importer
            .report
            .note(format!("{}: {}", issue.element, issue.problem));
    }
    Ok(Import {
        bundle: Bundle {
            project,
            files: importer.files,
        },
        report: importer.report,
        corners: importer.corners,
    })
}

struct Importer<'f> {
    file: &'f Lh3dFile,
    report: Report,
    /// The files copied into the bundle, by their bundle path.
    files: BTreeMap<String, Vec<u8>>,
    /// LH3D's wall corners, for diagnosis.
    corners: Vec<WallCorners>,
    /// The file's materials, which the elements name (journal/D-005, R4), and their variants an element's own
    /// texture transform makes (lot 4k).
    materials: Vec<h3d_core::model::Material>,
    /// The variant of a material an element's slot transform makes, by the material and the transform's text.
    variants: HashMap<(Id, String), Id>,
    /// How many doors and windows hang as the import could not read (journal/D-005, R13).
    hangings_unread: usize,
    /// The roofs generated once their storeys' walls are all in (lot 11c).
    generating: Vec<Generating>,
}

/// A roof alike once generated (lot 11c), to put in place of LH3D's once the project's storeys are all in: its gables
/// then closed by walls, its upright windows put in them.
struct Generating {
    /// The storey holding it.
    storey: Id,
    /// The roof generated, LH3D's faces and windows dropped, its windows on a slope on its sides.
    generated: Roof,
    /// Its upright windows, as LH3D placed them, each with its mesh in the level's frame and its parts' materials.
    upright: Vec<(h3d_core::model::RoofWindow, Option<WindowMesh>)>,
}

/// A roof window's mesh in the level's frame and its parts' materials.
type WindowMesh = (crate::ogre::Mesh, Vec<Option<h3d_core::model::Material>>);

/// Our asset a tree LH3D draws as a picture becomes (journal/D-011), embedded in the app.
pub const TREE_ASSET: &str = "broadleaf-tree";
/// A common tree's width and height, metres, for a sprite whose size LH3D does not give.
const TREE_WIDTH: f64 = 5.0;
const TREE_HEIGHT: f64 = 7.0;

/// North, from `projectSetup`'s `worldOrientationAngle`, as LH3D stores it (`docs/lh3d-format.md`).
fn north(project: Node<'_, '_>) -> Angle {
    child(project, "projectSetup")
        .and_then(|setup| setup.attribute("worldOrientationAngle"))
        .and_then(|text| text.trim().parse().ok())
        .map_or(Angle::ZERO, Angle::radians)
}

impl Importer<'_> {
    /// Records an object left out, with its reason.
    fn skip(&mut self, class: &str) {
        let why = match class {
            "PathBasedBlock" | "PlanarTerrain" | "WallPanel" => {
                format!("{class}: out of scope for now")
            }
            "RoomSlab (ceiling)" => "RoomSlab ceilings: derived from the storey".to_owned(),
            "Opening (roof)" => "Opening in a roof (roof window): not supported yet".to_owned(),
            other => format!("{other}: not converted yet"),
        };
        self.report.skipped(&why);
    }

    /// The storeys, each with the floor slab that precedes it in the building's list.
    fn building(
        &mut self,
        node: Node<'_, '_>,
        frame: Frame,
        elevation: f64,
    ) -> Result<Vec<Storey>, Error> {
        let mut storeys = Vec::new();
        let mut floor = None;
        for item in child_objects(node) {
            match class(item) {
                "BuildingSlab" => {
                    let place = Place::of(item)?;
                    let outline = Polygon::new(
                        contour(item.attribute("materialContour").unwrap_or_default())
                            .into_iter()
                            .map(|p| frame.then(&place).apply(p))
                            .collect(),
                    );
                    floor = Some(FloorSlab {
                        outline,
                        thickness: Length::metres(number(item, "slabThickness")?),
                        materials: h3d_core::model::SlabMaterials {
                            top: self.slot(item, 0),
                            edge: self.slot(item, 1),
                            under: self.slot(item, 2),
                        },
                    });
                    self.report.converted("BuildingSlab");
                }
                "BuildingStorey" => {
                    let place = Place::of(item)?;
                    let id = guid(item)?;
                    let storey = Storey {
                        id,
                        name: item.attribute("customName").unwrap_or_default().to_owned(),
                        elevation: Length::metres(elevation + place.location.z),
                        height: Length::metres(number(item, "storeyHeight")?),
                        floor: floor.take(),
                        level: self.level(item, frame.then(&place), id)?,
                    };
                    storeys.push(storey);
                    self.report.converted("BuildingStorey");
                }
                other => self.skip(other),
            }
        }
        if floor.is_some() {
            self.report
                .skipped("BuildingSlab above the top storey (its ceiling): not modelled");
        }
        Ok(storeys)
    }

    /// A storey's elements. Openings come last: they need their walls.
    fn level(&mut self, node: Node<'_, '_>, frame: Frame, storey: Id) -> Result<Level, Error> {
        let mut level = Level::default();
        let mut openings = Vec::new();
        for item in child_objects(node) {
            match class(item) {
                "Wall" => level.walls.push(self.wall(item, frame)?),
                "Opening" => openings.push(item),
                "RoomSlab" => {
                    if item.attribute("slabType") == Some("1") {
                        self.skip("RoomSlab (ceiling)");
                    } else {
                        level.rooms.push(self.room(item, frame)?);
                    }
                }
                "SlabOpening" => {
                    let outline = outline(item, "materialContour", frame)?;
                    level.slab_openings.push(SlabOpening {
                        id: guid(item)?,
                        outline,
                    });
                    self.report.converted("SlabOpening");
                }
                "Roof" => {
                    let (roof, panels) = self.roof(item, frame, storey)?;
                    level.roofs.push(roof);
                    level.panels.extend(panels);
                }
                "Measurement" => level.measurements.push(self.measurement(item, frame)?),
                "Furniture" => level.objects.push(self.object(item, frame)?),
                "Sprite" => level.objects.push(self.tree(item, frame)?),
                "Image" => {
                    if let Some(underlay) = self.underlay(item, frame)? {
                        level.underlays.push(underlay);
                    }
                }
                other => self.skip(other),
            }
        }
        // Which wall holds which opening, from each wall's `openings` list.
        let mut hosts: HashMap<Id, Id> = HashMap::new();
        for item in child_objects(node).filter(|item| class(*item) == "Wall") {
            let wall = guid(item)?;
            if let Some(list) = child(item, "openings") {
                for (name, value) in list.attributes().map(|a| (a.name(), a.value())) {
                    if name.starts_with('_')
                        && let Ok(opening) = value.parse()
                    {
                        hosts.insert(opening, wall);
                    }
                }
            }
        }
        for item in openings {
            let id = guid(item)?;
            let listed = hosts.get(&id).and_then(|wall| level.wall(*wall));
            let host = if let Some(wall) = listed {
                Some(wall)
            } else {
                // LH3D sometimes lists an opening under a wall of another storey: find its wall by geometry.
                let found = host_by_geometry(item, &level.walls, frame)?;
                if let Some(wall) = found {
                    self.report.note(format!(
                        "opening {id}: no wall of its storey lists it; placed in wall {} by geometry",
                        wall.id
                    ));
                }
                found
            };
            if let Some(wall) = host {
                let opening = self.opening(item, wall, frame)?;
                level.openings.push(opening);
            } else {
                self.report
                    .skipped("Opening outside every wall of its storey");
                self.report
                    .note(format!("opening {id}: in no wall of its storey; left out"));
            }
        }
        Ok(level)
    }

    /// A dimension line: its ends in the level's frame, each bound to an element or free.
    fn measurement(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Measurement, Error> {
        let id = guid(node)?;
        let limits: Vec<Node<'_, '_>> = child(node, "measurementLimits")
            .into_iter()
            .flat_map(|list| list.children())
            .filter(|limit| limit.attribute("spatialPoint").is_some())
            .collect();
        let [first, second] = limits.as_slice() else {
            return Err(Error::Unexpected(format!(
                "measurement {id} with {} ends",
                limits.len()
            )));
        };
        let end = |limit: &Node<'_, '_>| -> Result<(DVec3, Option<Binding>), Error> {
            let point = point3(limit.attribute("spatialPoint").unwrap_or_default())?;
            let binding = if limit.attribute("isBoundToElement") == Some("1") {
                limit
                    .attribute("boundElementGUID")
                    .and_then(|text| text.parse().ok())
                    .map(|element| Binding {
                        element,
                        point: limit
                            .attribute("measurementPointIndex")
                            .and_then(|text| text.parse().ok())
                            .unwrap_or(0),
                    })
            } else {
                None
            };
            Ok((frame.apply(point.truncate()).extend(point.z), binding))
        };
        let ((start, start_binding), (end_point, end_binding)) = (end(first)?, end(second)?);
        self.report.converted("Measurement");
        Ok(Measurement {
            id,
            start,
            end: end_point,
            offset: Length::metres(
                node.attribute("distanceToLine")
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0.0),
            ),
            bindings: [start_binding, end_binding],
        })
    }

    /// An underlay: the image copied into the bundle, its rectangle (`rect`, metres around its place) and opacity.
    /// `None`, reported, when its image is not in the archive.
    fn underlay(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Option<Underlay>, Error> {
        let id = guid(node)?;
        let place = Place::of(node)?;
        let local = frame.then(&place);
        let item = node.descendants().find(|item| {
            item.attribute("image2Dname").is_some() && item.attribute("rect").is_some()
        });
        let Some(item) = item else {
            self.report.skipped("Image without a picture");
            return Ok(None);
        };
        let name = item.attribute("image2Dname").unwrap_or_default();
        let Some(bytes) = self.file.file(&format!("Images/{name}")) else {
            self.report
                .skipped("Image whose picture is not in the archive");
            self.report
                .note(format!("underlay {id}: Images/{name} is missing; left out"));
            return Ok(None);
        };
        let [x, y, width, height] = numbers(item.attribute("rect").unwrap_or_default())[..] else {
            return Err(Error::Unexpected(format!(
                "underlay {id} with rect `{}`",
                item.attribute("rect").unwrap_or_default()
            )));
        };
        let image = format!("images/{}", name.replace(['/', '\\'], "_"));
        self.files.insert(image.clone(), bytes.to_vec());
        self.report.converted("Image (underlay)");
        Ok(Some(Underlay {
            id,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            image,
            centre: local.apply(DVec2::new(x + width / 2.0, y + height / 2.0)),
            size: DVec2::new(width, height),
            rotation: Angle::radians(local.rotation),
            opacity: node
                .attribute("image2DOpacity")
                .and_then(|t| t.parse().ok())
                .unwrap_or(1.0),
        }))
    }

    /// A placed object. Its mesh, read from Ogre's format with LH3D's item transform and the object's scale applied,
    /// becomes `meshes/<id>.glb` in the bundle; its size is the mesh's extent. Without a readable mesh, the object
    /// keeps the bounding box LH3D records, and the report says why.
    fn object(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Object, Error> {
        let id = guid(node)?;
        let place = Place::of(node)?;
        let (mesh, size) = self.element_mesh(
            node,
            (&format!("object {id}"), "its bounding box stands in"),
            place.scale,
        )?;
        let asset = mesh.map(|mesh| {
            let path = format!("meshes/{id}.glb");
            let materials = self.part_materials(node, &mesh);
            self.files
                .insert(path.clone(), crate::glb::write_coloured(&mesh, &materials));
            AssetRef::Bundle(path)
        });
        self.report.converted(if asset.is_some() {
            "Furniture (with its mesh)"
        } else {
            "Furniture (bounding box)"
        });
        Ok(Object {
            id,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            asset,
            position: frame
                .apply(place.location.truncate())
                .extend(place.location.z),
            rotation: Angle::radians(frame.rotation) + place.rotation,
            size,
            tilt: h3d_core::units::Angle::ZERO,
        })
    }

    /// LH3D's upright picture of a tree (`Sprite`) as our broadleaf tree (journal/D-011): its crown
    /// its plan symbol's rectangle (`viewType="4"`), centred where the rectangle is, as high as its picture (its
    /// slot's `materialTransforms`' second number, the picture's height in metres). Its place's scale is not applied:
    /// no sprite seen has one, and whether LH3D writes the rectangle and the transform scaled or not is not known. A
    /// size LH3D does not give takes a common tree's, the report saying which.
    fn tree(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Object, Error> {
        let id = guid(node)?;
        let place = Place::of(node)?;
        let rect = child(node, "representations")
            .into_iter()
            .flat_map(|representations| representations.children())
            .filter(|representation| representation.attribute("viewType") == Some("4"))
            .flat_map(|representation| representation.descendants())
            .filter_map(|item| item.attribute("rect"))
            .map(crate::xml::numbers)
            .find_map(|rect| match rect[..] {
                [x, y, width, height] if width > 0.0 && height > 0.0 => Some((
                    DVec2::new(x + width / 2.0, y + height / 2.0),
                    DVec2::new(width, height),
                )),
                _ => None,
            });
        let height = child(node, "materialTransforms")
            .and_then(|transforms| transforms.attribute("_0"))
            .map(crate::xml::numbers)
            .and_then(|numbers| numbers.get(1).copied())
            .filter(|height| *height > 0.0);
        let missing: Vec<&str> = [
            rect.is_none().then_some("its plan symbol's rectangle"),
            height.is_none().then_some("its picture's height"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !missing.is_empty() {
            self.report.note(format!(
                "tree {id}: {} not given, a common tree's taken ({TREE_WIDTH} m across, {TREE_HEIGHT} m high)",
                missing.join(" and ")
            ));
        }
        let (offset, crown) = rect.unwrap_or((DVec2::ZERO, DVec2::splat(TREE_WIDTH)));
        let local = frame.then(&place);
        self.report.converted("Sprite (as a broadleaf tree)");
        Ok(Object {
            id,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            asset: Some(AssetRef::Library(TREE_ASSET.to_owned())),
            position: local.apply(offset).extend(place.location.z),
            rotation: Angle::radians(local.rotation),
            size: crown.extend(height.unwrap_or(TREE_HEIGHT)),
            tilt: h3d_core::units::Angle::ZERO,
        })
    }

    fn wall(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Wall, Error> {
        let place = Place::of(node)?;
        let local = frame.then(&place);
        let control = |name: &str| -> Result<DVec3, Error> {
            point3(
                node.attribute(name)
                    .ok_or_else(|| Error::Unexpected(format!("a Wall without {name}")))?,
            )
        };
        let (start, middle, end) = (
            control("control0")?,
            control("control1")?,
            control("control2")?,
        );
        let id = guid(node)?;
        if (middle.z - f64::midpoint(start.z, end.z)).abs() > 0.001 {
            self.report.note(format!(
                "wall {id}: its top is curved (heights {:.2}, {:.2}, {:.2} m); imported as a straight slope",
                start.z, middle.z, end.z
            ));
        }
        if place.tilted {
            self.report.note(format!(
                "wall {id}: tilted out of the plan; its tilt is ignored"
            ));
        }
        self.report.converted("Wall");
        let wall = Wall {
            id,
            start: local.apply(DVec2::new(start.x, 0.0)),
            end: local.apply(DVec2::new(end.x, 0.0)),
            thickness: Length::metres(number(node, "thickness")?),
            height_start: Length::metres(place.location.z + start.z),
            height_end: Length::metres(place.location.z + end.z),
            // LH3D's slots in its wall panel's order: left, right, start, end, top (`docs/lh3d-format.md`).
            materials: h3d_core::model::WallMaterials {
                left: self.slot(node, 0),
                right: self.slot(node, 1),
                ends: self.slot(node, 2),
                top: self.slot(node, 4),
            },
            apex: None,
            closes: None,
            roof: None,
        };
        let corners = |name: &str| -> Option<EndCorners> {
            let connect = child(node, name)?;
            let point = |attribute: &str| -> Option<DVec2> {
                match numbers(connect.attribute(attribute)?)[..] {
                    [along, across] => Some(local.apply(DVec2::new(along, across))),
                    _ => None,
                }
            };
            let (a, b) = (point("leftPoint")?, point("rightPoint")?);
            // LH3D names the sides looking out of the end; ours are seen along the wall: sort by side.
            let side = |p: DVec2| (p - wall.start).perp_dot(wall.direction());
            Some(if side(a) < side(b) {
                EndCorners { left: a, right: b }
            } else {
                EndCorners { left: b, right: a }
            })
        };
        let (at_start, at_end) = (corners("wallConnect0"), corners("wallConnect1"));
        if at_start.is_some() || at_end.is_some() {
            self.corners.push(WallCorners {
                wall: id,
                start: at_start,
                end: at_end,
            });
        }
        Ok(wall)
    }

    /// An opening, its outline carried into its wall's frame: along the wall from the wall's start, up from the
    /// level's floor (the opening's `place` `z` is its sill).
    fn opening(&mut self, node: Node<'_, '_>, wall: &Wall, frame: Frame) -> Result<Opening, Error> {
        let place = Place::of(node)?;
        let local = frame.then(&place);
        let origin = local.apply(DVec2::ZERO);
        let along = local.apply(DVec2::X) - origin;
        let sense = if along.dot(wall.direction()) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let position = (origin - wall.start).dot(wall.direction());
        let points = contour(node.attribute("materialContour").unwrap_or_default());
        // A mirrored opening: its contour starts at its far end, not at its origin (how LH3D marks a door hung on
        // the other side).
        let mirrored = points.first().is_some_and(|first| {
            let (low, high) = points
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| {
                    (l.min(p.x), h.max(p.x))
                });
            first.x > f64::midpoint(low, high)
        });
        let outline = Polygon::new(
            points
                .into_iter()
                .map(|p| DVec2::new(sense * p.x, p.y + place.location.z))
                .collect(),
        );
        let id = guid(node)?;
        let filling_node =
            child_objects(node).find(|item| matches!(class(*item), "Door" | "Window"));
        let mut hanging_read = false;
        let mut filling = filling_node.map_or(
            Filling {
                kind: FillingKind::None,
                name: String::new(),
                asset: None,
                leaf: Leaf::default(),
                leaves: 1,
                sliding: false,
                fitted: None,
                mesh_hanging: None,
                leaf_kind: LeafKind::Rigid,
            },
            |item| {
                let kind = if class(item) == "Door" {
                    FillingKind::Door
                } else {
                    FillingKind::Window
                };
                let symbol = Symbol::of(item);
                hanging_read = kind == FillingKind::Door
                    && symbol.as_ref().is_some_and(|symbol| symbol.side.is_some());
                Filling {
                    kind,
                    name: item.attribute("customName").unwrap_or_default().to_owned(),
                    asset: None,
                    leaf: symbol
                        .as_ref()
                        .filter(|_| kind == FillingKind::Door)
                        .map_or_else(Leaf::default, |symbol| symbol.leaf(sense, mirrored)),
                    leaves: symbol.as_ref().map_or(1, Symbol::leaves),
                    sliding: symbol.as_ref().is_some_and(Symbol::sliding),
                    fitted: None,
                    mesh_hanging: None,
                    leaf_kind: LeafKind::Rigid,
                }
            },
        );
        if let Some(item) = filling_node {
            filling.asset = self.filling_mesh(item, frame, (wall, position), id)?;
            if !hanging_read {
                self.hangings_unread += 1;
            }
        }
        // The hanging its mesh shows, where the symbol told it (journal/D-005, R13).
        if hanging_read && filling.asset.is_some() {
            filling.mesh_hanging = Some(filling.leaf);
        }
        self.report
            .converted(match (filling.kind, filling.asset.is_some()) {
                (FillingKind::Door, true) => "Opening (door, with its mesh)",
                (FillingKind::Window, true) => "Opening (window, with its mesh)",
                (FillingKind::Door, false) => "Opening (door)",
                (FillingKind::Window, false) => "Opening (window)",
                (FillingKind::None, _) => "Opening (empty)",
            });
        Ok(Opening {
            id,
            wall: wall.id,
            position: Length::metres(position),
            outline,
            filling,
        })
    }

    fn room(&mut self, node: Node<'_, '_>, frame: Frame) -> Result<Room, Error> {
        self.report.converted("RoomSlab (room)");
        Ok(Room {
            id: guid(node)?,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            outline: outline(node, "materialContour", frame)?,
            floor: self.slot(node, 0),
            floor_offset: Length::ZERO,
        })
    }

    /// A roof: its outline and sides, and LH3D's computed faces as an imported shape (journal/D-005). A face's points
    /// reach the roof's frame through the face's matrix, then its side's base point and orientation.
    fn roof(
        &mut self,
        node: Node<'_, '_>,
        frame: Frame,
        storey: Id,
    ) -> Result<(Roof, Vec<h3d_core::model::Panel>), Error> {
        let place = Place::of(node)?;
        let local = frame.then(&place);
        let id = guid(node)?;
        let outline = Polygon::new(
            contour(node.attribute("customContour").unwrap_or_default())
                .into_iter()
                .map(|p| local.apply(p))
                .collect(),
        );
        let mut sides: Vec<SideRead> = Vec::new();
        let mut faces = Vec::new();
        let mut tops = Vec::new();
        let mut windows = Vec::new();
        let mut meshes = HashMap::new();
        let mut panels = Vec::new();
        for item in child_objects(node) {
            match class(item) {
                "RoofSide" => {
                    let slots = [0, 1, 2].map(|i| self.slot(item, i));
                    let (side, side_faces, edge, side_tops) =
                        Self::roof_side(item, local, place.location.z, slots)?;
                    let index = item
                        .attribute("roofIndex")
                        .and_then(|text| text.parse().ok())
                        .unwrap_or(i64::MAX);
                    tops.push((sides.len(), side_tops));
                    sides.push((index, edge, side));
                    faces.extend(side_faces);
                }
                "Opening" => {
                    if let Some((window, mesh)) = self.roof_window(item, local, place.location.z)? {
                        if let Some(mesh) = mesh {
                            meshes.insert(window.id, mesh);
                        }
                        windows.push(window);
                    }
                }
                "WallPanel" => panels.extend(self.panel(item, local, place.location.z)?),
                other => self.skip(other),
            }
        }
        let edges = self.sides_on_edges(id, &outline, &sides);
        let (sides, tops) = ordered(sides, &tops, edges.as_deref());
        if sides.len() != outline.points().len() {
            self.report.note(format!(
                "roof {id}: {} sides for an outline of {} edges",
                sides.len(),
                outline.points().len()
            ));
        }
        let roof = Roof {
            id,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            outline,
            base: Length::metres(place.location.z),
            sides,
            imported_faces: faces,
            windows,
        };
        // Every window's mesh in the bundle, as LH3D placed it: a roof generated later takes back those on a slope
        // and moves those upright into their walls' frames.
        for window in &roof.windows {
            if let Some((mesh, materials)) = meshes.get(&window.id) {
                self.files.insert(
                    format!("meshes/{}.glb", window.id),
                    crate::glb::write_coloured(mesh, materials),
                );
            }
        }
        let generated = if edges.is_some() {
            crate::roofs::generated(&roof, &tops)
        } else {
            Err("its sides not found on its outline's edges".to_owned())
        };
        match generated {
            Ok(generated) => self.generating.push(Generating {
                storey,
                generated: generated.roof,
                upright: generated
                    .upright
                    .into_iter()
                    .map(|window| {
                        let mesh = meshes.remove(&window.id);
                        (window, mesh)
                    })
                    .collect(),
            }),
            Err(why) => self.keep(&roof, &why),
        }
        Ok((roof, panels))
    }

    /// Which of the roof `id`'s `sides`, as read, lies on each edge of its `outline`, the edges in order: each on the
    /// edge its base point and its orientation lie along (within a centimetre), from either end, as LH3D places it;
    /// `roofIndex` numbers them the other way round the outline on some roofs (three of the user's). `None`, noted,
    /// where they do not all find an edge of their own: the caller takes them in `roofIndex`'s order.
    fn sides_on_edges(
        &mut self,
        id: Id,
        outline: &Polygon,
        sides: &[SideRead],
    ) -> Option<Vec<usize>> {
        // How far from straight a side's direction may lie from its edge's and be the same: LH3D writes both apart,
        // each to its own precision; a ten-thousandth of the cosine, under a degree, far inside any two edges' turn.
        const SAME_WAY: f64 = 1e-4;
        let near = crate::roofs::ALIKE;
        let points = outline.points();
        let n = points.len();
        // LH3D lists a roof's sides either way round its outline: a side starts at its edge's first point running
        // along it, or at its last running back.
        let edge = |(start, along): (DVec2, DVec2)| {
            (0..n).find(|&k| {
                let (first, last) = (points[k], points[(k + 1) % n]);
                let direction = (last - first).normalize_or_zero();
                (first.distance(start) < near && direction.dot(along) > 1.0 - SAME_WAY)
                    || (last.distance(start) < near && direction.dot(along) < SAME_WAY - 1.0)
            })
        };
        let found: Vec<Option<usize>> = sides.iter().map(|(_, at, _)| edge(*at)).collect();
        let mut taken: Vec<usize> = found.iter().flatten().copied().collect();
        taken.sort_unstable();
        taken.dedup();
        if sides.len() == n && taken.len() == n && found.iter().all(Option::is_some) {
            // The side read on each edge, the edges in order.
            let mut placed: Vec<(usize, usize)> = found
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(read, edge)| (edge, read))
                .collect();
            placed.sort_unstable();
            return Some(placed.into_iter().map(|(_, read)| read).collect());
        }
        self.report.note(format!(
            "roof {id}: its sides not found on its outline's edges, taken in their roofIndex's order"
        ));
        None
    }

    /// The roof `roof` keeps LH3D's faces and windows, for `why`, said in the report (journal/D-005): the exception,
    /// for what the generator cannot make like LH3D.
    fn keep(&mut self, roof: &Roof, why: &str) {
        self.report.converted("Roof (LH3D's faces kept)");
        self.report
            .note(format!("roof {}: LH3D's faces kept, {why}", roof.id));
        for window in &roof.windows {
            self.report.converted(if window.asset.is_some() {
                "Roof window (with its mesh)"
            } else {
                "Roof window"
            });
        }
    }

    /// Puts `generating`'s roof in place of LH3D's in `project` (lot 11c): its gables closed by walls bound to it (Close
    /// the gables, journal/D-009), each upright window put in the wall holding it, its mesh carried into its opening's
    /// frame; the meshes of its windows on a slope dropped, our kit drawing them. Where the gables do not close or a
    /// window finds no wall, `project` keeps LH3D's roof, said.
    fn generate(&mut self, project: &mut Project, generating: Generating) {
        let Generating {
            storey,
            generated,
            upright,
        } = generating;
        let id = generated.id;
        let mut trial = project.clone();

        let slot = storey_level(&mut trial, storey)
            .roofs
            .iter_mut()
            .find(|roof| roof.id == id)
            .expect("the roof read in its storey");
        let lh3d = std::mem::replace(slot, generated);
        let fresh = trial.fresh_id();
        let closing = h3d_core::edit::Edit::CloseGables {
            level: h3d_core::edit::LevelRef::Storey(storey),
            roof: id,
            fresh,
        };
        let closed = match h3d_core::edit::apply(&mut trial, &closing) {
            Ok(closed) => Some(closed),
            Err(h3d_core::edit::EditError::NoGable) => None,
            // Nothing left to close: another roof's walls close them, or walls of this roof's height already, or the
            // gables come nowhere above the floor (11c's review), or lie off a storey's slab above the ground, open
            // there as an overhang (the user's check of 11e).
            Err(
                error @ (h3d_core::edit::EditError::GablesOfAnother
                | h3d_core::edit::EditError::GablesClosed
                | h3d_core::edit::EditError::GablesUnderFloor
                | h3d_core::edit::EditError::GablesOffFloor),
            ) => Some(format!("its gables left: {error}")),
            Err(error) => {
                return self.keep(&lh3d, &format!("its gables not closed: {error}"));
            }
        };
        let level = storey_level(&mut trial, storey);
        let mut openings = Vec::new();
        for (window, mesh) in upright {
            let Some(wall) = crate::roofs::host(level, id, &window) else {
                return self.keep(
                    &lh3d,
                    &format!(
                        "window {} in none of the walls closing its gables",
                        window.id
                    ),
                );
            };
            let (position, outline) = crate::roofs::in_wall(wall, &window);
            let asset = mesh.map(|(mut mesh, materials)| {
                crate::roofs::carry_into_opening(&mut mesh, wall, position);
                (mesh, materials)
            });
            openings.push((
                Opening {
                    id: window.id,
                    wall: wall.id,
                    position: Length::metres(position),
                    outline,
                    filling: Filling {
                        kind: FillingKind::Window,
                        name: window.name.clone(),
                        asset: asset
                            .as_ref()
                            .map(|_| AssetRef::Bundle(format!("meshes/{}.glb", window.id))),
                        leaf: Leaf::default(),
                        leaves: 1,
                        sliding: false,
                        fitted: None,
                        mesh_hanging: None,
                        leaf_kind: LeafKind::Rigid,
                    },
                },
                asset,
            ));
        }
        for (opening, asset) in openings {
            if let Some((mesh, materials)) = asset {
                self.files.insert(
                    format!("meshes/{}.glb", opening.id),
                    crate::glb::write_coloured(&mesh, &materials),
                );
            }
            // A window's hanging, which LH3D's symbol does not show (journal/D-005, R13).
            self.hangings_unread += 1;
            self.report.converted("Roof window (in its gable's wall)");
            level.openings.push(opening);
        }
        let generated = level
            .roofs
            .iter()
            .find(|roof| roof.id == id)
            .expect("the roof put in");
        for window in generated.slope_windows() {
            self.files.remove(&format!("meshes/{}.glb", window.id));
            self.report
                .converted("Roof window (on its slope, drawn from our kit)");
        }
        self.report.converted("Roof (generated)");
        if let Some(closed) = closed {
            self.report.note(format!("roof {id}: generated; {closed}"));
        }
        *project = trial;
    }

    /// A wall panel among a roof's products (journal/D-005, R7), or `None`, noted, for one with no outline or no
    /// thickness: its outline an opening's (`x` along, `y` up), extruded by its thickness towards its own `-y`, as
    /// LH3D draws it; its outer face that side, tilted by its place's whole rotation and carried from the roof's
    /// frame (`roof`, its base `base` high) into the level's; its slots `_0` its face, `_1` the rest.
    fn panel(
        &mut self,
        node: Node<'_, '_>,
        roof: Frame,
        base: f64,
    ) -> Result<Option<h3d_core::model::Panel>, Error> {
        let id = guid(node)?;
        let place = Place::of(node)?;
        let thickness: f64 = node
            .attribute("thickness")
            .and_then(|text| text.parse().ok())
            .unwrap_or(0.0);
        let carry = |local: DVec3| roof.apply(local.truncate()).extend(base + local.z);
        let mut face: Vec<DVec3> = Polygon::new(contour(
            node.attribute("materialContour").unwrap_or_default(),
        ))
        .points()
        .iter()
        .map(|p| carry(place.orientation * DVec3::new(p.x, -thickness, p.y) + place.location))
        .collect();
        if face.len() < 3 || !thickness.is_finite() || thickness <= 0.0 {
            self.report.note(format!(
                "wall panel {id}: no outline or no thickness, left out"
            ));
            return Ok(None);
        }
        // Counter-clockwise seen from outside, its `-y`.
        let outward =
            glam::DQuat::from_rotation_z(roof.rotation) * place.orientation * DVec3::NEG_Y;
        let newell: DVec3 = (0..face.len())
            .map(|i| face[i].cross(face[(i + 1) % face.len()]))
            .sum();
        if newell.dot(outward) < 0.0 {
            face.reverse();
        }
        self.report.converted("Wall panel");
        Ok(Some(h3d_core::model::Panel {
            id,
            name: node.attribute("customName").unwrap_or_default().to_owned(),
            face,
            thickness: Length::metres(thickness),
            materials: h3d_core::model::PanelMaterials {
                face: self.slot(node, 0),
                rest: self.slot(node, 1),
            },
        }))
    }

    /// A roof window (journal/D-005, R5), or `None`, noted, for one with no outline: its outline, an opening's (`x`
    /// along, `y` up) tilted onto its slope by its place's whole rotation, and its filling's mesh, each carried from
    /// the roof's frame (`roof`, its base `base` high) into the level's.
    fn roof_window(
        &mut self,
        node: Node<'_, '_>,
        roof: Frame,
        base: f64,
    ) -> Result<Option<(h3d_core::model::RoofWindow, Option<WindowMesh>)>, Error> {
        let id = guid(node)?;
        let place = Place::of(node)?;
        let carry = |local: DVec3| roof.apply(local.truncate()).extend(base + local.z);
        // Its closing point, which LH3D repeats, dropped as a polygon drops it.
        let outline: Vec<DVec3> = Polygon::new(contour(
            node.attribute("materialContour").unwrap_or_default(),
        ))
        .points()
        .iter()
        .map(|p| carry(place.orientation * DVec3::new(p.x, 0.0, p.y) + place.location))
        .collect();
        if outline.len() < 3 {
            self.report
                .note(format!("roof window {id}: no outline, left out"));
            return Ok(None);
        }
        let filling = child_objects(node).find(|item| matches!(class(*item), "Door" | "Window"));
        let mut asset = None;
        let mut kept = None;
        if let Some(item) = filling {
            let fill = Place::of(item)?;
            let what = format!("roof window {id}");
            let (mesh, _) =
                self.element_mesh(item, (&what, "drawn without its mesh in 3D"), fill.scale)?;
            if let Some(mut mesh) = mesh {
                let turn = glam::DQuat::from_rotation_z(roof.rotation) * fill.orientation;
                for part in &mut mesh.parts {
                    for p in &mut part.positions {
                        let world =
                            carry(fill.orientation * DVec3::from(p.map(f64::from)) + fill.location);
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "back to the mesh's own precision"
                        )]
                        {
                            *p = world.to_array().map(|c| c as f32);
                        }
                    }
                    for n in part.normals.iter_mut().flatten() {
                        let world = turn * DVec3::from(n.map(f64::from));
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "back to the mesh's own precision"
                        )]
                        {
                            *n = world.to_array().map(|c| c as f32);
                        }
                    }
                }
                let materials = self.part_materials(item, &mesh);
                asset = Some(AssetRef::Bundle(format!("meshes/{id}.glb")));
                kept = Some((mesh, materials));
            }
        }
        Ok(Some((
            h3d_core::model::RoofWindow {
                id,
                name: filling
                    .and_then(|item| item.attribute("customName"))
                    .unwrap_or_default()
                    .to_owned(),
                outline,
                asset,
            },
            kept,
        )))
    }

    /// A roof side and its faces, each in the material its kind takes of the side's `slots`: the outside for its top
    /// or a gable's face (kinds 2 and 4), the inside for their backs (kinds 3 and 5), the edges' for the rest
    /// (`docs/lh3d-format.md`).
    fn roof_side(
        node: Node<'_, '_>,
        roof: Frame,
        base: f64,
        slots: [Option<Id>; 3],
    ) -> Result<RoofSideRead, Error> {
        let (kind, thickness, overhang, above) = segments_of(node)?;
        let base_point = point3(node.attribute("roofBasePt0").unwrap_or("0,0,0"))?;
        let orientation = match numbers(node.attribute("roofBaseOri").unwrap_or("1,0")).as_slice() {
            [x, y, ..] => DVec2::new(*x, *y).normalize_or(DVec2::X),
            _ => DVec2::X,
        };
        let mut faces = Vec::new();
        let mut tops = Vec::new();
        for face in child(node, "roofFaces")
            .into_iter()
            .flat_map(|list| list.children())
            .filter(|face| face.attribute("matrix4").is_some())
        {
            let m = numbers(face.attribute("matrix4").unwrap_or_default());
            if m.len() != 16 {
                continue;
            }
            let material = match face.attribute("kind") {
                Some("2" | "4") => slots[0],
                Some("3" | "5") => slots[1],
                _ => slots[2],
            };
            let transform = |x: f64, y: f64| {
                let p = DVec3::new(
                    m[0] * x + m[1] * y + m[3],
                    m[4] * x + m[5] * y + m[7],
                    m[8] * x + m[9] * y + m[11],
                );
                let along = orientation * p.x + orientation.perp() * p.y;
                let plan = roof.apply(base_point.truncate() + along);
                plan.extend(base + base_point.z + p.z)
            };
            for contour in child(face, "polyContour")
                .into_iter()
                .flat_map(|list| list.attributes())
                .filter(|a| a.name().starts_with('_'))
            {
                let points: Vec<DVec3> = numbers(contour.value())
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&[x, y]| transform(x, y))
                    .collect();
                if points.len() >= 3 {
                    if face.attribute("kind") == Some("2") {
                        tops.push(points.clone());
                    }
                    faces.push(h3d_core::model::RoofFace { points, material });
                }
            }
        }
        // Where its edge starts in the level's plan, and which way it runs.
        let start = roof.apply(base_point.truncate());
        let along = DVec2::from_angle(roof.rotation).rotate(orientation);
        Ok((
            RoofSide {
                kind,
                overhang: Length::metres(overhang),
                thickness: Length::metres(thickness),
                // A generated roof's, as LH3D dresses its faces.
                materials: RoofSideMaterials {
                    top: slots[0],
                    under: slots[1],
                    edge: slots[2],
                },
                panels: None,
                windows: Vec::new(),
                above,
            },
            faces,
            (start, along),
            tops,
        ))
    }
}

/// The level of `project`'s storey `storey`, which the import read.
fn storey_level(project: &mut Project, storey: Id) -> &mut Level {
    &mut project
        .storeys
        .iter_mut()
        .find(|s| s.id == storey)
        .expect("the storey the roof was read in")
        .level
}

/// A roof side as read, before its edge is found: LH3D's `roofIndex`, where its edge starts in the level's plan and which
/// way it runs, the side.
type SideRead = (i64, (DVec2, DVec2), RoofSide);

/// The `sides` read, and the top faces `tops` of each (by its place among them), in the order of the outline's
/// edges: `edges`, the side read on each edge, else `roofIndex`'s order. The top faces each with their edge.
fn ordered(
    sides: Vec<SideRead>,
    tops: &[(usize, Vec<Vec<DVec3>>)],
    edges: Option<&[usize]>,
) -> (Vec<RoofSide>, Vec<(usize, Vec<DVec3>)>) {
    let read: Vec<usize> = edges.map_or_else(
        || {
            let mut order: Vec<usize> = (0..sides.len()).collect();
            order.sort_by_key(|&k| sides[k].0);
            order
        },
        <[usize]>::to_vec,
    );
    let mut taken: Vec<Option<RoofSide>> =
        sides.into_iter().map(|(_, _, side)| Some(side)).collect();
    let sides = read
        .iter()
        .map(|&k| taken[k].take().expect("each side read once"))
        .collect();
    let tops = read
        .iter()
        .enumerate()
        .flat_map(|(edge, &k)| {
            tops.iter()
                .filter(move |(side, _)| *side == k)
                .flat_map(move |(_, faces)| faces.iter().map(move |face| (edge, face.clone())))
        })
        .collect();
    (sides, tops)
}

/// A roof side read: the side, its faces, where its edge starts in the level's plan and which way it runs, and its
/// top faces (LH3D's kind 2).
type RoofSideRead = (
    RoofSide,
    Vec<h3d_core::model::RoofFace>,
    (DVec2, DVec2),
    Vec<Vec<DVec3>>,
);

/// The wall an opening stands in, by geometry: parallel to it, its origin on the axis within half the thickness and
/// between the ends.
fn host_by_geometry<'w>(
    node: Node<'_, '_>,
    walls: &'w [Wall],
    frame: Frame,
) -> Result<Option<&'w Wall>, Error> {
    const SLACK: f64 = 0.01;
    let local = frame.then(&Place::of(node)?);
    let origin = local.apply(DVec2::ZERO);
    let along = local.apply(DVec2::X) - origin;
    Ok(walls.iter().find(|wall| {
        let direction = wall.direction();
        let offset = origin - wall.start;
        along.dot(direction).abs() > 0.99
            && offset.perp_dot(direction).abs() <= wall.thickness.in_metres() / 2.0 + SLACK
            && (-SLACK..=wall.length().in_metres() + SLACK).contains(&offset.dot(direction))
    }))
}

impl Importer<'_> {
    /// The material an element names in its slot `index`, when it is one of the file's (a GUID), or its variant the
    /// element's own texture transform of the slot makes (`materialTransforms`, lot 4k); `None` for a library's name
    /// (`fx/…`) or a slot it lacks. For a surface the core derives: a mesh's parts keep the material as it is.
    fn slot(&self, node: Node<'_, '_>, index: usize) -> Option<Id> {
        let id = self.plain_slot(node, index)?;
        let transform = child(node, "materialTransforms")
            .and_then(|transforms| transforms.attribute(format!("_{index}").as_str()));
        Some(
            transform
                .and_then(|text| self.variants.get(&(id, text.to_owned())))
                .copied()
                .unwrap_or(id),
        )
    }

    /// The material an element names in its slot `index`, as the file has it.
    fn plain_slot(&self, node: Node<'_, '_>, index: usize) -> Option<Id> {
        let materials = node
            .children()
            .find(|child| child.has_tag_name("materials"))?;
        let id: Id = materials
            .attribute(format!("_{index}").as_str())?
            .parse()
            .ok()?;
        self.materials
            .iter()
            .any(|material| material.id == id)
            .then_some(id)
    }

    /// The variants of the file's textured materials its elements' slot transforms make (`materialTransforms`:
    /// `sx,sy,ox,oy,angle` by slot), each once, among the materials, sorted by identifier: of the elements whose
    /// surfaces the core derives and whose slots [`Importer::slot`] reads, so that every variant is named.
    fn dress_slots(&mut self, document: &roxmltree::Document<'_>) {
        // The slots each class's conversion reads ([`Importer::wall`], `building`, `room`, `roof`, `panel`).
        let read = |class: &str| -> &[usize] {
            match class {
                "Wall" => &[0, 1, 2, 4],
                "BuildingSlab" | "RoofSide" => &[0, 1, 2],
                "RoomSlab" => &[0],
                "WallPanel" => &[0, 1],
                _ => &[],
            }
        };
        let mut dressed = Vec::new();
        for node in document.descendants() {
            let slots = read(class(node));
            let (Some(named), Some(transforms)) =
                (child(node, "materials"), child(node, "materialTransforms"))
            else {
                continue;
            };
            for attribute in transforms.attributes() {
                let (name, text) = (attribute.name(), attribute.value());
                let read_here = name
                    .strip_prefix('_')
                    .and_then(|index| index.parse::<usize>().ok())
                    .is_some_and(|index| slots.contains(&index));
                let Some(transform) = read_here
                    .then(|| crate::materials::SlotTransform::parse(text))
                    .flatten()
                else {
                    continue;
                };
                let Some(id) = named
                    .attribute(name)
                    .and_then(|guid| guid.parse::<Id>().ok())
                else {
                    continue;
                };
                let key = (id, text.to_owned());
                if self.variants.contains_key(&key) {
                    continue;
                }
                let Some(variant) = self
                    .materials
                    .iter()
                    .find(|material| material.id == id)
                    .and_then(|material| transform.dress(material))
                else {
                    continue;
                };
                self.variants.insert(key, variant.id);
                if !dressed
                    .iter()
                    .any(|m: &h3d_core::model::Material| m.id == variant.id)
                {
                    dressed.push(variant);
                }
            }
        }
        for _ in &dressed {
            self.report
                .converted("Material (an element's own texture scale or turn)");
        }
        self.materials.extend(dressed);
        self.materials.sort_by_key(|material| material.id);
    }

    /// The materials of an element's mesh's parts: the one its slot of the same index names, or the one the part
    /// names itself, when the file holds it.
    fn part_materials(
        &self,
        node: Node<'_, '_>,
        mesh: &crate::ogre::Mesh,
    ) -> Vec<Option<h3d_core::model::Material>> {
        mesh.parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let named = part.material.parse::<Id>().ok();
                // A mesh's own coordinates: an element's transform of the slot is not read for them.
                self.plain_slot(node, index)
                    .or(named)
                    .and_then(|id| self.materials.iter().find(|m| m.id == id))
                    .cloned()
            })
            .collect()
    }

    /// The mesh of an element's 3D representation (a piece of furniture, a door, a window), read from Ogre's format
    /// with LH3D's item transform and the element's `scale` applied, in the element's frame; and the size of its
    /// box, from the mesh or, without one, from the box LH3D records. A mesh missing or unreadable is reported, for
    /// `what`.
    fn element_mesh(
        &mut self,
        node: Node<'_, '_>,
        (what, instead): (&str, &str),
        scale: DVec3,
    ) -> Result<(Option<crate::ogre::Mesh>, DVec3), Error> {
        let Some(item) = node
            .descendants()
            .find(|item| item.attribute("mesh3Dname").is_some())
        else {
            return Ok((None, DVec3::ZERO));
        };
        let item_place = ItemTransform::of(item)?;
        let mut size = DVec3::ZERO;
        let bounds: Vec<f64> = numbers(item.attribute("meshAabb").unwrap_or_default());
        if let [x0, y0, z0, x1, y1, z1] = bounds[..] {
            size = (DVec3::new(x1 - x0, y1 - y0, z1 - z0) * item_place.scale * scale).abs();
        }
        let name = item.attribute("mesh3Dname").unwrap_or_default();
        match self
            .file
            .file(&format!("Meshes/{name}"))
            .map(crate::ogre::read)
        {
            Some(Ok(mut mesh)) => {
                let (min, max) = item_place.bake(&mut mesh, scale);
                if min.x <= max.x {
                    size = max - min;
                }
                Ok((Some(mesh), size))
            }
            Some(Err(error)) => {
                self.report.note(format!(
                    "{what}: mesh {name}: {}; {instead}",
                    crate::with_causes(&error)
                ));
                Ok((None, size))
            }
            None => {
                self.report
                    .note(format!("{what}: Meshes/{name} is missing; {instead}"));
                Ok((None, size))
            }
        }
    }

    /// The mesh of an opening's filling, carried from where LH3D places the filling in the storey (`frame`) into the
    /// opening's frame (journal/D-005, R3): `x` along `wall` from `position`, `y` towards its left face, `z` up from
    /// the level's floor. Written as `meshes/<opening>.glb`; `None` without a readable mesh.
    fn filling_mesh(
        &mut self,
        item: Node<'_, '_>,
        frame: Frame,
        (wall, position): (&Wall, f64),
        opening: Id,
    ) -> Result<Option<AssetRef>, Error> {
        let place = Place::of(item)?;
        let (Some(mut mesh), _) = self.element_mesh(
            item,
            (
                &format!("opening {opening}"),
                "drawn without its mesh in 3D",
            ),
            place.scale,
        )?
        else {
            return Ok(None);
        };
        let placed = frame.then(&place);
        let (along, across) = (wall.direction(), wall.direction().perp());
        let origin = wall.start + along * position;
        let into = |p: DVec2| {
            let world = placed.apply(p) - origin;
            DVec2::new(world.dot(along), world.dot(across))
        };
        let turn = |n: DVec2| {
            let world = DVec2::from_angle(placed.rotation).rotate(n);
            DVec2::new(world.dot(along), world.dot(across))
        };
        for part in &mut mesh.parts {
            for p in &mut part.positions {
                let plan = into(DVec2::new(f64::from(p[0]), f64::from(p[1])));
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "back to the mesh's own precision"
                )]
                {
                    *p = [
                        plan.x as f32,
                        plan.y as f32,
                        (f64::from(p[2]) + place.location.z) as f32,
                    ];
                }
            }
            for n in part.normals.iter_mut().flatten() {
                let plan = turn(DVec2::new(f64::from(n[0]), f64::from(n[1])));
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "back to the mesh's own precision"
                )]
                {
                    *n = [plan.x as f32, plan.y as f32, n[2]];
                }
            }
        }
        let path = format!("meshes/{opening}.glb");
        let materials = self.part_materials(item, &mesh);
        self.files
            .insert(path.clone(), crate::glb::write_coloured(&mesh, &materials));
        Ok(Some(AssetRef::Bundle(path)))
    }
}

/// How LH3D places a mesh inside its object: the 3D representation item's location, rotation about `z` and scale.
struct ItemTransform {
    location: DVec3,
    rotation: f64,
    scale: DVec3,
}

impl ItemTransform {
    fn of(item: Node<'_, '_>) -> Result<Self, Error> {
        let location = item.attribute("location").map_or(Ok(DVec3::ZERO), point3)?;
        let scale = item.attribute("scale").map_or(Ok(DVec3::ONE), point3)?;
        let rotation = match numbers(item.attribute("direction").unwrap_or("0,0,0,1"))[..] {
            [_, _, qz, qw] => 2.0 * qz.atan2(qw),
            _ => 0.0,
        };
        Ok(Self {
            location,
            rotation,
            scale,
        })
    }

    /// Carries the mesh's points into the object's frame (scaled, turned, moved, then scaled by the object), and
    /// returns their bounds.
    fn bake(&self, mesh: &mut crate::ogre::Mesh, object_scale: DVec3) -> (DVec3, DVec3) {
        let turn = DVec2::from_angle(self.rotation);
        let (mut min, mut max) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
        for part in &mut mesh.parts {
            for p in &mut part.positions {
                let scaled =
                    DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])) * self.scale;
                let plan = turn.rotate(scaled.truncate());
                let placed = (plan.extend(scaled.z) + self.location) * object_scale;
                min = min.min(placed);
                max = max.max(placed);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "back to the mesh's own precision"
                )]
                {
                    *p = [placed.x as f32, placed.y as f32, placed.z as f32];
                }
            }
            // A normal goes by the inverse of the scales, so that it stays square to its face under a scale that
            // is not uniform (LH3D stretches doors and windows to their openings), and is made unit again.
            let inverse = |scale: DVec3| scale.signum() / scale.abs().max(DVec3::splat(1e-9));
            for n in part.normals.iter_mut().flatten() {
                let scaled = DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]))
                    * inverse(self.scale);
                let turned =
                    turn.rotate(scaled.truncate()).extend(scaled.z) * inverse(object_scale);
                let unit = turned.normalize_or_zero();
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "back to the mesh's own precision"
                )]
                {
                    *n = [unit.x as f32, unit.y as f32, unit.z as f32];
                }
            }
            // A scale that mirrors turns the triangles inside out: turn them back.
            let mirrors = (self.scale * object_scale)
                .to_array()
                .iter()
                .product::<f64>()
                < 0.0;
            if mirrors {
                for triangle in part.indices.as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
            }
        }
        (min, max)
    }
}

/// A contour attribute carried into the plan through the object's place and its level's frame.
fn outline(node: Node<'_, '_>, attribute: &str, frame: Frame) -> Result<Polygon, Error> {
    let local = frame.then(&Place::of(node)?);
    Ok(Polygon::new(
        contour(node.attribute(attribute).unwrap_or_default())
            .into_iter()
            .map(|p| local.apply(p))
            .collect(),
    ))
}

/// The 2D symbol LH3D draws a door or window with (`representations`, the item of `viewType` 4): its picture's name
/// and the side of the filling's `x` axis its rectangle lies on (docs/lh3d-format.md).
#[derive(Debug, Clone, PartialEq)]
struct Symbol {
    name: String,
    /// `1` when the rectangle lies on the filling's `+y` side, `-1` below; `None` without a readable rectangle.
    side: Option<f64>,
}

impl Symbol {
    fn of(item: Node<'_, '_>) -> Option<Self> {
        let picture = item
            .children()
            .filter(|child| child.has_tag_name("representations"))
            .flat_map(|list| list.children())
            .filter(|view| view.attribute("viewType") == Some("4"))
            .flat_map(|view| view.descendants())
            .find(|node| node.attribute("image2Dname").is_some())?;
        Some(Self::read(
            picture.attribute("image2Dname")?,
            picture.attribute("rect"),
        ))
    }

    /// From the picture's name and its `rect` (`x,y,width,height`), which must hold four numbers.
    fn read(name: &str, rect: Option<&str>) -> Self {
        // Numbers only: a stray token, dropped, would shift the others.
        let numeric = |rect: &&str| {
            rect.chars()
                .all(|c| c.is_ascii_digit() || ".eE+-, ".contains(c))
        };
        let side = rect
            .filter(numeric)
            .map(crate::xml::numbers)
            .and_then(|rect| match rect[..] {
                [_, y, _, height] => Some(if y + height / 2.0 < 0.0 { -1.0 } else { 1.0 }),
                _ => None,
            });
        Self {
            name: name.to_ascii_lowercase(),
            side,
        }
    }

    /// Two leaves for LH3D's double doors, two-leaf windows and sliding doors (two panels), three for its
    /// three-leaf windows, one otherwise.
    fn leaves(&self) -> u8 {
        if self.name.contains("door_2") || self.name.contains("win_2") || self.sliding() {
            2
        } else if self.name.contains("win_3") {
            3
        } else {
            1
        }
    }

    fn sliding(&self) -> bool {
        self.name.contains("sliding")
    }

    /// A door's leaf. LH3D hangs a door at the opening's own `-x` end, at its `+x` end when the opening is
    /// `mirrored` (its contour starting at its far end), and opens it towards its symbol's `+y`; a rectangle lying
    /// below `y = 0` is the symbol turned over, opening the other way. `sense` is `1` when the opening's `+x` runs
    /// along its wall, `-1` against it. Without a rectangle, the default. (Measured on the user's project against
    /// LH3D's plan: docs/lh3d-format.md.)
    fn leaf(&self, sense: f64, mirrored: bool) -> Leaf {
        let Some(side) = self.side else {
            return Leaf::default();
        };
        Leaf {
            hinges: if (sense > 0.0) == mirrored {
                HingeEnd::End
            } else {
                HingeEnd::Start
            },
            opens: if side * sense > 0.0 {
                WallFace::Left
            } else {
                WallFace::Right
            },
        }
    }
}

/// An LH3D roof side's segments, from its `roofAttributes`: its first one's kind, thickness and overhang, and those
/// over it (journal/D-005, R-new-segments).
fn segments_of(node: Node<'_, '_>) -> Result<(RoofSideKind, f64, f64, Vec<RoofSegment>), Error> {
    // Its segments from the eaves up, each `kind,value,height,thickness,overhang` (`docs/lh3d-format.md`).
    let list = child(node, "roofAttributes");
    let segments: Vec<Vec<f64>> = (0..)
        .map_while(|k| list.and_then(|list| list.attribute(format!("_{k}").as_str())))
        .map(numbers)
        .collect();
    let read = |attributes: &[f64]| match attributes {
        [kind, value, height, thickness, overhang, ..] => {
            Some((*kind, *value, *height, *thickness, *overhang))
        }
        _ => None,
    };
    let Some((kind, value, mut height, thickness, overhang)) =
        segments.first().and_then(|first| read(first))
    else {
        return Err(Error::Unexpected(format!(
            "roof side {} without its five attributes",
            guid(node)?
        )));
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a small code written as a number"
    )]
    let code = |kind: f64| kind as i32;
    let kind = match code(kind) {
        0 if value > 0.0 => RoofSideKind::Slope {
            pitch: Angle::radians(value.recip().atan()),
        },
        1 => RoofSideKind::Gable,
        RoofSideKind::LH3D_HOLE => RoofSideKind::Hole,
        code => RoofSideKind::Other { code },
    };
    // Those over the first (journal/D-005, R-new-segments): each starting at the height of the one under it, a
    // gable there the roof's own vertical side (a gable closed by walls stands on the floor); its overhang left,
    // the generator taking a side's first one's.
    let mut above = Vec::new();
    for segment in &segments[1..] {
        let Some((kind, value, next, thickness, _)) = read(segment) else {
            return Err(Error::Unexpected(format!(
                "a segment of roof side {} without its five attributes",
                guid(node)?
            )));
        };
        above.push(RoofSegment {
            under: Length::metres(height),
            kind: match code(kind) {
                0 if value > 0.0 => RoofSideKind::Slope {
                    pitch: Angle::radians(value.recip().atan()),
                },
                0 | 1 => RoofSideKind::Slope {
                    pitch: RoofSideKind::UPRIGHT,
                },
                RoofSideKind::LH3D_HOLE => RoofSideKind::Hole,
                code => RoofSideKind::Other { code },
            },
            thickness: Length::metres(thickness),
        });
        height = next;
    }
    Ok((kind, thickness, overhang, above))
}

#[cfg(test)]
mod tests {
    use h3d_core::model::{HingeEnd, Leaf, WallFace};

    use super::Symbol;

    /// The fixture's project with its front door given a 3D mesh: a slab of a door, 0.9 by 0.1 by 2.1 m, centred on
    /// the filling's place, as LH3D's door meshes are.
    fn fixture_with_a_door_mesh() -> crate::Lh3dFile {
        fixture_with_a_door_mesh_and(|xml| xml)
    }

    /// [`fixture_with_a_door_mesh`], its `project.xml` passed through `edit` last.
    fn fixture_with_a_door_mesh_and(edit: impl Fn(String) -> String) -> crate::Lh3dFile {
        use std::io::Write as _;

        let xml = include_str!("../tests/fixtures/house.xml").replacen(
            r#"<place location="2.45,0,0" direction="0,0,0,1" />
											<representations count="1">"#,
            r#"<place location="2.45,0,0" direction="0,0,0,1" />
											<representations count="2">
												<_1 viewType="3" scale="1"><items count="1"><_0 itemType="2" mesh3Dname="door.mesh" location="0,0,0" direction="0,0,0,1" meshAabb="-0.45,-0.05,0,0.45,0.05,2.1" /></items></_1>"#,
            1,
        );
        assert!(
            xml.contains("door.mesh"),
            "the fixture's front door has its mesh"
        );
        let xml = edit(xml);
        let (x0, x1, y0, y1, z1) = (-0.45_f32, 0.45, -0.05, 0.05, 2.1);
        let mesh = crate::ogre::Mesh {
            parts: vec![crate::ogre::Part {
                material: "{d0000000-0000-0000-0000-000000000000}".to_owned(),
                positions: vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, z1], [x0, y1, z1]],
                normals: Some(vec![[0.0, -1.0, 0.0]; 4]),
                uvs: None,
                indices: vec![0, 1, 2, 0, 2, 3],
            }],
        };
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("project.xml", options)
            .expect("a zip in memory");
        zip.write_all(xml.as_bytes()).expect("a zip in memory");
        zip.start_file("Meshes/door.mesh", options)
            .expect("a zip in memory");
        zip.write_all(&crate::ogre::write_for_tests(&mesh))
            .expect("a zip in memory");
        let bytes = zip.finish().expect("a zip in memory").into_inner();
        crate::Lh3dFile::read(&bytes).expect("the fixture reads")
    }

    /// The fixture's project with its window given a 3D mesh: a pane 1.2 m wide and 1.2 m tall on one side of the
    /// filling's place only, `y` from 0 to 0.1, its normal along `+y`, the filling stretched along its `z` by
    /// `stretch`.
    fn fixture_with_a_window_mesh(stretch: f64) -> crate::Lh3dFile {
        use std::io::Write as _;

        let xml = include_str!("../tests/fixtures/house.xml").replacen(
            r#"<place location="8,2.6,0.9" direction="0,0,0.70710677,0.70710677" />
											<representations count="1">"#,
            &format!(
                r#"<place location="8,2.6,0.9" direction="0,0,0.70710677,0.70710677" scale="1,1,{stretch}" />
											<representations count="2">
												<_1 viewType="3" scale="1"><items count="1"><_0 itemType="2" mesh3Dname="window.mesh" location="0,0,0" direction="0,0,0,1" meshAabb="-0.6,0,0,0.6,0.1,1.2" /></items></_1>"#
            ),
            1,
        );
        assert!(
            xml.contains("window.mesh"),
            "the fixture's window has its mesh"
        );
        let mesh = crate::ogre::Mesh {
            parts: vec![crate::ogre::Part {
                material: "{d0000000-0000-0000-0000-000000000001}".to_owned(),
                // A sloping pane: its normal half along `y`, half along `z`.
                positions: vec![
                    [-0.6, 0.0, 0.0],
                    [0.6, 0.0, 0.0],
                    [0.6, 0.1, 1.2],
                    [-0.6, 0.1, 1.2],
                ],
                normals: Some(vec![[0.0, 0.996_546, -0.083_045]; 4]),
                uvs: None,
                indices: vec![0, 2, 1, 0, 3, 2],
            }],
        };
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("project.xml", options)
            .expect("a zip in memory");
        zip.write_all(xml.as_bytes()).expect("a zip in memory");
        zip.start_file("Meshes/window.mesh", options)
            .expect("a zip in memory");
        zip.write_all(&crate::ogre::write_for_tests(&mesh))
            .expect("a zip in memory");
        let bytes = zip.finish().expect("a zip in memory").into_inner();
        crate::Lh3dFile::read(&bytes).expect("the fixture reads")
    }

    #[test]
    fn a_window_s_mesh_follows_its_turned_wall_and_its_sill() {
        let imported =
            crate::import(&fixture_with_a_window_mesh(1.0)).expect("the fixture imports");
        let project = &imported.bundle.project;
        let level = project
            .levels()
            .find(|level| level.openings.iter().any(|o| o.filling.name == "Window"))
            .expect("the window's level");
        let window = level
            .openings
            .iter()
            .find(|o| o.filling.name == "Window")
            .expect("the window");
        let wall = level.wall(window.wall).expect("its wall");
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &imported.bundle.project.materials,
            &h3d_core::library::Library::default(),
        );
        let mesh = &solids
            .of(window.id)
            .next()
            .expect("the window drawn with its mesh")
            .mesh;
        let along = |p: glam::DVec3| {
            (p.truncate() - wall.start).dot(wall.direction()) - window.position.in_metres()
        };
        let across = |p: glam::DVec3| (p.truncate() - wall.start).dot(wall.direction().perp());
        for &p in &mesh.positions {
            // Within the opening along its wall, on the wall's left (the filling's `+y`), from its sill up.
            assert!(
                (-1e-5..=1.2 + 1e-5).contains(&along(p)),
                "along {}",
                along(p)
            );
            assert!(
                (-1e-5..=0.1 + 1e-5).contains(&across(p)),
                "across {}",
                across(p)
            );
            assert!((0.9 - 1e-5..=2.1 + 1e-5).contains(&p.z), "up {}", p.z);
        }
        // Its normals turned with it, onto the wall's left.
        let left = wall.direction().perp().extend(0.0);
        assert!(
            mesh.normals.iter().all(|n| n.dot(left) > 0.9),
            "{:?}",
            mesh.normals[0]
        );
    }

    #[test]
    fn a_stretched_filling_keeps_its_normals_square_to_its_faces() {
        let imported =
            crate::import(&fixture_with_a_window_mesh(3.0)).expect("the fixture imports");
        let project = &imported.bundle.project;
        let level = project
            .levels()
            .find(|level| level.openings.iter().any(|o| o.filling.name == "Window"))
            .expect("the window's level");
        let window = level
            .openings
            .iter()
            .find(|o| o.filling.name == "Window")
            .expect("the window");
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &imported.bundle.project.materials,
            &h3d_core::library::Library::default(),
        );
        let mesh = &solids
            .of(window.id)
            .next()
            .expect("the window drawn with its mesh")
            .mesh;
        // The stretched pane's own normal, from its corners, against the one the mesh carries.
        let [a, b, c] = mesh.corners().next().expect("a triangle");
        let face = (b - a).cross(c - a).normalize();
        for n in &mesh.normals {
            assert!(n.dot(face) > 0.999, "{n} against {face}");
        }
        assert!(mesh.normals_agree());
    }

    /// A material script of three datablocks: a red render with a texture (named in other case than the file's), a
    /// white paint whose texture is missing, a blue glass seen through.
    const MATERIALS: &str = r#"{"pbs": {
        "{00000000-0000-4000-8000-00000000a001}": {"li3d_names": "\"Test/Red render\"",
            "transparency": {"value": 1, "mode": "None"},
            "diffuse": {"value": [0.8, 0.1, 0.1], "texture": "Test/Plain.PNG"}},
        "{00000000-0000-4000-8000-00000000a002}": {"li3d_names": "\"Test/White paint\"",
            "transparency": {"value": 1, "mode": "None"},
            "diffuse": {"value": [0.9, 0.9, 0.9], "texture": "test/missing.png"}},
        "{00000000-0000-4000-8000-00000000a003}": {"li3d_names": "\"Test/Blue glass\"",
            "transparency": {"value": 0.3, "mode": "Transparent"}, "diffuse": {"value": [0.4, 0.6, 0.9]}}
    }}"#;

    /// The fixture, its first wall and its front door naming the materials of [`MATERIALS`].
    fn fixture_with_materials() -> crate::Lh3dFile {
        use std::io::Write as _;

        let wall = r#"GUID="{00000000-0000-4000-8000-000000000050}" wallType="0" thickness="0.2" control0="0,0,2.5" control1="4,0,2.5" control2="8,0,2.5">"#;
        let xml = include_str!("../tests/fixtures/house.xml")
            .replacen(
                wall,
                &format!(
                    r#"{wall}<materials count="5" _0="{{00000000-0000-4000-8000-00000000a001}}" _1="{{00000000-0000-4000-8000-00000000a002}}" _2="fx/9001_cream_matte_paint" _4="{{00000000-0000-4000-8000-00000000a001}}" />"#
                ),
                1,
            )
            .replacen(
                r#"<place location="2.45,0,0" direction="0,0,0,1" />
											<representations count="1">"#,
                r#"<place location="2.45,0,0" direction="0,0,0,1" />
											<materials count="2" _0="{00000000-0000-4000-8000-00000000a002}" _1="{00000000-0000-4000-8000-00000000a003}" />
											<representations count="2">
												<_1 viewType="3" scale="1"><items count="1"><_0 itemType="2" mesh3Dname="door.mesh" location="0,0,0" direction="0,0,0,1" meshAabb="-0.45,-0.05,0,0.45,0.05,2.1" /></items></_1>"#,
                1,
            );
        let slots = r#"<materials count="3" _0="{00000000-0000-4000-8000-00000000a001}" _1="{00000000-0000-4000-8000-00000000a002}" _2="{00000000-0000-4000-8000-00000000a003}" />"#;
        let xml = xml
            .replacen(
                r#"<place location="0,0,-0.2" direction="0,0,0,1" />"#,
                &format!(r#"<place location="0,0,-0.2" direction="0,0,0,1" />{slots}"#),
                1,
            )
            .replacen(
                r#"<place location="0.1,0.1,0" direction="0,0,0,1" />"#,
                r#"<place location="0.1,0.1,0" direction="0,0,0,1" /><materials count="1" _0="{00000000-0000-4000-8000-00000000a002}" />"#,
                1,
            )
            .replacen(
                r#"<roofAttributes count="1" _0="0,1.428148,2,0.2,0.4" />
											<roofFaces count="1">"#,
                &format!(
                    r#"<roofAttributes count="1" _0="0,1.428148,2,0.2,0.4" />{slots}
											<roofFaces count="3">
												<_1 segment="0" kind="5" matrix4="1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1"><polyContour count="1" _0="0,0,1,0,0,1" /></_1>
												<_2 segment="0" kind="7" matrix4="1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1"><polyContour count="1" _0="0,0,2,0,0,2" /></_2>"#
                ),
                1,
            );
        assert!(xml.contains("a001") && xml.contains("door.mesh") && xml.contains("kind=\"7\""));
        let part = |material: &str, x0: f32, x1: f32| crate::ogre::Part {
            material: material.to_owned(),
            positions: vec![
                [x0, 0.0, 0.0],
                [x1, 0.0, 0.0],
                [x1, 0.0, 2.1],
                [x0, 0.0, 2.1],
            ],
            normals: Some(vec![[0.0, -1.0, 0.0]; 4]),
            uvs: None,
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        // A frame and a pane, each naming a library material the slots override.
        let mesh = crate::ogre::Mesh {
            parts: vec![
                part("BaseWhite", -0.45, -0.35),
                part("BaseWhite", -0.35, 0.45),
            ],
        };
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        // A texture of one colour, sRGB (128, 64, 32).
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(4, 4, image::Rgb([128, 64, 32]))
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("a PNG in memory");
        for (name, bytes) in [
            ("project.xml", xml.into_bytes()),
            ("Materials/textures/test/plain.png", png.into_inner()),
            (
                "Materials/scripts/Test.mat_json",
                MATERIALS.as_bytes().to_vec(),
            ),
            ("Meshes/door.mesh", crate::ogre::write_for_tests(&mesh)),
        ] {
            zip.start_file(name, options).expect("a zip in memory");
            zip.write_all(&bytes).expect("a zip in memory");
        }
        let bytes = zip.finish().expect("a zip in memory").into_inner();
        crate::Lh3dFile::read(&bytes).expect("the fixture reads")
    }

    #[test]
    fn a_wall_takes_its_faces_materials() {
        let imported = crate::import(&fixture_with_materials()).expect("the fixture imports");
        let project = &imported.bundle.project;
        assert_eq!(project.materials.len(), 3);
        let id = |n: u128| h3d_core::Id::from_u128(0x0000_0000_0000_4000_8000_0000_0000_a000 + n);
        let wall = project
            .levels()
            .flat_map(|level| &level.walls)
            .find(|wall| {
                wall.id == h3d_core::Id::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0050)
            })
            .expect("the first wall");
        assert_eq!(wall.materials.left, Some(id(1)));
        assert_eq!(wall.materials.right, Some(id(2)));
        assert_eq!(
            wall.materials.ends, None,
            "a library's material, not the file's"
        );
        assert_eq!(wall.materials.top, Some(id(1)));
        assert_eq!(
            project.material(id(3)).map(|m| m.name.as_str()),
            Some("Test/Blue glass")
        );
        assert_eq!(imported.report.converted.get("Material"), Some(&3));
        // Its colour the diffuse times its texture's, found whatever the case, averaged in linear values.
        let linear = |c: f32| ((c / 255.0 + 0.055) / 1.055).powf(2.4);
        let red = project
            .material(id(1))
            .expect("the red render")
            .colour
            .to_array();
        let expected = [
            0.8 * linear(128.0),
            0.1 * linear(64.0),
            0.1 * linear(32.0),
            1.0,
        ];
        for (got, expected) in red.iter().zip(expected) {
            assert!((got - expected).abs() < 1e-5, "{red:?}");
        }
        // A texture missing: the diffuse alone, and said.
        let white = project.material(id(2)).expect("the white paint");
        assert_eq!(white.colour.to_array(), [0.9, 0.9, 0.9, 1.0]);
        assert!(
            imported
                .report
                .notes
                .iter()
                .any(|n| n.contains("test/missing.png"))
        );
    }

    #[test]
    fn a_material_s_picture_goes_into_the_bundle() {
        // `Test/Plain.PNG` names `test/plain.png` whatever the case: copied once, under the file's own name; a
        // picture the file lacks gives no texture.
        let imported = crate::import(&fixture_with_materials()).expect("the fixture imports");
        let project = &imported.bundle.project;
        let material = |n: u128| {
            project
                .material(h3d_core::Id::from_u128(
                    0x0000_0000_0000_4000_8000_0000_0000_a000 + n,
                ))
                .expect("the fixture's material")
        };
        let texture = material(1).texture.as_ref().expect("a texture");
        assert_eq!(texture.image, "textures/test/plain.png");
        assert!(
            imported
                .bundle
                .files
                .contains_key("textures/test/plain.png")
        );
        assert_eq!(material(2).texture, None);
        let pictures = imported
            .bundle
            .files
            .keys()
            .filter(|path| path.starts_with("textures/"))
            .count();
        assert_eq!(pictures, 1);
        assert!(
            imported.bundle.write().is_ok(),
            "the bundle holds every picture it names"
        );
    }

    #[test]
    fn slabs_rooms_and_roof_faces_take_their_materials() {
        let imported = crate::import(&fixture_with_materials()).expect("the fixture imports");
        let project = &imported.bundle.project;
        let id = |n: u128| {
            Some(h3d_core::Id::from_u128(
                0x0000_0000_0000_4000_8000_0000_0000_a000 + n,
            ))
        };
        let slab = project.storeys[0]
            .floor
            .as_ref()
            .expect("the ground floor's slab")
            .materials;
        assert_eq!((slab.top, slab.edge, slab.under), (id(1), id(2), id(3)));
        let room = project.storeys[0]
            .level
            .rooms
            .iter()
            .find(|room| room.name == "Living room")
            .expect("the living room");
        assert_eq!(room.floor, id(2));
        // Its faces by kind, in the file's order: a back (5) inside, an edge (7) the edges', a top (2) outside.
        let the_roof = project
            .levels()
            .flat_map(|level| &level.roofs)
            .next()
            .expect("the roof");
        let materials: Vec<_> = the_roof
            .imported_faces
            .iter()
            .map(|face| face.material)
            .collect();
        assert_eq!(materials, [id(2), id(3), id(1)]);
    }

    #[test]
    fn a_mesh_s_parts_take_their_materials() {
        let imported = crate::import(&fixture_with_materials()).expect("the fixture imports");
        let project = &imported.bundle.project;
        let level = project
            .levels()
            .find(|level| {
                level
                    .openings
                    .iter()
                    .any(|o| o.filling.name == "Front door")
            })
            .expect("the door's level");
        let door = level
            .openings
            .iter()
            .find(|o| o.filling.name == "Front door")
            .expect("the front door");
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &project.materials,
            &h3d_core::library::Library::default(),
        );
        let colours: Vec<_> = solids.of(door.id).map(|part| part.colour).collect();
        let material = |n: u128| {
            project
                .material(h3d_core::Id::from_u128(
                    0x0000_0000_0000_4000_8000_0000_0000_a000 + n,
                ))
                .map(|m| m.colour)
        };
        assert_eq!(
            colours,
            [material(2), material(3)],
            "the frame in white paint, the pane in glass"
        );
        assert!(colours[1].is_some_and(h3d_core::model::Colour::is_see_through));
        // Each part names its material, for its texture where it has one (journal/D-005, R6).
        let named: Vec<_> = solids.of(door.id).map(|part| part.material).collect();
        let id = |n: u128| {
            Some(h3d_core::Id::from_u128(
                0x0000_0000_0000_4000_8000_0000_0000_a000 + n,
            ))
        };
        assert_eq!(named, [id(2), id(3)]);
    }

    /// The fixture's roof with a window in its south side: tilted by `pitch` about `x`, as LH3D places one, 1 m wide
    /// and 0.8 m along the slope, its filling a pane of the same size.
    fn fixture_with_a_roof_window(pitch: f64) -> crate::Lh3dFile {
        use std::io::Write as _;

        let (s, c) = (pitch / 2.0).sin_cos();
        let quaternion = format!("{s},0,0,{c}");
        let window = format!(
            r#"<_4 class="Opening" GUID="{{00000000-0000-4000-8000-0000000000b0}}" materialContour="F1M0 0 1 0 1 0.8 0 0.8 0 0" thickness="0.15">
										<place location="2,1,0.5" direction="{quaternion}" />
										<openingFillings count="1">
											<_0 class="Window" GUID="{{00000000-0000-4000-8000-0000000000b1}}" customName="Roof window">
												<place location="2.5,1,0.5" direction="{quaternion}" />
												<representations count="1"><_0 viewType="3" scale="1"><items count="1"><_0 itemType="2" mesh3Dname="skylight.mesh" location="0,0,0" direction="0,0,0,1" meshAabb="-0.5,-0.02,0,0.5,0.02,0.8" /></items></_0></representations>
											</_0>
										</openingFillings>
									</_4>
									<_5 class="WallPanel" GUID="{{00000000-0000-4000-8000-0000000000b2}}" customName="Solar panel" materialContour="F1M0 0 0 0.8 1.5 0.8 1.5 0 0 0" thickness="0.05">
										<place location="4,1,0.5" direction="{quaternion}" />
										<materials count="2" _0="{{00000000-0000-4000-8000-00000000a003}}" _1="{{00000000-0000-4000-8000-00000000a001}}" />
									</_5>
									</products>"#
        );
        // The roof moved and turned a quarter round `z`: its frame is not the level's.
        let turned = format!(
            r#"<place location="10,20,2.5" direction="0,0,{h},{h}" />
									<products count="4">"#,
            h = std::f64::consts::FRAC_1_SQRT_2
        );
        let xml = include_str!("../tests/fixtures/house.xml")
            .replacen(
                r#"<place location="0,0,2.5" direction="0,0,0,1" />
									<products count="4">"#,
                &turned,
                1,
            )
            .replacen(
                r#"<roofAttributes count="1" _0="1,1,2,0.2,0.4" />
										</_3>
									</products>"#,
                &format!(
                    r#"<roofAttributes count="1" _0="1,1,2,0.2,0.4" />
										</_3>
									{window}"#
                ),
                1,
            );
        assert!(
            xml.contains("skylight.mesh"),
            "the fixture's roof has its window"
        );
        let mesh = crate::ogre::Mesh {
            parts: vec![crate::ogre::Part {
                material: "BaseWhite".to_owned(),
                positions: vec![
                    [-0.5, 0.0, 0.0],
                    [0.5, 0.0, 0.0],
                    [0.5, 0.0, 0.8],
                    [-0.5, 0.0, 0.8],
                ],
                normals: Some(vec![[0.0, -1.0, 0.0]; 4]),
                uvs: Some(vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]),
                indices: vec![0, 1, 2, 0, 2, 3],
            }],
        };
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [
            ("project.xml", xml.into_bytes()),
            ("Meshes/skylight.mesh", crate::ogre::write_for_tests(&mesh)),
            (
                "Materials/scripts/test.mat_json",
                MATERIALS.as_bytes().to_vec(),
            ),
        ] {
            zip.start_file(name, options).expect("a zip in memory");
            zip.write_all(&bytes).expect("a zip in memory");
        }
        let bytes = zip.finish().expect("a zip in memory").into_inner();
        crate::Lh3dFile::read(&bytes).expect("the fixture reads")
    }

    #[test]
    fn a_roof_side_goes_with_the_edge_it_starts_on() {
        // A roof's sides numbered from another corner than its outline (`roofIndex` shifted by one, as on the user's
        // lean-to turned a degree): each side still on the edge starting at its base point, along its orientation,
        // the slopes along x, the gables along y.
        let xml = include_str!("../tests/fixtures/house.xml")
            .replacen(
                r#"roofBaseLen="8" roofIndex="0""#,
                r#"roofBaseLen="8" roofIndex="1""#,
                1,
            )
            .replacen(
                r#"roofBaseLen="6" roofIndex="1""#,
                r#"roofBaseLen="6" roofIndex="2""#,
                1,
            )
            .replacen(
                r#"roofBaseLen="8" roofIndex="2""#,
                r#"roofBaseLen="8" roofIndex="3""#,
                1,
            )
            .replacen(
                r#"roofBaseLen="6" roofIndex="3""#,
                r#"roofBaseLen="6" roofIndex="0""#,
                1,
            );
        let fixture = fixture_with_a_door_mesh_and(|_| xml.clone());
        let import = super::import(&fixture).expect("the fixture imports");
        let roof = import
            .bundle
            .project
            .levels()
            .flat_map(|level| &level.roofs)
            .next()
            .expect("the fixture's roof");
        let points = roof.outline.points();
        for (k, side) in roof.sides.iter().enumerate() {
            let edge = points[(k + 1) % points.len()] - points[k];
            let along_x = edge.x.abs() > edge.y.abs();
            assert_eq!(
                matches!(side.kind, h3d_core::model::RoofSideKind::Slope { .. }),
                along_x,
                "side {k} on {edge}: {:?}",
                side.kind
            );
        }
    }

    #[test]
    fn a_roof_window_is_read() {
        // Tilted back by 90° less the slope's pitch about `x`: upright as an opening's outline is (x along, y up),
        // laid on a slope rising at 35° towards +y, in the roof's frame; the roof itself moved to (10, 20) and
        // turned a quarter round `z`.
        let pitch = 35_f64.to_radians();
        let imported = crate::import(&fixture_with_a_roof_window(
            pitch - std::f64::consts::FRAC_PI_2,
        ))
        .expect("the fixture imports");
        let roof = imported
            .bundle
            .project
            .levels()
            .flat_map(|level| &level.roofs)
            .next()
            .expect("the roof");
        assert_eq!(roof.windows.len(), 1);
        let window = &roof.windows[0];
        assert_eq!(window.name, "Roof window");
        // Its outline: 1 m along the roof's x, 0.8 m along the slope, from (2, 1) in the roof's frame at its base
        // height plus 0.5; in the level's, the roof's x is +y, its slope rises towards -x.
        let points = &window.outline;
        assert_eq!(points.len(), 4);
        let (sin, cos) = pitch.sin_cos();
        let along = glam::DVec3::Y;
        let up_slope = glam::DVec3::new(-cos, 0.0, sin);
        let normal = glam::DVec3::new(sin, 0.0, cos);
        let origin = glam::DVec3::new(10.0 - 1.0, 20.0 + 2.0, 2.5 + 0.5);
        let expected = [
            origin,
            origin + along,
            origin + along + up_slope * 0.8,
            origin + up_slope * 0.8,
        ];
        for (got, expected) in points.iter().zip(expected) {
            assert!(got.distance(expected) < 1e-6, "{got} against {expected}");
        }
        // Its pane's mesh, read back, fills the outline on the slope, facing out of it.
        let level = imported
            .bundle
            .project
            .levels()
            .find(|level| !level.roofs.is_empty())
            .expect("the roof's level");
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &[],
            &h3d_core::library::Library::default(),
        );
        let pane = &solids.of(window.id).next().expect("the window's mesh").mesh;
        let (low, high) = pane.bounds().expect("the pane has triangles");
        let (outline_low, outline_high) = points.iter().fold(
            (glam::DVec3::INFINITY, glam::DVec3::NEG_INFINITY),
            |(l, h), &p| (l.min(p), h.max(p)),
        );
        assert!(
            low.distance(outline_low) < 1e-5,
            "{low} against {outline_low}"
        );
        assert!(
            high.distance(outline_high) < 1e-5,
            "{high} against {outline_high}"
        );
        for (&p, &n) in pane.positions.iter().zip(&pane.normals) {
            assert!((p - origin).dot(normal).abs() < 1e-5, "{p} off the slope");
            assert!(n.distance(normal) < 1e-5, "{n} against {normal}");
        }
        assert_eq!(imported.report.skipped.get("Opening (roof)"), None);
    }

    #[test]
    fn a_wall_panel_is_read() {
        // A panel among the roof's products, 1.5 m by 0.8 m, 5 cm thick, its contour clockwise as LH3D writes it,
        // tilted as the window is onto the slope rising at 35°, in the roof's frame moved to (10, 20) and turned a
        // quarter round `z`.
        let pitch = 35_f64.to_radians();
        let imported = crate::import(&fixture_with_a_roof_window(
            pitch - std::f64::consts::FRAC_PI_2,
        ))
        .expect("the fixture imports");
        let level = imported
            .bundle
            .project
            .levels()
            .find(|level| !level.roofs.is_empty())
            .expect("the roof's level");
        assert_eq!(level.panels.len(), 1);
        let panel = &level.panels[0];
        assert_eq!(panel.name, "Solar panel");
        assert!((panel.thickness.in_metres() - 0.05).abs() < 1e-12);
        // Its outer face: out of the slope by its thickness, its back on the panel's own place, as LH3D extrudes
        // it towards its `-y`; counter-clockwise seen from outside.
        let (sin, cos) = pitch.sin_cos();
        let along = glam::DVec3::Y;
        let up_slope = glam::DVec3::new(-cos, 0.0, sin);
        let normal = glam::DVec3::new(sin, 0.0, cos);
        let origin = glam::DVec3::new(10.0 - 1.0, 20.0 + 4.0, 2.5 + 0.5) + normal * 0.05;
        let corners = [
            origin,
            origin + along * 1.5,
            origin + along * 1.5 + up_slope * 0.8,
            origin + up_slope * 0.8,
        ];
        assert_eq!(panel.face.len(), 4);
        for corner in corners {
            assert!(
                panel.face.iter().any(|p| p.distance(corner) < 1e-6),
                "{corner} among {:?}",
                panel.face
            );
        }
        let newell: glam::DVec3 = (0..4)
            .map(|i| panel.face[i].cross(panel.face[(i + 1) % 4]))
            .sum();
        assert!(newell.normalize().distance(normal) < 1e-6, "{newell}");
        // Its face in its slot `_0`, the rest in `_1`.
        let id = |n: u128| {
            Some(h3d_core::Id::from_u128(
                0x0000_0000_0000_4000_8000_0000_0000_a000 + n,
            ))
        };
        assert_eq!((panel.materials.face, panel.materials.rest), (id(3), id(1)));
        assert!(
            !imported
                .report
                .skipped
                .keys()
                .any(|kind| kind.starts_with("WallPanel")),
            "{:?}",
            imported.report.skipped
        );
    }

    #[test]
    fn a_mesh_keeps_its_uvs() {
        // The roof window's pane, its picture's corners on its own: read back as they were, the move and tilt
        // leaving them be.
        let imported =
            crate::import(&fixture_with_a_roof_window(-0.9)).expect("the fixture imports");
        let level = imported
            .bundle
            .project
            .levels()
            .find(|level| !level.roofs.is_empty())
            .expect("the roof's level");
        let window = level.roofs[0].windows[0].id;
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &[],
            &h3d_core::library::Library::default(),
        );
        let pane = &solids.of(window).next().expect("the window's mesh").mesh;
        let uvs: Vec<[f64; 2]> = pane.uvs.iter().map(glam::DVec2::to_array).collect();
        assert_eq!(uvs, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }

    #[test]
    fn a_door_gets_its_mesh_in_its_opening_s_frame() {
        let imported = crate::import(&fixture_with_a_door_mesh()).expect("the fixture imports");
        let project = &imported.bundle.project;
        let door = project
            .levels()
            .flat_map(|level| &level.openings)
            .find(|opening| opening.filling.name == "Front door")
            .expect("the front door");
        let Some(h3d_core::model::AssetRef::Bundle(path)) = &door.filling.asset else {
            panic!("the front door has no mesh");
        };
        assert!(
            imported.bundle.files.contains_key(path),
            "its mesh in the bundle"
        );
        // The hanging its symbol shows is the one its mesh shows (journal/D-005, R13).
        assert_eq!(door.filling.mesh_hanging, Some(door.filling.leaf));
        // Its mesh, read back as the 3D view reads it, lies in the opening: 0 to 0.9 along the wall, across its
        // middle, up from the floor.
        let level = project
            .levels()
            .find(|level| level.openings.iter().any(|o| o.id == door.id))
            .expect("its level");
        let solids = h3d_core::solid::level(
            level,
            h3d_core::Length::ZERO,
            None,
            &imported.bundle.files,
            &imported.bundle.project.materials,
            &h3d_core::library::Library::default(),
        );
        let part = solids
            .of(door.id)
            .next()
            .expect("the door drawn with its mesh");
        let (low, high) = part.mesh.bounds().expect("triangles");
        let wall = level.wall(door.wall).expect("its wall");
        let along = |p: glam::DVec3| (p.truncate() - wall.start).dot(wall.direction());
        let position = door.position.in_metres();
        assert!(
            (along(low).min(along(high)) - position).abs() < 1e-5,
            "from its start"
        );
        assert!(
            (along(low).max(along(high)) - position - 0.9).abs() < 1e-5,
            "to its end"
        );
        assert!(low.z.abs() < 1e-5 && (high.z - 2.1).abs() < 1e-5);
        assert_eq!(
            imported
                .report
                .converted
                .get("Opening (door, with its mesh)"),
            Some(&1)
        );
    }

    #[test]
    fn a_door_whose_symbol_has_no_rectangle_hangs_unread() {
        // The front door, its mesh kept, its symbol's rectangle gone: its hanging is not read, and its mesh's is not
        // known (journal/D-005, R13).
        let file = fixture_with_a_door_mesh_and(|xml| {
            let edited = xml.replacen(r#" rect="-0.45,-0.075,0.9,0.975""#, "", 1);
            assert_ne!(edited, xml, "the front door's rectangle removed");
            edited
        });
        let imported = crate::import(&file).expect("the fixture imports");
        let door = imported
            .bundle
            .project
            .levels()
            .flat_map(|level| &level.openings)
            .find(|opening| opening.filling.name == "Front door")
            .expect("the front door");
        assert!(door.filling.asset.is_some(), "its mesh kept");
        assert_eq!(door.filling.mesh_hanging, None);
        assert!(
            imported
                .report
                .notes
                .iter()
                .any(|note| note.starts_with("doors and windows whose hanging was not read: 2 ")),
            "{:#?}",
            imported.report.notes
        );
    }

    #[test]
    fn a_door_symbol_hangs_by_its_side_its_opening_s_sense_and_mirror() {
        let up = Symbol::read("shared_door_1.svg", Some("-0.45,-0.075,0.9,0.975"));
        let down = Symbol::read("shared_door_1.svg", Some("-0.4,-0.875,0.8,0.875"));
        let leaf = |hinges, opens| Leaf { hinges, opens };
        // Hinges at the opening's own `-x`, unless it is mirrored; its `+x` along the wall when `sense` is 1.
        assert_eq!(up.leaf(1.0, false), leaf(HingeEnd::Start, WallFace::Left));
        assert_eq!(up.leaf(1.0, true), leaf(HingeEnd::End, WallFace::Left));
        assert_eq!(
            down.leaf(1.0, false),
            leaf(HingeEnd::Start, WallFace::Right)
        );
        // An opening running against its wall: its `+x` is the wall's start, its `+y` the wall's right.
        assert_eq!(up.leaf(-1.0, false), leaf(HingeEnd::End, WallFace::Right));
        assert_eq!(down.leaf(-1.0, true), leaf(HingeEnd::Start, WallFace::Left));
    }

    #[test]
    fn a_symbol_without_a_readable_rectangle_keeps_its_leaves() {
        for rect in [None, Some("x,1,2,3,4"), Some("1,2,3")] {
            let symbol = Symbol::read("Shared_Sliding_Door.svg", rect);
            assert_eq!(symbol.side, None, "{rect:?}");
            assert_eq!((symbol.leaves(), symbol.sliding()), (2, true));
            assert_eq!(symbol.leaf(1.0, false), Leaf::default());
        }
        // Signs glued to the previous number, as LH3D writes them.
        assert_eq!(
            Symbol::read("shared_door_1.svg", Some("-0.4-0.875,0.8,0.875")).side,
            Some(-1.0)
        );
    }
}
