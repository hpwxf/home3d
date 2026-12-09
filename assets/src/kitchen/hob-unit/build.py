"""A kitchen base cabinet with a hob on its worktop (journal/D-004, D-new-asset-library): its usual size; placed, the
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

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)
from h3d_kitchen import base_unit, materials  # noqa: E402


def build():
    base_unit(0.60, 1, materials())
    glass = material("hob", (0.05, 0.05, 0.06), roughness=0.1)
    ring = material("ring", (0.25, 0.25, 0.27), roughness=0.4)
    box("hob", (0.58, 0.51, 0.008), (0.0, -0.01, 0.904), glass)
    rings = ((-0.14, -0.12, 0.09), (0.14, -0.12, 0.07), (-0.14, 0.12, 0.07), (0.14, 0.12, 0.09))
    for i, (x, y, radius) in enumerate(rings):
        cylinder(f"ring_{i}", radius, 0.002, (x, y - 0.01, 0.908), ring, vertices=32)


main(build, "Hob unit", "A kitchen base cabinet with a hob on its worktop.")
