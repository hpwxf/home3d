"""A compact electric car, generic (journal/D-004, D-new-asset-library): a body, a glazed cabin, its roof and four
wheels, no maker's mark. Its front faces -y, as every asset's: its length runs along y, as LH3D's cars lie
(`docs/lh3d-format.md`). `--length`, `--width`, `--height` and `--wheelbase` give its size, metres (by default a
compact car's, about 4.2 by 1.8 by 1.5 m).
"""

import math

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

import bpy  # noqa: E402
import h3d_assets  # noqa: E402 (needs the path above)
from h3d_assets import box, cylinder, material, profile  # noqa: E402
from mathutils import Matrix  # noqa: E402

WHEEL_RADIUS = 0.36
WHEEL_WIDTH = 0.22
BELT = 0.95  # the body's top, under the windows


def options(parser):
    parser.add_argument("--length", type=float, default=4.2, help="metres")
    parser.add_argument("--width", type=float, default=1.8, help="metres, mirrors left out")
    parser.add_argument("--height", type=float, default=1.5, help="metres")
    parser.add_argument("--wheelbase", type=float, default=2.65, help="metres")


def build(length, width, height, wheelbase):
    """The car built along x, its front at +x, from its side views; then turned to face -y."""
    # The wheels within the body's length.
    wheelbase = min(wheelbase, length - 2.4 * WHEEL_RADIUS)
    body_width = width - 0.02
    paint = material("body", (0.62, 0.66, 0.72), roughness=0.35, metallic=0.6)
    glass = material("glass", (0.08, 0.1, 0.12), roughness=0.05)
    tyre = material("tyre", (0.06, 0.06, 0.06), roughness=0.9)
    rim = material("rim", (0.6, 0.62, 0.64), roughness=0.3, metallic=1.0)
    lamp = material("lamp", (0.95, 0.95, 0.9), roughness=0.2)
    front, rear = length / 2, -length / 2
    # The body, from its side: a short bonnet sloping to its nose, a steep tail.
    profile(
        "body",
        [(rear, 0.22), (front, 0.22), (front, 0.62), (front - 0.12, 0.78), (front - 0.85, BELT), (rear + 0.05, BELT),
         (rear, 0.80)],
        body_width,
        paint,
    )
    # The cabin, glazed, narrower, under its roof.
    windscreen = front - 0.95
    roof_front, roof_rear = windscreen - 0.75, rear + 0.35
    profile(
        "glass",
        [(rear + 0.08, BELT), (windscreen, BELT), (roof_front, height - 0.05), (roof_rear, height - 0.05)],
        width - 0.16,
        glass,
    )
    profile(
        "roof",
        [(roof_rear - 0.02, height - 0.05), (roof_front + 0.02, height - 0.05), (roof_front, height),
         (roof_rear, height)],
        width - 0.16,
        paint,
    )
    for i, x in enumerate((front - (length - wheelbase) / 2, rear + (length - wheelbase) / 2)):
        # The tyres' outer faces 1 cm out of the body's sides, the rims 5 mm further.
        for j, outer in enumerate((width / 2, -width / 2 + WHEEL_WIDTH)):
            cylinder(f"tyre_{i}_{j}", WHEEL_RADIUS, WHEEL_WIDTH, (x, outer, WHEEL_RADIUS), tyre, vertices=24, axis="y")
            cylinder(
                f"rim_{i}_{j}", WHEEL_RADIUS * 0.6, WHEEL_WIDTH + 0.01, (x, outer + 0.005, WHEEL_RADIUS), rim,
                vertices=24, axis="y",
            )
    for i, y in enumerate((width / 2 - 0.25, -width / 2 + 0.25)):
        box(f"headlamp_{i}", (0.02, 0.35, 0.08), (front + 0.005, y, 0.52), lamp)
    # Its front turned from +x to -y, about the origin.
    turn = Matrix.Rotation(-math.pi / 2, 4, "Z")
    for obj in bpy.context.scene.objects:
        obj.matrix_world = turn @ obj.matrix_world
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


def main():
    args = h3d_assets.arguments("A compact electric car.", options)
    h3d_assets.build_matched(lambda: build(args.length, args.width, args.height, args.wheelbase))
    h3d_assets.describe("Compact electric car", placement="site")
    h3d_assets.finish(args)


main()
