"""A carport for one car under a curved glazed roof: the carport's frame of four posts and two beams, in metal, its
arched rafters across it and a sheet of glass bent over them; `--width`, `--depth`, `--height` (its eaves') and
`--rise` (the arch's, over its eaves) give its size, metres (journal/D-004, D-011): placed, the core scales it
onto its object's box, its front facing -y.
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
    parser.add_argument("--height", type=float, default=2.3, help="its eaves' height, metres")
    parser.add_argument("--rise", type=float, default=0.5, help="the arch's over its eaves, metres")


def build(width, depth, height, rise):
    metal = material("frame", (0.22, 0.23, 0.25), roughness=0.4, metallic=1.0)
    glass = material("glass", (0.75, 0.85, 0.9), roughness=0.05, alpha=0.3)
    h3d_structures.frame(width, depth, height, 0.0, metal)
    h3d_structures.arched_glass_roof(width, depth, height, rise, metal, glass)


def main():
    args = h3d_assets.arguments("A carport under a curved glazed roof.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.depth, args.height, args.rise))
    h3d_assets.describe("Glazed carport", placement="site")
    h3d_assets.finish(args)


main()
