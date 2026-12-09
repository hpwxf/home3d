"""A three-seat sofa, 200 cm: its base, cushions, back (+y) and arms (journal/D-004, D-new-asset-library): its usual
size; placed, the core scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import bevel, box, main, material  # noqa: E402 (needs the path above)


def build():
    fabric = material("fabric", (0.45, 0.5, 0.55), roughness=0.9)
    cushion = material("cushion", (0.52, 0.57, 0.62), roughness=0.9)
    feet = material("feet", (0.2, 0.17, 0.14), roughness=0.6)
    box("base", (2.00, 0.90, 0.30), (0.0, 0.0, 0.25), fabric)
    for i in range(3):
        bevel(box(f"cushion_{i}", (0.56, 0.66, 0.14), (-0.56 + i * 0.56, -0.08, 0.47), cushion), 0.04)
    bevel(box("back", (1.80, 0.20, 0.45), (0.0, 0.35, 0.625), fabric), 0.04)
    for i, x in enumerate((-0.92, 0.92)):
        bevel(box(f"arm_{i}", (0.16, 0.90, 0.25), (x, 0.0, 0.525), fabric), 0.04)
    for i, x in enumerate((-0.9, 0.9)):
        for j, y in enumerate((-0.38, 0.38)):
            box(f"foot_{i}_{j}", (0.05, 0.05, 0.10), (x, y, 0.05), feet)


main(build, "Sofa", "A three-seat sofa, 200 cm: its base, cushions, back (+y) and arms.")
