"""Shared helpers for the asset build scripts (journal/D-004).

A build script runs inside Blender, headless:

    blender --background --factory-startup --python-exit-code 1 \
        --python assets/src/<category>/<name>/build.py -- \
        --output assets/<category>/<name>.glb --picture assets/<category>/<name>.png [options]

Conventions (journal/D-004, D-011): metres, the model's z up (the glTF exporter turns it into glTF's
y up); an object stands by its bounds' bottom centre, its origin ignored; a kit's origin on the floor at the
opening's middle, the kit in the x-z plane; materials named for their role so that the app can override them. An
export describes itself (`describe`), and has a picture rendered beside it (`finish`).
"""

import argparse
import sys

import bpy
from mathutils import Matrix, Vector

PICTURE_SIDE = 256  # pixels

# The level of detail the command line asks for (journal/D-011, R1): `low`, committed, the web's;
# `high`, built locally for the native app.
DETAIL = "low"


def high():
    """Whether the asset is built at the high level of detail: rounder edges, more segments, smooth shading."""
    return DETAIL == "high"


def arguments(description, add_options=None):
    """Parses the arguments after Blender's `--`; `add_options` adds the script's own to the parser."""
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--output", required=True, help="the .glb file to write")
    parser.add_argument("--picture", help="the .png picture to render, textured at the high level")
    parser.add_argument("--detail", choices=("low", "high"), default="low", help="the level of detail")
    if add_options is not None:
        add_options(parser)
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    args = parser.parse_args(argv)
    global DETAIL
    DETAIL = args.detail
    return args


def empty_scene():
    """Removes every object, mesh and material of the startup scene."""
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    for mesh in list(bpy.data.meshes):
        bpy.data.meshes.remove(mesh)
    for material in list(bpy.data.materials):
        bpy.data.materials.remove(material)


