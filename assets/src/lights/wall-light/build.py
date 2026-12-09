"""A wall light: a shade on its plate (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it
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

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    shade = material("shade", (0.98, 0.97, 0.94), roughness=0.3)
    plate = material("plate", (0.55, 0.55, 0.57), roughness=0.4, metallic=1.0)
    box("plate", (0.12, 0.02, 0.20), (0.0, 0.0, 0.10), plate)
    cylinder("shade", 0.07, 0.12, (0.0, -0.01, 0.10), shade, vertices=24, axis="y")


main(build, "Wall light", "A wall light: a shade on its plate.", placement="wall", height=1.8)
