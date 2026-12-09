"""A wall socket, its plate and its two holes (journal/D-004, D-new-asset-library): its usual size; placed, the core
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

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    plate = material("plate", (0.96, 0.96, 0.95), roughness=0.4)
    hole = material("hole", (0.15, 0.15, 0.15), roughness=0.8)
    box("plate", (0.08, 0.012, 0.08), (0.0, 0.0, 0.04), plate)
    for i, x in enumerate((-0.0095, 0.0095)):
        cylinder(f"hole_{i}", 0.003, 0.002, (x, -0.006, 0.04), hole, vertices=12, axis="y")


main(build, "Socket", "A wall socket, its plate and its two holes.", placement="wall", height=0.3)
