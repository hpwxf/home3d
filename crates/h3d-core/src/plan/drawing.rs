//! A level's plan as a drawing (journal/D-007): primitives in plan coordinates (metres, `y` up), each on a layer and
//! tied to its element. Front ends choose colours and widths from the layer; they draw items in order.

use glam::DVec2;

use crate::id::Id;
use crate::units::Angle;

use super::shapes::{Shape, Triangles};

/// A plan: what to draw, in order, bottom first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    /// The items.
    pub items: Vec<Item>,
}

/// One primitive of a drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The family it is shown or hidden with.
    pub layer: Layer,
    /// The element it draws, for selection; `None` for what belongs to no single element (the walls' merged outline).
    pub element: Option<Id>,
    /// What to draw.
    pub primitive: Primitive,
}

/// A family of items, shown or hidden together, styled alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    /// Scanned plans under everything.
    Underlays,
    /// Rooms: their floors, names and areas.
    Rooms,
    /// Holes in the floor.
    SlabOpenings,
    /// Walls, cut by their openings.
    Walls,
    /// Doors and windows.
    Openings,
    /// Furniture and reference objects.
    Objects,
    /// Roof outlines.
    Roofs,
    /// Dimension lines.
    Dimensions,
}

impl Layer {
    /// Every layer, bottom first.
    pub const ALL: [Layer; 8] = [
        Layer::Underlays,
        Layer::Rooms,
        Layer::SlabOpenings,
        Layer::Walls,
        Layer::Openings,
        Layer::Objects,
        Layer::Roofs,
        Layer::Dimensions,
    ];

    /// The layer's name, as the layers panel shows it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Layer::Underlays => "Underlays",
            Layer::Rooms => "Rooms",
            Layer::SlabOpenings => "Slab openings",
            Layer::Walls => "Walls",
            Layer::Openings => "Doors and windows",
            Layer::Objects => "Objects",
            Layer::Roofs => "Roofs",
            Layer::Dimensions => "Dimensions",
        }
    }
}

/// A length on the drawing: in the plan's metres, scaled with it, or in output points, constant while zooming and
/// at any print scale (hairlines, labels).
///
/// An output point is 1/72 inch on the medium that shows the drawing: on paper at print, the UI's point on screen.
/// The core knows no pixel (journal/D-002, D-007).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// Metres of the plan.
    Metres(f64),
    /// Output points.
    Points(f64),
}

/// How a text sits on its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The text's centre is on the anchor (room labels).
    Centre,
    /// The middle of the text's bottom edge is on the anchor (a dimension's value above its line).
    Bottom,
}

/// What an item draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// A filled region, and its triangles for front ends that only fill triangles.
    Fill {
        /// The region.
        shape: Shape,
        /// Its triangles.
        triangles: Triangles,
    },
    /// A polyline.
    Line {
        /// Its points.
        points: Vec<DVec2>,
        /// Whether the last point joins the first.
        closed: bool,
        /// Its width.
        width: Size,
        /// Whether it is dashed.
        dashed: bool,
    },
    /// An arc of a circle, counter-clockwise from `start` by `sweep`.
    Arc {
        /// Its centre.
        centre: DVec2,
        /// Its radius, metres.
        radius: f64,
        /// Where it starts.
        start: Angle,
        /// How far it turns, counter-clockwise when positive.
        sweep: Angle,
        /// Its width.
        width: Size,
    },
    /// Text, one or more lines.
    Text {
        /// Where it sits.
        at: DVec2,
        /// The text; lines are separated by `\n`.
        text: String,
        /// The height of a line.
        height: Size,
        /// Its rotation counter-clockwise; the text stays upright (within a quarter turn of horizontal).
        rotation: Angle,
        /// How it sits on `at`.
        anchor: Anchor,
    },
    /// A picture from the bundle, under its rectangle.
    Image {
        /// Its path in the bundle.
        file: String,
        /// The rectangle's centre.
        centre: DVec2,
        /// The rectangle's size, before rotation.
        size: DVec2,
        /// The rotation about the centre, counter-clockwise.
        rotation: Angle,
        /// Its opacity, from 0 to 1.
        opacity: f64,
    },
}

impl Drawing {
    /// The items on `layer`.
    pub fn on(&self, layer: Layer) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(move |item| item.layer == layer)
    }

    /// The smallest box holding every item's geometry, text anchors included, but not the underlays, whose sheets
    /// reach far beyond the building; `None` when nothing else is drawn.
    #[must_use]
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        self.items
            .iter()
            .filter(|item| item.layer != Layer::Underlays)
            .flat_map(|item| item.primitive.points())
            .fold(None, |bounds, p| match bounds {
                None => Some((p, p)),
                Some((lo, hi)) => Some((lo.min(p), hi.max(p))),
            })
    }

    pub(super) fn push(&mut self, layer: Layer, element: Option<Id>, primitive: Primitive) {
        self.items.push(Item {
            layer,
            element,
            primitive,
        });
    }
}

impl Primitive {
    /// A filled shape with its triangles.
    #[must_use]
    pub fn fill(shape: Shape) -> Self {
        let triangles = shape.triangles();
        Primitive::Fill { shape, triangles }
    }

    /// A solid line, `width` wide.
    #[must_use]
    pub fn line(points: Vec<DVec2>, closed: bool, width: Size) -> Self {
        Primitive::Line {
            points,
            closed,
            width,
            dashed: false,
        }
    }

    /// The points that bound it.
    fn points(&self) -> Vec<DVec2> {
        match self {
            Primitive::Fill { shape, .. } => shape.outline.clone(),
            Primitive::Line { points, .. } => points.clone(),
            Primitive::Arc { centre, radius, .. } => {
                vec![
                    *centre - DVec2::splat(*radius),
                    *centre + DVec2::splat(*radius),
                ]
            }
            Primitive::Text { at, .. } => vec![*at],
            Primitive::Image {
                centre,
                size,
                rotation,
                ..
            } => {
                let turn = DVec2::from_angle(rotation.in_radians());
                [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    .into_iter()
                    .map(|(x, y)| *centre + turn.rotate(DVec2::new(x, y) * *size))
                    .collect()
            }
        }
    }
}
