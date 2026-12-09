//! LH3D's materials (journal/D-005, R4, R6): the HLMS datablocks of `Materials/scripts/*.mat_json`, each a GUID and a
//! physically based description, read into the model's materials: a name, a colour, the datablock's diffuse times
//! its texture's mean colour, its opacity below 1 for glass; and its texture, the picture copied into the bundle.

use std::collections::BTreeMap;

use h3d_core::Id;
use h3d_core::model::{Colour, Material, MaterialTexture};

use crate::Lh3dFile;

/// Where LH3D keeps a project's materials and their textures.
const SCRIPTS: &str = "Materials/scripts/";
const TEXTURES: &str = "Materials/textures/";

/// A texture's mean colour from about this many of its pixels, on a grid over it: enough for a mean. The picture
/// is decoded whole all the same.
const SAMPLES: u32 = 65_536;

/// Every datablock of the file's material scripts, as materials, sorted by identifier; their pictures, by their path
/// in the bundle (`textures/…`); and what could not be read, for the report.
pub(crate) fn read(file: &Lh3dFile) -> (Vec<Material>, BTreeMap<String, Vec<u8>>, Vec<String>) {
    let textures: BTreeMap<String, &str> = file
        .paths()
        .filter(|path| path.starts_with(TEXTURES))
        .map(|path| (path[TEXTURES.len()..].to_lowercase(), path))
        .collect();
    let mut materials = BTreeMap::new();
    let mut notes = Vec::new();
    let mut means = BTreeMap::new();
    let mut pictures = BTreeMap::new();
    for path in file
        .paths()
        .filter(|path| path.starts_with(SCRIPTS) && path.ends_with(".mat_json"))
    {
        let Some(json) = file
            .file(path)
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
        else {
            notes.push(format!("{path}: not a material script read"));
            continue;
        };
        let Some(blocks) = json.get("pbs").and_then(serde_json::Value::as_object) else {
            continue;
        };
        for (guid, block) in blocks {
            let Ok(id) = guid.parse::<Id>() else {
                notes.push(format!("{path}: a datablock named `{guid}`, not a GUID"));
                continue;
            };
            let texture = block
                .pointer("/diffuse/texture")
                .and_then(serde_json::Value::as_str)
                .map(str::to_lowercase);
            let picture = texture.and_then(|texture| {
                let Some(found) = textures.get(&texture) else {
                    notes.push(format!(
                        "material {id}: its texture {texture} is not in the file; its diffuse alone"
                    ));
                    return None;
                };
                let mean = *means
                    .entry(*found)
                    .or_insert_with(|| file.file(found).and_then(mean_colour));
                let Some(mean) = mean else {
                    notes.push(format!(
                        "material {id}: its texture {found} does not decode; its diffuse alone"
                    ));
                    return None;
                };
                let path = format!("textures/{}", &found[TEXTURES.len()..]);
                if let Some(bytes) = file.file(found) {
                    pictures
                        .entry(path.clone())
                        .or_insert_with(|| bytes.to_vec());
                }
                Some((path, mean))
            });
            let picture = picture.as_ref().map(|(path, mean)| (path.as_str(), *mean));
            materials.insert(id, datablock(id, block, picture));
        }
    }
    (materials.into_values().collect(), pictures, notes)
}

