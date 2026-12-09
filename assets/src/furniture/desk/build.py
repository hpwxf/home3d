"""A desk, 120 by 60 cm, its drawers on the right (journal/D-004, D-new-asset-library): its usual size; placed, the
core scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import box, main, material  # noqa: E402 (needs the path above)


def build():
    wood = material("wood", (0.55, 0.4, 0.27), roughness=0.6)
    front = material("front", (0.88, 0.86, 0.82), roughness=0.5)
    box("top", (1.20, 0.60, 0.03), (0.0, 0.0, 0.735), wood)
    box("side", (0.03, 0.58, 0.72), (-0.585, 0.0, 0.36), wood)
    box("drawers", (0.40, 0.58, 0.72), (0.40, 0.0, 0.36), wood)
    for i in range(3):
        box(f"drawer_{i}", (0.38, 0.02, 0.22), (0.40, -0.30, 0.13 + i * 0.235), front)


main(build, "Desk", "A desk, 120 by 60 cm, its drawers on the right.")
