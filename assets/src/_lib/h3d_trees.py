"""Shared helpers for the trees and shrubs (journal/D-004, D-new-asset-library): low-poly, stylised shapes built from
cones and lumpy icospheres, joined into one mesh per material (`bark`, `foliage`), so that a garden of them stays
cheap to draw on the iPad. Every random choice is seeded by the asset's name, its folder's: an export's mesh is the
same at each run.

The size a script gives a tree is its usual one: placed, an object takes its mesh's bounds as its box, and the core
scales the mesh onto the box the user or the importer sets; it stands by its bounds' bottom centre, its origin
ignored.
"""

import math
import os
import random

import bpy

import h3d_assets

# Most triangles a tree or shrub may have, checked by the repository's library test.
TRIANGLE_BUDGET = 3000


def rng(name):
    """A random source seeded by `name`, the same at every run."""
    return random.Random(name)


def bark(colour=(0.33, 0.24, 0.17)):
    """The material of trunks and branches, named for its role."""
    return h3d_assets.material("bark", colour, roughness=0.9)


def foliage(colour):
    """The material of leaves and needles, named for its role."""
    return h3d_assets.material("foliage", colour, roughness=0.8)


def cone(name, base, height, radius_low, radius_high, mat, vertices=8, tilt=(0.0, 0.0)):
    """A cone or a tapered cylinder standing on `base`, tilted by `tilt` (radians about x and y) about its base."""
    bpy.ops.mesh.primitive_cone_add(
        vertices=vertices,
        radius1=radius_low,
        radius2=radius_high,
        depth=height,
        location=(base[0], base[1], base[2] + height / 2),
    )
    obj = bpy.context.active_object
    obj.name = name
    if tilt != (0.0, 0.0):
        # Turned about its base rather than its middle.
        bpy.context.scene.cursor.location = base
        bpy.ops.object.origin_set(type="ORIGIN_CURSOR")
        obj.rotation_euler = (tilt[0], tilt[1], 0.0)
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    return obj


def blob(name, centre, radius, mat, random_source, squash=1.0, lumps=0.18):
    """A lumpy icosphere of `radius` around `centre`, flattened by `squash` along z, its vertices pushed in or out by
    up to `lumps` of its radius."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=radius, location=centre)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = (1.0, 1.0, squash)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    for vertex in obj.data.vertices:
        direction = vertex.co.normalized()
        vertex.co += direction * radius * random_source.uniform(-lumps, lumps)
    obj.data.materials.append(mat)
    return obj


def crown(name, centre, radii, count, size, mat, random_source, squash=0.85):
    """`count` blobs of about `size` radius scattered within an ellipsoid of `radii` (x, y, z) around `centre`, the
    largest at its middle: a crown of leaves."""
    pieces = [blob(f"{name}_core", centre, size * 1.3, mat, random_source, squash)]
    for i in range(count):
        # A point within the ellipsoid, more often near its surface.
        theta = random_source.uniform(0.0, 2 * math.pi)
        phi = math.acos(random_source.uniform(-0.8, 1.0))
        reach = random_source.uniform(0.55, 1.0)
        offset = (
            radii[0] * reach * math.sin(phi) * math.cos(theta),
            radii[1] * reach * math.sin(phi) * math.sin(theta),
            radii[2] * reach * math.cos(phi),
        )
        position = tuple(c + o for c, o in zip(centre, offset))
        radius = size * random_source.uniform(0.75, 1.1)
        pieces.append(blob(f"{name}_{i}", position, radius, mat, random_source, squash))
    return pieces


def join(name, objects):
    """The objects joined into one, named `name`, their modifiers applied."""
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.join()
    joined = bpy.context.active_object
    joined.name = name
    joined.data.name = name
    return joined


def triangles():
    """How many triangles the scene's meshes make."""
    return sum(
        sum(len(polygon.vertices) - 2 for polygon in obj.data.polygons)
        for obj in bpy.context.scene.objects
        if obj.type == "MESH"
    )


def main(script, build, label, description, symbol="round"):
    """Builds the tree of the script at `script` (its `__file__`): `build`, given a random source seeded by the
    asset's name, its folder's; then joined, checked, described as `label` with its plan `symbol`, exported, pictured.
    """
    args = h3d_assets.arguments(description)
    h3d_assets.empty_scene()
    build(rng(os.path.basename(os.path.dirname(os.path.abspath(script)))))
    finish(args, label, symbol=symbol)


def finish(args, label, placement="site", symbol="round"):
    """Joins the scene by material, checks the budget, describes it as a tree, exports it and renders its picture."""
    by_material = {}
    for obj in list(bpy.context.scene.objects):
        if obj.type == "MESH":
            by_material.setdefault(obj.data.materials[0].name, []).append(obj)
    for material, objects in by_material.items():
        join(material, objects)
    count = triangles()
    if count > TRIANGLE_BUDGET:
        raise ValueError(f"{count} triangles, past the budget of {TRIANGLE_BUDGET}")
    h3d_assets.describe(label, kind="tree", placement=placement, symbol=symbol)
    h3d_assets.finish(args)
