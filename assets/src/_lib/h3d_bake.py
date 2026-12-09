"""Textures for the detailed exports (journal/D-new-asset-library, R1; D-004): each material whose role has a pattern
(wood, fabric, bark, stone, water, foliage) given a procedural one, in object coordinates (metres), and baked by
Cycles into a picture the export embeds; the objects of that material joined into one and unfolded first. A kit is
left as it is: the core assembles it from its parts by their names, which joining would lose.
"""

import math

import bpy
import numpy

# How many pixels a side of a baked picture has.
SIDE = 1024


def _ramp(nodes, links, source, base, dark, light):
    """A colour ramp from `base` darkened by `dark` to lightened by `light`, fed by `source`'s value."""
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*[min(1.0, c * dark) for c in base], 1.0)
    ramp.color_ramp.elements[1].color = (*[min(1.0, c * light) for c in base], 1.0)
    links.new(source, ramp.inputs["Fac"])
    return ramp.outputs["Color"]


def _coordinates(nodes):
    return nodes.new("ShaderNodeTexCoord").outputs["Object"]


def wood(nodes, links, base):
    """Grain along x (and up a vertical piece): bands whose phase runs across y, distorted."""
    wave = nodes.new("ShaderNodeTexWave")
    wave.bands_direction = "Y"
    wave.inputs["Scale"].default_value = 6.0
    wave.inputs["Distortion"].default_value = 8.0
    wave.inputs["Detail"].default_value = 3.0
    links.new(_coordinates(nodes), wave.inputs["Vector"])
    return _ramp(nodes, links, wave.outputs["Fac"], base, 0.72, 1.12)


def fabric(nodes, links, base):
    """A weave: fine noise, faint; coarse enough (some 15 mm) to outlast the 3D view's smaller layers."""
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 60.0
    noise.inputs["Detail"].default_value = 2.0
    links.new(_coordinates(nodes), noise.inputs["Vector"])
    return _ramp(nodes, links, noise.outputs["Fac"], base, 0.85, 1.08)


def bark(nodes, links, base):
    """Furrows up the trunk: noise stretched along z."""
    mapping = nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (1.0, 1.0, 0.15)
    links.new(_coordinates(nodes), mapping.inputs["Vector"])
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 25.0
    noise.inputs["Detail"].default_value = 6.0
    links.new(mapping.outputs["Vector"], noise.inputs["Vector"])
    return _ramp(nodes, links, noise.outputs["Fac"], base, 0.55, 1.15)


def stone(nodes, links, base):
    """Cells of stone."""
    voronoi = nodes.new("ShaderNodeTexVoronoi")
    voronoi.inputs["Scale"].default_value = 9.0
    links.new(_coordinates(nodes), voronoi.inputs["Vector"])
    return _ramp(nodes, links, voronoi.outputs["Distance"], base, 0.7, 1.12)


def water(nodes, links, base):
    """Ripples: soft, broad noise."""
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 3.0
    links.new(_coordinates(nodes), noise.inputs["Vector"])
    return _ramp(nodes, links, noise.outputs["Fac"], base, 0.8, 1.15)


def foliage(nodes, links, base):
    """Leaves catching the light unevenly."""
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 12.0
    noise.inputs["Detail"].default_value = 4.0
    links.new(_coordinates(nodes), noise.inputs["Vector"])
    return _ramp(nodes, links, noise.outputs["Fac"], base, 0.7, 1.2)


# The roles with a pattern, by a word their material's name holds, first found wins.
PATTERNS = (
    ("worktop", wood),
    ("wood", wood),
    ("pallet", wood),
    ("bark", bark),
    ("fabric", fabric),
    ("cushion", fabric),
    ("linen", fabric),
    ("stone", stone),
    ("hearth", stone),
    ("water", water),
    ("foliage", foliage),
    ("reeds", foliage),
)


def pattern(name):
    """The pattern of a material named `name`, if its role has one."""
    lower = name.lower()
    return next((make for word, make in PATTERNS if word in lower), None)


def _srgb(linear):
    """A linear colour channel encoded as sRGB, as a picture of bytes holds it."""
    return 12.92 * linear if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055


def _joined(objects, name):
    """`objects` joined into one named `name`, each one's modifiers applied first: joining keeps the active object's
    alone, which would drop the others' bevels or give them its own."""
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.convert(target="MESH")
    if len(objects) > 1:
        bpy.ops.object.join()
    joined = bpy.context.active_object
    joined.name = name
    return joined


def bake_textures():
    """Bakes each patterned material of the scene into a picture its objects' new texture coordinates read."""
    scene = bpy.context.scene
    groups = {}
    for obj in list(scene.objects):
        if obj.type == "MESH" and len(obj.data.materials) == 1:
            groups.setdefault(obj.data.materials[0].name, []).append(obj)
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    for material_name, objects in groups.items():
        make = pattern(material_name)
        if make is None:
            continue
        obj = _joined(objects, material_name)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.01)
        bpy.ops.object.mode_set(mode="OBJECT")
        mat = bpy.data.materials[material_name]
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        shader = nodes.get("Principled BSDF")
        base = tuple(shader.inputs["Base Color"].default_value)[:3]
        colour = make(nodes, links, base)
        links.new(colour, shader.inputs["Base Color"])
        picture = bpy.data.images.new(f"{material_name}_baked", SIDE, SIDE)
        # Filled with the material's colour, and the islands' edges extended far: the 3D view shrinks the picture and
        # its mipmaps, which would otherwise bleed a black background into the islands.
        fill = numpy.array((*[_srgb(c) for c in base], 1.0), dtype=numpy.float32)
        picture.pixels.foreach_set(numpy.tile(fill, SIDE * SIDE))
        target = nodes.new("ShaderNodeTexImage")
        target.image = picture
        nodes.active = target
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.bake(type="DIFFUSE", pass_filter={"COLOR"}, margin=32, margin_type="EXTEND", use_clear=False)
        picture.pack()
        # The baked picture alone feeds the colour: the pattern's nodes go.
        for node in list(nodes):
            if node.bl_idname not in ("ShaderNodeBsdfPrincipled", "ShaderNodeOutputMaterial", "ShaderNodeTexImage"):
                nodes.remove(node)
        links.new(target.outputs["Color"], shader.inputs["Base Color"])
        shader.inputs["Base Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        mat.diffuse_color = (1.0, 1.0, 1.0, mat.diffuse_color[3])
