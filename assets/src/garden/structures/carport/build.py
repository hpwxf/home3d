"""A carport for one car: four posts, two beams, a single-pitch corrugated roof sloping to its back (+y); `--width`,
`--depth` and `--height` (its front's) give its size, metres (journal/D-004, D-new-asset-library): placed, the core
scales it onto its object's box, its front facing -y.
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

import h3d_assets  # noqa: E402 (needs the path above)
from h3d_assets import box, material  # noqa: E402


def options(parser):
    parser.add_argument("--width", type=float, default=3.0, help="metres")
    parser.add_argument("--depth", type=float, default=5.5, help="metres")
    parser.add_argument("--height", type=float, default=2.5, help="its front's height, metres")


def build(width, depth, height):
    wood = material("wood", (0.5, 0.36, 0.24), roughness=0.7)
    sheet = material("roof", (0.55, 0.3, 0.22), roughness=0.6)
    post, fall = 0.12, 0.3  # a post's side; how much lower the roof's back is
    for i, x in enumerate((-width / 2 + post / 2, width / 2 - post / 2)):
        for j, y in enumerate((-depth / 2 + post / 2, depth / 2 - post / 2)):
            tall = height - 0.15 - (fall if j else 0.0)
            box(f"post_{i}_{j}", (post, post, tall), (x, y, tall / 2), wood)
        # A beam along each side, sloping as the roof.
        beam = box(f"beam_{i}", (post, depth, 0.15), (x, 0.0, height - 0.075 - fall / 2), wood)
        beam.rotation_euler = (-math.atan2(fall, depth), 0.0, 0.0)
    roof = box("roof", (width + 0.3, depth + 0.3, 0.03), (0.0, 0.0, height + 0.015 - fall / 2), sheet)
    roof.rotation_euler = (-math.atan2(fall, depth), 0.0, 0.0)
    # Its corrugations, ribs along the slope.
    ribs = int((width + 0.3) / 0.25)
    for k in range(ribs):
        x = -(ribs - 1) * 0.25 / 2 + k * 0.25
        rib = box(f"roof_rib_{k}", (0.04, depth + 0.3, 0.02), (x, 0.0, height + 0.04 - fall / 2), sheet)
        rib.rotation_euler = (-math.atan2(fall, depth), 0.0, 0.0)


def main():
    args = h3d_assets.arguments("A carport.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.depth, args.height))
    h3d_assets.describe("Carport", placement="site")
    h3d_assets.finish(args)


main()
