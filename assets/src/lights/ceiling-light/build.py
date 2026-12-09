"""A ceiling light: a disc under its canopy (journal/D-004, D-new-asset-library): its usual size; placed, the core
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

from h3d_assets import cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    shade = material("shade", (0.98, 0.97, 0.94), roughness=0.3)
    canopy = material("canopy", (0.85, 0.85, 0.85), roughness=0.4)
    cylinder("shade", 0.175, 0.06, (0.0, 0.0, 0.0), shade, vertices=32)
    cylinder("canopy", 0.05, 0.02, (0.0, 0.0, 0.06), canopy)


main(build, "Ceiling light", "A ceiling light: a disc under its canopy.", placement="ceiling", symbol="round")
