//! LH3D's materials (journal/D-005, R4): the HLMS datablocks of `Materials/scripts/*.mat_json`, each a GUID and a
//! physically based description, read into the model's materials: a name, and a colour, the datablock's diffuse
//! times its texture's mean colour, its opacity below 1 for glass.

use std::collections::BTreeMap;

use h3d_core::Id;
use h3d_core::model::{Colour, Material};

use crate::Lh3dFile;

/// Where LH3D keeps a project's materials and their textures.
const SCRIPTS: &str = "Materials/scripts/";
const TEXTURES: &str = "Materials/textures/";

/// A texture's mean colour from about this many of its pixels, on a grid over it: enough for a mean. The picture
/// is decoded whole all the same.
const SAMPLES: u32 = 65_536;

/// Every datablock of the file's material scripts, as materials, sorted by identifier; and what could not be read,
/// for the report.
pub(crate) fn read(file: &Lh3dFile) -> (Vec<Material>, Vec<String>) {
    let textures: BTreeMap<String, &str> = file
        .paths()
        .filter(|path| path.starts_with(TEXTURES))
        .map(|path| (path[TEXTURES.len()..].to_lowercase(), path))
        .collect();
    let mut materials = BTreeMap::new();
    let mut notes = Vec::new();
    let mut means = BTreeMap::new();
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
            let mean = texture.and_then(|texture| {
                let Some(found) = textures.get(&texture) else {
                    notes.push(format!(
                        "material {id}: its texture {texture} is not in the file; its diffuse alone"
                    ));
                    return None;
                };
                let mean = *means
                    .entry(*found)
                    .or_insert_with(|| file.file(found).and_then(mean_colour));
                if mean.is_none() {
                    notes.push(format!(
                        "material {id}: its texture {found} does not decode; its diffuse alone"
                    ));
                }
                mean
            });
            materials.insert(id, datablock(id, block, mean));
        }
    }
    (materials.into_values().collect(), notes)
}

/// A datablock as a material: its colour the diffuse value times `mean` (its texture's mean colour, linear), and its
/// opacity the transparency's value when the datablock is see-through.
pub(crate) fn datablock(id: Id, block: &serde_json::Value, mean: Option<[f32; 3]>) -> Material {
    let channel = |pointer: &str, default: f64| {
        block
            .pointer(pointer)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(default)
    };
    let mean = mean.unwrap_or([1.0; 3]);
    let rgb: [f32; 3] = std::array::from_fn(|i| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a colour channel, within f32"
        )]
        let diffuse = channel(&format!("/diffuse/value/{i}"), 1.0) as f32;
        (diffuse * mean[i]).clamp(0.0, 1.0)
    });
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
    Material {
        id,
        name,
        colour: Colour::linear([rgb[0], rgb[1], rgb[2], alpha]),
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

#[cfg(test)]
mod tests {
    use super::{datablock, mean_colour};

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
        let material = datablock(id(), &block, Some([0.5, 0.5, 0.8]));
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
}
