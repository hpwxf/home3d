"""A pergola with a tiled gable roof: the carport's frame of four posts and two beams, tie beams across its front
and back, its ridge along its depth (y), rafters and courses of tiles on both slopes; `--width`, `--depth`,
`--height` (its beams') and `--pitch` (degrees, as typed) give its size (journal/D-004, D-011): placed, the core
scales it onto its object's box, its front, a gable, facing -y.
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
import h3d_structures  # noqa: E402
from h3d_assets import material  # noqa: E402


def options(parser):
    parser.add_argument("--width", type=float, default=3.5, help="metres")
    parser.add_argument("--depth", type=float, default=3.0, help="metres")
    parser.add_argument("--height", type=float, default=2.3, help="its beams' top, metres")
    parser.add_argument("--pitch", type=float, default=30.0, help="its slopes', degrees")


def build(width, depth, height, pitch):
    wood = material("wood", (0.55, 0.4, 0.27), roughness=0.7)
    tiles = material("tiles", (0.62, 0.27, 0.16), roughness=0.8)
    h3d_structures.frame(width, depth, height, 0.0, wood)
    h3d_structures.tiled_gable_roof(width, depth, height, math.radians(pitch), wood, tiles)


def main():
    args = h3d_assets.arguments("A pergola with a tiled roof.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.depth, args.height, args.pitch))
    h3d_assets.describe("Pergola", placement="site")
    h3d_assets.finish(args)


main()
