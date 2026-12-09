"""A washbasin on its pedestal, its tap (journal/D-004, D-new-asset-library): its usual size; placed, the core scales
it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import bevel, box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    ceramic = material("ceramic", (0.95, 0.95, 0.94), roughness=0.2)
    bowl = material("bowl", (0.82, 0.84, 0.85), roughness=0.15)
    chrome = material("tap", (0.8, 0.81, 0.83), roughness=0.15, metallic=1.0)
    bevel(box("basin", (0.60, 0.45, 0.15), (0.0, 0.0, 0.775), ceramic), 0.03)
    box("bowl", (0.46, 0.30, 0.004), (0.0, -0.03, 0.852), bowl)
    cylinder("pedestal", 0.09, 0.70, (0.0, 0.05, 0.0), ceramic)
    cylinder("tap", 0.015, 0.14, (0.0, 0.17, 0.85), chrome)
    box("spout", (0.03, 0.10, 0.02), (0.0, 0.13, 0.98), chrome)


main(build, "Washbasin", "A washbasin on its pedestal, its tap.")