def material(name, colour, roughness=0.6, metallic=0.0, alpha=1.0):
    """A Principled BSDF material, named for its role (`frame`, `leaf`, `handle`…); seen through below an `alpha` of
    1, as glass is."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    if alpha < 1.0:
        shader.inputs["Alpha"].default_value = alpha
        mat.surface_render_method = "BLENDED"
    # What the picture's Workbench render shows: a metal less so, Workbench drawing a full one nearly black.
    mat.diffuse_color = (*colour, alpha)
    mat.roughness = roughness
    mat.metallic = metallic * 0.3
    return mat


def box(name, size, centre, mat):
    """A box `size` (x, y, z) metres around `centre`, with its scale applied so the mesh holds the real size."""
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=centre)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.name = name
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    if high():
        # Edges rounded a little, as nothing made is sharp.
        bevel(obj, min(0.008, 0.2 * min(size)))
    return obj


def export_glb(path):
    """Writes the whole scene as glTF binary, modifiers applied, y up as glTF requires."""
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_materials="EXPORT",
        export_cameras=False,
        export_lights=False,
        export_extras=True,
        # Texture coordinates only where a picture dresses the mesh, the high level's: the low level has none to
        # read, and a bevel's vary in their last bits from one run to the next.
        export_texcoords=high(),
        use_selection=False,
    )


def describe(label, kind="object", placement="floor", height=0.0, symbol="box", aliases=(), frame=0.0, profile=0.0):
    """What the export says of itself, under `home3d` in its glTF scene's extras (journal/D-011).

    kind: object, kit or tree; placement: floor, wall (`height` of its bottom above the floor, metres), ceiling or
    site; symbol: box or round, how the plan draws it; aliases: its former names; for a kit, frame and profile: the
    widths its frame and its sashes keep when the core stretches it (metres).
    """
    bpy.context.scene["home3d"] = {
        "kind": kind,
        "label": label,
        "placement": placement,
        "height": float(height),
        "symbol": symbol,
        "aliases": ",".join(aliases),
        "frame": float(frame),
        "profile": float(profile),
    }


def render_picture(path):
    """Renders the scene seen from the front (-y), the right and above, framed on its meshes, into a square PNG with
    a transparent background, for the catalogue."""
    scene = bpy.context.scene
    corners = [
        obj.matrix_world @ Vector(corner)
        for obj in scene.objects
        if obj.type == "MESH"
        for corner in obj.bound_box
    ]
    if not corners:
        raise ValueError("the scene holds no mesh to picture")
    low = Vector((min(c.x for c in corners), min(c.y for c in corners), min(c.z for c in corners)))
    top = Vector((max(c.x for c in corners), max(c.y for c in corners), max(c.z for c in corners)))
    centre = (low + top) / 2
    radius = max((top - low).length / 2, 0.01)

    lens = bpy.data.cameras.new("picture")
    lens.type = "ORTHO"
    lens.ortho_scale = radius * 2.1
    lens.clip_start = radius * 0.1
    lens.clip_end = radius * 20
    camera = bpy.data.objects.new("picture", lens)
    scene.collection.objects.link(camera)
    camera.location = centre + Vector((0.8, -1.6, 0.9)).normalized() * radius * 6
    camera.rotation_euler = (centre - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera

    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    # The detailed level's baked pictures shown; the low level's plain colours.
    scene.display.shading.color_type = "TEXTURE" if high() else "MATERIAL"
    scene.display.shading.show_shadows = False
    scene.view_settings.view_transform = "Standard"  # colours as given, not AgX's tone curve
    scene.render.film_transparent = True
    scene.render.resolution_x = PICTURE_SIDE
    scene.render.resolution_y = PICTURE_SIDE
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    # No metadata in the file (a date, a render time, the frame): the same scene renders the same bytes, and a picture
    # changes only when what it shows does.
    for flag in dir(scene.render):
        if flag.startswith("use_stamp") and isinstance(getattr(scene.render, flag), bool):
            setattr(scene.render, flag, False)
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)

    bpy.data.objects.remove(camera, do_unlink=True)
    bpy.data.cameras.remove(lens)


def finish(args):
    """Exports the scene where `args.output` says, then renders its picture where `args.picture` says, if anywhere; at
    the high level, its patterned materials baked into pictures (`h3d_bake`, a kit left as it is) and its faces
    shaded smooth where they meet at less than 35 degrees."""
    if high():
        if bpy.context.scene.get("home3d", {}).get("kind") != "kit":
            import h3d_bake

            h3d_bake.bake_textures()
        bpy.ops.object.select_all(action="SELECT")
        meshes = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
        if meshes:
            bpy.context.view_layer.objects.active = meshes[0]
            bpy.ops.object.shade_smooth_by_angle(angle=0.61)
    export_glb(args.output)
    if args.picture:
        render_picture(args.picture)


def cylinder(name, radius, height, base, mat, vertices=24, axis="z"):
    """A cylinder of `radius` and `height` metres, its base's centre at `base`, along `axis`: `z`, standing on its
    base; `y`, its base at its back (+y), reaching towards the front's -y. Its rotation applied."""
    if axis not in ("y", "z"):
        raise ValueError(f"a cylinder along {axis}: only y or z")
    bpy.ops.mesh.primitive_cylinder_add(vertices=vertices * (3 if high() else 1), radius=radius, depth=height)
    obj = bpy.context.active_object
    obj.name = name
    obj.data.name = name
    if axis == "y":
        obj.rotation_euler = (1.5707963267948966, 0.0, 0.0)
        obj.location = (base[0], base[1] - height / 2, base[2])
    else:
        obj.location = (base[0], base[1], base[2] + height / 2)
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    return obj


def bevel(obj, width, segments=2):
    """Rounds `obj`'s edges by `width` metres: a bevel modifier, applied at export."""
    modifier = obj.modifiers.get("bevel") or obj.modifiers.new("bevel", "BEVEL")
    modifier.width = width
    modifier.segments = segments * (3 if high() else 1)
    modifier.limit_method = "ANGLE"
    return obj


