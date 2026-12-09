"""A shower tray and its glass screen (journal/D-004, D-new-asset-library): its usual size; placed, the core scales it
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

from h3d_assets import bevel, box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    ceramic = material("ceramic", (0.95, 0.95, 0.94), roughness=0.2)
    chrome = material("drain", (0.8, 0.81, 0.83), roughness=0.15, metallic=1.0)
    glass = material("glass", (0.7, 0.8, 0.85), roughness=0.05, alpha=0.25)
    bevel(box("tray", (0.90, 0.90, 0.06), (0.0, 0.0, 0.03), ceramic), 0.01)
    cylinder("drain", 0.05, 0.004, (0.0, 0.0, 0.06), chrome)
    box("screen", (0.01, 0.90, 1.90), (0.445, 0.0, 1.01), glass)


main(build, "Shower tray", "A shower tray and its glass screen.")
