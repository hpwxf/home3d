//! A plan drawing (`h3d_core::plan`, journal/D-007) painted with egui: fills as meshes of their triangles, lines and
//! arcs as paths, text as galleys turned with their line, underlays as textures. Colours come from the layer.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, TextureHandle};
use eframe::epaint::{Mesh, PathShape, PathStroke, TextShape, Vertex};
use glam::{DVec2, Vec2};
use h3d_core::plan::{Anchor, Drawing, Layer, Primitive, Size};

use crate::camera::PlanView;

/// How a layer looks.
#[derive(Debug, Clone, Copy)]
struct Style {
    fill: Color32,
    stroke: Color32,
    text: Color32,
}

fn style(layer: Layer) -> Style {
    let (fill, stroke, text) = match layer {
        Layer::Underlays => (Color32::WHITE, Color32::WHITE, Color32::WHITE),
        Layer::Rooms => (
            Color32::from_rgba_unmultiplied(170, 200, 230, 90),
            Color32::from_rgb(120, 150, 185),
            Color32::from_rgb(20, 60, 110),
        ),
        Layer::SlabOpenings => (
            Color32::TRANSPARENT,
            Color32::from_rgb(220, 130, 40),
            Color32::from_rgb(220, 130, 40),
        ),
        Layer::Walls => (
            Color32::from_rgb(70, 70, 70),
            Color32::from_rgb(20, 20, 20),
            Color32::BLACK,
        ),
        Layer::Openings => (
            Color32::TRANSPARENT,
            Color32::from_rgb(40, 40, 40),
            Color32::BLACK,
        ),
        Layer::Objects => (
            Color32::from_rgba_unmultiplied(160, 140, 210, 90),
            Color32::from_rgb(100, 80, 160),
            Color32::from_rgb(60, 40, 120),
        ),
        Layer::Roofs => (
            Color32::TRANSPARENT,
            Color32::from_rgb(90, 160, 70),
            Color32::from_rgb(90, 160, 70),
        ),
        Layer::Dimensions => (
            Color32::TRANSPARENT,
            Color32::from_rgb(190, 30, 140),
            Color32::from_rgb(190, 30, 140),
        ),
        Layer::Identifiers => (
            Color32::TRANSPARENT,
            Color32::from_rgb(10, 120, 60),
            Color32::from_rgb(10, 120, 60),
        ),
    };
    Style { fill, stroke, text }
}

/// The selected element's colour, over its own.
const SELECTED: Color32 = Color32::from_rgb(255, 140, 0);

/// Underlay pictures as textures, decoded once, by their path in the bundle; `None` when one cannot be decoded. One
/// picture is decoded per frame at most, so that a storey of several scans spreads their decoding over as many
/// frames rather than one long stall (lot 2g).
#[derive(Default)]
pub(crate) struct Textures {
    loaded: BTreeMap<String, Option<TextureHandle>>,
    /// Whether a picture was decoded since the frame began.
    decoded_this_frame: bool,
    /// What each picture became, in the order decoded, for the diagnostics.
    pub(crate) report: Vec<Decoded>,
}

/// A picture of the bundle, decoded into a texture or not: its size in the file and on the GPU, and how long it
/// took.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Decoded {
    /// Its path in the bundle.
    pub(crate) file: String,
    /// Width and height in the file and sent to the GPU (no side beyond `max_texture_side`), pixels; `None` when it
    /// is missing from the bundle or cannot be decoded.
    pub(crate) sizes: Option<([u32; 2], [u32; 2])>,
    /// The time decoding and downscaling took, milliseconds; the upload to the GPU comes later, in the renderer.
    pub(crate) milliseconds: f64,
}

impl std::fmt::Debug for Textures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.loaded.keys()).finish()
    }
}

impl Textures {
    /// A new frame begins: one more picture may be decoded.
    pub(crate) fn new_frame(&mut self) {
        self.decoded_this_frame = false;
    }

    /// The texture of `file`, decoded from `files` at first use, downscaled to what the GPU takes; `None` while
    /// waiting for its frame, or when it cannot be decoded. (No mipmaps: egui's renderer makes none; a reserve for
    /// our own renderer, step 3.)
    fn get(
        &mut self,
        ctx: &egui::Context,
        files: &BTreeMap<String, Vec<u8>>,
        file: &str,
    ) -> Option<&TextureHandle> {
        if !self.loaded.contains_key(file) {
            if self.decoded_this_frame {
                ctx.request_repaint();
                return None;
            }
            self.decoded_this_frame = true;
            let begun = crate::stats::since_start_ms();
            let texture = decode(ctx, files, file);
            self.report.push(Decoded {
                file: file.to_owned(),
                sizes: texture
                    .as_ref()
                    .map(|(_, original, uploaded)| (*original, *uploaded)),
                milliseconds: crate::stats::since_start_ms() - begun,
            });
            // Panels drawn earlier in this frame show it at the next.
            ctx.request_repaint();
            self.loaded
                .insert(file.to_owned(), texture.map(|(handle, ..)| handle));
        }
        self.loaded.get(file)?.as_ref()
    }

