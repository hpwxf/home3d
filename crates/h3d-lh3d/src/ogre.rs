//! Ogre's binary meshes, `[MeshSerializer_v1.8]`, as LH3D stores them (gzip-compressed, `docs/lh3d-format.md`).
//!
//! A file is a header string, then chunks: a `u16` identifier and a `u32` length counting the 6-byte header, nested
//! (a mesh holds submeshes, a submesh its geometry, a geometry its vertex declaration and buffers). Only what a
//! static mesh needs is read: triangles, positions and normals. Little-endian throughout.

use std::io::Read as _;

const HEADER: u16 = 0x1000;
const MESH: u16 = 0x3000;
const SUBMESH: u16 = 0x4000;
const SUBMESH_OPERATION: u16 = 0x4010;
const GEOMETRY: u16 = 0x5000;
const VERTEX_DECLARATION: u16 = 0x5100;
const VERTEX_ELEMENT: u16 = 0x5110;
const VERTEX_BUFFER: u16 = 0x5200;
const VERTEX_BUFFER_DATA: u16 = 0x5210;

/// Vertex semantics and types this reader uses (Ogre's `VertexElementSemantic` and `VertexElementType`).
const SEMANTIC_POSITION: u16 = 1;
const SEMANTIC_NORMAL: u16 = 4;
const SEMANTIC_TEXTURE_COORDINATES: u16 = 7;
const TYPE_FLOAT2: u16 = 1;
const TYPE_FLOAT3: u16 = 2;
/// Ogre's `OT_TRIANGLE_LIST`, the default operation when a submesh states none.
const OPERATION_TRIANGLE_LIST: u16 = 4;

/// A static mesh: one part per material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// The submeshes.
    pub parts: Vec<Part>,
}

/// A submesh: triangles of one material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Part {
    /// The material's name (a GUID in LH3D's files).
    pub material: String,
    /// Vertex positions, in the mesh's frame (`z` up in LH3D's meshes).
    pub positions: Vec<[f32; 3]>,
    /// Vertex normals, when the mesh has them.
    pub normals: Option<Vec<[f32; 3]>>,
    /// Texture coordinates (the first set), when the mesh has them: `u` across the picture, `v` down it.
    pub uvs: Option<Vec<[f32; 2]>>,
    /// Three indices per triangle.
    pub indices: Vec<u32>,
}

/// Why a mesh cannot be read. The cause, when there is one, is the error's `source()`.
#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    /// The gzip stream around the mesh is broken.
    #[error("not a readable Ogre mesh: bad gzip")]
    Gzip(#[source] std::io::Error),
    /// The mesh itself is not as Ogre's 1.8 serializer writes it.
    #[error("not a readable Ogre mesh: {0}")]
    Format(String),
}

fn error(what: impl Into<String>) -> MeshError {
    MeshError::Format(what.into())
}

/// Reads a mesh, gzip-compressed or not.
///
/// # Errors
/// Not gzip nor an Ogre mesh, a version other than 1.8, a truncated chunk, or a vertex layout without positions.
pub fn read(bytes: &[u8]) -> Result<Mesh, MeshError> {
    let raw;
    let data = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .read_to_end(&mut out)
            .map_err(MeshError::Gzip)?;
        raw = out;
        raw.as_slice()
    } else {
        bytes
    };
    let mut reader = Reader { data, at: 0 };
    if reader.u16()? != HEADER {
        return Err(error("no header"));
    }
    let version = reader.line()?;
    if version != "[MeshSerializer_v1.8]" {
        return Err(error(format!("version {version}")));
    }
    let mut mesh = Mesh::default();
    while reader.at < data.len() {
        let (id, end) = reader.chunk()?;
        if id == MESH {
            let _skeletal = reader.u8()?;
            while reader.at < end {
                let (id, sub_end) = reader.chunk()?;
                if id == SUBMESH
                    && let Some(part) = submesh(&mut reader, sub_end)?
                {
                    mesh.parts.push(part);
                }
                reader.at = sub_end;
            }
        }
        reader.at = end;
    }
    Ok(mesh)
}

