"""A freestanding fridge-freezer (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it onto
its object's box, its front facing -y.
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
    white = material("body", (0.94, 0.94, 0.93), roughness=0.35)
    seam = material("seam", (0.35, 0.35, 0.36), roughness=0.5)
    steel = material("handle", (0.72, 0.73, 0.75), roughness=0.3, metallic=1.0)
    bevel(box("body", (0.60, 0.65, 1.85), (0.0, 0.0, 0.925), white), 0.015)
    box("seam", (0.60, 0.004, 0.01), (0.0, -0.326, 0.75), seam)
    box("handle_freezer", (0.02, 0.03, 0.30), (0.25, -0.34, 0.55), steel)
    box("handle_fridge", (0.02, 0.03, 0.40), (0.25, -0.34, 1.10), steel)


main(build, "Fridge", "A freestanding fridge-freezer.")
