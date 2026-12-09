"""A toilet: its pan, its seat, its cistern against the wall behind (journal/D-004, D-new-asset-library): its usual
size; placed, the core scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import bevel, box, main, material  # noqa: E402 (needs the path above)


def build():
    ceramic = material("ceramic", (0.95, 0.95, 0.94), roughness=0.2)
    seat = material("seat", (0.98, 0.98, 0.98), roughness=0.35)
    bevel(box("pan", (0.36, 0.48, 0.40), (0.0, -0.10, 0.20), ceramic), 0.08, 3)
    box("seat", (0.37, 0.46, 0.03), (0.0, -0.11, 0.415), seat)
    bevel(box("cistern", (0.38, 0.18, 0.38), (0.0, 0.21, 0.61), ceramic), 0.02)


main(build, "Toilet", "A toilet: its pan, its seat, its cistern against the wall behind.")