/// A submesh, or `None` when it is not a triangle list or shares the mesh's geometry (not met in LH3D's files).
fn submesh(reader: &mut Reader<'_>, end: usize) -> Result<Option<Part>, MeshError> {
    let material = reader.line()?;
    let shared = reader.u8()? != 0;
    let count = reader.u32()? as usize;
    let wide = reader.u8()? != 0;
    let mut indices = Vec::with_capacity(count);
    for _ in 0..count {
        indices.push(if wide {
            reader.u32()?
        } else {
            u32::from(reader.u16()?)
        });
    }
    let mut operation = OPERATION_TRIANGLE_LIST;
    let mut geometry = None;
    while reader.at < end {
        let (id, chunk_end) = reader.chunk()?;
        match id {
            GEOMETRY => geometry = Some(read_geometry(reader, chunk_end)?),
            SUBMESH_OPERATION => operation = reader.u16()?,
            _ => {}
        }
        reader.at = chunk_end;
    }
    if shared || operation != OPERATION_TRIANGLE_LIST {
        return Ok(None);
    }
    let Some(Geometry {
        positions,
        normals,
        uvs,
    }) = geometry
    else {
        return Err(error(format!("submesh {material} has no geometry")));
    };
    if let Some(bad) = indices.iter().find(|&&i| i as usize >= positions.len()) {
        return Err(error(format!(
            "index {bad} past {} vertices",
            positions.len()
        )));
    }
    Ok(Some(Part {
        material,
        positions,
        normals,
        uvs,
        indices,
    }))
}

/// A submesh's vertices: what this reader uses of them.
struct Geometry {
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    uvs: Option<Vec<[f32; 2]>>,
}

