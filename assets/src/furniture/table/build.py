"""A dining table, 160 by 90 cm, on four legs (journal/D-004, D-new-asset-library): its usual size; placed, the core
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
    box("top", (1.60, 0.90, 0.04), (0.0, 0.0, 0.73), wood)
    for i, (x, y) in enumerate(((-0.72, -0.37), (0.72, -0.37), (-0.72, 0.37), (0.72, 0.37))):
        box(f"leg_{i}", (0.06, 0.06, 0.71), (x, y, 0.355), wood)


main(build, "Table", "A dining table, 160 by 90 cm, on four legs.")
