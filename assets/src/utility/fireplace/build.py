"""A fireplace: its breast, its opening and its mantel shelf (journal/D-004, D-new-asset-library): its usual size;
placed, the core scales it onto its object's box, its front facing -y.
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
    stone = material("stone", (0.78, 0.74, 0.67), roughness=0.8)
    hearth = material("hearth", (0.08, 0.07, 0.07), roughness=0.9)
    box("breast", (1.20, 0.45, 1.10), (0.0, 0.0, 0.55), stone)
    box("opening", (0.70, 0.02, 0.60), (0.0, -0.226, 0.40), hearth)
    box("mantel", (1.35, 0.55, 0.06), (0.0, -0.05, 1.13), stone)


main(build, "Fireplace", "A fireplace: its breast, its opening and its mantel shelf.")
