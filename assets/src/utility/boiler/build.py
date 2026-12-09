"""A wall-hung gas boiler (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it onto its
object's box, its front facing -y.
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
    white = material("body", (0.95, 0.95, 0.94), roughness=0.35)
    panel = material("panel", (0.2, 0.22, 0.25), roughness=0.3)
    bevel(box("body", (0.40, 0.30, 0.70), (0.0, 0.0, 0.35), white), 0.015)
    box("display", (0.12, 0.01, 0.05), (0.0, -0.152, 0.12), panel)


main(build, "Boiler", "A wall-hung gas boiler.", placement="wall", height=1.2)