/// A geometry chunk: its vertex count, declaration (where each attribute sits) and buffers.
fn read_geometry(reader: &mut Reader<'_>, end: usize) -> Result<Geometry, MeshError> {
    let count = reader.u32()? as usize;
    // (source buffer, semantic, type, offset)
    let mut elements: Vec<(u16, u16, u16, u16)> = Vec::new();
    let mut buffers: Vec<(u16, usize, &[u8])> = Vec::new();
    while reader.at < end {
        let (id, chunk_end) = reader.chunk()?;
        match id {
            VERTEX_DECLARATION => {
                while reader.at < chunk_end {
                    let (id, element_end) = reader.chunk()?;
                    if id == VERTEX_ELEMENT {
                        let (source, kind, semantic, offset, set) = (
                            reader.u16()?,
                            reader.u16()?,
                            reader.u16()?,
                            reader.u16()?,
                            reader.u16()?,
                        );
                        // The first set of each attribute, texture coordinates coming in several.
                        if set == 0 {
                            elements.push((source, semantic, kind, offset));
                        }
                    }
                    reader.at = element_end;
                }
            }
            VERTEX_BUFFER => {
                let (bind, size) = (reader.u16()?, reader.u16()? as usize);
                let (id, data_end) = reader.chunk()?;
                if id == VERTEX_BUFFER_DATA {
                    buffers.push((bind, size, reader.bytes(data_end - reader.at)?));
                }
            }
            _ => {}
        }
        reader.at = chunk_end;
    }
    let attribute = |semantic: u16, floats: usize| -> Result<Option<Vec<[f32; 3]>>, MeshError> {
        let Some(&(source, _, kind, offset)) = elements.iter().find(|e| e.1 == semantic) else {
            return Ok(None);
        };
        let expected = if floats == 2 {
            TYPE_FLOAT2
        } else {
            TYPE_FLOAT3
        };
        if kind != expected {
            return Err(error(format!("semantic {semantic} of type {kind}")));
        }
        let (_, stride, data) = buffers
            .iter()
            .find(|b| b.0 == source)
            .ok_or_else(|| error(format!("no buffer {source}")))?;
        // The last vertex's attribute must end within the buffer, and every attribute within its vertex.
        let size = 4 * floats;
        if offset as usize + size > *stride || stride * count > data.len() {
            return Err(error("vertex buffer too short"));
        }
        Ok(Some(
            (0..count)
                .map(|v| {
                    let at = v * stride + offset as usize;
                    let f = |i: usize| {
                        f32::from_le_bytes(
                            data[at + 4 * i..at + 4 * i + 4]
                                .try_into()
                                .unwrap_or_default(),
                        )
                    };
                    [f(0), f(1), if floats == 3 { f(2) } else { 0.0 }]
                })
                .collect(),
        ))
    };
    let positions = attribute(SEMANTIC_POSITION, 3)?.ok_or_else(|| error("no positions"))?;
    // Texture coordinates of another type (packed halves, seen in no LH3D file so far) are left out, not refused.
    let uvs = attribute(SEMANTIC_TEXTURE_COORDINATES, 2)
        .ok()
        .flatten()
        .map(|uvs| uvs.into_iter().map(|[u, v, _]| [u, v]).collect());
    Ok(Geometry {
        positions,
        normals: attribute(SEMANTIC_NORMAL, 3)?,
        uvs,
    })
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Result<&'a [u8], MeshError> {
        let slice = self
            .data
            .get(self.at..self.at + count)
            .ok_or_else(|| error("truncated"))?;
        self.at += count;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, MeshError> {
        Ok(self.bytes(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, MeshError> {
        Ok(u16::from_le_bytes(
            self.bytes(2)?.try_into().unwrap_or_default(),
        ))
    }

    fn u32(&mut self) -> Result<u32, MeshError> {
        Ok(u32::from_le_bytes(
            self.bytes(4)?.try_into().unwrap_or_default(),
        ))
    }

    /// A string ended by a newline, which is consumed.
    fn line(&mut self) -> Result<String, MeshError> {
        let rest = &self.data[self.at.min(self.data.len())..];
        let end = rest
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| error("unterminated string"))?;
        let text = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.at += end + 1;
        Ok(text)
    }

    /// A chunk's identifier and where it ends; the length counts the 6-byte header.
    fn chunk(&mut self) -> Result<(u16, usize), MeshError> {
        let start = self.at;
        let id = self.u16()?;
        let length = self.u32()? as usize;
        let end = start + length;
        if length < 6 || end > self.data.len() {
            return Err(error(format!(
                "chunk {id:#x} of length {length} at {start}"
            )));
        }
        Ok((id, end))
    }
}

/// Writes a mesh in the same format, for tests: the inverse of [`read`] for what it reads.
#[cfg(test)]
pub(crate) fn write_for_tests(mesh: &Mesh) -> Vec<u8> {
    fn chunk(id: u16, body: &[u8]) -> Vec<u8> {
        let mut out = id.to_le_bytes().to_vec();
        out.extend(u32::try_from(body.len() + 6).unwrap().to_le_bytes());
        out.extend(body);
        out
    }
    let mut mesh_body = vec![0u8];
    for part in &mesh.parts {
        let mut sub = format!("{}\n", part.material).into_bytes();
        sub.push(0);
        sub.extend(u32::try_from(part.indices.len()).unwrap().to_le_bytes());
        sub.push(0);
        for &i in &part.indices {
            sub.extend(u16::try_from(i).unwrap().to_le_bytes());
        }
        let mut declaration = Vec::new();
        let mut elements = vec![
            (SEMANTIC_POSITION, TYPE_FLOAT3, 0u16),
            (SEMANTIC_NORMAL, TYPE_FLOAT3, 12),
        ];
        if part.uvs.is_some() {
            elements.push((SEMANTIC_TEXTURE_COORDINATES, TYPE_FLOAT2, 24));
        }
        for (semantic, kind, offset) in elements {
            let element: Vec<u8> = [0, kind, semantic, offset, 0]
                .iter()
                .flat_map(|v: &u16| v.to_le_bytes())
                .collect();
            declaration.extend(chunk(VERTEX_ELEMENT, &element));
        }
        let mut data = Vec::new();
        let normals = part.normals.clone().unwrap_or_default();
        for (v, p) in part.positions.iter().enumerate() {
            let n = normals.get(v).copied().unwrap_or([0.0, 0.0, 1.0]);
            for value in p.iter().chain(&n) {
                data.extend(value.to_le_bytes());
            }
            if let Some(uvs) = &part.uvs {
                for value in uvs[v] {
                    data.extend(value.to_le_bytes());
                }
            }
        }
        let stride: u8 = if part.uvs.is_some() { 32 } else { 24 };
        let mut buffer = vec![0, 0, stride, 0];
        buffer.extend(chunk(VERTEX_BUFFER_DATA, &data));
        let mut geometry = u32::try_from(part.positions.len())
            .unwrap()
            .to_le_bytes()
            .to_vec();
        geometry.extend(chunk(VERTEX_DECLARATION, &declaration));
        geometry.extend(chunk(VERTEX_BUFFER, &buffer));
        sub.extend(chunk(GEOMETRY, &geometry));
        sub.extend(chunk(
            SUBMESH_OPERATION,
            &OPERATION_TRIANGLE_LIST.to_le_bytes(),
        ));
        mesh_body.extend(chunk(SUBMESH, &sub));
    }
    let mut out = HEADER.to_le_bytes().to_vec();
    out.extend(b"[MeshSerializer_v1.8]\n");
    out.extend(chunk(MESH, &mesh_body));
    out
}

#[cfg(test)]
mod tests {
    use super::{Mesh, Part, read, write_for_tests};

    fn triangle() -> Mesh {
        Mesh {
            parts: vec![Part {
                material: "{c0ffee00-0000-0000-0000-000000000000}".to_owned(),
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.5]],
                normals: Some(vec![[0.0, 0.0, 1.0]; 3]),
                uvs: None,
                indices: vec![0, 1, 2],
            }],
        }
    }

    #[test]
    fn a_written_mesh_reads_back() {
        assert_eq!(read(&write_for_tests(&triangle())).unwrap(), triangle());
    }

    #[test]
    fn texture_coordinates_read_back() {
        let mut mesh = triangle();
        mesh.parts[0].uvs = Some(vec![[0.0, 0.0], [2.5, 0.0], [0.0, -1.0]]);
        assert_eq!(read(&write_for_tests(&mesh)).unwrap(), mesh);
    }

    #[test]
    fn an_attribute_past_its_vertex_is_refused() {
        // Texture coordinates declared at the vertex's last bytes, running past its stride.
        let mut mesh = triangle();
        mesh.parts[0].uvs = Some(vec![[0.0; 2]; 3]);
        let mut bytes = write_for_tests(&mesh);
        // The texture coordinates' element: offset 24 moved to 28, its two floats then past the 32-byte stride.
        let element = [
            0_u16,
            super::TYPE_FLOAT2,
            super::SEMANTIC_TEXTURE_COORDINATES,
            24,
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<u8>>();
        let at = bytes
            .windows(element.len())
            .position(|w| w == element.as_slice())
            .expect("the element is written");
        bytes[at + 6..at + 8].copy_from_slice(&28_u16.to_le_bytes());
        // Read, but without the coordinates, rather than past the buffer.
        assert_eq!(read(&bytes).unwrap().parts[0].uvs, None);
    }

    #[test]
    fn gzip_is_handled() {
        use std::io::Write as _;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&write_for_tests(&triangle())).unwrap();
        assert_eq!(read(&gz.finish().unwrap()).unwrap(), triangle());
    }

    #[test]
    fn what_is_not_a_mesh_says_so() {
        assert!(read(b"not an Ogre mesh").is_err());
        let broken_gzip = [0x1f, 0x8b, 0x08, 0x00, 0xff];
        let error = read(&broken_gzip).unwrap_err();
        assert!(matches!(error, super::MeshError::Gzip(_)));
        assert!(std::error::Error::source(&error).is_some());
        assert!(crate::with_causes(&error).starts_with("not a readable Ogre mesh: bad gzip: "));
        let mut truncated = write_for_tests(&triangle());
        truncated.truncate(truncated.len() - 10);
        assert!(read(&truncated).is_err());
    }
}
