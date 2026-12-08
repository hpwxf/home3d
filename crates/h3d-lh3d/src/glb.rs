//! A minimal glTF 2.0 binary writer (`.glb`): one mesh, one primitive per part, positions, normals, triangle
//! indices and a plain material per part. Enough for meshes converted from LH3D (journal/D-003, D-004).
//!
//! The parts' points are in the model's frame, `z` up; glTF is `y` up, so the writer turns `(x, y, z)` into
//! `(x, z, -y)`, as Blender's exporter does, and the app turns them back at load.

use std::fmt::Write as _;

use h3d_core::model::Material;

use crate::ogre::Mesh;

/// The mesh as `.glb` bytes, every part a plain grey. Parts without a triangle are left out.
#[must_use]
pub fn write(mesh: &Mesh) -> Vec<u8> {
    write_coloured(mesh, &[])
}

/// The mesh as `.glb` bytes, each part dressed in its material from `materials` (by the part's index): its colour,
/// blended when seen through (journal/D-005, R4), and its identifier as the glTF material's name, which the core
/// reads back for its texture (R6); a plain grey named after the Ogre material without one. Parts without a triangle
/// are left out.
#[must_use]
pub fn write_coloured(mesh: &Mesh, materials: &[Option<Material>]) -> Vec<u8> {
    let mut glb = Builder::default();
    let mut primitives = Vec::new();
    let mut dresses = Vec::new();
    for (index, (part, material)) in mesh
        .parts
        .iter()
        .enumerate()
        .map(|(i, part)| (part, materials.get(i).and_then(Option::as_ref)))
        .filter(|(part, _)| part.indices.len() >= 3)
        .enumerate()
    {
        primitives.push(glb.primitive(part, index));
        let [r, g, b, a] = material.map_or([0.8, 0.8, 0.8, 1.0], |m| m.colour.to_array());
        let name = material.map_or_else(|| part.material.clone(), |m| m.id.to_string());
        let blend = if a < 1.0 {
            ",\"alphaMode\":\"BLEND\""
        } else {
            ""
        };
        dresses.push(format!(
            "{{\"name\":{},\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{r},{g},{b},{a}],\"metallicFactor\":0,\"roughnessFactor\":0.8}}{blend}}}",
            json_string(&name)
        ));
    }
    glb.pad();
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"home3d h3d-lh3d\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\
         \"nodes\":[{{\"mesh\":0}}],\"meshes\":[{{\"primitives\":[{}]}}],\"materials\":[{}],\
         \"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        primitives.join(","),
        dresses.join(","),
        glb.accessors.join(","),
        glb.views.join(","),
        glb.binary.len()
    );
    container(json.into_bytes(), &glb.binary)
}

/// The binary buffer and the JSON describing its pieces, filled part by part.
#[derive(Default)]
struct Builder {
    binary: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

/// glTF's `ARRAY_BUFFER` and `ELEMENT_ARRAY_BUFFER` targets, and its `FLOAT` and `UNSIGNED_INT` component types.
const VERTICES: u32 = 34962;
const INDICES: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;

impl Builder {
    /// Pads the buffer to 4 bytes, as every view must start aligned.
    fn pad(&mut self) {
        while !self.binary.len().is_multiple_of(4) {
            self.binary.push(0);
        }
    }

    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        self.pad();
        self.views.push(format!(
            "{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{},\"target\":{target}}}",
            self.binary.len(),
            bytes.len()
        ));
        self.binary.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn accessor(&mut self, json: String) -> usize {
        self.accessors.push(json);
        self.accessors.len() - 1
    }

    fn vectors(&mut self, vectors: &[[f32; 3]], bounds: bool) -> usize {
        let bytes: Vec<u8> = vectors
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let view = self.view(&bytes, VERTICES);
        let mut json = format!(
            "{{\"bufferView\":{view},\"componentType\":{FLOAT},\"count\":{},\"type\":\"VEC3\"",
            vectors.len()
        );
        if bounds {
            let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for v in vectors {
                for axis in 0..3 {
                    min[axis] = min[axis].min(v[axis]);
                    max[axis] = max[axis].max(v[axis]);
                }
            }
            let _ = write!(
                json,
                ",\"min\":[{},{},{}],\"max\":[{},{},{}]",
                min[0], min[1], min[2], max[0], max[1], max[2]
            );
        }
        json.push('}');
        self.accessor(json)
    }

    /// One part as a primitive: its accessors and views added, its JSON returned.
    fn primitive(&mut self, part: &crate::ogre::Part, material: usize) -> String {
        let to_gltf = |p: &[f32; 3]| [p[0], p[2], -p[1]];
        let positions: Vec<[f32; 3]> = part.positions.iter().map(to_gltf).collect();
        let position = self.vectors(&positions, true);
        let normal = part.normals.as_ref().map(|normals| {
            let normals: Vec<[f32; 3]> = normals.iter().map(to_gltf).collect();
            self.vectors(&normals, false)
        });
        let bytes: Vec<u8> = part.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, INDICES);
        let indices = self.accessor(format!(
            "{{\"bufferView\":{view},\"componentType\":{UNSIGNED_INT},\"count\":{},\"type\":\"SCALAR\"}}",
            part.indices.len()
        ));
        let mut attributes = format!("\"POSITION\":{position}");
        if let Some(normal) = normal {
            let _ = write!(attributes, ",\"NORMAL\":{normal}");
        }
        if let Some(uvs) = &part.uvs {
            let bytes: Vec<u8> = uvs.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            let view = self.view(&bytes, VERTICES);
            let uv = self.accessor(format!(
                "{{\"bufferView\":{view},\"componentType\":{FLOAT},\"count\":{},\"type\":\"VEC2\"}}",
                uvs.len()
            ));
            let _ = write!(attributes, ",\"TEXCOORD_0\":{uv}");
        }
        let attributes = format!("{{{attributes}}}");
        format!("{{\"attributes\":{attributes},\"indices\":{indices},\"material\":{material}}}")
    }
}

/// The `.glb` container: a 12-byte header, the JSON chunk padded with spaces, the binary chunk.
fn container(mut json: Vec<u8>, binary: &[u8]) -> Vec<u8> {
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + binary.len();
    let length = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(length(total));
    out.extend(length(json.len()));
    out.extend(b"JSON");
    out.extend(&json);
    out.extend(length(binary.len()));
    out.extend(b"BIN\0");
    out.extend(binary);
    out
}

/// A JSON string literal.
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::write;
    use crate::ogre::{Mesh, Part};

    #[test]
    fn a_glb_has_its_chunks_and_valid_json() {
        let mesh = Mesh {
            parts: vec![Part {
                material: "plain \"quoted\"".to_owned(),
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 2.0]],
                normals: None,
                uvs: None,
                indices: vec![0, 1, 2],
            }],
        };
        let glb = write(&mesh);
        assert_eq!(&glb[0..4], b"glTF");
        let total = u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize;
        assert_eq!(total, glb.len());
        let json_length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        assert_eq!(&glb[16..20], b"JSON");
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + json_length]).unwrap();
        let accessor = &json["accessors"][0];
        assert_eq!(accessor["count"], 3);
        // z up becomes y up: the point at z = 2 has y = 2 in glTF.
        assert_eq!(accessor["max"][1], 2.0);
        assert_eq!(json["materials"][0]["name"], "plain \"quoted\"");
        assert_eq!(glb.len() % 4, 0);
    }
}