/// A datablock as a material: its colour the diffuse value times its picture's mean colour (linear), and its opacity
/// the transparency's value when the datablock is see-through; its texture `picture` (its path in the bundle and its
/// mean), tinted by the diffuse value, one copy covering LH3D's tile size (a square metre when it gives none).
pub(crate) fn datablock(
    id: Id,
    block: &serde_json::Value,
    picture: Option<(&str, [f32; 3])>,
) -> Material {
    let channel = |pointer: &str, default: f64| {
        block
            .pointer(pointer)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(default)
    };
    let mean = picture.map_or([1.0; 3], |(_, mean)| mean);
    let diffuse: [f32; 3] = std::array::from_fn(|i| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a colour channel, within f32"
        )]
        let diffuse = channel(&format!("/diffuse/value/{i}"), 1.0) as f32;
        diffuse.clamp(0.0, 1.0)
    });
    let rgb: [f32; 3] = std::array::from_fn(|i| (diffuse[i] * mean[i]).clamp(0.0, 1.0));
    let see_through = matches!(
        block
            .pointer("/transparency/mode")
            .and_then(serde_json::Value::as_str),
        Some("Transparent" | "Fade")
    );
    #[expect(clippy::cast_possible_truncation, reason = "an opacity, within f32")]
    let alpha = if see_through {
        channel("/transparency/value", 1.0).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    let name = block
        .get("li3d_names")
        .and_then(serde_json::Value::as_str)
        .map_or_else(String::new, |name| name.trim_matches('"').to_owned());
    let size = glam::DVec2::new(
        channel("/li3d_tilesize/0", 1.0),
        channel("/li3d_tilesize/1", channel("/li3d_tilesize/0", 1.0)),
    );
    Material {
        id,
        name,
        colour: Colour::linear([rgb[0], rgb[1], rgb[2], alpha]),
        texture: picture.map(|(image, _)| MaterialTexture {
            image: image.to_owned(),
            tint: Colour::linear([diffuse[0], diffuse[1], diffuse[2], alpha]),
            size: if size.is_finite() && size.min_element() > 0.0 {
                size
            } else {
                glam::DVec2::ONE
            },
            transform: transform(block),
            cut_out: block.get("alpha_test").is_some_and(|test| !test.is_null()),
        }),
    }
}

/// LH3D's UV transform of a datablock (`user_values`: rows `"0"` and `"1"`, each `[a, b, _, c]` for
/// `a·u + b·v + c`), the identity where it gives none or another shape.
fn transform(block: &serde_json::Value) -> [[f64; 3]; 2] {
    let row = |name: &str| -> Option<[f64; 3]> {
        let values: Vec<f64> = block
            .pointer(&format!("/user_values/{name}"))?
            .as_array()?
            .iter()
            .map(serde_json::Value::as_f64)
            .collect::<Option<_>>()?;
        let [a, b, _, c] = values.as_slice() else {
            return None;
        };
        [*a, *b, *c]
            .iter()
            .all(|v| v.is_finite())
            .then_some([*a, *b, *c])
    };
    match (row("0"), row("1")) {
        (Some(u), Some(v)) => [u, v],
        _ => MaterialTexture::IDENTITY,
    }
}

/// A picture's mean colour, linear: its pixels are sRGB-encoded, and light adds up in linear values. `None` when it
/// does not decode.
pub(crate) fn mean_colour(bytes: &[u8]) -> Option<[f32; 3]> {
    let picture = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = picture.dimensions();
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 {
        return None;
    }
    // A grid, so that a striped texture is not read along one of its stripes.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a stride of a few pixels, from a count well within f64"
    )]
    let step = ((pixels as f64 / f64::from(SAMPLES)).sqrt().ceil() as u32).max(1);
    let decode = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (mut sum, mut count) = ([0.0_f64; 3], 0_u32);
    for y in (0..height).step_by(step as usize) {
        for x in (0..width).step_by(step as usize) {
            let pixel = picture.get_pixel(x, y).0;
            // A pixel mostly see-through (a grille's, foliage's gaps) is no part of the surface's colour.
            if pixel[3] < 128 {
                continue;
            }
            for (total, &channel) in sum.iter_mut().zip(&pixel[..3]) {
                *total += decode(channel);
            }
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a colour channel, within f32"
    )]
    Some(sum.map(|total| (total / f64::from(count)) as f32))
}

/// An element's own transform of the texture in one of its slots, as LH3D's `materialTransforms` gives it
/// (`sx,sy,ox,oy,angle`): the size one copy of the picture covers, metres across and down it, in place of the
/// material's tile (LH3D writes the material's own tile size there unless the element's differs: 201 of the user's
/// 236 textured slots); a shift of the picture, in copies; a turn, degrees counter-clockwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SlotTransform {
    scale: [f64; 2],
    offset: [f64; 2],
    degrees: f64,
}

