"""A carport for one car: four posts, two beams, a single-pitch corrugated roof sloping to its back (+y); `--width`,
`--depth` and `--height` (its front's) give its size, metres (journal/D-004, D-011): placed, the core
scales it onto its object's box, its front facing -y. Its frame is the garden's structures' (`h3d_structures`).
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

import h3d_assets  # noqa: E402 (needs the path above)
import h3d_structures  # noqa: E402
from h3d_assets import material  # noqa: E402


def options(parser):
    parser.add_argument("--width", type=float, default=3.0, help="metres")
    parser.add_argument("--depth", type=float, default=5.5, help="metres")
    parser.add_argument("--height", type=float, default=2.5, help="its front's height, metres")


def build(width, depth, height):
    wood = material("wood", (0.5, 0.36, 0.24), roughness=0.7)
    sheet = material("roof", (0.55, 0.3, 0.22), roughness=0.6)
    fall = 0.3  # how much lower the roof's back is
    h3d_structures.frame(width, depth, height, fall, wood)
    h3d_structures.corrugated_roof(width, depth, height, fall, sheet)


def main():
    args = h3d_assets.arguments("A carport.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.depth, args.height))
    h3d_assets.describe("Carport", placement="site")
    h3d_assets.finish(args)


main()