def scene_bounds():
    """The lower and upper corners of the scene's meshes, in the world."""
    # Bounds read as the meshes are now, their vertices moved by hand included.
    bpy.context.view_layer.update()
    corners = [
        obj.matrix_world @ Vector(corner)
        for obj in bpy.context.scene.objects
        if obj.type == "MESH"
        for corner in obj.bound_box
    ]
    low = Vector((min(c.x for c in corners), min(c.y for c in corners), min(c.z for c in corners)))
    high_ = Vector((max(c.x for c in corners), max(c.y for c in corners), max(c.z for c in corners)))
    return low, high_


def build_matched(build):
    """Builds the asset with `build()` into an empty scene. At the high level, the low one first, to measure, then the
    high one moved and scaled per axis onto the low one's bounds: the two of one size whatever the finer level adds
    (journal/D-011, R1), an object's box the same whichever draws it."""
    global DETAIL
    if not high():
        empty_scene()
        build()
        return
    DETAIL = "low"
    empty_scene()
    build()
    target = scene_bounds()
    DETAIL = "high"
    empty_scene()
    build()
    found = scene_bounds()
    scale = [
        (target[1][k] - target[0][k]) / (found[1][k] - found[0][k]) if found[1][k] > found[0][k] else 1.0
        for k in range(3)
    ]
    fit = (
        Matrix.Translation(target[0])
        @ Matrix.Diagonal((*scale, 1.0))
        @ Matrix.Translation(-found[0])
    )
    for obj in bpy.context.scene.objects:
        if obj.type == "MESH":
            obj.matrix_world = fit @ obj.matrix_world
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


def main(build, label, description, **describe_as):
    """Builds an asset: `build()` (see `build_matched`), described as `label` (`describe_as` passed on to `describe`),
    exported and pictured where the command line says."""
    args = arguments(description)
    build_matched(build)
    describe(label, **describe_as)
    finish(args)


def _settled(shape):
    """Cuts a bmesh's faces into triangles and sorts them by their corners: bmesh's extrusion makes its faces in an
    order that varies from one run to the next (it follows addresses in memory), and the export would follow it; the
    same source then exports the same bytes."""
    import bmesh

    bmesh.ops.triangulate(shape, faces=shape.faces[:])
    shape.verts.index_update()
    shape.faces.index_update()
    # bmesh sorts by a number: each face's rank among the faces ordered by their corners' indices.
    order = sorted(shape.faces, key=lambda face: sorted(vert.index for vert in face.verts))
    rank = {face.index: k for k, face in enumerate(order)}
    shape.faces.sort(key=lambda face: rank[face.index])
    shape.faces.index_update()


def profile(name, points, width, mat, centre_y=0.0):
    """A solid of the simple polygon `points` ((x, z) pairs, its winding free: the normals are made to face out)
    extruded `width` metres along y, centred on `centre_y`: a car's body from its side view."""
    import bmesh

    mesh = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    shape = bmesh.new()
    front = [shape.verts.new((x, centre_y - width / 2, z)) for x, z in points]
    face = shape.faces.new(front)
    extruded = bmesh.ops.extrude_face_region(shape, geom=[face])
    moved = [v for v in extruded["geom"] if isinstance(v, bmesh.types.BMVert)]
    bmesh.ops.translate(shape, verts=moved, vec=(0.0, width, 0.0))
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    _settled(shape)
    shape.to_mesh(mesh)
    shape.free()
    mesh.materials.append(mat)
    bpy.context.view_layer.objects.active = obj
    return obj


def slab(name, points, bottom, height, mat):
    """A solid of the simple polygon `points` ((x, y) pairs in plan, its winding free) from `bottom` up `height`
    metres: a pond's water, a paved area, any flat shape of an irregular outline."""
    import bmesh

    mesh = bpy.data.meshes.new(name)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    shape = bmesh.new()
    face = shape.faces.new([shape.verts.new((x, y, bottom)) for x, y in points])
    extruded = bmesh.ops.extrude_face_region(shape, geom=[face])
    moved = [v for v in extruded["geom"] if isinstance(v, bmesh.types.BMVert)]
    bmesh.ops.translate(shape, verts=moved, vec=(0.0, 0.0, height))
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    _settled(shape)
    shape.to_mesh(mesh)
    shape.free()
    mesh.materials.append(mat)
    bpy.context.view_layer.objects.active = obj
    return obj
