"""A kitchen sink unit, 120 cm: two doors, a steel sink and its tap (journal/D-004, D-new-asset-library): its usual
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

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)
from h3d_kitchen import base_unit, materials  # noqa: E402


def build():
    mats = materials()
    base_unit(1.20, 2, mats)
    sink = material("sink", (0.7, 0.71, 0.73), roughness=0.25, metallic=1.0)
    tap = material("tap", (0.8, 0.81, 0.83), roughness=0.15, metallic=1.0)
    box("sink", (0.80, 0.45, 0.01), (0.0, -0.02, 0.905), sink)
    cylinder("tap", 0.018, 0.25, (0.0, 0.23, 0.90), tap)
    box("spout", (0.03, 0.18, 0.025), (0.0, 0.15, 1.14), tap)


main(build, "Sink unit", "A kitchen sink unit, 120 cm: two doors, a steel sink and its tap.")
