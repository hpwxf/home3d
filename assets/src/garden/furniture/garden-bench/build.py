"""A slatted garden bench, 150 cm, its back at its back (+y), its arms; on a floor, not the site, as it may stand on a
terrace of a storey (journal/D-004, D-new-asset-library): placed, the core scales it onto its object's box, its
front facing -y.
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
    wood = material("wood", (0.62, 0.52, 0.4), roughness=0.7)
    for k in range(5):
        box(f"seat_{k}", (1.50, 0.07, 0.03), (0.0, -0.22 + k * 0.085, 0.45), wood)
    for k in range(4):
        back = box(f"back_{k}", (1.50, 0.025, 0.07), (0.0, 0.23 + k * 0.025, 0.55 + k * 0.1), wood)
        back.rotation_euler = (-0.25, 0.0, 0.0)
    for i, x in enumerate((-0.72, 0.72)):
        box(f"leg_front_{i}", (0.06, 0.06, 0.66), (x, -0.24, 0.33), wood)
        box(f"leg_back_{i}", (0.06, 0.06, 0.92), (x, 0.26, 0.46), wood)
        box(f"arm_{i}", (0.06, 0.60, 0.04), (x, 0.0, 0.67), wood)


main(build, "Garden bench", "A slatted garden bench, its back at its back (+y).")