    /// Forgets every texture, for another project.
    pub(crate) fn clear(&mut self) {
        self.loaded.clear();
        self.report.clear();
    }
}

/// A picture of `files` as a texture, its size in the file and on the GPU.
fn decode(
    ctx: &egui::Context,
    files: &BTreeMap<String, Vec<u8>>,
    file: &str,
) -> Option<(TextureHandle, [u32; 2], [u32; 2])> {
    let bytes = files.get(file)?;
    let picture = image::load_from_memory(bytes).ok()?;
    let original = [picture.width(), picture.height()];
    let largest = u32::try_from(ctx.input(|input| input.max_texture_side)).unwrap_or(u32::MAX);
    let picture = if picture.width().max(picture.height()) > largest {
        picture.resize(largest, largest, image::imageops::FilterType::Triangle)
    } else {
        picture
    };
    let rgba = picture.to_rgba8();
    let uploaded = [rgba.width(), rgba.height()];
    let size = [rgba.width() as usize, rgba.height() as usize];
    let colours = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some((
        ctx.load_texture(file, colours, egui::TextureOptions::LINEAR),
        original,
        uploaded,
    ))
}

/// What to paint and how.
pub(crate) struct Painting<'a> {
    pub(crate) painter: &'a egui::Painter,
    pub(crate) rect: Rect,
    pub(crate) view: &'a PlanView,
    /// The layers shown.
    pub(crate) layers: &'a BTreeSet<Layer>,
    /// The element drawn as selected.
    pub(crate) selected: Option<h3d_core::Id>,
    /// 1 for the level looked at; less for the site under a storey.
    pub(crate) opacity: f32,
}