impl SlotTransform {
    /// The transform `text` gives (`sx,sy,ox,oy,angle`); `None` when it is no transform, a size not positive or a
    /// number not finite.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let values: Vec<f64> = text
            .split(',')
            .map(|value| value.trim().parse::<f64>().ok())
            .collect::<Option<_>>()?;
        let [sx, sy, ox, oy, degrees] = values[..] else {
            return None;
        };
        let transform = Self {
            scale: [sx, sy],
            offset: [ox, oy],
            degrees,
        };
        // Infinite or not a number, it would make a bundle that does not read back.
        if !values.iter().all(|value| value.is_finite()) {
            return None;
        }
        (sx > 0.0 && sy > 0.0).then_some(transform)
    }

    /// `material` as this transform dresses it: one copy of its picture over the transform's size, the picture turned
    /// and shifted, then as the material transforms it (LH3D's `user_values`); its own identifier, derived from the
    /// material's and the transform's, the same at every import. `None` for a material without a texture, which a
    /// transform leaves as it is, or when the transform is the material's own tile, unturned and unshifted.
    pub(crate) fn dress(self, material: &Material) -> Option<Material> {
        let texture = material.texture.as_ref()?;
        let size = glam::DVec2::from(self.scale);
        // Within a millionth: LH3D's two files may not write a size with the same digits.
        let unchanged = ((size - texture.size).abs()
            / texture.size.abs().max(glam::DVec2::splat(1e-9)))
        .max_element()
            < 1e-6
            && [self.offset[0], self.offset[1], self.degrees]
                .iter()
                .all(|value| value.abs() < 1e-12);
        if unchanged {
            return None;
        }
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        // The picture turned on the surface, in metres: the front end dividing the surface's metres by the tile
        // first, the turn there is the tile's own scale undone, turned, done again (D⁻¹·R·D), which keeps a copy as
        // long across and down as its tile whatever the tile's shape; then shifted, in copies; then the material's
        // transform: its rows times this one's.
        let own = [
            [cos, -sin * size.y / size.x, self.offset[0]],
            [sin * size.x / size.y, cos, self.offset[1]],
        ];
        let composed = texture.transform.map(|row| {
            [
                row[0] * own[0][0] + row[1] * own[1][0],
                row[0] * own[0][1] + row[1] * own[1][1],
                row[0] * own[0][2] + row[1] * own[1][2] + row[2],
            ]
        });
        // The numbers' bits, a negative zero as zero: no printing of floats in the identifier.
        let bits = |value: f64| (value + 0.0).to_bits();
        let key = format!(
            "{} {:x} {:x} {:x} {:x} {:x}",
            material.id,
            bits(self.scale[0]),
            bits(self.scale[1]),
            bits(self.offset[0]),
            bits(self.offset[1]),
            bits(self.degrees)
        );
        Some(Material {
            id: Id::from_u128(fnv(&key)),
            name: format!(
                "{} ({}×{}, {}°, shifted {}, {})",
                material.name,
                self.scale[0],
                self.scale[1],
                self.degrees,
                self.offset[0],
                self.offset[1]
            ),
            texture: Some(MaterialTexture {
                size,
                transform: composed,
                ..texture.clone()
            }),
            ..material.clone()
        })
    }
}

