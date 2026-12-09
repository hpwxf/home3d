//! What the core's unit tests share: `.glb` files written by hand, as Blender or the importer writes them.

/// A `.glb` of a unit cube from the origin, in glTF's frame (`y` up), coloured `colour`: as Blender or the
/// importer writes one, by hand.
pub(crate) fn cube_glb(colour: [f32; 4]) -> Vec<u8> {
    let material = format!(
        r#""materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}]}}}}],"#,
        colour[0], colour[1], colour[2], colour[3]
    );
    glb(r#"[{"mesh":0}]"#, r#""material":0"#, &material)
}

/// A `.glb` of a unit cube's triangles, without normals, under `nodes` (the first node's mesh is the cube), its
/// primitive given `primitive` (a material, a mode) and the file `materials`.
pub(crate) fn glb(nodes: &str, primitive: &str, materials: &str) -> Vec<u8> {
    glb_described("", nodes, primitive, materials)
}

/// A `.glb` of a unit cube whose scene carries `extras`, a JSON value (none when empty): an export describing itself
/// (journal/D-new-asset-library).
pub(crate) fn described_glb(extras: &str) -> Vec<u8> {
    glb_described(extras, r#"[{"mesh":0}]"#, "", "")
}

/// [`glb`], its scene given `extras` when not empty.
fn glb_described(extras: &str, nodes: &str, primitive: &str, materials: &str) -> Vec<u8> {
    let corners: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ];
    // Counter-clockwise from outside.
    let indices: [u32; 36] = [
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5,
        0, 4, 7, 0, 7, 3,
    ];
    let mut binary: Vec<u8> = corners
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let positions = binary.len();
    binary.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let separator = if primitive.is_empty() { "" } else { "," };
    let extras = if extras.is_empty() {
        String::new()
    } else {
        format!(r#","extras":{extras}"#)
    };
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]{extras}}}],"nodes":{nodes},
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1{separator}{primitive}}}]}}],
        {materials}
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},
        {{"bufferView":1,"componentType":5125,"count":36,"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},
        {{"buffer":0,"byteOffset":{positions},"byteLength":144}}],"buffers":[{{"byteLength":{}}}]}}"#,
        binary.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + binary.len();
    let mut glb = Vec::new();
    glb.extend(b"glTF");
    glb.extend(2_u32.to_le_bytes());
    glb.extend(u32::try_from(total).expect("a small file").to_le_bytes());
    glb.extend(
        u32::try_from(json.len())
            .expect("a small file")
            .to_le_bytes(),
    );
    glb.extend(b"JSON");
    glb.extend(&json);
    glb.extend(
        u32::try_from(binary.len())
            .expect("a small file")
            .to_le_bytes(),
    );
    glb.extend(b"BIN\0");
    glb.extend(&binary);
    glb
}
