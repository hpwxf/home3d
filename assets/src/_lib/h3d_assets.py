"""Shared helpers for the asset build scripts (journal/D-004).

A build script runs inside Blender, headless:

    blender --background --factory-startup --python-exit-code 1 \
        --python assets/src/<name>/build.py -- --output assets/<name>.glb [options]

Conventions: metres, the model's z up (the glTF exporter turns it into glTF's y up), origin on the floor at the
object's insertion point, materials named for their role so that the app can override them.
"""

import argparse
import sys

import bpy


def arguments(description, add_options=None):
    """Parses the arguments after Blender's `--`; `add_options` adds the script's own to the parser."""
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--output", required=True, help="the .glb file to write")
    if add_options is not None:
        add_options(parser)
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    return parser.parse_args(argv)


def empty_scene():
    """Removes every object, mesh and material of the startup scene."""
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    for mesh in list(bpy.data.meshes):
        bpy.data.meshes.remove(mesh)
    for material in list(bpy.data.materials):
        bpy.data.materials.remove(material)


def material(name, colour, roughness=0.6, metallic=0.0):
    """A Principled BSDF material, named for its role (`frame`, `leaf`, `handle`…)."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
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
        export_extras=False,
        use_selection=False,
    )