/// FNV-1a over `text`, 128 bits: an identifier derived the same at every import.
fn fnv(text: &str) -> u128 {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    text.bytes().fold(OFFSET, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::{SlotTransform, datablock, mean_colour};

    fn id() -> h3d_core::Id {
        "{3160ac65-8627-744c-a483-07c3252fedae}"
            .parse()
            .expect("a GUID")
    }

    #[test]
    fn a_datablock_gives_its_colour_times_its_texture_s() {
        let block = serde_json::json!({
            "li3d_names": "\"Brick/Brick 09\"",
            "transparency": { "value": 1, "mode": "None" },
            "diffuse": { "value": [0.5, 1.0, 0.25], "texture": "brick/bricks.png" }
        });
        let material = datablock(
            id(),
            &block,
            Some(("textures/brick/bricks.png", [0.5, 0.5, 0.8])),
        );
        assert_eq!(material.name, "Brick/Brick 09");
        assert_eq!(material.colour.to_array(), [0.25, 0.5, 0.2, 1.0]);
        // Without its texture read, the diffuse alone.
        assert_eq!(
            datablock(id(), &block, None).colour.to_array(),
            [0.5, 1.0, 0.25, 1.0]
        );
        // A picture's mean in linear values: the sample's grey site plan.
        let mean = mean_colour(h3d_core::sample::SITE_PLAN_PNG).expect("a PNG");
        assert!(mean.iter().all(|c| (0.0..=1.0).contains(c)));
        assert!(mean_colour(b"not a picture").is_none());
    }

    #[test]
    fn a_textured_datablock_keeps_its_texture() {
        let block = serde_json::json!({
            "li3d_names": "\"Brick/Brick 09\"",
            "li3d_tilesize": [7.81, 8.99],
            "diffuse": { "value": [0.5, 1.0, 0.25], "texture": "brick/bricks.png" }
        });
        let material = datablock(
            id(),
            &block,
            Some(("textures/brick/Bricks.png", [0.5, 0.5, 0.8])),
        );
        // Its overall colour as before; its texture the picture, tinted by the diffuse, its tile LH3D's.
        assert_eq!(material.colour.to_array(), [0.25, 0.5, 0.2, 1.0]);
        let texture = material.texture.expect("a texture");
        assert_eq!(texture.image, "textures/brick/Bricks.png");
        assert_eq!(texture.tint.to_array(), [0.5, 1.0, 0.25, 1.0]);
        assert_eq!(texture.size, glam::DVec2::new(7.81, 8.99));
        // Without a tile size, a square metre; without its picture, no texture.
        let block = serde_json::json!({ "diffuse": { "value": [1, 1, 1], "texture": "a.png" } });
        let material = datablock(id(), &block, Some(("textures/a.png", [1.0; 3])));
        assert_eq!(material.texture.expect("a texture").size, glam::DVec2::ONE);
        assert_eq!(datablock(id(), &block, None).texture, None);
    }

    #[test]
    fn a_texture_keeps_lh3d_s_scale_and_its_cut_out() {
        // LH3D's wall tiles: a picture of one tile, a 1.524 m tile size scaled by 0.2 about the picture's middle.
        let tiles = serde_json::json!({
            "li3d_tilesize": [1.524, 1.524],
            "li3d_texscale": [0.2, 0.2],
            "user_values": { "0": [5, 0, 0, -2], "1": [0, 5, 0, -2] },
            "diffuse": { "value": [1, 1, 1], "texture": "tiles.png" }
        });
        let texture = datablock(id(), &tiles, Some(("textures/tiles.png", [1.0; 3])))
            .texture
            .expect("a texture");
        assert_eq!(texture.transform, [[5.0, 0.0, -2.0], [0.0, 5.0, -2.0]]);
        assert!(!texture.cut_out);
        // A car's picture, its clear pixels cut out; no transform, the identity.
        let car = serde_json::json!({
            "alpha_test": ["greater_equal", 0.5, false],
            "diffuse": { "value": [1, 1, 1], "texture": "car.png" }
        });
        let texture = datablock(id(), &car, Some(("textures/car.png", [1.0; 3])))
            .texture
            .expect("a texture");
        assert_eq!(
            texture.transform,
            h3d_core::model::MaterialTexture::IDENTITY
        );
        assert!(texture.cut_out);
    }

    #[test]
    fn glass_is_see_through() {
        let glass = serde_json::json!({
            "li3d_names": "\"Glass/Light_blue\"",
            "transparency": { "value": 0.3, "mode": "Transparent", "use_alpha_from_textures": false },
            "diffuse": { "value": [0.47, 0.97, 0.99], "background": [1, 1, 1, 0.3] }
        });
        let material = datablock(id(), &glass, None);
        assert!(material.colour.is_see_through());
        assert!((material.colour.a - 0.3).abs() < 1e-6);
        // A datablock whose transparency mode is none is opaque, whatever its value.
        let opaque = serde_json::json!({ "transparency": { "value": 0.3, "mode": "None" } });
        assert!(!datablock(id(), &opaque, None).colour.is_see_through());
    }

    #[test]
    fn a_slot_s_transform_turns_its_texture() {
        let block = serde_json::json!({
            "li3d_names": "\"Technical/Solar panel\"",
            "li3d_tilesize": [2.0, 1.0],
            "diffuse": { "value": [1, 1, 1], "texture": "solar.png" }
        });
        let material = datablock(id(), &block, Some(("textures/solar.png", [1.0; 3])));
        // As LH3D gives a solar panel's face: its own tile, 0.4 by 0.25 m, turned a quarter, a little shifted.
        let slot = SlotTransform::parse("0.4,0.25,0.004,-0.002,90").expect("a transform");
        let dressed = slot.dress(&material).expect("a textured material");
        let texture = dressed.texture.as_ref().expect("its texture");
        assert!((texture.size - glam::DVec2::new(0.4, 0.25)).length() < 1e-12);
        // Turned on the surface: a copy 0.4 m across and 0.25 m down now runs 0.25 m along the surface for one copy
        // down the picture. The front end divides the surface's metres by the tile, then transforms.
        let apply = |transform: [[f64; 3]; 2], metres: glam::DVec2| {
            let [u, v] = transform;
            let at = metres / texture.size;
            glam::DVec2::new(
                u[0] * at.x + u[1] * at.y + u[2],
                v[0] * at.x + v[1] * at.y + v[2],
            )
        };
        let along = apply(texture.transform, glam::DVec2::new(0.25, 0.0));
        assert!(
            (along - glam::DVec2::new(0.004, 0.998)).length() < 1e-12,
            "{along}"
        );
        // And 0.4 m up the surface, one copy across, backwards.
        let up = apply(texture.transform, glam::DVec2::new(0.0, 0.4));
        assert!(
            (up - glam::DVec2::new(-0.996, -0.002)).length() < 1e-12,
            "{up}"
        );
        // After the material's own transform (LH3D's texture scale of a fifth about the picture's middle).
        let scaled = serde_json::json!({
            "li3d_tilesize": [2.0, 1.0],
            "li3d_texscale": [0.2, 0.2],
            "user_values": { "0": [5, 0, 0, -2], "1": [0, 5, 0, -2] },
            "diffuse": { "value": [1, 1, 1], "texture": "solar.png" }
        });
        let material_scaled = datablock(id(), &scaled, Some(("textures/solar.png", [1.0; 3])));
        let composed = slot.dress(&material_scaled).expect("a textured material");
        let along = apply(
            composed.texture.as_ref().expect("its texture").transform,
            glam::DVec2::new(0.25, 0.0),
        );
        assert!(
            (along - glam::DVec2::new(5.0 * 0.004 - 2.0, 5.0 * 0.998 - 2.0)).length() < 1e-12,
            "{along}"
        );
        // The same at every import, a negative zero as zero, and none of the material's own.
        assert_eq!(slot.dress(&material).expect("again").id, dressed.id);
        let negative = SlotTransform::parse("0.4,0.25,0.004,-0.002,90.0").expect("a transform");
        assert_eq!(negative.dress(&material).expect("again").id, dressed.id);
        let zero = |text: &str| {
            SlotTransform::parse(text)
                .expect("a transform")
                .dress(&material)
                .expect("dressed")
                .id
        };
        assert_eq!(zero("0.5,0.5,-0,0,0"), zero("0.5,0.5,0,0,0"));
        assert_ne!(dressed.id, material.id);
        assert!(dressed.name.starts_with("Technical/Solar panel ("));
        // The material's own tile, unturned: nothing to dress; another size, a variant (LH3D's 1 m tile on a 2 m one).
        let own = SlotTransform::parse("2,1,0,0,0").expect("a transform");
        assert_eq!(own.dress(&material), None);
        let metre = SlotTransform::parse("1,1,0,0,0").expect("a transform");
        let texture = metre
            .dress(&material)
            .expect("dressed")
            .texture
            .expect("its texture");
        assert_eq!(texture.size, glam::DVec2::ONE);
        // No transform, a number not finite, or one of no texture: nothing to dress.
        assert_eq!(SlotTransform::parse("not,a,transform"), None);
        assert_eq!(SlotTransform::parse("1,1,0,0,NaN"), None);
        assert_eq!(SlotTransform::parse("inf,1,0,0,0"), None);
        let plain = serde_json::json!({ "diffuse": { "value": [1, 1, 1] } });
        assert_eq!(slot.dress(&datablock(id(), &plain, None)), None);
    }
}
