"""A front-loading washing machine (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it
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

from h3d_assets import bevel, box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    white = material("body", (0.95, 0.95, 0.94), roughness=0.35)
    door = material("door", (0.3, 0.33, 0.36), roughness=0.1)
    panel = material("panel", (0.8, 0.8, 0.8), roughness=0.4)
    bevel(box("body", (0.60, 0.60, 0.85), (0.0, 0.0, 0.425), white), 0.01)
    box("panel", (0.58, 0.01, 0.10), (0.0, -0.302, 0.77), panel)
    cylinder("door", 0.17, 0.03, (0.0, -0.29, 0.42), door, vertices=32, axis="y")


main(build, "Washing machine", "A front-loading washing machine.")