impl Painting<'_> {
    fn to_pos(&self, point: DVec2) -> Pos2 {
        let offset = self.view.to_screen(point.as_vec2());
        self.rect.center() + egui::vec2(offset.x, offset.y)
    }

    fn points(&self, size: Size) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "widths and heights, far inside f32"
        )]
        match size {
            Size::Metres(metres) => metres as f32 * self.view.scale,
            Size::Points(points) => points as f32,
        }
    }

    fn faded(&self, colour: Color32) -> Color32 {
        colour.gamma_multiply(self.opacity)
    }

    /// Paints `drawing`, its underlays from `files`.
    pub(crate) fn paint(
        &self,
        drawing: &Drawing,
        files: &BTreeMap<String, Vec<u8>>,
        textures: &mut Textures,
    ) {
        for item in &drawing.items {
            if !self.layers.contains(&item.layer) {
                continue;
            }
            let mut style = style(item.layer);
            if item.element.is_some() && item.element == self.selected {
                style.stroke = SELECTED;
                style.fill = SELECTED.gamma_multiply(0.6);
            }
            match &item.primitive {
                Primitive::Fill { triangles, .. } => self.fill(triangles, style.fill),
                Primitive::Line {
                    points,
                    closed,
                    width,
                    dashed,
                } => self.line(points, *closed, *width, *dashed, style.stroke),
                Primitive::Arc {
                    centre,
                    radius,
                    start,
                    sweep,
                    width,
                } => {
                    let steps = 24;
                    let points: Vec<DVec2> = (0..=steps)
                        .map(|i| {
                            let angle = start.in_radians()
                                + sweep.in_radians() * f64::from(i) / f64::from(steps);
                            *centre + DVec2::from_angle(angle) * *radius
                        })
                        .collect();
                    self.line(&points, false, *width, false, style.stroke);
                }
                Primitive::Text {
                    at,
                    text,
                    height,
                    rotation,
                    anchor,
                } => self.text(
                    *at,
                    text,
                    *height,
                    rotation.in_radians(),
                    *anchor,
                    style.text,
                ),
                Primitive::Image {
                    file,
                    centre,
                    size,
                    rotation,
                    opacity,
                } => {
                    if let Some(texture) = textures.get(self.painter.ctx(), files, file) {
                        #[expect(clippy::cast_possible_truncation, reason = "an opacity")]
                        let alpha = *opacity as f32 * self.opacity;
                        self.image(texture.id(), *centre, *size, rotation.in_radians(), alpha);
                    }
                }
            }
        }
    }

    fn fill(&self, triangles: &h3d_core::plan::Triangles, colour: Color32) {
        if colour.a() == 0 {
            return;
        }
        let colour = self.faded(colour);
        let mesh = Mesh {
            vertices: triangles
                .points
                .iter()
                .map(|&p| Vertex {
                    pos: self.to_pos(p),
                    uv: egui::epaint::WHITE_UV,
                    color: colour,
                })
                .collect(),
            indices: triangles.indices.clone(),
            ..Mesh::default()
        };
        self.painter.add(mesh);
    }

    fn line(&self, points: &[DVec2], closed: bool, width: Size, dashed: bool, colour: Color32) {
        let positions: Vec<Pos2> = points.iter().map(|&p| self.to_pos(p)).collect();
        let stroke = Stroke::new(self.points(width).max(0.5), self.faded(colour));
        if dashed {
            let mut path = positions.clone();
            if closed && let Some(&first) = positions.first() {
                path.push(first);
            }
            self.painter
                .extend(egui::Shape::dashed_line(&path, stroke, 6.0, 4.0));
        } else if closed {
            self.painter.add(PathShape::closed_line(positions, stroke));
        } else {
            self.painter
                .add(PathShape::line(positions, PathStroke::from(stroke)));
        }
    }

    /// Lines of text centred on each other, turned by `rotation` (counter-clockwise in the plan) about `at`.
    fn text(
        &self,
        at: DVec2,
        text: &str,
        height: Size,
        rotation: f64,
        anchor: Anchor,
        colour: Color32,
    ) {
        let size = self.points(height);
        if size < 4.0 {
            return;
        }
        let font = egui::FontId::proportional(size);
        let colour = self.faded(colour);
        let galleys: Vec<_> = text
            .split('\n')
            .map(|line| {
                self.painter
                    .layout_no_wrap(line.to_owned(), font.clone(), colour)
            })
            .collect();
        let total: f32 = galleys.iter().map(|g| g.size().y).sum();
        #[expect(clippy::cast_possible_truncation, reason = "an angle")]
        let angle = -rotation as f32;
        let turn = Vec2::from_angle(angle);
        let origin = self.to_pos(at);
        let mut top = match anchor {
            Anchor::Centre => -total / 2.0,
            Anchor::Bottom => -total,
            Anchor::Under(points) => f32::from(points),
        };
        for galley in galleys {
            let local = Vec2::new(-galley.size().x / 2.0, top);
            top += galley.size().y;
            let offset = turn.rotate(local);
            let pos = origin + egui::vec2(offset.x, offset.y);
            self.painter
                .add(TextShape::new(pos, galley, colour).with_angle(angle));
        }
    }

    fn image(
        &self,
        texture: egui::TextureId,
        centre: DVec2,
        size: DVec2,
        rotation: f64,
        alpha: f32,
    ) {
        let turn = DVec2::from_angle(rotation);
        let tint = Color32::WHITE.gamma_multiply(alpha.clamp(0.0, 1.0));
        let mut mesh = Mesh::with_texture(texture);
        // Corners from the picture's top left, clockwise; the picture's top is the plan's +y.
        for (x, y, u, v) in [
            (-0.5, 0.5, 0.0, 0.0),
            (0.5, 0.5, 1.0, 0.0),
            (0.5, -0.5, 1.0, 1.0),
            (-0.5, -0.5, 0.0, 1.0),
        ] {
            let corner = centre + turn.rotate(DVec2::new(x, y) * size);
            mesh.vertices.push(Vertex {
                pos: self.to_pos(corner),
                uv: Pos2::new(u, v),
                color: tint,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        self.painter.add(mesh);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use eframe::egui;

    use super::Textures;

    #[test]
    fn one_picture_is_decoded_per_frame() {
        let ctx = egui::Context::default();
        let picture = h3d_core::sample::SITE_PLAN_PNG.to_vec();
        let files: BTreeMap<String, Vec<u8>> = [
            ("a.png".to_owned(), picture.clone()),
            ("b.png".to_owned(), picture),
        ]
        .into();
        let mut textures = Textures::default();
        textures.new_frame();
        assert!(textures.get(&ctx, &files, "a.png").is_some());
        assert!(
            textures.get(&ctx, &files, "b.png").is_none(),
            "its turn is the next frame"
        );
        assert!(
            textures.get(&ctx, &files, "a.png").is_some(),
            "decoded already"
        );
        textures.new_frame();
        assert!(textures.get(&ctx, &files, "b.png").is_some());
        assert_eq!(textures.report.len(), 2);
        assert_eq!(textures.report[0].sizes, Some(([16, 16], [16, 16])));
        // A picture that is not one is listed too.
        let broken: BTreeMap<String, Vec<u8>> = [("c.png".to_owned(), b"no".to_vec())].into();
        textures.new_frame();
        assert!(textures.get(&ctx, &broken, "c.png").is_none());
        assert_eq!(textures.report[2].sizes, None);
    }
}
