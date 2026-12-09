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

/// A box of a [`boxes_glb`]: its node's name, its lower and upper corners in our frame, its colour.
pub(crate) type NamedBox<'a> = (&'a str, [f64; 3], [f64; 3], [f32; 4]);

/// A `.glb` whose scene holds one box per node, each `(name, lower corner, upper corner, colour)` in our frame
/// (`z` up), its scene carrying `extras`: a kit as Blender exports one (journal/D-new-asset-library), each node's name
/// its role.
pub(crate) fn boxes_glb(extras: &str, boxes: &[NamedBox<'_>]) -> Vec<u8> {
    // glTF's (x, y, z) is ours (x, -z, y): the unit cube's [0, 1]³ scaled and moved onto each box.
    let nodes: Vec<String> = boxes
        .iter()
        .enumerate()
        .map(|(i, (name, low, high, _))| {
            format!(
                r#"{{"name":"{name}","mesh":{i},"translation":[{},{},{}],"scale":[{},{},{}]}}"#,
                low[0],
                low[2],
                -high[1],
                high[0] - low[0],
                high[2] - low[2],
                high[1] - low[1]
            )
        })
        .collect();
    let meshes: Vec<String> = (0..boxes.len())
        .map(|i| {
            format!(
                r#"{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":{i}}}]}}"#
            )
        })
        .collect();
    let materials: Vec<String> = boxes
        .iter()
        .map(|(_, _, _, c)| {
            format!(
                r#"{{"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}]}}}}"#,
                c[0], c[1], c[2], c[3]
            )
        })
        .collect();
    let roots: Vec<String> = (0..boxes.len()).map(|i| i.to_string()).collect();
    glb_json(
        extras,
        &roots.join(","),
        &format!("[{}]", nodes.join(",")),
        &format!("[{}]", meshes.join(",")),
        &format!(r#""materials":[{}],"#, materials.join(",")),
    )
}

/// [`glb`], its scene given `extras` when not empty.
fn glb_described(extras: &str, nodes: &str, primitive: &str, materials: &str) -> Vec<u8> {
    let separator = if primitive.is_empty() { "" } else { "," };
    glb_json(
        extras,
        "0",
        nodes,
        &format!(
            r#"[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1{separator}{primitive}}}]}}]"#
        ),
        materials,
    )
}

/// A `.glb` of the unit cube's triangles shared by `meshes`, under `nodes`, its scene's roots `roots`, given
/// `extras` when not empty and the file `materials`.
fn glb_json(extras: &str, roots: &str, nodes: &str, meshes: &str, materials: &str) -> Vec<u8> {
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
    let extras = if extras.is_empty() {
        String::new()
    } else {
        format!(r#","extras":{extras}"#)
    };
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[{roots}]{extras}}}],"nodes":{nodes},
        "meshes":{meshes},
        {materials}
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},
        {{"bufferView":1,"componentType":5125,"count":36,"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},
        {{"buffer":0,"byteOffset":{positions},"byteLength":144}}],"buffers":[{{"byteLength":{}}}]}}"#,
        binary.len()
    );
    container(json.into_bytes(), &binary)
}

/// A `.glb` of a unit cube in glTF's frame with texture coordinates, its material dressed in `picture`, the bytes of
/// an image the file embeds: a detailed export, its baked picture inside (journal/D-new-asset-library, R1).
pub(crate) fn textured_glb(picture: &[u8]) -> Vec<u8> {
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
    let indices: [u32; 36] = [
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5,
        0, 4, 7, 0, 7, 3,
    ];
    let mut binary: Vec<u8> = corners
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let uvs_at = binary.len();
    binary.extend(
        corners
            .iter()
            .flat_map(|c| [c[0], c[2]])
            .flat_map(f32::to_le_bytes),
    );
    let indices_at = binary.len();
    binary.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let picture_at = binary.len();
    binary.extend(picture);
    while !binary.len().is_multiple_of(4) {
        binary.push(0);
    }
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}},"indices":2,"material":0}}]}}],
        "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
        "textures":[{{"source":0}}],"images":[{{"bufferView":3,"mimeType":"image/png"}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},
        {{"bufferView":1,"componentType":5126,"count":8,"type":"VEC2"}},
        {{"bufferView":2,"componentType":5125,"count":36,"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{uvs_at}}},
        {{"buffer":0,"byteOffset":{uvs_at},"byteLength":{}}},
        {{"buffer":0,"byteOffset":{indices_at},"byteLength":144}},
        {{"buffer":0,"byteOffset":{picture_at},"byteLength":{}}}],"buffers":[{{"byteLength":{}}}]}}"#,
        indices_at - uvs_at,
        picture.len(),
        binary.len()
    );
    container(json.into_bytes(), &binary)
}

/// A `.glb` of `json` and `binary`, the JSON padded to four bytes.
fn container(mut json: Vec<u8>, binary: &[u8]) -> Vec<u8> {
    while !json.len().is_multiple_of(4) {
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
    glb.extend(binary);
    glb
}
