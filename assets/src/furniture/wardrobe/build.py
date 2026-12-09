"""A wardrobe, 100 cm, two doors (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it onto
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

from h3d_assets import box, main, material  # noqa: E402 (needs the path above)


def build():
    front = material("front", (0.88, 0.86, 0.82), roughness=0.5)
    carcass = material("carcass", (0.92, 0.92, 0.9), roughness=0.6)
    handle = material("handle", (0.72, 0.73, 0.75), roughness=0.3, metallic=1.0)
    box("carcass", (1.00, 0.58, 2.00), (0.0, 0.01, 1.00), carcass)
    for i, x in enumerate((-0.25, 0.25)):
        box(f"door_{i}", (0.496, 0.02, 1.96), (x, -0.29, 1.00), front)
        box(f"handle_{i}", (0.012, 0.025, 0.30), (x + (0.20 if i == 0 else -0.20), -0.31, 1.05), handle)


main(build, "Wardrobe", "A wardrobe, 100 cm, two doors.")
