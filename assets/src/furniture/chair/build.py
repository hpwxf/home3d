"""A dining chair, its back at its back (+y) (journal/D-004, D-new-asset-library): its usual size; placed, the core
scales it onto its object's box, its front facing -y.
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
    box("seat", (0.45, 0.45, 0.04), (0.0, 0.0, 0.45), wood)
    for i, (x, y) in enumerate(((-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2))):
        box(f"leg_{i}", (0.035, 0.035, 0.43), (x, y, 0.215), wood)
    box("back", (0.45, 0.035, 0.45), (0.0, 0.2075, 0.695), wood)


main(build, "Chair", "A dining chair, its back at its back (+y).")
